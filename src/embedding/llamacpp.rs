//! `llama.cpp 那条腿的向量化运行时` —— GGUF 权重 ＋ 末位 token 池化
//! ＋ L2 归一化 ＋ MRL 裁维。
//!
//! ⚠️ **这一族（2026-12-12 新接）**
//!   * **Qwen/Qwen3-Embedding-0.6B**（官方 GGUF）—— 纯文本；
//!   * **lainsoykaf/WeMM-Embedding-2B-GGUF**（第三方转换）—— 文本 ＋ 图像。
//!
//! ⚠️⚠️ **入口是 `llama_decode`，不是 `llama_encode`**（2026-12-12 真机读数）——
//!   这两族都是**纯解码器**（Qwen3／Qwen3.5 骨干）⇒ ⇒ 上游 `llama_encode`
//!   走的是**编码器**那条路（`llama_context::encode` → `n_embd_inp_enc()`，
//!   对纯解码器模型是 **0**）⇒ ⇒ 拿它去跑 ⇒ ⇒ 进程**访问违例**
//!   （STATUS_ACCESS_VIOLATION / 0xc0000005）⇒ ⇒ 「进程崩了」而不是
//!   「返回了错向量」⇒ ⇒ 但根因是**入口选错**，不是权重坏了。
//!   ⇒ ⇒ 解码器型的向量化一律 `llama_decode` ＋ `embeddings=true`
//!   ＋ `pooling_type=LAST`（官方 `last_token_pool` 的对应物）。
//!
//! ⚠️ **为什么走 llama.cpp 而不是 candle** —— 这两族都是 **解码器型**
//! （Qwen3 骨干）⇒ ⇒ 池化是 **末位 token**；BERT 族的 candle 那条腿
//! （`candle_transformers::models::bert`）**只会 mean／CLS 池化**⇒ ⇒ 拿它
//! 跑这两族 ⇒ ⇒ **池化口径就是错的** ⇒ ⇒ 向量与上游逐值不一致 ⇒ ⇒
//! **失败长得像成功**。而 llama.cpp 的 `LLAMA_POOLING_TYPE_LAST` 正是
//! 官方 `last_token_pool` 的对应物 ⇒ ⇒ 这一族归 llama.cpp 那条腿。
//!
//! ⚠️ **池化口径逐条有出处**
//!   * Qwen3-Embedding 官方逐字 `last_token_pool`（取**注意力掩码最后一个
//!     真实 token** 的末层隐状态）＋ **L2 归一化**；
//!   * WeMM-Embedding 官方逐字「last-layer hidden state at the dedicated
//!     `<embedding>` token position, followed by L2 normalization」。
//!
//! ⚠️ **MRL（Matryoshka）裁维** —— 两族都支持（Qwen3-Embedding 32–1024；
//! WeMM 64–2048）⇒ ⇒ OpenAI 那个 `dimensions` 参数在这一族**不是摆设**：
//! **裁前 N 维 ⇒ ⇒ 再重新 L2 归一化** ⇒ ⇒ 与官方 recipe 逐字一致。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tracing::{info, warn};

use crate::canonical::content::MediaAttachment;
use crate::config::DeviceSelection;
use crate::llamacpp_backend::shared_backend;
use crate::embedding::gguf::{
    resolve_embedding_gguf_pair, shape_for_model_id, GgufEmbeddingShape,
};
use crate::embedding::{
    EmbeddingData, EmbeddingRequest, EmbeddingResponse, EmbeddingRuntime, EmbeddingUsage,
    EmbeddingVector,
};
use crate::llm::{ChatResult, ModelInfo, NeuronError};

/// **这一族默认的上下文长度**（GGUF 自带的是 32k／262k，但端侧那个
/// **KV cache ＋ 计算图**要按上下文涨 ⇒ ⇒ 默认给一个**够用且装得下**的档）。
const DEFAULT_N_CTX: u32 = 2048;

/// **加载好的那一份**（模型 ＋ 后端 ＋ 投影器）。
struct LoadedGguf {
    /// ⚠️ **字段顺序是承重的** —— Rust **按声明顺序 drop** ⇒ ⇒ 模型必须
    /// **先于** backend 被释放（backend 是进程级全局状态）⇒ ⇒ 所以
    /// `model` 声明在 `backend` **前面**。
    model: Arc<llama_cpp_2::model::LlamaModel>,
    /// ⚠️ **共享的那一份**（`Arc`）—— 绑定里的 `LlamaBackend::init()` 是
    /// **进程级单例** ⇒ ⇒ 第二个模型再 init 一次就吃
    /// `BackendAlreadyInitialized` ⇒ ⇒ 详见 `crate::llamacpp_backend`。
    backend: Arc<llama_cpp_2::llama_backend::LlamaBackend>,
    /// **视觉投影器**（多模态那一族才有，且**只在加载成功时**才有）。
    ///
    /// ⚠️ **与既有 LLM 那条腿同形**（`src/llm/llamacpp_runtime.rs`）：
    /// 投影器加载失败 ⇒ ⇒ **退化成纯文本 ＋ 一条 warning** ⇒ ⇒ 不许
    /// 让一个「文本路径根本用不到」的文件把**整个模型**判死。
    mtmd: Option<Arc<Mutex<llama_cpp_2::mtmd::MtmdContext>>>,
    // ⚠️ **这里不存「是哪一族」** —— 族由运行时自己那份 `shape` 记着
    // ⇒ ⇒ 存两份就是**两个真相源** ⇒ ⇒ 迟早会打架。
}

/// **llama.cpp 那条腿的向量化运行时**。
pub struct LlamaCppEmbeddingRuntime {
    inner: Arc<Mutex<Option<LoadedGguf>>>,
    models: Vec<ModelInfo>,
    model_id: String,
    shape: GgufEmbeddingShape,
}

impl LlamaCppEmbeddingRuntime {
    /// **按被点名的 id 造运行时** ⇒ ⇒ `list_models()` 报的是**真加载的那枚**。
    pub fn new_with_id(model_id: &str, shape: GgufEmbeddingShape) -> Self {
        let mut info = ModelInfo::new(model_id, "neuron");
        info.capabilities = Some(vec!["embedding".to_string()]);
        Self {
            inner: Arc::new(Mutex::new(None)),
            models: vec![info],
            model_id: model_id.to_string(),
            shape,
        }
    }

    /// **这一族吃不吃图像**（**模型卡真相**那一轴）。
    ///
    /// ⚠️ **与「运行时真相」分开**（`image_input_ready()`）—— 模型卡说能
    /// 吃图 ⇏ 盘上就有投影器 ⇒ ⇒ 那一轴是**部署真相** ⇒ ⇒ 两轴不许混。
    pub fn supports_images(&self) -> bool {
        self.shape.supports_images()
    }

    /// **图像输入这条路**此刻**真的通不通**（**部署真相**那一轴）。
    ///
    /// ⚠️ 投影器**加载成功**才算通 ⇒ ⇒ 没投影器／投影器坏了 ⇒ ⇒ 图像请求
    /// 会**响亮失败**，而不是「悄悄退化成纯文本」。
    pub fn image_input_ready(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .as_ref()
            .and_then(|l| l.mtmd.as_ref())
            .is_some()
    }

    /// **L2 归一化**（纯函数）—— 两族官方都逐字要这一步。
    ///
    /// ⚠️ **零向量不许变成 NaN**（除零）⇒ ⇒ 范数为 0 时**原样返回**。
    pub fn l2_normalize(values: &[f32]) -> Vec<f32> {
        let sum: f32 = values.iter().map(|v| v * v).sum();
        if sum <= 0.0 || !sum.is_finite() {
            return values.to_vec();
        }
        let norm = sum.sqrt();
        values.iter().map(|v| v / norm).collect()
    }

    /// **MRL 裁维 ＋ 重新归一化**（纯函数）—— OpenAI 那个 `dimensions` 参数。
    ///
    /// ⚠️ **裁完必须重新 L2 归一化**（官方 Matryoshka recipe 逐字：truncate
    /// to the first `dimensions` components and **re-normalizes**）⇒ ⇒
    /// 只裁不归一 ⇒ ⇒ **向量长度不是 1** ⇒ ⇒ 余弦相似度全错。
    pub fn truncate_mrl(values: &[f32], dimensions: Option<u32>) -> Vec<f32> {
        let Some(d) = dimensions else {
            return values.to_vec();
        };
        let d = d as usize;
        if d == 0 || d >= values.len() {
            return values.to_vec();
        }
        Self::l2_normalize(&values[..d])
    }

    /// **这一族的查询侧前缀**（纯函数）—— 只有 Qwen3-Embedding 家族带
    /// instruction；WeMM 官方逐字「queries and documents are encoded the
    /// same way」。
    pub fn query_prefix(&self, instruction: Option<&str>) -> String {
        if !crate::embedding::gguf::shape_uses_instruction(self.shape) {
            return String::new();
        }
        match instruction {
            Some(task) if !task.trim().is_empty() => {
                crate::embedding::gguf::qwen3_instruct_prefix(task)
            }
            _ => String::new(),
        }
    }

    /// **把一段文本变成这一族要的 prompt**（纯函数）—— **按族分**。
    ///
    /// ⚠️ **两族的 prompt 形状不同** ⇒ ⇒ 不许共用一把尺：
    ///   * **Qwen3-Embedding** ⇒ ⇒ **原样**（文档侧不加任何东西；查询侧
    ///     的 instruction 前缀由调用方决定）；
    ///   * **WeMM-Embedding** ⇒ ⇒ **chat 模板 ＋ 末尾 `<embedding>`
    ///     控制令牌**（逐字对齐上游 processor 的输出）⇒ ⇒ 少一个字符都错位。
    pub fn build_prompt(&self, text: &str) -> String {
        match self.shape {
            GgufEmbeddingShape::WemmEmbedding => {
                crate::embedding::gguf::wemm_prompt(text)
            }
            GgufEmbeddingShape::Qwen3Embedding => text.to_string(),
        }
    }

    /// **图像那一支的 prompt**（纯函数）—— 与 LLM 那条腿的 mtmd 同形。
    ///
    /// ⚠️ **逐字来自官方 processor 的实测**（不是照抄第三方转换仓）：
    ///   · 文本 ⇒ `<|im_start|>user\n{text}<|im_end|>` ＋ post-processor
    ///     追加的 `<embedding>`（normalizer **吃掉**末尾那个换行）；
    ///   · 图像 ⇒ 角色换行**被吃掉** ⇒ `<|im_start|>user` 紧跟视觉块
    ///     ⇒ ⇒ 在 llama.cpp 侧，视觉块就是 **mtmd 的媒体标记**。
    pub fn build_image_prompt(text: Option<&str>) -> String {
        match text {
            Some(t) if !t.is_empty() => {
                format!(
                    "<|im_start|>user{}<|im_end|><embedding>",
                    crate::embedding::gguf::wemm_media_marker_with(t)
                )
            }
            _ => crate::embedding::gguf::wemm_image_prompt().to_string(),
        }
    }

    /// **这一族的分词要不要 `parse_special`**（纯函数）。
    ///
    /// ⚠️ **WeMM 那一族要 `true`** —— 末尾那个 `<embedding>` 是**控制令牌**
    /// （id 248077）⇒ ⇒ 按普通子词切 ⇒ ⇒ 池化到的位置就错了。
    pub fn parse_special(&self) -> bool {
        matches!(self.shape, GgufEmbeddingShape::WemmEmbedding)
    }

    /// **这一族的分词要不要 `add_special`**（纯函数）。
    ///
    /// ⚠️ **WeMM 那一族要 `false`** —— 它的 prompt **已经完整**（chat 模板
    /// ＋ 控制令牌）⇒ ⇒ 再让 llama.cpp 加 BOS／EOS ⇒ ⇒ 序列头部就多了一个
    /// 令牌 ⇒ ⇒ 与上游 processor 的输出**不等长** ⇒ ⇒ 末位位置仍对得上
    /// （末尾没动）但**前面的位置全偏了** ⇒ ⇒ 不许。
    pub fn add_special(&self) -> bool {
        !matches!(self.shape, GgufEmbeddingShape::WemmEmbedding)
    }

    /// **在给定的根里找这一枚的权重目录** —— 纯函数。
    ///
    /// ⚠️ **口径与既有那条腿逐字一致**（`find_embedding_model_dir`）：`<root>/embedding/<model_id>`
    /// ⇒ ⇒ 下载落在哪，加载就去哪找。
    pub fn find_model_dir(roots: &[PathBuf], model_id: &str) -> Option<PathBuf> {
        for root in roots {
            let candidate = root.join("embedding").join(model_id);
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
        None
    }

    /// **投影器那一套参数**（纯函数，可单测）—— 与 LLM 那条腿**同形**。
    ///
    /// ⚠️⚠️ **`image_min_tokens`／`image_max_tokens` 必须是 `-1`** ——
    /// 0.1.161 的文档写的是「**-1** ＝ 用模型自己的默认」⇒ ⇒ 写成 0 不是
    /// 「默认」，而是「下限 0／上限 0」⇒ ⇒ **图像一个 token 都分不到**
    /// ⇒ ⇒ 向量算得出来但**是空的** ⇒ ⇒ 失败长得像成功。
    pub fn mtmd_params(device: &DeviceSelection) -> llama_cpp_2::mtmd::MtmdContextParams {
        llama_cpp_2::mtmd::MtmdContextParams {
            use_gpu: matches!(
                device,
                DeviceSelection::Nvidia | DeviceSelection::Apple | DeviceSelection::Vulkan
            ),
            print_timings: false,
            n_threads: 0,
            media_marker: std::ffi::CString::new(llama_cpp_2::mtmd::mtmd_default_marker())
                .unwrap_or_else(|_| std::ffi::CString::new("<__media__>").expect("static")),
            image_min_tokens: -1,
            image_max_tokens: -1,
        }
    }
}

#[async_trait]
impl EmbeddingRuntime for LlamaCppEmbeddingRuntime {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn EmbeddingRuntime>>
    where
        Self: Sized,
    {
        let shape = shape_for_model_id(model).ok_or_else(|| {
            NeuronError::new(format!(
                "no GGUF embedding family for {model:?} (known families: \
                 Qwen3-Embedding, WeMM-Embedding)"
            ))
        })?;
        let mut rt = Self::new_with_id(model, shape);
        rt.load_with_roots(model, device, &crate::config::NeuronConfig::model_roots())
            .await?;
        Ok(Box::new(rt))
    }

    async fn embed(&self, req: EmbeddingRequest) -> ChatResult<EmbeddingResponse> {
        // ⚠️ **带了图就走图像那一支**（多模态那一族）⇒ ⇒ 不许把图悄悄丢掉
        // ⇒ ⇒ 那一族不支持图像 ⇒ ⇒ 响亮失败。
        if let Some(image) = req.image.clone() {
            return self.embed_image(&req, &image).await;
        }

        let texts = req.texts();
        if texts.is_empty() {
            return Err(NeuronError::invalid_input("embedding input is empty"));
        }
        let guard = self.inner.lock().unwrap();
        let loaded = guard
            .as_ref()
            .ok_or_else(|| NeuronError::new("embedding runtime not loaded"))?;
        let backend = loaded.backend.as_ref();
        let model = loaded.model.clone();

        let n_ctx = DEFAULT_N_CTX;
        let mut data = Vec::with_capacity(texts.len());
        let mut prompt_tokens_total = 0u32;

        // ⚠️ **一批文本共用一个 context**（不是每条文本新建一个）⇒ ⇒ 每条
        // 文本之前把 **KV cache 清干净** ⇒ ⇒ 位置从 0 重新开始 ⇒ ⇒ 与
        // 「每条文本一个 context」逐值等价，但**不重复分配 KV cache**。
        let ctx_params = llama_cpp_2::context::params::LlamaContextParams::default()
            .with_n_ctx(std::num::NonZeroU32::new(n_ctx))
            .with_n_threads(4)
            // ⚠️ **末位 token 池化**（两族官方口径逐字）。
            .with_pooling_type(llama_cpp_2::context::params::LlamaPoolingType::Last)
            // ⚠️ **必须开** —— 不开的话 llama.cpp 不会算 embedding。
            .with_embeddings(true);
        let mut ctx = model
            .new_context(backend, ctx_params)
            .map_err(|e| NeuronError::new(format!("llamacpp embedding new_context: {e}")))?;

        for text in texts {
            // ⚠️ **instruction 只加在查询侧**（官方逐字：documents 不加）
            // ⇒ ⇒ 这一格**只对 instruction-aware 那一族**生效（WeMM 官方逐字
            // 「queries and documents are encoded the same way」⇒ ⇒ 不加）。
            let prefix = self.query_prefix(req.instruction.as_deref());
            // ⚠️ **prompt 按族构造**（见 build_prompt）⇒ ⇒ WeMM 那一族要
            // chat 模板 ＋ 末尾的 `<embedding>` 控制令牌。
            let prompt = format!("{}{}", prefix, self.build_prompt(text));
            // ⚠️ **tokenize 不返回 Result**（绑定的 tokenize 是 infallible 的）
            // ⇒ ⇒ 「tokenize 出空」是**自己**判的（下面那一句），不是 ? 出来的。
            let tokens = model
                .vocab()
                .tokenize(prompt.as_bytes(), self.add_special(), self.parse_special());
            if tokens.is_empty() {
                return Err(NeuronError::invalid_input(
                    "embedding input tokenized to zero tokens",
                ));
            }
            prompt_tokens_total = prompt_tokens_total.saturating_add(tokens.len() as u32);

            let mut batch = llama_cpp_2::llama_batch::LlamaBatch::new(tokens.len(), 1);
            batch
                .add_sequence(&tokens, 0, false)
                .map_err(|e| NeuronError::new(format!("llamacpp embedding batch: {e}")))?;

            // ⚠️⚠️ **每条文本之前清 KV cache** ⇒ ⇒ 位置从 0 开始 ⇒ ⇒ 与
            // 「一条文本一个 context」逐值一致。
            ctx.clear_kv_cache();

            // ⚠️⚠️ **入口是 `llama_decode`，不是 `llama_encode`** ——
            // 这两族是**纯解码器**⇒ ⇒ `llama_encode` 走的是编码器那条路
            // （`n_embd_inp_enc()` 对纯解码器模型是 0）⇒ ⇒ 直接**访问违例**
            // （0xc0000005）⇒ ⇒ 详见模块头那一段。
            ctx.decode(&mut batch)
                .map_err(|e| NeuronError::new(format!("llamacpp embedding decode: {e}")))?;

            let raw = ctx
                .embeddings_seq_ith(0)
                .map_err(|e| NeuronError::new(format!("llamacpp embedding read: {e}")))?;
            let normalized = Self::l2_normalize(raw);
            let mrl = Self::truncate_mrl(&normalized, req.dimensions);

            data.push(EmbeddingData {
                object: "embedding".to_string(),
                index: data.len(),
                embedding: EmbeddingVector::Float(mrl),
            });
        }

        let model_name = self.model_id.clone();
        Ok(EmbeddingResponse::new(
            model_name,
            data,
            EmbeddingUsage {
                prompt_tokens: prompt_tokens_total,
                total_tokens: prompt_tokens_total,
            },
        ))
    }

    fn list_models(&self) -> Vec<ModelInfo> {
        self.models.clone()
    }

    fn name(&self) -> &str {
        "llamacpp"
    }
}

impl LlamaCppEmbeddingRuntime {
    /// **图像向量化那一支**（mtmd 那一路）—— 与 LLM 那条腿**同形**。
    ///
    /// ⚠️ **实测读数（真权重 ＋ 官方上游**同口径**逐值对账）** —— 这一支
    /// **能跑**，而且**与上游是对账过的**：
    ///   · **Q4_K_M 文本档**：纯图像 256×256 ⇒ 余弦 **0.976559**；纯图像
    ///     768×768 ⇒ **0.971458**；图像 ＋ 文本 ⇒ **0.976852**；
    ///   · **Q8_0 文本档**：纯图像 256×256 ⇒ 余弦 **0.995208**；
    ///   · 文本那一支同档：Q4_K_M **0.984680**／Q8_0 **0.999552**
    ///     ⇒ ⇒ **两条腿的残差都由量化主导**，量级一致。
    ///   · ⚠️ **在部署的 Q8_0 权重上重测**（仓里的确定性测试图，
    ///     `scripts/make-test-image.py`，sha256 `5990e658…d253c3b`）：
    ///     文本 **0.999552**（两侧 **7** 个令牌）；纯图像 **0.999055**
    ///     （两侧 **70** 个令牌）；图像 ＋ 文本 **0.999274**（两侧 **72**
    ///     个令牌）⇒ ⇒ **三种形状的令牌数都与上游逐字一致** ⇒ ⇒
    ///     这一支是**同口径**对上的账（配方见 `scripts/`）。
    ///
    /// ⚠️⚠️ **口径纪律（这一格是踩出来的 —— 说过一次 0.684 的假话）** ——
    /// 官方 reference 那一侧的图像锚点是**纯图像**（content 里只有 image
    /// 条目 ⇒ 70 个令牌）⇒ ⇒ 而 neuron 的图像请求**带 caption**（请求里
    /// 的 text ⇒ 72 个令牌）⇒ ⇒ **两者不是同一个口径** ⇒ ⇒ 拿它们互比
    /// 会得到 **0.684** 那种「看起来很糟、其实是自己比错了」的数 ⇒ ⇒
    /// **对账必须同口径**（两边都带 caption，或者两边都纯图像）。
    ///
    /// ⚠️ **还剩的那点残差随图而变，不是固定偏置** —— 上一轮那张图上：
    /// Q8_0 图像 0.9952 vs Q8_0 文本 0.9996（差 ~0.005）；这一轮的确定性
    /// 测试图上：图像 **0.999055** vs 文本 **0.999552**（差 **~0.0005**）
    /// ⇒ ⇒ **差会随图变** ⇒ ⇒ 若是 prompt／池化口径错 ⇒ ⇒ 那个差应当
    /// **恒定** ⇒ ⇒ 所以剩下的候选仍是上游 llama.cpp 把 `qwen3vl_merger`
    /// 映射到 **Qwen3-VL 风格**的四段 vision mrope，而 WeMM 的视觉塔是
    /// **Qwen3.5** 的**轴向 2D rope**（llama.cpp 全树无 axial 实现）
    /// ⇒ ⇒ 但**量级已经很小的** ⇒ ⇒ 不改变「这一支可用且基本对齐」的
    /// 结论 ⇒ ⇒ 别再把它写成「图像这一支没对上账」。
    ///
    /// ⚠️ **被排除掉的候选（每一格都有读数，不是推测）** —— 网格（官方
    /// `image_pad=64` ＝ 我们的 64 个图像令牌）、像素（256 输入无缩放）、
    /// 归一化（官方与 mmproj 的 mean/std 都是 0.5/0.5）、**权重**（mmproj
    /// 与官方 safetensors **逐张量位级相等**，maxabs ＝ f16 的 1 ULP）、
    /// 时间维求和（`patch_embd.weight` ＋ `weight.1` ＝ 官方 Conv3d 两片
    /// 之和）、merger 的 LayerNorm（`v.post_ln` **逐位等于**官方
    /// `merger.norm`，旁路对照实验证明它**必须在**）、位置嵌入插值
    /// （768 输入时根本不需要插值）。
    ///
    async fn embed_image(
        &self,
        req: &EmbeddingRequest,
        image: &MediaAttachment,
    ) -> ChatResult<EmbeddingResponse> {
        if !self.shape.supports_images() {
            return Err(NeuronError::invalid_input(format!(
                "{} does not take image input (its model card is text-only)",
                self.model_id
            )));
        }
        let guard = self.inner.lock().unwrap();
        let loaded = guard
            .as_ref()
            .ok_or_else(|| NeuronError::new("embedding runtime not loaded"))?;
        let mtmd_arc = loaded.mtmd.as_ref().ok_or_else(|| {
            NeuronError::not_initialized(
                "no vision projector (mmproj-*.gguf) was loaded next to the text GGUF — \
                 image embedding needs it; the text path works without it",
            )
        })?;
        let backend = loaded.backend.as_ref();
        let model = loaded.model.clone();

        let caption = req.texts().first().copied().filter(|t| !t.is_empty());
        let prompt = Self::build_image_prompt(caption);

        // ⚠️ **上游契约** —— `mtmd_context` 的 evaluation／encoding **不是
        // 线程安全的** ⇒ ⇒ 这里取锁把 eval 串行化（LLM 那条腿同款）。
        let mut mtmd_guard = mtmd_arc.lock().unwrap_or_else(|e| e.into_inner());
        let bitmap = llama_cpp_2::mtmd::MtmdBitmap::from_buffer(&mtmd_guard, &image.bytes, false)
            .map_err(|e| {
                NeuronError::invalid_input(format!(
                    "decode image attachment (mime={}): {e}",
                    image.mime_type
                ))
            })?;
        let input = llama_cpp_2::mtmd::MtmdInputText {
            text: prompt.clone(),
            // ⚠️ **prompt 已经完整**（chat 模板 ＋ 控制令牌）⇒ ⇒ 不许再
            // 让 llama.cpp 加 BOS／EOS（与文本那一支同口径）。
            add_special: false,
            // ⚠️ **`<embedding>` 是控制令牌** ⇒ ⇒ 必须按 special 解析。
            parse_special: true,
        };
        let chunks = mtmd_guard
            .tokenize(input, &[&bitmap])
            .map_err(|e| NeuronError::new(format!("llamacpp embedding mtmd tokenize: {e}")))?;

        let ctx_params = llama_cpp_2::context::params::LlamaContextParams::default()
            .with_n_ctx(std::num::NonZeroU32::new(DEFAULT_N_CTX))
            .with_n_threads(4)
            .with_pooling_type(llama_cpp_2::context::params::LlamaPoolingType::Last)
            .with_embeddings(true);
        let mut ctx = model
            .new_context(backend, ctx_params)
            .map_err(|e| NeuronError::new(format!("llamacpp embedding new_context(mtmd): {e}")))?;

        chunks
            .eval_chunks(
                &mut mtmd_guard,
                &mut ctx,
                /*n_past=*/ 0,
                /*seq_id=*/ 0,
                DEFAULT_N_CTX as i32,
                /*logits_last=*/ true,
            )
            .map_err(|e| NeuronError::new(format!("llamacpp embedding mtmd eval: {e}")))?;
        drop(mtmd_guard);

        let raw = ctx
            .embeddings_seq_ith(0)
            .map_err(|e| NeuronError::new(format!("llamacpp embedding read(mtmd): {e}")))?;
        let normalized = Self::l2_normalize(raw);
        let mrl = Self::truncate_mrl(&normalized, req.dimensions);

        let prompt_tokens = chunks.total_tokens() as u32;
        Ok(EmbeddingResponse::new(
            self.model_id.clone(),
            vec![EmbeddingData {
                object: "embedding".to_string(),
                index: 0,
                embedding: EmbeddingVector::Float(mrl),
            }],
            EmbeddingUsage {
                prompt_tokens,
                total_tokens: prompt_tokens,
            },
        ))
    }

    /// **按注册面递下来的根加载**（与既有那两条腿同形：注册面与加载面
    /// 判成**同一个结论**）。
    pub async fn load_with_roots(
        &mut self,
        model_id: &str,
        device: &DeviceSelection,
        roots: &[PathBuf],
    ) -> ChatResult<()> {
        let dir = Self::find_model_dir(roots, model_id).ok_or_else(|| {
            let tried: Vec<String> = roots
                .iter()
                .map(|r| r.join("embedding").join(model_id).display().to_string())
                .collect();
            NeuronError::new(format!(
                "embedding model dir not found for '{model_id}'; tried {}",
                if tried.is_empty() {
                    "(no model root configured)".to_string()
                } else {
                    tried.join(", ")
                }
            ))
        })?;

        let pair = resolve_embedding_gguf_pair(&dir).map_err(|e| NeuronError::new(e))?;

        // ⚠️ **先加载文本模型，再加载投影器** —— 投影器那一半**跟着那个
        // 模型**才有意义（`init_from_file` 的第二参就是它）⇒ ⇒ 顺序
        // 不能反。
        // ⚠️⚠️ **共享那一份后端** —— 绑定里的 `LlamaBackend::init()` 是
        // **进程级单例** ⇒ ⇒ 自己 init 第二次就吃
        // `BackendAlreadyInitialized` ⇒ ⇒ 「第一个模型能用、第二个不行」
        // ⇒ ⇒ 详见 `crate::llamacpp_backend`。
        let backend = shared_backend()
            .map_err(|e| NeuronError::new(format!("llamacpp embedding backend init: {e}")))?;

        let n_gpu_layers = match device {
            DeviceSelection::Cpu => 0,
            _ => u32::MAX,
        };
        let model_params =
            llama_cpp_2::model::params::LlamaModelParams::default().with_n_gpu_layers(n_gpu_layers);
        let model = llama_cpp_2::model::LlamaModel::load_from_file(
            &backend,
            &pair.text,
            &model_params,
        )
        .map_err(|e| {
            NeuronError::new(format!(
                "LlamaCppEmbeddingRuntime load failed ({}): {e}",
                pair.text.display()
            ))
        })?;

        // ⚠️⚠️ **投影器是「图像输入」才需要的那一半**（2026-12-12 改判）——
        // 那份 GGUF 转换的 README **逐字**：「Both files are needed for
        // **image input**」⇒ ⇒ **文本路径不需要投影器**⇒ ⇒ 缺投影器
        // **不许**阻塞文本向量化。
        //
        // ⚠️ **先前写反了**（自己记的账）：先前是「WeMM 缺投影器 ⇒ ⇒ 响亮失败」
        // ⇒ ⇒ 那会让**文本路径**因为一个它根本用不到的文件而起不来 ⇒ ⇒
        // 与 README 逐字冲突 ⇒ ⇒「明明能算却算不了」⇒ ⇒ 失败长得像成功。
        //
        // ⚠️ **现在改成与 LLM 那条腿同形**（`src/llm/llamacpp_runtime.rs`）：
        // 有投影器就**试**着加载；加载失败 ⇒ ⇒ **退化成纯文本 ＋ 一条
        // warning** ⇒ ⇒ 而真要图像时**响亮失败**（`embed_image` 那一句）。
        let mtmd = match &pair.projector {
            Some(p) => {
                let params = Self::mtmd_params(device);
                match llama_cpp_2::mtmd::MtmdContext::init_from_file(
                    p.to_string_lossy().as_ref(),
                    &model,
                    &params,
                ) {
                    Ok(ctx) => {
                        info!(
                            mmproj = %p.display(),
                            support_vision = ctx.support_vision(),
                            "llamacpp embedding mmproj loaded — image embedding enabled"
                        );
                        Some(Arc::new(Mutex::new(ctx)))
                    }
                    Err(e) => {
                        warn!(
                            mmproj = %p.display(),
                            error = %e,
                            "llamacpp embedding mtmd init failed; falling back to text-only"
                        );
                        None
                    }
                }
            }
            None => None,
        };

        let mut guard = self.inner.lock().unwrap();
        *guard = Some(LoadedGguf {
            model: Arc::new(model),
            backend,
            mtmd,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_l2_normalization_is_exactly_unit_length() {
        let v = LlamaCppEmbeddingRuntime::l2_normalize(&[3.0, 4.0]);
        let norm = (v[0] * v[0] + v[1] * v[1]).sqrt();
        assert!((norm - 1.0).abs() < 1e-6, "norm={norm}");
        assert!((v[0] - 0.6).abs() < 1e-6);
        assert!((v[1] - 0.8).abs() < 1e-6);
    }

    #[test]
    fn a_zero_vector_stays_zero_instead_of_becoming_nan() {
        let v = LlamaCppEmbeddingRuntime::l2_normalize(&[0.0, 0.0, 0.0]);
        assert_eq!(v, vec![0.0, 0.0, 0.0]);
        assert!(v.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn the_mrl_truncation_re_normalizes_so_the_vector_stays_unit_length() {
        let unit = LlamaCppEmbeddingRuntime::l2_normalize(&[3.0, 4.0, 0.0, 0.0]);
        let cut = LlamaCppEmbeddingRuntime::truncate_mrl(&unit, Some(2));
        assert_eq!(cut.len(), 2);
        let norm = (cut[0] * cut[0] + cut[1] * cut[1]).sqrt();
        assert!(
            (norm - 1.0).abs() < 1e-6,
            "MRL 裁维后必须重新归一化（官方 recipe 逐字），norm={norm}"
        );
        assert!(cut.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn the_mrl_truncation_is_a_no_op_when_the_dimension_is_absent_or_too_large() {
        let unit = LlamaCppEmbeddingRuntime::l2_normalize(&[3.0, 4.0]);
        assert_eq!(LlamaCppEmbeddingRuntime::truncate_mrl(&unit, None), unit);
        assert_eq!(LlamaCppEmbeddingRuntime::truncate_mrl(&unit, Some(99)), unit);
        assert_eq!(LlamaCppEmbeddingRuntime::truncate_mrl(&unit, Some(0)), unit);
    }

    #[test]
    fn the_query_prefix_is_empty_for_wemm_and_follows_the_official_recipe_for_qwen3() {
        let qwen3 = LlamaCppEmbeddingRuntime::new_with_id(
            "Qwen/Qwen3-Embedding-0.6B",
            GgufEmbeddingShape::Qwen3Embedding,
        );
        let wemm = LlamaCppEmbeddingRuntime::new_with_id(
            "tencent/WeMM-Embedding-2B",
            GgufEmbeddingShape::WemmEmbedding,
        );
        // ⚠️ **WeMM 官方逐字**：queries and documents are encoded the same way
        // ⇒ ⇒ 查询侧**不许**加前缀。
        assert_eq!(wemm.query_prefix(Some("some task")), "");
        // ⚠️ **Qwen3-Embedding 官方逐字**：Instruct: {task}\nQuery:{query}。
        assert_eq!(
            qwen3.query_prefix(Some("Given a web search query, retrieve relevant passages")),
            "Instruct: Given a web search query, retrieve relevant passages\nQuery:"
        );
        // 没给 instruction ⇒ ⇒ 不加前缀（不许自己编一条）。
        assert_eq!(qwen3.query_prefix(None), "");
        assert_eq!(qwen3.query_prefix(Some("   ")), "");
    }

    #[test]
    fn the_prompt_shape_is_told_apart_by_the_family() {
        let qwen3 = LlamaCppEmbeddingRuntime::new_with_id(
            "Qwen/Qwen3-Embedding-0.6B-GGUF",
            GgufEmbeddingShape::Qwen3Embedding,
        );
        let wemm = LlamaCppEmbeddingRuntime::new_with_id(
            "lainsoykaf/WeMM-Embedding-2B-GGUF",
            GgufEmbeddingShape::WemmEmbedding,
        );
        // ⚠️ **Qwen3-Embedding 原样**（文档侧不加任何东西）。
        assert_eq!(qwen3.build_prompt("hello world"), "hello world");
        // ⚠️ **WeMM 要 chat 模板 ＋ 末尾的控制令牌**。
        assert_eq!(
            wemm.build_prompt("hello world"),
            "<|im_start|>user\nhello world<|im_end|><embedding>"
        );
        // ⚠️ **分词口径**：WeMM 的 `<embedding>` 是控制令牌 ⇒ ⇒ parse_special；
        // 而它的 prompt 已经完整 ⇒ ⇒ 不许再让 llama.cpp 加 BOS／EOS。
        assert!(!qwen3.parse_special());
        assert!(qwen3.add_special());
        assert!(wemm.parse_special());
        assert!(!wemm.add_special());
    }

    #[test]
    fn the_image_prompt_matches_the_official_processor_surface_form() {
        // ⚠️ **逐字来自官方 processor 的实测**（官方 tokenizer 的 normalizer
        // 吃掉末尾那个换行、post-processor 追加 `<embedding>`）：
        //   图像 ⇒ 角色换行**被吃掉** ⇒ `<|im_start|>user` 紧跟视觉块。
        assert_eq!(
            LlamaCppEmbeddingRuntime::build_image_prompt(None),
            "<|im_start|>user<__media__><|im_end|><embedding>"
        );
        // 图像 ＋ 文本 ⇒ 文本**紧跟**视觉块（官方实测逐字如此）。
        assert_eq!(
            LlamaCppEmbeddingRuntime::build_image_prompt(Some("hello world")),
            "<|im_start|>user<__media__>hello world<|im_end|><embedding>"
        );
    }

    #[test]
    fn the_input_axes_are_told_apart_by_the_runtime() {
        let qwen3 = LlamaCppEmbeddingRuntime::new_with_id(
            "Qwen/Qwen3-Embedding-0.6B",
            GgufEmbeddingShape::Qwen3Embedding,
        );
        let wemm = LlamaCppEmbeddingRuntime::new_with_id(
            "tencent/WeMM-Embedding-2B",
            GgufEmbeddingShape::WemmEmbedding,
        );
        assert!(!qwen3.supports_images());
        assert!(wemm.supports_images());
        // ⚠️ **模型卡真相 ≠ 部署真相** —— 还没加载投影器 ⇒ ⇒ 图像那一路
        // **还不通** ⇒ ⇒ 不许拿模型卡当运行时能力报出去。
        assert!(!wemm.image_input_ready());
    }

    #[test]
    fn the_mtmd_token_budget_must_stay_at_the_models_own_default() {
        // ⚠️⚠️ **-1 才是「用模型自己的默认」** —— 写成 0 ⇒ ⇒ 上限 0 ⇒ ⇒
        // 图像**一个 token 都分不到** ⇒ ⇒ 向量算得出来但是空的
        // ⇒ ⇒ 失败长得像成功（LLM 那条腿踩过同一颗雷）。
        let params = LlamaCppEmbeddingRuntime::mtmd_params(&DeviceSelection::Cpu);
        assert_eq!(params.image_min_tokens, -1);
        assert_eq!(params.image_max_tokens, -1);
    }

    #[test]
    fn the_weight_dir_is_looked_up_where_the_download_chain_puts_it() {
        // ⚠️ **口径**：`find_embedding_model_dir`（既有 candle 那条腿）逐字是
        // <root>/embedding/<id>，**且必须是真存在的目录**（不存在 ⇒ ⇒ 不许
        // 当成找到了）⇒ ⇒ 这里**真把目录建出来**再断言。
        //
        // ⚠️ **上一版这条判据是虚的**：断言了一个**从没建过**的路径 ⇒ ⇒
        // 实现按契约先 `is_dir()` ⇒ ⇒ 必然 None ⇒ ⇒ 判据本身写错了
        // （不是实现错了）。
        let root = std::env::temp_dir().join(format!(
            "neuron-llamacpp-embed-roots-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("embedding").join("Qwen/Qwen3-Embedding-0.6B");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            LlamaCppEmbeddingRuntime::find_model_dir(&[root.clone()], "Qwen/Qwen3-Embedding-0.6B"),
            Some(dir)
        );
        // ⚠️ **负控**：这一枚没有落盘 ⇒ ⇒ 不许当成找到了。
        assert_eq!(
            LlamaCppEmbeddingRuntime::find_model_dir(&[root.clone()], "no-such-model"),
            None
        );
        // ⚠️ **负控**：同族但**没落盘**的那一枚 ⇒ ⇒ 不许当成找到了。
        //
        // ⚠️ **这一格不能用「父目录在、子目录不在」当负控** —— 造出
        // `<root>/embedding/Qwen/Qwen3-Embedding-0.6B` 时，`Qwen` 那一层
        // **顺带被造出来了** ⇒ ⇒ 拿它当负控 ⇒ ⇒ 判据自己会红（写虚了）。
        assert_eq!(
            LlamaCppEmbeddingRuntime::find_model_dir(&[root.clone()], "Qwen/Qwen3-Embedding-4B"),
            None
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
