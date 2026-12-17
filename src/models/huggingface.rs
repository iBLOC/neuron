use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc::UnboundedSender;

use super::source::{DownloadCtl, DownloadProgress, ParsedReference, Source};

pub struct HuggingFaceSource {
    cli_path: PathBuf,
    endpoint: Option<String>,
    /// Override the registry id (e.g. "hf-mirror" for the China
    /// CDN). Defaults to `"huggingface"`.
    source_id: String,
    /// Override the human-readable display name. Defaults to
    /// `"HuggingFace Hub"`.
    source_name: String,
}

impl HuggingFaceSource {
    pub fn new(cli_path: PathBuf) -> Self {
        Self {
            cli_path,
            endpoint: None,
            source_id: "huggingface".to_string(),
            source_name: "HuggingFace Hub".to_string(),
        }
    }

    /// Construct a HuggingFaceSource with a custom endpoint
    /// (e.g. `https://hf-mirror.com` for users behind the GFW, or
    /// a private hub URL). The endpoint is passed to
    /// `huggingface-cli` via the `HF_ENDPOINT` env var on every
    /// download. When `huggingface-cli` is not on disk the
    /// download falls back to direct HTTP calls against this
    /// endpoint (or `https://huggingface.co` by default).
    pub fn with_endpoint(cli_path: PathBuf, endpoint: Option<String>) -> Self {
        Self {
            cli_path,
            endpoint,
            source_id: "huggingface".to_string(),
            source_name: "HuggingFace Hub".to_string(),
        }
    }

    /// Construct a HuggingFaceSource with a custom id + display
    /// name on top of `with_endpoint`. Used to register multiple
    /// distinct sources that all speak the HF protocol (e.g.
    /// `huggingface` vs `hf-mirror`).
    pub fn with_identity(
        cli_path: PathBuf,
        endpoint: Option<String>,
        source_id: impl Into<String>,
        source_name: impl Into<String>,
    ) -> Self {
        Self {
            cli_path,
            endpoint,
            source_id: source_id.into(),
            source_name: source_name.into(),
        }
    }

    /// True when a usable CLI binary exists on disk.
    fn cli_is_available(&self) -> bool {
        self.resolve_cli().is_some()
    }

    /// The CLI binary to spawn: prefer the new `hf` CLI, then the
    /// configured path as-is.
    ///
    /// ⚠️ `hf` comes first on purpose: since huggingface_hub 1.x the
    /// legacy `huggingface-cli` is a **deprecated shim that no longer
    /// works** — it prints a usage banner and exits instead of
    /// downloading (verified on a real install, 2026-11-14). Machines
    /// with only the old hub have no `hf` on PATH and fall through to
    /// the configured path, which still works there.
    fn resolve_cli(&self) -> Option<PathBuf> {
        let hf = std::ffi::OsStr::new("hf");
        // A configured path that names the new CLI directly wins.
        if self.cli_path.is_file() && self.cli_path.file_name().map(|n| n == hf).unwrap_or(false) {
            return Some(self.cli_path.clone());
        }
        if let Some(found) = find_cli_on_path(hf) {
            return Some(found);
        }
        // An absolute / relative-to-cwd configured path.
        if self.cli_path.is_file() {
            return Some(self.cli_path.clone());
        }
        // A bare command name — search PATH manually. This mirrors
        // the `which` semantics the model-scope source already uses.
        if let Some(file_name) = self.cli_path.file_name()
            && file_name == self.cli_path.as_os_str()
        {
            return find_cli_on_path(file_name);
        }
        None
    }
}

/// Search `PATH` for a bare command name, honouring the platform
/// separator via `std::env::split_paths` and the Windows PATHEXT
/// convention — `huggingface-cli` installs as `huggingface-cli.exe`,
/// so the bare name only resolves if we also try the `.exe` suffix.
///
/// ⚠️ The previous implementation did `path.split(':')` — the Unix
/// separator — so on Windows the search never found anything and
/// every Windows machine silently fell back to the raw HTTP
/// downloader even with `huggingface-cli` installed (resumable,
/// token-aware) sitting right there on PATH.
fn find_cli_on_path(file_name: &std::ffi::OsStr) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(file_name);
        if candidate.is_file() {
            return Some(candidate);
        }
        // Bare name without extension → also try the `.exe` form.
        // Harmless on Unix (that file just won't exist) and keeps the
        // helper testable on both platforms.
        let has_no_extension = file_name
            .to_str()
            .map(|n| Path::new(n).extension().is_none())
            .unwrap_or(false);
        if has_no_extension {
            let exe = dir.join(format!("{}.exe", file_name.to_string_lossy()));
            if exe.is_file() {
                return Some(exe);
            }
        }
    }
    None
}

#[async_trait]
impl Source for HuggingFaceSource {
    /// ⚠️ **探针**（2026-12-17「源选择 ＋ 回退」）—— 这个源上有没有这个仓。
    async fn plan_preview(
        &self,
        reference: &ParsedReference,
        preferred_weights: &[&str],
    ) -> Result<crate::models::plan::DownloadPlan, String> {
        self.fetch_plan(reference, preferred_weights).await
    }

    async fn probe(&self, reference: &ParsedReference) -> Result<(), String> {
        let plan = self.fetch_plan(reference, &[]).await?;
        if plan.is_empty() {
            return Err("repo listing is empty".to_string());
        }
        Ok(())
    }

    fn id(&self) -> &str {
        &self.source_id
    }
    fn name(&self) -> &str {
        &self.source_name
    }
    fn base_url(&self) -> Option<&str> {
        self.endpoint.as_deref()
    }

    fn parse_reference(&self, reference: &str) -> Result<ParsedReference, String> {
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
        // ⚠️⚠️ **默认走我们自己的 HTTP 腿**（2026-12-06 起）——
        // ❶ **取消真能停**（CLI 是子进程，杀它那一格至今没有）；
        // ❷ **进度＝盘上事实**（CLI 自报的是文件数）；
        // ❸ **不依赖用户装了什么**（同一条腿手机／桌面同形）。
        //
        // ⚠️ **CLI 只当兜底**（HTTP 失败才试）—— 它仍有两样我们没有的：
        // 文件级校验（ETag／sha）与多线程并发；门控／Xet 仓库也是它更稳。
        // ⇒ ⇒ 两条腿都失败时**把两句话都带出去**（只报后一句＝掩盖真原因）。
        match self
            .download_via_http(reference, dest_dir, progress_tx.clone(), &[], cancel.clone())
            .await
        {
            Ok(()) => Ok(()),
            Err(http_err) => {
                if !self.cli_is_available() {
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
    ///
    /// ⚠️ **CLI 那条腿不过滤**（`hf download` 的 `--include` 不在这一刀
    /// 的范围内）⇒ ⇒ **手机上没有 CLI** ⇒ ⇒ 手机那条腿**是**过滤的
    /// ⇒ ⇒ 而真机读数正是手机上的那一条。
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
                if !self.cli_is_available() {
                    return Err(http_err);
                }
                match self
                    .download_via_cli(
                        reference,
                        dest_dir,
                        progress_tx,
                        cancel,
                        preferred_weights,
                    )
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

impl HuggingFaceSource {
    /// **HTTP 客户端**（代理环境变量 ＋ `HF_TOKEN`）—— 清单与直下**共用**。
    fn http_client(&self) -> Result<reqwest::Client, String> {
        let mut builder = reqwest::Client::builder().user_agent("curl/7.88.1");
        for var in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
            if let Ok(url) = std::env::var(var)
                && !url.is_empty()
                && let Ok(p) = reqwest::Proxy::all(&url)
            {
                builder = builder.proxy(p);
            }
        }
        let hf_token = std::env::var("HF_TOKEN").ok().filter(|s| !s.is_empty());
        if let Some(token) = hf_token {
            let mut headers = reqwest::header::HeaderMap::new();
            headers.insert(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {token}")
                    .parse()
                    .map_err(|e| format!("invalid HF_TOKEN: {e}"))?,
            );
            builder = builder.default_headers(headers);
        }
        builder
            .build()
            .map_err(|e| format!("failed to build HTTP client: {e}"))
    }
    /// ⚠️ **CLI 支不支持「按文件选」** —— 探测**一次**。
    ///
    /// ⚠️ **为什么探测而不是假设**：`hf`（新版）与 `huggingface-cli`（老
    /// 弃用壳）的参数形状**不一样**；猜错 ⇒ ⇒ 命令直接报错 ⇒ ⇒ 整个
    /// 下载失败 ⇒ ⇒ 探测它的 `--help`（本地跑，不联网）。
    ///
    /// ⚠️ **不支持 ⇒ ⇒ 退回「整仓」**（老行为）⇒ ⇒ 那一档**分母仍取
    /// 计划总量**（分子只数计划里的文件）⇒ ⇒ 百分比照样是真话 ⇒ ⇒
    /// 只是**多下了些用不上的格式**（带宽浪费，如实记在台账里）。
    async fn cli_supports_file_args(cli: &Path) -> bool {
        let out = tokio::process::Command::new(cli)
            .arg("download")
            .arg("--help")
            .output()
            .await;
        let Ok(out) = out else {
            return false;
        };
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        text.contains("FILENAMES") || text.contains("files to download")
    }
    /// ⚠️ **文件清单（带字节数）** —— CLI 腿与 HTTP 腿**共用这一份**。
    ///
    /// ⚠️ **为什么共用**（2026-12-06）：CLI 腿此前自己拉整个仓、
    /// 进度用 CLI 自报的**文件数** ⇒ ⇒ ① 百分比是假数据 ② 多下 4.5 倍
    /// 带宽 ⇒ ⇒ 两处都改成「同一份清单 ＋ 同一把尺」。
    ///
    /// ⚠️ **LFS 尺寸在 `lfs.size`**（不是 `size`）—— `size` 对 LFS 文件
    /// 是**指针文件的大小**（约 134 B）⇒ ⇒ 只读 `size` ⇒ ⇒ 一个 4 GB 的
    /// 权重被记成 134 字节 ⇒ ⇒ 百分比瞬间「100%」。
    async fn fetch_plan(
        &self,
        reference: &ParsedReference,
        preferred_weights: &[&str],
    ) -> Result<crate::models::plan::DownloadPlan, String> {
        let prefixes = ["huggingface:", "hf-mirror:"];
        let model_id = prefixes
            .iter()
            .find_map(|p| reference.model_id.strip_prefix(p))
            .unwrap_or(&reference.model_id);
        let base_url = self.endpoint.as_deref().unwrap_or("https://huggingface.co");
        let api_base = format!("{base_url}/api");
        let revision = reference.revision.as_deref().unwrap_or("main");

        let client = self.http_client()?;

        // ⚠️ **递归树** —— 此前 `recursive=false` ⇒ ⇒ **子目录里的文件
        // 根本不在清单里** ⇒ ⇒ 嵌套权重压根没被下载。
        let tree_url = format!(
            "{}/models/{}/tree/{}?recursive=true",
            api_base, model_id, revision,
        );
        let resp = {
            const TREE_ATTEMPTS: u32 = 3;
            let mut last_err: Option<String> = None;
            let mut resp = None;
            for attempt in 1..=TREE_ATTEMPTS {
                if attempt > 1 {
                    tokio::time::sleep(std::time::Duration::from_secs(attempt as u64)).await;
                }
                match client
                    .get(&tree_url)
                    .header("Accept", "application/json")
                    .send()
                    .await
                {
                    Ok(r) => {
                        resp = Some(r);
                        break;
                    }
                    Err(e) => last_err = Some(format!("failed to fetch tree: {e}")),
                }
            }
            resp.ok_or_else(|| last_err.unwrap_or_else(|| "failed to fetch tree".to_string()))?
        };

        if !resp.status().is_success() {
            return Err(format!("model not found: {model_id} (HTTP {})", resp.status()));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("failed to parse tree: {e}"))?;
        let entries = body
            .as_array()
            .ok_or_else(|| format!("unexpected tree response: {body}"))?;

        let mut planned: Vec<crate::models::plan::PlannedFile> =
            Vec::with_capacity(entries.len());
        for entry in entries {
            let kind = entry["type"].as_str().unwrap_or("file");
            if kind != "file" {
                continue;
            }
            let path = entry["path"]
                .as_str()
                .ok_or_else(|| format!("entry missing path: {entry}"))?;
            let size = entry["lfs"]["size"]
                .as_u64()
                .or_else(|| entry["size"].as_u64())
                .unwrap_or(0);
            // ⚠️ **sha256 从 `lfs.oid` 取**（2026-12-17 那一刀）——
            // HF 的 tree API 对 LFS 文件给 `lfs.oid`，那个值**就是**
            // sha256（不是 git blob 的 sha1）⇒ ⇒ 大权重（真正要紧的那些）
            // 都能校验 ⇒ ⇒ 非 LFS 的小文件（`.json`/`.txt`）没有这一列
            // ⇒ ⇒ `None` ⇒ ⇒ **不校验**（但也不假装校验过）。
            let sha256 = entry["lfs"]["oid"]
                .as_str()
                .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
                .map(|s| s.to_ascii_lowercase());
            planned.push(crate::models::plan::PlannedFile {
                path: path.to_string(),
                size,
                sha256,
            });
        }
        Ok(crate::models::plan::DownloadPlan::new(planned)
            // ⚠️⚠️ **「清单优先」**（2026-12-13 Ming-3.0 那一刀）—— 这一族
            // 有「必需文件」清单 ⇒ ⇒ **清单说了算** ⇒ ⇒ 不再过扩展名粗口径
            // ⇒ ⇒ 仓里没列的那些（那个 390 KB 的 PDF ＋ figures ＋ README）
            // **一个都不下**。
            // ⚠️ **别的族一行行为不变**（见 `plan.rs::apply_engine_filters`）。
            .apply_engine_filters(model_id, preferred_weights))
    }
    /// ⚠️⚠️ **CLI 那条腿也走「计划层」**（2026-12-06）——
    ///
    /// ⚠️ **为什么**（这一刀实测出来的）：新版 `hf` CLI 的进度行是
    /// `Fetching 10 files: 100%|...| 10/10` ⇒ ⇒ 那个 `10` 是**文件数**
    /// 不是字节数 ⇒ ⇒ 旧解析把它当字节数当分母 ⇒ ⇒ **桌面端的百分比是
    /// 假数据**（分母＝文件个数 ⇒ 百分比要么 0% 要么 100%）。
    ///
    /// ⇒ ⇒ **分母**改为「计划总量」（清单 API 给的字节数 ＋ 过滤后），
    /// **分子**改为「盘上已有字节」⇒ ⇒ 与 HTTP 腿**同一把尺**。
    ///
    /// ⚠️ **文件清单逐个交给 CLI**（位置参数）⇒ ⇒ CLI 也**只拉引擎要的
    /// 那套**（此前 CLI 腿拉整个仓 ⇒ 同仓的 `pytorch_model.bin`／
    /// `tf_model.h5`／`flax_model.msgpack` 全被拖下来 ⇒ **4.5 倍带宽**）。
    ///
    /// ⚠️ **清单拿不到 ⇒ ⇒ 回退到「拉整个仓」**（老行为）⇒ ⇒ 那一档
    /// **没有百分比**（分母不知 ⇒ 不编）⇒ ⇒ 绝不显示假百分比。
    async fn download_via_cli(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        cancel: DownloadCtl,
        preferred_weights: &[&str],
    ) -> Result<(), String> {
        // ⚠️ CLI 那条腿（桌面端）暂不吃取消旗 —— `hf download` 是子进程，
        // 杀进程那一格另刀；手机（.so）没有 CLI，走的是吃旗的 HTTP 腿。
        let _ = cancel;
        let cli = self
            .resolve_cli()
            .ok_or("no usable HuggingFace CLI found (looked for `hf`, then the configured path)")?;

        // ⚠️ **先列清单**（同一份清单 API ⇒ 字节数与 HTTP 腿同源）。
        let plan = match self
            .fetch_plan(reference, preferred_weights)
            .await
        {
            Ok(p) if !p.is_empty() => Some(p),
            _ => None,
        };

        let mut cmd = tokio::process::Command::new(&cli);
        cmd.arg("download")
            .arg(&reference.model_id)
            .arg("--local-dir")
            .arg(dest_dir)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        if let Some(rev) = &reference.revision {
            cmd.arg("--revision").arg(rev);
        }
        if let Some(endpoint) = &self.endpoint {
            cmd.env("HF_ENDPOINT", endpoint);
        }
        // ⚠️ **文件清单逐个传**（位置参数）⇒ ⇒ CLI 只拉计划里的那些。
        // ⚠️ **先探测支不支持** —— 老 `huggingface-cli`（弃用壳）不认识
        // 这个参数 ⇒ ⇒ 猜错 ⇒ ⇒ 命令报错 ⇒ ⇒ 整个下载失败 ⇒ ⇒ 探测。
        let pass_files = Self::cli_supports_file_args(&cli).await;
        if let (true, Some(plan)) = (pass_files, &plan) {
            for path in plan.paths() {
                cmd.arg(path);
            }
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn {}: {e}", cli.display()))?;
        // ⚠️ **stderr 必须有人读** —— 管道写满 ⇒ ⇒ 子进程卡住不动。
        let stderr = child
            .stderr
            .take()
            .ok_or("no stderr captured from huggingface-cli")?;
        let err_task = tokio::spawn(async move {
            let mut buf = String::new();
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                buf.push_str(&line);
                buf.push('\n');
            }
            buf
        });
        // ⚠️ **stdout 也必须有人读** —— 管道写满 ⇒ ⇒ 子进程卡住不动。
        // ⚠️ **但它的内容不当作进度** —— 新版 CLI 那一行是
        // `Fetching N files: ...| 10/10` ⇒ ⇒ 那个 `10` 是**文件数**
        // 不是字节数 ⇒ ⇒ 用它算百分比＝假数据 ⇒ ⇒ 进度只认盘上事实。
        let stdout = child
            .stdout
            .take()
            .ok_or("no stdout captured from huggingface-cli")?;
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(_line)) = reader.next_line().await {}
        });

        // ⚠️ **进度口径＝盘上事实** —— CLI 自报的那行是**文件数**，
        // 不是字节数 ⇒ ⇒ 用它算百分比＝假数据 ⇒ ⇒ 自己数盘。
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
            .map_err(|e| format!("waiting on huggingface-cli failed: {e}"))?;
        watcher.abort();
        let stderr_text = err_task.await.unwrap_or_default();
        if !status.success() {
            return Err(format!("huggingface-cli exited with status {status}{stderr_text}"));
        }
        // ⚠️ **收尾一拍** —— 分子＝盘上完整字节（CLI 已落盘 ⇒ 这一拍是终值）。
        if let Some(p) = &plan {
            let (done, _) = crate::models::plan::disk::cli_on_disk_bytes(p, dest_dir, baseline).await;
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
    /// Fallback path used when `huggingface-cli` is not installed.
    /// Walks the HF model tree via the REST API and downloads each
    /// LFS blob directly with `reqwest`. No auth is sent — gated
    /// repos will fail with 401/403 and surface as a clear error.
    async fn download_via_http(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        preferred_weights: &[&str],
        cancel: DownloadCtl,
    ) -> Result<(), String> {
        // The puller passes the raw reference (`huggingface:owner/name`),
        // but the HF REST API expects just `owner/name`. Strip the
        // source prefix if present so the model_id is correct.
        // Accept any of `huggingface:` / `hf-mirror:` so the
        // download_via_http path stays correct no matter which
        // source the user picked in the dialog.
        let prefixes = ["huggingface:", "hf-mirror:"];
        let stripped = prefixes
            .iter()
            .find_map(|p| reference.model_id.strip_prefix(p));
        let model_id = stripped.unwrap_or(&reference.model_id);
        let base_url = self.endpoint.as_deref().unwrap_or("https://huggingface.co");
        let api_base = format!("{}/api", base_url);
        let revision = reference.revision.as_deref().unwrap_or("main");

        tokio::fs::create_dir_all(dest_dir)
            .await
            .map_err(|e| format!("failed to create dest dir: {e}"))?;

        let client = self.http_client()?;
        // ⚠️ **清单 ＝ 共用那一份**（见 `fetch_plan`）⇒ ⇒ 字节数与 CLI 腿
        // 同源（同一把尺）⇒ ⇒ 两条腿的分母不会漂。
        let plan = self.fetch_plan(reference, preferred_weights).await?;
        // Resolve URL — works for both LFS (redirects to the actual
        // blob) and small non-LFS files (served inline).
        let resolve_url = format!("{}/{}/resolve/{}/", base_url, model_id, revision);
        super::plan::execute_plan(
            &client,
            &plan,
            dest_dir,
            |path| format!("{resolve_url}{path}"),
            &progress_tx,
            "neuron/hf",
            &cancel,
        )
        .await?;

        Ok(())
    }

    // ⚠️ **续传实现不在这一份文件里**（2026-12-05）—— 此前这里有一个
    // `fetch_file_resumable` 的薄包装（转发到 `models::resumable`）⇒ ⇒
    // 现在**整条下载链只有一处实现**（`models::plan::execute_plan` ⇒
    // ⇒ `models::resumable::fetch_file_resumable`）⇒ ⇒ 两条源腿
    // （HuggingFace／ModelScope）**同形** ⇒ ⇒ 「一条腿有百分比、另一条
    // 没有」这件事不再可能。
}

/// Parse a single line of huggingface-cli output into a
/// `DownloadProgress`. Handles the three tqdm-shaped lines the
/// CLI actually emits:
///
/// 1. `Downloading <file>: <pct>%|...| <done>/<total> [t<...]
/// 2. `Fetching N files: <pct>%|...| N/N [t<...`
/// 3. `<file>: <pct>%|...| <done>/<total> [t<...`  (no "Downloading " prefix)
///
/// Returns `None` for non-progress lines (warnings, paths, blank).
fn parse_hf_progress_line(line: &str) -> Option<DownloadProgress> {
    let (current_file, body) = split_file_and_body(line)?;

    // tqdm format: <percent>%|<bar>| <done>/<total> [<time>, <speed>]
    let last_pipe = body.rfind('|')?;
    let fraction = body[last_pipe + 1..].split('[').next()?.trim();
    let (downloaded, total) = parse_size_pair(fraction)?;

    Some(DownloadProgress {
        phase: super::source::DownloadPhase::Downloading,
        file_sha256: None,
        bytes_downloaded: downloaded,
        total_bytes: Some(total),
        current_file,
    })
}

/// Split a progress line into `(current_file, rest_after_colon)`.
/// Handles both `Downloading <file>: ...` and `Fetching N files: ...`
/// and bare `<file>: ...` forms. Returns `None` if the line is not
/// a recognizable progress line.
fn split_file_and_body(line: &str) -> Option<(String, &str)> {
    if let Some(rest) = line.strip_prefix("Downloading ") {
        let (file, body) = rest.split_once(':')?;
        return Some((file.trim().to_string(), body));
    }
    if line.starts_with("Fetching ") {
        // `Fetching N files: <bar>` — surface the N count as a
        // pseudo-filename so the API still reports current_file.
        let (head, body) = line.split_once(':')?;
        return Some((head.trim().to_string(), body));
    }
    // Bare `<file>: <bar>` (no "Downloading " prefix).
    if let Some((file, body)) = line.split_once(':')
        && body.contains('|')
        && body.contains('[')
    {
        return Some((file.trim().to_string(), body));
    }
    None
}

/// Parse a `<downloaded>/<total>` string with optional size suffix
/// into `(downloaded_u64, total_u64)`. Supports B / kB / MB / GB / TB
/// (decimal) and KiB / MiB / GiB / TiB (binary). Returns `None` if
/// either side is missing or unparseable.
fn parse_size_pair(s: &str) -> Option<(u64, u64)> {
    let (done, total) = s.split_once('/')?;
    let downloaded = parse_size(done.trim())?;
    let total = parse_size(total.trim())?;
    Some((downloaded, total))
}

/// Parse a size string like `"1.2k"`, `"512"`, `"4MiB"`. Recognised
/// suffixes: B, kB, MB, GB, TB (10^n) and KiB, MiB, GiB, TiB (2^10n).
fn parse_size(s: &str) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    // Walk from the right to find where the unit suffix starts.
    // Units can be 1 to 3 characters; the numeric prefix can be a
    // float ("1.2") or integer ("512").
    let (num_part, unit_part) = split_number_unit(s);
    let multiplier: u64 = match unit_part {
        "" | "B" => 1,
        "k" | "kB" => 1_000,
        "M" | "MB" => 1_000_000,
        "G" | "GB" => 1_000_000_000,
        "T" | "TB" => 1_000_000_000_000,
        "KiB" => 1 << 10,
        "MiB" => 1 << 20,
        "GiB" => 1 << 30,
        "TiB" => 1 << 40,
        _ => return None,
    };
    let n: f64 = num_part.parse().ok()?;
    if !n.is_finite() || n < 0.0 {
        return None;
    }
    Some((n * multiplier as f64) as u64)
}

/// Split `"1.2kB"` into `("1.2", "kB")` and `"512"` into
/// `("512", "")`. Units are matched longest-first so "MiB" wins
/// over "B" and "MB" wins over "B".
fn split_number_unit(s: &str) -> (&str, &str) {
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 0 {
        let c = bytes[i - 1];
        if c.is_ascii_digit() || c == b'.' {
            break;
        }
        i -= 1;
    }
    (&s[..i], &s[i..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_reference_bare() {
        let s = HuggingFaceSource::new(PathBuf::from("hf"));
        let p = s.parse_reference("Qwen/Qwen2.5-0.5B").unwrap();
        assert_eq!(p.model_id, "Qwen/Qwen2.5-0.5B");
        assert_eq!(p.revision, None);
    }

    #[test]
    fn test_parse_reference_with_revision() {
        let s = HuggingFaceSource::new(PathBuf::from("hf"));
        let p = s.parse_reference("Qwen/Qwen2.5-0.5B@main").unwrap();
        assert_eq!(p.model_id, "Qwen/Qwen2.5-0.5B");
        assert_eq!(p.revision, Some("main".to_string()));
    }

    #[test]
    fn test_parse_reference_with_revision_tag() {
        let s = HuggingFaceSource::new(PathBuf::from("hf"));
        let p = s.parse_reference("Qwen/X@v1.0.0").unwrap();
        assert_eq!(p.revision, Some("v1.0.0".to_string()));
    }

    #[test]
    fn test_parse_reference_empty_returns_error() {
        let s = HuggingFaceSource::new(PathBuf::from("hf"));
        assert!(s.parse_reference("").is_err());
    }

    #[test]
    fn test_id_and_name() {
        let s = HuggingFaceSource::new(PathBuf::from("hf"));
        assert_eq!(s.id(), "huggingface");
        assert_eq!(s.name(), "HuggingFace Hub");
    }

    #[test]
    fn test_with_endpoint_sets_base_url() {
        let s = HuggingFaceSource::with_endpoint(
            PathBuf::from("hf"),
            Some("https://hf-mirror.com".to_string()),
        );
        assert_eq!(s.base_url(), Some("https://hf-mirror.com"));
    }

    #[test]
    fn test_default_constructor_has_no_base_url() {
        let s = HuggingFaceSource::new(PathBuf::from("hf"));
        assert_eq!(s.base_url(), None);
    }

    // -- progress-line parsing --

    #[test]
    fn test_parse_hf_progress_line_decimal_units() {
        // The classic "Downloading X: 100%|██████████| 1.2k/1.2k [..]" line.
        let p = parse_hf_progress_line(
            "Downloading README.md: 100%|██████████| 1.2k/1.2k [00:00<00:00, 2.5kB/s]",
        )
        .unwrap();
        assert_eq!(p.current_file, "README.md");
        assert_eq!(p.bytes_downloaded, 1_200);
        assert_eq!(p.total_bytes, Some(1_200));
    }

    #[test]
    fn test_parse_hf_progress_line_binary_units() {
        let p = parse_hf_progress_line(
            "Downloading model.safetensors:  42%|#########  | 210MiB/500MiB [00:12<00:16, 16.7MiB/s]",
        )
        .unwrap();
        assert_eq!(p.current_file, "model.safetensors");
        assert_eq!(p.bytes_downloaded, 210 * (1u64 << 20));
        assert_eq!(p.total_bytes, Some(500 * (1u64 << 20)));
    }

    #[test]
    fn test_parse_hf_progress_line_floating_point_decimal() {
        // "4.5MB/10MB" — fraction is float, not integer.
        let p = parse_hf_progress_line(
            "Downloading weights.bin:  45%|########   | 4.5MB/10MB [00:01<00:01, 4.5MB/s]",
        )
        .unwrap();
        assert_eq!(p.current_file, "weights.bin");
        assert_eq!(p.bytes_downloaded, 4_500_000);
        assert_eq!(p.total_bytes, Some(10_000_000));
    }

    #[test]
    fn test_parse_hf_progress_line_no_unit() {
        let p = parse_hf_progress_line(
            "Downloading config.json: 100%|██████████| 512/512 [00:00<00:00, ?B/s]",
        )
        .unwrap();
        assert_eq!(p.current_file, "config.json");
        assert_eq!(p.bytes_downloaded, 512);
        assert_eq!(p.total_bytes, Some(512));
    }

    #[test]
    fn test_parse_hf_progress_line_fetching_aggregate() {
        // The aggregate "Fetching N files" line has no
        // "Downloading" prefix; current_file falls back to the
        // whole "Fetching N files" header. total is the file count
        // (which is small, not bytes) — we surface it as-is rather
        // than fabricate a byte count.
        let p = parse_hf_progress_line(
            "Fetching 2 files: 100%|██████████| 2/2 [00:00<00:00, 23831.27it/s]",
        )
        .unwrap();
        assert_eq!(p.current_file, "Fetching 2 files");
        assert_eq!(p.bytes_downloaded, 2);
        assert_eq!(p.total_bytes, Some(2));
    }

    #[test]
    fn test_parse_hf_progress_line_bare_file() {
        // Some CLI variants omit the "Downloading " prefix.
        let p = parse_hf_progress_line("config.json: 100%|██████████| 1k/1k [00:00<00:00, 1kB/s]")
            .unwrap();
        assert_eq!(p.current_file, "config.json");
        assert_eq!(p.bytes_downloaded, 1_000);
        assert_eq!(p.total_bytes, Some(1_000));
    }

    #[test]
    fn test_parse_hf_progress_line_non_progress_returns_none() {
        // Plain log lines, paths, and warnings must not be
        // mistaken for progress.
        assert!(parse_hf_progress_line("").is_none());
        assert!(parse_hf_progress_line("/home/user/.neuron/models/llm/qwen3").is_none());
        assert!(parse_hf_progress_line("Some warning: the file already exists").is_none());
    }

    #[test]
    fn test_parse_size_unit_table() {
        // Pin the unit table so an accidental rename doesn't
        // silently shift a "MB" suffix to mean binary MiB.
        assert_eq!(parse_size("100").unwrap(), 100);
        assert_eq!(parse_size("100B").unwrap(), 100);
        assert_eq!(parse_size("1kB").unwrap(), 1_000);
        assert_eq!(parse_size("1MB").unwrap(), 1_000_000);
        assert_eq!(parse_size("1GB").unwrap(), 1_000_000_000);
        assert_eq!(parse_size("1KiB").unwrap(), 1_024);
        assert_eq!(parse_size("1MiB").unwrap(), 1u64 << 20);
        assert_eq!(parse_size("1GiB").unwrap(), 1u64 << 30);
        // Longest-suffix match: "MiB" wins over trailing "B".
        assert_eq!(parse_size("4MiB").unwrap(), 4 * (1u64 << 20));
    }

    // -- PATH search (find_cli_on_path) --

    #[serial_test::serial]
    #[test]
    fn test_find_cli_on_path_resolves_exe_suffix() {
        // Windows installs `huggingface-cli` as `huggingface-cli.exe`;
        // the bare name must resolve through the `.exe` fallback.
        // (The old implementation split PATH on ':' — the Unix
        // separator — so this lookup never succeeded on Windows.)
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("huggingface-cli.exe");
        std::fs::write(&exe, b"stub").unwrap();

        let old_path = std::env::var_os("PATH");
        // SAFETY: PATH mutation under the serial lock (no other test
        // reads PATH concurrently).
        unsafe {
            std::env::set_var("PATH", tmp.path());
        }
        let found = find_cli_on_path(std::ffi::OsStr::new("huggingface-cli"));
        if let Some(p) = &old_path {
            // SAFETY: same serial-locked restore.
            unsafe {
                std::env::set_var("PATH", p);
            }
        }

        let found = found.expect("exe-suffixed CLI must be found on PATH");
        assert_eq!(found, exe);
    }

    #[serial_test::serial]
    #[test]
    fn test_find_cli_on_path_honors_platform_separator() {
        // Two directories joined with the *platform* separator must
        // both be searched (the old split(':') missed every dir on
        // Windows and, conversely, would mis-split on Unix paths
        // containing ':'-free separators).
        let tmp_a = tempfile::tempdir().unwrap();
        let tmp_b = tempfile::tempdir().unwrap();
        let cli = tmp_b.path().join("my-cli-stub");
        std::fs::write(&cli, b"stub").unwrap();

        let joined = if cfg!(windows) {
            format!("{};{}", tmp_a.path().display(), tmp_b.path().display())
        } else {
            format!("{}:{}", tmp_a.path().display(), tmp_b.path().display())
        };

        let old_path = std::env::var_os("PATH");
        // SAFETY: PATH mutation under the serial lock.
        unsafe {
            std::env::set_var("PATH", joined);
        }
        let found = find_cli_on_path(std::ffi::OsStr::new("my-cli-stub"));
        if let Some(p) = &old_path {
            // SAFETY: same serial-locked restore.
            unsafe {
                std::env::set_var("PATH", p);
            }
        }

        assert_eq!(found.expect("second PATH dir must be searched"), cli);
    }

    #[serial_test::serial]
    #[test]
    fn test_resolve_cli_prefers_new_hf_cli() {
        // hub ≥ 1.x ships a working `hf` binary alongside a broken
        // `huggingface-cli` deprecation shim; the resolver must pick
        // `hf` or downloads die on the shim's usage banner.
        let tmp_hf = tempfile::tempdir().unwrap();
        let tmp_old = tempfile::tempdir().unwrap();
        let hf_bin = tmp_hf
            .path()
            .join(if cfg!(windows) { "hf.exe" } else { "hf" });
        let old_bin = tmp_old.path().join(if cfg!(windows) {
            "huggingface-cli.exe"
        } else {
            "huggingface-cli"
        });
        std::fs::write(&hf_bin, b"stub").unwrap();
        std::fs::write(&old_bin, b"stub").unwrap();

        let joined = if cfg!(windows) {
            format!("{};{}", tmp_hf.path().display(), tmp_old.path().display())
        } else {
            format!("{}:{}", tmp_hf.path().display(), tmp_old.path().display())
        };
        let old_path = std::env::var_os("PATH");
        // SAFETY: PATH mutation under the serial lock.
        unsafe {
            std::env::set_var("PATH", &joined);
        }
        let src = HuggingFaceSource::new(PathBuf::from("huggingface-cli"));
        let resolved = src.resolve_cli();
        // SAFETY: same serial-locked restore.
        unsafe {
            if let Some(p) = &old_path {
                std::env::set_var("PATH", p);
            }
        }
        assert_eq!(resolved.expect("hf must resolve"), hf_bin);
    }

    #[serial_test::serial]
    #[test]
    fn test_resolve_cli_falls_back_to_legacy_cli() {
        // Old hub installs have no `hf`; the legacy binary must still
        // be picked up (it works there).
        let tmp_old = tempfile::tempdir().unwrap();
        let old_bin = tmp_old.path().join(if cfg!(windows) {
            "huggingface-cli.exe"
        } else {
            "huggingface-cli"
        });
        std::fs::write(&old_bin, b"stub").unwrap();

        let old_path = std::env::var_os("PATH");
        // SAFETY: PATH mutation under the serial lock.
        unsafe {
            std::env::set_var("PATH", tmp_old.path());
        }
        let src = HuggingFaceSource::new(PathBuf::from("huggingface-cli"));
        let resolved = src.resolve_cli();
        // SAFETY: same serial-locked restore.
        unsafe {
            if let Some(p) = &old_path {
                std::env::set_var("PATH", p);
            }
        }
        assert_eq!(resolved.expect("legacy CLI must resolve"), old_bin);
    }

    // -- resume + retry (fetch_file_resumable / download_via_http) --

    use std::sync::Arc;

    /// A raw-socket HF-shaped flaky server. **Raw on purpose**: the
    /// real failure this simulates is a mid-body TCP cut (proxy/GFW
    /// closing the stream), and a hyper-based harness aborts the
    /// whole response — headers included — when a body stream errors,
    /// which the client then sees as `IncompleteMessage` instead of
    /// "got some bytes, then the connection died".
    ///
    /// Behaviour:
    /// - `GET /api/models/<id>/tree/...` → static JSON array (never cut).
    /// - First non-Range GET → `200` with the **full** Content-Length,
    ///   `cut_at` bytes written, then the socket drops (the cut).
    /// - `Range: bytes=N-` GET → `206` with the tail (or, when
    ///   `ignore_range`, a full `200` — the "server ignored our Range"
    ///   negative control).
    async fn spawn_flaky_server(
        payload: Arc<Vec<u8>>,
        cut_at: usize,
        ignore_range: bool,
    ) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let (mut sock, _) = match listener.accept().await {
                    Ok(x) => x,
                    Err(_) => continue,
                };
                let payload = payload.clone();
                tokio::spawn(async move {
                    // Read until end of request headers.
                    let mut buf = [0u8; 8192];
                    let mut req = String::new();
                    loop {
                        let n = match sock.read(&mut buf).await {
                            Ok(n) => n,
                            Err(_) => return,
                        };
                        if n == 0 {
                            return;
                        }
                        req.push_str(&String::from_utf8_lossy(&buf[..n]));
                        if req.contains("\r\n\r\n") {
                            break;
                        }
                    }

                    let is_tree = req
                        .lines()
                        .next()
                        .map(|l| l.contains("/api/models/") && l.contains("/tree/"))
                        .unwrap_or(false);
                    let range_offset: Option<usize> = req
                        .lines()
                        .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                        .and_then(|l| l.split_once(':'))
                        .and_then(|(_, v)| v.trim().strip_prefix("bytes="))
                        .and_then(|v| v.split('-').next())
                        .and_then(|v| v.parse().ok());

                    // Tree request → static JSON, complete response.
                    if is_tree {
                        let tree = r#"[{"path":"weights.bin","type":"file"}]"#;
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            tree.len(),
                            tree,
                        );
                        let _ = sock.write_all(resp.as_bytes()).await;
                        return;
                    }

                    // Resume request → 206 tail (or ignored → full 200).
                    if let Some(offset) = range_offset
                        && offset < payload.len()
                    {
                        if ignore_range {
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                payload.len(),
                            );
                            let _ = sock.write_all(resp.as_bytes()).await;
                            let _ = sock.write_all(&payload).await;
                        } else {
                            let tail = &payload[offset..];
                            let resp = format!(
                                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {offset}-{}/*\r\nConnection: close\r\n\r\n",
                                tail.len(),
                                payload.len() - 1,
                            );
                            let _ = sock.write_all(resp.as_bytes()).await;
                            let _ = sock.write_all(tail).await;
                        }
                        return;
                    }

                    // First full request → full Content-Length, partial
                    // body, then the socket drops: the mid-stream cut.
                    let head = &payload[..cut_at.min(payload.len())];
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                        payload.len(),
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.write_all(head).await;
                    drop(sock);
                });
            }
        });
        format!("http://{addr}")
    }

    fn test_payload(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8).collect()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_fetch_file_resumable_recovers_from_mid_stream_cut() {
        // Payload must exceed the 1 MiB progress-publish granularity
        // so the progress assertion can actually observe flow past the
        // cut point.
        let payload = Arc::new(test_payload(4 * 1024 * 1024));
        let base = spawn_flaky_server(payload.clone(), 1024 * 1024, false).await;

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("model.bin");
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        let got = crate::models::resumable::fetch_file_resumable(
            &client,
            &format!("{base}/model.bin"),
            &dest,
            "model.bin",
            0,
            None,
            &tx,
            "neuron/hf",
            &DownloadCtl::new(),
        )
        .await
        .expect("download must survive the mid-stream cut");

        assert_eq!(got as usize, payload.len());
        let written = std::fs::read(&dest).unwrap();
        assert_eq!(written, *payload);

        // Progress kept flowing across the resume.
        let mut progress_max = 0u64;
        while let Ok(p) = rx.try_recv() {
            progress_max = progress_max.max(p.bytes_downloaded);
        }
        assert!(
            progress_max >= 1024 * 1024,
            "progress must pass the cut point"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_fetch_file_resumable_restarts_when_server_ignores_range() {
        let payload = Arc::new(test_payload(64 * 1024));
        let base = spawn_flaky_server(payload.clone(), 8 * 1024, true).await;

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("model.bin");

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let got = crate::models::resumable::fetch_file_resumable(
            &client,
            &format!("{base}/model.bin"),
            &dest,
            "model.bin",
            0,
            None,
            &tx,
            "neuron/hf",
            &DownloadCtl::new(),
        )
        .await
        .expect("a 200 after Range must trigger a clean restart");

        assert_eq!(got as usize, payload.len());
        let written = std::fs::read(&dest).unwrap();
        assert_eq!(written, *payload);
    }

    #[serial_test::serial]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_download_via_http_completes_through_a_flaky_link() {
        // Full-source integration: tree fetch → per-file resume, with
        // proxy env vars cleared and PATH blanked so the loopback
        // request can't be hijacked by a developer machine's proxy
        // settings and the *HTTP fallback* is the path under test
        // (a real `hf` on the developer's PATH would otherwise take
        // over and hit the real Hub).
        let payload = Arc::new(test_payload(128 * 1024));
        let base = spawn_flaky_server(payload.clone(), 32 * 1024, false).await;

        let empty_path = tempfile::tempdir().unwrap();
        let saved_vars: Vec<(&str, Option<std::ffi::OsString>)> = [
            "HTTPS_PROXY",
            "https_proxy",
            "HTTP_PROXY",
            "http_proxy",
            "PATH",
        ]
        .iter()
        .map(|k| (*k, std::env::var_os(k)))
        .collect();
        // SAFETY: env mutation under the serial lock; the loopback
        // client would otherwise be routed through the proxy, and a
        // real CLI on PATH would shadow the fallback under test.
        unsafe {
            for (k, _) in &saved_vars {
                std::env::remove_var(k);
            }
            std::env::set_var("PATH", empty_path.path());
        }

        let src = HuggingFaceSource::with_endpoint(
            PathBuf::from("no-such-huggingface-cli-stub"),
            Some(base.clone()),
        );
        let parsed = src.parse_reference("test/model").unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("model");
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        let result = src
            .download(&parsed, &dest, tx, DownloadCtl::new())
            .await;

        // SAFETY: same serial-locked restore.
        unsafe {
            for (k, v) in &saved_vars {
                match v {
                    Some(val) => std::env::set_var(k, val),
                    None => std::env::remove_var(k),
                }
            }
        }

        result.expect("full download_via_http must survive a flaky link");
        let written = std::fs::read(dest.join("weights.bin")).unwrap();
        assert_eq!(written, *payload);
        // Progress stream was alive.
        assert!(rx.try_recv().is_ok());
    }
}
