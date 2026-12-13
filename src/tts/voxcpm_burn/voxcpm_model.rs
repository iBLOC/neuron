use std::{marker::PhantomData, path::Path};

use burn::{
    Tensor,
    config::Config,
    module::Module,
    nn::{Linear, LinearConfig},
    prelude::Backend,
    tensor::{
        DType, Int,
        activation::{silu, tanh},
        ops::PadMode,
    },
};

use burn::prelude::*;

use super::audiovae::{AudioVae, AudioVaeConfig};
use super::minicpm4::{MiniCPMConfig, MiniCPMModel, RopeScalingConfig};
use super::voxcpm2_model::{DitConfigJson, MiniCPM4ConfigJson, SubLmConfigJson};

pub fn display_tensor<const D: usize, B: Backend>(t: &Tensor<B, D>) -> String {
    std::format!("({:?}, {:?})", t.dims(), t.dtype())
}

pub fn display_tensor_int<const D: usize, B: Backend>(t: &Tensor<B, D>) -> String {
    std::format!("({:?}, {:?})", t.dims(), t.dtype())
}

#[derive(Debug, Config)]
pub struct VoxCPMConfig {
    pub lm_config: MiniCPMConfig,
    #[config(default = 2)]
    pub patch_size: usize,
    #[config(default = 64)]
    pub feat_dim: usize,
    #[config(default = 6)]
    pub residual_lm_num_layers: usize,
    #[config(default = 256)]
    pub scalar_quantization_latent_dim: usize,
    #[config(default = 9)]
    pub scalar_quantization_scale: usize,
    pub encoder_config: VoxCPMLocEncConfig,
    pub dit_config: VoxCPMDitConfig,
    #[config(default = 4096)]
    pub max_length: usize,
}

impl VoxCPMConfig {
    pub fn init<B: Backend>(&self, device: &B::Device) -> VoxCPM<B> {
        let mut residual_lm_config = self.lm_config.clone();
        residual_lm_config.num_hidden_layers = self.residual_lm_num_layers;
        residual_lm_config.vocab_size = 0;

        let mut feat_encoder_lm_config = self.lm_config.clone();
        feat_encoder_lm_config.hidden_size = self.encoder_config.hidden_dim;
        feat_encoder_lm_config.intermediate_size = self.encoder_config.ffn_dim;
        feat_encoder_lm_config.num_attention_heads = self.encoder_config.num_heads;
        feat_encoder_lm_config.num_hidden_layers = self.encoder_config.num_layers;
        feat_encoder_lm_config.kv_channels = self.encoder_config.kv_channels;
        feat_encoder_lm_config.vocab_size = 0;

        let mut feat_decoder_lm_config = self.lm_config.clone();
        feat_decoder_lm_config.hidden_size = self.dit_config.hidden_dim;
        feat_decoder_lm_config.intermediate_size = self.dit_config.ffn_dim;
        feat_decoder_lm_config.num_attention_heads = self.dit_config.num_heads;
        feat_decoder_lm_config.num_hidden_layers = self.dit_config.num_layers;
        feat_decoder_lm_config.kv_channels = self.dit_config.kv_channels;
        feat_decoder_lm_config.vocab_size = 0;

        VoxCPM {
            audio_start_token: 101,
            audio_end_token: 102,
            use_mup: self.lm_config.use_mup,
            scale_emb: self.lm_config.scale_emb,
            patch_size: self.patch_size,
            base_lm: self.lm_config.init(Some((1, self.max_length)), device),
            residual_lm: residual_lm_config.init(Some((1, self.max_length)), device),
            feat_encoder: self
                .encoder_config
                .init(feat_encoder_lm_config, self.feat_dim, device),
            feat_decoder: self.dit_config.cfm_config.init(
                VoxCPMLocDiTConfig::new(self.feat_dim),
                feat_decoder_lm_config,
                self.feat_dim,
                device,
            ),
            fsq_layer: ScalarQuantizationLayerConfig::new(
                self.lm_config.hidden_size,
                self.lm_config.hidden_size,
                self.scalar_quantization_latent_dim,
                self.scalar_quantization_scale,
            )
            .init(device),
            enc_to_lm_proj: LinearConfig::new(
                self.encoder_config.hidden_dim,
                self.lm_config.hidden_size,
            )
            .init(device),
            lm_to_dit_proj: LinearConfig::new(
                self.lm_config.hidden_size,
                self.dit_config.hidden_dim,
            )
            .init(device),
            res_to_dit_proj: LinearConfig::new(
                self.lm_config.hidden_size,
                self.dit_config.hidden_dim,
            )
            .init(device),
            stop_proj: LinearConfig::new(self.lm_config.hidden_size, self.lm_config.hidden_size)
                .init(device),
            stop_head: LinearConfig::new(self.lm_config.hidden_size, 2)
                .with_bias(false)
                .init(device),
        }
    }
}

// ---------------------------------------------------------------------------
// Config 的 wire 面 —— 上游 0.5B checkpoint 的 config.json
// ---------------------------------------------------------------------------

/// **`max_len` 的上游夹紧**（照 `voxcpm/model/voxcpm.py` 的 `_generate` 逐行）：
/// `max_len = min(int(target_text_length * ratio + 10), max_len)`。
///
/// ⚠️ 为什么这必须是**纯函数**（2026-12-06）：夹紧原先内联在 `generate()`
/// 里 ⇒ ⇒ 只能靠「真权重合成跑多久」间接观察 ⇒ ⇒ 判据付不起那个价。
/// 抽成纯函数后，「短句不许被顶到天花板」这一格用一次乘法就能钉住。
///
/// ⚠️ `ratio ≤ 0`（或 NaN）⇒ 回上游默认 6.0 —— 「没给」与「给了个没意义
/// 的值」是同一件事，不许让它把上限夹成 10。
pub(crate) fn clamped_max_len(
    target_text_length: usize,
    ceiling: Option<usize>,
    ratio: f32,
) -> usize {
    let ceiling = ceiling.unwrap_or(2000);
    let ratio = if ratio > 0.0 && ratio.is_finite() {
        ratio
    } else {
        6.0
    };
    let scaled = (target_text_length as f32 * ratio) as usize + 10;
    scaled.min(ceiling)
}


/// **扩散初始噪声 —— 必须是 N(0,1)**（上游 `torch.randn`）。
///
/// ⚠️ **为什么必须专门写这一个函数**（2026-12-07 真权重级纠错）：burn 的
/// `Distribution::Default` 是 **U(0,1)**（`burn-backend/src/distribution.rs`：
/// 「Uniform distribution from 0 (inclusive) to 1 (exclusive)」）⇒ ⇒ 零均值
/// 变正偏、标准差 1 变 0.29 ⇒ ⇒ **CFM 的采样起点就错** ⇒ ⇒ 轨迹整体偏 ⇒ ⇒
/// 出来的不是人话。
///
/// 上游三处都是 `torch.randn` ⇒ ⇒ 归一到**这一个**入口 ⇒ ⇒ 不会再有
/// 「这一处忘了换」的漏网（那一族在本刀里一次漏了三处：CFM 初始噪声 ×2 ＋
/// VAE 的 NoiseBlock）。
pub(crate) fn initial_noise<B: Backend, const D: usize>(
    shape: [usize; D],
    device: &B::Device,
) -> Tensor<B, D> {
    // ⚠️ **诊断档**（2026-12-07）：`NEURON_VOXCPM_DEBUG_CFM_Z=1` ⇒ 换成
    // **确定性序列**（与上游对照脚本逐字同式：`((idx % 97)/97)*2-1`，idx 按
    // 行优先铺开）⇒ ⇒ 两侧喂同一份噪声 ⇒ ⇒ 连 **VAE 解码那一段的噪声**
    // （NoiseBlock）也一致 ⇒ ⇒ 整段输出可以**逐值**对照（上游那边是把
    // `torch.randn` 猴补丁成同一个式子 ⇒ ⇒ 3 维的每一次 randn 都被接管）。
    if std::env::var("NEURON_VOXCPM_DEBUG_CFM_Z").is_ok() {
        let total: usize = shape.iter().product();
        let mut v: Vec<f32> = Vec::with_capacity(total);
        for i in 0..total {
            v.push(((i % 97) as f32 / 97.0) * 2.0 - 1.0);
        }
        return Tensor::<B, 1>::from_data(v.as_slice(), device).reshape(shape);
    }
    Tensor::random(shape, burn::tensor::Distribution::Normal(0.0, 1.0), device)
}
/// `MiniCPM4ConfigJson`（wire 面，见 `voxcpm2_model`）→ burn 的
/// `MiniCPMConfig`（模块树面）。两侧共用（voxcpm2 与 0.5B 同一个 wire
/// 形状 —— 同是 MiniCPM4 主干；`no_rope`／`kv_channels` 是 burn Config
/// derive 的 defaulted 字段 ⇒ `new()` 不收它们 ⇒ 构造后补；
/// `no_rope` 保持 false＝上游两个 LM 都带 RoPE）。
pub(crate) fn minicpm4_burn_config(lm: &MiniCPM4ConfigJson) -> MiniCPMConfig {
    let rope = RopeScalingConfig::new(
        lm.rope_scaling.r#type.clone(),
        lm.rope_scaling.long_factor.clone(),
        lm.rope_scaling.short_factor.clone(),
        lm.rope_scaling.original_max_position_embeddings,
    );
    let mut cfg = MiniCPMConfig::new(
        lm.bos_token_id,
        lm.eos_token_id,
        lm.hidden_size,
        lm.intermediate_size,
        lm.max_position_embeddings,
        lm.num_attention_heads,
        lm.num_hidden_layers,
        lm.num_key_value_heads,
        lm.rms_norm_eps,
        rope,
        lm.vocab_size,
        lm.use_mup,
        lm.scale_emb,
        lm.dim_model_base,
        lm.scale_depth,
        lm.rope_theta,
    );
    cfg.kv_channels = lm.kv_channels;
    cfg.no_rope = lm.no_rope;
    cfg
}

/// ⚠️ **上游 config.json 的 serde 面**（2026-12-06）—— burn 的 `Config`
/// derive 生成的反序列化**不认** `#[config(default)]`（serde 影子结构体
/// 是裸字段 ⇒ 每个键都必须在）⇒ ⇒ 上游 0.5B 仓的 config.json（没有
/// `no_rope`／`kv_channels` 这些键）直接喂 `serde_json::from_str::<
/// VoxCPMConfig>` 会炸「missing field `no_rope`」（真权重判据当场逮到）。
/// VoxCPM2 侧的同族解法＝专门的 JSON 结构体 ⇒ ⇒ 本侧同形：
/// [`VoxCPMConfigJson`] 面向 wire，[`VoxCPMConfigJson::to_burn_config`]
/// 面向模块树。
#[derive(Debug, Clone, serde::Deserialize)]
pub struct VoxCPMConfigJson {
    pub lm_config: MiniCPM4ConfigJson,
    patch_size: usize,
    feat_dim: usize,
    residual_lm_num_layers: usize,
    scalar_quantization_latent_dim: usize,
    scalar_quantization_scale: usize,
    encoder_config: SubLmConfigJson,
    dit_config: DitConfigJson,
    max_length: usize,
    /// Upstream 1.5 ships an explicit `audio_vae_config` block (5-stage
    /// encoder, 44.1 kHz); 0.5B ships none => the caller falls back to the
    /// upstream defaults. Optional on the wire.
    #[serde(default)]
    pub audio_vae_config: Option<AudioVaeConfigJson>,
}

impl VoxCPMConfigJson {
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("invalid VoxCPM config.json: {e}"))
    }

    /// burn 侧的模块树配置。`inference_cfg_rate` 在 0.5B 上游 config 里
    /// 有这一键，但 0.5B 运行时把 cfg 值留在 `generate()` 的入参上
    /// （synthesize 现传 2.0＝上游同一默认）⇒ wire 面收下、映射面不消费。
    pub fn to_burn_config(&self) -> VoxCPMConfig {
        let lm = &self.lm_config;
        let mut lm_config = minicpm4_burn_config(lm);
        // kv_channels 缺省按 hidden/heads 算（与 voxcpm2 的 base LM 同一口径）。
        lm_config.kv_channels =
            Some(lm_config.kv_channels.unwrap_or(lm.hidden_size / lm.num_attention_heads));

        let encoder_config = VoxCPMLocEncConfig {
            hidden_dim: self.encoder_config.hidden_dim,
            ffn_dim: self.encoder_config.ffn_dim,
            num_heads: self.encoder_config.num_heads,
            num_layers: self.encoder_config.num_layers,
            kv_channels: self.encoder_config.kv_channels,
        };

        let cfm = &self.dit_config.cfm_config;
        let dit_config = VoxCPMDitConfig {
            hidden_dim: self.dit_config.hidden_dim,
            ffn_dim: self.dit_config.ffn_dim,
            num_heads: self.dit_config.num_heads,
            num_layers: self.dit_config.num_layers,
            kv_channels: self.dit_config.kv_channels,
            cfm_config: UnifiedCFMConfig {
                sigma_min: cfm.sigma_min,
                solver: cfm.solver.clone(),
                t_scheduler: cfm.t_scheduler.clone(),
            },
        };

        VoxCPMConfig {
            lm_config,
            patch_size: self.patch_size,
            feat_dim: self.feat_dim,
            residual_lm_num_layers: self.residual_lm_num_layers,
            scalar_quantization_latent_dim: self.scalar_quantization_latent_dim,
            scalar_quantization_scale: self.scalar_quantization_scale,
            encoder_config,
            dit_config,
            max_length: self.max_length,
        }
    }
}

/// Upstream's `audio_vae_config` block, verbatim shape (pydantic defaults
/// mirrored one-for-one so a partial block still means the same thing
/// upstream means).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct AudioVaeConfigJson {
    #[serde(default = "vae_default_encoder_dim")]
    pub encoder_dim: usize,
    #[serde(default = "vae_default_encoder_rates")]
    pub encoder_rates: Vec<usize>,
    #[serde(default = "vae_default_latent_dim")]
    pub latent_dim: usize,
    #[serde(default = "vae_default_decoder_dim")]
    pub decoder_dim: usize,
    #[serde(default = "vae_default_decoder_rates")]
    pub decoder_rates: Vec<usize>,
    #[serde(default = "vae_default_depthwise")]
    pub depthwise: bool,
    #[serde(default = "vae_default_sample_rate")]
    pub sample_rate: usize,
    #[serde(default = "vae_default_use_noise_block")]
    pub use_noise_block: bool,
}

fn vae_default_encoder_dim() -> usize {
    128
}
fn vae_default_encoder_rates() -> Vec<usize> {
    vec![2, 5, 8, 8]
}
fn vae_default_latent_dim() -> usize {
    64
}
fn vae_default_decoder_dim() -> usize {
    1536
}
fn vae_default_decoder_rates() -> Vec<usize> {
    vec![8, 8, 5, 2]
}
fn vae_default_depthwise() -> bool {
    true
}
fn vae_default_sample_rate() -> usize {
    16000
}
fn vae_default_use_noise_block() -> bool {
    false
}

impl AudioVaeConfigJson {
    /// The burn-side module tree config for this VAE shape.
    pub fn to_vae_config(&self) -> AudioVaeConfig {
        AudioVaeConfig::new()
            .with_encoder_dim(self.encoder_dim)
            .with_encoder_rates(self.encoder_rates.clone())
            .with_latent_dim(Some(self.latent_dim))
            .with_decoder_dim(self.decoder_dim)
            .with_decoder_rates(self.decoder_rates.clone())
            .with_depthwise(self.depthwise)
            .with_sample_rate(self.sample_rate)
            .with_use_noise_block(self.use_noise_block)
    }
}

impl VoxCPMConfigJson {
    /// The VAE shape carried by the upstream config, if any.
    ///
    /// * 0.5B -> `None` (no `audio_vae_config` block) => the caller uses the
    ///   upstream defaults (the very same ones the upstream loader uses).
    /// * 1.5  -> `Some(...)` (5-stage encoder, 44.1 kHz).
    pub fn to_vae_config(&self) -> Option<AudioVaeConfig> {
        self.audio_vae_config.as_ref().map(|c| c.to_vae_config())
    }
}

#[derive(Module, Debug)]
pub struct VoxCPM<B: Backend> {
    use_mup: bool,
    scale_emb: f32,
    pub patch_size: usize,
    pub audio_start_token: usize,
    pub audio_end_token: usize,
    pub base_lm: MiniCPMModel<B>,
    pub residual_lm: MiniCPMModel<B>,
    pub feat_encoder: VoxCPMLocEnc<B>,
    pub feat_decoder: UnifiedCFM<B>,
    pub fsq_layer: ScalarQuantizationLayer<B>,
    pub enc_to_lm_proj: Linear<B>,
    pub lm_to_dit_proj: Linear<B>,
    pub res_to_dit_proj: Linear<B>,
    pub stop_proj: Linear<B>,
    pub stop_head: Linear<B>,
}

#[allow(clippy::too_many_arguments)]
impl<B: Backend> VoxCPM<B> {
    pub fn generate<AB: Backend>(
        &mut self,
        target_text: &str,
        prompt: Option<(String, Tensor<AB, 2>)>,
        tokenizer_path: &Path,
        min_len: Option<usize>,
        max_len: Option<usize>,
        inference_timesteps: Option<usize>,
        cfg_value: Option<f32>,
        _retry_badcase: bool,
        _retry_badcase_max_times: usize,
        _retry_badcase_ratio_threshold: f32,
        // Upstream `_generate(seed=...)` -> `apply_generation_seed(seed)` ->
        // `torch.manual_seed(seed)`. Burn's ndarray backend seeds itself from
        // OS entropy, so without this the diffusion noise differs on every
        // run => the same sentence is not reproducible and cannot be
        // compared value-by-value against upstream.
        seed: Option<u64>,
        audio_vae: &AudioVae<AB>,
        device: &B::Device,
        adevice: &AB::Device,
    ) -> Tensor<AB, 1> {
        // Upstream's seed semantics: one `manual_seed` before the sampling
        // loop, so the whole noise stream is reproducible.
        if let Some(seed) = seed {
            B::seed(device, seed);
        }
        // ⚠️ **上游那条 tokenize 路径**（`mask_multichar_chinese_tokens` ⇒
        // `tokenizer.tokenize(text)` ⇒ **无 BOS** ＋ CJK 逐字拆）—— gen 1 与
        // gen 2 走**同一条**上游路径 ⇒ ⇒ 同一个构造器。Encoding the raw vocab
        // (no per-character split) is what made gen 1 read tokens it was never
        // trained on; adding a BOS shifts the whole sequence by one.
        let tokenizer = super::tokenizer::VoxCpmTokenizer::from_file(tokenizer_path)
            .expect("failed to load the upstream tokenizer.json");
        let text_token_in;
        let text_mask_in;
        let audio_feat_in;
        let audio_mask_in;
        let target_text_length;
        if let Some((prompt_text, mut prompt_audio)) = prompt {
            let text = prompt_text.to_string() + target_text;
            let text_ids = tokenizer.encode_ids(&text).expect("tokenization failed");
            target_text_length = text_ids.len();
            let text_token: Tensor<B, 1, Int> = Tensor::from_data(text_ids.as_slice(), device);
            let text_token = Tensor::cat(
                vec![
                    text_token,
                    Tensor::from_data([self.audio_start_token], device),
                ],
                0,
            );
            let text_length = text_token.dims()[0];
            let patch_len = self.patch_size * audio_vae.chunk_size;
            let pad_size = prompt_audio.dims()[1] % patch_len;
            if pad_size != 0 {
                prompt_audio = Tensor::pad(
                    prompt_audio,
                    (0, patch_len - pad_size, 0, 0),
                    PadMode::Constant(0.0),
                );
            }

            let audio_feat =
                audio_vae.encode(prompt_audio.unsqueeze(), Some(audio_vae.sample_rate));

            let audio_feat = audio_feat
                .reshape([audio_vae.latent_dim as i64, -1, self.patch_size as i64])
                .permute([1, 2, 0]);

            let audio_feat = audio_feat.slice([s![..-1], s![..], s![..]]);
            let audio_feat = Tensor::from(audio_feat.to_data());
            let audio_length = audio_feat.dims()[0];
            let text_pad_token = Tensor::zeros([audio_length], device);

            let text_token = Tensor::cat(vec![text_token, text_pad_token], 0);

            let audio_pad_feat =
                Tensor::zeros([text_length, self.patch_size, audio_vae.latent_dim], device);

            let audio_feat = Tensor::cat(vec![audio_pad_feat, audio_feat], 0);

            let text_mask = Tensor::cat(
                vec![
                    Tensor::ones([text_length], device),
                    Tensor::zeros([audio_length], device),
                ],
                0,
            );

            let audio_mask = Tensor::cat(
                vec![
                    Tensor::zeros([text_length], device),
                    Tensor::ones([audio_length], device),
                ],
                0,
            );

            text_token_in = text_token;
            text_mask_in = text_mask;
            audio_feat_in = audio_feat;
            audio_mask_in = audio_mask;
        } else {
            let text = target_text;
            let text_ids = tokenizer.encode_ids(&text).expect("tokenization failed");
            target_text_length = text_ids.len();
            let text_token: Tensor<B, 1, Int> = Tensor::from_data(text_ids.as_slice(), device);
            let text_token = Tensor::cat(
                vec![
                    text_token,
                    Tensor::from_data([self.audio_start_token], device),
                ],
                0,
            );

            let text_length = text_token.dims()[0];

            let audio_feat: Tensor<B, 3> =
                Tensor::zeros([text_length, self.patch_size, audio_vae.latent_dim], device);
            let text_mask: Tensor<B, 1> = Tensor::ones([text_length], device);
            let audio_mask: Tensor<B, 1> = Tensor::zeros([text_length], device);

            text_token_in = text_token;
            text_mask_in = text_mask;
            audio_feat_in = audio_feat;
            audio_mask_in = audio_mask;
        }

        let text_token = text_token_in.unsqueeze_dim(0);
        let text_mask = text_mask_in.unsqueeze();
        let audio_feat = audio_feat_in.unsqueeze_dim(0);
        let audio_mask = audio_mask_in.unsqueeze();

        // ⚠️ **上游客口径的 max_len 夹紧**（2026-12-06，照 `_generate` 逐行）：
        // `max_len = min(int(target_text_length * ratio + 10), max_len)`。
        // 没有这一夹，短句也会生成到 max_len 上限（原来 200 patch ＝ 16 秒）
        // ⇒ ⇒ 既慢又拖尾；上游同一句只给 ~70 patch。
        let max_len = Some(clamped_max_len(
            target_text_length,
            max_len,
            _retry_badcase_ratio_threshold,
        ));

        let (latent_pred, pred_audio_feat) = self.forward(
            text_token,
            text_mask,
            audio_feat,
            audio_mask,
            min_len,
            max_len,
            inference_timesteps,
            cfg_value,
        );
        let pred_audio_feat_len = pred_audio_feat.dims()[0];

        let latent_pred: Tensor<AB, 3> =
            Tensor::from_data(latent_pred.cast(DType::F32).to_data(), adevice);

        let decode_audio = audio_vae.decode(latent_pred).squeeze_dim::<2>(0);
        // ⚠️ **上游不裁首尾**（2026-12-07 照上游逐行）：`voxcpm/model/voxcpm.py`
        // 的 `_generate` 最后一行是
        // `decode_audio = self.audio_vae.decode(latent_pred.to(torch.float32)).squeeze(1).cpu()`
        // ⇒ ⇒ **没有 `[..., 640:-640]` 这一刀**。
        // 原来 neuron 裁掉首尾各 640 个采样（16 kHz ⇒ 40 ms）⇒ ⇒ 时长比上游
        // 少 0.080 s（1.520 s vs 上游 1.600 s ⇒ 差值恰好＝两道裁剪）⇒ ⇒
        // 那一格「差多少」其实全是这一刀 ⇒ ⇒ 按上游口径去掉。
        decode_audio.squeeze()
    }

    pub fn forward(
        &mut self,
        text: Tensor<B, 2, Int>,
        text_mask: Tensor<B, 2>,
        feat: Tensor<B, 4>,
        feat_mask: Tensor<B, 2>,
        min_len: Option<usize>,
        max_len: Option<usize>,
        inference_timesteps: Option<usize>,
        cfg_value: Option<f32>,
    ) -> (Tensor<B, 3>, Tensor<B, 3>) {
        let min_len = min_len.unwrap_or(2);
        let max_len = max_len.unwrap_or(2000);
        let inference_timesteps = inference_timesteps.unwrap_or(10);
        let cfg_value = cfg_value.unwrap_or(2.0);

        let [B, T, P, D] = feat.dims();

        let feat_embed = self.feat_encoder.forward(feat.clone());
        let feat_embed = self.enc_to_lm_proj.forward(feat_embed.clone());

        let scale_emb = if self.use_mup { self.scale_emb } else { 1.0 };

        // 诊断档要打印 token ids —— `text` 下面被 embed_tokens 消费掉了 ⇒ ⇒ 先取一份。
        let debug_text_ids: Vec<i64> = if std::env::var("NEURON_VOXCPM_DEBUG_PREFILL").is_ok() {
            text.to_data().to_vec::<i64>().unwrap_or_default()
        } else {
            Vec::new()
        };

        let text_embed = match &self.base_lm.embed_tokens {
            Some(val) => val.forward(text),
            None => text.unsqueeze().float(),
        };

        let text_embed = text_embed * scale_emb;
        let combined_embed = text_mask.clone().unsqueeze_dims(&[-1]) * text_embed
            + feat_mask.clone().unsqueeze_dims(&[-1]) * feat_embed.clone();

        let mut prefix_feat_cond = feat
            .slice([s![..], s![-1], s![..], s![..]])
            .squeeze_dim::<3>(0);
        let mut pred_feat_seq = vec![];

        let debug_prefill = std::env::var("NEURON_VOXCPM_DEBUG_PREFILL").is_ok();
        // CFM 诊断档：确定性 z ⇒ CFM/DiT 那一段可与上游**逐值**对照。
        let debug_cfm_z = std::env::var("NEURON_VOXCPM_DEBUG_CFM_Z").is_ok();

        let (enc_outputs, kv_cache_tuple) = self.base_lm.forward(combined_embed, true);
        if let Some(kv_cache) = self.base_lm.kv_cache.as_mut() {
            kv_cache.fill_cache(kv_cache_tuple)
        }

        let enc_outputs = self.fsq_layer.forward(enc_outputs.clone())
            * feat_mask.clone().unsqueeze_dims(&[-1])
            + enc_outputs * text_mask.unsqueeze_dims(&[-1]);
        let mut lm_hidden: Tensor<B, 2> = enc_outputs
            .clone()
            .slice([s![..], s![-1], s![..]])
            .squeeze_dim::<2>(0);

        let (residual_enc_outputs, residual_kv_cache_tuple) = self.residual_lm.forward(
            enc_outputs.unsqueeze() + feat_mask.unsqueeze_dims(&[-1]) * feat_embed,
            true,
        );

        if let Some(kv_cache) = self.residual_lm.kv_cache.as_mut() {
            kv_cache.fill_cache(residual_kv_cache_tuple)
        }
        let mut residual_hidden = residual_enc_outputs
            .slice([s![..], s![-1], s![..]])
            .squeeze_dim::<2>(0);

        // ⚠️ **诊断档**（2026-12-07）：预填充的 base LM / 残差 LM / DiT 条件三段
        // 全部打出来 —— 那三段**没有随机数**（随机数只从 DiT 的 `z = randn` 开始）
        // ⇒ ⇒ 可以和上游 Python **逐值**对照 ⇒ ⇒ 用来分辨「LM 这一段对不对」
        // 与「DiT/CFM 那一段对不对」。默认关（设 NEURON_VOXCPM_DEBUG_PREFILL=1 开）。
        if debug_prefill {
            eprintln!("DBG text_ids {:?}", debug_text_ids);
            let dump = |tag: &str, t: &Tensor<B, 2>| {
                let vals = t.to_data().to_vec::<f32>().unwrap_or_default();
                let m = if vals.is_empty() {
                    0.0
                } else {
                    vals.iter().sum::<f32>() / vals.len() as f32
                };
                let var = if vals.is_empty() {
                    0.0
                } else {
                    vals.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / vals.len() as f32
                };
                let am = vals.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                eprintln!(
                    "DBG {} {:?} | mean={:.6} std={:.6} absmax={:.6}",
                    tag,
                    &vals[..vals.len().min(8)],
                    m,
                    var.sqrt(),
                    am
                );
            };
            dump("lm_hidden", &lm_hidden);
            dump("residual_hidden", &residual_hidden);
            let dit_hidden = self.lm_to_dit_proj.forward(lm_hidden.clone())
                + self.res_to_dit_proj.forward(residual_hidden.clone());
            dump("dit_hidden", &dit_hidden);
            let stop_logits = self
                .stop_head
                .forward(silu(self.stop_proj.forward(lm_hidden.clone())));
            let sv = stop_logits.clone().to_data().to_vec::<f32>().unwrap_or_default();
            eprintln!("DBG stop_logits {:?}", &sv[..sv.len().min(4)]);
            // 诊断档到此为止（后面的循环有随机数，没有可比性）—— 但 CFM 诊断档
            // 要往下走（它要的是 CFM 的输出，那一段在确定性 z 下可比）。
            if std::env::var("NEURON_VOXCPM_DEBUG_CFM_Z").is_err() {
                let dev = lm_hidden.device();
                return (
                    Tensor::zeros([B, D, 0], &dev),
                    Tensor::zeros([B, D, 0], &dev),
                );
            }
        }

        let mut curr_embed: Tensor<B, 3>;
        for i in 0..max_len {
            let dit_hidden_1 = self.lm_to_dit_proj.forward(lm_hidden.clone());
            let dit_hidden_2 = self.res_to_dit_proj.forward(residual_hidden);
            let dit_hidden = dit_hidden_1 + dit_hidden_2;

            let pred_feat = self
                .feat_decoder
                .forward(
                    dit_hidden,
                    inference_timesteps,
                    self.patch_size,
                    prefix_feat_cond.clone().swap_dims(1, 2),
                    None,
                    Some(cfg_value),
                    None,
                    None,
                    crate::config::env_var_result("VOXCPM_SAMPLER")
                        .ok()
                        .and_then(|s| crate::sampler::SamplerKind::parse(&s))
                        .unwrap_or(crate::sampler::SamplerKind::Euler),
                )
                .swap_dims(1, 2);

            curr_embed = self
                .feat_encoder
                .forward(pred_feat.clone().unsqueeze_dim(1));
            curr_embed = self.enc_to_lm_proj.forward(curr_embed);
            if debug_cfm_z && i == 0 {
                let vals = curr_embed.clone().to_data().to_vec::<f32>().unwrap_or_default();
                let m = if vals.is_empty() {
                    0.0
                } else {
                    vals.iter().sum::<f32>() / vals.len() as f32
                };
                let var = if vals.is_empty() {
                    0.0
                } else {
                    vals.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / vals.len() as f32
                };
                let am = vals.iter().fold(0.0f32, |a, x| a.max(x.abs()));
                eprintln!(
                    "DBG curr_embed {:?} | mean={:.6} std={:.6} absmax={:.6}",
                    &vals[..vals.len().min(8)],
                    m,
                    var.sqrt(),
                    am
                );
            }

            pred_feat_seq.push(pred_feat.clone().unsqueeze_dim(1));
            prefix_feat_cond = pred_feat.clone();

            let stop_data = self
                .stop_head
                .forward(silu(self.stop_proj.forward(lm_hidden)));

            let stop_flag: i64 = stop_data
                .clone()
                .argmax(stop_data.rank() - 1)
                .slice_dim(0, 0..1)
                // The Int dtype is backend-dependent (i64 on ndarray, i32 on
                // the CUDA backend) and the data reader does not convert, so
                // cast to i64 before reading it back.
                .cast(burn::tensor::IntDType::I64)
                .to_data()
                .to_vec::<i64>()
                .ok()
                .and_then(|v| v.first().copied())
                .unwrap_or(0);

            if i > min_len && stop_flag == 1 {
                break;
            }

            let step = self.base_lm.kv_cache.as_mut().unwrap().step();
            // ⚠️ **不包秩**（2026-12-06 修）：上游 `lm_hidden =
            // forward_step(...).clone()` 就是 rank 2（[B, hidden]）——
            // 原来这里的 `.unsqueeze_dim(1)` 被赋值目标（lm_hidden 声明
            // rank 2）把 D2 推断成 2 ＝ 对 rank 2 做「升到 rank 2」的
            // no-op ⇒ burn 运行时判「unsqueezed rank must be greater
            // than the input rank (D=2; D2=2)」，每个 LM 步都炸（这一路
            // 此前从未被真跑过 ⇒ 真权重 e2e 当场逮到）。
            lm_hidden = self.base_lm.forward_step(
                curr_embed
                    .clone()
                    .slice([s![..], s![0], s![..]])
                    .squeeze_dim::<2>(0),
                step,
            );

            lm_hidden = self.fsq_layer.forward(lm_hidden);

            if debug_cfm_z && i == 0 {
                let vals = lm_hidden.clone().to_data().to_vec::<f32>().unwrap_or_default();
                let m = if vals.is_empty() {
                    0.0
                } else {
                    vals.iter().sum::<f32>() / vals.len() as f32
                };
                let var = if vals.is_empty() {
                    0.0
                } else {
                    vals.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / vals.len() as f32
                };
                let am = vals.iter().fold(0.0f32, |a, x| a.max(x.abs()));
                eprintln!(
                    "DBG lm_hidden_step1 {:?} | mean={:.6} std={:.6} absmax={:.6}",
                    &vals[..vals.len().min(8)],
                    m,
                    var.sqrt(),
                    am
                );
            }

            let step = self.residual_lm.kv_cache.as_mut().unwrap().step();
            // ⚠️ **同上**（2026-12-06 修）—— residual_hidden 上游同为 rank 2。
            residual_hidden = self.residual_lm.forward_step(
                lm_hidden.clone()
                    + curr_embed
                        .slice([s![..], s![0], s![..]])
                        .squeeze_dim::<2>(0),
                step,
            );
        }

        let pred_feat_seq: Tensor<B, 4> = Tensor::cat(pred_feat_seq, 1);
        let [_, t, _, d] = pred_feat_seq.dims();
        let pred_feat_seq = pred_feat_seq.permute([0, 3, 1, 2]);
        let feat_pred = pred_feat_seq.clone().reshape([B, d, t * self.patch_size]);

        (feat_pred, pred_feat_seq.squeeze_dim::<3>(0))
    }
}

#[derive(Debug, Config)]
pub struct VoxCPMLocEncConfig {
    #[config(default = 1024)]
    hidden_dim: usize,
    #[config(default = 4096)]
    ffn_dim: usize,
    #[config(default = 16)]
    num_heads: usize,
    #[config(default = 4)]
    num_layers: usize,
    kv_channels: Option<usize>,
}

impl VoxCPMLocEncConfig {
    pub fn init<B: Backend>(
        &self,
        config: MiniCPMConfig,
        input_dim: usize,
        device: &B::Device,
    ) -> VoxCPMLocEnc<B> {
        assert!(config.vocab_size == 0);
        VoxCPMLocEnc {
            special_token: burn::module::Param::from_tensor(Tensor::random(
                [1, 1, 1, config.hidden_size],
                Default::default(),
                device,
            )),
            in_proj: LinearConfig::new(input_dim, config.hidden_size)
                .with_bias(true)
                .init(device),
            encoder: config.init(None, device),
        }
    }
}

#[derive(Module, Debug)]
pub struct VoxCPMLocEnc<B: Backend> {
    special_token: burn::module::Param<Tensor<B, 4>>,
    in_proj: Linear<B>,
    encoder: MiniCPMModel<B>,
}

impl<B: Backend> VoxCPMLocEnc<B> {
    pub fn forward(&self, x: Tensor<B, 4>) -> Tensor<B, 3> {
        let [B, T, P, D] = x.dims();

        let x = self.in_proj.forward(x);
        let special_tokens =
            self.special_token
                .val()
                .expand([B, T, 1, self.special_token.val().dims()[3]]);
        let x = Tensor::cat(vec![special_tokens, x], 2);
        let [b, t, p, c] = x.dims();
        let x = x.reshape([b * t, p, c]);

        let (outputs, _) = self.encoder.forward(x.clone(), false);

        let cls_output = outputs.slice([s![..], s![0], s![..]]).squeeze_dim::<2>(1);
        let [bt, c] = cls_output.dims();

        cls_output.reshape([b, bt / b, c])
    }
}

#[derive(Debug, Config)]
pub struct VoxCPMDitConfig {
    #[config(default = 1024)]
    hidden_dim: usize,
    #[config(default = 4096)]
    ffn_dim: usize,
    #[config(default = 16)]
    num_heads: usize,
    #[config(default = 4)]
    num_layers: usize,
    kv_channels: Option<usize>,
    pub cfm_config: UnifiedCFMConfig,
}

#[derive(Debug, Config)]
pub struct ScalarQuantizationLayerConfig {
    in_dim: usize,
    out_dim: usize,
    latent_dim: usize,
    scale: usize,
}

impl ScalarQuantizationLayerConfig {
    pub fn init<B: Backend>(&self, device: &B::Device) -> ScalarQuantizationLayer<B> {
        ScalarQuantizationLayer {
            in_proj: LinearConfig::new(self.in_dim, self.latent_dim).init(device),
            out_proj: LinearConfig::new(self.latent_dim, self.out_dim).init(device),
            scale: self.scale,
        }
    }
}

#[derive(Module, Debug)]
pub struct ScalarQuantizationLayer<B: Backend> {
    in_proj: Linear<B>,
    out_proj: Linear<B>,
    scale: usize,
}

impl<B: Backend> ScalarQuantizationLayer<B> {
    pub fn forward<const D: usize>(&self, hidden: Tensor<B, D>) -> Tensor<B, D> {
        let hidden = self.in_proj.forward(hidden);
        let hidden = tanh(hidden);

        // The scale multiplies the activations, so it must be a float
        // scalar: an integer scalar would make the multiply a mixed
        // int/float op, which the f16 GPU backend rejects ("DTypeMismatch").
        let scale = self.scale as f32;

        let hidden = if B::ad_enabled(&hidden.device()) {
            let quantized = (hidden.clone() * scale).round() / scale;
            hidden.clone() + (quantized - hidden).detach()
        } else {
            (hidden * scale).round() / scale
        };
        let out = self.out_proj.forward(hidden);
        out
    }
}

#[derive(Debug, Config)]
pub struct UnifiedCFMConfig {
    #[config(default = 1e-06)]
    sigma_min: f32,
    #[config(default = "\"euler\".into()")]
    solver: String,
    #[config(default = "\"log-norm\".into()")]
    t_scheduler: String,
}

impl UnifiedCFMConfig {
    pub fn init<B: Backend>(
        &self,
        dit_config: VoxCPMLocDiTConfig,
        config: MiniCPMConfig,
        in_channels: usize,
        device: &B::Device,
    ) -> UnifiedCFM<B> {
        UnifiedCFM {
            in_channels,
            mean_mode: false,
            estimator: VoxCPMLocDiTConfig::new(in_channels).init(config, device),
        }
    }
}

#[derive(Module, Debug)]
pub struct UnifiedCFM<B: Backend> {
    in_channels: usize,
    mean_mode: bool,
    pub estimator: VoxCPMLocDiT<B>,
}

#[allow(clippy::too_many_arguments)]
impl<B: Backend> UnifiedCFM<B> {
    pub fn forward(
        &self,
        mu: Tensor<B, 2>,
        n_timesteps: usize,
        patch_size: usize,
        cond: Tensor<B, 3>,
        temperature: Option<f32>,
        cfg_value: Option<f32>,
        sway_sampling_coef: Option<f32>,
        use_cfg_zero_star: Option<bool>,
        sampler: crate::sampler::SamplerKind,
    ) -> Tensor<B, 3> {
        let temperature = temperature.unwrap_or(1.0);
        let cfg_value = cfg_value.unwrap_or(1.0);
        let sway_sampling_coef = sway_sampling_coef.unwrap_or(1.0);
        let use_cfg_zero_star = use_cfg_zero_star.unwrap_or(true);

        let [b, c] = mu.dims();
        let t = patch_size;
        // ⚠️ **上游是 `torch.randn`**（`voxcpm/modules/locdit/unified_cfm.py`）
        // ⇒ ⇒ **N(0,1)**。而 burn 的 `Distribution::Default` 是
        // **U(0,1)**（`burn-backend/src/distribution.rs`：「Uniform distribution
        // from 0 (inclusive) to 1 (exclusive)」）⇒ ⇒ **零均值变正偏、
        // 标准差 1 变 0.29** ⇒ ⇒ CFM 的采样起点就错 ⇒ ⇒ 轨迹整体偏 ⇒ ⇒
        // 出的不是人话（真权重级：0.5B 上游 1.600 s/peak 0.4261 vs neuron
        // 6.96 s/peak 0.0479；gen2 上游 2.880 s/peak 0.4978 vs neuron
        // 0.64 s/peak 0.0002 ⇒ ⇒ 那一条还是「判红＝全静音」的假失败）。
        // ⚠️ **诊断档**（2026-12-07）：`NEURON_VOXCPM_DEBUG_CFM_Z=1` ⇒ 扩散初始
        // 噪声换成**确定性序列**（与上游对照脚本逐字同式：`((idx % 97)/97)*2-1`）
        // ⇒ ⇒ 两侧喂同一份 z ⇒ ⇒ CFM/DiT 这一段就能**逐值**对照。
        let debug_cfm_z = std::env::var("NEURON_VOXCPM_DEBUG_CFM_Z").is_ok();
        // ⚠️ 确定性噪声走**共用入口**（`initial_noise`）⇒ ⇒ CFM 的 z 与 VAE
        // 的 NoiseBlock 噪声**同一个式子**⇒ ⇒ 与上游的 randn 猴补丁逐字同形
        // ⇒ ⇒ 整段输出可逐值对照（这一族不许再散落第二份实现）。
        let z: Tensor<B, 3> = initial_noise([b, self.in_channels, t], &mu.device()) * temperature;

        let t_span = Self::linespace(1.0, 0.0, (n_timesteps + 1) as u32, &mu.device());

        let t_span = t_span.clone()
            + sway_sampling_coef
                * ((std::f32::consts::PI / 2.0 * t_span.clone()).cos() - 1.0 + t_span);

        let out = self.solve_euler(z, t_span, mu, cond, cfg_value, use_cfg_zero_star, sampler);
        if debug_cfm_z {
            let vals = out.to_data().to_vec::<f32>().unwrap_or_default();
            let m = if vals.is_empty() {
                0.0
            } else {
                vals.iter().sum::<f32>() / vals.len() as f32
            };
            let var = if vals.is_empty() {
                0.0
            } else {
                vals.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / vals.len() as f32
            };
            let am = vals.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            eprintln!(
                "DBG cfm_out {:?} | mean={:.6} std={:.6} absmax={:.6}",
                &vals[..vals.len().min(8)],
                m,
                var.sqrt(),
                am
            );
        }
        out
    }

    pub fn solve_euler(
        &self,
        mut x: Tensor<B, 3>,
        t_span: Tensor<B, 1>,
        mu: Tensor<B, 2>,
        cond: Tensor<B, 3>,
        cfg_value: f32,
        use_cfg_zero_star: bool,
        sampler: crate::sampler::SamplerKind,
    ) -> Tensor<B, 3> {
        // 栅格由 t_span **逐字**派生（VoxCPM 的时间轴就是噪声轴：sigma = t），
        // 积分规则归**统一采样器层**（crate::sampler）。
        let times: Vec<f64> = t_span
            .to_data()
            .to_vec::<f32>()
            .unwrap_or_default()
            .iter()
            .map(|v| *v as f64)
            .collect();
        let grid = crate::sampler::grid::descending_t_grid(times);
        let sampler = crate::sampler::Sampler::new(sampler, grid.clone());
        let mut history: Vec<Tensor<B, 3>> = Vec::new();

        let t_span_len = t_span.dims()[0];
        let zero_init_steps = *[1, (t_span_len as f32 * 0.04) as usize]
            .iter()
            .max()
            .unwrap();

        for step in 1..t_span_len {
            let i = step - 1;
            // 上游的 CFG zero-star 预热：这几步**不求值**，样本不动。
            if use_cfg_zero_star && step <= zero_init_steps {
                continue;
            }
            let plan = sampler.plan(i);
            // ⚠ 旧代码在 f32 上**逐累加** t 与 dt（每步 ≤1 ulp 漂移），
            // 这里取栅格的精确值 —— 更贴近上游的 t_span，差别只有舍入。
            let dt_value = -(grid.dt(i) as f32);
            let mut outputs: Vec<Tensor<B, 3>> = Vec::with_capacity(plan.nfe());
            for (k, &t_eval) in plan.eval_times.iter().enumerate() {
                // 校正器（Heun / Midpoint）的第二次求值在**预测态**上做。
                let state = if k == 0 {
                    x.clone()
                } else {
                    match plan.intermediate {
                        crate::sampler::Intermediate::EulerPredictor { coeff } => {
                            crate::sampler::burn::predictor_state(&x, &outputs[0], coeff)
                        }
                        crate::sampler::Intermediate::None => x.clone(),
                    }
                };
                let t = Tensor::<B, 1>::from_data([t_eval as f32], &mu.device());
                let dt = Tensor::<B, 1>::from_data([dt_value], &mu.device());
                let b = x.dims()[0];
                let x_in = Tensor::zeros([2 * b, self.in_channels, x.dims()[2]], &mu.device());
                let mu_in = Tensor::zeros([2 * b, mu.dims()[1]], &mu.device());
                let t_in = Tensor::zeros([2 * b], &mu.device());
                let dt_in = Tensor::zeros([2 * b], &mu.device());
                let cond_in = Tensor::zeros([2 * b, self.in_channels, x.dims()[2]], &mu.device());
                let x_in = x_in
                    .clone()
                    .slice_assign([s![..b], s![..], s![..]], state.clone());
                let x_in = x_in
                    .clone()
                    .slice_assign([s![b..], s![..], s![..]], state.clone());
                let mu_in = mu_in.clone().slice_assign([s![..b], s![..]], mu.clone());
                let t_in = t_in.clone().slice_assign(s![..b], t.clone());
                let t_in = t_in.clone().slice_assign(s![b..], t.clone());
                let dt_in = dt_in.clone().slice_assign(s![..b], dt.clone());
                let mut dt_in = dt_in.clone().slice_assign(s![b..], dt.clone());
                if !self.mean_mode {
                    dt_in = Tensor::zeros_like(&dt_in);
                }
                let cond_in = cond_in
                    .clone()
                    .slice_assign([s![..b], s![..], s![..]], cond.clone());
                let cond_in = cond_in
                    .clone()
                    .slice_assign([s![b..], s![..], s![..]], cond.clone());

                let dphi_dt_data = self.estimator.forward(x_in, mu_in, t_in, cond_in, dt_in);
                let data = dphi_dt_data.split(x.dims()[0], 0);
                let dphi_dt_data = data[0].clone();
                let cfg_dphi_dt_data = data[1].clone();

                let st_star = if use_cfg_zero_star {
                    let positive_flat = dphi_dt_data.clone().reshape([b as i64, -1]);
                    let negative_flat = cfg_dphi_dt_data.clone().reshape([b as i64, -1]);
                    let st_star = Self::optimized_scale(positive_flat, negative_flat);

                    let mut shape = vec![b];
                    shape.extend(std::iter::repeat_n(1, dphi_dt_data.dims().len() - 1));
                    Some(st_star.reshape(Shape::from(shape)))
                } else {
                    None
                };

                let dphi_dt = match st_star {
                    Some(val) => {
                        cfg_dphi_dt_data.clone() * val.clone()
                            + cfg_value
                                * (dphi_dt_data.clone() - cfg_dphi_dt_data.clone() * val.clone())
                    }
                    None => {
                        cfg_dphi_dt_data.clone() * 1.0
                            + cfg_value * (dphi_dt_data.clone() - cfg_dphi_dt_data.clone() * 1.0)
                    }
                };
                outputs.push(dphi_dt);
            }
            x = crate::sampler::burn::apply_plan(&plan, &x, &outputs, &history);
            if sampler.history_depth() > 0 {
                history.insert(0, outputs[0].clone());
                history.truncate(sampler.history_depth());
            }
        }
        x
    }

    fn optimized_scale<const D: usize>(
        positive_flat: Tensor<B, D>,
        negative_flat: Tensor<B, D>,
    ) -> Tensor<B, D> {
        let dot_product = (positive_flat * negative_flat.clone()).sum_dim(1);
        let squared_norm = (negative_flat.square()).sum_dim(1) + 1e-8;
        dot_product / squared_norm
    }

    fn linespace(start: f32, end: f32, steps: u32, device: &B::Device) -> Tensor<B, 1> {
        let arrange = Tensor::<B, 1, Int>::arange(0..steps as i64, device);
        arrange.float() * (end - start) / (steps - 1) + start
    }
}

#[derive(Debug, Config)]
pub struct VoxCPMLocDiTConfig {
    in_channels: usize,
}

impl VoxCPMLocDiTConfig {
    pub fn init<B: Backend>(&self, config: MiniCPMConfig, device: &B::Device) -> VoxCPMLocDiT<B> {
        let out_channels = self.in_channels;
        VoxCPMLocDiT {
            in_proj: LinearConfig::new(self.in_channels, config.hidden_size)
                .with_bias(true)
                .init(device),
            cond_proj: LinearConfig::new(self.in_channels, config.hidden_size)
                .with_bias(true)
                .init(device),
            out_proj: LinearConfig::new(config.hidden_size, out_channels)
                .with_bias(true)
                .init(device),
            time_embeddings: SinusoidalPosEmbConfig::new(config.hidden_size).init(device),
            time_mlp: TimestepEmbeddingConfig::new(config.hidden_size, config.hidden_size)
                .init(device),
            delta_time_mlp: TimestepEmbeddingConfig::new(config.hidden_size, config.hidden_size)
                .init(device),
            decoder: config.init(None, device),
        }
    }
}

#[derive(Module, Debug)]
pub struct VoxCPMLocDiT<B: Backend> {
    pub in_proj: Linear<B>,
    cond_proj: Linear<B>,
    out_proj: Linear<B>,
    pub time_embeddings: SinusoidalPosEmb<B>,
    pub time_mlp: TimestepEmbedding<B>,
    delta_time_mlp: TimestepEmbedding<B>,
    decoder: MiniCPMModel<B>,
}

impl<B: Backend> VoxCPMLocDiT<B> {
    pub fn forward(
        &self,
        x: Tensor<B, 3>,
        mu: Tensor<B, 2>,
        t: Tensor<B, 1>,
        cond: Tensor<B, 3>,
        dt: Tensor<B, 1>,
    ) -> Tensor<B, 3> {
        let x = self.in_proj.forward(x.swap_dims(1, 2));
        let cond = self.cond_proj.forward(cond.swap_dims(1, 2));
        let prefix = cond.dims()[1];

        let t = self.time_embeddings.forward(t, None).cast(x.dtype());
        let t = self.time_mlp.forward(t);
        let dt = self.time_embeddings.forward(dt, None).cast(x.dtype());
        let dt = self.delta_time_mlp.forward(dt);
        let t = t + dt;

        // Upstream: `x = torch.cat([(mu + t).unsqueeze(1), cond, x], dim=1)` —
        // mu [B, h_dit] ＋ 嵌入后的 t [B, hidden]（**逐元素相加**，两者同宽）
        // → [B,1,hidden] 进序列。⚠️ 2026-12-06 修：原来写成 `t.unsqueeze()`
        // —— 嵌入后的 t 已是 rank 2 ⇒ unsqueeze 的目标秩被推断成 2＝输入秩
        // ⇒ burn 运行时判「unsqueezed rank must be greater than the input
        // rank (D=2; D2=2)」，首个 CFM 步就炸。0.5B 的 generate 路此前从未
        // 被真跑过（tiny e2e 只在 voxcpm2）⇒ 真权重 e2e（2026-12-06）当场
        // 逮到，mpk 路同样会炸（这两条路共用 generate）。
        let x = Tensor::cat(vec![(mu + t).unsqueeze_dim(1), cond, x], 1);

        let (hidden, _) = self.decoder.forward(x, false);
        let hidden = hidden.slice([s![..], s![prefix + 1..], s![..]]);
        let hidden = self.out_proj.forward(hidden);

        hidden.swap_dims(1, 2)
    }
}

#[derive(Debug, Config)]
pub struct SinusoidalPosEmbConfig {
    dim: usize,
}

impl SinusoidalPosEmbConfig {
    pub fn init<B: Backend>(&self, _device: &B::Device) -> SinusoidalPosEmb<B> {
        assert!(self.dim.is_multiple_of(2));
        SinusoidalPosEmb {
            dim: self.dim,
            _p: Default::default(),
        }
    }
}

#[derive(Module, Debug)]
pub struct SinusoidalPosEmb<B: Backend> {
    dim: usize,
    _p: PhantomData<B>,
}

impl<B: Backend> SinusoidalPosEmb<B> {
    pub fn forward(&self, x: Tensor<B, 1>, scale: Option<usize>) -> Tensor<B, 2> {
        let scale = scale.unwrap_or(1000);

        let x = if x.dims().len() < 1 {
            x.unsqueeze_dim(0)
        } else {
            x
        };
        let device = x.device();
        let half_dim = self.dim / 2;

        let emb = (10000.0_f64).ln() / (half_dim - 1) as f64;
        let emb = (Tensor::arange(0..half_dim as i64, &device).float() * -emb)
            .exp()
            .cast(x.dtype());
        // The position scale multiplies the activations, so it must be a
        // float scalar — an integer scalar makes this a mixed int/float op,
        // which the f16 GPU backend rejects ("DTypeMismatch").
        let emb = scale as f32 * x.unsqueeze_dim::<2>(1) * emb.unsqueeze_dim::<2>(0);

        let e_len = emb.dims().len();

        Tensor::cat(vec![emb.clone().sin(), emb.cos()], e_len - 1)
    }
}

#[derive(Debug, Config)]
pub struct TimestepEmbeddingConfig {
    in_channels: usize,
    time_embed_dim: usize,
    out_dim: Option<usize>,
}

impl TimestepEmbeddingConfig {
    pub fn init<B: Backend>(&self, device: &B::Device) -> TimestepEmbedding<B> {
        let time_embed_dim_out = match self.out_dim {
            Some(val) => val,
            None => self.time_embed_dim,
        };

        TimestepEmbedding {
            linear_1: LinearConfig::new(self.in_channels, self.time_embed_dim)
                .with_bias(true)
                .init(device),
            linear_2: LinearConfig::new(self.time_embed_dim, time_embed_dim_out)
                .with_bias(true)
                .init(device),
        }
    }
}

#[derive(Module, Debug)]
pub struct TimestepEmbedding<B: Backend> {
    pub linear_1: Linear<B>,
    linear_2: Linear<B>,
}

impl<B: Backend> TimestepEmbedding<B> {
    pub fn forward(&self, sample: Tensor<B, 2>) -> Tensor<B, 2> {
        let sample = self.linear_1.forward(sample);
        let sample = silu(sample);
        let sample = self.linear_2.forward(sample);
        sample
    }
}

#[cfg(test)]
mod config_json_tests {
    use super::*;

    /// 上游 `openbmb/VoxCPM-0.5B` 的 config.json **逐字**夹具（2026-12-06
    /// 从 `openbmb/VoxCPM-0.5B` 下载）—— 判据吃的就是真 wire，不抄假设：
    /// 带 `device`／`dtype` 未知键（serde 忽略）、`no_rope`／`kv_channels`
    /// 缺席（正是 burn Config derive 反序列化会炸的那两个键）。
    const UPSTREAM_CONFIG_JSON: &str = r#####"{
    "architecture": "voxcpm",
    "lm_config": {
        "bos_token_id": 1,
        "eos_token_id": 2,
        "hidden_size": 1024,
        "intermediate_size": 4096,
        "max_position_embeddings": 32768,
        "num_attention_heads": 16,
        "num_hidden_layers": 24,
        "num_key_value_heads": 2,
        "rms_norm_eps": 1e-05,
        "rope_theta": 10000,
        "rope_scaling": {
            "type": "longrope",
            "long_factor": [1.0004360675811768, 1.0668443441390991, 1.1631425619125366, 1.3025742769241333, 1.5040205717086792, 1.7941505908966064, 2.2101221084594727, 2.802666664123535, 3.6389970779418945, 4.804192543029785, 6.39855432510376, 8.527148246765137, 11.277542114257812, 14.684998512268066, 18.69317054748535, 23.13019371032715, 27.72362518310547, 32.1606559753418, 36.168827056884766, 39.57627868652344, 42.32667541503906, 44.45526885986328, 46.04962921142578, 47.21482849121094, 48.05115509033203, 48.64370346069336, 49.05967712402344, 49.34980392456055, 49.551246643066406, 49.69068145751953, 49.78697967529297, 49.85338592529297],
            "short_factor": [1.0004360675811768, 1.0668443441390991, 1.1631425619125366, 1.3025742769241333, 1.5040205717086792, 1.7941505908966064, 2.2101221084594727, 2.802666664123535, 3.6389970779418945, 4.804192543029785, 6.39855432510376, 8.527148246765137, 11.277542114257812, 14.684998512268066, 18.69317054748535, 23.13019371032715, 27.72362518310547, 32.1606559753418, 36.168827056884766, 39.57627868652344, 42.32667541503906, 44.45526885986328, 46.04962921142578, 47.21482849121094, 48.05115509033203, 48.64370346069336, 49.05967712402344, 49.34980392456055, 49.551246643066406, 49.69068145751953, 49.78697967529297, 49.85338592529297],
            "original_max_position_embeddings": 32768
        },
        "vocab_size": 73448,
        "scale_emb": 12,
        "dim_model_base": 256,
        "scale_depth": 1.4,
        "use_mup": false
    },
    "patch_size": 2,
    "feat_dim": 64,
    "scalar_quantization_latent_dim": 256,
    "scalar_quantization_scale": 9,
    "residual_lm_num_layers": 6,
    "encoder_config": {
        "hidden_dim": 1024,
        "ffn_dim": 4096,
        "num_heads": 16,
        "num_layers": 4
    },
    "dit_config": {
        "hidden_dim": 1024,
        "ffn_dim": 4096,
        "num_heads": 16,
        "num_layers": 4,
        "cfm_config": {
            "sigma_min": 1e-06,
            "solver": "euler",
            "t_scheduler": "log-norm",
            "inference_cfg_rate": 2.0
        }
    },
    "max_length": 4096,
    "device": "cuda",
    "dtype": "bfloat16"
}"#####;

    #[test]
    fn test_upstream_config_json_parses_without_burn_defaults() {
        // 2026-12-06 真权重判据当场逮到的形状：burn Config derive 的反序列化
        // 不认 defaulted 字段 ⇒ 直接喂 VoxCPMConfig 是
        // 「missing field `no_rope`」⇒ wire 面必须接得住上游这份逐字 config。
        let cfg = VoxCPMConfigJson::from_json(UPSTREAM_CONFIG_JSON)
            .expect("上游 0.5B config.json 必须能被 wire 面解析");
        let burn = cfg.to_burn_config();

        // 模块树面的关键字段跟着 wire 走。
        assert_eq!(burn.lm_config.hidden_size, 1024);
        assert_eq!(burn.lm_config.num_hidden_layers, 24);
        assert_eq!(burn.lm_config.vocab_size, 73448);
        // `no_rope` 缺席 ⇒ false（上游 0.5B 两个 LM 都带 RoPE）。
        assert!(!burn.lm_config.no_rope, "no_rope absent ⇒ false");
        // `kv_channels` 缺席 ⇒ hidden/heads（1024/16 = 64）。
        assert_eq!(burn.lm_config.kv_channels, Some(64));
        assert_eq!(burn.patch_size, 2);
        assert_eq!(burn.feat_dim, 64);
        assert_eq!(burn.residual_lm_num_layers, 6);
        assert_eq!(burn.max_length, 4096);
    }

    #[test]
    fn test_config_json_explicit_values_are_respected() {        // 变异的判据面：显式给出的键不许被缺省值盖掉。
        let mut json = UPSTREAM_CONFIG_JSON
            .replacen("\"use_mup\": false", "\"use_mup\": true, \"no_rope\": true, \"kv_channels\": 8", 1)
            .replacen("\"patch_size\": 2", "\"patch_size\": 4", 1);
        json = json.replacen("\"max_length\": 4096", "\"max_length\": 2048", 1);
        let cfg = VoxCPMConfigJson::from_json(&json).expect("显式键的 config 必须解析");
        let burn = cfg.to_burn_config();
        assert!(burn.lm_config.no_rope, "显式 no_rope=true 必须被尊重");
        assert_eq!(burn.lm_config.kv_channels, Some(8));
        assert!(burn.lm_config.use_mup);
        assert_eq!(burn.patch_size, 4);
        assert_eq!(burn.max_length, 2048);
    }

    // ------------------------------------------------------------------
    // 三代（0.5B / 1.5 / 2）的形状分工 —— 2026-12-06
    //
    // 上游三代共用同一套模型类（`architecture: "voxcpm"` ⇒ 0.5B 与 1.5
    // 同一个 `VoxCPMModel`；`"voxcpm2"` 才是另一套），差别**全在
    // config.json 里**：1.5 比 0.5B 深一层（encoder/DiT/residual LM 都是
    // 8 层）、`patch_size` 从 2 变 4，并**第一次带上
    // `audio_vae_config`**（5 段 strides ＋ 44.1 kHz）⇒ ⇒ 那一段不进
    // wire 面，1.5 的 AudioVAE 模块树就跟 checkpoint 对不上（权重装不进
    // 去）。这一格把「1.5 的形状逐字来自上游 config」钉住。
    // ------------------------------------------------------------------

    /// 上游 VoxCPM1.5 的 `config.json`（逐字，仓内夹具）：
    /// `https://huggingface.co/openbmb/VoxCPM1.5/raw/main/config.json`
    /// （2026-12-06 取）。
    const UPSTREAM_VOXCPM15_CONFIG_JSON: &str = include_str!("fixtures/voxcpm1_5_config.json");

    #[test]
    fn test_voxcpm15_upstream_config_drives_the_vae_shape() {
        let cfg = VoxCPMConfigJson::from_json(UPSTREAM_VOXCPM15_CONFIG_JSON)
            .expect("上游 1.5 config.json 必须能被 wire 面解析");
        let vae = cfg
            .to_vae_config()
            .expect("1.5 的 config 带 audio_vae_config ⇒ 必须给出 VAE 形状");
        assert_eq!(vae.encoder_rates, vec![2, 3, 6, 7, 7], "1.5 的 encoder 是 5 段");
        assert_eq!(vae.decoder_rates, vec![7, 7, 6, 3, 2], "1.5 的 decoder 是 5 段");
        assert_eq!(vae.encoder_dim, 64);
        assert_eq!(vae.decoder_dim, 2048);
        assert_eq!(vae.latent_dim, Some(64));
        assert_eq!(vae.sample_rate, 44100, "1.5 的 VAE 是 44.1 kHz");
    }

    #[test]
    fn test_voxcpm15_upstream_config_drives_the_lm_shape() {
        let cfg = VoxCPMConfigJson::from_json(UPSTREAM_VOXCPM15_CONFIG_JSON)
            .expect("上游 1.5 config.json 必须能被 wire 面解析");
        let burn = cfg.to_burn_config();
        assert_eq!(burn.patch_size, 4, "1.5 的 patch_size 是 4（0.5B 是 2）");
        assert_eq!(burn.residual_lm_num_layers, 8, "1.5 的 residual LM 是 8 层");
        assert_eq!(burn.encoder_config.num_layers, 8, "1.5 的 feat encoder 是 8 层");
        assert_eq!(burn.dit_config.num_layers, 8, "1.5 的 DiT 是 8 层");
        assert_eq!(burn.max_length, 8192);
        assert_eq!(burn.lm_config.hidden_size, 1024);
        assert_eq!(burn.lm_config.vocab_size, 73448);
    }

    /// **负控**：0.5B 的 config 里**没有** `audio_vae_config` ⇒ 必须回上游
    /// 默认（4 段 ＋ 16 kHz）⇒ ⇒ 不许因为「1.5 有」就把 0.5B 的 VAE 一并
    /// 换掉（那会让 0.5B 的权重装不进模块树）。
    #[test]
    fn test_voxcpm05_config_has_no_vae_block_and_keeps_the_upstream_defaults() {
        let cfg = VoxCPMConfigJson::from_json(UPSTREAM_CONFIG_JSON)
            .expect("上游 0.5B config.json 必须能被 wire 面解析");
        assert!(
            cfg.to_vae_config().is_none(),
            "0.5B 没有 audio_vae_config 这一段 ⇒ 不许造一个出来"
        );
        let vae = AudioVaeConfig::default();
        assert_eq!(vae.encoder_rates, vec![2, 5, 8, 8]);
        assert_eq!(vae.decoder_rates, vec![8, 8, 5, 2]);
        assert_eq!(vae.sample_rate, 16000);
    }

    // ------------------------------------------------------------------
    // max_len 夹紧（上游客口径）—— 2026-12-06 真权重合成一分钟才一个
    // patch 时量的：原来写死 200 patch（16 秒）⇒ 短句也生成到天花板。
    // ------------------------------------------------------------------

    #[test]
    fn test_clamped_max_len_scales_with_text_length() {
        // 上游 `_generate`：min(int(len*6+10), 2000)。
        // 11 个 token ⇒ 76（**不是** 200 的天花板）。
        assert_eq!(clamped_max_len(11, None, 6.0), 76);
        assert_eq!(clamped_max_len(11, Some(200), 6.0), 76);
        // 天花板只有在文本真的很长时才起作用。
        assert_eq!(clamped_max_len(500, Some(200), 6.0), 200);
        // 长文本在 2000 的天花板下也封顶。
        assert_eq!(clamped_max_len(10_000, None, 6.0), 2000);
        // 空文本＝只有那一句「+10」的余量。
        assert_eq!(clamped_max_len(0, None, 6.0), 10);
    }

    #[test]
    fn test_clamped_max_len_rejects_meaningless_ratio() {
        // 没给／给了 0 ／给了 NaN ⇒ 回上游默认 6.0（不许把上限夹成 10）。
        assert_eq!(clamped_max_len(11, None, 0.0), 76);
        assert_eq!(clamped_max_len(11, None, -1.0), 76);
        assert_eq!(clamped_max_len(11, None, f32::NAN), 76);
        // 给了个更小的正比值 ⇒ 按它算（它是调用方的意思）。
        assert_eq!(clamped_max_len(11, None, 2.0), 32);
    }

    // ------------------------------------------------------------------
    // 0.5B 的 generate 内环（`forward`）—— **秒级判据**（2026-12-06）
    //
    // ⚠️ 为什么必须有这一格：0.5B 的内环此前**没有任何轻量判据**
    // （tiny e2e 只有 voxcpm2 有）⇒ ⇒ 两处 rank 断言错（`mu + t.unsqueeze()`
    // 与 `lm_hidden`／`residual_hidden` 的 no-op `unsqueeze_dim(1)`）在库里
    // 躺到真权重端到端合成才炸，而真权重跑一次要几十分钟、还要 1.5 GB
    // 权重 ⇒ ⇒ 那个代价没人付得起 ⇒ ⇒ 病就一直在。这一格用玩具维度把
    // **同一条内环**跑通（不碰 VAE、不碰 tokenizer 落盘），秒级。
    // ------------------------------------------------------------------

    const TINY_0_5B_CONFIG_JSON: &str = r#"{
        "lm_config": {
            "bos_token_id": 1, "eos_token_id": 2,
            "hidden_size": 32, "intermediate_size": 64,
            "max_position_embeddings": 256,
            "num_attention_heads": 8, "num_hidden_layers": 2,
            "num_key_value_heads": 2, "rms_norm_eps": 1e-05,
            "rope_theta": 10000, "kv_channels": 4,
            "rope_scaling": {
                "type": "longrope",
                "long_factor": [1.0, 1.0],
                "short_factor": [1.0, 1.0],
                "original_max_position_embeddings": 256
            },
            "vocab_size": 128,
            "use_mup": false, "scale_emb": 12,
            "dim_model_base": 256, "scale_depth": 1.4
        },
        "patch_size": 2,
        "feat_dim": 8,
        "residual_lm_num_layers": 2,
        "scalar_quantization_latent_dim": 16,
        "scalar_quantization_scale": 9,
        "encoder_config": {"hidden_dim": 32, "ffn_dim": 64, "num_heads": 8, "num_layers": 1},
        "dit_config": {
            "hidden_dim": 32, "ffn_dim": 64, "num_heads": 8, "num_layers": 1,
            "cfm_config": {
                "sigma_min": 1e-06, "solver": "euler",
                "t_scheduler": "log-norm", "inference_cfg_rate": 2.0
            }
        },
        "max_length": 256
    }"#;

    #[cfg(feature = "voxcpm")]
    #[test]
    fn test_voxcpm_forward_small_dims_runs() {
        use burn::backend::ndarray::{NdArray, NdArrayDevice};
        use burn::tensor::{Int, Tensor};

        let device = NdArrayDevice::Cpu;
        let cfg = VoxCPMConfigJson::from_json(TINY_0_5B_CONFIG_JSON)
            .expect("tiny 0.5B config 必须解析")
            .to_burn_config();
        let mut model: VoxCPM<NdArray> = cfg.init(&device);

        let patch_size = cfg.patch_size;
        let feat_dim = cfg.feat_dim;
        let t = 4usize; // 文本 4 个 token（含 <start>）

        // [B, T] 的 token 与 mask —— 不经过 tokenizer（这一格要钉的是
        // 内环的秩，不是分词）。
        let text_token: Tensor<NdArray, 2, Int> =
            Tensor::from_data([[3i64, 5, 7, 101]], &device);
        let text_mask: Tensor<NdArray, 2> = Tensor::ones([1, t], &device);
        let feat: Tensor<NdArray, 4> = Tensor::zeros([1, t, patch_size, feat_dim], &device);
        let feat_mask: Tensor<NdArray, 2> = Tensor::zeros([1, t], &device);

        let (latent_pred, pred_audio_feat) = model.forward(
            text_token,
            text_mask,
            feat,
            feat_mask,
            Some(1), // min_len
            Some(2), // max_len（两个 patch 足够走到 CFG 循环体）
            Some(2), // inference_timesteps
            Some(2.0),
        );

        // 修前的两处 rank 断言会在这里 panic（Unsqueeze D=2 / D2=2）——
        // 能走到这行就说明内环的秩是对的。
        //
        // ⚠️ **形状按代码里的布局读**（2026-12-06 当场纠了两次假红）：
        // · `latent_pred` = `feat_pred` = reshape([B, D, t*patch_size])
        //   ⇒ **[1, feat_dim, t*patch_size]**
        // · `pred_audio_feat` = `pred_feat_seq.permute([0,3,1,2])` 再
        //   squeeze 掉 batch ⇒ **[D, t, patch_size]**（**不是** [t, p, D]）
        //   ⇒ 头一维是 **feat_dim**，第二维才是**生成的 patch 数**
        //     （≤ `max_len`），第三维是 **patch_size**。
        //   （判据一开始把这两维的次序记反 ⇒ 假红两次 ⇒ 现在按布局写死。）
        let lp = latent_pred.dims();
        let pf = pred_audio_feat.dims();
        assert_eq!(lp[0], 1, "batch 保持，got {lp:?}");
        assert_eq!(lp[1], feat_dim, "latent 通道＝feat_dim，got {lp:?}");
        assert_eq!(
            lp[2], 2 * patch_size,
            "latent 时间维＝t*patch_size（t=2 步），got {lp:?}"
        );
        assert_eq!(pf[0], feat_dim, "pred_audio_feat 头一维＝feat_dim，got {pf:?}");
        assert_eq!(pf[1], 2, "生成的 patch 数＝max_len=2，got {pf:?}");
        assert_eq!(pf[2], patch_size, "每 patch 的帧数＝patch_size，got {pf:?}");
        assert!(
            latent_pred.to_data().to_vec::<f32>().is_ok(),
            "latent_pred 必须是可读的 f32 张量"
        );
    }

    /// **扩散初始噪声必须是 N(0,1)**（2026-12-07 真权重级纠错）。
    ///
    /// ⚠️ 上游 `unified_cfm.py`：`z = torch.randn(...)` ⇒ 标准正态。而 burn 的
    /// `Distribution::Default` 是 **U(0,1)**（`burn-backend/src/distribution.rs`：
    /// 「Uniform distribution from 0 (inclusive) to 1 (exclusive)」）⇒ ⇒ 零均值
    /// 变正偏、标准差 1 变 0.29 ⇒ ⇒ **CFM 的采样起点就错** ⇒ ⇒ 出来的不是人话
    /// （真权重级：0.5B 上游 1.600 s／rms 0.0964 vs neuron 6.96 s／rms 0.0075）。
    ///
    /// 这条判据把「用哪个分布」钉死：**Normal(0,1)** 与 **Default(U(0,1))**
    /// 两条都量出来（后者作负控）⇒ ⇒ 扫描器不是恒零的假读数。
    #[test]
    fn diffusion_noise_is_standard_normal() {
        use burn::backend::ndarray::{NdArray, NdArrayDevice};

        let device = NdArrayDevice::Cpu;
        let n = 200_000usize;
        let stats = |t: Tensor<NdArray, 1>| {
            let v = t.to_data().to_vec::<f32>().expect("read");
            let m = v.iter().sum::<f32>() / v.len() as f32;
            let var = v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32;
            (m, var.sqrt())
        };

        let (m_n, s_n) = stats(initial_noise([n], &device));
        assert!(m_n.abs() < 0.02, "Normal(0,1) 的均值应≈0，实得 {m_n}");
        assert!((s_n - 1.0).abs() < 0.02, "Normal(0,1) 的标准差应≈1，实得 {s_n}");

        // 负控：burn 的 `Distribution::Default` 是 U(0,1)（均值 0.5、标准差 ~0.29）
        // —— 这一条同时证明「扫描器不是恒零的假读数」。
        let (m_d, s_d) = stats(Tensor::<NdArray, 1>::random([n], Default::default(), &device));
        assert!(m_d.abs() > 0.4, "Default 应是 U(0,1)（均值≈0.5），实得 {m_d}");
        assert!(s_d < 0.4, "Default 的标准差应≈0.29，实得 {s_d}");
    }
}
