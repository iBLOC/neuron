//! **实测的执行面** —— 「一格实测」从 bench binary 提到库里。
//!
//! # 为什么提上来
//!
//! 原来测量逻辑住在 `benches/backend_matrix.rs`（**bench binary**）⇒ ⇒ 那是
//! **跑 `cargo bench` 才有的东西** ⇒ ⇒ 「用户自己跑一遍 benchmark」在
//! **服务进程里**根本做不了 ⇒ ⇒ 而那一格读数恰恰是「自动选优」唯一的硬
//! 事实（启发式推出来的那一格**不算数**）。
//!
//! ⇒ ⇒ 所以这里把**同一份测量逻辑**放进库里（`neuron_lib::bench::harness`）
//! ⇒ ⇒ bench binary 改为**调用它** ⇒ ⇒ **一份真源** ⇒ ⇒ 「bench 报告里的
//! 那一格」与「服务里量出来的那一格」**不可能漂移**。
//!
//! # 三条纪律
//!
//! * **量不到也是读数** —— 「跑不起来」带**真因**（架构拒绝／权重不在／
//!   那条腿没编）⇒ ⇒ 它是**一行事实**，不是空白。
//! * **不许改全局环境** —— 权重目录通过**注册面用的那份根**递下去
//!   （`NeuronConfig::model_dirs`）⇒ ⇒ 不去 `set_var` 一个进程级变量 ⇒ ⇒
//!   服务进程里并发跑量不会互相踩（这一条与 bench binary 的旧做法**不同**
//!   —— 旧做法改的是进程级环境变量，在服务里是**竞态**）。
//! * **设备档是字符串** —— 与 [`super::selection::BenchCell`] 同一口径
//!   （不同引擎的档位表不一样 ⇒ ⇒ 用枚举会逼出一半引擎的「假档位」）。

use std::path::PathBuf;
use std::time::Instant;

use futures_util::StreamExt;

use crate::accel::DTypeChoice;
use crate::config::{DeviceSelection, NeuronConfig};
use crate::llm::{ChatMessage, ChatRequest, LlmImpl, LlmRuntimeRegistry};

use super::selection::BenchOutcome;

/// 与 `benches/model_bench.rs` 同一句提示 —— 那两份报告要并排读 ⇒ ⇒
/// **负载不许漂移**。
pub const LLM_PROMPT: &str = "用一句话解释什么是神经网络。";
/// 一次生成的上限（token）。
pub const MAX_TOKENS: u32 = 64;

/// 一格实测的**规格**（跑之前先说清要量什么）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellSpec {
    /// 读数表里的**模型 id**（落盘时用这一串 ⇒ ⇒ 与注册面同一口径）。
    pub model_id: String,
    /// 权重**目录**（服务面按模型 id 解析出它）。
    pub model_dir: PathBuf,
    /// 引擎腿。
    pub engine: LlmImpl,
    /// 设备档（引擎侧）。
    pub device: DeviceSelection,
    /// 设备档的**名字**（读数表里那一列：`cpu`／`vulkan`／`cuda`／…）。
    pub device_label: String,
}

/// 中位数（p50）—— 吞吐／延迟都报**中位数**，不报均值 ⇒ ⇒
/// 一两次抖动不会把结论带偏。
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx]
}

/// 那一句固定的请求（两次报告要能并排比）。
pub fn chat_request(model: &str) -> ChatRequest {
    ChatRequest {
        model: model.to_string(),
        messages: vec![ChatMessage {
            role: "user".to_string(),
            content: LLM_PROMPT.to_string(),
            reasoning_content: None,
        }],
        temperature: Some(0.0),
        max_tokens: Some(MAX_TOKENS),
        top_p: None,
        top_k: None,
        stream: true,
        stop: None,
    }
}

/// **跑一格** —— 量完就出读数（量不到也出读数，带真因）。
///
/// ⚠ **每格一个全新的注册表** ⇒ ⇒ 权重不会被上一格的热身**留在显存/内存
/// 里** ⇒ ⇒ 每一格的 `load_s` 才是真的。
pub async fn run_cell(spec: &CellSpec, warmup: usize, repeats: usize) -> BenchOutcome {
    // ⚠ **模型 id 按引擎分两种口径** —— candle／mnn 走**根**（注册面把
    //   `model_dirs` 递下去 ⇒ 加载面读**同一份**）；mistralrs／llamacpp
    //   把**目录本身**当 id。
    let model_id = match spec.engine.as_str() {
        "candle" | "mnn" => spec
            .model_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("model")
            .to_string(),
        _ => spec.model_dir.to_string_lossy().into_owned(),
    };

    let mut cfg = NeuronConfig::default();
    // ⚠ **根是「模型目录的上一级」** —— candle／mnn 那两条腿是**按 id 在根下
    //   找**的（`root.join(id)`／`root.join("llm").join(id)`）⇒ ⇒ 传模型目录
    //   本身会让它去找 `<模型目录>/<模型目录>` ⇒ ⇒ **权重找不到**（真机撞
    //   出来的：读面报「not found under …\\llm\\qwen2.5-0.5b\\qwen2.5-0.5b」）
    //   ⇒ ⇒ 传**上一级**，让 `root.join(id)` 正好落在模型目录上。
    cfg.model_dirs = vec![spec
        .model_dir
        .parent()
        .unwrap_or(&spec.model_dir)
        .to_path_buf()];
    let registry = LlmRuntimeRegistry::new(std::sync::Arc::new(cfg));
    // ⚠ **dtype 是显式的一格** —— `register` 的签名里它排在
    //   `required_memory_bytes` **前面** ⇒ ⇒ 少传一参就编不过。
    if let Err(e) = registry.register(
        model_id.clone(),
        spec.engine,
        spec.device,
        DTypeChoice::F32,
        0,
    ) {
        return BenchOutcome::Skipped {
            reason: format!("register refused: {e}"),
        };
    }

    let t_load = Instant::now();
    let rt = match registry.runtime_for(&model_id).await {
        Ok(rt) => rt,
        Err(e) => {
            let msg = e.message.clone();
            let load_s = t_load.elapsed().as_secs_f64();
            return classify_load_error(&msg, load_s);
        }
    };
    let load_s = t_load.elapsed().as_secs_f64();

    let mut tok_samples: Vec<f64> = Vec::new();
    let mut ttft_samples: Vec<f64> = Vec::new();
    let mut total_samples: Vec<f64> = Vec::new();
    for i in 0..(warmup + repeats) {
        let req = chat_request(&model_id);
        let t0 = Instant::now();
        let mut stream = match rt.chat_stream(req).await {
            Ok(s) => s,
            Err(e) => {
                return BenchOutcome::Failed {
                    reason: format!("chat_stream failed: {e}"),
                };
            }
        };
        let mut first: Option<f64> = None;
        let mut chunks = 0usize;
        while let Some(chunk) = stream.next().await {
            if first.is_none() {
                first = Some(t0.elapsed().as_secs_f64() * 1000.0);
            }
            for _choice in chunk.choices.iter() {
                chunks += 1;
            }
        }
        let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let first_ms = first.unwrap_or(total_ms);
        if i >= warmup {
            let decode_s = (total_ms - first_ms).max(0.0) / 1000.0;
            let tok_per_s = if decode_s > 0.0 {
                (chunks.saturating_sub(1)) as f64 / decode_s
            } else {
                0.0
            };
            tok_samples.push(tok_per_s);
            ttft_samples.push(first_ms);
            total_samples.push(total_ms);
        }
    }
    if tok_samples.is_empty() {
        return BenchOutcome::Failed {
            reason: "no measured iteration".to_string(),
        };
    }
    let mut tok_sorted = tok_samples.clone();
    tok_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut ttft_sorted = ttft_samples.clone();
    ttft_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut total_sorted = total_samples.clone();
    total_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    BenchOutcome::Measured {
        tok_per_s: percentile(&tok_sorted, 0.50),
        ttft_ms: percentile(&ttft_sorted, 0.50),
        load_s,
        total_ms: Some(percentile(&total_sorted, 0.50)),
    }
}

/// **真跑一格并落盘**（**一份真源** —— neuron's HTTP 面与端脑的代理面**都调它**）。
///
/// ⚠ **重跑替换旧读数**（同一个模型 × 引擎 × 设备档）⇒ ⇒ 不许让同一格在
///   盘上**越堆越多** ⇒ ⇒ 否则「哪一格最新」读不出来。
///
/// ⚠ **落盘失败**也要说真话 ⇒ ⇒ `saved` 那格是 `ok`／`failed` ＋ 真错。
pub async fn run_and_record(
    spec: &CellSpec,
    warmup: usize,
    repeats: usize,
) -> serde_json::Value {
    let outcome = run_cell(spec, warmup, repeats).await;
    let cell = crate::bench::selection::BenchCell {
        model_id: spec.model_id.clone(),
        engine: spec.engine.as_str().to_string(),
        device: spec.device_label.clone(),
        outcome,
        measured_at: now_secs(),
    };
    // ---- 落盘（**替换**同一格，不堆叠）----
    let mut index = crate::bench::selection::saved_index();
    index.cells.retain(|c| {
        !(c.model_id == cell.model_id
            && c.engine == cell.engine
            && c.device == cell.device)
    });
    index.push(cell.clone());
    let saved = index.save(&crate::bench::selection::index_path());
    let sel = crate::bench::selection::choose(&index, &spec.model_id, None);
    serde_json::json!({
        "object": "accel_bench_cell",
        "cell": {
            "model_id": cell.model_id,
            "engine": cell.engine,
            "device": cell.device,
            "outcome": &cell.outcome,
            "describe": cell.outcome.describe(),
            "measured_at": cell.measured_at,
        },
        "index_path": crate::bench::selection::index_path().display().to_string(),
        "saved": match &saved {
            Ok(()) => serde_json::json!("ok"),
            Err(_) => serde_json::json!("failed"),
        },
        "save_error": saved.err(),
        "selection": crate::bench::selection::selection_json(&sel),
    })
}

/// **跑一格**时出的错 —— **分两类**（参数不成立 vs 盘上没有）。
///
/// ⚠ **分两类不是为了好看** —— 两边（neuron's HTTP 面／端脑那一面）的状态码
///   不一样 ⇒ ⇒ 不分 ⇒ ⇒ 一边 400 一边 404 ⇒ ⇒ 客户端读不懂 ⇒ ⇒ 分。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BenchRunError {
    /// 请求本身不成立（缺引擎／认不出的设备档／stub 后端）。
    BadRequest(String),
    /// 盘上没有这份权重。
    NotFound(String),
}

/// 设备档字符串 → 枚举（**认不出来就是 None** —— 不猜）。
pub fn device_from_label(raw: &str) -> Option<crate::config::DeviceSelection> {
    use crate::config::DeviceSelection;
    match raw.trim().to_ascii_lowercase().as_str() {
        "cpu" => Some(DeviceSelection::Cpu),
        "cuda" | "gpu" | "nvidia" => Some(DeviceSelection::Nvidia),
        "metal" | "mps" | "apple" => Some(DeviceSelection::Apple),
        "vulkan" | "vk" => Some(DeviceSelection::Vulkan),
        "auto" => Some(DeviceSelection::Auto),
        _ => None,
    }
}

/// **从字符串参数跑一格**（**一份真源** —— neuron's HTTP 面与端脑那一面
/// **都调它**）⇒ ⇒ 两边的校验与执行**不可能漂**。
///
/// ⚠ **不许替用户挑引擎** —— 引擎必填 ⇒ ⇒ 缺了就是 400 ⇒ ⇒ 挑一个就
///   变成「我替你决定了跑哪条腿」⇒ ⇒ 读数不是用户要的那一格。
pub async fn run_from_labels(
    model: &str,
    engine: &str,
    device: &str,
    warmup: usize,
    repeats: usize,
) -> Result<serde_json::Value, BenchRunError> {
    let engine = crate::llm::LlmImpl::parse(engine).map_err(|e| {
        BenchRunError::BadRequest(format!("引擎腿认不出来：{e}"))
    })?;
    if matches!(engine, crate::llm::LlmImpl::Stub) {
        return Err(BenchRunError::BadRequest(
            "stub 是测试专用的后端 ⇒ ⇒ 不许拿它跑实测".to_string(),
        ));
    }
    let device_label = if device.trim().is_empty() {
        "auto".to_string()
    } else {
        device.trim().to_string()
    };
    let device = device_from_label(&device_label).ok_or_else(|| {
        BenchRunError::BadRequest(format!(
            "设备档认不出来：{device_label}（认得的是 cpu／cuda／nvidia／metal／apple／vulkan／auto）"
        ))
    })?;
    let model_dir = resolve_model_dir(model).ok_or_else(|| {
        BenchRunError::NotFound(format!(
            "盘上找不到这份权重：{model}（查过模型库各根 ＋ 绝对路径）"
        ))
    })?;
    let model_id = model_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(model)
        .to_string();
    let spec = CellSpec {
        model_id,
        model_dir,
        engine,
        device,
        device_label,
    };
    Ok(run_and_record(&spec, warmup, repeats).await)
}

/// 模型 id → 权重目录（**查过的每一处都要在错误里说清**）。
///
/// ⚠ **这一格归 [`crate::model_dirs`] 那一份真源** —— 候选子目录、根的优先级、
///   「什么算一个模型目录」**三处不许各说各话** ⇒ ⇒ 执行面与加载面与注册面
///   **必然落在同一个目录上**。
///
/// ⚠ **绝对路径也算** —— 用户可能直接把盘上那个目录指过来 ⇒ ⇒ 先试它。
pub fn resolve_model_dir(model: &str) -> Option<PathBuf> {
    crate::model_dirs::find_model_dir(model)
}

/// Unix 秒（读数时刻）。
pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 把「这个引擎读不了这个架构」与「真的炸了」**分开** —— 拒绝是**矩阵里的
/// 一行事实**，不是失败。
pub fn classify_load_error(msg: &str, load_s: f64) -> BenchOutcome {
    let lower = msg.to_ascii_lowercase();
    let refusal_markers = [
        "not supported by the candle backend",
        "not supported",
        "cannot serve",
        "does not fit on the devices",
        "no such file or directory",
        "not found",
        "no module for",
        "unsupported model type",
        "moe",
    ];
    if refusal_markers.iter().any(|m| lower.contains(m)) {
        return BenchOutcome::Skipped {
            reason: format!("{msg} (after {load_s:.1}s)"),
        };
    }
    BenchOutcome::Failed {
        reason: format!("{msg} (after {load_s:.1}s)"),
    }
}
