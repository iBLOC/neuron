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
}
