use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use tokio::sync::mpsc;

use super::job::{DownloadJob, JobId, JobStatus};
use super::jobs_store::{JobsStore, PendingJob};
use super::registry::EngineType;
use super::source::{DownloadCtl, SourceRegistry};

#[derive(Debug, Clone)]
pub struct PullRequest {
    pub reference: String,
    pub engine: EngineType,
    pub id: String,
    pub revision: Option<String>,
    pub dest_dir: PathBuf,
    /// If set, the puller uses this source id from the
    /// `SourceRegistry` instead of parsing the `reference` prefix.
    /// Per-model / per-engine source overrides from
    /// `NeuronConfig` flow through this field.
    pub source_override: Option<String>,
}

pub struct Puller {
    sources: Arc<SourceRegistry>,
    jobs: Arc<Mutex<HashMap<JobId, DownloadJob>>>,
    /// ⚠️ **每个在跑任务一面取消旗**（2026-12-03「取消是装样子的」那一刀）
    /// —— `cancel()` 竖旗 ⇒ 下载循环（分块处 ＋ 文件间隙）看着它真停。
    /// 任务收尾时摘除。任务入表**先于** spawn ⇒ 取消路径永远找得到旗。
    cancel_flags: Arc<Mutex<HashMap<JobId, DownloadCtl>>>,
    /// ⚠️ **未完成任务表**（2026-12-05「后台下载／断点续传」那一刀）——
    /// 落盘 ⇒ ⇒ 大脑重启后能把没下完的**续跑**（`.part` 还在 ⇒ ⇒ 从
    /// 断点接着下）⇒ ⇒ 「杀掉 App 再打开，下载自己继续」成立。
    store: JobsStore,
    /// 在飞任务 ⇒ 续跑所需的最少信息（`.part` 之外的另一半）。
    pending: Arc<Mutex<HashMap<JobId, PendingJob>>>,
}

impl Puller {
    pub fn new(sources: SourceRegistry) -> Self {
        Self::with_store(sources, JobsStore::new(None))
    }

    /// 带任务表的 Puller —— 生产路径用它（表落在模型库根）。
    pub fn with_store(sources: SourceRegistry, store: JobsStore) -> Self {
        Self {
            sources: Arc::new(sources),
            jobs: Arc::new(Mutex::new(HashMap::new())),
            cancel_flags: Arc::new(Mutex::new(HashMap::new())),
            store,
            pending: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 发起一次下载 —— **同步**（真正的动作是 spawn 一个后台任务 ⇒ ⇒
    /// 「后台下载」这一格在**服务端**本来就成立：请求返回时下载还在跑）。
    ///
    /// ⚠️ **同步入口是给「启动续跑」用的** —— 大脑启动那一刻要把表里的
    /// 未完成任务**重新拉起来**，那会儿没有 `.await` 的位置
    /// （`ServerState::new` 是同步的）⇒ ⇒ 入口分两层：同步的
    /// [`Self::start`] ＋ 异步外壳 [`Self::pull`]（既有调用点不变）。
    pub fn start(&self, req: PullRequest) -> Result<JobId, String> {
        let (source, parsed) = if let Some(src_id) = &req.source_override {
            let s = self
                .sources
                .get(src_id)
                .ok_or_else(|| format!("source not registered: {src_id}"))?;
            // Strip any leading "<other-source>:" prefix from the
            // reference so the override source gets a clean ref
            // (e.g. "huggingface:openbmb/X" → "openbmb/X" when the
            // user has chosen modelscope).
            let clean_ref = if let Some((prefix, rest)) = req.reference.split_once(':') {
                if prefix != *src_id {
                    rest
                } else {
                    &req.reference
                }
            } else {
                &req.reference
            };
            let parsed = s.parse_reference(clean_ref)?;
            (s, parsed)
        } else {
            self.sources.parse_reference(&req.reference)?
        };

        let id = JobId::new();
        let job = DownloadJob {
            id,
            reference: req.reference.clone(),
            engine: req.engine,
            status: JobStatus::Pending,
            started_at: Utc::now(),
            finished_at: None,
            bytes_downloaded: 0,
            total_bytes: None,
            current_file: String::new(),
            error: None,
            dest_dir: req.dest_dir.clone(),
        };
        self.jobs.lock().unwrap().insert(id, job);

        // ⚠️ **任务入表（落盘）** —— 未完成的任务必须活过进程 ⇒ ⇒ 这张
        // 表是大脑重启后「自己续跑」的唯一凭据。
        self.pending.lock().unwrap().insert(
            id,
            PendingJob {
                reference: req.reference.clone(),
                engine: req.engine,
                id: req.id.clone(),
                revision: req.revision.clone(),
                dest_dir: req.dest_dir.clone(),
                source_override: req.source_override.clone(),
            },
        );
        self.persist_pending();

        // ⚠️ **旗先入表再 spawn** —— 取消路径（`cancel`）与下载循环
        // 共用这一面旗；收尾时摘除。
        let cancel = DownloadCtl::new();
        self.cancel_flags.lock().unwrap().insert(id, cancel.clone());

        let jobs = self.jobs.clone();
        let cancel_flags = self.cancel_flags.clone();
        let pending = self.pending.clone();
        let store = self.store.clone();
        let id_for_task = id;
        let dest_dir = req.dest_dir.clone();
        // ⚠️ **引擎要哪套权重格式**（拉的时候只留那套）—— 见
        // `preferred_weight_extensions`。
        let preferred_weights = crate::models::source::preferred_weight_extensions(req.engine);

        tokio::spawn(async move {
            if let Some(j) = jobs.lock().unwrap().get_mut(&id_for_task) {
                j.status = JobStatus::InProgress;
            }

            let (tx, mut rx) = mpsc::unbounded_channel::<super::source::DownloadProgress>();

            let jobs_progress = jobs.clone();
            let id_progress = id_for_task;
            tokio::spawn(async move {
                while let Some(p) = rx.recv().await {
                    if let Some(j) = jobs_progress.lock().unwrap().get_mut(&id_progress) {
                        // ⚠️ **总量不许被「不知道」覆盖** —— 计划层算出的
                        // 总量是权威（**百分数的分母**）⇒ ⇒ 一旦知道就别
                        // 再丢（此前 `total_bytes: None` 会把已知总量抹掉
                        // ⇒ ⇒ 百分比忽有忽无）。
                        if p.total_bytes.is_some() {
                            j.total_bytes = p.total_bytes;
                        }
                        // ⚠️ **分子不许回退** —— 续传时进度从断点接着长
                        // ⇒ ⇒ 界面上百分比不会倒退。
                        j.bytes_downloaded = j.bytes_downloaded.max(p.bytes_downloaded);
                        j.current_file = p.current_file;
                    }
                }
            });

            // ⚠️ **只拉这个引擎要的那套权重**（见 `filter_weight_files`）⇒ ⇒
            // 同一个仓里的 pytorch/tf/flax 替代格式不被拖下来
            // （真机读数：设备上原本在拖 85 MB 的 msgpack）。
            let result = source
                .download_filtered(&parsed, &dest_dir, tx, preferred_weights, cancel)
                .await;

            // Stage cleanup state in locals — touching `jobs`
            // across an `.await` would hold the std::sync::Mutex
            // guard across the await point and break `Send`.
            let (new_status, new_error) = match result {
                Ok(()) => (JobStatus::Completed, None),
                Err(e) => (JobStatus::Failed, Some(e)),
            };

            // ⚠️ 失败**不删**落盘现场 —— 与 cancel 同一条纪律。断点
            // （整文件跳过 ＋ Range 续传）都靠「盘上还留着上一次的
            // 进度」才成立；此前失败整目录 `remove_dir_all` ⇒ 每一次
            // 重试都从字节 0 重新开始 ⇒ 不稳定链路上大模型永远下不完。
            // 半成品目录对 registry 无害：半截文件永远以 `<最终名>.part`
            // 落盘（见 `resumable`），扫描面跳过 `.part` ⇒ 残缺目录
            // 不会被当成已下载模型展示成绿色。

            // ⚠️⚠️ **取消不许被终态覆盖** —— 此前这里无条件写回
            // Completed／Failed ⇒ 用户按了取消、后台把仓拉完，
            // `Cancelled` 被改成 `Completed` ⇒ 客户端看到 isDone ⇒
            // 元数据＋引擎注册照落 ⇒ 「取消后模型被识别」。现在：
            // 旗已竖（或状态已是 Cancelled）⇒ 终态**保持** Cancelled。
            {
                let mut jobs = jobs.lock().unwrap();
                match jobs.get_mut(&id_for_task) {
                    // 这一格在锁内同步完成（无 `.await`）⇒ 不破 `Send`。
                    Some(j) if j.status == JobStatus::Cancelled => {}
                    Some(j) => {
                        j.finished_at = Some(Utc::now());
                        j.status = new_status;
                        j.error = new_error;
                    }
                    None => {}
                }
            }
            // 收尾摘旗（在 jobs 锁外，锁序固定 jobs → flags）。
            cancel_flags.lock().unwrap().remove(&id_for_task);
            // ⚠️ **任务出表** —— 终态（完成／失败／取消）⇒ ⇒ 不该被
            // 「启动续跑」复活（否则「取消」在跨重启这一格又是装样子的）。
            pending.lock().unwrap().remove(&id_for_task);
            Self::persist_pending_map(&pending, &store);
        });

        Ok(id)
    }

    /// 既有调用点的异步外壳（语义与 [`Self::start`] 相同）。
    pub async fn pull(&self, req: PullRequest) -> Result<JobId, String> {
        self.start(req)
    }

    /// 把「未完成任务」写盘 —— **同步**（表很小；写不动只出声，不炸下载）。
    fn persist_pending_map(
        pending: &Arc<Mutex<HashMap<JobId, PendingJob>>>,
        store: &JobsStore,
    ) {
        let jobs: Vec<PendingJob> = pending.lock().unwrap().values().cloned().collect();
        if let Err(e) = store.save(&jobs) {
            eprintln!("[neuron] pull jobs table write failed: {e}");
        }
    }

    /// 自己这一份（`&self`）的写盘入口。
    fn persist_pending(&self) {
        Self::persist_pending_map(&self.pending, &self.store);
    }

    /// ⚠️⚠️ **启动续跑** —— 大脑一启动就把表里**未完成**的任务重新拉起来
    /// ⇒ ⇒ 「App 被杀掉 ⇒ 重开后下载自己继续」成立（字节从断点接着下，
    /// 因为 `.part` 还在盘上）。
    ///
    /// ⚠️ **取消过的任务不在表里** ⇒ ⇒ 不会自己复活。
    /// ⚠️ **没有 tokio 运行时 ⇒ ⇒ 跳过**（spawn 需要运行时）⇒ ⇒ 绝不 panic。
    pub fn resume_pending(&self) -> usize {
        let pending = self.store.load();
        if pending.is_empty() {
            return 0;
        }
        if tokio::runtime::Handle::try_current().is_err() {
            eprintln!(
                "[neuron] no tokio runtime ⇒ ⇒ unfinished download jobs are not resumed this round"
            );
            return 0;
        }
        let mut resumed = 0usize;
        for rec in pending {
            let req = PullRequest {
                reference: rec.reference.clone(),
                engine: rec.engine,
                id: rec.id.clone(),
                revision: rec.revision.clone(),
                dest_dir: rec.dest_dir.clone(),
                source_override: rec.source_override.clone(),
            };
            match self.start(req) {
                Ok(_) => resumed += 1,
                Err(e) => eprintln!(
                    "[neuron] resume pending pull failed ({}): {e}",
                    rec.reference
                ),
            }
        }
        eprintln!("[neuron] resumed {resumed} unfinished download job(s)");
        resumed
    }

    pub fn status(&self, id: JobId) -> Option<DownloadJob> {
        self.jobs.lock().unwrap().get(&id).cloned()
    }

    /// Return every job in the puller's queue, newest first.
    /// Used by `GET /v1/models/pull` (without a job id) to render
    /// the manager's task list — both active downloads and recent
    /// completed / failed ones.
    pub fn list_all(&self) -> Vec<DownloadJob> {
        let mut out: Vec<DownloadJob> = self.jobs.lock().unwrap().values().cloned().collect();
        out.sort_by_key(|b| std::cmp::Reverse(b.started_at));
        out
    }

    /// Mark a running job as cancelled and **raise the cancel flag**
    /// so the download loop actually stops (per-chunk + between-file
    /// checks in the sources / `fetch_file_resumable`). The on-disk
    /// partial download is left in place — as `<最终名>.part` staging
    /// files — for the next pull to resume from.
    ///
    /// Returns `true` if the job existed and was successfully
    /// cancelled; `false` if no such job or it already finished.
    pub fn cancel(&self, id: JobId) -> bool {
        {
            // ⚠️ **锁只在这一小段里**（jobs）—— 下面要碰 flags／pending 两把
            // 锁 ⇒ ⇒ 不许把 jobs 的守卫带过它们（锁序固定 jobs → flags →
            // pending，无反向嵌套）。
            let mut jobs = self.jobs.lock().unwrap();
            let Some(job) = jobs.get_mut(&id) else {
                return false;
            };
            if !matches!(job.status, JobStatus::Pending | JobStatus::InProgress) {
                return false;
            }
            job.status = JobStatus::Cancelled;
            job.finished_at = Some(Utc::now());
            if let Some(msg) = &job.error {
                if msg.is_empty() {
                    job.error = Some("cancelled by user".to_string());
                }
            } else {
                job.error = Some("cancelled by user".to_string());
            }
        }
        // ⚠️ **竖旗** —— 此前只改状态、没人读 ⇒ 后台把整个仓拉完，
        // 收尾还把 Cancelled 改写成 Completed ⇒ 取消是装样子的。
        if let Some(ctl) = self.cancel_flags.lock().unwrap().get(&id) {
            ctl.cancel();
        }
        // ⚠️ **取消 ⇒ ⇒ 立刻出表** —— 用户不要了 ⇒ ⇒ 大脑重启后不许
        // 自己把它续跑（取消在跨重启这一格也得是真取消）。
        self.pending.lock().unwrap().remove(&id);
        self.persist_pending();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::source::{DownloadCtl, DownloadProgress, ParsedReference, Source};
    use async_trait::async_trait;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tempfile::TempDir;
    use tokio::sync::mpsc;

    struct DummySource {
        downloads: Arc<AtomicUsize>,
        should_fail: bool,
    }

    #[async_trait]
    impl Source for DummySource {
        fn id(&self) -> &str {
            "dummy"
        }
        fn name(&self) -> &str {
            "Dummy"
        }
        fn parse_reference(&self, r: &str) -> Result<ParsedReference, String> {
            Ok(ParsedReference {
                model_id: r.to_string(),
                revision: None,
            })
        }
        async fn download(
            &self,
            _r: &ParsedReference,
            dest_dir: &Path,
            _p: mpsc::UnboundedSender<DownloadProgress>,
            _cancel: DownloadCtl,
        ) -> Result<(), String> {
            self.downloads.fetch_add(1, Ordering::SeqCst);
            if self.should_fail {
                return Err("simulated failure".to_string());
            }
            std::fs::create_dir_all(dest_dir).ok();
            std::fs::write(dest_dir.join("model.bin"), b"fake").ok();
            Ok(())
        }
    }

    /// Variant of `DummySource` that emits two `DownloadProgress`
    /// events through the channel before completing. Used to exercise
    /// the bytes_downloaded / total_bytes / current_file mutation path
    /// in `Puller::pull`'s spawned progress task.
    struct ProgressSource {
        sent: Arc<AtomicUsize>,
    }

    #[async_trait]
    impl Source for ProgressSource {
        fn id(&self) -> &str {
            "progress"
        }
        fn name(&self) -> &str {
            "Progress"
        }
        fn parse_reference(&self, r: &str) -> Result<ParsedReference, String> {
            Ok(ParsedReference {
                model_id: r.to_string(),
                revision: None,
            })
        }
        async fn download(
            &self,
            _r: &ParsedReference,
            _dest_dir: &Path,
            tx: mpsc::UnboundedSender<DownloadProgress>,
            _cancel: DownloadCtl,
        ) -> Result<(), String> {
            tx.send(DownloadProgress {
                bytes_downloaded: 256,
                total_bytes: Some(1024),
                current_file: "config.json".to_string(),
            })
            .unwrap();
            self.sent.fetch_add(1, Ordering::SeqCst);
            tx.send(DownloadProgress {
                bytes_downloaded: 1024,
                total_bytes: Some(1024),
                current_file: "model.safetensors".to_string(),
            })
            .unwrap();
            self.sent.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_puller_starts_job_and_completes() {
        let downloads = Arc::new(AtomicUsize::new(0));
        let source = Arc::new(DummySource {
            downloads: downloads.clone(),
            should_fail: false,
        });
        let mut registry = SourceRegistry::new();
        registry.register(source);

        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "dummy:test-model".to_string(),
            engine: EngineType::Llm,
            id: "test-model".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: None,
        };
        let job_id = puller.pull(req).await.unwrap();

        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        let job = puller.status(job_id).unwrap();
        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!(downloads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn test_puller_marks_failed_on_source_error() {
        let source = Arc::new(DummySource {
            downloads: Arc::new(AtomicUsize::new(0)),
            should_fail: true,
        });
        let mut registry = SourceRegistry::new();
        registry.register(source);

        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "dummy:fail".to_string(),
            engine: EngineType::Llm,
            id: "fail".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: None,
        };
        let job_id = puller.pull(req).await.unwrap();

        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        let job = puller.status(job_id).unwrap();
        assert_eq!(job.status, JobStatus::Failed);
        assert!(job.error.is_some());
    }

    /// A source that writes a partial file, then fails — the shape of
    /// a real download dying mid-repo. The puller must **keep** the
    /// partial on disk (same discipline as cancel): the resumable
    /// download and the byte-exact file skip both work off "the last
    /// attempt's bytes are still there". The old behavior deleted the
    /// whole destination on failure, which forced every retry to
    /// restart from byte 0.
    struct PartialThenFailSource;

    #[async_trait]
    impl Source for PartialThenFailSource {
        fn id(&self) -> &str {
            "partial-fail"
        }
        fn name(&self) -> &str {
            "PartialThenFail"
        }
        fn parse_reference(&self, r: &str) -> Result<ParsedReference, String> {
            Ok(ParsedReference {
                model_id: r.to_string(),
                revision: None,
            })
        }
        async fn download(
            &self,
            _r: &ParsedReference,
            dest_dir: &Path,
            _p: mpsc::UnboundedSender<DownloadProgress>,
            _cancel: DownloadCtl,
        ) -> Result<(), String> {
            std::fs::create_dir_all(dest_dir).ok();
            std::fs::write(dest_dir.join("model.safetensors"), b"partial-bytes").ok();
            Err("connection reset mid-repo".to_string())
        }
    }

    #[tokio::test]
    async fn test_puller_failure_keeps_partials_on_disk() {
        let mut registry = SourceRegistry::new();
        registry.register(Arc::new(PartialThenFailSource));
        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();
        let dest_dir = tmp.path().to_path_buf();

        let req = PullRequest {
            reference: "partial-fail:big-model".to_string(),
            engine: EngineType::Llm,
            id: "big-model".to_string(),
            revision: None,
            dest_dir: dest_dir.clone(),
            source_override: None,
        };
        let job_id = puller.pull(req).await.unwrap();

        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        let job = puller.status(job_id).unwrap();
        assert_eq!(job.status, JobStatus::Failed);

        // The partial survives the failure — a retry resumes from it
        // instead of starting at byte 0.
        let partial = dest_dir.join("model.safetensors");
        assert!(
            partial.exists(),
            "failure must keep partials on disk (resume depends on them)"
        );
        assert_eq!(std::fs::read(&partial).unwrap(), b"partial-bytes");
    }

    /// ⚠️⚠️ **取消必须真停、终态不许覆盖 Cancelled**（2026-12-03「取消是
    /// 装样子的」那一刀）—— 此前 `cancel` 只改任务状态、下载循环**没人
    /// 读** ⇒ 任务照跑，收尾还无条件写回 `Completed` ⇒ 用户取消后模型
    /// 「下载完成」⇒ 客户端看到 isDone ⇒ 元数据＋引擎注册照落。
    /// `SlowSource` 的分块间隙看着旗停手 ⇒ 任务真的收尾 ⇒ 收尾那一格
    /// 必须**保持** Cancelled。
    struct SlowSource;

    #[async_trait]
    impl Source for SlowSource {
        fn id(&self) -> &str {
            "slow"
        }
        fn name(&self) -> &str {
            "Slow"
        }
        fn parse_reference(&self, r: &str) -> Result<ParsedReference, String> {
            Ok(ParsedReference {
                model_id: r.to_string(),
                revision: None,
            })
        }
        async fn download(
            &self,
            _r: &ParsedReference,
            _dest_dir: &Path,
            _p: mpsc::UnboundedSender<DownloadProgress>,
            cancel: DownloadCtl,
        ) -> Result<(), String> {
            // 模拟一条慢链：分块间隙看旗 —— 旗一竖就停手。
            while !cancel.is_cancelled() {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            Err("download cancelled: slow.bin".to_string())
        }
    }

    #[tokio::test]
    async fn cancel_stops_the_task_and_survives_finalization() {
        let mut registry = SourceRegistry::new();
        registry.register(Arc::new(SlowSource));
        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "slow:big-model".to_string(),
            engine: EngineType::Llm,
            id: "big-model".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: None,
        };
        let job_id = puller.pull(req).await.unwrap();

        // 等任务真正跑起来，再取消。
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(puller.cancel(job_id), "an in-flight job must cancel");

        // 让后台任务走完收尾（旧实现在这里把 Cancelled 写回 Completed）。
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let job = puller.status(job_id).unwrap();
        assert_eq!(
            job.status,
            JobStatus::Cancelled,
            "取消不许被终态（Completed/Failed）覆盖"
        );
        assert!(
            job.error
                .as_deref()
                .unwrap_or_default()
                .contains("cancelled"),
            "cancelled 任务的 error 要说清是取消，不是失败"
        );
    }

    #[tokio::test]
    async fn test_puller_status_unknown_job_returns_none() {
        let puller = Puller::new(SourceRegistry::new());
        let id = JobId::new();
        assert!(puller.status(id).is_none());
    }

    /// Counts downloads per source so the test can assert which one
    /// was selected. `DummySource` cannot be reused for this because
    /// it has a fixed `id` — `OtherDummySource` is a parallel
    /// implementation with a configurable `id` field.
    struct OtherDummySource {
        id: String,
        count: Arc<AtomicUsize>,
    }

    #[async_trait]
    impl Source for OtherDummySource {
        fn id(&self) -> &str {
            &self.id
        }
        fn name(&self) -> &str {
            &self.id
        }
        fn parse_reference(&self, r: &str) -> Result<ParsedReference, String> {
            Ok(ParsedReference {
                model_id: r.to_string(),
                revision: None,
            })
        }
        async fn download(
            &self,
            _r: &ParsedReference,
            dest_dir: &Path,
            _p: mpsc::UnboundedSender<DownloadProgress>,
            _cancel: DownloadCtl,
        ) -> Result<(), String> {
            self.count.fetch_add(1, Ordering::SeqCst);
            std::fs::create_dir_all(dest_dir).ok();
            std::fs::write(dest_dir.join("model.bin"), b"fake").ok();
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_puller_with_source_override_uses_named_source() {
        let count_a = Arc::new(AtomicUsize::new(0));
        let count_b = Arc::new(AtomicUsize::new(0));
        let a = Arc::new(OtherDummySource {
            id: "a".to_string(),
            count: count_a.clone(),
        });
        let b = Arc::new(OtherDummySource {
            id: "b".to_string(),
            count: count_b.clone(),
        });
        let mut registry = SourceRegistry::new();
        registry.register(a);
        registry.register(b);
        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "Qwen/X".to_string(),
            engine: EngineType::Llm,
            id: "x".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: Some("b".to_string()),
        };
        let job_id = puller.pull(req).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let job = puller.status(job_id).unwrap();
        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!(count_a.load(Ordering::SeqCst), 0);
        assert_eq!(count_b.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn test_puller_source_override_unknown_id_returns_error() {
        let puller = Puller::new(SourceRegistry::new());
        let tmp = TempDir::new().unwrap();
        let req = PullRequest {
            reference: "Qwen/X".to_string(),
            engine: EngineType::Llm,
            id: "x".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: Some("nonexistent".to_string()),
        };
        let err = match puller.pull(req).await {
            Ok(_) => panic!("expected error"),
            Err(e) => e,
        };
        assert!(err.contains("not registered"));
    }

    #[tokio::test]
    async fn test_puller_records_progress_events_from_source() {
        // Drive the progress channel end-to-end: ProgressSource emits
        // two DownloadProgress events; after the job completes, the
        // final state must reflect the LAST event (bytes=1024,
        // total=1024, current_file=model.safetensors).
        let sent = Arc::new(AtomicUsize::new(0));
        let source = Arc::new(ProgressSource { sent: sent.clone() });
        let mut registry = SourceRegistry::new();
        registry.register(source);

        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "progress:test".to_string(),
            engine: EngineType::Llm,
            id: "test".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: None,
        };
        let job_id = puller.pull(req).await.unwrap();

        // Wait for the spawned task to drain the channel + finish.
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        let job = puller.status(job_id).unwrap();
        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!(job.bytes_downloaded, 1024);
        assert_eq!(job.total_bytes, Some(1024));
        assert_eq!(job.current_file, "model.safetensors");
        assert_eq!(sent.load(Ordering::SeqCst), 2);
    }

    /// ⚠️⚠️ **取消 ⇒ ⇒ 立刻出表**（2026-12-05「后台下载／断点续传」那一刀）
    /// —— 用户按了取消 ⇒ ⇒ 大脑重启后**不许**自己把它续跑（取消在跨
    /// 重启这一格也得是真取消 ⇒ ⇒ 否则「取消」又是装样子的）。
    #[tokio::test]
    async fn cancel_takes_the_job_out_of_the_pending_table() {
        let mut registry = SourceRegistry::new();
        registry.register(Arc::new(SlowSource));
        let tmp = TempDir::new().unwrap();
        let table = tmp.path().join(".pull-jobs.json");
        let store = crate::models::jobs_store::JobsStore::new(Some(table.clone()));
        let puller = Puller::with_store(registry, store);

        let req = PullRequest {
            reference: "slow:big-model".to_string(),
            engine: EngineType::Llm,
            id: "big-model".to_string(),
            revision: None,
            dest_dir: tmp.path().join("dest"),
            source_override: None,
        };
        let job_id = puller.pull(req).await.unwrap();

        // ⚠️ **在跑的时候表里应该有它**（这一格是「App 被杀掉也能续跑」的
        // 前提）⇒ ⇒ 取消之前先量到它。
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let store = crate::models::jobs_store::JobsStore::new(Some(table.clone()));
        assert_eq!(
            store.load().len(),
            1,
            "在跑的任务必须在表里（否则 App 被杀掉就没法续跑）"
        );

        assert!(puller.cancel(job_id));
        let store = crate::models::jobs_store::JobsStore::new(Some(table.clone()));
        assert!(
            store.load().is_empty(),
            "取消过的任务必须立刻出表（重启后不许自己复活）"
        );
    }

    /// ⚠️⚠️ **启动续跑** —— 表里有未完成的任务 ⇒ ⇒ 大脑一启动就把它重新
    /// 拉起来 ⇒ ⇒ 「App 被杀掉 ⇒ 重开后下载自己继续」成立。
    #[tokio::test]
    async fn resume_pending_restarts_an_unfinished_job() {
        let tmp = TempDir::new().unwrap();
        let table = tmp.path().join(".pull-jobs.json");
        let store = crate::models::jobs_store::JobsStore::new(Some(table.clone()));
        store
            .save(&[crate::models::jobs_store::PendingJob {
                reference: "dummy:model".to_string(),
                engine: EngineType::Llm,
                id: "model".to_string(),
                revision: None,
                dest_dir: tmp.path().join("dest"),
                source_override: None,
            }])
            .unwrap();

        let mut registry = SourceRegistry::new();
        registry.register(Arc::new(DummySource {
            downloads: Arc::new(AtomicUsize::new(0)),
            should_fail: false,
        }));
        let puller = Puller::with_store(registry, store);

        let resumed = puller.resume_pending();
        assert_eq!(resumed, 1, "表里那条未完成任务必须被续跑");
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let jobs = puller.list_all();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].status, JobStatus::Completed);
    }
}
