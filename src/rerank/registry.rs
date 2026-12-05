use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{
    NeuronError, RegisteredRerank, RerankImpl, RerankRegistryKey, RerankRequest, RerankResponse,
};
use crate::config::{DeviceSelection, NeuronConfig, ResourceTracker};
use crate::llm::ModelInfo;
use crate::rerank::RerankRuntime;

pub struct RerankRuntimeRegistry {
    pub registered: Arc<Mutex<Vec<RegisteredRerank>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<RerankRegistryKey, Arc<dyn RerankRuntime>>>>,
    resources: Arc<Mutex<ResourceTracker>>,
    /// **盘上模型目录**（懒注册要用）—— 构造时留住（旧版丢弃）：
    /// 「脑重启 ⇒ 注册表空 ⇒ 下载好的权重报 ModelNotRegistered」那一族
    /// 的治法（LLM/ASR 两条腿同形）。
    config: Arc<NeuronConfig>,
}

impl Clone for RerankRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
            config: self.config.clone(),
        }
    }
}

impl RerankRuntimeRegistry {
    pub fn new(config: Arc<NeuronConfig>) -> Self {
        Self {
            registered: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            // ⚠️ **账本必须用探测值**（2026-12-05）—— `default()` 是 16 GB
            // 兜底常数，Android 余量系数（MemTotal × 0.6）从未上岗；与
            // TTS 注册表同刀接上（LLM 那条腿本来就是 `detect()`）。
            resources: Arc::new(Mutex::new(ResourceTracker::detect())),
            config,
        }
    }

    fn is_registered(&self, model_id: &str) -> bool {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.model_id == model_id)
    }

    pub fn register(
        &self,
        model_id: String,
        impl_id: RerankImpl,
        device: DeviceSelection,
        required_memory_bytes: u64,
    ) -> Result<(), NeuronError> {
        let mut res = self.resources.lock().unwrap();
        if !res.can_load(required_memory_bytes, &device) {
            let available = match &device {
                DeviceSelection::Cpu | DeviceSelection::Auto => res.available_cpu_bytes(),
                _ => res.available_gpu_bytes(),
            };
            return Err(NeuronError::new(format!(
                "InsufficientResources: model={model_id}, required={required_memory_bytes}, available={available}"
            )));
        }
        res.allocate(required_memory_bytes, &device)
            .map_err(NeuronError::new)?;

        self.registered.lock().unwrap().push(RegisteredRerank {
            model_id,
            impl_id,
            device,
            required_memory_bytes,
        });
        Ok(())
    }

    /// **id→家族映射**＝静态 catalog 那份规格（`models/catalog.rs`：
    /// bge-reranker-base / mxbai-rerank-base-v2 / jina-reranker-base-v2）
    /// ⇒ 不猜；预算沿用 **boot 注册的同一批数字**（bge 500 MB /
    /// mxbai·jina 1.5 GB）。Cohere 是 API 腿（没有盘上目录）⇒ 永远不进
    /// 懒注册。
    #[cfg(feature = "candle")]
    fn infer_rerank_registration(model_id: &str) -> Option<(RerankImpl, u64)> {
        let (impl_id, budget) = if model_id.starts_with("bge-reranker") {
            (RerankImpl::Bge, 500_000_000u64)
        } else if model_id.starts_with("mxbai-rerank") {
            (RerankImpl::Mxbai, 1_500_000_000u64)
        } else if model_id.starts_with("jina-reranker") {
            (RerankImpl::Jina, 1_500_000_000u64)
        } else {
            return None;
        };
        Some((impl_id, budget))
    }

    /// ⚠️⚠️ **盘上有 ⇒ ⇒ 自动注册**（LLM/ASR 两条腿同形）—— 脑一重启，
    /// 注册表是空的 ⇒ ⇒ 下载好的 rerank 权重报 `ModelNotRegistered`
    /// ⇒ ⇒ 「模型明明在盘上」却像「没下载」。miss 路径上扫一次
    /// `model_dirs`，命中就**就地注册**再继续解析。
    ///
    /// ⚠️ **引擎不猜**：id 不在静态 catalog 的 rerank 家族里 ⇒ ⇒ 不注册。
    fn try_register_downloaded(&self, model_id: &str) -> Result<(), String> {
        #[cfg(feature = "candle")]
        {
            if self.is_registered(model_id) {
                return Ok(());
            }
            let Some((impl_id, required)) = Self::infer_rerank_registration(model_id) else {
                return Err(format!("no downloadable rerank family for {model_id}"));
            };
            for dir in &self.config.model_dirs {
                let candidate: PathBuf = dir.join("rerank").join(model_id);
                if !candidate.is_dir() {
                    continue;
                }
                return self
                    .register(model_id.to_string(), impl_id, DeviceSelection::Auto, required)
                    .map_err(|e| e.message.clone());
            }
            Err(format!("no downloaded rerank model for {model_id}"))
        }
        #[cfg(not(feature = "candle"))]
        {
            let _ = model_id;
            Err("candle feature not enabled".to_string())
        }
    }

    pub async fn runtime_for(&self, model_id: &str) -> Result<Arc<dyn RerankRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered
                .iter()
                .find(|r| r.model_id == model_id)
                .cloned()
        };
        // ⚠️⚠️ **没注册 ⇒ ⇒ 先试「盘上有 ⇒ 自动注册」**（LLM/ASR 两条腿
        // 同形）⇒ ⇒ 脑重启后下载好的权重仍然能用。
        let entry = match entry {
            Some(e) => e,
            None => {
                let _ = self.try_register_downloaded(model_id);
                let registered = self.registered.lock().unwrap();
                registered
                    .iter()
                    .find(|r| r.model_id == model_id)
                    .cloned()
                    .ok_or_else(|| NeuronError::new(format!("ModelNotRegistered: {model_id}")))?
            }
        };

        let key = RerankRegistryKey {
            model_id: entry.model_id.clone(),
            impl_id: entry.impl_id,
            device: entry.device,
        };

        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&key) {
            return Ok(rt.clone());
        }

        let rt: Arc<dyn RerankRuntime> = match entry.impl_id {
            #[cfg(feature = "candle")]
            RerankImpl::Bge | RerankImpl::Candle => {
                let loaded = super::CandleRerankRuntime::load(&entry.model_id, &entry.device)
                    .await
                    .map_err(|e| NeuronError::new(format!("BgeRerankRuntime load failed: {e}")))?;
                Arc::from(loaded)
            }
            #[cfg(feature = "candle")]
            RerankImpl::Mxbai => {
                let loaded: Box<dyn RerankRuntime> =
                    super::MxbaiRerankRuntime::load(&entry.model_id, &entry.device)
                        .await
                        .map_err(|e| {
                            NeuronError::new(format!("MxbaiRerankRuntime load failed: {e}"))
                        })?;
                Arc::from(loaded)
            }
            #[cfg(feature = "candle")]
            RerankImpl::Jina => {
                let loaded = super::JinaRerankRuntime::load(&entry.model_id, &entry.device)
                    .await
                    .map_err(|e| NeuronError::new(format!("JinaRerankRuntime load failed: {e}")))?;
                Arc::from(loaded)
            }
            RerankImpl::Cohere => {
                let loaded = super::CohereRerankRuntime::load(&entry.model_id, &entry.device)
                    .await
                    .map_err(|e| {
                        NeuronError::new(format!("CohereRerankRuntime load failed: {e}"))
                    })?;
                Arc::from(loaded)
            }
        };

        loaded.insert(key, rt.clone());
        Ok(rt)
    }

    pub fn list_registered(&self) -> Vec<String> {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .collect()
    }

    pub fn default_runtime(&self) -> Arc<dyn RerankRuntime> {
        let first = self.registered.lock().unwrap().first().cloned();
        match first {
            Some(entry) => {
                let id = entry.model_id.clone();
                match tokio::runtime::Handle::try_current() {
                    Ok(handle) => match handle.block_on(async { self.runtime_for(&id).await }) {
                        Ok(rt) => rt,
                        Err(e) => {
                            eprintln!(
                                "[neuron] rerank: failed to load default runtime for {id}: {e}"
                            );
                            Arc::new(UnavailableRerankRuntime)
                        }
                    },
                    Err(_) => Arc::new(UnavailableRerankRuntime),
                }
            }
            None => Arc::new(UnavailableRerankRuntime),
        }
    }
}

struct UnavailableRerankRuntime;

#[async_trait]
impl RerankRuntime for UnavailableRerankRuntime {
    async fn load(_: &str, _: &DeviceSelection) -> crate::llm::ChatResult<Box<dyn RerankRuntime>>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one Rerank model",
        ))
    }
    async fn rerank(&self, _req: RerankRequest) -> crate::llm::ChatResult<RerankResponse> {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one Rerank model",
        ))
    }
    fn list_models(&self) -> Vec<ModelInfo> {
        vec![]
    }
    fn name(&self) -> &str {
        "unavailable"
    }
}

#[cfg(all(test, feature = "candle"))]
mod lazy_registration_tests {
    use super::*;

    fn with_dirs(dirs: Vec<std::path::PathBuf>) -> RerankRuntimeRegistry {
        let mut config = NeuronConfig::default();
        config.model_dirs = dirs;
        RerankRuntimeRegistry::new(Arc::new(config))
    }

    /// ⚠️ **懒注册那一格**（LLM/ASR 两条腿同形）—— 盘上有家族目录 ⇒
    /// 就地注册；id→家族的映射就是静态 catalog 那份规格。
    #[test]
    fn test_try_register_downloaded_registers_a_downloaded_family() {
        let tmp = std::env::temp_dir().join(format!("neuron-rerank-lazy-{}", std::process::id()));
        let dir = tmp.join("rerank").join("bge-reranker-base");
        std::fs::create_dir_all(&dir).unwrap();
        let reg = with_dirs(vec![tmp.clone()]);

        assert!(!reg.is_registered("bge-reranker-base"));
        reg.try_register_downloaded("bge-reranker-base")
            .expect("盘上有目录 ⇒ 就地注册");
        let entry = reg
            .registered
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.model_id == "bge-reranker-base")
            .cloned()
            .unwrap();
        assert_eq!(entry.impl_id, RerankImpl::Bge);
        assert_eq!(entry.required_memory_bytes, 500_000_000);
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// 负控两支：未知家族不许注册（引擎不猜）；盘上没有 ⇒ 照旧失败。
    #[test]
    fn test_try_register_downloaded_refuses_unknown_family_and_missing_dir() {
        let tmp = std::env::temp_dir().join(format!("neuron-rerank-lazy-x-{}", std::process::id()));
        let dir = tmp.join("rerank").join("totally-unknown-rerank");
        std::fs::create_dir_all(&dir).unwrap();
        let reg = with_dirs(vec![tmp.clone()]);

        let err = reg
            .try_register_downloaded("totally-unknown-rerank")
            .unwrap_err();
        assert!(
            err.contains("no downloadable rerank family"),
            "未知家族不许注册: {err}"
        );
        assert!(!reg.is_registered("totally-unknown-rerank"));

        let err = reg.try_register_downloaded("jina-reranker-base-v2").unwrap_err();
        assert!(
            err.contains("no downloaded rerank model"),
            "盘上没有 ⇒ 照旧失败: {err}"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }
}
