use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc::UnboundedSender;

use super::source::{DownloadCtl, DownloadProgress, ParsedReference, Source};

/// ModelScope source implementation.
///
/// Uses the `modelscope-cli` command-line tool for downloading models.
/// Falls back to HTTP API if CLI is not available.
pub struct ModelScopeSource {
    cli_path: PathBuf,
    endpoint: Option<String>,
}

impl ModelScopeSource {
    pub fn new(cli_path: PathBuf) -> Self {
        Self {
            cli_path,
            endpoint: None,
        }
    }

    pub fn with_endpoint(cli_path: PathBuf, endpoint: Option<String>) -> Self {
        Self { cli_path, endpoint }
    }
}

#[async_trait]
impl Source for ModelScopeSource {
    fn id(&self) -> &str {
        "modelscope"
    }
    fn name(&self) -> &str {
        "ModelScope"
    }
    fn base_url(&self) -> Option<&str> {
        self.endpoint.as_deref()
    }

    fn parse_reference(&self, reference: &str) -> Result<ParsedReference, String> {
        // ModelScope references are in format: owner/model_name[@revision]
        let (model_id, revision) = if let Some((id, rev)) = reference.split_once('@') {
            (id.to_string(), Some(rev.to_string()))
        } else {
            (reference.to_string(), None)
        };
        if model_id.is_empty() {
            return Err("model_id cannot be empty".to_string());
        }
        Ok(ParsedReference { model_id, revision })
    }

    async fn download(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        cancel: DownloadCtl,
    ) -> Result<(), String> {
        // Try modelscope-cli first
        if self.cli_path.exists() || which(&self.cli_path.to_string_lossy()).is_some() {
            return self
                .download_via_cli(reference, dest_dir, progress_tx, cancel)
                .await;
        }

        // Fallback: download via HTTP API
        self.download_via_http(reference, dest_dir, progress_tx, &[], cancel)
            .await
    }

    /// ⚠️ **只拉引擎要的那套权重**（见 `filter_weight_files` 的口径）。
    async fn download_filtered(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        preferred_weights: &[&str],
        cancel: DownloadCtl,
    ) -> Result<(), String> {
        if self.cli_path.exists() || which(&self.cli_path.to_string_lossy()).is_some() {
            return self
                .download_via_cli(reference, dest_dir, progress_tx, cancel)
                .await;
        }
        self.download_via_http(reference, dest_dir, progress_tx, preferred_weights, cancel)
            .await
    }
}

impl ModelScopeSource {
    async fn download_via_cli(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        cancel: DownloadCtl,
    ) -> Result<(), String> {
        // ⚠️ CLI 那条腿（桌面端）暂不吃取消旗 —— 杀子进程那一格另刀；
        // 手机（.so）没有 CLI，走的是吃旗的 HTTP 腿。
        let _ = cancel;
        let mut cmd = tokio::process::Command::new(&self.cli_path);
        cmd.arg("download")
            .arg(&reference.model_id)
            .arg("--local_dir")
            .arg(dest_dir)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        if let Some(rev) = &reference.revision {
            cmd.arg("--revision").arg(rev);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn {}: {e}", self.cli_path.display()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or("no stdout captured from modelscope-cli")?;

        let tx = progress_tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if let Some(progress) = parse_progress_line(&line) {
                    let _ = tx.send(progress);
                }
            }
        });

        let status = child
            .wait()
            .await
            .map_err(|e| format!("waiting on modelscope-cli failed: {e}"))?;
        if !status.success() {
            return Err(format!("modelscope-cli exited with status {status}"));
        }
        Ok(())
    }

    async fn download_via_http(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        preferred_weights: &[&str],
        cancel: DownloadCtl,
    ) -> Result<(), String> {
        let base_url = self
            .endpoint
            .as_deref()
            .unwrap_or("https://modelscope.cn/api/v1");

        // Create destination directory
        tokio::fs::create_dir_all(dest_dir)
            .await
            .map_err(|e| format!("failed to create dir: {e}"))?;

        // Get the file list directly from the repo/files endpoint.
        let files_url = format!(
            "{}/models/{}/repo/files?Recursive=True&Revision={}",
            base_url,
            reference.model_id,
            reference.revision.as_deref().unwrap_or("master"),
        );
        let mut builder = reqwest::Client::builder()
            // Default user-agent; ModelScope's CDN rejects requests
            // without one (returns 401 just like HuggingFace).
            .user_agent("curl/7.88.1");
        for var in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
            if let Ok(url) = std::env::var(var)
                && !url.is_empty()
                && let Ok(p) = reqwest::Proxy::all(&url)
            {
                builder = builder.proxy(p);
            }
        }

        // Attach the ModelScope access token if the user has
        // configured one (via the `MODELSCOPE_TOKEN` env var). The
        // token also un-gates `modelscope-cli` so the env var serves
        // both code paths. Private/gated repos require this header;
        // public models don't care. Empty / unset is fine — reqwest
        // simply omits the header.
        let ms_token = std::env::var("MODELSCOPE_TOKEN")
            .ok()
            .filter(|s| !s.is_empty());
        if let Some(token) = ms_token {
            let mut headers = reqwest::header::HeaderMap::new();
            headers.insert(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {token}")
                    .parse()
                    .map_err(|e| format!("invalid MODELSCOPE_TOKEN: {e}"))?,
            );
            builder = builder.default_headers(headers);
        }

        let client = builder
            .build()
            .map_err(|e| format!("failed to build HTTP client: {e}"))?;
        let resp = client
            .get(&files_url)
            .send()
            .await
            .map_err(|e| format!("failed to fetch file list: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("model not found: {}", reference.model_id));
        }

        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("failed to parse file list: {e}"))?;

        // The response wraps files under `Data.Files` (not a top-level `Files`).
        let files = body["Data"]["Files"]
            .as_array()
            .ok_or_else(|| format!("no files found in response: {}", body))?;

        // ⚠️ **先收集、再按「引擎要的那套权重」过滤**（见
        // `filter_weight_files` 的口径）⇒ ⇒ 同一个仓里的**替代格式**
        // 不被拖下来；**总量按过滤后的算** ⇒ ⇒ 否则进度条在说假话。
        let mut all_files: Vec<(String, u64)> = Vec::with_capacity(files.len());
        for file in files {
            // Skip directory entries (Type == "tree") — the listing
            // returns both files and folders; folders have Size 0
            // and would otherwise cause us to attempt to write a
            // file at a path that's already a directory.
            if file["Type"].as_str() == Some("tree") {
                continue;
            }
            let filename = file["Path"].as_str().ok_or("file path not found")?;
            let size = file["Size"].as_u64().unwrap_or(0);
            all_files.push((filename.to_string(), size));
        }
        let kept_paths: std::collections::HashSet<String> =
            crate::models::source::filter_weight_files(
                &all_files.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>(),
                preferred_weights,
            )
            .into_iter()
            .collect();
        let kept_files: Vec<(String, u64)> = all_files
            .into_iter()
            .filter(|(p, _)| kept_paths.contains(p))
            .collect();
        let total_bytes: u64 = kept_files.iter().map(|(_, s)| *s).sum();

        let mut bytes_downloaded: u64 = 0;

        for (filename, size) in kept_files {
            // ⚠️ **文件间隙也看旗** —— 仓里还有没开拉的文件就别开了。
            if cancel.is_cancelled() {
                return Err(format!("download cancelled: {}", reference.model_id));
            }
            let filename = filename.as_str();

            let download_url = format!(
                "{}/models/{}/repo?Revision={}&FilePath={}",
                base_url,
                reference.model_id,
                reference.revision.as_deref().unwrap_or("master"),
                filename
            );

            let dest_path = dest_dir.join(filename);
            if let Some(parent) = dest_path.parent() {
                // Skip empty parents (files at the root of dest_dir).
                if !parent.as_os_str().is_empty() {
                    tokio::fs::create_dir_all(parent)
                        .await
                        .map_err(|e| format!("failed to create parent dir: {e}"))?;
                }
            }

            let _ = progress_tx.send(DownloadProgress {
                bytes_downloaded,
                total_bytes: Some(total_bytes),
                current_file: filename.to_string(),
            });

            // Byte-exact skip: partials survive a failed pull (the
            // puller no longer deletes the destination), so files
            // that are already complete are skipped instead of
            // re-downloaded on a retry.
            if size > 0
                && let Ok(meta) = tokio::fs::metadata(&dest_path).await
                && meta.len() == size
            {
                bytes_downloaded += size;
                continue;
            }

            // Resumable per-file download — shared with the
            // HuggingFace source (streams to disk in chunks, resumes
            // from the partial file with a Range request, handles
            // ModelScope's 200+Content-Range resume shape). Before
            // this, the whole file was buffered in memory
            // (`resp.bytes()` + one `fs::write`): multi-GB models
            // could never survive an unstable link, and every retry
            // restarted from byte 0.
            let written = crate::models::resumable::fetch_file_resumable(
                &client,
                &download_url,
                &dest_path,
                filename,
                bytes_downloaded,
                &progress_tx,
                "neuron/ms",
                &cancel,
            )
            .await?;
            bytes_downloaded += written;
        }

        let _ = progress_tx.send(DownloadProgress {
            bytes_downloaded: total_bytes,
            total_bytes: Some(total_bytes),
            current_file: "done".to_string(),
        });

        Ok(())
    }
}

/// Parse progress output from modelscope-cli
fn parse_progress_line(line: &str) -> Option<DownloadProgress> {
    // ModelScope CLI outputs progress in various formats
    // Try to parse common patterns
    if line.contains("%") && line.contains("/") {
        // Try to extract bytes info
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() >= 3 {
            let progress_part = parts[1].trim();
            if let Some((done, total)) = parse_bytes(progress_part) {
                return Some(DownloadProgress {
                    bytes_downloaded: done,
                    total_bytes: Some(total),
                    current_file: parts[0].trim().to_string(),
                });
            }
        }
    }
    None
}

fn parse_bytes(s: &str) -> Option<(u64, u64)> {
    // Parse "1.2M/3.4G" style strings
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() != 2 {
        return None;
    }
    let done = parse_size(parts[0].trim())?;
    let total = parse_size(parts[1].trim())?;
    Some((done, total))
}

fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num_str, multiplier) = if s.ends_with("G") || s.ends_with("g") {
        (&s[..s.len() - 1], 1024 * 1024 * 1024)
    } else if s.ends_with("M") || s.ends_with("m") {
        (&s[..s.len() - 1], 1024 * 1024)
    } else if s.ends_with("K") || s.ends_with("k") {
        (&s[..s.len() - 1], 1024)
    } else {
        (s, 1)
    };
    let num: f64 = num_str.parse().ok()?;
    Some((num * multiplier as f64) as u64)
}

fn which(cmd: &str) -> Option<PathBuf> {
    if let Ok(path) = std::env::var("PATH") {
        for dir in path.split(':') {
            let full = PathBuf::from(dir).join(cmd);
            if full.exists() {
                return Some(full);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_reference_simple() {
        let source = ModelScopeSource::new(PathBuf::from("modelscope-cli"));
        let result = source
            .parse_reference("Qwen/Qwen2.5-0.5B-Instruct")
            .unwrap();
        assert_eq!(result.model_id, "Qwen/Qwen2.5-0.5B-Instruct");
        assert!(result.revision.is_none());
    }

    #[test]
    fn test_parse_reference_with_revision() {
        let source = ModelScopeSource::new(PathBuf::from("modelscope-cli"));
        let result = source
            .parse_reference("Qwen/Qwen2.5-0.5B-Instruct@v1.0")
            .unwrap();
        assert_eq!(result.model_id, "Qwen/Qwen2.5-0.5B-Instruct");
        assert_eq!(result.revision.unwrap(), "v1.0");
    }

    #[test]
    fn test_parse_size() {
        assert_eq!(
            parse_size("1.5G"),
            Some((1.5 * 1024.0 * 1024.0 * 1024.0) as u64)
        );
        assert_eq!(parse_size("500M"), Some(500 * 1024 * 1024));
        assert_eq!(parse_size("100K"), Some(100 * 1024));
        assert_eq!(parse_size("1024"), Some(1024));
    }
}
