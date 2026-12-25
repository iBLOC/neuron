//! EP 计划：**按设备能力算出这一次该用哪一档**（纯函数，可单测）。
//!
//! 三条硬语义写在代码里（不许只写在文档里）：
//!
//! 1. **一次只激活一个 EP 集合** —— ort 是 load-dynamic，一次只 LoadLibrary 一份
//!    onnxruntime.dll ⇒ ⇒ DirectML 与 CUDA **不可并存** ⇒ ⇒ 计划只给出一个集合。
//! 2. **换 dll 必须重启进程** —— ort 的 dylib 是进程级 OnceLock（首次建 Session 时
//!    LoadLibrary 一次）⇒ ⇒ 换 EP 集合在体验上是「下次启动生效」，不是热切换。
//! 3. **CUDA 那一档是整套原子替换** —— onnxruntime.dll（CUDA EP 版）与
//!    cudart / cuBLAS / cuFFT / cuDNN 9 是 ABI 锁定的一套 ⇒ ⇒ 缺一件就不算这一档，
//!    **不许出现「只换 onnxruntime.dll 就算 CUDA 生效」的路径**。
//!
//! 优先级（**规范裁决，未实跑**）：CUDA ＞ OpenVINO-NPU ＞ DirectML ＞ CPU。
//! 理由见 EP_SET_PRIORITY_NOTE。

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::device::{DeviceFacts, VramFacts};
use super::manifest::{DeviceClass, Manifest, Platform};

/// 档位（ORT EP 那一层）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpTier {
    /// CPU（永远兜底）。
    Cpu,
    /// DirectML（DX12 设备，核显也在这）。
    DirectMl,
    /// OpenVINO（device_type=NPU）。
    OpenVinoNpu,
    /// CUDA / TensorRT。
    Cuda,
    /// ROCm（AMD）—— **入口留好**（第 3 期才开 `ort` 的 `rocm` feature）。
    ///
    /// ⚠ 今天**没有任何选档逻辑**会选到它 ⇒ ⇒ 加它只为把「怎么接」写清楚。
    Rocm,
}

impl EpTier {
    /// 档位的中文名（进用户可见输出）。
    pub fn label(&self) -> &'static str {
        match self {
            EpTier::Cpu => "CPU",
            EpTier::DirectMl => "DirectML",
            EpTier::OpenVinoNpu => "OpenVINO（NPU）",
            EpTier::Cuda => "CUDA / TensorRT",
            EpTier::Rocm => "ROCm（AMD）",
        }
    }
}

/// 优先级裁决的书面理由（会进用户可见输出与交回件）。
pub const EP_SET_PRIORITY_NOTE: &str = concat!(
    "优先级：CUDA ＞ OpenVINO-NPU ＞ DirectML ＞ CPU。",
    "理由：① 专用加速器优先于共享图形设备 —— CUDA 落在 NVIDIA 独显，OpenVINO-NPU 落在 NPU，",
    "而 DirectML 多数落在核显；② 评估报告 §3.4 的 Vision/OCR 链已把 ort/OpenVINO-NPU 排在 ",
    "ort/DirectML 之前，本计划把那条链补进 §5.4 的 dll 级排序；③ CPU 是永远兜底（零额外运行物、离线可用）。",
    "⚠ 这是**规范裁决而非实测排序** —— 本刀未实跑任何 EP 档（未下载大文件、未在本机做 EP 对比）；",
    "排序集中在 EP 集合的 priority 字段一处，实测后可改这一处。"
);

/// 已解析到位的运行物。
#[derive(Debug, Clone)]
pub struct ResolvedArtifact {
    /// 落盘路径。
    pub path: PathBuf,
    /// 来源（cache / offline / bundled）。
    pub source: &'static str,
}

/// 计划输入（**纯数据**，不含 I/O）。
#[derive(Debug, Clone)]
pub struct EpPlanInput {
    /// 目标平台。
    pub platform: Platform,
    /// 用户显式点名的 EP 集合（env NEURON_ORT_EP）。
    pub requested: Option<String>,
    /// 设备事实。
    pub facts: DeviceFacts,
    /// 已解析到位的运行物（artifact id → 落盘路径）。
    pub resolved: BTreeMap<String, ResolvedArtifact>,
    /// 显存事实（**测得到才有**；None ＝ 没探到）。
    ///
    /// ⚠ 「有卡」不等于「这张卡装得下」⇒ ⇒ 选档要看余量。
    pub vram: Option<VramFacts>,
    /// 这一档**要装下的字节**（模型体量那一侧给的；None ＝ 此刻还不知道）。
    ///
    /// ⚠ 进程级计划（`prepare()`）那一刻通常还**不知道**要跑哪个模型
    /// ⇒ ⇒ 那时只判「有没有卡 ＋ 余量是不是 0」；
    /// ⇒ ⇒ 知道体量的调用方用 `ep::plan_for_required_bytes()` 再算一次。
    pub required_vram_bytes: Option<u64>,
}

impl EpPlanInput {
    pub fn new(platform: Platform, facts: DeviceFacts) -> Self {
        EpPlanInput {
            platform,
            requested: None,
            facts,
            resolved: BTreeMap::new(),
            vram: None,
            required_vram_bytes: None,
        }
    }
}

/// EP 计划的结果。
#[derive(Debug, Clone)]
pub struct EpPlan {
    /// 选中的 EP 集合 id（None ＝ 没有可用的加速集合，只能用系统那份 ORT）。
    pub selected_set: Option<String>,
    /// 选中的档位。
    pub tier: EpTier,
    /// 选中的 onnxruntime.dll 落盘路径（None ＝ 用系统那份）。
    pub dylib: Option<PathBuf>,
    /// 为什么这么选。
    pub reasons: Vec<String>,
    /// 更高档为什么没选上。
    pub unavailable: Vec<String>,
    /// 考虑过的集合（按优先级）。
    pub considered: Vec<String>,
    /// 显存事实（**测得到才有**；None ＝ 没探到）。
    pub vram: Option<VramFacts>,
    /// 换 EP 集合是否需要重启进程。
    pub restart_required: bool,
}

impl EpPlan {
    /// 这一档是不是 CPU（兜底）。
    pub fn is_cpu(&self) -> bool {
        self.tier == EpTier::Cpu
    }

    /// 用户可见的一句话说明。
    pub fn summary(&self) -> String {
        match &self.selected_set {
            Some(set) => format!(
                "ONNX Runtime 执行提供方：{}（EP 集合 {}）",
                self.tier.label(),
                set
            ),
            None => format!(
                "ONNX Runtime 执行提供方：{}（系统默认的 onnxruntime.dll）",
                self.tier.label()
            ),
        }
    }
}

fn tier_of(class: DeviceClass) -> EpTier {
    match class {
        DeviceClass::Cpu => EpTier::Cpu,
        DeviceClass::Dx12Gpu => EpTier::DirectMl,
        DeviceClass::IntelNpu => EpTier::OpenVinoNpu,
        DeviceClass::NvidiaGpu => EpTier::Cuda,
        DeviceClass::AcceleratorLibrary => EpTier::Cpu,
    }
}

/// 按设备能力算出 EP 计划（**纯函数** —— 不读盘、不联网）。
pub fn plan_ep_set(input: &EpPlanInput, manifest: &Manifest) -> EpPlan {
    let mut reasons: Vec<String> = Vec::new();
    let mut unavailable: Vec<String> = Vec::new();

    let mut candidates: Vec<&super::manifest::EpSet> = manifest.ep_sets_for(input.platform);
    // 用户点名的集合排最前（点名的优先 ⇒ 不偷偷改主）。
    if let Some(req) = input.requested.as_deref() {
        if let Some(pos) = candidates.iter().position(|s| s.id == req) {
            let picked = candidates.remove(pos);
            candidates.insert(0, picked);
            reasons.push(format!("用户点名了 EP 集合 {req} ⇒ 优先尝试它"));
        } else {
            unavailable.push(format!("点名的 EP 集合 {req} 不在清单里 ⇒ 忽略该点名"));
        }
    }
    let considered: Vec<String> = candidates.iter().map(|s| s.id.clone()).collect();

    // ⚠ 显存事实**先说在脸上** —— 「探不到」与「不够」是两件事（不许混成一句）。
    if let Some(vram) = &input.vram {
        reasons.push(format!("显存事实：{}", vram.note));
        if vram.free_bytes.is_none() {
            reasons.push(
                "⚠ 显存余量**未测到** ⇒ ⇒ 这一格不参与选档（探不到 ≠ 不够；真不够时下面那一档会写明）"
                    .to_string(),
            );
        }
    }

    let mut selected: Option<&super::manifest::EpSet> = None;
    let mut dylib: Option<PathBuf> = None;

    for set in candidates {
        // 设备前提：探不到 ⇒ 不选（保守），并把"探不到"写进原因。
        match set.device_class {
            DeviceClass::NvidiaGpu if !input.facts.nvidia_present => {
                unavailable.push(format!(
                    "EP 集合 {}（{}）没选：本机未探到 NVIDIA 设备",
                    set.id,
                    set.title
                ));
                continue;
            }
            DeviceClass::IntelNpu if !input.facts.intel_npu_present => {
                unavailable.push(format!(
                    "EP 集合 {}（{}）没选：本机未探到 Intel NPU 驱动（探不到就说探不到）",
                    set.id,
                    set.title
                ));
                continue;
            }
            _ => {}
        }

        // ⚠ **显存余量判据**（2026-12-24）—— 「有卡」不等于「这张卡装得下」。
        //
        // 判据两条，都按**测到的**读数判（没测到 ⇒ 不判，见下面那条 reason）：
        //   ❶ 知道的可用显存 < 这一档要装下的字节 ⇒ ⇒ 选它就是选一个装不下的档；
        //   ❷ 可用显存是 0 ⇒ ⇒ 这张卡此刻根本腾不出地方。
        if set.device_class == DeviceClass::NvidiaGpu {
            if let Some(vram) = &input.vram {
                match (vram.free_bytes, input.required_vram_bytes) {
                    (Some(free), Some(required)) if required > free => {
                        unavailable.push(format!(
                            "EP 集合 {}（{}）没选：显存余量不足（这一档要 {} MiB，本机可用 {} MiB）",
                            set.id,
                            set.title,
                            required / (1024 * 1024),
                            free / (1024 * 1024)
                        ));
                        continue;
                    }
                    (Some(0), _) => {
                        unavailable.push(format!(
                            "EP 集合 {}（{}）没选：这张卡的可用显存是 0（显存被占满）",
                            set.id, set.title
                        ));
                        continue;
                    }
                    _ => {}
                }
            }
        }

        // 完整性：这一套在**本平台**上必须整套在位
        // （跨平台的成员不算缺 —— 例如 Windows 的 CUDA 成员不挡 Linux 的计划）。
        let missing: Vec<String> = set
            .members
            .iter()
            .filter(|m| {
                manifest
                    .artifact(m)
                    .map(|a| a.platform == input.platform)
                    .unwrap_or(false)
                    && !input.resolved.contains_key(*m)
            })
            .cloned()
            .collect();
        if !missing.is_empty() {
            let how = if set.swap_mode == super::manifest::SwapMode::WholeSet {
                "这一档是整套原子替换（ABI 锁定），缺一件就不成立"
            } else {
                "运行物未安装"
            };
            unavailable.push(format!(
                "EP 集合 {}（{}）没选：{}（缺 {}）",
                set.id,
                set.title,
                how,
                missing.join("、")
            ));
            continue;
        }

        selected = Some(set);
        reasons.push(format!(
            "EP 集合 {}（{}）整套在位 ⇒ 选它（换档机制：{}）",
            set.id,
            set.title,
            match set.swap_mode {
                super::manifest::SwapMode::WholeSet => "整套原子替换",
                super::manifest::SwapMode::SingleDylib => "换一份 onnxruntime.dll",
            }
        ));
        // 找这一套里的 onnxruntime.dll。
        for m in &set.members {
            if let Some(a) = manifest.artifact(m) {
                if let Some(r) = input.resolved.get(m) {
                    if let Some(p) = a.dylib_path_under(&r.path) {
                        dylib = Some(p);
                    }
                }
            }
        }
        break;
    }

    let tier = selected
        .map(|s| tier_of(s.device_class))
        .unwrap_or(EpTier::Cpu);
    if selected.is_none() {
        reasons.push(
            "没有任何加速 EP 集合可用 ⇒ 用系统那份 onnxruntime.dll（CPU 档）".to_string(),
        );
    }

    EpPlan {
        selected_set: selected.map(|s| s.id.clone()),
        tier,
        dylib,
        reasons,
        unavailable,
        considered,
        vram: input.vram.clone(),
        restart_required: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime_artifacts::manifest::{
        Artifact, ArtifactKind, EpScope, EpSet, FailureSemantics, HashAlgorithm, SwapMode,
    };

    fn manifest() -> Manifest {
        let artifact = |id: &str, set: &str| Artifact {
            id: id.to_string(),
            component: "onnxruntime".to_string(),
            kind: ArtifactKind::OnDemand,
            ep_set: Some(set.to_string()),
            platform: Platform::WinX64,
            url: Some("https://example/x".to_string()),
            sha256: Some("aa".repeat(32)),
            sha512: None,
            hash_algorithm: HashAlgorithm::Sha256,
            bytes: None,
            bytes_status: None,
            license: None,
            license_files: vec![],
            license_note: None,
            license_verified: false,
            archive: None,
            install_path: format!("ort/{id}/onnxruntime.dll"),
            dylib_subpath: None,
            dll_search_paths: vec![],
            provides: Some("onnxruntime.dll".to_string()),
            requires: vec![],
            failure: FailureSemantics::Fallback,
            note: String::new(),
        };
        Manifest {
            schema_version: 1,
            note: String::new(),
            discipline: vec![],
            ep_sets: vec![
                EpSet {
                    id: "cuda".to_string(),
                    title: "CUDA 栈".to_string(),
                    priority: 30,
                    device_class: DeviceClass::NvidiaGpu,
                    swap_mode: SwapMode::WholeSet,
                    atomic: true,
                    scope: EpScope::Ort,
                    members: vec!["ort-cuda".to_string(), "cudart".to_string()],
                    failure: FailureSemantics::Fallback,
                    note: String::new(),
                },
                EpSet {
                    id: "openvino".to_string(),
                    title: "OpenVINO NPU".to_string(),
                    priority: 20,
                    device_class: DeviceClass::IntelNpu,
                    swap_mode: SwapMode::SingleDylib,
                    atomic: false,
                    scope: EpScope::Ort,
                    members: vec!["ort-openvino".to_string()],
                    failure: FailureSemantics::Fallback,
                    note: String::new(),
                },
                EpSet {
                    id: "directml".to_string(),
                    title: "DirectML".to_string(),
                    priority: 10,
                    device_class: DeviceClass::Dx12Gpu,
                    swap_mode: SwapMode::SingleDylib,
                    atomic: false,
                    scope: EpScope::Ort,
                    members: vec!["ort-directml".to_string()],
                    failure: FailureSemantics::Fallback,
                    note: String::new(),
                },
                EpSet {
                    id: "cpu".to_string(),
                    title: "CPU".to_string(),
                    priority: 0,
                    device_class: DeviceClass::Cpu,
                    swap_mode: SwapMode::SingleDylib,
                    atomic: false,
                    scope: EpScope::Ort,
                    members: vec!["ort-cpu".to_string()],
                    failure: FailureSemantics::Fallback,
                    note: String::new(),
                },
            ],
            artifacts: vec![
                artifact("ort-cuda", "cuda"),
                artifact("cudart", "cuda"),
                artifact("ort-openvino", "openvino"),
                artifact("ort-directml", "directml"),
                artifact("ort-cpu", "cpu"),
            ],
        }
    }

    fn input_with(ids: &[&str]) -> EpPlanInput {
        let mut facts = DeviceFacts::default();
        facts.nvidia_present = true;
        facts.intel_npu_present = true;
        let mut input = EpPlanInput::new(Platform::WinX64, facts);
        for id in ids {
            input.resolved.insert(
                id.to_string(),
                ResolvedArtifact {
                    path: PathBuf::from(format!("C:/cache/{id}/onnxruntime.dll")),
                    source: "cache",
                },
            );
        }
        input
    }

    #[test]
    fn priority_order_is_cuda_then_openvino_then_directml_then_cpu() {
        let m = manifest();
        let plan = plan_ep_set(
            &input_with(&["ort-cuda", "cudart", "ort-openvino", "ort-directml", "ort-cpu"]),
            &m,
        );
        assert_eq!(plan.selected_set.as_deref(), Some("cuda"));
        assert_eq!(plan.tier, EpTier::Cuda);
        assert!(plan.dylib.is_some());
    }

    #[test]
    fn cuda_set_is_atomic_missing_one_member_means_no_cuda() {
        let m = manifest();
        // 只装了 onnxruntime.dll，缺 cudart ⇒ **不许**当 CUDA 档
        // （这就是"不许只换 onnxruntime.dll 就算 CUDA 生效"那条判据）。
        let plan = plan_ep_set(&input_with(&["ort-cuda", "ort-directml", "ort-cpu"]), &m);
        assert_ne!(plan.selected_set.as_deref(), Some("cuda"));
        assert!(plan
            .unavailable
            .iter()
            .any(|u| u.contains("整套原子替换") && u.contains("cudart")));
    }

    #[test]
    fn falls_back_to_directml_when_no_nvidia() {
        let m = manifest();
        let mut facts = DeviceFacts::default();
        facts.nvidia_present = false;
        facts.intel_npu_present = false;
        let mut input = EpPlanInput::new(Platform::WinX64, facts);
        for id in ["ort-cuda", "cudart", "ort-directml", "ort-cpu"] {
            input.resolved.insert(
                id.to_string(),
                ResolvedArtifact {
                    path: PathBuf::from("C:/cache/x.dll"),
                    source: "cache",
                },
            );
        }
        let plan = plan_ep_set(&input, &m);
        assert_eq!(plan.selected_set.as_deref(), Some("directml"));
        assert_eq!(plan.tier, EpTier::DirectMl);
        assert!(plan.unavailable.iter().any(|u| u.contains("NVIDIA")));
        assert!(plan.unavailable.iter().any(|u| u.contains("Intel NPU")));
    }

    #[test]
    fn explicit_request_wins() {
        let m = manifest();
        let mut input = input_with(&["ort-cuda", "cudart", "ort-directml", "ort-cpu"]);
        input.requested = Some("directml".to_string());
        let plan = plan_ep_set(&input, &m);
        assert_eq!(plan.selected_set.as_deref(), Some("directml"));
        assert!(plan.reasons.iter().any(|r| r.contains("用户点名")));
    }

    #[test]
    fn cuda_is_not_selected_when_vram_headroom_is_too_small() {
        let m = manifest();
        let mut input = input_with(&["ort-cuda", "cudart", "ort-directml", "ort-cpu"]);
        input.vram = Some(VramFacts {
            total_bytes: Some(24 * 1024 * 1024 * 1024),
            free_bytes: Some(1024 * 1024 * 1024),
            devices: 1,
            source: Some("cuda-driver"),
            note: "测试用的显存读数".to_string(),
        });
        // 这一档要装 8 GiB ⇒ ⇒ 可用只有 1 GiB ⇒ ⇒ 选它就是选一个装不下的档。
        input.required_vram_bytes = Some(8 * 1024 * 1024 * 1024);
        let plan = plan_ep_set(&input, &m);
        assert_ne!(plan.selected_set.as_deref(), Some("cuda"));
        assert!(
            plan.unavailable.iter().any(|u| u.contains("显存余量不足")),
            "必须写明为什么没选 CUDA：{:?}",
            plan.unavailable
        );
        // 回落的那一档必须是**能成立**的那一档（不许整盘皆空）。
        assert_eq!(plan.selected_set.as_deref(), Some("directml"));
    }

    #[test]
    fn unknown_vram_does_not_exclude_cuda() {
        // ⚠ **探不到 ≠ 不够** ⇒ ⇒ 不能因为探针失败就把 CUDA 判死。
        let m = manifest();
        let mut input = input_with(&["ort-cuda", "cudart", "ort-directml", "ort-cpu"]);
        input.vram = Some(VramFacts {
            note: "没测到".to_string(),
            ..Default::default()
        });
        input.required_vram_bytes = Some(8 * 1024 * 1024 * 1024);
        let plan = plan_ep_set(&input, &m);
        assert_eq!(plan.selected_set.as_deref(), Some("cuda"));
        assert!(plan.reasons.iter().any(|r| r.contains("未测到")));
    }

    #[test]
    fn cpu_is_the_last_resort() {
        let m = manifest();
        let mut facts = DeviceFacts::default();
        let mut input = EpPlanInput::new(Platform::WinX64, facts);
        input.resolved.insert(
            "ort-cpu".to_string(),
            ResolvedArtifact {
                path: PathBuf::from("C:/cache/ort-cpu/onnxruntime.dll"),
                source: "bundled",
            },
        );
        let plan = plan_ep_set(&input, &m);
        assert_eq!(plan.selected_set.as_deref(), Some("cpu"));
        assert_eq!(plan.tier, EpTier::Cpu);
        assert!(plan.is_cpu());
    }
}
