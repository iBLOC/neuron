//! Stage 2 —— UMT5-base 文本塔的 candle 移植（**手写**，仓里没有现成模块）。
//!
//! 参考实现：transformers 的 `UMT5EncoderModel`（model_type=umt5），
//! 权重来自 `umt5-base/model.safetensors`（F32，122 个张量）。
//! 口径逐条对着 transformers 的 `modeling_umt5.py`：
//!   * RMSNorm（无 bias，统计量在 fp32 里算）
//!   * 注意力**不缩放**（T5 把 1/sqrt(d) 折进了初始化）
//!   * 相对位置偏置：bidirectional、32 桶、max_distance=128，
//!     且**整叠层共用第 0 层那张表**（HF 的 T5Stack 就是这么算的）
//!   * 前馈是 gated-gelu：gelu_new(wi_0(x)) * wi_1(x)

use std::collections::HashMap;

use candle_core::{D, DType, Device, Error, Result, Tensor};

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
    pub w: HashMap<String, Tensor>,
    pub cfg: Umt5Config,
    /// 逐层中间量的落盘目录（对着 PyTorch 参照逐点对账用；None ＝ 不落盘）
    pub dump_dir: Option<std::path::PathBuf>,
}

impl Umt5Encoder {
    pub fn new(w: HashMap<String, Tensor>, cfg: Umt5Config) -> Self { Self { w, cfg, dump_dir: None } }

    fn dump(&self, name: &str, t: &Tensor) {
        let Some(dir) = &self.dump_dir else { return };
        let Ok(flat) = t.flatten_all() else { return };
        let Ok(vals) = flat.to_vec1::<f32>() else { return };
        let mut bytes = Vec::with_capacity(vals.len() * 4);
        for v in &vals { bytes.extend_from_slice(&v.to_le_bytes()); }
        let _ = std::fs::write(dir.join(format!("rs_{name}.f32")), &bytes);
    }

    fn get(&self, name: &str) -> Result<&Tensor> {
        self.w.get(name).ok_or_else(|| Error::Msg(format!("缺权重 {name}")))
    }

    /// y = x @ W^T（W 是 [out, in]，与 torch.nn.Linear 的权重布局一致）
    fn linear(&self, x: &Tensor, name: &str) -> Result<Tensor> {
        let w = self.get(name)?;
        x.matmul(&w.transpose(D::Minus2, D::Minus1)?)
    }

    /// RMSNorm：统计量在 fp32 里算，再乘 weight（UMT5 的 RMSNorm 没有 bias）
    fn rms(&self, x: &Tensor, name: &str) -> Result<Tensor> {
        let alpha = self.get(name)?;
        candle_nn::ops::rms_norm(x, alpha, self.cfg.eps)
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
            // ⚠️ HF 截的是**含 max_exact 的总值**（上界 num_buckets-1），不是增量
            let v = (max_exact as i64 + v).min((nb - 1) as i64);
            v as usize
        };
        b + offset
    }

    /// 位置偏置表 → (heads, L, L)
    ///
    /// ⚠️ **每一层用自己那张表**（HF 的 `UMT5Attention.forward` 每次都
    /// `self.compute_bias(...)`；本仓这份权重里 12 层**各有一张** 32×12 的表）
    fn position_bias(&self, layer: usize, len: usize) -> Result<Tensor> {
        let name = format!("encoder.block.{layer}.layer.0.SelfAttention.relative_attention_bias.weight");
        let table = self.get(&name)?;
        let heads = self.cfg.num_heads;
        let mut buckets: Vec<u32> = Vec::with_capacity(len * len);
        for i in 0..len {
            for j in 0..len {
                let rel = j as i64 - i as i64;
                buckets.push(Self::rel_bucket(rel, self.cfg.rel_num_buckets, self.cfg.rel_max_distance) as u32);
            }
        }
        let dev = table.device();
        let idx = Tensor::new(buckets.as_slice(), dev)?;
        let vals = table.index_select(&idx, 0)?; // (L*L, heads)
        let vals = vals.reshape((len, len, heads))?;
        // (L, L, heads) → (heads, L, L)：**permute [2,0,1]**
        // ⚠️ 三维里 transpose(0,2) 是**整轴反转** [2,1,0] ⇒ ⇒ 那一格会把 i/j 换掉
        vals.permute(&[2usize, 0, 1][..])
    }

    /// 前向：ids → (L, d_model)
    pub fn forward(&self, ids: &[u64]) -> Result<Tensor> {
        let shared = self.get("shared.weight")?;
        let dev = shared.device();
        let ids32: Vec<u32> = ids.iter().map(|v| *v as u32).collect();
        let idx = Tensor::new(ids32.as_slice(), dev)?;
        let mut x = shared.index_select(&idx, 0)?; // (L, d_model)
        self.dump("embed", &x);
        let len = ids.len();
        let heads = self.cfg.num_heads;
        let d_kv = self.cfg.d_kv;

        for layer in 0..self.cfg.num_layers {
            let p = format!("encoder.block.{layer}");
            // 自注意力（无缩放）
            let bias = self.position_bias(layer, len)?;
            if layer == 0 { self.dump("l0_bias", &bias); }
            let h = self.rms(&x, &format!("{p}.layer.0.layer_norm.weight"))?;
            if layer == 0 { self.dump("l0_norm", &h); }
            let q = self.linear(&h, &format!("{p}.layer.0.SelfAttention.q.weight"))?;
            let k = self.linear(&h, &format!("{p}.layer.0.SelfAttention.k.weight"))?;
            let v = self.linear(&h, &format!("{p}.layer.0.SelfAttention.v.weight"))?;
            if layer == 0 { self.dump("l0_q", &q); self.dump("l0_k", &k); self.dump("l0_v", &v); }
            let q = q.reshape((len, heads, d_kv))?.transpose(D::Minus(3), D::Minus(2))?;
            let k = k.reshape((len, heads, d_kv))?.transpose(D::Minus(3), D::Minus(2))?;
            let v = v.reshape((len, heads, d_kv))?.transpose(D::Minus(3), D::Minus(2))?;
            let scores = q.matmul(&k.transpose(D::Minus2, D::Minus1)?)?; // (heads, L, L)
            let scores = scores.broadcast_add(&bias)?;
            let probs = candle_nn::ops::softmax(&scores, D::Minus1)?;
            let ctx = probs.matmul(&v)?; // (heads, L, d_kv)
            let ctx = ctx.transpose(D::Minus(3), D::Minus(2))?.reshape((len, heads * d_kv))?;
            let o = self.linear(&ctx, &format!("{p}.layer.0.SelfAttention.o.weight"))?;
            if layer == 0 { self.dump("l0_attn", &o); }
            x = (&x + &o)?;
            // 前馈（gated-gelu）
            let h2 = self.rms(&x, &format!("{p}.layer.1.layer_norm.weight"))?;
            if layer == 0 { self.dump("l0_ffnorm", &h2); }
            let w0 = self.linear(&h2, &format!("{p}.layer.1.DenseReluDense.wi_0.weight"))?;
            let w1 = self.linear(&h2, &format!("{p}.layer.1.DenseReluDense.wi_1.weight"))?;
            let ff = (w0.gelu_erf()? * w1)?;
            let ff = self.linear(&ff, &format!("{p}.layer.1.DenseReluDense.wo.weight"))?;
            if layer == 0 { self.dump("l0_ff", &ff); }
            x = (&x + &ff)?;
            if layer == 0 { self.dump("l0_out", &x); }
        }
        self.rms(&x, "encoder.final_layer_norm.weight")
    }

    pub fn device(&self) -> &Device {
        self.get("shared.weight").map(|t| t.device()).unwrap_or(&Device::Cpu)
    }
}
