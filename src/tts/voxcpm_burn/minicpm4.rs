use std::{marker::PhantomData, path::Path};

use burn::{
    Tensor,
    config::Config,
    module::Module,
    nn::{Embedding, EmbeddingConfig, Linear, LinearConfig, RmsNorm, RmsNormConfig},
    prelude::Backend,
    tensor::{
        FloatDType, Int,
        activation::{silu, softmax},
        linalg::outer,
    },
};

#[derive(Debug, Config)]
pub struct RopeScalingConfig {
    r#type: String,
    long_factor: Vec<f32>,
    short_factor: Vec<f32>,
    original_max_position_embeddings: usize,
}

#[derive(Debug, Config)]
pub struct MiniCPMConfig {
    pub bos_token_id: usize,
    pub eos_token_id: usize,
    pub hidden_size: usize,
    pub intermediate_size: usize,
    pub max_position_embeddings: usize,
    pub num_attention_heads: usize,
    pub num_hidden_layers: usize,
    pub num_key_value_heads: usize,
    pub rms_norm_eps: f32,
    pub rope_scaling: RopeScalingConfig,
    pub vocab_size: usize,
    pub use_mup: bool,
    pub scale_emb: f32,
    pub dim_model_base: usize,
    pub scale_depth: f32,
    pub rope_theta: f32,
    pub kv_channels: Option<usize>,
    /// VoxCPM2's residual acoustic LM runs without RoPE (`residual_lm_no_rope`
    /// in the upstream config). Defaults to false so the 0.5B config parses
    /// unchanged.
    #[config(default = false)]
    pub no_rope: bool,
    /// Qwen2-style q/k/v projection biases. Standard MiniCPM/Qwen2 blocks
    /// have none (`with_bias(false)`), but the Ming-3.0-tts-0.5B checkpoint
    /// carries `self_attn.{q,k,v}_proj.bias` on every block — LLM backbone
    /// included — so its loader sets this. Defaults to false so the
    /// VoxCPM2 configs parse unchanged.
    #[config(default = false)]
    pub qkv_bias: bool,
    /// Sliding-window causal attention (`sliding_window` +
    /// `use_sliding_window` in the Ming AudioVAE backbone configs; the
    /// window applies to **every** layer uniformly, matching the
    /// transformers 4.43 Qwen2 implementation the checkpoint pins).
    /// `None` keeps full attention — every VoxCPM2 config parses unchanged.
    /// (Option fields are excluded from the generated `new()` and default
    /// to `None`, like `kv_channels`.)
    pub sliding_window: Option<usize>,
}

impl MiniCPMConfig {
    pub fn init<B: Backend>(
        &self,
        kv_cache_config: Option<(usize, usize)>,
        device: &B::Device,
    ) -> MiniCPMModel<B> {
        MiniCPMModel {
            embed_tokens: if self.vocab_size > 0 {
                Some(EmbeddingConfig::new(self.vocab_size, self.hidden_size).init(device))
            } else {
                None
            },
            layers: (0..self.num_hidden_layers)
                .map(|layer_idx| {
                    MiniCPMDecoderLayerConfig::new(
                        self.hidden_size,
                        self.intermediate_size,
                        self.rms_norm_eps,
                        self.scale_depth,
                        self.num_hidden_layers,
                        self.use_mup,
                        layer_idx,
                        self.num_attention_heads,
                        self.num_key_value_heads,
                        self.max_position_embeddings,
                    )
                    .with_kv_channels(self.kv_channels)
                    .with_qkv_bias(self.qkv_bias)
                    .with_sliding_window(self.sliding_window)
                    .init(device)
                })
                .collect::<Vec<_>>(),
            norm: MiniCPMRMSNorm {
                inner: RmsNormConfig::new(self.hidden_size).init(device),
            },
            rope_emb: if self.no_rope {
                None
            } else {
                Some(
                    // `kv_channels` is the head dim when set (it overrides
                    // `hidden_size / num_attention_heads` in the attention
                    // projections), so the RoPE cache must use it too —
                    // otherwise the `inv_freq` length (head_dim / 2) no
                    // longer matches the `short_factor` / `long_factor`
                    // lengths and the cache build fails to broadcast. This
                    // bites the VoxCPM2 encoder/DiT stacks, whose hidden size
                    // (1024 / 16 heads = 64) is half their real head dim
                    // (kv_channels = 128).
                    MiniCPMLongRoPEconfig::new(
                        self.hidden_size,
                        self.num_attention_heads,
                        self.rope_theta,
                        self.rope_scaling.short_factor.clone(),
                        self.rope_scaling.long_factor.clone(),
                        self.max_position_embeddings,
                        self.rope_scaling.original_max_position_embeddings,
                    )
                    .with_kv_channels(self.kv_channels)
                    .init(device),
                )
            },
            kv_cache: kv_cache_config.map(|(batch_size, max_length)| {
                StaticKVCache::new(
                    self.num_hidden_layers,
                    self.num_key_value_heads,
                    self.kv_channels
                        .unwrap_or(self.hidden_size / self.num_attention_heads),
                    batch_size,
                    device,
                    max_length,
                )
            }),
        }
    }
}

#[derive(Module, Debug)]
pub struct MiniCPMModel<B: Backend> {
    pub embed_tokens: Option<Embedding<B>>,
    pub layers: Vec<MiniCPMDecoderLayer<B>>,
    pub norm: MiniCPMRMSNorm<B>,
    rope_emb: Option<MiniCPMLongRoPE<B>>,
    pub kv_cache: Option<StaticKVCache<B>>,
}

impl<B: Backend> MiniCPMModel<B> {
    pub fn forward(
        &self,
        inputs_embeds: Tensor<B, 3>,
        is_causal: bool,
    ) -> (Tensor<B, 3>, Vec<(Tensor<B, 4>, Tensor<B, 4>)>) {
        let position_emb = self.rope_emb.as_ref().map(|rope| {
            let position_ids =
                Tensor::arange(0..inputs_embeds.dims()[1] as i64, &inputs_embeds.device());
            rope.forward(position_ids.unsqueeze())
        });
        let mut hidden_states = inputs_embeds;

        let mut next_decoder_cache = Vec::new();

        for decoder_layer in &self.layers {
            let ret = decoder_layer.forward(hidden_states, position_emb.clone(), is_causal);
            hidden_states = ret.0;
            let key_cache = ret.1;
            let value_cache = ret.2;
            next_decoder_cache.push((key_cache, value_cache));
        }
        let hidden_states = self.norm.forward(hidden_states);

        (hidden_states, next_decoder_cache)
    }

    /// One decode step. `inputs_embeds` is `[batch, hidden]`; returns
    /// `[batch, hidden]`.
    pub fn forward_step(
        &mut self,
        inputs_embeds: Tensor<B, 2>,
        position_id: usize,
    ) -> Tensor<B, 2> {
        let position_emb = self
            .rope_emb
            .as_ref()
            .map(|rope| rope.forward(Tensor::from_data([position_id], &inputs_embeds.device())));
        let mut hidden_states = inputs_embeds;

        for (i, decoder_layer) in self.layers.iter().enumerate() {
            hidden_states = decoder_layer.forward_step(
                hidden_states,
                position_emb.clone(),
                position_id,
                i,
                self.kv_cache.as_mut(),
            );
        }

        self.norm.forward(hidden_states)
    }
}

#[derive(Debug, Config)]
pub struct MiniCPMDecoderLayerConfig {
    hidden_size: usize,
    intermediate_size: usize,
    eps: f32,
    scale_depth: f32,
    num_hidden_layers: usize,
    use_mup: bool,
    kv_channels: Option<usize>,
    layer_idx: usize,
    num_heads: usize,
    num_key_value_heads: usize,
    max_position_embeddings: usize,
    /// Qwen2-style q/k/v biases (Ming-3.0-tts backbone). See
    /// [`MiniCPMConfig::qkv_bias`].
    #[config(default = false)]
    pub qkv_bias: bool,
    /// Sliding-window causal attention. See [`MiniCPMConfig::sliding_window`].
    pub sliding_window: Option<usize>,
}

impl MiniCPMDecoderLayerConfig {
    pub fn init<B: Backend>(&self, device: &B::Device) -> MiniCPMDecoderLayer<B> {
        MiniCPMDecoderLayer {
            self_attn: MiniCPMAttentionConfig::new(
                self.layer_idx,
                self.hidden_size,
                self.num_heads,
                self.num_key_value_heads,
                self.max_position_embeddings,
            )
            .with_kv_channels(self.kv_channels)
            .with_qkv_bias(self.qkv_bias)
            .with_sliding_window(self.sliding_window)
            .init(device),
            mlp: MiniCPMMLPConfig::new(self.hidden_size, self.intermediate_size).init(device),
            input_layernorm: MiniCPMRMSNorm {
                inner: RmsNormConfig::new(self.hidden_size)
                    .with_epsilon(self.eps as f64)
                    .init(device),
            },
            post_attention_layernorm: MiniCPMRMSNorm {
                inner: RmsNormConfig::new(self.hidden_size)
                    .with_epsilon(self.eps as f64)
                    .init(device),
            },
            scale_depth: self.scale_depth,
            num_hidden_layers: self.num_hidden_layers,
            use_mup: self.use_mup,
        }
    }
}

#[derive(Module, Debug)]
pub struct MiniCPMDecoderLayer<B: Backend> {
    pub self_attn: MiniCPMAttention<B>,
    mlp: MiniCPMMLP<B>,
    input_layernorm: MiniCPMRMSNorm<B>,
    post_attention_layernorm: MiniCPMRMSNorm<B>,
    scale_depth: f32,
    num_hidden_layers: usize,
    use_mup: bool,
}

impl<B: Backend> MiniCPMDecoderLayer<B> {
    pub fn forward(
        &self,
        hidden_states: Tensor<B, 3>,
        position_emb: Option<(Tensor<B, 2>, Tensor<B, 2>)>,
        is_causal: bool,
    ) -> (Tensor<B, 3>, Tensor<B, 4>, Tensor<B, 4>) {
        let residual = hidden_states.clone();

        let hidden_states = self.input_layernorm.forward(hidden_states);

        let (hidden_states, key, value) =
            self.self_attn
                .forward(hidden_states, position_emb, is_causal);

        let hidden_states = if self.use_mup {
            residual + hidden_states * (self.scale_depth / (self.num_hidden_layers as f32).sqrt())
        } else {
            residual + hidden_states
        };

        let residual = hidden_states.clone();

        let hidden_states = self.post_attention_layernorm.forward(hidden_states);
        let hidden_states = self.mlp.forward(hidden_states);

        let hidden_states = if self.use_mup {
            residual + hidden_states * (self.scale_depth / (self.num_hidden_layers as f32).sqrt())
        } else {
            residual + hidden_states
        };

        (hidden_states, key, value)
    }

    pub fn forward_step(
        &self,
        hidden_states: Tensor<B, 2>,
        position_emb: Option<(Tensor<B, 2>, Tensor<B, 2>)>,
        position_id: usize,
        kv_cache_index: usize,
        kv_cache: Option<&mut StaticKVCache<B>>,
    ) -> Tensor<B, 2> {
        let residual = hidden_states.clone();
        let hidden_states = self.input_layernorm.forward(hidden_states);

        let hidden_states = self.self_attn.forward_step(
            hidden_states.clone(),
            position_emb,
            position_id,
            kv_cache_index,
            kv_cache,
        );

        let hidden_states = if self.use_mup {
            residual + hidden_states * (self.scale_depth / (self.num_hidden_layers as f32).sqrt())
        } else {
            residual + hidden_states
        };

        let residual = hidden_states.clone();

        let hidden_states = self.post_attention_layernorm.forward(hidden_states);
        let hidden_states = self.mlp.forward(hidden_states);

        let hidden_states = if self.use_mup {
            residual + hidden_states * (self.scale_depth / (self.num_hidden_layers as f32).sqrt())
        } else {
            residual + hidden_states
        };

        hidden_states
    }
}

#[derive(Debug, Config)]
pub struct MiniCPMAttentionConfig {
    kv_channels: Option<usize>,
    layer_idx: usize,
    hidden_size: usize,
    num_heads: usize,
    num_key_value_heads: usize,
    max_position_embeddings: usize,
    #[config(default = 10000.0)]
    rope_theta: f32,
    /// Qwen2-style q/k/v biases (Ming-3.0-tts backbone). The output
    /// projection never carries a bias in either family.
    #[config(default = false)]
    pub qkv_bias: bool,
    /// Sliding-window causal attention. See [`MiniCPMConfig::sliding_window`].
    pub sliding_window: Option<usize>,
}

impl MiniCPMAttentionConfig {
    pub fn init<B: Backend>(&self, device: &B::Device) -> MiniCPMAttention<B> {
        let head_dim = match self.kv_channels {
            None => self.hidden_size / self.num_heads,
            Some(val) => val,
        };
        MiniCPMAttention {
            num_heads: self.num_heads,
            head_dim,
            num_key_value_heads: self.num_key_value_heads,
            num_key_value_groups: self.num_heads / self.num_key_value_heads,
            sliding_window: self.sliding_window,
            q_proj: LinearConfig::new(self.hidden_size, self.num_heads * head_dim)
                .with_bias(self.qkv_bias)
                .init(device),
            k_proj: LinearConfig::new(self.hidden_size, self.num_key_value_heads * head_dim)
                .with_bias(self.qkv_bias)
                .init(device),
            v_proj: LinearConfig::new(self.hidden_size, self.num_key_value_heads * head_dim)
                .with_bias(self.qkv_bias)
                .init(device),
            o_proj: LinearConfig::new(self.num_heads * head_dim, self.hidden_size)
                .with_bias(false)
                .init(device),
        }
    }
}

#[derive(Module, Debug)]
pub struct MiniCPMAttention<B: Backend> {
    num_heads: usize,
    head_dim: usize,
    num_key_value_heads: usize,
    num_key_value_groups: usize,
    sliding_window: Option<usize>,
    q_proj: Linear<B>,
    k_proj: Linear<B>,
    v_proj: Linear<B>,
    o_proj: Linear<B>,
}

impl<B: Backend> MiniCPMAttention<B> {
    pub fn forward(
        &self,
        hidden_states: Tensor<B, 3>,
        position_emb: Option<(Tensor<B, 2>, Tensor<B, 2>)>,
        is_causal: bool,
    ) -> (Tensor<B, 3>, Tensor<B, 4>, Tensor<B, 4>) {
        let [bsz, q_len, _] = hidden_states.dims();

        let query_states = self.q_proj.forward(hidden_states.clone());
        let key_states = self.k_proj.forward(hidden_states.clone());
        let value_states = self.v_proj.forward(hidden_states.clone());

        let query_states = query_states
            .reshape([bsz, q_len, self.num_heads, self.head_dim])
            .swap_dims(1, 2);
        let key_states = key_states
            .reshape([bsz, q_len, self.num_key_value_heads, self.head_dim])
            .swap_dims(1, 2);
        let value_states = value_states
            .reshape([bsz, q_len, self.num_key_value_heads, self.head_dim])
            .swap_dims(1, 2);

        let (query_states, key_states) = match position_emb {
            Some((cos, sin)) => Self::apply_rotary_pos_emb(query_states, key_states, cos, sin),
            None => (query_states, key_states),
        };

        let attn_output = Self::scaled_dot_product_attention(
            query_states,
            key_states.clone(),
            value_states.clone(),
            None,
            is_causal,
            None,
            true,
            self.sliding_window,
        );

        let attn_output =
            attn_output
                .swap_dims(1, 2)
                .reshape([bsz, q_len, self.num_heads * self.head_dim]);
        let attn_output = self.o_proj.forward(attn_output);

        (attn_output, key_states, value_states)
    }

    pub fn forward_step(
        &self,
        hidden_states: Tensor<B, 2>,
        position_emb: Option<(Tensor<B, 2>, Tensor<B, 2>)>,
        position_id: usize,
        kv_cache_index: usize,
        mut kv_cache: Option<&mut StaticKVCache<B>>,
    ) -> Tensor<B, 2> {
        let [bsz, _] = hidden_states.dims();
        let query_states = self.q_proj.forward(hidden_states.clone());
        let key_states = self.k_proj.forward(hidden_states.clone());
        let value_states = self.v_proj.forward(hidden_states);

        let query_states = query_states
            .reshape([bsz, 1, self.num_heads, self.head_dim])
            .swap_dims(1, 2);
        let key_states = key_states
            .reshape([bsz, 1, self.num_key_value_heads, self.head_dim])
            .swap_dims(1, 2);
        let value_states = value_states
            .reshape([bsz, 1, self.num_key_value_heads, self.head_dim])
            .swap_dims(1, 2);

        let (query_states, key_states) = match position_emb {
            Some((cos, sin)) => Self::apply_rotary_pos_emb(query_states, key_states, cos, sin),
            None => (query_states, key_states),
        };

        kv_cache
            .as_mut()
            .unwrap()
            .append(kv_cache_index, position_id, key_states, value_states);

        let (key_cache, value_cache) = kv_cache.as_ref().unwrap().get_layer_cache(kv_cache_index);

        // Causal mask over the cached keys, narrowed to the sliding window
        // when one is configured: keys must satisfy `ki <= position` and
        // `position - ki < window`.
        let keys = key_cache.dims()[2];
        let causal = Tensor::arange(0..keys as i64, &key_cache.device())
            .lower_equal_elem(position_id as u32);
        let attn_mask: Tensor<B, 1, burn::tensor::Bool> = match self.sliding_window {
            Some(w) => {
                let window_start = position_id.saturating_sub(w - 1);
                let in_window = Tensor::arange(0..keys as i64, &key_cache.device())
                    .greater_equal_elem(window_start as u32);
                causal.bool_and(in_window)
            }
            None => causal,
        };

        let attn_output = Self::scaled_dot_product_attention(
            query_states,
            key_cache,
            value_cache,
            Some(attn_mask),
            false,
            None,
            true,
            None,
        );

        let attn_output = attn_output.swap_dims(1, 2);
        let attn_output = attn_output.reshape([bsz, self.num_heads * self.head_dim]);

        // Returns [batch, hidden] — burn 0.21's `unsqueeze()` appends trailing
        // dims, so the old front-insert trick no longer applies here.
        self.o_proj.forward(attn_output)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn scaled_dot_product_attention(
        query: Tensor<B, 4>,
        mut key: Tensor<B, 4>,
        mut value: Tensor<B, 4>,
        attn_mask: Option<Tensor<B, 1, burn::tensor::Bool>>,
        is_causal: bool,
        scale: Option<f32>,
        enable_gqa: bool,
        sliding_window: Option<usize>,
    ) -> Tensor<B, 4> {
        let device = &query.device();
        let q_dims = query.dims();
        let L = q_dims[q_dims.len() - 2];
        let k_dims = key.dims();
        let S = k_dims[k_dims.len() - 2];

        let scale_factor = scale.unwrap_or(1.0 / (q_dims[q_dims.len() - 1] as f32).sqrt());
        let attn_bias: Tensor<B, 2> = Tensor::zeros([L, S], device);

        let attn_bias = if is_causal {
            match sliding_window {
                Some(w) => {
                    // Band mask: key j is visible to query i iff
                    // `j <= i && i - j < w` (the transformers 4.43 Qwen2
                    // sliding shape, uniform across layers).
                    let qi = Tensor::<B, 1, Int>::arange(0..L as i64, device)
                        .float()
                        .reshape([L, 1]);
                    let ki = Tensor::<B, 1, Int>::arange(0..S as i64, device)
                        .float()
                        .reshape([1, S]);
                    let causal_ok = ki.clone().lower_equal(qi.clone());
                    let window_ok = qi.sub(ki).lower_elem(w as f32);
                    let keep = causal_ok.bool_and(window_ok);
                    attn_bias.mask_fill(keep.bool_not(), f32::NEG_INFINITY)
                }
                None => {
                    let temp_mask: Tensor<B, 2, Int> = Tensor::ones([L, S], device).tril(0);
                    attn_bias.mask_fill(temp_mask.bool().bool_not(), f32::NEG_INFINITY)
                }
            }
        } else {
            attn_bias
        };

        let attn_bias = match attn_mask {
            Some(val) => attn_bias.mask_fill(val.bool_not().unsqueeze(), f32::NEG_INFINITY),
            None => attn_bias,
        };

        if enable_gqa {
            let [batch, qh, _, _] = query.dims();
            let [_, h, l, d] = key.dims();
            let reps = qh / h;

            key = if reps == 1 {
                key
            } else {
                key.unsqueeze_dim::<5>(2)
                    .expand([batch, h, reps, l, d])
                    .reshape([batch, h * reps, l, d])
            };
            value = if reps == 1 {
                value
            } else {
                value
                    .unsqueeze_dim::<5>(2)
                    .expand([batch, h, reps, l, d])
                    .reshape([batch, h * reps, l, d])
            };
        }

        let k_dims_len = key.dims().len();
        let attn_weight =
            query.matmul(key.swap_dims(k_dims_len - 2, k_dims_len - 1)) * scale_factor;

        let attn_weight = attn_weight + attn_bias.unsqueeze();
        let attn_weight = softmax(attn_weight.clone(), attn_weight.dims().len() - 1);

        attn_weight.matmul(value)
    }

    fn apply_rotary_pos_emb(
        q: Tensor<B, 4>,
        k: Tensor<B, 4>,
        cos: Tensor<B, 2>,
        sin: Tensor<B, 2>,
    ) -> (Tensor<B, 4>, Tensor<B, 4>) {
        // The rotary math runs in the tensors' own dtype. The queries and
        // the RoPE cache share it (f32 on the CPU backend, f16 on the GPU
        // one); forcing f32 here would leave the cache f16 against f32
        // queries and the multiply would be rejected as a dtype mismatch.
        let dtype = q.dtype();
        let cos = cos.cast(dtype).unsqueeze();
        let sin = sin.cast(dtype).unsqueeze();

        let q_embed = (q.clone() * cos.clone()) + (Self::rotate_half(q) * sin.clone());
        let k_embed = (k.clone() * cos) + (Self::rotate_half(k) * sin);
        (q_embed, k_embed)
    }

    fn rotate_half(x: Tensor<B, 4>) -> Tensor<B, 4> {
        let last_dim = x.dims().len() - 1;
        let mut chunks = x.chunk(2, last_dim);
        let x2 = chunks.pop().unwrap();
        let x1 = chunks.pop().unwrap();
        Tensor::cat(vec![-x2, x1], last_dim)
    }
}

#[derive(Debug, Config)]
pub struct MiniCPMMLPConfig {
    hidden_size: usize,
    intermediate_size: usize,
}

impl MiniCPMMLPConfig {
    pub fn init<B: Backend>(&self, device: &B::Device) -> MiniCPMMLP<B> {
        MiniCPMMLP {
            gate_proj: LinearConfig::new(self.hidden_size, self.intermediate_size)
                .with_bias(false)
                .init(device),
            up_proj: LinearConfig::new(self.hidden_size, self.intermediate_size)
                .with_bias(false)
                .init(device),
            down_proj: LinearConfig::new(self.intermediate_size, self.hidden_size)
                .with_bias(false)
                .init(device),
        }
    }
}

#[derive(Module, Debug)]
pub struct MiniCPMMLP<B: Backend> {
    gate_proj: Linear<B>,
    up_proj: Linear<B>,
    down_proj: Linear<B>,
}

impl<B: Backend> MiniCPMMLP<B> {
    pub fn forward<const D: usize>(&self, x: Tensor<B, D>) -> Tensor<B, D> {
        self.down_proj
            .forward(silu(self.gate_proj.forward(x.clone())) * self.up_proj.forward(x))
    }
}

#[derive(Debug, Config)]
pub struct MiniCPMLongRoPEconfig {
    kv_channels: Option<usize>,
    hidden_size: usize,
    num_attention_heads: usize,
    rope_theta: f32,
    short_factor: Vec<f32>,
    long_factor: Vec<f32>,
    max_position_embeddings: usize,
    original_max_position_embeddings: usize,
}

impl MiniCPMLongRoPEconfig {
    pub fn init<B: Backend>(&self, device: &B::Device) -> MiniCPMLongRoPE<B> {
        let scale =
            self.max_position_embeddings as f32 / self.original_max_position_embeddings as f32;
        let dim = match self.kv_channels {
            Some(val) => val,
            None => self.hidden_size / self.num_attention_heads,
        };
        // The float dtype this device creates tensors with (f32 on the CPU
        // backend, f16 on the GPU one).
        let dtype = Tensor::<B, 1>::zeros([1], device).dtype();

        let mut rope = MiniCPMLongRoPE {
            dim,
            base: self.rope_theta,
            max_position_embeddings: self.max_position_embeddings,
            original_max_position_embeddings: self.original_max_position_embeddings,
            scaling_factor: (1.0
                + scale.ln() / (self.original_max_position_embeddings as f32).ln())
            .sqrt(),
            // `from_floats` always produces f32 data — on an f16 device that
            // would make the RoPE cache f32 while the queries are f16, and
            // the rotary multiply would be rejected as a dtype mismatch.
            // ⚠️ **上游是 `1.0 / (base ** (arange(0, dim, 2) / dim))`**
            // （main / dev_1.5 / dev_2.0 三个分支逐字相同）—— 少了这个**取倒数**，
            // 旋转频率会从 `base^(-x)` 变成 `base^(+x)`（dim=64：0.7499 vs 1.3335；
            // dim=128：0.8660 vs 1.1548）⇒ ⇒ LM 读到的是训练时没见过的旋转
            // ⇒ ⇒ 三代的输出都不是人话（真权重级证据：上游 Python
            // 2.88 s / peak 0.4979 / rms 0.0752 vs neuron 0.96 s / peak 0.0205 / rms 0.0033）。
            inv_freq: Tensor::from_floats([self.rope_theta], device)
                .cast(dtype)
                .powf(
                    -(Tensor::<B, 1, Int>::arange_step(0i64..dim as i64, 2, &device.clone()).float()
                        / dim as f32),
                ),
            max_seq_len_cached: 0,
            cos_cached: Tensor::empty([0, 0], device),
            sin_cached: Tensor::empty([0, 0], device),
        };
        rope.set_cos_sin_cache(&self.short_factor, &self.long_factor, device);
        rope
    }
}

#[derive(Module, Debug)]
pub struct MiniCPMLongRoPE<B: Backend> {
    dim: usize,
    base: f32,
    max_position_embeddings: usize,
    original_max_position_embeddings: usize,
    scaling_factor: f32,
    inv_freq: Tensor<B, 1>,
    max_seq_len_cached: usize,
    cos_cached: Tensor<B, 2>,
    sin_cached: Tensor<B, 2>,
}

impl<B: Backend> MiniCPMLongRoPE<B> {
    pub fn forward(&self, position_ids: Tensor<B, 1, Int>) -> (Tensor<B, 2>, Tensor<B, 2>) {
        let cos = self.cos_cached.clone().select(0, position_ids.clone());
        let sin = self.sin_cached.clone().select(0, position_ids);
        (cos, sin)
    }

    fn set_cos_sin_cache(&mut self, short_factor: &[f32], long_factor: &[f32], device: &B::Device) {
        let seq_len = self.max_position_embeddings;
        self.max_seq_len_cached = seq_len;
        let t = Tensor::arange(0..self.max_seq_len_cached as i64, device).float();
        // Match the device's float dtype: `from_floats` always yields f32
        // data, which would leave the cache f32 while the queries are f16
        // on the GPU backend (the rotary multiply then fails with a dtype
        // mismatch).
        let dtype = Tensor::<B, 1>::zeros([1], device).dtype();

        let ext_factors = if seq_len > self.original_max_position_embeddings {
            Tensor::from_floats(long_factor, device)
        } else {
            Tensor::from_floats(short_factor, device)
        }
        .cast(dtype);

        let freqs: Tensor<B, 2, burn::tensor::Float> = outer(t, 1.0 / ext_factors);
        let freqs = freqs * self.inv_freq.clone().unsqueeze();

        let emb = Tensor::cat(vec![freqs.clone(), freqs.clone()], freqs.dims().len() - 1);

        self.cos_cached = emb.clone().cos() * self.scaling_factor;
        self.sin_cached = emb.sin() * self.scaling_factor;
    }
}

#[derive(Module, Debug)]
pub struct MiniCPMRMSNorm<B: Backend> {
    inner: RmsNorm<B>,
}

impl<B: Backend> MiniCPMRMSNorm<B> {
    pub fn forward<const D: usize>(&self, hidden_states: Tensor<B, D>) -> Tensor<B, D> {
        self.inner.forward(hidden_states)
    }
}

#[derive(Module, Debug)]
pub struct StaticKVCache<B: Backend> {
    max_length: usize,
    num_layers: usize,
    pub kv_cache: Tensor<B, 6>,
    current_length: usize,
}

impl<B: Backend> StaticKVCache<B> {
    pub fn new(
        num_layers: usize,
        num_kv_heads: usize,
        dim_kv_head: usize,
        batch_size: usize,
        device: &B::Device,
        max_length: usize,
    ) -> Self {
        Self {
            max_length,
            num_layers,
            kv_cache: Tensor::<B, 6>::zeros(
                [
                    2,
                    num_layers,
                    batch_size,
                    num_kv_heads,
                    max_length,
                    dim_kv_head,
                ],
                device,
            ),
            current_length: 0,
        }
    }

    pub fn get_layer_cache(&self, layer_idx: usize) -> (Tensor<B, 4>, Tensor<B, 4>) {
        let key = self.kv_cache.clone().slice([0, layer_idx]);
        let value = self.kv_cache.clone().slice([1, layer_idx]);
        (key.squeeze_dims(&[0, 1]), value.squeeze_dims(&[0, 1]))
    }

    pub fn step(&mut self) -> usize {
        if self.current_length >= self.max_length {
            panic!("KV cache is full");
        }
        let ret = self.current_length;
        self.current_length += 1;
        ret
    }

    /// **把一块 key/value 写进缓存的某一层**（2026-12-07 修 —— 决定性根因）。
    ///
    /// ⚠️ **旧写法用 `0..usize::MAX` 表示「整维」⇒ ⇒ 这个写法在 burn 0.21
    /// 的 `slice_assign` 上是坏的**：3 维张量上它 **panic**（形状不匹配），
    /// **6 维张量上它静默不写**（写完读回来全是 0）⇒ ⇒
    /// `StaticKVCache` 的 `fill_cache`／`append` 全部写不进去 ⇒ ⇒
    /// **KV cache 永远是全零** ⇒ ⇒ 增量解码时注意力只看得到自己那一个
    /// token（其余是零）⇒ ⇒ 与上游逐值对照时分岔落在「LM 的 decode step」
    /// （std 差 30%、absmax 差 3×）⇒ ⇒ 三代都出不来人话、stop head 不触发
    /// （0.5B：上游 1.600 s／rms 0.0964 vs neuron 6.96 s／rms 0.0776）。
    ///
    /// ⇒ ⇒ 修法：**每一维都用显式上界**，并且把写入**收成这一处**
    /// （`fill_cache` 与 `append` 共用 ⇒ 不会再有「这一处忘了换」的漏网）。
    fn write_block(
        &mut self,
        kv_cache_index: usize,
        start: usize,
        key: Tensor<B, 4>,
        value: Tensor<B, 4>,
    ) {
        // key/value arrive as [batch, kv_heads, n, head_dim]; reshape to the
        // exact shape of the cache slice being written so burn's
        // slice_assign never has to rely on rank alignment.
        let [b, h, n, d] = key.dims();
        let [vb, vh, vn, vd] = value.dims();
        debug_assert_eq!((vb, vh, vn, vd), (b, h, n, d), "key/value 形状必须一致");
        let key = key.reshape([1, 1, b, h, n, d]);
        let value = value.reshape([1, 1, b, h, n, d]);

        // 槽位 0 = key，槽位 1 = value；**每一维都用显式上界**（不许 usize::MAX）。
        for (slot, block) in [(0usize, key), (1usize, value)] {
            self.kv_cache.inplace(move |t| {
                t.slice_assign(
                    [
                        slot..slot + 1,
                        kv_cache_index..kv_cache_index + 1,
                        0..b,
                        0..h,
                        start..start + n,
                        0..d,
                    ],
                    block,
                )
            });
        }
    }

    pub fn append(
        &mut self,
        kv_cache_index: usize,
        position_id: usize,
        key: Tensor<B, 4>,
        value: Tensor<B, 4>,
    ) {
        self.write_block(kv_cache_index, position_id, key, value);
    }

    pub fn fill_cache(&mut self, kv_caches: Vec<(Tensor<B, 4>, Tensor<B, 4>)>) {
        self.current_length = kv_caches[0].0.dims()[2];
        self.kv_cache = self.kv_cache.zeros_like();

        for i in 0..self.num_layers {
            let (key, value) = kv_caches[i].clone();
            self.write_block(i, 0, key, value);
        }
    }
}

#[cfg(all(test, feature = "voxcpm"))]
mod tests {
    use super::*;
    use burn::backend::ndarray::{NdArray, NdArrayDevice};

    /// **RoPE 的 `inv_freq` 必须与上游逐字同口径**（2026-12-07 真权重级纠错）。
    ///
    /// ⚠️ 上游：`inv_freq = 1.0 / (base ** (arange(0, dim, 2) / dim))`
    /// （main / dev_1.5 / dev_2.0 三个分支逐字相同）。少了这个**取倒数**，频率
    /// 会从 `base^(-x)` 变成 `base^(+x)` ⇒ ⇒ LM 读到的旋转训练时没见过 ⇒ ⇒
    /// 三代都出不来人话（真权重级：上游 2.88 s/rms 0.0752 vs neuron
    /// 0.96 s/rms 0.0033）。
    #[test]
    fn rope_inv_freq_matches_upstream_formula() {
        let device = NdArrayDevice::Cpu;
        // hidden 1024 / 16 heads ⇒ dim 64 ⇒ inv_freq 32 项（与上游的
        // arange(0, 64, 2) 逐字对应）。
        let rope: MiniCPMLongRoPE<NdArray> = MiniCPMLongRoPEconfig::new(
            1024,
            16,
            10000.0,
            vec![1.0; 32],
            vec![1.0; 32],
            32768,
            32768,
        )
        .init(&device);
        let dim = 64usize;
        let expected: Vec<f32> = (0..dim / 2)
            .map(|i| 1.0 / 10000f32.powf((2 * i) as f32 / dim as f32))
            .collect();
        let got = rope.inv_freq.to_data().to_vec::<f32>().expect("inv_freq");
        assert_eq!(got.len(), expected.len(), "inv_freq 的长度必须是 dim/2");
        for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
            assert!(
                (g - e).abs() < 1e-5,
                "inv_freq[{i}] 必须是上游口径 base^(-x)：neuron {g} vs upstream {e}"
            );
        }
    }

    /// **增量解码一步必须等于整段前向的同一位置**（2026-12-07）。
    ///
    /// ⚠️ 为什么需要这条：真权重对照把分岔锁定在「LM 的 decode step（KV cache
    /// 那一段）」—— 预填充三段（lm_hidden／residual_hidden／dit_hidden）与上游
    /// 逐值吻合，但 step1 的 lm_hidden 与上游差 30%（std 0.178 vs 0.138）。
    /// 而**上游自己**的 step 是「同一个模型的一次前向」在数学上等价的写法 ⇒ ⇒
    /// 于是这条判据**不依赖上游、不依赖真权重**就能分辨：
    ///   · 绿 ⇒ neuron 的 step 与 neuron 的整段前向自洽 ⇒ 分岔在上游口径那一侧
    ///         （或在这条输入上）⇒ ⇒ 继续往「step 的输入」追；
    ///   · 红 ⇒ neuron 的 step / KV cache 那一段自身就错 ⇒ ⇒ 根因在本地实现。
    ///
    /// ⚠️ 口径：整段前向走 `forward(..., is_causal=true)`（tril 掩码），增量走
    /// `forward_step`（掩码 `arange(0..keys) <= position_id` ＋ KV cache）⇒ ⇒
    /// 两者在数学上必须给出同一个 hidden。
    #[test]
    fn incremental_step_matches_full_forward() {
        use burn::tensor::s;

        let device = NdArrayDevice::Cpu;
        let hidden = 32usize;
        let heads = 4usize;
        let head_dim = hidden / heads; // 8
        let rope = RopeScalingConfig::new(
            "longrope".to_string(),
            vec![1.0; head_dim / 2],
            vec![1.0; head_dim / 2],
            64,
        );
        let mut cfg = MiniCPMConfig::new(
            1,      // bos_token_id
            2,      // eos_token_id
            hidden, // hidden_size
            64,     // intermediate_size
            64,     // max_position_embeddings
            heads,  // num_attention_heads
            2,      // num_hidden_layers
            2,      // num_key_value_heads（GQA：2 个 kv 头 ⇒ reps=2）
            1e-5,   // rms_norm_eps
            rope,   // rope_scaling
            16,     // vocab_size
            false,  // use_mup
            1.0,    // scale_emb
            1,      // dim_model_base
            1.4,    // scale_depth
            10000.0,// rope_theta
        );
        cfg.kv_channels = Some(head_dim);

        let mut model: MiniCPMModel<NdArray> = cfg.init(Some((1, 64)), &device);

        // 5 个 token 的输入：前 4 个做预填充，第 5 个做那一步增量。
        let inputs = Tensor::<NdArray, 3>::random(
            [1, 5, hidden],
            burn::tensor::Distribution::Normal(0.0, 1.0),
            &device,
        );

        // 参照：整段 5 个 token 的前向，取最后一个位置。
        let (full, _) = model.forward(inputs.clone(), true);
        let full_last = full.slice([s![..], s![4], s![..]]).squeeze_dim::<2>(0);

        // 增量：预填充 4 个 → 填 KV cache → 在 position 4 上走一步。
        let prefill = inputs.clone().slice([s![..], s![0..4], s![..]]);
        let (_, kv) = model.forward(prefill, true);
        model.kv_cache.as_mut().unwrap().fill_cache(kv);
        let step_in = inputs
            .clone()
            .slice([s![..], s![4..5], s![..]])
            .squeeze_dim::<2>(0);
        let stepped = model.forward_step(step_in, 4);

        let a = stepped.to_data().to_vec::<f32>().expect("step 输出");
        let b = full_last.to_data().to_vec::<f32>().expect("整段输出");
        assert_eq!(a.len(), b.len(), "两边的 hidden 长度必须一致");
        let max_diff = a
            .iter()
            .zip(b.iter())
            .fold(0.0f32, |acc, (x, y)| acc.max((x - y).abs()));
        assert!(
            max_diff < 1e-3,
            "增量解码一步必须等于整段前向的同一位置：max|Δ| = {max_diff}（step vs full）"
        );
    }

    /// **KV cache 的写入必须真的落盘**（2026-12-07 —— 决定性根因的判据）。
    ///
    /// ⚠️ 旧写法用 `0..usize::MAX` 表示「整维」⇒ ⇒ burn 0.21 的 `slice_assign`
    /// 在 6 维张量上**静默不写**（3 维上 panic）⇒ ⇒ `fill_cache`／`append` 全部
    /// 写不进去 ⇒ ⇒ **KV cache 永远是全零** ⇒ ⇒ 增量解码只看得到自己那一个
    /// token ⇒ ⇒ 三代都出不来人话。
    ///
    /// ⇒ ⇒ 这条判据把「写进去」和「读出来」逐值比 ⇒ ⇒ 静默不写会当场红。
    #[test]
    fn kv_cache_roundtrip_preserves_values() {
        use burn::tensor::s;

        let device = NdArrayDevice::Cpu;
        let mut cache = StaticKVCache::<NdArray>::new(2, 2, 8, 1, &device, 16);
        // key/value 形状 [b=1, h=2, len=4, d=8]，值取连续数 ⇒ 错位一眼可见。
        let key = Tensor::<NdArray, 1, Int>::arange(0..64i64, &device)
            .float()
            .reshape([1, 2, 4, 8]);
        let value = Tensor::<NdArray, 1, Int>::arange(100..164i64, &device)
            .float()
            .reshape([1, 2, 4, 8]);
        cache.fill_cache(vec![(key.clone(), value.clone()), (key.clone(), value.clone())]);

        for layer in 0..2 {
            let (ck, cv) = cache.get_layer_cache(layer);
            assert_eq!(ck.dims(), [1, 2, 16, 8], "缓存读出的形状必须是 [b,h,max_len,d]");
            let got_k = ck.slice([s![..], s![..], s![0..4], s![..]]);
            let got_v = cv.slice([s![..], s![..], s![0..4], s![..]]);
            assert_eq!(
                maxdiff(&got_k, &key),
                0.0,
                "layer{layer} 的 key 必须逐值写进缓存（静默不写 ⇒ KV cache 全零）"
            );
            assert_eq!(
                maxdiff(&got_v, &value),
                0.0,
                "layer{layer} 的 value 必须逐值写进缓存（静默不写 ⇒ KV cache 全零）"
            );
        }

        // append：写第 5 个位置（增量那一步）。
        let k5 = Tensor::<NdArray, 1, Int>::arange(200..216i64, &device)
            .float()
            .reshape([1, 2, 1, 8]);
        cache.append(0, 4, k5.clone(), k5.clone());
        let (ck, _) = cache.get_layer_cache(0);
        let got5 = ck.slice([s![..], s![..], s![4..5], s![..]]);
        assert_eq!(
            maxdiff(&got5, &k5),
            0.0,
            "append 写到 position 4 的那一格必须逐值落盘"
        );
    }

    fn maxdiff<const D: usize>(a: &Tensor<NdArray, D>, b: &Tensor<NdArray, D>) -> f32 {
        let x = a.to_data().to_vec::<f32>().unwrap();
        let y = b.to_data().to_vec::<f32>().unwrap();
        x.iter()
            .zip(y.iter())
            .fold(0.0f32, |acc, (p, q)| acc.max((p - q).abs()))
    }

}
