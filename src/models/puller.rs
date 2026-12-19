use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use chrono::{DateTime, Utc};
use tokio::sync::mpsc;

use super::job::{DownloadJob, JobId, JobStatus};
use super::jobs_store::{JobsStore, PendingJob};
use super::registry::EngineType;
use super::source::{DownloadCtl, ParsedReference, Source, SourceRegistry};

/// **一个候选源**（2026-12-17「源选择 ＋ 回退」那一刀）—— **按优先级排好**的
/// 候选表里的一项。
///
/// ⚠️ **为什么候选表带「这个源上的仓 id」** —— 同一枚模型在不同源上的仓 id
/// **可以不一样**（魔搭与 HF 常常同名，但也有不同名的）⇒ ⇒ ⇒ 候选表按源
/// 各记各的仓 id ⇒ ⇒ 回退时不会拿错仓。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceCandidate {
    /// 源 id（注册在 [SourceRegistry] 里的那个）。
    pub source_id: String,
    /// **这个源上的**仓 id（owner/repo）。
    pub repo: String,
    /// 可选的 revision（分支/标签）。
    pub revision: Option<String>,
}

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
    /// ⚠️ **候选源表**（2026-12-17「源选择 ＋ 回退」那一刀）—— 已经**按优先级
    /// 排好**的候选表（每个源各带自己的仓 id）⇒ ⇒ ⇒ 拉取器只管挨个探 ⇒ ⇒
    /// ⇒ **回退逻辑只有一处** ⇒ ⇒ 两端客户端看到的回退行为**一样**。
    ///
    /// ⚠️ **空表＝老口径**（用 reference 自带的那一个源）。
    pub candidates: Vec<SourceCandidate>,
    /// 客户端**要**的源（auto 或某个源 id）—— 回退后实际用的可能是另一个 ⇒ ⇒
    /// ⇒ 这一格回报给客户端，别让它猜。
    pub source_requested: String,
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
        // ⚠️⚠️ **幂等**（2026-12-17「同一模型重复发起要幂等」那一刀）——
        // 同一枚模型**已经在跑** ⇒ ⇒ 再点一次「下载」**不许**起第二个任务
        // （两个任务抢同一个目录 ⇒ ⇒ 一个下完另一个把它删了 ⇒ ⇒ 谁都不成）
        // ⇒ ⇒ ⇒ 返回**同一个任务 id** ⇒ ⇒ 客户端拿它去查进度。
        if let Some(existing) = self.active_job_for(req.engine, &req.id) {
            return Ok(existing);
        }

        // ⚠️ **候选表**（源选择 ＋ 回退）—— 客户端要 auto 就按优先级挨个试，
        // 要指定就只用一个 ⇒ ⇒ ⇒ 候选表由**上层**按目录面排好（带每个源
        // 各自的仓 id）⇒ ⇒ ⇒ 拉取器只管挨个探。
        let candidates = if req.candidates.is_empty() {
            let (src_id, repo) = match req.reference.split_once(':') {
                Some((p, r)) => (p.to_string(), r.to_string()),
                None => ("modelscope".to_string(), req.reference.clone()),
            };
            vec![SourceCandidate {
                source_id: src_id,
                repo,
                revision: req.revision.clone(),
            }]
        } else {
            req.candidates.clone()
        };

        // ⚠️ **显式指定了源 ⇒ ⇒ 只用它**（不可达就失败，**不回退**）——
        // 客户端点了某一个源 ⇒ ⇒ ⇒ 偷偷换成另一个源给它＝骗它。
        let mut candidates = candidates;
        if let Some(src_id) = &req.source_override {
            // ⚠️ **点名了一个**没注册**的源 ⇒ ⇒ 那是**请求本身错了**
            // ⇒ ⇒ ⇒ 同步回错（客户端点名了一个不存在的源）⇒ ⇒ ⇒ 而
            // ⇒ ⇒ 「注册了但探不通」是**异步失败**（那是可用性问题 ⇒ ⇒ ⇒
            // ⇒ ⇒ 归到 failure_kind=source_unavailable）⇒ ⇒ ⇒ 两者不许混。
            if self.sources.get(src_id).is_none() {
                return Err(format!("source {src_id} is not registered"));
            }
            candidates.retain(|c| &c.source_id == src_id);
            if candidates.is_empty() {
                let repo = match req.reference.split_once(':') {
                    Some((_, r)) => r.to_string(),
                    None => req.reference.clone(),
                };
                candidates.push(SourceCandidate {
                    source_id: src_id.clone(),
                    repo,
                    revision: req.revision.clone(),
                });
            }
        }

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
            model_id: req.id.clone(),
            source_requested: req.source_requested.clone(),
            source_used: None,
            fallback_reason: None,
            files: Vec::new(),
            space: None,
            failure_kind: None,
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
                candidates: req.candidates.clone(),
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

        let sources = self.sources.clone();
        let reference = req.reference.clone();
        let seen_files: Arc<Mutex<Vec<(String, Option<String>)>>> = Arc::new(Mutex::new(Vec::new()));
        // ⚠️ **空间判据的输入**（2026-12-17 追加要求三）—— 实测推荐磁盘占用
        // ⇒ ⇒ ⇒ ＋ 它的出处（没有出处 ⇒ ⇒ 那一格退到「计划总量」⇒ ⇒ ⇒
        // ⇒ ⇒ 不许拿没出处的数当判据）。
        let model_id_for_space = req.id.clone();
        let (recommended_disk, recommended_source) =
            super::resources::recommended_disk_bytes(&model_id_for_space);
        tokio::spawn(async move {
            // ⚠️⚠️ **阶段一：选源**（2026-12-17「源选择 ＋ 回退」那一刀）——
            // 挨个探（**可达性**）⇒ ⇒ 谁不可达就换下一个 ⇒ ⇒ ⇒ **实际用了
            // 哪个源**与**为什么回退**都要回报（不然客户端不知道自己下的
            // 是哪一份）。
            let mut fallback: Option<String> = None;
            let mut chosen: Option<(Arc<dyn Source>, ParsedReference)> = None;
            for cand in &candidates {
                let Some(src) = sources.get(&cand.source_id) else {
                    fallback = Some(format!("source {} is not registered", cand.source_id));
                    continue;
                };
                let parsed = match src.parse_reference(&cand.repo) {
                    Ok(p) => p,
                    Err(e) => {
                        fallback = Some(format!("{}: {e}", cand.source_id));
                        continue;
                    }
                };
                match src.probe(&parsed).await {
                    Ok(()) => {
                        chosen = Some((src, parsed));
                        break;
                    }
                    Err(e) => {
                        let note = format!("{}: {e}", cand.source_id);
                        fallback = Some(match fallback {
                            Some(prev) => format!("{prev}; {note}"),
                            None => note,
                        });
                    }
                }
            }
            let Some((source, parsed)) = chosen else {
                let msg = format!(
                    "no usable source for {} ({})",
                    reference,
                    fallback.clone().unwrap_or_default()
                );
                {
                    let mut jobs = jobs.lock().unwrap();
                    if let Some(j) = jobs.get_mut(&id_for_task) {
                        j.status = JobStatus::Failed;
                        j.error = Some(msg);
                        // ⚠️ **失败原因必须可分辨**（2026-12-17 追加要求三）——
                        // 「一个源都探不通」是**源不可达**，不是网络抖动、也不是
                        // 校验失败 ⇒ ⇒ ⇒ 客户端要靠这一格决定「换源重试」
                        // 还是「重下」⇒ ⇒ ⇒ 不许留空。
                        j.failure_kind = Some(super::job::FailureKind::SourceUnavailable);
                        j.finished_at = Some(Utc::now());
                        j.fallback_reason = fallback;
                    }
                }
                cancel_flags.lock().unwrap().remove(&id_for_task);
                pending.lock().unwrap().remove(&id_for_task);
                Self::persist_pending_map(&pending, &store);
                return;
            };
            // ⚠️ **记下实际用了哪个源 ＋ 为什么回退**（客户端要能回答
            // 「我下的到底是哪一份」）。
            {
                let mut jobs = jobs.lock().unwrap();
                if let Some(j) = jobs.get_mut(&id_for_task) {
                    j.source_used = Some(source.id().to_string());
                    j.fallback_reason = fallback;
                    j.status = JobStatus::InProgress;
                }
            }

            // ⚠️⚠️ **空间判据**（2026-12-17 追加要求三）—— 下载前查**目标落位
            // 路径所在卷**的可用空间 ⇒ ⇒ 不够 ⇒ ⇒ **拒绝下载**（一个字节都
            // ⇒ ⇒ 不写）⇒ ⇒ ⇒ 不许把卷写满。
            //
            // ⚠️ **需要多少取两个口径的大者** —— ①源清单的计划总量（这一枚真
            // ⇒ ⇒ 要下多少）②实测推荐磁盘占用（落盘后占多少）⇒ ⇒ ⇒ 两个都
            // ⇒ ⇒ 不许绕 ⇒ ⇒ ⇒ 计划大就按计划算，推荐大就按推荐算。
            let plan_hint = match source.plan_preview(&parsed, preferred_weights).await {
                Ok(p) => Some(p.total_bytes()),
                Err(_) => None,
            };
            let existing = super::space::existing_bytes(&dest_dir).await;
            let free = super::space::free_bytes_at(&dest_dir);
            let space_report = super::space::assess(
                &dest_dir,
                plan_hint,
                recommended_disk,
                recommended_source.clone(),
                existing,
                free,
            );
            // ⚠️ **不够 ⇒ ⇒ 拒绝**（不进下载循环）。
            if space_report.verdict == super::space::SpaceVerdict::Insufficient {
                let msg = space_report.describe();
                {
                    let mut jobs = jobs.lock().unwrap();
                    if let Some(j) = jobs.get_mut(&id_for_task) {
                        j.status = JobStatus::Failed;
                        j.error = Some(msg.clone());
                        j.finished_at = Some(Utc::now());
                        j.failure_kind = Some(super::job::FailureKind::InsufficientDiskSpace);
                        j.space = Some(space_report.clone());
                    }
                }
                eprintln!("[neuron] {msg}");
                cancel_flags.lock().unwrap().remove(&id_for_task);
                pending.lock().unwrap().remove(&id_for_task);
                Self::persist_pending_map(&pending, &store);
                return;
            }
            // ⚠️ **够 ⇒ ⇒ 也把报告记在任务上**（客户端查得到「判过、够」）。
            {
                let mut jobs = jobs.lock().unwrap();
                if let Some(j) = jobs.get_mut(&id_for_task) {
                    j.space = Some(space_report);
                }
            }

            let (tx, mut rx) = mpsc::unbounded_channel::<super::source::DownloadProgress>();

            let jobs_progress = jobs.clone();
            let id_progress = id_for_task;
            let seen_files_progress = seen_files.clone();
            let progress_task = tokio::spawn(async move {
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
                        j.current_file = p.current_file.clone();
                        // ⚠️ **阶段**（下载中／校验中）—— 状态机与字节口径
                        // **同一个真源** ⇒ ⇒ 客户端不许自己猜。
                        if !matches!(
                            j.status,
                            JobStatus::Cancelled | JobStatus::Failed | JobStatus::Completed
                        ) {
                            j.status = match p.phase {
                                super::source::DownloadPhase::Verifying => JobStatus::Verifying,
                                super::source::DownloadPhase::Downloading => JobStatus::InProgress,
                            };
                        }
                    }
                    // ⚠️ **逐文件清单**（客户端要能回答「这一份到底校验了没有」
                    // ⇒ ⇒ ⇒ **每一份都要有一行** ⇒ ⇒ ⇒ 没有摘要的那一份
                    // ⇒ ⇒ ⇒ 记成「没校验」，不许从清单里消失（消失了 ⇒ ⇒ ⇒
                    // 客户端就以为它没下过）。
                    //
                    // ⚠️ **摘要只许从「没有」变成「有」**（2026-12-17 补）——
                    // ⇒ ⇒ ⇒ 后面某一拍报了 None ⇒ ⇒ ⇒ 不许把「验过了」抹回
                    // ⇒ ⇒ ⇒ 「没验过」（否则「校验中」那一拍会把结论抹掉）。
                    let is_file_event = !p.current_file.is_empty() && p.current_file != "done";
                    if is_file_event {
                        let mut seen = seen_files_progress.lock().unwrap();
                        match seen.iter_mut().find(|(path, _)| *path == p.current_file) {
                            Some(e) => {
                                if p.file_sha256.is_some() {
                                    e.1 = p.file_sha256.clone();
                                }
                            }
                            None => seen.push((p.current_file.clone(), p.file_sha256.clone())),
                        }
                    }
                }
            });

            // ⚠️ **只拉这个引擎要的那套权重**（见 `filter_weight_files`）⇒ ⇒
            // 同一个仓里的 pytorch/tf/flax 替代格式不被拖下来
            // （真机读数：设备上原本在拖 85 MB 的 msgpack）。
            let result = source
                .download_filtered(&parsed, &dest_dir, tx, preferred_weights, cancel)
                .await;

            // ⚠️⚠️ **进度事件必须先落进任务表**（2026-12-19「桌面端看不到进度」
            // ⇒ ⇒ 那一刀）—— 终态是**最后**写的那一格 ⇒ ⇒ 若不等进度消费者
            // ⇒ ⇒ 收尾 ⇒ ⇒ 最后一拍（总字节／当前文件／百分比）可能**还没进表**
            // ⇒ ⇒ ⇒ 任务落在「已完成」但 `bytes_downloaded` 还差一截 ⇒ ⇒ ⇒
            // ⇒ ⇒ 客户端那根条停在 99.x% ⇒ ⇒ ⇒ 「下载完了、进度没走完」。
            //
            // ⚠️ **这一等不阻塞** —— 下载函数返回时发送端全部落地 ⇒ ⇒ 通道关闭
            // ⇒ ⇒ ⇒ 消费者收尾（几毫秒）⇒ ⇒ ⇒ 等它 ⇒ ⇒ 终态写在**最后**。
            let _ = progress_task.await;

            // Stage cleanup state in locals — touching `jobs`
            // across an `.await` would hold the std::sync::Mutex
            // guard across the await point and break `Send`.
            let (new_status, new_error) = match result {
                Ok(()) => (JobStatus::Completed, None),
                Err(e) => (JobStatus::Failed, Some(e)),
            };
            // ⚠️ **失败要能分辨**（2026-12-17 追加要求三）—— 「空间不够」与
            // ⇒ ⇒ 「网络失败」「校验失败」混成一个字符串 ⇒ ⇒ ⇒ 客户端只能显示
            // ⇒ ⇒ 同一句 ⇒ ⇒ ⇒ 用户不知道为什么失败。
            let failure_kind = match &new_error {
                None => None,
                Some(e) => {
                    let lower = e.to_ascii_lowercase();
                    Some(if lower.contains("insufficient disk space") {
                        super::job::FailureKind::InsufficientDiskSpace
                    } else if lower.contains("sha256")
                        || lower.contains("checksum")
                        || lower.contains("verification")
                    {
                        super::job::FailureKind::Verification
                    } else if lower.contains("no usable source") {
                        super::job::FailureKind::SourceUnavailable
                    } else {
                        super::job::FailureKind::Network
                    })
                }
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
            // ⚠️ **逐文件清单**（含摘要与是否校验过）—— 客户端要能回答
            // 「这一份到底校验了没有」⇒ ⇒ 没摘要的那一份**明说没校验**
            // （不许报成「校验通过」）。
            let files: Vec<super::job::VerifiedFile> = {
                let seen = seen_files.lock().unwrap().clone();
                let mut out = Vec::new();
                for (path, sha) in seen {
                    let bytes = tokio::fs::metadata(dest_dir.join(&path))
                        .await
                        .map(|m| m.len())
                        .unwrap_or(0);
                    out.push(super::job::VerifiedFile {
                        path,
                        bytes,
                        sha256: sha.clone(),
                        verified: sha.is_some(),
                    });
                }
                out
            };
            {
                let mut jobs = jobs.lock().unwrap();
                match jobs.get_mut(&id_for_task) {
                    // 这一格在锁内同步完成（无 `.await`）⇒ 不破 `Send`。
                    Some(j) if j.status == JobStatus::Cancelled => {}
                    Some(j) => {
                        j.finished_at = Some(Utc::now());
                        j.status = new_status;
                        j.error = new_error;
                        j.failure_kind = failure_kind;
                        j.files = files.clone();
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
                candidates: rec.candidates.clone(),
                source_requested: "auto".to_string(),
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

    /// **同一枚模型有没有任务在跑**（幂等键）—— 2026-12-17「同一模型重复发起
    /// 要幂等」那一刀。
    ///
    /// ⚠️ **只认「没结束」的任务** —— 已完成／失败／取消的**不算** ⇒ ⇒
    /// ⇒ 失败之后可以**再发起一次**（重试）⇒ ⇒ 而不是永远被旧任务挡住。
    pub fn active_job_for(&self, engine: EngineType, model_id: &str) -> Option<JobId> {
        let jobs = self.jobs.lock().unwrap();
        let mut found: Option<(JobId, DateTime<Utc>)> = None;
        for (id, job) in jobs.iter() {
            if job.engine != engine || job.model_id != model_id {
                continue;
            }
            if job.is_terminal() {
                continue;
            }
            let started = job.started_at;
            match found {
                Some((_, prev)) if prev <= started => {}
                _ => found = Some((*id, started)),
            }
        }
        found.map(|(id, _)| id)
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
                phase: crate::models::source::DownloadPhase::Downloading,
                file_sha256: None,
                bytes_downloaded: 256,
                total_bytes: Some(1024),
                current_file: "config.json".to_string(),
            })
            .unwrap();
            self.sent.fetch_add(1, Ordering::SeqCst);
            tx.send(DownloadProgress {
                phase: crate::models::source::DownloadPhase::Downloading,
                file_sha256: None,
                bytes_downloaded: 1024,
                total_bytes: Some(1024),
                current_file: "model.safetensors".to_string(),
            })
            .unwrap();
            self.sent.fetch_add(1, Ordering::SeqCst);
            // ⚠️ **故意花掉几毫秒**（2026-12-17 抓偶发时补）—— 假源瞬秒发完
            // ⇒ ⇒ ⇒ 整趟下载的用时是 **0 ms** ⇒ ⇒ ⇒ 「速度」本来就**无定义**
            // ⇒ ⇒ ⇒ 「下过字节 ⇒ 速度算得出」这一格于是**看运气**（实测 5 遍里
            // ⇒ ⇒ ⇒ 红 3 遍）⇒ ⇒ ⇒ 让它花掉 5 ms ⇒ ⇒ ⇒ 用时可测 ⇒ ⇒ ⇒ 那一格
            // ⇒ ⇒ ⇒ 才是**确定的**。
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            Ok(())
        }
    }

    /// ⚠️ **等任务到终态**（2026-12-18 抓时序脆弱时补）—— 旧写法是
    /// 「固定睡 200 ms ⇒ ⇒ 立刻断言终态」⇒ ⇒ **机器一忙就不够**
    /// ⇒ ⇒ ⇒ 任务还在跑 ⇒ ⇒ ⇒ 断言「完成」就红 ⇒ ⇒ ⇒ 那是**假红**
    /// （实测：一次合线复跑里 2～7 条一起红 ⇒ ⇒ ⇒ 全是这一族）。
    /// ⇒ ⇒ ⇒ 改成**轮询到终态**（有上限）⇒ ⇒ ⇒ 断言的强度一点没降
    /// （仍然要求它真的落到那个终态）。
    async fn wait_terminal(puller: &Puller, job_id: JobId, timeout_ms: u64) -> DownloadJob {
        let step = std::time::Duration::from_millis(10);
        let mut waited = std::time::Duration::ZERO;
        loop {
            let Some(job) = puller.status(job_id) else {
                panic!("任务从表里消失了（等不到状态 ⇒ ⇒ 这一格判不了）");
            };
            if job.is_terminal() {
                return job;
            }
            if waited.as_millis() as u64 >= timeout_ms {
                panic!("任务在 {timeout_ms} ms 内没到终态（等不到终态 ⇒ ⇒ 这一格判不了）");
            }
            tokio::time::sleep(step).await;
            waited += step;
        }
    }

    /// ⚠️ **「校验中」那一档必须真的落到任务上**（2026-12-19「桌面端看不到
    /// 进度」那一刀）—— 客户端要靠这一档区分「还在下」与「正在对摘要」⇒ ⇒
    /// ⇒ 这一档若报不出去 ⇒ ⇒ 客户端只看见百分比**冻住不动** ⇒ ⇒ ⇒
    /// ⇒ 用户看到的是「进度条卡死了」⇒ ⇒ ⇒ 这一条判据就是钉它。
    ///
    /// ⚠️ **真机读数（背景）**：1.4 GB 的 Qwen3-0.6B 真下载 ⇒ ⇒ 百分比在
    /// ⇒ 99.06% 那一格**冻了 196 秒**（那一档在算 sha256）⇒ ⇒ ⇒ 客户端
    /// ⇒ 若不认识「校验中」⇒ ⇒ 就是一根**冻住的**进度条 ⇒ ⇒ ⇒ 这就是
    /// ⇒ ⇒ 「桌面端下载模型没有进度」那个现象的一半。
    struct VerifyingSource {
        /// 「校验中」那一档停留多久（够测试轮询到它）。
        hold_ms: u64,
    }

    #[async_trait]
    impl Source for VerifyingSource {
        fn id(&self) -> &str {
            "verifying"
        }
        fn name(&self) -> &str {
            "Verifying"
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
            tx: mpsc::UnboundedSender<DownloadProgress>,
            _cancel: DownloadCtl,
        ) -> Result<(), String> {
            std::fs::create_dir_all(dest_dir).ok();
            std::fs::write(dest_dir.join("model.safetensors"), b"fake").ok();
            tx.send(DownloadProgress {
                phase: crate::models::source::DownloadPhase::Downloading,
                file_sha256: None,
                bytes_downloaded: 512,
                total_bytes: Some(1024),
                current_file: "model.safetensors".to_string(),
            })
            .unwrap();
            // ⚠️ **「校验中」那一拍** —— 字节收齐了、正在对 sha256。
            tx.send(DownloadProgress {
                phase: crate::models::source::DownloadPhase::Verifying,
                file_sha256: None,
                bytes_downloaded: 1024,
                total_bytes: Some(1024),
                current_file: "model.safetensors".to_string(),
            })
            .unwrap();
            // ⚠️ **在那一档停一会儿** ⇒ ⇒ 测试轮询得到它（不许靠固定睡一次）。
            tokio::time::sleep(std::time::Duration::from_millis(self.hold_ms)).await;
            Ok(())
        }
    }

    #[tokio::test]
    async fn the_verifying_phase_reaches_the_job_with_the_right_percent() {
        let source = Arc::new(VerifyingSource { hold_ms: 400 });
        let mut registry = SourceRegistry::new();
        registry.register(source);
        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "verifying:test-model".to_string(),
            engine: EngineType::Llm,
            id: "test-model".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: None,
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();

        // ⚠️ **轮询到「校验中」** —— 固定睡一次会赌运气（机器一忙就够不着）。
        let mut saw_verifying = false;
        let mut waited = std::time::Duration::ZERO;
        while waited.as_millis() < 5_000 {
            let job = puller.status(job_id).expect("任务不该从表里消失");
            if job.status == JobStatus::Verifying {
                saw_verifying = true;
                assert_eq!(
                    job.total_bytes,
                    Some(1024),
                    "总量不许被「不知道」抹掉（那会把百分比一起抹掉）"
                );
                assert_eq!(job.percent(), Some(100.0), "百分比＝字节÷总量");
                assert_eq!(job.current_file, "model.safetensors");
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            waited += std::time::Duration::from_millis(10);
        }
        assert!(
            saw_verifying,
            "「校验中」那一档必须真的落到任务上 ⇒ ⇒ 否则客户端只看见百分比冻住不动"
        );

        let job = wait_terminal(&puller, job_id, 10_000).await;
        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!(job.total_bytes, Some(1024));
        assert_eq!(job.percent(), Some(100.0));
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
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();

        let job = wait_terminal(&puller, job_id, 10_000).await;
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
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();

        let job = wait_terminal(&puller, job_id, 10_000).await;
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
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();

        let job = wait_terminal(&puller, job_id, 10_000).await;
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
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();

        // 等任务真正跑起来，再取消。
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(puller.cancel(job_id), "an in-flight job must cancel");

        // 让后台任务走完收尾（旧实现在这里把 Cancelled 写回 Completed）。
        let job = wait_terminal(&puller, job_id, 10_000).await;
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

    /// ⚠️ **探针不可达的源**（2026-12-17「源回退」那一刀）—— 用来证明
    /// 「第一个源探不通 ⇒ ⇒ 自动换下一个 ⇒ ⇒ 且**回报为什么换**」。
    struct UnreachableSource;

    #[async_trait]
    impl Source for UnreachableSource {
        fn id(&self) -> &str {
            "unreachable"
        }
        fn name(&self) -> &str {
            "Unreachable"
        }
        fn parse_reference(&self, r: &str) -> Result<ParsedReference, String> {
            Ok(ParsedReference {
                model_id: r.to_string(),
                revision: None,
            })
        }
        async fn probe(&self, _r: &ParsedReference) -> Result<(), String> {
            Err("network unreachable".to_string())
        }
        async fn download(
            &self,
            _r: &ParsedReference,
            _dest_dir: &Path,
            _p: mpsc::UnboundedSender<DownloadProgress>,
            _cancel: DownloadCtl,
        ) -> Result<(), String> {
            Err("must never be called".to_string())
        }
    }

    /// ⚠️⚠️ **源回退**（2026-12-17「源选择 ＋ 回退」那一刀）—— 第一个候选
    /// **探不通**（不可达）⇒ ⇒ 自动换下一个 ⇒ ⇒ ⇒ 并且**回报实际用了哪个
    /// 源**＋ **为什么换**（点名那个被拒的源）。
    #[tokio::test]
    async fn an_unreachable_source_falls_back_to_the_next_one_and_says_why() {
        let downloads = Arc::new(AtomicUsize::new(0));
        let mut registry = SourceRegistry::new();
        registry.register(Arc::new(UnreachableSource));
        registry.register(Arc::new(DummySource {
            downloads: downloads.clone(),
            should_fail: false,
        }));
        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "dummy:model".to_string(),
            engine: EngineType::Llm,
            id: "model".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: None,
            candidates: vec![
                SourceCandidate {
                    source_id: "unreachable".to_string(),
                    repo: "org/model".to_string(),
                    revision: None,
                },
                SourceCandidate {
                    source_id: "dummy".to_string(),
                    repo: "org/model".to_string(),
                    revision: None,
                },
            ],
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();
        let job = wait_terminal(&puller, job_id, 10_000).await;
        assert_eq!(job.status, JobStatus::Completed, "回退后那个源要能成");
        assert_eq!(
            job.source_used.as_deref(),
            Some("dummy"),
            "必须回报**实际**用的那个源"
        );
        let reason = job.fallback_reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains("unreachable"),
            "回退理由必须点名那个被拒的源（否则客户端不知道自己下的是哪一份）: {reason}"
        );
    }

    /// ⚠️ **点名了源 ⇒ ⇒ 只用它**（2026-12-17「指定源」那一刀）—— 不可达就
    /// **失败**，**不**偷偷换成另一个源。
    #[tokio::test]
    async fn a_specified_source_is_the_only_one_tried() {
        let downloads = Arc::new(AtomicUsize::new(0));
        let mut registry = SourceRegistry::new();
        registry.register(Arc::new(UnreachableSource));
        registry.register(Arc::new(DummySource {
            downloads: downloads.clone(),
            should_fail: false,
        }));
        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "dummy:model".to_string(),
            engine: EngineType::Llm,
            id: "model".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: Some("unreachable".to_string()),
            candidates: vec![
                SourceCandidate {
                    source_id: "unreachable".to_string(),
                    repo: "org/model".to_string(),
                    revision: None,
                },
                SourceCandidate {
                    source_id: "dummy".to_string(),
                    repo: "org/model".to_string(),
                    revision: None,
                },
            ],
            source_requested: "unreachable".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();
        let job = wait_terminal(&puller, job_id, 10_000).await;
        assert_eq!(job.status, JobStatus::Failed, "点名了不可达的源 ⇒ ⇒ 失败");
        assert!(
            job.error.as_deref().unwrap_or_default().contains("unreachable"),
            "失败必须带原因"
        );
        assert_eq!(
            downloads.load(Ordering::SeqCst),
            0,
            "点名了源就**不许**动别的源"
        );
    }

    /// ⚠️⚠️ **幂等**（2026-12-17「同一模型重复发起要幂等」那一刀）—— 同一枚
    /// 模型发起两次 ⇒ ⇒ **同一个任务 id** ⇒ ⇒ 客户端拿它去查进度。
    #[tokio::test]
    async fn starting_the_same_model_twice_returns_the_same_job() {
        let mut registry = SourceRegistry::new();
        registry.register(Arc::new(SlowSource));
        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let mut req = PullRequest {
            reference: "slow:big-model".to_string(),
            engine: EngineType::Llm,
            id: "big-model".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: None,
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let first = puller.pull(req.clone()).await.unwrap();
        req.revision = None;
        let second = puller.pull(req).await.unwrap();
        assert_eq!(
            first, second,
            "同一枚模型重复发起 ⇒ ⇒ 必须返回**同一个**任务（不许起第二个写者）"
        );
        assert_eq!(puller.list_all().len(), 1, "只应有一个在跑的任务");
    }

    /// ⚠️⚠️ **进度不变量**（2026-12-17「进度字段不变量」那一刀）—— 字节
    /// **单调不减**、**不超过总量**、完成后**带摘要且校验过**。
    #[tokio::test]
    async fn the_progress_numbers_hold_their_invariants() {
        let sent = Arc::new(AtomicUsize::new(0));
        let mut registry = SourceRegistry::new();
        registry.register(Arc::new(ProgressSource { sent: sent.clone() }));
        let puller = Puller::new(registry);
        let tmp = TempDir::new().unwrap();

        let req = PullRequest {
            reference: "progress:test".to_string(),
            engine: EngineType::Llm,
            id: "test".to_string(),
            revision: None,
            dest_dir: tmp.path().to_path_buf(),
            source_override: None,
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();
        let job = wait_terminal(&puller, job_id, 10_000).await;
        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!(job.bytes_downloaded, 1024);
        let total = job.total_bytes.expect("总量必须已知");
        assert!(
            job.bytes_downloaded <= total,
            "已下载字节**不许**超过总字节（{} > {}）",
            job.bytes_downloaded,
            total
        );
        let percent = job.percent().expect("总量已知 ⇒ ⇒ 百分比算得出");
        assert!((0.0..=100.0).contains(&percent), "百分比不许越界: {percent}");
        assert!(job.is_terminal(), "完成 ⇒ ⇒ 终态");
        assert!(!job.retryable(), "完成 ⇒ ⇒ 不是失败");
        assert!(job.error.is_none(), "成功 ⇒ ⇒ 没有错误");
        // ⚠️ **速度与剩余**（2026-12-17「进度要能算速度与剩余」）——
        assert!(job.elapsed_s() >= 0.0);
        // ⚠️ **用时为 0 ⇒ ⇒ 速度无定义**（分母是 0）⇒ ⇒ ⇒ 报「空」而不是报 0
        // ⇒ ⇒ ⇒（假源故意花 5 ms ⇒ ⇒ ⇒ 这一格走的是「算得出」那条路）
        assert!(
            job.elapsed_s() > 0.0,
            "假源花了几毫秒 ⇒ ⇒ 用时必须可测"
        );
        assert!(job.speed_bps().is_some(), "下过字节 ⇒ ⇒ 速度算得出");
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
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();
        let job = wait_terminal(&puller, job_id, 10_000).await;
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
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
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
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
        };
        let job_id = puller.pull(req).await.unwrap();

        // Wait for the spawned task to drain the channel + finish.
        let job = wait_terminal(&puller, job_id, 10_000).await;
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
            candidates: Vec::new(),
            source_requested: "auto".to_string(),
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
                candidates: Vec::new(),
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
        // ⚠️ **轮询到终态**（不许固定睡眠去赛跑）—— 见 wait_terminal 的说明。
        let mut waited = 0u64;
        let jobs = loop {
            let jobs = puller.list_all();
            if jobs.len() == 1 && jobs[0].is_terminal() {
                break jobs;
            }
            if waited >= 10_000 {
                panic!("续跑的任务在 10 s 内没到终态（等不到终态 ⇒ ⇒ 这一格判不了）");
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            waited += 10;
        };
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].status, JobStatus::Completed);
    }
}
