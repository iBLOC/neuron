use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{AsrImpl, AsrRegistryKey, RegisteredAsr, Transcription};
use crate::asr::AsrRuntime;
use crate::config::{DeviceSelection, NeuronConfig, ResourceTracker};
use crate::llm::NeuronError;

#[cfg(feature = "candle")]
use crate::WhisperAsrRuntime;
#[cfg(feature = "candle")]
use crate::asr::CohereAsrV2Runtime;
#[cfg(feature = "sherpa")]
use crate::asr::SherpaAsrRuntime;
#[cfg(feature = "tract")]
use crate::asr::TractSenseVoiceRuntime;
#[cfg(feature = "llamacpp")]
use crate::asr::LlamaCppAsrRuntime;

pub struct AsrRuntimeRegistry {
    pub registered: Arc<Mutex<Vec<RegisteredAsr>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<AsrRegistryKey, Arc<dyn AsrRuntime>>>>,
    resources: Arc<Mutex<ResourceTracker>>,
    /// ⚠️ **模型库根**（刀 16 续同源，2026-11-26）：加载面必须读**下载面／
    /// 注册面用的同一份** ⇒ ⇒ 否则嵌脑形态里宿主给的 `<data_dir>/models`
    /// 只被用来下载，加载时却去别处找 ⇒ ⇒ **引擎注册上了、权重找不到**
    /// （失败长得像「模型没下载」⇒ ⇒ 而盘上**明明有**那份权重）。
    ///
    /// ⚠️ 此前这一格是 `_config`（**收了又丢**）⇒ ⇒ 加载面只能去读 env ⇒ ⇒
    /// **两个真相源** ⇒ ⇒ 同一个模型在同一个决策里被判成两个相反的结论。
    config: Arc<NeuronConfig>,
}

impl Clone for AsrRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
            config: self.config.clone(),
        }
    }
}

impl AsrRuntimeRegistry {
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

    /// **加载面要递下去的那份根**（＝ `config.model_dirs`）—— 判据钉这一格。
    pub fn model_roots(&self) -> &[std::path::PathBuf] {
        &self.config.model_dirs
    }

    pub fn register(
        &self,
        model_id: String,
        impl_id: AsrImpl,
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

        self.registered.lock().unwrap().push(RegisteredAsr {
            model_id,
            impl_id,
            device,
            required_memory_bytes,
        });
        Ok(())
    }

    /// 这枚模型**此刻注册了吗**（注册表是**运行期内存** ⇒ ⇒ 脑一重启
    /// 就空 ⇒ ⇒ 「盘上有」与「注册着」是**两件事**）。
    fn is_registered(&self, model_id: &str) -> bool {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.model_id == model_id)
    }

    /// ⚠️⚠️ **盘上有 ⇒ ⇒ 自动注册**（2026-11-26）—— **LLM 那条腿同形**
    /// （`llm/registry.rs::try_register_downloaded`；父仓闸 N6 钉的就是
    /// 「下载完即用，不必重启应用」）⇒ ⇒ **ASR 这条腿当时没跟上**
    /// ⇒ ⇒ 后果：**脑一重启，下载好的 ASR 权重就废** ⇒ ⇒ 而客户端的
    /// 自动注册**只在下完那一刻**做一次 ⇒ ⇒ 「模型明明在盘上」却报
    /// `ModelNotRegistered` ⇒ ⇒ **失败长得像「模型没下载」**。
    ///
    /// ⚠️ **注册形状与端脑那一面逐字同形**（`telencephalon
    /// src/api/neuron_public.rs`）：`DeviceSelection::Auto` ＋
    /// `required_memory_bytes = 0`（那个数在端脑侧就是占位）⇒ ⇒ 两面
    /// 不许各算各的预算。
    ///
    /// ⚠️ **引擎不猜** ⇒ ⇒ 从**盘上事实**推（`infer_asr_impl_from_dir`）
    /// ⇒ ⇒ 推不出来 ⇒ ⇒ **不注册**（⇒ ⇒ `ModelNotRegistered` 照旧）。
    fn try_register_downloaded(&self, model_id: &str) -> Result<(), String> {
        if self.is_registered(model_id) {
            return Ok(());
        }
        for dir in &self.config.model_dirs {
            let candidate = dir.join("asr").join(model_id);
            if !candidate.is_dir() {
                continue;
            }
            let Some(impl_id) = super::infer_asr_impl_from_dir(&candidate) else {
                continue;
            };
            return self
                .register(model_id.to_string(), impl_id, DeviceSelection::Auto, 0)
                .map_err(|e| e.message.clone());
        }
        Err(format!("no downloaded ASR model for {model_id}"))
    }

    /// ⚠️ **盘上第一枚能装的 ASR 模型**（2026-11-26）—— 「默认引擎」那一格
    /// 的兜底：**注册表是空的**（脑重启后）⇒ ⇒ 但**盘上有** ⇒ ⇒ 把它
    /// 注册上 ⇒ ⇒ 「下载完就能用」跨得过重启。
    ///
    /// ⚠️ **为什么要单独一格**：端脑的解析序是「显式 id → 叶区覆盖 →
    /// 全局默认 → **第一个已注册引擎**」⇒ ⇒ **最后那一条**走的是
    /// `lazy_default_runtime()` ⇒ ⇒ **它不会去问 `runtime_for`** ⇒ ⇒
    /// 只在 miss 路径上懒注册 ⇒ ⇒ **默认那条路永远落空** ⇒ ⇒ 必须两处
    /// 都接（这一刀踩的就是这个）。
    fn first_downloaded_asr_model(&self) -> Option<String> {
        for dir in &self.config.model_dirs {
            let asr_root = dir.join("asr");
            let Ok(entries) = std::fs::read_dir(&asr_root) else {
                continue;
            };
            let mut candidates: Vec<String> = entries
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                .filter(|id| super::infer_asr_impl_from_dir(&asr_root.join(id)).is_some())
                .collect();
            candidates.sort();
            if let Some(first) = candidates.first().cloned()
                && self.try_register_downloaded(&first).is_ok()
            {
                return Some(first);
            }
        }
        None
    }

    /// **按语种挑一枚已注册的模型 id** —— **纯逻辑**（不加载权重 ⇒ ⇒ 可判据）。
    ///
    /// ⚠️ **与 TTS 那一族同一套语义**（`crate::tts::registry` 的同名函数）
    /// ⇒ ⇒ 两个模态不会漂成两套规矩：
    /// **显式点名 ⇒ ⇒ 就用它**（不许静默换族）；但这一族**不会听**这一种
    /// 语种 ⇒ ⇒ **响亮拒绝**（说清该换哪一族）。
    /// **不点名 ⇒ ⇒ 旧默认腿优先**（第一个注册的）⇒ ⇒ 否则按
    /// [`crate::asr::language::family_preference`] **确定性**排序取第一个
    /// （**不许靠文件系统顺序**）。
    ///
    /// ⚠️ **ASR 的语种来自请求提示**（音频里没有语种字段）⇒ ⇒ **没给提示
    /// ⇒ ⇒ Unknown ⇒ ⇒ 全部放行** ⇒ ⇒ **老行为不变**。
    pub fn select_model_for_language(
        &self,
        explicit: Option<&str>,
        lang: crate::asr::language::TextLanguage,
    ) -> Result<String, NeuronError> {
        if let Some(id) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            // ⚠⚠ **拒绝理由只有一处**（2026-12-10 刀）—— 此前这一族**自己
            // 抄了一份**同样的文案 ⇒ ⇒ 两份必漂 ⇒ ⇒ 现在**引用**护栏那
            // 一份 ⇒ ⇒ 「它不会听这一种」这句话在仓里**只有一种说法**。
            //
            // ⚠⚠⚠ **第三刀（2026-12-10）**：这一句现在**还管「没声明语种」
            // 那一格** ⇒ ⇒ **单语族**（官方清单只有一种语言）＋ 客户端**没说**
            // 它是哪一种 ⇒ ⇒ **推理前**拒绝（不碰权重、不解码）⇒ ⇒ 那一格
            // 不再转出胡话（HTTP 200 ⇒ ⇒ 失败长得像成功）。
            if let Err(why) =
                crate::asr::language::ensure_family_accepts_request(id, lang, lang.id())
            {
                return Err(NeuronError::invalid_input(why));
            }
            return Ok(id.to_string());
        }
        let registered: Vec<String> = self
            .registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .collect();
        if registered.is_empty() {
            // ⚠️ **一个模型都没注册 ⇒ ⇒ 说清「没装」**（不是「不会听这一种」）
            // ⇒ ⇒ 不许让「没装」被读成「这一族不会听」⇒ ⇒ **失败要说真话**。
            return Err(NeuronError::invalid_input(format!(
                "NoRegisteredModel: register at least one ASR model (none of them can understand {})",
                lang.label()
            )));
        }
        // ⚠️ **旧默认腿（第一个注册的）会这一种语种 ⇒ ⇒ 就用它**
        // ⇒ ⇒ 老行为不变（这一刀不许改掉默认腿）。
        if let Some(legacy) = registered.first()
            && crate::asr::language::family_accepts_request(legacy, lang)
        {
            return Ok(legacy.clone());
        }
        // ⚠️ **只有「会听懂这一种语种」的族才是候选** ⇒ ⇒ 英文音频**不会**
        // 被喂进纯中文族。
        let mut candidates: Vec<String> = registered
            .iter()
            .filter(|id| crate::asr::language::family_accepts_request(id, lang))
            .cloned()
            .collect();
        if candidates.is_empty() {
            // ⚠⚠⚠ **没声明语种 ＋ 盘上只有单语族 ⇒ ⇒ 说清该怎么改**
            // （2026-12-10 第三刀）⇒ ⇒ 「装一个多语族」是泛泛的建议，
            // **「显式声明语种」才是这一格的动作** ⇒ ⇒ 两句都给。
            if lang == crate::asr::language::TextLanguage::Unknown
                && let Some(solo) = registered
                    .iter()
                    .find(|id| crate::asr::language::family_is_monolingual(id.as_str()))
            {
                return Err(NeuronError::invalid_input(
                    crate::asr::language::monolingual_family_rejection(solo, None),
                ));
            }
            return Err(NeuronError::invalid_input(format!(
                "no registered ASR model can understand {} -- install a multilingual \
                 model such as 'sensevoice-small' first",
                lang.label()
            )));
        }
        // ⚠️⚠️ **确定性排序**（不许靠文件系统顺序 ⇒ ⇒ 默认腿不确定那族病）。
        candidates.sort_by_key(|id| {
            (
                crate::asr::language::family_preference(id),
                id.clone(),
            )
        });
        Ok(candidates.remove(0))
    }

    /// **按语种选引擎** —— 英文音频**不许**被喂进纯中文族。
    ///
    /// ⚠️ 顺序与 TTS 那一族**逐字同款**（显式 ⇒ ⇒ 不许静默换族；不点名 ⇒ ⇒
    /// 同语种候选里按偏好逐个试）⇒ ⇒ 两个模态不会漂。
    pub async fn runtime_for_language(
        &self,
        explicit: Option<&str>,
        lang: crate::asr::language::TextLanguage,
    ) -> Result<Arc<dyn AsrRuntime>, NeuronError> {
        // ⚠️ **先挑 id（纯逻辑）** ⇒ ⇒ 语种不匹配 ⇒ ⇒ **响亮拒绝**（400）。
        let picked = self.select_model_for_language(explicit, lang)?;
        // ⚠️ **点名的那一枚加载不了 ⇒ ⇒ 照它的原话报错**（不许静默换族）。
        if explicit.map(str::trim).filter(|s| !s.is_empty()).is_some() {
            return self.runtime_for(&picked).await;
        }
        // ⚠️ **不点名 ⇒ ⇒ 挑中的那枚加载不了就退到下一枚**（**同语种**的下一枚）
        // ⇒ ⇒ 但**只在这一族里退**（不许退到纯中文族去听英文）。
        let mut candidates: Vec<String> = self
            .registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .filter(|id| crate::asr::language::family_accepts_request(id, lang))
            .collect();
        candidates.sort_by_key(|id| {
            (
                crate::asr::language::family_preference(id),
                id.clone(),
            )
        });
        let mut last_err: Option<NeuronError> = None;
        for id in candidates {
            match self.runtime_for(&id).await {
                Ok(rt) => return Ok(rt),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| {
            NeuronError::invalid_input("no usable ASR model for the requested language")
        }))
    }

    pub async fn runtime_for(&self, model_id: &str) -> Result<Arc<dyn AsrRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered.iter().find(|r| r.model_id == model_id).cloned()
        };
        // ⚠️⚠️ **没注册 ⇒ ⇒ 先试「盘上有 ⇒ 自动注册」**（LLM 那条腿同形；
        // 见 `try_register_downloaded` 的口径）⇒ ⇒ 脑重启后下载好的权重
        // 仍然能用 ⇒ ⇒ 而不是一个「模型明明在盘上」的 `ModelNotRegistered`。
        let entry = match entry {
            Some(e) => e,
            None => {
                let _ = self.try_register_downloaded(model_id);
                let registered = self.registered.lock().unwrap();
                registered
                    .iter()
                    .find(|r| r.model_id == model_id)
                    .cloned()
                    .ok_or_else(|| NeuronError::model_not_registered(model_id))?
            }
        };

        let key = AsrRegistryKey {
            model_id: entry.model_id.clone(),
            impl_id: entry.impl_id,
            device: entry.device,
        };

        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&key) {
            return Ok(rt.clone());
        }

        let rt: Arc<dyn AsrRuntime> = match entry.impl_id {
            #[cfg(feature = "candle")]
            AsrImpl::Candle => {
                // ⚠️ **把【注册面用的那份根】原样递给加载面**（刀 16 续同源）
                // ⇒ ⇒ 注册刚在 `config.model_dirs` 里找到这份权重 ⇒ ⇒ 加载
                // 就必须读**同一份** ⇒ ⇒ 否则「引擎注册上了、权重找不到」。
                let loaded = WhisperAsrRuntime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| NeuronError::new(format!("WhisperAsrRuntime load failed: {e}")))?;
                Arc::from(loaded)
            }
            // ⚠️⚠️ **Cohere Transcribe 2 那一族**（2026-12-10 刀）—— **同为
            // candle，但装载器是另一套**（编码器-解码器 ＋ 自家前端）⇒ ⇒ 这里
            // **不许**复用 Whisper 那条臂（否则会把 2B 的编码器-解码器当 Whisper
            // 的解码器-解码器装载 ⇒ ⇒ 失败长得像「权重坏了」）。
            #[cfg(feature = "candle")]
            AsrImpl::CohereAsrV2 => {
                let loaded = CohereAsrV2Runtime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| NeuronError::new(format!("CohereAsrV2Runtime load failed: {e}")))?;
                Arc::from(loaded)
            }
            #[cfg(feature = "tract")]
            AsrImpl::Tract => {
                let loaded = TractSenseVoiceRuntime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| {
                    NeuronError::new(format!("TractSenseVoiceRuntime load failed: {e}"))
                })?;
                Arc::from(loaded)
            }
            #[cfg(feature = "sherpa")]
            AsrImpl::Sherpa => {
                let loaded = SherpaAsrRuntime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| NeuronError::new(format!("SherpaAsrRuntime load failed: {e}")))?;
                Arc::from(loaded)
            }
            // ⚠️⚠️ **llama.cpp 那条腿**（2026-12-07 刀）—— Qwen3-ASR。
            // ⚠️ 权重是**成对**的（文本 GGUF ＋ mmproj 投影器）⇒ ⇒ 加载面
            // 自己解那一对 ⇒ ⇒ 缺任何一半都**响亮失败**（不是「起不来」）。
            #[cfg(feature = "llamacpp")]
            AsrImpl::LlamaCpp => {
                let loaded = LlamaCppAsrRuntime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| NeuronError::new(format!("LlamaCppAsrRuntime load failed: {e}")))?;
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

    /// A shortcut handle that resolves the first registered ASR model on
    /// **first use** rather than at construction time.
    ///
    /// The eager variant cannot work: `ServerState::new` runs inside the
    /// host's tokio runtime, where blocking on the load panics with
    /// "Cannot start a runtime from within a runtime" (measured 2026-11-05:
    /// the panic came from `handle.block_on` inside `default_runtime`
    /// below -- so an embedded neuron that registered an ASR engine simply
    /// **died at boot**). The proxy defers the load to the first async call,
    /// so the weights are still materialized on demand and the shortcut
    /// still resolves to a working runtime -- the same shape as the TTS
    /// registry's lazy shortcut.
    pub fn lazy_default_runtime(self: &Arc<Self>) -> Arc<dyn AsrRuntime> {
        // ⚠️⚠️ **注册表是空的 ⇒ ⇒ 先看盘上有没有能装的模型**（2026-11-26）
        // ⇒ ⇒ 脑重启后「第一个已注册引擎」那一格**不许**空着 ⇒ ⇒
        // 下载好的权重跨得过重启 ⇒ ⇒ 「下载完就能用」是真的。
        // ⇒ ⇒ 而端脑解析序的**最后一条**正是走这里 ⇒ ⇒ 它**不会**去问
        // `runtime_for` ⇒ ⇒ 必须在这一格自己接上。
        if self.registered.lock().unwrap().is_empty() {
            let _ = self.first_downloaded_asr_model();
        }
        let first = self.registered.lock().unwrap().first().cloned();
        match first {
            Some(entry) => {
                let model_id = entry.model_id.clone();
                Arc::new(LazyAsrRuntime {
                    registry: self.clone(),
                    model_id,
                    resolved: Mutex::new(None),
                })
            }
            None => Arc::new(UnavailableAsrRuntime),
        }
    }

    /// **默认 runtime** —— ⚠️⚠️ **不在这里加载**（2026-12-07 真机读数驱动）。
    ///
    /// 旧写法在**异步上下文**里 `Handle::block_on` ⇒ ⇒ **启动即 panic**
    /// （真机逐字：`panicked at src\asr\registry.rs:264:48: Cannot start a
    /// runtime from within a runtime`）⇒ ⇒ 只要注册表里有一枚模型（哪怕只是
    /// 设了 `NEURON_ASR_RUNTIME`）⇒ ⇒ **整个端脑在 boot 时崩掉**。
    ///
    /// ⇒ ⇒ 改成**只返回 stub**：真正的加载走 `runtime_for()`（那是在 HTTP
    /// 处理器里、异步上下文里做的）⇒ ⇒ 与 embedding／rerank 两族同款
    /// （见 `embedding/registry.rs` 的 `default_runtime`）⇒ ⇒ 与 LLM／decision／ocr
    /// 三族同款。
    ///
    /// ⚠️ **判据不许依赖这个函数「会 panic」**：那一族判据（`default_runtime`
    /// 必须在 runtime 内 panic）**已经被本刀改成「不许 panic」** ⇒ ⇒ 断言方向要反过来。
    pub fn default_runtime(&self) -> Arc<dyn AsrRuntime> {
        Arc::new(UnavailableAsrRuntime)
    }
}

/// An ASR runtime handle that resolves the registry's default model on
/// the first call and delegates everything to it afterwards.
///
/// The resolved runtime is cached in the registry itself, so the second
/// call is a hash lookup; the local cache only serves the `name` accessor.
struct LazyAsrRuntime {
    registry: Arc<AsrRuntimeRegistry>,
    model_id: String,
    resolved: Mutex<Option<Arc<dyn AsrRuntime>>>,
}

impl LazyAsrRuntime {
    async fn resolve(&self) -> Result<Arc<dyn AsrRuntime>, NeuronError> {
        let rt = self.registry.runtime_for(&self.model_id).await?;
        *self.resolved.lock().unwrap() = Some(rt.clone());
        Ok(rt)
    }
}

#[async_trait]
impl AsrRuntime for LazyAsrRuntime {
    async fn load(
        _model: &str,
        _device: &DeviceSelection,
    ) -> crate::llm::ChatResult<Box<dyn AsrRuntime>>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "the default ASR shortcut is not loadable -- request a registered model id instead",
        ))
    }

    async fn transcribe(
        &self,
        audio: &[u8],
        lang: Option<&str>,
    ) -> crate::llm::ChatResult<Transcription> {
        // ⚠⚠⚠ **兜底那条腿也必须过护栏**（2026-12-10 刀）—— 此前**只有**
        // 「显式点名 model」那条腿过能力表 ⇒ ⇒ 而「**不点名**」那条腿走的是
        // **兜底 runtime**（本结构）⇒ ⇒ **压根不看能力表** ⇒ ⇒ 一枚**只英**
        // 的引擎被喂中文音频 ⇒ ⇒ 它按英文转出来 ⇒ ⇒ **胡话** ⇒ ⇒ 而 HTTP
        // 回的是 **200**（失败长得像成功）。
        //
        // ⚠ **实测读数**（2026-12-10 真 HTTP 面）：同一个中文音频 ——
        //   · 显式点名 §whisper-tiny.en§ ⇒ ⇒ **400**（护栏拒，秒回，不碰权重）；
        //   · **不点名** ⇒ ⇒ **200** ＋ 出来的是英文胡话。
        //
        // ⚠⚠⚠ **第三刀（2026-12-10）把上面那格「没给提示」关掉了** ⇒ ⇒
        // 单语族 ＋ 没说语种 ⇒ ⇒ **推理前**拒绝（不碰权重 ⇒ ⇒ 0.1 s 级）。
        //
        // ⚠ **未知语种放行**（老行为逐字不变）：客户端**没说** ⇒ ⇒ 我们**无从
        // 知道** ⇒ ⇒ 不许误拒 ⇒ ⇒ 只有它**明说**了这一种、而这一族**明确
        // 不会**时 ⇒ ⇒ 才响亮拒绝。
        let requested = crate::asr::language::resolve_requested_language(lang);
        // ⚠⚠⚠ **「没给提示」那一格 ⇒ ⇒ 推理前拒绝**（2026-12-10 第三刀）——
        // 此前这一格**结构上关不掉**（只英那一版的语种检测头**只可能**吐
        // §<|en|>§ ⇒ ⇒ 引擎**自信地错**）⇒ ⇒ 转出来的是**胡话** ＋ HTTP
        // **200**（失败长得像成功）⇒ ⇒ 现在是**产品级裁决**（用户逐字）：
        // **单语族必须由客户端声明语种** ⇒ ⇒ **推理前**拒绝 ⇒ ⇒ **不烧**那
        // 60~95 秒的权重与解码。
        //
        // ⚠ **但不许误拒**：盘上若有一枚**多语族**能接（未声明 ⇒ ⇒ 它自己
        // 会判语种）⇒ ⇒ **换它**（与注册表路由面**同一处**语义）⇒ ⇒ 换
        // 不到才拒绝。
        if requested == crate::asr::language::TextLanguage::Unknown
            && crate::asr::language::family_is_monolingual(&self.model_id)
        {
            if let Ok(serving) = self.registry.select_model_for_language(None, requested) {
                let rt = self.registry.runtime_for(&serving).await?;
                return rt.transcribe(audio, lang).await;
            }
            return Err(NeuronError::invalid_input(
                crate::asr::language::monolingual_family_rejection(&self.model_id, lang),
            ));
        }
        if requested != crate::asr::language::TextLanguage::Unknown {
            if let Err(why) = crate::asr::language::ensure_family_supports_language(
                &self.model_id,
                requested,
            ) {
                return Err(NeuronError::invalid_input(why));
            }
        }
        self.resolve().await?.transcribe(audio, lang).await
    }

    fn name(&self) -> &str {
        "lazy-asr-default"
    }
}

struct UnavailableAsrRuntime;

#[async_trait]
impl AsrRuntime for UnavailableAsrRuntime {
    async fn load(_: &str, _: &DeviceSelection) -> crate::llm::ChatResult<Box<dyn AsrRuntime>>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one ASR model",
        ))
    }
    async fn transcribe(
        &self,
        _audio: &[u8],
        _lang: Option<&str>,
    ) -> crate::llm::ChatResult<Transcription> {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one ASR model",
        ))
    }
    fn name(&self) -> &str {
        "unavailable"
    }
}

#[cfg(all(test, feature = "candle"))]
mod tests {
    use super::*;

    /// ⚠️⚠️ **盘上有 ⇒ ⇒ 自动注册**（2026-11-26）—— 判据 F4-a。
    ///
    /// ⚠️ **为什么**：注册表是**运行期内存** ⇒ ⇒ 脑一重启就空 ⇒ ⇒ 而客户端
    /// 的自动注册**只在下完那一刻**做一次 ⇒ ⇒ 「模型明明在盘上」却报
    /// `ModelNotRegistered` ⇒ ⇒ **失败长得像「模型没下载」**。
    #[test]
    fn a_downloaded_asr_model_gets_registered_on_demand() {
        let root = std::env::temp_dir().join(format!("neuron-asr-auto-{}", uuid::Uuid::new_v4()));
        let model_dir = root.join("asr").join("auto-probe-model");
        std::fs::create_dir_all(&model_dir).unwrap();
        // ⚠️ **candle 的 whisper 布局**（目录上**看着**就是一份能装的权重）。
        std::fs::write(model_dir.join("config.json"), b"{}").unwrap();
        std::fs::write(model_dir.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(model_dir.join("model.safetensors"), b"fake").unwrap();
        let config = Arc::new(NeuronConfig::new().with_model_dirs(vec![root.clone()]));
        let registry = AsrRuntimeRegistry::new(config);
        assert!(
            registry.list_registered().is_empty(),
            "这条判据的前提：注册表一开始是空的"
        );
        registry
            .try_register_downloaded("auto-probe-model")
            .expect("盘上有一份能装的权重 ⇒ ⇒ 应当注册得上");
        assert_eq!(
            registry.list_registered(),
            vec!["auto-probe-model".to_string()]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// ⚠️ **盘上没有 ⇒ ⇒ 仍然是 `ModelNotRegistered`**（2026-11-26）——
    /// 判据 F4-b。
    ///
    /// ⚠️ **为什么要有这一格**：懒注册不许把「没有」说成「有」⇒ ⇒
    /// 「判不了 ≠ 没有」这条不许破。
    #[tokio::test]
    async fn a_missing_model_still_reports_model_not_registered() {
        let root = std::env::temp_dir().join(format!("neuron-asr-none-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("asr")).unwrap();
        let config = Arc::new(NeuronConfig::new().with_model_dirs(vec![root.clone()]));
        let registry = Arc::new(AsrRuntimeRegistry::new(config));
        let err = match registry.runtime_for("nothing-here").await {
            Ok(_) => panic!("一个不存在的模型不许能加载"),
            Err(e) => e,
        };
        assert!(
            err.message.contains("ModelNotRegistered"),
            "盘上没有 ⇒ ⇒ 必须还是 ModelNotRegistered，got: {}",
            err.message
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// ⚠️ **引擎不猜**（2026-11-26）—— 判据 F4-c。
    #[test]
    fn a_half_baked_model_dir_does_not_get_registered() {
        let root = std::env::temp_dir().join(format!("neuron-asr-half-{}", uuid::Uuid::new_v4()));
        let model_dir = root.join("asr").join("half-probe-model");
        std::fs::create_dir_all(&model_dir).unwrap();
        // ⚠️ **只有权重、没有 config/tokenizer** ⇒ ⇒ 推不出引擎 ⇒ ⇒
        // **不许注册**（⇒ ⇒ 「引擎注册上了、权重找不到」那一族不许回来）。
        std::fs::write(model_dir.join("model.safetensors"), b"fake").unwrap();
        let config = Arc::new(NeuronConfig::new().with_model_dirs(vec![root.clone()]));
        let registry = AsrRuntimeRegistry::new(config);
        assert!(
            registry
                .try_register_downloaded("half-probe-model")
                .is_err()
        );
        assert!(registry.list_registered().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// ⚠️⚠️ **「默认引擎」那一格不许空着**（2026-11-26）—— 判据 F4-d。
    ///
    /// ⚠️ **为什么**：端脑的解析序最后一条是「**第一个已注册引擎**」⇒ ⇒
    /// 它走的是 `lazy_default_runtime()` ⇒ ⇒ **不会去问 `runtime_for`**
    /// ⇒ ⇒ 只在 miss 路径懒注册 ⇒ ⇒ 默认那条路永远落空 ⇒ ⇒ 必须两处都接。
    #[test]
    fn the_default_engine_falls_back_to_a_downloaded_model() {
        let root = std::env::temp_dir().join(format!("neuron-asr-def-{}", uuid::Uuid::new_v4()));
        let model_dir = root.join("asr").join("default-probe-model");
        std::fs::create_dir_all(&model_dir).unwrap();
        std::fs::write(model_dir.join("config.json"), b"{}").unwrap();
        std::fs::write(model_dir.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(model_dir.join("model.safetensors"), b"fake").unwrap();
        let config = Arc::new(NeuronConfig::new().with_model_dirs(vec![root.clone()]));
        let registry = Arc::new(AsrRuntimeRegistry::new(config));
        assert!(registry.list_registered().is_empty());
        let shortcut = registry.lazy_default_runtime();
        // ⚠️ **名字不是 "unavailable"** ⇒ ⇒ 这一格**不是**空的。
        assert_eq!(shortcut.name(), "lazy-asr-default");
        // ⚠️ **注册表此刻必须已经有那枚引擎了**。
        assert_eq!(
            registry.list_registered(),
            vec!["default-probe-model".to_string()],
            "默认引擎那一格必须落到盘上那枚模型"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// ⚠️ **从盘上事实推引擎**（2026-11-26）—— 判据 F4-e（纯函数）。
    #[test]
    fn the_asr_impl_is_inferred_from_the_files_on_disk() {
        let root = std::env::temp_dir().join(format!("neuron-asr-imp-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        // ⚠️ **空目录 ⇒ ⇒ 推不出来**。
        assert_eq!(crate::asr::infer_asr_impl_from_dir(&root), None);
        // ⚠️ **只有 config/tokenizer、没有权重 ⇒ ⇒ 还是推不出来**。
        std::fs::write(root.join("config.json"), b"{}").unwrap();
        std::fs::write(root.join("tokenizer.json"), b"{}").unwrap();
        assert_eq!(crate::asr::infer_asr_impl_from_dir(&root), None);
        std::fs::write(root.join("model.safetensors"), b"fake").unwrap();
        #[cfg(feature = "candle")]
        assert_eq!(
            crate::asr::infer_asr_impl_from_dir(&root),
            Some(super::AsrImpl::Candle)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    fn registry_with_one_engine() -> Arc<AsrRuntimeRegistry> {
        let config = Arc::new(NeuronConfig::new());
        let registry = Arc::new(AsrRuntimeRegistry::new(config));
        registry
            .register(
                "whisper-model".to_string(),
                AsrImpl::Candle,
                DeviceSelection::Cpu,
                1_000_000,
            )
            .expect("register an ASR engine");
        registry
    }

    /// The lazy shortcut must be constructible **inside** a running runtime --
    /// that is exactly where `ServerState::new` builds it.
    #[tokio::test]
    async fn test_lazy_default_runtime_construction_inside_runtime_does_not_panic() {
        let registry = registry_with_one_engine();
        let shortcut = registry.lazy_default_runtime();
        assert_eq!(shortcut.name(), "lazy-asr-default");
    }

    /// ⚠️⚠️ **默认 runtime 不许 panic**（2026-12-07 真机读数驱动）——
    ///
    /// ⚠️ **为什么这一格现在断言的是「不 panic」**：旧实现在这里
    /// `Handle::block_on(..)` ⇒ ⇒ 在异步上下文里调用它 ⇒ ⇒ **panic**
    /// （真机逐字：`src\asr\registry.rs:264:48 Cannot start a runtime from
    /// within a runtime`）⇒ ⇒ 端脑 boot（**就在异步上下文里**）只要注册表里
    /// 有一枚 ASR 引擎 ⇒ ⇒ **整个端脑在 boot 时崩掉**。
    ///
    /// ⚠️ **与台账里「反向验证」纪律的关系**：旧判据断言「eager path 必须 panic」
    /// ⇒ ⇒ 那是**把 bug 当成契约钉住** ⇒ ⇒ 现在契约反过来：**eager path 必须不
    /// panic，且在 runtime 内调用它不许崩端脑** ⇒ ⇒ 真加载留在请求路径上
    /// （`runtime_for`）。
    ///
    /// ⚠️ **判据不许只断言「返回了一个 stub」** ⇒ ⇒ 那太弱（返回一个能用的
    /// runtime 也满足）⇒ ⇒ 承重的那一格是「**在 runtime 内调用它不炸**」
    /// ⇒ ⇒ 这正是端脑 boot 那一跳。
    #[tokio::test]
    async fn test_default_runtime_inside_a_runtime_does_not_panic() {
        let registry = registry_with_one_engine();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = registry.default_runtime();
        }))
        .is_err();
        assert!(
            !panicked,
            "default_runtime 在 runtime 内调用**必须不 panic**（端脑 boot 就在异步上下文里）"
        );
    }

    /// ⚠️ **注册表不许把 config 丢掉**（2026-11-26）—— 此前 `new(_config)`
    /// **收了又丢** ⇒ ⇒ 加载面只能去读 env ⇒ ⇒ **两个真相源** ⇒ ⇒ 嵌脑形态
    /// 里「引擎注册上了、权重找不到」。
    #[test]
    fn asr_registry_keeps_the_config_model_dirs() {
        let dir = std::env::temp_dir().join(format!("neuron-asr-roots-{}", uuid::Uuid::new_v4()));
        let config = Arc::new(NeuronConfig::new().with_model_dirs(vec![dir.clone()]));
        let registry = AsrRuntimeRegistry::new(config);
        assert_eq!(registry.model_roots(), &[dir]);
    }

    /// **贯通判据**：注册面递下来的那份根 ⇒ ⇒ 必须**真的到达加载面** ⇒ ⇒
    /// 加载面报的错里要出现**那个目录下的真实路径**（而不是「找不到 / 试过」）。
    ///
    /// ⚠️ 两句话**形状不同** ⇒ ⇒ 可判：根没到 ⇒ 错误是「not found ... tried
    /// ...」；根到了 ⇒ 错误是「config.json not found in <那个目录>」。
    ///
    /// ⚠️⚠️ **`#[serial_test::serial]` 不是装饰**（2026-12-07 逮到）：这条判据**不碰
    /// env**，可**加载面**优先认 `NEURON_ASR_MODEL_PATH` ⇒ ⇒ 而
    /// `asr::whisper` 那条判据**在并行期把它指向自己那个临时目录** ⇒ ⇒ 这一条
    /// 于是读到**别人的目录** ⇒ ⇒ 报「config.json not found in <whisper 的临时
    /// 目录>」⇒ ⇒ **一条与本刀无因果的红**。⇒ ⇒ serial 锁只排斥**同样标了
    /// serial 的**测试 ⇒ ⇒ 这一条**必须自己标上** ⇒ ⇒ 否则它与 whisper 那条
    /// 仍然并行 ⇒ ⇒ 竞态照旧。
    #[tokio::test]
    #[serial_test::serial]
    async fn asr_registry_load_path_reaches_the_config_model_dirs() {
        let root = std::env::temp_dir().join(format!("neuron-asr-wire-{}", uuid::Uuid::new_v4()));
        let model_dir = root.join("asr").join("wire-probe-model");
        std::fs::create_dir_all(&model_dir).unwrap();
        let config = Arc::new(NeuronConfig::new().with_model_dirs(vec![root.clone()]));
        let registry = Arc::new(AsrRuntimeRegistry::new(config));
        registry
            .register(
                "wire-probe-model".to_string(),
                AsrImpl::Candle,
                DeviceSelection::Cpu,
                1_000_000,
            )
            .expect("register");
        // ⚠️ `expect_err` 要求 `Ok` 侧实现 `Debug` ⇒ ⇒ `dyn AsrRuntime`
        // 不实现 ⇒ ⇒ 改成 match（判据不许逼着生产代码加 Debug 约束）。
        let err = match registry.runtime_for("wire-probe-model").await {
            Ok(_) => panic!("an empty model dir must not load"),
            Err(e) => e,
        };
        let msg = err.message.clone();
        assert!(
            msg.contains(&model_dir.display().to_string()),
            "the load path must reach the config's model dir; got: {msg}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
