//! 运行时契约 · 第三件：**异步作业契约**。
//!
//! ## 为什么要有这一层
//!
//! 长耗时生成（图像／音乐／TTS）今天是**同步端点**：客户端发一条请求 ⇒ ⇒
//! 连接一直挂着 ⇒ ⇒ 十几秒到几分钟 ⇒ ⇒ 超时、断线、重试全都由**客户端**
//! 自己扛 ⇒ ⇒ 而且「服务端到底做没做」**没法查**（请求断了，作业也断了）。
//!
//! ## 契约
//!
//! **提交 → 查状态 → 取结果 → 取消／超时**，四步：
//!
//! | 步骤 | 端点 | 回包 |
//! |---|---|---|
//! | 提交 | `POST /v1/jobs` | **202** ＋ 作业 id（**幂等键**相同 ⇒ ⇒ 回**同一个** id） |
//! | 查状态 | `GET /v1/jobs/{id}` | 作业记录（状态／时间戳／结果／错误） |
//! | 取结果 | `GET /v1/jobs/{id}/result` | 结果（**没做完 ⇒ 409**，**不是**空 200） |
//! | 取消 | `DELETE /v1/jobs/{id}` | 取消掉（**已终态 ⇒ 409**） |
//!
//! ## 状态机
//!
//! `queued → running → succeeded | failed | cancelled | timed_out`
//!
//! ⚠️ **终态不可回退** —— 已完成的作业再取消 ⇒ ⇒ **409**，不许改写历史。
//!
//! ## 错误语义
//!
//! * `failed` —— 作业跑了但**做失败了**（错误带 `code`／`message`／`retryable`）。
//! * `timed_out` —— 作业**超时**（`deadline_ms` 到了）⇒ ⇒ 与 `failed` 是
//!   **两种不同的终态**（一个可重试、一个多半要改参数）。
//! * `cancelled` —— 人为取消 ⇒ ⇒ **不是错误**。
//!
//! ## 幂等
//!
//! 同一个（作业种类 ＋ 幂等键）⇒ ⇒ **只跑一次** ⇒ ⇒ 重复提交回**同一个**
//! 作业 id ⇒ ⇒ 客户端重试**不会**把显卡跑两遍。

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::residency::now_ms;

/// 作业的**种类**（长耗时生成的三条腿）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    /// 图像生成（对应同步端点 `/v1/images/generations`）。
    Image,
    /// 音乐生成（对应同步端点 `/v1/audio/music`）。
    Music,
    /// 语音合成（对应同步端点 `/v1/audio/speech`）。
    Speech,
}

impl JobKind {
    pub fn name(self) -> &'static str {
        match self {
            JobKind::Image => "image",
            JobKind::Music => "music",
            JobKind::Speech => "speech",
        }
    }

    /// 从线上的名字解析（不认识 ⇒ `None`）。
    pub fn from_wire(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "image" | "images" | "image_generation" => Some(JobKind::Image),
            "music" | "audio_music" => Some(JobKind::Music),
            "speech" | "tts" | "audio_speech" => Some(JobKind::Speech),
            _ => None,
        }
    }
}

/// 作业状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    /// 已提交，还没开始跑。
    Queued,
    /// 正在跑。
    Running,
    /// 跑完了，结果在。
    Succeeded,
    /// 跑了但失败了（错误在 `error`）。
    Failed,
    /// 人为取消（**不是错误**）。
    Cancelled,
    /// 超时（与 `failed` **是两种不同的终态**）。
    TimedOut,
}

impl JobState {
    pub fn name(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::Succeeded => "succeeded",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
            JobState::TimedOut => "timed_out",
        }
    }

    /// 是不是**终态**（终态不可回退）。
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            JobState::Succeeded | JobState::Failed | JobState::Cancelled | JobState::TimedOut
        )
    }
}

/// 作业的**错误**（三字段：code／message／retryable）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobError {
    /// 机器可读的错误码（例如 `model_not_available`）。
    pub code: String,
    /// 人读的一句话。
    pub message: String,
    /// **重试有没有可能成功**（参数错 ⇒ false；超时 ⇒ true）。
    pub retryable: bool,
}

/// 一次**不合法的状态转移**。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobTransitionError {
    /// 没有这个作业。
    NotFound,
    /// 状态机不许这么走（例如「已成功 → 取消」）。
    IllegalTransition {
        from: JobState,
        to: JobState,
    },
}

/// 一个作业的**记录**。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobRecord {
    /// 作业 id（uuid 形态的字符串）。
    pub id: String,
    pub kind: JobKind,
    pub state: JobState,
    /// 提交时刻（毫秒）。
    pub created_at_ms: u64,
    /// 开跑时刻（毫秒）。
    pub started_at_ms: Option<u64>,
    /// 收尾时刻（毫秒）。
    pub finished_at_ms: Option<u64>,
    /// 超时口径：**从提交起**多少毫秒算超时（`None` ＝ 不超时）。
    pub deadline_ms: Option<u64>,
    /// 幂等键（没给 ⇒ `None`）。
    pub idempotency_key: Option<String>,
    /// 原始请求（回显用）。
    pub request: serde_json::Value,
    /// 结果（只有 `succeeded` 才有）。
    pub result: Option<serde_json::Value>,
    /// 错误（只有 `failed` 才有）。
    pub error: Option<JobError>,
    /// 跑了几次（正常是 1；重试会涨）。
    pub attempts: u32,
}

/// **作业表**（进程级）。
///
/// ⚠️ **它是进程级的** —— 进程退出，作业表就没了 ⇒ ⇒ 这是**在跑的作业**的
/// 账，不是**跨重启**的持久队列（跨重启那件事归下载任务表，`src/models/jobs_store.rs`）。
#[derive(Debug, Default)]
pub struct JobStore {
    inner: Mutex<JobInner>,
}

#[derive(Debug, Default)]
struct JobInner {
    jobs: HashMap<String, JobRecord>,
    /// （种类，幂等键）⇒ ⇒ 作业 id（幂等查重用）。
    by_key: HashMap<(JobKind, String), String>,
}

impl JobStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 提交一个作业。
    ///
    /// 返回 **（作业记录，是否新建）**：幂等键命中已有作业时 ⇒ ⇒ **回同一个
    /// 作业**（`created == false`）⇒ ⇒ 客户端重试**不会**把活儿跑两遍。
    pub fn submit(
        &self,
        kind: JobKind,
        request: serde_json::Value,
        idempotency_key: Option<String>,
        timeout_ms: Option<u64>,
    ) -> (JobRecord, bool) {
        let mut inner = self.locked();
        // ⚠️ **幂等键命中 ⇒ ⇒ 原样回那一条**（不许新建、不许重置状态／时间戳）
        // ⇒ ⇒ 客户端重试**不会**把显卡跑两遍。
        if let Some(key) = idempotency_key.as_ref() {
            let hit = inner
                .by_key
                .get(&(kind, key.clone()))
                .and_then(|existing_id| inner.jobs.get(existing_id))
                .cloned();
            if let Some(record) = hit {
                return (record, false);
            }
        }
        let id = uuid::Uuid::new_v4().to_string();
        let record = JobRecord {
            id: id.clone(),
            kind,
            state: JobState::Queued,
            created_at_ms: now_ms(),
            started_at_ms: None,
            finished_at_ms: None,
            // ⚠️ `timeout_ms` 是**时长**（从提交起算多少毫秒算超时）⇒ ⇒ 落进
            // 记录的是 `deadline_ms`；`None` ＝ **不超时**。
            deadline_ms: timeout_ms,
            idempotency_key: idempotency_key.clone(),
            request,
            result: None,
            error: None,
            attempts: 0,
        };
        inner.jobs.insert(id.clone(), record.clone());
        // 幂等索引在**作业创建时**建立 ⇒ ⇒ 后面同键提交才会命中。
        if let Some(key) = idempotency_key {
            inner.by_key.insert((kind, key), id);
        }
        (record, true)
    }

    /// 查一个作业。
    pub fn get(&self, id: &str) -> Option<JobRecord> {
        self.locked().jobs.get(id).cloned()
    }

    /// 列全部作业（按提交时刻排序 ⇒ ⇒ 读数面稳定）。
    pub fn list(&self) -> Vec<JobRecord> {
        let inner = self.locked();
        let mut all: Vec<JobRecord> = inner.jobs.values().cloned().collect();
        // ⚠️ 同毫秒的按 **id** 裁决 ⇒ ⇒ 排序**稳定可复现**（读数面能逐条比对）。
        all.sort_by(|a, b| {
            a.created_at_ms
                .cmp(&b.created_at_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        all
    }

    /// `queued → running`（记 `started_at_ms`，`attempts` +1）。
    ///
    /// ⚠️ **从 `running` 再来一次是非法转移**（**不是**幂等成功）⇒ ⇒ 状态机
    /// 不许把重复的「开跑」当没事 ⇒ ⇒ 调用方自己判。
    pub fn mark_running(&self, id: &str) -> Result<JobRecord, JobTransitionError> {
        self.transition(
            id,
            JobState::Running,
            &[JobState::Queued],
            |record| {
                record.started_at_ms = Some(now_ms());
                record.attempts = record.attempts.saturating_add(1);
            },
        )
    }

    /// `running → succeeded`（带上结果）。
    pub fn mark_succeeded(
        &self,
        id: &str,
        result: serde_json::Value,
    ) -> Result<JobRecord, JobTransitionError> {
        self.transition(id, JobState::Succeeded, &[JobState::Running], |record| {
            record.result = Some(result);
            record.finished_at_ms = Some(now_ms());
        })
    }

    /// `running → failed`（带上错误）。
    pub fn mark_failed(&self, id: &str, error: JobError) -> Result<JobRecord, JobTransitionError> {
        self.transition(id, JobState::Failed, &[JobState::Running], |record| {
            record.error = Some(error);
            record.finished_at_ms = Some(now_ms());
        })
    }

    /// `queued|running → cancelled`（**终态不许再取消** ⇒ ⇒ 409）。
    ///
    /// ⚠️ **取消不是错误** ⇒ ⇒ `error` 留 `None`（不许把取消写成 failed）。
    pub fn mark_cancelled(&self, id: &str) -> Result<JobRecord, JobTransitionError> {
        self.transition(
            id,
            JobState::Cancelled,
            &[JobState::Queued, JobState::Running],
            |record| {
                record.finished_at_ms = Some(now_ms());
            },
        )
    }

    /// `queued|running → timed_out`（**与 failed 是两种终态**）。
    ///
    /// ⚠️ 超时**不是失败** ⇒ ⇒ `error` 留 `None`（超时多半要改参数，不是跑崩了）。
    pub fn mark_timed_out(&self, id: &str) -> Result<JobRecord, JobTransitionError> {
        self.transition(
            id,
            JobState::TimedOut,
            &[JobState::Queued, JobState::Running],
            |record| {
                record.finished_at_ms = Some(now_ms());
            },
        )
    }

    /// **超时判定**：作业还没跑完，而**截止时刻**已经过了 ⇒ ⇒ 判 `timed_out`。
    ///
    /// ⚠️ 只有**没跑完**的作业才可能被判超时；已终态的作业**原样返回**。
    ///
    /// 截止时刻 ＝ `created_at_ms + deadline_ms`（**从提交起**算）；`deadline_ms`
    /// ＝ `None` ⇒ ⇒ **永不超时**。
    ///
    /// ⚠️ 判定时刻是**传进来的** `now_ms`（不取墙上钟）⇒ ⇒ 读数面可复现；
    /// 判超时写下的 `finished_at_ms` 就是这个判定时刻。
    pub fn expire(&self, id: &str, now_ms: u64) -> Result<JobRecord, JobTransitionError> {
        let mut inner = self.locked();
        let record = inner
            .jobs
            .get_mut(id)
            .ok_or(JobTransitionError::NotFound)?;
        // 已终态 ⇒ ⇒ 原样返回（**一个字都不改**）。
        if record.state.is_terminal() {
            return Ok(record.clone());
        }
        // 没有超时口径 ⇒ ⇒ 原样返回（永不超时）。
        let Some(deadline_ms) = record.deadline_ms else {
            return Ok(record.clone());
        };
        let due_at_ms = record.created_at_ms.saturating_add(deadline_ms);
        // 还没到截止时刻 ⇒ ⇒ 原样返回（状态不变）。
        if now_ms < due_at_ms {
            return Ok(record.clone());
        }
        record.state = JobState::TimedOut;
        record.finished_at_ms = Some(now_ms);
        Ok(record.clone())
    }

    // ───────────────────────── 内部：锁与转移守卫 ─────────────────────────

    /// 取锁。
    ///
    /// ⚠️ **毒化的锁不许让整个服务崩掉** ⇒ ⇒ 把里边的数据取回来继续用。
    fn locked(&self) -> std::sync::MutexGuard<'_, JobInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 一次状态转移的**守卫**：起点不在 `allowed_from` 里 ⇒ ⇒ 非法转移。
    ///
    /// ⚠️ 非法转移 ⇒ ⇒ **记录一个字都不许改**（不许改写历史）。
    fn transition(
        &self,
        id: &str,
        to: JobState,
        allowed_from: &[JobState],
        apply: impl FnOnce(&mut JobRecord),
    ) -> Result<JobRecord, JobTransitionError> {
        let mut inner = self.locked();
        let record = inner
            .jobs
            .get_mut(id)
            .ok_or(JobTransitionError::NotFound)?;
        if !allowed_from.contains(&record.state) {
            return Err(JobTransitionError::IllegalTransition {
                from: record.state,
                to,
            });
        }
        record.state = to;
        apply(record);
        Ok(record.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    /// 造一条**指定 id 与提交时刻**的记录（直接塞进表里）。
    ///
    /// ⚠️ 只在测试里用 ⇒ ⇒ 能把「同毫秒」这种真机上难复现的排序情形做出来。
    fn insert_raw(store: &JobStore, id: &str, created_at_ms: u64) -> JobRecord {
        let record = JobRecord {
            id: id.to_string(),
            kind: JobKind::Image,
            state: JobState::Queued,
            created_at_ms,
            started_at_ms: None,
            finished_at_ms: None,
            deadline_ms: None,
            idempotency_key: None,
            request: json!({}),
            result: None,
            error: None,
            attempts: 0,
        };
        store
            .inner
            .lock()
            .unwrap()
            .jobs
            .insert(id.to_string(), record.clone());
        record
    }

    /// 一个**失败**用的错误（三个字段齐全）。
    fn sample_error() -> JobError {
        JobError {
            code: "model_not_available".to_string(),
            message: "no model for this request".to_string(),
            retryable: false,
        }
    }

    #[test]
    fn a_submitted_job_starts_queued_with_no_timestamps() {
        let store = JobStore::new();
        let (record, created) = store.submit(JobKind::Image, json!({"prompt": "cat"}), None, None);
        assert!(created);
        assert_eq!(record.state, JobState::Queued);
        assert_eq!(record.attempts, 0);
        assert!(record.created_at_ms > 0);
        // 还没开跑、还没收尾 ⇒ ⇒ 两个时间戳都该是空的。
        assert!(record.started_at_ms.is_none());
        assert!(record.finished_at_ms.is_none());
        assert!(record.result.is_none());
        assert!(record.error.is_none());
        assert!(record.deadline_ms.is_none());
        assert!(!record.id.is_empty());
    }

    #[test]
    fn a_job_runs_through_to_succeeded() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Music, json!({}), None, None);
        let running = store.mark_running(&record.id).unwrap();
        assert_eq!(running.state, JobState::Running);
        assert_eq!(running.attempts, 1);
        assert!(running.started_at_ms.is_some());
        assert!(running.finished_at_ms.is_none());

        let done = store.mark_succeeded(&record.id, json!({"audio": "wav"})).unwrap();
        assert_eq!(done.state, JobState::Succeeded);
        assert!(done.result.is_some());
        // 成功**不是失败** ⇒ ⇒ 错误位留空。
        assert!(done.error.is_none());
        assert!(done.finished_at_ms.is_some());
        assert_eq!(done.attempts, 1);
        assert_eq!(done.started_at_ms, running.started_at_ms);
    }

    #[test]
    fn a_running_job_can_fail_and_keeps_the_error() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Speech, json!({}), None, None);
        store.mark_running(&record.id).unwrap();
        let error = sample_error();
        let failed = store.mark_failed(&record.id, error.clone()).unwrap();
        assert_eq!(failed.state, JobState::Failed);
        assert_eq!(failed.error, Some(error));
        // 失败**没有结果** ⇒ ⇒ 结果位留空。
        assert!(failed.result.is_none());
        assert!(failed.finished_at_ms.is_some());
    }

    #[test]
    fn a_queued_job_can_be_cancelled() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, None);
        let cancelled = store.mark_cancelled(&record.id).unwrap();
        assert_eq!(cancelled.state, JobState::Cancelled);
        // ⚠️ **取消不是错误** ⇒ ⇒ 错误位留空。
        assert!(cancelled.error.is_none());
        assert!(cancelled.finished_at_ms.is_some());
        assert!(cancelled.started_at_ms.is_none());
        assert_eq!(cancelled.attempts, 0);
    }

    #[test]
    fn a_running_job_can_be_cancelled() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, None);
        store.mark_running(&record.id).unwrap();
        let cancelled = store.mark_cancelled(&record.id).unwrap();
        assert_eq!(cancelled.state, JobState::Cancelled);
        assert!(cancelled.error.is_none());
        assert!(cancelled.finished_at_ms.is_some());
        assert!(cancelled.started_at_ms.is_some());
    }

    #[test]
    fn a_running_job_times_out_which_is_not_a_failure() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, None);
        store.mark_running(&record.id).unwrap();
        let timed = store.mark_timed_out(&record.id).unwrap();
        assert_eq!(timed.state, JobState::TimedOut);
        // ⚠️ **超时与失败是两种不同的终态** ⇒ ⇒ 不许混成一个。
        assert_ne!(timed.state, JobState::Failed);
        assert!(timed.error.is_none());
        assert!(timed.finished_at_ms.is_some());
    }

    #[test]
    fn a_terminal_job_cannot_be_rolled_back() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, None);
        store.mark_running(&record.id).unwrap();
        let done = store.mark_succeeded(&record.id, json!({"image": "png"})).unwrap();

        let err = store.mark_cancelled(&record.id).unwrap_err();
        assert_eq!(
            err,
            JobTransitionError::IllegalTransition {
                from: JobState::Succeeded,
                to: JobState::Cancelled,
            }
        );
        // ⚠️ 非法转移**一个字都不许改**（不许改写历史）。
        let after = store.get(&record.id).unwrap();
        assert_eq!(after.state, JobState::Succeeded);
        assert!(after.result.is_some());
        assert_eq!(after.finished_at_ms, done.finished_at_ms);
        assert_eq!(after.attempts, 1);
    }

    #[test]
    fn mark_running_twice_is_illegal() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, None);
        store.mark_running(&record.id).unwrap();
        // ⚠️ 从 `running` 再「开跑」**不是**幂等成功 ⇒ ⇒ 非法转移。
        let err = store.mark_running(&record.id).unwrap_err();
        assert_eq!(
            err,
            JobTransitionError::IllegalTransition {
                from: JobState::Running,
                to: JobState::Running,
            }
        );
        // 重复开跑不许把 `attempts` 涨成 2。
        assert_eq!(store.get(&record.id).unwrap().attempts, 1);
    }

    #[test]
    fn every_mark_on_an_unknown_id_is_not_found() {
        let store = JobStore::new();
        assert_eq!(
            store.mark_running("nope").unwrap_err(),
            JobTransitionError::NotFound
        );
        assert_eq!(
            store.mark_succeeded("nope", json!({})).unwrap_err(),
            JobTransitionError::NotFound
        );
        assert_eq!(
            store.mark_failed("nope", sample_error()).unwrap_err(),
            JobTransitionError::NotFound
        );
        assert_eq!(
            store.mark_cancelled("nope").unwrap_err(),
            JobTransitionError::NotFound
        );
        assert_eq!(
            store.mark_timed_out("nope").unwrap_err(),
            JobTransitionError::NotFound
        );
        assert!(store.get("nope").is_none());
    }

    #[test]
    fn a_queued_job_cannot_jump_straight_to_succeeded_or_failed() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, None);
        // ⚠️ `queued` 只能走向 `running`（或被取消／超时）⇒ ⇒ 直���成功／失败都非法。
        assert_eq!(
            store.mark_succeeded(&record.id, json!({})).unwrap_err(),
            JobTransitionError::IllegalTransition {
                from: JobState::Queued,
                to: JobState::Succeeded,
            }
        );
        assert_eq!(
            store.mark_failed(&record.id, sample_error()).unwrap_err(),
            JobTransitionError::IllegalTransition {
                from: JobState::Queued,
                to: JobState::Failed,
            }
        );
        assert_eq!(store.get(&record.id).unwrap().state, JobState::Queued);
    }

    #[test]
    fn the_same_idempotency_key_returns_the_same_job() {
        let store = JobStore::new();
        let (first, created_first) =
            store.submit(JobKind::Image, json!({"n": 1}), Some("k-1".to_string()), None);
        let (second, created_second) =
            store.submit(JobKind::Image, json!({"n": 2}), Some("k-1".to_string()), None);
        assert!(created_first);
        assert!(!created_second);
        assert_eq!(first.id, second.id);
        // ⚠️ 同一个键 ⇒ ⇒ **只跑一次** ⇒ ⇒ 表里只有一条作业。
        assert_eq!(store.list().len(), 1);
    }

    #[test]
    fn a_repeat_submit_does_not_reset_a_finished_job() {
        let store = JobStore::new();
        let (first, _) = store.submit(
            JobKind::Music,
            json!({}),
            Some("k-2".to_string()),
            Some(5_000),
        );
        store.mark_running(&first.id).unwrap();
        let done = store.mark_succeeded(&first.id, json!({"audio": 1})).unwrap();

        let (again, created) = store.submit(
            JobKind::Music,
            json!({}),
            Some("k-2".to_string()),
            Some(5_000),
        );
        assert!(!created);
        assert_eq!(again.id, done.id);
        // ⚠️ 重试**不许**把已跑完的作业打回 queued（不许重置状态／时间戳）。
        assert_eq!(again.state, JobState::Succeeded);
        assert!(again.result.is_some());
        assert_eq!(again.finished_at_ms, done.finished_at_ms);
        assert_eq!(again.attempts, 1);
    }

    #[test]
    fn without_an_idempotency_key_every_submit_creates_a_new_job() {
        let store = JobStore::new();
        let (first, created_first) = store.submit(JobKind::Image, json!({}), None, None);
        let (second, created_second) = store.submit(JobKind::Image, json!({}), None, None);
        assert!(created_first);
        assert!(created_second);
        assert_ne!(first.id, second.id);
        assert_eq!(store.list().len(), 2);
    }

    #[test]
    fn an_idempotency_key_is_scoped_to_its_kind() {
        let store = JobStore::new();
        let (image, image_created) =
            store.submit(JobKind::Image, json!({}), Some("same".to_string()), None);
        let (music, music_created) =
            store.submit(JobKind::Music, json!({}), Some("same".to_string()), None);
        // ⚠️ 幂等键的作用域是**种类** ⇒ ⇒ 同一个键在不同种类上是两个作业。
        assert!(image_created);
        assert!(music_created);
        assert_ne!(image.id, music.id);
        assert_eq!(store.list().len(), 2);
    }

    #[test]
    fn the_request_and_the_idempotency_key_are_stored_verbatim() {
        let store = JobStore::new();
        let request = json!({"prompt": "a cat", "n": 2});
        let (record, _) = store.submit(
            JobKind::Image,
            request.clone(),
            Some("key-42".to_string()),
            Some(3_000),
        );
        assert_eq!(record.request, request);
        assert_eq!(record.idempotency_key, Some("key-42".to_string()));
        assert_eq!(record.deadline_ms, Some(3_000));
        assert_eq!(record.kind, JobKind::Image);
        assert_eq!(store.get(&record.id).unwrap().request, request);
    }

    #[test]
    fn expire_marks_an_overdue_job_as_timed_out() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, Some(1_000));
        let created_at_ms = record.created_at_ms;
        store.mark_running(&record.id).unwrap();

        // 还没到截止时刻 ⇒ ⇒ 原样返回（状态不变）。
        let before = store.expire(&record.id, created_at_ms + 999).unwrap();
        assert_eq!(before.state, JobState::Running);
        assert!(before.finished_at_ms.is_none());

        // 到截止时刻 ⇒ ⇒ 判超时。
        let expired = store.expire(&record.id, created_at_ms + 1_000).unwrap();
        assert_eq!(expired.state, JobState::TimedOut);
        assert_ne!(expired.state, JobState::Failed);
        assert!(expired.error.is_none());
        assert_eq!(expired.finished_at_ms, Some(created_at_ms + 1_000));
    }

    #[test]
    fn expire_never_touches_a_queued_job_before_its_deadline() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, Some(10_000));
        let after = store.expire(&record.id, record.created_at_ms).unwrap();
        assert_eq!(after.state, JobState::Queued);
        assert!(after.finished_at_ms.is_none());
    }

    #[test]
    fn expire_leaves_terminal_jobs_alone() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, Some(10));
        store.mark_running(&record.id).unwrap();
        let done = store.mark_succeeded(&record.id, json!({"image": 1})).unwrap();
        let after = store
            .expire(&record.id, record.created_at_ms + 100_000)
            .unwrap();
        // ⚠️ 已终态 ⇒ ⇒ 原样返回（不许被改写成超时）。
        assert_eq!(after.state, JobState::Succeeded);
        assert!(after.result.is_some());
        assert_eq!(after.finished_at_ms, done.finished_at_ms);
    }

    #[test]
    fn a_job_without_a_deadline_never_expires() {
        let store = JobStore::new();
        let (record, _) = store.submit(JobKind::Image, json!({}), None, None);
        store.mark_running(&record.id).unwrap();
        let after = store
            .expire(&record.id, record.created_at_ms + 100_000_000)
            .unwrap();
        assert_eq!(after.state, JobState::Running);
        assert!(after.finished_at_ms.is_none());
    }

    #[test]
    fn expire_on_an_unknown_id_is_not_found() {
        let store = JobStore::new();
        assert_eq!(
            store.expire("nope", 0).unwrap_err(),
            JobTransitionError::NotFound
        );
    }

    #[test]
    fn list_sorts_by_creation_time_and_breaks_ties_by_id() {
        let store = JobStore::new();
        // 三条**同毫秒**的记录 ⇒ ⇒ 排序必须按 id 裁决（稳定、可复现）。
        insert_raw(&store, "c-job", 1_000);
        insert_raw(&store, "a-job", 1_000);
        insert_raw(&store, "b-job", 1_000);
        let later = insert_raw(&store, "z-job", 2_000);
        let ids: Vec<String> = store.list().into_iter().map(|r| r.id).collect();
        assert_eq!(
            ids,
            vec![
                "a-job".to_string(),
                "b-job".to_string(),
                "c-job".to_string(),
                later.id
            ]
        );
    }

    #[test]
    fn list_of_an_empty_store_is_empty() {
        let store = JobStore::new();
        assert!(store.list().is_empty());
    }

    #[test]
    fn kinds_and_states_map_to_their_wire_names() {
        assert_eq!(JobKind::from_wire("image"), Some(JobKind::Image));
        assert_eq!(JobKind::from_wire("music"), Some(JobKind::Music));
        assert_eq!(JobKind::from_wire("speech"), Some(JobKind::Speech));
        assert_eq!(JobKind::from_wire("nonsense"), None);
        assert_eq!(JobKind::Image.name(), "image");
        assert_eq!(JobKind::Music.name(), "music");
        assert_eq!(JobKind::Speech.name(), "speech");

        assert_eq!(JobState::Queued.name(), "queued");
        assert_eq!(JobState::Running.name(), "running");
        assert_eq!(JobState::Succeeded.name(), "succeeded");
        assert_eq!(JobState::Failed.name(), "failed");
        assert_eq!(JobState::Cancelled.name(), "cancelled");
        assert_eq!(JobState::TimedOut.name(), "timed_out");

        // 终态只有四个 ⇒ ⇒ 不可回退的就是这四个。
        assert!(!JobState::Queued.is_terminal());
        assert!(!JobState::Running.is_terminal());
        assert!(JobState::Succeeded.is_terminal());
        assert!(JobState::Failed.is_terminal());
        assert!(JobState::Cancelled.is_terminal());
        assert!(JobState::TimedOut.is_terminal());
    }
}
