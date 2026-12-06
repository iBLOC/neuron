//! Direct checkpoint → burn-module loading for VoxCPM2.
//!
//! Upstream ships `model.safetensors` (HF, bf16) and `audiovae.pth` (PyTorch
//! pickle, fp32). burn-store can read both formats natively, so neuron needs
//! no external weight-conversion step — but the raw tensors must be adapted
//! before they fit the burn module tree:
//!
//! 1. **dtype**: checkpoints ship bf16 (safetensors) / fp32 (pth); the ndarray
//!    backend this runtime targets has no bf16 matmul, so every tensor is
//!    converted to f32 on load.
//! 2. **Linear layout**: burn 0.21 stores `Linear.weight` as `[d_in, d_out]`
//!    while PyTorch ships `[d_out, d_in]` — 2-D `*.weight` tensors are
//!    transposed (embedding / VAE sr-condition weights keep PyTorch's
//!    `[rows, cols]` and are excluded by the `embed` name rule).
//! 3. **norm naming**: `MiniCPMRMSNorm` wraps burn's `RmsNorm`, whose param is
//!    `gamma` behind our `inner` field, while PyTorch names it `weight` —
//!    `*.input_layernorm.weight` / `*.post_attention_layernorm.weight` /
//!    `*.norm.weight` are rewritten to `*.inner.gamma`.
//! 4. **enum variants**: the audiovae/decoder layer sequences are burn enums;
//!    PyTorch paths carry no variant segment, so apply runs with
//!    `skip_enum_variants = true`.
//!
//! Conversion is lazy per tensor (`TensorSnapshot::from_closure`), so peak
//! memory is the f32 module plus one transient tensor rather than two full
//! copies of the checkpoint.

use std::path::Path;
use std::rc::Rc;

use burn::prelude::Backend;
use burn::tensor::{DType, Shape, TensorData};
use burn_store::{ModuleSnapshot, ModuleStore, PytorchStore, SafetensorsStore, TensorSnapshot};

/// Summary of one checkpoint application, mirrored out of burn-store's
/// `ApplyResult` so callers don't need the burn-store types.
#[derive(Debug, Default, Clone)]
pub struct LoadReport {
    pub applied: usize,
    pub missing: Vec<String>,
    pub unused: Vec<String>,
    pub errors: Vec<String>,
}

impl LoadReport {
    /// A load is only trustworthy when every module tensor found a checkpoint
    /// source and no shape/apply errors occurred. `unused` (checkpoint keys
    /// the module doesn't consume) is tolerated but reported.
    pub fn ensure_complete(&self, checkpoint: &str) -> Result<(), String> {
        if !self.errors.is_empty() {
            return Err(format!(
                "checkpoint '{checkpoint}': {} apply error(s): {}",
                self.errors.len(),
                self.errors.join("; ")
            ));
        }
        if !self.missing.is_empty() {
            return Err(format!(
                "checkpoint '{checkpoint}': {} module tensor(s) missing from checkpoint: {}",
                self.missing.len(),
                self.missing.join("; ")
            ));
        }
        if self.applied == 0 {
            return Err(format!(
                "checkpoint '{checkpoint}': no tensors were applied (naming mismatch?)"
            ));
        }
        Ok(())
    }
}

/// Load a PyTorch-family checkpoint (`.safetensors` / `.pth` / `.pt` / `.bin`)
/// into `module`, applying the dtype/layout/name adaptations listed in the
/// module docs.
///
/// The tensors land as f32. Use [`load_checkpoint_into_with_dtype`] to
/// materialize them in a narrower float (f16) — the GPU backend keeps its
/// weights in the backend's own dtype, and a half-precision copy halves the
/// resident memory of the 2B model.
pub fn load_checkpoint_into<B: Backend, M: ModuleSnapshot<B>>(
    module: &mut M,
    path: &Path,
) -> Result<LoadReport, String> {
    let report = load_checkpoint_into_with_dtype(module, path, DType::F32)?;
    report.ensure_complete(&path.display().to_string())?;
    Ok(report)
}

/// Like [`load_checkpoint_into`], but materializes the checkpoint tensors in
/// `dtype` (f32 or f16) instead of always f32.
pub fn load_checkpoint_into_with_dtype<B: Backend, M: ModuleSnapshot<B>>(
    module: &mut M,
    path: &Path,
    dtype: DType,
) -> Result<LoadReport, String> {
    load_checkpoint_impl(module, path, dtype, true)
}

/// **诊断档**：同一条适配管线，但**不挂完整性闸** => => 即便有模块张量
/// 没找到 checkpoint 来源、或 checkpoint 里有多出来的键，也**照样返回
/// 报告**（而不是 Err）。
///
/// 为什么要有这一档（2026-12-07）：`ensure_complete` 只查
/// 「模块 -> checkpoint」这一**正向**方向 => => checkpoint 里**多出来**的
/// 键（上游有的、neuron 模块树缺的子模块）会被**静默忽略** => => 那些
/// 子模块留在**随机初始化**状态 => => 加载绿、输出是垃圾 => => 「加载绿」
/// 这一格**证明不了**「权重对」。
///
/// 这一档只给诊断用（examples/voxcpm_load_report.rs），产品路径不走它。
pub fn load_checkpoint_reporting<B: Backend, M: ModuleSnapshot<B>>(
    module: &mut M,
    path: &Path,
) -> Result<LoadReport, String> {
    load_checkpoint_impl(module, path, DType::F32, true)
}

/// 与 [`load_checkpoint_into`] 同一条适配管线，但**不做 VoxCPM2 的 VAE
/// 路径拍平**（`decoder.model.` → `decoder.`／`decoder.sr_cond_model.` →
/// `sr_cond_model.`）。
///
/// ⚠️ 为什么要这一档（2026-12-06 真权重判据当场逮到）：0.5B 的
/// [`AudioVae`](crate::tts::voxcpm_burn::audiovae::AudioVae) 保留上游的
/// `decoder.model.N` 嵌套，checkpoint 的键**逐字**就是模块树的名字 ⇒
/// 拍平那一步反而把名字删了（122 个 `decoder.model.*` 张量「missing
/// from checkpoint」——拍平是 AudioVaeV2 把 decoder/sr_cond 提成兄弟字段
/// 那一刀的配套，对 0.5B 是误伤）。
pub fn load_checkpoint_into_upstream_nesting<B: Backend, M: ModuleSnapshot<B>>(
    module: &mut M,
    path: &Path,
) -> Result<LoadReport, String> {
    let report = load_checkpoint_impl(module, path, DType::F32, false)?;
    report.ensure_complete(&path.display().to_string())?;
    Ok(report)
}

fn load_checkpoint_impl<B: Backend, M: ModuleSnapshot<B>>(
    module: &mut M,
    path: &Path,
    dtype: DType,
    apply_vae_path_remap: bool,
) -> Result<LoadReport, String> {
    let snapshots = read_snapshots(path)?;
    let transformed =
        transform_snapshots(snapshots, dtype, &|name| name.to_string(), apply_vae_path_remap)?;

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
    Ok(report)
}

pub(crate) fn read_snapshots(path: &Path) -> Result<Vec<TensorSnapshot>, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "safetensors" => {
            let mut store = SafetensorsStore::from_file(path);
            let snapshots = store
                .get_all_snapshots()
                .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            Ok(snapshots.values().cloned().collect())
        }
        "pth" | "pt" | "bin" => {
            // Upstream ships `audiovae.pth` as a Lightning-style wrapper
            // `{metadata: {...}, state_dict: {...}}`; a plain
            // `torch.save(state_dict)` file is flat at the top level. Try the
            // wrapped form first and fall back to flat when the file has no
            // `state_dict` key (burn-store errors with KeyNotFound instead of
            // falling back itself). The failed first parse costs one pickle
            // walk; snapshots are lazy closures, so no tensor data moves.
            //
            // `map_indices_contiguous(false)` is required: upstream's VAE
            // decoder lists carry gaps (the sample-rate conditioning lives at
            // indices 2..7, and the decoder's `model` list interleaves
            // blocks with plain convs), and burn-store's default contiguous
            // renumbering would compact those gaps and silently shift every
            // sr-condition tensor onto the wrong decoder stage.
            let mut wrapped = PytorchStore::from_file(path)
                .with_top_level_key("state_dict")
                .map_indices_contiguous(false);
            match wrapped.get_all_snapshots() {
                Ok(snapshots) => Ok(snapshots.values().cloned().collect()),
                Err(_) => {
                    let mut store = PytorchStore::from_file(path).map_indices_contiguous(false);
                    let snapshots = store
                        .get_all_snapshots()
                        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
                    Ok(snapshots.values().cloned().collect())
                }
            }
        }
        other => Err(format!(
            "unsupported checkpoint extension '{other}' for {} (expected .safetensors / .pth)",
            path.display()
        )),
    }
}

/// True for burn `Linear.weight` tensors: 2-D, suffix `.weight`, and not an
/// embedding table. Convs are 3-D and already share PyTorch's
/// `[out, in, k]` layout, so they pass through.
///
/// The embedding exclusion is an explicit suffix list, not a blanket
/// "embed" substring: the substring rule also swallowed the genuine Linear
/// layers named `x_embedder` / `c_embedder` / `t_embedder.*` in Ming-3.0
/// (the real checkpoint caught it — four shape mismatches on first load).
pub(crate) fn is_transposed_linear_weight(name: &str, rank: usize) -> bool {
    if rank != 2 || !name.ends_with(".weight") {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    // Embedding tables keep PyTorch's [rows, cols] layout:
    // - `embed_tokens` — LLM/backbone tables (both families),
    // - `word_embedder` — Ming-3.0 Aggregator's CLS table,
    // - `scale_embed` / `bias_embed` — VoxCPM2's sr-condition tables.
    let embedding_table = lower.ends_with("embed_tokens.weight")
        || lower.ends_with("word_embedder.weight")
        || lower.ends_with("scale_embed.weight")
        || lower.ends_with("bias_embed.weight");
    !embedding_table
}

/// Rewrite the upstream PyTorch VAE module tree into neuron's burn tree.
///
/// Upstream nests the VAE decoder under `decoder.model.<N>` and the
/// sample-rate conditioning under `decoder.sr_cond_model.<N>`, because the
/// PyTorch `CausalDecoder` module owns both as submodules. Neuron's burn port
/// keeps them as sibling fields of `AudioVaeV2` (`decoder` / `sr_cond_model`),
/// so the checkpoint paths are rewritten to match. The LM checkpoint
/// (`model.safetensors`) has no `decoder.*` keys at all, so this rewrite is a
/// no-op there.
fn remap_vae_path(name: &str) -> String {
    for (from, to) in [
        ("decoder.model.", "decoder."),
        ("decoder.sr_cond_model.", "sr_cond_model."),
    ] {
        if let Some(rest) = name.strip_prefix(from) {
            return format!("{to}{rest}");
        }
    }
    name.to_string()
}

/// Rewrite burn-target paths for the RmsNorm wrapper naming.
pub(crate) fn remap_norm_path(name: &str) -> String {
    for stem in ["input_layernorm", "post_attention_layernorm", "norm"] {
        let bare = format!("{stem}.weight");
        let dotted = format!(".{bare}");
        if name == bare.as_str() {
            return format!("{stem}.inner.gamma");
        }
        if let Some(base) = name.strip_suffix(&dotted) {
            return format!("{base}.{stem}.inner.gamma");
        }
    }
    name.to_string()
}

pub(crate) fn transpose_2d(data: &TensorData) -> Result<TensorData, String> {
    let rank = data.shape.rank();
    if rank != 2 {
        return Err(format!("transpose_2d expects rank 2, got rank {rank}"));
    }
    let dims = data.shape.to_vec();
    let (rows, cols) = (dims[0], dims[1]);
    let vec: Vec<f32> = data
        .to_vec()
        .map_err(|e| format!("failed to materialize tensor as f32: {e}"))?;
    let mut out = vec![0f32; rows * cols];
    for i in 0..rows {
        for j in 0..cols {
            out[j * rows + i] = vec[i * cols + j];
        }
    }
    Ok(TensorData::new(out, Shape::from([cols, rows])))
}

pub(crate) fn transform_snapshots(
    snapshots: Vec<TensorSnapshot>,
    dtype: DType,
    extra_remap: &dyn Fn(&str) -> String,
    apply_vae_path_remap: bool,
) -> Result<Vec<TensorSnapshot>, String> {
    snapshots
        .into_iter()
        .map(|snapshot| {
            let name = snapshot.full_path();
            let name = if apply_vae_path_remap {
                remap_vae_path(&name)
            } else {
                name
            };
            let name = extra_remap(&name);
            let name = remap_norm_path(&name);
            let path_stack: Vec<String> = name.split('.').map(str::to_string).collect();
            let container_stack = snapshot.container_stack.clone().unwrap_or_default();
            let tensor_id = snapshot.tensor_id.unwrap_or_default();

            let rank = snapshot.shape.rank();
            let dims = snapshot.shape.to_vec();
            let transposed = is_transposed_linear_weight(&name, rank);
            let out_dims: Vec<usize> = if transposed {
                vec![dims[1], dims[0]]
            } else {
                dims
            };

            let closure = Rc::new(move || {
                let mut data = snapshot
                    .to_data()
                    .map_err(|e| burn_store::TensorSnapshotError::DataError(e.to_string()))?;
                // The transpose math runs in f32; the final narrowing to the
                // target dtype happens after it.
                if data.dtype != DType::F32 {
                    data = data.convert::<f32>();
                }
                if transposed {
                    data = transpose_2d(&data)
                        .map_err(|e| burn_store::TensorSnapshotError::DataError(e))?;
                }
                if dtype != DType::F32 {
                    data = data.convert_dtype(dtype);
                }
                Ok(data)
            });

            Ok(TensorSnapshot::from_closure(
                closure,
                dtype,
                Shape::from(out_dims),
                path_stack,
                container_stack,
                tensor_id,
            ))
        })
        .collect()
}

/// Test-only helpers shared by the checkpoint tests (VoxCPM and Ming-3.0):
/// build a PyTorch-style fixture (transposed Linears, `weight`-named norms,
/// flat enum-less paths) from a burn module and serialize it to safetensors
/// bytes.
#[cfg(all(test, any(feature = "voxcpm", feature = "ming3")))]
pub(crate) mod fixture {
    use burn::prelude::Backend;
    use burn::tensor::TensorData;
    use burn_store::{ModuleSnapshot, TensorSnapshot};
    use std::collections::HashMap;

    use super::{is_transposed_linear_weight, transpose_2d};

    /// Serialize `{name: TensorData}` into safetensors bytes, mirroring what
    /// an upstream PyTorch `save_file` export looks like.
    pub fn serialize_safetensors(
        tensors: Vec<(String, TensorData)>,
    ) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        // TensorView borrows the payload, so the byte buffers must outlive
        // the map: stage them first, then reference them during serialize.
        let mut staged = Vec::new();
        for (name, data) in tensors {
            let f32s: Vec<f32> = data.to_vec()?;
            let mut bytes = Vec::with_capacity(f32s.len() * 4);
            for v in f32s {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            staged.push((name, data.shape.to_vec(), bytes));
        }
        let mut map = HashMap::new();
        for (name, shape, bytes) in &staged {
            let view = safetensors::tensor::TensorView::new(
                safetensors::tensor::Dtype::F32,
                shape.clone(),
                bytes,
            )
            .map_err(|e| format!("tensor view: {e}"))?;
            map.insert(name.clone(), view);
        }
        Ok(safetensors::serialize(&map, &None)?)
    }

    /// Build a PyTorch-style checkpoint from a burn module by inverting each
    /// adaptation that [`super::load_checkpoint_into`] performs.
    pub fn pytorch_style_checkpoint<B: Backend, M: ModuleSnapshot<B>>(
        module: &M,
    ) -> (Vec<u8>, Vec<(String, Vec<f32>)>) {
        let burn_snapshots = module.collect(None, None, true);
        let mut tensors = Vec::new();
        let mut expected = Vec::new();
        for snapshot in burn_snapshots {
            let burn_name = snapshot.full_path();
            let data = snapshot.to_data().unwrap();
            let f32s = data.to_vec::<f32>().unwrap();
            expected.push((burn_name.clone(), f32s));

            let (name, data) = if burn_name.ends_with(".inner.gamma") {
                (burn_name.replace(".inner.gamma", ".weight"), data)
            } else if is_transposed_linear_weight(&burn_name, data.shape.rank()) {
                (burn_name.clone(), transpose_2d(&data).unwrap())
            } else {
                (burn_name.clone(), data)
            };
            tensors.push((name, data));
        }
        (serialize_safetensors(tensors).unwrap(), expected)
    }
}

#[cfg(all(test, feature = "voxcpm"))]
mod tests {
    use burn::backend::ndarray::{NdArray, NdArrayDevice};
    use burn::module::Module;
    use burn::tensor::{Int, Shape, Tensor, TensorData};
    use burn_store::TensorSnapshot;

    use super::fixture::pytorch_style_checkpoint;
    use super::*;

    #[test]
    fn test_transpose_2d_roundtrip() {
        let data = TensorData::new(
            vec![1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0],
            Shape::from([2usize, 3]),
        );
        let t = transpose_2d(&data).unwrap();
        assert_eq!(t.shape.to_vec(), vec![3, 2]);
        let out: Vec<f32> = t.to_vec().unwrap();
        assert_eq!(out, vec![1.0, 4.0, 2.0, 5.0, 3.0, 6.0]);
        // Transposing again restores the original layout.
        let back = transpose_2d(&t).unwrap();
        assert_eq!(
            back.to_vec::<f32>().unwrap(),
            vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]
        );
    }

    #[test]
    fn test_transpose_2d_rejects_non_rank2() {
        let data = TensorData::new(vec![1.0f32; 8], Shape::from([2usize, 2, 2]));
        assert!(transpose_2d(&data).is_err());
    }

    #[test]
    fn test_is_transposed_linear_weight_rules() {
        // Linear weights → transpose.
        assert!(is_transposed_linear_weight(
            "base_lm.layers.0.self_attn.q_proj.weight",
            2
        ));
        assert!(is_transposed_linear_weight("enc_to_lm_proj.weight", 2));
        assert!(is_transposed_linear_weight("stop_head.weight", 2));
        // Embeddings keep PyTorch layout.
        assert!(!is_transposed_linear_weight(
            "base_lm.embed_tokens.weight",
            2
        ));
        assert!(!is_transposed_linear_weight(
            "decoder.sr_cond_model.2.scale_embed.weight",
            2
        ));
        assert!(!is_transposed_linear_weight(
            "decoder.sr_cond_model.2.bias_embed.weight",
            2
        ));
        // Convs are 3-D.
        assert!(!is_transposed_linear_weight("encoder.block.0.weight_v", 3));
        // Norm tensors are renamed before this check in the real pipeline.
        assert!(!is_transposed_linear_weight("base_lm.norm.weight", 1));
    }

    #[test]
    fn test_remap_vae_path_rules() {
        // Upstream PyTorch nests the decoder under `decoder.model`.
        assert_eq!(
            remap_vae_path("decoder.model.0.weight_v"),
            "decoder.0.weight_v"
        );
        assert_eq!(
            remap_vae_path("decoder.model.2.block.1.weight_v"),
            "decoder.2.block.1.weight_v"
        );
        // …and the sample-rate conditioning under `decoder.sr_cond_model`.
        assert_eq!(
            remap_vae_path("decoder.sr_cond_model.2.scale_embed.weight"),
            "sr_cond_model.2.scale_embed.weight"
        );
        // The encoder and the LM checkpoint are untouched.
        assert_eq!(
            remap_vae_path("encoder.fc_mu.weight_v"),
            "encoder.fc_mu.weight_v"
        );
        assert_eq!(
            remap_vae_path("base_lm.layers.0.self_attn.q_proj.weight"),
            "base_lm.layers.0.self_attn.q_proj.weight"
        );
    }

    #[test]
    fn test_remap_norm_path_rules() {
        assert_eq!(remap_norm_path("norm.weight"), "norm.inner.gamma");
        assert_eq!(
            remap_norm_path("base_lm.norm.weight"),
            "base_lm.norm.inner.gamma"
        );
        assert_eq!(
            remap_norm_path("base_lm.layers.0.input_layernorm.weight"),
            "base_lm.layers.0.input_layernorm.inner.gamma"
        );
        assert_eq!(
            remap_norm_path(
                "feat_decoder.estimator.decoder.layers.3.post_attention_layernorm.weight"
            ),
            "feat_decoder.estimator.decoder.layers.3.post_attention_layernorm.inner.gamma"
        );
        // Non-norm names pass through untouched.
        assert_eq!(
            remap_norm_path("base_lm.layers.0.self_attn.q_proj.weight"),
            "base_lm.layers.0.self_attn.q_proj.weight"
        );
        assert_eq!(
            remap_norm_path("fsq_layer.in_proj.bias"),
            "fsq_layer.in_proj.bias"
        );
    }

    // -----------------------------------------------------------------------
    // End-to-end fixture: simulate the upstream PyTorch-style checkpoint
    // (PyTorch Linear layout, `weight`-named norms, flat enum-less paths),
    // then run it through `load_checkpoint_into` and verify every module
    // tensor is restored bit-exact. This exercises the whole adaptation
    // pipeline without shipping a multi-GB real checkpoint in CI.
    // -----------------------------------------------------------------------

    use burn::config::Config;

    #[test]
    fn test_load_checkpoint_into_restores_minicpm_weights() {
        use crate::tts::voxcpm_burn::minicpm4::{MiniCPMConfig, MiniCPMModel};

        let device = NdArrayDevice::Cpu;
        let rope = crate::tts::voxcpm_burn::minicpm4::RopeScalingConfig::new(
            "longrope".to_string(),
            vec![1.0, 1.0],
            vec![1.0, 1.0],
            8,
        );
        // burn's Config derive omits defaulted fields (kv_channels, no_rope)
        // from the generated `new`, so set them post-construction.
        let mut config = MiniCPMConfig::new(
            1,       // bos_token_id
            2,       // eos_token_id
            8,       // hidden_size (head_dim 4 × 2 heads)
            16,      // intermediate_size
            64,      // max_position_embeddings
            2,       // num_attention_heads
            2,       // num_hidden_layers
            1,       // num_key_value_heads
            1e-5,    // rms_norm_eps
            rope,    // rope_scaling
            16,      // vocab_size (embedding present)
            false,   // use_mup
            12.0,    // scale_emb
            1,       // dim_model_base
            1.4,     // scale_depth
            10000.0, // rope_theta
        );
        config.no_rope = true; // exercises the Option-rope path
        let mut source: MiniCPMModel<NdArray> = config.init(Some((1, 64)), &device);

        let (bytes, _expected) = pytorch_style_checkpoint(&source);

        // Re-init a fresh module (different random init) and load through the
        // real checkpoint pipeline.
        let mut target: MiniCPMModel<NdArray> = config.init(Some((1, 64)), &device);

        let dir =
            std::env::temp_dir().join(format!("neuron-voxcpm2-weights-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("model.safetensors");
        std::fs::write(&path, &bytes).unwrap();

        let report = load_checkpoint_into(&mut target, &path);
        let _ = std::fs::remove_dir_all(&dir);

        let report = report.unwrap_or_else(|e| panic!("load failed: {e}"));
        assert!(report.missing.is_empty(), "missing: {:?}", report.missing);
        assert!(report.errors.is_empty(), "errors: {:?}", report.errors);
        assert!(report.applied > 0);
        assert!(report.unused.is_empty(), "unused: {:?}", report.unused);

        // The two modules must now agree tensor-for-tensor.
        let a = source.collect(None, None, false);
        let b = target.collect(None, None, false);
        assert_eq!(a.len(), b.len());
        for (sa, sb) in a.iter().zip(b.iter()) {
            assert_eq!(sa.full_path(), sb.full_path());
            let da = sa.to_data().unwrap();
            let db = sb.to_data().unwrap();
            assert_eq!(
                da.to_vec::<f32>().unwrap(),
                db.to_vec::<f32>().unwrap(),
                "tensor {} differs after load",
                sa.full_path()
            );
        }

        // And the forward pass still runs on the no_rope path.
        let input = Tensor::<NdArray, 2, Int>::from_data([[3i64, 5]], &device);
        let embeds = source.embed_tokens.as_ref().unwrap().forward(input);
        let _ = source.forward(embeds, true);
    }
}
