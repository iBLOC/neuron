//! 三份模型配置的结构化读取（对应权重目录下的三个 *.config.json）。

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct DitConfig {
    pub attention_head_dim: usize,
    pub in_channels: usize,
    pub inner_dim: usize,
    pub lyric_encoder_vocab_size: usize,
    pub lyric_hidden_size: usize,
    pub max_height: usize,
    pub max_position: usize,
    pub mlp_ratio: f64,
    pub num_attention_heads: usize,
    pub num_layers: usize,
    pub out_channels: usize,
    pub patch_size: [usize; 2],
    pub rope_theta: f64,
    pub speaker_embedding_dim: usize,
    pub text_embedding_dim: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DcaeConfig {
    pub attention_head_dim: usize,
    pub decoder_act_fns: String,
    pub decoder_block_out_channels: Vec<usize>,
    pub decoder_block_types: Vec<String>,
    pub decoder_layers_per_block: Vec<usize>,
    pub decoder_norm_types: String,
    pub decoder_qkv_multiscales: Vec<Vec<usize>>,
    pub in_channels: usize,
    pub latent_channels: usize,
    pub scaling_factor: f64,
    pub upsample_block_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VocoderConfig {
    pub depths: Vec<usize>,
    pub dims: Vec<usize>,
    pub f_max: f64,
    pub f_min: f64,
    pub hop_length: usize,
    pub input_channels: usize,
    pub kernel_sizes: Vec<usize>,
    pub n_fft: usize,
    pub n_mels: usize,
    pub num_mels: usize,
    pub post_conv_kernel_size: usize,
    pub pre_conv_kernel_size: usize,
    pub resblock_dilation_sizes: Vec<Vec<usize>>,
    pub resblock_kernel_sizes: Vec<usize>,
    pub sampling_rate: usize,
    pub upsample_initial_channel: usize,
    pub upsample_kernel_sizes: Vec<usize>,
    pub upsample_rates: Vec<usize>,
    pub win_length: usize,
}
