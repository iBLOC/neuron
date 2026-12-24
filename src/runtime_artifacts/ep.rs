//! 加速运行物的运行时门面：清单 → 设备事实 → EP 计划 → 装运行物 → 设 ORT_DYLIB_PATH。
//!
//! **三条硬语义（写在这里，也写进用户可见输出与交回件）**：
//!
//! 1. **一次只激活一个 EP 集合** —— ort 是 load-dynamic，一次只 LoadLibrary 一份
//!    onnxruntime.dll ⇒ ⇒ DirectML 与 CUDA 不可并存。
//! 2. **换 dll 必须重启进程** —— ort 的 dylib 是进程级 OnceLock（首次建 Session 时
//!    LoadLibrary 一次）⇒ ⇒ "运行时选档"在体验上是**下次启动生效**，不是热切换。
//! 3. **CUDA 那一档是整套原子替换** —— onnxruntime.dll（CUDA EP 版）与
//!    providers_cuda ＋ cudart/cuBLAS（**CUDA 13 一代**）成套在位 ⇒ ⇒ 缺一件就不算
//!    CUDA 档。⚠ **cuDNN 与 cuFFT 不在这一套里**（实跑 PE 导入表证明非依赖）。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use super::cache;
use super::device::{self, DeviceFacts};
use super::fetch::{self, InstallOutcome};
use super::manifest::{Artifact, Manifest, Platform};
use super::plan::{plan_ep_set, EpPlan, EpPlanInput, ResolvedArtifact, EP_SET_PRIORITY_NOTE};

/// 环境变量：清单路径覆盖（企业/离线包可以自带一份清单）。
pub const ENV_MANIFEST: &str = "NEURON_RUNTIME_ARTIFACTS_MANIFEST";
/// 环境变量：强制指定 EP 集合。
pub const ENV_EP_SET: &str = device::ENV_EP_SET;

/// 清单本体（**编译进二进制** ⇒ 发行包不需要额外带一份清单文件）。
pub const EMBEDDED_MANIFEST: &str = include_str!("../../scripts/neuron-runtime-artifacts.json");

/// 读清单（默认用内嵌的那份；env 可指向一份覆盖清单）。
pub fn load_manifest() -> Result<Manifest, String> {
    match std::env::var(ENV_MANIFEST) {
        Ok(p) if !p.trim().is_empty() => {
            Manifest::load(std::path::Path::new(&p)).map_err(|e| e.to_string())
        }
        _ => Manifest::parse(EMBEDDED_MANIFEST).map_err(|e| e.to_string()),
    }
}

/// 一次进程里的运行物运行时状态。
#[derive(Debug, Clone)]
pub struct EpRuntime {
    /// 清单。
    pub manifest: Manifest,
    /// 计划。
    pub plan: EpPlan,
    /// 缓存根。
    pub cache_root: PathBuf,
    /// 是否在离线模式（有离线目录 ⇒ 不联网）。
    pub offline: bool,
    /// 算出这份计划的**输入**（设备事实 ＋ 显存 ＋ 已解析的运行物）。
    ///
    /// ⚠ 留着它是为了能**按体量再算一次**（见 `plan_for_required_bytes`）——
    /// 进程级计划那一刻还不知道要跑哪个模型 ⇒ ⇒ 那时算的档位只是初判。
    pub input: EpPlanInput,
}

static RUNTIME: OnceLock<EpRuntime> = OnceLock::new();

/// 准备运行物运行时（**进程内只做一次**）。
///
/// 这一步必须在**第一次触碰 ort 之前**跑完 —— 因为 ort 的 dylib 是进程级 OnceLock，
/// 第一次建 Session 时才 LoadLibrary ⇒ ⇒ ORT_DYLIB_PATH 必须先定下来。
pub fn prepare() -> Result<&'static EpRuntime, String> {
    if let Some(rt) = RUNTIME.get() {
        return Ok(rt);
    }
    let rt = build_runtime()?;
    let _ = RUNTIME.set(rt);
    Ok(RUNTIME.get().expect("runtime just set"))
}

/// 构造运行物运行时（不落进 OnceLock —— 单测用）。
pub fn build_runtime() -> Result<EpRuntime, String> {
    let manifest = load_manifest()?;
    let platform = Platform::current();
    let facts = device::detect(platform);
    let cache_root = cache::cache_root();
    let offline = cache::offline_root().is_some();

    let mut resolved: BTreeMap<String, ResolvedArtifact> = BTreeMap::new();
    for artifact in manifest.artifacts_for(platform) {
        if let Some((path, source)) = cache::resolve_existing(artifact) {
            resolved.insert(
                artifact.id.clone(),
                ResolvedArtifact {
                    path,
                    source,
                },
            );
        }
    }

    // 这一档的运行时目录（CUDA 那套的 bin/x64 之类）⇒ ⇒ 要在加载 dll 之前
    // 加进 DLL 搜索路径，否则 onnxruntime.dll 找不到 cudart/cuBLAS/cuDNN。
    let load_dirs = runtime_load_dirs(&manifest, &resolved, platform);

    let mut input = EpPlanInput::new(platform, facts);
    input.requested = device::requested_ep_set();
    input.resolved = resolved;
    // ⚠ **显存余量判据**（2026-12-24）—— 选档不只看「有没有卡」，还要看**余量**
    // （探不到就说探不到 ⇒ ⇒ 探针失败**不**排除 CUDA 档）。
    input.vram = Some(device::detect_vram());
    let mut plan = plan_ep_set(&input, &manifest);

    // 定下这次进程要用的 onnxruntime.dll（**必须在 ort 加载之前**）。
    if let Some(dylib) = plan.dylib.clone() {
        if dylib.exists() {
            // SAFETY: 单进程内设置环境变量；本函数在 ort 加载前调用，且不会并发改同一个键。
            unsafe {
                std::env::set_var("ORT_DYLIB_PATH", &dylib);
            }
            plan.reasons
                .push(format!("ORT_DYLIB_PATH 已指向 {}", dylib.display()));
        } else {
            plan.reasons.push(format!(
                "计划里的 onnxruntime.dll（{}）不在位 ⇒ 退回系统那份",
                dylib.display()
            ));
            plan.dylib = None;
        }
    }

    // 把运行时目录加进 DLL 搜索路径（**必须在 ort 加载之前**）。
    if !load_dirs.is_empty() {
        let joined = load_dirs
            .iter()
            .map(|d| d.display().to_string())
            .collect::<Vec<_>>()
            .join(DLL_PATH_SEP);
        #[cfg(target_os = "windows")]
        {
            let existing = std::env::var("PATH").unwrap_or_default();
            let new_path = if existing.is_empty() {
                joined.clone()
            } else {
                format!("{joined};{existing}")
            };
            // SAFETY: 进程内改 PATH；本函数在 ort 加载前调用一次。
            unsafe {
                std::env::set_var("PATH", new_path);
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let existing = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
            let new_path = if existing.is_empty() {
                joined.clone()
            } else {
                format!("{joined}:{existing}")
            };
            // SAFETY: 同上。
            unsafe {
                std::env::set_var("LD_LIBRARY_PATH", new_path);
            }
        }
        plan.reasons.push(format!("运行时目录已加入 DLL 搜索路径：{joined}"));
    }

    Ok(EpRuntime {
        manifest,
        plan,
        cache_root,
        offline,
        input,
    })
}

/// DLL 搜索路径分隔符。
#[cfg(target_os = "windows")]
const DLL_PATH_SEP: &str = ";";
#[cfg(not(target_os = "windows"))]
const DLL_PATH_SEP: &str = ":";

/// 这一档要用到的运行时目录（相对已解析的落盘根）。
fn runtime_load_dirs(
    manifest: &Manifest,
    resolved: &BTreeMap<String, ResolvedArtifact>,
    platform: Platform,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for artifact in manifest.artifacts_for(platform) {
        if artifact.dll_search_paths.is_empty() {
            continue;
        }
        if let Some(r) = resolved.get(&artifact.id) {
            for sub in &artifact.dll_search_paths {
                let dir = r.path.join(sub);
                if dir.exists() {
                    dirs.push(dir);
                }
            }
        }
    }
    dirs
}

/// 用户可见的说明行（**中文化**，进日志与将来的 HTTP 面）。
pub fn summary_lines(rt: &EpRuntime) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(rt.plan.summary());
    for r in &rt.plan.reasons {
        lines.push(format!("· {r}"));
    }
    for u in &rt.plan.unavailable {
        lines.push(format!("· 未选用：{u}"));
    }
    if rt.offline {
        lines.push(
            "· 离线模式：已配置本地运行物目录（NEURON_RUNTIME_ARTIFACTS_DIR）⇒ 不联网下载"
                .to_string(),
        );
    }
    lines.push(format!("· 选档依据：{EP_SET_PRIORITY_NOTE}"));
    // ⚠ 显存余量要**说在脸上**（2026-12-24）—— 「探不到」与「不够」是两件事。
    if let Some(vram) = &rt.plan.vram {
        lines.push(format!("· 显存：{}", vram.note));
    }
    // ⚠ 随包了什么也要看得见（缺件 ⇒ CUDA 档起不来 ⇒ 用户要有数）。
    let bundled = bundled_components(rt);
    if !bundled.is_empty() {
        lines.push(format!(
            "· 随包组件（{} 件已就位）：{}",
            bundled.len(),
            bundled
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>()
                .join("、")
        ));
    }
    // 许可与再分发条件（**必须让用户看见**）。
    let set_id = match &rt.plan.selected_set {
        Some(s) => s.clone(),
        None => String::new(),
    };
    if let Some(set) = rt.manifest.ep_set(&set_id) {
        let mut any = false;
        for m in &set.members {
            if let Some(a) = rt.manifest.artifact(m) {
                if let Some(lic) = &a.license {
                    any = true;
                    let verified = if a.license_verified {
                        "已核"
                    } else {
                        "未核"
                    };
                    let mut line = format!(
                        "· 随件许可：{}（{}，许可结论{}）",
                        lic,
                        a.id,
                        verified
                    );
                    if let Some(note) = &a.license_note {
                        line.push_str(&format!(" —— {note}"));
                    }
                    if !a.license_files.is_empty() {
                        line.push_str(&format!("（许可原文随件落盘：{}）", a.license_files.join("、")));
                    }
                    lines.push(line);
                }
            }
        }
        if any {
            lines.push(
                "· 再分发条件：随件运行物只由本应用访问、不得单独售卖、须随附许可原文。"
                    .to_string(),
            );
        }
    }
    lines.push(
        "· 注意：ORT 是 load-dynamic，一次进程只加载一份 onnxruntime.dll ⇒ ⇒ 换 EP 集合**必须重启本进程**（下次启动生效），不是热切换；且一次只激活一个 EP 集合。"
            .to_string(),
    );
    lines
}

/// 一件运行物的装法结果（用于「静默下载」的落盘与回报）。
#[derive(Debug, Clone)]
pub struct ArtifactInstall {
    /// 运行物 id。
    pub id: String,
    /// 结果。
    pub outcome: InstallOutcome,
}

/// 装一个 EP 集合里缺的件（**静默**：不弹窗、不问用户）。
///
/// 失败 ⇒ 那一档 unavailable（带原因原文），**不影响其它档**。
pub async fn ensure_ep_set(
    rt: &EpRuntime,
    set_id: &str,
) -> Result<Vec<ArtifactInstall>, String> {
    let set = rt
        .manifest
        .ep_set(set_id)
        .ok_or_else(|| format!("清单里没有 EP 集合 {set_id}"))?;
    let mut out = Vec::new();
    for member in &set.members {
        let artifact = match rt.manifest.artifact(member) {
            Some(a) => a,
            None => {
                out.push(ArtifactInstall {
                    id: member.clone(),
                    outcome: InstallOutcome::Unavailable {
                        reason: format!("清单里没有运行物 {member}"),
                    },
                });
                continue;
            }
        };
        if artifact.platform != Platform::current() {
            out.push(ArtifactInstall {
                id: member.clone(),
                outcome: InstallOutcome::Unavailable {
                    reason: format!(
                        "运行物 {member} 是 {} 平台的，本机是 {}",
                        artifact.platform.as_str(),
                        Platform::current().as_str()
                    ),
                },
            });
            continue;
        }
        // 已在位 ⇒ 缓存命中。
        if let Some((path, source)) = cache::resolve_existing(artifact) {
            out.push(ArtifactInstall {
                id: member.clone(),
                outcome: InstallOutcome::AlreadyPresent {
                    path,
                    source: source.to_string(),
                },
            });
            continue;
        }
        let outcome = match fetch::download_and_install(artifact, &rt.cache_root).await {
            Ok(path) => InstallOutcome::Installed {
                path,
                bytes: artifact.bytes.unwrap_or(0),
            },
            Err(reason) => InstallOutcome::Unavailable { reason },
        };
        out.push(ArtifactInstall {
            id: member.clone(),
            outcome,
        });
    }
    Ok(out)
}

/// 静默后台装某一档（**界面不出现"请手动下载"这一步**）。
///
/// 返回 false 表示当前没有 tokio 运行时 ⇒ 调用方自己挑时机。
pub fn spawn_background_install(set_id: &str) -> bool {
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        return false;
    };
    let set_id = set_id.to_string();
    handle.spawn(async move {
        let rt = match build_runtime() {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("[neuron] 运行物后台准备失败：{e}");
                return;
            }
        };
        match ensure_ep_set(&rt, &set_id).await {
            Ok(results) => {
                let failed: Vec<&ArtifactInstall> = results
                    .iter()
                    .filter(|r| !r.outcome.is_ok())
                    .collect();
                if failed.is_empty() {
                    tracing::info!(
                        "[neuron] 加速运行物（{}）已在后台装好 ⇒ **下次启动生效**（ORT 一次进程只加载一份 onnxruntime.dll，换 dll 必须重启进程）",
                        set_id
                    );
                } else {
                    for f in failed {
                        tracing::warn!(
                            "[neuron] 加速运行物 {} 装不上 ⇒ 该档 unavailable：{}",
                            f.id,
                            f.outcome.reason().unwrap_or("未知原因")
                        );
                    }
                }
            }
            Err(e) => tracing::warn!("[neuron] 加速运行物后台准备失败：{e}"),
        }
    });
    true
}

/// 离线全量包的一条目（**企业/内网：一次拿到全部 DLL**）。
#[derive(Debug, Clone)]
pub struct BundleEntry {
    /// 运行物 id。
    pub id: String,
    /// 官方来源 URL。
    pub url: Option<String>,
    /// 校验值（算法, 十六进制）。
    pub hash: Option<(String, String)>,
    /// 落盘相对路径。
    pub install_path: String,
    /// 体积字节。
    pub bytes: Option<u64>,
    /// 许可标识。
    pub license: Option<String>,
}

/// 离线全量包的计划（**只列，不下载**）。
pub fn offline_bundle_plan(rt: &EpRuntime, platform: Platform) -> Vec<BundleEntry> {
    rt.manifest
        .artifacts_for(platform)
        .into_iter()
        .map(|a: &Artifact| BundleEntry {
            id: a.id.clone(),
            url: a.url.clone(),
            hash: a
                .expected_hash()
                .map(|(alg, h)| (alg.as_str().to_string(), h.to_string())),
            install_path: a.install_path.clone(),
            bytes: a.bytes,
            license: a.license.clone(),
        })
        .collect()
}

/// 把已经在盘上的运行物汇成一份可分发的离线包（**只拷不下载**）。
pub fn materialize_offline_bundle(
    rt: &EpRuntime,
    dest: &std::path::Path,
    platform: Platform,
) -> Result<Vec<BundleEntry>, String> {
    std::fs::create_dir_all(dest).map_err(|e| format!("建离线包目录失败：{e}"))?;
    let plan = offline_bundle_plan(rt, platform);
    let mut copied = Vec::new();
    for entry in plan {
        let artifact = match rt.manifest.artifact(&entry.id) {
            Some(a) => a,
            None => continue,
        };
        if let Some((src, _)) = cache::resolve_existing(artifact) {
            let target = dest.join(&entry.install_path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("建目录失败：{e}"))?;
            }
            if src.is_dir() {
                copy_dir(&src, &target)?;
            } else {
                std::fs::copy(&src, &target).map_err(|e| format!("复制失败：{e}"))?;
            }
            copied.push(entry);
        }
    }
    Ok(copied)
}

fn copy_dir(src: &std::path::Path, dst: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("建目录失败：{e}"))?;
    let entries = std::fs::read_dir(src).map_err(|e| format!("读目录失败：{e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let target = dst.join(name);
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            std::fs::copy(&path, &target).map_err(|e| format!("复制失败：{e}"))?;
        }
    }
    Ok(())
}

/// 按「这一档要装下的字节」再算一次 EP 计划（**显存余量判据**）。
///
/// ⚠ **它不改 ORT_DYLIB_PATH** —— dylib 是进程级 OnceLock，`prepare()` 定过一次
/// 就定了 ⇒ ⇒ 这一份计划**只用它的档位**（tier）：回落 CPU ＝ 不挂 CUDA EP，
/// 但仍然是同一份 onnxruntime.dll（CUDA-EP 版里本来就有 CPU EP）⇒ ⇒ 回落不炸。
///
/// ⚠ 用它的地方：**知道模型体量的那一刻**（例如建 ORT 会话时）。
pub fn plan_for_required_bytes(rt: &EpRuntime, required_bytes: u64) -> EpPlan {
    let mut input = rt.input.clone();
    input.required_vram_bytes = Some(required_bytes);
    plan_ep_set(&input, &rt.manifest)
}

/// 一件**随包**组件（用户可见面的一部分）。
#[derive(Debug, Clone, serde::Serialize)]
pub struct BundledComponent {
    /// 运行物 id。
    pub id: String,
    /// 组件名。
    pub component: String,
    /// 它提供什么（文件名）。
    pub provides: Option<String>,
    /// 落盘路径（绝对路径）。
    pub path: String,
    /// 来源（bundled / cache / offline）。
    pub source: String,
    /// 许可标识。
    pub license: Option<String>,
    /// 许可结论是否已实核。
    pub license_verified: bool,
    /// 体积字节（未核 ⇒ None）。
    pub bytes: Option<u64>,
}

/// **随包组件清单**（当前平台上，随包且已在位的那些）。
///
/// ⚠ 用户原话「不能让用户看不到『它退回 CPU 了』」⇒ ⇒ **随包了什么也得看得见**
/// （否则用户以为装了个 CUDA 版，其实缺件）。
pub fn bundled_components(rt: &EpRuntime) -> Vec<BundledComponent> {
    let mut out = Vec::new();
    for artifact in rt.manifest.artifacts_for(Platform::current()) {
        if artifact.kind != crate::runtime_artifacts::manifest::ArtifactKind::Bundled {
            continue;
        }
        let Some((path, source)) = cache::resolve_existing(artifact) else {
            continue;
        };
        out.push(BundledComponent {
            id: artifact.id.clone(),
            component: artifact.component.clone(),
            provides: artifact.provides.clone(),
            path: path.display().to_string(),
            source: source.to_string(),
            license: artifact.license.clone(),
            license_verified: artifact.license_verified,
            bytes: artifact.bytes,
        });
    }
    out
}

/// 探到的设备事实（供别处读）。
pub fn device_facts() -> DeviceFacts {
    device::detect(Platform::current())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_manifest_parses() {
        let m = Manifest::parse(EMBEDDED_MANIFEST).expect("内嵌清单必须能解析");
        assert!(!m.artifacts.is_empty());
        assert!(!m.ep_sets.is_empty());
    }

    #[test]
    fn embedded_manifest_covers_required_components() {
        let m = Manifest::parse(EMBEDDED_MANIFEST).unwrap();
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
    fn summary_mentions_restart_semantics() {
        let rt = build_runtime().expect("runtime");
        let lines = summary_lines(&rt);
        assert!(lines.iter().any(|l| l.contains("重启")));
        assert!(lines.iter().any(|l| l.contains("一次只激活一个 EP 集合")));
    }
}
