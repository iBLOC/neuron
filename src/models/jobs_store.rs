//! 「**未完成的下载任务**」落盘 —— 让下载**跨进程生命周期**续上。
//!
//! ## 为什么要有这一层（2026-12-05「后台下载／断点续传」那一刀）
//!
//! ⚠️ **断点续传此前只活在一个进程的命里**：字节级的续传（`.part` ＋
//! `Range`）与「整文件跳过」都靠**盘上留着上一次的进度**⇒ ⇒ 那一格
//! 本来就跨重启成立；**但「谁去发起那一次重试」没人管** ⇒ ⇒ App 被系统
//! 杀掉 ⇒ 任务**连同任务表一起消失** ⇒ ⇒ 用户重开 App 看到的是「没有
//! 在下的东西」⇒ ⇒ 他得自己再点一次 ⇒ ⇒ 「后台下载」在真机上等于
//! 「必须有人盯着」。
//!
//! ⇒ ⇒ 这一层把**未完成的任务**写成一张表 ⇒ ⇒ 大脑一启动就把它读回来
//! ⇒ ⇒ **续跑**（`.part` 还在 ⇒ ⇒ 从断点接着下）⇒ ⇒ 「杀掉 App 再打开，
//! 下载自己继续」这一格成立。
//!
//! ## ⚠️ **取消过的任务不许被自动续跑**
//!
//! 用户按了取消 ⇒ ⇒ 那条任务**从表里删掉** ⇒ ⇒ 重启后不会自己复活
//! （否则「取消」在跨重启这一格又是装样子的）。
//!
//! ## ⚠️ **表读不出来不许挡住大脑启动**
//!
//! 任务表是**辅助**信息 ⇒ ⇒ 读不动 / 坏了 ⇒ ⇒ 当作「没有未完成任务」
//! ⇒ ⇒ 大脑照常启动（一个坏 JSON 不该让整台机器起不来）⇒ ⇒ 但要出声
//! （eprintln）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::registry::EngineType;

/// 一条**未完成**的下载任务 —— 够「续跑」所需的最少信息。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingJob {
    /// 原始引用（`huggingface:owner/name` 那种带前缀的整串）。
    pub reference: String,
    pub engine: EngineType,
    /// 模型 id（目录名那一层）。
    pub id: String,
    #[serde(default)]
    pub revision: Option<String>,
    /// 落点目录（绝对路径）。
    pub dest_dir: PathBuf,
    #[serde(default)]
    pub source_override: Option<String>,
    /// ⚠️ **候选源表**（2026-12-17「源选择 ＋ 回退」）—— 跨重启续跑要复原
    /// **同一套候选** ⇒ ⇒ 否则重启后可能换一个源下 ⇒ ⇒ ⇒ 客户端看到
    /// 「用的源不一样了」却没人解释。
    #[serde(default)]
    pub candidates: Vec<super::puller::SourceCandidate>,
}

/// 任务表 —— 一个 JSON 文件（**可选**：没有落点就整层不做事）。
#[derive(Debug, Clone, Default)]
pub struct JobsStore {
    path: Option<PathBuf>,
}

impl JobsStore {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self { path }
    }

    /// 任务表在模型库根下的默认落点。
    ///
    /// ⚠️ **藏在模型库根里**（不是 `<root>/llm/` 那种引擎目录）⇒ ⇒
    /// 注册面扫模型目录时看不见它（扫描只看 `<root>/<engine>/<id>/`）⇒ ⇒
    /// 不会把一张表当成「一个模型」。
    pub fn default_path(model_root: &Path) -> PathBuf {
        model_root.join(".pull-jobs.json")
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// 读任务表 —— **读不动就当空**（不许因此挡住大脑启动）。
    pub fn load(&self) -> Vec<PendingJob> {
        let Some(path) = &self.path else {
            return Vec::new();
        };
        let raw = match std::fs::read_to_string(path) {
            Ok(r) => r,
            Err(e) => {
                // 「文件不在」是常态（第一次跑）⇒ ⇒ 不出声。
                if e.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("[neuron] pull jobs table unreadable ({e}) ⇒ ⇒ 当作没有未完成任务");
                }
                return Vec::new();
            }
        };
        match serde_json::from_str::<Vec<PendingJob>>(&raw) {
            Ok(jobs) => jobs,
            Err(e) => {
                eprintln!("[neuron] pull jobs table corrupt ({e}) ⇒ ⇒ 当作没有未完成任务");
                Vec::new()
            }
        }
    }

    /// 写任务表 —— **先写临时文件再改名**（⇒ ⇒ 断电/被杀不会留下半张表）。
    pub fn save(&self, jobs: &[PendingJob]) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let raw = serde_json::to_string_pretty(jobs)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, raw)?;
        // Windows 的 rename 不覆盖已存在文件 ⇒ ⇒ 先删再改。
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(reference: &str) -> PendingJob {
        PendingJob {
            reference: reference.to_string(),
            engine: EngineType::Llm,
            id: "qwen3-0.6b".to_string(),
            revision: None,
            dest_dir: PathBuf::from("/models/llm/qwen3-0.6b"),
            source_override: None,
            candidates: Vec::new(),
        }
    }

    /// ⚠️ **表能存能读**（续跑的事实基础）。
    #[test]
    fn the_table_round_trips() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = JobsStore::new(Some(dir.path().join(".pull-jobs.json")));
        assert!(store.load().is_empty(), "第一次读是空的");
        store.save(&[job("modelscope:Qwen/Qwen3-0.6B")]).unwrap();
        let loaded = store.load();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].reference, "modelscope:Qwen/Qwen3-0.6B");
        assert_eq!(loaded[0].engine, EngineType::Llm);
    }

    /// ⚠️ **坏表不许挡住大脑启动** ⇒ ⇒ 读不出来就当空。
    #[test]
    fn a_corrupt_table_reads_as_empty() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join(".pull-jobs.json");
        std::fs::write(&path, b"{not json").unwrap();
        let store = JobsStore::new(Some(path));
        assert!(store.load().is_empty());
    }

    /// ⚠️ **没有落点 ⇒ ⇒ 整层不做事**（测试里的 Puller 就是这种）。
    #[test]
    fn a_store_without_a_path_is_a_no_op() {
        let store = JobsStore::new(None);
        assert!(store.load().is_empty());
        store.save(&[job("x")]).unwrap();
        assert!(store.load().is_empty());
    }
}
