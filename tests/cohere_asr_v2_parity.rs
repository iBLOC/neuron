//! Cohere ASR v2（Transcribe 2 / Transcribe 2 Nano）—— **neuron's candle 腿
//! 与上游 transformers 逐层对照**。
//!
//! # 这一条测试钉的是什么
//!
//! 这一族是 **编码器-解码器**（FastConformer 编码器 ＋ GQA 解码器）⇒ ⇒ 仓内
//! 重写了**特征提取／编码器／解码器／贪心解码**四段 ⇒ ⇒ 「出文本了」**不等于**
//! 「算得对」⇒ ⇒ 必须有**上游逐层基准**来对照。
//!
//! ⚠️ **基准从哪来**：父仓 shadow/fixtures/ 下的两份夹具：
//!   ❶ `neuron-cohere-asr-v2-upstream-golden.json` —— 上游 transformers 5.27.0 ／
//!      torch 2.11 ／ fp32 ／ CUDA 生成的**整句文本 ＋ 编码器输出 ＋ 提示 token**；
//!   ❷ `neuron-cohere-asr-v2-dither-probe.json` —— 上游特征提取器的 **dither
//!      开/关** 两版 **原始 log-mel ＋ 归一化值 ＋ 逐 bin 的 std**
//!      （生成器：shadow/scripts/probe-cohere-asr-v2-dither.py ⇒ ⇒ 那一支里
//!      「复刻上游」的代码与**真正的 processor 输出逐字相同**（自检差 ＝ 0））。
//!
//! # 为什么是**逐层**而不只是「整句一样」
//!
//! ⚠️ **整句一样可能是巧合**：两套实现都可能读对了音频、都解出了同一句话，
//! 但中间的数值已经偏了 ⇒ ⇒ 只比文本 ⇒ ⇒ 中间那一层错了也看不见。
//! ⇒ ⇒ 这里比五层：
//!   ❶ **原始 log-mel**（归一化之前）：逐点 ⇒ ⇒ **紧**（实测与上游差 1.1e-6）；
//!   ❷ **归一化后的特征**：逐点 ⇒ ⇒ 容差按「std + 1e-5」放大（见下面那一节）；
//!   ❸ **编码器输出**（投影之前）：形状 ＋ 前 8 个值；
//!   ❹ **提示 token**：逐个全等；
//!   ❺ **整句文本**：词级**严格**全等。
//!
//! # ⚠️ **为什么归一化那一层要「放大容差」（这一条最容易被忽略）
//!
//! 近静音的 mel bin（低频那几个）的功率只有 ~1e-13 —— 比对数地板 2**-24 还低
//! **五个数量级** ⇒ ⇒ 归一化时该 bin 的 **std 只剩浮点舍入噪声**（~1e-6）
//! ⇒ ⇒ 除以 (std + 1e-5) 把它**放大两个数量级** ⇒ ⇒ **归一化后的低频 bin
//! 是噪声，不是信号**（换台机器、换个后端，值就变）⇒ ⇒ 拿它当判据 ＝
//! **比噪声**。
//!
//! ⇒ ⇒ 所以容差写成：
//!
//!     |我们 − 上游| ≤ NORM_TOL_ABS + RAW_TOL / (std_bin + 1e-5)
//!
//! （std_bin ＝ 上游那一 bin 的 std）⇒ ⇒ 稳的 bin 卡 NORM_TOL_ABS；
//! ⇒ ⇒ 噪声 bin 自动放宽 ⇒ ⇒ **既不放过真错，也不跟噪声较劲**。
//!
//! # 口径：文本**词级严格全等**（差一个词就红）
//!
//! ⚠️ Whisper 那族的宽松口径（允许差 1 个词）**不搬到这里** —— 那是两套
//! transformers 实现的**解码口径差**；而这里两边的**贪心解码口径逐字相同**
//! ⇒ ⇒ 差一个词就是**算错了** ⇒ ⇒ 判据必须**严格**。
//!
//! # dither：上游默认 1e-5，Rust 侧**关掉**
//!
//! 上游那份 dither 是「种子＝有效采样数」的确定性噪声，但它来自 torch 的
//! **CPU/GPU RNG**（libstdc++ 与 MSVC 的正态分布实现不同 ⇒ ⇒ **跨平台不可
//! 逐字复刻**）⇒ ⇒ Rust 侧置 0 ⇒ ⇒ 偏差**已量出来**（上游探针：原始 log-mel
//! 最大差 0.14，均值 0.012）⇒ ⇒ 下面 ❶ 那层比的是 **dither 关掉**的那一份，
//! ❸⑤ 那层比的是 **dither 开着**的那一份（编码器与整句都不受这点噪声影响）。
//!
//! # 跑法
//!
//!     cargo test --offline --features candle --test cohere_asr_v2_parity -- --ignored --nocapture
//!
//! ⚠️ 需要本机 ~/.neuron/models/asr/cohere-transcribe-2.0-nano 有真权重，
//! 以及 ~/.neuron/models/asr/sensevoice-small/{en,zh}.wav 样例音频。
//! 没有 ⇒ ⇒ **skip**（CI 上必须显示 ignored 而不是 passed）。

use std::path::PathBuf;

use neuron_lib::asr::cohere_asr_v2::{build_prompt, CohereAsrV2Config};
use neuron_lib::asr::cohere_frontend::{extract_log_mel, NUM_MEL_BINS};
use neuron_lib::asr::cohere_model::CohereAsrV2Model;
use neuron_lib::asr::wav::decode_wav;

use candle::{Device, Tensor};
use tokenizers::Tokenizer;

/// **原始 log-mel 的容差**（绝对值）。
///
/// ⚠️ **为什么不是 0**：上游默认加 **dither ＝ 1e-5** 的确定性噪声，而那个
/// 噪声来自 torch 的 RNG（libstdc++ 与 MSVC 的正态分布实现不同 ⇒ ⇒
/// **不可逐字复刻**）⇒ ⇒ Rust 侧把 dither **关掉** ⇒ ⇒ 与上游之间必然有
/// 一点点波形级扰动 ⇒ ⇒ 但这一层是**稳定**的那一层（实测差 1.1e-6）⇒ ⇒
/// 这里留 1e-3（**比实测大三个数量级**）⇒ ⇒ 而真正的错误（mel 滤波器组算错／
/// 窗的 periodic 反了／预加重系数错／帧移错）会**远超**这个量级 ⇒ ⇒ 判据
/// 仍然**有牙**。
const RAW_TOL: f32 = 1e-3;

/// **归一化那一层的绝对容差**（稳的 bin）。
///
/// ⚠️ 为什么这一层要另算容差：见文件头「为什么归一化那一层要放大容差」。
const NORM_TOL_ABS: f32 = 5e-2;

/// **编码器输出的容差**（绝对值，对前 8 个值）。
///
/// ⚠️ **为什么比原始特征松**：编码器有 24 层 ⇒ ⇒ 前端那点扰动会逐层放大
/// ⇒ ⇒ 实测偏差比特征大一个量级 ⇒ ⇒ 这里留 5e-2（**仍比「算错」小两个量级**）。
const ENC_TOL: f32 = 5e-2;

fn home() -> Option<PathBuf> {
    std::env::var("USERPROFILE")
        .ok()
        .map(PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().map(PathBuf::from))
}

/// **找夹具目录** —— 运行时探测（**不**用 include_str!）。
///
/// ⚠️ **为什么不用 include_str!**：仓的布局有两种（本机：neuron 在
/// shadow/.local/neuron；规范布局：neuron 与 shadow 平级）⇒ ⇒ 编译期的
/// 相对路径会**钉死其中一种**⇒ ⇒ 另一种布局直接**编不过**⇒ ⇒ 这里运行时
/// 探测 ⇒ ⇒ 两种布局都能跑。
fn fixtures_dir() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("NEURON_COHERE_ASR_GOLDEN_DIR") {
        candidates.push(PathBuf::from(dir));
    }
    // 规范布局：neuron 与 shadow **平级**（iBLOC/neuron ＋ iBLOC/shadow）
    candidates.push(manifest.join("../shadow/fixtures"));
    // 本机布局：neuron 在 shadow/.local/neuron（junction）
    candidates.push(manifest.join("../../fixtures"));
    candidates.push(manifest.join("../../shadow/fixtures"));
    candidates.push(manifest.join("../fixtures"));
    for dir in candidates {
        if dir.join("neuron-cohere-asr-v2-upstream-golden.json").exists() {
            return dir;
        }
    }
    panic!(
        "找不到上游锚点 neuron-cohere-asr-v2-upstream-golden.json —— \
         它**入仓**了（shadow/fixtures/）⇒ ⇒ 找不到＝检出坏了 ⇒ ⇒ 判红。"
    );
}

fn read_json(path: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("读夹具")).expect("解析夹具")
}

/// **词级对照** —— 返回 (词数, 差异词数, 共同词数)。
fn word_diff(a: &str, b: &str) -> (usize, usize, usize) {
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_lowercase())
            .collect()
    };
    let wa = words(a);
    let wb = words(b);
    let n = wa.len().max(wb.len());
    let mut diff = 0usize;
    let mut same = 0usize;
    for i in 0..n {
        match (wa.get(i), wb.get(i)) {
            (Some(x), Some(y)) if x == y => same += 1,
            _ => diff += 1,
        }
    }
    (n, diff, same)
}

fn json_f64(v: &serde_json::Value, path: &[&str]) -> Vec<f64> {
    let mut cur = v;
    for p in path {
        cur = &cur[p];
    }
    cur.as_array()
        .expect("期望数组")
        .iter()
        .map(|x| x.as_f64().expect("期望数字"))
        .collect()
}

fn json_usize_vec(v: &serde_json::Value, path: &[&str]) -> Vec<usize> {
    let mut cur = v;
    for p in path {
        cur = &cur[p];
    }
    cur.as_array()
        .expect("期望数组")
        .iter()
        .map(|x| x.as_u64().expect("期望整数") as usize)
        .collect()
}

#[test]
#[ignore = "需要本机的 cohere-transcribe-2.0-nano 权重与样例音频（真机级探针）"]
fn cohere_asr_v2_matches_upstream_layer_by_layer() {
    let dir = fixtures_dir();
    let golden = read_json(&dir.join("neuron-cohere-asr-v2-upstream-golden.json"));
    let probe = read_json(&dir.join("neuron-cohere-asr-v2-dither-probe.json"));
    let rows = &golden["models"]["cohere-transcribe-2.0-nano"];

    let model_dir = home()
        .expect("HOME")
        .join(".neuron")
        .join("models")
        .join("asr")
        .join("cohere-transcribe-2.0-nano");
    if !model_dir.join("config.json").exists() {
        eprintln!(
            "skip：本机没有 {}（这一格**没量**⇒ ⇒ 不许当成通过）",
            model_dir.display()
        );
        return;
    }

    // ---- 装载（与运行时**同一套**） ----
    let config: CohereAsrV2Config =
        serde_json::from_str(&std::fs::read_to_string(model_dir.join("config.json")).unwrap())
            .expect("解析 config.json");
    let tokenizer = Tokenizer::from_file(model_dir.join("tokenizer.json")).expect("装载分词器");
    let device = Device::Cpu;
    let vb = unsafe {
        neuron_lib::candle_compat::from_mmaped_safetensors(
            &[model_dir.join("model.safetensors")],
            candle::DType::F32,
            &device,
        )
    }
    .expect("装载权重");
    let model = CohereAsrV2Model::load(&vb, &config.encoder_config, &config.decoder_config)
        .expect("建模型");

    let samples = [("en", "en.wav", "en"), ("zh", "zh.wav", "zh")];
    let sample_root = home()
        .expect("HOME")
        .join(".neuron")
        .join("models")
        .join("asr")
        .join("sensevoice-small");

    let mut failures: Vec<String> = Vec::new();

    for (lang, wav_name, lang_tag) in samples {
        let wav_path = sample_root.join(wav_name);
        if !wav_path.exists() {
            eprintln!("skip：样例音频不在 {}", wav_path.display());
            continue;
        }
        let wav_bytes = std::fs::read(&wav_path).expect("读 wav");
        let (pcm, sample_rate) = decode_wav(&wav_bytes).expect("解 wav");

        // ---- ❶❷ 特征层 ----
        let feats = extract_log_mel(&pcm, sample_rate).expect("特征提取");
        let up_feat = &rows[lang]["feat"];
        let up_shape = json_usize_vec(up_feat, &["shape"]);
        if up_shape != vec![1, feats.frames, NUM_MEL_BINS] {
            failures.push(format!(
                "{lang}: 特征形状不一致 —— 上游 {:?}，我们 [1, {}, {}]",
                up_shape, feats.frames, NUM_MEL_BINS
            ));
        }

        // ❶ **原始 log-mel**（dither 关掉的那一份 ⇒ ⇒ 与我们同口径）
        let up_off = &probe["samples"][lang]["dither_off"];
        let up_raw = &up_off["raw_grid"];
        let up_norm = &up_off["norm_grid"];
        let up_bin_std = json_f64(up_off, &["raw_bin_std"]);
        let mut raw_max_dev = 0f64;
        let mut norm_max_dev = 0f64;
        let mut norm_max_ratio = 0f64;
        for (key, up_v) in up_raw.as_object().expect("期望对象") {
            let mut parts = key.split(':');
            let b: usize = parts.next().unwrap().parse().expect("bin");
            let f: usize = parts.next().unwrap().parse().expect("frame");
            let our_raw = feats.raw_log_mel[f * NUM_MEL_BINS + b] as f64;
            let d = (up_v.as_f64().unwrap() - our_raw).abs();
            raw_max_dev = raw_max_dev.max(d);
            if d > RAW_TOL as f64 {
                failures.push(format!(
                    "{lang}: 原始 log-mel 第 {f} 帧第 {b} bin 偏了 {d:.6}（上游 {:.6}，我们 {our_raw:.6}，容差 {RAW_TOL}）",
                    up_v.as_f64().unwrap()
                ));
            }
            // ❷ 归一化那一层：容差按「std + 1e-5」放大
            let our_norm = feats.features[f * NUM_MEL_BINS + b] as f64;
            let up_n = up_norm[key].as_f64().unwrap();
            let std = up_bin_std[b];
            let tol = NORM_TOL_ABS as f64 + RAW_TOL as f64 / (std + 1e-5);
            let dn = (up_n - our_norm).abs();
            norm_max_dev = norm_max_dev.max(dn);
            norm_max_ratio = norm_max_ratio.max(dn / tol);
            if dn > tol {
                failures.push(format!(
                    "{lang}: 归一化特征第 {f} 帧第 {b} bin 偏了 {dn:.6}（上游 {up_n:.6}，我们 {our_norm:.6}，容差 {tol:.6} ＝ {NORM_TOL_ABS} + {RAW_TOL}/(std {std:.2e} + 1e-5)）"
                ));
            }
        }

        // ---- ❸ 编码器层 ----
        let input_features =
            Tensor::from_vec(feats.features.clone(), (1, feats.frames, NUM_MEL_BINS), &device)
                .expect("特征张量");
        let enc = model.encode_raw(&input_features).expect("编码器");
        let up_enc = &rows[lang]["enc"];
        let up_enc_shape = json_usize_vec(up_enc, &["shape"]);
        let enc_dims = enc.dims().to_vec();
        if up_enc_shape != enc_dims {
            failures.push(format!(
                "{lang}: 编码器输出形状不一致 —— 上游 {:?}，我们 {:?}",
                up_enc_shape, enc_dims
            ));
        }
        let enc_flat: Vec<f32> = enc.flatten_all().expect("拉平").to_vec1().expect("取值");
        let up_enc_head = json_f64(up_enc, &["head"]);
        let mut enc_max_dev = 0f64;
        for (i, u) in up_enc_head.iter().enumerate() {
            let o = enc_flat[i] as f64;
            let d = (u - o).abs();
            enc_max_dev = enc_max_dev.max(d);
            if d > ENC_TOL as f64 {
                failures.push(format!(
                    "{lang}: 编码器第 {i} 个值偏了 {d:.6}（上游 {u:.6}，我们 {o:.6}，容差 {ENC_TOL}）"
                ));
            }
        }

        // ---- ❹❺ 解码层：提示 ＋ 整句 ----
        let prompt = build_prompt(&tokenizer, &config, Some(lang_tag)).expect("提示");
        let up_prompt: Vec<u64> = rows[lang]["prompt_tokens"]
            .as_array()
            .expect("prompt_tokens")
            .iter()
            .map(|x| x.as_u64().unwrap())
            .collect();
        if prompt.iter().map(|x| *x as u64).collect::<Vec<_>>() != up_prompt {
            failures.push(format!(
                "{lang}: 提示 token 不一致 —— 上游 {:?}，我们 {:?}",
                up_prompt, prompt
            ));
        }
        let encoder_states = model.encode(&input_features).expect("编码（投影后）");
        let generated = model
            .greedy_decode(&prompt, &encoder_states, config.eos_token_id, 256)
            .expect("贪心解码");
        let text = tokenizer
            .decode(&generated, true)
            .expect("解码文本")
            .trim()
            .to_string();
        let up_text = rows[lang]["text"].as_str().expect("上游文本");
        let (n, diff, same) = word_diff(up_text, &text);
        if diff > 0 {
            failures.push(format!(
                "{lang}: 文本对不上 —— 词数 {n}，差异 {diff}，共同 {same}
  上游：{up_text}
  我们：{text}"
            ));
        }
        println!("{lang}: 上游 = {up_text}");
        println!("{lang}: 我们 = {text}");
        println!(
            "{lang}: 原始 log-mel 最大偏差 = {raw_max_dev:.3e}；归一化最大偏差 = {norm_max_dev:.3e}（占容差 {norm_max_ratio:.3}）；编码器前 8 值最大偏差 = {enc_max_dev:.3e}"
        );
    }

    if !failures.is_empty() {
        panic!("对账失败：
{}", failures.join("\n"));
    }
}
