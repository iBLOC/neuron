use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

use super::registry::EngineType;
use super::space::SpaceReport;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Pending,
    InProgress,
    /// ⚠️ **校验中**（2026-12-17「进度语义要跨端一致」那一刀）—— 字节收齐
    /// ⇒ ⇒ 正在对 sha256 ⇒ ⇒ 校验不过 ⇒ ⇒ **坏字节不许落盘** ⇒ ⇒ 任务失败。
    /// ⇒ ⇒ 这一格不给 ⇒ ⇒ 客户端只看到「下载中 → 突然完成」⇒ ⇒ 进度条在
    /// ⇒ ⇒ 末尾**卡住不动**（像死了）⇒ ⇒ ⇒ 所以它是**必报**的一格。
    Verifying,
    Completed,
    Failed,
    /// Set by `Puller::cancel` when the user stops a job through the
    /// management UI. Distinct from `Failed` so the UI can colour it
    /// grey and not as an error.
    Cancelled,
}

/// ⚠️ **失败的原因类别**（2026-12-17 追加要求三）—— 客户端要能**分辨**
/// ⇒ ⇒ 「空间不够」（提示清理磁盘／换位置）与「网络失败」「校验失败」
/// ⇒ ⇒ ⇒ 三者混成一个字符串 ⇒ ⇒ ⇒ 客户端只能显示同一句 ⇒ ⇒ ⇒ 用户
/// ⇒ ⇒ 不知道为什么失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    /// **空间不够**（下载前的判据）—— 需要多少／现在多少／缺多少都在报告里。
    InsufficientDiskSpace,
    /// 网络／上游不可达（HTTP 错误、连接失败）。
    Network,
    /// **校验不过**（sha256 对不上）—— 坏字节不许落盘。
    Verification,
    /// 全部候选源都探不通。
    SourceUnavailable,
    /// 别的（写盘失败、权限不足……）。
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JobId(pub Uuid);

impl Default for JobId {
    fn default() -> Self {
        Self::new()
    }
}

impl JobId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadJob {
    pub id: JobId,
    pub reference: String,
    pub engine: EngineType,
    pub status: JobStatus,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub current_file: String,
    pub error: Option<String>,
    pub dest_dir: PathBuf,
    /// 模型 id（裸 id）—— 客户端据此判「这一枚是不是我下的那个」。
    pub model_id: String,
    /// 客户端**要**的源（auto 或某个源 id）—— 回退后实际用的可能是另一个。
    pub source_requested: String,
    /// **实际用的源**（回退后可能是另一个）—— None ＝ 还没选出来。
    pub source_used: Option<String>,
    /// **为什么回退**（None ＝ 一次就成，没回退）。
    pub fallback_reason: Option<String>,
    /// 落盘的那一份文件清单（含摘要与是否校验过）。
    pub files: Vec<VerifiedFile>,
    /// **空间判定的报告**（下载前查的那一次：够／不够／缺多少）。
    pub space: Option<SpaceReport>,
    /// **失败的原因类别**（客户端据此分辨「空间不够」与「网络失败」…）。
    pub failure_kind: Option<FailureKind>,
}

/// 落盘的一份文件 —— **含摘要与校验结论**（2026-12-17「各自的 sha256」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedFile {
    /// 仓内相对路径。
    pub path: String,
    /// 落盘字节数。
    pub bytes: u64,
    /// 远端报来的 sha256（None ＝ 远端没给摘要 ⇒ ⇒ 这一份**没校验**）。
    pub sha256: Option<String>,
    /// 这一份**校验过没有**（false ＝ 远端没给摘要 ⇒ ⇒ 下完但不校验）。
    ///
    /// ⚠️ **不许把「没校验」报成「校验通过」** —— 那是把「不知道」说成
    /// 「知道了」⇒ ⇒ 客户端据此显示的绿勾就是假的。
    pub verified: bool,
}

impl DownloadJob {
    /// ⚠️ **百分比（0..=100）** —— 分母是**计划总量**（`total_bytes`）⇒ ⇒
    /// 算得出就给出，算不出就 `None`。
    ///
    /// ⚠️ **算不出时必须是 `None`，不许拿 `bytes_downloaded` 冒充**
    /// ⇒ ⇒ 界面显示「已收 X 字节」，**不显示假百分比**（假百分比比没有
    /// 更坏：它说「快好了」，其实才下了一个头）。
    pub fn percent(&self) -> Option<f64> {
        let total = self.total_bytes?;
        if total == 0 {
            return None;
        }
        Some(
            ((self.bytes_downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0),
        )
    }

    /// **已用时间（秒）** —— 从 started_at 到现在（终态则到 finished_at）。
    ///
    /// ⚠️ **跨端口径**：两端（Android/arm64 与 Windows/x64）都用**墙钟秒**
    /// ⇒ ⇒ 不用「单调时钟」⇒ ⇒ 客户端拿它做倒计时。
    pub fn elapsed_s(&self) -> f64 {
        let end = self.finished_at.unwrap_or_else(Utc::now);
        let ms = (end - self.started_at).num_milliseconds();
        if ms < 0 { 0.0 } else { ms as f64 / 1000.0 }
    }

    /// **平均速度（字节/秒）** —— 已下字节 ÷ 已用时间。
    ///
    /// ⚠️ **算不出就空**（不许报 0）—— 一个字节都没下、或已用时间为 0 ⇒ ⇒
    /// ⇒ 那一格是 null ⇒ ⇒ 客户端显示「刚起步」而不是「0 B/s」。
    pub fn speed_bps(&self) -> Option<u64> {
        let e = self.elapsed_s();
        if e <= 0.0 || self.bytes_downloaded == 0 {
            return None;
        }
        Some((self.bytes_downloaded as f64 / e) as u64)
    }

    /// **预计剩余（秒）** —— 剩下的字节 ÷ 平均速度。
    ///
    /// ⚠️ **总量未知 ⇒ ⇒ 没有剩余时间**（分母都没有 ⇒ ⇒ 别猜）。
    pub fn eta_s(&self) -> Option<f64> {
        if self.is_terminal() {
            return Some(0.0);
        }
        let total = self.total_bytes?;
        if total <= self.bytes_downloaded {
            return Some(0.0);
        }
        let speed = self.speed_bps()? as f64;
        if speed <= 0.0 {
            return None;
        }
        Some((total - self.bytes_downloaded) as f64 / speed)
    }

    /// **终态？** —— 排队／下载中／校验中**都不算**终态。
    pub fn is_terminal(&self) -> bool {
        !matches!(
            self.status,
            JobStatus::Pending | JobStatus::InProgress | JobStatus::Verifying
        )
    }

    /// **失败可以重试吗** —— 断点续传在那 ⇒ ⇒ 失败**可重试**（重试接着下，
    /// 不是从头再来）⇒ ⇒ 客户端据此给「重试」按钮而不是「从头下载」。
    pub fn retryable(&self) -> bool {
        matches!(self.status, JobStatus::Failed)
    }
}

#[cfg(test)]
mod tests {
    //! The wire-format strings here are the contract `handlers::pull_status`
    //! exposes to clients. Drift would break the `/v1/models/pull/{job_id}`
    //! response shape, so we lock the mapping against accidental
    //! refactors of `JobStatus`.

    use super::*;

    #[test]
    fn test_job_id_new_is_non_nil_and_unique() {
        let a = JobId::new();
        let b = JobId::new();
        assert_ne!(a.0, Uuid::nil(), "JobId::new() must not return nil UUID");
        assert_ne!(a, b, "two JobId::new() calls must produce distinct ids");
    }

    #[test]
    fn test_job_status_serde_to_wire_strings() {
        // The six wire strings that `handlers::pull_status` emits.
        for (variant, expected) in [
            (JobStatus::Pending, "\"pending\""),
            (JobStatus::InProgress, "\"in_progress\""),
            (JobStatus::Verifying, "\"verifying\""),
            (JobStatus::Completed, "\"completed\""),
            (JobStatus::Failed, "\"failed\""),
            (JobStatus::Cancelled, "\"cancelled\""),
        ] {
            let actual = serde_json::to_string(&variant).unwrap();
            assert_eq!(actual, expected, "JobStatus::{variant:?} wire format drift");
        }
    }

    #[test]
    fn test_job_status_serde_roundtrip() {
        for v in [
            JobStatus::Pending,
            JobStatus::InProgress,
            JobStatus::Verifying,
            JobStatus::Completed,
            JobStatus::Failed,
            JobStatus::Cancelled,
        ] {
            let s = serde_json::to_string(&v).unwrap();
            let back: JobStatus = serde_json::from_str(&s).unwrap();
            assert_eq!(v, back, "JobStatus round-trip failed for {v:?}");
        }
    }

    #[test]
    fn test_job_status_rejects_unknown_variant() {
        // An unknown enum tag must not silently deserialize — that would
        // produce a job that the wire-mapping in handlers.rs then has no
        // arm for, falling into the default-else branch (which doesn't
        // exist today, so a future addition is the risk).
        let bad = serde_json::json!("unknown");
        let result: Result<JobStatus, _> = serde_json::from_value(bad);
        assert!(result.is_err(), "unknown JobStatus variant must reject");
    }

    #[test]
    fn test_download_job_serde_includes_engine_and_status() {
        // Smoke test: the JSON shape must contain the keys handlers.rs
        // reads (job_id is a string, not the raw Uuid struct).
        let job = DownloadJob {
            id: JobId::new(),
            reference: "huggingface:Qwen/Qwen2.5-0.5B-Instruct".to_string(),
            engine: EngineType::Llm,
            status: JobStatus::InProgress,
            started_at: chrono::Utc::now(),
            finished_at: None,
            bytes_downloaded: 524_288_000,
            total_bytes: Some(1_024_000_000),
            current_file: "model.safetensors".to_string(),
            error: None,
            dest_dir: PathBuf::from("/tmp/models/llm/qwen2.5-0.5b"),
            model_id: "qwen2.5-0.5b".to_string(),
            source_requested: "auto".to_string(),
            source_used: Some("modelscope".to_string()),
            fallback_reason: None,
            files: Vec::new(),
            space: None,
            failure_kind: None,
        };
        let v: serde_json::Value = serde_json::to_value(&job).unwrap();
        assert_eq!(v["status"], "in_progress");
        assert_eq!(v["engine"], "llm");
        assert_eq!(v["reference"], "huggingface:Qwen/Qwen2.5-0.5B-Instruct");
        assert_eq!(v["bytes_downloaded"], 524_288_000);
        assert_eq!(v["total_bytes"], 1_024_000_000);
        assert!(v["id"].is_string(), "JobId must serialize as a string");
    }

    /// ⚠️ **百分比**（2026-12-05「下载要百分比」那一刀）—— 分母＝计划总量
    /// ⇒ ⇒ 算得出就给；**算不出必须是 None**（不许拿字节数冒充）。
    #[test]
    fn percent_is_computed_from_the_plan_total_or_is_none() {
        let mut job = DownloadJob {
            id: JobId::new(),
            reference: "modelscope:Qwen/Qwen3-0.6B".to_string(),
            engine: EngineType::Llm,
            status: JobStatus::InProgress,
            started_at: chrono::Utc::now(),
            finished_at: None,
            bytes_downloaded: 250,
            total_bytes: Some(1000),
            current_file: "model.safetensors".to_string(),
            error: None,
            dest_dir: PathBuf::from("/tmp/models/llm/qwen3"),
            model_id: "qwen3".to_string(),
            source_requested: "auto".to_string(),
            source_used: None,
            fallback_reason: None,
            files: Vec::new(),
            space: None,
            failure_kind: None,
        };
        assert_eq!(job.percent(), Some(25.0));

        // ⚠️ **总量未知 ⇒ ⇒ 没有百分比**（界面显示「已收字节」，不显示
        // 假百分比 —— 假百分比比没有更坏：它说「快好了」，其实才下了一个头）。
        job.total_bytes = None;
        assert_eq!(job.percent(), None);

        // ⚠️ **总量为 0 ⇒ ⇒ 也没有**（0/0 不是 0%）。
        job.total_bytes = Some(0);
        assert_eq!(job.percent(), None);

        // ⚠️ **不许越界**（脏数据不许把进度条画爆）。
        job.total_bytes = Some(1000);
        job.bytes_downloaded = 5000;
        assert_eq!(job.percent(), Some(100.0));
    }
}
