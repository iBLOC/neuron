//! # 张量 → 放置单元（block）
//!
//! 放置面不落盘任何新格式 ⇒ ⇒ 块划分**在运行期从 safetensors 头推导**：
//!
//! - **词嵌入块**：model.embed_tokens.weight（tied 模型时它同时是 lm_head）
//! - **独立 lm_head 块**：lm_head.weight（只在 untie 时存在）
//! - **末层 norm 块**：model.norm.weight
//! - **层块**：model.layers.{i}.* —— 一层一块
//! - **其余**：归进 Other 块（不属于任何已知族）
//!
//! 为什么是「一层一块」：稠密模型每一层每个 token 都要用 ⇒ ⇒ 层的访问顺序是
//! **确定的** ⇒ ⇒ 预取下一层不需要预测器（Magnitude 那种 expert 预测器在
//! 手机 UFS 上不成立，见设计文档）。

use crate::placement::index::{TensorMeta, WeightIndex};

/// 放置单元的种类。**Ord 决定 canonical 顺序**（也是驻留填充顺序）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlockKind {
    /// 词嵌入（tied 模型时兼作输出投影）。
    Embedding,
    /// 独立的输出投影（untie 时才有）。
    LmHead,
    /// 末层 RMSNorm。
    Norm,
    /// 一层一块。
    Layer(u32),
    /// 不认识的张量归这里。
    Other,
}

impl BlockKind {
    /// **热块**：每个 token 都要用 ⇒ ⇒ 装不下就得按需读（每 token 多读一遍）。
    pub fn is_hot(self) -> bool {
        matches!(self, BlockKind::Embedding | BlockKind::LmHead | BlockKind::Norm)
    }

    pub fn name(self) -> String {
        match self {
            BlockKind::Embedding => "embedding".to_string(),
            BlockKind::LmHead => "lm_head".to_string(),
            BlockKind::Norm => "norm".to_string(),
            BlockKind::Layer(i) => format!("layer.{i}"),
            BlockKind::Other => "other".to_string(),
        }
    }
}

/// 一个放置单元。
#[derive(Debug, Clone)]
pub struct Block {
    pub kind: BlockKind,
    pub tensors: Vec<TensorMeta>,
    /// 这一块的权重字节（张量字节之和）。
    pub bytes: u64,
    /// 读这一块时的**连续字节跨度**（文件内绝对区间 [start, end)）。
    ///
    /// HF 导出的 safetensors 里同一层的张量是连续的 ⇒ ⇒ 一次读即可。
    /// 若不连续 ⇒ ⇒ 跨度里会含空洞 ⇒ ⇒ 那部分字节**也会被读**，且**计入读盘字节**
    /// （口径如实，不假装只读了张量本身）。
    pub span: (u64, u64),
}

impl Block {
    pub fn span_len(&self) -> u64 {
        self.span.1.saturating_sub(self.span.0)
    }

    /// 按名字找张量（精确匹配）。
    pub fn tensor(&self, name: &str) -> Option<&TensorMeta> {
        self.tensors.iter().find(|t| t.name == name)
    }
}

/// 一次模型的全部放置单元。
#[derive(Debug, Clone)]
pub struct BlockSet {
    /// canonical 顺序：Embedding → LmHead → Norm → Layer(0..) → Other。
    pub blocks: Vec<Block>,
}

impl BlockSet {
    /// 从头索引推导块划分。
    pub fn from_index(index: &WeightIndex) -> BlockSet {
        let mut embedding: Vec<TensorMeta> = Vec::new();
        let mut lm_head: Vec<TensorMeta> = Vec::new();
        let mut norm: Vec<TensorMeta> = Vec::new();
        let mut layers: std::collections::BTreeMap<u32, Vec<TensorMeta>> =
            std::collections::BTreeMap::new();
        let mut other: Vec<TensorMeta> = Vec::new();

        for t in &index.tensors {
            match classify(&t.name) {
                Some(BlockKind::Embedding) => embedding.push(t.clone()),
                Some(BlockKind::LmHead) => lm_head.push(t.clone()),
                Some(BlockKind::Norm) => norm.push(t.clone()),
                Some(BlockKind::Layer(i)) => layers.entry(i).or_default().push(t.clone()),
                _ => other.push(t.clone()),
            }
        }

        let mut blocks: Vec<Block> = Vec::new();
        let mut push = |kind: BlockKind, tensors: Vec<TensorMeta>| {
            if tensors.is_empty() {
                return;
            }
            let bytes = tensors.iter().map(|t| t.len).sum();
            let start = tensors.iter().map(|t| t.offset).min().unwrap_or(0);
            let end = tensors.iter().map(|t| t.end()).max().unwrap_or(0);
            blocks.push(Block {
                kind,
                tensors,
                bytes,
                span: (start, end),
            });
        };
        push(BlockKind::Embedding, embedding);
        push(BlockKind::LmHead, lm_head);
        push(BlockKind::Norm, norm);
        for (i, tensors) in layers {
            push(BlockKind::Layer(i), tensors);
        }
        push(BlockKind::Other, other);

        BlockSet { blocks }
    }

    pub fn position(&self, kind: BlockKind) -> Option<usize> {
        self.blocks.iter().position(|b| b.kind == kind)
    }

    pub fn total_bytes(&self) -> u64 {
        self.blocks.iter().map(|b| b.bytes).sum()
    }

    pub fn layer_count(&self) -> usize {
        self.blocks
            .iter()
            .filter(|b| matches!(b.kind, BlockKind::Layer(_)))
            .count()
    }
}

/// 名字 → 块种类。**只认 Qwen2 家族那套命名**（其余归 Other，不猜）。
fn classify(name: &str) -> Option<BlockKind> {
    match name {
        "model.embed_tokens.weight" => return Some(BlockKind::Embedding),
        "lm_head.weight" => return Some(BlockKind::LmHead),
        "model.norm.weight" => return Some(BlockKind::Norm),
        _ => {}
    }
    if let Some(rest) = name.strip_prefix("model.layers.") {
        if let Some((idx, _tail)) = rest.split_once('.') {
            if let Ok(i) = idx.parse::<u32>() {
                return Some(BlockKind::Layer(i));
            }
        }
    }
    None
}
