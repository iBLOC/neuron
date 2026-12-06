//! 「**下载计划**」—— 一份文件清单（路径 ＋ 字节数）＋ **落盘口径**的
//! 唯一实现。
//!
//! ## 为什么要有这一层（2026-12-05「下载要百分比／后台下载／断点续传」那一刀）
//!
//! ⚠️ **「进度条能不能算出百分比」的真问题不是前端，是「服务端知不知道总量」**。
//! 此前两个源各写各的：
//!
//! · **ModelScope 腿**：文件清单带 `Size` ⇒ 总量算得出 ⇒ 百分比算得出，
//!   也有「整文件跳过」（重试不重下）。
//! · **HuggingFace 腿**：清单只收 `path`、**把 `size` 丢了** ⇒ 总量恒
//!   `None` ⇒ **百分比永远算不出来**（界面只能显示「已收字节」）；
//!   也没有「整文件跳过」⇒ 一次重试把**整个仓**重下 ⇒ ⇒ 「断点续传」在
//!   这条腿上只成立在「同一个文件内部」，**跨文件不成立**。
//!
//! ⇒ ⇒ 同一套规则两份实现 ⇒ ⇒ 一条腿改了另一条腿没改 ⇒ ⇒ 界面上的
//! 百分比「有的源有、有的源没有」⇒ ⇒ 用户看到的现象是「有时候有进度、
//! 有时候只有字节数」。
//!
//! ## 这一层把三条口径收成**一处**
//!
//! ❶ **总量**：计划里各文件字节数之和（**过滤之后**算 ⇒ ⇒ 百分比的分母
//!    是「真要下的那些字节」，不是「仓里所有字节」）。
//! ❷ **完成度**：**盘上已有的字节**（整文件 ＋ 半截 `.part`）算作已完成
//!    ⇒ ⇒ 续传时进度**从断点接着长**，不归零。
//! ❸ **跳过**：盘上已有**同尺寸**的整文件 ⇒ 不再请求（省带宽 ＋ 不重下）。
//!
//! ## ⚠️ **过滤后的总量才作数**
//!
//! 引擎只要 `safetensors` 那一套 ⇒ ⇒ 同仓的 `pytorch_model.bin`／
//! `tf_model.h5`／`flax_model.msgpack` 不下 ⇒ ⇒ 总量**必须**按过滤后
//! 的集合算 ⇒ ⇒ 否则进度条在说假话（分母比真要下的多 4 倍 ⇒ ⇒ 永远到不了
//! 100%）。
//!
//! ## ⚠️ **远端没报 size 的文件**
//!
//! 清单里可能有一份文件**远端没给字节数**（size = 0）⇒ ⇒ 它仍然要下，
//! 但**不计入总量**（不然分母被凭空撑大）⇒ ⇒ 百分比的最后一小段可能停在
//! 99% 直到收尾那一拍跳到 100%。

use std::path::Path;

use tokio::sync::mpsc::UnboundedSender;

use super::source::{DownloadCtl, DownloadProgress};

/// 计划里的一份文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFile {
    /// 仓内相对路径（用 `/` 分隔，落地时按平台转）。
    pub path: String,
    /// 远端字节数；`0` = 远端没报（不计入总量，但仍然要下）。
    pub size: u64,
}

/// 一份下载计划 —— 文件清单 ＋ 总量。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadPlan {
    pub files: Vec<PlannedFile>,
}

impl DownloadPlan {
    pub fn new(mut files: Vec<PlannedFile>) -> Self {
        // 排序 ⇒ ⇒ 计划是**确定的**（重试时同一份计划 ⇒ 跳过/续传的判定
        // 逐文件一致 ⇒ ⇒ 「上次下到哪个文件」这件事在两次运行之间可比）。
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Self { files }
    }

    /// **总量**（过滤后的）—— 百分数的分母。
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// 计划里各文件的**仓内相对路径** —— 交给 CLI 时逐个传（CLI 的
    /// 位置参数就是文件列表）⇒ ⇒ CLI 也**只拉这一份计划里的东西**
    /// ⇒ ⇒ 与 HTTP 腿**同形**（此前 CLI 腿拉整个仓 ⇒ 多下 4.5 倍带宽）。
    pub fn paths(&self) -> Vec<&str> {
        self.files.iter().map(|f| f.path.as_str()).collect()
    }

    /// 按引擎偏好过滤（见 `source::filter_weight_files` 的口径）⇒ ⇒
    /// **总量按过滤后的集合重算**。
    pub fn filter_preferred(&self, preferred: &[&str]) -> DownloadPlan {
        if preferred.is_empty() {
            return self.clone();
        }
        let kept_paths = super::source::filter_weight_files(
            &self.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
            preferred,
        );
        let kept: std::collections::HashSet<String> = kept_paths.into_iter().collect();
        DownloadPlan::new(
            self.files
                .iter()
                .filter(|f| kept.contains(&f.path))
                .cloned()
                .collect(),
        )
    }
}

/// 落盘口径 —— 三个判定共用一份实现。
pub mod disk {
    use super::super::resumable::part_path_for;
    use std::path::Path;

    /// 盘上已有**同尺寸的整文件**？⇒ ⇒ 这一份不用再下了。
    ///
    /// ⚠️ `size == 0`（远端没报尺寸）⇒ ⇒ **不判**（判不了就是判不了 ⇒
    /// ⇒ 宁可重下一次，也不要把「半个文件」当「完整的」）。
    pub async fn is_complete(dest: &Path, size: u64) -> bool {
        if size == 0 {
            return false;
        }
        match tokio::fs::metadata(dest).await {
            Ok(meta) => meta.len() == size,
            Err(_) => false,
        }
    }

    /// 半截（`.part`）的字节数 —— **续传的起点**。
    pub async fn partial_bytes(dest: &Path) -> u64 {
        match tokio::fs::metadata(part_path_for(dest)).await {
            Ok(meta) => meta.len(),
            Err(_) => 0,
        }
    }

    /// **CLI 那条腿的「盘上字节」**（分子）—— 返回 (已落字节, 半截字节)。
    ///
    /// ⚠️ **一次遍历算两段**（完整文件 ＋ 半截）⇒ ⇒ 不为每个文件重扫盘。
    ///
    /// ⚠️ **完整文件按清单尺寸封顶** ⇒ ⇒ 分子**永不超过分母**。
    ///
    /// ⚠️ **尾部匹配** ⇒ ⇒ CLI 可能把仓名也带进目录
    /// （`<dest>/<repo>/<path>`）⇒ ⇒ 只认相对路径的尾部。
    ///
    /// ⚠️ **半截按 `.incomplete` 后缀收** —— CLI 把半截写成
    /// `<dest>/.cache/huggingface/download/<hash>.<etag>.incomplete`
    /// ⇒ ⇒ 名字里**没有**原路径 ⇒ ⇒ 只能按后缀收。
    ///
    /// ⚠️ **半截的基线相减**（`baseline`）⇒ ⇒ 上一次失败留下的半截
    /// **不算**这一次的进度 ⇒ ⇒ 分子只涨不跌。
    pub async fn cli_on_disk_bytes(
        plan: &super::DownloadPlan,
        dest_dir: &Path,
        baseline: u64,
    ) -> (u64, u64) {
        let mut files: Vec<(String, u64)> = Vec::new();
        collect_files(dest_dir, "", &mut files, 0).await;

        let mut done: u64 = 0;
        let mut partial: u64 = 0;
        for file in &plan.files {
            if file.size == 0 {
                continue;
            }
            let want = file.path.replace('\\', "/");
            let mut best: u64 = 0;
            for (rel, len) in &files {
                let rl = rel.replace('\\', "/");
                if rl == want || rl.ends_with(&format!("/{want}")) {
                    best = best.max(*len);
                }
            }
            done += best.min(file.size);
        }
        for (rel, len) in &files {
            if rel.ends_with(".incomplete") {
                partial += *len;
            }
        }
        (done, partial.saturating_sub(baseline))
    }
    /// **盘上半截的字节（当下值）** —— CLI 那条腿的**基线**。
    ///
    /// ⚠️ **为什么要有基线** —— 上一次失败留下的 `.incomplete` 还在盘上
    /// ⇒ ⇒ 若不先记下当下值，那份半截会被算成「这一次下的」⇒ ⇒
    /// 分子会**凭空跳一段** ⇒ ⇒ 百分比说假话。
    pub async fn incomplete_bytes_now(dest_dir: &Path) -> u64 {
        let mut files: Vec<(String, u64)> = Vec::new();
        collect_files(dest_dir, "", &mut files, 0).await;
        files
            .iter()
            .filter(|(rel, _)| rel.ends_with(".incomplete"))
            .map(|(_, len)| *len)
            .sum()
    }
    /// 递归列盘上文件（相对路径 ＋ 字节数）—— 深度有上限（防跑飞）。
    async fn collect_files(
        root: &Path,
        rel: &str,
        out: &mut Vec<(String, u64)>,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Ok(mut rd) = tokio::fs::read_dir(root).await else {
            return;
        };
        while let Ok(Some(entry)) = rd.next_entry().await {
            let Ok(ft) = entry.file_type().await else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".git" {
                continue;
            }
            let child_rel = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if ft.is_dir() {
                Box::pin(collect_files(&entry.path(), &child_rel, out, depth + 1)).await;
            } else if ft.is_file()
                && let Ok(meta) = entry.metadata().await
            {
                out.push((child_rel, meta.len()));
            }
        }
    }

}

/// 按计划把文件拉下来 —— **两个源共用这一份**。
///
/// ⚠️ **进度口径**（百分数的分子）：
/// `bytes_downloaded` = **盘上已经有的字节**（整文件 ＋ 半截）⇒ ⇒ 续传
/// 时进度从断点接着长 ⇒ ⇒ 界面上百分比**不归零**。
///
/// 返回值：计划里的总字节（收尾时 `bytes_downloaded == total_bytes`）。
pub async fn execute_plan<F>(
    client: &reqwest::Client,
    plan: &DownloadPlan,
    dest_dir: &Path,
    url_for: F,
    progress_tx: &UnboundedSender<DownloadProgress>,
    log_tag: &str,
    cancel: &DownloadCtl,
) -> Result<u64, String>
where
    F: Fn(&str) -> String,
{
    // ⚠️ **全名调用**（不 import）⇒ ⇒ 「续传只有一处实现」这件事在闸里
    // 能被**一个词元**钉住（`super::resumable::fetch_file_resumable(`）。

    let total = plan.total_bytes();
    let mut done: u64 = 0;

    // 开局一拍：百分比的分母先亮出来（界面不必等第一个字节）。
    let _ = progress_tx.send(DownloadProgress {
        bytes_downloaded: 0,
        total_bytes: Some(total),
        current_file: String::new(),
    });

    for file in &plan.files {
        // ⚠️ **文件间隙也看旗** —— 仓里还有没开拉的文件就别开了。
        if cancel.is_cancelled() {
            return Err(format!("download cancelled: {}", file.path));
        }

        let dest_path = dest_dir.join(&file.path);
        if let Some(parent) = dest_path.parent()
            && !parent.as_os_str().is_empty()
        {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("failed to create parent dir: {e}"))?;
        }

        // ⚠️ **整文件跳过** —— 盘上已有同尺寸的成品 ⇒ 不再请求。
        // （这一格就是「续传跨重试成立」的那一半：上一轮下完的文件不必再下。）
        if disk::is_complete(&dest_path, file.size).await {
            done += file.size;
            let _ = progress_tx.send(DownloadProgress {
                bytes_downloaded: done,
                total_bytes: Some(total),
                current_file: file.path.clone(),
            });
            continue;
        }

        // 半截续传 —— `fetch_file_resumable` 自己从 `.part` 播种游标。
        let written = super::resumable::fetch_file_resumable(
            client,
            &url_for(&file.path),
            &dest_path,
            &file.path,
            done,
            Some(total),
            progress_tx,
            log_tag,
            cancel,
        )
        .await?;
        done += written;
    }

    let _ = progress_tx.send(DownloadProgress {
        bytes_downloaded: done,
        total_bytes: Some(total),
        current_file: "done".to_string(),
    });

    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::mpsc;

    /// 一个只认「直来直去」的本地 HTTP 源：记录每次请求的 `Range` 头，
    /// 按请求给字节。用来把「跳过」「续传」「百分比」三格都钉住。
    struct Probe {
        addr: std::net::SocketAddr,
        hits: Arc<std::sync::atomic::AtomicUsize>,
        ranges: Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl Probe {
        /// `body` = 完整内容；服务端支持 Range（回 206 ＋ 剩余字节）。
        async fn serve(body: &'static [u8]) -> Probe {
            use std::sync::atomic::{AtomicUsize, Ordering};
            use std::sync::{Arc, Mutex};

            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let hits = Arc::new(AtomicUsize::new(0));
            let ranges = Arc::new(Mutex::new(Vec::new()));
            let hits_task = hits.clone();
            let ranges_task = ranges.clone();
            tokio::spawn(async move {
                loop {
                    let Ok((mut sock, _)) = listener.accept().await else {
                        return;
                    };
                    hits_task.fetch_add(1, Ordering::SeqCst);
                    let mut buf = vec![0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    // ⚠️ **头名大小写不敏感**（reqwest 发的是小写 `range:`）
                    // ⇒ ⇒ 探针不许只认 `Range:` ⇒ ⇒ 否则「没收到 Range」
                    // 这一格会**假红**（真机读数与探针读数不是一回事）。
                    let range = req
                        .lines()
                        .find_map(|l| {
                            let (name, value) = l.split_once(':')?;
                            if name.trim().eq_ignore_ascii_case("range") {
                                Some(value.trim().to_string())
                            } else {
                                None
                            }
                        })
                        .unwrap_or_default();
                    ranges_task.lock().unwrap().push(range.clone());
                    let start: usize = range
                        .strip_prefix("bytes=")
                        .and_then(|s| s.strip_suffix('-'))
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    let slice = &body[start.min(body.len())..];
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                        slice.len(),
                        start,
                        start + slice.len().saturating_sub(1),
                        body.len()
                    );
                    let _ = sock.write_all(head.as_bytes()).await;
                    let _ = sock.write_all(slice).await;
                    let _ = sock.shutdown().await;
                }
            });
            Probe { addr, hits, ranges }
        }

        fn url(&self, path: &str) -> String {
            format!("http://{}/{path}", self.addr)
        }
    }

    use std::sync::Arc;

    fn plan_of(entries: &[(&str, u64)]) -> DownloadPlan {
        DownloadPlan::new(
            entries
                .iter()
                .map(|(p, s)| PlannedFile {
                    path: (*p).to_string(),
                    size: *s,
                })
                .collect(),
        )
    }

    /// ⚠️⚠️ **百分比要能算出来** —— 总量必须是「过滤后的计划之和」，
    /// 进度事件里 `total_bytes` 恒为它 ⇒ ⇒ 界面那格算得出百分比。
    #[tokio::test]
    async fn the_plan_carries_a_total_so_percent_is_computable() {
        let plan = plan_of(&[
            ("model.safetensors", 100),
            ("pytorch_model.bin", 250),
        ]);
        assert_eq!(plan.total_bytes(), 350);
        // 过滤后总量**重算** —— 分母不是「仓里所有字节」（否则进度条在说假话：
        // 分母比真要下的多 1.5 倍 ⇒ ⇒ 永远到不了 100%）。
        let filtered = plan.filter_preferred(&["safetensors"]);
        assert_eq!(
            filtered.total_bytes(),
            100,
            "分母必须是「过滤后真要下的那些字节」"
        );
        assert_eq!(filtered.files.len(), 1);
        assert_eq!(filtered.files[0].path, "model.safetensors");
        // ⚠️ **仓里没有引擎要的那套 ⇒ ⇒ 全留**（不许把仓拉成空目录）。
        let no_safetensors = plan_of(&[("pytorch_model.bin", 250)]);
        assert_eq!(no_safetensors.filter_preferred(&["safetensors"]).total_bytes(), 250);
    }

    /// ⚠️ **整文件跳过** —— 盘上已有同尺寸的成品 ⇒ 那一份**不再请求**
    /// ⇒ ⇒ 「续传跨重试成立」（上一轮下完的不重下）。
    #[tokio::test]
    async fn a_file_already_on_disk_is_not_requested_again() {
        static BODY: &[u8] = b"0123456789";
        let probe = Probe::serve(BODY).await;
        let dir = tempfile::TempDir::new().unwrap();
        // 盘上已有**同尺寸**的成品。
        tokio::fs::write(dir.path().join("a.bin"), BODY).await.unwrap();

        let plan = plan_of(&[("a.bin", BODY.len() as u64)]);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = probe.url("a.bin");

        let done = execute_plan(
            &client,
            &plan,
            dir.path(),
            |_| url.clone(),
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .unwrap();

        assert_eq!(done, 10, "跳过的文件也算在完成度里");
        assert_eq!(
            probe.hits.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "已完成的文件不许再发请求（否则重试＝整个仓重下）"
        );
        // 进度事件：总量恒定、分子＝盘上已有字节。
        let mut last = None;
        while let Ok(p) = rx.try_recv() {
            last = Some(p);
        }
        let p = last.expect("进度事件至少有一拍");
        assert_eq!(p.total_bytes, Some(10));
        assert_eq!(p.bytes_downloaded, 10);
    }

    /// ⚠️⚠️ **断点续传** —— 盘上有半截 `.part` ⇒ ⇒ 请求带 `Range`
    /// ⇒ ⇒ 服务端只给剩余字节 ⇒ ⇒ 落盘是**完整**内容（不是拼接坏的）。
    #[tokio::test]
    async fn a_partial_file_resumes_with_a_range_request() {
        static BODY: &[u8] = b"0123456789";
        let probe = Probe::serve(BODY).await;
        let dir = tempfile::TempDir::new().unwrap();
        // 半截：前 4 字节。
        let part = dir.path().join("a.bin.part");
        tokio::fs::write(&part, &BODY[..4]).await.unwrap();

        let plan = plan_of(&[("a.bin", BODY.len() as u64)]);
        let (tx, _rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = probe.url("a.bin");

        execute_plan(
            &client,
            &plan,
            dir.path(),
            |_| url.clone(),
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .unwrap();

        let ranges = probe.ranges.lock().unwrap().clone();
        assert_eq!(
            ranges.first().map(|s| s.as_str()),
            Some("bytes=4-"),
            "半截必须用 Range 续（否则每次重试都从头来）"
        );
        let on_disk = tokio::fs::read(dir.path().join("a.bin")).await.unwrap();
        assert_eq!(on_disk, BODY, "续传之后必须是完整内容");
    }

    /// ⚠️ **百分比单调 + 分母恒定** —— 进度事件的 `total_bytes` 全程
    /// 不变（续传时也不许变）⇒ ⇒ 界面上的百分比不会跳。
    #[tokio::test]
    async fn progress_events_keep_one_total_and_never_go_backwards() {
        static BODY: &[u8] = b"0123456789";
        let probe = Probe::serve(BODY).await;
        let dir = tempfile::TempDir::new().unwrap();
        let plan = plan_of(&[("a.bin", 10), ("b.bin", 10)]);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = probe.url("x.bin");

        execute_plan(
            &client,
            &plan,
            dir.path(),
            |_| url.clone(),
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .unwrap();

        let mut last_bytes = 0u64;
        let mut totals = std::collections::HashSet::new();
        while let Ok(p) = rx.try_recv() {
            assert_eq!(p.total_bytes, Some(20), "分母全程恒定");
            totals.insert(p.total_bytes);
            assert!(
                p.bytes_downloaded >= last_bytes,
                "分子不许回退（回退＝进度条倒退）"
            );
            last_bytes = p.bytes_downloaded;
        }
        assert_eq!(totals.len(), 1);
        assert_eq!(last_bytes, 20, "收尾时分子＝分母");
    }

    // ── CLI 那条腿（2026-12-06「CLI 腿接计划层」那一刀）────────────
    //
    // ⚠️ **为什么 CLI 腿要单独钉** —— CLI 自报的那行进度是
    // `Fetching 10 files: 100%|██| 10/10` ⇒ ⇒ 那个 `10` 是**文件数**
    // 不是字节数 ⇒ ⇒ 旧解析把它当分母 ⇒ ⇒ **桌面端的百分比是假数据**
    // （要么 0% 要么 100%）⇒ ⇒ 所以 CLI 腿的分子/分母**不许**再来自
    // CLI 自己 ⇒ ⇒ 分母＝计划总量，分子＝**盘上事实**（这一组判据）。

    /// ⚠️ **分子＝盘上事实，且只数计划里的文件** —— 计划外的文件（CLI
    /// 整仓拉时拖下来的替代格式）**不许**进分子 ⇒ ⇒ 否则分子会超过分母。
    #[tokio::test]
    async fn cli_disk_accounting_counts_plan_files_only() {
        let dir = tempfile::TempDir::new().unwrap();
        // 计划内的完整文件 10 字节 ＋ **计划外**的文件 999 字节。
        tokio::fs::write(dir.path().join("a.bin"), vec![0u8; 10]).await.unwrap();
        tokio::fs::write(dir.path().join("extra.bin"), vec![0u8; 999]).await.unwrap();

        let plan = plan_of(&[("a.bin", 10)]);
        let (done, partial) = disk::cli_on_disk_bytes(&plan, dir.path(), 0).await;
        assert_eq!(done, 10, "计划内的完整文件算完成");
        assert_eq!(partial, 0, "没有半截就是没有");
        // ⚠️ **分子永不超过分母** —— 盘上那份比清单大（脏数据）⇒ ⇒ 封顶。
        let dir2 = tempfile::TempDir::new().unwrap();
        tokio::fs::write(dir2.path().join("b.bin"), vec![0u8; 100]).await.unwrap();
        let plan2 = plan_of(&[("b.bin", 40)]);
        let (done2, _) = disk::cli_on_disk_bytes(&plan2, dir2.path(), 0).await;
        assert_eq!(done2, 40, "分子不许超过分母（进度条不许画爆）");
    }

    /// ⚠️ **CLI 可能把仓名带进目录**（`<dest>/<repo>/<path>`）⇒ ⇒
    /// 尾匹配 ⇒ ⇒ 否则 CLI 腿的分子恒为 0 ⇒ ⇒ 百分比恒 0%。
    #[tokio::test]
    async fn cli_disk_accounting_matches_the_repo_prefixed_layout() {
        let dir = tempfile::TempDir::new().unwrap();
        let nested = dir.path().join("Qwen").join("Qwen3-0.6B");
        tokio::fs::create_dir_all(&nested).await.unwrap();
        tokio::fs::write(nested.join("model.safetensors"), vec![0u8; 20])
            .await
            .unwrap();

        let plan = plan_of(&[("model.safetensors", 20)]);
        let (done, _) = disk::cli_on_disk_bytes(&plan, dir.path(), 0).await;
        assert_eq!(done, 20, "仓名带进目录 ⇒ ⇒ 也要认（尾部匹配）");
    }

    /// ⚠️⚠️ **半截的基线相减** —— 上一次失败留下的 `.incomplete` 还在
    /// 盘上 ⇒ ⇒ 若不先记下当下值，那份半截会被算成「这一次下的」⇒ ⇒
    /// 分子会**凭空跳一段** ⇒ ⇒ 百分比说假话。
    #[tokio::test]
    async fn the_incomplete_baseline_is_subtracted_so_the_numerator_only_grows() {
        let dir = tempfile::TempDir::new().unwrap();
        let cache = dir.path().join(".cache").join("huggingface").join("download");
        tokio::fs::create_dir_all(&cache).await.unwrap();
        let half = cache.join("abc.123.incomplete");
        tokio::fs::write(&half, vec![0u8; 50]).await.unwrap();

        let plan = plan_of(&[("model.safetensors", 100)]);
        let baseline = disk::incomplete_bytes_now(dir.path()).await;
        assert_eq!(baseline, 50, "半截基线＝盘上半截的当下值");

        let (done, partial) = disk::cli_on_disk_bytes(&plan, dir.path(), baseline).await;
        assert_eq!(done, 0);
        assert_eq!(partial, 0, "上一次留下的半截不算这一次的进度");

        // 半截涨到 80 ⇒ ⇒ 分子**只涨** 30（不许跳、不许跌）。
        tokio::fs::write(&half, vec![0u8; 80]).await.unwrap();
        let (_, partial2) = disk::cli_on_disk_bytes(&plan, dir.path(), baseline).await;
        assert_eq!(partial2, 30, "分子只涨不跌");
    }

    /// ⚠️ **CLI 的位置参数＝计划里的文件** —— 逐个传 ⇒ ⇒ CLI 也只拉
    /// 引擎要的那套 ⇒ ⇒ 不再拖 4.5 倍带宽（同仓的替代权重格式）。
    #[test]
    fn the_plan_paths_are_exactly_what_the_cli_is_asked_to_fetch() {
        let plan = plan_of(&[("b.bin", 1), ("a.bin", 2)]);
        assert_eq!(
            plan.paths(),
            vec!["a.bin", "b.bin"],
            "计划是确定的（排序过）⇒ ⇒ 重试时传给 CLI 的清单一致"
        );
        // ⚠️ **过滤后**才交清单 —— 交的是「真要下的那些」。
        let filtered = plan.filter_preferred(&["safetensors"]);
        assert_eq!(filtered.paths().len(), filtered.files.len());
    }
}
