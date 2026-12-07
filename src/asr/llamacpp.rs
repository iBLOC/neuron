//! ⚠️⚠️ **llama.cpp 那条 ASR 腿** —— **Qwen3-ASR**（2026-12-07 刀）。
//!
//! ## 它是什么
//!
//! llama.cpp 自 2026-04-12（上游 PR #19441）起把 Qwen3-ASR／Qwen3-Omni 的
//! **音频编码器**做成 mtmd 的**音频投影器**（PROJECTOR_TYPE_QWEN3A）⇒ ⇒
//! 权重是**成对**的：**文本 GGUF ＋ mmproj-*.gguf** ⇒ ⇒ 而 neuron's
//! llamacpp 那条腿的投影器自动发现约定第 2 条正是
//! "<dir>/mmproj-<...>.gguf" ⇒ ⇒ 官方权重文件名**天然落在那条约定上**。
//!
//! ## 走的哪条通路
//!
//! **多模态 chat 通路**（chat_with_media ＋ MediaAttachment）—— ⚠️
//! **不是** /v1/audio/transcriptions 的老路（candle／sherpa／tract 那三
//! 条腿各自实现 AsrRuntime::transcribe）⇒ ⇒ **这一族要自己把「多模态
//! 生成」翻译成「转写」**：提示词 ＋ 回包解析都在本文件里。
//!
//! ## 提示词口径（**不许手写整段 ChatML**）
//!
//! ⚠️ **踩过的坑**（上一刀实测）：那份**非官方**的 GGUF 转换把 chat template
//! 写成 message['role'] 下标风格 ⇒ ⇒ llama.cpp 的模板引擎渲染不出来
//! ⇒ ⇒ 当时是**手写**一整段 ChatML 帧塞进 user content 绕过去的。
//!
//! ⚠️ **官方那份**（ggml-org/Qwen3-ASR-0.6B-GGUF）的模板是
//! message.role 属性风格 ⇒ ⇒ **渲染得出来** ⇒ ⇒ 于是这里只往 user
//! content 里放**一个媒体标记**（mtmd 的 marker）⇒ ⇒ 模板把它渲染成
//! "user\n<marker>\nassistant\n" ⇒ ⇒ mtmd 在标记那一格放上音频嵌入
//! ⇒ ⇒ **形状与上游 transformers 一致**（上游那份也是 user\n 后面
//! 接音频 token ⇒ ⇒ 再 assistant\n）。
//!
//! ## 采样率
//!
//! ⚠️ Qwen3-ASR 的音频塔吃 **16 kHz**（上游 Qwen3ASRFeatureExtractor）。
//! ⇒ ⇒ 本腿**尽量**把输入规范化成 16 kHz 单声道 PCM16 WAV（自己能解开
//! 的时候）⇒ ⇒ 解不开就**原样**交给 mtmd（它按 magic bytes 认 wav/mp3/flac）
//! ⇒ ⇒ **不猜、不报错**。
//!
//! ## 语言提示
//!
//! ⚠️ transcribe(audio, lang) 的 lang 这一格**本腿不接** —— Qwen3-ASR
//! 自己判语种（回包里带 language <NAME>）⇒ ⇒ 上游 transformers 那一侧的
//! 「按指定语种转写」怎么拼提示词，本仓**没有**可对照的口径 ⇒ ⇒ 不猜。

use std::path::PathBuf;

use async_trait::async_trait;

use crate::canonical::MediaAttachment;
use crate::config::DeviceSelection;
use crate::llm::{
    ChatLlmRuntime, ChatMessage, ChatRequest, ChatResult, LlamaCppLlmRuntime, NeuronError,
};

use super::{AsrRuntime, Transcription};

/// **llama.cpp 腿的 ASR 运行时** —— Qwen3-ASR（成对 GGUF ＋ mtmd 音频投影器）。
pub struct LlamaCppAsrRuntime {
    /// 底层的 llama.cpp 运行时（多模态 chat 通路）。
    runtime: Box<dyn ChatLlmRuntime>,
    /// 模型 id（请求里的 model 字段回显用的）。
    model_id: String,
}

impl LlamaCppAsrRuntime {
    /// ⚠️ **语种与转写的解析**（纯函数，零 env 读取）——
    /// Qwen3-ASR 的回包形状是 "language <NAME><asr_text>transcript"。
    ///
    /// ⚠️ **为什么拆得这么细**（判据要能单测）：这一格是「模型算对了但我们
    /// 解析错了」与「模型算错了」之间的**唯一分界** ⇒ ⇒ 判据必须能**不带
    /// 权重**地单测它 ⇒ ⇒ 纯函数。
    ///
    /// ⚠️ **形状的来源**：上游 transformers 基准里的原始输出是
    /// "language English<asr_text>The tribal chief ... gold.<|im_end|>" ⇒ ⇒
    /// ⇒ 结尾那个 <|im_end|> 是**控制 token**（不是正文）⇒ ⇒ 要剔掉。
    pub fn parse_reply(content: &str) -> (Option<String>, String) {
        // ⚠️ 控制 token 不进正文（与 llamacpp 那条腿的解码口径一致：
        // token_to_piece(token, special=false)）。
        let cleaned = content
            .replace("<|im_end|>", "")
            .replace("<|im_start|>", "")
            .trim()
            .to_string();

        // ⚠️ **语言前缀**（language <NAME>）—— 名字在行尾或 <asr_text> 之前。
        let (language, rest) = match cleaned.strip_prefix("language ") {
            Some(rest) => {
                let (name, after) = match rest.split_once('\n') {
                    Some((name, after)) => (name.trim(), after),
                    None => match rest.split_once("<asr_text>") {
                        Some((name, after)) => (name.trim(), after),
                        None => (rest.trim(), ""),
                    },
                };
                if name.is_empty() {
                    (None, rest)
                } else {
                    (Some(name.to_string()), after)
                }
            }
            None => (None, cleaned.as_str()),
        };

        // ⚠️ **正文**：有 <asr_text> 就取它后面那段；没有 ⇒ ⇒ 就是全部。
        let text = match rest.split_once("<asr_text>") {
            Some((_, after)) => after,
            None => rest,
        };
        (language, text.trim().to_string())
    }

    /// ⚠️ **音频规范化**（纯函数，零 env 读取）——
    /// 返回 **（规范化后的字节，可能的时长秒）**。
    ///
    /// ⚠️ **口径**（三档，逐档有理由）：
    ///   ❶ 已经是 16 kHz / 16 bit 的 WAV ⇒ ⇒ **原样保留**（不重编码 ⇒ ⇒
    ///      字节级一致 ⇒ ⇒ 与上游 oracle 吃的是同一份 PCM）；
    ///   ❷ 有 asr-audio 档 ⇒ ⇒ 解码 ＋ 重采样 + **重编码**成 16 kHz
    ///      单声道 PCM16（Qwen3-ASR 的音频塔吃 16 kHz）；
    ///   ❸ 解不开 ⇒ ⇒ **原样**交给 mtmd（它按 magic bytes 认 wav/mp3/flac）
    ///      ⇒ ⇒ **不猜、不报错**。
    pub fn normalize_audio(bytes: &[u8]) -> (Vec<u8>, Option<f32>) {
        // ❶ 已经是 16 kHz / 16 bit 的 WAV ⇒ ⇒ 原样。
        if let Ok((samples, rate)) = super::wav::decode_wav(bytes) {
            let secs = if rate > 0 {
                Some(samples.len() as f32 / rate as f32)
            } else {
                None
            };
            return (bytes.to_vec(), secs);
        }
        // ❷ 有 asr-audio ⇒ ⇒ 解码 ＋ 重采样 ⇒ ⇒ 重编码。
        #[cfg(feature = "asr-audio")]
        {
            if let Ok((samples, rate)) = crate::asr::audio::decode_to_pcm16k_mono(bytes) {
                // ⚠️⚠️ **契约那一格**（2026-12-07 实测踩到过）：
                // `decode_to_pcm16k_mono` 报出来的采样率**永远是 16 kHz**
                // —— 它**不是**源采样率。旧实现报的是**源**采样率 ⇒ ⇒ 于是
                // 这个 WAV 头里写着 44.1 kHz、装的却是 16 kHz 的样本 ⇒ ⇒
                // 播放快 2.76 倍 ⇒ ⇒ 转写**长得像成功、内容全错**。
                //
                // ⇒ ⇒ 契约被破时**不猜**：**不规范化**，把原始字节交给 mtmd
                // （它自己会重采样 —— 2026-12-07 实测：44.1／48 kHz 进去，
                // 出来的音频分片数与 16 kHz 一致）⇒ ⇒ 宁可「宽」，不可「错」。
                if rate == crate::asr::audio::TARGET_SAMPLE_RATE {
                    let secs = Some(samples.len() as f32 / rate as f32);
                    return (encode_wav_pcm16_mono(&samples, rate), secs);
                }
            }
        }
        // ❸ 原样。
        (bytes.to_vec(), None)
    }

    /// 按 magic bytes 猜音频 MIME（只是给错误信息用的提示，mtmd 自己会认）。
    fn sniff_audio_mime(bytes: &[u8]) -> &'static str {
        if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
            "audio/wav"
        } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
            // ⚠️ MP4 家族（m4a／aac）：**本腿不支持**（解码器没有 aac／mp4
            // feature）⇒ ⇒ 它会一路走到 mtmd ⇒ ⇒ mtmd 也解不了 ⇒ ⇒ 响亮失败
            // ⇒ ⇒ 但**错误信息里要报对 MIME**（不然读的人会以为是 wav 坏了）。
            "audio/mp4"
        } else if bytes.len() >= 4 && &bytes[0..4] == b"fLaC" {
            "audio/flac"
        } else if bytes.len() >= 3 && &bytes[0..3] == b"ID3" {
            "audio/mpeg"
        } else {
            "audio/wav"
        }
    }
}

/// **16 kHz 单声道 PCM16 的 WAV 封装**（44 字节头 ＋ 数据）—— 纯函数。
///
/// ⚠️ **只在「有 asr-audio 档」或「跑判据」时存在** —— 否则它没人用
/// （那一档把音频规范化成 16 kHz PCM16 要它）⇒ ⇒ 别让它在默认档里
/// 变成一条「死代码」警告。
#[cfg(any(feature = "asr-audio", test))]
fn encode_wav_pcm16_mono(samples: &[f32], rate: u32) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let mut out: Vec<u8> = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32 + data_len as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM 头长度
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // 单声道
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes()); // 字节率
    out.extend_from_slice(&2u16.to_le_bytes()); // 块对齐
    out.extend_from_slice(&16u16.to_le_bytes()); // 位深
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let v = (clamped * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[async_trait]
impl AsrRuntime for LlamaCppAsrRuntime {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn AsrRuntime>> {
        Self::load_with_roots(model, device, &[]).await
    }

    /// ⚠️ **按【注册面用的那份根】解析权重**（刀 16 续同源，2026-11-26）——
    /// 与 candle／sherpa／tract 三条腿**同一口径**（四条腿不许各说各话）。
    async fn load_with_roots(
        model: &str,
        device: &DeviceSelection,
        roots: &[PathBuf],
    ) -> ChatResult<Box<dyn AsrRuntime>> {
        // ❶ 模型目录（<root>/asr/<model_id>，显式 env 覆盖仍然优先）。
        let dir = crate::asr::resolve_asr_model_dir_with_override_in(roots, model).map_err(|e| {
            NeuronError::not_initialized(format!(
                "LlamaCppAsrRuntime: {e}; set NEURON_ASR_MODEL_PATH to the directory \
                 holding the Qwen3-ASR GGUF pair, or place the pair under \
                 <model-root>/asr/{model}/"
            ))
        })?;

        // ❷ **成对** GGUF（文本 ＋ 投影器）—— 缺任何一半都响亮失败。
        let pair = crate::asr::resolve_asr_gguf_pair(&dir)
            .map_err(|e| NeuronError::not_initialized(format!("LlamaCppAsrRuntime: {e}")))?;

        // ❸ 装载 llama.cpp 那条腿（投影器由它自己的约定发现：
        //    <text-gguf-dir>/mmproj-*.gguf ⇒ ⇒ 与我们解析出来的那一份同址）。
        let runtime = LlamaCppLlmRuntime::load(&pair.text.to_string_lossy(), device).await?;

        // ❹ **读回投影器的能力**（不猜）—— 只有「音频投影器」才认 Qwen3-ASR；
        //    装上了 vision 投影器 ≠ 认音频 ⇒ ⇒ 那一条必须**报错**（而不是
        //    每次请求都失败）。
        if !runtime.supports_audio() {
            return Err(NeuronError::not_initialized(format!(
                "LlamaCppAsrRuntime: the projector next to {} reports no audio support \
                 — Qwen3-ASR needs llama.cpp's audio projector (PROJECTOR_TYPE_QWEN3A)",
                pair.text.display()
            )));
        }

        Ok(Box::new(Self {
            runtime,
            model_id: model.to_string(),
        }))
    }

    async fn transcribe(&self, audio: &[u8], lang: Option<&str>) -> ChatResult<Transcription> {
        // ⚠️ **语言提示这一格本腿不接**（见模块文档）—— 不猜上游的口径。
        let _ = lang;
        if audio.is_empty() {
            return Err(NeuronError::invalid_input("empty audio"));
        }

        let (bytes, duration_secs) = Self::normalize_audio(audio);
        let mime = Self::sniff_audio_mime(&bytes);

        // ⚠️⚠️ **提示词只有「一个媒体标记」** —— 别的都由 GGUF 自带的模板渲染。
        let marker = llama_cpp_2::mtmd::mtmd_default_marker();
        let req = ChatRequest {
            model: self.model_id.clone(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: marker.to_string(),
                reasoning_content: None,
            }],
            // ⚠️ 贪心（temperature 0）—— 转写这一格要**可复现**。
            temperature: Some(0.0),
            max_tokens: Some(512),
            top_p: None,
            top_k: None,
            stream: false,
            stop: None,
        };

        let media = vec![MediaAttachment {
            bytes,
            mime_type: mime.to_string(),
            detail: None,
        }];

        let response = self.runtime.chat_with_media(req, media).await?;
        let content = response
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default();
        let (language, text) = Self::parse_reply(&content);

        Ok(Transcription {
            text,
            language,
            duration_secs,
        })
    }

    fn name(&self) -> &str {
        "qwen3-asr"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **回包解析**（纯逻辑）—— 上游 transformers 基准里的**逐字**形状。
    #[test]
    fn the_upstream_reply_shape_is_parsed_into_language_and_text() {
        let raw = "language English<asr_text>The tribal chief then called for the boy \
and presented him with fifty pieces of gold.<|im_end|>";
        let (lang, text) = LlamaCppAsrRuntime::parse_reply(raw);
        assert_eq!(lang.as_deref(), Some("English"));
        assert_eq!(
            text,
            "The tribal chief then called for the boy and presented him with fifty pieces of gold."
        );
    }

    /// ⚠️ **中文那一格**（同一形状，语种不同）。
    #[test]
    fn the_chinese_reply_shape_is_parsed_too() {
        let raw = "language Chinese<asr_text>開放時間：早上九點至下午五點。<|im_end|>";
        let (lang, text) = LlamaCppAsrRuntime::parse_reply(raw);
        assert_eq!(lang.as_deref(), Some("Chinese"));
        assert_eq!(text, "開放時間：早上九點至下午五點。");
    }

    /// ⚠️ **语种与正文分行**（另一种形状）—— 不许只认「同一行」。
    #[test]
    fn a_language_on_its_own_line_is_still_parsed() {
        let raw = "language English\n<asr_text>hello there";
        let (lang, text) = LlamaCppAsrRuntime::parse_reply(raw);
        assert_eq!(lang.as_deref(), Some("English"));
        assert_eq!(text, "hello there");
    }

    /// ⚠️ **没有语种前缀** ⇒ ⇒ 语种是「没说」（不是「空串」），正文全留。
    #[test]
    fn a_reply_without_a_language_prefix_keeps_the_whole_text() {
        let (lang, text) = LlamaCppAsrRuntime::parse_reply("  just text here  ");
        assert_eq!(lang, None);
        assert_eq!(text, "just text here");
    }

    /// ⚠️ **WAV 封装是自洽的**（写进去再读回来）—— 规范化那一格不许写出
    /// 一个自家都读不回来的 WAV。
    #[test]
    fn the_pcm16_mono_wav_round_trips_through_neurons_own_decoder() {
        let samples: Vec<f32> = (0..1600).map(|i| (i as f32 / 1600.0) * 2.0 - 1.0).collect();
        let wav = encode_wav_pcm16_mono(&samples, 16000);
        let (decoded, rate) = super::super::wav::decode_wav(&wav).expect("decode our own wav");
        assert_eq!(rate, 16000);
        assert_eq!(decoded.len(), samples.len());
        for (a, b) in decoded.iter().zip(samples.iter()) {
            assert!((a - b).abs() < 1e-4, "{a} vs {b}");
        }
    }
}
