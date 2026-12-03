use std::collections::HashMap;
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
}

impl Clone for RerankRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
        }
    }
}

impl RerankRuntimeRegistry {
    pub fn new(_config: Arc<NeuronConfig>) -> Self {
        Self {
            registered: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            resources: Arc::new(Mutex::new(ResourceTracker::default())),
        }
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

    pub async fn runtime_for(&self, model_id: &str) -> Result<Arc<dyn RerankRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered
                .iter()
                .find(|r| r.model_id == model_id)
                .cloned()
                .ok_or_else(|| NeuronError::new(format!("ModelNotRegistered: {model_id}")))?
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
