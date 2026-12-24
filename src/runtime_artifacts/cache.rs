//! 运行物的落盘位置：缓存根目录、离线目录、随包目录、落盘标记。
//!
//! 缓存落在**用户级**目录（Windows: %LOCALAPPDATA%\ShadowDesktop\runtimes），
//! **不污染 Program Files**（那是只读安装目录，随包运行物才放那里）。
//!
//! 三种来源，按优先级：
//!   1. 离线目录（NEURON_RUNTIME_ARTIFACTS_DIR）—— 用户/企业已备好 ⇒ **不联网**；
//!   2. 缓存目录（按平台推导，可用 NEURON_RUNTIME_CACHE_DIR 覆盖）；
//!   3. 随包目录（exe 同级目录下的同名相对路径）。
//!
//! ⚠ **随包那一族的落位＝exe 同级**（2026-12-24）：清单里 kind=bundled 的运行物，
//!    它的 `install_path` 是**相对 exe 同级目录**的路径 ⇒ ⇒ CUDA 那一族是**裸文件名**
//!    （onnxruntime.dll／onnxruntime_providers_cuda.dll／cudart64_13.dll／…），
//!    桌面端 bundle.resources 把它们映射成裸文件名即可。
//!    ⇒ ⇒ 两条链（ORT 的 provider 命名约定 ＋ cudarc 的 Windows DLL 搜索顺序）
//!    都覆盖 exe 同级 ⇒ ⇒ **不需要新增任何搜索路径机制**。
//!    ⚠ 这一族是「**随包＝已就位**」：`find_bundled` 只看**在不在**（不查校验值，
//!    因为随包那一份在安装时就已经由打包链校验过了）。

use std::path::{Path, PathBuf};

use super::manifest::{Artifact, ArtifactKind};

/// 环境变量：离线目录（用户/企业已备好的运行物根）。
pub const ENV_OFFLINE_DIR: &str = "NEURON_RUNTIME_ARTIFACTS_DIR";
/// 环境变量：缓存根目录覆盖。
pub const ENV_CACHE_DIR: &str = "NEURON_RUNTIME_CACHE_DIR";
/// 落盘标记文件名。
pub const MARKER_FILE: &str = "neuron-artifact.json";

/// 缓存根目录（按平台）。
pub fn cache_root() -> PathBuf {
    if let Ok(p) = std::env::var(ENV_CACHE_DIR) {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local)
                    .join("ShadowDesktop")
                    .join("runtimes");
            }
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata)
                    .join("ShadowDesktop")
                    .join("runtimes");
            }
        }
        PathBuf::from("runtimes")
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("neuron").join("runtimes");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".cache")
                .join("neuron")
                .join("runtimes");
        }
        PathBuf::from("runtimes")
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Caches")
                .join("neuron")
                .join("runtimes");
        }
        PathBuf::from("runtimes")
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        // Android / 其它：沙盒里没有 HOME ⇒ 宿主必须显式给目录。
        PathBuf::from("runtimes")
    }
}

/// 离线目录（用户/企业已备好）。设了就**不联网**。
pub fn offline_root() -> Option<PathBuf> {
    std::env::var(ENV_OFFLINE_DIR)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
}

/// 随包目录（exe 同级目录）。
pub fn bundled_root() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
}

/// 某件运行物在给定根目录下的落盘路径。
pub fn install_path(root: &Path, artifact: &Artifact) -> PathBuf {
    root.join(&artifact.install_path)
}

/// 落盘标记（记录装的是哪一份字节）。
pub fn marker_path(root: &Path, artifact: &Artifact) -> PathBuf {
    root.join(".markers").join(format!("{}.json", artifact.id))
}

/// 落盘标记内容。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Marker {
    /// 运行物 id。
    pub id: String,
    /// 校验算法。
    pub hash_algorithm: String,
    /// 校验值。
    pub hash: String,
    /// 来源（bundled / cache / offline / url）。
    pub source: String,
    /// 装的时间（秒级 unix 时间）。
    pub installed_at: u64,
}

/// 读标记。
pub fn read_marker(root: &Path, artifact: &Artifact) -> Option<Marker> {
    let text = std::fs::read_to_string(marker_path(root, artifact)).ok()?;
    serde_json::from_str(&text).ok()
}

/// 写标记。
pub fn write_marker(
    root: &Path,
    artifact: &Artifact,
    algorithm: &str,
    hash: &str,
    source: &str,
) -> std::io::Result<()> {
    let path = marker_path(root, artifact);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let marker = Marker {
        id: artifact.id.clone(),
        hash_algorithm: algorithm.to_string(),
        hash: hash.to_string(),
        source: source.to_string(),
        installed_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };
    let text = serde_json::to_string_pretty(&marker)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, text)
}

/// 这件运行物是否已经装好（**标记在 ＋ 校验值对得上**才算）。
pub fn is_installed(root: &Path, artifact: &Artifact) -> bool {
    let marker = match read_marker(root, artifact) {
        Some(m) => m,
        None => {
            // 没有标记 ⇒ 不认（标记就是"装好了"的凭据）。
            return false;
        }
    };
    let expected = match artifact.expected_hash() {
        Some((alg, h)) => (alg.as_str(), h.to_string()),
        None => return false,
    };
    if marker.hash_algorithm != expected.0 {
        return false;
    }
    if !super::hash::hex_eq(&marker.hash, &expected.1) {
        return false;
    }
    install_path(root, artifact).exists()
}

/// 在离线目录里找这件运行物（**不联网**：企业/内网场景，用户已备好）。
pub fn find_offline(artifact: &Artifact) -> Option<PathBuf> {
    let root = offline_root()?;
    let candidate = install_path(&root, artifact);
    if candidate.exists() {
        Some(candidate)
    } else {
        None
    }
}

/// 在随包目录里找这件运行物。
pub fn find_bundled(artifact: &Artifact) -> Option<PathBuf> {
    let root = bundled_root()?;
    let candidate = install_path(&root, artifact);
    if candidate.exists() {
        Some(candidate)
    } else {
        None
    }
}

/// 这件运行物当前能从哪里拿到（离线 → 缓存 → 随包）。
pub fn resolve_existing(artifact: &Artifact) -> Option<(PathBuf, &'static str)> {
    if artifact.kind == ArtifactKind::UserInstalled {
        return None;
    }
    if let Some(p) = find_offline(artifact) {
        return Some((p, "offline"));
    }
    let root = cache_root();
    if is_installed(&root, artifact) {
        return Some((install_path(&root, artifact), "cache"));
    }
    if let Some(p) = find_bundled(artifact) {
        return Some((p, "bundled"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime_artifacts::manifest::{HashAlgorithm, Platform};

    fn artifact(id: &str, kind: ArtifactKind) -> Artifact {
        Artifact {
            id: id.to_string(),
            component: "onnxruntime".to_string(),
            kind,
            ep_set: None,
            platform: Platform::WinX64,
            url: None,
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
            provides: None,
            requires: vec![],
            failure: crate::runtime_artifacts::manifest::FailureSemantics::Fallback,
            note: String::new(),
        }
    }

    #[test]
    fn marker_roundtrip_and_installed_check() {
        let dir = std::env::temp_dir().join("neuron-cache-test-1");
        let _ = std::fs::remove_dir_all(&dir);
        let a = artifact("ort-cpu", ArtifactKind::OnDemand);
        assert!(!is_installed(&dir, &a));
        std::fs::create_dir_all(install_path(&dir, &a).parent().unwrap()).unwrap();
        std::fs::write(install_path(&dir, &a), b"x").unwrap();
        write_marker(&dir, &a, "sha256", &"aa".repeat(32), "cache").unwrap();
        assert!(is_installed(&dir, &a));
        // 校验值对不上 ⇒ 不认（半路被换过 = 不是那一份）。
        write_marker(&dir, &a, "sha256", &"bb".repeat(32), "cache").unwrap();
        assert!(!is_installed(&dir, &a));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bundled_install_path_is_a_bare_name_under_the_exe_root() {
        // ⚠ 随包那一族的落位＝**exe 同级** ⇒ ⇒ 相对路径是裸文件名（不带子目录）。
        let mut a = artifact("ort-cuda13", ArtifactKind::Bundled);
        a.install_path = "onnxruntime_providers_cuda.dll".to_string();
        let p = install_path(Path::new("/opt/app"), &a);
        assert_eq!(p, Path::new("/opt/app/onnxruntime_providers_cuda.dll"));
        // ⇒ ⇒ 落位与 exe 同级 ⇒ ⇒ ORT 按 provider 命名约定找得到它。
        assert!(p.parent().unwrap() == Path::new("/opt/app"));
    }

    #[test]
    fn install_path_is_relative_to_root() {
        let a = artifact("ort-cuda", ArtifactKind::OnDemand);
        let p = install_path(Path::new("/cache"), &a);
        assert!(p.ends_with("ort/ort-cuda/onnxruntime.dll"));
    }
}
