//! Shared **resumable HTTP file download** used by every source that
//! speaks plain HTTP (HuggingFace, ModelScope, ...).
//!
//! Extracted from the HuggingFace source so the ModelScope source
//! stops one-shotting multi-GB files into memory
//! (`resp.bytes()` + one `fs::write`): on an unstable link that path
//! could never finish a big model, and one interrupted retry
//! restarted from byte 0.
//!
//! Contract (same as the original HF implementation, one addition):
//!
//! - On any mid-stream failure the next attempt re-issues the GET
//!   with `Range: bytes=<n>-` and **appends** to the same file, so a
//!   flaky link keeps making forward progress.
//! - `206 Partial Content` = sliced, append.
//! - `200` **with a `Content-Range` header** = the server honored
//!   the range but answered 200 (ModelScope's CDN does exactly this,
//!   probed 2026-11-18: `Accept-Ranges: bytes` + `Content-Range` on a
//!   200) ⇒ the body is the remaining bytes ⇒ append.
//! - `200` **without** `Content-Range` = the server ignored the
//!   range ⇒ restart from the top (truncate).
//! - `416` after a resume = the previous attempt died after writing
//!   the final byte ⇒ the file is complete.
//!
//! ⚠️ **暂存名**（2026-12-03「取消后模型被识别」那一刀）：下载全程写在
//! `<最终名>.part`，只有走完了才改名成最终名 ⇒ 半截永远不以最终名出现在
//! 被扫描的模型目录里（`Registry::scan_model_dir` 认得这个后缀 ⇒ 带
//! `.part` 的目录不算已下载模型）。此前半截直接顶着最终名落盘 ⇒
//! 「取消／失败」与「下载完成」在目录扫描眼里长得一模一样。
//!
//! ⚠️ **取消旗**（[`DownloadCtl`]）：每一拍（含重试间隙）与**每个分块**
//! 都看一眼 —— 竖了就停手返回 `Err`。此前 `cancel` 只改任务状态、
//! 下载循环没人读 ⇒ 后台把整个仓拉完才罢休 ⇒ 取消是装样子的。
//!
//! Retry budget: zero-progress attempts are capped
//! (`MAX_STALLED_ATTEMPTS`); any attempt that moved the cursor resets
//! the counter. Total attempts are also capped so a 1-byte-per-30s
//! trickle cannot loop forever. A 30 s idle timeout converts a hung
//! stream into a normal retry, and backoff grows 1s→30s, resetting
//! whenever bytes flow again.

use std::path::{Path, PathBuf};

use tokio::sync::mpsc::UnboundedSender;

use super::source::{DownloadCtl, DownloadProgress};

const MAX_STALLED_ATTEMPTS: u32 = 8;
const MAX_TOTAL_ATTEMPTS: u32 = 100;
/// No chunk for 30 s = the stream is hung; convert to a retry.
const STREAM_IDLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
const PROGRESS_PUBLISH_BYTES: u64 = 1 << 20; // 1 MiB

/// ⚠️ **下载中的暂存名后缀** —— 半截文件永远是 `<最终名>.part`；
/// `Registry::scan_model_dir` 跳过它 ＋ 带 `.part` 的目录不算已下载模型。
pub(crate) const PART_SUFFIX: &str = ".part";

/// `<最终名>.part` 的落点（同目录、同名、加后缀）。
pub(crate) fn part_path_for(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(PART_SUFFIX);
    dest.with_file_name(name)
}

/// Download one file with **resume + retry**, appending to the
/// `<final>.part` staging file and renaming it to `dest_path` once
/// the transfer completes. Returns the total bytes present in the
/// staging file when it finished (i.e. the resume cursor at
/// completion).
///
/// `bytes_before_file` is the cumulative byte count of the files
/// downloaded before this one — progress events report
/// `bytes_before_file + offset` so a queue UI can render the whole
/// job, not just this file.
///
/// ⚠️ `total_bytes`＝**整个计划的总字节**（不是这一份文件的）⇒ ⇒ 界面
/// 算得出百分比（分子＝盘上已有字节，分母＝计划总量）⇒ ⇒ 续传时百分比
/// 从断点**接着长**，不归零、不乱跳。⚠️ **分母不许由「本次响应体的长度」
/// 推导** —— 续传时那个长度是**剩余**字节 ⇒ ⇒ 那样算出来的百分比永远是
/// 「这一份文件」的比例，跨文件就乱。
///
/// `log_tag` prefixes the retry log lines (`neuron/hf`,
/// `neuron/ms`, ...) so the origin is still visible in the logs.
pub(crate) async fn fetch_file_resumable(
    client: &reqwest::Client,
    url: &str,
    dest_path: &Path,
    display_name: &str,
    bytes_before_file: u64,
    total_bytes: Option<u64>,
    progress_tx: &UnboundedSender<DownloadProgress>,
    log_tag: &str,
    cancel: &DownloadCtl,
) -> Result<u64, String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    // ⚠️ **暂存名**：全程写 `<最终名>.part`，走完才改名（见模块注释）。
    let part_path = part_path_for(dest_path);

    // Seed the cursor from an existing staging file: callers keep
    // partials on disk across job retries (the puller no longer
    // deletes them), so a retried pull resumes at the byte level
    // instead of re-fetching from 0. A server that then ignores the
    // Range (200 without Content-Range) resets below.
    let mut offset: u64 = match tokio::fs::metadata(&part_path).await {
        Ok(meta) => meta.len(),
        Err(_) => 0,
    };
    let mut stalled_attempts: u32 = 0;
    let mut total_attempts: u32 = 0;
    let mut backoff_secs: u64 = 1;
    // One handle across attempts: a resume keeps appending in
    // place (the write cursor sits exactly at `offset`), a
    // forced restart recreates (and thus truncates) the file.
    let mut file: Option<tokio::fs::File> = None;

    loop {
        // ⚠️ **每一拍都看旗**（含重试间隙）—— 竖了就停手。
        if cancel.is_cancelled() {
            return Err(format!("download cancelled: {display_name}"));
        }
        total_attempts += 1;
        if stalled_attempts >= MAX_STALLED_ATTEMPTS || total_attempts > MAX_TOTAL_ATTEMPTS {
            return Err(format!(
                "download failed for {display_name}: gave up after {total_attempts} attempts (last position: byte {offset})"
            ));
        }
        if total_attempts > 1 {
            tokio::time::sleep(std::time::Duration::from_secs(backoff_secs)).await;
            backoff_secs = (backoff_secs * 2).min(30);
        }

        let mut req = client.get(url);
        if offset > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let file_resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                stalled_attempts += 1;
                eprintln!(
                    "[{log_tag}] {display_name}: request failed ({e}); retrying from byte {offset}"
                );
                continue;
            }
        };

        // 416 after a resume means the previous attempt died
        // after writing the final byte — the file is complete.
        if offset > 0 && file_resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            break;
        }
        let status = file_resp.status();
        if !status.is_success() {
            // Transient upstream failures (5xx / 429) are worth a
            // resume-retry; hard 4xx (401/403 gated) are not.
            if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                stalled_attempts += 1;
                eprintln!("[{log_tag}] {display_name}: HTTP {status}; retrying from byte {offset}");
                continue;
            }
            return Err(format!(
                "download failed for {display_name}: HTTP {status} — the repo may be gated or the reference wrong"
            ));
        }

        // We asked for a Range. Three legal shapes:
        // - 206 = sliced ⇒ append;
        // - 200 WITH Content-Range = sliced but answered 200
        //   (ModelScope) ⇒ append;
        // - 200 WITHOUT Content-Range = the server ignored the
        //   range ⇒ restart from the top (truncate).
        if offset > 0 && status == reqwest::StatusCode::OK {
            let sliced = file_resp
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .is_some();
            if !sliced {
                offset = 0;
                file = None;
            }
        }

        if file.is_none() {
            // offset > 0 = resuming from a seeded/partial staging file
            // ⇒ open for append (File::create would truncate the
            // prefix); offset == 0 = fresh download ⇒ create/truncate.
            // The restart branch below resets `file` to None so a
            // truncate-on-restart still happens through this path.
            file = Some(
                if offset > 0 {
                    tokio::fs::OpenOptions::new()
                        .append(true)
                        .open(&part_path)
                        .await
                } else {
                    tokio::fs::File::create(&part_path).await
                }
                .map_err(|e| format!("create {display_name} failed: {e}"))?,
            );
        }
        let file = file.as_mut().expect("file handle just created");

        let mut stream = file_resp.bytes_stream();
        let mut last_published_at: u64 = offset;
        let mut finished = false;
        while !finished {
            let next = tokio::time::timeout(STREAM_IDLE_TIMEOUT, stream.next()).await;
            match next {
                // Stream ended cleanly — this file is complete.
                Ok(None) => finished = true,
                // Read error mid-body (reset / decode failure) —
                // fall through to a resume retry.
                Ok(Some(Err(e))) => {
                    stalled_attempts += 1;
                    eprintln!(
                        "[{log_tag}] {display_name}: read body failed at byte {offset} ({e}); retrying with resume"
                    );
                    break;
                }
                // No chunk within the idle timeout — the stream
                // is hung; treat it like a reset.
                Err(_elapsed) => {
                    stalled_attempts += 1;
                    eprintln!(
                        "[{log_tag}] {display_name}: stream idle >{STREAM_IDLE_TIMEOUT:?} at byte {offset}; retrying with resume"
                    );
                    break;
                }
                Ok(Some(Ok(chunk))) => {
                    // ⚠️ **每个分块都看旗** —— 大文件半路上取消也要真停
                    // （此前 cancel 没人读，整个仓照样拉完）。
                    if cancel.is_cancelled() {
                        return Err(format!("download cancelled: {display_name}"));
                    }
                    file.write_all(&chunk)
                        .await
                        .map_err(|e| format!("write {display_name} failed: {e}"))?;
                    offset += chunk.len() as u64;
                    // Forward progress — both retry counters and
                    // the backoff reset.
                    stalled_attempts = 0;
                    backoff_secs = 1;
                    if offset - last_published_at >= PROGRESS_PUBLISH_BYTES {
                        last_published_at = offset;
                        let _ = progress_tx.send(DownloadProgress {
                            phase: super::source::DownloadPhase::Downloading,
                            file_sha256: None,
                            bytes_downloaded: bytes_before_file + offset,
                            total_bytes,
                            current_file: display_name.to_string(),
                        });
                    }
                }
            }
        }
        if finished {
            break;
        }
    }

    // ⚠️ **整文件完成才落地** —— 暂存件改名成最终名。目的地已有同名
    // 旧文件（旧版顶着最终名的半截／上一次的完整件）⇒ 先删再改
    // （Windows 的 rename 不覆盖已存在文件）。
    if tokio::fs::metadata(dest_path).await.is_ok() {
        tokio::fs::remove_file(dest_path)
            .await
            .map_err(|e| format!("remove stale {} failed: {e}", dest_path.display()))?;
    }
    tokio::fs::rename(&part_path, dest_path).await.map_err(|e| {
        format!(
            "rename {} → {} failed: {e}",
            part_path.display(),
            dest_path.display()
        )
    })?;

    Ok(offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    /// A 200 **with** `Content-Range` after a Range request must be
    /// treated as sliced (body appended), NOT as "server ignored the
    /// range ⇒ truncate and restart". ModelScope's CDN behaves this
    /// way (probed 2026-11-18); a truncate here would corrupt every
    /// resumed byte range on that source.
    ///
    /// Drive it with a real socket: response #1 declares
    /// `Content-Length: 8` but writes only 4 bytes and closes — the
    /// client sees a mid-body failure and retries with
    /// `Range: bytes=4-`; response #2 answers `200` **with**
    /// `Content-Range: bytes 4-7/8` and the remaining 4 bytes. The
    /// file must end up as the full 8 bytes (`ABCDEFGH`); the broken
    /// truncate-on-200 behavior would leave only `EFGH`.
    #[tokio::test]
    async fn resume_accepts_200_with_content_range() {
        use tokio::io::AsyncReadExt;
        use tokio::io::AsyncWriteExt;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let mut hit: usize = 0;
            loop {
                let (mut sock, _) = match listener.accept().await {
                    Ok(x) => x,
                    Err(_) => return,
                };
                let mut buf = vec![0u8; 4096];
                let _ = sock.read(&mut buf).await;
                if hit == 0 {
                    // Lie about the length, deliver half, drop the
                    // connection: a mid-body failure for the client.
                    let _ = sock
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nABCD",
                        )
                        .await;
                    let _ = sock.shutdown().await;
                } else {
                    // Sliced-but-200: the ModelScope CDN shape.
                    let _ = sock
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nContent-Range: bytes 4-7/8\r\nConnection: close\r\n\r\nEFGH",
                        )
                        .await;
                    let _ = sock.shutdown().await;
                }
                hit += 1;
            }
        });

        let dir = tempfile::TempDir::new().unwrap();
        let dest = dir.path().join("f.bin");
        let (tx, mut rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = format!("http://{addr}/f.bin");

        let written = fetch_file_resumable(
            &client,
            &url,
            &dest,
            "probe.bin",
            0,
            None,
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .expect("resumable download must survive the 200+Content-Range resume");

        let on_disk = tokio::fs::read(&dest).await.unwrap();
        assert_eq!(
            on_disk, b"ABCDEFGH",
            "200+Content-Range must append, not truncate"
        );
        assert_eq!(written, 8);
        // ⚠️ **走完必须改名落地** —— 暂存件不许残留（残留的 `.part`
        // 会让扫描面把整个目录判成「没下完」）。
        assert!(
            !part_path_for(&dest).exists(),
            "staging file must be renamed away on completion"
        );
        // 8 bytes < PROGRESS_PUBLISH_BYTES (1 MiB): no progress event
        // is expected for a transfer this small — the channel stays
        // empty and that is correct, not a missed publish.
        assert!(
            rx.try_recv().is_err(),
            "sub-threshold transfers publish no progress"
        );
    }

    /// The negative control for the branch above: a 200 **without**
    /// `Content-Range` after a Range request means the server ignored
    /// the range — the helper must truncate and restart, not append
    /// (appending would duplicate the first half).
    #[tokio::test]
    async fn resume_truncates_on_200_without_content_range() {
        use tokio::io::AsyncReadExt;
        use tokio::io::AsyncWriteExt;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let mut hit: usize = 0;
            loop {
                let (mut sock, _) = match listener.accept().await {
                    Ok(x) => x,
                    Err(_) => return,
                };
                let mut buf = vec![0u8; 4096];
                let _ = sock.read(&mut buf).await;
                if hit == 0 {
                    // Same mid-body failure setup.
                    let _ = sock
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nABCD",
                        )
                        .await;
                    let _ = sock.shutdown().await;
                } else {
                    // Ignored the Range: full 8-byte body, no
                    // Content-Range, status 200.
                    let _ = sock
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nABCDEFGH",
                        )
                        .await;
                    let _ = sock.shutdown().await;
                }
                hit += 1;
            }
        });

        let dir = tempfile::TempDir::new().unwrap();
        let dest = dir.path().join("f.bin");
        let (tx, _rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = format!("http://{addr}/f.bin");

        fetch_file_resumable(
            &client,
            &url,
            &dest,
            "probe.bin",
            0,
            None,
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .expect("download completes after the restart");

        let on_disk = tokio::fs::read(&dest).await.unwrap();
        assert_eq!(on_disk, b"ABCDEFGH", "restart must truncate, not append");
    }

    /// ⚠️⚠️ **取消必须真的停**（2026-12-03「取消后模型被识别」那一刀）——
    /// 旗竖起来后分块循环要停手返回 `Err`；半截只许以 `.part` 存在，
    /// **最终名不许出现**（此前半截顶着最终名落盘 ⇒ 目录扫描把取消的
    /// 下载当成「已下载的模型」）。
    #[tokio::test]
    async fn cancel_mid_stream_stops_and_keeps_only_the_part_file() {
        use tokio::io::AsyncReadExt;
        use tokio::io::AsyncWriteExt;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut sock, _) = match listener.accept().await {
                Ok(x) => x,
                Err(_) => return,
            };
            let mut buf = vec![0u8; 4096];
            let _ = sock.read(&mut buf).await;
            // Declare 8 bytes, deliver 4, then hang (no close): the
            // stream sits idle until the test cancels.
            let _ = sock
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nABCD",
                )
                .await;
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        });

        let dir = tempfile::TempDir::new().unwrap();
        let dest = dir.path().join("f.bin");
        let (tx, _rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = format!("http://{addr}/f.bin");
        let cancel = DownloadCtl::new();

        let cancel_for_task = cancel.clone();
        let dest_for_task = dest.clone();
        let handle = tokio::spawn(async move {
            fetch_file_resumable(
                &client,
                &url,
                &dest_for_task,
                "probe.bin",
                0,
                None,
                &tx,
                "neuron/test",
                &cancel_for_task,
            )
            .await
        });

        // ⚠️ **等 part 文件真的落盘再取消**（2026-12-17 那一刀）—— 原来固定
        // 睡 300 ms ⇒ ⇒ 机器一忙（编译／IO 抢）它就会在**第一块还没落盘**时
        // 取消 ⇒ ⇒ 「part 文件不存在」⇒ ⇒ 这一格**自己会骗人**（有时红有时绿）。
        // 现在改成**轮询到落盘为止** ⇒ ⇒ 确定性。
        let part = part_path_for(&dest);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Ok(meta) = tokio::fs::metadata(&part).await
                && meta.len() >= 4
            {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the staging file must land within 20s: {part:?}"
            );
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        cancel.cancel();

        let result = handle.await.unwrap();
        assert!(
            result.is_err(),
            "a cancelled download must not report success"
        );
        // ⚠️ **最终名不许出现** —— 半截只许以 `.part` 存在。
        assert!(
            !dest.exists(),
            "the final name must never appear for an interrupted download"
        );
        let staged = tokio::fs::read(&part).await.unwrap();
        assert_eq!(
            staged, b"ABCD",
            "the staging file keeps the bytes for the next resume"
        );
    }

    /// 目的地已有同名旧文件（旧版顶着最终名的半截／上一次的完整件）
    /// ⇒ 走完的新下载**替换**它 —— Windows 的 rename 不覆盖已存在
    /// 文件，所以「先删再改」这一格必须有判据钉着。
    #[tokio::test]
    async fn completed_download_replaces_a_stale_final_file() {
        use tokio::io::AsyncReadExt;
        use tokio::io::AsyncWriteExt;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut sock, _) = match listener.accept().await {
                Ok(x) => x,
                Err(_) => return,
            };
            let mut buf = vec![0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let _ = sock
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nABCDEFGH",
                )
                .await;
            let _ = sock.shutdown().await;
        });

        let dir = tempfile::TempDir::new().unwrap();
        let dest = dir.path().join("f.bin");
        // A stale final file from the old (final-name) era or a
        // previous pull — longer than the new body to prove replace,
        // not append.
        tokio::fs::write(&dest, b"OLDOLDOLDOLDOLD").await.unwrap();

        let (tx, _rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = format!("http://{addr}/f.bin");

        fetch_file_resumable(
            &client,
            &url,
            &dest,
            "probe.bin",
            0,
            None,
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .expect("download must complete over a stale final file");

        let on_disk = tokio::fs::read(&dest).await.unwrap();
        assert_eq!(
            on_disk, b"ABCDEFGH",
            "the fresh download must REPLACE the stale final file, not append to it"
        );
        assert!(!part_path_for(&dest).exists());
    }
}
