use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{
    EmbeddingImpl, EmbeddingRegistryKey, EmbeddingRequest, EmbeddingResponse, NeuronError,
    RegisteredEmbedding,
};
use crate::config::{DeviceSelection, NeuronConfig, ResourceTracker};
use crate::embedding::EmbeddingRuntime;
use crate::llm::ModelInfo;

#[cfg(feature = "candle")]
use crate::embedding::candle::MiniLmL6V2EmbeddingRuntime;

#[cfg(feature = "candle")]
use crate::embedding::gemma2::runtime::EmbeddingGemma2Runtime;

pub struct EmbeddingRuntimeRegistry {
    pub registered: Arc<Mutex<Vec<RegisteredEmbedding>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<EmbeddingRegistryKey, Arc<dyn EmbeddingRuntime>>>>,
    resources: Arc<Mutex<ResourceTracker>>,
    /// **盘上模型目录**（懒注册要用）—— 构造时留住（旧版丢弃）：
    /// 「脑重启 ⇒ 注册表空 ⇒ 下载好的权重报 ModelNotRegistered」那一族
    /// 的治法（LLM/ASR 两条腿同形）。
    config: Arc<NeuronConfig>,
}

impl Clone for EmbeddingRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
            config: self.config.clone(),
        }
    }
}

impl EmbeddingRuntimeRegistry {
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
        impl_id: EmbeddingImpl,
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

        self.registered.lock().unwrap().push(RegisteredEmbedding {
            model_id,
            impl_id,
            device,
            required_memory_bytes,
        });
        Ok(())
    }

    /// **从盘上目录推引擎与预算**（ASR 那条腿同形：从**盘上的事实**推，
    /// 不猜）—— 三个族都住在 `embedding/{id}/`：
    ///
    /// ① **GGUF 那一族（llama.cpp）**：目录里有 `*.gguf` ⇒ ⇒ GGUF
    ///    ⇒ ⇒ 预算按**盘上字节**算（主权重 ＋ 投影器 ＋ 256 MB 余量）
    ///    ⇒ ⇒ 「本机装不下」在**注册面**就暴露，而不是等推理时 OOM；
    /// ② candle 两族：读 `config.json`，写着 gemma 家族 ⇒ Gemma2，
    ///    其余 ⇒ Candle/MiniLM；预算沿用 **boot 注册的同一批数字**
    ///    （MiniLM 200 MB / Gemma2 1.7 GB）。
    fn infer_embedding_registration(dir: &std::path::Path) -> Option<(EmbeddingImpl, u64)> {
        if !dir.is_dir() {
            return None;
        }
        #[cfg(feature = "llamacpp")]
        {
            if crate::embedding::gguf::discover_gguf_pair(dir).is_ok() {
                return Some((
                    EmbeddingImpl::Gguf,
                    crate::embedding::gguf::estimate_memory_bytes(dir),
                ));
            }
        }
        #[cfg(feature = "candle")]
        {
            let config = std::fs::read_to_string(dir.join("config.json")).ok()?;
            if config.to_lowercase().contains("gemma") {
                Some((EmbeddingImpl::Gemma2, 1_700_000_000))
            } else {
                Some((EmbeddingImpl::Candle, 200_000_000))
            }
        }
        #[cfg(not(feature = "candle"))]
        {
            None
        }
    }

    /// ⚠️⚠️ **盘上有 ⇒ ⇒ 自动注册**（LLM/ASR 两条腿同形）—— 脑一重启，
    /// 注册表是空的 ⇒ ⇒ 下载好的 embedding 权重报 `ModelNotRegistered`
    /// ⇒ ⇒ 「模型明明在盘上」却像「没下载」。miss 路径上扫一次
    /// `model_dirs`，命中就**就地注册**再继续解析。
    fn try_register_downloaded(&self, model_id: &str) -> Result<(), String> {
        #[cfg(any(feature = "candle", feature = "llamacpp"))]
        {
            if self.is_registered(model_id) {
                return Ok(());
            }
            for dir in &self.config.model_dirs {
                let candidate: PathBuf = dir.join("embedding").join(model_id);
                let Some((impl_id, required)) = Self::infer_embedding_registration(&candidate)
                else {
                    continue;
                };
                return self
                    .register(
                        model_id.to_string(),
                        impl_id,
                        DeviceSelection::Auto,
                        required,
                    )
                    .map_err(|e| e.message.clone());
            }
            Err(format!("no downloaded embedding model for {model_id}"))
        }
        #[cfg(not(any(feature = "candle", feature = "llamacpp")))]
        {
            let _ = model_id;
            Err("no embedding engine enabled (candle / llamacpp)".to_string())
        }
    }

    /// ⚠️ **族前缀归一** —— `embedding/<id>` ≡ `<id>`。
    ///
    /// ⚠️ **为什么有这一格**（2026-12-13 真机读数驱动）：`/v1/models` 里
    /// embedding 行的 id 是**带前缀**的（`state.rs:1503` 拼的 `embedding/<id>`）
    /// ⇒ ⇒ 客户端**照抄那一行**去调 `/v1/embeddings` 会被 404 拒掉
    /// （真机逐字：`ModelNotRegistered: embedding/wemm-embedding-2b`）。
    /// ⇒ ⇒ llm 那条腿早就有同款归一（`src/server/dispatch.rs:424` 的
    /// `llm_bare_id`：`llm/<id>` ≡ `<id>`）⇒ ⇒ 这里**照着做**，
    /// 不是新造规矩，是把族内口径补齐。
    pub fn embedding_bare_id(requested: &str) -> &str {
        requested.strip_prefix("embedding/").unwrap_or(requested)
    }

    pub async fn runtime_for(
        &self,
        model_id: &str,
    ) -> Result<Arc<dyn EmbeddingRuntime>, NeuronError> {
        // ⚠️ **族前缀归一**（见 `embedding_bare_id`）—— 精确 id 优先，
        // 剥掉 `embedding/` 前缀的那一份次之。
        let bare_id = Self::embedding_bare_id(model_id);
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered
                .iter()
                .find(|r| r.model_id == model_id || r.model_id == bare_id)
                .cloned()
        };
        // ⚠️⚠️ **没注册 ⇒ ⇒ 先试「盘上有 ⇒ 自动注册」**（LLM/ASR 两条腿
        // 同形）⇒ ⇒ 脑重启后下载好的权重仍然能用。
        //
        // ⚠️⚠️ **懒注册为什么没成，要能出仓**（2026-12-07 真机读数驱动，与 rerank
        // 同款）：旧写法 `let _ = self.try_register_downloaded(model_id);` 把原因
        // **整个丢掉** ⇒ ⇒「盘上有目录却注册不上」被报成一句
        // `ModelNotRegistered: xxx` ⇒ ⇒ 真因出不了仓。
        let entry = match entry {
            Some(e) => e,
            None => {
                let lazy = self.try_register_downloaded(bare_id).err();
                let registered = self.registered.lock().unwrap();
                registered
                    .iter()
                    .find(|r| r.model_id == model_id || r.model_id == bare_id)
                    .cloned()
                    .ok_or_else(|| {
                        NeuronError::new(match lazy {
                            Some(why) => {
                                format!("ModelNotRegistered: {model_id}（懒注册失败：{why}）")
                            }
                            None => format!("ModelNotRegistered: {model_id}"),
                        })
                    })?
            }
        };

        let key = EmbeddingRegistryKey {
            model_id: entry.model_id.clone(),
            impl_id: entry.impl_id,
            device: entry.device,
        };

        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&key) {
            return Ok(rt.clone());
        }

        // ⚠️⚠️ **加载面用注册面同一份根**（2026-12-07 真机读数驱动）⇒ ⇒
        // 否则「注册上了、权重找不到」⇒ ⇒ 而盘上明明有那份权重（真机逐字：
        // `not_implemented: set NEURON_EMBEDDING_MODEL_PATH`）。
        let rt: Arc<dyn EmbeddingRuntime> = match entry.impl_id {
            #[cfg(feature = "candle")]
            EmbeddingImpl::Candle => {
                let loaded: Box<dyn EmbeddingRuntime> =
                    MiniLmL6V2EmbeddingRuntime::load_with_roots(
                        &entry.model_id,
                        &entry.device,
                        &self.config.model_dirs,
                    )
                    .await
                    .map_err(|e| {
                        NeuronError::new(format!("MiniLmL6V2EmbeddingRuntime load failed: {e}"))
                    })?;
                Arc::from(loaded)
            }
            #[cfg(feature = "candle")]
            EmbeddingImpl::Gemma2 => {
                let loaded: Box<dyn EmbeddingRuntime> = EmbeddingGemma2Runtime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| {
                    NeuronError::new(format!("EmbeddingGemma2Runtime load failed: {e}"))
                })?;
                Arc::from(loaded)
            }
            // ⚠️ **GGUF 那一族（llama.cpp）** —— 加载面按 GGUF 解析（**不复用**
            // `validate_embedding_model_dir` 那套 safetensors 校验：GGUF 目录
            // 里根本没有 config.json / tokenizer.json）。
            #[cfg(feature = "llamacpp")]
            EmbeddingImpl::Gguf => {
                let loaded: Box<dyn EmbeddingRuntime> =
                    crate::embedding::gguf::GgufEmbeddingRuntime::load_with_roots(
                        &entry.model_id,
                        &entry.device,
                        &self.config.model_dirs,
                    )
                    .await
                    .map_err(|e| {
                        NeuronError::new(format!("GgufEmbeddingRuntime load failed: {e}"))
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

    #[cfg(all(test, feature = "candle"))]
    fn with_dirs(dirs: Vec<std::path::PathBuf>) -> Self {
        let mut config = NeuronConfig::default();
        config.model_dirs = dirs;
        Self::new(Arc::new(config))
    }

    /// **默认 runtime** —— ⚠️⚠️ **不在这里加载**（2026-12-07 真机读数驱动）。
    ///
    /// 旧写法在**异步上下文**里 `Handle::block_on` ⇒ ⇒ **启动即 panic**
    /// （真机逐字：`panicked at src\embedding\registry.rs:224:48: Cannot start
    /// a runtime from within a runtime`）⇒ ⇒ 只要注册表里有一枚模型（哪怕只是
    /// 设了 `NEURON_EMBEDDING_RUNTIME`）⇒ ⇒ **整个大脑在 boot 时崩掉**。
    ///
    /// ⇒ ⇒ 改成**只返回 stub**：真正的加载走 `runtime_for()`（那是在 HTTP
    /// 处理器里、异步上下文里做的）⇒ ⇒ 与 LLM／decision／ocr 三族同款
    /// （见 `llm/registry.rs` 的 `default_runtime`）。
    pub fn default_runtime(&self) -> Arc<dyn EmbeddingRuntime> {
        Arc::new(UnavailableEmbeddingRuntime)
    }
}

struct UnavailableEmbeddingRuntime;

#[async_trait]
impl EmbeddingRuntime for UnavailableEmbeddingRuntime {
    async fn load(_: &str, _: &DeviceSelection) -> crate::llm::ChatResult<Box<dyn EmbeddingRuntime>>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one Embedding model",
        ))
    }
    async fn embed(&self, _req: EmbeddingRequest) -> crate::llm::ChatResult<EmbeddingResponse> {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one Embedding model",
        ))
    }
    fn list_models(&self) -> Vec<ModelInfo> {
        vec![]
    }
    fn name(&self) -> &str {
        "unavailable"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_runtime_for_unregistered_returns_error() {
        let config = Arc::new(NeuronConfig::new());
        let reg = EmbeddingRuntimeRegistry::new(config);
        let result = reg.runtime_for("nonexistent").await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(err.message.contains("ModelNotRegistered"));
    }

    /// ⚠️ **懒注册那一格**（LLM/ASR 两条腿同形）—— 盘上有模型目录 ⇒
    /// miss 路径就地注册；推断按 config.json 的事实（gemma ⇒ Gemma2，
    /// 其余 ⇒ Candle/MiniLM）。
    #[test]
    fn test_try_register_downloaded_infers_from_config() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-lazy-{}", std::process::id()));
        let dir = tmp.join("embedding").join("all-minilm-l6-v2");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"model_type": "bert"}"#).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        assert!(!reg.is_registered("all-minilm-l6-v2"));
        reg.try_register_downloaded("all-minilm-l6-v2")
            .expect("盘上有目录 ⇒ 就地注册");
        let entry = reg
            .registered
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.model_id == "all-minilm-l6-v2")
            .cloned()
            .unwrap();
        assert_eq!(entry.impl_id, EmbeddingImpl::Candle);
        assert_eq!(entry.required_memory_bytes, 200_000_000);
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn test_try_register_downloaded_infers_gemma2_from_config() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-lazy-g-{}", std::process::id()));
        let dir = tmp.join("embedding").join("embeddinggemma-2");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"model_type": "gemma2"}"#).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        reg.try_register_downloaded("embeddinggemma-2")
            .expect("盘上有目录 ⇒ 就地注册");
        let entry = reg
            .registered
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.model_id == "embeddinggemma-2")
            .cloned()
            .unwrap();
        assert_eq!(entry.impl_id, EmbeddingImpl::Gemma2);
        assert_eq!(entry.required_memory_bytes, 1_700_000_000);
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **启动即 panic 那一格**（2026-12-07 真机读数驱动）—— 旧写法在
    /// **异步上下文**里 `Handle::block_on` ⇒ ⇒ **panic** ⇒ ⇒ 一注册模型，整个
    /// 大脑在 boot 时崩掉（真机逐字：`panicked at src\embedding\registry.rs:224`）。
    ///
    /// **判据的手法**：这个测试**本身**就身处一个 tokio 运行时 ⇒ ⇒ 旧写法在
    /// 下一行就会 panic ⇒ ⇒ 这一格是承重的。
    #[tokio::test]
    async fn test_default_runtime_does_not_panic_inside_a_runtime() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-def-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join("embedding").join("all-minilm-l6-v2")).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);
        reg.register(
            "all-minilm-l6-v2".into(),
            EmbeddingImpl::Candle,
            DeviceSelection::Auto,
            // ⚠️ 只验「注册表里有一项」⇒ ⇒ 预算取极小值（不与真机的内存账本
            // 抢口径，也不受本机余量影响）。
            1_000,
        )
        .unwrap();

        // ⚠️ 这里正身处 tokio 运行时 ⇒ ⇒ 旧写法（`handle.block_on`）在这一行
        // panic ⇒ ⇒ 新写法必须只返回 stub。
        let rt = reg.default_runtime();
        assert_eq!(
            rt.name(),
            "unavailable",
            "默认 runtime 应当是 stub（真正的加载在请求路径上）"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️ **族前缀归一**（2026-12-13 真机读数驱动）—— `/v1/models` 里的 id 带
    /// `embedding/` 前缀 ⇒ ⇒ 客户端照抄那一行来调 `/v1/embeddings` 必须也能命中。
    #[test]
    fn test_embedding_bare_id_strips_family_prefix() {
        assert_eq!(
            EmbeddingRuntimeRegistry::embedding_bare_id("embedding/wemm-embedding-2b"),
            "wemm-embedding-2b"
        );
        assert_eq!(
            EmbeddingRuntimeRegistry::embedding_bare_id("wemm-embedding-2b"),
            "wemm-embedding-2b"
        );
    }

    /// ⚠️ **前缀形态也要能落到「盘上有 ⇒ 自动注册」那条路上** —— 否则
    /// 客户端照抄 `/v1/models` 的 id 会得到一句「盘上没有」（真机 404 的原样）。
    #[tokio::test]
    async fn test_prefixed_id_reaches_lazy_registration() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-pfx-{}", uuid::Uuid::new_v4()));
        let dir = tmp.join("embedding").join("all-minilm-l6-v2");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"model_type": "bert"}"#).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        // 解析路径上「前缀形态」必须先被剥掉再去找盘上的目录 ⇒ ⇒
        // 报错必须是「加载失败」，**不是**「没注册」。
        // ⚠️ **不能写 `expect_err`** —— `Arc<dyn EmbeddingRuntime>` 没有
        // `Debug` ⇒ ⇒ `Result::expect_err` 的 `T: Debug` 约束过不去。
        let err = match reg.runtime_for("embedding/all-minilm-l6-v2").await {
            Ok(_) => panic!("没有真权重 ⇒ 加载必然失败（这不是本测试要验的那一格）"),
            Err(e) => e,
        };
        assert!(
            !err.message.contains("ModelNotRegistered"),
            "前缀形态不该被判成「没注册」: {err}"
        );
        assert!(
            reg.is_registered("all-minilm-l6-v2"),
            "剥前缀后应当已就地注册"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// 负控：盘上没有 ⇒ 照旧失败（不许瞎注册）。
    #[test]
    fn test_try_register_downloaded_refuses_when_not_on_disk() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-lazy-e-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        let err = reg.try_register_downloaded("all-minilm-l6-v2").unwrap_err();
        assert!(
            err.contains("no downloaded embedding model"),
            "盘上没有 ⇒ 照旧失败: {err}"
        );
        assert!(!reg.is_registered("all-minilm-l6-v2"));
        std::fs::remove_dir_all(&tmp).ok();
    }
}
