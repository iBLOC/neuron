//! onnxruntime-backed session for the PP-OCR graphs, via the ort crate.
//!
//! Unlike tract — which bakes one compiled plan per concrete input shape and
//! needs the super::paddle_runtime::TractPlanCache — onnxruntime runs
//! dynamic shapes natively: one Session per graph serves every (h, w) the
//! export declares. That removes the per-shape compile cost entirely and is
//! why ort is the designated fast executor (parity + speed verified
//! against onnxruntime 1.28 / ort 2.0.0-rc.13 on 2026-10-09).
//!
//! ort's Session::run takes &mut self, so concurrent requests would
//! serialize on one session; the SessionPool keeps pool_size sessions
//! per graph so concurrent requests each get their own.
//!
//! ## EP 选择（2026-12-13 那一刀接上的）
//!
//! * **按配置 append EP 集合**：CPU / DirectML / OpenVINO(NPU) / CUDA-TensorRT
//!   —— 由 crate::runtime_artifacts 的「EP 计划」决定（按设备能力算，见该模块）。
//! * **一次只激活一个 EP 集合**：ort 是 load-dynamic，一次进程只 LoadLibrary
//!   一份 onnxruntime.dll ⇒ ⇒ DirectML 与 CUDA 不可并存。
//! * **换 dll 必须重启进程**：ort 的 dylib 是进程级 OnceLock（首次建 Session 时
//!   LoadLibrary 一次）⇒ ⇒ 「运行时选档」在体验上是**下次启动生效**，不是热切换。
//! * **EP 初始化失败 ⇒ 降一档（CPU）＋ 把失败原因原文写出来**（不许吞掉）。

use std::path::Path;

use ort::session::Session;
use ort::value::Tensor;

use crate::llm::NeuronError;

use super::paddle_runtime::OcrSession;

/// Default sessions per graph when NEURON_OCR_SESSIONS is unset. Each
/// onnxruntime session already fans out across cores intra-op, so more
/// sessions help concurrent-request latency isolation, not raw throughput.
pub const DEFAULT_POOL_SIZE: usize = 2;

pub struct OrtGraphSession {
    sessions: SessionPool<Session>,
}

impl OrtGraphSession {
    /// 打开一组会话（每个图一份）。
    ///
    /// **先跑 EP 计划**（crate::runtime_artifacts::ep::prepare）—— 它按设备能力算出
    /// 本机该用哪一档，并在**第一次触碰 ort 之前**把 ORT_DYLIB_PATH 定下来
    /// （dylib 是进程级 OnceLock ⇒ 本次启动选定后不再变；要换档得重启进程）。
    pub fn open(model_path: &Path, pool_size: usize) -> Result<Self, NeuronError> {
        let pool_size = pool_size.max(1);
        let runtime = crate::runtime_artifacts::ep::prepare()
            .map_err(|e| NeuronError::invalid_input(format!("运行物运行时准备失败：{e}")))?;
        for line in crate::runtime_artifacts::summary_lines(runtime) {
            tracing::info!("[neuron] {line}");
        }
        // ⚠ **显存余量判据**（2026-12-24）—— 进程级计划（prepare()）那一刻**还不知道**
        //   要跑哪个模型 ⇒ ⇒ 这里用**这个模型在盘上的真实字节**再算一次：
        //   显存不够 ⇒ 这一档不成立 ⇒ ⇒ 落到 CPU 档（回落不 panic）。
        //   ⚠ ORT_DYLIB_PATH **不动**（dylib 是进程级 OnceLock）⇒ ⇒ 回落＝不挂 CUDA EP，
        //   仍然是同一份 onnxruntime.dll（CUDA-EP 版里本来就有 CPU EP）。
        let required_bytes = model_bytes_on_disk(model_path);
        let tier = if required_bytes > 0 {
            let recheck = crate::runtime_artifacts::ep::plan_for_required_bytes(runtime, required_bytes);
            for u in &recheck.unavailable {
                tracing::info!("[neuron] 按模型体量（{required_bytes} B）复核 EP 计划：{u}");
            }
            recheck.tier
        } else {
            runtime.plan.tier
        };
        let mut sessions = Vec::with_capacity(pool_size);
        for i in 0..pool_size {
            let session = open_session(model_path, tier)?;
            tracing::debug!(graph = %model_path.display(), slot = i, "ocr: opened ort session");
            sessions.push(session);
        }
        Ok(Self {
            sessions: SessionPool::new(sessions),
        })
    }
}

/// 这个模型在盘上的真实字节（图 ＋ 外部权重 .data）。
///
/// ⚠ 为什么要算它：**显存余量判据**要拿「要装下多少」和「可用多少」比。
fn model_bytes_on_disk(model_path: &Path) -> u64 {
    let mut total = std::fs::metadata(model_path).map(|m| m.len()).unwrap_or(0);
    if let Some(stem) = model_path.file_stem() {
        let data = model_path.with_file_name(format!("{}.data", stem.to_string_lossy()));
        if let Ok(m) = std::fs::metadata(&data) {
            total += m.len();
        }
    }
    total
}

/// 按 EP 计划建一个会话。
///
/// EP 初始化失败（设备不在／驱动不在／dll 里没有这个 EP）⇒ **降一档到 CPU**，
/// 并把**失败原因原文**写进日志（用户可见输出里也会带同一句）。
fn open_session(
    model_path: &Path,
    tier: crate::runtime_artifacts::EpTier,
) -> Result<Session, NeuronError> {
    use crate::runtime_artifacts::ort_ep;

    let builder = ort_ep::plain_builder()
        .map_err(|e| NeuronError::invalid_input(format!("ort builder: {e}")))?;
    // ⚠ **卡级序号**（2026-12-24 第 0 期）—— 默认 0 ⇒ ⇒ **行为逐字不变**。
    let device_index = crate::accel::requested_device_index();
    let (mut builder, attempt) = ort_ep::attach_ep(builder, tier, device_index);
    if let Some(reason) = attempt.reason.as_deref() {
        tracing::warn!(
            "ort: EP {} 初始化失败 ⇒ 降一档到 CPU（失败原因原文）：{reason}",
            attempt.tier.label()
        );
        // ⚠ **进可查询状态**（2026-12-24）—— 光有日志不够，用户要查得到。
        crate::runtime_artifacts::record_degrade("ort", attempt.tier.label(), "CPU", reason);
    }
    match builder.commit_from_file(model_path) {
        Ok(session) => Ok(session),
        Err(e) => {
            if attempt.attached && tier != crate::runtime_artifacts::EpTier::Cpu {
                // EP 挂上了但建会话失败 ⇒ 重建一个不带 EP 的 builder，降档到 CPU。
                tracing::warn!(
                    "ort: EP {} 建会话失败 ⇒ 降一档到 CPU（失败原因原文）：{e}",
                    tier.label()
                );
                crate::runtime_artifacts::record_degrade("ort", tier.label(), "CPU", &e.to_string());
                let mut fallback = ort_ep::plain_builder().map_err(|e2| {
                    NeuronError::invalid_input(format!("ort fallback builder: {e2}"))
                })?;
                fallback
                    .commit_from_file(model_path)
                    .map_err(|e2| NeuronError::invalid_input(format!(
                        "ort load {} (CPU 降档后仍失败): {e2}",
                        model_path.display()
                    )))
            } else {
                Err(NeuronError::invalid_input(format!(
                    "ort load {} (is it prepped with cargo run --release --example prep_onnx_refactor -- --tool ppocr?): {e}",
                    model_path.display()
                )))
            }
        }
    }
}

impl OcrSession for OrtGraphSession {
    fn run(&self, chw: Vec<f32>, h: u32, w: u32) -> Result<(Vec<f32>, Vec<usize>), NeuronError> {
        self.sessions.with(|session| {
            let input = Tensor::from_array((vec![1i64, 3, h as i64, w as i64], chw))
                .map_err(|e| NeuronError::invalid_input(format!("ort input tensor: {e}")))?;
            let outputs = session
                .run(ort::inputs![input])
                .map_err(|e| NeuronError::new(format!("ort run: {e}")))?;
            let (shape, data) = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| NeuronError::new(format!("ort extract: {e}")))?;
            Ok((data.to_vec(), shape.iter().map(|d| *d as usize).collect()))
        })
    }

    fn name(&self) -> &'static str {
        "ort"
    }
}

/// Fixed-size checkout pool: with blocks until a slot is free and hands
/// it back on scope exit.
///
/// The implementation lives in crate::ort_pool — the Ming-3.0
/// CAM++ extractor needs the same shape, and one shape of "how do we share
/// an ort session" is cheaper than two.
pub(crate) use crate::ort_pool::SessionPool;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn pool_never_exceeds_capacity_under_concurrency() {
        let pool = Arc::new(SessionPool::new(vec![0usize, 0usize])); // 2 slots
        let live = Arc::new(AtomicUsize::new(0));
        let max_live = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..8 {
            let (pool, live, max_live) =
                (Arc::clone(&pool), Arc::clone(&live), Arc::clone(&max_live));
            handles.push(std::thread::spawn(move || {
                pool.with(|slot: &mut usize| {
                    let now = live.fetch_add(1, Ordering::SeqCst) + 1;
                    max_live.fetch_max(now, Ordering::SeqCst);
                    *slot += 1; // mark the slot in use
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    live.fetch_sub(1, Ordering::SeqCst);
                });
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(
            max_live.load(Ordering::SeqCst),
            2,
            "pool leaked past capacity"
        );
    }

    #[test]
    fn pool_items_return_after_panic_scope_exit() {
        // A panicking closure must not lose the slot. with() returns the
        // item via the guard's Drop even if f unwinds... except we run f
        // outside the guard drop path — verify a panicked f still returns
        // the item for the next caller.
        let pool = SessionPool::new(vec![7usize]);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // with() itself would propagate the panic after Drop ran; call
            // with and let the panic unwind through it.
            let _ = pool.with(|_slot| -> () {
                panic!("boom");
            });
        }));
        assert!(result.is_err());
        // The slot must be back: this call proceeds without hanging.
        let v = pool.with(|slot| *slot);
        assert_eq!(v, 7);
    }
}
