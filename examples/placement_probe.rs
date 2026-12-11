//! 第一刀实跑探针：权重分层放置（分层驻留 ＋ 按需读 ＋ 顺序预取）的取舍读数。
//!
//! 跑法（宿主级）：
//!   cargo run --release --features candle --example placement_probe -- --model qwen2.5-0.5b --tokens 12 --budgets unlimited,1024,512,320,272,128
//!
//! 四份读数：
//!
//! 1. **对照**：同一份权重、同一 dtype ⇒ 上游 candle qwen2（产品腿用的那一份）与
//!    本刀分层流式的 logits 逐元素最大差 ＋ 贪心 token 序列一致 ⇒ ⇒ 这一刀没改数学。
//! 2. **首 token 延迟 / tok/s**：每个驻留预算一档。
//! 3. **进程内存采样序列**：每档 14 个 RSS 采样点（装载后、prefill 后、每个 decode 步后）。
//! 4. **读盘字节数**：这一刀向文件系统请求的字节数（**不是**物理盘 I/O 计数 ⇒ ⇒
//!    手机 UFS 上的同类数字属于推断）。
//!
//! 退出码：0 ＝ 对照通过且全部预算都跑完；2 ＝ 跑不了（没有权重等）。

use candle::{D, DType, Device, Tensor};
use candle_transformers::models::qwen2;
use neuron_lib::candle_compat::from_mmaped_safetensors;
use neuron_lib::llm::CandleLlmRuntime;
use neuron_lib::placement::blocks::BlockSet;
use neuron_lib::placement::index::WeightIndex;
use neuron_lib::placement::policy::PlacementPolicy;
use neuron_lib::placement::qwen2::LayeredQwen2;
use neuron_lib::scheduler::mem_probe::rss_bytes;
use std::path::{Path, PathBuf};
use std::time::Instant;

struct Args {
    model: String,
    tokens: usize,
    budgets: Vec<String>,
    dtype: DType,
    report: Option<PathBuf>,
    direct: bool,
}

fn parse_args() -> Args {
    let mut model = "qwen2.5-0.5b".to_string();
    let mut tokens = 12usize;
    let mut budgets = vec![
        "unlimited".to_string(),
        "1024".to_string(),
        "512".to_string(),
        "320".to_string(),
        "272".to_string(),
        "128".to_string(),
    ];
    // ⚠️ 默认 F32：candle 的 CPU 路径在本模型族上**跑不了 BF16**
    // （实测：前向报「unexpected dtype, expected: F32, got: BF16」）⇒ ⇒
    // 与产品腿的默认物化 dtype（NEURON_LLM_DTYPE 未设 ⇒ F32）保持一致。
    let mut dtype = DType::F32;
    let mut report = None;
    let mut direct = false;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--model" => model = it.next().unwrap_or_default(),
            "--tokens" => tokens = it.next().and_then(|v| v.parse().ok()).unwrap_or(tokens),
            "--budgets" => {
                budgets = it
                    .next()
                    .map(|v| v.split(',').map(|s| s.trim().to_string()).collect())
                    .unwrap_or(budgets)
            }
            "--dtype" => {
                dtype = match it.next().as_deref() {
                    Some("bf16") => DType::BF16,
                    Some("f16") => DType::F16,
                    _ => DType::F32,
                }
            }
            "--report" => report = it.next().map(PathBuf::from),
            "--direct" => direct = true,
            _ => {}
        }
    }
    Args {
        model,
        tokens,
        budgets,
        dtype,
        report,
        direct,
    }
}

fn weights_file(dir: &Path) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("safetensors"))
        .collect();
    files.sort();
    files.into_iter().next()
}

fn max_abs_diff(a: &Tensor, b: &Tensor) -> f64 {
    let x = a.flatten_all().unwrap().to_vec1::<f32>().unwrap();
    let y = b.flatten_all().unwrap().to_vec1::<f32>().unwrap();
    let mut m = 0f64;
    for (u, v) in x.iter().zip(y.iter()) {
        let d = (*u as f64 - *v as f64).abs();
        if d > m {
            m = d;
        }
    }
    m
}

/// 对照：上游 candle qwen2（产品腿那一份）vs 本刀分层流式。
/// 返回 (logits 最大逐元素差, 贪心 token 序列是否逐个相同)。
fn parity(
    dir: &Path,
    dtype: DType,
    prompt_ids: &[u32],
    steps: usize,
    direct: bool,
) -> (f64, bool, usize) {
    let device = Device::Cpu;
    let cfg_data = std::fs::read_to_string(dir.join("config.json")).expect("read config.json");
    let cfg: qwen2::Config = serde_json::from_str(&cfg_data).expect("parse qwen2 config");
    let weights = weights_file(dir).expect("weights file");
    // 上游那份：mmap ＋ 一次性物化（**产品腿的加载面**）。
    let vb = unsafe { from_mmaped_safetensors(&[weights], dtype, &device).expect("mmaped backend") };
    let mut reference = qwen2::ModelForCausalLM::new(&cfg, vb).expect("build reference qwen2");
    // 本刀那份：分层驻留（不限预算 ⇒ ⇒ 全常驻 ⇒ ⇒ 数学应当与上游逐字相同）。
    let mut layered = LayeredQwen2::load_with_options(
        dir,
        PlacementPolicy::unlimited(),
        dtype,
        device.clone(),
        neuron_lib::placement::store::StoreOptions { direct },
    )
    .expect("load layered qwen2");

    let mut max_diff = 0f64;
    let mut same = true;

    let ids = Tensor::from_vec(prompt_ids.to_vec(), (1, prompt_ids.len()), &device).unwrap();
    let ref_logits = reference.forward(&ids, 0).expect("reference prefill");
    let my_logits = layered.forward_logits(prompt_ids, 0).expect("layered prefill");
    max_diff = max_diff.max(max_abs_diff(&ref_logits, &my_logits));

    let mut ref_tok = ref_logits
        .flatten_all()
        .unwrap()
        .argmax(D::Minus1)
        .unwrap()
        .to_scalar::<u32>()
        .unwrap();
    let my_tok = my_logits
        .flatten_all()
        .unwrap()
        .argmax(D::Minus1)
        .unwrap()
        .to_scalar::<u32>()
        .unwrap();
    if ref_tok != my_tok {
        same = false;
    }

    for step in 0..steps {
        let offset = prompt_ids.len() + step;
        let one = Tensor::from_vec(vec![ref_tok], (1, 1), &device).unwrap();
        let ref_logits = reference.forward(&one, offset).expect("reference decode");
        let my_logits = layered.forward_logits(&[ref_tok], offset).expect("layered decode");
        max_diff = max_diff.max(max_abs_diff(&ref_logits, &my_logits));
        let next_ref = ref_logits
            .flatten_all()
            .unwrap()
            .argmax(D::Minus1)
            .unwrap()
            .to_scalar::<u32>()
            .unwrap();
        let next_my = my_logits
            .flatten_all()
            .unwrap()
            .argmax(D::Minus1)
            .unwrap()
            .to_scalar::<u32>()
            .unwrap();
        if next_ref != next_my {
            same = false;
        }
        ref_tok = next_ref;
        let _ = next_my;
    }
    (max_diff, same, steps + 1)
}

struct Row {
    budget: String,
    load_ms: f64,
    ttft_ms: f64,
    tokens: usize,
    decode_s: f64,
    tok_s: f64,
    rss_load_mb: f64,
    rss_peak_mb: f64,
    bytes_read: u64,
    resident_mb: f64,
    streamed_mb: f64,
    degrade: String,
    prefetch_hits: u64,
    prefetch_misses: u64,
    direct: bool,
    /// RSS 采样序列（字节）：[装载后, prefill 后, 每个 decode 步后]。
    rss_series: Vec<u64>,
}

fn sweep(dir: &Path, prompt_ids: &[u32], args: &Args) -> Vec<Row> {
    let mut rows = Vec::new();
    for spec in &args.budgets {
        let policy = if spec == "unlimited" {
            PlacementPolicy::unlimited()
        } else {
            let mb: u64 = spec.parse().unwrap_or(0);
            PlacementPolicy::with_budget(mb * 1024 * 1024)
        };
        let t0 = Instant::now();
        let mut model = LayeredQwen2::load_with_options(
            dir,
            policy,
            args.dtype,
            Device::Cpu,
            neuron_lib::placement::store::StoreOptions { direct: args.direct },
        )
        .unwrap_or_else(|e| panic!("load {spec}: {e}"));
        let load_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let rss_load = rss_bytes();
        let (resident_bytes, streamed_bytes, degrade) = {
            let p = model.plan();
            (
                p.resident_bytes,
                p.streamed_bytes,
                format!("{:?}", p.degrade),
            )
        };
        let direct_ok = model.store_is_direct();

        // prefill ⇒ ⇒ 第一个 token
        let t1 = Instant::now();
        let logits = model.forward_logits(prompt_ids, 0).expect("prefill");
        let ttft_ms = t1.elapsed().as_secs_f64() * 1000.0;
        let mut tok = logits
            .flatten_all()
            .unwrap()
            .argmax(D::Minus1)
            .unwrap()
            .to_scalar::<u32>()
            .unwrap();
        let mut rss_peak = rss_bytes();
        // RSS 逐点采样（装载后 → prefill 后 → 每个 decode 步后）⇒ ⇒ 文档里那
        // 一栏是**真的采样序列**，不是「峰值减初值」猜出来的。
        let mut rss_series: Vec<u64> = vec![rss_load, rss_peak];

        // decode
        let t2 = Instant::now();
        let mut n = 0usize;
        for step in 0..args.tokens {
            let offset = prompt_ids.len() + step;
            let logits = model.forward_logits(&[tok], offset).expect("decode");
            tok = logits
                .flatten_all()
                .unwrap()
                .argmax(D::Minus1)
                .unwrap()
                .to_scalar::<u32>()
                .unwrap();
            n += 1;
            let r = rss_bytes();
            if r > rss_peak {
                rss_peak = r;
            }
            rss_series.push(r);
        }
        let decode_s = t2.elapsed().as_secs_f64();
        let stats = model.stats();
        rows.push(Row {
            budget: spec.clone(),
            load_ms,
            ttft_ms,
            tokens: n,
            decode_s,
            tok_s: n as f64 / decode_s,
            rss_load_mb: rss_load as f64 / (1024.0 * 1024.0),
            rss_peak_mb: rss_peak as f64 / (1024.0 * 1024.0),
            bytes_read: stats.bytes_read,
            resident_mb: resident_bytes as f64 / (1024.0 * 1024.0),
            streamed_mb: streamed_bytes as f64 / (1024.0 * 1024.0),
            degrade,
            prefetch_hits: stats.prefetch_hits,
            prefetch_misses: stats.prefetch_misses,
            direct: direct_ok,
            rss_series,
        });
    }
    rows
}

/// 宿主真盘的**顺序读带宽**（无缓冲直读，绕开页缓存）—— ⇒ ⇒ 与手机的 UFS 口径可比。
#[cfg(windows)]
fn bench_disk_read(path: &Path) -> Option<f64> {
    use std::io::{Read, Seek, SeekFrom};
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING)
        .open(path)
        .ok()?;
    let len = f.metadata().ok()?.len();
    let chunk = 8 * 1024 * 1024usize;
    let mut buf = vec![0u8; chunk + 4096];
    let base = buf.as_ptr() as usize;
    let pad = (4096 - base % 4096) % 4096;
    let t0 = Instant::now();
    let mut read = 0u64;
    let mut off = 0u64;
    while off + 4096 <= len {
        let n = chunk.min(((len - off) / 4096 * 4096) as usize);
        f.seek(SeekFrom::Start(off)).ok()?;
        f.read_exact(&mut buf[pad..pad + n]).ok()?;
        read += n as u64;
        off += n as u64;
    }
    let secs = t0.elapsed().as_secs_f64();
    Some(read as f64 / secs / 1048576.0)
}

#[cfg(not(windows))]
fn bench_disk_read(_path: &Path) -> Option<f64> {
    None
}

fn main() {
    let args = parse_args();
    let dir = match CandleLlmRuntime::resolve_model_path(&args.model) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("cannot resolve model {}: {e}", args.model);
            std::process::exit(2);
        }
    };
    println!("== model dir: {}", dir.display());

    // 块划分（运行期从 safetensors 头推导 ⇒ ⇒ 不落盘任何新格式）。
    let index = match WeightIndex::open_dir(&dir) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("cannot index weights: {e}");
            std::process::exit(2);
        }
    };
    let blocks = BlockSet::from_index(&index);
    println!("== blocks ({} total, {:.1} MiB)", blocks.blocks.len(), blocks.total_bytes() as f64 / 1048576.0);
    for b in &blocks.blocks {
        println!(
            "   {:<12} {:>8.2} MiB  tensors={}  span={}..{}",
            b.kind.name(),
            b.bytes as f64 / 1048576.0,
            b.tensors.len(),
            b.span.0,
            b.span.1
        );
    }

    // tokenizer（产品腿同一份 tokenizer.json）。
    let tokenizer = match tokenizers::Tokenizer::from_file(dir.join("tokenizer.json")) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot load tokenizer: {e}");
            std::process::exit(2);
        }
    };
    let prompt = "The capital of France is";
    let prompt_ids = match tokenizer.encode(prompt, true) {
        Ok(e) => e.get_ids().to_vec(),
        Err(e) => {
            eprintln!("cannot tokenize: {e}");
            std::process::exit(2);
        }
    };
    println!("== prompt {prompt:?} -> {} tokens", prompt_ids.len());
    // 宿主真盘顺序读带宽 ⇒ ⇒ **也落进报告 JSON**（文档里每个数字都要有仓内文件背书）。
    let host_disk_mib_s = bench_disk_read(&index.path);
    match host_disk_mib_s {
        Some(mb_s) => println!("== host disk sequential read (no buffering): {mb_s:.0} MiB/s"),
        None => println!("== host disk sequential read (no buffering): not measurable on this host"),
    }

    // 对照（这一刀没改数学）。
    let (diff, same, steps) = parity(&dir, args.dtype, &prompt_ids, 4, args.direct);
    println!("== parity vs upstream candle qwen2: max |dlogit| = {diff:.3e}, tokens identical = {same} ({steps} steps)");
    if !same {
        eprintln!("PARITY FAILED: the layered runtime and the upstream model disagree");
        std::process::exit(1);
    }

    // 取舍读数。
    let rows = sweep(&dir, &prompt_ids, &args);
    println!();
    println!(
        "{:>10} | {:>9} | {:>9} | {:>7} | {:>9} | {:>9} | {:>10} | {:>9} | {:>8} | {:>7} | {:>7} | {:>6}",
        "budget(MB)", "load(ms)", "ttft(ms)", "tok/s", "rss0(MB)", "rssMax(MB)", "read(MiB)", "resident", "stream", "pf-hit", "pf-miss", "direct"
    );
    for r in &rows {
        println!(
            "{:>10} | {:>9.0} | {:>9.0} | {:>7.2} | {:>9.1} | {:>9.1} | {:>10.1} | {:>9.1} | {:>8.1} | {:>7} | {:>7} | {:>6}  [{}]",
            r.budget,
            r.load_ms,
            r.ttft_ms,
            r.tok_s,
            r.rss_load_mb,
            r.rss_peak_mb,
            r.bytes_read as f64 / 1048576.0,
            r.resident_mb,
            r.streamed_mb,
            r.prefetch_hits,
            r.prefetch_misses,
            r.direct,
            r.degrade
        );
    }

    if let Some(path) = &args.report {
        let rows_json: Vec<serde_json::Value> = rows
            .iter()
            .map(|r| {
                serde_json::json!({
                    "budget": r.budget,
                    "load_ms": r.load_ms,
                    "ttft_ms": r.ttft_ms,
                    "tokens": r.tokens,
                    "decode_s": r.decode_s,
                    "tok_s": r.tok_s,
                    "rss_load_mb": r.rss_load_mb,
                    "rss_peak_mb": r.rss_peak_mb,
                    "bytes_read": r.bytes_read,
                    "resident_mb": r.resident_mb,
                    "streamed_mb": r.streamed_mb,
                    "degrade": r.degrade,
                    "prefetch_hits": r.prefetch_hits,
                    "prefetch_misses": r.prefetch_misses,
                    "direct": r.direct,
                    "rss_series_bytes": r.rss_series,
                })
            })
            .collect();
        let doc = serde_json::json!({
            "model": args.model,
            "model_dir": dir.display().to_string(),
            "dtype": format!("{:?}", args.dtype),
            "prompt": prompt,
            "prompt_tokens": prompt_ids.len(),
            "parity_max_abs_logit_diff": diff,
            "parity_tokens_identical": same,
            "host_disk_read_mib_s": host_disk_mib_s,
            "block_count": blocks.blocks.len(),
            "block_total_bytes": blocks.total_bytes(),
            "rows": rows_json,
        });
        if let Err(e) = std::fs::write(path, serde_json::to_string_pretty(&doc).unwrap()) {
            eprintln!("cannot write report: {e}");
        } else {
            println!("== report written: {}", path.display());
        }
    }
}
