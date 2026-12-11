//! ACE-Step v1 3.5B 的 candle 可行性探针。
//!
//! 两个阶段：
//!   * Stage 1 —— 四个组件的权重清单 + 算子映射（现成 / 适配 / 手写）
//!     ＋ candle 真读一遍的耗时与内存读数；
//!   * Stage 2 —— UMT5-base 文本塔的 candle 移植真跑，与官方 PyTorch 参照逐值对账。
//!
//! 用法：
//!   cargo run --release -- \
//!     --weights "C:/Projects/iBLOC/neuron/models/music/ACE-Music/ACE-Step-v1-3.5B/hf-bf16+f32" \
//!     --ref "C:/t/acestep-probe/ref/umt5_f32" \
//!     --out report.json

mod inventory;
mod umt5;

use std::collections::HashMap;
use std::time::Instant;

use candle_core::{DType, Device, Tensor};
use serde::Serialize;

/// 进程内存读数（Windows 直接问 psapi；**不引任何新 crate**）
mod mem {
    #[cfg(windows)]
    mod imp {
        #[repr(C)]
        pub struct Pmc {
            pub cb: u32,
            pub page_fault_count: u32,
            pub peak_working_set_size: usize,
            pub working_set_size: usize,
            pub quota_peak_paged_pool_usage: usize,
            pub quota_paged_pool_usage: usize,
            pub quota_peak_non_paged_pool_usage: usize,
            pub quota_non_paged_pool_usage: usize,
            pub pagefile_usage: usize,
            pub peak_pagefile_usage: usize,
        }
        #[link(name = "psapi")]
        extern "system" {
            pub fn GetProcessMemoryInfo(h: *mut core::ffi::c_void, p: *mut Pmc, d: u32) -> i32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            pub fn GetCurrentProcess() -> *mut core::ffi::c_void;
        }
        pub fn rss_mb() -> f64 {
            unsafe {
                let mut c = Pmc {
                    cb: std::mem::size_of::<Pmc>() as u32,
                    page_fault_count: 0,
                    peak_working_set_size: 0,
                    working_set_size: 0,
                    quota_peak_paged_pool_usage: 0,
                    quota_paged_pool_usage: 0,
                    quota_peak_non_paged_pool_usage: 0,
                    quota_non_paged_pool_usage: 0,
                    pagefile_usage: 0,
                    peak_pagefile_usage: 0,
                };
                let ok = GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb);
                if ok == 0 { return -1.0; }
                c.working_set_size as f64 / (1024.0 * 1024.0)
            }
        }
        pub fn peak_rss_mb() -> f64 {
            unsafe {
                let mut c = Pmc {
                    cb: std::mem::size_of::<Pmc>() as u32,
                    page_fault_count: 0,
                    peak_working_set_size: 0,
                    working_set_size: 0,
                    quota_peak_paged_pool_usage: 0,
                    quota_paged_pool_usage: 0,
                    quota_peak_non_paged_pool_usage: 0,
                    quota_non_paged_pool_usage: 0,
                    pagefile_usage: 0,
                    peak_pagefile_usage: 0,
                };
                let ok = GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb);
                if ok == 0 { return -1.0; }
                c.peak_working_set_size as f64 / (1024.0 * 1024.0)
            }
        }
    }
    #[cfg(not(windows))]
    mod imp {
        pub fn rss_mb() -> f64 { -1.0 }
        pub fn peak_rss_mb() -> f64 { -1.0 }
    }
    pub use imp::{peak_rss_mb, rss_mb};
}

#[derive(Serialize)]
struct Report {
    schema: String,
    weights_dir: String,
    host: HostInfo,
    stage1: Vec<inventory::Component>,
    stage1_seconds: f64,
    dtype_probe: String,
    stage2: Stage2,
}

#[derive(Serialize)]
struct HostInfo {
    rss_start_mb: f64,
    peak_rss_mb: f64,
    rss_end_mb: f64,
}

#[derive(Serialize)]
struct Stage2 {
    ran: bool,
    note: String,
    tokens: usize,
    forward_seconds: f64,
    max_abs_diff: Option<f64>,
    mean_abs_diff: Option<f64>,
    ref_absmax: Option<f64>,
    ref_std: Option<f64>,
    candle_absmax: Option<f64>,
    rel_max_diff: Option<f64>,
    pass_1e_3: Option<bool>,
}

fn arg(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let weights = arg(&args, "--weights").ok_or("要 --weights <权重目录>")?;
    let refdir = arg(&args, "--ref").ok_or("要 --ref <参照目录>")?;
    let out = arg(&args, "--out").unwrap_or_else(|| "acestep_probe.json".to_string());
    let wdir = std::path::PathBuf::from(&weights);

    let comps: Vec<(&str, &str)> = vec![
        ("transformer", "ace_step_transformer.safetensors"),
        ("dcae", "music_dcae_f8c8.safetensors"),
        ("vocoder", "music_vocoder.safetensors"),
        ("umt5", "umt5-base.safetensors"),
    ];

    let rss_start = mem::rss_mb();
    let t1 = Instant::now();
    let mut stage1 = Vec::new();
    for (name, file) in &comps {
        let path = wdir.join(file);
        let mut c = inventory::inventory(name, file, &path)?;
        // 真读一遍：candle 的 safetensors 读取面 + 内存读数
        let t = Instant::now();
        match candle_core::safetensors::load(&path, &Device::Cpu) {
            Ok(map) => {
                c.load_ok = true;
                c.load_seconds = t.elapsed().as_secs_f64();
                c.rss_after_load_mb = mem::rss_mb();
                println!("[stage1] {name}: {} 张量 / {} B / 读入 {:.2}s / RSS {:.0} MB", c.tensors, c.bytes, c.load_seconds, c.rss_after_load_mb);
                drop(map);
            }
            Err(e) => {
                c.load_ok = false;
                c.load_seconds = t.elapsed().as_secs_f64();
                c.load_error = Some(e.to_string());
                println!("[stage1] {name}: 读入失败 —— {}", e);
            }
        }
        stage1.push(c);
    }
    let stage1_seconds = t1.elapsed().as_secs_f64();

    // Stage 1b —— **dtype 运算面**：candle 的 CPU 腿能不能在 BF16 上算？
    // （3.5B 的 DiT 权重是 BF16 ⇒ ⇒ 这一格直接决定「桌面 CPU 那一档装不装得下」）
    let bf16_path = wdir.join("music_dcae_f8c8.safetensors");
    let dtype_probe = match candle_core::safetensors::load(&bf16_path, &Device::Cpu) {
        Ok(m) => {
            match m.iter().next() {
                Some((_name, t)) => {
                    let dt = t.dtype();
                    // 拿一个**二维**张量来算（第一个张量可能是 1 维 bias ⇒ ⇒ 形状对不上）
                    let two_d = m
                        .values()
                        .find(|x| x.dims().len() == 2)
                        .cloned()
                        .unwrap_or_else(|| t.clone());
                    let probe = match two_d.matmul(&two_d) {
                        Ok(_) => format!("{dt:?} 上的 matmul：**成功**（本机 CPU 能直接算这一档）"),
                        Err(e) => format!("{dt:?} 上的 matmul：**失败** —— {e}"),
                    };
                    probe
                }
                None => "没有张量".to_string(),
            }
        }
        Err(e) => format!("读入失败：{e}"),
    };
    println!("[stage1b] BF16 运算面：{dtype_probe}");

    // Stage 2 —— UMT5 文本塔：candle 移植 vs 官方 PyTorch 参照
    let mut stage2 = Stage2 {
        ran: false,
        note: String::new(),
        tokens: 0,
        forward_seconds: 0.0,
        max_abs_diff: None,
        mean_abs_diff: None,
        ref_absmax: None,
        ref_std: None,
        candle_absmax: None,
        rel_max_diff: None,
        pass_1e_3: None,
    };
    let tok_path = std::path::Path::new(&refdir).join("tokens.json");
    let emb_path = std::path::Path::new(&refdir).join("umt5_emb.f32");
    if tok_path.exists() && emb_path.exists() {
        let meta: serde_json::Value = serde_json::from_slice(&std::fs::read(&tok_path)?)?;
        let ids: Vec<u64> = meta["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
        let shape: Vec<usize> = meta["emb_shape"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
        let raw = std::fs::read(&emb_path)?;
        let n = shape.iter().product::<usize>();
        let ref_vals: Vec<f32> = raw[..n * 4].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();

        let weights = candle_core::safetensors::load(wdir.join("umt5-base.safetensors"), &Device::Cpu)?;
        let mut enc = umt5::Umt5Encoder::new(weights, umt5::Umt5Config::default());
        enc.dump_dir = Some(std::path::PathBuf::from(&refdir));
        let t = Instant::now();
        let out_t = enc.forward(&ids)?;
        stage2.forward_seconds = t.elapsed().as_secs_f64();
        stage2.tokens = ids.len();
        stage2.ran = true;
        let flat: Vec<f32> = out_t.flatten_all()?.to_vec1::<f32>()?;
        let mut max_abs = 0f64;
        let mut sum_abs = 0f64;
        let mut ref_absmax = 0f64;
        let mut ref_sum_sq = 0f64;
        let mut c_absmax = 0f64;
        for i in 0..flat.len().min(ref_vals.len()) {
            let d = (flat[i] as f64 - ref_vals[i] as f64).abs();
            if d > max_abs { max_abs = d; }
            sum_abs += d;
            ref_absmax = ref_absmax.max(ref_vals[i].abs() as f64);
            ref_sum_sq += (ref_vals[i] as f64).powi(2);
            c_absmax = c_absmax.max((flat[i] as f64).abs());
        }
        stage2.max_abs_diff = Some(max_abs);
        stage2.mean_abs_diff = Some(sum_abs / flat.len().min(ref_vals.len()) as f64);
        stage2.ref_absmax = Some(ref_absmax);
        stage2.ref_std = Some((ref_sum_sq / ref_vals.len() as f64).sqrt());
        stage2.candle_absmax = Some(c_absmax);
        stage2.rel_max_diff = Some(max_abs / ref_absmax.max(1e-12));
        stage2.pass_1e_3 = Some(max_abs < 1e-3);
        println!(
            "[stage2] UMT5 前向 {} token：{:.3}s｜max|Δ| = {:.3e}（相对 {:.3e}）｜参照 absmax {:.4} std {:.4}",
            ids.len(),
            stage2.forward_seconds,
            max_abs,
            max_abs / ref_absmax.max(1e-12),
            ref_absmax,
            (ref_sum_sq / ref_vals.len() as f64).sqrt()
        );
        // 把 candle 的结果也落一份，便于逐点复核
        let mut bytes = Vec::with_capacity(flat.len() * 4);
        for v in &flat { bytes.extend_from_slice(&v.to_le_bytes()); }
        std::fs::write(std::path::Path::new(&refdir).join("umt5_emb_candle.f32"), &bytes)?;
    } else {
        stage2.note = format!("参照文件不在（要 tokens.json + umt5_emb.f32）：{refdir}");
        println!("[stage2] 跳过：{}", stage2.note);
    }

    let report = Report {
        schema: "neuron.acestep-candle-probe/1".to_string(),
        weights_dir: weights,
        host: HostInfo { rss_start_mb: rss_start, peak_rss_mb: mem::peak_rss_mb(), rss_end_mb: mem::rss_mb() },
        stage1,
        stage1_seconds,
        dtype_probe,
        stage2,
    };
    std::fs::write(&out, serde_json::to_vec_pretty(&report)?)?;
    println!("[done] 报告写在 {out}");
    Ok(())
}
