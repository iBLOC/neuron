//! **GGUF 向量化权重目录的解析与模型形态判定**（纯函数层，零 env 读取）。
//!
//! ⚠️ **为什么是「纯函数 + 零 env」**（与 ASR 那条腿同形，2026-12-12）——
//! 这一层要回答的问题是「**盘上这堆文件是什么**」⇒ ⇒ 判据必须能**不带权重**
//! 地单测它 ⇒ ⇒ 不许在这里读 env。
//!
//! ⚠️ **两个新家族（2026-12-12）** —— 这一刀新接两族**解码器型**向量化：
//!   * **Qwen/Qwen3-Embedding-0.6B**（阿里，Apache-2.0）—— 官方 GGUF
//!     （Qwen/Qwen3-Embedding-0.6B-GGUF，q8_0／f16）⇒ ⇒ **池化＝末位
//!     token**（官方 last_token_pool）＋ **L2 归一化** ＋ **MRL**
//!     （32–1024 维可裁）＋ **instruction 感知**。
//!   * **tencent/WeMM-Embedding-2B**（腾讯微信视觉团队，Apache-2.0）——
//!     **通用多模态**向量化（文本／图像／视频／视觉文档／交错输入）⇒ ⇒
//!     官方口径逐字：last-layer hidden state at the dedicated embedding
//!     token position, followed by L2 normalization ⇒ ⇒ **池化＝末位 token**
//!     ＋ **L2 归一化** ＋ **MRL**（64–2048 维可裁）＋ **视觉投影器成对**。
//!
//! ⚠️ **与既有 BERT 族的那条腿的差别（承重）** ——
//! MiniLM／BGE／E5／GTE 是 **BERT 族**（双向编码器）⇒ ⇒ 池化是 **mean 或
//! CLS**；而这两族是 **解码器型**（Qwen3 骨干）⇒ ⇒ 池化是 **末位 token**
//! ⇒ ⇒ **两族不许共用一把尺** ⇒ ⇒ 判定必须**分族**，不许「见到 .gguf 就
//! 按 mean 池化」⇒ ⇒ 那会让向量与上游**逐值不一致**（而失败长得像成功）。

use std::path::{Path, PathBuf};

/// **GGUF 向量化的模型形态** —— 这一族两枚的**池化口径相同**（末位 token
/// ＋ L2 归一化），但**输入面不同**（一族纯文本、一族多模态）⇒ ⇒ 这里
/// 只记**形态**，不记引擎。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GgufEmbeddingShape {
    /// **Qwen3-Embedding 家族** —— 纯文本、instruction 感知、MRL。
    ///
    /// ⚠️ **instruction 感知是这一族的标志**（官方模型卡逐字：Instruction
    /// Aware: Yes）⇒ ⇒ 查询侧要带 Instruct 前缀 ⇒ ⇒ **不带 ⇒ ⇒ 检索性能掉
    /// 1%–5%**（官方实测）⇒ ⇒ 但**文档侧不带**。
    Qwen3Embedding,
    /// **WeMM-Embedding 家族** —— 多模态（文本／图像／视频／视觉文档）。
    ///
    /// ⚠️ **视觉投影器是成对的一半**（与 Qwen3-ASR 那条腿同形）⇒ ⇒
    /// **只有文本 GGUF 而没有 mmproj** ⇒ ⇒ 图像输入**必然失败**
    /// ⇒ ⇒ 加载面必须**响亮地**说「缺投影器」，不许悄悄退化成纯文本。
    WemmEmbedding,
}

impl GgufEmbeddingShape {
    /// **这一族吃不吃图像**（部署真相那一轴）。
    pub fn supports_images(&self) -> bool {
        matches!(self, Self::WemmEmbedding)
    }

    /// **这一族的池化口径**（逐字：末位 token）。
    pub fn pooling(&self) -> &'static str {
        "last"
    }

    /// **这一族的引擎标识**（/v1/models 与能力目录共用的那个字符串）。
    pub fn engine_impl(&self) -> &'static str {
        "llamacpp"
    }
}

/// **投影器那一份的三个名字约定**（逐字对齐 llama.cpp 的 HF 转换口径，
/// 与 ASR 那条腿 resolve_asr_gguf_pair **同款**）。
fn is_projector_gguf(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("mmproj-") || lower == "mmproj.gguf" || lower == "model.mmproj.gguf"
}

/// 目录里全部 gguf 文件（文件名 ＋ 路径），排序后返回 —— 纯函数。
fn list_gguf_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| {
                    let path = e.path();
                    if !path.is_file() {
                        return None;
                    }
                    let is_gguf = path
                        .extension()
                        .and_then(|x| x.to_str())
                        .map(|x| x.eq_ignore_ascii_case("gguf"))
                        .unwrap_or(false);
                    if !is_gguf {
                        return None;
                    }
                    let name = e.file_name().to_string_lossy().to_string();
                    Some((name, path))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// **这个目录里有没有「文本 GGUF」**（投影器不算）—— 纯函数，零 env 读取。
pub fn has_embedding_text_gguf(dir: &Path) -> bool {
    list_gguf_files(dir)
        .into_iter()
        .any(|(name, _)| !is_projector_gguf(&name))
}

/// **这个目录里有没有「视觉投影器」** —— 纯函数，零 env 读取。
pub fn has_embedding_projector_gguf(dir: &Path) -> bool {
    list_gguf_files(dir)
        .into_iter()
        .any(|(name, _)| is_projector_gguf(&name))
}

/// **GGUF 向量化的一对权重**（文本 ＋ 投影器）—— 与 ASR 那条腿
/// AsrGgufPair **同款形状**。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingGgufPair {
    /// **文本模型**（解码器那一半）。
    pub text: PathBuf,
    /// **视觉投影器**（多模态那一半）—— **纯文本家族是 None**。
    pub projector: Option<PathBuf>,
}

/// **成对 GGUF 的解析器** —— 纯函数，零 env 读取。
///
/// ⚠️ **口径**（逐条有理由，与 ASR 那条腿同款）：
///   · 文本那一份 ⇒ ⇒ **恰好一份**（多于一份 ⇒ **不猜** ⇒ ⇒ 报歧义）；
///     若目录里有 model.gguf ⇒ ⇒ 它优先（llama.cpp 的通用约定）。
///   · 投影器那一份 ⇒ ⇒ **零份或一份**（零份 ⇒ ⇒ **纯文本家族**合法的
///     「单件」形态；多于一份 ⇒ ⇒ 报歧义）。
pub fn resolve_embedding_gguf_pair(dir: &Path) -> Result<EmbeddingGgufPair, String> {
    let files = list_gguf_files(dir);
    let mut text: Vec<PathBuf> = files
        .iter()
        .filter(|(name, _)| !is_projector_gguf(name))
        .map(|(_, path)| path.clone())
        .collect();
    let mut projector: Vec<PathBuf> = files
        .iter()
        .filter(|(name, _)| is_projector_gguf(name))
        .map(|(_, path)| path.clone())
        .collect();

    let text_path = match text.len() {
        0 => {
            return Err(format!(
                "no text GGUF in {} (a GGUF embedding model ships as a text model; \
                 the multimodal family additionally ships mmproj-*.gguf)",
                dir.display()
            ));
        }
        1 => text.remove(0),
        _ => {
            let generic: Vec<&PathBuf> = text
                .iter()
                .filter(|path| {
                    path.file_name()
                        .map(|n| n.to_string_lossy().eq_ignore_ascii_case("model.gguf"))
                        .unwrap_or(false)
                })
                .collect();
            if generic.len() == 1 {
                generic[0].clone()
            } else {
                return Err(format!(
                    "ambiguous GGUF embedding weights in {}: {} text GGUFs ({}) — pick one by hand",
                    dir.display(),
                    text.len(),
                    text.iter()
                        .map(|p| {
                            p.file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default()
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    };

    let projector_path = match projector.len() {
        0 => None,
        1 => Some(projector.remove(0)),
        _ => {
            return Err(format!(
                "ambiguous GGUF embedding projector in {}: {} mmproj GGUFs ({}) — pick one by hand",
                dir.display(),
                projector.len(),
                projector
                    .iter()
                    .map(|p| {
                        p.file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    };

    Ok(EmbeddingGgufPair {
        text: text_path,
        projector: projector_path,
    })
}

/// **从「模型 id」判这一枚是哪一族的**（纯函数，零 env、零磁盘）。
///
/// ⚠️ **口径来自官方仓库 id**（不是猜）：
///   · Qwen/Qwen3-Embedding-* ⇒ ⇒ Qwen3Embedding；
///   · tencent/WeMM-Embedding-*（HF）／Tencent-Hunyuan/WeMM-Embedding-*
///     （ModelScope）⇒ ⇒ WemmEmbedding。
///
/// ⚠️ **两族都不认识 ⇒ ⇒ None** ⇒ ⇒ 注册面**不注册** ⇒ ⇒ 「这一枚没有
/// 向量化引擎」是**如实说的**，不是「加载了但算错」。
pub fn shape_for_model_id(model_id: &str) -> Option<GgufEmbeddingShape> {
    let id = model_id.trim().to_ascii_lowercase();
    if id.is_empty() {
        return None;
    }
    // ⚠️ **仓 id 的最后一段也算**（Qwen/Qwen3-Embedding-0.6B ⇒ ⇒
    // qwen3-embedding-0.6b）⇒ ⇒ 两种写法都认。
    let tail = id.rsplit('/').next().unwrap_or(&id);
    for candidate in [id.as_str(), tail] {
        if candidate.contains("qwen3-embedding") {
            return Some(GgufEmbeddingShape::Qwen3Embedding);
        }
        if candidate.contains("wemm-embedding") {
            return Some(GgufEmbeddingShape::WemmEmbedding);
        }
    }
    None
}

/// **这一族需要多少内存预算**（注册面那个账本数字）—— 纯函数。
///
/// ⚠️ **数字的口径**（按权重规格估，不是实测 RSS）：
///   · **Qwen3-Embedding-0.6B**（q8_0 文本 GGUF 约 596 MB）⇒ ⇒ **1.2 GB**；
///   · **WeMM-Embedding-2B**（**Q8_0** 文本约 2.55 GB ＋ f16 投影器约 0.67 GB）
///     ⇒ ⇒ **4.5 GB**（Q8_0 是**默认档** —— 逐值对账显示残差由量化主导，
///     Q8_0 把文本余弦从 0.985 提到 0.9996、图像从 0.977 提到 0.995；
    ///     **部署档（Q8_0）在仓里的确定性测试图上重测**：文本 **0.99955**、
    ///     纯图像 **0.99905**、图像＋文本 **0.99927** ⇒ ⇒ 两侧令牌数逐字一致）。
///
/// ⚠️ **为什么给得比权重本身大**：GGUF 载入后还有 **KV cache ＋ 计算图
/// ＋ 视觉塔的中间张量** ⇒ ⇒ 只按文件大小记账 ⇒ ⇒ 真机上会在**加载中途**
/// OOM ⇒ ⇒ 那一格就变成「失败长得像成功」。
pub fn memory_budget_for_shape(shape: GgufEmbeddingShape) -> u64 {
    match shape {
        GgufEmbeddingShape::Qwen3Embedding => 1_200_000_000,
        GgufEmbeddingShape::WemmEmbedding => 4_500_000_000,
    }
}

/// **instruction 前缀**（Qwen3-Embedding 家族）—— 纯函数。
///
/// ⚠️ **逐字对齐官方**（QwenLM/Qwen3-Embedding README 逐字）：
///     f'Instruct: {task_description}\nQuery:{query}'
/// ⚠️ **注意 Query: 后面没有空格**（官方逐字）⇒ ⇒ 抄错就是错值。
pub fn qwen3_instruct_prefix(task_description: &str) -> String {
    format!("Instruct: {task_description}\nQuery:")
}

/// **WeMM 家族的 prompt 模板**（纯函数）—— 逐字对齐**官方**那份
/// `embedding_chat_template.jinja` ＋ 官方 tokenizer 的实测。
///
/// ⚠️⚠️ **逐字口径（实测，别照抄社区转换仓的 README）** —— 官方模板的
/// 四种内容形状逐字是：
///     text      : <|im_start|>user\n{text}<|im_end|><embedding>
///     image     : <|im_start|>user<|vision_start|>…<|vision_end|><|im_end|><embedding>
///     image+text: <|im_start|>user<|vision_start|>…<|vision_end|>{text}<|im_end|><embedding>
///     video     : <|im_start|>user\n<|video_pad|><|im_end|><embedding>
///
/// ⚠️ **社区转换仓 README 写的末尾是 `<|im_end|>\n<embedding>`（多一个换行）**
/// ⇒ ⇒ 官方 tokenizer 的 normalizer（`Replace(Regex("\n$"),"")` ＋ NFC）
/// 会把末尾那个换行**吃掉** ⇒ ⇒ 照 README 抄就会**多出一个** `<embedding>`
/// 控制令牌 ⇒ ⇒ 池化到的位置就错了 ⇒ ⇒ 向量与上游不一致 ⇒ ⇒ 而失败
/// 长得像成功。
///
/// ⚠️ **实测令牌数（官方 reference 那一侧逐个数出来的）** ——
///   · 纯图像 256×256 ⇒ **70** 个（`<|im_start|>` ＋ `user` ＋
///     `<|vision_start|>` ＋ **64** 个 `<|image_pad|>` ＋ `<|vision_end|>` ＋
///     `<|im_end|>` ＋ `<embedding>`）；
///   · 图像 ＋ 文本（caption＝「hello world」）⇒ **72** 个（视觉块后**紧跟**
///     文本，中间**没有**换行）；
///   · 纯图像 768×768 ⇒ **582** 个（**576** 个 `<|image_pad|>`）。
///
/// ⚠️ **`<embedding>` 是控制令牌**（id 248077）⇒ ⇒ 分词时**必须**
/// `parse_special = true` ⇒ ⇒ 否则它会被切成普通子词 ⇒ ⇒ 位置全错。
///
pub fn wemm_prompt(text: &str) -> String {
    format!(
        "<|im_start|>user\n{text}<|im_end|><embedding>"
    )
}

/// **WeMM 的图像 prompt**（纯函数）—— `<__media__>` 是 llama.cpp 的 mtmd
/// 媒体标记（mtmd 自己会补视觉起止令牌）⇒ ⇒ 与上游逐字一致。
pub fn wemm_image_prompt() -> &'static str {
    "<|im_start|>user<__media__><|im_end|><embedding>"
}

/// **图像 ＋ 文本**时那半截（纯函数）—— 官方 processor 实测逐字：文本
/// **紧跟**视觉块（中间没有换行）⇒ ⇒ 而视觉块在 llama.cpp 侧就是 mtmd
/// 的媒体标记。
pub fn wemm_media_marker_with(text: &str) -> String {
    format!("<__media__>{text}")
}
/// **这一族「查询侧」要不要带 instruction 前缀** —— 纯函数。
///
/// ⚠️ **只有 Qwen3-Embedding 家族带**（WeMM 官方逐字：No system turn,
/// no instruction; queries and documents are encoded the same way）。
pub fn shape_uses_instruction(shape: GgufEmbeddingShape) -> bool {
    matches!(shape, GgufEmbeddingShape::Qwen3Embedding)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static N: AtomicUsize = AtomicUsize::new(0);

    fn tmp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "neuron-embedding-gguf-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_two_families_are_told_apart_by_their_official_repo_ids() {
        // ⚠️ **夹具一律用官方仓库里真有的 id**（写不存在的 id ⇒ ⇒ 判据会绿成假象）。
        assert_eq!(
            shape_for_model_id("Qwen/Qwen3-Embedding-0.6B"),
            Some(GgufEmbeddingShape::Qwen3Embedding)
        );
        assert_eq!(
            shape_for_model_id("tencent/WeMM-Embedding-2B"),
            Some(GgufEmbeddingShape::WemmEmbedding)
        );
        // ⚠️ **ModelScope 的仓 id 也认**（Tencent-Hunyuan/…）。
        assert_eq!(
            shape_for_model_id("Tencent-Hunyuan/WeMM-Embedding-2B"),
            Some(GgufEmbeddingShape::WemmEmbedding)
        );
        // ⚠️ **负控**：不认识的那一枚 ⇒ ⇒ None（不许「默认当 Qwen3 家族」）。
        assert_eq!(shape_for_model_id("all-minilm-l6-v2"), None);
        assert_eq!(shape_for_model_id(""), None);
    }

    #[test]
    fn the_two_families_sit_on_different_input_axes() {
        // 部署真相那一轴：WeMM 吃图像，Qwen3-Embedding 不吃。
        assert!(GgufEmbeddingShape::WemmEmbedding.supports_images());
        assert!(!GgufEmbeddingShape::Qwen3Embedding.supports_images());
        // 两族的池化口径都是末位 token。
        assert_eq!(GgufEmbeddingShape::Qwen3Embedding.pooling(), "last");
        assert_eq!(GgufEmbeddingShape::WemmEmbedding.pooling(), "last");
    }

    #[test]
    fn the_wemm_prompt_is_byte_exact_with_the_reference_processor() {
        // ⚠️ **逐字**（那份 GGUF 转换 README 逐字）：
        //     text:  <|im_start|>user\n{text}<|im_end|>\n<embedding>
        // ⇒ ⇒ 少一个字符都错位 ⇒ ⇒ 池化到的位置就变了 ⇒ ⇒ 向量不对。
        assert_eq!(
            wemm_prompt("hello"),
            "<|im_start|>user\nhello<|im_end|><embedding>"
        );
        // ⚠️ **图像那一支**（`<__media__>` 是 llama.cpp 的 mtmd 媒体标记）。
        assert_eq!(
            wemm_image_prompt(),
            "<|im_start|>user<__media__><|im_end|><embedding>"
        );
    }

    #[test]
    fn the_instruction_prefix_is_byte_exact_with_the_official_recipe() {
        // ⚠️ **逐字**：官方是 Instruct: {task}\nQuery:{query} ⇒ ⇒
        // Query: 后面**没有空格**。
        assert_eq!(
            qwen3_instruct_prefix("Given a web search query, retrieve relevant passages"),
            "Instruct: Given a web search query, retrieve relevant passages\nQuery:"
        );
        // ⚠️ **只有 Qwen3-Embedding 家族带 instruction**（WeMM 官方逐字不带）。
        assert!(shape_uses_instruction(GgufEmbeddingShape::Qwen3Embedding));
        assert!(!shape_uses_instruction(GgufEmbeddingShape::WemmEmbedding));
    }

    #[test]
    fn a_text_only_dir_resolves_to_a_pair_without_a_projector() {
        let dir = tmp_dir();
        fs::write(dir.join("model.gguf"), b"x").unwrap();
        let pair = resolve_embedding_gguf_pair(&dir).unwrap();
        assert!(pair.text.ends_with("model.gguf"));
        assert!(pair.projector.is_none());
        assert!(has_embedding_text_gguf(&dir));
        assert!(!has_embedding_projector_gguf(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_multimodal_dir_resolves_to_the_pair_and_the_projector_is_told_apart() {
        let dir = tmp_dir();
        fs::write(dir.join("model.gguf"), b"x").unwrap();
        fs::write(dir.join("mmproj-model-f16.gguf"), b"x").unwrap();
        let pair = resolve_embedding_gguf_pair(&dir).unwrap();
        assert!(pair.text.ends_with("model.gguf"));
        // ⚠️ **投影器不许被当成文本模型**（那会让「图像输入」变成「拿投影器
        // 当解码器加载」⇒ ⇒ 失败长得像成功）。
        assert!(pair
            .projector
            .as_ref()
            .unwrap()
            .ends_with("mmproj-model-f16.gguf"));
        assert!(has_embedding_text_gguf(&dir));
        assert!(has_embedding_projector_gguf(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_dir_fails_loudly_instead_of_picking_something() {
        let dir = tmp_dir();
        let err = resolve_embedding_gguf_pair(&dir).unwrap_err();
        assert!(err.contains("no text GGUF"), "got: {err}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_text_ggufs_are_refused_rather_than_guessed() {
        let dir = tmp_dir();
        fs::write(dir.join("a.gguf"), b"x").unwrap();
        fs::write(dir.join("b.gguf"), b"x").unwrap();
        let err = resolve_embedding_gguf_pair(&dir).unwrap_err();
        assert!(err.contains("ambiguous"), "got: {err}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// **WeMM 的 prompt 逐字口径**（官方模板 ＋ 官方 tokenizer 实测）——
    /// 判据是**逐字相等**，不是「差不多」。
    #[test]
    fn wemm_prompts_match_the_official_template_byte_for_byte() {
        assert_eq!(
            wemm_prompt("hello world"),
            "<|im_start|>user\nhello world<|im_end|><embedding>"
        );
        assert_eq!(
            wemm_image_prompt(),
            "<|im_start|>user<__media__><|im_end|><embedding>"
        );
        assert_eq!(wemm_media_marker_with("hello world"), "<__media__>hello world");
    }

    /// **图像 ＋ 文本**：视觉块与文本之间**没有换行**（官方模板实测）——
    /// 官方那 72 个令牌的顺序是「视觉块 → 文本 → `<|im_end|>` → `<embedding>`」
    /// ⇒ ⇒ 多插一个换行就错位。
    #[test]
    fn wemm_image_plus_text_keeps_the_caption_right_after_the_vision_block() {
        let prompt = format!(
            "<|im_start|>user{}<|im_end|><embedding>",
            wemm_media_marker_with("hello world")
        );
        assert_eq!(
            prompt,
            "<|im_start|>user<__media__>hello world<|im_end|><embedding>"
        );
        assert!(
            !prompt.contains("<__media__>\n"),
            "官方模板里视觉块与文本之间没有换行"
        );
    }

    #[test]
    fn the_budgets_are_ordered_and_the_multimodal_one_is_the_heavier() {
        let qwen3 = memory_budget_for_shape(GgufEmbeddingShape::Qwen3Embedding);
        let wemm = memory_budget_for_shape(GgufEmbeddingShape::WemmEmbedding);
        assert!(wemm > qwen3);
        assert!(qwen3 >= 1_000_000_000);
        assert!(wemm >= 4_000_000_000);
    }
}
