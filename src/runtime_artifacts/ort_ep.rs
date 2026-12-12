//! ORT 执行提供方（EP）接线：按计划 append EP 集合，失败降一档并保留失败原因原文。
//!
//! 机制（代码级依据见交回件）：
//!   · ort 是 load-dynamic ⇒ 一次进程只 LoadLibrary 一份 onnxruntime.dll
//!     ⇒ ⇒ **一次只激活一个 EP 集合**（DirectML 与 CUDA 不可并存）；
//!   · EP 注册用的是 error_on_failure ⇒ 注册失败会**把原始错误文本带回来**
//!     （"Error attempting to load symbol ..." / ORT 自己的失败原因），
//!     本模块把它原样交给上层，**降一档**（CPU）而不是把它吞掉；
//!   · dylib 是进程级 OnceLock ⇒ 换 dll **必须重启进程**（下次启动生效）。

use super::plan::EpTier;

/// 一次 EP 挂载的结果。
#[derive(Debug, Clone)]
pub struct EpAttempt {
    /// 想要的档位。
    pub tier: EpTier,
    /// 是不是挂上了（false ⇒ 已降档）。
    pub attached: bool,
    /// 失败原因**原文**（挂上了就是 None）。
    pub reason: Option<String>,
}

/// 按档位给出 EP 列表（**只给这一档** —— 一次只激活一个 EP 集合）。
#[cfg(feature = "ort")]
pub fn ep_dispatch(tier: EpTier) -> Vec<ort::ep::ExecutionProviderDispatch> {
    use ort::ep;
    match tier {
        // CPU 是 onnxruntime 的默认 EP ⇒ 不用显式 append。
        EpTier::Cpu => Vec::new(),
        // CUDA / TensorRT —— ⚠ 这一档是**整套原子替换**：onnxruntime.dll（CUDA EP 版）
        // 与 cudart / cuBLAS / cuFFT / cuDNN 9 ABI 锁定 ⇒ ⇒ 只换 onnxruntime.dll
        // **不构成** CUDA 档（见 plan.rs 的完整性判据）。
        EpTier::Cuda => vec![ep::CUDA::default().build()],
        // OpenVINO 插件 EP，device_type=NPU（真正的 Intel NPU 路）。
        EpTier::OpenVinoNpu => {
            vec![ep::OpenVINO::default().with_device_type("NPU").build()]
        }
        // DirectML（DX12 设备：核显也在这）。
        EpTier::DirectMl => vec![ep::DirectML::default().build()],
    }
}

/// 把这一档的 EP 挂到 builder 上。
///
/// 挂不上 ⇒ **降一档**（返回没挂 EP 的 builder ＋ 失败原因原文）。
#[cfg(feature = "ort")]
pub fn attach_ep(
    builder: ort::session::builder::SessionBuilder,
    tier: EpTier,
) -> (ort::session::builder::SessionBuilder, EpAttempt) {
    let eps = ep_dispatch(tier);
    if eps.is_empty() {
        return (
            builder,
            EpAttempt {
                tier,
                attached: true,
                reason: None,
            },
        );
    }
    // error_on_failure ⇒ 注册失败把**原始原因**带回来（默认是静默吞掉）。
    let eps: Vec<ort::ep::ExecutionProviderDispatch> =
        eps.into_iter().map(|e| e.error_on_failure()).collect();
    match builder.with_execution_providers(eps) {
        Ok(b) => (
            b,
            EpAttempt {
                tier,
                attached: true,
                reason: None,
            },
        ),
        Err(e) => {
            let reason = format!("{e}");
            // ort 的错误里带着 builder ⇒ 拿回来继续用（降一档到 CPU）。
            let builder = e.recover();
            (
                builder,
                EpAttempt {
                    tier,
                    attached: false,
                    reason: Some(reason),
                },
            )
        }
    }
}

/// 建一个不带任何 EP 的 builder（**降档用** —— 走 onnxruntime 的默认 CPU EP）。
#[cfg(feature = "ort")]
pub fn plain_builder() -> Result<ort::session::builder::SessionBuilder, String> {
    use ort::session::Session;
    use ort::session::builder::GraphOptimizationLevel;
    let builder = Session::builder().map_err(|e| format!("ort builder: {e}"))?;
    builder
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| format!("ort optimization level: {e}"))
}
