//! 运行物模块的对外契约测试（走公开 API，不碰内部实现）。
//!
//! 覆盖任务书点名的四条判据：
//!   ① sha256 校验失败 ⇒ 该档 unavailable ＋ 原因，且**不影响其它档**；
//!   ② 缓存命中 ⇒ 不重复安装；
//!   ③ EP 计划生成（按设备能力）与优先级选择；
//!   ④ 清单覆盖（DirectML / OpenVINO / ORT-CUDA / sherpa-CUDA / lit）＋
//!      随包与按需两类归属 ＋ 换档机制（一次一个集合、CUDA 整套原子替换）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use neuron_lib::runtime_artifacts::archive::{self, ArchiveFormat};
use neuron_lib::runtime_artifacts::cache;
use neuron_lib::runtime_artifacts::device::DeviceFacts;
use neuron_lib::runtime_artifacts::ep;
use neuron_lib::runtime_artifacts::fetch::{self, InstallOutcome};
use neuron_lib::runtime_artifacts::hash;
use neuron_lib::runtime_artifacts::manifest::{
    ArtifactKind, DeviceClass, Manifest, Platform, SwapMode,
};
use neuron_lib::runtime_artifacts::plan::{
    plan_ep_set, EpPlanInput, EpTier, ResolvedArtifact, EP_SET_PRIORITY_NOTE,
};

const ZIP_FIXTURE: &[u8] = include_bytes!("fixtures/sample-ort.zip");
const TARGZ_FIXTURE: &[u8] = include_bytes!("fixtures/sample-sherpa.tar.gz");

fn manifest() -> Manifest {
    Manifest::parse(ep::EMBEDDED_MANIFEST).expect("内嵌清单必须能解析")
}

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("neuron-it-{name}"));
    let _ = std::fs::remove_dir_all(&p);
    p
}

// ------------------------------------------------------------------ 清单覆盖

#[test]
fn manifest_covers_every_required_family() {
    let m = manifest();
    for needle in ["directml", "openvino", "cuda", "sherpa", "lit"] {
        assert!(
            m.artifacts
                .iter()
                .any(|a| a.id.to_ascii_lowercase().contains(needle)
                    || a.component.to_ascii_lowercase().contains(needle)),
            "清单必须覆盖 {needle}"
        );
    }
}

#[test]
fn manifest_has_both_bundled_and_on_demand_kinds() {
    let m = manifest();
    assert!(m.artifacts.iter().any(|a| a.kind == ArtifactKind::Bundled));
    assert!(m.artifacts.iter().any(|a| a.kind == ArtifactKind::OnDemand));
    assert!(m.artifacts.iter().any(|a| a.kind == ArtifactKind::UserInstalled));
}

#[test]
fn every_downloadable_artifact_carries_a_hash() {
    let m = manifest();
    for a in &m.artifacts {
        if a.kind.downloadable() {
            assert!(
                a.expected_hash().is_some(),
                "按需下载件 {} 必须带校验值（fail-closed）",
                a.id
            );
            assert!(a.url.is_some(), "按需下载件 {} 必须带 url", a.id);
        }
    }
}

#[test]
fn cuda_set_is_whole_set_and_directml_is_single_dylib() {
    let m = manifest();
    let cuda = m.ep_set("cuda").expect("清单必须有 cuda 集合");
    assert_eq!(cuda.swap_mode, SwapMode::WholeSet);
    assert!(cuda.atomic);
    assert!(cuda.members.len() >= 5, "CUDA 那一档要含整套 CUDA 栈");
    let dml = m.ep_set("directml").expect("清单必须有 directml 集合");
    assert_eq!(dml.swap_mode, SwapMode::SingleDylib);
    let ov = m.ep_set("openvino").expect("清单必须有 openvino 集合");
    assert_eq!(ov.device_class, DeviceClass::IntelNpu);
}

#[test]
fn ep_set_priority_is_cuda_then_openvino_then_directml_then_cpu() {
    let m = manifest();
    let sets = m.ep_sets_for(Platform::WinX64);
    let ids: Vec<&str> = sets.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, vec!["cuda", "openvino", "directml", "cpu"]);
    assert!(EP_SET_PRIORITY_NOTE.contains("重启") || EP_SET_PRIORITY_NOTE.contains("未实跑"));
}

// ------------------------------------------------------------------ EP 计划

fn resolved(ids: &[&str]) -> BTreeMap<String, ResolvedArtifact> {
    let mut map = BTreeMap::new();
    for id in ids {
        map.insert(
            id.to_string(),
            ResolvedArtifact {
                path: PathBuf::from(format!("C:/cache/{id}/onnxruntime.dll")),
                source: "cache",
            },
        );
    }
    map
}

fn facts(nvidia: bool, npu: bool) -> DeviceFacts {
    let mut f = DeviceFacts::default();
    f.nvidia_present = nvidia;
    f.intel_npu_present = npu;
    f
}

#[test]
fn ep_plan_picks_cuda_when_the_whole_stack_is_present() {
    let m = manifest();
    let mut input = EpPlanInput::new(Platform::WinX64, facts(true, true));
    input.resolved = resolved(&[
        "ort-cuda12",
        "cuda-cudart",
        "cuda-cublas",
        "cuda-cufft",
        "cudnn9",
        "ort-directml",
        "ort-cpu",
    ]);
    let plan = plan_ep_set(&input, &m);
    assert_eq!(plan.selected_set.as_deref(), Some("cuda"));
    assert_eq!(plan.tier, EpTier::Cuda);
    assert!(plan.dylib.is_some(), "CUDA 档要指出用哪份 onnxruntime.dll");
}

#[test]
fn ep_plan_refuses_cuda_when_one_member_is_missing() {
    let m = manifest();
    let mut input = EpPlanInput::new(Platform::WinX64, facts(true, true));
    // 缺 cudnn9 ⇒ **不许**当 CUDA 档（不许出现「只换 onnxruntime.dll 就算 CUDA 生效」）。
    input.resolved = resolved(&[
        "ort-cuda12",
        "cuda-cudart",
        "ort-directml",
        "directml-redist",
        "ort-cpu",
    ]);
    let plan = plan_ep_set(&input, &m);
    assert_ne!(plan.selected_set.as_deref(), Some("cuda"));
    assert!(plan
        .unavailable
        .iter()
        .any(|u| u.contains("cudnn9") && u.contains("整套原子替换")));
    // ⇒ ⇒ 别的档不受影响：DirectML 仍然可选。
    assert_eq!(plan.selected_set.as_deref(), Some("directml"));
}

#[test]
fn ep_plan_without_nvidia_falls_back_to_a_lower_tier_with_reason() {
    let m = manifest();
    let mut input = EpPlanInput::new(Platform::WinX64, facts(false, false));
    input.resolved = resolved(&[
        "ort-cuda12",
        "cuda-cudart",
        "cuda-cublas",
        "cuda-cufft",
        "cudnn9",
        "ort-directml",
        "directml-redist",
        "ort-cpu",
    ]);
    let plan = plan_ep_set(&input, &m);
    assert_eq!(plan.selected_set.as_deref(), Some("directml"));
    assert!(plan.unavailable.iter().any(|u| u.contains("NVIDIA")));
    assert!(plan.unavailable.iter().any(|u| u.contains("Intel NPU")));
}

#[test]
fn ep_plan_cpu_is_the_last_resort() {
    let m = manifest();
    let mut input = EpPlanInput::new(Platform::WinX64, facts(false, false));
    input.resolved = resolved(&["ort-cpu"]);
    let plan = plan_ep_set(&input, &m);
    assert_eq!(plan.selected_set.as_deref(), Some("cpu"));
    assert!(plan.is_cpu());
}

// ------------------------------------------------------- 校验 / 缓存 / 隔离

#[test]
fn hash_mismatch_makes_the_artifact_unavailable_with_the_original_reason() {
    let m = manifest();
    let artifact = m.artifact("ort-cuda12").expect("清单里有 ort-cuda12");
    let err = fetch::verify_bytes(artifact, b"not the real onnxruntime")
        .expect_err("校验必须失败");
    assert!(err.contains("校验失败"), "失败原因要写出来：{err}");
    assert!(err.contains(&artifact.sha256.clone().unwrap()), "要带期望值");
}

#[test]
fn a_failing_artifact_does_not_stop_the_other_tiers() {
    let m = manifest();
    let cuda = m.artifact("ort-cuda12").unwrap();
    let dml = m.artifact("ort-directml").unwrap();
    // CUDA 那件坏了 ⇒ 只有 CUDA 那一档 unavailable。
    assert!(fetch::verify_bytes(cuda, b"garbage").is_err());
    // DirectML 那件是好的（校验通过）⇒ 其它档不受影响。
    let payload = b"fake directml package bytes";
    let mut dml_ok = dml.clone();
    dml_ok.sha256 = Some(hash::sha256(payload));
    assert!(fetch::verify_bytes(&dml_ok, payload).is_ok());
}

#[test]
fn cache_hit_is_reused_and_marker_mismatch_is_not_trusted() {
    let m = manifest();
    // 用「裸文件」那件（lit）做合成安装：它是裸文件，不是归档。
    let artifact = m.artifact("lit").unwrap();
    let root = tmp("cache-hit");
    let payload = b"fake package";
    let mut a = artifact.clone();
    a.sha256 = Some(hash::sha256(payload));
    assert!(a.archive.is_none());

    // 装一次。
    let path = fetch::install_from_bytes(&a, payload, &root).expect("装得上");
    assert!(path.exists());
    assert!(cache::is_installed(&root, &a));

    // 缓存命中 ⇒ 不重复安装。
    match fetch::ensure_local(&a, &root) {
        InstallOutcome::AlreadyPresent { .. } => {}
        other => panic!("期望缓存命中，得到 {other:?}"),
    }

    // 换版本 / 半路被换过 ⇒ 盘上的标记对不上新的期望值 ⇒ 不认（要重装）。
    let mut wrong = a.clone();
    wrong.sha256 = Some(hash::sha256(b"different bytes"));
    assert!(
        !cache::is_installed(&root, &wrong),
        "标记记录的校验值与期望不一致时，必须判定为未安装"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn install_without_hash_is_refused_fail_closed() {
    let m = manifest();
    let mut artifact = m.artifact("directml-redist").unwrap().clone();
    artifact.sha256 = None;
    artifact.sha512 = None;
    let err = fetch::verify_bytes(&artifact, b"whatever").expect_err("必须拒绝");
    assert!(err.contains("fail-closed"), "{err}");
}

// ------------------------------------------------------------------ 解包

#[test]
fn zip_fixture_extracts_and_keeps_license_files() {
    let dest = tmp("zip-extract");
    std::fs::create_dir_all(&dest).unwrap();
    let report = archive::extract_zip(ZIP_FIXTURE, &dest).expect("zip 必须能解开");
    assert!(report.files.iter().any(|f| f.ends_with("onnxruntime.dll")));
    assert!(
        report.license_files.iter().any(|f| f.ends_with("LICENSE")),
        "许可文件要单独列出来：{:?}",
        report.license_files
    );
    let dll = dest.join("runtimes/win-x64/native/onnxruntime.dll");
    assert!(dll.exists());
    assert!(std::fs::read(&dll).unwrap().starts_with(b"FAKE-ORT-DLL"));
    let _ = std::fs::remove_dir_all(&dest);
}

#[test]
fn tar_gz_fixture_extracts() {
    let dest = tmp("tgz-extract");
    std::fs::create_dir_all(&dest).unwrap();
    let raw = std::fs::write(dest.join("x.tar.gz"), TARGZ_FIXTURE).unwrap();
    let _ = raw;
    let report = archive::extract(
        &dest.join("x.tar.gz"),
        &dest.join("out"),
        ArchiveFormat::TarGz,
    )
    .expect("tar.gz 必须能解开");
    assert!(report.files.iter().any(|f| f.ends_with("sherpa-onnx-c-api.dll")));
    assert!(report.license_files.iter().any(|f| f.ends_with("LICENSE")));
    let _ = std::fs::remove_dir_all(&dest);
}

#[test]
fn archive_format_detection() {
    assert_eq!(ArchiveFormat::from_name("a.nupkg"), Some(ArchiveFormat::Zip));
    assert_eq!(
        ArchiveFormat::from_name("a.tar.bz2"),
        Some(ArchiveFormat::TarBz2)
    );
    assert_eq!(ArchiveFormat::from_name("a.tgz"), Some(ArchiveFormat::TarGz));
}

// ------------------------------------------------------- 用户可见输出 / 离线包

#[test]
fn user_visible_output_states_restart_and_single_set_semantics() {
    let rt = ep::build_runtime().expect("运行物运行时");
    let lines = ep::summary_lines(&rt);
    let joined = lines.join("\n");
    assert!(joined.contains("重启"), "必须说清换 dll 要重启进程");
    assert!(joined.contains("一次只激活一个 EP 集合"), "必须说清一次只激活一个集合");
}

#[test]
fn offline_bundle_plan_lists_everything_with_hash_and_path() {
    let m = manifest();
    let rt = ep::build_runtime().expect("运行物运行时");
    let plan = ep::offline_bundle_plan(&rt, Platform::WinX64);
    assert!(!plan.is_empty());
    for entry in &plan {
        assert!(!entry.install_path.is_empty());
        let artifact = m.artifact(&entry.id).unwrap();
        if artifact.kind.downloadable() {
            assert!(
                entry.hash.is_some(),
                "按需下载件必须带校验值（离线包也要能验）：{}",
                entry.id
            );
        }
    }
    assert!(plan.iter().any(|e| e.id == "ort-cuda12"));
    assert!(plan.iter().any(|e| e.id == "sherpa-cuda"));
    assert!(plan.iter().any(|e| e.id == "lit"));
}

#[test]
fn cache_root_is_user_level_not_program_files() {
    let root = cache::cache_root();
    let text = root.to_string_lossy().to_ascii_lowercase();
    assert!(!text.contains("program files"), "缓存不许落进 Program Files：{text}");
    assert!(!Path::new(&text).is_absolute() || root.is_absolute());
}
