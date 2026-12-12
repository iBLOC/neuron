//! 按需下载 ＋ 校验 ＋ 解包 ＋ 落盘。
//!
//! 语义（**失败即该档 unavailable ＋ 原因，不影响其它档**）：
//!   · 有缓存且校验值对得上 ⇒ 直接用（缓存命中）；
//!   · 离线目录里有 ⇒ 直接用（**不联网**，企业/内网场景）；
//!   · 否则下载到临时文件，**边下边算校验值** ⇒ 对不上就删临时文件、报原因；
//!   · 校验通过才解包落盘并写标记（标记 = "装的是哪一份字节"的凭据）。

use std::path::{Path, PathBuf};

use super::archive::{self, ArchiveFormat};
use super::cache;
use super::hash::{Sha256, Sha512};
use super::manifest::{Artifact, HashAlgorithm};

/// 一件运行物的安装结果。
#[derive(Debug, Clone)]
pub enum InstallOutcome {
    /// 已经在位（缓存命中 / 离线目录 / 随包）。
    AlreadyPresent { path: PathBuf, source: String },
    /// 这次装好了。
    Installed { path: PathBuf, bytes: u64 },
    /// 装不了 —— **这一档 unavailable，别的档不受影响**。
    Unavailable { reason: String },
}

impl InstallOutcome {
    /// 落盘路径（成功时）。
    pub fn path(&self) -> Option<&Path> {
        match self {
            InstallOutcome::AlreadyPresent { path, .. } => Some(path),
            InstallOutcome::Installed { path, .. } => Some(path),
            InstallOutcome::Unavailable { .. } => None,
        }
    }

    /// 失败原因（失败时**原文**给出去，不改写、不吞掉）。
    pub fn reason(&self) -> Option<&str> {
        match self {
            InstallOutcome::Unavailable { reason } => Some(reason),
            _ => None,
        }
    }

    /// 成功与否。
    pub fn is_ok(&self) -> bool {
        !matches!(self, InstallOutcome::Unavailable { .. })
    }
}

/// 该件应当被校验的（算法, 十六进制）。
pub fn expected_hash(artifact: &Artifact) -> Option<(HashAlgorithm, String)> {
    artifact
        .expected_hash()
        .map(|(alg, h)| (alg, h.to_string()))
}

/// 校验一段字节是不是"那一份"。
///
/// 没有校验值 ⇒ **fail-closed**（拒绝安装）：宁可这一档 unavailable，
/// 也不许装一个来路不明的字节。
pub fn verify_bytes(artifact: &Artifact, bytes: &[u8]) -> Result<(), String> {
    let (alg, expected) = match expected_hash(artifact) {
        Some(v) => v,
        None => {
            return Err(format!(
                "运行物 {} 没有 {} 校验值 ⇒ 拒绝安装（fail-closed）",
                artifact.id,
                artifact.hash_algorithm.as_str()
            ))
        }
    };
    let actual = match alg {
        HashAlgorithm::Sha256 => super::hash::sha256(bytes),
        HashAlgorithm::Sha512 => super::hash::sha512(bytes),
    };
    if !super::hash::hex_eq(&actual, &expected) {
        return Err(format!(
            "{} 校验失败：期望 {}，实际 {}",
            alg.as_str(),
            expected,
            actual
        ));
    }
    Ok(())
}

/// 该件落盘的目标（文件或目录）。
pub fn install_target(root: &Path, artifact: &Artifact) -> PathBuf {
    if artifact.archive.is_some() {
        root.join(&artifact.install_path)
    } else {
        root.join(&artifact.install_path)
    }
}

/// 从一段字节安装：校验 → 落盘 → 解包 → 写标记。
pub fn install_from_bytes(artifact: &Artifact, bytes: &[u8], root: &Path) -> Result<PathBuf, String> {
    verify_bytes(artifact, bytes)?;
    let target = install_target(root, artifact);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("建目录失败：{e}"))?;
    }
    let raw_path = target.with_extension("download");
    std::fs::write(&raw_path, bytes).map_err(|e| format!("写临时文件失败：{e}"))?;
    let result = unpack_into(artifact, &raw_path, &target, root);
    let _ = std::fs::remove_file(&raw_path);
    result
}

/// 从磁盘上的文件安装（离线目录场景：用户已备好）。
pub fn install_from_file(
    artifact: &Artifact,
    file: &Path,
    root: &Path,
) -> Result<PathBuf, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("读离线文件失败：{e}"))?;
    verify_bytes(artifact, &bytes)?;
    let target = install_target(root, artifact);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("建目录失败：{e}"))?;
    }
    let raw_path = target.with_extension("download");
    std::fs::copy(file, &raw_path).map_err(|e| format!("复制离线文件失败：{e}"))?;
    let result = unpack_into(artifact, &raw_path, &target, root);
    let _ = std::fs::remove_file(&raw_path);
    result
}

/// 解包（裸文件就是直接搬过去）。
fn unpack_into(
    artifact: &Artifact,
    raw_path: &Path,
    target: &Path,
    root: &Path,
) -> Result<PathBuf, String> {
    match artifact.archive {
        None => {
            let dest = target.with_extension("tmp-install");
            std::fs::copy(raw_path, &dest).map_err(|e| format!("落盘失败：{e}"))?;
            std::fs::rename(&dest, target).map_err(|e| format!("落盘失败：{e}"))?;
        }
        Some(format) => {
            std::fs::create_dir_all(target).map_err(|e| format!("建解包目录失败：{e}"))?;
            let report = archive::extract(raw_path, target, format)
                .map_err(|e| format!("解包失败：{e}"))?;
            // 许可文件必须一起落盘（再分发条件要求随件附许可原文）。
            let _ = report;
        }
    }
    let (alg, expected) = expected_hash(artifact).unwrap_or((HashAlgorithm::Sha256, String::new()));
    cache::write_marker(root, artifact, alg.as_str(), &expected, "download")
        .map_err(|e| format!("写标记失败：{e}"))?;
    Ok(target.to_path_buf())
}

/// 下载并安装（**边下边算校验值**，不把大文件读进内存）。
pub async fn download_and_install(artifact: &Artifact, root: &Path) -> Result<PathBuf, String> {
    let url = artifact
        .url
        .as_deref()
        .ok_or_else(|| format!("运行物 {} 没有 url", artifact.id))?;
    let (alg, expected) = expected_hash(artifact)
        .ok_or_else(|| format!("运行物 {} 没有校验值 ⇒ 拒绝下载", artifact.id))?;

    let target = install_target(root, artifact);
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("建目录失败：{e}"))?;
    }
    let tmp = target.with_extension("part");

    let client = reqwest::Client::new();
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("下载失败（{url}）：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("下载失败（{url}）：HTTP {}", resp.status()));
    }
    let mut file = tokio::fs::File::create(&tmp)
        .await
        .map_err(|e| format!("建临时文件失败：{e}"))?;
    let mut h256 = Sha256::new();
    let mut h512 = Sha512::new();
    let mut total: u64 = 0;
    let mut stream = resp;
    while let Some(chunk) = stream.chunk().await.map_err(|e| format!("下载中断：{e}"))? {
        total += chunk.len() as u64;
        match alg {
            HashAlgorithm::Sha256 => h256.update(&chunk),
            HashAlgorithm::Sha512 => h512.update(&chunk),
        }
        use tokio::io::AsyncWriteExt;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("写临时文件失败：{e}"))?;
    }
    use tokio::io::AsyncWriteExt;
    file.flush().await.map_err(|e| format!("落盘失败：{e}"))?;
    drop(file);

    let actual = match alg {
        HashAlgorithm::Sha256 => super::hash::to_hex(&h256.finalize()),
        HashAlgorithm::Sha512 => super::hash::to_hex(&h512.finalize()),
    };
    if !super::hash::hex_eq(&actual, &expected) {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(format!(
            "{} 校验失败：期望 {}，实际 {}",
            alg.as_str(),
            expected,
            actual
        ));
    }
    // 校验通过 ⇒ 解包落盘。
    let format = artifact.archive.unwrap_or(ArchiveFormat::Zip);
    std::fs::create_dir_all(&target).map_err(|e| format!("建解包目录失败：{e}"))?;
    archive::extract(&tmp, &target, format).map_err(|e| format!("解包失败：{e}"))?;
    let _ = tokio::fs::remove_file(&tmp).await;
    cache::write_marker(root, artifact, alg.as_str(), &expected, "download")
        .map_err(|e| format!("写标记失败：{e}"))?;
    let _ = total;
    Ok(target)
}

/// 确保一件运行物在位（**同步**版本：只用已经在盘上的东西，不联网）。
pub fn ensure_local(artifact: &Artifact, root: &Path) -> InstallOutcome {
    if cache::is_installed(root, artifact) {
        return InstallOutcome::AlreadyPresent {
            path: cache::install_path(root, artifact),
            source: "cache".to_string(),
        };
    }
    if let Some((path, source)) = cache::resolve_existing(artifact) {
        return InstallOutcome::AlreadyPresent {
            path,
            source: source.to_string(),
        };
    }
    InstallOutcome::Unavailable {
        reason: format!("运行物 {} 未安装（{}）", artifact.id, artifact.install_path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime_artifacts::manifest::{ArtifactKind, Platform};

    fn artifact(sha: Option<&str>) -> Artifact {
        Artifact {
            id: "ort-cuda".to_string(),
            component: "onnxruntime".to_string(),
            kind: ArtifactKind::OnDemand,
            ep_set: Some("cuda".to_string()),
            platform: Platform::WinX64,
            url: Some("https://example/ort.zip".to_string()),
            sha256: sha.map(|s| s.to_string()),
            sha512: None,
            hash_algorithm: HashAlgorithm::Sha256,
            bytes: None,
            bytes_status: None,
            license: None,
            license_files: vec![],
            license_note: None,
            license_verified: false,
            archive: None,
            install_path: "ort/cuda/onnxruntime.dll".to_string(),
            dylib_subpath: None,
            dll_search_paths: vec![],
            provides: Some("onnxruntime.dll".to_string()),
            requires: vec![],
            failure: crate::runtime_artifacts::manifest::FailureSemantics::Fallback,
            note: String::new(),
        }
    }

    #[test]
    fn verify_bytes_rejects_mismatch() {
        let a = artifact(Some(&"11".repeat(32)));
        let err = verify_bytes(&a, b"not the right bytes").unwrap_err();
        assert!(err.contains("校验失败"));
    }

    #[test]
    fn verify_bytes_rejects_missing_hash_fail_closed() {
        let a = artifact(None);
        let err = verify_bytes(&a, b"whatever").unwrap_err();
        assert!(err.contains("fail-closed"));
    }

    #[test]
    fn install_from_bytes_fails_on_hash_mismatch_and_leaves_nothing_installed() {
        let dir = std::env::temp_dir().join("neuron-fetch-test-1");
        let _ = std::fs::remove_dir_all(&dir);
        let a = artifact(Some(&"22".repeat(32)));
        let err = install_from_bytes(&a, b"payload", &dir).unwrap_err();
        assert!(err.contains("校验失败"));
        assert!(!cache::is_installed(&dir, &a));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_from_bytes_then_cache_hit() {
        let dir = std::env::temp_dir().join("neuron-fetch-test-2");
        let _ = std::fs::remove_dir_all(&dir);
        let payload = b"pretend this is onnxruntime.dll";
        let a = artifact(Some(&super::super::hash::sha256(payload)));
        let path = install_from_bytes(&a, payload, &dir).unwrap();
        assert!(path.exists());
        assert!(cache::is_installed(&dir, &a));
        // 第二次 ⇒ 缓存命中，不重复安装。
        let out = ensure_local(&a, &dir);
        assert!(matches!(out, InstallOutcome::AlreadyPresent { .. }));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
