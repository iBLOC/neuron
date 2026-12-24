//! Real Candle-backed Rerank runtime for BGE-reranker-style cross-encoders.
//!
//! Loads a `XLMRobertaForSequenceClassification` model (e.g. BAAI/bge-reranker-base)
//! and produces [0, 1]-normalized relevance scores via sigmoid.
//!
//! Enable with: `NEURON_RERANK_RUNTIME=candle` and set `NEURON_RERANK_MODEL_PATH`
//! to a directory containing config.json, tokenizer.json, and model.safetensors.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use candle::{DType, Device, Tensor};
use candle_transformers::models::xlm_roberta::{
    Config as XLMRobertaConfig, XLMRobertaForSequenceClassification,
};
use tokenizers::Tokenizer;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, ModelInfo, NeuronError};

use super::{RerankRequest, RerankResponse, RerankResult, RerankRuntime, RerankUsage};

const DEFAULT_MAX_LENGTH: usize = 512;

pub struct CandleRerankRuntime {
    inner: Arc<Mutex<Option<LoadedModel>>>,
}

struct LoadedModel {
    model: Arc<XLMRobertaForSequenceClassification>,
    tokenizer: Tokenizer,
    device: Device,
}

impl CandleRerankRuntime {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
        }
    }

    /// **加载面按注册面那份根找盘上目录**（2026-12-07 真机撞出来的第三层）。
    ///
    /// ⚠️ 老路（`load()`）用 env 那一层；生产路
    /// （`load_with_roots()`）用**注册面递下来的那份根**
    /// ⇒ ⇒ 两面判成同一个结论。
    ///
    /// ⚠️ 只剩**本文件的判据**在用（生产路走 `load_with_roots`）⇒ ⇒ 标
    /// `#[cfg(test)]` ⇒ ⇒ 非测试构建里它是死代码 ⇒ ⇒ 不许留告警。
    #[cfg(test)]
    fn resolve_model_path(model: &str) -> Result<PathBuf, String> {
        super::resolve_rerank_model_dir(model, &super::rerank_model_roots())
    }

    fn map_device(device: &DeviceSelection, device_index: u32) -> Result<Device, String> {
        let _ = device_index; // 默认档（没编 cuda／metal）用不上它 ⇒ ⇒ 显式认领
        match device {
            DeviceSelection::Cpu => Ok(Device::Cpu),
            DeviceSelection::Nvidia => {
                #[cfg(feature = "cuda")]
                {
                    Device::new_cuda(device_index as usize).map_err(|e| format!("cuda: {}", e))
                }
                #[cfg(not(feature = "cuda"))]
                {
                    Err("CUDA not enabled. Rebuild with --features cuda".to_string())
                }
            }
            DeviceSelection::Apple => {
                #[cfg(feature = "metal")]
                {
                    Device::new_metal(device_index as usize).map_err(|e| format!("metal: {}", e))
                }
                #[cfg(not(feature = "metal"))]
                {
                    Err("Metal not enabled. Rebuild with --features metal".to_string())
                }
            }
            DeviceSelection::Auto | DeviceSelection::Vulkan => Ok(Device::Cpu),
            // ⚠ 2026-12-13：新档位（DirectML／OpenVINO／NNAPI／QNN／NPU／ROCm／AMD）
            // **不是 candle 那条腿的档位** ⇒ ⇒ 响亮失败，不许悄悄回落 CPU
            // （悄悄回落＝「界面说在 GPU 上跑、实际在 CPU 上跑」＝失败长得像成功）。
            DeviceSelection::DirectMl
            | DeviceSelection::OpenVino
            | DeviceSelection::Nnapi
            | DeviceSelection::Qnn
            | DeviceSelection::Npu
            | DeviceSelection::Rocm
            | DeviceSelection::Amd => Err(
                "DirectML/OpenVINO/NNAPI/QNN/NPU/ROCm/AMD tiers are not candle tiers -- \
                 this leg runs on CPU/CUDA/Metal only"
                    .to_string(),
            ),
        }
    }
}

impl Default for CandleRerankRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl CandleRerankRuntime {
    /// **加载面按注册面那份根找盘上目录**（生产入口；2026-12-07 真机撞出来的第三层）。
    ///
    /// ⚠️ **为什么必须递根进来**（而不是各腿自己读环境）：注册面（懒注册）用的是
    /// `config.model_dirs`（大脑启动时由 `NEURON_MODELS_DIR` 指到宿主给的
    /// `<data_dir>/models`）⇒ ⇒ 加载面若用别的根 ⇒ ⇒ **同一个模型在两个决策里被判成
    /// 两个相反的结论** ⇒ ⇒ 「引擎注册上了、权重找不到」。
    pub async fn load_with_roots(
        model: &str,
        device: &DeviceSelection,
        roots: &[PathBuf],
    ) -> ChatResult<Box<dyn RerankRuntime>> {
        let path =
            super::resolve_rerank_model_dir(model, roots).map_err(NeuronError::not_implemented)?;
        if !path.is_dir() {
            return Err(NeuronError::not_implemented(format!(
                "rerank model dir not found: {}",
                path.display()
            )));
        }
        super::validate_rerank_model_dir(&path).map_err(NeuronError::not_implemented)?;
        // ⚠ **卡级序号**（2026-12-24 第 0 期）—— 默认 0 ⇒ ⇒ **行为逐字不变**。
        let device_index = crate::accel::requested_device_index();
        let dev = Self::map_device(device, device_index).map_err(NeuronError::not_implemented)?;

        let config_path = path.join("config.json");
        let config_data = std::fs::read_to_string(&config_path)
            .map_err(|e| NeuronError::not_implemented(format!("read config.json: {}", e)))?;
        let config: XLMRobertaConfig = serde_json::from_str(&config_data)
            .map_err(|e| NeuronError::not_implemented(format!("parse config.json: {}", e)))?;

        let tokenizer_path = path.join("tokenizer.json");
        let tokenizer = Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| NeuronError::not_implemented(format!("load tokenizer: {}", e)))?;

        let safetensors_path = path.join("model.safetensors");
        let vb = unsafe {
            crate::candle_compat::from_mmaped_safetensors(&[&safetensors_path], DType::F32, &dev)
        }
        .map_err(|e| NeuronError::not_implemented(format!("load safetensors: {}", e)))?;

        let num_labels = 1;
        let model = XLMRobertaForSequenceClassification::new(num_labels, &config, vb)
            .map_err(|e| NeuronError::not_implemented(format!("build model: {}", e)))?;

        let runtime = CandleRerankRuntime::new();
        *runtime.inner.lock().unwrap() = Some(LoadedModel {
            model: Arc::new(model),
            tokenizer,
            device: dev,
        });
        Ok(Box::new(runtime))
    }
}

#[async_trait]
impl RerankRuntime for CandleRerankRuntime {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn RerankRuntime>>
    where
        Self: Sized,
    {
        // 老路（没有递进来的根）⇒ ⇒ 自己读 env 那一层；生产路见 `load_with_roots`。
        Self::load_with_roots(model, device, &super::rerank_model_roots()).await
    }

    async fn rerank(&self, req: RerankRequest) -> ChatResult<RerankResponse> {
        if req.documents.is_empty() {
            return Err(NeuronError::invalid_input("documents cannot be empty"));
        }

        let (model, tokenizer, device) = {
            let inner = self.inner.lock().unwrap();
            let loaded = inner.as_ref().ok_or_else(|| {
                NeuronError::not_initialized("CandleRerankRuntime not loaded. Call load() first.")
            })?;
            (
                Arc::clone(&loaded.model),
                loaded.tokenizer.clone(),
                loaded.device.clone(),
            )
        };

        let return_docs = req.return_documents.unwrap_or(true);
        let mut results = Vec::with_capacity(req.documents.len());

        for (i, doc) in req.documents.iter().enumerate() {
            // ⚠️ **成对编码走共用入口**（`super::encode_rerank_pair`）⇒ ⇒ 分隔符由
            // tokenizer 自己的 pair 模板决定（上游口径 `<s> A </s> </s> B </s>`）
            // ⇒ ⇒ 不许在这里「各自 encode 再拼接」（那会多一个 `<s>`、少一个 `</s>`）。
            let (mut input_ids, mut attention_mask, mut token_type_ids) =
                super::encode_rerank_pair(&tokenizer, req.query.as_str(), doc.as_str())
                    .map_err(NeuronError::not_implemented)?;

            if input_ids.len() > DEFAULT_MAX_LENGTH {
                input_ids.truncate(DEFAULT_MAX_LENGTH);
                attention_mask.truncate(DEFAULT_MAX_LENGTH);
                token_type_ids.truncate(DEFAULT_MAX_LENGTH);
            }

            let input_tensor = Tensor::new(input_ids.as_slice(), &device)
                .map_err(|e| NeuronError::not_implemented(format!("input tensor: {}", e)))?
                .unsqueeze(0)
                .map_err(|e| NeuronError::not_implemented(format!("unsqueeze input: {}", e)))?;
            let mask_tensor = Tensor::new(attention_mask.as_slice(), &device)
                .map_err(|e| NeuronError::not_implemented(format!("mask tensor: {}", e)))?
                .unsqueeze(0)
                .map_err(|e| NeuronError::not_implemented(format!("unsqueeze mask: {}", e)))?;
            let token_type_tensor = Tensor::new(token_type_ids.as_slice(), &device)
                .map_err(|e| NeuronError::not_implemented(format!("token_type tensor: {}", e)))?
                .unsqueeze(0)
                .map_err(|e| {
                    NeuronError::not_implemented(format!("unsqueeze token_type: {}", e))
                })?;

            let output = model
                .forward(&input_tensor, &mask_tensor, &token_type_tensor)
                .map_err(|e| NeuronError::not_implemented(format!("forward: {}", e)))?;

            let logits: Vec<Vec<f32>> = output
                .to_vec2::<f32>()
                .map_err(|e| NeuronError::not_implemented(format!("to_vec2: {}", e)))?;
            let logit = logits
                .first()
                .and_then(|row| row.first())
                .copied()
                .ok_or_else(|| {
                    NeuronError::not_implemented(String::from(
                        "Failed to extract logit from model output",
                    ))
                })?;

            let score = 1.0 / (1.0 + (-logit).exp());

            results.push(RerankResult {
                index: i,
                relevance_score: score,
                document: if return_docs { Some(doc.clone()) } else { None },
            });
        }

        results.sort_by(|a, b| {
            b.relevance_score
                .partial_cmp(&a.relevance_score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.index.cmp(&b.index))
        });

        if let Some(k) = req.top_n {
            results.truncate(k.min(results.len()));
        }

        let usage = RerankUsage::estimate(&req.query, &req.documents);
        Ok(RerankResponse::new(req.model, results, usage))
    }

    fn list_models(&self) -> Vec<ModelInfo> {
        let mut info = ModelInfo::new("bge-reranker-base", "neuron-candle");
        info.capabilities = Some(vec!["rerank".to_string()]);
        vec![info]
    }

    fn name(&self) -> &str {
        "candle-rerank"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_without_env_returns_useful_error() {
        unsafe { std::env::remove_var("NEURON_RERANK_MODEL_PATH") };
        // ⚠️ **显式空根** ⇒ ⇒ 与本机模型库里有没有那枚权重无关（旧写法靠
        // env 缺席来「保证失败」⇒ ⇒ 一旦本机下了权重就假红）。
        let result = crate::rerank::resolve_rerank_model_dir_in(&[], "bge-reranker-base");
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(
            err.contains("NEURON_RERANK_MODEL_PATH"),
            "Error should mention NEURON_RERANK_MODEL_PATH, got: {}",
            err
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_with_valid_env_path_returns_ok() {
        let dir =
            std::env::temp_dir().join(format!("neuron-rerank-resolve-ok-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("config.json"), b"{}").expect("write config");
        std::fs::write(dir.join("tokenizer.json"), b"{}").expect("write tokenizer");
        std::fs::write(dir.join("model.safetensors"), b"fake").expect("write weights");
        unsafe { std::env::set_var("NEURON_RERANK_MODEL_PATH", &dir) };

        let result = CandleRerankRuntime::resolve_model_path("bge-reranker-base");
        let _ = std::fs::remove_dir_all(&dir);
        unsafe { std::env::remove_var("NEURON_RERANK_MODEL_PATH") };

        assert!(result.is_ok(), "expected Ok, got: {result:?}");
        assert_eq!(result.unwrap(), dir);
    }

    #[test]
    fn test_candle_rerank_name() {
        let runtime = CandleRerankRuntime::new();
        assert_eq!(runtime.name(), "candle-rerank");
    }

    #[test]
    fn test_candle_rerank_list_models_returns_bge_reranker_base() {
        let runtime = CandleRerankRuntime::new();
        let models = runtime.list_models();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "bge-reranker-base");
    }

    #[tokio::test]
    #[serial_test::serial]
    async fn test_candle_rerank_rerank_returns_not_initialized() {
        let runtime = CandleRerankRuntime::new();
        let req = RerankRequest::new("bge-reranker-base", "q", vec!["a".to_string()]);
        let result = runtime.rerank(req).await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert_eq!(err.error_type, "not_initialized");
    }
}
