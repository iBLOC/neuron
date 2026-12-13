//! ACE-Step v1 3.5B 的 candle 端到端管线。
//!
//! 上游逐字来源：acestep/pipeline_ace_step.py（ACEStepPipeline）。
//!
//! ## 采样循环的口径（逐条对着上游）
//!   * frame_length = int(duration * 44100 / 512 / 8)
//!   * 初始 latents = randn([B, 8, 16, frame_length])
//!   * FlowMatchEulerDiscreteScheduler(num_train_timesteps=1000, shift=3.0)
//!   * guidance 区间：start_idx = int(N*(1-gi)/2)、end_idx = int(N*(gi/2+0.5))
//!     ⇒ N=8、gi=0.5 ⇒ 区间是 [2, 6)
//!   * 区间内做 CFG（apg），区间外只跑条件腿
//!   * use_erg_lyric：null 腿的歌词 Conformer 第 4/5 层 q 输出乘 0.01
//!   * use_erg_diffusion：null 腿的 transformer_blocks[15..20] 的
//!     attn.to_q 与 cross_attn.to_q 输出乘 0.01

pub mod config;
pub mod dcae;
pub mod dit;
pub mod lyrics;
pub mod ops;
pub mod scheduler;
pub mod text;
pub mod vocoder;
pub mod wav;
pub mod weights;

use candle::{DType, Device, Result, Tensor};

use self::config::{DitConfig, DcaeConfig, VocoderConfig};
use self::dcae::DcaeDecoder;
use self::dit::AceStepDiT;
use self::scheduler::{apg_forward, apg_forward_peek, omega_shift, FlowMatchSampler, MomentumBuffer};
use self::text::{umt5_with_null_temperature, PromptTokenizer, Umt5Encoder, Umt5Config};
use self::vocoder::Vocoder;
use self::weights::Weights;

/// 上游的默认采样参数
#[derive(Debug, Clone)]
pub struct GenerateParams {
    pub prompt: String,
    pub lyrics: String,
    pub duration: f64,
    pub infer_steps: usize,
    pub guidance_scale: f64,
    pub omega_scale: f64,
    pub cfg_type: String,
    pub guidance_interval: f64,
    pub guidance_interval_decay: f64,
    pub min_guidance_scale: f64,
    pub use_erg_lyric: bool,
    pub use_erg_diffusion: bool,
    pub seed: u64,
    /// 采样器（统一采样器层的那一份）。默认 Euler —— 与本刀之前的行为一致。
    pub sampler: crate::sampler::SamplerKind,
}

impl Default for GenerateParams {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            lyrics: String::new(),
            duration: 10.0,
            infer_steps: 8,
            guidance_scale: 15.0,
            omega_scale: 10.0,
            cfg_type: "apg".to_string(),
            guidance_interval: 0.5,
            guidance_interval_decay: 0.0,
            min_guidance_scale: 3.0,
            use_erg_lyric: true,
            use_erg_diffusion: true,
            seed: 42,
            sampler: crate::sampler::SamplerKind::Euler,
        }
    }
}

/// 每一步的**逐张量轨迹**（对账用；与官方参照逐步逐点比）
#[derive(Debug)]
pub struct StepTrace {
    pub index: usize,
    pub timestep: f64,
    pub guided: bool,
    pub latents_in: Tensor,
    pub noise_pred_cond: Option<Tensor>,
    pub noise_pred_uncond: Option<Tensor>,
    pub noise_pred_final: Tensor,
    pub latents_out: Tensor,
}

/// 每一步的耗时（毫秒）
#[derive(Debug, Clone, Default)]
pub struct StepTiming {
    pub index: usize,
    pub timestep: f64,
    pub guided: bool,
    pub cond_ms: f64,
    pub uncond_ms: f64,
    pub step_ms: f64,
}

/// 编码段的**外部覆盖**（对账二分用）。
///
/// 官方参照把 encoder_hidden_states / encoder_hidden_mask 落盘了
/// ⇒ ⇒ 把它喂回被测侧，就能把「编码段（UMT5 ＋ 歌词 Conformer ＋ 投影）」
/// 与「DiT 主干」这两段拆开逐点对账。
#[derive(Debug, Clone)]
pub struct EncodeOverride {
    pub hidden: Tensor,
    pub mask: Tensor,
}

/// 一次生成的产物
#[derive(Debug)]
pub struct GenerateOutput {
    /// 音频 [B, 2, T]（F32，44100 Hz）
    pub audio: Tensor,
    pub sample_rate: usize,
    /// 最终 latents [B, 8, 16, T]
    pub latents: Tensor,
    /// DCAE 解出的 mel [B, 2, 128, T*8]
    pub mel: Tensor,
    pub steps: Vec<StepTiming>,
    /// **采样循环**（扩散步）的墙钟毫秒 —— 只含 DiT 的那几步，
    /// 不含文本塔 / DCAE / 声码器。
    ///
    /// ⚠ 这是采样器横评唯一可比的耗时口径（端到端耗时里文本塔与声码器
    /// 是**常数**，会把采样器之间的差距稀释掉）。
    pub diffusion_ms: f64,
    /// 逐步轨迹（对账用）
    pub traces: Vec<StepTrace>,
    pub lyric_token_count: usize,
    pub text_token_count: usize,
    /// UMT5 文本塔输出 [B, T, 768]（对账二分用）
    pub text_emb: Tensor,
    /// null 腿的 UMT5 输出 [B, T, 768]
    pub text_emb_null: Tensor,
    /// 条件腿的 encoder_hidden_states [B, Se, C]
    pub encoder_hidden_states: Tensor,
    /// 条件腿的 encoder_hidden_mask [B, Se]
    pub encoder_hidden_mask: Tensor,
    /// null 腿的 encoder_hidden_states [B, Se, C]
    pub encoder_hidden_states_null: Tensor,
}

pub struct AceStepPipeline {
    dit: AceStepDiT,
    text: Umt5Encoder,
    text_null: Umt5Encoder,
    dcae: DcaeDecoder,
    vocoder: Vocoder,
    tokenizer: PromptTokenizer,
    device: Device,
}

impl AceStepPipeline {
    /// 权重目录里应有四个文件：ace_step_transformer / music_dcae_f8c8 /
    /// music_vocoder / umt5-base 的 safetensors。
    pub fn load(dir: &std::path::Path, device: Device) -> Result<Self> {
        let files: Vec<std::path::PathBuf> = vec![
            dir.join("ace_step_transformer.safetensors"),
            dir.join("music_dcae_f8c8.safetensors"),
            dir.join("music_vocoder.safetensors"),
            dir.join("umt5-base.safetensors"),
        ];
        for f in &files {
            if !f.exists() {
                return Err(candle::Error::Msg(format!("缺权重文件 {}", f.display())));
            }
        }
        // SAFETY: memmap 的安全性继承自 memmap2::MmapOptions::map
        let w = unsafe { Weights::load(&files, device.clone())? };
        let dit_cfg: DitConfig = read_json(&dir.join("ace_step_transformer.config.json"))?;
        let dcae_cfg: DcaeConfig = read_json(&dir.join("music_dcae_f8c8.config.json"))?;
        let voc_cfg: VocoderConfig = read_json(&dir.join("music_vocoder.config.json"))?;

        let dit = AceStepDiT::new(w.clone(), dit_cfg)?;
        let text = Umt5Encoder::new(w.clone(), Umt5Config::default())?;
        let text_null = Umt5Encoder::new(
            umt5_with_null_temperature(w.clone(), 0.01, &[8, 9])?,
            Umt5Config::default(),
        )?;
        let dcae = DcaeDecoder::new(w.clone(), dcae_cfg)?;
        let vocoder = Vocoder::new(w, voc_cfg)?;
        let tokenizer = PromptTokenizer::from_file(&dir.join("umt5-base.tokenizer.json"))?;
        Ok(Self { dit, text, text_null, dcae, vocoder, tokenizer, device })
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    /// 声码器骨干的输出（对账用：逐段对账声码器）。
    ///
    /// 上游是**逐声道**过声码器 ⇒ ⇒ 这里也取**第 0 声道**那一路。
    pub fn vocoder_backbone(&self, mel: &Tensor) -> Result<Tensor> {
        let x = mel.narrow(1, 0, 1)?.squeeze(1)?; // [B, n_mels, T]
        self.vocoder.backbone(&x)
    }

    /// 端到端：文本 ＋ 歌词 ⇒ 音频
    pub fn generate(&self, p: &GenerateParams) -> Result<GenerateOutput> {
        self.generate_with_latents(p, None, None)
    }

    /// 与上面相同，但可以用外部给定的初始 latents（对账时用参照的同一份噪声）
    /// 与外部给定的编码段（对账二分用）。
    pub fn generate_with_latents(
        &self,
        p: &GenerateParams,
        init_latents: Option<&Tensor>,
        enc_override: Option<&EncodeOverride>,
    ) -> Result<GenerateOutput> {
        let dev = self.device.clone();

        // ---- 文本塔
        let text_ids = self.tokenizer.encode(&p.prompt, 256)?;
        let text_emb = self.text.forward(&text_ids)?.unsqueeze(0)?; // [1, L, 768]
        let text_len = text_ids.len();
        let text_mask = Tensor::ones((1, text_len), DType::U32, &dev)?;

        // ---- 歌词
        let lines: Vec<&str> = p.lyrics.split('\n').collect();
        let lyric_ids = lyrics::tokenize_lyrics(&lines)?;
        let lyric_len = lyric_ids.len();
        let lyric_mask = Tensor::ones((1, lyric_len), DType::U32, &dev)?;

        // ---- 编码（条件腿 ＋ null 腿）
        let speaker = Tensor::zeros((1, 512), DType::F32, &dev)?;
        let (enc, enc_mask) = self.dit.encode(
            &text_emb,
            &text_mask,
            &speaker,
            &lyric_ids,
            &lyric_mask,
            false,
        )?;
        let text_emb_null = if p.use_erg_lyric {
            self.text_null.forward(&text_ids)?.unsqueeze(0)?
        } else {
            Tensor::zeros((1, text_len, 768), DType::F32, &dev)?
        };
        let (enc_null, enc_mask_null) = if p.use_erg_lyric {
            let null_emb = text_emb_null.clone();
            self.dit.encode(
                &null_emb,
                &text_mask,
                &speaker,
                &lyric_ids,
                &lyric_mask,
                true,
            )?
        } else {
            let zero_ids: Vec<u32> = lyric_ids.iter().map(|_| 0u32).collect();
            let zero_emb = Tensor::zeros((1, text_len, 768), DType::F32, &dev)?;
            self.dit
                .encode(&zero_emb, &text_mask, &speaker, &zero_ids, &lyric_mask, false)?
        };

        // ---- 采样
        //
        // ⚠️ 对账二分：若给了外部编码段 ⇒ ⇒ 覆盖条件腿的 encoder 状态
        // ⇒ ⇒ 偏差就只可能来自 DiT 主干（编码段不再是变量）。
        let (enc_used, enc_mask_used) = match enc_override {
            Some(o) => (o.hidden.clone(), o.mask.clone()),
            None => (enc.clone(), enc_mask.clone()),
        };
        let frame_length = (p.duration * 44100.0 / 512.0 / 8.0) as usize;
        let mut scheduler = FlowMatchSampler::with_sampler(p.sampler, p.infer_steps, 3.0, 1000.0)?;
        let mut latents = match init_latents {
            Some(t) => t.clone(),
            None => randn_like(&[1, 8, 16, frame_length], p.seed, &dev)?,
        };
        let attn_mask = Tensor::ones((1, frame_length), DType::F32, &dev)?;
        let n = p.infer_steps;
        let start_idx = (n as f64 * ((1.0 - p.guidance_interval) / 2.0)) as usize;
        let end_idx = (n as f64 * (p.guidance_interval / 2.0 + 0.5)) as usize;
        let do_cfg = !(p.guidance_scale == 0.0 || p.guidance_scale == 1.0);
        let mut momentum = MomentumBuffer::new();
        let mut timings: Vec<StepTiming> = Vec::with_capacity(n);
        let mut traces: Vec<StepTrace> = Vec::with_capacity(n);

        let diffusion_t0 = std::time::Instant::now();
        for i in 0..n {
            // 积分计划由**统一采样器层**给出：计划说清这一步要几次模型求值、
            // 在哪些时间点求值、结果怎么合成。Euler 是 1 次，Heun / Midpoint 是 2 次。
            let plan = scheduler.plan(i);
            let t = scheduler.timesteps[i];
            let guided = start_idx <= i && i < end_idx && do_cfg;
            let mut timing = StepTiming { index: i, timestep: t, guided, ..Default::default() };
            let t0 = std::time::Instant::now();
            let latents_in = latents.clone();
            let mut trace_cond: Option<Tensor> = None;
            let mut trace_uncond: Option<Tensor> = None;
            let mut trace_final: Option<Tensor> = None;
            let mut outputs: Vec<Tensor> = Vec::with_capacity(plan.nfe());
            let mut out_dtype = DType::F32;
            for (k, &t_eval) in plan.eval_times.iter().enumerate() {
                // 校正器（Heun / Midpoint）的第二次求值在**预测态**上做。
                let state = if k == 0 {
                    latents.clone()
                } else {
                    match plan.intermediate {
                        crate::sampler::Intermediate::EulerPredictor { coeff } => {
                            crate::sampler::candle::predictor_state(&latents, &outputs[0], coeff)?
                        }
                        crate::sampler::Intermediate::None => latents.clone(),
                    }
                };
                let ts = Tensor::new(&[t_eval as f32], &dev)?;
                let c0 = std::time::Instant::now();
                let cond = self.dit.decode(
                    &state,
                    &enc_used,
                    &enc_mask_used,
                    &ts,
                    Some(&attn_mask),
                    frame_length,
                    false,
                )?;
                if k == 0 {
                    timing.cond_ms = c0.elapsed().as_secs_f64() * 1000.0;
                }
                trace_cond = Some(cond.clone());
                let noise_pred = if guided {
                    let u0 = std::time::Instant::now();
                    let uncond = self.dit.decode(
                        &state,
                        &enc_null,
                        &enc_mask_null,
                        &ts,
                        Some(&attn_mask),
                        frame_length,
                        p.use_erg_diffusion,
                    )?;
                    if k == 0 {
                        timing.uncond_ms = u0.elapsed().as_secs_f64() * 1000.0;
                    }
                    trace_uncond = Some(uncond.clone());
                    match p.cfg_type.as_str() {
                        "apg" => {
                            if k == 0 {
                                apg_forward(
                                    &cond,
                                    &uncond,
                                    p.guidance_scale,
                                    &mut momentum,
                                    2.5,
                                )?
                            } else {
                                // 校正器：**同一份**动量，不推进 —— 否则一步之内
                                // 动量会被推进两次，APG 的语义就变了。
                                apg_forward_peek(
                                    &cond,
                                    &uncond,
                                    p.guidance_scale,
                                    &momentum,
                                    2.5,
                                )?
                            }
                        }
                        "cfg" => self::scheduler::cfg_forward(&cond, &uncond, p.guidance_scale)?,
                        other => {
                            return Err(candle::Error::Msg(format!("未支持的 cfg_type {other}")))
                        }
                    }
                } else {
                    // ⚠️ 非 guided 步也要落 cond：官方参照在**所有**步都落
                    // noise_pred_cond ⇒ ⇒ 被测侧不落 ⇒ ⇒ 对账闸会判「缺项」而不是「判红」。
                    cond
                };
                out_dtype = noise_pred.dtype();
                if k == 0 {
                    trace_final = Some(noise_pred.clone());
                }
                // 上游的 omega 均值平移（现在在**速度**上做，见 omega_shift 的注释）
                outputs.push(omega_shift(&noise_pred, p.omega_scale)?);
            }
            let s0 = std::time::Instant::now();
            latents = scheduler.apply(&latents, &outputs)?.to_dtype(out_dtype)?;
            timing.step_ms = s0.elapsed().as_secs_f64() * 1000.0;
            timings.push(timing);
            traces.push(StepTrace {
                index: i,
                timestep: t,
                guided,
                latents_in,
                noise_pred_cond: trace_cond,
                noise_pred_uncond: trace_uncond,
                noise_pred_final: trace_final.unwrap_or_else(|| outputs[0].clone()),
                latents_out: latents.clone(),
            });
        }

        // 采样循环的墙钟（不含文本塔 / DCAE / 声码器）
        let diffusion_ms = diffusion_t0.elapsed().as_secs_f64() * 1000.0;

        // ---- 解码成音频
        let mel = self.dcae.decode(&latents)?;
        let audio = self.vocoder.synthesize(&mel)?;

        Ok(GenerateOutput {
            audio,
            sample_rate: 44100,
            latents,
            mel,
            steps: timings,
            diffusion_ms,
            traces,
            lyric_token_count: lyric_len,
            text_token_count: text_len,
            text_emb,
            text_emb_null,
            encoder_hidden_states: enc,
            encoder_hidden_mask: enc_mask,
            encoder_hidden_states_null: enc_null,
        })
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Result<T> {
    let data = std::fs::read(path)
        .map_err(|e| candle::Error::Msg(format!("读配置失败 {}: {e}", path.display())))?;
    serde_json::from_slice(&data)
        .map_err(|e| candle::Error::Msg(format!("解析配置失败 {}: {e}", path.display())))
}

/// 标准正态采样（Box-Muller ＋ xoshiro256**）
///
/// ⚠️ 与 torch 的 randn **不是同一条随机流** ⇒ 与官方参照不可逐位对齐。
/// 对账时用外部给定的初始 latents（参照那份噪声）⇒ 口径一致。
pub fn randn_like(shape: &[usize], seed: u64, dev: &Device) -> Result<Tensor> {
    let n: usize = shape.iter().product();
    let mut rng = Xoshiro256::seed(seed);
    let mut data = vec![0f32; n];
    let mut i = 0;
    while i < n {
        let u1 = rng.next_f64();
        let u2 = rng.next_f64();
        let r = (-2.0 * u1.ln()).sqrt();
        let theta = 2.0 * std::f64::consts::PI * u2;
        data[i] = (r * theta.cos()) as f32;
        if i + 1 < n {
            data[i + 1] = (r * theta.sin()) as f32;
        }
        i += 2;
    }
    Tensor::new(data.as_slice(), dev)?.reshape(shape)
}

struct Xoshiro256 {
    s: [u64; 4],
}

impl Xoshiro256 {
    fn seed(seed: u64) -> Self {
        // splitmix64 展开
        let mut z = seed.wrapping_add(0x9E3779B97F4A7C15);
        let mut next = || {
            z = z.wrapping_add(0x9E3779B97F4A7C15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
            x ^ (x >> 31)
        };
        Self { s: [next(), next(), next(), next()] }
    }

    fn next_u64(&mut self) -> u64 {
        let result = self.s[1]
            .wrapping_mul(5)
            .rotate_left(7)
            .wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    fn next_f64(&mut self) -> f64 {
        // [0,1)
        ((self.next_u64() >> 11) as f64) * (1.0 / (1u64 << 53) as f64)
    }
}
