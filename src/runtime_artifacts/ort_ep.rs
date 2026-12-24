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

/// 按档位给出 EP 列表（**只给这一档** —— 一次只激活一个 EP 集合），
/// **并把卡级序号接上**（`device_index` ＝ 指名第 n 张卡）。
///
/// ⚠ **卡级口径**（2026-12-24 第 0 期）：CUDA／ROCm 的 EP **支持** `device_id`
///   （上游 `with_device_id`）⇒ ⇒ 指名卡**真的**传到了上游；
///   **DirectML／OpenVINO 不支持** ⇒ ⇒ 那两档**不受**卡级序号影响
///   ⇒ ⇒ 上层要**如实说**，不许假装「指到了第 n 张卡」。
#[cfg(feature = "ort")]
pub fn ep_dispatch(tier: EpTier, device_index: u32) -> Vec<ort::ep::ExecutionProviderDispatch> {
    use ort::ep;
    match tier {
        // CPU 是 onnxruntime 的默认 EP ⇒ 不用显式 append。
        EpTier::Cpu => Vec::new(),
        // CUDA / TensorRT —— ⚠ 这一档是**整套原子替换**：onnxruntime.dll（CUDA EP 版）
        // 与 cudart / cuBLAS / cuFFT / cuDNN 9 ABI 锁定 ⇒ ⇒ 只换 onnxruntime.dll
        // **不构成** CUDA 档（见 plan.rs 的完整性判据）。
        EpTier::Cuda => vec![ep::CUDA::default()
            .with_device_id(device_index as i32)
            .build()],
        // ROCm EP（AMD）—— ⚠ **入口留好，但本 build 没开 ort 的 rocm feature**
        // ⇒ ⇒ `ep::ROCm` 这个类型今天压根不存在 ⇒ ⇒ 第 3 期才开。
        EpTier::Rocm => rocm_ep_dispatch(device_index),
        // OpenVINO 插件 EP，device_type=NPU（真正的 Intel NPU 路）。
        EpTier::OpenVinoNpu => {
            vec![ep::OpenVINO::default().with_device_type("NPU").build()]
        }
        // DirectML（DX12 设备：核显也在这）。
        EpTier::DirectMl => vec![ep::DirectML::default().build()],
    }
}

/// **ROCm EP 的分派**（入口留好；今天没开 `ort` 的 `rocm` feature ⇒ ⇒ 空集）。
///
/// ⚠ **为什么拆成两个 cfg 互斥的函数** —— 在**同一个**函数里写两个 `#[cfg]` 块时，
///   开着的那一块会落在**语句位**（值被丢掉）⇒ ⇒ 函数体就没有尾表达式了
///   ⇒ ⇒ 那一档一开就编不过 ⇒ ⇒ 这里用两个互斥的函数定义（各自有尾表达式）。
#[cfg(all(feature = "ort", feature = "ort-rocm"))]
fn rocm_ep_dispatch(device_index: u32) -> Vec<ort::ep::ExecutionProviderDispatch> {
    vec![ort::ep::ROCm::default()
        .with_device_id(device_index as i32)
        .build()]
}

/// **今天这一档走不到**（`ort` 没开 `rocm` feature ⇒ ⇒ `ep::ROCm` 不存在）。
#[cfg(all(feature = "ort", not(feature = "ort-rocm")))]
fn rocm_ep_dispatch(_device_index: u32) -> Vec<ort::ep::ExecutionProviderDispatch> {
    Vec::new()
}

/// **把 EP 绑到第 n 张卡上**（上游 `ort::ep::set_gpu_device`）。
///
/// ⚠ **上游口径**：只对 **CUDA** 与 **ROCm** 生效（上游注释逐字："This only works
///   for CUDA & ROCm"）⇒ ⇒ DirectML／OpenVINO **不受**卡级序号影响
///   ⇒ ⇒ 那一格要**如实说**（不许假装指到了第 n 张卡）。
/// ⚠ **进程级全局设置** ⇒ ⇒ 必须在**建会话之前**调。
#[cfg(feature = "ort")]
pub fn apply_gpu_device(tier: EpTier, device_index: u32) -> Option<String> {
    match tier {
        EpTier::Cuda | EpTier::Rocm => {}
        _ => return None,
    }
    match ort::ep::set_gpu_device(device_index as i32) {
        Ok(()) => None,
        Err(e) => Some(format!("ort set_gpu_device({device_index}) 失败：{e}")),
    }
}

/// **读回** EP 实际用的卡级序号（上游 `ort::ep::get_gpu_device`）。
///
/// ⚠ **读不到就是读不到** ⇒ ⇒ 返回 `None`（= 没说），不许拿请求值冒充读数。
#[cfg(feature = "ort")]
pub fn read_gpu_device() -> Option<u32> {
    ort::ep::get_gpu_device().ok().map(|v| v.max(0) as u32)
}

/// 把这一档的 EP 挂到 builder 上。
///
/// 挂不上 ⇒ **降一档**（返回没挂 EP 的 builder ＋ 失败原因原文）。
#[cfg(feature = "ort")]
pub fn attach_ep(
    builder: ort::session::builder::SessionBuilder,
    tier: EpTier,
    device_index: u32,
) -> (ort::session::builder::SessionBuilder, EpAttempt) {
    // ⚠ **卡级绑定**（2026-12-24 第 0 期）—— 先把 EP 绑到第 n 张卡
    // （只对 CUDA／ROCm 有意义 ⇒ ⇒ 别的档这一格是 no-op）。
    let device_reason = apply_gpu_device(tier, device_index);
    let eps = ep_dispatch(tier, device_index);
    if eps.is_empty() {
        // ⚠ **这一档压根没有 EP** ⇒ ⇒ 把「这一腿在不在卡上」**照实说**：
        //   · CPU 档 ⇒ ⇒ 确定不在卡上（onnxruntime 的默认 EP 就是 CPU）；
        //   · ROCm 档但本 build 没开 rocm feature ⇒ ⇒ `ep::ROCm` 不存在
        //     ⇒ ⇒ 这一档**没绑上**（**不是**「在 CPU 上」）。
        let (state, note) = match tier {
            EpTier::Cpu => (
                "absent",
                "这一档是 CPU（onnxruntime 的默认 EP）⇒ ⇒ 这一腿**没落在卡上**".to_string(),
            ),
            EpTier::Rocm => (
                "undetectable",
                "本 build **没开** ort 的 rocm feature ⇒ ⇒ `ep::ROCm` 这个类型压根不存在 ⇒ ⇒ 这一档**没绑上**（**不是**「在 CPU 上」）".to_string(),
            ),
            _ => (
                "undetectable",
                "这一档没有 EP 集合可挂 ⇒ ⇒ 读不到卡级绑定".to_string(),
            ),
        };
        crate::accel::report_device_binding(crate::accel::DeviceBinding {
            backend: "ort".to_string(),
            slot: "ort".to_string(),
            requested_device_index: Some(device_index),
            bound_device_index: None,
            state: state.to_string(),
            note: Some(note),
        });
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
        Ok(b) => {
            // ⚠ **读回**（上游读数，不是请求值）—— 这一格读的是 onnxruntime 自己
            // 报告的「当前 GPU 设备」⇒ ⇒ 读不到就报「读不到」。
            let bound = match tier {
                EpTier::Cuda | EpTier::Rocm => read_gpu_device(),
                _ => None,
            };
            crate::accel::report_device_binding(crate::accel::DeviceBinding {
                backend: "ort".to_string(),
                slot: "ort".to_string(),
                requested_device_index: Some(device_index),
                bound_device_index: bound,
                state: match tier {
                    EpTier::Cuda | EpTier::Rocm => {
                        if bound.is_some() {
                            "measured".to_string()
                        } else {
                            "undetectable".to_string()
                        }
                    }
                    // ⚠ **DirectML／OpenVINO 确实在 GPU 上**（EP 挂上了）
                    //   ⇒ ⇒ 说「没绑卡」是**谎话** ⇒ ⇒ 它们只是**读不到**卡号。
                    _ => "undetectable".to_string(),
                },
                note: Some(match (&device_reason, bound, tier) {
                    (Some(reason), _, _) => reason.clone(),
                    (None, Some(b), _) => format!(
                        "ort 上游读回：当前 GPU 设备 ＝ {b}（ORT/CUDA 编号空间，与本面 `gpu:<n>` 未必同序）"
                    ),
                    (None, None, EpTier::Cuda | EpTier::Rocm) => {
                        "ort 上游**读不回**当前 GPU 设备 ⇒ ⇒ 卡号这一格**读不到**（**不等于**「没绑卡」）"
                            .to_string()
                    }
                    (None, None, _) => {
                        "这一档**不受**卡级序号影响（上游只对 CUDA／ROCm 生效）⇒ ⇒ 指名第 N 张**没有**生效 ⇒ ⇒ 卡号这一格**读不到**"
                            .to_string()
                    }
                }),
            });
            (
                b,
                EpAttempt {
                    tier,
                    attached: true,
                    reason: None,
                },
            )
        }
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
