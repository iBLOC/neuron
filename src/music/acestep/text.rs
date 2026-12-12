//! UMT5-base 文本塔（上游：transformers 的 UMT5EncoderModel）与提示词分词。
//!
//! 口径（对着 transformers 的 modeling_umt5.py 逐条核过）：
//!   * RMSNorm（无 bias，统计量 fp32；先归一化再乘 weight ⇒ 与上游同序）
//!   * 注意力**不缩放**（T5 把 1/sqrt(d) 折进了初始化）
//!   * 相对位置偏置：bidirectional、32 桶、max_distance=128
//!   * 前馈是 gated-gelu：gelu_new(wi_0(x)) * wi_1(x)
//!
//! 每一层各有一张相对位置偏置表（不是整叠层共用第 0 层那张）。

use std::path::Path;

use candle::{DType, Result, Tensor};

use super::ops;
use super::weights::Weights;

#[derive(Debug, Clone)]
pub struct Umt5Config {
    pub d_model: usize,
    pub num_heads: usize,
    pub d_kv: usize,
    pub d_ff: usize,
    pub num_layers: usize,
    pub rel_num_buckets: usize,
    pub rel_max_distance: usize,
    pub eps: f32,
}

impl Default for Umt5Config {
    fn default() -> Self {
        Self {
            d_model: 768,
            num_heads: 12,
            d_kv: 64,
            d_ff: 2048,
            num_layers: 12,
            rel_num_buckets: 32,
            rel_max_distance: 128,
            eps: 1e-6,
        }
    }
}

pub struct Umt5Encoder {
    w: Weights,
    cfg: Umt5Config,
}

impl Umt5Encoder {
    pub fn new(w: Weights, cfg: Umt5Config) -> Result<Self> {
        Ok(Self { w, cfg })
    }

    pub fn config(&self) -> &Umt5Config {
        &self.cfg
    }

    fn get(&self, name: &str) -> Result<Tensor> {
        self.w.tf32(name)
    }

    /// y = x @ W^T (+ b)
    ///
    /// ⚠️ **UMT5 这个 checkpoint 的线性层没有 bias**（只有 .weight）
    /// ⇒ ⇒ bias 按**有就用、没有就不加**处理 ⇒ ⇒ 不许硬取 .bias。
    fn linear(&self, x: &Tensor, name: &str) -> Result<Tensor> {
        let w = self.get(&format!("{name}.weight"))?;
        let b = self.w.get(&format!("{name}.bias")).ok().cloned();
        ops::linear(x, &w, b.as_ref())
    }

    /// T5 的 RMSNorm（无 bias）：先在 fp32 里归一化，再乘 weight（与上游同序）
    fn rms(&self, x: &Tensor, name: &str) -> Result<Tensor> {
        let w = self.get(name)?;
        let n = ops::rms_norm(x, self.cfg.eps as f64)?;
        n.broadcast_mul(&w)
    }

    /// T5 式相对位置分桶（bidirectional）
    fn rel_bucket(rel: i64, num_buckets: usize, max_distance: usize) -> usize {
        let nb = num_buckets / 2;
        let mut offset = 0usize;
        if rel > 0 {
            offset = nb;
        }
        let rel = rel.unsigned_abs() as usize;
        let max_exact = nb / 2;
        let b = if rel < max_exact {
            rel
        } else {
            let v = ((rel as f64 / max_exact as f64).ln()
                / (max_distance as f64 / max_exact as f64).ln()
                * (nb - max_exact) as f64) as i64;
            // HF 截的是**含 max_exact 的总值**（上界 num_buckets-1），不是增量
            let v = (max_exact as i64 + v).min((nb - 1) as i64);
            v as usize
        };
        b + offset
    }

    /// 位置偏置表 → (heads, L, L)
    fn position_bias(&self, layer: usize, len: usize) -> Result<Tensor> {
        let name = format!(
            "encoder.block.{layer}.layer.0.SelfAttention.relative_attention_bias.weight"
        );
        let table = self.get(&name)?;
        let heads = self.cfg.num_heads;
        let mut buckets: Vec<u32> = Vec::with_capacity(len * len);
        for i in 0..len {
            for j in 0..len {
                let rel = j as i64 - i as i64;
                buckets.push(
                    Self::rel_bucket(rel, self.cfg.rel_num_buckets, self.cfg.rel_max_distance)
                        as u32,
                );
            }
        }
        let dev = table.device();
        let idx = Tensor::new(buckets.as_slice(), dev)?;
        let vals = table.index_select(&idx, 0)?; // (L*L, heads)
        let vals = vals.reshape((len, len, heads))?;
        // (L, L, heads) → (heads, L, L)：**permute [2,0,1]**
        // 三维里 transpose(0,2) 是**整轴反转** [2,1,0] ⇒ ⇒ 那一格会把 i/j 换掉
        vals.permute(&[2usize, 0, 1][..])
    }

    /// ids → (L, d_model)
    pub fn forward(&self, ids: &[u32]) -> Result<Tensor> {
        let shared = self.get("shared.weight")?;
        let dev = shared.device();
        let idx = Tensor::new(ids, dev)?;
        let mut x = shared.index_select(&idx, 0)?; // (L, d_model)
        let len = ids.len();
        let heads = self.cfg.num_heads;
        let d_kv = self.cfg.d_kv;

        for layer in 0..self.cfg.num_layers {
            let p = format!("encoder.block.{layer}");
            let bias = self.position_bias(layer, len)?;
            let h = self.rms(&x, &format!("{p}.layer.0.layer_norm.weight"))?;
            let q = self.linear(&h, &format!("{p}.layer.0.SelfAttention.q"))?;
            let k = self.linear(&h, &format!("{p}.layer.0.SelfAttention.k"))?;
            let v = self.linear(&h, &format!("{p}.layer.0.SelfAttention.v"))?;
            // ⚠️ transpose 之后**必须** contiguous：candle 的 matmul 只吃连续张量
            let q = q.reshape((len, heads, d_kv))?.transpose(0, 1)?.contiguous()?;
            let k = k.reshape((len, heads, d_kv))?.transpose(0, 1)?.contiguous()?;
            let v = v.reshape((len, heads, d_kv))?.transpose(0, 1)?.contiguous()?;
            let scores = q.matmul(&k.transpose(2, 1)?)?; // (heads, L, L)
            let scores = scores.broadcast_add(&bias)?;
            let probs = candle_nn::ops::softmax(&scores, 2)?;
            let ctx = probs.matmul(&v)?; // (heads, L, d_kv)
            let ctx = ctx.transpose(0, 1)?.reshape((len, heads * d_kv))?;
            let o = self.linear(&ctx, &format!("{p}.layer.0.SelfAttention.o"))?;
            x = ops::add(&x, &o)?;
            let h2 = self.rms(&x, &format!("{p}.layer.1.layer_norm.weight"))?;
            let w0 = self.linear(&h2, &format!("{p}.layer.1.DenseReluDense.wi_0"))?;
            let w1 = self.linear(&h2, &format!("{p}.layer.1.DenseReluDense.wi_1"))?;
            // ⚠️ 上游 umt5-base.config.json 写着 `dense_act_fn = "gelu_new"`
            // ⇒ ⇒ 是 **tanh 近似**，不是精确 erf ⇒ ⇒ 两者差 ~1e-3（绝对）。
            let ff = ops::mul(&ops::gelu_new(&w0)?, &w1)?;
            let ff = self.linear(&ff, &format!("{p}.layer.1.DenseReluDense.wo"))?;
            x = ops::add(&x, &ff)?;
        }
        self.rms(&x, "encoder.final_layer_norm.weight")
    }
}

/// 上游 get_text_embeddings_null 的 temperature 腿：
/// 对第 8、9 层的 SelfAttention.q **输出**乘 0.01。
/// 线性层「输出乘 tau」≡「权重与偏置都乘 tau」⇒ 用缩放权重复刻。
pub fn umt5_with_null_temperature(w: Weights, tau: f64, layers: &[usize]) -> Result<Weights> {
    let mut factors: Vec<(String, f64)> = Vec::new();
    for l in layers {
        for tail in ["weight", "bias"] {
            let name = format!("encoder.block.{l}.layer.0.SelfAttention.q.{tail}");
            // ⚠️ 这个 checkpoint 的注意力线性层**没有 bias**
            // ⇒ ⇒ 只缩放**实际存在**的那几件 ⇒ ⇒ 不许硬塞一个不存在的名字。
            if w.has(&name) {
                factors.push((name, tau));
            }
        }
    }
    let refs: Vec<(&str, f64)> = factors.iter().map(|(n, f)| (n.as_str(), *f)).collect();
    w.with_scaled(&refs)
}

/// 提示词分词：UMT5 的 tokenizer.json（HF 格式，仓内 umt5-base.tokenizer.json）
pub struct PromptTokenizer {
    tok: tokenizers::Tokenizer,
}

impl PromptTokenizer {
    pub fn from_file(path: &Path) -> Result<Self> {
        let tok = tokenizers::Tokenizer::from_file(path)
            .map_err(|e| candle::Error::Msg(format!("载入 UMT5 分词器失败: {e}")))?;
        Ok(Self { tok })
    }

    /// 与上游 tokenizer(texts, padding=True, truncation=True, max_length=N) 对齐：
    /// 单条文本 ⇒ 无 padding ⇒ 普通编码后截断。
    pub fn encode(&self, text: &str, max_len: usize) -> Result<Vec<u32>> {
        let enc = self
            .tok
            .encode(text, true)
            .map_err(|e| candle::Error::Msg(format!("分词失败: {e}")))?;
        let mut ids: Vec<u32> = enc.get_ids().to_vec();
        ids.truncate(max_len);
        Ok(ids)
    }
}

/// 空提示词也要有一个 attention_mask（全 1）
pub fn ones_mask(len: usize, dev: &candle::Device) -> Result<Tensor> {
    Tensor::ones((1, len), DType::U32, dev)
}
