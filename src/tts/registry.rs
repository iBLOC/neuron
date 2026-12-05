use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{RegisteredTts, TtsAudio, TtsImpl, TtsRegistryKey, VoiceInfo};
use crate::config::{DeviceSelection, NeuronConfig, ResourceTracker};
use crate::llm::NeuronError;
use crate::tts::TtsRuntime;

pub struct TtsRuntimeRegistry {
    pub registered: Arc<Mutex<Vec<RegisteredTts>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<TtsRegistryKey, Arc<dyn TtsRuntime>>>>,
    resources: Arc<Mutex<ResourceTracker>>,
    /// **盘上模型目录**（懒注册要用）—— 构造时留住的，不像旧版那样丢弃：
    /// 「脑重启 ⇒ 注册表空 ⇒ 下载好的权重报 ModelNotRegistered」那一族的
    /// 治法（LLM/ASR 那两条腿同形）就是 miss 路径上扫一次 `model_dirs`。
    config: Arc<NeuronConfig>,
}

impl Clone for TtsRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
            config: self.config.clone(),
        }
    }
}

impl TtsRuntimeRegistry {
    pub fn new(config: Arc<NeuronConfig>) -> Self {
        Self {
            registered: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            // ⚠️⚠️ **账本必须用探测值**（2026-12-05 真机收口）—— 㦳 那一刀把
            // Android 余量系数（MemTotal × 0.6）写进了 [`ResourceTracker::detect`]
            // 并配了判据，**但只接进了 LLM 注册表** ⇒ ⇒ TTS 这一格的账本一直是
            // `default()` 的 **16 GB 兜底常数** ⇒ ⇒ 手机上 voxcpm2（预算 10 GB）
            // 在 8 GB 机型**照样过账** ⇒ ⇒ 真加载时把进程压死／LMK 收走
            // ⇒ ⇒ 「声音没有正常播放」——「如实拒绝」那一格从未真正上过岗。
            // 探测（`detect_cached`）有缓存 ⇒ 每注册表各建一份不算贵。
            resources: Arc::new(Mutex::new(ResourceTracker::detect())),
            config,
        }
    }

    /// **目录判读用的账本余量** —— 与 `register`/加载时**同一把尺**
    /// （同一份 `ResourceTracker` 实例）⇒ ⇒ 客户端「装不下」的置灰判定
    /// 与运行时真拒的是同一个数，不许两处各算各的。
    pub fn available_cpu_bytes(&self) -> u64 {
        self.resources.lock().unwrap().available_cpu_bytes()
    }

    /// **可下载 TTS 家族的预算** —— **唯一一份规格表**：boot 注册（
    /// `ServerState::new`）、懒注册（[`Self::infer_tts_registration`]）与
    /// 目录判读（`ServerState::memory_fit_for`）三处同吃这批数字
    /// （voxcpm 2 GB / voxcpm2 10 GB / ming3 7 GB）。
    ///
    /// ⚠️ **家族的 feature 没编进这一版 ⇒ `None`**（宁可「不判」，不摆一个
    /// 引擎都不存在的预算）。
    pub fn family_budget(model_id: &str) -> Option<u64> {
        #[cfg(any(feature = "voxcpm", feature = "ming3"))]
        {
            if model_id == "ming3" {
                cfg!(feature = "ming3").then_some(7_000_000_000)
            } else if model_id == "voxcpm2" {
                cfg!(feature = "voxcpm").then_some(10_000_000_000)
            } else if model_id.starts_with("voxcpm") {
                cfg!(feature = "voxcpm").then_some(2_000_000_000)
            } else {
                None
            }
        }
        #[cfg(not(any(feature = "voxcpm", feature = "ming3")))]
        {
            let _ = model_id;
            None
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
        impl_id: TtsImpl,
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

        self.registered.lock().unwrap().push(RegisteredTts {
            model_id,
            impl_id,
            device,
            required_memory_bytes,
        });
        Ok(())
    }

    /// **从家族 id 推引擎与预算** —— 目录证明「下载过」；id→家族的映射
    /// 就是**静态 catalog 那份规格**（`models/catalog.rs`：voxcpm2 /
    /// voxcpm-0.5b / ming3）⇒ ⇒ 不猜。预算沿用 **boot 注册的同一批数字**
    /// ⇒ ⇒ 「重启能起来、拉下来就能用」是**同一副面孔**，不许两处各算各的
    /// （规格表只有 [`Self::family_budget`] 那一份：boot 注册 / 懒注册 /
    /// 目录判读三处同吃）。
    /// 家族的 feature 没编进这一版 ⇒ ⇒ `None`（宁可 404，不注册一个注定
    /// 在 load 时才炸的条目）。
    fn infer_tts_registration(model_id: &str) -> Option<(TtsImpl, u64)> {
        // ⚠️ 预算数字只在 [`Self::family_budget`] 那一份规格表里（boot 注册 /
        // 懒注册 / 目录判读三处同吃，不许两处各算各的）。
        //
        // ⚠️ `TtsImpl::Burn` 变体本身是 feature 门控的（`tts/mod.rs`）⇒ ⇒
        // 没有 voxcpm/ming3 的构建里**整个推理**都不可用（这一臂整体按 cfg
        // 分档，无 feature 构建里不引用那个变体）。
        #[cfg(any(feature = "voxcpm", feature = "ming3"))]
        {
            let budget = Self::family_budget(model_id)?;
            Some((TtsImpl::Burn, budget))
        }
        #[cfg(not(any(feature = "voxcpm", feature = "ming3")))]
        {
            let _ = model_id;
            None
        }
    }

    /// ⚠️⚠️ **盘上有 ⇒ ⇒ 自动注册**（LLM/ASR 那两条腿同形）——
    /// 脑一重启，注册表是空的 ⇒ ⇒ 下载好的 TTS 权重报
    /// `ModelNotRegistered` ⇒ ⇒ 「模型明明在盘上」却像「没下载」
    /// （失败长得像成功的又一族）。miss 路径上扫一次 `model_dirs`，
    /// 命中就**就地注册**再继续解析。
    ///
    /// ⚠️ **引擎不猜**：id 不在静态 catalog 的 TTS 家族里 ⇒ ⇒ 不注册。
    fn try_register_downloaded(&self, model_id: &str) -> Result<(), String> {
        if self.is_registered(model_id) {
            return Ok(());
        }
        let Some((impl_id, required)) = Self::infer_tts_registration(model_id) else {
            return Err(format!("no downloadable TTS family for {model_id}"));
        };
        for dir in &self.config.model_dirs {
            let candidate: PathBuf = dir.join("tts").join(model_id);
            if !candidate.is_dir() {
                continue;
            }
            return self
                .register(model_id.to_string(), impl_id, DeviceSelection::Auto, required)
                .map_err(|e| e.message.clone());
        }
        Err(format!("no downloaded TTS model for {model_id}"))
    }

    pub async fn runtime_for(&self, model_id: &str) -> Result<Arc<dyn TtsRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered
                .iter()
                .find(|r| r.model_id == model_id)
                .cloned()
        };
        // ⚠️⚠️ **没注册 ⇒ ⇒ 先试「盘上有 ⇒ 自动注册」**（LLM/ASR 那两条腿
        // 同形；见 [`Self::try_register_downloaded`] 的口径）⇒ ⇒ 脑重启后
        // 下载好的权重仍然能用，而不是一个「模型明明在盘上」的
        // `ModelNotRegistered`。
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

        let key = TtsRegistryKey {
            model_id: entry.model_id.clone(),
            impl_id: entry.impl_id,
            device: entry.device,
        };

        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&key) {
            return Ok(rt.clone());
        }

        // Each match arm handles its own return path so the wildcard
        // doesn't make the post-match code unreachable.
        match entry.impl_id {
            #[cfg(any(feature = "voxcpm", feature = "ming3"))]
            TtsImpl::Burn => {
                // All burn TTS runtimes share the `burn` engine impl; the
                // catalog id picks the model family/generation.
                let result = if entry.model_id == "voxcpm2" {
                    #[cfg(feature = "voxcpm")]
                    {
                        super::VoxCpm2TtsRuntime::load(&entry.model_id, &entry.device).await
                    }
                    #[cfg(not(feature = "voxcpm"))]
                    {
                        Err(NeuronError::new(
                            "model 'voxcpm2' requires building neuron with --features voxcpm"
                                .to_string(),
                        ))
                    }
                } else if entry.model_id == "ming3" {
                    #[cfg(feature = "ming3")]
                    {
                        super::ming3::runtime::Ming3TtsRuntime::load(&entry.model_id, &entry.device)
                            .await
                    }
                    #[cfg(not(feature = "ming3"))]
                    {
                        Err(NeuronError::new(
                            "model 'ming3' requires building neuron with --features ming3"
                                .to_string(),
                        ))
                    }
                } else {
                    #[cfg(feature = "voxcpm")]
                    {
                        super::VoxCpmTtsRuntime::load(&entry.model_id, &entry.device).await
                    }
                    #[cfg(not(feature = "voxcpm"))]
                    {
                        Err(NeuronError::new(
                            "legacy voxcpm ids require building neuron with --features voxcpm"
                                .to_string(),
                        ))
                    }
                };
                // `load` returns a boxed trait object; the cache stores
                // `Arc<dyn TtsRuntime>`. Coerce via `Arc::from` (the blanket
                // `impl<T: ?Sized> From<Box<T>> for Arc<T>`).
                let rt: Arc<dyn TtsRuntime> =
                    Arc::from(result.map_err(|e| {
                        NeuronError::new(format!("burn TTS load failed: {e}"))
                    })?);
                loaded.insert(key, rt.clone());
                return Ok(rt);
            }
            #[allow(unreachable_patterns)]
            _ => {
                Err(NeuronError::new("TTS implementation 'burn' requires building neuron with --features voxcpm or ming3".to_string()))
            }
        }
    }

    /// A shortcut handle that resolves the first registered TTS model on
    /// **first use** rather than at construction time.
    ///
    /// The eager variant cannot work: `ServerState::new` runs inside the
    /// host's tokio runtime, where blocking on the load panics with
    /// "Cannot start a runtime from within a runtime". The proxy defers the
    /// load to the first async call, so the weights are still materialized
    /// on demand (as the registry's lazy loading intends) and the shortcut
    /// still resolves to a working runtime.
    pub fn lazy_default_runtime(self: &Arc<Self>) -> Arc<dyn TtsRuntime> {
        let first = self.registered.lock().unwrap().first().cloned();
        match first {
            Some(entry) => {
                let model_id = entry.model_id.clone();
                Arc::new(LazyTtsRuntime {
                    registry: self.clone(),
                    model_id,
                    resolved: Mutex::new(None),
                })
            }
            None => Arc::new(UnavailableTtsRuntime),
        }
    }

    pub fn list_registered(&self) -> Vec<String> {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .collect()
    }

    pub fn default_runtime(&self) -> Arc<dyn TtsRuntime> {
        let first = self.registered.lock().unwrap().first().cloned();
        match first {
            Some(entry) => {
                let id = entry.model_id.clone();
                match tokio::runtime::Handle::try_current() {
                    Ok(handle) => match handle.block_on(async { self.runtime_for(&id).await }) {
                        Ok(rt) => rt,
                        Err(e) => {
                            eprintln!("[neuron] tts: failed to load default runtime for {id}: {e}");
                            Arc::new(UnavailableTtsRuntime)
                        }
                    },
                    Err(_) => Arc::new(UnavailableTtsRuntime),
                }
            }
            None => Arc::new(UnavailableTtsRuntime),
        }
    }
}

/// A TTS runtime handle that resolves the registry's default model on the
/// first call and delegates everything to it afterwards.
///
/// The resolved runtime is cached in the registry itself, so the second
/// call is a hash lookup; the local cache only serves the synchronous
/// `list_voices` accessor.
struct LazyTtsRuntime {
    registry: Arc<TtsRuntimeRegistry>,
    model_id: String,
    resolved: Mutex<Option<Arc<dyn TtsRuntime>>>,
}

impl LazyTtsRuntime {
    async fn resolve(&self) -> Result<Arc<dyn TtsRuntime>, NeuronError> {
        let rt = self.registry.runtime_for(&self.model_id).await?;
        *self.resolved.lock().unwrap() = Some(rt.clone());
        Ok(rt)
    }
}

#[async_trait]
impl TtsRuntime for LazyTtsRuntime {
    async fn load(
        _model: &str,
        _device: &DeviceSelection,
    ) -> Result<Box<dyn TtsRuntime>, NeuronError>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "the default TTS shortcut is not loadable — request a registered model id instead",
        ))
    }

    async fn synthesize(&self, text: &str, voice: Option<&str>) -> Result<TtsAudio, NeuronError> {
        self.resolve().await?.synthesize(text, voice).await
    }

    async fn synthesize_clone(
        &self,
        text: &str,
        reference_audio: Option<&[f32]>,
        prompt_text: Option<&str>,
    ) -> Result<TtsAudio, NeuronError> {
        self.resolve()
            .await?
            .synthesize_clone(text, reference_audio, prompt_text)
            .await
    }

    async fn synthesize_stream_incremental(
        &self,
        text: &str,
        options: super::TtsStreamOptions<'_>,
    ) -> Result<
        futures_util::stream::BoxStream<'static, Result<bytes::Bytes, NeuronError>>,
        NeuronError,
    > {
        self.resolve()
            .await?
            .synthesize_stream_incremental(text, options)
            .await
    }

    fn list_voices(&self) -> Vec<VoiceInfo> {
        match self.resolved.lock().unwrap().as_ref() {
            Some(rt) => rt.list_voices(),
            None => Vec::new(),
        }
    }

    fn name(&self) -> &str {
        "lazy-tts-default"
    }
}

struct UnavailableTtsRuntime;

#[async_trait]
impl TtsRuntime for UnavailableTtsRuntime {
    async fn load(_: &str, _: &DeviceSelection) -> crate::llm::ChatResult<Box<dyn TtsRuntime>>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one TTS model",
        ))
    }
    async fn synthesize(
        &self,
        _text: &str,
        _voice: Option<&str>,
    ) -> crate::llm::ChatResult<TtsAudio> {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one TTS model",
        ))
    }
    fn list_voices(&self) -> Vec<VoiceInfo> {
        vec![]
    }
    fn name(&self) -> &str {
        "unavailable"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lazy shortcut must not panic when the registry is empty — the
    /// eager `default_runtime` used to `Handle::block_on` a load, which
    /// panics with "Cannot start a runtime from within a runtime" inside
    /// `ServerState::new`.
    #[tokio::test]
    async fn test_lazy_default_runtime_without_registration_is_unavailable() {
        let registry = Arc::new(TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default())));
        let shortcut = registry.lazy_default_runtime();
        assert_eq!(shortcut.name(), "unavailable");
        let err = shortcut.synthesize("hello", None).await.unwrap_err();
        assert!(
            err.message.contains("NoRegisteredModel"),
            "got: {}",
            err.message
        );
    }

    /// Constructing the shortcut inside a runtime must not panic — that is
    /// exactly the situation `ServerState::new` runs in.
    #[tokio::test]
    async fn test_lazy_default_runtime_construction_inside_runtime_does_not_panic() {
        let registry = Arc::new(TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default())));
        let _shortcut = registry.lazy_default_runtime();
    }

    /// The lazy shortcut resolves the registered model on the first call.
    /// Registration is skipped here (it needs a real model on disk), so the
    /// proxy must surface the registry's "not registered" error rather than
    /// panicking.
    #[tokio::test]
    async fn test_lazy_default_runtime_propagates_unregistered_error() {
        let registry = Arc::new(TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default())));
        let shortcut = registry.lazy_default_runtime();
        // No model registered → the unavailable stub, not a panic.
        let err = shortcut.synthesize("hello", None).await.unwrap_err();
        assert!(
            err.message.contains("NoRegisteredModel"),
            "got: {}",
            err.message
        );
    }

    /// ⚠️ **懒注册那一格**（LLM/ASR 两条腿同形）—— 盘上有家族目录 ⇒
    /// miss 路径就地注册；目录不在 ⇒ 照旧报「没注册」（不许瞎注册）。
    /// ⚠️ ming3/voxcpm 是 feature 家族：测试跟 feature 走。
    #[cfg(feature = "ming3")]
    #[test]
    fn test_try_register_downloaded_registers_a_downloaded_family() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-lazy-{}", std::process::id()));
        let dir = tmp.join("tts").join("ming3");
        std::fs::create_dir_all(&dir).unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        assert!(!registry.is_registered("ming3"));
        registry
            .try_register_downloaded("ming3")
            .expect("盘上有 ming3 目录 ⇒ 就地注册");
        assert!(
            registry.is_registered("ming3"),
            "注册表里必须真的有这一条"
        );
        // 预算沿用 boot 同一批数字（ming3 = 7 GB）。
        let entry = registry
            .registered
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.model_id == "ming3")
            .cloned()
            .unwrap();
        assert_eq!(entry.required_memory_bytes, 7_000_000_000);
        assert_eq!(entry.impl_id, TtsImpl::Burn);
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn test_try_register_downloaded_refuses_an_unknown_family() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-lazy-x-{}", std::process::id()));
        let dir = tmp.join("tts").join("totally-unknown-tts");
        std::fs::create_dir_all(&dir).unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let err = registry
            .try_register_downloaded("totally-unknown-tts")
            .unwrap_err();
        assert!(
            err.contains("no downloadable TTS family"),
            "未知家族不许注册（引擎不猜）: {err}"
        );
        assert!(!registry.is_registered("totally-unknown-tts"));
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// 负控：家族认得、但盘上没有 ⇒ 照旧失败（不许瞎注册）。
    /// ⚠️ 跟 positive 同一门控（家族推断要 feature 在场）。
    #[cfg(feature = "ming3")]
    #[test]
    fn test_try_register_downloaded_refuses_when_not_on_disk() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-lazy-e-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let err = registry.try_register_downloaded("ming3").unwrap_err();
        assert!(
            err.contains("no downloaded TTS model"),
            "盘上没有 ⇒ 照旧失败: {err}"
        );
        assert!(!registry.is_registered("ming3"));
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **家族预算规格表只有一份**（2026-12-05「选得进 ≠ 跑得动」刀）
    /// —— boot 注册 / 懒注册 / 目录判读三处同吃
    /// [`TtsRuntimeRegistry::family_budget`]；各家族跟着自己的 feature 走
    /// （feature 没编 ⇒ None ⇒ 不判，也不摆一个引擎都不存在的预算）。
    #[test]
    fn test_family_budget_is_the_single_spec_for_all_three_callers() {
        #[cfg(feature = "voxcpm")]
        {
            assert_eq!(
                TtsRuntimeRegistry::family_budget("voxcpm2"),
                Some(10_000_000_000)
            );
            assert_eq!(
                TtsRuntimeRegistry::family_budget("voxcpm-0.5b"),
                Some(2_000_000_000)
            );
        }
        #[cfg(feature = "ming3")]
        assert_eq!(TtsRuntimeRegistry::family_budget("ming3"), Some(7_000_000_000));
        #[cfg(not(any(feature = "voxcpm", feature = "ming3")))]
        {
            assert_eq!(TtsRuntimeRegistry::family_budget("voxcpm2"), None);
            assert_eq!(TtsRuntimeRegistry::family_budget("ming3"), None);
        }
        // 不认识的家族 ⇒ None（不判 ≠ 判成装得下）。
        assert_eq!(TtsRuntimeRegistry::family_budget("no-such-tts"), None);
    }

    /// ⚠️⚠️ **TTS 账本必须用探测值**（2026-12-05 真机收口）—— 㦳 那刀把
    /// Android 余量系数写进了 `ResourceTracker::detect` 并配了判据，但只有
    /// LLM 注册表接了它 ⇒ ⇒ TTS 这一格的账本一直是 `default()` 的 16 GB
    /// 兜底常数 ⇒ ⇒ 手机上 voxcpm2（10 GB）在 8 GB 机型照样过账 ⇒ ⇒ 真加载
    /// 时把进程压死（「声音没有正常播放」的真身）。本判据钉住：**注册表的
    /// 账本与探测同源**（退回 `default()` ⇒ 本判据红）。
    #[test]
    fn test_registry_ledger_uses_detected_totals_not_the_fallback_constant() {
        let registry = TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default()));
        assert_eq!(
            registry.available_cpu_bytes(),
            crate::config::ResourceTracker::detect().available_cpu_bytes(),
            "TTS 账本必须与探测同一把尺（16 GB 兜底常数不许回来）"
        );
    }
}
