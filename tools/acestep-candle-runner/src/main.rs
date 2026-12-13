//! ACE-Step candle 链的端到端 runner（GPU）。
//!
//! 用途：
//!   ❶ 用中文歌词在 candle 链上实跑出音频（WAV ＋ 读数）
//!   ❷ 把逐步轨迹落盘，与官方 PyTorch 参照逐步逐点对账
//!   ❸ 采样器横评矩阵（`--matrix`）：同一模型、同一输入，逐个采样器跑，
//!      产出 markdown 表 ＋ JSON ＋ `[neuron:perf]` 台账行
//!
//! ⚠️ neuron 本体的 cuda feature 在 master 上就编不过
//! （src/bench/model_matrix.rs:236 的既有缺陷；那个文件归另一笔任务）
//! ⇒ ⇒ GPU 这一档走这个**独立 crate**；实现本体仍在 neuron 的
//! src/music/acestep/ 里（这里只是 #[path] 引它）。
//!
//! 报告那一半（行、台账行、markdown、JSON）来自 neuron 的
//! src/sampler/matrix.rs ⇒ ⇒ 与 examples/sampler_matrix.rs
//! **同一份实现** ⇒ 两个入口不会各写各的格式。

// 这个 crate 用 #[path] 直接引 neuron's 源码 ⇒ ⇒ 这里会看到一堆
// 「在这个工具里没人用」的公开项（neuron 本体里它们是有用的）
// ⇒ ⇒ 关掉 dead_code，别让工具的编译日志变成噪音。
#![allow(dead_code)]

#[path = "../../../src/music/acestep/mod.rs"]
mod acestep;

// The shared sampler layer (src/sampler/) — the same source neuron itself
// compiles. The runner pulls it in with #[path] exactly like it pulls in
// the ACE-Step pipeline, so the solver arithmetic has ONE implementation.
#[path = "../../../src/sampler/mod.rs"]
mod sampler;

use std::path::PathBuf;
use std::time::Instant;

use acestep::{AceStepPipeline, EncodeOverride, GenerateParams};
use candle::{Device, Tensor};
use sampler::kind::SamplerKind;
use sampler::matrix;

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == name {
            return it.next().cloned();
        }
        if let Some(v) = a.strip_prefix(&format!("{name}=")) {
            return Some(v.to_string());
        }
    }
    None
}

fn dump_tensor(dir: &PathBuf, name: &str, t: &Tensor) -> Result<Vec<usize>, String> {
    let shape: Vec<usize> = t.dims().to_vec();
    let flat = t
        .to_dtype(candle::DType::F32)
        .map_err(|e| format!("转 F32 {name}: {e}"))?
        .flatten_all()
        .and_then(|x| x.to_vec1::<f32>())
        .map_err(|e| format!("flatten {name}: {e}"))?;
    let mut bytes = Vec::with_capacity(flat.len() * 4);
    for v in &flat {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(dir.join(format!("{name}.f32")), &bytes)
        .map_err(|e| format!("write {name}: {e}"))?;
    Ok(shape)
}

/// 读一份 F32 的裸二进制（对账二分用：把参照的编码段喂回被测侧）
fn read_f32(path: &std::path::Path, dims: &[usize], dev: &Device) -> Result<Tensor, String> {
    let raw = std::fs::read(path).map_err(|e| format!("读 {path:?}: {e}"))?;
    let n: usize = dims.iter().product();
    if raw.len() != n * 4 {
        return Err(format!(
            "{path:?} 字节数 {} 与形状 {dims:?} 对不上（要 {}）",
            raw.len(),
            n * 4
        ));
    }
    let mut v = Vec::with_capacity(n);
    for chunk in raw.chunks_exact(4) {
        v.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Tensor::new(v.as_slice(), dev)
        .map_err(|e| format!("建张量: {e}"))?
        .reshape(dims)
        .map_err(|e| format!("reshape: {e}"))
}

/// 读一份 16-bit PCM WAV，返回 **planar** 的 f32 采样
/// （[ch0 的全部采样, ch1 的全部采样, …]）—— 与
/// `result.audio.flatten_all()`（[B,2,T] ⇒ planar）的布局一致 ⇒ ⇒
/// 两边可以逐点比。
fn read_wav_planar_f32(path: &std::path::Path) -> Result<Vec<f32>, String> {
    let raw = std::fs::read(path).map_err(|e| format!("读 {path:?}: {e}"))?;
    if raw.len() < 44 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
        return Err(format!("{path:?} 不是 RIFF/WAVE"));
    }
    let mut pos = 12usize;
    let mut channels = 2usize;
    let mut bits = 16usize;
    let mut data: Option<(usize, usize)> = None;
    while pos + 8 <= raw.len() {
        let id = &raw[pos..pos + 4];
        let size =
            u32::from_le_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]]) as usize;
        let body = pos + 8;
        if id == b"fmt " && body + 16 <= raw.len() {
            channels = u16::from_le_bytes([raw[body + 2], raw[body + 3]]) as usize;
            bits = u16::from_le_bytes([raw[body + 14], raw[body + 15]]) as usize;
        } else if id == b"data" {
            data = Some((body, size.min(raw.len().saturating_sub(body))));
        }
        pos = body + size + (size & 1);
    }
    if bits != 16 {
        return Err(format!("{path:?} 只支持 16-bit PCM（得到 {bits} bit）"));
    }
    let (offset, len) = data.ok_or_else(|| format!("{path:?} 没有 data 块"))?;
    let ch = channels.max(1);
    let frames = len / 2 / ch;
    let mut out = vec![0.0f32; frames * ch];
    for f in 0..frames {
        for c in 0..ch {
            let at = offset + (f * ch + c) * 2;
            let s = i16::from_le_bytes([raw[at], raw[at + 1]]) as f32 / 32768.0;
            out[c * frames + f] = s;
        }
    }
    Ok(out)
}

fn main() {
    let result = if arg("--matrix").is_some() {
        run_matrix_mode()
    } else {
        run()
    };
    if let Err(e) = result {
        eprintln!("[runner] FAILED: {e}");
        std::process::exit(1);
    }
}

/// 采样器横评矩阵：同一模型、同一输入，逐个采样器跑一遍。
///
/// 每一行＝一次完整生成（DiT ＋ DCAE ＋ 声码器），质量列＝与 **Euler
/// 参照渲染** 的相关系数；台账行格式与 neuron 的
/// `examples/sampler_matrix.rs` 完全一致（同一份 matrix.rs）。
fn run_matrix_mode() -> Result<(), String> {
    let weights = PathBuf::from(arg("--weights").ok_or("缺 --weights <权重目录>")?);
    let out = PathBuf::from(arg("--out").ok_or("缺 --out <输出目录>")?);
    std::fs::create_dir_all(&out).map_err(|e| format!("mkdir out: {e}"))?;

    let samplers_raw = arg("--matrix").unwrap_or_else(|| "euler,heun,midpoint,ab2,dpm2m".to_string());
    let mut samplers: Vec<SamplerKind> = Vec::new();
    for name in samplers_raw.split(',') {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        match SamplerKind::parse(name) {
            Some(k) => samplers.push(k),
            None => return Err(format!("未知采样器 '{name}'")),
        }
    }

    let prompt = arg("--prompt")
        .unwrap_or_else(|| "soft piano ballad, warm strings, gentle drums".to_string());
    let lyrics = arg("--lyrics").unwrap_or_else(|| {
        "[verse]\n夜色落在窗台\n晚风穿过走廊\n[chorus]\n我们走过山川\n把歌唱给远方".to_string()
    });
    let duration: f64 = arg("--duration").and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let steps: usize = arg("--steps").and_then(|v| v.parse().ok()).unwrap_or(8);
    let guidance: f64 = arg("--guidance").and_then(|v| v.parse().ok()).unwrap_or(15.0);
    let seed: u64 = arg("--seed").and_then(|v| v.parse().ok()).unwrap_or(42);
    let cpu = arg("--cpu").is_some();

    let dev = if cpu {
        Device::Cpu
    } else {
        Device::new_cuda(0).map_err(|e| format!("cuda: {e}"))?
    };
    let device_name = if cpu { "cpu" } else { "cuda" };
    println!("[runner] matrix device = {device_name}");

    let t0 = Instant::now();
    let pipe = AceStepPipeline::load(&weights, dev.clone()).map_err(|e| e.to_string())?;
    println!(
        "[runner] pipeline loaded in {:.0} ms",
        t0.elapsed().as_secs_f64() * 1000.0
    );

    // 初始 latents：可以吃外部给定的（对账时用官方参照那份噪声）⇒ ⇒
    // 每一行都从**同一份**噪声出发 ⇒ ⇒ 与官方参照逐行可比。
    let init = match arg("--init-latents") {
        Some(p) => {
            let shape = arg("--init-shape").unwrap_or_else(|| "1,8,16,107".to_string());
            let dims: Vec<usize> = shape.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            Some(read_f32(std::path::Path::new(&p), &dims, &dev)?)
        }
        None => None,
    };
    if init.is_some() {
        println!("[runner] matrix uses the given init latents (same noise for every row)");
    }

    // 官方参照音频（可选）：给了就把质量列变成「与官方 PyTorch 参照的
    // 相对 L2 误差」⇒ ⇒ 那是一条**真误差**，不是代理指标。
    let reference: Option<Vec<f32>> = match arg("--reference-wav") {
        Some(p) => Some(read_wav_planar_f32(std::path::Path::new(&p))?),
        None => None,
    };

    // 每个采样器的渲染结果（音频）留一份 WAV 当证据。
    let mut renders: Vec<(String, Vec<f32>, u16, u32)> = Vec::new();

    let quality = match &reference {
        Some(ref_samples) => matrix::Quality::Exact {
            metric: "rel_l2_ref".to_string(),
            reference: ref_samples.iter().map(|v| *v as f64).collect(),
        },
        None => matrix::Quality::Correlation {
            metric: "corr_euler".to_string(),
        },
    };

    let rows = matrix::run_matrix(
        "acestep",
        &samplers,
        steps,
        device_name,
        &matrix::hostname(),
        "ACE-Step-v1-3.5B",
        &format!("seed{seed}-dur{duration}"),
        reference.as_ref().map(|_| "official-pytorch-8step"),
        quality,
        |kind| {
            let params = GenerateParams {
                prompt: prompt.clone(),
                lyrics: lyrics.clone(),
                duration,
                infer_steps: steps,
                guidance_scale: guidance,
                omega_scale: 10.0,
                cfg_type: "apg".to_string(),
                guidance_interval: 0.5,
                guidance_interval_decay: 0.0,
                min_guidance_scale: 3.0,
                use_erg_lyric: true,
                use_erg_diffusion: true,
                seed,
                sampler: *kind,
            };
            let t1 = Instant::now();
            let result = pipe
                .generate_with_latents(&params, init.as_ref(), None)
                .map_err(|e| e.to_string())?;
            let total_ms = t1.elapsed().as_secs_f64() * 1000.0;
            // ⚠ 台账里的 wall_ms ＝ **采样循环**（扩散步）的墙钟；端到端
            // （文本塔 ＋ DCAE ＋ 声码器）是常数，稀释采样器之间的差距。
            let wall_ms = result.diffusion_ms;
            let channels = result.audio.dim(1).map_err(|e| e.to_string())? as u16;
            let sample_rate = result.sample_rate as u32;
            let audio = result
                .audio
                .flatten_all()
                .map_err(|e| e.to_string())?
                .to_vec1::<f32>()
                .map_err(|e| e.to_string())?;
            let (rms, peak, non_silence) = matrix::audio_stats(&audio);
            let corr_ref = match &reference {
                Some(ref_samples) => matrix::correlation(&audio, ref_samples),
                None => f64::NAN,
            };
            eprintln!(
                "[matrix] {:<9} wall_ms={:>9.1} total_ms={:>9.1} rms={:.6} peak={:.6} non_silence={:.4} corr_ref={:.6}",
                kind.as_str(),
                wall_ms,
                total_ms,
                rms,
                peak,
                non_silence,
                corr_ref
            );
            renders.push((kind.as_str().to_string(), audio.clone(), channels, sample_rate));
            Ok(matrix::Rendered {
                payload: audio,
                wall_ms,
                nfe: steps * kind.meta().nfe_per_step,
            })
        },
    )?;

    // markdown ＋ JSON
    let md = matrix::markdown_table(&rows);
    print!("{md}");
    std::fs::write(out.join("matrix.md"), &md).map_err(|e| format!("写 matrix.md: {e}"))?;
    let json = matrix::json_document("acestep", steps, &rows);
    std::fs::write(out.join("matrix.json"), &json).map_err(|e| format!("写 matrix.json: {e}"))?;

    // 每个采样器的 WAV
    for (name, audio, channels, sample_rate) in &renders {
        let wav = acestep::wav::encode_wav(audio, *channels, *sample_rate);
        let path = out.join(format!("matrix_{name}.wav"));
        std::fs::write(&path, &wav).map_err(|e| format!("写 {path:?}: {e}"))?;
    }

    // 台账行
    let lines: Vec<String> = rows.iter().map(|r| r.ledger_line()).collect();
    for line in &lines {
        println!("{line}");
    }
    if let Some(path) = arg("--ledger") {
        let p = PathBuf::from(path);
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut body = String::new();
        for line in &lines {
            body.push_str(line);
            body.push('\n');
        }
        let existing = std::fs::read_to_string(&p).unwrap_or_default();
        let mut merged = existing;
        if !merged.is_empty() && !merged.ends_with('\n') {
            merged.push('\n');
        }
        merged.push_str(&body);
        std::fs::write(&p, &merged).map_err(|e| format!("写 {p:?}: {e}"))?;
        println!("[runner] ledger -> {p:?}");
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let weights = PathBuf::from(
        arg("--weights").ok_or("缺 --weights <权重目录>")?,
    );
    let out = PathBuf::from(arg("--out").ok_or("缺 --out <输出目录>")?);
    std::fs::create_dir_all(&out).map_err(|e| format!("mkdir out: {e}"))?;

    let prompt = arg("--prompt")
        .unwrap_or_else(|| "soft piano ballad, warm strings, gentle drums".to_string());
    let lyrics = arg("--lyrics").unwrap_or_else(|| {
        "[verse]\n夜色落在窗台\n晚风穿过走廊\n[chorus]\n我们走过山川\n把歌唱给远方".to_string()
    });
    let duration: f64 = arg("--duration").and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let steps: usize = arg("--steps").and_then(|v| v.parse().ok()).unwrap_or(8);
    let guidance: f64 = arg("--guidance").and_then(|v| v.parse().ok()).unwrap_or(15.0);
    let seed: u64 = arg("--seed").and_then(|v| v.parse().ok()).unwrap_or(42);
    let cpu = arg("--cpu").is_some();

    let dev = if cpu { Device::Cpu } else { Device::new_cuda(0).map_err(|e| format!("cuda: {e}"))? };
    println!("[runner] device = {}", if cpu { "cpu" } else { "cuda:0" });

    let t0 = std::time::Instant::now();
    let pipe = AceStepPipeline::load(&weights, dev).map_err(|e| e.to_string())?;
    let load_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("[runner] pipeline loaded in {load_ms:.0} ms");

    // 初始 latents：可以吃外部给定的（对账时用参照那份噪声）
    let init = match arg("--init-latents") {
        Some(p) => {
            let raw = std::fs::read(&p).map_err(|e| format!("读初始 latents: {e}"))?;
            let n = raw.len() / 4;
            let mut v = Vec::with_capacity(n);
            for chunk in raw.chunks_exact(4) {
                v.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
            let shape = arg("--init-shape").unwrap_or_else(|| "1,8,16,107".to_string());
            let dims: Vec<usize> = shape.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            Some(Tensor::new(v.as_slice(), pipe.device()).map_err(|e| e.to_string())?.reshape(dims.as_slice()).map_err(|e| e.to_string())?)
        }
        None => None,
    };

    let gp = GenerateParams {
        prompt: prompt.clone(),
        lyrics: lyrics.clone(),
        duration,
        infer_steps: steps,
        guidance_scale: guidance,
        omega_scale: 10.0,
        cfg_type: "apg".to_string(),
        guidance_interval: 0.5,
        guidance_interval_decay: 0.0,
        min_guidance_scale: 3.0,
        use_erg_lyric: true,
        use_erg_diffusion: true,
        seed,
        sampler: crate::sampler::SamplerKind::Euler,
    };

    // 编码段覆盖（对账二分用）：把参照那份 encoder_hidden_states / mask 喂回来
    // ⇒ ⇒ 偏差就只可能来自 DiT 主干，编码段不再是变量。
    let enc_override = match (arg("--enc-hidden"), arg("--enc-mask")) {
        (Some(hp), Some(mp)) => {
            let hidden = read_f32(
                std::path::Path::new(&hp),
                &[1, 71, 2560],
                pipe.device(),
            )?;
            let mask = read_f32(std::path::Path::new(&mp), &[1, 71], pipe.device())?;
            Some(EncodeOverride { hidden, mask })
        }
        (None, None) => None,
        _ => return Err("--enc-hidden 与 --enc-mask 必须成对给".to_string()),
    };

    let t1 = std::time::Instant::now();
    let result = match &init {
        Some(t) => pipe
            .generate_with_latents(&gp, Some(t), enc_override.as_ref())
            .map_err(|e| e.to_string())?,
        None => pipe
            .generate_with_latents(&gp, None, enc_override.as_ref())
            .map_err(|e| e.to_string())?,
    };
    let gen_ms = t1.elapsed().as_secs_f64() * 1000.0;

    // ---- 编码段中间张量落盘（对账二分用）
    {
        let mut idx = serde_json::Map::new();
        let mut push = |key: &str, t: &Tensor| -> Result<(), String> {
            let shape = dump_tensor(&out, key, t)?;
            idx.insert(
                key.to_string(),
                serde_json::json!({"file": format!("{key}.f32"), "shape": shape}),
            );
            Ok(())
        };
        push("text_emb", &result.text_emb)?;
        push("text_emb_null", &result.text_emb_null)?;
        push("encoder_hidden_states", &result.encoder_hidden_states)?;
        push("encoder_hidden_mask", &result.encoder_hidden_mask)?;
        push("encoder_hidden_states_null", &result.encoder_hidden_states_null)?;
        // mel 也落盘：与参照的 mel.pt 逐点比 ⇒ ⇒ 端到端（DiT→DCAE）那一段也有读数
        push("mel", &result.mel)?;
        // 声码器骨干输出（逐段对账声码器用）
        let bb = pipe.vocoder_backbone(&result.mel).map_err(|e| e.to_string())?;
        push("vocoder_backbone_ch0", &bb)?;
        std::fs::write(
            out.join("encoder_index.json"),
            serde_json::to_string_pretty(&serde_json::json!({
                "note": "编码段中间张量（candle 侧）",
                "tensors": serde_json::Value::Object(idx),
            }))
            .unwrap(),
        )
        .map_err(|e| format!("写 encoder_index: {e}"))?;
    }

    // ---- 波形统计
    let flat = result.audio.flatten_all().map_err(|e| e.to_string())?.to_vec1::<f32>().map_err(|e| e.to_string())?;
    let channels = result.audio.dim(1).map_err(|e| e.to_string())?;
    let mut sum = 0f64;
    let mut peak = 0f64;
    let mut nonzero = 0usize;
    for v in &flat {
        sum += (*v as f64) * (*v as f64);
        peak = peak.max((*v as f64).abs());
        if v.abs() > 1e-6 {
            nonzero += 1;
        }
    }
    let rms = (sum / flat.len() as f64).sqrt();
    let nz = nonzero as f64 / flat.len() as f64;

    let wav = acestep::wav::encode_wav(&flat, channels as u16, result.sample_rate as u32);
    let wav_path = out.join("candle.wav");
    std::fs::write(&wav_path, &wav).map_err(|e| format!("写 wav: {e}"))?;

    // ---- 逐步轨迹落盘
    let mut trace_index: Vec<serde_json::Value> = Vec::new();
    for tr in &result.traces {
        let mut entry = serde_json::json!({
            "index": tr.index,
            "timestep": tr.timestep,
            "guided": tr.guided,
        });
        let mut map = serde_json::Map::new();
        let mut push = |key: &str, t: &Tensor| -> Result<(), String> {
            let shape = dump_tensor(&out, &format!("step{}_{key}", tr.index), t)?;
            map.insert(key.to_string(), serde_json::json!({"file": format!("step{}_{key}.f32", tr.index), "shape": shape}));
            Ok(())
        };
        push("latents_in", &tr.latents_in)?;
        push("noise_pred_final", &tr.noise_pred_final)?;
        push("latents_out", &tr.latents_out)?;
        if let Some(t) = &tr.noise_pred_cond {
            push("noise_pred_cond", t)?;
        }
        if let Some(t) = &tr.noise_pred_uncond {
            push("noise_pred_uncond", t)?;
        }
        entry["tensors"] = serde_json::Value::Object(map);
        trace_index.push(entry);
    }
    std::fs::write(
        out.join("trace_index.json"),
        serde_json::to_string_pretty(&trace_index).unwrap(),
    )
    .map_err(|e| format!("写 trace_index: {e}"))?;

    let report = serde_json::json!({
        "note": "candle 产物（不是 PyTorch 参照）",
        "device": if cpu { "cpu" } else { "cuda:0" },
        "weights_dir": weights.display().to_string(),
        "prompt": prompt,
        "lyrics": lyrics,
        "duration_s_requested": duration,
        "infer_steps": steps,
        "guidance_scale": guidance,
        "cfg_type": "apg",
        "seed": seed,
        "load_ms": load_ms,
        "generate_ms": gen_ms,
        "wav_path": wav_path.display().to_string(),
        "sample_rate": result.sample_rate,
        "channels": channels,
        "frames": flat.len() / channels,
        "duration_s_actual": flat.len() as f64 / (result.sample_rate as f64 * channels as f64),
        "rms": rms,
        "peak": peak,
        "nonzero_frac": nz,
        "wav_bytes": wav.len(),
        "text_tokens": result.text_token_count,
        "lyric_tokens": result.lyric_token_count,
        "mel_shape": result.mel.dims().to_vec(),
        "steps": result.steps.iter().map(|s| serde_json::json!({
            "index": s.index, "timestep": s.timestep, "guided": s.guided,
            "cond_ms": s.cond_ms, "uncond_ms": s.uncond_ms, "step_ms": s.step_ms,
        })).collect::<Vec<_>>(),
    });
    std::fs::write(
        out.join("candle_report.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .map_err(|e| format!("写 report: {e}"))?;

    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    Ok(())
}
