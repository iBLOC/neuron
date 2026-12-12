//! MNN 的 LLM 腿 —— Rust FFI 直连 MNN 的 C++ 引擎（`MNN::Transformer::Llm`）。
//!
//! ⚠️ **这一档有三个坑**（每一个都有判据钉住，见本文件末尾的 `mod tests`）：
//!
//! ❶ **后端枚举有两套数字** —— 上游的 `MNNForwardType`（`include/MNN/MNNForwardType.h`）
//!    与 `mnn-rs-sys` 0.1.7 的常量**四处硬冲突**（OPENCL 3↔1、VULKAN 7↔3、
//!    CUDA 2↔5、NPU/NN 5↔6）⇒ ⇒ 所以**只把字符串档位**写进 MNN 的 config
//!    （上游 `llm.cpp` 的 `backend_type_convert` 自己把 `"cpu"/"opencl"/"vulkan"/"npu"`
//!    映射成枚举）⇒ ⇒ **数字一律不许进 config**。
//! ❷ **crate 的 `AUTO=0` 与 `CPU=0` 撞值** ⇒ ⇒ 「自动选后端」在这套 crate 里是假的
//!    ⇒ ⇒ 本模块**不暴露 AUTO**，也不许有代码去选它。
//! ❸ **token 口径** —— MNN 的 LLM 面没有 `usage.completion_tokens` 形状
//!    ⇒ ⇒ 走 `MNNLlmContext`（`prompt_len`/`gen_seq_len`/`all_seq_len`）
//!    ⇒ ⇒ **绝不回退 `chars/4`**（宿主那套 MNN 直连的前车之鉴）。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use futures_util::stream::BoxStream;
use mnn_rs::{ChatMessage as MnnChatMessage, Llm, LlmPerformance};

use crate::accel::MnnDevice;
use crate::config::DeviceSelection;
use crate::llm::{
    ChatChunk, ChatLlmRuntime as LlmRuntime, ChatMessage, ChatRequest, ChatResponse, ChunkChoice,
    DeltaMessage, ModelInfo, NeuronError, Usage,
};

type ChatResult<T> = Result<T, NeuronError>;

/// 后端表的一行 —— **字符串档位是唯一进 config 的东西**。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MnnBackendRow {
    /// 这一档（neuron 侧的 `MnnDevice`，也就是 `NEURON_MNN_DEVICE` 的取值）。
    pub tier: MnnDevice,
    /// 写进 MNN config 的 `backend_type`（上游 `llm.cpp` 认这些串）。
    pub backend_type: &'static str,
    /// 上游 `MNNForwardType` 的值（MNN master，`include/MNN/MNNForwardType.h`）。
    pub upstream_forward_type: i32,
    /// `mnn-rs-sys` 0.1.7 里同名常量的值 —— **它与上游对不上**。
    pub crate_forward_type: i32,
}

/// 后端表 —— **两侧的数字都记在这里**，冲突因此是**被记录的**，不是被重新踩的。
///
/// ⚠️ **上游那一列才是 MNN 真正认的**（`llm.cpp` 的 `backend_type_convert`）⇒ ⇒
/// 而 crate 那一列**只用于记录冲突** ⇒ ⇒ **谁都不许把 crate 的数字写进 config**。
pub const MNN_BACKEND_ROWS: [MnnBackendRow; 4] = [
    MnnBackendRow {
        tier: MnnDevice::Cpu,
        backend_type: "cpu",
        upstream_forward_type: 0,
        crate_forward_type: mnn_rs::mnn_rs_sys::MNN_FORWARD_CPU,
    },
    MnnBackendRow {
        tier: MnnDevice::OpenCl,
        backend_type: "opencl",
        upstream_forward_type: 3,
        crate_forward_type: mnn_rs::mnn_rs_sys::MNN_FORWARD_OPENCL,
    },
    MnnBackendRow {
        tier: MnnDevice::Vulkan,
        backend_type: "vulkan",
        upstream_forward_type: 7,
        crate_forward_type: mnn_rs::mnn_rs_sys::MNN_FORWARD_VULKAN,
    },
    MnnBackendRow {
        tier: MnnDevice::Npu,
        backend_type: "npu",
        upstream_forward_type: 5,
        crate_forward_type: mnn_rs::mnn_rs_sys::MNN_FORWARD_NPU,
    },
];

/// 这一档在表里的那一行。
pub fn backend_row(tier: MnnDevice) -> &'static MnnBackendRow {
    MNN_BACKEND_ROWS
        .iter()
        .find(|row| row.tier == tier)
        .expect("every MnnDevice tier has a row in MNN_BACKEND_ROWS")
}

/// 写进 MNN config 的**字符串**档位。
pub fn backend_type_string(tier: MnnDevice) -> &'static str {
    backend_row(tier).backend_type
}

/// MNN 的 LLM 运行时 config —— **只含字符串档位** ⇒ ⇒ 数字不进 config。
pub fn backend_config_json(tier: MnnDevice) -> String {
    format!("{{\"backend_type\":\"{}\"}}", backend_type_string(tier))
}

/// MNN 自己的计数器 → neuron 的 `usage` 形状。
///
/// ⚠️ **这是「权威 token 数」的唯一来源** —— MNN 的 LLM 面没有现成的
/// `usage.completion_tokens`，但 `MNNLlmContext` 给了 `prompt_len`／
/// `gen_seq_len`／`all_seq_len` ⇒ ⇒ **不许回退 `chars/4`**。
pub fn usage_from_mnn_context(prompt_len: u32, gen_seq_len: u32, all_seq_len: u32) -> Usage {
    // `all_seq_len` 是上游报的「总序列长度」（含历史）⇒ ⇒ 但它可能小于
    // 「本次 prompt ＋ 本次生成」（多轮/复用 KV 时会这样）⇒ ⇒ 取两者大的那个，
    // 不许报一个比「prompt ＋ 生成」还小的总数。
    let total = all_seq_len.max(prompt_len.saturating_add(gen_seq_len));
    Usage {
        prompt_tokens: prompt_len,
        completion_tokens: gen_seq_len,
        total_tokens: total,
    }
}

/// MNN 的 `Llm` 句柄 —— **独占使用**（上游明写 LLM 引擎不是并发安全的）。
struct MnnHandle {
    llm: Mutex<Llm>,
}

// SAFETY: 上游要求「一次只有一个线程在用」⇒ ⇒ 这里用 `Mutex` 把整段生成串行化
// ⇒ ⇒ 句柄本身可以跨线程移动/共享（`llm` **只在锁内**被访问）。
unsafe impl Send for MnnHandle {}
unsafe impl Sync for MnnHandle {}

/// MNN 的 LLM 运行时。
pub struct MnnLlmRuntime {
    model_id: String,
    config_path: PathBuf,
    /// 这一档跑的**后端**（字符串档位）。
    tier: MnnDevice,
    handle: Arc<MnnHandle>,
}

impl MnnLlmRuntime {
    /// 在给定的根里找 MNN 的模型目录 —— 布局是 `<root>/mnn/<id>`（模型库布局）、
    /// `<root>/<id>`（直接指路的那份）或 `<root>/llm/<id>`（bench payload 的落点）。
    ///
    /// ⚠️ **判据住在纯函数里**（零环境依赖）⇒ ⇒ 「布局对不对」与「根从哪儿来」
    /// 是两件可分别证的事。
    pub fn find_mnn_model_dir(roots: &[PathBuf], model_id: &str) -> Option<PathBuf> {
        for root in roots {
            for candidate in [
                root.join("mnn").join(model_id),
                root.join(model_id),
                root.join("llm").join(model_id),
            ] {
                if candidate.is_dir() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    /// 解析 MNN 的模型 config（`config.json`）路径。
    ///
    /// ⚠️ **注册面与加载面同一个真相源**（同 candle 那条纪律）：registry 把
    /// `config.model_dirs` 递下来 ⇒ ⇒ 否则「引擎注册上了、权重找不到」。
    pub fn resolve_model_config_in(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
        if let Ok(raw) = crate::config::env_var_result("MNN_MODEL_PATH") {
            let path = PathBuf::from(raw);
            if path.is_file() {
                return Ok(path);
            }
            if path.is_dir() {
                return Ok(path.join("config.json"));
            }
            return Err(format!(
                "MnnLlmRuntime: NEURON_MNN_MODEL_PATH points at neither a file nor a directory: {}",
                path.display()
            ));
        }
        let found = Self::find_mnn_model_dir(roots, model).ok_or_else(|| {
            let tried: Vec<String> = roots
                .iter()
                .flat_map(|r| {
                    [
                        r.join("mnn").join(model),
                        r.join(model),
                        r.join("llm").join(model),
                    ]
                })
                .map(|p| p.display().to_string())
                .collect();
            format!(
                "MnnLlmRuntime: model '{model}' not found under {} (set NEURON_MNN_MODEL_PATH to \
                 the directory holding config.json + llm.mnn + llm.mnn.weight + tokenizer.mtok; \
                 MNN resolves the weight names relative to the config file)",
                if tried.is_empty() {
                    "(no model root configured)".to_string()
                } else {
                    tried.join(", ")
                }
            )
        })?;
        let config = found.join("config.json");
        if !config.is_file() {
            return Err(format!(
                "MnnLlmRuntime: {} has no config.json (MNN's LLM engine reads its model config from there)",
                found.display()
            ));
        }
        Ok(config)
    }

    /// 这一档跑哪个后端 —— **字符串档位**。
    ///
    /// ⚠️ **优先级**：`NEURON_MNN_DEVICE`（含测试 pin）优先 ⇒ ⇒ 否则按
    /// `DeviceSelection` 推 ⇒ ⇒ 推不出来就**报错**，不许悄悄回落 CPU。
    pub fn resolve_tier(device: &DeviceSelection) -> Result<MnnDevice, String> {
        if let Some(tier) = crate::accel::requested_mnn_device() {
            return Ok(tier);
        }
        match device {
            DeviceSelection::Cpu => Ok(MnnDevice::Cpu),
            DeviceSelection::Vulkan => Ok(MnnDevice::Vulkan),
            DeviceSelection::Auto => Ok(MnnDevice::Cpu),
            other => Err(format!(
                "MnnLlmRuntime: device {other:?} has no MNN mapping (use \
                 NEURON_MNN_DEVICE=cpu|opencl|vulkan|npu)"
            )),
        }
    }

    /// 装载（**按给定的根**）。
    pub async fn load_in(
        model: &str,
        device: &DeviceSelection,
        roots: &[PathBuf],
    ) -> ChatResult<Box<dyn LlmRuntime>> {
        let config_path =
            Self::resolve_model_config_in(model, roots).map_err(NeuronError::not_initialized)?;
        let tier = Self::resolve_tier(device).map_err(NeuronError::not_initialized)?;

        let mut llm = Llm::create(&config_path).map_err(|e| {
            NeuronError::not_initialized(format!(
                "MnnLlmRuntime: cannot create MNN Llm from {}: {e}",
                config_path.display()
            ))
        })?;

        // ⚠️ **后端必须在 load 之前钉住** —— 上游 `Llm::load()` 读的是
        // `mConfig->backend_type()` ⇒ ⇒ 所以 `set_config` 必须**先于** `load`。
        // 而且写进去的是**字符串档位**，不是任何数字（见本文件头的坑 ❶）。
        llm.set_config(&backend_config_json(tier)).map_err(|e| {
            NeuronError::not_initialized(format!(
                "MnnLlmRuntime: cannot set backend_type={} : {e}",
                backend_type_string(tier)
            ))
        })?;
        if let Some(threads) = crate::config::env_var("MNN_THREADS")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .filter(|n| *n > 0)
        {
            llm.set_config(&format!("{{\"thread_num\":{threads}}}"))
                .map_err(|e| {
                    NeuronError::not_initialized(format!(
                        "MnnLlmRuntime: cannot set thread_num={threads}: {e}"
                    ))
                })?;
        }
        llm.load().map_err(|e| {
            NeuronError::not_initialized(format!(
                "MnnLlmRuntime: cannot load the MNN model from {}: {e}",
                config_path.display()
            ))
        })?;

        // ⚠ **自报生效档**（请求档 vs 生效档分两栏 —— 2026-12-13 那一刀）。
        //
        // ⚠⚠️ **MNN 的后端回落不可观测** —— 上游不回报「实际用的是哪个后端」
        // （真机实测过：vulkan 档会**静默回落** CPU，opencl／npu 档会**静默回落**
        // CPU）⇒ ⇒ 所以这一栏报的是「**请求给 MNN 的**那一档」＋ 一句提醒
        // ⇒ ⇒ **不冒充**生效值（冒充＝读回面说假话）。
        crate::accel::report_effective_accel(crate::accel::EffectiveAccel {
            slot: "llm".to_string(),
            engine: "mnn".to_string(),
            provider: Some(tier.name().to_string()),
            device: Some(match tier {
                MnnDevice::Cpu | MnnDevice::OpenCl => DeviceSelection::Cpu,
                MnnDevice::Vulkan => DeviceSelection::Vulkan,
                MnnDevice::Npu => DeviceSelection::Npu,
            }),
            device_class: match tier {
                MnnDevice::Cpu | MnnDevice::OpenCl => crate::accel::DeviceClass::Cpu,
                MnnDevice::Vulkan => crate::accel::MachineProbe::cached().device_class(),
                MnnDevice::Npu => crate::accel::DeviceClass::Npu,
            },
            note: Some(
                "MNN 不回报实际用的后端 ⇒ ⇒ 这一栏是「请求给它的档」，不是「它真的用的档」"
                    .to_string(),
            ),
        });

        Ok(Box::new(Self {
            model_id: model.to_string(),
            config_path,
            tier,
            handle: Arc::new(MnnHandle {
                llm: Mutex::new(llm),
            }),
        }))
    }

    /// 这一档的**可读身份**（报告里用）。
    pub fn backend_name(&self) -> &'static str {
        backend_type_string(self.tier)
    }

    /// 采样参数（上游认 `temperature`/`top_p`/`top_k`）—— 只在**给了**的时候写。
    ///
    /// ⚠️ **temperature=0 必须翻译成 `sampler_type=greedy`**（2026-12-08 真机撞出）：
    /// 上游的采样器有两条路 —— `sampler_type=greedy` 走 argmax（不碰概率），
    /// 而默认的 `mixed` 会算 softmax ⇒ `ensureProbs` 里 `1.0f / temperature`
    /// 在 temperature=0 时**除零** ⇒ 概率分布整片变 NaN ⇒ 采样出乱码。
    /// ⚠️ 上游认的键是 **`sampler_type`**（不是 `sampler`）—— 写错键名会静默退回
    /// `mixed` ⇒ ⇒ 零温度就又掉回那条除零的路。
    fn sampling_config(req: &ChatRequest) -> Option<String> {
        crate::llm::mnn_sampling::mnn_sampling_config(req.temperature, req.top_p, req.top_k)
    }
}

#[async_trait::async_trait]
impl LlmRuntime for MnnLlmRuntime {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn LlmRuntime>>
    where
        Self: Sized,
    {
        let roots = crate::config::NeuronConfig::model_roots();
        Self::load_in(model, device, &roots).await
    }

    async fn chat(&self, req: ChatRequest) -> ChatResult<ChatResponse> {
        let model_name = req.model.clone();
        let messages: Vec<MnnChatMessage> = req
            .messages
            .iter()
            .map(|m| MnnChatMessage {
                role: m.role.clone(),
                content: m.content.clone(),
            })
            .collect();
        let max_tokens = req.max_tokens.unwrap_or(256) as i32;
        let sampling = Self::sampling_config(&req);
        let handle = self.handle.clone();

        // ⚠️ **生成是阻塞的** ⇒ ⇒ 放到 blocking 线程池里跑 ⇒ ⇒ 不许占住
        // async 运行时的工作线程。
        let (text, perf) = tokio::task::spawn_blocking(move || {
            let mut llm = handle
                .llm
                .lock()
                .map_err(|_| "MNN LLM handle mutex poisoned".to_string())?;
            if let Some(cfg) = sampling {
                llm.set_config(&cfg).map_err(|e| e.to_string())?;
            }
            let text = llm
                .response_messages(&messages, Some(max_tokens))
                .map_err(|e| e.to_string())?;
            let perf: Option<LlmPerformance> = llm.performance().ok();
            Ok::<(String, Option<LlmPerformance>), String>((text, perf))
        })
        .await
        .map_err(|e| NeuronError::new(format!("MnnLlmRuntime: generation task failed: {e}")))?
        .map_err(NeuronError::new)?;

        // ⚠️ **token 口径** —— 只认 MNN 自己的计数器（见本文件头的坑 ❸）。
        let usage = perf.map(|p| {
            usage_from_mnn_context(p.prompt_len, p.gen_seq_len, p.all_seq_len)
        });
        let completion_tokens = usage.as_ref().map(|u| u.completion_tokens).unwrap_or(0);
        let finish_reason = if completion_tokens as i32 >= max_tokens {
            "length"
        } else {
            "stop"
        };

        Ok(ChatResponse {
            id: format!("chatcmpl-{}", uuid::Uuid::new_v4()),
            object: "chat.completion".to_string(),
            created: chrono::Utc::now().timestamp(),
            model: model_name,
            choices: vec![crate::llm::Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: text,
                    reasoning_content: None,
                },
                finish_reason: Some(finish_reason.to_string()),
            }],
            usage,
        })
    }

    async fn chat_stream(&self, req: ChatRequest) -> ChatResult<BoxStream<'static, ChatChunk>> {
        // ⚠️ **这一档的流是「整块到达」** —— crate 的流式面只接受**一段 prompt**
        // （`generate_stream`），而多轮的模板由 MNN 自己按消息列表应用
        // （`response_messages`）⇒ ⇒ 所以这里走阻塞那一条，把结果**整块**发出去
        // ⇒ ⇒ 内容是真的，但**不是逐 token** ⇒ ⇒ 报告里必须这么写，不许假装增量。
        let resp = self.chat(req).await?;
        let content = resp
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default();
        let finish_reason = resp.choices.first().and_then(|c| c.finish_reason.clone());
        let chunk = ChatChunk {
            id: resp.id,
            object: resp.object,
            created: resp.created,
            model: resp.model,
            choices: vec![ChunkChoice {
                index: 0,
                delta: DeltaMessage {
                    role: Some("assistant".to_string()),
                    content: Some(content),
                    reasoning_content: None,
                },
                finish_reason,
            }],
        };
        Ok(Box::pin(futures_util::stream::once(async move { chunk })))
    }

    fn list_models(&self) -> Vec<ModelInfo> {
        vec![ModelInfo::new(self.model_id.clone(), "mnn")]
    }

    fn name(&self) -> &str {
        "mnn"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **坑 ❶ 的负控**：crate 的 `AUTO` 与 `CPU` 撞值 ⇒ ⇒ 「自动选后端」是假的
    /// ⇒ ⇒ 这一条把那个事实钉住（crate 哪天改了这个值，判据就红）。
    #[test]
    fn crate_auto_collides_with_cpu_so_auto_is_never_selected() {
        assert_eq!(
            mnn_rs::mnn_rs_sys::MNN_FORWARD_AUTO,
            mnn_rs::mnn_rs_sys::MNN_FORWARD_CPU
        );
        // 我们这张表里**没有 AUTO 那一档** ⇒ ⇒ 没有任何代码路径能选到它。
        assert_eq!(MNN_BACKEND_ROWS.len(), 4);
        for row in MNN_BACKEND_ROWS.iter() {
            assert_ne!(row.backend_type, "auto");
        }
    }

    /// **后端表锁表**：crate 那一列必须逐个等于 crate 自己的常量
    /// ⇒ ⇒ crate 升级改了数字，这条就红。
    #[test]
    fn backend_table_pins_the_crate_side_numbers() {
        assert_eq!(
            backend_row(MnnDevice::Cpu).crate_forward_type,
            mnn_rs::mnn_rs_sys::MNN_FORWARD_CPU
        );
        assert_eq!(
            backend_row(MnnDevice::OpenCl).crate_forward_type,
            mnn_rs::mnn_rs_sys::MNN_FORWARD_OPENCL
        );
        assert_eq!(
            backend_row(MnnDevice::Vulkan).crate_forward_type,
            mnn_rs::mnn_rs_sys::MNN_FORWARD_VULKAN
        );
        assert_eq!(
            backend_row(MnnDevice::Npu).crate_forward_type,
            mnn_rs::mnn_rs_sys::MNN_FORWARD_NPU
        );
    }

    /// **坑 ❶ 的正控**：上游那一列是 MNN 真正认的（`llm.cpp` 的
    /// `backend_type_convert` ⇒ CPU=0/OPENCL=3/VULKAN=7/NN=5）
    /// ⇒ ⇒ 同时把「与 crate 冲突」这件事钉住（不许哪天悄悄变一致）。
    #[test]
    fn backend_table_pins_the_upstream_side_numbers_and_the_conflicts() {
        assert_eq!(backend_row(MnnDevice::Cpu).upstream_forward_type, 0);
        assert_eq!(backend_row(MnnDevice::OpenCl).upstream_forward_type, 3);
        assert_eq!(backend_row(MnnDevice::Vulkan).upstream_forward_type, 7);
        assert_eq!(backend_row(MnnDevice::Npu).upstream_forward_type, 5);

        // ⚠️ **四处硬冲突里的三处落在我们这张表上**（CUDA 那一处不在表里）。
        assert_ne!(
            backend_row(MnnDevice::OpenCl).upstream_forward_type,
            backend_row(MnnDevice::OpenCl).crate_forward_type
        );
        assert_ne!(
            backend_row(MnnDevice::Vulkan).upstream_forward_type,
            backend_row(MnnDevice::Vulkan).crate_forward_type
        );
        assert_ne!(
            backend_row(MnnDevice::Npu).upstream_forward_type,
            backend_row(MnnDevice::Npu).crate_forward_type
        );
        // CPU 是**唯一**两侧一致的（也正因为撞值，AUTO 才不能用）。
        assert_eq!(
            backend_row(MnnDevice::Cpu).upstream_forward_type,
            backend_row(MnnDevice::Cpu).crate_forward_type
        );
    }

    /// **字符串档位驱动**：写进 config 的必须是上游认的那几个串，且**不含数字**。
    #[test]
    fn backend_config_carries_only_the_string_tier() {
        assert_eq!(backend_type_string(MnnDevice::Cpu), "cpu");
        assert_eq!(backend_type_string(MnnDevice::OpenCl), "opencl");
        assert_eq!(backend_type_string(MnnDevice::Vulkan), "vulkan");
        assert_eq!(backend_type_string(MnnDevice::Npu), "npu");

        for tier in [
            MnnDevice::Cpu,
            MnnDevice::OpenCl,
            MnnDevice::Vulkan,
            MnnDevice::Npu,
        ] {
            let json = backend_config_json(tier);
            assert_eq!(
                json,
                format!("{{\"backend_type\":\"{}\"}}", backend_type_string(tier))
            );
            // ⚠️ **数字不许进 config** —— 枚举在两侧对不上，写数字就是猜后端。
            assert!(
                !json.chars().any(|c| c.is_ascii_digit()),
                "backend config must not carry a numeric forward type: {json}"
            );
        }
    }

    /// **坑 ❸ 的正控**：token 数只来自 MNN 自己的计数器。
    #[test]
    fn usage_comes_from_mnn_counters_not_from_a_char_heuristic() {
        let usage = usage_from_mnn_context(11, 7, 18);
        assert_eq!(usage.prompt_tokens, 11);
        assert_eq!(usage.completion_tokens, 7);
        assert_eq!(usage.total_tokens, 18);

        // ⚠️ **负控**：`chars/4` 会把 7 个 token 算成 1000/4=250 ⇒ ⇒
        // 这一格不许变成 250。
        let usage = usage_from_mnn_context(11, 7, 18);
        assert_ne!(usage.completion_tokens, 250);
    }

    /// **坑 ❸ 的边界**：`all_seq_len` 小于「prompt ＋ 生成」时（多轮/复用 KV），
    /// 总数不许报得更小。
    #[test]
    fn usage_total_never_undercounts_prompt_plus_generation() {
        let usage = usage_from_mnn_context(100, 20, 30);
        assert_eq!(usage.prompt_tokens, 100);
        assert_eq!(usage.completion_tokens, 20);
        assert_eq!(usage.total_tokens, 120);
    }

    /// **档位解析**：认不出来的值**不猜**。
    #[test]
    fn tier_parsing_is_total_over_the_knob_and_rejects_garbage() {
        assert_eq!(MnnDevice::from_env_value("cpu"), Some(MnnDevice::Cpu));
        assert_eq!(MnnDevice::from_env_value("OpenCL"), Some(MnnDevice::OpenCl));
        assert_eq!(MnnDevice::from_env_value("vulkan"), Some(MnnDevice::Vulkan));
        assert_eq!(MnnDevice::from_env_value("npu"), Some(MnnDevice::Npu));
        assert_eq!(MnnDevice::from_env_value("auto"), None);
        assert_eq!(MnnDevice::from_env_value(""), None);
    }

    /// **模型目录解析**是纯函数 ⇒ ⇒ 「布局对不对」与「根从哪儿来」可分别证。
    #[test]
    fn model_dir_lookup_walks_the_known_layouts() {
        let root = std::env::temp_dir().join("neuron-mnn-dir-test");
        let nested = root.join("mnn").join("qwen2.5-1.5b");
        std::fs::create_dir_all(&nested).unwrap();
        assert_eq!(
            MnnLlmRuntime::find_mnn_model_dir(&[root.clone()], "qwen2.5-1.5b"),
            Some(nested)
        );
        assert_eq!(
            MnnLlmRuntime::find_mnn_model_dir(&[root.clone()], "not-there"),
            None
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
