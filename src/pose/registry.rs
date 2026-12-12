//! **骨骼模型注册表** —— 族 → 引擎 → 运行时，照 src/vision/registry.rs。
//!
//! * 登记面与加载面**同吃一把尺**（crate::pose::required）⇒ ⇒ 一个下了一半的
//!  目录不可能被注册上去；
//! * 跨 clone **共享**登记与已加载缓存（Arc）—— 2026-10-31 那一刀的教训：
//!  ServerState 会把注册表克隆两次，状态不共享就「注册上了、请求看不到」；
//! * 盘上目录是**懒注册**的（请求时才扫）⇒ ⇒ 下完权重不必重启。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::llm::NeuronError;

use super::required::pose_dir_status;
use super::runtime::PoseRuntime;

/// 一个登记在册的骨骼模型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredPose {
    pub model_id: String,
    pub path: PathBuf,
}

/// 骨骼运行时注册表。
pub struct PoseRuntimeRegistry {
    registered: Arc<Mutex<Vec<RegisteredPose>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<String, Arc<dyn PoseRuntime>>>>,
    roots: Arc<Vec<PathBuf>>,
}

impl Clone for PoseRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            roots: self.roots.clone(),
        }
    }
}

impl PoseRuntimeRegistry {
    /// 按**宿主交进来的那份根**建表（`config.model_dirs` —— 与其它能力族同一份
    /// 清单；嵌脑形态里由 `NEURON_MODELS_DIR` 指到 `<data_dir>/models`），并扫一遍盘。
    ///
    /// ⚠️ **不许**在这里自己读进程级 env（`NeuronConfig::model_roots()`）—— 注册面与
    /// 加载面必须吃**同一份根**，否则「引擎注册上了、权重找不到」。
    pub fn new(config: Arc<crate::config::NeuronConfig>) -> Self {
        let registry = Self::with_roots(config.model_dirs.clone());
        registry.scan();
        registry
    }

    /// 显式给根（判据用，不碰进程环境）。
    pub fn with_roots(roots: Vec<PathBuf>) -> Self {
        Self {
            registered: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            roots: Arc::new(roots),
        }
    }

    /// 扫盘登记 —— 返回**新**登记了几枚。
    ///
    /// 只登记**齐了**的目录（同一把尺）；没齐的只记一条 debug 日志。
    pub fn scan(&self) -> usize {
        let mut added = 0usize;
        for root in self.roots.iter() {
            let pose_root = root.join("pose");
            let Ok(entries) = std::fs::read_dir(&pose_root) else {
                continue;
            };
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for dir in dirs {
                let Some(model_id) = dir.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let status = pose_dir_status(&dir);
                if !status.is_complete() {
                    tracing::debug!(
                        dir = %dir.display(),
                        missing = %status.describe_missing(),
                        "pose: skipping an incomplete weight directory"
                    );
                    continue;
                }
                if self.register(model_id.to_string(), dir.clone()) {
                    added += 1;
                }
            }
        }
        added
    }

    /// 登记一枚（已存在同 id 同路径则不重复登记）。
    pub fn register(&self, model_id: String, path: PathBuf) -> bool {
        let mut registered = self.registered.lock().unwrap();
        let entry = RegisteredPose { model_id, path };
        if registered.contains(&entry) {
            return false;
        }
        if let Some(existing) = registered.iter_mut().find(|r| r.model_id == entry.model_id) {
            *existing = entry;
        } else {
            registered.push(entry);
        }
        true
    }

    pub fn list_registered(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .collect();
        ids.sort();
        ids
    }

    pub fn registered(&self) -> Vec<RegisteredPose> {
        self.registered.lock().unwrap().clone()
    }

    /// 按 id 取运行时（不在册就先扫一遍盘 —— 懒注册）。
    pub async fn runtime_for(&self, model_id: &str) -> Result<Arc<dyn PoseRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered.iter().find(|r| r.model_id == model_id).cloned()
        };
        let entry = match entry {
            Some(entry) => entry,
            None => {
                self.scan();
                let registered = self.registered.lock().unwrap();
                registered
                    .iter()
                    .find(|r| r.model_id == model_id)
                    .cloned()
                    .ok_or_else(|| {
                        NeuronError::model_not_registered(format!(
                            "{model_id} (registered: [{}]; expected weights at <model_root>/pose/{model_id}/model.onnx)",
                            registered
                                .iter()
                                .map(|r| r.model_id.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                    })?
            }
        };

        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&entry.model_id) {
            return Ok(rt.clone());
        }
        let rt = load_runtime(&entry)?;
        loaded.insert(entry.model_id.clone(), rt.clone());
        Ok(rt)
    }

    /// 不点名时的那一枚 —— 按 id 排序的第一枚（**只有一枚**时无歧义）。
    pub async fn runtime_for_default(&self) -> Result<Arc<dyn PoseRuntime>, NeuronError> {
        if self.registered.lock().unwrap().is_empty() {
            self.scan();
        }
        let ids = self.list_registered();
        let Some(first) = ids.first() else {
            return Err(NeuronError::model_not_registered(format!(
                "no pose model on disk (looked under [{}]/pose/*/model.onnx)",
                self.roots
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        };
        if ids.len() > 1 {
            tracing::info!(
                chosen = %first,
                all = %ids.join(", "),
                "pose: several models registered; the default is the first by id — pass `model` to pick one"
            );
        }
        self.runtime_for(first).await
    }
}

#[cfg(feature = "ort")]
fn load_runtime(entry: &RegisteredPose) -> Result<Arc<dyn PoseRuntime>, NeuronError> {
    let runtime = super::ort_runtime::OrtPoseRuntime::load(&entry.model_id, &entry.path)?;
    Ok(Arc::new(runtime))
}

#[cfg(not(feature = "ort"))]
fn load_runtime(_entry: &RegisteredPose) -> Result<Arc<dyn PoseRuntime>, NeuronError> {
    Err(NeuronError::not_implemented(
        "pose needs the `ort` feature (ONNX Runtime); this build does not have it",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn tmp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("neuron-pose-reg-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_model(root: &Path, id: &str, complete: bool) {
        let dir = root.join("pose").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        if complete {
            std::fs::write(dir.join("model.onnx"), b"x").unwrap();
        } else {
            std::fs::write(dir.join("model.onnx.part"), b"x").unwrap();
        }
    }

    /// **只有齐了的目录才登记**（登记面与加载面同吃一把尺）。
    #[test]
    fn only_complete_directories_are_registered() {
        let root = tmp_root("scan");
        write_model(&root, "dwpose-wholebody", true);
        write_model(&root, "half-downloaded", false);
        let registry = PoseRuntimeRegistry::with_roots(vec![root.clone()]);
        assert_eq!(registry.scan(), 1);
        assert_eq!(registry.list_registered(), ["dwpose-wholebody"]);
        // 再扫一次不重复登记。
        assert_eq!(registry.scan(), 0);
    }

    /// **克隆必须共享**登记（2026-10-31 那一刀的教训）。
    #[test]
    fn clones_share_the_registry() {
        let root = tmp_root("clone");
        write_model(&root, "dwpose-wholebody", true);
        let registry = PoseRuntimeRegistry::with_roots(vec![root.clone()]);
        let clone = registry.clone();
        clone.register("extra".to_string(), root.join("pose").join("extra"));
        assert!(registry.list_registered().contains(&"extra".to_string()));
        registry.register("another".to_string(), root.join("pose").join("another"));
        assert!(clone.list_registered().contains(&"another".to_string()));
    }

    /// 没有 pose 目录 / 空根 ⇒ ⇒ 不炸，只是没有模型。
    #[test]
    fn empty_roots_are_fine() {
        let registry = PoseRuntimeRegistry::with_roots(vec![tmp_root("empty")]);
        assert_eq!(registry.scan(), 0);
        assert!(registry.list_registered().is_empty());
    }

    /// 不认识的 id ⇒ model_not_registered（HTTP 层据此回 400，而不是悄悄换一枚）。
    #[tokio::test]
    async fn unknown_model_is_reported_not_swapped() {
        let root = tmp_root("unknown");
        write_model(&root, "dwpose-wholebody", true);
        let registry = PoseRuntimeRegistry::with_roots(vec![root.clone()]);
        // ⚠️ `Arc<dyn PoseRuntime>` 没有 Debug ⇒ ⇒ 不能用 `unwrap_err()`。
        let err = registry
            .runtime_for("nope")
            .await
            .err()
            .expect("不认识的 id 必须报错");
        assert_eq!(err.error_type, "model_not_registered");
        assert!(err.message.contains("nope"), "{}", err.message);
        assert!(err.message.contains("model.onnx"), "{}", err.message);
    }

    /// 盘上没模型时，默认那一枚也必须说清去哪找。
    #[tokio::test]
    async fn default_without_models_names_the_layout() {
        let registry = PoseRuntimeRegistry::with_roots(vec![tmp_root("nomodel")]);
        let err = registry
            .runtime_for_default()
            .await
            .err()
            .expect("盘上没有模型必须报错");
        assert_eq!(err.error_type, "model_not_registered");
        assert!(err.message.contains("pose"), "{}", err.message);
    }
}