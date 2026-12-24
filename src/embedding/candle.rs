//! Candle-based BERT-family embedding runtime — the real
//! implementation behind `sentence-transformers/all-MiniLM-L6-v2`,
//! `BAAI/bge-base-en-v1.5`, `intfloat/e5-base-v2` and
//! `thenlper/gte-base`.
//!
//! ⚠️ **加载面按注册面那份根找盘上目录**（2026-12-07 真机读数驱动，与 rerank
//! 同形）：`load_with_roots()` 用**注册面递下来的 `config.model_dirs`**
//! ⇒ ⇒ **注册面与加载面判成同一个结论**。
//!
//! ⚠️ **池化口径跟着模型自带的 `1_Pooling/config.json` 走**（BGE 官方是
//! **CLS**，MiniLM／E5／GTE 是 mean）⇒ ⇒ 硬编码 mean 会让 bge 的向量与上游
//! 不一致。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use candle::{DType, Device, Tensor};
use candle_transformers::models::bert::{BertModel, Config as BertConfig};
use tokenizers::{PaddingDirection, PaddingParams, PaddingStrategy, Tokenizer};

use crate::config::DeviceSelection;
use crate::embedding::{
    EmbeddingData, EmbeddingRequest, EmbeddingResponse, EmbeddingRuntime, EmbeddingUsage,
    EmbeddingVector, EncodingFormat, PoolingMode,
};
use crate::llm::{ChatResult, ModelInfo, NeuronError};

pub struct MiniLmL6V2EmbeddingRuntime {
    inner: Arc<Mutex<Option<LoadedModel>>>,
    models: Vec<ModelInfo>,
}

struct LoadedModel {
    model: BertModel,
    tokenizer: Tokenizer,
    device: Device,
    /// **加载的是哪枚权重**（`list_models` 与回包都要说真话）。
    model_id: String,
    /// **池化口径**（跟着模型自带的 `1_Pooling/config.json` 走）。
    pooling: PoolingMode,
}

impl MiniLmL6V2EmbeddingRuntime {
    pub fn new() -> Self {
        Self::new_with_id("all-minilm-l6-v2")
    }

    /// **按被点名的 id 造运行时** ⇒ ⇒ `list_models()` 报的是**真加载的那枚**，
    /// 不是硬编码的 "all-minilm-l6-v2"（旧写法让任何模型都自称 MiniLM）。
    pub fn new_with_id(model_id: &str) -> Self {
        let mut info = ModelInfo::new(model_id, "neuron");
        info.capabilities = Some(vec!["embedding".to_string()]);
        Self {
            inner: Arc::new(Mutex::new(None)),
            models: vec![info],
        }
    }

    fn map_device_selection(device: &DeviceSelection, device_index: u32) -> Result<Device, String> {
        let _ = device_index; // 默认档（没编 cuda／metal）用不上它 ⇒ ⇒ 显式认领
        match device {
            DeviceSelection::Cpu => Ok(Device::Cpu),
            DeviceSelection::Nvidia => {
                #[cfg(feature = "cuda")]
                {
                    Device::new_cuda(device_index as usize).map_err(|e| format!("cuda: {e}"))
                }
                #[cfg(not(feature = "cuda"))]
                {
                    Err("CUDA not enabled. Rebuild with --features cuda".to_string())
                }
            }
            DeviceSelection::Apple => {
                #[cfg(feature = "metal")]
                {
                    Device::new_metal(device_index as usize).map_err(|e| format!("metal: {e}"))
                }
                #[cfg(not(feature = "metal"))]
                {
                    Err("Metal not enabled. Rebuild with --features metal".to_string())
                }
            }
            DeviceSelection::Vulkan | DeviceSelection::Auto => {
                // Auto falls back to CPU; Vulkan not yet wired.
                Ok(Device::Cpu)
            }
            // ⚠ 2026-12-13：新档位（DirectML／OpenVINO／NNAPI／QNN／NPU／ROCm／AMD）
            // **不是 candle 那条腿的档位** ⇒ ⇒ 响亮失败，不许悄悄回落 CPU。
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

    /// Mean-pool the last hidden state with the attention mask (the
    /// sentence-transformers "mean" pooling), **without** the L2 step.
    fn mean_pool(last_hidden: &Tensor, attention_mask: &Tensor) -> Result<Tensor, String> {
        // Expand [batch, seq] mask to [batch, seq, 1] for broadcast
        // mul against [batch, seq, hidden] hidden states.
        let mask3d = attention_mask
            .unsqueeze(2)
            .map_err(|e| format!("unsqueeze mask: {e}"))?
            .to_dtype(last_hidden.dtype())
            .map_err(|e| format!("cast mask dtype: {e}"))?;
        let masked = last_hidden
            .broadcast_mul(&mask3d)
            .map_err(|e| format!("apply mask: {e}"))?;
        let summed = masked.sum(1).map_err(|e| format!("sum over seq: {e}"))?;
        let counts = attention_mask
            .sum(1)
            .map_err(|e| format!("sum mask: {e}"))?
            .to_dtype(last_hidden.dtype())
            .map_err(|e| format!("cast counts dtype: {e}"))?
            .clamp(1e-9, f64::MAX)
            .map_err(|e| format!("clamp counts: {e}"))?
            .unsqueeze(1)
            .map_err(|e| format!("unsqueeze counts: {e}"))?;
        summed
            .broadcast_div(&counts)
            .map_err(|e| format!("div by counts: {e}"))
    }

    /// **CLS pooling**（`[CLS]` 那一行的隐状态）—— **BGE 家族官方口径**。
    fn cls_pool(last_hidden: &Tensor) -> Result<Tensor, String> {
        last_hidden
            .narrow(1, 0, 1)
            .map_err(|e| format!("narrow cls: {e}"))?
            .squeeze(1)
            .map_err(|e| format!("squeeze cls: {e}"))
    }

    /// **L2 归一化**（这一族四枚模型的 `modules.json` 都是 `normalize: true`）。
    fn l2_normalize(xs: &Tensor) -> Result<Tensor, String> {
        let norm_sq = xs
            .sqr()
            .map_err(|e| format!("sqr: {e}"))?
            .sum(1)
            .map_err(|e| format!("sum sqr: {e}"))?;
        let norm = norm_sq
            .sqrt()
            .map_err(|e| format!("sqrt: {e}"))?
            .clamp(1e-12, f64::MAX)
            .map_err(|e| format!("clamp norm: {e}"))?
            .unsqueeze(1)
            .map_err(|e| format!("unsqueeze norm: {e}"))?;
        xs.broadcast_div(&norm).map_err(|e| format!("l2 div: {e}"))
    }

    /// **池化 + 归一化**（口径跟着模型走 ⇒ ⇒ 不再对全族一律 mean）。
    fn pool_and_normalize(
        last_hidden: &Tensor,
        attention_mask: &Tensor,
        mode: PoolingMode,
    ) -> Result<Tensor, String> {
        let pooled = match mode {
            PoolingMode::Mean => Self::mean_pool(last_hidden, attention_mask)?,
            PoolingMode::Cls => Self::cls_pool(last_hidden)?,
        };
        Self::l2_normalize(&pooled)
    }
}

impl Default for MiniLmL6V2EmbeddingRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl MiniLmL6V2EmbeddingRuntime {
    /// **加载面按注册面那份根找盘上目录**（生产入口）。
    ///
    /// ⚠️ **为什么必须递根进来**（而不是各腿自己读环境）：注册面（懒注册）用的是
    /// `config.model_dirs`（大脑启动时由 `NEURON_MODELS_DIR` 指到宿主给的
    /// `<data_dir>/models`）⇒ ⇒ 加载面若用别的根 ⇒ ⇒ **同一个模型在两个决策里
    /// 被判成两个相反的结论** ⇒ ⇒ 「引擎注册上了、权重找不到」（真机逐字：
    /// `not_implemented: set NEURON_EMBEDDING_MODEL_PATH`，而盘上明明躺着那份
    /// 438 MB 的 bge 权重）。
    pub async fn load_with_roots(
        model: &str,
        device: &DeviceSelection,
        roots: &[PathBuf],
    ) -> ChatResult<Box<dyn EmbeddingRuntime>> {
        let path = crate::embedding::resolve_embedding_model_dir(model, roots)
            .map_err(NeuronError::not_implemented)?;
        if !path.is_dir() {
            return Err(NeuronError::not_implemented(format!(
                "embedding model dir not found: {}",
                path.display()
            )));
        }
        crate::embedding::validate_embedding_model_dir(&path)
            .map_err(NeuronError::not_implemented)?;
        // ⚠ **卡级序号**（2026-12-24 第 0 期）—— 默认 0 ⇒ ⇒ **行为逐字不变**。
        let device_index = crate::accel::requested_device_index();
        let device = Self::map_device_selection(device, device_index).map_err(NeuronError::new)?;
        let config: BertConfig = serde_json::from_slice(
            &std::fs::read(path.join("config.json"))
                .map_err(|e| NeuronError::new(format!("read config.json: {e}")))?,
        )
        .map_err(|e| NeuronError::new(format!("parse BertConfig: {e}")))?;
        let tokenizer = Tokenizer::from_file(path.join("tokenizer.json"))
            .map_err(|e| NeuronError::new(format!("load tokenizer: {e}")))?;
        // Enable batch-longest padding so `encode_batch` produces
        // encodings of identical length, ready for a single forward.
        // For all-MiniLM-L6-v2 the [PAD] token has id 0, matching
        // the model's pad embedding.
        let mut tokenizer = tokenizer;
        tokenizer.with_padding(Some(PaddingParams {
            strategy: PaddingStrategy::BatchLongest,
            direction: PaddingDirection::Right,
            pad_id: 0,
            pad_token: "[PAD]".to_string(),
            pad_type_id: 0,
            pad_to_multiple_of: None,
        }));
        let dtype = DType::F32;
        let weights_path = path.join("model.safetensors");
        let vb = unsafe {
            crate::candle_compat::from_mmaped_safetensors(&[weights_path], dtype, &device)
        }
        .map_err(|e| NeuronError::new(format!("load weights: {e}")))?;
        let bert = BertModel::load(vb, &config)
            .map_err(|e| NeuronError::new(format!("build BertModel: {e}")))?;
        let pooling = crate::embedding::pooling_mode_for_dir(&path);
        let runtime = Self::new_with_id(model);
        {
            let mut guard = runtime.inner.lock().unwrap();
            *guard = Some(LoadedModel {
                model: bert,
                tokenizer,
                device,
                model_id: model.to_string(),
                pooling,
            });
        }
        Ok(Box::new(runtime))
    }
}

#[async_trait]
impl EmbeddingRuntime for MiniLmL6V2EmbeddingRuntime {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn EmbeddingRuntime>>
    where
        Self: Sized,
    {
        // 老路（没有递进来的根）⇒ ⇒ 自己读 env 那一层；生产路见 `load_with_roots`。
        Self::load_with_roots(model, device, &crate::embedding::embedding_model_roots()).await
    }

    async fn embed(&self, req: EmbeddingRequest) -> ChatResult<EmbeddingResponse> {
        // ⚠️ **这一族不吃图** —— 拿到图文对 ⇒ ⇒ **响亮拒绝**（不许悄悄只回一个
        // 文本向量：调用方会以为图进去了，而图其实根本没参与）。
        if req.input.has_image() {
            return Err(NeuronError::invalid_input(
                "this embedding engine does not accept image input (BERT family: text only)",
            ));
        }
        let texts = req.texts();
        if texts.is_empty() || (texts.len() == 1 && texts[0].is_empty()) {
            return Err(NeuronError::invalid_input("input cannot be empty"));
        }
        let format = match &req.encoding_format {
            None => EncodingFormat::Float,
            Some(s) => EncodingFormat::parse(s).map_err(NeuronError::invalid_input)?,
        };
        let mut guard = self.inner.lock().unwrap();
        let loaded = match guard.as_mut() {
            Some(l) => l,
            None => {
                return Err(NeuronError::not_initialized(
                    "MiniLmL6V2EmbeddingRuntime: call `load()` first or set \
                     NEURON_EMBEDDING_RUNTIME=candle via run_embedded()",
                ));
            }
        };

        // Batched encode → single forward → per-row pool + L2 normalize.
        let encodings = loaded
            .tokenizer
            .encode_batch(texts.clone(), true)
            .map_err(|e| NeuronError::new(format!("tokenize batch: {e}")))?;
        let batch = encodings.len();
        let seq_len = encodings[0].get_ids().len();

        let mut all_ids: Vec<u32> = Vec::with_capacity(batch * seq_len);
        let mut all_mask: Vec<u32> = Vec::with_capacity(batch * seq_len);
        let mut all_type_ids: Vec<u32> = Vec::with_capacity(batch * seq_len);
        for enc in &encodings {
            all_ids.extend_from_slice(enc.get_ids());
            all_mask.extend_from_slice(enc.get_attention_mask());
            all_type_ids.extend_from_slice(enc.get_type_ids());
        }

        let ids_t = Tensor::new(all_ids.as_slice(), &loaded.device)
            .map_err(|e| NeuronError::new(format!("ids tensor: {e}")))?
            .reshape(&[batch, seq_len])
            .map_err(|e| NeuronError::new(format!("reshape ids: {e}")))?;
        let mask_t = Tensor::new(all_mask.as_slice(), &loaded.device)
            .map_err(|e| NeuronError::new(format!("mask tensor: {e}")))?
            .reshape(&[batch, seq_len])
            .map_err(|e| NeuronError::new(format!("reshape mask: {e}")))?;
        let type_t = Tensor::new(all_type_ids.as_slice(), &loaded.device)
            .map_err(|e| NeuronError::new(format!("type_ids tensor: {e}")))?
            .reshape(&[batch, seq_len])
            .map_err(|e| NeuronError::new(format!("reshape type_ids: {e}")))?;

        let out = loaded
            .model
            .forward(&ids_t, &type_t, Some(&mask_t))
            .map_err(|e| NeuronError::new(format!("bert forward: {e}")))?;
        let pooled =
            Self::pool_and_normalize(&out, &mask_t, loaded.pooling).map_err(NeuronError::new)?;
        let rows: Vec<Vec<f32>> = pooled
            .to_vec2()
            .map_err(|e| NeuronError::new(format!("to_vec2: {e}")))?;

        let data: Vec<EmbeddingData> = rows
            .into_iter()
            .enumerate()
            .map(|(i, vec)| EmbeddingData {
                object: "embedding".to_string(),
                index: i,
                embedding: EmbeddingVector::encode(&vec, format),
            })
            .collect();
        let usage = EmbeddingUsage::estimate(&texts);
        Ok(EmbeddingResponse::new(loaded.model_id.clone(), data, usage))
    }

    fn list_models(&self) -> Vec<ModelInfo> {
        self.models.clone()
    }

    fn name(&self) -> &str {
        "candle-embedding"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[serial_test::serial]
    async fn test_candle_embedding_load_without_env_returns_not_implemented() {
        unsafe { std::env::remove_var("NEURON_EMBEDDING_MODEL_PATH") };
        // ⚠️ **显式空根** ⇒ ⇒ 这一格**与本机模型库里有没有权重无关**
        // （旧写法靠 env 缺席来「保证失败」⇒ ⇒ 一旦本机下了权重就假红）。
        let result = MiniLmL6V2EmbeddingRuntime::load_with_roots(
            "all-minilm-l6-v2",
            &DeviceSelection::Cpu,
            &[],
        )
        .await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert_eq!(err.error_type, "not_implemented");
    }

    /// ⚠️ **加载面与注册面同源**（2026-12-07 真机读数驱动）—— 注册面在
    /// `config.model_dirs` 里找到的那份目录，**加载面必须找得到同一份**。
    ///
    /// **判据的手法**：临时目录里放一份**空壳**（只有目录，没有 config.json）
    /// ⇒ ⇒ 加载面若**按根找到了它**，错误就会说「config.json not found in
    /// <那目录>」⇒ ⇒ 若加载面仍旧只认 env，错误会是那句 env 提示 ⇒ ⇒
    /// 两句话**互斥** ⇒ ⇒ 这一格是承重的。
    #[tokio::test]
    #[serial_test::serial]
    async fn test_the_loading_face_resolves_the_dir_the_registration_face_registered() {
        unsafe { std::env::remove_var("NEURON_EMBEDDING_MODEL_PATH") };
        let tmp = std::env::temp_dir().join(format!("neuron-emb-same-{}", uuid::Uuid::new_v4()));
        let dir = tmp.join("embedding").join("bge-base-en-v1.5");
        std::fs::create_dir_all(&dir).unwrap();

        let err = MiniLmL6V2EmbeddingRuntime::load_with_roots(
            "bge-base-en-v1.5",
            &DeviceSelection::Cpu,
            &[tmp.clone()],
        )
        .await
        .err()
        .expect("空壳目录 ⇒ 加载必然失败");
        assert!(
            err.message.contains(&dir.display().to_string()),
            "加载面没找到注册面那份目录（那就还是「注册上了、权重找不到」）: {}",
            err.message
        );
        assert!(
            !err.message.contains("NEURON_EMBEDDING_MODEL_PATH"),
            "加载面还在只认 env ⇒ ⇒ 手机上永远找不到宿主给的那份权重: {}",
            err.message
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️ **两个 id 不会互相冒充**（静默错值那一族）—— env 指向**别的**模型 ⇒ ⇒
    /// 不许拿它冒充 ⇒ ⇒ 落回按 id 解析（找不到就说找不到）。
    #[tokio::test]
    #[serial_test::serial]
    async fn test_env_pointing_at_another_model_is_not_used_as_a_substitute() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-sub-{}", uuid::Uuid::new_v4()));
        let other = tmp.join("embedding").join("bge-base-en-v1.5");
        std::fs::create_dir_all(&other).unwrap();
        unsafe { std::env::set_var("NEURON_EMBEDDING_MODEL_PATH", &other) };

        let err = MiniLmL6V2EmbeddingRuntime::load_with_roots(
            "all-minilm-l6-v2",
            &DeviceSelection::Cpu,
            &[],
        )
        .await
        .err()
        .expect("env 指向别的模型 ⇒ 请求的那枚仍须失败");
        assert!(
            !err.message.contains(&other.display().to_string())
                || err.message.contains("does not name model"),
            "env 指向别的模型却被当成了替身: {}",
            err.message
        );
        assert!(
            err.message.contains("all-minilm-l6-v2"),
            "错误里要点名被请求的那枚: {}",
            err.message
        );
        unsafe { std::env::remove_var("NEURON_EMBEDDING_MODEL_PATH") };
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[tokio::test]
    async fn test_candle_embedding_embed_returns_not_initialized() {
        let runtime = MiniLmL6V2EmbeddingRuntime::new();
        let req = EmbeddingRequest::new("all-minilm-l6-v2", "hello");
        let result = runtime.embed(req).await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert_eq!(err.error_type, "not_initialized");
    }

    #[test]
    fn test_candle_embedding_name() {
        let runtime = MiniLmL6V2EmbeddingRuntime::new();
        assert_eq!(runtime.name(), "candle-embedding");
    }

    #[test]
    fn test_candle_embedding_list_models_returns_all_minilm_l6_v2() {
        let runtime = MiniLmL6V2EmbeddingRuntime::new();
        let models = runtime.list_models();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "all-minilm-l6-v2");
        assert_eq!(
            models[0].capabilities.as_ref().unwrap(),
            &vec!["embedding".to_string()]
        );
    }

    /// ⚠️ **被点名的 id 就是它自称的那个**（旧写法一律自称 "all-minilm-l6-v2"）。
    #[test]
    fn test_candle_embedding_reports_the_requested_model_id() {
        let runtime = MiniLmL6V2EmbeddingRuntime::new_with_id("bge-base-en-v1.5");
        assert_eq!(runtime.list_models()[0].id, "bge-base-en-v1.5");
    }

    /// ⚠️ **池化口径跟着模型自带的 `1_Pooling/config.json` 走** —— BGE 官方是
    /// CLS，MiniLM／E5／GTE 是 mean ⇒ ⇒ 硬编码 mean ⇒ ⇒ bge 的向量与上游不一致。
    #[test]
    fn test_pooling_mode_comes_from_the_models_own_pooling_config() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-pool-{}", uuid::Uuid::new_v4()));
        let bge = tmp.join("bge");
        std::fs::create_dir_all(bge.join("1_Pooling")).unwrap();
        std::fs::write(
            bge.join("1_Pooling").join("config.json"),
            r#"{"pooling_mode_cls_token": true, "pooling_mode_mean_tokens": false}"#,
        )
        .unwrap();
        let minilm = tmp.join("minilm");
        std::fs::create_dir_all(minilm.join("1_Pooling")).unwrap();
        std::fs::write(
            minilm.join("1_Pooling").join("config.json"),
            r#"{"pooling_mode_cls_token": false, "pooling_mode_mean_tokens": true}"#,
        )
        .unwrap();

        assert_eq!(
            crate::embedding::pooling_mode_for_dir(&bge),
            PoolingMode::Cls,
            "bge 官方是 CLS 池化"
        );
        assert_eq!(
            crate::embedding::pooling_mode_for_dir(&minilm),
            PoolingMode::Mean
        );
        // 没有 1_Pooling 目录 ⇒ ⇒ 默认 mean（这一族四枚里三枚是 mean）。
        assert_eq!(
            crate::embedding::pooling_mode_for_dir(&tmp),
            PoolingMode::Mean
        );
        std::fs::remove_dir_all(&tmp).ok();
    }
}
