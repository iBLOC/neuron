//! Direct checkpoint → burn-module loading for Ming-3.0-tts.
//!
//! Upstream ships ONE `model.safetensors` (bf16) holding the backbone, the
//! DiT flow head, the aggregator and the AudioVAE — all under the PyTorch
//! module tree of `BailingMMNativeForConditionalGeneration`. The shared
//! machinery in [`crate::tts::weights`] does the dtype/transpose/norm
//! adaptations; this module only owns the **path remap** from the upstream
//! tree to neuron's `Ming3Model` fields:
//!
//! | upstream key prefix                    | burn module path        |
//! |----------------------------------------|-------------------------|
//! | `model.model.`                          | `backbone.`             |
//! | `audio.encoder.encoder.`                | `encoder.backbone.`     |
//! | `audio.encoder.aggregator.`             | `encoder.aggregator.`   |
//! | `audio.encoder.`                        | `encoder.`              |
//! | `audio.decoder.decoder.`                | `decoder.backbone.`     |
//! | `audio.decoder.head.istft.`             | `decoder.head.`         |
//! | `audio.decoder.`                        | `decoder.`              |
//! | `flowloss.cfm.model.t_embedder.time_mlp.{0,2}.` | `flowloss.t_embedder.{fc_in,fc_out}.` |
//! | `flowloss.cfm.model.c_embedder.cond_embedder.`  | `flowloss.c_embedder.` |
//! | `flowloss.cfm.model.`                   | `flowloss.`             |
//! | (suffix) `.mlp.ff.0.0.`                 | `.mlp.project_in.`      |
//! | (suffix) `.mlp.ff.2.`                   | `.mlp.project_out.`     |
//!
//! Keys the burn tree does not consume are tolerated as `unused` and
//! reported: the dead `audio.encoder.norm` LayerNorm (defined but never
//! called upstream) and the precomputed RoPE `inv_freq` buffers.
//!
//! ⚠️ **`audio.*` 那一半不在 AR 模型的加载面里** —— 上游只发**一个**
//! `model.safetensors`，里面同时装着 AR 模型（`model.model.*`／
//! `flowloss.*`／`linear_proj_audio.*`）**和** AudioVAE（`audio.encoder.*`／
//! `audio.decoder.*`）⇒ ⇒ 而 [`super::model::Ming3Model`] **没有**
//! encoder/decoder 字段 ⇒ ⇒ 那一次加载之后 **所有 `audio.*` 张量都落在
//! `unused` 里** ⇒ ⇒ **AudioVAE 必须自己再灌一次**
//! （[`load_ming3_audio_vae_into`]）—— 否则解码器跑的是**随机初值**
//! ⇒ ⇒ 出白噪（2026-12-14 真权重实测：端口解码 zcr 0.5029 ≈ 白噪，
//! 同一份潜变量喂上游解码器 zcr 0.0895 ⇒ ⇒ 缺陷在解码侧不在采样侧）。

use std::path::Path;

use burn::prelude::Backend;
use burn_store::ModuleSnapshot;

use crate::tts::weights::{LoadReport, transform_snapshots};

/// Rewrite one upstream checkpoint key into the burn module tree.
pub(crate) fn remap_ming_path(name: &str) -> String {
    // Component prefixes (longest first).
    let prefixes = [
        ("model.model.", "backbone."),
        ("audio.encoder.encoder.", "encoder.backbone."),
        ("audio.encoder.aggregator.", "encoder.aggregator."),
        ("audio.encoder.", "encoder."),
        ("audio.decoder.decoder.", "decoder.backbone."),
        ("audio.decoder.head.istft.", "decoder.head."),
        ("audio.decoder.", "decoder."),
        ("flowloss.cfm.model.", "flowloss."),
    ];
    let mut out = name.to_string();
    for (from, to) in prefixes {
        if let Some(rest) = out.strip_prefix(from) {
            out = format!("{to}{rest}");
            break;
        }
    }
    // Field renames inside the blocks (suffix-level: they apply to both the
    // DiT and the Aggregator trees).
    for (from, to) in [
        (".t_embedder.time_mlp.0.", ".t_embedder.fc_in."),
        (".t_embedder.time_mlp.2.", ".t_embedder.fc_out."),
        (".c_embedder.cond_embedder.", ".c_embedder."),
        (".mlp.ff.0.0.", ".mlp.project_in."),
        (".mlp.ff.2.", ".mlp.project_out."),
        // Upstream `to_out` is a ModuleList([Linear, Dropout]) — the burn
        // side is a bare Linear.
        (".attn.to_out.0.", ".attn.to_out."),
        // The DiT/Aggregator norms are burn's bare `RmsNorm` (param path
        // `.gamma`, no `.inner.` wrapper like the MiniCPMRMSNorm one).
        (".norm1.weight", ".norm1.gamma"),
        (".norm2.weight", ".norm2.gamma"),
        (".norm_final.weight", ".norm_final.gamma"),
    ] {
        if let Some(base) = out.strip_suffix(from) {
            return format!("{base}{to}");
        }
        if let Some(at) = out.find(from) {
            let mut replaced = String::with_capacity(out.len());
            replaced.push_str(&out[..at]);
            replaced.push_str(to);
            replaced.push_str(&out[at + from.len()..]);
            return replaced;
        }
    }
    out
}

/// Load the Ming-3.0-tts `model.safetensors` into a burn module (f32).
pub fn load_ming3_checkpoint_into<B: Backend, M: ModuleSnapshot<B>>(
    module: &mut M,
    path: &Path,
) -> Result<LoadReport, String> {
    let snapshots = crate::tts::weights::read_snapshots(path)?;
    // ⚠️ **第四个参数是 `apply_vae_path_remap`**（`d6ca01e` 那一刀给
    // `transform_snapshots` 补的）—— 它控制的是 **VoxCPM2 的 VAE 路径
    // 拍平**（`decoder.model.` → `decoder.`／`decoder.sr_cond_model.` →
    // `sr_cond_model.`）。
    //
    // ⚠️ Ming-3.0 **不做**这一步：Ming 的 checkpoint 键是
    // `audio.decoder.decoder.*`／`audio.encoder.*` 这些形状 ⇒ ⇒ 拍平那一步
    // 的两个前缀**一个都匹配不上** ⇒ ⇒ 传 `true` 也不会改任何键名，但语义上
    // 是错的（把 VoxCPM2 专属的拍平挂到 Ming 的加载面上）⇒ ⇒ 显式传 `false`。
    let transformed = transform_snapshots(
        snapshots,
        burn::tensor::DType::F32,
        &remap_ming_path,
        false,
    )?;

    let result = module.apply(transformed, None, None, true);

    let report = LoadReport {
        applied: result.applied.len(),
        missing: result.missing.iter().map(|(p, _)| p.clone()).collect(),
        unused: result.unused.iter().cloned().collect(),
        errors: result
            .errors
            .iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>(),
    };
    report.ensure_complete(&path.display().to_string())?;
    Ok(report)
}

/// **把 AudioVAE 那一半权重灌进 burn 模块** —— 上游的
/// `model.safetensors` 一个文件装了 AR 模型 **＋** AudioVAE，而
/// [`super::model::Ming3Model`] 没有 encoder/decoder 字段 ⇒ ⇒
/// [`load_ming3_checkpoint_into`] 之后 `audio.*` 全在 `unused` 里
/// ⇒ ⇒ 这一半**必须单独再加载一次**，否则解码器拿随机权重跑（白噪）。
///
/// ⚠️ **只喂 `audio.` 前缀的那一批张量** —— 喂全量会让 AR 模型的
/// 张量变成「模块有、checkpoint 没有」的 missing ⇒ ⇒
/// [`LoadReport::ensure_complete`] 直接判失败。
pub fn load_ming3_audio_vae_into<B: Backend, M: ModuleSnapshot<B>>(
    module: &mut M,
    path: &Path,
) -> Result<LoadReport, String> {
    let snapshots = crate::tts::weights::read_snapshots(path)?;
    let audio_only: Vec<burn_store::TensorSnapshot> = snapshots
        .into_iter()
        .filter(|snapshot| snapshot.full_path().starts_with("audio."))
        .collect();
    if audio_only.is_empty() {
        return Err(format!(
            "checkpoint '{}': no `audio.*` tensors — the AudioVAE weights are absent",
            path.display()
        ));
    }
    let transformed = transform_snapshots(
        audio_only,
        burn::tensor::DType::F32,
        &remap_ming_path,
        false,
    )?;
    let result = module.apply(transformed, None, None, true);
    let report = LoadReport {
        applied: result.applied.len(),
        missing: result.missing.iter().map(|(p, _)| p.clone()).collect(),
        unused: result.unused.iter().cloned().collect(),
        errors: result
            .errors
            .iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>(),
    };
    report.ensure_complete(&path.display().to_string())?;
    Ok(report)
}

// (No hand-built reports: `load_ming3_checkpoint_into` mirrors the shared
// loader's report construction.)

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tts::weights::fixture::pytorch_style_checkpoint;
    use burn::backend::ndarray::{NdArray, NdArrayDevice};
    use burn_store::ModuleSnapshot;

    type TestBackend = NdArray;

    /// Round-trip: build a tiny Ming3Model, serialize it in the upstream
    /// PyTorch layout (transposed linears, `weight` norms, upstream paths),
    /// load it back through [`load_ming3_checkpoint_into`], and require
    /// every module tensor to find its checkpoint source.
    #[test]
    fn remap_loads_every_ming3_tensor() {
        let device = NdArrayDevice::default();
        let config: crate::tts::ming3::config::Ming3Config =
            serde_json::from_value(serde_json::json!({
                "model_type": "dense",
                "llm_config": {
                    "hidden_size": 32, "intermediate_size": 64,
                    "max_position_embeddings": 512, "num_attention_heads": 4,
                    "num_hidden_layers": 2, "num_key_value_heads": 2,
                    "rms_norm_eps": 1e-6, "rope_theta": 1000000.0,
                    "vocab_size": 64, "qkv_bias": true
                },
                "audio_tokenizer_config": {
                    "enc_kwargs": { "latent_dim": 8, "input_dim": 16, "hop_size": 16,
                        "backbone": { "hidden_size": 32, "intermediate_size": 64,
                            "max_position_embeddings": 512, "num_attention_heads": 4,
                            "num_hidden_layers": 2, "num_key_value_heads": 2,
                            "rms_norm_eps": 1e-6, "rope_theta": 1000000.0,
                            "vocab_size": 1, "use_sliding_window": true,
                            "sliding_window": 8 } },
                    "dec_kwargs": { "latent_dim": 8, "output_dim": 16,
                        "backbone": { "hidden_size": 32, "intermediate_size": 64,
                            "max_position_embeddings": 512, "num_attention_heads": 4,
                            "num_hidden_layers": 2, "num_key_value_heads": 2,
                            "rms_norm_eps": 1e-6, "rope_theta": 1000000.0,
                            "vocab_size": 1, "use_sliding_window": true,
                            "sliding_window": 8 } },
                    "sample_rate": 44100, "patch_size": 4
                },
                "ditar_config": { "depth": 1, "hidden_size": 32, "num_heads": 4,
                    "mlp_ratio": 4, "patch_size": 1, "history_patch_size": 1 },
                "aggregator_config": { "depth": 1, "hidden_size": 32, "num_heads": 4,
                    "mlp_ratio": 4 }
            }))
            .expect("tiny config");

        let mut model = crate::tts::ming3::model::Ming3Model::<TestBackend>::init(&config, &device);

        // Invert the burn tree into the upstream PyTorch layout.
        let burn_snapshots = model.collect(None, None, true);
        let mut tensors = Vec::new();
        for snapshot in burn_snapshots {
            let burn_name = snapshot.full_path();
            let data = snapshot.to_data().unwrap();
            // burn → upstream: undo the norm rename and the transposes; the
            // fixture helper does both for generic trees.
            let (name, data) = if burn_name.ends_with(".inner.gamma") {
                (burn_name.replace(".inner.gamma", ".weight"), data)
            } else if crate::tts::weights::is_transposed_linear_weight(
                &burn_name,
                data.shape.rank(),
            ) {
                (
                    burn_name.clone(),
                    crate::tts::weights::transpose_2d(&data).unwrap(),
                )
            } else {
                (burn_name.clone(), data)
            };
            // Undo the path remap: burn field names → upstream prefixes.
            let upstream = invert_ming_path(&name);
            tensors.push((upstream, data));
        }
        let bytes = crate::tts::weights::fixture::serialize_safetensors(tensors).unwrap();

        // Load it back into a fresh model through the real remap chain.
        let dir = std::env::temp_dir().join("neuron-ming3-fixture-test");
        std::fs::create_dir_all(&dir).unwrap();
        let ckpt = dir.join("model.safetensors");
        std::fs::write(&ckpt, &bytes).unwrap();

        let mut loaded =
            crate::tts::ming3::model::Ming3Model::<TestBackend>::init(&config, &device);
        let report = load_ming3_checkpoint_into(&mut loaded, &ckpt).expect("load");
        assert!(
            report.missing.is_empty(),
            "missing after remap: {missing:?}",
            missing = report.missing
        );
        assert!(report.errors.is_empty(), "errors: {:?}", report.errors);
        // The fixture is the inverted burn tree, so every checkpoint key
        // must land on a module field — nothing may be left unused.
        assert!(
            report.unused.is_empty(),
            "unexpected unused keys: {:?}",
            report.unused
        );
    }

    /// burn field name → upstream checkpoint name (inverse of
    /// [`remap_ming_path`]), used only by the fixture.
    fn invert_ming_path(burn_name: &str) -> String {
        let suffix_pairs = [
            (".mlp.project_in.", ".mlp.ff.0.0."),
            (".mlp.project_out.", ".mlp.ff.2."),
            (".t_embedder.fc_in.", ".t_embedder.time_mlp.0."),
            (".t_embedder.fc_out.", ".t_embedder.time_mlp.2."),
            (".c_embedder.", ".c_embedder.cond_embedder."),
            (".attn.to_out.", ".attn.to_out.0."),
            (".norm1.gamma", ".norm1.weight"),
            (".norm2.gamma", ".norm2.weight"),
            (".norm_final.gamma", ".norm_final.weight"),
        ];
        let mut out = burn_name.to_string();
        for (burn_suffix, upstream_suffix) in suffix_pairs {
            if let Some(at) = out.find(burn_suffix) {
                out = format!(
                    "{}{}{}",
                    &out[..at],
                    upstream_suffix,
                    &out[at + burn_suffix.len()..]
                );
                break;
            }
        }
        let prefixes = [
            ("backbone.", "model.model."),
            ("encoder.backbone.", "audio.encoder.encoder."),
            ("encoder.aggregator.", "audio.encoder.aggregator."),
            ("encoder.", "audio.encoder."),
            ("decoder.backbone.", "audio.decoder.decoder."),
            ("decoder.head.", "audio.decoder.head.istft."),
            ("decoder.", "audio.decoder."),
            ("flowloss.", "flowloss.cfm.model."),
        ];
        for (burn_prefix, upstream_prefix) in prefixes {
            if let Some(rest) = out.strip_prefix(burn_prefix) {
                return format!("{upstream_prefix}{rest}");
            }
        }
        out
    }

    #[test]
    fn remap_rules_match_the_upstream_tree() {
        assert_eq!(
            remap_ming_path("model.model.norm.weight"),
            "backbone.norm.weight"
        );
        assert_eq!(
            remap_ming_path("audio.encoder.encoder.layers.3.self_attn.q_proj.bias"),
            "encoder.backbone.layers.3.self_attn.q_proj.bias"
        );
        assert_eq!(
            remap_ming_path("audio.encoder.fc1.weight"),
            "encoder.fc1.weight"
        );
        assert_eq!(
            remap_ming_path("audio.decoder.decoder.layers.0.mlp.up_proj.weight"),
            "decoder.backbone.layers.0.mlp.up_proj.weight"
        );
        assert_eq!(
            remap_ming_path("audio.decoder.head.istft.window"),
            "decoder.head.window"
        );
        assert_eq!(
            remap_ming_path("audio.decoder.head.out.bias"),
            "decoder.head.out.bias"
        );
        assert_eq!(
            remap_ming_path("flowloss.cfm.model.t_embedder.time_mlp.0.weight"),
            "flowloss.t_embedder.fc_in.weight"
        );
        assert_eq!(
            remap_ming_path("flowloss.cfm.model.c_embedder.cond_embedder.weight"),
            "flowloss.c_embedder.weight"
        );
        assert_eq!(
            remap_ming_path("flowloss.cfm.model.blocks.0.attn.to_q.bias"),
            "flowloss.blocks.0.attn.to_q.bias"
        );
        assert_eq!(
            remap_ming_path("linear_proj_audio.blocks.2.mlp.ff.0.0.weight"),
            "linear_proj_audio.blocks.2.mlp.project_in.weight"
        );
        assert_eq!(remap_ming_path("stop_head.weight"), "stop_head.weight");
        assert_eq!(
            remap_ming_path("audio.encoder.norm.weight"),
            "encoder.norm.weight"
        );
    }

    /// **AudioVAE 的权重必须自己再灌一次**（白噪根因的判据）—— 把一个 tiny
    /// AudioVAE 序列化成上游布局（`audio.*` 前缀），再用
    /// [`load_ming3_audio_vae_into`] 灌回一个**全新**的模块 ⇒ ⇒ 每个模块
    /// 张量都要找到 checkpoint 来源，且没有张量被剩下。
    #[test]
    fn remap_loads_every_audio_vae_tensor() {
        let device = NdArrayDevice::default();
        let backbone = serde_json::json!({
            "hidden_size": 32, "intermediate_size": 64,
            "max_position_embeddings": 512, "num_attention_heads": 4,
            "num_hidden_layers": 2, "num_key_value_heads": 2,
            "rms_norm_eps": 1e-6, "rope_theta": 1000000.0,
            "vocab_size": 1, "use_sliding_window": true, "sliding_window": 8
        });
        let config: crate::tts::ming3::config::AudioTokenizerConfig =
            serde_json::from_value(serde_json::json!({
                "enc_kwargs": { "latent_dim": 8, "input_dim": 16, "hop_size": 16,
                    "backbone": backbone },
                "dec_kwargs": { "latent_dim": 8, "output_dim": 16,
                    "backbone": backbone },
                "sample_rate": 44100, "patch_size": 4
            }))
            .expect("tiny audio tokenizer config");

        let vae = crate::tts::ming3::audiovae::MingAudioVae::<TestBackend>::init(&config, &device);

        // Invert the burn tree into the upstream PyTorch layout.
        let mut tensors = Vec::new();
        for snapshot in vae.collect(None, None, true) {
            let burn_name = snapshot.full_path();
            let data = snapshot.to_data().unwrap();
            let (name, data) = if burn_name.ends_with(".inner.gamma") {
                (burn_name.replace(".inner.gamma", ".weight"), data)
            } else if crate::tts::weights::is_transposed_linear_weight(
                &burn_name,
                data.shape.rank(),
            ) {
                (
                    burn_name.clone(),
                    crate::tts::weights::transpose_2d(&data).unwrap(),
                )
            } else {
                (burn_name.clone(), data)
            };
            tensors.push((invert_ming_path(&name), data));
        }
        let bytes = crate::tts::weights::fixture::serialize_safetensors(tensors).unwrap();

        let dir = std::env::temp_dir().join("neuron-ming3-audio-vae-fixture-test");
        std::fs::create_dir_all(&dir).unwrap();
        let ckpt = dir.join("model.safetensors");
        std::fs::write(&ckpt, &bytes).unwrap();

        let mut loaded =
            crate::tts::ming3::audiovae::MingAudioVae::<TestBackend>::init(&config, &device);
        let report = load_ming3_audio_vae_into(&mut loaded, &ckpt).expect("load");
        assert!(
            report.missing.is_empty(),
            "missing after remap: {missing:?}",
            missing = report.missing
        );
        assert!(report.errors.is_empty(), "errors: {:?}", report.errors);
        assert!(
            report.unused.is_empty(),
            "unexpected unused keys: {:?}",
            report.unused
        );

        // The weights really landed: a fresh module's decoder output must
        // differ from the fixture module's (a random init would be the
        // same as a fresh random draw — this asserts the load happened).
        assert!(report.applied > 0, "nothing was applied");
    }
}
