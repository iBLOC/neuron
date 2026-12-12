use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::models::EngineType;

/// A pre-registered model entry. `capability` selects the target
/// registry; `engine` is the *impl id* (e.g. `"candle"`, `"echo"`,
/// `"burn"`), parsed by that capability's `*Impl::parse`. Serialized
/// configs without `capability` default to `Llm` for backward compat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRegistration {
    pub model_id: String,
    /// The impl id (`"candle"` / `"echo"` / `"burn"`), NOT the
    /// capability — see `capability` for the target registry.
    pub engine: String,
    /// Target registry (LLM / TTS / ASR / Rerank / Embedding).
    #[serde(default)]
    pub capability: EngineType,
    pub device: DeviceSelection,
    pub required_memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeuronConfig {
    pub port: u16,
    pub host: String,
    pub llm_model_path: Option<String>,
    pub tts_model_path: Option<String>,
    pub asr_model_path: Option<String>,
    pub rerank_model_path: Option<String>,
    pub device: DeviceSelection,
    pub default_llm_model: Option<String>,
    pub default_tts_model: Option<String>,
    pub default_asr_model: Option<String>,
    pub default_rerank_model: Option<String>,
    /// One or more filesystem roots scanned for downloaded model
    /// weights. Models are searched in order; the first directory
    /// that contains a `{engine}/{id}/` subdirectory wins. Defaults
    /// to a single entry `$HOME/.neuron/models/`.
    pub model_dirs: Vec<PathBuf>,
    /// Source id used when no per-engine or per-model override is
    /// set. Defaults to `"modelscope"`.
    pub default_source_id: String,
    /// Engine-level source override: pull requests for this engine
    /// use the registered source under this id instead of the
    /// default source.
    pub per_engine_source: HashMap<EngineType, String>,
    /// Model-level source override. Key is `"engine/id"` (e.g.
    /// `"llm/qwen2.5-0.5b"`); value is the source id.
    pub per_model_source: HashMap<String, String>,
    /// Per-source base URL / endpoint. Source implementations may
    /// use this to redirect downloads (e.g. HuggingFaceSource
    /// passes it through to `HF_ENDPOINT`).
    pub source_endpoints: HashMap<String, String>,
    /// Pre-registered models for the runtime registries.
    pub registrations: Vec<ModelRegistration>,
    /// Model scheduler knobs (queue, memory budget, idle recycling).
    /// Serde-defaulted so pre-scheduler serialized configs load
    /// unchanged.
    #[serde(default)]
    pub scheduler: crate::scheduler::SchedulerConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DeviceSelection {
    #[default]
    Auto,
    Cpu,
    /// NVIDIA GPU. `NEURON_DEVICE` accepts both `nvidia` and the `cuda`
    /// alias (the scheduler's platform key for this device is `cuda`).
    #[serde(alias = "cuda")]
    Nvidia,
    Apple,
    Vulkan,
    /// **DirectML EP** (2026-12-13, device-adaptive acceleration knife).
    ///
    /// ⚠ **DirectML is a GPU tier, NOT an NPU tier** -- it runs on any
    /// DirectX 12 capable device (Intel integrated GPU, AMD, NVIDIA).
    /// Labelling it "Intel acceleration" would be a category error, so the
    /// data plane keeps it apart from [`Self::Npu`].
    ///
    /// ⚠ The EP itself lives in the **runtime** (`onnxruntime.dll` is
    /// loaded dynamically) -- so this variant means "ask for the DirectML
    /// EP", and whether it exists is a *runtime* question, not a build one.
    #[serde(alias = "dml")]
    DirectMl,
    /// **OpenVINO EP** (Intel). `device_type` may be `CPU` / `GPU` / `NPU`.
    ///
    /// ⚠ Like DirectML this is a *runtime* EP (it lives in the loaded
    /// `onnxruntime.dll` + the OpenVINO runtime), not a cargo feature.
    #[serde(alias = "ov")]
    OpenVino,
    /// **NPU tier** (Intel NPU via OpenVINO EP, Qualcomm NPU via WinML/QNN).
    ///
    /// ⚠ "NPU" is a *device class*, not a backend -- which EP carries it
    /// depends on the machine (OpenVINO on Windows x86, WinML/QNN on
    /// Windows ARM, QNN on Android). The tier name stays stable; the
    /// binding is resolved at runtime.
    Npu,
    /// **AMD GPU tier**.
    ///
    /// ⚠ neuron has **no ROCm leg** today -- an AMD GPU can only be served
    /// by the Vulkan tier or the DirectML EP. The variant exists so the
    /// strategy layer can say "AMD GPU requested" honestly instead of
    /// silently pretending the machine has no GPU.
    Amd,
    /// **ROCm tier** (AMD's own compute stack).
    ///
    /// ⚠ **License-restricted**: the ROCm runtime is not bundled -- the user
    /// installs it. The tier exists so the strategy layer can say "AMD GPU
    /// requested, ROCm not installed" instead of pretending the machine has
    /// no GPU.
    #[serde(alias = "amd_rocm")]
    Rocm,
    /// **NNAPI tier** (Android's system API -- no extra runtime needed).
    ///
    /// ⚠ The probe for this tier landed with this knife, but **no reading
    /// has been taken on real hardware yet** and the licence question for the
    /// underlying QNN path is still open -- see `TierAvailability`.
    Nnapi,
    /// **QNN tier** (Qualcomm's closed SDK).
    ///
    /// ⚠ **License-restricted**: the QNN SDK cannot be redistributed with
    /// the installer -- the user has to install it. See `TierAvailability`.
    #[serde(alias = "htp")]
    Qnn,
}

impl DeviceSelection {
    /// Stable name (the readback surface, logs and the ledger all use this
    /// string -- never the `Debug` form).
    pub fn name(self) -> &'static str {
        match self {
            DeviceSelection::Auto => "auto",
            DeviceSelection::Cpu => "cpu",
            DeviceSelection::Nvidia => "nvidia",
            DeviceSelection::Apple => "apple",
            DeviceSelection::Vulkan => "vulkan",
            DeviceSelection::DirectMl => "directml",
            DeviceSelection::OpenVino => "openvino",
            DeviceSelection::Npu => "npu",
            DeviceSelection::Amd => "amd",
            DeviceSelection::Rocm => "rocm",
            DeviceSelection::Nnapi => "nnapi",
            DeviceSelection::Qnn => "qnn",
        }
    }

    /// Is this tier served out of the **GPU** pool (VRAM) rather than the
    /// CPU pool (RAM)?
    ///
    /// ⚠ Every accelerator tier -- including the new DirectML / OpenVINO /
    /// NPU / AMD ones -- books against the GPU pool, because that is where
    /// the weights land. The resource ledger must not treat an NPU tier as
    /// if it lived in system RAM.
    pub fn is_accelerator(self) -> bool {
        matches!(
            self,
            DeviceSelection::Nvidia
                | DeviceSelection::Apple
                | DeviceSelection::Vulkan
                | DeviceSelection::DirectMl
                | DeviceSelection::OpenVino
                | DeviceSelection::Npu
                | DeviceSelection::Amd
                | DeviceSelection::Rocm
                | DeviceSelection::Nnapi
                | DeviceSelection::Qnn
        )
    }

    /// Parse a tier name as written by a user (`NEURON_DEVICE=`,
    /// `NEURON_TEST_ACCEL=device=`, a config file).
    ///
    /// ⚠ Unknown values return `None` -- **never guess**. The caller has to
    /// speak up ("unrecognised tier, here is the list") instead of
    /// silently landing on some other tier.
    pub fn from_env_value(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(DeviceSelection::Auto),
            "cpu" => Some(DeviceSelection::Cpu),
            "nvidia" | "cuda" => Some(DeviceSelection::Nvidia),
            "apple" | "metal" => Some(DeviceSelection::Apple),
            "vulkan" => Some(DeviceSelection::Vulkan),
            "directml" | "dml" => Some(DeviceSelection::DirectMl),
            "openvino" | "ov" => Some(DeviceSelection::OpenVino),
            "npu" => Some(DeviceSelection::Npu),
            "amd" => Some(DeviceSelection::Amd),
            "rocm" => Some(DeviceSelection::Rocm),
            "nnapi" => Some(DeviceSelection::Nnapi),
            "qnn" | "htp" => Some(DeviceSelection::Qnn),
            _ => None,
        }
    }

    /// Every tier name a user may write (for error messages).
    pub fn known_names() -> &'static [&'static str] {
        &[
            "auto", "cpu", "nvidia", "cuda", "apple", "metal", "vulkan", "directml", "dml",
            "openvino", "ov", "npu", "amd", "rocm", "nnapi", "qnn", "htp",
        ]
    }
}

impl NeuronConfig {
    pub fn default_port() -> u16 {
        8083
    }

    pub fn default_host() -> String {
        "0.0.0.0".to_string()
    }

    /// Default model directory: `$HOME/.neuron/models/`.
    ///
    /// Deliberately does not touch the filesystem, so callers that want
    /// a stable path (tests, path arithmetic) get one. Use
    /// [`Self::resolved_model_dir`] when bootstrapping a config.
    ///
    /// `HOME` is not set for GUI-launched processes on Windows, so fall
    /// back to `USERPROFILE` before giving up and returning a
    /// cwd-relative path (which would silently strand the model library).
    pub fn default_model_dir() -> PathBuf {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(".neuron").join("models")
    }

    /// [`Self::default_model_dir`] plus a migration fallback: when the
    /// new path is absent but the pre-rename `$HOME/.neure/models/`
    /// exists, the old path is returned so an already-downloaded model
    /// library survives the rename.
    pub fn resolved_model_dir() -> PathBuf {
        let current = Self::default_model_dir();
        if current.is_dir() {
            return current;
        }
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".to_string());
        let legacy = PathBuf::from(home).join(".neure").join("models");
        if legacy.is_dir() {
            tracing::warn!(
                legacy = %legacy.display(),
                replacement = %current.display(),
                "using the pre-rename model directory; move it to the new path to silence this",
            );
            return legacy;
        }
        current
    }

    /// **模型库根目录**（按优先级）—— `NEURON_MODEL_DIRS`（多根，平台分隔符）
    /// → `NEURON_MODEL_DIR` → **`NEURON_MODELS_DIR`**（**嵌脑那一格**：端脑启动时
    /// 把它指向宿主给的 `<data_dir>/models`）→ 默认 [`Self::resolved_model_dir`]。
    ///
    /// ⚠️ **为什么必须有这一个真相源**（2026-11-26 刀 16 续）：**注册面**（boot
    /// 扫描／懒注册）与**加载面**（`CandleLlmRuntime::resolve_model_path`）各
    /// 有一套 ⇒ ⇒ 同一个模型在同一个决策里被判成两个相反的结论 ⇒ ⇒ 嵌脑
    /// 形态里表现为「**引擎注册上了、权重找不到**」（真机逐字：`model
    /// 'qwen3-0.6b' not found under ./.neuron/models`）⇒ ⇒ 而盘上**明明
    /// 有**那份权重 ⇒ ⇒ 失败长得像「模型没下载」。
    ///
    /// ⚠️ 默认那一档**永远排在最后**（不是「env 有就不看默认」）⇒ ⇒ 桌面端
    /// 指了 `NEURON_MODELS_DIR` 也不会丢掉 `~/.neuron/models` 里
    /// 已下载的模型。
    ///
    /// ⚠️ 多根分隔符走 `std::env::split_paths`（Windows `;`／Unix
    /// `:`）⇒ ⇒ **Windows 的盘符 `C:` 不会被当成分隔符**
    /// （`split(':')` 会）⇒ ⇒ 单根那两格**不拆**。
    pub fn model_roots() -> Vec<PathBuf> {
        Self::model_roots_from(|var| std::env::var(var).ok(), Self::resolved_model_dir())
    }

    /// **纯函数那一半**：根的解析只依赖**传入的 env 取值函数**与**传入的默认根**
    /// ⇒ ⇒ 判据可以在**不碰进程环境**的前提下证「优先级与布局」⇒ ⇒
    /// **不与别的判据抢环境变量**（共享工作树上并行测试互抢 env 是已量过的事：
    /// 三条 ASR 判据就是这么红的 ⇒ ⇒ 本刀不许再添一个 racer）。
    pub fn model_roots_from(
        get: impl Fn(&str) -> Option<String>,
        default_root: PathBuf,
    ) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        // 多根那一格：平台分隔符（Windows `;`／Unix `:`）。
        if let Some(v) = get("NEURON_MODEL_DIRS") {
            roots.extend(std::env::split_paths(&v).filter(|p| !p.as_os_str().is_empty()));
        }
        // 单根那两格：**不拆**（一个目录本来就不含第二个分隔符；拆了
        // Windows 的 `C:` 就断了）。
        for var in ["NEURON_MODEL_DIR", "NEURON_MODELS_DIR"] {
            if let Some(v) = get(var)
                && !v.is_empty()
            {
                roots.push(PathBuf::from(v));
            }
        }
        if !roots.iter().any(|r| r == &default_root) {
            roots.push(default_root);
        }
        roots
    }

    /// Default candle device for inference. Returns CPU since
    /// the chronos2 WIP path uses this and candle's CPU device
    /// is always available; explicit CUDA / Metal selection
    /// happens at runtime once the model is loaded.
    #[cfg(feature = "candle")]
    pub fn default_device() -> candle::Device {
        candle::Device::Cpu
    }

    pub fn new() -> Self {
        Self {
            port: Self::default_port(),
            host: Self::default_host(),
            llm_model_path: None,
            tts_model_path: None,
            asr_model_path: None,
            rerank_model_path: None,
            device: DeviceSelection::Auto,
            default_llm_model: None,
            default_tts_model: None,
            default_asr_model: None,
            default_rerank_model: None,
            model_dirs: Self::model_roots(),
            default_source_id: "modelscope".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
            source_endpoints: HashMap::new(),
            registrations: Vec::new(),
            scheduler: crate::scheduler::SchedulerConfig::default(),
        }
    }

    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    pub fn with_host(mut self, host: impl Into<String>) -> Self {
        self.host = host.into();
        self
    }

    pub fn with_llm_model(mut self, model: impl Into<String>) -> Self {
        self.default_llm_model = Some(model.into());
        self
    }

    pub fn with_tts_model(mut self, model: impl Into<String>) -> Self {
        self.default_tts_model = Some(model.into());
        self
    }

    pub fn with_asr_model(mut self, model: impl Into<String>) -> Self {
        self.default_asr_model = Some(model.into());
        self
    }

    pub fn with_rerank_model(mut self, model: impl Into<String>) -> Self {
        self.default_rerank_model = Some(model.into());
        self
    }

    pub fn with_device(mut self, device: DeviceSelection) -> Self {
        self.device = device;
        self
    }

    /// Append a model directory to the search list. Multiple calls
    /// accumulate.
    pub fn with_model_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.model_dirs.push(path.into());
        self
    }

    /// **Replace** the whole model-directory list — the embedded /
    /// mobile path uses this to point the library at a writable
    /// host-provided directory.
    ///
    /// ⚠️ 语义与 [`Self::with_model_dir`]（追加）相反：这里整体替换，
    /// 因为 `Registry::root()`（pull 落盘、删除的基准）**取第一个**
    /// 目录 —— 若在默认目录之后追加，宿主给的目录永远排第二，
    /// 下载仍会落进 `~/.neuron/models`（Android 上那是一条不可写的
    /// 死路：进程无 `$HOME`，工作目录是 `/`）。空列表被忽略（保留
    /// 默认），`root()` 永远有得指。
    pub fn with_model_dirs(mut self, dirs: Vec<PathBuf>) -> Self {
        if !dirs.is_empty() {
            self.model_dirs = dirs;
        }
        self
    }

    /// Set the default source id (used when no per-engine or
    /// per-model override is set).
    pub fn with_default_source(mut self, source_id: impl Into<String>) -> Self {
        self.default_source_id = source_id.into();
        self
    }

    /// Override the source for all models of a given engine.
    pub fn with_engine_source(mut self, engine: EngineType, source_id: impl Into<String>) -> Self {
        self.per_engine_source.insert(engine, source_id.into());
        self
    }

    /// Override the source for a specific `(engine, model_id)` pair.
    /// The id is stored as a `"engine/id"` key.
    pub fn with_model_source(
        mut self,
        engine: EngineType,
        model_id: impl Into<String>,
        source_id: impl Into<String>,
    ) -> Self {
        let key = format!("{}/{}", engine.as_str(), model_id.into());
        self.per_model_source.insert(key, source_id.into());
        self
    }

    /// Set a base URL / endpoint for a registered source.
    pub fn with_source_endpoint(
        mut self,
        source_id: impl Into<String>,
        endpoint: impl Into<String>,
    ) -> Self {
        self.source_endpoints
            .insert(source_id.into(), endpoint.into());
        self
    }

    pub fn with_registration(
        self,
        model_id: impl Into<String>,
        engine: impl Into<String>,
        device: DeviceSelection,
        required_memory_bytes: u64,
    ) -> Self {
        self.with_registration_for_capability(
            EngineType::Llm,
            model_id,
            engine,
            device,
            required_memory_bytes,
        )
    }

    /// Register a model under a specific capability. Use this when
    /// registering TTS / ASR / Rerank / Embedding models (the
    /// convenience `with_registration` is LLM-only for backward
    /// compat).
    pub fn with_registration_for_capability(
        mut self,
        capability: EngineType,
        model_id: impl Into<String>,
        engine: impl Into<String>,
        device: DeviceSelection,
        required_memory_bytes: u64,
    ) -> Self {
        self.registrations.push(ModelRegistration {
            model_id: model_id.into(),
            engine: engine.into(),
            capability,
            device,
            required_memory_bytes,
        });
        self
    }

    pub fn with_llm_registration(
        self,
        model_id: impl Into<String>,
        engine: impl Into<String>,
        device: DeviceSelection,
    ) -> Self {
        self.with_registration_for_capability(
            EngineType::Llm,
            model_id,
            engine,
            device,
            2_000_000_000,
        )
    }

    pub fn with_tts_registration(
        self,
        model_id: impl Into<String>,
        engine: impl Into<String>,
        device: DeviceSelection,
    ) -> Self {
        self.with_registration_for_capability(
            EngineType::Tts,
            model_id,
            engine,
            device,
            2_000_000_000,
        )
    }

    pub fn with_asr_registration(
        self,
        model_id: impl Into<String>,
        engine: impl Into<String>,
        device: DeviceSelection,
    ) -> Self {
        self.with_registration_for_capability(
            EngineType::Asr,
            model_id,
            engine,
            device,
            1_500_000_000,
        )
    }

    pub fn with_rerank_registration(
        self,
        model_id: impl Into<String>,
        engine: impl Into<String>,
        device: DeviceSelection,
    ) -> Self {
        self.with_registration_for_capability(
            EngineType::Rerank,
            model_id,
            engine,
            device,
            500_000_000,
        )
    }

    pub fn with_embedding_registration(
        self,
        model_id: impl Into<String>,
        engine: impl Into<String>,
        device: DeviceSelection,
    ) -> Self {
        self.with_registration_for_capability(
            EngineType::Embedding,
            model_id,
            engine,
            device,
            200_000_000,
        )
    }

    /// Build a config from process environment. See the spec for the
    /// full env-var table.
    pub fn from_env() -> Self {
        Self::from_env_map(&std::env::vars().collect())
    }

    /// Build a config from a custom env map. Used by tests so they
    /// don't have to mutate real process env.
    pub fn from_env_map(env: &HashMap<String, String>) -> Self {
        let mut cfg = Self::new();
        apply_port_env(&mut cfg, env);
        apply_host_env(&mut cfg, env);
        apply_device_env(&mut cfg, env);
        apply_model_dirs_env(&mut cfg, env);
        apply_default_source_env(&mut cfg, env);
        apply_per_engine_sources_env(&mut cfg, env);
        apply_per_model_sources_env(&mut cfg, env);
        apply_source_endpoints_env(&mut cfg, env);
        apply_scheduler_env(&mut cfg, env);
        cfg
    }

    /// Cross-field validation. Currently a no-op returning Ok; future
    /// checks (e.g. "all model_dirs exist on disk", "default_source_id
    /// is in SourceRegistry") plug in here without changing the
    /// `from_env_map` contract.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        Ok(())
    }
}

/// Current env-var prefix. Every public knob is read as
/// `NEURON_<SUFFIX>`.
const ENV_PREFIX: &str = "NEURON_";

/// Prefix used before the neure → neuron rename. Still honored so
/// deployed configs keep working; every fallback hit logs a warning.
const LEGACY_ENV_PREFIX: &str = "NEURE_";

/// Read an env var by suffix, preferring `NEURON_<suffix>` and falling
/// back to the pre-rename `NEURE_<suffix>`.
///
/// `suffix` is the part after the prefix, e.g. `"LLM_MODEL_PATH"`.
pub fn env_var(suffix: &str) -> Option<String> {
    resolve_env(suffix, |key| std::env::var(key).ok())
}

/// **测试用途**的后端固定入口（`NEURON_TEST_BACKEND`）。
///
/// 格式：`llm=candle,asr=tract`（能力槽=后端）⇒ ⇒ 把那个能力槽**钉死**在那个后端，
/// 覆盖生产路径的自动调度（`NEURON_LLM_RUNTIME` 等）。
///
/// ⚠️ **这是给 benchmark 的测试入口，不是生产语义** —— 生产路径该走自动调度；
/// 不钉死的话，「同一枚模型 × 每个能服务它的后端」这组组合根本跑不出来。
pub fn test_backend_pin(capability: &str) -> Option<String> {
    parse_pin(env_var("TEST_BACKEND")?, capability)
}

/// **测试用途**的加速开关固定入口（`NEURON_TEST_ACCEL`）。
///
/// 格式：`device=vulkan,dtype=bf16,isq=q4_0`（旋钮=取值）⇒ ⇒ 覆盖
/// `NEURON_DEVICE` / `NEURON_LLM_DTYPE` / `NEURON_MISTRALRS_ISQ`。
///
/// ⚠️ 同上：**测试用途**。
pub fn test_accel_pin(knob: &str) -> Option<String> {
    parse_pin(env_var("TEST_ACCEL")?, knob)
}

/// `a=1,b=2` 里取 `key` 的值（键大小写不敏感，值去空白）。
fn parse_pin(raw: String, key: &str) -> Option<String> {
    raw.split(',')
        .filter_map(|part| part.split_once('='))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// [`env_var`] against a caller-supplied snapshot, such as the map
/// handed to [`NeuronConfig::from_env_map`].
pub fn env_map_get(env: &HashMap<String, String>, suffix: &str) -> Option<String> {
    resolve_env(suffix, |key| env.get(key).cloned())
}

/// Result-returning counterpart of [`env_var`], so call sites that
/// `match` or `if let Ok(..)` on `std::env::var` keep their shape. An
/// unset var and a non-UTF-8 var are both reported as `NotPresent`.
pub fn env_var_result(suffix: &str) -> Result<String, std::env::VarError> {
    match resolve_env(suffix, |key| std::env::var(key).ok()) {
        Some(v) => Ok(v),
        None => Err(std::env::VarError::NotPresent),
    }
}

fn resolve_env(suffix: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    let current = format!("{ENV_PREFIX}{suffix}");
    if let Some(v) = lookup(&current) {
        return Some(v);
    }
    let legacy = format!("{LEGACY_ENV_PREFIX}{suffix}");
    let v = lookup(&legacy)?;
    tracing::warn!(
        legacy = %legacy,
        replacement = %current,
        "env var uses the pre-rename name; update it, this fallback is temporary",
    );
    Some(v)
}

/// Strip either the current or the legacy prefix. Warns when the legacy
/// one matched, mirroring [`resolve_env`].
fn strip_env_prefix<'a>(key: &'a str, suffix: &str) -> Option<&'a str> {
    let current = format!("{ENV_PREFIX}{suffix}");
    if let Some(rest) = key.strip_prefix(&current) {
        return Some(rest);
    }
    let legacy = format!("{LEGACY_ENV_PREFIX}{suffix}");
    let rest = key.strip_prefix(&legacy)?;
    tracing::warn!(
        legacy = %key,
        replacement = %format!("{current}{rest}"),
        "env var uses the pre-rename name; update it, this fallback is temporary",
    );
    Some(rest)
}

fn apply_port_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    // NEURON_PORT: parses as u16, invalid values fall back to the
    // default rather than panicking — env var typos shouldn't
    // crash startup.
    if let Some(v) = env_map_get(env, "PORT")
        && let Ok(port) = v.parse::<u16>()
    {
        cfg.port = port;
    }
}

fn apply_host_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    // NEURON_HOST: any non-empty string wins. Empty values fall
    // through to the default (0.0.0.0) so a stray `NEURON_HOST=`
    // shell export doesn't break bind.
    if let Some(v) = env_map_get(env, "HOST")
        && !v.is_empty()
    {
        cfg.host = v;
    }
}

fn apply_device_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    // NEURON_DEVICE: accepts auto | cpu | nvidia (alias: cuda) | apple |
    // vulkan | directml (alias: dml) | openvino (alias: ov) | npu | amd.
    // Unknown values fall through to the default (`Auto`) — an
    // env-var typo shouldn't crash startup; a startup-time warning is
    // logged in ServerState when the resolved value isn't recognised by
    // the candle backend.
    // ⚠️ **测试 pin 优先**（`NEURON_TEST_ACCEL=device=...`）⇒ ⇒ benchmark 要的是
    // 「钉死一个档」，不是「让自动调度挑」⇒ ⇒ 生产路径没设这个变量时行为不变。
    let pinned = env_map_get(env, "TEST_ACCEL").and_then(|raw| parse_pin(raw, "device"));
    if let Some(v) = pinned.or_else(|| env_map_get(env, "DEVICE"))
        && let Ok(d) = serde_json::from_str::<DeviceSelection>(&format!("\"{v}\""))
    {
        cfg.device = d;
    }
}

fn apply_model_dirs_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    // NEURON_MODEL_DIRS (multi-value, colon-separated) takes
    // priority over NEURON_MODEL_DIR (single-value legacy).
    if let Some(dirs) = env_map_get(env, "MODEL_DIRS") {
        cfg.model_dirs = dirs
            .split(':')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect();
    } else if let Some(dir) = env_map_get(env, "MODEL_DIR") {
        cfg.model_dirs = vec![PathBuf::from(dir)];
    }
}

fn apply_default_source_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    if let Some(v) = env_map_get(env, "DEFAULT_SOURCE") {
        cfg.default_source_id = v;
    }
}

fn apply_per_engine_sources_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    let engine_map: &[(EngineType, &str)] = &[
        (EngineType::Llm, "LLM_SOURCE"),
        (EngineType::Tts, "TTS_SOURCE"),
        (EngineType::Asr, "ASR_SOURCE"),
        (EngineType::Rerank, "RERANK_SOURCE"),
    ];
    for (engine, suffix) in engine_map {
        if let Some(v) = env_map_get(env, suffix) {
            cfg.per_engine_source.insert(*engine, v);
        }
    }
}

fn apply_per_model_sources_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    // Per-model: NEURON_MODEL_SOURCE_<ENGINE>_<ID_UPPER>.
    // For example, NEURON_MODEL_SOURCE_LLM_QWEN2_5_0_5B=qwen2-5-0-5b → "llm/qwen2-5-0-5b"
    // (We keep underscores as hyphens in the model_id portion.
    // A trailing dot-separated version like `qwen2.5-0.5b` is not
    // representable in env-var form; users can call `with_model_source`
    // directly for those.)
    for (k, v) in env {
        if let Some(rest) = strip_env_prefix(k, "MODEL_SOURCE_") {
            let lower = rest.to_lowercase();
            if let Some((engine, model_id)) = lower.split_once('_') {
                let engine_typed = match engine {
                    "llm" => Some(EngineType::Llm),
                    "tts" => Some(EngineType::Tts),
                    "asr" => Some(EngineType::Asr),
                    "rerank" => Some(EngineType::Rerank),
                    _ => None,
                };
                if let Some(e) = engine_typed {
                    let normalized = model_id.replace('_', "-");
                    cfg.per_model_source
                        .insert(format!("{}/{}", e.as_str(), normalized), v.clone());
                }
            }
        }
    }
}

fn apply_source_endpoints_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    // Source endpoints: NEURON_SOURCE_<ID>_ENDPOINT.
    for (k, v) in env {
        if let Some(rest) = strip_env_prefix(k, "SOURCE_")
            && let Some(source_id) = rest.strip_suffix("_ENDPOINT")
        {
            let id_lower = source_id.to_lowercase();
            cfg.source_endpoints.insert(id_lower, v.clone());
        }
    }
}

fn apply_scheduler_env(cfg: &mut NeuronConfig, env: &HashMap<String, String>) {
    // NEURON_SCHEDULER_ENABLED: true/1/false/0 (anything unparseable
    // keeps the default, mirroring the other env appliers).
    if let Some(v) = env_map_get(env, "SCHEDULER_ENABLED") {
        match v.to_lowercase().as_str() {
            "true" | "1" | "yes" => cfg.scheduler.enabled = true,
            "false" | "0" | "no" => cfg.scheduler.enabled = false,
            _ => {}
        }
    }
    // NEURON_SCHEDULER_BUDGET_MB: resident-weight budget in MiB; 0 /
    // unset = derive from total RAM.
    if let Some(v) = env_map_get(env, "SCHEDULER_BUDGET_MB")
        && let Ok(mb) = v.parse::<u64>()
    {
        cfg.scheduler.budget_bytes = mb.saturating_mul(1024 * 1024);
    }
    if let Some(v) = env_map_get(env, "SCHEDULER_IDLE_SECS")
        && let Ok(secs) = v.parse::<u64>()
    {
        cfg.scheduler.idle_evict_secs = secs;
    }
    if let Some(v) = env_map_get(env, "SCHEDULER_MAX_CONCURRENCY")
        && let Ok(n) = v.parse::<u32>()
    {
        cfg.scheduler.max_concurrent_per_model = n;
    }
    if let Some(v) = env_map_get(env, "SCHEDULER_MAX_QUEUE_WAIT_SECS")
        && let Ok(secs) = v.parse::<u64>()
    {
        cfg.scheduler.max_queue_wait_secs = secs;
    }
    if let Some(v) = env_map_get(env, "SCHEDULER_PLATFORM")
        && !v.is_empty()
    {
        cfg.scheduler.platform = v.to_lowercase();
    }
}

impl Default for NeuronConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Validate that a path exists and is a directory. Used by all 5
/// model types' runtime loaders to dedupe the "is this path even
/// usable?" check that follows every `std::env::var(...).map(...)`.
///
/// Errors (the `label` is the env-var name or runtime description,
/// so the error reads naturally regardless of who calls this):
///   * path missing → `"{label} does not exist: …"`
///   * path is a file → `"{label} is not a directory: …"`
///
/// This deliberately does NOT read the env var. Each caller reads
/// its own env var (so it can produce a runtime-specific error when
/// the var is unset, e.g. "Download a Qwen model from HuggingFace")
/// and then calls `ensure_dir` on the resulting `PathBuf`.
pub fn ensure_dir(path: &std::path::Path, label: &str) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{label} does not exist: {}", path.display()));
    }
    if !path.is_dir() {
        return Err(format!("{label} is not a directory: {}", path.display()));
    }
    Ok(())
}

/// 兜底常量 —— **不是测到的值**。
///
/// 只在探测失败时用 ⇒ ⇒ 而且必须**自报家门**（`TotalsSource::Fallback`）。
/// 它的代价已经被量出来过：8 GB 的 GPU 兜底在一张 24 GiB 的卡上，把一个
/// **真放得下**的 3B 模型（f32 物化 12 GiB）**拒了** ⇒ ⇒ 所以兜底不是
/// 「保守的默认值」，是**一条会犯错的债** ⇒ ⇒ 越少用越好，用了就得说。
const FALLBACK_CPU_BYTES: u64 = 16_000_000_000;
const FALLBACK_GPU_BYTES: u64 = 8_000_000_000;

/// **手机那一档的 CPU 账本余量系数** —— (MemTotal + SwapTotal) × 0.6。
///
/// ⚠️ 为什么手机要有它（2026-12-05）：`/proc/meminfo` 的 `MemTotal` 是
/// **全机**内存 ⇒ 账本按「全机都能给这个 App」记账 ⇒ voxcpm2（预算
/// 10 GB）在 12 GB 机型上**过账** ⇒ 真加载时整机内存压力上来 ⇒ LMK
/// 把 App 杀掉（「程序崩溃了」＝比报错更糟的一种不诚实）。系数 0.6 的
/// 两个读数：8 GB 机型 ≈ 4.8 GB —— voxcpm-0.5b（预算 2 GB）**进得去**，
/// voxcpm2（10 GB）／ming3（7 GB）**被账本如实拒**；桌面平台**全额记账**
/// （这条纪律只属于手机）。
///
/// ⚠️ 2026-12-06 起**算上 swap**（用户实证裁定）：16 GB 旗舰折叠机带
/// 「内存扩展」（MIUI 的 SwapTotal）—— voxcpm2 的 9.2 GB f32 物化在那台
/// 机上**真跑完了**（没有 LMK，只有换页慢）⇒ 「物理装不下」的判决对
/// 16+16 GB 的设备是假的 ⇒ swap 也是这台设备真实可用的内存。swap=0 的
/// 机型照旧被拒（MemTotal×0.6 那两条判据不变）。
const ANDROID_CPU_HEADROOM: f64 = 0.6;

/// **手机那一档的 CPU 总账** —— (实测内存 + 实测 swap) × [`ANDROID_CPU_HEADROOM`]。
///
/// **纯函数**（`android` 由调用方递：生产侧 `cfg!(target_os = "android")`，
/// 判据直接递 true/false 证两条规则；`swap_total` 探不到就递 0 ⇒ 等价于
/// 旧口径）⇒ 判据不用碰真机。桌面平台不吃 swap（全额记账，口径不变）。
fn usable_cpu_bytes_for(measured_total: u64, swap_total: u64, android: bool) -> u64 {
    if android {
        ((measured_total.saturating_add(swap_total) as f64) * ANDROID_CPU_HEADROOM) as u64
    } else {
        measured_total
    }
}

/// `/proc/meminfo` 的 `SwapTotal`（kB ⇒ 字节）。只在 Android 上读
/// （桌面全额记账、不吃 swap ⇒ 恒回 0）；读不到（没有这一行／文件不在）
/// 也回 0 ⇒ 等价于「这台机没有内存扩展」，账本按物理内存那一档收紧。
fn android_swap_total_bytes() -> u64 {
    if !cfg!(target_os = "android") {
        return 0;
    }
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("SwapTotal:") {
            let kb: u64 = rest
                .trim()
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            return kb * 1024;
        }
    }
    0
}

/// 账本上那两个总数是**从哪儿来**的。
///
/// 「设备环境」写死在代码里（CPU 16 GB／GPU 8 GB）不是一个小事：在
/// 「15.9 GB 内存 ＋ 24 GB 显存」的机器上，GPU 那一半被**少算了三倍**
/// ⇒ ⇒ 而账本还不说自己用的是兜底常量 ⇒ ⇒ 这一栏就是给这件事留的证词。
///
/// ⚠ 2026-11-25 起**分栏**（`cpu_source`／`gpu_source`）：以前只有一个
/// 总开关，内存测到了、显存没测到，也只说一句「Fallback」⇒ ⇒ 说不清是
/// **哪一半**在兜底 ⇒ ⇒ 而那一半正是会被算错的那一半。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TotalsSource {
    /// 探测到的（或调用方明确给的）真值。
    Measured,
    /// 探测不到 ⇒ 用了兜底常量。
    Fallback,
}

#[derive(Debug, Clone)]
pub struct ResourceTracker {
    total_cpu_bytes: u64,
    total_gpu_bytes: u64,
    used_cpu_bytes: u64,
    used_gpu_bytes: u64,
    /// `Auto` 解析成的具体设备（记账用）。
    ///
    /// 「Auto」不是一个设备，是一个**问句** ⇒ ⇒ 旧代码把它当成 CPU
    /// ⇒ ⇒ 一台「内存小、显存大」的机器上，Auto 连**显存里放得下**的模型
    /// 都准入不了（只查了 CPU 池）⇒ ⇒ 现在先问成答案再记账。
    resolved: DeviceSelection,
    /// 两个总数**整体**是测来的还是兜底的（两个都测到才算 `Measured`）。
    source: TotalsSource,
    /// **内存**那一半是测来的还是兜底的。
    cpu_source: TotalsSource,
    /// **显存**那一半是测来的还是兜底的。
    gpu_source: TotalsSource,
}

impl Default for ResourceTracker {
    fn default() -> Self {
        Self {
            total_cpu_bytes: FALLBACK_CPU_BYTES,
            total_gpu_bytes: FALLBACK_GPU_BYTES,
            used_cpu_bytes: 0,
            used_gpu_bytes: 0,
            resolved: DeviceSelection::Cpu,
            source: TotalsSource::Fallback,
            cpu_source: TotalsSource::Fallback,
            gpu_source: TotalsSource::Fallback,
        }
    }
}

impl ResourceTracker {
    pub fn new(total_cpu_bytes: u64, total_gpu_bytes: u64) -> Self {
        Self {
            total_cpu_bytes,
            total_gpu_bytes,
            used_cpu_bytes: 0,
            used_gpu_bytes: 0,
            resolved: DeviceSelection::Cpu,
            source: TotalsSource::Measured,
            cpu_source: TotalsSource::Measured,
            gpu_source: TotalsSource::Measured,
        }
    }

    /// 按**探测到的环境**建账本。
    ///
    /// 旧的两个常量（CPU 16 GB／GPU 8 GB）是把「设备环境」写死在代码里
    /// ⇒ ⇒ 现在它来自探测；**探测不到就标记成兜底**，不装作是测到的。
    ///
    /// ⚠ 探测**只做一次**（`detect_cached`）—— 探测会开 CUDA 上下文、
    /// 还会 spawn 一个 `nvidia-smi` ⇒ ⇒ 不便宜 ⇒ ⇒ 而注册面要对**每个**
    /// 模型目录问一次 ⇒ ⇒ 必须缓存。
    ///
    /// ⚠ 显存那一半现在**真的测得到**了（CUDA driver API／`nvidia-smi`）
    /// ⇒ ⇒ 那个 8 GB 的兜底常量在这台机器上**不再被使用** ⇒ ⇒ 上一刀量
    /// 出来的代价（真放得下的 3B 模型被账本拒掉）就此消失。
    pub fn detect() -> Self {
        let caps = crate::accel::HostCapabilities::detect_cached();
        // ⚠️ **手机那一档按「实测 × 余量」入账**（见 [`ANDROID_CPU_HEADROOM`]）
        // —— MemTotal 是全机内存，App 拿不到那么多 ⇒ 不留余量＝「过账的
        // 模型在加载时把进程压死」。swap（内存扩展）也是真可用内存 ⇒ 一起
        // 计入（探不到按 0 ⇒ 等价旧口径）。
        let cpu = usable_cpu_bytes_for(
            caps.ram_bytes.unwrap_or(FALLBACK_CPU_BYTES),
            android_swap_total_bytes(),
            cfg!(target_os = "android"),
        );
        let gpu = caps.vram_bytes.unwrap_or(FALLBACK_GPU_BYTES);
        let cpu_source = if caps.ram_bytes.is_some() {
            TotalsSource::Measured
        } else {
            TotalsSource::Fallback
        };
        let gpu_source = if caps.vram_bytes.is_some() {
            TotalsSource::Measured
        } else {
            TotalsSource::Fallback
        };
        let source = if cpu_source == TotalsSource::Measured && gpu_source == TotalsSource::Measured
        {
            TotalsSource::Measured
        } else {
            TotalsSource::Fallback
        };
        Self {
            total_cpu_bytes: cpu,
            total_gpu_bytes: gpu,
            used_cpu_bytes: 0,
            used_gpu_bytes: 0,
            resolved: caps.resolved_device(),
            source,
            cpu_source,
            gpu_source,
        }
    }

    /// `Auto` 在这本账上解析成的设备。
    pub fn resolved_device(&self) -> DeviceSelection {
        self.resolved
    }

    /// 两个总数**整体**是测来的还是兜底的。
    pub fn totals_source(&self) -> TotalsSource {
        self.source
    }

    /// **内存**那一半是测来的还是兜底的。
    pub fn cpu_source(&self) -> TotalsSource {
        self.cpu_source
    }

    /// **显存**那一半是测来的还是兜底的。
    ///
    /// ⚠ 以前这一栏**永远是** `Fallback`（显存测不到）⇒ ⇒ 而那个 8 GB 的
    /// 兜底在 24 GiB 的卡上拒了真放得下的模型 ⇒ ⇒ 现在它可以是 `Measured`
    /// —— 但**测不到时仍要老实说 Fallback**，不许假装。
    pub fn gpu_source(&self) -> TotalsSource {
        self.gpu_source
    }

    /// 账本上的**显存池**有多大（字节）。
    pub fn total_gpu_bytes(&self) -> u64 {
        self.total_gpu_bytes
    }

    /// 账本上的**内存池**有多大（字节）。
    pub fn total_cpu_bytes(&self) -> u64 {
        self.total_cpu_bytes
    }

    /// 记账用的设备：`Auto` 先问成答案。
    ///
    /// 问不出答案时保守按 CPU —— 宁可少准入，也别把显存那份白算。
    fn effective_device(&self, device: &DeviceSelection) -> DeviceSelection {
        match device {
            DeviceSelection::Auto => match self.resolved {
                DeviceSelection::Auto => DeviceSelection::Cpu,
                d => d,
            },
            d => *d,
        }
    }

    pub fn can_load(&self, required: u64, device: &DeviceSelection) -> bool {
        match self.effective_device(device) {
            DeviceSelection::Auto => false,
            DeviceSelection::Cpu => {
                self.total_cpu_bytes.saturating_sub(self.used_cpu_bytes) >= required
            }
            // ⚠ Every accelerator tier -- DirectML / OpenVINO / NPU / AMD /
            // ROCm / NNAPI / QNN included -- books against the **VRAM** pool:
            // that is where the weights land. Before 2026-12-13 only
            // nvidia/apple/vulkan were listed here.
            DeviceSelection::Nvidia
            | DeviceSelection::Apple
            | DeviceSelection::Vulkan
            | DeviceSelection::DirectMl
            | DeviceSelection::OpenVino
            | DeviceSelection::Npu
            | DeviceSelection::Amd
            | DeviceSelection::Rocm
            | DeviceSelection::Nnapi
            | DeviceSelection::Qnn => {
                self.total_gpu_bytes.saturating_sub(self.used_gpu_bytes) >= required
            }
        }
    }

    pub fn allocate(&mut self, required: u64, device: &DeviceSelection) -> Result<(), String> {
        if !self.can_load(required, device) {
            let (avail, total) = match self.effective_device(device) {
                DeviceSelection::Cpu => (
                    self.total_cpu_bytes - self.used_cpu_bytes,
                    self.total_cpu_bytes,
                ),
                _ => (
                    self.total_gpu_bytes - self.used_gpu_bytes,
                    self.total_gpu_bytes,
                ),
            };
            return Err(format!(
                "insufficient memory: required={required}, available={avail}, total={total}"
            ));
        }
        match self.effective_device(device) {
            DeviceSelection::Cpu => self.used_cpu_bytes += required,
            _ => self.used_gpu_bytes += required,
        }
        Ok(())
    }

    pub fn release(&mut self, required: u64, device: &DeviceSelection) {
        match self.effective_device(device) {
            DeviceSelection::Cpu => {
                self.used_cpu_bytes = self.used_cpu_bytes.saturating_sub(required);
            }
            _ => {
                self.used_gpu_bytes = self.used_gpu_bytes.saturating_sub(required);
            }
        }
    }

    pub fn available_cpu_bytes(&self) -> u64 {
        self.total_cpu_bytes.saturating_sub(self.used_cpu_bytes)
    }

    pub fn available_gpu_bytes(&self) -> u64 {
        self.total_gpu_bytes.saturating_sub(self.used_gpu_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    /// 判据（P2）：**每一档加速都走显存池** —— 不许落进 CPU 池。
    ///
    /// ⚠ 2026-12-13 之前只有 nvidia／apple／vulkan 被列进这一栏 ⇒ ⇒ 新增的
    ///   DirectML／OpenVINO／NPU／AMD／ROCm／NNAPI／QNN 会落到别的臂上
    ///   ⇒ ⇒ 「装不下」判错。
    #[test]
    fn test_resource_tracker_treats_every_accel_tier_as_the_gpu_pool() {
        let rt = ResourceTracker::new(8_000_000_000, 4_000_000_000);
        // CPU 档吃 CPU 池（8 GB）。
        assert!(rt.can_load(8_000_000_000, &DeviceSelection::Cpu));
        // 加速档吃显存池（4 GB）⇒ ⇒ 8 GB 放不下。
        for tier in [
            DeviceSelection::Nvidia,
            DeviceSelection::Apple,
            DeviceSelection::Vulkan,
            DeviceSelection::DirectMl,
            DeviceSelection::OpenVino,
            DeviceSelection::Npu,
            DeviceSelection::Amd,
            DeviceSelection::Rocm,
            DeviceSelection::Nnapi,
            DeviceSelection::Qnn,
        ] {
            assert!(
                !rt.can_load(8_000_000_000, &tier),
                "{} 档必须走显存池（4 GB 装不下 8 GB）",
                tier.name()
            );
        }
    }

    /// 判据（P2）：**档位词表** —— 稳定名与别名都必须对得上。
    ///
    /// ⚠ 词表是唯一真相源（shadow 侧的 device_class／accel_kind 复用它）
    ///   ⇒ ⇒ 名字不许漂。
    #[test]
    fn test_device_selection_names_and_aliases_are_stable() {
        assert_eq!(DeviceSelection::DirectMl.name(), "directml");
        assert_eq!(DeviceSelection::OpenVino.name(), "openvino");
        assert_eq!(DeviceSelection::Npu.name(), "npu");
        assert_eq!(DeviceSelection::Amd.name(), "amd");
        assert_eq!(DeviceSelection::Rocm.name(), "rocm");
        assert_eq!(DeviceSelection::Nnapi.name(), "nnapi");
        assert_eq!(DeviceSelection::Qnn.name(), "qnn");
        // 已知取值集合必须列全（错误提示靠它）。
        let known = DeviceSelection::known_names();
        for name in [
            "auto",
            "cpu",
            "nvidia",
            "apple",
            "vulkan",
            "directml",
            "openvino",
            "npu",
            "amd",
            "rocm",
            "nnapi",
            "qnn",
        ] {
            assert!(known.contains(&name), "known_names 缺 {name}");
        }
        // ⚠ 加速档与非加速档必须分得开。
        assert!(!DeviceSelection::Cpu.is_accelerator());
        assert!(!DeviceSelection::Auto.is_accelerator());
        assert!(DeviceSelection::DirectMl.is_accelerator());
        assert!(DeviceSelection::OpenVino.is_accelerator());
        assert!(DeviceSelection::Npu.is_accelerator());
        assert!(DeviceSelection::Amd.is_accelerator());
    }
    /// **手机账本留余量**（2026-12-05）：8 GB 机型 × 0.6 ≈ 4.8 GB ——
    /// voxcpm-0.5b（预算 2 GB）**进得去**；voxcpm2（10 GB）被**如实拒**
    /// （过账 ⇒ 加载时 LMK 杀进程 ⇒「程序崩溃了」比报错更糟）。
    #[test]
    fn test_android_cpu_ledger_keeps_headroom_and_refuses_the_big_tts_budgets() {
        let usable = usable_cpu_bytes_for(8_000_000_000, 0, true);
        assert_eq!(usable, 4_800_000_000);

        let mut ledger = ResourceTracker::new(usable, 0);
        // voxcpm-0.5b 的 boot 预算。
        assert!(
            ledger.can_load(2_000_000_000, &DeviceSelection::Cpu),
            "2 GB 预算必须进得去 8 GB 机型"
        );
        // voxcpm2 的 boot 预算 —— 账本先说真话。
        assert!(
            !ledger.can_load(10_000_000_000, &DeviceSelection::Cpu),
            "10 GB 预算必须被 8 GB 机型如实拒"
        );
    }

    /// 12 GB 档真机形状（MemTotal ≈ 11 GB，小于标称）：voxcpm2（10 GB）
    /// **同样被拒** —— 这正是「不闪退、给真话」那一格。
    #[test]
    fn test_android_cpu_ledger_refuses_voxcpm2_on_a_12gb_class_device() {
        let usable = usable_cpu_bytes_for(11_000_000_000, 0, true);
        assert_eq!(usable, 6_600_000_000);
        let ledger = ResourceTracker::new(usable, 0);
        assert!(
            !ledger.can_load(10_000_000_000, &DeviceSelection::Cpu),
            "voxcpm2 的 10 GB 预算在 12 GB 档真机上必须被拒"
        );
    }

    /// **swap 也是真可用内存**（2026-12-06 用户实证裁定）：16 GB 折叠机开
    /// 「内存扩展」（SwapTotal ≈ 15 GB）⇒ 账本 ≈ 18.4 GB ⇒ voxcpm2 的
    /// 10 GB **进得去**——那台机上 9.2 GB 物化真跑完过（没有 LMK）。换页
    /// 慢是延迟问题，不是「装不下」问题；LMK 风险仍由 0.6 系数顶着。
    #[test]
    fn test_android_cpu_ledger_counts_swap_so_the_16plus16_fold_passes() {
        let usable = usable_cpu_bytes_for(15_730_000_000, 15_000_000_000, true);
        assert_eq!(usable, 18_438_000_000);
        let ledger = ResourceTracker::new(usable, 0);
        assert!(
            ledger.can_load(10_000_000_000, &DeviceSelection::Cpu),
            "16+16 GB 设备必须放行 voxcpm2 的 10 GB 预算"
        );
        // 负控：同一台机 swap 探不到（=0）⇒ 9.4 GB ⇒ 照旧拒。
        let no_swap = usable_cpu_bytes_for(15_730_000_000, 0, true);
        assert_eq!(no_swap, 9_438_000_000);
        let ledger = ResourceTracker::new(no_swap, 0);
        assert!(
            !ledger.can_load(10_000_000_000, &DeviceSelection::Cpu),
            "swap=0 时 voxcpm2 照旧如实拒"
        );
    }

    /// 桌面平台**全额记账、不吃 swap** —— 余量与 swap 纪律都只属于手机。
    #[test]
    fn test_non_android_cpu_ledger_accounts_at_full_value_ignoring_swap() {
        assert_eq!(
            usable_cpu_bytes_for(8_000_000_000, 16_000_000_000, false),
            8_000_000_000,
            "桌面不吃 swap——递了也不加"
        );
        let ledger = ResourceTracker::new(8_000_000_000, 0);
        assert!(
            ledger.can_load(7_000_000_000, &DeviceSelection::Cpu),
            "桌面 8 GB 账本要能放下 7 GB 预算（ming3 在桌面是合法档）"
        );
    }

    #[test]
    fn test_neuron_config_default_port_8083() {
        let config = NeuronConfig::default();
        assert_eq!(config.port, 8083);
    }

    #[test]
    fn test_neuron_config_default_host_0_0_0_0() {
        let config = NeuronConfig::default();
        assert_eq!(config.host, "0.0.0.0");
    }

    #[test]
    fn test_neuron_config_default_device_auto() {
        let config = NeuronConfig::default();
        assert_eq!(config.device, DeviceSelection::Auto);
    }

    #[test]
    fn test_device_selection_accepts_nvidia_and_cuda_alias() {
        for value in ["nvidia", "cuda"] {
            let parsed: DeviceSelection =
                serde_json::from_str(&format!("\"{value}\"")).expect("parse device");
            assert_eq!(parsed, DeviceSelection::Nvidia, "value: {value}");
        }
        for value in ["auto", "cpu", "apple", "vulkan"] {
            let parsed: DeviceSelection =
                serde_json::from_str(&format!("\"{value}\"")).expect("parse device");
            assert_eq!(
                parsed,
                match value {
                    "auto" => DeviceSelection::Auto,
                    "cpu" => DeviceSelection::Cpu,
                    "apple" => DeviceSelection::Apple,
                    _ => DeviceSelection::Vulkan,
                },
                "value: {value}"
            );
        }
    }

    #[test]
    fn test_neuron_config_serialize_roundtrip() {
        let config = NeuronConfig {
            port: 9000,
            host: "127.0.0.1".to_string(),
            llm_model_path: Some("/models/llm".to_string()),
            tts_model_path: None,
            asr_model_path: None,
            rerank_model_path: Some("/models/rerank".to_string()),
            device: DeviceSelection::Nvidia,
            default_llm_model: Some("qwen3".to_string()),
            default_tts_model: None,
            default_asr_model: None,
            default_rerank_model: Some("bge-reranker-base".to_string()),
            model_dirs: vec![PathBuf::from("/m1"), PathBuf::from("/m2")],
            default_source_id: "modelscope".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
            source_endpoints: HashMap::new(),
            registrations: Vec::new(),
            scheduler: crate::scheduler::SchedulerConfig::default(),
        };

        let json = serde_json::to_string(&config).unwrap();
        let parsed: NeuronConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.port, 9000);
        assert_eq!(parsed.host, "127.0.0.1");
        assert_eq!(parsed.device, DeviceSelection::Nvidia);
        assert_eq!(parsed.rerank_model_path.as_deref(), Some("/models/rerank"));
        assert_eq!(
            parsed.default_rerank_model.as_deref(),
            Some("bge-reranker-base")
        );
        assert_eq!(parsed.model_dirs.len(), 2);
        assert!(parsed.scheduler.enabled);
    }

    #[test]
    fn test_neuron_config_scheduler_defaults_roundtrip_without_field() {
        // Pre-scheduler serialized configs (no `scheduler` key) must
        // still load.
        let legacy = r#"{"port":8083,"host":"0.0.0.0","llm_model_path":null,"tts_model_path":null,"asr_model_path":null,"rerank_model_path":null,"device":"auto","default_llm_model":null,"default_tts_model":null,"default_asr_model":null,"default_rerank_model":null,"model_dirs":[],"default_source_id":"modelscope","per_engine_source":{},"per_model_source":{},"source_endpoints":{},"registrations":[]}"#;
        let parsed: NeuronConfig = serde_json::from_str(legacy).unwrap();
        assert!(parsed.scheduler.enabled);
        assert_eq!(parsed.scheduler.budget_bytes, 0);
    }

    #[test]
    fn test_from_env_parses_scheduler_knobs() {
        let mut env = HashMap::new();
        env.insert("NEURON_SCHEDULER_ENABLED".to_string(), "false".to_string());
        env.insert("NEURON_SCHEDULER_BUDGET_MB".to_string(), "4096".to_string());
        env.insert("NEURON_SCHEDULER_IDLE_SECS".to_string(), "30".to_string());
        env.insert(
            "NEURON_SCHEDULER_MAX_CONCURRENCY".to_string(),
            "8".to_string(),
        );
        env.insert(
            "NEURON_SCHEDULER_MAX_QUEUE_WAIT_SECS".to_string(),
            "60".to_string(),
        );
        env.insert("NEURON_SCHEDULER_PLATFORM".to_string(), "CUDA".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert!(!c.scheduler.enabled);
        assert_eq!(c.scheduler.budget_bytes, 4 * 1024 * 1024 * 1024);
        assert_eq!(c.scheduler.idle_evict_secs, 30);
        assert_eq!(c.scheduler.max_concurrent_per_model, 8);
        assert_eq!(c.scheduler.max_queue_wait_secs, 60);
        assert_eq!(c.scheduler.effective_platform(), "cuda");
        assert!(!c.scheduler.observes_rss());
    }

    #[test]
    fn test_neuron_config_builder_pattern() {
        let config = NeuronConfig::new()
            .with_port(9090)
            .with_device(DeviceSelection::Apple)
            .with_llm_model("qwen3-0.6b");

        assert_eq!(config.port, 9090);
        assert_eq!(config.device, DeviceSelection::Apple);
        assert_eq!(config.default_llm_model.as_deref(), Some("qwen3-0.6b"));
    }

    #[test]
    fn test_neuron_config_with_tts_asr_rerank_model_builders() {
        let config = NeuronConfig::new()
            .with_tts_model("voxcpm-0.5b")
            .with_asr_model("whisper-base")
            .with_rerank_model("bge-reranker-base");

        assert_eq!(config.default_tts_model.as_deref(), Some("voxcpm-0.5b"));
        assert_eq!(config.default_asr_model.as_deref(), Some("whisper-base"));
        assert_eq!(
            config.default_rerank_model.as_deref(),
            Some("bge-reranker-base")
        );
        assert_eq!(config.default_llm_model, None);
    }

    #[test]
    fn test_neuron_config_default_validate_returns_ok() {
        let c = NeuronConfig::new();
        assert!(c.validate().is_ok());
    }

    #[test]
    fn test_neuron_config_validate_after_from_env_map_returns_ok() {
        let mut env = HashMap::new();
        env.insert("NEURON_PORT".to_string(), "9999".to_string());
        env.insert("NEURON_HOST".to_string(), "127.0.0.1".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert!(c.validate().is_ok());
    }

    #[test]
    fn test_neuron_config_with_model_builders_accept_string_and_str() {
        let owned = String::from("qwen3-0.6b");
        let config = NeuronConfig::new()
            .with_llm_model("qwen3-0.6b")
            .with_tts_model(String::from("voxcpm-0.5b"))
            .with_asr_model(owned.as_str())
            .with_rerank_model("bge-reranker-base".to_string());
        assert_eq!(config.default_llm_model.as_deref(), Some("qwen3-0.6b"));
        assert_eq!(config.default_tts_model.as_deref(), Some("voxcpm-0.5b"));
        assert_eq!(config.default_asr_model.as_deref(), Some("qwen3-0.6b"));
        assert_eq!(
            config.default_rerank_model.as_deref(),
            Some("bge-reranker-base")
        );
    }

    // -- new: multi-dir + source override --

    #[test]
    fn test_with_model_dir_appends_to_vec() {
        let c = NeuronConfig::new()
            .with_model_dir("/opt/models")
            .with_model_dir("/home/user/models");
        assert_eq!(c.model_dirs.len(), 3); // 1 default + 2 added
        assert_eq!(c.model_dirs[1].to_str().unwrap(), "/opt/models");
        assert_eq!(c.model_dirs[2].to_str().unwrap(), "/home/user/models");
    }

    #[test]
    fn test_with_default_source_overrides() {
        let c = NeuronConfig::new().with_default_source("modelscope");
        assert_eq!(c.default_source_id, "modelscope");
    }

    #[test]
    fn test_with_engine_source_adds_to_map() {
        let c = NeuronConfig::new()
            .with_engine_source(EngineType::Llm, "modelscope")
            .with_engine_source(EngineType::Tts, "huggingface");
        assert_eq!(
            c.per_engine_source.get(&EngineType::Llm).unwrap(),
            "modelscope"
        );
        assert_eq!(
            c.per_engine_source.get(&EngineType::Tts).unwrap(),
            "huggingface"
        );
        assert!(c.per_engine_source.get(&EngineType::Asr).is_none());
    }

    #[test]
    fn test_with_model_source_uses_engine_id_key() {
        let c =
            NeuronConfig::new().with_model_source(EngineType::Llm, "qwen2.5-0.5b", "private-hub");
        assert_eq!(
            c.per_model_source.get("llm/qwen2.5-0.5b").unwrap(),
            "private-hub"
        );
    }

    #[test]
    fn test_with_source_endpoint_stores_in_map() {
        let c = NeuronConfig::new().with_source_endpoint("huggingface", "https://hf-mirror.com");
        assert_eq!(
            c.source_endpoints.get("huggingface").unwrap(),
            "https://hf-mirror.com"
        );
    }

    #[test]
    fn test_from_env_parses_neuron_model_dirs_multi_value() {
        let mut env = HashMap::new();
        env.insert("NEURON_MODEL_DIRS".to_string(), "/a:/b:/c".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(c.model_dirs.len(), 3);
        assert_eq!(c.model_dirs[0].to_str().unwrap(), "/a");
        assert_eq!(c.model_dirs[2].to_str().unwrap(), "/c");
    }

    #[test]
    fn test_from_env_parses_neuron_model_dir_legacy_single() {
        let mut env = HashMap::new();
        env.insert("NEURON_MODEL_DIR".to_string(), "/single".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(c.model_dirs.len(), 1);
        assert_eq!(c.model_dirs[0].to_str().unwrap(), "/single");
    }

    #[test]
    fn test_from_env_model_dirs_takes_priority_over_legacy_model_dir() {
        let mut env = HashMap::new();
        env.insert("NEURON_MODEL_DIRS".to_string(), "/multi".to_string());
        env.insert("NEURON_MODEL_DIR".to_string(), "/single".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(c.model_dirs.len(), 1);
        assert_eq!(c.model_dirs[0].to_str().unwrap(), "/multi");
    }

    #[test]
    fn test_from_env_parses_per_engine_sources() {
        let mut env = HashMap::new();
        env.insert("NEURON_LLM_SOURCE".to_string(), "modelscope".to_string());
        env.insert("NEURON_TTS_SOURCE".to_string(), "private-tts".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(
            c.per_engine_source.get(&EngineType::Llm).unwrap(),
            "modelscope"
        );
        assert_eq!(
            c.per_engine_source.get(&EngineType::Tts).unwrap(),
            "private-tts"
        );
        assert!(c.per_engine_source.get(&EngineType::Asr).is_none());
    }

    #[test]
    fn test_from_env_parses_source_endpoint() {
        let mut env = HashMap::new();
        env.insert(
            "NEURON_SOURCE_HUGGINGFACE_ENDPOINT".to_string(),
            "https://hf-mirror.com".to_string(),
        );
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(
            c.source_endpoints.get("huggingface").unwrap(),
            "https://hf-mirror.com"
        );
    }

    #[test]
    fn test_from_env_parses_neuron_port() {
        let mut env = HashMap::new();
        env.insert("NEURON_PORT".to_string(), "9999".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(c.port, 9999);
    }

    #[test]
    fn test_from_env_parses_neuron_port_invalid_value_keeps_default() {
        let mut env = HashMap::new();
        env.insert("NEURON_PORT".to_string(), "not-a-number".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(c.port, NeuronConfig::default_port());
    }

    #[test]
    fn test_from_env_parses_neuron_host() {
        let mut env = HashMap::new();
        env.insert("NEURON_HOST".to_string(), "127.0.0.1".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(c.host, "127.0.0.1");
    }

    #[test]
    fn test_from_env_parses_neuron_host_empty_string_keeps_default() {
        let mut env = HashMap::new();
        env.insert("NEURON_HOST".to_string(), "".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(c.host, NeuronConfig::default_host());
    }

    #[test]
    fn test_default_model_dir_ends_with_neuron_models() {
        // Asserts the pure path helper; `NeuronConfig::new` layers the
        // legacy fallback on top and is covered separately.
        assert!(NeuronConfig::default_model_dir().ends_with(".neuron/models"));
    }

    #[test]
    fn test_env_map_get_prefers_current_name_over_legacy() {
        let mut env = HashMap::new();
        env.insert("NEURON_PORT".to_string(), "1111".to_string());
        env.insert("NEURE_PORT".to_string(), "2222".to_string());
        assert_eq!(env_map_get(&env, "PORT").unwrap(), "1111");
    }

    #[test]
    fn test_env_map_get_falls_back_to_legacy_name() {
        let mut env = HashMap::new();
        env.insert("NEURE_PORT".to_string(), "2222".to_string());
        assert_eq!(env_map_get(&env, "PORT").unwrap(), "2222");
    }

    #[test]
    fn test_env_map_get_returns_none_when_neither_name_is_set() {
        assert!(env_map_get(&HashMap::new(), "PORT").is_none());
    }

    #[test]
    fn test_from_env_map_accepts_legacy_port() {
        let mut env = HashMap::new();
        env.insert("NEURE_PORT".to_string(), "9999".to_string());
        assert_eq!(NeuronConfig::from_env_map(&env).port, 9999);
    }

    #[test]
    fn test_from_env_map_accepts_legacy_model_dirs() {
        let mut env = HashMap::new();
        env.insert("NEURE_MODEL_DIRS".to_string(), "/a:/b".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(c.model_dirs.len(), 2);
        assert_eq!(c.model_dirs[0].to_str().unwrap(), "/a");
    }

    #[test]
    fn test_from_env_map_accepts_legacy_per_engine_source() {
        let mut env = HashMap::new();
        env.insert("NEURE_LLM_SOURCE".to_string(), "hf-mirror".to_string());
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(
            c.per_engine_source.get(&EngineType::Llm).unwrap(),
            "hf-mirror"
        );
    }

    #[test]
    fn test_from_env_map_accepts_legacy_source_endpoint() {
        let mut env = HashMap::new();
        env.insert(
            "NEURE_SOURCE_HUGGINGFACE_ENDPOINT".to_string(),
            "https://hf-mirror.com".to_string(),
        );
        let c = NeuronConfig::from_env_map(&env);
        assert_eq!(
            c.source_endpoints.get("huggingface").unwrap(),
            "https://hf-mirror.com"
        );
    }

    #[test]
    fn test_ensure_dir_nonexistent_path_returns_does_not_exist_error() {
        let dir = std::env::temp_dir().join("neuron-test-does-not-exist-12345");
        let result = ensure_dir(&dir, "NEURON_TEST_RESOLVE_VAR");
        let err = result.err().unwrap();
        assert!(err.contains("does not exist"));
        assert!(err.contains("NEURON_TEST_RESOLVE_VAR"));
    }

    #[test]
    fn test_ensure_dir_file_not_directory_returns_not_a_directory_error() {
        let path = std::env::temp_dir().join("neuron-test-not-a-dir.txt");
        std::fs::write(&path, b"not a dir").unwrap();
        let result = ensure_dir(&path, "NEURON_TEST_RESOLVE_VAR");
        std::fs::remove_file(&path).ok();
        let err = result.err().unwrap();
        assert!(err.contains("is not a directory"));
    }

    #[test]
    fn test_ensure_dir_existing_dir_returns_ok() {
        let dir = std::env::temp_dir();
        let result = ensure_dir(&dir, "NEURON_TEST_RESOLVE_VAR");
        assert!(result.is_ok());
    }

    #[test]
    fn test_resource_tracker_defaults() {
        let rt = ResourceTracker::default();
        assert_eq!(rt.available_cpu_bytes(), 16_000_000_000);
        assert_eq!(rt.available_gpu_bytes(), 8_000_000_000);
    }

    #[test]
    fn test_resource_tracker_can_load_returns_true_when_enough_memory() {
        let rt = ResourceTracker::default();
        assert!(rt.can_load(1_000_000_000, &DeviceSelection::Cpu));
    }

    #[test]
    fn test_resource_tracker_can_load_returns_false_when_over_capacity() {
        let rt = ResourceTracker::new(100, 100);
        assert!(!rt.can_load(200, &DeviceSelection::Cpu));
    }

    #[test]
    fn test_resource_tracker_allocate_deducts_used_memory() {
        let mut rt = ResourceTracker::new(1000, 1000);
        rt.allocate(500, &DeviceSelection::Cpu).unwrap();
        assert_eq!(rt.available_cpu_bytes(), 500);
    }

    #[test]
    fn test_resource_tracker_allocate_fails_when_over_capacity() {
        let mut rt = ResourceTracker::new(100, 100);
        assert!(rt.allocate(200, &DeviceSelection::Cpu).is_err());
    }

    #[test]
    fn test_resource_tracker_release_returns_memory() {
        let mut rt = ResourceTracker::new(1000, 1000);
        rt.allocate(500, &DeviceSelection::Cpu).unwrap();
        rt.release(300, &DeviceSelection::Cpu);
        assert_eq!(rt.available_cpu_bytes(), 800);
    }

    // ------------------------------------------------------------------
    // 刀 16 续（2026-11-26）：**模型库根**的单一真相源。
    // ------------------------------------------------------------------

    /// **嵌脑那一格**：`NEURON_MODELS_DIR` 是模型库根 ⇒ ⇒ 端脑启动时
    /// 把宿主给的 `<data_dir>/models` 指到那儿 ⇒ ⇒ 加载面就找得到。
    ///
    /// ⚠️ **不碰进程环境**（注入取值函数）⇒ ⇒ 不与别的判据抢环境变量。
    #[test]
    fn test_model_roots_include_the_embedded_slot() {
        let root =
            std::env::temp_dir().join(format!("neuron-roots-embedded-{}", std::process::id()));
        let default_root = std::env::temp_dir().join("neuron-roots-default");
        let roots = NeuronConfig::model_roots_from(
            |var| {
                if var == "NEURON_MODELS_DIR" {
                    Some(root.display().to_string())
                } else {
                    None
                }
            },
            default_root.clone(),
        );
        assert!(
            roots.iter().any(|r| r == &root),
            "NEURON_MODELS_DIR must be one of the model roots; got {roots:?}"
        );
        assert_eq!(
            roots.last().cloned(),
            Some(default_root),
            "the default root must stay last; got {roots:?}"
        );
    }

    /// **默认那一档永远在最后** ⇒ ⇒ 桌面端指了 env 也不会丢掉
    /// `~/.neuron/models` 里已下载的模型。
    ///
    /// ⚠️ **不碰进程环境**（注入取值函数）⇒ ⇒ 不与别的判据抢环境变量。
    #[test]
    fn test_model_roots_keep_the_default_last() {
        let root =
            std::env::temp_dir().join(format!("neuron-roots-default-{}", std::process::id()));
        let default_root = std::env::temp_dir().join("neuron-roots-default-last");
        let roots = NeuronConfig::model_roots_from(
            |var| {
                if var == "NEURON_MODELS_DIR" {
                    Some(root.display().to_string())
                } else {
                    None
                }
            },
            default_root.clone(),
        );
        assert_eq!(
            roots.last().cloned(),
            Some(default_root),
            "the default root must stay last; got {roots:?}"
        );
    }

    /// **多根按平台分隔符拆** ⇒ ⇒ Windows 的盘符 `C:` **不被**当分隔符
    /// （`split(':')` 会）⇒ ⇒ 用 `std::env::join_paths` 造夹具。
    #[test]
    fn test_model_roots_split_multi_root_on_the_platform_separator() {
        let base = std::env::temp_dir().join(format!("neuron-roots-multi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let a = base.join("a");
        let b = base.join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let joined = std::env::join_paths([&a, &b]).unwrap();
        let default_root = std::env::temp_dir().join("neuron-roots-multi-default");
        let roots = NeuronConfig::model_roots_from(
            |var| {
                if var == "NEURON_MODEL_DIRS" {
                    Some(joined.to_string_lossy().to_string())
                } else {
                    None
                }
            },
            default_root,
        );
        assert!(
            roots.iter().any(|r| r == &a) && roots.iter().any(|r| r == &b),
            "both roots must be found; got {roots:?}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
