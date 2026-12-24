//! 刀 18（2026-12-13）：探测三态 ＋ 回落四类 ＋ 可观测两栏 的判据。
//!
//! 这一组的全部意义只有一条：「探不到」不许被当成「没有」。
//! · 探针跑过了 ＋ 给出「真的没有」⇒ ⇒ 才许说没有；
//! · 探针跑不起来 ⇒ ⇒ 只能说「探不到」⇒ ⇒ 既不许据此降级，
//!   也不许谎称「这台机器只有 CPU」。
//!
//! 四类回落互不冒充：
//! · ① 构建期（BuildTime）：feature 没编 ⇒ ⇒ 这一档根本不存在；
//! · ② 运行期（RuntimeInit）：EP 不可用 ⇒ ⇒ 降一档 ＋ 失败原因原文；
//! · ③ 容量回落（Capacity）：不在这里造 ⇒ ⇒ 沿用既有 dtype 降级窗
//!   与第三档（专家下沉）—— 不另起炉灶；
//! · ④ 硬门（HardGate）：缺驱动／权限位不足 ⇒ ⇒ 不是回落，是
//!   unavailable ＋ 原因原文。
//!
//! 本文件是纯函数判据：不读环境、不读全局状态 ⇒ ⇒ 不会在并行测试里
//! 抢环境变量，也不会因为「这台机器长什么样」而红绿漂移。

use super::*;

/// 造一块 GPU 适配器（机器的事实）。
fn gpu(vendor: GpuVendor, vram: Option<u64>, class: DeviceClass) -> GpuAdapter {
    GpuAdapter {
        id: gpu_device_id(0),
        fingerprint: gpu_fingerprint(vendor, "test-adapter"),
        pci_slot: None,
        vendor,
        vendor_id: Some(match vendor {
            GpuVendor::Nvidia => 0x10de,
            GpuVendor::Amd => 0x1002,
            GpuVendor::Intel => 0x8086,
            _ => 0,
        }),
        name: "test-adapter".to_string(),
        dedicated_vram_bytes: vram,
        shared_vram_bytes: None,
        memory_source: GpuMemorySource::Unknown,
        class,
    }
}

/// 判据①：探测是三态 —— 测到了／真的没有／探不到，三者不许混。
#[test]
fn probe_has_three_states_and_says_undetectable_is_not_absent() {
    let measured: Probe<u32> = Probe::Measured(7);
    assert!(measured.is_measured());
    assert_eq!(measured.value(), Some(&7));
    assert_eq!(measured.reason(), None);
    assert!(measured.describe("CPU 指令集").contains("测到了"));

    let absent: Probe<u32> = Probe::Absent;
    assert!(!absent.is_measured());
    assert_eq!(absent.value(), None);
    // 「真的没有」只有探针跑过了才许说。
    assert!(absent.describe("GPU").contains("真的没有"));

    let unknown: Probe<u32> = Probe::Undetectable("DXGI 枚举失败：缺 dxgi.dll".to_string());
    assert!(!unknown.is_measured());
    assert_eq!(unknown.value(), None);
    assert_eq!(unknown.reason(), Some("DXGI 枚举失败：缺 dxgi.dll"));
    let text = unknown.describe("GPU 厂商");
    assert!(text.contains("探不到"), "{text}");
    assert!(text.contains("不等于"), "{text}");
    // 探不到 ⇒ ⇒ 不许出现「真的没有」这四个字。
    assert!(!text.contains("真的没有"), "{text}");
}

/// 判据②：探不到 GPU 厂商 ⇒ 不许说成「这台机器只有 CPU」。
///
/// 这是旧版那个洞的正面钉法：旧 detect_machine_device() 读不到
/// AMD/Intel GPU 就静默说「只有 CPU」⇒ ⇒ 那是假话。
#[test]
fn undetectable_gpu_vendor_is_not_reported_as_absent() {
    let probe = MachineProbe {
        gpus: Probe::Undetectable("DXGI 枚举失败".to_string()),
        ..MachineProbe::default()
    };
    // 「有没有 NVIDIA 卡」判不了 ⇒ ⇒ has_vendor 只能说 false。
    assert!(!probe.has_vendor(GpuVendor::Nvidia));
    // 设备类必须是「未知」，不是「CPU」—— 那两件事不是一回事。
    assert_eq!(probe.device_class(), DeviceClass::Unknown);
    // 而且必须出声（可观测性缺口之一：探测失败也要出声）。
    let notes = probe.notes();
    assert!(
        notes
            .iter()
            .any(|n| n.contains("GPU 厂商") && n.contains("只有 CPU")),
        "探不到必须出声（且明说不等于只有 CPU）；got: {notes:?}"
    );
}

/// 判据③：DirectML 档在没有 DML EP 时是「不可用」，不是「探不到」。
///
/// 两种落法都算「不可用」：宿主没加载 dll（没有 EP 的宿主），
/// 或者加载了但那个 dll 里没有 DML EP。
#[test]
fn directml_is_unavailable_when_the_loaded_ort_has_no_dml_ep() {
    let probe = MachineProbe {
        ort_providers: Probe::Measured(vec!["CPUExecutionProvider".to_string()]),
        directx_fl: Probe::Measured(DirectXFl::Fl12_1),
        ..MachineProbe::default()
    };
    let rt = tier_runtime_check(DeviceSelection::DirectMl, &probe);
    match rt {
        TierRuntime::Unavailable(why) => {
            assert!(
                why.contains("onnxruntime.dll") || why.contains("DirectML"),
                "原因必须点名缺什么；got: {why}"
            );
        }
        other => panic!("DirectML 档在没有 DML EP 时必须不可用，got: {other:?}"),
    }
}

/// 判据④：构建期缺口 ⇒ 记构建期回落 ＋ 点名要编哪个 feature。
///
/// 关键：构建期缺口不许被记成「运行期失败」（那是两件事）。
#[test]
fn build_time_gap_names_the_feature_to_recompile() {
    // 这条腿只编进了 CPU 档 ⇒ ⇒ DirectML 那一档根本不存在。
    let support = TierSupport {
        cpu: true,
        ..TierSupport::default()
    };
    let probe = MachineProbe::default();
    let r = resolve_device_tier(&support, &probe, Some(DeviceSelection::DirectMl));

    let ev = r
        .events
        .iter()
        .find(|e| e.kind == FallbackKind::BuildTime)
        .expect("必须记一条构建期回落");
    assert_eq!(ev.from, DeviceSelection::DirectMl);
    assert_eq!(ev.to, None, "构建期 ⇒ 这一档不存在 ⇒ 不是「换到别的档」");
    // 原因必须点名要编哪个 feature。
    assert!(ev.reason.contains("--features"), "got: {}", ev.reason);
    assert!(ev.reason.contains("directml"), "got: {}", ev.reason);
    // 而且必须出现在 unavailable 里 —— 只是「跳过」等于没出声。
    assert!(
        r.unavailable.iter().any(|u| u.contains("--features")),
        "got: {:?}",
        r.unavailable
    );
    // 降级本身允许（CPU 档永远在）⇒ ⇒ 但不许静默。
    assert_eq!(r.device, DeviceSelection::Cpu);
}

/// 判据⑤：运行期不可用 ⇒ 降一档 ＋ 失败原因原文留下。
#[test]
fn runtime_unavailability_drops_one_tier_and_keeps_the_reason() {
    // DirectML 编进来了（构建期在）但运行期不可用 ⇒ ⇒ 降一档到 Vulkan。
    let support = TierSupport {
        cpu: true,
        directml: true,
        vulkan: true,
        ..TierSupport::default()
    };
    let probe = MachineProbe {
        // 加载着的 onnxruntime.dll 里没有 DirectML EP。
        ort_providers: Probe::Measured(vec!["CPUExecutionProvider".to_string()]),
        // 但机器有 GPU ⇒ ⇒ Vulkan 那一档落得住。
        gpus: Probe::Measured(vec![gpu(
            GpuVendor::Intel,
            Some(2 * 1024 * 1024 * 1024),
            DeviceClass::DiscreteGpu,
        )]),
        ..MachineProbe::default()
    };
    let r = resolve_device_tier(&support, &probe, None);
    // 自动选档 ⇒ ⇒ 降一档（directml → vulkan）。
    assert_eq!(r.device, DeviceSelection::Vulkan);
    // 失败原因原文必须留在证词里。
    let ev = r
        .events
        .iter()
        .find(|e| e.kind == FallbackKind::RuntimeInit)
        .expect("必须记一条运行期回落");
    assert_eq!(ev.from, DeviceSelection::DirectMl);
    let joined = r.reasons.join("\n");
    assert!(joined.contains("降档"), "got: {joined}");
    assert!(
        joined.contains("DirectML"),
        "失败原因原文必须留下；got: {joined}"
    );
}

/// 判据⑥：硬门不是回落 —— 缺驱动／权限位不足 ⇒ ⇒ 是「不可用」。
///
/// 真机撞出来的那一格：Android 的 DSP 节点在，但权限位不可写
/// （crw-rw-r--）⇒ ⇒ app 域根本开不了它。
#[test]
fn hard_gate_is_unavailable_not_a_fallback() {
    let probe = MachineProbe {
        dsp_node: Probe::Measured(DspNode {
            path: "/dev/adsprpc-smd".to_string(),
            exists: true,
            writable: false,
            mode_text: "crw-rw-r--".to_string(),
        }),
        ..MachineProbe::default()
    };
    let support = TierSupport {
        cpu: true,
        npu: true,
        qnn: true,
        ..TierSupport::default()
    };
    let r = resolve_device_tier(&support, &probe, Some(DeviceSelection::Npu));

    let ev = r
        .events
        .iter()
        .find(|e| e.kind == FallbackKind::HardGate)
        .expect("必须记一条硬门");
    assert_eq!(ev.from, DeviceSelection::Npu);
    assert_eq!(ev.to, None, "硬门不是回落");
    // 必须是不可用，不是「降档」。
    assert!(
        r.unavailable.iter().any(|u| u.contains("权限位")),
        "got: {:?}",
        r.unavailable
    );
    // 且不许把硬门降级成「运行期失败」那一条。
    assert!(
        !r.events
            .iter()
            .any(|e| e.kind == FallbackKind::RuntimeInit && e.from == DeviceSelection::Npu),
        "硬门不许被记成运行期回落；got: {:?}",
        r.events
    );
}

/// 判据⑦：自动链选的是「探针验证过」的那一档。
#[test]
fn auto_chain_picks_the_verified_gpu_tier() {
    let support = TierSupport {
        cpu: true,
        cuda: true,
        ..TierSupport::default()
    };
    let probe = MachineProbe {
        gpus: Probe::Measured(vec![gpu(
            GpuVendor::Nvidia,
            Some(24 * 1024 * 1024 * 1024),
            DeviceClass::DiscreteGpu,
        )]),
        ..MachineProbe::default()
    };
    let r = resolve_device_tier(&support, &probe, None);
    assert_eq!(
        r.device,
        DeviceSelection::Nvidia,
        "自动选档必须选探针验证过的那一档"
    );
    assert!(
        r.reasons.iter().any(|x| x.contains("已验证")),
        "got: {:?}",
        r.reasons
    );
}

/// 判据⑧：核显 GPU 档与 NPU 档必须分得开。
#[test]
fn device_class_separates_integrated_gpu_from_npu() {
    let igpu = MachineProbe {
        gpus: Probe::Measured(vec![gpu(
            GpuVendor::Intel,
            Some(128 * 1024 * 1024),
            DeviceClass::IntegratedGpu,
        )]),
        ..MachineProbe::default()
    };
    assert_eq!(igpu.device_class(), DeviceClass::IntegratedGpu);

    // NPU 档 —— 必须与核显分得开（这一格就是「accel_kind／device_class
    // 能区分核显 GPU 档与 NPU 档」那条可观测性缺口）。
    let npu = MachineProbe {
        npu_driver: Probe::Measured(NpuDriver::Present),
        ..igpu.clone()
    };
    assert_eq!(npu.device_class(), DeviceClass::Npu);

    // 厂商 ＋ 专用显存 ⇒ ⇒ 启发式的边界（DXGI 没有「核显／独显」这一位）。
    assert_eq!(
        DeviceClass::from_vendor(GpuVendor::Intel, Some(128 * 1024 * 1024)),
        DeviceClass::IntegratedGpu
    );
    assert_eq!(
        DeviceClass::from_vendor(GpuVendor::Intel, Some(2 * 1024 * 1024 * 1024)),
        DeviceClass::DiscreteGpu
    );
    assert_eq!(
        DeviceClass::from_vendor(GpuVendor::Nvidia, None),
        DeviceClass::DiscreteGpu
    );
    assert_eq!(
        DeviceClass::from_vendor(GpuVendor::Amd, Some(64 * 1024 * 1024)),
        DeviceClass::IntegratedGpu
    );
    assert_eq!(
        DeviceClass::from_vendor(GpuVendor::Apple, None),
        DeviceClass::IntegratedGpu
    );
    assert_eq!(
        DeviceClass::from_vendor(GpuVendor::Unknown, None),
        DeviceClass::Unknown
    );
    // 词表是唯一真相源 ⇒ ⇒ 稳定名不许漂。
    assert_eq!(DeviceClass::IntegratedGpu.name(), "integrated-gpu");
    assert_eq!(DeviceClass::Npu.name(), "npu");
    assert_eq!(DeviceClass::DiscreteGpu.name(), "discrete-gpu");
}

/// 判据⑨：GPU 厂商从 PCI 厂商 id 读出来（不再让 nvidia-smi 独占一条腿）。
#[test]
fn gpu_vendor_is_read_from_the_pci_vendor_id() {
    assert_eq!(GpuVendor::from_vendor_id(0x10de), GpuVendor::Nvidia);
    assert_eq!(GpuVendor::from_vendor_id(0x1002), GpuVendor::Amd);
    assert_eq!(GpuVendor::from_vendor_id(0x1022), GpuVendor::Amd);
    assert_eq!(GpuVendor::from_vendor_id(0x8086), GpuVendor::Intel);
    assert_eq!(GpuVendor::from_vendor_id(0x5143), GpuVendor::Qualcomm);
    assert_eq!(GpuVendor::from_vendor_id(0), GpuVendor::Unknown);
    assert_eq!(GpuVendor::from_vendor_id(0x1234), GpuVendor::Other);
    // 文本口径（sysfs 的 vendor 文件给的就是 0x10de 这种写法）。
    assert_eq!(GpuVendor::from_vendor_id_text("0x10de"), GpuVendor::Nvidia);
    assert_eq!(GpuVendor::from_vendor_id_text("0X8086"), GpuVendor::Intel);
    assert_eq!(GpuVendor::from_vendor_id_text("8086"), GpuVendor::Intel);
    // 认不出来 ⇒ ⇒ 「不知道」，不许猜成某一个厂商。
    assert_eq!(GpuVendor::from_vendor_id_text("junk"), GpuVendor::Unknown);
    assert_eq!(GpuVendor::from_vendor_id_text(""), GpuVendor::Unknown);
}

/// 判据⑩：新档位能解析，认不出来就拒（不猜）。
#[test]
fn device_selection_parses_the_new_tiers_and_refuses_to_guess() {
    assert_eq!(
        DeviceSelection::from_env_value("dml"),
        Some(DeviceSelection::DirectMl)
    );
    assert_eq!(
        DeviceSelection::from_env_value("directml"),
        Some(DeviceSelection::DirectMl)
    );
    assert_eq!(
        DeviceSelection::from_env_value("ov"),
        Some(DeviceSelection::OpenVino)
    );
    assert_eq!(
        DeviceSelection::from_env_value("openvino"),
        Some(DeviceSelection::OpenVino)
    );
    assert_eq!(
        DeviceSelection::from_env_value("npu"),
        Some(DeviceSelection::Npu)
    );
    assert_eq!(
        DeviceSelection::from_env_value("amd"),
        Some(DeviceSelection::Amd)
    );
    assert_eq!(
        DeviceSelection::from_env_value("rocm"),
        Some(DeviceSelection::Rocm)
    );
    assert_eq!(
        DeviceSelection::from_env_value("nnapi"),
        Some(DeviceSelection::Nnapi)
    );
    assert_eq!(
        DeviceSelection::from_env_value("htp"),
        Some(DeviceSelection::Qnn)
    );
    assert_eq!(
        DeviceSelection::from_env_value("qnn"),
        Some(DeviceSelection::Qnn)
    );
    // 认不出来 ⇒ ⇒ None（不猜）⇒ ⇒ 旧的档位一个都不许被顶替。
    assert_eq!(DeviceSelection::from_env_value(""), None);
    assert_eq!(DeviceSelection::from_env_value("dml2"), None);
    assert_eq!(DeviceSelection::from_env_value("npu2"), None);
    assert_eq!(DeviceSelection::from_env_value("rocm2"), None);
    // 加速档与非加速档必须分得开。
    assert!(!DeviceSelection::Cpu.is_accelerator());
    assert!(!DeviceSelection::Auto.is_accelerator());
    assert!(DeviceSelection::DirectMl.is_accelerator());
    assert!(DeviceSelection::OpenVino.is_accelerator());
    assert!(DeviceSelection::Npu.is_accelerator());
    assert!(DeviceSelection::Amd.is_accelerator());
    assert!(DeviceSelection::Nnapi.is_accelerator());
    assert!(DeviceSelection::Qnn.is_accelerator());
    assert!(DeviceSelection::Rocm.is_accelerator());
}

/// 判据⑪：Windows build 号从 ver 输出里解析出来。
///
/// ⚠ 解析不出来 ⇒ ⇒ None（不是 0）⇒ ⇒ 0 会把机器误判成「比 24H2 老」。
#[test]
fn windows_build_number_is_parsed_from_the_ver_output() {
    assert_eq!(
        parse_windows_build_number("Microsoft Windows [Version 10.0.26100.2152]"),
        Some(26100)
    );
    assert_eq!(parse_windows_build_number("10.0.22631.1"), Some(22631));
    assert_eq!(parse_windows_build_number("some banner"), None);
    assert_eq!(parse_windows_build_number(""), None);
}

/// 判据⑫：NPU 设备枚举只认「Intel／AI Boost ＋ NPU」那些行。
#[test]
fn npu_device_listing_only_counts_intel_npu_lines() {
    assert!(parse_npu_device_listing(
        "Intel(R) AI Boost NPU\nInstance ID: X\n"
    ));
    assert!(parse_npu_device_listing("AI Boost NPU"));
    // 负控：普通 GPU 不许被当成 NPU。
    assert!(!parse_npu_device_listing("NVIDIA GeForce RTX 3090\n"));
    assert!(!parse_npu_device_listing("Intel(R) UHD Graphics\n"));
    assert!(!parse_npu_device_listing(""));
}

/// 判据⑬：权限位渲染成人话（crw-rw-r-- 那一格是真机读数）。
#[test]
fn dsp_permission_bits_are_rendered_honestly() {
    // 真机逐字：DSP 节点是字符设备，属主可读写、其他人只读。
    assert_eq!(mode_to_text(0o020664), "crw-rw-r--");
    assert_eq!(mode_to_text(0o020666), "crw-rw-rw-");
    assert_eq!(mode_to_text(0o020600), "crw-------");
    assert_eq!(mode_to_text(0o040755), "drwxr-xr-x");
    assert_eq!(mode_to_text(0o100644), "-rw-r--r--");
}

/// 判据⑭：auxv 的 AT_HWCAP 解析（arm64 的 NEON 判据）。
#[test]
fn auxv_hwcap_is_parsed_from_the_proc_bytes() {
    // /proc/self/auxv 是 (u64 type, u64 value) 的连续对 ⇒ ⇒ 字节序是本机的。
    let mut raw: Vec<u8> = Vec::new();
    raw.extend_from_slice(&3u64.to_ne_bytes()); // AT_PHDR
    raw.extend_from_slice(&0x1234u64.to_ne_bytes());
    raw.extend_from_slice(&16u64.to_ne_bytes()); // AT_HWCAP
    raw.extend_from_slice(&0x10u64.to_ne_bytes()); // bit4 = HWCAP_ASIMD（NEON）
    raw.extend_from_slice(&0u64.to_ne_bytes()); // AT_NULL ⇒ 结束
    assert_eq!(parse_auxv_hwcap(&raw, 16), Some(0x10));
    // 找不到 ⇒ ⇒ None（探不到），不许当成 0（0 会说「没有 NEON」）。
    assert_eq!(parse_auxv_hwcap(&raw, 99), None);
    // 太短 ⇒ ⇒ None。
    assert_eq!(parse_auxv_hwcap(&raw[..8], 16), None);
}

/// 判据⑮：KGSL meminfo 的 Total 行（单位 KB）。
#[test]
fn kgsl_total_bytes_is_parsed_in_kb() {
    let raw = "Total: 512000 KB\nFree: 100000 KB\n";
    assert_eq!(parse_kgsl_total_bytes(raw), Some(512_000 * 1024));
    // 认不出来 ⇒ ⇒ None。
    assert_eq!(parse_kgsl_total_bytes("Total: unknown\n"), None);
    assert_eq!(parse_kgsl_total_bytes(""), None);
}

/// 判据⑯：许可口径 —— QNN／ROCm 不能随包。
#[test]
fn qnn_and_rocm_are_license_restricted() {
    assert_eq!(
        tier_availability(DeviceSelection::Qnn).0,
        TierAvailability::LicenseRestricted
    );
    assert_eq!(
        tier_availability(DeviceSelection::Rocm).0,
        TierAvailability::LicenseRestricted
    );
    // 随包的档位。
    assert_eq!(
        tier_availability(DeviceSelection::Cpu).0,
        TierAvailability::Bundled
    );
    assert_eq!(
        tier_availability(DeviceSelection::Nvidia).0,
        TierAvailability::Bundled
    );
    assert_eq!(
        tier_availability(DeviceSelection::Apple).0,
        TierAvailability::Bundled
    );
    assert_eq!(
        tier_availability(DeviceSelection::Vulkan).0,
        TierAvailability::Bundled
    );
    assert_eq!(
        tier_availability(DeviceSelection::Nnapi).0,
        TierAvailability::Bundled
    );
    // 运行物档位（首次启用时按需下载并缓存）。
    assert_eq!(
        tier_availability(DeviceSelection::DirectMl).0,
        TierAvailability::RuntimeAsset
    );
    assert_eq!(
        tier_availability(DeviceSelection::OpenVino).0,
        TierAvailability::RuntimeAsset
    );
    assert_eq!(
        tier_availability(DeviceSelection::Npu).0,
        TierAvailability::RuntimeAsset
    );
    // 每一档都必须带一句人话（读回面不许是空串）。
    for tier in [
        DeviceSelection::Cpu,
        DeviceSelection::Nvidia,
        DeviceSelection::Apple,
        DeviceSelection::Vulkan,
        DeviceSelection::DirectMl,
        DeviceSelection::OpenVino,
        DeviceSelection::Npu,
        DeviceSelection::Qnn,
        DeviceSelection::Rocm,
        DeviceSelection::Nnapi,
        DeviceSelection::Amd,
    ] {
        let (_, why) = tier_availability(tier);
        assert!(!why.trim().is_empty(), "{} 那一栏不许是空串", tier.name());
    }
}

/// 判据⑰：能力矩阵按（OS × 设备类）表达。
#[test]
fn capability_matrix_is_expressed_per_os_and_device_class() {
    let win_igpu = capability_matrix(PlatformOs::Windows, DeviceClass::IntegratedGpu);
    assert!(win_igpu.iter().any(|(t, _)| *t == DeviceSelection::Cpu));
    assert!(
        win_igpu
            .iter()
            .any(|(t, a)| *t == DeviceSelection::DirectMl && *a == TierAvailability::RuntimeAsset)
    );
    assert!(
        win_igpu
            .iter()
            .any(|(t, _)| *t == DeviceSelection::OpenVino)
    );
    // 核显那一格不许出现独显档（CUDA）。
    assert!(!win_igpu.iter().any(|(t, _)| *t == DeviceSelection::Nvidia));

    let win_dgpu = capability_matrix(PlatformOs::Windows, DeviceClass::DiscreteGpu);
    assert!(win_dgpu.iter().any(|(t, _)| *t == DeviceSelection::Nvidia));

    let win_npu = capability_matrix(PlatformOs::Windows, DeviceClass::Npu);
    assert!(win_npu.iter().any(|(t, _)| *t == DeviceSelection::Npu));
    assert!(win_npu.iter().any(|(t, _)| *t == DeviceSelection::Qnn));

    let mac = capability_matrix(PlatformOs::MacOs, DeviceClass::IntegratedGpu);
    assert!(mac.iter().any(|(t, _)| *t == DeviceSelection::Apple));

    let android_npu = capability_matrix(PlatformOs::Android, DeviceClass::Npu);
    assert!(
        android_npu
            .iter()
            .any(|(t, _)| *t == DeviceSelection::Nnapi)
    );
    assert!(android_npu.iter().any(|(t, _)| *t == DeviceSelection::Qnn));
}

/// 判据⑱：平台可得集 —— 平台差异只体现在这一张表上。
#[test]
fn platform_possible_tiers_are_platform_agnostic_sets() {
    let win = PlatformOs::Windows.possible_tiers();
    assert!(win.contains(&DeviceSelection::Nvidia));
    assert!(win.contains(&DeviceSelection::DirectMl));
    assert!(win.contains(&DeviceSelection::OpenVino));
    assert!(win.contains(&DeviceSelection::Npu));
    // ROCm 是 Linux 的事 ⇒ ⇒ Windows 那一格不许有它。
    assert!(!win.contains(&DeviceSelection::Rocm));
    assert!(!win.contains(&DeviceSelection::Nnapi));

    let linux = PlatformOs::Linux.possible_tiers();
    assert!(linux.contains(&DeviceSelection::Rocm));
    assert!(linux.contains(&DeviceSelection::Nvidia));
    assert!(linux.contains(&DeviceSelection::OpenVino));

    let mac = PlatformOs::MacOs.possible_tiers();
    assert!(mac.contains(&DeviceSelection::Apple));
    assert_eq!(mac.len(), 1, "macOS 的可得集只有 Metal；got: {mac:?}");

    let android = PlatformOs::Android.possible_tiers();
    assert!(android.contains(&DeviceSelection::Nnapi));
    assert!(android.contains(&DeviceSelection::Qnn));
    assert!(android.contains(&DeviceSelection::Vulkan));

    // 「可能存在」与「这台机器真有」是两件事 ⇒ ⇒ may_have 只回答前者。
    assert!(PlatformOs::Android.may_have(DeviceSelection::Nnapi));
    assert!(!PlatformOs::Windows.may_have(DeviceSelection::Nnapi));
    assert_eq!(PlatformOs::Other.possible_tiers().len(), 0);
}

/// 判据⑲：引擎自报的生效档读得回（请求档 ≠ 生效档 ⇒ ⇒ 两栏）。
#[test]
fn engine_reported_effective_tier_is_readable() {
    report_effective_accel(EffectiveAccel {
        slot: "accel-tier-test".to_string(),
        engine: "sherpa".to_string(),
        provider: Some("cuda".to_string()),
        device: Some(DeviceSelection::Nvidia),
        device_class: DeviceClass::DiscreteGpu,
        note: None,
    });
    let reports = effective_accel_reports();
    let mine = reports
        .iter()
        .find(|r| r.slot == "accel-tier-test")
        .expect("必须读得回引擎自报的生效档");
    assert_eq!(mine.engine, "sherpa");
    assert_eq!(mine.provider.as_deref(), Some("cuda"));
    assert_eq!(mine.device, Some(DeviceSelection::Nvidia));
    assert_eq!(mine.device_class, DeviceClass::DiscreteGpu);

    // 同一槽覆盖旧报数（不许一个槽出现两行）。
    report_effective_accel(EffectiveAccel {
        slot: "accel-tier-test".to_string(),
        engine: "sherpa".to_string(),
        provider: Some("cpu".to_string()),
        device: Some(DeviceSelection::Cpu),
        device_class: DeviceClass::Cpu,
        note: Some("运行期回落".to_string()),
    });
    let reports = effective_accel_reports();
    assert_eq!(
        reports
            .iter()
            .filter(|r| r.slot == "accel-tier-test")
            .count(),
        1,
        "同一槽不许出现两行"
    );
    let mine = reports
        .iter()
        .find(|r| r.slot == "accel-tier-test")
        .expect("覆盖之后仍要读得回");
    assert_eq!(
        mine.provider.as_deref(),
        Some("cpu"),
        "生效档必须是被覆盖后的那一份"
    );
}

/// **真机读数出口**（2026-12-13）：探测面在这台机器上跑一遍，把九项三态打出来。
///
/// ⚠ 默认**不跑**（`#[ignore]`）⇒ ⇒ CI 不受机器形状影响 ⇒ ⇒ 取读数时：
/// `cargo test --offline --features candle --lib -- --ignored --nocapture`
///
/// ⚠ 这一格是**读数**，不是断言 ⇒ ⇒ 它的作用是「把探针真的跑起来」并把
///   三态原样交出去（探不到的那几项不许被悄悄抹掉）。
#[test]
#[ignore = "真机读数出口：默认不跑（--ignored --nocapture 才跑）"]
fn machine_probe_readings() {
    let probe = crate::accel::MachineProbe::detect();
    let caps = crate::accel::HostCapabilities::detect_cached();
    let json = serde_json::json!({
        "platform": platform_os().name(),
        "device_class": probe.device_class().name(),
        "possible_tiers": platform_os()
            .possible_tiers()
            .iter()
            .map(|t| t.name())
            .collect::<Vec<_>>(),
        "machine_device": crate::accel::detect_machine_device().name(),
        "build_device": caps.device.name(),
        "cpu_isa": probe.cpu_isa.to_json(),
        "gpus": probe.gpus.to_json(),
        "directx_fl": probe.directx_fl.to_json(),
        "ort_providers": probe.ort_providers.to_json(),
        "openvino_devices": probe.openvino_devices.to_json(),
        "npu_driver": probe.npu_driver.to_json(),
        "dsp_node": probe.dsp_node.to_json(),
        "winml_ep": probe.winml_ep.to_json(),
        "nnapi": probe.nnapi.to_json(),
        "notes": probe.notes(),
    });
    println!("PROBE_JSON={}", json);
}

/// 判据㉑：**IID 必须按 4 字节对齐的 GUID 结构传**。
///
/// ⚠⚠️ **这是 2026-12-13 真机读数踩出来的**：把 IID 写成 `const [u8; 16]` ＋
///   `as_ptr()` ⇒ ⇒ 那个地址**可能不是 4 字节对齐**（本机实测 align=6）
///   ⇒ ⇒ `CreateDXGIFactory1` 返回 `0x80004002`（`E_NOINTERFACE`）
///   ⇒ ⇒ **看起来像「这台机器没有 DXGI」**，而同一台机器用 C# P/Invoke 成功
///   （`hr=0x00000000`）⇒ ⇒ 于是必须用 `#[repr(C)]` 的 GUID 结构。
#[cfg(windows)]
#[test]
fn iid_is_passed_as_an_aligned_guid_structure() {
    use crate::accel::win_sys::{Guid, IID_ID3D12_DEVICE, IID_IDXGI_FACTORY1};
    // ⚠ COM 的 REFIID **必须 4 字节对齐** ⇒ ⇒ 不对齐就是 E_NOINTERFACE。
    assert_eq!(std::mem::align_of::<Guid>(), 4);
    // 逐字节（Windows 内存布局：Data1／Data2／Data3 小端 ＋ Data4 原样）。
    let a: [u8; 16] = unsafe { std::mem::transmute(IID_IDXGI_FACTORY1) };
    assert_eq!(
        a,
        [
            // ⚠ **data3 的小端两字节是 0xba, 0x4d**（不是 0x4d, 0xba）——
            //   原先那份手写字节数组把它写反了 ⇒ ⇒ 叠加「没对齐」一起变成
            //   `E_NOINTERFACE` ⇒ ⇒ 现在由编译器按端序生成（判据钉住它）。
            0x78, 0xae, 0x0a, 0x77, 0x6f, 0xf2, 0xba, 0x4d, 0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1,
            0xb3, 0x87,
        ]
    );
    let b: [u8; 16] = unsafe { std::mem::transmute(IID_ID3D12_DEVICE) };
    assert_eq!(
        b,
        [
            0xf1, 0x19, 0x98, 0x18, 0xb6, 0x1d, 0x28, 0x4b, 0xbe, 0x18, 0x82, 0x09, 0x5a, 0x70,
            0xd8, 0x2e,
        ]
    );
}

/// 判据㉒：**GPU 枚举里的重复项必须数出来并出声**。
///
/// ⚠ **本机真机读数**：DXGI 把**同一张** RTX 3090 列了 **5** 次（这台机器上还挂着
///   4 个虚拟显示适配器）⇒ ⇒ 不许把「1 张卡」读成「5 张卡」。
#[test]
fn gpu_duplicate_count_is_reported_not_hidden() {
    let rtx = GpuAdapter {
        id: gpu_device_id(0),
        fingerprint: gpu_fingerprint(GpuVendor::Nvidia, "NVIDIA GeForce RTX 3090"),
        pci_slot: None,
        vendor: GpuVendor::Nvidia,
        vendor_id: Some(0x10de),
        name: "NVIDIA GeForce RTX 3090".to_string(),
        dedicated_vram_bytes: Some(25_507_659_776),
        shared_vram_bytes: None,
        memory_source: GpuMemorySource::Dxgi,
        class: DeviceClass::DiscreteGpu,
    };
    let igpu = GpuAdapter {
        id: gpu_device_id(2),
        fingerprint: gpu_fingerprint(GpuVendor::Intel, "Intel(R) UHD Graphics"),
        pci_slot: None,
        vendor: GpuVendor::Intel,
        vendor_id: Some(0x8086),
        name: "Intel(R) UHD Graphics".to_string(),
        dedicated_vram_bytes: Some(128 * 1024 * 1024),
        shared_vram_bytes: None,
        memory_source: GpuMemorySource::Dxgi,
        class: DeviceClass::IntegratedGpu,
    };
    let probe = MachineProbe {
        gpus: Probe::Measured(vec![rtx.clone(), rtx.clone(), igpu.clone()]),
        ..MachineProbe::default()
    };
    assert_eq!(
        probe.duplicate_count(),
        1,
        "同一张卡被列了两次 ⇒ 重复项必须数出来"
    );
    // ⚠ 出声的那一栏也要在。
    let notes = probe.notes();
    assert!(
        notes.iter().any(|n| n.contains("重复项")),
        "重复项必须出声；got: {notes:?}"
    );
    let single = MachineProbe {
        gpus: Probe::Measured(vec![igpu]),
        ..MachineProbe::default()
    };
    assert_eq!(single.duplicate_count(), 0);
    // ⚠ 探不到时 ⇒ ⇒ 重复项数是 0（不猜）。
    let unknown = MachineProbe {
        gpus: Probe::Undetectable("DXGI 枚举失败".to_string()),
        ..MachineProbe::default()
    };
    assert_eq!(unknown.duplicate_count(), 0);
}
/// 判据⑳：三态的机读形状 —— 三个状态必须能分开看。
#[test]
fn probe_json_keeps_the_three_states_apart() {
    let measured: Probe<bool> = Probe::Measured(true);
    let j = measured.to_json();
    assert_eq!(j["state"], "measured");
    assert_eq!(j["value"], serde_json::json!(true));

    let absent: Probe<bool> = Probe::Absent;
    assert_eq!(absent.to_json()["state"], "absent");

    let unknown: Probe<bool> = Probe::Undetectable("权限不足".to_string());
    let j = unknown.to_json();
    assert_eq!(j["state"], "undetectable");
    assert_eq!(j["reason"], "权限不足");
}
/// 判据㉕：**设备 id 的格式** —— `gpu:<n>`（本次进程内枚举序号，从 0 起）。
#[test]
fn device_id_is_gpu_index() {
    assert_eq!(gpu_device_id(0), "gpu:0");
    assert_eq!(gpu_device_id(7), "gpu:7");
}

/// 判据㉖：**稳定指纹** —— 厂商 ＋ 物理槽位；名字里没有可用 token ⇒ ⇒ **不给**指纹
/// （= 没说）⇒ ⇒ 不许拿一个空壳别名冒充「稳定标识」。
#[test]
fn fingerprint_is_vendor_plus_stable_token() {
    let fp = gpu_fingerprint(GpuVendor::Nvidia, "PCI bus 1, device 0, function 0")
        .expect("指纹必须给得出");
    assert!(fp.starts_with("gpu:nvidia:"));
    assert_eq!(fp, "gpu:nvidia:pci-bus-1-device-0-function-0");
    // 纯中文名 ⇒ ⇒ 没有 ASCII 稳定 token ⇒ ⇒ 不给指纹。
    assert!(gpu_fingerprint(GpuVendor::Other, "显卡").is_none());
    // 槽位（Linux 的 PCI 地址）也进指纹。
    assert_eq!(
        gpu_fingerprint(GpuVendor::Amd, "0000:01:00.0").as_deref(),
        Some("gpu:amd:0000-01-00-0")
    );
}

/// 判据㉗：**逐卡算力代际** —— 逐行读（**不是**只取最小值那条）。
#[test]
fn per_gpu_compute_capability_rows_are_parsed() {
    let rows = parse_nvidia_smi_compute_cap_rows("0, 8.6\n1, 7.5\n");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, 0);
    assert_eq!(rows[0].1.major, 8);
    assert_eq!(rows[0].1.minor, 6);
    assert_eq!(rows[1].1.name(), "7.5");
    // 认不出的行**跳过**（＝没测到，不是「不支持」）。
    assert_eq!(parse_nvidia_smi_compute_cap_rows("0, [N/A]\n").len(), 0);
}
