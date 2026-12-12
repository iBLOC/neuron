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

/// **boot 扫盘的结果** —— 一行一条，说清「注册上了」还是「为什么没注册」。
#[derive(Debug, Clone)]
pub struct RerankAutoRegisterOutcome {
    pub model_id: String,
    pub registered: bool,
    pub reason: String,
}

impl RerankAutoRegisterOutcome {
    fn skipped(model_id: &str, reason: impl Into<String>) -> Self {
        Self {
            model_id: model_id.to_string(),
            registered: false,
            reason: reason.into(),
        }
    }
}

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

    /// ⚠️⚠️ **盘上 ⇒ ⇒ 自动注册**（boot 扫盘）—— 与 TTS／VAD／ASR 那几条腿
    /// **同形**（2026-12-09）。
    ///
    /// ⚠️ **为什么这一格此前是空的** —— rerank 这张注册表**只认 env 与
    /// `config.registrations`** ⇒ ⇒ 脑一重启，注册表就是空的 ⇒ ⇒ 端脑下发的
    /// 「这一档此刻注册了哪些 id」**恒空** ⇒ ⇒ 客户端那一档的下拉**永远合成
    /// 不出来** ⇒ ⇒ 界面如实说「此刻这台大脑没有已注册的这类引擎」⇒ ⇒
    /// **失败长得像成功**（权重就在盘上、界面说没有）。
    ///
    /// ⚠️ **引擎不猜** —— 家族认不认得走静态 catalog 那份规格
    /// （[Self::infer_rerank_registration]）⇒ ⇒ 认不出 ⇒ 不注册。
    ///
    /// ⚠️ **加载仍然懒** —— 这里只**登记**，权重在第一次请求时才加载 ⇒ ⇒
    /// 不在 boot 期占真内存（与 TTS／VAD 同款纪律）。
    pub fn auto_register_downloaded(
        &self,
        device: DeviceSelection,
    ) -> Vec<RerankAutoRegisterOutcome> {
        let mut out: Vec<RerankAutoRegisterOutcome> = Vec::new();
        #[cfg(feature = "candle")]
        {
            for dir in &self.config.model_dirs {
                let rerank_root = dir.join("rerank");
                let Ok(entries) = std::fs::read_dir(&rerank_root) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let model_id = entry.file_name().to_string_lossy().to_string();
                    if self.is_registered(&model_id) {
                        continue;
                    }
                    // ❶ 家族认得吗（静态规格表；不认 ⇒ 不注册 ⇒ 不猜引擎）。
                    let Some((impl_id, budget)) = Self::infer_rerank_registration(&model_id)
                    else {
                        out.push(RerankAutoRegisterOutcome::skipped(
                            &model_id,
                            "这一族没编进这一版（引擎不猜）",
                        ));
                        continue;
                    };
                    // ❷ 齐了吗（加载面同一把尺 ⇒ 缺件说清缺哪几件）。
                    if let Err(why) = crate::rerank::validate_rerank_model_dir(&path) {
                        out.push(RerankAutoRegisterOutcome::skipped(
                            &model_id,
                            format!("盘上但不齐：{why}"),
                        ));
                        continue;
                    }
                    // ❸ 账本放得下吗（注册面同一把尺 ⇒ 与运行时同一个拒）。
                    match self.register(model_id.clone(), impl_id, device, budget) {
                        Ok(()) => out.push(RerankAutoRegisterOutcome {
                            model_id,
                            registered: true,
                            reason: format!("盘上 ⇒ 已登记（{budget} B 预算）"),
                        }),
                        Err(e) => out.push(RerankAutoRegisterOutcome::skipped(
                            &model_id,
                            e.message.clone(),
                        )),
                    }
                }
            }
        }
        #[cfg(not(feature = "candle"))]
        {
            let _ = device;
        }
        out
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
                // ⚠️⚠️ **懒注册为什么没成，要能出仓**（2026-12-06 真机撞出来的）——
                // 旧写法 `let _ = self.try_register_downloaded(model_id);` 把原因
                // **整个丢掉**，于是「盘上有目录却注册不上」被报成一句
                // `ModelNotRegistered: xxx`；再往上一层（handlers 的
                // `unwrap_or_else(|_| state.rerank.clone())`）连这一句也会被换成
                // 默认 runtime 的 `NoRegisteredModel: register at least one …`
                // ⇒ ⇒ **三层信息全丢** ⇒ ⇒ 真机只看到「register at least one Rerank
                // model」，而盘上明明有一枚 2.1 GB 的权重（`bge-reranker-base`）。
                // ⇒ ⇒ 这里把懒注册的原话接在 `ModelNotRegistered` 后面 ⇒ ⇒
                // 一次就能看出是「目录找不到」还是「内存账本拒了」。
                let lazy = self.try_register_downloaded(model_id).err();
                let registered = self.registered.lock().unwrap();
                registered
                    .iter()
                    .find(|r| r.model_id == model_id)
                    .cloned()
                    .ok_or_else(|| {
                        NeuronError::new(match lazy {
                            Some(why) => format!(
                                "ModelNotRegistered: {model_id}（懒注册失败：{why}）"
                            ),
                            None => format!("ModelNotRegistered: {model_id}"),
                        })
                    })?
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
                // ⚠️⚠️ **加载面用注册面同一份根**（2026-12-07 真机撞出来的第三层）
                // ⇒ ⇒ 否则「注册上了、权重找不到」⇒ ⇒ 而盘上明明有那份权重。
                let loaded = super::CandleRerankRuntime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| NeuronError::new(format!("BgeRerankRuntime load failed: {e}")))?;
                Arc::from(loaded)
            }
            #[cfg(feature = "candle")]
            RerankImpl::Mxbai => {
                let loaded: Box<dyn RerankRuntime> = super::MxbaiRerankRuntime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| {
                    NeuronError::new(format!("MxbaiRerankRuntime load failed: {e}"))
                })?;
                Arc::from(loaded)
            }
            #[cfg(feature = "candle")]
            RerankImpl::Jina => {
                let loaded = super::JinaRerankRuntime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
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

    /// **注册面用的那份根**（加载面必须用**同一份** ⇒ ⇒ 同源）。
    ///
    /// ⚠️ 这一格不是装饰：端脑启动时把 `NEURON_MODELS_DIR` 指到宿主给的
    /// `<data_dir>/models` ⇒ ⇒ **这份清单与进程环境无关**
    /// ⇒ ⇒ 判据可以在不抢 env 的前提下证「两面同源」。
    pub fn model_dirs(&self) -> &[PathBuf] {
        &self.config.model_dirs
    }

    pub fn list_registered(&self) -> Vec<String> {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .collect()
    }

    /// **默认 runtime** —— ⚠️⚠️ **不在这里加载**（2026-12-07 真机读数驱动）。
    ///
    /// 旧写法在**异步上下文**里 `Handle::block_on` ⇒ ⇒ **启动即 panic**
    /// （真机逐字：`panicked at src\rerank\registry.rs:264:48: Cannot start a
    /// runtime from within a runtime`）⇒ ⇒ 只要注册表里有一枚模型（哪怕只是
    /// 设了 `NEURON_RERANK_RUNTIME`）⇒ ⇒ **整个端脑在 boot 时崩掉**。
    ///
    /// ⇒ ⇒ 改成**只返回 stub**：真正的加载走 `runtime_for()`（HTTP 处理器里、
    /// 异步上下文里）⇒ ⇒ 与 LLM／decision／ocr／embedding 四族同款。
    pub fn default_runtime(&self) -> Arc<dyn RerankRuntime> {
        Arc::new(UnavailableRerankRuntime)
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

    /// ⚠️⚠️ **boot 扫盘那一格**（2026-12-09）—— **海马体那两档「没有可选的
    /// 模型」的根因**。
    ///
    /// ⚠️ **承重的是这一格**：盘上有**齐**的权重 ⇒ ⇒ 开机扫盘后**注册表里有
    /// 它** ⇒ ⇒ 端脑下发的「这一档此刻注册了哪些 id」**非空** ⇒ ⇒ 客户端那
    /// 一档的下拉**合成得出来** ⇒ ⇒ 界面**不再**说「此刻这台大脑没有已注册的
    /// 这类引擎」。
    ///
    /// ⚠️ **引擎不猜** —— 未知家族**不注册**（负控）：目录在、但那一族没编进
    /// 这一版 ⇒ ⇒ 注册了也是跑不起来 ⇒ ⇒ 不许登记。
    #[cfg(feature = "candle")]
    #[test]
    fn test_boot_scan_registers_a_complete_downloaded_rerank_model() {
        let tmp = std::env::temp_dir().join(format!(
            "neuron-rerank-boot-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let dir = tmp.join("rerank").join("bge-reranker-base");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"model_type": "bert"}"#).unwrap();
        std::fs::write(dir.join("tokenizer.json"), r#"{"model": {"vocab": {}}}"#).unwrap();
        std::fs::write(dir.join("model.safetensors"), b"fake-weights").unwrap();
        let reg = with_dirs(vec![tmp.clone()]);

        assert!(
            reg.list_registered().is_empty(),
            "开机前注册表应当是空的"
        );

        let outcomes = reg.auto_register_downloaded(DeviceSelection::Cpu);
        assert!(
            outcomes.iter().any(|o| o.registered && o.model_id == "bge-reranker-base"),
            "盘上有齐的权重 ⇒ 开机扫盘必须登记它: {outcomes:?}"
        );
        // ⚠️ **承重那一格** —— 注册表里真的有它 ⇒ ⇒ 端脑下发的候选非空。
        assert!(
            reg.list_registered().contains(&"bge-reranker-base".to_string()),
            "盘上有 ⇒ 注册表里必须有 ⇒ 否则端脑下发的候选恒空 ⇒ 界面永远说「没有可选的模型」"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️ **缺件不注册**（负控）—— 目录在但不齐 ⇒ ⇒ 不许登记（选得进、用不了）。
    #[cfg(feature = "candle")]
    #[test]
    fn test_boot_scan_refuses_an_incomplete_downloaded_rerank_model() {
        let tmp = std::env::temp_dir().join(format!(
            "neuron-rerank-boot-inc-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let dir = tmp.join("rerank").join("bge-reranker-base");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"model_type": "bert"}"#).unwrap();
        let reg = with_dirs(vec![tmp.clone()]);

        let outcomes = reg.auto_register_downloaded(DeviceSelection::Cpu);
        assert!(
            !outcomes.iter().any(|o| o.registered),
            "不齐的目录不许登记: {outcomes:?}"
        );
        assert!(
            reg.list_registered().is_empty(),
            "不齐 ⇒ 注册表必须仍为空"
        );
        let reason = outcomes
            .iter()
            .find(|o| o.model_id == "bge-reranker-base")
            .map(|o| o.reason.clone())
            .unwrap_or_default();
        assert!(
            reason.contains("tokenizer.json"),
            "缺件要说清缺哪个: {reason}"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **懒注册为什么没成，必须跟着 `ModelNotRegistered` 一起出仓**
    /// （2026-12-06 真机撞出来的那一格）。
    ///
    /// 真机现象：盘上有 2.1 GB 的 `bge-reranker-base`，评估器收到的是
    /// `NoRegisteredModel: register at least one Rerank model` —— 那句话来自
    /// **默认 runtime**，而它之所以被用到，是因为 handlers 把
    /// `ModelNotRegistered` **换成了**默认 runtime。旧写法
    /// `let _ = try_register_downloaded(..)` 又把懒注册的**真因**丢掉
    /// ⇒ ⇒ 三层信息一层不剩。
    ///
    /// 这条判据钉第一层：真因（`no downloaded rerank model` /
    /// `InsufficientResources` …）必须出现在错误里。
    #[tokio::test]
    async fn test_runtime_for_carries_the_lazy_registration_reason() {
        let tmp = std::env::temp_dir().join(format!("neuron-rerank-why-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let reg = with_dirs(vec![tmp.clone()]);

        let err = reg
            .runtime_for("bge-reranker-base")
            .await
            .err()
            .expect("目录不在 ⇒ 必须失败");
        assert!(
            err.message.contains("no downloaded rerank model"),
            "真因没出仓（用户只会看到一句 ModelNotRegistered）: {}",
            err.message
        );
        assert!(
            !err.message.contains("NoRegisteredModel"),
            "串到默认 runtime 的那句话了 —— 那不是真因: {}",
            err.message
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **启动即 panic 那一格**（2026-12-07 真机读数驱动）—— 旧写法在
    /// **异步上下文**里 `Handle::block_on` ⇒ ⇒ **panic** ⇒ ⇒ 端脑在 boot 时
    /// 崩掉（真机逐字：`panicked at src\rerank\registry.rs:264`）。
    #[tokio::test]
    async fn test_default_runtime_does_not_panic_inside_a_runtime() {
        let tmp = std::env::temp_dir().join(format!("neuron-rerank-def-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join("rerank").join("bge-reranker-base")).unwrap();
        let reg = with_dirs(vec![tmp.clone()]);
        reg.register(
            "bge-reranker-base".into(),
            RerankImpl::Bge,
            DeviceSelection::Auto,
            // ⚠️ 同款：只验「注册表里有一项」⇒ ⇒ 预算取极小值。
            1_000,
        )
        .unwrap();

        // ⚠️ 这里正身处 tokio 运行时 ⇒ ⇒ 旧写法在这一行 panic。
        let rt = reg.default_runtime();
        assert_eq!(rt.name(), "unavailable");
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **加载面与注册面同源**（2026-12-07 真机撞出来的第三层）——
    /// 注册面在 `config.model_dirs` 里找到的那份目录，**加载面必须找得到同一份**
    /// ⇒ ⇒ 否则就是「引擎注册上了、权重找不到」（真机逐字：
    /// `NoRegisteredModel: register at least one Rerank model`，而盘上明明躺着
    /// 一份 1.1 GB 的权重）。
    ///
    /// **判据的手法**：临时目录里放一份**空壳**（只有目录，没有 config.json）
    /// ⇒ ⇒ 加载面若**按根找到了它**，错误就会说「config.json not found in <那目录>」
    /// ⇒ ⇒ 若加载面仍旧只认 env `NEURON_RERANK_MODEL_PATH`，错误会是那句 env 提示
    /// ⇒ ⇒ 两句话**互斥** ⇒ ⇒ 这一格是承重的。
    #[tokio::test]
    #[serial_test::serial]
    async fn test_the_loading_face_resolves_the_dir_the_registration_face_registered() {
        unsafe { std::env::remove_var("NEURON_RERANK_MODEL_PATH") };
        let tmp =
            std::env::temp_dir().join(format!("neuron-rerank-same-{}", uuid::Uuid::new_v4()));
        let dir = tmp.join("rerank").join("bge-reranker-base");
        std::fs::create_dir_all(&dir).unwrap();
        let reg = with_dirs(vec![tmp.clone()]);

        reg.try_register_downloaded("bge-reranker-base")
            .expect("盘上有目录 ⇒ 就地注册");

        let err = reg
            .runtime_for("bge-reranker-base")
            .await
            .err()
            .expect("空壳目录 ⇒ 加载必然失败");
        assert!(
            err.message.contains(&dir.display().to_string()),
            "加载面没找到注册面那份目录（那就还是「注册上了、权重找不到」）: {}",
            err.message
        );
        assert!(
            !err.message.contains("NEURON_RERANK_MODEL_PATH"),
            "加载面还在只认 env ⇒ ⇒ 手机上永远找不到宿主给的那份权重: {}",
            err.message
        );
        std::fs::remove_dir_all(&tmp).ok();
    }
}
