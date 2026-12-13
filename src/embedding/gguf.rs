//! GGUF embedding runtime — the **llama.cpp** leg of the embedding family.
//!
//! ⚠️ **这一族与 candle 那两族不是同一类模型** —— MiniLM/BGE/E5/GTE 是
//! **BERT 架构的 encoder**（candle 的 `bert` 模型直接跑），而 WeMM-Embedding
//! 是 **decoder 架构**（qwen35）＋ 视觉投影器（`mmproj-*.gguf`，qwen3vl_merger）
//! ⇒ ⇒ 加载面、池化口径、输入面全都不一样 ⇒ ⇒ 独立一个运行时，不塞进
//! candle 那一族里改参数。
//!
//! ## 口径逐字照抄上游（2026-12-13 真机实测验证）
//!
//! | 项 | 值 | 出处 |
//! |---|---|---|
//! | 文本 prompt | `user\n{text}\n<embedding>` | 上游 README ＋ 本机 llama-embedding 实测分词逐字命中 |
//! | 图文 prompt | `user\n<__media__>\n<embedding>` | 同上（服务端 `/v1/embeddings` 实测） |
//! | 控制 token | `<embedding>`（id **248077**） | 实测分词逐字命中 ⇒ **必须按 special 解析**（`parse_special = true`） |
//! | 池化 | **last**（取最后 token 的隐状态） | `llama_pooling_type = LAST`（= 3） |
//! | 归一 | **L2**（`--embd-normalize 2`） | `common_embd_normalize(embd, out, n, 2)` |
//! | 维数 | **2048**（=`n_embd_out`） | 上游 README ＋ GGUF 头 |
//!
//! ⚠️ **池化 last 为什么落在「最后一块解码」上** —— llama.cpp 的
//! `embd_seq[seq_id]` **每次 decode 都被覆盖**（`llama-context.cpp` 的
//! `process_ubatch`）⇒ ⇒ 图文那一路里，mtmd 依次解「文本块 → 图像块 →
//! 尾文本块」⇒ ⇒ **最后写进去的那次**是尾文本块 ⇒ ⇒ 末位是
//! `<embedding>` ⇒ ⇒ 正是上游要的那个位。**这与 CLI 逐字同构**。
//!
//! ## 两个踩过的坑（别再踩）
//!
//! ❶ **媒体标记不是随机哨兵** —— llama.cpp **服务端**每次启动随机生成
//! `get_media_marker()`，客户端必须用服务端给的那个；**但本运行时是进程内
//! 的** ⇒ ⇒ 标记由**我们自己钉死**（`MtmdContextParams.media_marker`）
//! ⇒ ⇒ 永远是 `<__media__>`，没有「客户端与服务端对不上」这一类故障。
//! ❷ **不要复用 llama-embedding 的「按行切 prompt」** —— 那条 CLI 默认把
//! prompt 按 `--embd-separator`（默认换行）切块 ⇒ ⇒ 上游那三行模板会被切成
//! 三段 ⇒ ⇒ 每条文本都给出**逐位相同**的向量。本运行时**不做任何切分**。
//!
//! ## 内存
//!
//! Q4_K_M 主权重 1,559,772,096 B ＋ mmproj 668,227,392 B ＝ **2,227,999,488 B**
//! ⇒ ⇒ CPU 单流可行、**并发要排队**（同进程内每个请求一个 context）。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::mtmd::{MtmdBitmap, MtmdContext, MtmdContextParams, MtmdInputText};

use crate::config::DeviceSelection;
use crate::embedding::{
    EmbeddingData, EmbeddingImage, EmbeddingItem, EmbeddingRequest, EmbeddingResponse,
    EmbeddingRuntime, EmbeddingTextImage, EmbeddingUsage, EmbeddingVector, EncodingFormat,
    resolve_embedding_model_dir_with_legacy,
};
use crate::llm::{ChatResult, ModelInfo, NeuronError};

/// **上游控制 token** —— 池化位置由它标定（实测 id **248077**）。
///
/// ⚠️ **必须按 special 解析**（`parse_special = true`）⇒ ⇒ 否则它会被拆成
/// 普通子词 ⇒ ⇒ 末位就不是它 ⇒ ⇒ 向量不是上游那个向量。
pub const CONTROL_TOKEN: &str = "<embedding>";

/// **上游文本模板** —— `user\n{text}\n<embedding>`。
pub const TEXT_PROMPT_TEMPLATE: &str = "user\n{text}\n<embedding>";

/// **上游图文模板** —— `user\n<__media__>\n<embedding>`。
pub const IMAGE_PROMPT_TEMPLATE: &str = "user\n<__media__>\n<embedding>";

/// **上下文长度** —— 向量化的输入都很短（一条 prompt 十几个 token），
/// 图那一路才是大头（图像 token）。
const N_CTX: u32 = 2048;

/// **单次 decode 的最大 token 数** —— 必须 ≤ `n_ubatch`（llama.cpp 的硬约束）。
const N_UBATCH: u32 = 512;

/// **在盘上的一对 GGUF**（主权重 ＋ 投影器）。
#[derive(Debug, Clone)]
pub struct GgufPair {
    /// 主权重 GGUF（文本塔）。
    pub weights: PathBuf,
    /// 投影器 GGUF（`mmproj-*.gguf`）—— **与主权重同目录**（llama.cpp 的约定）。
    pub projector: Option<PathBuf>,
}

impl GgufPair {
    /// 两件加起来多少字节（投影器没有就只算主权重）。
    pub fn total_bytes(&self) -> u64 {
        let mut total = file_len(&self.weights);
        if let Some(p) = &self.projector {
            total += file_len(p);
        }
        total
    }
}

fn file_len(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

/// **在一���目录里找出「主权重 ＋ 投影器」这一对**。
///
/// ⚠️ **投影器与主权重必须同址** —— 这是 llama.cpp 的约定（mtmd 从主权重
/// 旁边找 mmproj）⇒ ⇒ 统一权重库的 `embedding/<id>/` 里两件摆在一起。
///
/// ⚠️ **认投影器的口径**：文件名以 `mmproj` 开头、或含 `.mmproj.`、或叫
/// `mmproj.gguf` ⇒ ⇒ 与 LLM 那条腿的约定一致（但**解析在这里自己实现**，
/// 不去动 `src/llm/llamacpp_runtime.rs`）。
///
/// ⚠️ **主权重取「最大的那件非投影器 GGUF」** —— 投影器已经单独剔掉了 ⇒ ⇒
/// 余下的最大件就是主权重（同目录里若同时有 Q4_K_M 与 Q8_0，取更精的那档）。
pub fn discover_gguf_pair(dir: &Path) -> Result<GgufPair, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("cannot read model dir {}: {e}", dir.display()))?;
    let mut weights: Vec<(PathBuf, u64)> = Vec::new();
    let mut projectors: Vec<(PathBuf, u64)> = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.extension().map(|e| e != "gguf").unwrap_or(true) {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let is_projector =
            name.starts_with("mmproj") || name.contains(".mmproj.") || name.ends_with("mmproj.gguf");
        if is_projector {
            projectors.push((path, size));
        } else {
            weights.push((path, size));
        }
    }
    if weights.is_empty() {
        return Err(format!(
            "no *.gguf weight file found in {} (this engine loads GGUF checkpoints, not safetensors)",
            dir.display()
        ));
    }
    // 最大的那件是主权重；同大小按文件名定序 ⇒ ⇒ 判据是确定的。
    weights.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    projectors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(GgufPair {
        weights: weights.remove(0).0,
        projector: projectors.into_iter().next().map(|(p, _)| p),
    })
}

/// **注册面给的内存预算** —— 两件 GGUF 的字节数 ＋ 256 MB（KV cache ＋
/// 计算缓冲的余量）。
///
/// ⚠️ **不是拍脑袋的常数** —— 主权重与投影器都是 mmap 惰性读入 ⇒ ⇒ 真正
/// 的常驻接近「被碰过的那几页」⇒ ⇒ 预算按**盘上字节**算，宁可略紧，
/// 也不许把「本机装不下」这件事藏起来。
pub fn estimate_memory_bytes(dir: &Path) -> u64 {
    let bytes = discover_gguf_pair(dir)
        .map(|p| p.total_bytes())
        .unwrap_or(0);
    bytes + 256 * 1024 * 1024
}

/// **文本 prompt** —— `user\n{text}\n<embedding>`（上游逐字）。
pub fn render_text_prompt(text: &str) -> String {
    format!("user\n{text}\n{CONTROL_TOKEN}")
}

/// **图文 prompt** —— 内容槽由调用方给，**必须恰好含一个 `<__media__>` 标记**。
///
/// ⚠️ **为什么不让调用方省掉这一步**：标记是「图挂在 prompt 哪个位置」的
/// **唯一**约定（mtmd 按标记数与位图数配对，对不上就报
/// `number of media markers in text (0) does not match number of bitmaps (1)`）
/// ⇒ ⇒ 标记缺失 ⇒ ⇒ **图会被静悄悄丢掉** ⇒ ⇒ 必须**响亮失败**。
/// ⇒ ⇒ 这也是「去掉媒体标记应当报错」那一格能测的原因。
pub fn render_image_prompt(item: &EmbeddingTextImage) -> Result<String, String> {
    let marker = crate::canonical::mtmd_marker();
    let count = item.text.matches(marker).count();
    if count != 1 {
        return Err(format!(
            "图文输入的内容槽必须**恰好**含一个 \"{marker}\" 标记（当前 {count} 个）—— \
             标记是「图挂在 prompt 哪个位置」的唯一约定，对不上时 llama.cpp 会把图丢掉；\
             上游模板是 \"{}\"",
            IMAGE_PROMPT_TEMPLATE.replace("<__media__>", marker)
        ));
    }
    Ok(format!("user\n{}\n{CONTROL_TOKEN}", item.text))
}

/// **图片字节** —— 只收 base64（理由见 `EmbeddingImage` 的定义）。
fn decode_image_bytes(image: &EmbeddingImage) -> Result<Vec<u8>, String> {
    match image {
        EmbeddingImage::Base64 { base64 } => {
            // 容忍 `data:image/png;base64,...` 这种 data URL。
            let payload = if base64.trim_start().starts_with("data:") {
                base64
                    .split_once(',')
                    .map(|(_, rest)| rest)
                    .unwrap_or(base64.as_str())
            } else {
                base64.as_str()
            };
            // 容忍换行/空格（有的客户端会折行）。
            let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
            BASE64_STANDARD
                .decode(cleaned.as_bytes())
                .map_err(|e| format!("image base64 decode failed: {e}"))
        }
    }
}

/// **L2 归一** —— 与 llama.cpp 的 `common_embd_normalize(..., 2)` 同口径。
fn l2_normalize(v: &[f32]) -> Vec<f32> {
    let sum: f64 = v.iter().map(|x| (*x as f64) * (*x as f64)).sum();
    let norm = sum.sqrt();
    if norm <= 0.0 {
        return v.to_vec();
    }
    v.iter().map(|x| (*x as f64 / norm) as f32).collect()
}

/// **GGUF embedding 运行时**（llama.cpp 后端）。
pub struct GgufEmbeddingRuntime {
    backend: Arc<LlamaBackend>,
    model: Arc<LlamaModel>,
    /// 投影器（**可选**）—— 没有它就只有文本能力。
    mtmd: Option<Arc<Mutex<MtmdContext>>>,
    model_id: String,
    /// 向量维数（=`n_embd_out`，这一族是 2048）。
    dims: usize,
}

impl GgufEmbeddingRuntime {
    /// **按统一权重库的布局装载** —— `<root>/embedding/<model_id>/`。
    pub async fn load_with_roots(
        model_id: &str,
        device: &DeviceSelection,
        roots: &[PathBuf],
    ) -> ChatResult<Box<dyn EmbeddingRuntime>> {
        let dir = resolve_embedding_model_dir_with_legacy(model_id, roots, None)
            .map_err(NeuronError::not_initialized)?;
        let pair = discover_gguf_pair(&dir).map_err(NeuronError::not_initialized)?;

        let backend = Arc::new(
            LlamaBackend::init().map_err(|e| {
                NeuronError::not_initialized(format!("llama.cpp backend init failed: {e}"))
            })?,
        );

        // ⚠️ **GPU 层数** —— 本仓的 llama.cpp 构建**不一定带 CUDA 后端**
        // （只有 `llamacpp-cuda` 档才带）⇒ ⇒ 指定了 GPU 档而构建里没有
        // 后端时，这一层就是空指令（与 `src/llm/llamacpp_runtime.rs` 同一
        // 个前提）⇒ ⇒ 不在这里假装它能用。
        let n_gpu_layers = match device {
            DeviceSelection::Nvidia | DeviceSelection::Apple | DeviceSelection::Vulkan => {
                u32::MAX
            }
            _ => 0,
        };
        let model_params = Box::pin(LlamaModelParams::default().with_n_gpu_layers(n_gpu_layers));
        let model = Arc::new(
            LlamaModel::load_from_file(&backend, &pair.weights, &*model_params).map_err(|e| {
                NeuronError::not_initialized(format!(
                    "llama.cpp model load failed for {}: {e}",
                    pair.weights.display()
                ))
            })?,
        );
        let dims = model.n_embd_out().max(0) as usize;

        // ---- 投影器（可选）-------------------------------------------------
        let mtmd = match &pair.projector {
            Some(p) => {
                let params = MtmdContextParams {
                    use_gpu: n_gpu_layers > 0,
                    print_timings: false,
                    // 0 = llama.cpp 自己挑（通常 物理核数/2）。
                    n_threads: 0,
                    // ⚠️ **媒体标记由我们钉死** ⇒ ⇒ 进程内没有「客户端与服务端
                    // 对不上」这一类故障（服务端那个随机哨兵的坑在这里不存在）。
                    media_marker: std::ffi::CString::new(crate::canonical::mtmd_marker())
                        .map_err(|e| {
                            NeuronError::not_initialized(format!(
                                "mmproj media marker CString: {e}"
                            ))
                        })?,
                    // -1 = 用模型自己的默认（0 会让图像一个 token 都分不到）。
                    image_min_tokens: -1,
                    image_max_tokens: -1,
                };
                let ctx = MtmdContext::init_from_file(
                    p.to_string_lossy().as_ref(),
                    &model,
                    &params,
                )
                .map_err(|e| {
                    NeuronError::not_initialized(format!(
                        "mmproj load failed for {}: {e}",
                        p.display()
                    ))
                })?;
                if !ctx.support_vision() {
                    eprintln!(
                        "[neuron] embedding gguf: mmproj {} **不支持视觉** ⇒ 图文输入不可用",
                        p.display()
                    );
                }
                Some(Arc::new(Mutex::new(ctx)))
            }
            None => None,
        };

        Ok(Box::new(Self {
            backend,
            model,
            mtmd,
            model_id: model_id.to_string(),
            dims,
        }))
    }

    /// **这一枚的维数** —— 运行时从 GGUF 头读回来的（=`n_embd_out`）。
    pub fn dims(&self) -> usize {
        self.dims
    }

    /// **一条 prompt ⇒ 一个向量**。
    fn embed_one(&self, prompt: &str, image: Option<&[u8]>) -> ChatResult<Vec<f32>> {
        let ctx_params = LlamaContextParams::default()
            .with_n_ctx(std::num::NonZeroU32::new(N_CTX))
            .with_n_ubatch(N_UBATCH)
            .with_n_batch(N_CTX)
            // ⚠️ **embeddings + pooling last** —— 这两格是「能出向量」的前提：
            // embeddings 打开才有输出张量，pooling last 才取「最后 token 的
            // 隐状态」（上游口径）。
            .with_embeddings(true)
            .with_pooling_type(LlamaPoolingType::Last);

        let mut ctx = self
            .model
            .new_context(&self.backend, ctx_params)
            .map_err(|e| NeuronError::not_initialized(format!("llama.cpp context init: {e}")))?;

        match image {
            None => {
                // ⚠️ `parse_special = true` ⇒ ⇒ `<embedding>` 走 special 通道
                // （实测 id 248077）；`add_special = true` 与上游 CLI 一致。
                let tokens = self.model.vocab().tokenize(prompt.as_bytes(), true, true);
                if tokens.is_empty() {
                    return Err(NeuronError::invalid_input(
                        "prompt tokenized to zero tokens",
                    ));
                }
                let mut batch = LlamaBatch::new(tokens.len(), 1);
                // ⚠️ **只给末位开 output** —— 池化在图里算（取整条序列的末位），
                // 与 `batch.logits` 无关 ⇒ ⇒ 少开一位就少算一份
                // `n_vocab` 的 logits（长 prompt 时那是几十上百 MB）。
                batch
                    .add_sequence(&tokens, 0, false)
                    .map_err(|e| NeuronError::new(format!("llama batch add: {e}")))?;
                ctx.decode(&mut batch)
                    .map_err(|e| NeuronError::new(format!("llama_decode failed: {e}")))?;
            }
            Some(bytes) => {
                let mtmd_arc = self.mtmd.as_ref().ok_or_else(|| {
                    NeuronError::invalid_input(
                        "this model has no mmproj projector on disk — image input is not supported",
                    )
                })?;
                let mut guard = mtmd_arc
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                // ⚠️ **stb_image 通路** —— llama.cpp 自带的解码器（jpg/png/bmp/gif）
                // ⇒ ⇒ Rust 侧不必再解一遍图。
                let bitmap = MtmdBitmap::from_buffer(&guard, bytes, false).map_err(|e| {
                    NeuronError::invalid_input(format!("image decode failed: {e}"))
                })?;
                let chunks = guard
                    .tokenize(
                        MtmdInputText {
                            text: prompt.to_string(),
                            add_special: true,
                            parse_special: true,
                        },
                        &[&bitmap],
                    )
                    .map_err(|e| {
                        NeuronError::invalid_input(format!("llama.cpp mtmd tokenize: {e}"))
                    })?;
                // ⚠️ `logits_last = true` ⇒ ⇒ 末块至少有一位 output ⇒ ⇒
                // `embd_seq` 一定会被写（否则 `llama_get_embeddings_seq` 拿不到）。
                chunks
                    .eval_chunks(&mut guard, &mut ctx, 0, 0, N_UBATCH as i32, true)
                    .map_err(|e| {
                        NeuronError::new(format!("llama.cpp mtmd eval_chunks: {e}"))
                    })?;
            }
        }

        let emb = ctx.embeddings_seq_ith(0).map_err(|e| {
            NeuronError::new(format!(
                "llama_get_embeddings_seq failed (embeddings not enabled?): {e}"
            ))
        })?;
        Ok(l2_normalize(emb))
    }
}

#[async_trait]
impl EmbeddingRuntime for GgufEmbeddingRuntime {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn EmbeddingRuntime>>
    where
        Self: Sized,
    {
        Self::load_with_roots(model, device, &crate::embedding::embedding_model_roots()).await
    }

    async fn embed(&self, req: EmbeddingRequest) -> ChatResult<EmbeddingResponse> {
        let items = req.input.items();
        // ⚠️ **空输入要响亮拒绝**（与 candle 那两族同口径：一条空文本不是
        // 「一个空向量」，而是「请求写错了」）⇒ ⇒ 空批 与「单条空文本」都拒。
        if items.is_empty() || (items.len() == 1 && items[0].text().is_empty() && !items[0].has_image()) {
            return Err(NeuronError::invalid_input("input cannot be empty"));
        }
        let format = match &req.encoding_format {
            None => EncodingFormat::Float,
            Some(s) => EncodingFormat::parse(s).map_err(NeuronError::invalid_input)?,
        };

        let mut data: Vec<EmbeddingData> = Vec::with_capacity(items.len());
        let mut prompts: Vec<String> = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let (prompt, image) = match item {
                EmbeddingItem::Text(text) => (render_text_prompt(text), None),
                EmbeddingItem::TextImage(ti) => {
                    let prompt = render_image_prompt(ti).map_err(NeuronError::invalid_input)?;
                    let bytes = decode_image_bytes(&ti.image).map_err(NeuronError::invalid_input)?;
                    (prompt, Some(bytes))
                }
            };
            let vector = self.embed_one(&prompt, image.as_deref())?;
            prompts.push(prompt);
            data.push(EmbeddingData {
                object: "embedding".to_string(),
                index,
                embedding: EmbeddingVector::encode(&vector, format),
            });
        }

        let usage = EmbeddingUsage::estimate(&prompts.iter().map(|p| p.as_str()).collect::<Vec<_>>());
        Ok(EmbeddingResponse::new(self.model_id.clone(), data, usage))
    }

    fn list_models(&self) -> Vec<ModelInfo> {
        vec![ModelInfo {
            id: self.model_id.clone(),
            object: "model".to_string(),
            created: chrono::Utc::now().timestamp(),
            owned_by: "neuron".to_string(),
            capabilities: Some(vec!["embedding".to_string()]),
            is_default: None,
        }]
    }

    fn name(&self) -> &str {
        "gguf-embedding"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_text_prompt_matches_upstream_template() {
        assert_eq!(render_text_prompt("hello"), "user\nhello\n<embedding>");
    }

    #[test]
    fn test_image_prompt_requires_exactly_one_media_marker() {
        let ok = EmbeddingTextImage {
            text: "<__media__>".to_string(),
            image: EmbeddingImage::Base64 {
                base64: "AAA=".to_string(),
            },
        };
        assert_eq!(
            render_image_prompt(&ok).unwrap(),
            "user\n<__media__>\n<embedding>"
        );

        // ⚠️ **去掉媒体标记 ⇒ 必须报错** —— 这正是「图被静悄悄丢掉」那一档的
        // 防线。
        let no_marker = EmbeddingTextImage {
            text: "a grid of nine colored squares".to_string(),
            image: EmbeddingImage::Base64 {
                base64: "AAA=".to_string(),
            },
        };
        let err = render_image_prompt(&no_marker).unwrap_err();
        assert!(err.contains("<__media__>"), "error must name the marker: {err}");

        let empty = EmbeddingTextImage {
            text: String::new(),
            image: EmbeddingImage::Base64 {
                base64: "AAA=".to_string(),
            },
        };
        assert!(render_image_prompt(&empty).is_err());
    }

    #[test]
    fn test_l2_normalize_gives_unit_norm() {
        let v = l2_normalize(&[3.0, 4.0]);
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-6, "L2 norm must be 1, got {norm}");
    }

    #[test]
    fn test_discover_gguf_pair_picks_weights_and_projector() {
        let tmp = std::env::temp_dir().join(format!("neuron-gguf-pair-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("mmproj-WeMM-f16.gguf"), b"x".repeat(64)).unwrap();
        std::fs::write(tmp.join("WeMM-Q4_K_M.gguf"), b"x".repeat(128)).unwrap();
        std::fs::write(tmp.join("config.json"), b"{}").unwrap();
        let pair = discover_gguf_pair(&tmp).unwrap();
        assert_eq!(pair.weights.file_name().unwrap(), "WeMM-Q4_K_M.gguf");
        assert_eq!(
            pair.projector.unwrap().file_name().unwrap(),
            "mmproj-WeMM-f16.gguf"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn test_discover_gguf_pair_rejects_safetensors_only_dir() {
        let tmp = std::env::temp_dir().join(format!("neuron-gguf-none-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("model.safetensors"), b"x").unwrap();
        assert!(discover_gguf_pair(&tmp).is_err());
        std::fs::remove_dir_all(&tmp).ok();
    }
}
