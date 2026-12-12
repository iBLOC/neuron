//! ACE-Step candle 链的端到端 runner（GPU）。
//!
//! 用途：
//!   ❶ 用中文歌词在 candle 链上实跑出音频（WAV ＋ 读数）
//!   ❷ 把逐步轨迹落盘，与官方 PyTorch 参照逐步逐点对账
//!
//! ⚠️ neuron 本体的 cuda feature 在 master 上就编不过
//! （src/bench/model_matrix.rs:236 的既有缺陷；那个文件归另一笔任务）
//! ⇒ ⇒ GPU 这一档走这个**独立 crate**；实现本体仍在 neuron 的
//! src/music/acestep/ 里（这里只是 #[path] 引它）。

#[path = "../../../src/music/acestep/mod.rs"]
mod acestep;

use std::path::PathBuf;

use acestep::{AceStepPipeline, EncodeOverride, GenerateParams};
use candle::{Device, Tensor};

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

fn main() {
    if let Err(e) = run() {
        eprintln!("[runner] FAILED: {e}");
        std::process::exit(1);
    }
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
