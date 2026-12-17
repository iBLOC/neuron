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
    /// ⚠️ **CLI 支不支持「按文件选」** —— 探测**一次**（`--help` 本地跑）。
    ///
    /// ⚠️ **为什么探测**：老版 `modelscope-cli` 不认识那个位置参数 ⇒ ⇒
    /// 猜错 ⇒ ⇒ 命令直接报错 ⇒ ⇒ 整个下载失败。
    async fn cli_supports_file_args(cli: &Path) -> bool {
        let out = tokio::process::Command::new(cli)
            .arg("download")
            .arg("--help")
            .output()
            .await;
        let Ok(out) = out else {
            return false;
        };
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        text.contains("files") || text.contains("FILES")
    }
    /// ⚠️ **文件清单（带字节数）** —— CLI 腿与 HTTP 腿**共用这一份**。
    ///
    /// ⚠️ **为什么共用**（2026-12-06）：CLI 腿此前自己拉整个仓 ⇒ ⇒
    /// ① 同仓的替代权重格式（`pytorch_model.bin`／`tf_model.h5`／
    /// `flax_model.msgpack`）全被拖下来 ⇒ ⇒ **4.5 倍带宽**；② 它的进度
    /// 分母与 HTTP 腿**不是同一把尺** ⇒ ⇒ 两端百分比对不上。
    async fn fetch_plan(
        &self,
        reference: &ParsedReference,
        preferred_weights: &[&str],
    ) -> Result<(crate::models::plan::DownloadPlan, reqwest::Client), String> {
        let base_url = self
            .endpoint
            .as_deref()
            .unwrap_or("https://modelscope.cn/api/v1");
        let files_url = format!(
            "{}/models/{}/repo/files?Recursive=True&Revision={}",
            base_url,
            reference.model_id,
            reference.revision.as_deref().unwrap_or("master"),
        );
        let mut builder = reqwest::Client::builder()
            .user_agent("curl/7.88.1");
        for var in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
            if let Ok(url) = std::env::var(var)
                && !url.is_empty()
                && let Ok(p) = reqwest::Proxy::all(&url)
            {
                builder = builder.proxy(p);
            }
        }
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
        let files = body["Data"]["Files"]
            .as_array()
            .ok_or_else(|| format!("no files found in response: {}", body))?;

        // ⚠️ **先收集、再按「引擎要的那套权重」过滤**（见
        // `filter_weight_files` 的口径）⇒ ⇒ 同一个仓里的**替代格式**
        // 不被拖下来；**总量按过滤后的算** ⇒ ⇒ 否则进度条在说假话。
        let mut all_files: Vec<(String, u64, Option<String>)> = Vec::with_capacity(files.len());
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
            // ⚠️ **sha256 逐字来自 ModelScope 的 `Sha256` 字段**（实测：那个
            // API 对每个 blob 都给这一列）⇒ ⇒ 这一腿**每一份**文件都能校验
            // ⇒ ⇒ 与 HF 腿同算法同语义。
            let sha256 = file["Sha256"]
                .as_str()
                .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
                .map(|s| s.to_ascii_lowercase());
            all_files.push((filename.to_string(), size, sha256));
        }
        // ⚠️ **过滤 ＋ 总量按过滤后算**（见 `plan::filter_preferred`）。
        Ok((
            crate::models::plan::DownloadPlan::new(
                all_files
                    .into_iter()
                    .map(|(path, size, sha256)| crate::models::plan::PlannedFile {
                        path,
                        size,
                        sha256,
                    })
                    .collect(),
            )
            // ⚠️⚠️ **「清单优先」**（2026-12-13 Ming-3.0 那一刀）—— 与 HF 腿
            // **同一把尺** ⇒ ⇒ 这一族有「必需文件」清单 ⇒ ⇒ 清单说了算
            // ⇒ ⇒ 仓里没列的那些（那个 390 KB 的 PDF ＋ figures ＋ README）
            // **一个都不下**。
            .apply_engine_filters(&reference.model_id, preferred_weights),
            client,
        ))
    }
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
    /// ⚠️ **探针**（2026-12-17「源选择 ＋ 回退」）—— 这个源上有没有这个仓。
    async fn plan_preview(
        &self,
        reference: &ParsedReference,
        preferred_weights: &[&str],
    ) -> Result<crate::models::plan::DownloadPlan, String> {
        let (plan, _client) = self.fetch_plan(reference, preferred_weights).await?;
        Ok(plan)
    }

    async fn probe(&self, reference: &ParsedReference) -> Result<(), String> {
        let (plan, _client) = self.fetch_plan(reference, &[]).await?;
        if plan.is_empty() {
            return Err("repo listing is empty".to_string());
        }
        Ok(())
    }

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
        // ⚠️⚠️ **默认走我们自己的 HTTP 腿**（2026-12-06 起，与 HuggingFace 腿同形）
        // —— 取消真能停／进度＝盘上事实／不依赖用户装了什么。
        // ⚠️ **CLI 只兜底**（HTTP 失败才试）；两条都失败 ⇒ 两句话都带出去。
        match self
            .download_via_http(reference, dest_dir, progress_tx.clone(), &[], cancel.clone())
            .await
        {
            Ok(()) => Ok(()),
            Err(http_err) => {
                let cli_ready = self.cli_path.exists()
                    || which(&self.cli_path.to_string_lossy()).is_some();
                if !cli_ready {
                    return Err(http_err);
                }
                match self
                    .download_via_cli(reference, dest_dir, progress_tx, cancel, &[])
                    .await
                {
                    Ok(()) => Ok(()),
                    Err(cli_err) => Err(format!(
                        "自己下载失败（{http_err}）；再用 CLI 也失败（{cli_err}）"
                    )),
                }
            }
        }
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
        // ⚠️ 默认 HTTP（同上那三条理由）；CLI 只兜底。
        match self
            .download_via_http(
                reference,
                dest_dir,
                progress_tx.clone(),
                preferred_weights,
                cancel.clone(),
            )
            .await
        {
            Ok(()) => Ok(()),
            Err(http_err) => {
                let cli_ready = self.cli_path.exists()
                    || which(&self.cli_path.to_string_lossy()).is_some();
                if !cli_ready {
                    return Err(http_err);
                }
                match self
                    .download_via_cli(reference, dest_dir, progress_tx, cancel, &[])
                    .await
                {
                    Ok(()) => Ok(()),
                    Err(cli_err) => Err(format!(
                        "自己下载失败（{http_err}）；再用 CLI 也失败（{cli_err}）"
                    )),
                }
            }
        }
    }
}

impl ModelScopeSource {
    /// ⚠️⚠️ **CLI 那条腿也走「计划层」**（2026-12-06）——
    ///
    /// ⚠️ **为什么**（这一刀实测出来的）：CLI 自报的进度行是**文件数**
    /// 不是字节数 ⇒ ⇒ 拿它当分母 ⇒ ⇒ **桌面端的百分比是假数据**；
    /// 且 CLI 腿**不过滤权重** ⇒ ⇒ 同仓的替代格式全被拖下来 ⇒ ⇒
    /// **4.5 倍带宽**。
    ///
    /// ⇒ ⇒ **分母**＝计划总量（过滤后），**分子**＝盘上已有字节 ⇒ ⇒
    /// 与 HTTP 腿**同一把尺**。
    ///
    /// ⚠️ **CLI 支不支持「按文件选」靠探测**（`--help` 本地跑）⇒ ⇒
    /// 老版本不认识那个参数 ⇒ ⇒ 猜错 ⇒ ⇒ 整个下载失败 ⇒ ⇒ 探测。
    async fn download_via_cli(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        cancel: DownloadCtl,
        preferred_weights: &[&str],
    ) -> Result<(), String> {
        // ⚠️ CLI 那条腿（桌面端）暂不吃取消旗 —— 子进程杀那一格另刀；
        // 手机（.so）没有 CLI，走的是吃旗的 HTTP 腿。
        let _ = cancel;
        let cli_path = if self.cli_path.exists() {
            self.cli_path.clone()
        } else {
            which(&self.cli_path.to_string_lossy())
                .ok_or("modelscope-cli not found on PATH")?
        };

        // ⚠️ **先列清单**（同一份清单 API ⇒ 字节数与 HTTP 腿同源）。
        let plan = match self
            .fetch_plan(reference, preferred_weights)
            .await
        {
            Ok((p, _)) if !p.is_empty() => Some(p),
            _ => None,
        };

        let mut cmd = tokio::process::Command::new(&cli_path);
        cmd.arg("download")
            .arg(&reference.model_id)
            .arg("--local_dir")
            .arg(dest_dir)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        if let Some(rev) = &reference.revision {
            cmd.arg("--revision").arg(rev);
        }
        // ⚠️ **文件清单逐个传**（位置参数）⇒ ⇒ CLI 只拉计划里的那些。
        if let Some(plan) = &plan {
            if Self::cli_supports_file_args(&cli_path).await {
                for path in plan.paths() {
                    cmd.arg(path);
                }
            }
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn {}: {e}", cli_path.display()))?;
        // ⚠️ **stderr／stdout 必须有人读** —— 管道写满 ⇒ ⇒ 子进程卡住。
        let stderr = child
            .stderr
            .take()
            .ok_or("no stderr captured from modelscope-cli")?;
        let err_task = tokio::spawn(async move {
            let mut buf = String::new();
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                buf.push_str(&line);
                buf.push('\n');
            }
            buf
        });
        let stdout = child
            .stdout
            .take()
            .ok_or("no stdout captured from modelscope-cli")?;
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(_line)) = reader.next_line().await {}
        });

        // ⚠️ **进度口径＝盘上事实**（CLI 自报的是文件数，不是字节数）。
        let total = plan.as_ref().map(|p| p.total_bytes());
        let baseline = crate::models::plan::disk::incomplete_bytes_now(dest_dir).await;
        let tx = progress_tx.clone();
        let watch_dir = dest_dir.to_path_buf();
        let watch_plan = plan.clone();
        let watcher = tokio::spawn(async move {
            loop {
                if let Some(p) = &watch_plan {
                    let (done, partial) =
                        crate::models::plan::disk::cli_on_disk_bytes(p, &watch_dir, baseline)
                            .await;
                    let _ = tx.send(DownloadProgress {
                        phase: super::source::DownloadPhase::Downloading,
                        file_sha256: None,
                        bytes_downloaded: done + partial,
                        total_bytes: total,
                        current_file: String::new(),
                    });
                }
                tokio::time::sleep(std::time::Duration::from_millis(700)).await;
            }
        });

        let status = child
            .wait()
            .await
            .map_err(|e| format!("waiting on modelscope-cli failed: {e}"))?;
        watcher.abort();
        let stderr_text = err_task.await.unwrap_or_default();
        if !status.success() {
            return Err(format!("modelscope-cli exited with status {status}{stderr_text}"));
        }
        if let Some(p) = &plan {
            let (done, _) = crate::models::plan::disk::cli_on_disk_bytes(p, dest_dir, baseline).await;
            // ⚠️ **CLI 那条腿也要验摘要**（2026-12-17 补）—— CLI 自己**不**
            // ⇒ ⇒ ⇒ 校验 ⇒ ⇒ ⇒ 不验就等于「坏字节照样落盘」⇒ ⇒ ⇒ 与 HTTP
            // ⇒ ⇒ ⇒ 腿**同一把尺子** ⇒ ⇒ ⇒ 对不上 ⇒ ⇒ ⇒ 删掉 ＋ 响亮失败。
            for file in &p.files {
                if let Some(expected) = &file.sha256 {
                    let Some(on_disk) =
                        crate::models::plan::disk::locate_plan_file(dest_dir, &file.path).await
                    else {
                        continue;
                    };
                    let actual = crate::runtime_artifacts::hash::sha256_file(&on_disk)
                        .map_err(|e| format!("failed to hash {}: {e}", file.path))?;
                    if !actual.eq_ignore_ascii_case(expected) {
                        let _ = tokio::fs::remove_file(&on_disk).await;
                        return Err(format!(
                            "checksum mismatch for {}: expected sha256 {expected}, got {actual}",
                            file.path
                        ));
                    }
                }
                // 验过（或压根没摘要）⇒ ⇒ ⇒ 把这一份报出去 ⇒ ⇒ ⇒ 客户端的
                // 「落盘清单」里这一行才敢写 verified: true（没摘要 ⇒ None）。
                let _ = progress_tx.send(DownloadProgress {
                    phase: super::source::DownloadPhase::Downloading,
                    file_sha256: file.sha256.clone(),
                    bytes_downloaded: done,
                    total_bytes: total,
                    current_file: file.path.clone(),
                });
            }
            let _ = progress_tx.send(DownloadProgress {
                phase: super::source::DownloadPhase::Downloading,
                file_sha256: None,
                bytes_downloaded: done,
                total_bytes: total,
                current_file: "done".to_string(),
            });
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

        tokio::fs::create_dir_all(dest_dir)
            .await
            .map_err(|e| format!("failed to create dir: {e}"))?;

        // ⚠️ **清单 ＝ 共用那一份**（见 `fetch_plan`）⇒ ⇒ 字节数与 CLI 腿
        // 同源（同一把尺）⇒ ⇒ 两条腿的分母不会漂。
        let (plan, client) = self.fetch_plan(reference, preferred_weights).await?;
        // ⚠️ **执行计划**（唯一实现，见 `models::plan`）—— 整文件跳过
        // ＋ 半截 Range 续传 ＋ 百分比口径（分子＝盘上已有字节，分母＝
        // 计划总量）全在这一处 ⇒ ⇒ 这条腿与 HuggingFace 那条腿**同形**。
        let revision = reference.revision.as_deref().unwrap_or("master");
        let repo_url = format!(
            "{}/models/{}/repo?Revision={}&FilePath=",
            base_url, reference.model_id, revision
        );
        super::plan::execute_plan(
            &client,
            &plan,
            dest_dir,
            |filename| format!("{repo_url}{filename}"),
            &progress_tx,
            "neuron/ms",
            &cancel,
        )
        .await?;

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
                    phase: super::source::DownloadPhase::Downloading,
                    file_sha256: None,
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
