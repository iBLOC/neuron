//! Server runtime state — wiring model registries.
//!
//! [`ServerState`] holds six runtime registries (LLM / TTS / ASR /
//! Rerank / Embedding / Vision), shortcut fields pointing at the first
//! registered model for each capability, the model registry, and the
//! download puller. The constructor reads environment variables to
//! decide which engines to register.

use std::sync::Arc;

use tokio::sync::Mutex;

use crate::config::{DeviceSelection, NeuronConfig};
use crate::llm::{LlmImpl, LlmRuntime, LlmRuntimeRegistry, ModelInfo};
use crate::models::EngineType;

/// **一条模型的内存账本判读**（目录面 `/v1/models` 出仓，客户端据此置灰）。
///
/// ⚠️ **「fits=false 的那格数就是运行时会拒的那格数」**——required 是
/// 调度器/注册表真用的估算，budget 是账本真用的余量；两数出自与运行时
/// **同一把尺**（见 [`ServerState::memory_fit_for`]）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MemoryFit {
    pub required_bytes: u64,
    pub budget_bytes: u64,
    pub fits: bool,
}

/// Shared application state injected into every axum handler.
#[derive(Clone)]
pub struct ServerState {
    // -- Registries (primary lookup for model-aware routing) --
    pub llm_registry: Arc<LlmRuntimeRegistry>,
    pub tts_registry: Arc<crate::tts::TtsRuntimeRegistry>,
    pub asr_registry: Arc<crate::asr::AsrRuntimeRegistry>,
    pub rerank_registry: Arc<crate::rerank::RerankRuntimeRegistry>,
    pub embedding_registry: Arc<crate::embedding::EmbeddingRuntimeRegistry>,
    pub vision_registry: Arc<crate::vision::VisionRuntimeRegistry>,
    pub ocr_registry: Arc<crate::ocr::OcrRuntimeRegistry>,
    pub chronos2_registry: Arc<crate::chronos2::Chronos2Registry>,
    pub decision_registry: Arc<crate::decision::DecisionRuntimeRegistry>,
    pub imagegen_registry: Arc<crate::imagegen::ImageGenRuntimeRegistry>,
    // ⚠️ 音乐这一档的注册表：**唯一真源**（default_id）住在它里面。
    pub music_registry: Arc<crate::music::MusicRuntimeRegistry>,
    // ⚠️ **VAD 是独立一档**（2026-12-07）—— 大脑的能力词表里**已经有**
    // `vad` 这一档（路由 `/v1/audio/vad`）⇒ ⇒ 它是**补齐**不是新造。
    pub vad_registry: Arc<crate::vad::VadRuntimeRegistry>,
    // ⚠️ **KWS 是独立一档**（2026-12-23）—— 关键词唤醒有自己的注册表
    // （`crate::kws::KwsRuntimeRegistry`）与专用端点（`/v1/audio/kws`）
    // ⇒ ⇒ 与 VAD 同形，不是「登记一个名字」。
    pub kws_registry: Arc<crate::kws::KwsRuntimeRegistry>,

    // -- Runtime registration locks (for dynamic model loading) --
    // These wrap the registries above to allow &mut self registration at runtime.
    // The 大脑 uses these via register_model() to dynamically load models.
    pub(crate) llm_registry_lock: Arc<Mutex<LlmRuntimeRegistry>>,
    pub(crate) tts_registry_lock: Arc<Mutex<crate::tts::TtsRuntimeRegistry>>,
    pub(crate) asr_registry_lock: Arc<Mutex<crate::asr::AsrRuntimeRegistry>>,
    pub(crate) rerank_registry_lock: Arc<Mutex<crate::rerank::RerankRuntimeRegistry>>,
    pub(crate) embedding_registry_lock: Arc<Mutex<crate::embedding::EmbeddingRuntimeRegistry>>,
    pub(crate) vision_registry_lock: Arc<Mutex<crate::vision::VisionRuntimeRegistry>>,
    pub(crate) ocr_registry_lock: Arc<Mutex<crate::ocr::OcrRuntimeRegistry>>,
    pub(crate) chronos2_registry_lock: Arc<Mutex<crate::chronos2::Chronos2Registry>>,
    pub(crate) decision_registry_lock: Arc<Mutex<crate::decision::DecisionRuntimeRegistry>>,
    pub(crate) imagegen_registry_lock: Arc<Mutex<crate::imagegen::ImageGenRuntimeRegistry>>,
    pub(crate) music_registry_lock: Arc<Mutex<crate::music::MusicRuntimeRegistry>>,
    pub(crate) vad_registry_lock: Arc<Mutex<crate::vad::VadRuntimeRegistry>>,
    pub(crate) kws_registry_lock: Arc<Mutex<crate::kws::KwsRuntimeRegistry>>,

    // -- LoRA adapter registry (dynamic detection class extension) --
    pub vision_lora_registry: Arc<crate::vision::LoraRegistry>,

    // -- Shortcut fields (backward compat — first registered model) --
    pub llm: Arc<dyn LlmRuntime>,
    pub tts: Arc<dyn crate::tts::TtsRuntime>,
    pub asr: Arc<dyn crate::asr::AsrRuntime>,
    pub rerank: Arc<dyn crate::rerank::RerankRuntime>,
    pub embedding: Arc<dyn crate::embedding::EmbeddingRuntime>,
    pub vision: Arc<dyn crate::vision::VisionRuntime>,
    pub ocr: Arc<dyn crate::ocr::OcrRuntime>,
    /// **声纹运行时**（CAM++，内置权重）—— 懒加载：第一次调用才开 ONNX 会话。
    pub spkemb: Arc<dyn crate::spk::SpeakerEmbeddingRuntime>,
    /// **人脸运行时**（YuNet 检脸 ＋ MobileFaceNet 嵌入，内置权重）—— 懒加载：
    /// 第一次调用才开 ONNX 会话。
    pub face: Arc<dyn crate::face::FaceEmbeddingRuntime>,
    pub decision: Arc<dyn crate::decision::DecisionRuntime>,
    pub imagegen: Arc<dyn crate::imagegen::ImageGenRuntime>,

    // -- Engine registries (Phase 1, lazy-populated) --
    pub engines: Arc<crate::engine::registry::CapabilityRegistries>,

    // -- Adapter registry (Phase 2) --
    pub adapters: Arc<crate::adapter::registry::AdapterRegistry>,

    // -- Model scheduler (LLM capability, v1) --
    // Gates /v1/chat/completions + /v1/messages through a request
    // queue with a memory budget, drain-then-swap model switching and
    // idle recycling. Disabled via NEURON_SCHEDULER_ENABLED=false.
    pub llm_scheduler: Arc<crate::scheduler::ModelScheduler>,

    // -- Shared infrastructure --
    pub config: NeuronConfig,
    pub puller: Arc<crate::models::Puller>,
    pub catalog: Arc<crate::models::Catalog>,

    // -- Runtime contract (three contracts, 2026-12-13) --
    /// **驻留账本**（第一件：显存主动释放与常驻复用）。
    pub residency: Arc<crate::runtime_contract::ResidencyLedger>,
    /// **作业表**（第三件：异步作业契约）。
    pub jobs: Arc<crate::runtime_contract::JobStore>,
    /// **作业执行器**（第三件：后台任务 ＋ 打断句柄）。
    pub job_runner: Arc<crate::server::contract_handlers::JobRunner>,
    /// **服务启动时刻**（毫秒）—— 就绪探针 L0 的「进程活了多久」。
    pub started_at_ms: u64,

    // -- Mage-VL StreamMind gate (lazy-loaded single instance) --
    #[cfg(feature = "candle")]
    pub mage_vl_gate: Arc<crate::mage_vl::http::GateRuntime>,
}

impl ServerState {
    /// Build a new server state by probing environment variables.
    pub fn new(config: NeuronConfig) -> Self {
        let config_arc = Arc::new(config.clone());
        let device = config.device;

        // ---- LLM registry -------------------------------------------------
        let llm_registry = LlmRuntimeRegistry::new(config_arc.clone());

        // New-dispatch engines (state.engines.llm). Built as a
        // mutable local first so the env match below can register
        // mage-vl into it before we wrap it in an Arc for
        // self.engines.
        let engines = crate::engine::registry::CapabilityRegistries::new();

        // ⚠️ **测试 pin 优先**（`NEURON_TEST_BACKEND=llm=candle`）⇒ ⇒ benchmark
        // 能把「某模型 × 某后端」那一格钉死跑出来 ⇒ ⇒ 生产路径没设这个变量时
        // 行为完全不变（自动调度照旧）。
        let llm_test_pin = crate::config::test_backend_pin("llm");
        if let Some(pin) = llm_test_pin.as_deref() {
            eprintln!(
                "[neuron] TEST PIN active: NEURON_TEST_BACKEND pins the llm slot => {pin}"
            );
        }
        // ⚠️ **pin 优先于生产开关**（`NEURON_LLM_RUNTIME`）：benchmark 要的是
        // 「这一格跑在后端 X 上」，若生产开关反过来压住 pin ⇒ ⇒ 钉不住 ⇒ ⇒ 跑出来的
        // 读数不是那一格的后端读数。
        let llm_runtime_env = llm_test_pin.or_else(|| crate::config::env_var("LLM_RUNTIME"));

        match llm_runtime_env.as_deref() {
            Some("candle") => {
                #[cfg(feature = "candle")]
                {
                    let model_id = crate::config::env_var_result("LLM_DEFAULT_MODEL")
                        .unwrap_or_else(|_| "qwen3-0.6b".to_string());
                    if let Err(e) = llm_registry.register(
                        model_id.clone(),
                        LlmImpl::Candle,
                        device,
                        crate::accel::requested_dtype().unwrap_or(crate::accel::DTypeChoice::F32),
                        8_000_000_000,
                    ) {
                        eprintln!(
                            "[neuron] Candle LLM register failed for model={model_id:?} device={device:?}: {e}"
                        );
                    } else {
                        eprintln!(
                            "[neuron] Candle LLM registered model={model_id:?} device={device:?}"
                        );
                    }
                }
                #[cfg(not(feature = "candle"))]
                {
                    eprintln!("[neuron] NEURON_LLM_RUNTIME=candle but candle feature not enabled");
                }
            }
            Some("litert") => {
                #[cfg(feature = "litert")]
                {
                    if let Err(e) = llm_registry.register(
                        "litert-model".into(),
                        LlmImpl::Litert,
                        device,
                        crate::accel::requested_dtype().unwrap_or(crate::accel::DTypeChoice::F32),
                        1_000_000_000,
                    ) {
                        eprintln!("[neuron] Litert LLM register failed: {e}");
                    }
                }
                #[cfg(not(feature = "litert"))]
                {
                    eprintln!("[neuron] NEURON_LLM_RUNTIME=litert but litert feature not enabled");
                }
            }
            Some("mistralrs") => {
                #[cfg(feature = "mistralrs")]
                {
                    let model_id = crate::config::env_var_result("LLM_DEFAULT_MODEL")
                        .unwrap_or_else(|_| "Qwen/Qwen3-0.6B".to_string());
                    if let Err(e) = llm_registry.register(
                        model_id.clone(),
                        LlmImpl::MistralRs,
                        device,
                        crate::accel::requested_dtype().unwrap_or(crate::accel::DTypeChoice::F32),
                        8_000_000_000,
                    ) {
                        eprintln!("[neuron] MistralRs LLM register failed: {e}");
                    }
                }
                #[cfg(not(feature = "mistralrs"))]
                {
                    eprintln!(
                        "[neuron] NEURON_LLM_RUNTIME=mistralrs but mistralrs feature not enabled"
                    );
                }
            }
            Some("llamacpp") => {
                #[cfg(feature = "llamacpp")]
                {
                    // The model_id is the path to a local GGUF file
                    // (or a bare id resolved under
                    // $NEURON_MODEL_DIRS/{llamacpp,candle}/<id>/model.gguf
                    // by LlamaCppLlmRuntime::load). NEURON_LLM_DEFAULT_MODEL
                    // is the documented knob; falls back to a generic
                    // "gguf" placeholder so registration still succeeds
                    // even when the file isn't there yet — the load
                    // itself emits a clear path-not-found error.
                    let model_id = crate::config::env_var_result("LLM_DEFAULT_MODEL")
                        .unwrap_or_else(|_| "gguf".to_string());
                    if let Err(e) = llm_registry.register(
                        model_id.clone(),
                        LlmImpl::LlamaCpp,
                        device,
                        crate::accel::requested_dtype().unwrap_or(crate::accel::DTypeChoice::F32),
                        8_000_000_000,
                    ) {
                        eprintln!("[neuron] LlamaCpp LLM register failed: {e}");
                    } else {
                        eprintln!(
                            "[neuron] LlamaCpp LLM registered model={model_id:?} \
                             device={device:?} (set NEURON_LLAMA_CPP_N_CTX, \
                             NEURON_LLAMA_CPP_GPU_LAYERS to override defaults; \
                             build prereq: cmake + C++ toolchain)"
                        );
                    }
                }
                #[cfg(not(feature = "llamacpp"))]
                {
                    eprintln!(
                        "[neuron] NEURON_LLM_RUNTIME=llamacpp but llamacpp feature not enabled. \
                         Build with `cargo build --features llamacpp` (needs cmake + a C++ toolchain \
                         on PATH; see AGENTS.md 'Llama.cpp backend')."
                    );
                }
            }
            Some("mnn") => {
                #[cfg(feature = "mnn")]
                {
                    // The model_id is the id of the MNN model directory
                    // (<root>/mnn/<id>/ with config.json + llm.mnn +
                    // llm.mnn.weight + tokenizer.mtok). MNN resolves the
                    // weight names relative to config.json, so all four
                    // files must sit in the same directory.
                    let model_id = crate::config::env_var_result("LLM_DEFAULT_MODEL")
                        .unwrap_or_else(|_| "qwen2.5-1.5b".to_string());
                    if let Err(e) = llm_registry.register(
                        model_id.clone(),
                        LlmImpl::Mnn,
                        device,
                        crate::accel::requested_dtype().unwrap_or(crate::accel::DTypeChoice::F32),
                        8_000_000_000,
                    ) {
                        eprintln!(
                            "[neuron] MNN LLM register failed for model={model_id:?} device={device:?}: {e}"
                        );
                    } else {
                        eprintln!(
                            "[neuron] MNN LLM registered model={model_id:?} device={device:?} \
                             (accelerator tier: NEURON_MNN_DEVICE=cpu|opencl|vulkan|npu; \
                             build prereq: MNN C++ sources + cmake + NDK)"
                        );
                    }
                }
                #[cfg(not(feature = "mnn"))]
                {
                    eprintln!(
                        "[neuron] NEURON_LLM_RUNTIME=mnn but mnn feature not enabled. \
                         Build with `cargo build --features mnn` (needs MNN C++ sources + cmake + \
                         an NDK/host toolchain; see AGENTS.md 'MNN backend')."
                    );
                }
            }
            #[cfg(feature = "candle")]
            Some("mage_vl") => {
                let model_id = crate::config::env_var_result("MAGE_VL_MODEL_ID")
                    .unwrap_or_else(|_| "microsoft/Mage-VL".to_string());
                let shard_dir =
                    crate::config::env_var_result("MAGE_VL_SHARD_DIR").unwrap_or_else(|_| {
                        "/home/ibloc/Projects/OpenSourceProjects/mage/mage-vl-checkpoint"
                            .to_string()
                    });
                if !std::path::Path::new(&shard_dir)
                    .join("model-00001-of-00002.safetensors")
                    .exists()
                {
                    eprintln!(
                        "[neuron] NEURON_LLM_RUNTIME=mage_vl but shards not found at {shard_dir}. \
                         Set NEURON_MAGE_VL_SHARD_DIR to the directory containing the two \
                         model-0000X-of-00002.safetensors shards."
                    );
                }
                // `MageVlRuntime` already implements `engine::LlmRuntime`,
                // so the blanket `AnyCapabilityEngine for T: LlmRuntime`
                // impl applies and it can sit in `state.engines.llm`
                // directly. This routes /v1/chat/completions through
                // the new dispatch path (`state.engines.lookup`) rather
                // than the legacy `llm_registry.runtime_for` fallback.
                let engine: std::sync::Arc<dyn crate::engine::AnyCapabilityEngine> =
                    std::sync::Arc::new(crate::mage_vl::runtime::MageVlRuntime::new(
                        crate::mage_vl::config::MageVLConfig::default(),
                        shard_dir.clone(),
                    ));
                engines.llm.register(model_id.clone(), engine.clone());
                if engines.llm.default().is_none() {
                    engines.llm.set_default(engine);
                }
                eprintln!(
                    "[neuron] registered mage-vl runtime for {model_id} (shards at {shard_dir})"
                );
            }
            _ => {}
        }

        // Remote-forwarded models (cloud behind the same OpenAI face).
        // NEURON_REMOTE_BASE_URL + NEURON_REMOTE_MODELS="a,b" register
        // each id as a capability engine that proxies to the remote
        // endpoint verbatim — tools included. This is what lets the
        // stack container serve cloud-quality models for benchmarking
        // the full production stack without local weights.
        if let Ok(base) = std::env::var("NEURON_REMOTE_BASE_URL")
            && !base.trim().is_empty()
        {
            if let Ok(ids) = std::env::var("NEURON_REMOTE_MODELS") {
                let key = std::env::var("NEURON_REMOTE_API_KEY").unwrap_or_default();
                // Opt-in outbound PII pseudonymization. Only applied to
                // genuinely external endpoints — a local remote (LAN
                // gateway, loopback) is not an egress.
                let redact = std::env::var("NEURON_REMOTE_REDACT_PII")
                    .map(|v| {
                        let v = v.trim().to_ascii_lowercase();
                        v == "1" || v == "true" || v == "yes" || v == "on"
                    })
                    .unwrap_or(false)
                    && synapse_privacy::is_external_url(base.trim());
                for id in ids.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    let mut engine = crate::engine::remote::RemoteLlmEngine::new(
                        base.trim().to_string(),
                        key.clone(),
                        id.to_string(),
                    );
                    if redact {
                        engine = engine.with_privacy();
                    }
                    let engine: std::sync::Arc<dyn crate::engine::AnyCapabilityEngine> =
                        std::sync::Arc::new(engine);
                    engines.llm.register(id.to_string(), engine.clone());
                    if engines.llm.default().is_none() {
                        engines.llm.set_default(engine);
                    }
                    eprintln!(
                        "[neuron] registered remote model {id} → {}{}",
                        base.trim(),
                        if redact { " (PII redaction on)" } else { "" }
                    );
                }
            } else {
                eprintln!(
                    "[neuron] NEURON_REMOTE_BASE_URL set but NEURON_REMOTE_MODELS missing — no remote models registered"
                );
            }
        }

        // Also register models from NeuronConfig.registrations (LLM
        // slice — TTS/ASR/Rerank/Embedding are processed below after
        // their own registries are constructed).
        for reg in &config.registrations {
            if reg.capability == EngineType::Llm {
                if let Ok(impl_id) = crate::llm::LlmImpl::parse(&reg.engine) {
                    let _ = llm_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        crate::accel::requested_dtype().unwrap_or(crate::accel::DTypeChoice::F32),
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown LLM engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }

        // Auto-register downloaded models found under `model_dirs` so a
        // model pulled via /v1/models/pull (or dropped in by hand) is
        // servable without env configuration. Only backends compiled
        // into this build can serve; candle is the default feature set.
        // Entries already registered via env/config are left untouched,
        // and loading stays lazy (weights resolve on first request).
        #[cfg(feature = "candle")]
        {
            let known: std::collections::HashSet<String> =
                llm_registry.list_registered().into_iter().collect();
            // 探测一次就够（探测要问 candle 能不能开 CUDA ⇒ 不便宜）；
            // 用户显式指定的设备／dtype 优先，Auto 才交给策略。
            let caps = crate::accel::HostCapabilities::detect_cached();
            let req = crate::accel::StrategyRequest {
                device: match device {
                    crate::config::DeviceSelection::Auto => None,
                    d => Some(d),
                },
                dtype: crate::accel::requested_dtype(),
                flash_attn: crate::accel::requested_flash_attn(),
                // ⚠️ ISQ 位宽是 WIP 那一刀加回来的旋钮（`NEURON_MISTRALRS_ISQ`）
                // ⇒ ⇒ 这里照传；没有它就是「按目标 dtype 物化」的估算。
                mistralrs_isq_bits: crate::accel::requested_mistralrs_isq_bits(),
            };
            for dir in &config.model_dirs {
                let Ok(entries) = std::fs::read_dir(dir.join("llm")) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let id = entry.file_name().to_string_lossy().to_string();
                    if known.contains(&id) || !entry.path().join("model.safetensors").exists() {
                        continue;
                    }
                    // 策略面：这条腿能不能读它、跑在哪个设备、要占多少字节
                    // —— 全部从**盘上的事实**算出来，不写死（旧的 8 GB 是
                    // 编出来的数字：0.92 GiB 的模型也按 8 GB 记）。
                    match crate::accel::plan_with(caps, &entry.path(), &req) {
                        Ok(plan) => {
                            match llm_registry.register(
                                plan.model_id.clone(),
                                plan.engine,
                                plan.device,
                                plan.dtype,
                                plan.required_bytes,
                            ) {
                                Ok(()) => eprintln!(
                                    "[neuron] auto-registered downloaded llm model={id:?} engine={} device={:?} dtype={} bytes={} | 策略：{}",
                                    plan.engine.as_str(),
                                    plan.device,
                                    plan.dtype.name(),
                                    plan.required_bytes,
                                    plan.reasons.join("；"),
                                ),
                                Err(e) => {
                                    // ⚠️ **拒绝的理由要留给调用方**（2026-11-26 刀 16 续）
                                    // —— 只 eprintln ⇒ ⇒ 到了请求那一层就只剩
                                    // 「没注册」⇒ ⇒ 失败长得像「模型没下载」⇒ ⇒
                                    // 而盘上**明明有**那份权重。
                                    llm_registry.record_registration_refusal(
                                        &id,
                                        crate::llm::TryRegisterDownloaded::Refused(e.to_string()),
                                    );
                                    eprintln!(
                                        "[neuron] auto-register failed for {id:?}: {e} | 策略：{}",
                                        plan.unavailable.join("；"),
                                    );
                                }
                            }
                        }
                        Err(why) => {
                            // **没有腿能读它 ⇒ 注册期就说清**，不注册一个
                            // 注定在 load 时才炸的条目。
                            //
                            // ⚠️ **而且要【记住】为什么**（2026-11-26 刀 16 续）
                            // —— 否则请求那一层只能说「没注册」⇒ ⇒ 失败长得
                            // 像「模型没下载」⇒ ⇒ 而盘上**明明有**那份权重
                            // （真机逐字：`no engine registered for model
                            // 'qwen3-0.6b'` —— 那句话在骗人）。
                            llm_registry.record_registration_refusal(
                                &id,
                                crate::llm::TryRegisterDownloaded::Refused(why.clone()),
                            );
                            eprintln!("[neuron] auto-register skipped for {id:?}: {why}");
                        }
                    }
                }
            }
        }

        let llm_shortcut = llm_registry.default_runtime();

        // ---- TTS registry -------------------------------------------------
        //
        // Model id naming convention:
        //   - `NEURON_TTS_RUNTIME=voxcpm` registers `"voxcpm-model"` (legacy
        //     abstract id kept for backward compat with hosts that hard-coded
        //     the id).
        //   - `NEURON_TTS_RUNTIME=voxcpm2` registers the catalog id
        //     `"voxcpm2"` (48 kHz 2B model; loads the upstream checkpoints
        //     directly).
        //   - `NEURON_TTS_RUNTIME=voxcpm1.5` registers the catalog id
        //     `"voxcpm-1.5"` (the middle generation: 8-layer encoder /
        //     DiT / residual LM, `patch_size: 4`, 5-stage 44.1 kHz AudioVAE
        //     \u2014 every shape read from the upstream `config.json`). The
        //     legacy `voxcpm` arm above keeps the 0.5B budget (2 GB), so
        //     1.5 gets its own value: a 1.5 checkpoint needs ~3.6 GB as f32.
        //   - `/v1/audio/speech` defaults `model` to `"echo-tts"` (which is
        //     unregistered), so omitting `model` continues to fall through to
        //     `state.tts` shortcut — no behavior regression there.
        let tts_registry = crate::tts::TtsRuntimeRegistry::new(config_arc.clone());
        let tts_runtime_env = crate::config::env_var("TTS_RUNTIME");
        match tts_runtime_env.as_deref() {
            Some("voxcpm") | Some("burn") => {
                #[cfg(feature = "voxcpm")]
                {
                    let _ = tts_registry.register(
                        "voxcpm-model".into(),
                        crate::tts::TtsImpl::Burn,
                        device,
                        2_000_000_000,
                    );
                }
                #[cfg(not(feature = "voxcpm"))]
                {
                    eprintln!("[neuron] NEURON_TTS_RUNTIME=voxcpm but voxcpm feature not enabled");
                }
            }
            Some("voxcpm2") => {
                #[cfg(feature = "voxcpm")]
                {
                    // 2B params materialized as f32 ≈ 9.2 GB + activations.
                    let _ = tts_registry.register(
                        "voxcpm2".into(),
                        crate::tts::TtsImpl::Burn,
                        device,
                        10_000_000_000,
                    );
                }
                #[cfg(not(feature = "voxcpm"))]
                {
                    eprintln!("[neuron] NEURON_TTS_RUNTIME=voxcpm2 but voxcpm feature not enabled");
                }
            }
            Some("voxcpm1.5") | Some("voxcpm-1.5") => {
                #[cfg(feature = "voxcpm")]
                {
                    // VoxCPM1.5: 1.60 GB bf16 LM => ~3.2 GB as f32, plus the
                    // 346 MB AudioVAE => ~3.6 GB (same number as
                    // `TtsRuntimeRegistry::family_budget`).
                    let _ = tts_registry.register(
                        "voxcpm-1.5".into(),
                        crate::tts::TtsImpl::Burn,
                        device,
                        4_000_000_000,
                    );
                }
                #[cfg(not(feature = "voxcpm"))]
                {
                    eprintln!("[neuron] NEURON_TTS_RUNTIME=voxcpm1.5 but voxcpm feature not enabled");
                }
            }
            Some("sherpa") => {
                #[cfg(feature = "sherpa")]
                {
                    // ⚠️ **sherpa VITS 中文**（小体积兜底档）—— 权重 ~42 MB
                    // ⇒ ⇒ 300 MB 预算（与 `family_budget` 同一个数）⇒ ⇒
                    // 手机上装得下、账本放得过。
                    let _ = tts_registry.register(
                        "vits-zh-aishell3".into(),
                        crate::tts::TtsImpl::Sherpa,
                        device,
                        300_000_000,
                    );
                }
                #[cfg(not(feature = "sherpa"))]
                {
                    eprintln!("[neuron] NEURON_TTS_RUNTIME=sherpa but sherpa feature not enabled");
                }
            }
            Some("ming3") => {
                #[cfg(feature = "ming3")]
                {
                    // Ming-3.0-tts-0.5B: ≈1.48B params (backbone + DiT +
                    // AudioVAE + aggregator) materialized as f32 ≈ 6 GB +
                    // activations.
                    let _ = tts_registry.register(
                        "ming3".into(),
                        crate::tts::TtsImpl::Burn,
                        device,
                        7_000_000_000,
                    );
                }
                #[cfg(not(feature = "ming3"))]
                {
                    eprintln!("[neuron] NEURON_TTS_RUNTIME=ming3 but ming3 feature not enabled");
                }
            }
            _ => {}
        }

        for reg in &config.registrations {
            if reg.capability == EngineType::Tts {
                if let Ok(impl_id) = crate::tts::TtsImpl::parse(&reg.engine) {
                    let _ = tts_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown TTS engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }
        // ⚠️⚠️ **盘上 ⇒ ⇒ 自动注册**（2026-12-07；**LLM 那条腿同形**）——
        // 脑一重启，注册表是空的 ⇒ ⇒ 大脑下发的「这一档此刻注册了哪些 id」
        // **恒空** ⇒ ⇒ 客户端只能靠「盘上」那一层看得到它 ⇒ ⇒ 大脑自己说
        // 「这一档没有模型」⇒ ⇒ **界面说一个地方、大脑心里是另一个**。
        //
        // ⚠️ **加载仍然懒**（与 env／config 注册的那批同形）—— 这里只
        // **登记**，权重在第一次请求时才加载 ⇒ ⇒ 不在 boot 期占真内存。
        for outcome in tts_registry.auto_register_downloaded(device) {
            if outcome.registered {
                eprintln!(
                    "[neuron] auto-registered downloaded tts model={:?} {}",
                    outcome.model_id, outcome.reason
                );
            } else {
                eprintln!(
                    "[neuron] auto-register skipped tts model={:?}: {}",
                    outcome.model_id, outcome.reason
                );
            }
        }
        // The shortcut must not load the weights here: `ServerState::new`
        // runs inside the host's tokio runtime, where the registry's
        // blocking load panics with "Cannot start a runtime from within a
        // runtime". The lazy proxy resolves the default model on the first
        // request instead.
        let tts_registry = Arc::new(tts_registry);
        let tts_shortcut = tts_registry.lazy_default_runtime();

        // ---- VAD registry --------------------------------------------------
        // ⚠️ **VAD 是独立一档**（2026-12-07）—— 大脑的能力词表里**已经有**
        // `vad`（路由 `/v1/audio/vad`）⇒ ⇒ 这一档是**补齐**不是新造词。
        //
        // ⚠️ **加载仍然懒**（与 TTS/ASR 那两条腿同形）—— boot 期只**登记**，
        // 权重在第一次请求时才加载 ⇒ ⇒ 不在 boot 期占真内存。
        let vad_registry = crate::vad::VadRuntimeRegistry::new(config_arc.clone());
        match crate::config::env_var("VAD_RUNTIME").as_deref() {
            Some("sherpa") => {
                #[cfg(feature = "sherpa")]
                {
                    // ⚠️ **Silero VAD** —— 权重 **1,807,522 B** ⇒ ⇒ 64 MB 预算
                    // ⇒ ⇒ 手机上装得下、账本放得过。
                    let _ = vad_registry.register(
                        "silero-vad".into(),
                        crate::vad::VadImpl::Sherpa,
                        device,
                        64_000_000,
                    );
                }
                #[cfg(not(feature = "sherpa"))]
                {
                    eprintln!("[neuron] NEURON_VAD_RUNTIME=sherpa but sherpa feature not enabled");
                }
            }
            _ => {}
        }
        for reg in &config.registrations {
            if reg.capability == EngineType::Vad {
                if let Ok(impl_id) = crate::vad::VadImpl::parse(&reg.engine) {
                    let _ = vad_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown VAD engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }
        for outcome in vad_registry.auto_register_downloaded(device) {
            if outcome.registered {
                eprintln!(
                    "[neuron] auto-registered downloaded vad model={:?} {}",
                    outcome.model_id, outcome.reason
                );
            } else {
                eprintln!(
                    "[neuron] auto-register skipped vad model={:?}: {}",
                    outcome.model_id, outcome.reason
                );
            }
        }
        let vad_registry = Arc::new(vad_registry);

        // ---- KWS registry --------------------------------------------------
        // ⚠️ **KWS 是独立一档**（2026-12-23）—— 关键词唤醒有自己的注册表与
        // 专用端点（`/v1/audio/kws`）⇒ ⇒ 与 VAD 同形。
        //
        // ⚠️ **加载仍然懒**（与 VAD/TTS/ASR 那几条腿同形）—— boot 期只**登记**，
        // 权重在第一次请求时才加载 ⇒ ⇒ 不在 boot 期占真内存。
        let kws_registry = crate::kws::KwsRuntimeRegistry::new(config_arc.clone());
        match crate::config::env_var("KWS_RUNTIME").as_deref() {
            Some("sherpa") => {
                #[cfg(feature = "sherpa")]
                {
                    // ⚠️ **zipformer KWS（随包那一支）** —— int8 权重 ≈ 4.8 MB
                    // ⇒ ⇒ 64 MB 预算 ⇒ ⇒ 手机上装得下、账本放得过。
                    let _ = kws_registry.register(
                        "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01".into(),
                        crate::kws::KwsImpl::Sherpa,
                        device,
                        64_000_000,
                    );
                }
                #[cfg(not(feature = "sherpa"))]
                {
                    eprintln!("[neuron] NEURON_KWS_RUNTIME=sherpa but sherpa feature not enabled");
                }
            }
            _ => {}
        }
        for reg in &config.registrations {
            if reg.capability == EngineType::Kws {
                if let Ok(impl_id) = crate::kws::KwsImpl::parse(&reg.engine) {
                    let _ = kws_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown KWS engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }
        for outcome in kws_registry.auto_register_downloaded(device) {
            if outcome.registered {
                eprintln!(
                    "[neuron] auto-registered downloaded kws model={:?} {}",
                    outcome.model_id, outcome.reason
                );
            } else {
                eprintln!(
                    "[neuron] auto-register skipped kws model={:?}: {}",
                    outcome.model_id, outcome.reason
                );
            }
        }
        let kws_registry = Arc::new(kws_registry);

        // ---- ASR registry -------------------------------------------------
        let asr_registry = crate::asr::AsrRuntimeRegistry::new(config_arc.clone());
        let asr_runtime_env = crate::config::env_var("ASR_RUNTIME");
        match asr_runtime_env.as_deref() {
            Some("whisper") | Some("candle") => {
                #[cfg(feature = "candle")]
                {
                    let _ = asr_registry.register(
                        "whisper-model".into(),
                        crate::asr::AsrImpl::Candle,
                        device,
                        1_500_000_000,
                    );
                }
                #[cfg(not(feature = "candle"))]
                {
                    eprintln!("[neuron] NEURON_ASR_RUNTIME=whisper but candle feature not enabled");
                }
            }
            // Own-ONNX SenseVoice: fp32 graph on tract (~1.5 GB budget).
            Some("tract") => {
                #[cfg(feature = "tract")]
                {
                    let _ = asr_registry.register(
                        "sensevoice-small".into(),
                        crate::asr::AsrImpl::Tract,
                        device,
                        1_500_000_000,
                    );
                }
                #[cfg(not(feature = "tract"))]
                {
                    eprintln!("[neuron] NEURON_ASR_RUNTIME=tract but tract feature not enabled");
                }
            }
            // sherpa-onnx SenseVoice: int8 or fp32 graph via onnxruntime.
            Some("sherpa") => {
                #[cfg(feature = "sherpa")]
                {
                    let _ = asr_registry.register(
                        "sensevoice-small".into(),
                        crate::asr::AsrImpl::Sherpa,
                        device,
                        800_000_000,
                    );
                }
                #[cfg(not(feature = "sherpa"))]
                {
                    eprintln!("[neuron] NEURON_ASR_RUNTIME=sherpa but sherpa feature not enabled");
                }
            }
            // ⚠️⚠️ **llama.cpp 那条腿**（2026-12-07 刀）—— Qwen3-ASR。
            // ⚠️ 权重是**成对**的（文本 GGUF ＋ mmproj 投影器）⇒ ⇒ 内存账按
            // 那一对估（Q8_0：804,749,536 ＋ 214,392,544 B ⇒ ⇒ ≈ 1.02 GB）。
            Some("llamacpp") | Some("qwen3-asr") => {
                #[cfg(feature = "llamacpp")]
                {
                    let _ = asr_registry.register(
                        "qwen3-asr-0.6b".into(),
                        crate::asr::AsrImpl::LlamaCpp,
                        device,
                        1_200_000_000,
                    );
                }
                #[cfg(not(feature = "llamacpp"))]
                {
                    eprintln!("[neuron] NEURON_ASR_RUNTIME=llamacpp but llamacpp feature not enabled");
                }
            }
            _ => {}
        }

        for reg in &config.registrations {
            if reg.capability == EngineType::Asr {
                if let Ok(impl_id) = crate::asr::AsrImpl::parse(&reg.engine) {
                    let _ = asr_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown ASR engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }
        // The shortcut must not load the weights here: `ServerState::new`
        // runs inside the host's tokio runtime, where the registry's
        // blocking load panics with "Cannot start a runtime from within a
        // runtime" (measured 2026-11-05: an embedded neuron that had an ASR
        // engine registered **died at boot**). The lazy proxy resolves the
        // default model on the first request instead -- same shape as TTS.
        let asr_registry = Arc::new(asr_registry);
        let asr_shortcut = asr_registry.lazy_default_runtime();

        // ---- Rerank registry ----------------------------------------------
        let rerank_registry = crate::rerank::RerankRuntimeRegistry::new(config_arc.clone());
        let rerank_runtime_env = crate::config::env_var("RERANK_RUNTIME");
        match rerank_runtime_env.as_deref() {
            Some("bge") | Some("candle") => {
                #[cfg(feature = "candle")]
                {
                    let _ = rerank_registry.register(
                        "bge-reranker-base".into(),
                        crate::rerank::RerankImpl::Bge,
                        device,
                        500_000_000,
                    );
                }
                #[cfg(not(feature = "candle"))]
                {
                    eprintln!("[neuron] NEURON_RERANK_RUNTIME=bge but candle feature not enabled");
                }
            }
            Some("mxbai") => {
                #[cfg(feature = "candle")]
                {
                    let _ = rerank_registry.register(
                        "mxbai-rerank-base-v2".into(),
                        crate::rerank::RerankImpl::Mxbai,
                        device,
                        1_500_000_000,
                    );
                }
            }
            Some("jina") => {
                #[cfg(feature = "candle")]
                {
                    let _ = rerank_registry.register(
                        "jina-reranker-base-v2".into(),
                        crate::rerank::RerankImpl::Jina,
                        device,
                        1_500_000_000,
                    );
                }
            }
            Some("cohere") => {
                let cohere_model = crate::config::env_var_result("COHERE_MODEL")
                    .unwrap_or_else(|_| "rerank-english-v3.0".to_string());
                let _ = rerank_registry.register(
                    cohere_model,
                    crate::rerank::RerankImpl::Cohere,
                    DeviceSelection::Cpu,
                    0,
                );
            }
            _ => {}
        }

        for reg in &config.registrations {
            if reg.capability == EngineType::Rerank {
                if let Ok(impl_id) = crate::rerank::RerankImpl::parse(&reg.engine) {
                    let _ = rerank_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown Rerank engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }
        let rerank_shortcut = rerank_registry.default_runtime();

        // ---- Decision registry -------------------------------------------
        // `mut` is only exercised when the `tract` feature provides an impl to
        // register; without it the registry stays empty and the shortcut is
        // the unavailable stub.
        #[allow(unused_mut)]
        let mut decision_registry =
            crate::decision::DecisionRuntimeRegistry::new(config_arc.clone());
        let decision_runtime_env = crate::config::env_var("DECISION_RUNTIME");
        if let Some(engine) = decision_runtime_env.as_deref() {
            #[cfg(feature = "tract")]
            {
                match crate::decision::DecisionImpl::parse(engine) {
                    Ok(impl_id) => {
                        let model_id = crate::config::env_var_result("DECISION_MODEL_ID")
                            .unwrap_or_else(|_| "laya".to_string());
                        let model_path =
                            crate::decision::tract_session::resolve_model_dir(&model_id)
                                .map(|p| p.display().to_string())
                                .unwrap_or_default();
                        // Nominal footprint of the int8-prepped graph; a config
                        // registration can report an exact number.
                        if let Err(e) = decision_registry.register(
                            model_id,
                            impl_id,
                            device,
                            500_000_000,
                            model_path,
                        ) {
                            eprintln!("[neuron] NEURON_DECISION_RUNTIME={engine}: {e}");
                        }
                    }
                    Err(e) => eprintln!("[neuron] NEURON_DECISION_RUNTIME={engine}: {e}"),
                }
            }
            #[cfg(not(feature = "tract"))]
            {
                eprintln!(
                    "[neuron] NEURON_DECISION_RUNTIME={engine} but the tract feature is not enabled"
                );
            }
        }

        for reg in &config.registrations {
            if reg.capability == EngineType::Decision {
                #[cfg(feature = "tract")]
                {
                    match crate::decision::DecisionImpl::parse(&reg.engine) {
                        Ok(impl_id) => {
                            let model_path =
                                crate::decision::tract_session::resolve_model_dir(&reg.model_id)
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_default();
                            let _ = decision_registry.register(
                                reg.model_id.clone(),
                                impl_id,
                                reg.device,
                                reg.required_memory_bytes,
                                model_path,
                            );
                        }
                        Err(e) => eprintln!(
                            "[neuron] config.registrations: unknown Decision engine impl {:?} for model {:?}: {e}",
                            reg.engine, reg.model_id
                        ),
                    }
                }
                #[cfg(not(feature = "tract"))]
                {
                    eprintln!(
                        "[neuron] config.registrations: model {:?} needs the tract feature",
                        reg.model_id
                    );
                }
            }
        }
        let decision_shortcut = decision_registry.default_runtime();

        // ---- Embedding registry -------------------------------------------
        let embedding_registry =
            crate::embedding::EmbeddingRuntimeRegistry::new(config_arc.clone());
        let embedding_runtime_env = crate::config::env_var("EMBEDDING_RUNTIME");
        if let Some("candle") = embedding_runtime_env.as_deref() {
            #[cfg(feature = "candle")]
            {
                let _ = embedding_registry.register(
                    "all-minilm-l6-v2".into(),
                    crate::embedding::EmbeddingImpl::Candle,
                    device,
                    200_000_000,
                );
            }
            #[cfg(not(feature = "candle"))]
            {
                eprintln!(
                    "[neuron] NEURON_EMBEDDING_RUNTIME=candle but candle feature not enabled"
                );
            }
        }
        // EmbeddingGemma 2 (google/embeddinggemma-2, Apache-2.0): 24-layer
        // bidirectional Gemma tower with per-layer embeddings, 768-d MRL
        // embeddings (`dimensions` 512/256/128 supported). Weights load
        // from the upstream HF layout — NEURON_EMBEDDING_MODEL_PATH or
        // `<model root>/gemma2/embeddinggemma-2/`. f32 on CPU ≈ 1.1 GB.
        if let Some("gemma2") = embedding_runtime_env.as_deref() {
            #[cfg(feature = "candle")]
            {
                let _ = embedding_registry.register(
                    "embeddinggemma-2".into(),
                    crate::embedding::EmbeddingImpl::Gemma2,
                    device,
                    1_700_000_000,
                );
            }
            #[cfg(not(feature = "candle"))]
            {
                eprintln!(
                    "[neuron] NEURON_EMBEDDING_RUNTIME=gemma2 but candle feature not enabled"
                );
            }
        }

        // WeMM-Embedding-2B (Tencent, Apache-2.0) — the **decoder-family**
        // embedding model on the **llama.cpp** leg: qwen35 architecture, 2048-d
        // vectors, **last-token pooling**, and — through the `mmproj-*.gguf`
        // vision projector — **image+text** embeddings.
        //
        // ⚠️ **权重是成对的**（文本 GGUF ＋ 投影器，**必须同址**）⇒ ⇒ 落位是
        // `<model root>/embedding/wemm-embedding-2b/`（两件并排）。
        // ⚠️ **内存预算按盘上字节算**（主权重 1,559,772,096 B ＋ 投影器
        // 668,227,392 B ＋ 256 MB 余量）⇒ ⇒ 「本机装不下」在注册面就暴露。
        if let Some("llamacpp" | "gguf") = embedding_runtime_env.as_deref() {
            #[cfg(feature = "llamacpp")]
            {
                // ⚠️ **预算按盘上字节算**（主权重 ＋ 投影器 ＋ 256 MB 余量）——
                // 盘上找不到就按**最坏的一份**算（Q4_K_M 1,559,772,096 B ＋
                // f16 投影器 668,227,392 B）⇒ ⇒ 「本机装不下」在注册面就说清。
                let dir = crate::config::NeuronConfig::model_roots()
                    .iter()
                    .map(|r| r.join("embedding").join("wemm-embedding-2b"))
                    .find(|p| p.is_dir());
                let budget = match &dir {
                    Some(d) => crate::embedding::gguf::estimate_memory_bytes(d),
                    None => 2_227_999_488 + 256 * 1024 * 1024,
                };
                let _ = embedding_registry.register(
                    "wemm-embedding-2b".into(),
                    crate::embedding::EmbeddingImpl::Gguf,
                    device,
                    budget,
                );
            }
            #[cfg(not(feature = "llamacpp"))]
            {
                eprintln!(
                    "[neuron] NEURON_EMBEDDING_RUNTIME=llamacpp but llamacpp feature not enabled"
                );
            }
        }

        for reg in &config.registrations {
            if reg.capability == EngineType::Embedding {
                if let Ok(impl_id) = crate::embedding::EmbeddingImpl::parse(&reg.engine) {
                    let _ = embedding_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown Embedding engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }
        let embedding_shortcut = embedding_registry.default_runtime();

        // ---- Vision registry ----------------------------------------------
        // Vision is opt-in. Two ways to register a vision model:
        //   1. `NEURON_VISION_RUNTIME` — the engine (`candle` | `candle-yolo` |
        //      `candle-rtdetr` | `candle-detr` | `ort`), optionally with
        //      `NEURON_VISION_MODEL_PATH` (the model directory / file) and
        //      `NEURON_VISION_MODEL_ID` (the id requests refer to).
        //   2. `config.registrations` with capability = "vision" — for
        //      embedded hosts that build a `NeuronEmbedConfig`.
        // With neither, the registry hands out `UnavailableVisionRuntime`
        // and every vision request fails with a clear 501.
        let vision_registry = crate::vision::VisionRuntimeRegistry::new(config_arc.clone());
        for reg in &config.registrations {
            if reg.capability == EngineType::Vision {
                if let Ok(impl_id) = crate::vision::VisionImpl::parse(&reg.engine) {
                    let _ = vision_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown Vision engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }
        // Env-var opt-in for hosts that only configure through the
        // environment (no embed config).
        if let Some(engine) = crate::config::env_var("VISION_RUNTIME") {
            match crate::vision::VisionImpl::parse(&engine) {
                Ok(impl_id) => {
                    let model_id = crate::config::env_var("VISION_MODEL_ID")
                        .unwrap_or_else(|| "vision".to_string());
                    match vision_registry.register(model_id.clone(), impl_id, device, 500_000_000) {
                        Ok(()) => eprintln!(
                            "[neuron] Vision runtime registered: model={model_id:?} engine={engine:?} \
                             (set NEURON_VISION_MODEL_PATH to the model directory, \
                             NEURON_VISION_MODEL_ID to the id requests use)"
                        ),
                        Err(e) => eprintln!(
                            "[neuron] Vision runtime registration failed for model={model_id:?} \
                             engine={engine:?}: {e}"
                        ),
                    }
                }
                Err(e) => {
                    eprintln!(
                        "[neuron] NEURON_VISION_RUNTIME={engine:?} is not a known vision engine: {e}. \
                         Valid values: candle | candle-yolo | candle-rtdetr | candle-detr | ort"
                    );
                }
            }
        }
        let vision_shortcut = vision_registry.default_runtime();

        // ---- OCR registry ---------------------------------------------------
        // OCR is opt-in via config.registrations (capability = "ocr", engine
        // = "paddle-ocr"). Defaults to no models registered (the registry
        // hands out UnavailableOcrRuntime, which surfaces a 501 per request).
        let ocr_registry = crate::ocr::OcrRuntimeRegistry::new(config_arc.clone());
        for reg in &config.registrations {
            if reg.capability == EngineType::Ocr {
                if let Ok(impl_id) = crate::ocr::OcrImpl::parse(&reg.engine) {
                    let _ = ocr_registry.register(
                        reg.model_id.clone(),
                        impl_id,
                        reg.device,
                        reg.required_memory_bytes,
                    );
                } else {
                    eprintln!(
                        "[neuron] config.registrations: unknown OCR engine impl {:?} for model {:?}",
                        reg.engine, reg.model_id
                    );
                }
            }
        }
        let ocr_shortcut = ocr_registry.default_runtime();

        // ---- Speaker embedding (声纹) --------------------------------------
        // 内置模型（CAM++，随发行包走 ⇒ 用户零配置）—— **懒加载**：第一次调用
        // 才开 ONNX 会话（28 MB 的图，eager 加载会拖慢每一次启动与每一个测试）。
        // 权重找不到时，端点**明确报「模型没找到」**，不返回零向量。
        let spkemb: Arc<dyn crate::spk::SpeakerEmbeddingRuntime> =
            Arc::new(crate::spk::LazySpeakerEmbeddingRuntime::new("campplus"));

        // ---- Face embeddings (人脸) -------------------------------------------
        // 内置模型（YuNet ＋ MobileFaceNet，随发行包走 ⇒ 用户零配置）—— **懒加载**。
        // 权重找不到时，端点**明确报「模型没找到」**，不返回零向量。
        let face: Arc<dyn crate::face::FaceEmbeddingRuntime> =
            Arc::new(crate::face::LazyFaceEmbeddingRuntime::new());

        // ---- Vision LoRA registry (empty by default) -----------------------
        let vision_lora_registry = Arc::new(crate::vision::LoraRegistry::new());

        // ---- Chronos2 registry (Sprint 3 stub) ----------------------------
        // Stub-only: missing weights surface a 503 at request time
        // rather than failing boot. The candle port of the T5-style
        // architecture is a follow-up commit; this block exists so
        // /v1/forecast can route through the registry end-to-end.
        let chronos2_reg = crate::chronos2::Chronos2Registry::new();
        if let Some((model_id, _path)) = crate::chronos2::env_discovery() {
            let _ = chronos2_reg.register(
                model_id,
                DeviceSelection::Cpu,
                crate::chronos2::required_memory_bytes(),
            );
        }
        let chronos2_registry_lock = Arc::new(Mutex::new(chronos2_reg.clone()));
        let chronos2_registry = Arc::new(chronos2_reg);

        // ---- Image generation registry -----------------------------------
        //
        // NEURON_IMAGEGEN_RUNTIME=moss-image registers the catalog id
        // "moss-image" (OpenMOSS MOSS-Image, 5B DiT + Qwen3.5 text
        // encoder + FLUX.2 decoder VAE, served on candle). The
        // registered memory estimate is the peak residency (~18 GB in
        // the staged mode, ~28 GB when everything stays resident).
        let imagegen_registry = crate::imagegen::ImageGenRuntimeRegistry::new(config_arc.clone());
        match crate::config::env_var("IMAGEGEN_RUNTIME").as_deref() {
            Some("moss-image") | Some("moss_image") | Some("mossimage") | Some("moss") => {
                #[cfg(feature = "candle")]
                {
                    // The estimate is the **peak residency**, not the
                    // total: in the staged mode only one component is
                    // resident at a time (the text encoder is ~17 GB
                    // at bf16, the DiT ~10 GB), so the model fits a
                    // 24 GB card. The cached mode needs all of it
                    // (~27 GB) and is refused on smaller cards.
                    // `cached` keeps every component resident (~28 GB);
                    // the default staged mode peaks at one component
                    // (~18 GB) and fits a 24 GB card.
                    let cached = crate::config::env_var("IMAGEGEN_RESIDENCY")
                        .as_deref()
                        .map(|v| v.eq_ignore_ascii_case("cached"))
                        .unwrap_or(false);
                    let estimate = if cached {
                        28_000_000_000
                    } else {
                        18_000_000_000
                    };
                    if let Err(e) = imagegen_registry.register(
                        "moss-image".into(),
                        crate::imagegen::ImageGenImpl::MossImage,
                        device,
                        estimate,
                    ) {
                        eprintln!(
                            concat!(
                                "[neuron] imagegen: registering moss-image failed ",
                                "(estimate {} bytes, device {:?}): {}"
                            ),
                            estimate, device, e
                        );
                    }
                }
                #[cfg(not(feature = "candle"))]
                {
                    eprintln!(
                        "[neuron] NEURON_IMAGEGEN_RUNTIME=moss-image but candle feature not enabled"
                    );
                }
            }
            _ => {}
        }
        for reg in &config.registrations {
            if reg.capability == EngineType::ImageGen {
                match crate::imagegen::ImageGenImpl::parse(&reg.engine) {
                    Ok(impl_id) => {
                        let _ = imagegen_registry.register(
                            reg.model_id.clone(),
                            impl_id,
                            reg.device,
                            reg.required_memory_bytes,
                        );
                    }
                    Err(e) => eprintln!(
                        "[neuron] config.registrations: unknown imagegen engine impl {:?} for model {:?}: {e}",
                        reg.engine, reg.model_id
                    ),
                }
            }
        }
        let imagegen_registry = Arc::new(imagegen_registry);
        let music_registry = Arc::new(crate::music::MusicRuntimeRegistry::new(config_arc.clone()));
        let imagegen_shortcut = imagegen_registry.lazy_default_runtime();

        // ---- Shared infrastructure (unchanged) ----------------------------
        let mut source_registry = crate::models::SourceRegistry::new();
        let hf_cli = crate::config::env_var_result("HUGGINGFACE_CLI")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("huggingface-cli"));
        let hf_endpoint = config.source_endpoints.get("huggingface").cloned();
        source_registry.register(Arc::new(crate::models::HuggingFaceSource::with_endpoint(
            hf_cli,
            hf_endpoint,
        )));

        // HF Mirror — China-friendly CDN fronting the same HF
        // protocol. Registered with a distinct source id so the
        // puller can route requests explicitly.
        let mirror_cli = crate::config::env_var_result("HUGGINGFACE_CLI")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("huggingface-cli"));
        let mirror_endpoint = config
            .source_endpoints
            .get("hf-mirror")
            .cloned()
            .or_else(|| Some("https://hf-mirror.com".to_string()));
        source_registry.register(Arc::new(crate::models::HuggingFaceSource::with_identity(
            mirror_cli,
            mirror_endpoint,
            "hf-mirror",
            "HF Mirror",
        )));

        // Register ModelScope source
        let ms_cli = crate::config::env_var_result("MODELSCOPE_CLI")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("modelscope-cli"));
        let ms_endpoint = config.source_endpoints.get("modelscope").cloned();
        source_registry.register(Arc::new(crate::models::ModelScopeSource::with_endpoint(
            ms_cli,
            ms_endpoint,
        )));

        // ⚠️ **任务表落在模型库根** ⇒ ⇒ 大脑重启后能把没下完的下载**续跑**
        // （`.part` 还在 ⇒ ⇒ 从断点接着下）⇒ ⇒ 「杀掉 App 再打开，下载
        // 自己继续」这一格成立（2026-12-05「后台下载／断点续传」那一刀）。
        let jobs_store = crate::models::jobs_store::JobsStore::new(
            config
                .model_dirs
                .first()
                .map(|d| crate::models::jobs_store::JobsStore::default_path(d)),
        );
        let puller = Arc::new(crate::models::Puller::with_store(source_registry, jobs_store));
        // ⚠️ **启动续跑** —— 把表里**未完成**的任务重新拉起来（没有 tokio
        // 运行时 ⇒ ⇒ 这一格自动跳过，绝不 panic）。
        puller.resume_pending();

        let catalog_registry = if config.model_dirs.len() > 1 {
            crate::models::Registry::multi(config.model_dirs.clone())
        } else {
            crate::models::Registry::new(
                config
                    .model_dirs
                    .first()
                    .cloned()
                    .unwrap_or_else(NeuronConfig::default_model_dir),
            )
        };
        let catalog_sources = Arc::new(crate::models::SourceRegistry::with_endpoints(
            &config.source_endpoints,
        ));
        let catalog_config = crate::models::CatalogConfig::from_neuron_config(&config);
        let catalog = Arc::new(crate::models::Catalog::new(
            catalog_registry,
            catalog_sources,
            catalog_config,
        ));

        let llm_registry_lock = Arc::new(Mutex::new(llm_registry.clone()));
        let tts_registry_lock = Arc::new(Mutex::new((*tts_registry).clone()));
        let asr_registry_lock = Arc::new(Mutex::new((*asr_registry).clone()));
        let rerank_registry_lock = Arc::new(Mutex::new(rerank_registry.clone()));
        let embedding_registry_lock = Arc::new(Mutex::new(embedding_registry.clone()));
        let vision_registry_lock = Arc::new(Mutex::new(vision_registry.clone()));
        let ocr_registry_lock = Arc::new(Mutex::new(ocr_registry.clone()));
        let decision_registry_lock = Arc::new(Mutex::new(decision_registry.clone()));
        let imagegen_registry_lock = Arc::new(Mutex::new((*imagegen_registry).clone()));
        let music_registry_lock = Arc::new(Mutex::new((*music_registry).clone()));
        let vad_registry_lock = Arc::new(Mutex::new((*vad_registry).clone()));
        let kws_registry_lock = Arc::new(Mutex::new((*kws_registry).clone()));

        // ---- Model scheduler (LLM capability, v1) ------------------------
        // The registry Arc must exist before the scheduler so the
        // unload handle can reach it; `Clone` on the registry shares
        // the loaded-weights map, so the clone used for the lock and
        // the Arc stay in sync.
        let llm_registry_arc = Arc::new(llm_registry.clone());
        let scheduler_config = {
            let mut sc = config.scheduler.clone();
            if sc.platform.is_empty() {
                sc.platform = match config.device {
                    DeviceSelection::Nvidia => "cuda".to_string(),
                    DeviceSelection::Apple => "metal".to_string(),
                    _ => "cpu".to_string(),
                };
            }
            sc
        };
        let memory_profiles = Arc::new(
            crate::scheduler::MemoryProfileStore::embedded().with_overrides_path(
                crate::scheduler::default_overrides_path(&config.model_dirs).unwrap_or_else(|| {
                    std::path::PathBuf::from("scheduler_observed_profiles.json")
                }),
            ),
        );
        let llm_unloader: Arc<dyn crate::scheduler::ModelUnload> = Arc::new(LlmUnloadHandle {
            registry: llm_registry_arc.clone(),
            engines: engines.llm.clone(),
        });
        let llm_scheduler = crate::scheduler::ModelScheduler::new(
            crate::capabilities::Capability::Llm,
            scheduler_config,
            memory_profiles,
            llm_unloader,
        );

        Self {
            llm_registry: llm_registry_arc,
            tts_registry,
            asr_registry,
            rerank_registry: Arc::new(rerank_registry),
            embedding_registry: Arc::new(embedding_registry),
            vision_registry: Arc::new(vision_registry),
            ocr_registry: Arc::new(ocr_registry),
            decision_registry: Arc::new(decision_registry),
            imagegen_registry,
            music_registry,
            vad_registry,
            kws_registry,
            vision_lora_registry,
            chronos2_registry,
            llm_registry_lock,
            tts_registry_lock,
            asr_registry_lock,
            rerank_registry_lock,
            embedding_registry_lock,
            vision_registry_lock,
            ocr_registry_lock,
            chronos2_registry_lock,
            decision_registry_lock,
            imagegen_registry_lock,
            music_registry_lock,
            vad_registry_lock,
            kws_registry_lock,
            llm: llm_shortcut,
            tts: tts_shortcut,
            asr: asr_shortcut,
            rerank: rerank_shortcut,
            embedding: embedding_shortcut,
            vision: vision_shortcut,
            ocr: ocr_shortcut,
            spkemb,
            face,
            decision: decision_shortcut,
            imagegen: imagegen_shortcut,
            engines: Arc::new(engines),
            adapters: {
                let adapters = Arc::new(crate::adapter::registry::AdapterRegistry::new());
                adapters
                    .register(Arc::new(crate::adapter::openai_chat::OpenAiChatAdapter))
                    .expect("openai-chat adapter path conflict");
                adapters
                    .register(Arc::new(
                        crate::adapter::anthropic_messages::AnthropicMessagesAdapter,
                    ))
                    .expect("anthropic-messages adapter path conflict");
                adapters
            },
            llm_scheduler,
            config,
            puller,
            catalog,
            residency: Arc::new(crate::runtime_contract::ResidencyLedger::new()),
            jobs: Arc::new(crate::runtime_contract::JobStore::new()),
            job_runner: crate::server::contract_handlers::JobRunner::new(),
            started_at_ms: crate::runtime_contract::residency::now_ms(),
            #[cfg(feature = "candle")]
            mage_vl_gate: Arc::new(crate::mage_vl::http::GateRuntime::new()),
        }
    }

    pub fn catalog(&self) -> &crate::models::Catalog {
        &self.catalog
    }

    /// **内存账本判读**（客户端置灰用）—— **与运行时真拒同源**：
    ///
    /// · `llm` ⇒ 调度器的估算（[`ModelScheduler::estimate_for`]：同一份
    ///   profile 表、同一平台档——排队时 `TooLarge` 用的就是它）对它的
    ///   预算（`MemTotal × 0.8`）。
    /// · `tts` ⇒ 家族预算（[`TtsRuntimeRegistry::family_budget`]：boot
    ///   注册 / 懒注册同一批数字）对 CPU 账本余量（Android 上
    ///   `MemTotal × 0.6`，与 `register`/加载时**同一份** `ResourceTracker`）。
    /// · 其余档 / 家族的 feature 没编进这一版 ⇒ **`None` ＝ 不判**
    ///   （「不判」≠「判成装得下」⇒ ⇒ 消费方对 `None` 不许置灰）。
    pub fn memory_fit_for(&self, catalog_id: &str, capabilities: &[String]) -> Option<MemoryFit> {
        // 目录 id 是「能力/原始 id」⇒ ⇒ 切第一刀（与调度器/注册表键的裸名对齐）。
        let bare = catalog_id
            .split_once('/')
            .map(|(_, rest)| rest)
            .unwrap_or(catalog_id);
        let has = |want: &str| capabilities.iter().any(|c| c.eq_ignore_ascii_case(want));
        if has("llm") {
            // Same ruler as the admission gate: the engine's real on-disk
            // weight bytes when it knows them, the profile table otherwise.
            let artifact_bytes = self.llm_registry.weight_bytes_on_disk(bare);
            let required = self
                .llm_scheduler
                .estimate_for_with_artifact(bare, artifact_bytes);
            let budget = self.llm_scheduler.budget_bytes();
            return Some(MemoryFit {
                required_bytes: required,
                budget_bytes: budget,
                fits: required <= budget,
            });
        }
        if has("tts") {
            let required = crate::tts::TtsRuntimeRegistry::family_budget(bare)?;
            let budget = self.tts_registry.available_cpu_bytes();
            return Some(MemoryFit {
                required_bytes: required,
                budget_bytes: budget,
                fits: required <= budget,
            });
        }
        None
    }

    pub fn puller(&self) -> &crate::models::Puller {
        &self.puller
    }

    /// Collect all registered models from all five runtimes.
    pub async fn list_models(&self) -> Vec<ModelInfo> {
        let mut models = Vec::new();
        let now = chrono::Utc::now().timestamp();

        for model in self.llm.list_models() {
            models.push(ModelInfo {
                id: model.id,
                object: "model".to_string(),
                created: now,
                owned_by: model.owned_by,
                capabilities: Some(vec!["chat".to_string()]),
                is_default: None,
            });
        }

        for voice in self.tts.list_voices() {
            models.push(ModelInfo {
                id: format!("tts/{}", voice.id),
                object: "model".to_string(),
                created: now,
                owned_by: "neuron".to_string(),
                capabilities: Some(vec!["audio_speech".to_string()]),
                is_default: None,
            });
        }

        for model in self.rerank.list_models() {
            models.push(ModelInfo {
                id: format!("rerank/{}", model.id),
                object: "model".to_string(),
                created: now,
                owned_by: model.owned_by,
                capabilities: Some(vec!["rerank".to_string()]),
                is_default: None,
            });
        }

        for model in self.embedding.list_models() {
            models.push(ModelInfo {
                id: format!("embedding/{}", model.id),
                object: "model".to_string(),
                created: now,
                owned_by: model.owned_by,
                capabilities: Some(vec!["embedding".to_string()]),
                is_default: None,
            });
        }

        // Sourced from the registry rather than the `state.decision` shortcut:
        // the shortcut is a lazy-load handle whose `list_models` can only see
        // an already-loaded graph, and loading one here would make a listing
        // call pay for a 300 MB model load.
        {
            let reg = self.decision_registry_lock.lock().await;
            for model in reg.list_models() {
                models.push(ModelInfo {
                    id: format!("decision/{}", model.id),
                    object: "model".to_string(),
                    created: now,
                    owned_by: model.owned_by,
                    capabilities: Some(vec!["decision".to_string()]),
                    is_default: None,
                });
            }
        }

        // Same registry-not-shortcut reasoning as decision above.
        {
            let reg = self.ocr_registry_lock.lock().await;
            for model in reg.list_models() {
                models.push(ModelInfo {
                    id: format!("ocr/{}", model.id),
                    object: "model".to_string(),
                    created: now,
                    owned_by: model.owned_by,
                    capabilities: Some(vec!["ocr".to_string()]),
                    is_default: None,
                });
            }
        }

        // Same registry-not-shortcut reasoning as decision above. Vision
        // models were missing from `/v1/models` entirely — a client could
        // not discover which detection models the server can serve.
        {
            let reg = self.vision_registry_lock.lock().await;
            for model in reg.list_models() {
                models.push(ModelInfo {
                    id: format!("vision/{}", model.id),
                    object: "model".to_string(),
                    created: now,
                    owned_by: model.owned_by,
                    capabilities: Some(vec!["vision".to_string()]),
                    is_default: None,
                });
            }
        }

        // Chronos2 forecasters — same reasoning as decision above.
        {
            let reg = self.chronos2_registry_lock.lock().await;
            for model in reg.list_models() {
                models.push(ModelInfo {
                    id: format!("chronos2/{}", model.id),
                    object: "model".to_string(),
                    created: now,
                    owned_by: model.owned_by,
                    capabilities: Some(vec!["forecast".to_string()]),
                    is_default: None,
                });
            }
        }

        // ⚠️ **VAD 那一档**（2026-12-07）—— 它**没有快捷字段**（不像 tts/asr
        // 有 `self.tts`／`self.asr`）⇒ ⇒ 只能从注册表列 ⇒ ⇒ 不列就是
        // 「注册上了、/v1/info 里看不见」（与 vision/chronos2 补这一格的
        // 同一个理由）。
        {
            let reg = self.vad_registry_lock.lock().await;
            for model in reg.list_registered() {
                models.push(ModelInfo {
                    id: format!("{}/{model}", crate::vad::VadRuntimeRegistry::model_id_prefix()),
                    object: "model".to_string(),
                    created: now,
                    owned_by: "neuron".to_string(),
                    capabilities: Some(vec!["vad".to_string()]),
                    is_default: None,
                });
            }
        }

        // ⚠️ **KWS 那一档**（2026-12-23）—— 与 VAD 同形：没有快捷字段 ⇒ ⇒
        // 只能从注册表列 ⇒ ⇒ 不列就是「注册上了、/v1/info 里看不见」。
        {
            let reg = self.kws_registry_lock.lock().await;
            for model in reg.list_registered() {
                models.push(ModelInfo {
                    id: format!(
                        "{}/{model}",
                        crate::kws::KwsRuntimeRegistry::model_id_prefix()
                    ),
                    object: "model".to_string(),
                    created: now,
                    owned_by: "neuron".to_string(),
                    capabilities: Some(vec!["kws".to_string()]),
                    is_default: None,
                });
            }
        }

        // Image generation: registered model ids from the registry
        // (the shortcut is a lazy handle that would need 27 GB of
        // weights to answer a listing).
        {
            let reg = self.imagegen_registry_lock.lock().await;
            for model in reg.list_registered() {
                models.push(ModelInfo {
                    id: format!("imagegen/{model}"),
                    object: "model".to_string(),
                    created: now,
                    owned_by: "neuron".to_string(),
                    capabilities: Some(vec!["image_generation".to_string()]),
                    is_default: None,
                });
            }
        }

        // Music: registered model ids from the registry. 音乐这一档的
        // 「默认」**取注册表那一份 default_id**（唯一真源 ⇒ 目录面与
        // 运行时面读的是同一格 ⇒ 不会出现「目录说默认是 A、运行时打的是 B」）。
        {
            let reg = self.music_registry_lock.lock().await;
            let default_id = reg.default_id();
            for model in reg.list_registered() {
                let is_default = default_id.as_deref() == Some(model.as_str());
                models.push(ModelInfo {
                    id: format!("music/{model}"),
                    object: "model".to_string(),
                    created: now,
                    owned_by: "neuron".to_string(),
                    capabilities: Some(vec!["music_generation".to_string()]),
                    is_default: if is_default { Some(true) } else { None },
                });
            }
        }

        models
    }

    /// **引擎名这台大脑认不得时的那句可读理由**（2026-12-22 刀）——
    ///
    /// ⚠️ **500 改 400 是这一刀的核心**：500 的语义是「服务器自己坏了」，
    /// 而「这台大脑没编那条腿」是**事实错误**（客户端递错引擎／这台大脑
    /// 少一条腿）⇒ ⇒ 不是服务器坏了 ⇒ ⇒ 不该让服务器背这个锅。
    ///
    /// ⚠️ **三种错要分得开**（分不开就是「失败长得像成功」的近亲）：
    ///   ❶ 这个引擎名存在、这台大脑也认它，但**没编那条腿** ⇒ ⇒ 点名那条腿；
    ///   ❷ 这个能力槽**压根不认**这个引擎名 ⇒ ⇒ 直说，并列出这槽认谁；
    ///   ❸ 别的解析失败 ⇒ ⇒ 原样带出去（不许吞）。
    fn engine_error(capability: &str, engine: &str, err: String) -> crate::llm::NeuronError {
        use crate::capabilities::catalog as cat;
        let msg = if engine.trim() == "unavailable" {
            // ⚠️ **目录面广告的就是 "unavailable"** ⇒ ⇒ 客户端照着递来时
            // 说的是「这一枚要的那条腿这台大脑没有」⇒ ⇒ 直说，不装懂。
            format!(
                "这一枚 {capability} 要的那条腿这台大脑没编 ⇒ ⇒ 这一枚 {capability} 服务不了（目录面标的是 unavailable）"
            )
        } else if cat::capability_accepts(capability, engine) {
            let leg = cat::leg_name(engine);
            if !leg.is_empty() && !cat::feature_on(leg) {
                format!(
                    "这台大脑没编 {leg} 那条腿 ⇒ ⇒ 这一枚 {capability} 服务不了（引擎 {engine}）"
                )
            } else {
                format!("引擎 {engine} 解析失败：{err}")
            }
        } else {
            let known = cat::CAPABILITY_ENGINE_NAMES
                .iter()
                .find(|(cap, _)| *cap == capability)
                .map(|(_, names)| names.join(" / "))
                .unwrap_or_default();
            format!("这个能力槽不认引擎 {engine}（{capability} 那条槽只认：{known}）")
        };
        crate::llm::NeuronError::invalid_input(msg)
    }

    pub async fn register_model(
        &self,
        capability: &str,
        model_id: String,
        engine: String,
        device: DeviceSelection,
        required_memory_bytes: u64,
    ) -> Result<(), crate::llm::NeuronError> {
        match capability {
            "llm" => {
                let reg = self.llm_registry_lock.lock().await;
                let impl_id =
                    LlmImpl::parse(&engine).map_err(|e| Self::engine_error("llm", &engine, e))?;
                reg.register(
                    model_id,
                    impl_id,
                    device,
                    crate::accel::requested_dtype().unwrap_or(crate::accel::DTypeChoice::F32),
                    required_memory_bytes,
                )?;
            }
            "tts" => {
                let reg = self.tts_registry_lock.lock().await;
                let impl_id = crate::tts::TtsImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("tts", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            "asr" => {
                let reg = self.asr_registry_lock.lock().await;
                let impl_id = crate::asr::AsrImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("asr", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            "rerank" => {
                let reg = self.rerank_registry_lock.lock().await;
                let impl_id = crate::rerank::RerankImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("rerank", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            "embedding" => {
                let reg = self.embedding_registry_lock.lock().await;
                let impl_id = crate::embedding::EmbeddingImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("embedding", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            "vision" => {
                let reg = self.vision_registry_lock.lock().await;
                let impl_id = crate::vision::VisionImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("vision", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            "ocr" => {
                let reg = self.ocr_registry_lock.lock().await;
                let impl_id = crate::ocr::OcrImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("ocr", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            "chronos2" => {
                let reg = self.chronos2_registry_lock.lock().await;
                reg.register(model_id, device, required_memory_bytes)?;
            }
            "decision" => {
                #[cfg(feature = "tract")]
                {
                    let reg = self.decision_registry_lock.lock().await;
                    let impl_id = crate::decision::DecisionImpl::parse(&engine)
                        .map_err(|e| Self::engine_error("decision", &engine, e))?;
                    let model_path = crate::decision::tract_session::resolve_model_dir(&model_id)
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    reg.register(model_id, impl_id, device, required_memory_bytes, model_path)?;
                }
                #[cfg(not(feature = "tract"))]
                {
                    let _ = (model_id, engine, device, required_memory_bytes);
                    return Err(crate::llm::NeuronError::new(
                        "Decision registration requires the `tract` feature",
                    ));
                }
            }
            "imagegen" => {
                let reg = self.imagegen_registry_lock.lock().await;
                let impl_id = crate::imagegen::ImageGenImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("imagegen", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            // ⚠️ **VAD 那一档**（2026-12-07）—— 与其它腿同形：解析引擎 ⇒ 登记。
            "vad" => {
                let reg = self.vad_registry_lock.lock().await;
                let impl_id = crate::vad::VadImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("vad", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            // ⚠️ **KWS 那一档**（2026-12-23）—— 与 VAD 同形：解析引擎 ⇒ 登记。
            "kws" => {
                let reg = self.kws_registry_lock.lock().await;
                let impl_id = crate::kws::KwsImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("kws", &engine, e))?;
                reg.register(model_id, impl_id, device, required_memory_bytes)?;
            }
            // ⚠️ 音乐这一档：注册时可**顺便**把它标成全局默认。
            // NEURON_MUSIC_DEFAULT_MODEL **只作注册时的初值**（不是运行时真源）
            // ⇒ 真源永远是注册表那一格。
            "music" => {
                let reg = self.music_registry_lock.lock().await;
                let impl_id = crate::music::MusicImpl::parse(&engine)
                    .map_err(|e| Self::engine_error("music", &engine, e))?;
                let as_default = std::env::var("NEURON_MUSIC_DEFAULT_MODEL")
                    .map(|v| v.trim() == model_id.trim())
                    .unwrap_or(false);
                reg.register(model_id, impl_id, device, required_memory_bytes, as_default)?;
            }
            _ => {
                // ⚠️ **族词表的唯一真源**（2026-12-17）—— 这句话里那份名单
                // 曾经是**手写的** ⇒ ⇒ 与本仓的枚举漂开 ⇒ ⇒ 脑侧也照抄了
                // 一份漂开的 ⇒ ⇒ 整整一族在脑侧被 400 挡在门外 ⇒ ⇒ 现在改成
                // 引用同一份 ⇒ ⇒ 本仓加族 ⇒ 这句话自己会说真话。
                // ⚠️ **客户端递错能力名也是事实错误，不是服务器坏了**
                // ⇒ ⇒ 400（2026-12-22 刀；以前这里是 500）。
                return Err(crate::llm::NeuronError::invalid_input(format!(
                    "Unknown capability: {}. Valid: {}",
                    capability,
                    crate::models::registry::REGISTERABLE_CAPABILITIES.join(", ")
                )));
            }
        }
        Ok(())
    }
}

/// [`crate::scheduler::ModelUnload`] handle over both LLM
/// registries: the legacy `LlmRuntimeRegistry` weight cache and the
/// canonical `EngineRegistry` (mage-vl and future native engines
/// register there). Evicting through both guarantees the weights are
/// no longer reachable after the scheduler drops its reference.
struct LlmUnloadHandle {
    registry: Arc<LlmRuntimeRegistry>,
    engines: Arc<crate::engine::registry::EngineRegistry<dyn crate::engine::AnyCapabilityEngine>>,
}

impl crate::scheduler::ModelUnload for LlmUnloadHandle {
    fn unload(&self, model_id: &str) -> usize {
        let legacy = self.registry.unload(model_id);
        let canonical = usize::from(self.engines.unregister(model_id));
        legacy + canonical
    }
}

/// **主动释放**（运行时契约 · 第一件）—— 把某个（槽 × 模型）的权重**当场**放掉。
///
/// ⚠️ **放不掉就说放不掉** —— 模型正在被用（调度器那边还留着租约）⇒ ⇒
/// 返回 `Err`，**不许**假装释放成功 ⇒ ⇒ 读数面上「释放前后的差」也不会被记。
impl crate::runtime_contract::residency::SlotReleaser for ServerState {
    fn release(&self, slot: &str, model_id: &str) -> Result<usize, String> {
        match slot {
            crate::runtime_contract::residency::SLOT_LLM => {
                let mut released = 0usize;
                // 调度器那一档：把 resident 记账也一起清掉（它才是「权重归谁管」的真相）。
                if self.llm_scheduler.enabled() {
                    match self.llm_scheduler.force_evict(model_id) {
                        Ok(true) => released += 1,
                        // 不在调度器的 resident 表里（legacy 路径加载的）⇒ ⇒ 走下面的缓存。
                        Ok(false) => {}
                        // ⚠️ **正在被用** ⇒ ⇒ 放不掉（客户端该重试，不该报 bug）。
                        Err(msg) => return Err(msg),
                    }
                }
                // 权重缓存（legacy 路径）＋ canonical 引擎注册表。
                released += self.llm_registry.unload(model_id);
                released += usize::from(self.engines.llm.unregister(model_id));
                Ok(released)
            }
            other => Err(format!(
                "slot '{other}' has no active-release path (today only the llm slot does)"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NeuronConfig;

    /// ⚠️ **引擎名认不得 ⇒ ⇒ 400，不许 500**（2026-12-22 刀）—— 500 的语义是
    /// 「服务器自己坏了」，而「客户端递错引擎」／「这台大脑没编那条腿」都是
    /// **事实错误** ⇒ ⇒ 不是服务器坏了。
    #[test]
    fn engine_errors_are_client_errors_not_server_errors() {
        let unknown = ServerState::engine_error(
            "asr",
            "no-such-engine",
            "unknown AsrImpl: no-such-engine".into(),
        );
        assert_eq!(unknown.error_type, "invalid_request_error");
        assert!(unknown.message.contains("no-such-engine"));

        let leg_off =
            ServerState::engine_error("asr", "llamacpp", "unknown AsrImpl: llamacpp".into());
        assert_eq!(leg_off.error_type, "invalid_request_error");
        // 「这台大脑没编那条腿」与「压根不认这个名字」要分得开。
        assert!(
            leg_off.message.contains("llamacpp") || leg_off.message.contains("unavailable"),
            "{}",
            leg_off.message
        );
    }

    /// Drive the `NEURON_LLM_RUNTIME=mage_vl` registration branch.
    /// The shards aren't on disk in CI by default, so this test
    /// only checks the *registration path* fires (engine_impl =
    /// "mage_vl", model_id = "microsoft/Mage-VL") rather than
    /// running a real forward. The full forward path is covered
    /// by the gated integration test in `mage_vl::runtime`.
    #[test]
    #[serial_test::serial]
    #[cfg(feature = "candle")]
    fn mage_vl_runtime_registers_under_mage_vl_env_var() {
        // Snapshot and restore so the test doesn't leak into other
        // tests in the same process.
        let prev = crate::config::env_var("LLM_RUNTIME");
        let prev_shard = crate::config::env_var("MAGE_VL_SHARD_DIR");
        // Point at a path that doesn't have shards so the runtime
        // path is exercised but the actual model load (and its
        // ~3.5GB cost) is skipped. The shard-existence check only
        // logs a warning — it doesn't fail the build.
        //
        // Safety: `set_var`/`remove_var` are single-threaded here —
        // the test harness runs this test on its own thread and
        // nothing else reads the environment while the ServerState
        // constructor runs inside the same thread.
        unsafe {
            std::env::set_var("NEURON_LLM_RUNTIME", "mage_vl");
            std::env::set_var("NEURON_MAGE_VL_SHARD_DIR", "/tmp/no-such-mage-vl-shards");
        }

        let state = ServerState::new(NeuronConfig::default());
        // Restore envs before assertions to keep the test idempotent.
        unsafe {
            if let Some(v) = prev {
                std::env::set_var("NEURON_LLM_RUNTIME", v);
            } else {
                std::env::remove_var("NEURON_LLM_RUNTIME");
            }
            if let Some(v) = prev_shard {
                std::env::set_var("NEURON_MAGE_VL_SHARD_DIR", v);
            } else {
                std::env::remove_var("NEURON_MAGE_VL_SHARD_DIR");
            }
        }

        let engine = state
            .engines
            .lookup(crate::capabilities::Capability::Llm, "microsoft/Mage-VL")
            .expect("mage-vl engine should be registered");
        assert_eq!(engine.name(), "mage_vl");
        // Default should also be the mage-vl runtime since it was
        // the only thing the env-var branch registered.
        let default = state
            .engines
            .lookup_default(crate::capabilities::Capability::Llm)
            .expect("default engine should be set");
        assert_eq!(default.name(), "mage_vl");
    }

    // ---- memory_fit_for（目录判读 ↔ 运行时同一把尺）----------------------

    /// **TTS 臂**：voxcpm2 的 required 必须是规格表那一个数（10 GB），
    /// budget 必须来自 TTS 注册表**自己那份账本**（与 register/加载同一把尺
    /// —— 不是另一个数）。
    #[test]
    #[cfg(feature = "voxcpm")]
    fn test_memory_fit_tts_arm_uses_the_family_spec_and_the_registry_ledger() {
        let state = ServerState::new(NeuronConfig::default());
        let fit = state
            .memory_fit_for("tts/voxcpm2", &["tts".to_string()])
            .expect("voxcpm2 是可判家族 ⇒ Some");
        assert_eq!(fit.required_bytes, 10_000_000_000);
        assert_eq!(
            fit.budget_bytes,
            state.tts_registry.available_cpu_bytes(),
            "budget 必须来自 TTS 注册表那份账本（运行时真拒的同一个数）"
        );
        assert_eq!(fit.fits, fit.required_bytes <= fit.budget_bytes);
    }

    /// **不判的两格**：不认识的家族 ⇒ None；没有判读的档（rerank）⇒ None
    /// —— 「不判」≠「判成装得下」⇒ ⇒ 消费方对 None 不许置灰。
    #[test]
    fn test_memory_fit_returns_none_where_there_is_no_judgment() {
        let state = ServerState::new(NeuronConfig::default());
        assert!(state.memory_fit_for("tts/no-such-family", &["tts".to_string()]).is_none());
        assert!(
            state
                .memory_fit_for("rerank/cohere-rerank", &["rerank".to_string()])
                .is_none(),
            "rerank 档没有家族规格表 ⇒ 不判"
        );
    }

    /// **LLM 臂**：required/budget 必须与调度器**同一个数**；一个天文数字
    /// 参数量的 id（900B）在任何机器上都判「装不下」（判读自身的假案钉死，
    /// 不靠机器内存）。
    #[test]
    fn test_memory_fit_llm_arm_matches_the_scheduler_ruler() {
        let state = ServerState::new(NeuronConfig::default());
        let fit = state
            .memory_fit_for("llm/foo-900b", &["llm".to_string()])
            .expect("llm 档有判读 ⇒ Some");
        assert_eq!(
            fit.required_bytes,
            state.llm_scheduler.estimate_for("foo-900b"),
            "required 必须是调度器排队时真用的那个估算"
        );
        assert_eq!(fit.budget_bytes, state.llm_scheduler.budget_bytes());
        assert!(
            !fit.fits,
            "900B 参数量的估算超过任何机器预算 ⇒ fits=false（判读自身的假案）"
        );
    }
}
