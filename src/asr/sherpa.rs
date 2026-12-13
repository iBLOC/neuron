//! sherpa-onnx-backed ASR runtime (official `sherpa-onnx` Rust binding).
//!
//! sherpa-onnx (https://github.com/k2-fsa/sherpa-onnx) is k2-fsa's
//! onnxruntime-hosted speech stack. As of 2026-06 the project publishes
//! its own Rust binding (the community `sherpa-rs` crate is deprecated in
//! favour of it), which is what this runtime wraps. The binding ships
//! prebuilt static libraries downloaded at build time -- no cmake, no C++
//! toolchain -- gated behind the `sherpa` Cargo feature.
//!
//! Supported today: **SenseVoice** offline recognition (zh/en/ja/ko/yue +
//! emotion/event tags + optional ITN), which is also the model family the
//! own-ONNX path in [`super::sensevoice`] targets, so the two engines can
//! run the very same graph for comparison (`benches/asr_speed.rs`).
//!
//! Model dir layout (`NEURON_ASR_MODEL_PATH`):
//!
//! ```text
//!   model.onnx          or model.int8.onnx (sherpa reads either)
//!   tokens.txt
//! ```
//!
//! Unlike the tract path, sherpa-onnx owns feature extraction, LFR, CMVN
//! and CTC decoding internally -- this runtime only feeds it PCM samples.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use async_trait::async_trait;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

use super::wav::decode_wav;
use super::{AsrRuntime, Transcription};

/// **sherpa-onnx 的执行提供者**（**运行时可切** —— 2026-12-13 那一刀）。
///
/// ⚠ 旧版这里写死 `provider: Some("cpu".to_string())` ⇒ ⇒ 即便装了 sherpa 的
/// CUDA 归档，neuron 仍然会请求 CPU ⇒ ⇒ 装了也白装。
///
/// ⚠ **上游的 `OfflineModelConfig.provider` 是自由字符串**（它被交给
/// onnxruntime 去挂 EP）⇒ ⇒ 本枚举给的是**已知取值集合**：认不出来的值
/// **报错**（不猜）⇒ ⇒ 免得「写错了名字却悄悄跑在 CPU 上」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SherpaProvider {
    Cpu,
    Cuda,
    CoreMl,
    DirectMl,
    OpenVino,
    Qnn,
    Nnapi,
    Vulkan,
    Xnnpack,
}

impl SherpaProvider {
    /// 稳定名（读回面／日志用这一串）。
    pub fn name(self) -> &'static str {
        match self {
            SherpaProvider::Cpu => "cpu",
            SherpaProvider::Cuda => "cuda",
            SherpaProvider::CoreMl => "coreml",
            SherpaProvider::DirectMl => "directml",
            SherpaProvider::OpenVino => "openvino",
            SherpaProvider::Qnn => "qnn",
            SherpaProvider::Nnapi => "nnapi",
            SherpaProvider::Vulkan => "vulkan",
            SherpaProvider::Xnnpack => "xnnpack",
        }
    }

    /// 解析用户写的取值（大小写不敏感）⇒ ⇒ 认不出来就 `None`（**不猜**）。
    pub fn from_env_value(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cpu" => Some(SherpaProvider::Cpu),
            "cuda" => Some(SherpaProvider::Cuda),
            "coreml" | "core-ml" => Some(SherpaProvider::CoreMl),
            "directml" | "dml" => Some(SherpaProvider::DirectMl),
            "openvino" | "ov" => Some(SherpaProvider::OpenVino),
            "qnn" | "htp" => Some(SherpaProvider::Qnn),
            "nnapi" => Some(SherpaProvider::Nnapi),
            "vulkan" => Some(SherpaProvider::Vulkan),
            "xnnpack" => Some(SherpaProvider::Xnnpack),
            _ => None,
        }
    }

    /// 所有已知取值（错误提示用）。
    pub fn known_names() -> &'static [&'static str] {
        &[
            "cpu", "cuda", "coreml", "directml", "openvino", "qnn", "nnapi", "vulkan", "xnnpack",
        ]
    }

    /// 这一档需要的 **sherpa 库 dll**（没有它 ⇒ 这一档不存在）。
    ///
    /// ⚠ 口径已对齐运行物清单 `scripts/neuron-runtime-artifacts.json`（另一笔）：
    /// · CPU 档 ⇒ **不需要**额外的 EP 运行物 ⇒ ⇒ 不查 dll：
    ///   —— 今天的 build 是 **static 链接**（`sherpa-onnx` 默认 feature），
    ///   CPU EP 直接编进 exe；
    ///   —— 用户已定的**路线①（Windows shared /MD）**下，它变成随包的
    ///   `sherpa-onnx-c-api.dll` ⇒ ⇒ 但那一档**照样**不需要「再找一份 EP dll」，
    ///   所以**两种链接模式下都不查**（查了反而会在 static build 上误报不可用）。
    /// · CUDA 档 ⇒ 清单条目 `sherpa-cuda`／`sherpa-cuda13` provides
    ///   **`sherpa-onnx-cuda-c-api.dll`** ⇒ ⇒ **不是**另找一份
    ///   `onnxruntime_providers_cuda.dll`（那份在 ORT 那条腿上）；
    /// · 其余档 ⇒ 清单里**没有**对应条目 ⇒ ⇒ 那一档**当前不可得**。
    pub fn required_runtime(self) -> Option<&'static str> {
        match self {
            // ⚠ CPU 档**不需要**额外的 EP 运行物（static 链接时编进 exe；shared 路线时随包）⇒ ⇒ 不查。
            SherpaProvider::Cpu | SherpaProvider::Xnnpack | SherpaProvider::Nnapi => None,
            SherpaProvider::Cuda => Some("sherpa-onnx-cuda-c-api.dll"),
            // ⚠ 下面几条的 dll 名**未核**（上游是否发布该变体未查）⇒ ⇒
            //   清单里也没有 ⇒ ⇒ 那一档**当前不可得**。
            SherpaProvider::DirectMl => Some("sherpa-onnx-directml-c-api.dll"),
            SherpaProvider::OpenVino => Some("sherpa-onnx-openvino-c-api.dll"),
            SherpaProvider::Qnn => Some("sherpa-onnx-qnn-c-api.dll"),
            SherpaProvider::Vulkan => Some("sherpa-onnx-vulkan-c-api.dll"),
            SherpaProvider::CoreMl => Some("libsherpa-onnx-coreml-c-api.dylib"),
        }
    }

    /// **运行物清单里的条目 id**（空 ⇒ 清单里**没有**这一档的运行物）。
    ///
    /// ⚠ 清单今天只有 `sherpa-cpu`（随包）／`sherpa-cuda`／`sherpa-cuda13`
    ///   （按需下载）三条 ⇒ ⇒ 其余档**不可得**（不是「本机没装」）。
    pub fn runtime_artifact_ids(self) -> &'static [&'static str] {
        match self {
            SherpaProvider::Cpu => &["sherpa-cpu"],
            SherpaProvider::Cuda => &["sherpa-cuda", "sherpa-cuda13"],
            _ => &[],
        }
    }

    /// 运行物落盘位置（相对运行物缓存根）—— 与清单的 install_path 一致。
    pub fn runtime_install_paths(self) -> &'static [&'static str] {
        match self {
            SherpaProvider::Cpu => &["sherpa/cpu/lib"],
            SherpaProvider::Cuda => &["sherpa/cuda/lib", "sherpa/cuda13/lib"],
            _ => &[],
        }
    }

    /// 这一档对应 neuron 的**设备档**（读回面用）。
    pub fn device(self) -> crate::config::DeviceSelection {
        use crate::config::DeviceSelection;
        match self {
            SherpaProvider::Cpu | SherpaProvider::Xnnpack => DeviceSelection::Cpu,
            SherpaProvider::Cuda => DeviceSelection::Nvidia,
            SherpaProvider::CoreMl => DeviceSelection::Apple,
            SherpaProvider::DirectMl => DeviceSelection::DirectMl,
            SherpaProvider::OpenVino => DeviceSelection::OpenVino,
            SherpaProvider::Qnn => DeviceSelection::Qnn,
            SherpaProvider::Nnapi => DeviceSelection::Nnapi,
            SherpaProvider::Vulkan => DeviceSelection::Vulkan,
        }
    }
}

/// 一档 EP 在这台机器上**能不能**用 —— **三态**（探不到 ≠ 没有）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderSupport {
    /// 可用。
    Available,
    /// **不可用**（原因原文）—— 缺运行物／平台不对。
    Unavailable(String),
    /// **探不到**（≠ 不可用）。
    Undetectable(String),
}

/// 这一档在这台机器上能不能用。
pub fn provider_support(provider: SherpaProvider) -> ProviderSupport {
    match provider {
        SherpaProvider::Cpu => ProviderSupport::Available,
        SherpaProvider::CoreMl => {
            if cfg!(target_os = "macos") {
                ProviderSupport::Available
            } else {
                ProviderSupport::Unavailable("CoreML 只在 macOS 上有".to_string())
            }
        }
        SherpaProvider::Nnapi => {
            if cfg!(target_os = "android") {
                ProviderSupport::Available
            } else {
                ProviderSupport::Unavailable("NNAPI 只在 Android 上有".to_string())
            }
        }
        SherpaProvider::Xnnpack => {
            if cfg!(any(
                target_os = "linux",
                target_os = "android",
                target_os = "macos"
            )) {
                ProviderSupport::Available
            } else {
                ProviderSupport::Unavailable(
                    "XNNPACK 只在 Linux／Android／macOS 的 onnxruntime 构建里有".to_string(),
                )
            }
        }
        other => {
            let Some(dll) = other.required_runtime() else {
                return ProviderSupport::Available;
            };
            if find_runtime(dll, other).is_some() {
                return ProviderSupport::Available;
            }
            let ids = other.runtime_artifact_ids();
            if ids.is_empty() {
                // ⚠ 清单里**没有**这一档 ⇒ ⇒ 「不可得」≠「没装」。
                ProviderSupport::Unavailable(format!(
                    "{} 档要 sherpa 运行物 `{dll}` ⇒ ⇒ 本机**没找到**它；且**运行物清单里没有**这一档的条目（清单只有 sherpa-cpu／sherpa-cuda／sherpa-cuda13）⇒ ⇒ 这一档**当前不可得**（不是回落；上游是否发布该变体**未核**）",
                    other.name()
                ))
            } else {
                ProviderSupport::Unavailable(format!(
                    "{} 档要 sherpa 运行物 `{dll}` ⇒ ⇒ 本机**没找到**它 ⇒ ⇒ 这一档**不可用**（不是回落）；装它走运行物清单的 `{}` 条目（首次启用时按需下载并缓存）",
                    other.name(),
                    ids.join("／")
                ))
            }
        }
    }
}

/// 在 `PATH`、sherpa 的库目录、**运行物缓存**里找那个 sherpa 运行物。
fn find_runtime(dll: &str, provider: SherpaProvider) -> Option<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(path) = std::env::var("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    if let Ok(raw) = std::env::var("SHERPA_ONNX_LIB_DIR") {
        dirs.push(std::path::PathBuf::from(raw));
    }
    // ⚠ 运行物缓存（运行物那笔的 runtime_artifacts 模块落盘的地方）—— **路径
    //   口径对齐**，但不依赖那个模块（那一笔还没合进来 ⇒ ⇒ 本刀自己找）。
    for rel in provider.runtime_install_paths() {
        for root in runtime_cache_roots() {
            dirs.push(root.join(rel));
        }
    }
    for dir in dirs {
        let cand = dir.join(dll);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

/// 运行物缓存根（与运行物那笔的 `cache.rs` 同一口径）。
fn runtime_cache_roots() -> Vec<std::path::PathBuf> {
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(raw) = std::env::var("NEURON_RUNTIME_ARTIFACTS_DIR") {
        roots.push(std::path::PathBuf::from(raw));
    }
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            roots.push(
                std::path::PathBuf::from(local)
                    .join("ShadowDesktop")
                    .join("runtimes"),
            );
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            roots.push(
                std::path::PathBuf::from(xdg)
                    .join("neuron")
                    .join("runtimes"),
            );
        } else if let Ok(home) = std::env::var("HOME") {
            roots.push(
                std::path::PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("neuron")
                    .join("runtimes"),
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            roots.push(
                std::path::PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("neuron")
                    .join("runtimes"),
            );
        }
    }
    roots
}

/// 这一档的**设备类**（核显 GPU 档 vs NPU 档要分得开）。
///
/// ⚠ GPU 那一档的「核显还是独显」是**机器事实** ⇒ ⇒ 问探测面（它读 DXGI／
/// sysfs）⇒ ⇒ 不是猜出来的。
pub fn provider_device_class(provider: SherpaProvider) -> crate::accel::DeviceClass {
    use crate::accel::DeviceClass;
    match provider {
        SherpaProvider::Cpu | SherpaProvider::Xnnpack => DeviceClass::Cpu,
        SherpaProvider::Qnn | SherpaProvider::Nnapi => DeviceClass::Npu,
        SherpaProvider::Cuda => DeviceClass::DiscreteGpu,
        SherpaProvider::CoreMl => DeviceClass::IntegratedGpu,
        SherpaProvider::DirectMl | SherpaProvider::OpenVino | SherpaProvider::Vulkan => {
            crate::accel::MachineProbe::cached().device_class()
        }
    }
}

/// 用户显式要的 sherpa provider（`NEURON_ASR_SHERPA_PROVIDER`）。
///
/// ⚠ **默认仍是 cpu** ⇒ ⇒ 不设这个变量时行为与旧版**逐字一致**。
///
/// ⚠ **测试 pin 优先**（`NEURON_TEST_ACCEL=sherpa-provider=cuda`）—— 与既有
/// 那些旋钮同一口径。
pub fn requested_provider() -> Option<SherpaProvider> {
    if let Some(raw) = crate::config::test_accel_pin("sherpa-provider") {
        return SherpaProvider::from_env_value(&raw);
    }
    match crate::config::env_var("ASR_SHERPA_PROVIDER") {
        Some(raw) => SherpaProvider::from_env_value(&raw),
        None => None,
    }
}

pub struct SherpaAsrRuntime {
    recognizer: Mutex<Option<sherpa_onnx::OfflineRecognizer>>,
    num_threads: i32,
    /// **实际生效的** provider（可能与请求的那一档不同 —— 运行期回落过）。
    provider: SherpaProvider,
}

impl SherpaAsrRuntime {
    pub fn new() -> Self {
        Self {
            recognizer: Mutex::new(None),
            num_threads: num_threads_from_env(),
            provider: SherpaProvider::Cpu,
        }
    }

    /// Build the recognizer from an already-resolved model directory.
    /// Sync so the benchmark can construct the concrete type (the
    /// trait's `load` hides it behind `Box<dyn AsrRuntime>`).
    pub fn from_dir(dir: &Path) -> Result<Self, NeuronError> {
        let onnx = if let Ok(name) = std::env::var("NEURON_ASR_ONNX_FILE") {
            dir.join(name)
        } else {
            ["model.onnx", "model.int8.onnx"]
                .iter()
                .map(|n| dir.join(n))
                .find(|p| p.is_file())
                .ok_or_else(|| {
                    NeuronError::invalid_input(format!(
                        "no model.onnx / model.int8.onnx in {}",
                        dir.display()
                    ))
                })?
        };
        let tokens = dir.join("tokens.txt");
        if !tokens.is_file() {
            return Err(NeuronError::invalid_input(format!(
                "tokens.txt not found in {}",
                dir.display()
            )));
        }

        // ---- provider（**运行时可切**）----
        //
        // ⚠ 默认仍是 cpu ⇒ ⇒ 不设 `NEURON_ASR_SHERPA_PROVIDER` 时行为与旧版
        // **逐字一致**。
        let requested = requested_provider().unwrap_or(SherpaProvider::Cpu);
        // ① 预检：这一档在这台机器上能不能用。
        //
        // ⚠ **缺 EP 运行物 ⇒ 响亮说清楚**（这是「本档不可用」的出路）⇒ ⇒
        // **不许偷偷换成 CPU**（偷偷换＝用户以为是 CUDA、实际跑在 CPU 上＝
        // 失败长得像成功）。
        match provider_support(requested) {
            ProviderSupport::Available => {}
            ProviderSupport::Unavailable(why) => {
                return Err(NeuronError::not_implemented(format!(
                    "sherpa provider `{}` 不可用：{why}（要换档请设 NEURON_ASR_SHERPA_PROVIDER=cpu）",
                    requested.name()
                )));
            }
            ProviderSupport::Undetectable(why) => {
                tracing::warn!(
                    provider = requested.name(),
                    "sherpa provider 的可用性探不到（{why}）⇒ ⇒ 不据此偷偷换档"
                );
            }
        }

        let make_config = |provider: SherpaProvider| sherpa_onnx::OfflineRecognizerConfig {
            model_config: sherpa_onnx::OfflineModelConfig {
                sense_voice: sherpa_onnx::OfflineSenseVoiceModelConfig {
                    model: Some(onnx.to_string_lossy().into_owned()),
                    language: Some("auto".to_string()),
                    use_itn: true,
                },
                tokens: Some(tokens.to_string_lossy().into_owned()),
                num_threads: num_threads_from_env(),
                provider: Some(provider.name().to_string()),
                debug: false,
                ..Default::default()
            },
            ..Default::default()
        };

        // ② 建会话。
        //
        // ⚠ **运行期回落**（回落链的第 ② 类）：EP 初始化失败 ⇒ ⇒ **降一档**
        // （cpu）＋ **失败原因原文** ⇒ ⇒ 原因进日志 ＋ 进「生效档」自报面。
        let (recognizer, effective, fallback_note) = match sherpa_onnx::OfflineRecognizer::create(
            &make_config(requested),
        ) {
            Some(r) => (r, requested, None),
            None if requested != SherpaProvider::Cpu => {
                let why = format!(
                    "sherpa_onnx::OfflineRecognizer::create returned null with provider `{}` \
                     （这一档的 EP 运行物多半没装或不可用）",
                    requested.name()
                );
                tracing::warn!(provider = requested.name(), "{why} ⇒ ⇒ 降一档（cpu）");
                let r = sherpa_onnx::OfflineRecognizer::create(&make_config(SherpaProvider::Cpu))
                    .ok_or_else(|| {
                        NeuronError::not_implemented(format!(
                            "sherpa_onnx::OfflineRecognizer::create returned null -- check the model files \
                             in {}",
                            dir.display()
                        ))
                    })?;
                (r, SherpaProvider::Cpu, Some(why))
            }
            None => {
                return Err(NeuronError::not_implemented(format!(
                    "sherpa_onnx::OfflineRecognizer::create returned null -- check the model files \
                     in {}",
                    dir.display()
                )));
            }
        };

        // ③ **自报生效档**（请求档 vs 生效档分两栏 ⇒ 读回面能对账）。
        crate::accel::report_effective_accel(crate::accel::EffectiveAccel {
            slot: "asr".to_string(),
            engine: "sherpa".to_string(),
            provider: Some(effective.name().to_string()),
            device: Some(effective.device()),
            device_class: provider_device_class(effective),
            note: fallback_note,
        });

        Ok(Self {
            recognizer: Mutex::new(Some(recognizer)),
            num_threads: num_threads_from_env(),
            provider: effective,
        })
    }

    /// 按**给定的根**解析模型目录（显式 `NEURON_ASR_MODEL_PATH` 仍然优先）。
    ///
    /// ⚠️ **根从哪儿来**（刀 16 续同源，2026-11-26）：**注册面／下载面**走
    /// `config.model_dirs`（宿主交进来的那份），**加载面**必须读**同一份**
    /// ⇒ ⇒ 否则嵌脑形态里宿主给的目录只被用来下载 ⇒ ⇒ 加载时却去别处找
    /// ⇒ ⇒ **引擎注册上了、权重找不到** ⇒ ⇒ 与 candle／tract 两条腿**同一
    /// 口径**（**三条腿不许各说各话**）。
    fn resolve_model_path_in(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
        let path = match crate::asr::resolve_asr_model_dir_with_override_in(roots, model) {
            Ok(p) => p,
            Err(why) => {
                return Err(format!(
                    "SherpaAsrRuntime: {why}; set NEURON_ASR_MODEL_PATH to a directory containing model.onnx (or model.int8.onnx) + tokens.txt for SenseVoice model '{model}' (sherpa-onnx-sense-voice-zh-en-ja-ko-yue releases)"
                ));
            }
        };
        // NEURON_ASR_ONNX_FILE forces one graph (same knob the tract path
        // reads) so both engines can be pinned to the same export.
        let onnx = if let Ok(name) = std::env::var("NEURON_ASR_ONNX_FILE") {
            let p = path.join(&name);
            if !p.is_file() {
                return Err(format!(
                    "NEURON_ASR_ONNX_FILE={name} but {} does not exist",
                    p.display()
                ));
            }
            Some(p)
        } else {
            ["model.onnx", "model.int8.onnx"]
                .iter()
                .map(|n| path.join(n))
                .find(|p| p.is_file())
        };
        if onnx.is_none() {
            return Err(format!(
                "no model.onnx / model.int8.onnx in {}",
                path.display()
            ));
        }
        if !path.join("tokens.txt").is_file() {
            return Err(format!("tokens.txt not found in {}", path.display()));
        }
        Ok(path)
    }

    /// 按**进程级真相源**（`NeuronConfig::model_roots()`）解析模型目录。
    fn resolve_model_path(model: &str) -> Result<PathBuf, String> {
        let roots = crate::asr::asr_model_roots();
        Self::resolve_model_path_in(model, &roots)
    }
}

impl SherpaAsrRuntime {
    /// **实际生效的** provider（可能与请求的那一档不同 —— 运行期回落过）。
    pub fn provider(&self) -> SherpaProvider {
        self.provider
    }
}

impl Default for SherpaAsrRuntime {
    fn default() -> Self {
        Self::new()
    }
}

fn num_threads_from_env() -> i32 {
    crate::config::env_var_result("ASR_SHERPA_NUM_THREADS")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(2)
}

fn resolve_language(lang: Option<&str>) -> String {
    match lang.map(str::trim).filter(|s| !s.is_empty()) {
        Some(l) => l.to_string(),
        None => "auto".to_string(),
    }
}

#[async_trait]
impl AsrRuntime for SherpaAsrRuntime {
    async fn load(model: &str, _device: &DeviceSelection) -> ChatResult<Box<dyn AsrRuntime>>
    where
        Self: Sized,
    {
        let path = Self::resolve_model_path(model).map_err(NeuronError::not_implemented)?;
        let runtime = Self::from_dir(&path)?;
        Ok(Box::new(runtime))
    }

    /// ⚠️ **把【注册面用的那份根】递进来**（刀 16 续同源）—— 注册刚在
    /// `config.model_dirs` 里找到这份权重 ⇒ ⇒ 加载就必须读**同一份** ⇒ ⇒
    /// 否则「引擎注册上了、权重找不到」。
    async fn load_with_roots(
        model: &str,
        _device: &DeviceSelection,
        roots: &[std::path::PathBuf],
    ) -> ChatResult<Box<dyn AsrRuntime>>
    where
        Self: Sized,
    {
        let path =
            Self::resolve_model_path_in(model, roots).map_err(NeuronError::not_implemented)?;
        let runtime = Self::from_dir(&path)?;
        Ok(Box::new(runtime))
    }

    async fn transcribe(&self, audio: &[u8], lang: Option<&str>) -> ChatResult<Transcription> {
        if audio.is_empty() {
            return Err(NeuronError::invalid_input("empty audio"));
        }
        let looks_like_wav =
            audio.len() >= 12 && &audio[0..4] == b"RIFF" && &audio[8..12] == b"WAVE";
        if !looks_like_wav {
            return Err(NeuronError::invalid_input(
                "audio does not look like WAV (missing RIFF/WAVE header)",
            ));
        }

        // Loaded-state check first: an unconfigured runtime must surface
        // `not_initialized`, not a WAV-parsing error (whisper does the same).
        let mut guard = self.recognizer.lock().unwrap();
        if guard.is_none() {
            return Err(NeuronError::not_initialized(
                "SherpaAsrRuntime not loaded. Call load() first or check that \
                 NEURON_ASR_RUNTIME=sherpa and NEURON_ASR_MODEL_PATH is valid."
                    .to_string(),
            ));
        }

        let (samples, sample_rate) = decode_wav(audio)
            .map_err(|e| NeuronError::invalid_input(format!("WAV decode: {e}")))?;

        // The decode section is fully synchronous, so the std::sync guard
        // is never held across an await point.
        let recognizer = guard.as_ref().expect("checked Some above");
        let stream = recognizer.create_stream();
        stream.accept_waveform(sample_rate as i32, &samples);
        recognizer.decode(&stream);
        let result = stream.get_result().ok_or_else(|| {
            NeuronError::invalid_input("sherpa-onnx returned no recognition result")
        })?;

        Ok(Transcription {
            text: result.text,
            language: Some(resolve_language(lang)),
            duration_secs: Some(samples.len() as f32 / sample_rate as f32),
        })
    }

    fn name(&self) -> &str {
        "sherpa"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 判据（P0）：provider 运行时可切 —— 已知取值集合 ＋ 认不出就拒。
    ///
    /// ⚠ 上游的 OfflineModelConfig.provider 是自由字符串 ⇒ ⇒ 本枚举给的是
    ///   已知取值集合；认不出来的值报错（不猜）⇒ ⇒ 免得「写错了名字却悄悄
    ///   跑在 CPU 上」。
    #[test]
    fn test_sherpa_provider_parses_the_known_set_and_refuses_to_guess() {
        assert_eq!(
            SherpaProvider::from_env_value("cpu"),
            Some(SherpaProvider::Cpu)
        );
        assert_eq!(
            SherpaProvider::from_env_value("CUDA"),
            Some(SherpaProvider::Cuda)
        );
        assert_eq!(
            SherpaProvider::from_env_value(" core-ml "),
            Some(SherpaProvider::CoreMl)
        );
        assert_eq!(
            SherpaProvider::from_env_value("dml"),
            Some(SherpaProvider::DirectMl)
        );
        assert_eq!(
            SherpaProvider::from_env_value("ov"),
            Some(SherpaProvider::OpenVino)
        );
        assert_eq!(
            SherpaProvider::from_env_value("htp"),
            Some(SherpaProvider::Qnn)
        );
        assert_eq!(
            SherpaProvider::from_env_value("nnapi"),
            Some(SherpaProvider::Nnapi)
        );
        assert_eq!(
            SherpaProvider::from_env_value("vulkan"),
            Some(SherpaProvider::Vulkan)
        );
        assert_eq!(
            SherpaProvider::from_env_value("xnnpack"),
            Some(SherpaProvider::Xnnpack)
        );
        // 认不出来 ⇒ ⇒ None（不猜）。
        assert_eq!(SherpaProvider::from_env_value(""), None);
        assert_eq!(SherpaProvider::from_env_value("rocm"), None);
        assert_eq!(SherpaProvider::from_env_value("cudax"), None);
    }

    /// 判据（P0）：provider → 设备档 的映射（读回面用）。
    #[test]
    fn test_sherpa_provider_maps_to_the_device_tier() {
        use crate::config::DeviceSelection as D;
        assert_eq!(SherpaProvider::Cpu.device(), D::Cpu);
        assert_eq!(SherpaProvider::Cuda.device(), D::Nvidia);
        assert_eq!(SherpaProvider::CoreMl.device(), D::Apple);
        assert_eq!(SherpaProvider::DirectMl.device(), D::DirectMl);
        assert_eq!(SherpaProvider::OpenVino.device(), D::OpenVino);
        assert_eq!(SherpaProvider::Qnn.device(), D::Qnn);
        assert_eq!(SherpaProvider::Nnapi.device(), D::Nnapi);
        assert_eq!(SherpaProvider::Vulkan.device(), D::Vulkan);
        // ⚠ 默认仍是 CPU（不设旋钮时行为与旧版逐字一致）。
        assert_eq!(SherpaProvider::Cpu.name(), "cpu");
    }

    /// 判据（P0）：**缺 EP 运行物 ⇒ 那一档不可用**（不是回落）。
    #[test]
    fn test_sherpa_provider_requires_its_ep_runtime() {
        assert_eq!(SherpaProvider::Cpu.required_runtime(), None);
        // ⚠ 口径对齐运行物清单：CUDA 档要的是 **sherpa 自己的** cuda 归档
        //   （sherpa-onnx-cuda-c-api.dll）⇒ ⇒ **不是** ORT 那条腿的
        //   onnxruntime_providers_cuda.dll。
        assert_eq!(
            SherpaProvider::Cuda.required_runtime(),
            Some("sherpa-onnx-cuda-c-api.dll")
        );
        assert_eq!(
            SherpaProvider::DirectMl.required_runtime(),
            Some("sherpa-onnx-directml-c-api.dll")
        );
        assert_eq!(
            SherpaProvider::OpenVino.required_runtime(),
            Some("sherpa-onnx-openvino-c-api.dll")
        );
        assert_eq!(
            SherpaProvider::Qnn.required_runtime(),
            Some("sherpa-onnx-qnn-c-api.dll")
        );
        // CPU 档永远可用（静态链接进二进制 ⇒ ⇒ 不查运行物）。
        assert_eq!(
            provider_support(SherpaProvider::Cpu),
            ProviderSupport::Available
        );
        // ⚠ 运行物清单条目：只有 cpu／cuda／cuda13 三条 ⇒ ⇒ 其余档**不可得**。
        assert!(
            SherpaProvider::Cpu
                .runtime_artifact_ids()
                .contains(&"sherpa-cpu")
        );
        assert!(
            SherpaProvider::Cuda
                .runtime_artifact_ids()
                .contains(&"sherpa-cuda")
        );
        assert!(
            SherpaProvider::Cuda
                .runtime_artifact_ids()
                .contains(&"sherpa-cuda13")
        );
        assert!(SherpaProvider::DirectMl.runtime_artifact_ids().is_empty());
        assert!(SherpaProvider::OpenVino.runtime_artifact_ids().is_empty());
        assert!(SherpaProvider::Qnn.runtime_artifact_ids().is_empty());
        // 落盘路径与清单 install_path 一致。
        assert!(
            SherpaProvider::Cuda
                .runtime_install_paths()
                .contains(&"sherpa/cuda/lib")
        );
    }

    /// 判据（可观测性）：provider 的设备类 —— 核显 GPU 档与 NPU 档分得开。
    #[test]
    fn test_sherpa_provider_device_class_separates_npu_from_gpu() {
        use crate::accel::DeviceClass;
        assert_eq!(provider_device_class(SherpaProvider::Cpu), DeviceClass::Cpu);
        assert_eq!(
            provider_device_class(SherpaProvider::Cuda),
            DeviceClass::DiscreteGpu
        );
        assert_eq!(
            provider_device_class(SherpaProvider::CoreMl),
            DeviceClass::IntegratedGpu
        );
        assert_eq!(provider_device_class(SherpaProvider::Qnn), DeviceClass::Npu);
        assert_eq!(
            provider_device_class(SherpaProvider::Nnapi),
            DeviceClass::Npu
        );
    }
    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_without_env_returns_useful_error() {
        unsafe { std::env::remove_var("NEURON_ASR_MODEL_PATH") };
        // ⚠️ **口径变更**（2026-11-26）：这条腿现在也认模型库里的
        // `<root>/asr/<id>` ⇒ ⇒ 本机默认库里**真的**躺着 sensevoice-small
        // ⇒ ⇒ 拿它当「找不到」的探针就是**假前提** ⇒ ⇒ 换一个**哪都不存在**
        // 的 id ⇒ ⇒ 判据要测的是「找不到时的话有没有用」。
        let result = SherpaAsrRuntime::resolve_model_path("sensevoice-absent-probe");
        assert!(result.is_err());
        assert!(
            result.err().unwrap().contains("NEURON_ASR_MODEL_PATH"),
            "error should mention NEURON_ASR_MODEL_PATH"
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_requires_onnx_and_tokens() {
        let dir = std::env::temp_dir().join(format!("neuron-sherpa-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        unsafe { std::env::set_var("NEURON_ASR_MODEL_PATH", &dir) };

        // no onnx yet
        assert!(SherpaAsrRuntime::resolve_model_path("m").is_err());
        std::fs::write(dir.join("model.int8.onnx"), b"x").unwrap();
        // onnx but no tokens.txt
        assert!(SherpaAsrRuntime::resolve_model_path("m").is_err());
        std::fs::write(dir.join("tokens.txt"), b"<unk> 0").unwrap();
        let got = SherpaAsrRuntime::resolve_model_path("m").unwrap();
        unsafe { std::env::remove_var("NEURON_ASR_MODEL_PATH") };
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(got, dir);
    }

    #[test]
    fn test_language_fallback_is_auto() {
        assert_eq!(resolve_language(None), "auto");
        assert_eq!(resolve_language(Some("  ")), "auto");
        assert_eq!(resolve_language(Some("zh")), "zh");
    }

    #[test]
    #[serial_test::serial]
    fn test_num_threads_env_override() {
        unsafe { std::env::remove_var("NEURON_ASR_SHERPA_NUM_THREADS") };
        assert_eq!(num_threads_from_env(), 2);
        unsafe { std::env::set_var("NEURON_ASR_SHERPA_NUM_THREADS", "4") };
        assert_eq!(num_threads_from_env(), 4);
        unsafe { std::env::set_var("NEURON_ASR_SHERPA_NUM_THREADS", "notanumber") };
        assert_eq!(num_threads_from_env(), 2);
        unsafe { std::env::remove_var("NEURON_ASR_SHERPA_NUM_THREADS") };
    }

    #[tokio::test]
    async fn test_transcribe_not_loaded_returns_error() {
        let runtime = SherpaAsrRuntime::new();
        let wav = b"RIFF\x00\x00\x00\x00WAVEfmt ".to_vec();
        let result = runtime.transcribe(&wav, Some("en")).await;
        assert!(result.is_err());
        assert_eq!(result.err().unwrap().error_type, "not_initialized");
    }

    #[tokio::test]
    async fn test_transcribe_empty_audio_rejected() {
        let runtime = SherpaAsrRuntime::new();
        assert!(runtime.transcribe(&[], None).await.is_err());
    }
}
