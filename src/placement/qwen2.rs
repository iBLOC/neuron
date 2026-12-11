//! # 分层流式 Qwen2 前向（candle 腿）
//!
//! 这是「**第一刀**」的落点：一个**逐层取权重、逐层放**的 Qwen2 推理路径。
//!
//! ## 与产品腿的差别（这一刀的实质）
//!
//! - 产品腿（crate::llm::candle_runtime）：建模型时**一次性把全部权重物化**
//!   （mmap 只是惰性映射，candle 的 SimpleBackend::get 立刻拷贝）⇒ ⇒ 1 GB 的
//!   权重在 F32 下占 2 GB RAM。
//! - 这一刀：按**驻留预算**决定哪些块常驻，其余**按需读**（读盘字节计数在案）
//!   ⇒ ⇒ 常驻内存与预算同阶 ⇒ ⇒ 「多大的内存能跑多大的模型」变成**可测的**。
//!
//! ## 数值口径
//!
//! 前向逐字照抄上游 candle-transformers 的 qwen2 ⇒ ⇒ 同一份权重、同一个
//! dtype、同样的偏移 ⇒ ⇒ logits 应当**逐元素相同**
//! （判据见 examples/placement_probe.rs 的对照那一半）。
//!
//! ## 覆盖范围
//!
//! - 只覆盖 **Qwen2 家族**（本机真权重 qwen2.5-0.5b）。
//! - 其余架构 ⇒ ⇒ 「未测到＋原因」（见设计文档）。

use crate::placement::blocks::{BlockKind, BlockSet};
use crate::placement::index::{DType as IndexDType, TensorMeta, WeightIndex};
use crate::placement::policy::{PlacementPlan, PlacementPolicy};
use crate::placement::store::{StoreStats, WeightStore};
use crate::placement::{PlacementError, PlacementResult};
use candle::{D, DType, Device, Module, Result as CandleResult, Tensor};
use candle_nn::{Activation, Linear, RmsNorm, ops::softmax_last_dim};
use candle_transformers::models::qwen2::Config;
use std::collections::HashMap;
use std::path::Path;

/// 权重 dtype（索引层）⇒ ⇒ candle dtype。
fn candle_dtype(d: IndexDType) -> CandleResult<DType> {
    Ok(match d {
        IndexDType::BF16 => DType::BF16,
        IndexDType::F16 => DType::F16,
        IndexDType::F32 => DType::F32,
        IndexDType::U8 => DType::U8,
        IndexDType::I32 => DType::I32,
        other => {
            return Err(candle::Error::Msg(format!(
                "dtype {other:?} is not supported by the layered placement cut"
            )));
        }
    })
}

fn candle_err(e: candle::Error) -> PlacementError {
    PlacementError::Unsupported(format!("candle: {e}"))
}

/// 位置编码（逐字照抄上游 qwen2 的 RotaryEmbedding）。
struct Rotary {
    sin: Tensor,
    cos: Tensor,
}

impl Rotary {
    fn new(dtype: DType, cfg: &Config, dev: &Device) -> CandleResult<Self> {
        let dim = cfg.hidden_size / cfg.num_attention_heads;
        let max_seq_len = cfg.max_position_embeddings;
        let inv_freq: Vec<_> = (0..dim)
            .step_by(2)
            .map(|i| 1f32 / cfg.rope_theta.powf(i as f64 / dim as f64) as f32)
            .collect();
        let inv_freq_len = inv_freq.len();
        let inv_freq = Tensor::from_vec(inv_freq, (1, inv_freq_len), dev)?.to_dtype(dtype)?;
        let t = Tensor::arange(0u32, max_seq_len as u32, dev)?
            .to_dtype(dtype)?
            .reshape((max_seq_len, 1))?;
        let freqs = t.matmul(&inv_freq)?;
        Ok(Self {
            sin: freqs.sin()?,
            cos: freqs.cos()?,
        })
    }

    fn apply(
        &self,
        q: &Tensor,
        k: &Tensor,
        seqlen_offset: usize,
    ) -> CandleResult<(Tensor, Tensor)> {
        let (_b_sz, _h, seq_len, _n_embd) = q.dims4()?;
        let cos = self.cos.narrow(0, seqlen_offset, seq_len)?;
        let sin = self.sin.narrow(0, seqlen_offset, seq_len)?;
        let q_embed = candle_nn::rotary_emb::rope(&q.contiguous()?, &cos, &sin)?;
        let k_embed = candle_nn::rotary_emb::rope(&k.contiguous()?, &cos, &sin)?;
        Ok((q_embed, k_embed))
    }
}

/// 一层的权重（**用完即放** ⇒ ⇒ 这一层不常驻 ⇒ ⇒ 内存与层数无关）。
struct LayerWeights {
    input_layernorm: RmsNorm,
    post_attention_layernorm: RmsNorm,
    q_proj: Linear,
    k_proj: Linear,
    v_proj: Linear,
    o_proj: Linear,
    gate_proj: Linear,
    up_proj: Linear,
    down_proj: Linear,
    act_fn: Activation,
}

/// 分层流式的 Qwen2 运行时。
pub struct LayeredQwen2 {
    cfg: Config,
    device: Device,
    dtype: DType,
    store: WeightStore,
    blocks: BlockSet,
    plan: PlacementPlan,
    /// 常驻块的张量（名字 → 已物化的张量）。
    resident: HashMap<String, Tensor>,
    /// 每层的 KV cache（**与权重分开**：权重可放，KV 不放**）。
    kv: Vec<Option<(Tensor, Tensor)>>,
    rotary: Rotary,
    layer_block: Vec<Option<usize>>,
    embed_block: Option<usize>,
    norm_block: Option<usize>,
    lm_head_block: Option<usize>,
    eos_token_id: u32,
}

impl LayeredQwen2 {
    /// 载入一个模型目录，按预算做放置。
    ///
    /// dtype ＝ 权重**物化**用的 dtype（与产品腿的 NEURON_LLM_DTYPE 同一旋钮）。
    pub fn load(
        dir: &Path,
        policy: PlacementPolicy,
        dtype: DType,
        device: Device,
    ) -> PlacementResult<LayeredQwen2> {
        LayeredQwen2::load_with_options(
            dir,
            policy,
            dtype,
            device,
            crate::placement::store::StoreOptions::default(),
        )
    }

    /// 与 [LayeredQwen2::load] 相同，但可要求**无缓冲直读**（绕开页缓存）。
    pub fn load_with_options(
        dir: &Path,
        policy: PlacementPolicy,
        dtype: DType,
        device: Device,
        store_options: crate::placement::store::StoreOptions,
    ) -> PlacementResult<LayeredQwen2> {
        // 1) config.json ⇒ ⇒ 上游 candle 的 qwen2 配置（产品腿同一份解析面）。
        let config_path = dir.join("config.json");
        let config_data = std::fs::read_to_string(&config_path)
            .map_err(|e| PlacementError::Io(format!("read {}: {e}", config_path.display())))?;
        let cfg: Config = serde_json::from_str(&config_data).map_err(|e| {
            PlacementError::Unsupported(format!(
                "parse {} as a qwen2 config: {e}",
                config_path.display()
            ))
        })?;

        // 2) 只读 safetensors 头 ⇒ ⇒ 块划分。
        let index = WeightIndex::open_dir(dir)?;
        let blocks = BlockSet::from_index(&index);
        let plan = crate::placement::policy::plan(&blocks.blocks, &policy);

        // 3) 按需读源。
        let store = WeightStore::open_with(&index, store_options)?;

        let embed_block = blocks.position(BlockKind::Embedding);
        let norm_block = blocks.position(BlockKind::Norm);
        let lm_head_block = blocks.position(BlockKind::LmHead);
        let mut layer_block: Vec<Option<usize>> = vec![None; cfg.num_hidden_layers];
        for (i, b) in blocks.blocks.iter().enumerate() {
            if let BlockKind::Layer(n) = b.kind {
                if (n as usize) < layer_block.len() {
                    layer_block[n as usize] = Some(i);
                }
            }
        }

        // 4) 常驻块 ⇒ ⇒ 读一次，物化，留在 RAM 里。
        let mut resident: HashMap<String, Tensor> = HashMap::new();
        for idx in &plan.resident {
            let block = &blocks.blocks[*idx];
            let bytes = store.read_span(block.span.0, block.span_len())?;
            for meta in &block.tensors {
                let t = materialize(&bytes, block.span.0, meta, dtype, &device).map_err(candle_err)?;
                resident.insert(meta.name.clone(), t);
            }
        }

        let rotary = Rotary::new(dtype, &cfg, &device).map_err(candle_err)?;
        let eos_token_id = 151_645u32;

        Ok(LayeredQwen2 {
            cfg,
            device,
            dtype,
            store,
            blocks,
            plan,
            resident,
            kv: Vec::new(),
            rotary,
            layer_block,
            embed_block,
            norm_block,
            lm_head_block,
            eos_token_id,
        })
    }

    pub fn plan(&self) -> &PlacementPlan {
        &self.plan
    }

    pub fn stats(&self) -> StoreStats {
        self.store.stats()
    }

    /// 按需读是不是真的走了**无缓冲直读**（绕开页缓存）？
    pub fn store_is_direct(&self) -> bool {
        self.store.is_direct()
    }

    pub fn eos_token_id(&self) -> u32 {
        self.eos_token_id
    }

    pub fn num_layers(&self) -> usize {
        self.cfg.num_hidden_layers
    }

    /// 清空 KV cache（新一轮对话）。
    pub fn reset_kv_cache(&mut self) {
        self.kv.clear();
        self.kv.resize(self.cfg.num_hidden_layers, None);
    }

    /// 前进一步，返回**最后一个位置**的 logits [1, vocab]。
    pub fn forward_logits(&mut self, input_ids: &[u32], seqlen_offset: usize) -> CandleResult<Tensor> {
        let seq = input_ids.len();
        let ids = Tensor::from_vec(input_ids.to_vec(), (1, seq), &self.device)?;
        let mask = if seq > 1 {
            Some(self.causal_mask(seq, seqlen_offset)?)
        } else {
            None
        };
        let embed = self.embedding()?;
        let embedding = candle_nn::Embedding::new(embed, self.cfg.hidden_size);
        let mut xs = embedding.forward(&ids)?;

        for layer in 0..self.cfg.num_hidden_layers {
            // 顺序预取：**下一层是哪一层是确定的** ⇒ ⇒ 不需要预测器。
            let next = layer + 1;
            if next < self.cfg.num_hidden_layers {
                self.prefetch_layer(next);
            }
            xs = self.forward_layer(layer, &xs, mask.as_ref(), seqlen_offset)?;
        }

        let norm_w = self.norm_weight()?;
        let xs = xs.apply(&RmsNorm::new(norm_w, self.cfg.rms_norm_eps))?;
        let last = xs.narrow(1, seq - 1, 1)?;
        let lm = self.lm_head()?;
        Ok(last.apply(&lm)?)
    }

    /// 贪心生成（只做对照用；产品面走 LlmRuntime 那条腿）。
    pub fn generate_greedy(
        &mut self,
        prompt_ids: &[u32],
        max_new_tokens: usize,
    ) -> CandleResult<(Vec<u32>, Vec<Tensor>)> {
        let mut tokens = Vec::new();
        let mut logits = Vec::new();
        let mut ids = prompt_ids.to_vec();
        let mut offset = 0usize;
        for step in 0..max_new_tokens {
            let out = self.forward_logits(&ids, offset)?;
            let next = out.flatten_all()?.argmax(D::Minus1)?.to_scalar::<u32>()?;
            logits.push(out);
            if next == self.eos_token_id {
                break;
            }
            tokens.push(next);
            ids = vec![next];
            offset = prompt_ids.len() + step;
        }
        Ok((tokens, logits))
    }

    fn causal_mask(&self, tgt_len: usize, seqlen_offset: usize) -> CandleResult<Tensor> {
        let mask: Vec<_> = (0..tgt_len)
            .flat_map(|i| {
                (0..tgt_len).map(move |j| {
                    if i < j || j + self.cfg.sliding_window < i {
                        f32::NEG_INFINITY
                    } else {
                        0.
                    }
                })
            })
            .collect();
        let mask = Tensor::from_slice(&mask, (tgt_len, tgt_len), &self.device)?;
        let mask = if seqlen_offset > 0 {
            let mask0 = Tensor::zeros((tgt_len, seqlen_offset), self.dtype, &self.device)?;
            Tensor::cat(&[&mask0, &mask], D::Minus1)?
        } else {
            mask
        };
        mask.expand((1, 1, tgt_len, tgt_len + seqlen_offset))?
            .to_dtype(self.dtype)
    }

    /// 词嵌入矩阵（tied 模型时它同时是输出投影 ⇒ ⇒ 每 token 都要用）。
    fn embedding(&self) -> CandleResult<Tensor> {
        let name = "model.embed_tokens.weight";
        if let Some(t) = self.resident.get(name) {
            return Ok(t.clone());
        }
        let idx = self
            .embed_block
            .ok_or_else(|| candle::Error::Msg("model.embed_tokens.weight is missing".to_string()))?;
        let block = &self.blocks.blocks[idx];
        let bytes = self
            .store
            .read_span(block.span.0, block.span_len())
            .map_err(|e| candle::Error::Msg(e.to_string()))?;
        let meta = block
            .tensor(name)
            .ok_or_else(|| candle::Error::Msg("embed block has no embedding tensor".to_string()))?;
        materialize(&bytes, block.span.0, meta, self.dtype, &self.device)
    }

    fn norm_weight(&self) -> CandleResult<Tensor> {
        let name = "model.norm.weight";
        if let Some(t) = self.resident.get(name) {
            return Ok(t.clone());
        }
        let idx = self
            .norm_block
            .ok_or_else(|| candle::Error::Msg("model.norm.weight is missing".to_string()))?;
        let block = &self.blocks.blocks[idx];
        let bytes = self
            .store
            .read_span(block.span.0, block.span_len())
            .map_err(|e| candle::Error::Msg(e.to_string()))?;
        let meta = block
            .tensor(name)
            .ok_or_else(|| candle::Error::Msg("norm block has no norm tensor".to_string()))?;
        materialize(&bytes, block.span.0, meta, self.dtype, &self.device)
    }

    /// 输出投影：tied ⇒ 复用词嵌入；untied ⇒ 独立的 lm_head 块。
    fn lm_head(&self) -> CandleResult<Linear> {
        if let Some(t) = self.resident.get("lm_head.weight") {
            return Ok(Linear::new(t.clone(), None));
        }
        if let Some(idx) = self.lm_head_block {
            let block = &self.blocks.blocks[idx];
            let bytes = self
                .store
                .read_span(block.span.0, block.span_len())
                .map_err(|e| candle::Error::Msg(e.to_string()))?;
            let meta = block
                .tensor("lm_head.weight")
                .ok_or_else(|| candle::Error::Msg("lm_head block has no tensor".to_string()))?;
            let w = materialize(&bytes, block.span.0, meta, self.dtype, &self.device)?;
            return Ok(Linear::new(w, None));
        }
        // tied ⇒ 输出投影就是词嵌入矩阵。
        Ok(Linear::new(self.embedding()?, None))
    }

    /// 预取某层（按需读的层才预取）。
    fn prefetch_layer(&self, layer: usize) {
        let Some(idx) = self.layer_block.get(layer).copied().flatten() else {
            return;
        };
        if self.plan.is_resident(idx) {
            return;
        }
        let block = &self.blocks.blocks[idx];
        self.store.prefetch_span(block.span.0, block.span_len());
    }

    /// 取一层的张量：常驻 ⇒ 直接拿；按需 ⇒ 读盘 ＋ 物化。
    fn layer_tensors(&self, layer: usize) -> CandleResult<HashMap<String, Tensor>> {
        let idx = self
            .layer_block
            .get(layer)
            .copied()
            .flatten()
            .ok_or_else(|| candle::Error::Msg(format!("layer {layer} is missing")))?;
        let block = &self.blocks.blocks[idx];
        let mut out: HashMap<String, Tensor> = HashMap::new();
        if self.plan.is_resident(idx) {
            for meta in &block.tensors {
                if let Some(t) = self.resident.get(&meta.name) {
                    out.insert(meta.name.clone(), t.clone());
                }
            }
            return Ok(out);
        }
        let bytes = self
            .store
            .read_span(block.span.0, block.span_len())
            .map_err(|e| candle::Error::Msg(e.to_string()))?;
        for meta in &block.tensors {
            let t = materialize(&bytes, block.span.0, meta, self.dtype, &self.device)?;
            out.insert(meta.name.clone(), t);
        }
        Ok(out)
    }

    fn forward_layer(
        &mut self,
        layer: usize,
        xs: &Tensor,
        mask: Option<&Tensor>,
        seqlen_offset: usize,
    ) -> CandleResult<Tensor> {
        let tensors = self.layer_tensors(layer)?;
        let cfg = &self.cfg;
        let hidden_sz = cfg.hidden_size;
        let num_heads = cfg.num_attention_heads;
        let num_kv_heads = cfg.num_key_value_heads;
        let num_kv_groups = num_heads / num_kv_heads;
        let head_dim = hidden_sz / num_heads;

        let get = |name: &str| -> CandleResult<Tensor> {
            tensors
                .get(name)
                .cloned()
                .ok_or_else(|| candle::Error::Msg(format!("missing tensor {name}")))
        };
        let opt = |name: &str| -> Option<Tensor> { tensors.get(name).cloned() };

        let w = LayerWeights {
            input_layernorm: RmsNorm::new(
                get(&format!("model.layers.{layer}.input_layernorm.weight"))?,
                cfg.rms_norm_eps,
            ),
            post_attention_layernorm: RmsNorm::new(
                get(&format!("model.layers.{layer}.post_attention_layernorm.weight"))?,
                cfg.rms_norm_eps,
            ),
            q_proj: Linear::new(
                get(&format!("model.layers.{layer}.self_attn.q_proj.weight"))?,
                opt(&format!("model.layers.{layer}.self_attn.q_proj.bias")),
            ),
            k_proj: Linear::new(
                get(&format!("model.layers.{layer}.self_attn.k_proj.weight"))?,
                opt(&format!("model.layers.{layer}.self_attn.k_proj.bias")),
            ),
            v_proj: Linear::new(
                get(&format!("model.layers.{layer}.self_attn.v_proj.weight"))?,
                opt(&format!("model.layers.{layer}.self_attn.v_proj.bias")),
            ),
            o_proj: Linear::new(
                get(&format!("model.layers.{layer}.self_attn.o_proj.weight"))?,
                None,
            ),
            gate_proj: Linear::new(
                get(&format!("model.layers.{layer}.mlp.gate_proj.weight"))?,
                None,
            ),
            up_proj: Linear::new(
                get(&format!("model.layers.{layer}.mlp.up_proj.weight"))?,
                None,
            ),
            down_proj: Linear::new(
                get(&format!("model.layers.{layer}.mlp.down_proj.weight"))?,
                None,
            ),
            act_fn: cfg.hidden_act.clone(),
        };

        let (b_sz, q_len, _) = xs.dims3()?;

        // -- attention --
        let residual = xs;
        let xs = xs.apply(&w.input_layernorm)?;
        let query_states = w.q_proj.forward(&xs)?;
        let key_states = w.k_proj.forward(&xs)?;
        let value_states = w.v_proj.forward(&xs)?;

        let query_states = query_states
            .reshape((b_sz, q_len, num_heads, head_dim))?
            .transpose(1, 2)?;
        let key_states = key_states
            .reshape((b_sz, q_len, num_kv_heads, head_dim))?
            .transpose(1, 2)?;
        let value_states = value_states
            .reshape((b_sz, q_len, num_kv_heads, head_dim))?
            .transpose(1, 2)?;

        let (query_states, key_states) =
            self.rotary.apply(&query_states, &key_states, seqlen_offset)?;

        if self.kv.len() < cfg.num_hidden_layers {
            self.kv.resize(cfg.num_hidden_layers, None);
        }
        let (key_states, value_states) = match &self.kv[layer] {
            None => (key_states, value_states),
            Some((prev_k, prev_v)) => (
                Tensor::cat(&[prev_k, &key_states], 2)?,
                Tensor::cat(&[prev_v, &value_states], 2)?,
            ),
        };
        self.kv[layer] = Some((key_states.clone(), value_states.clone()));

        let key_states = candle_transformers::utils::repeat_kv(key_states, num_kv_groups)?.contiguous()?;
        let value_states = candle_transformers::utils::repeat_kv(value_states, num_kv_groups)?.contiguous()?;

        let scale = 1f64 / f64::sqrt(head_dim as f64);
        let mut attn_weights = (query_states.matmul(&key_states.transpose(2, 3)?)? * scale)?;
        if let Some(m) = mask {
            attn_weights = attn_weights.broadcast_add(m)?;
        }
        let attn_weights = softmax_last_dim(&attn_weights)?;
        let attn_output = attn_weights.matmul(&value_states)?;

        let attn_output = attn_output
            .transpose(1, 2)?
            .reshape((b_sz, q_len, hidden_sz))?
            .apply(&w.o_proj)?;
        let xs = (attn_output + residual)?;

        // -- mlp --
        let residual = &xs;
        let xs = xs.apply(&w.post_attention_layernorm)?;
        let lhs = w.gate_proj.forward(&xs)?.apply(&w.act_fn)?;
        let rhs = w.up_proj.forward(&xs)?;
        let xs = w.down_proj.forward(&(lhs * rhs)?)?;
        residual + xs
    }
}

/// 从一段字节里切出某个张量并物化（**按字节区间 ⇒ ⇒ 这就是按需读的抓手**）。
fn materialize(
    bytes: &[u8],
    span_start: u64,
    meta: &TensorMeta,
    dtype: DType,
    device: &Device,
) -> CandleResult<Tensor> {
    let rel = meta.offset.saturating_sub(span_start) as usize;
    let end = rel + meta.len as usize;
    if end > bytes.len() {
        return Err(candle::Error::Msg(format!(
            "tensor {} slice {rel}..{end} exceeds the {}-byte span",
            meta.name,
            bytes.len()
        )));
    }
    let t = Tensor::from_raw_buffer(&bytes[rel..end], candle_dtype(meta.dtype)?, &meta.shape, device)?;
    Ok(if t.dtype() == dtype {
        t
    } else {
        t.to_dtype(dtype)?
    })
}
