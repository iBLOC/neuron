//! Independent Rust reference forward for the EmbeddingGemma 2 text tower.
//!
//! This program is a **second, independent implementation** of the
//! upstream `EmbeddingGemma2TextModel` forward (transformers
//! `models/embedding_gemma2/modeling_embedding_gemma2.py`), written
//! from scratch against the upstream semantics. It shares **no code**
//! with `src/embedding/gemma2/` -- not the vendored candle tower, not
//! its config parser, not its weight-name mapping. Every tensor
//! operation below (RMSNorm, GELU-tanh, RoPE, GQA head expansion,
//! bidirectional + sliding-window masking, per-layer embeddings, the
//! PLE gate block, the layer scalar) is implemented here directly, so
//! the tensor it produces is a genuinely independent reference rather
//! than a transcription of the product's own tower (which would make
//! the parity judgement circular).
//!
//! Only external crates are used: `candle-core` for the tensor algebra
//! and `serde_json` for JSON.
//!
//! Usage:
//!
//! ``text
//! cargo run --release --example gemma2_ref_forward -- <out.safetensors>
//! cargo run --release --example gemma2_ref_forward -- <out.safetensors> --compare
//! cargo run --release --example gemma2_ref_forward -- --compare [--diag] [--f64]
//!
//! Modes:
//! * default -- fp32 arithmetic, exactly upstream's basis (fp32 eager on CPU).
//! * `--compare` -- explicit request for the element-wise comparison; the
//!   comparison is printed in every run anyway.
//! * `--diag` -- per-position breakdown of the residual: where it sits, how
//!   big it is relative to the anchor's magnitude, and the fp32 ULP floor.
//! * `--f64` -- the same forward in double precision. This is the key
//!   diagnostic: the anchor is an *fp32* tensor, so it sits ~1.3e-3 away from
//!   the mathematically exact value. Running in f64 therefore measures
//!   upstream's own rounding, not this implementation's.
//! `@
//!
//! * the **inputs** (`input_ids`, `attention_mask`) are read verbatim
//!   from the checked-in anchor
//!   `src/embedding/gemma2/testdata/egemma2_parity.safetensors`, so
//!   only the `reference` tensor is computed here;
//! * the **comparison** against the anchor's `reference` is always
//!   printed (max abs diff + relative error);
//! * with an output path, a safetensors file with the same three keys
//!   is written, `reference` replaced by this program's output.

use candle::{D, DType, Device, IndexOp, Result, Tensor};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Configuration (parsed from the checkpoint's `config.json`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct RawTextConfig {
    vocab_size: usize,
    hidden_size: usize,
    intermediate_size: usize,
    num_hidden_layers: usize,
    num_attention_heads: usize,
    num_key_value_heads: usize,
    head_dim: usize,
    embedding_dim: usize,
    hidden_size_per_layer_input: usize,
    rms_norm_eps: f64,
    hidden_activation: String,
    sliding_window: usize,
    layer_types: Vec<String>,
    #[serde(default)]
    per_layer_config: HashMap<String, RawLayerOverride>,
    #[serde(default)]
    rope_parameters: Option<HashMap<String, RawRopeParams>>,
    #[serde(default)]
    rope_theta: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct RawLayerOverride {
    #[serde(default)]
    head_dim: Option<usize>,
    #[serde(default)]
    num_key_value_heads: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawRopeParams {
    rope_theta: f64,
    #[serde(default)]
    rope_type: Option<String>,
}

/// One decoder layer's resolved attention shape.
#[derive(Debug, Clone)]
struct LayerCfg {
    head_dim: usize,
    num_kv_heads: usize,
    num_heads: usize,
    sliding: bool,
    rope_theta: f64,
}

/// The whole text tower's resolved configuration.
#[derive(Debug, Clone)]
struct TowerCfg {
    vocab_size: usize,
    hidden_size: usize,
    intermediate_size: usize,
    num_layers: usize,
    embedding_dim: usize,
    ple_dim: usize,
    rms_norm_eps: f64,
    sliding_window: usize,
    activation: String,
    layers: Vec<LayerCfg>,
}

impl TowerCfg {
    fn parse(raw_json: &serde_json::Value) -> Result<Self> {
        let raw: RawTextConfig = serde_json::from_value(raw_json.clone())
            .map_err(|e| candle::Error::Msg(format!("config.json: {e}")))?;
        if raw.layer_types.len() != raw.num_hidden_layers {
            return Err(candle::Error::Msg(format!(
                "layer_types has {} entries, expected {}",
                raw.layer_types.len(),
                raw.num_hidden_layers
            )));
        }
        let mut layers = Vec::with_capacity(raw.num_hidden_layers);
        for idx in 0..raw.num_hidden_layers {
            // The checkpoint keys the overrides with zero-padded decimal
            // strings ("05"); accept the plain form too.
            let over = raw
                .per_layer_config
                .get(&format!("{idx:02}"))
                .or_else(|| raw.per_layer_config.get(&idx.to_string()));
            let head_dim = over.and_then(|o| o.head_dim).unwrap_or(raw.head_dim);
            let num_kv_heads = over
                .and_then(|o| o.num_key_value_heads)
                .unwrap_or(raw.num_key_value_heads);
            let sliding = raw.layer_types[idx] == "sliding_attention";
            let layer_type = raw.layer_types[idx].clone();
            let rope_theta = match raw.rope_parameters.as_ref().and_then(|m| m.get(&layer_type)) {
                Some(p) => {
                    let flavor = p.rope_type.as_deref().unwrap_or("default");
                    if flavor != "default" {
                        return Err(candle::Error::Msg(format!(
                            "rope_type '{flavor}' is not supported (only 'default')"
                        )));
                    }
                    p.rope_theta
                }
                None => raw.rope_theta,
            };
            layers.push(LayerCfg {
                head_dim,
                num_kv_heads,
                num_heads: raw.num_attention_heads,
                sliding,
                rope_theta,
            });
        }
        Ok(Self {
            vocab_size: raw.vocab_size,
            hidden_size: raw.hidden_size,
            intermediate_size: raw.intermediate_size,
            num_layers: raw.num_hidden_layers,
            embedding_dim: raw.embedding_dim,
            ple_dim: raw.hidden_size_per_layer_input,
            rms_norm_eps: raw.rms_norm_eps,
            sliding_window: raw.sliding_window,
            activation: raw.hidden_activation,
            layers,
        })
    }
}

// ---------------------------------------------------------------------------
// Minimal safetensors reader / writer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Entry {
    dtype: String,
    shape: Vec<usize>,
    start: u64,
    end: u64,
}

/// A read-only view over a `.safetensors` file: the header is parsed
/// once, tensor payloads are then read straight off disk by byte range
/// (so the 1.49 GB checkpoint is never loaded as a whole).
struct SafeFile {
    file: File,
    header: HashMap<String, Entry>,
}

impl SafeFile {
    fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)
            .map_err(|e| candle::Error::Msg(format!("open {}: {e}", path.display())))?;
        let mut len_buf = [0u8; 8];
        file.read_exact(&mut len_buf)
            .map_err(|e| candle::Error::Msg(format!("read header len: {e}")))?;
        let header_len = u64::from_le_bytes(len_buf) as usize;
        let mut buf = vec![0u8; header_len];
        file.read_exact(&mut buf)
            .map_err(|e| candle::Error::Msg(format!("read header: {e}")))?;
        let json: serde_json::Value = serde_json::from_slice(&buf)
            .map_err(|e| candle::Error::Msg(format!("parse header: {e}")))?;
        let data_start = 8u64 + header_len as u64;
        let mut header = HashMap::new();
        let obj = json
            .as_object()
            .ok_or_else(|| candle::Error::Msg("safetensors header is not an object".into()))?;
        for (name, v) in obj {
            if name == "__metadata__" {
                continue;
            }
            let shape = v["shape"]
                .as_array()
                .ok_or_else(|| candle::Error::Msg(format!("{name}: bad shape")))?
                .iter()
                .map(|x| x.as_u64().unwrap_or(0) as usize)
                .collect::<Vec<_>>();
            let offs = v["data_offsets"]
                .as_array()
                .ok_or_else(|| candle::Error::Msg(format!("{name}: bad data_offsets")))?;
            let start = offs[0].as_u64().unwrap_or(0);
            let end = offs[1].as_u64().unwrap_or(0);
            header.insert(
                name.clone(),
                Entry {
                    dtype: v["dtype"].as_str().unwrap_or("").to_string(),
                    shape,
                    start: data_start + start,
                    end: data_start + end,
                },
            );
        }
        Ok(Self { file, header })
    }

    fn entry(&self, name: &str) -> Result<&Entry> {
        self.header
            .get(name)
            .ok_or_else(|| candle::Error::Msg(format!("checkpoint has no tensor '{name}'")))
    }

    fn read_bytes(&mut self, name: &str) -> Result<Vec<u8>> {
        let (start, end) = {
            let e = self.entry(name)?;
            (e.start, e.end)
        };
        let n = (end - start) as usize;
        self.file.seek(SeekFrom::Start(start))?;
        let mut buf = vec![0u8; n];
        self.file
            .read_exact(&mut buf)
            .map_err(|e| candle::Error::Msg(format!("read '{name}': {e}")))?;
        Ok(buf)
    }

    /// Read a tensor as f32, decoding bfloat16 on the way (the
    /// checkpoint is stored in bf16; upstream loads it as fp32).
    fn read_f32(&mut self, name: &str) -> Result<Vec<f32>> {
        let dtype = self.entry(name)?.dtype.clone();
        let raw = self.read_bytes(name)?;
        match dtype.as_str() {
            "BF16" => Ok(decode_bf16(&raw)),
            "F32" => Ok(raw
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect()),
            other => Err(candle::Error::Msg(format!(
                "tensor '{name}': unsupported dtype {other}"
            ))),
        }
    }

    /// Read one row of a 2-D tensor (used for the 262144-row embedding
    /// table, of which a batch needs only a handful of rows).
    fn read_row_f32(&mut self, name: &str, row: usize) -> Result<Vec<f32>> {
        let (dtype, shape, start) = {
            let e = self.entry(name)?;
            (e.dtype.clone(), e.shape.clone(), e.start)
        };
        if shape.len() != 2 {
            return Err(candle::Error::Msg(format!("tensor '{name}' is not 2-D")));
        }
        let cols = shape[1];
        if row >= shape[0] {
            return Err(candle::Error::Msg(format!(
                "row {row} out of range for '{name}' ({} rows)",
                shape[0]
            )));
        }
        let row_bytes = match dtype.as_str() {
            "BF16" => cols * 2,
            "F32" => cols * 4,
            other => {
                return Err(candle::Error::Msg(format!(
                    "tensor '{name}': unsupported dtype {other}"
                )))
            }
        };
        self.file
            .seek(SeekFrom::Start(start + row_bytes as u64 * row as u64))?;
        let mut buf = vec![0u8; row_bytes];
        self.file
            .read_exact(&mut buf)
            .map_err(|e| candle::Error::Msg(format!("read '{name}' row {row}: {e}")))?;
        Ok(match dtype.as_str() {
            "BF16" => decode_bf16(&buf),
            _ => buf
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect(),
        })
    }

    fn read_i64(&mut self, name: &str) -> Result<(Vec<i64>, Vec<usize>)> {
        let shape = self.entry(name)?.shape.clone();
        let raw = self.read_bytes(name)?;
        let vals = raw
            .chunks_exact(8)
            .map(|c| i64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
            .collect();
        Ok((vals, shape))
    }
}

/// bfloat16 -> f32: the bf16 payload is the top 16 bits of the f32
/// word, so the widening is exact (a shift).
fn decode_bf16(raw: &[u8]) -> Vec<f32> {
    raw.chunks_exact(2)
        .map(|c| {
            let bits = u16::from_le_bytes([c[0], c[1]]) as u32;
            f32::from_bits(bits << 16)
        })
        .collect()
}

/// Write a safetensors file: 8-byte little-endian header length, the
/// JSON header (space-padded so the payload starts 8-byte aligned),
/// then the concatenated tensor payloads.
fn write_safetensors(path: &Path, tensors: &[(&str, &str, Vec<usize>, Vec<u8>)]) -> Result<()> {
    let mut header = serde_json::Map::new();
    let mut data: Vec<u8> = Vec::new();
    for (name, dtype, shape, bytes) in tensors {
        let start = data.len() as u64;
        data.extend_from_slice(bytes);
        let end = data.len() as u64;
        header.insert(
            (*name).to_string(),
            serde_json::json!({
                "dtype": dtype,
                "shape": shape,
                "data_offsets": [start, end],
            }),
        );
    }
    let json = serde_json::to_string(&serde_json::Value::Object(header))
        .map_err(|e| candle::Error::Msg(format!("serialize header: {e}")))?;
    let mut header_bytes = json.into_bytes();
    while header_bytes.len() % 8 != 0 {
        header_bytes.push(b' ');
    }
    let mut out = Vec::with_capacity(8 + header_bytes.len() + data.len());
    out.extend_from_slice(&(header_bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&data);
    std::fs::write(path, &out)
        .map_err(|e| candle::Error::Msg(format!("write {}: {e}", path.display())))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tensor helpers (all written here; nothing is imported from the product)
// ---------------------------------------------------------------------------

/// `x * (mean(x^2) + eps)^-0.5`, optionally scaled by a learned
/// weight -- upstream `EmbeddingGemma2RMSNorm`. The mean of squares is
/// taken in f32, like upstream's `_norm(hidden_states.float())`.
fn rms_norm(x: &Tensor, weight: Option<&Tensor>, eps: f64) -> Result<Tensor> {
    let dim = x.dim(D::Minus1)? as f64;
    // Upstream computes the norm in fp32 (torch's `.float()`), which
    // is a no-op for an fp64 tensor -- so the compute dtype follows the
    // input, with fp32 as the floor.
    let compute = if x.dtype() == DType::F64 { DType::F64 } else { DType::F32 };
    let xf = x.to_dtype(compute)?;
    let mean_sq = xf.sqr()?.sum_keepdim(D::Minus1)?.affine(1.0 / dim, 0.0)?;
    let inv = mean_sq.affine(1.0, eps)?.powf(-0.5)?;
    let mut out = xf.broadcast_mul(&inv)?;
    if let Some(w) = weight {
        out = out.broadcast_mul(&w.to_dtype(compute)?)?;
    }
    Ok(out)
}

/// GELU with the tanh approximation -- upstream's `gelu_pytorch_tanh`.
fn gelu_tanh(x: &Tensor) -> Result<Tensor> {
    const SQRT_2_OVER_PI: f64 = 0.797_884_560_802_865_4;
    let xf = x.to_dtype(x.dtype())?;
    let cubic = xf.sqr()?.mul(&xf)?.affine(0.044_715, 0.0)?;
    let inner = xf.add(&cubic)?.affine(SQRT_2_OVER_PI, 0.0)?.tanh()?;
    xf.mul(&inner.affine(1.0, 1.0)?)?.affine(0.5, 0.0)
}

/// `y = x @ w^T` for a bias-free linear layer (@w@ is `[out, in]`).
fn linear(x: &Tensor, w: &Tensor) -> Result<Tensor> {
    let dims = x.dims();
    let in_features = *dims.last().expect("rank >= 1");
    let out_features = w.dim(0)?;
    let rows: usize = dims[..dims.len() - 1].iter().product();
    let flat = x.reshape((rows, in_features))?;
    let out = flat.matmul(&w.t()?)?;
    let mut out_dims = dims.to_vec();
    let last = out_dims.len() - 1;
    out_dims[last] = out_features;
    out.reshape(candle::Shape::from(out_dims))
}

/// Softmax over the last dimension, in f32 -- upstream upcasts the
/// attention weights to fp32 before softmaxing.
fn softmax_last(x: &Tensor) -> Result<Tensor> {
    let xf = x.to_dtype(x.dtype())?;
    let max = xf.max_keepdim(D::Minus1)?;
    let shifted = xf.broadcast_sub(&max)?;
    let e = shifted.exp()?;
    let sum = e.sum_keepdim(D::Minus1)?;
    e.broadcast_div(&sum)
}

/// Rotary embedding tables for `seq_len` positions, `head_dim` wide:
/// `inv_freq[i] = 1 / theta^(2i/head_dim)`, `emb = cat(freqs, freqs)`
/// (upstream's rotate-half convention).
fn rope_tables(
    seq_len: usize,
    head_dim: usize,
    theta: f64,
    dtype: DType,
    device: &Device,
) -> Result<(Tensor, Tensor)> {
    let half = head_dim / 2;
    let mut freqs = vec![0f32; seq_len * half];
    for pos in 0..seq_len {
        for i in 0..half {
            let inv_freq = 1.0 / theta.powf((2.0 * i as f64) / head_dim as f64);
            freqs[pos * half + i] = (pos as f32) * (inv_freq as f32);
        }
    }
    let f = match dtype {
        DType::F64 => {
            let wide: Vec<f64> = freqs.into_iter().map(|v| v as f64).collect();
            Tensor::from_vec(wide, (seq_len, half), device)?
        }
        _ => Tensor::from_vec(freqs, (seq_len, half), device)?,
    };
    let emb = Tensor::cat(&[&f, &f], 1)?;
    Ok((emb.cos()?, emb.sin()?))
}

/// `q * cos + rotate_half(q) * sin` for a
/// `[batch, heads, seq, head_dim]` tensor; `cos`/`sin` are
/// `[seq, head_dim]`.
fn apply_rope(x: &Tensor, cos: &Tensor, sin: &Tensor) -> Result<Tensor> {
    let (_, _, seq, head_dim) = x.dims4()?;
    let cos = cos.reshape((1, 1, seq, head_dim))?;
    let sin = sin.reshape((1, 1, seq, head_dim))?;
    let d = x.dim(D::Minus1)?;
    let first = x.i((.., .., .., ..(d / 2)))?;
    let second = x.i((.., .., .., (d / 2)..))?;
    let rotated = Tensor::cat(&[&second.neg()?, &first], D::Minus1)?;
    x.broadcast_mul(&cos)?.add(&rotated.broadcast_mul(&sin)?)
}

/// GQA head expansion with `repeat_interleave` semantics: the KV heads
/// are interleaved (kv0, kv0, kv1, kv1, ...), not repeated in blocks.
fn repeat_kv(x: &Tensor, groups: usize) -> Result<Tensor> {
    if groups <= 1 {
        return Ok(x.clone());
    }
    let (b, kv, seq, head_dim) = x.dims4()?;
    x.unsqueeze(2)?
        .expand((b, kv, groups, seq, head_dim))?
        .contiguous()?
        .reshape((b, kv * groups, seq, head_dim))
}

/// The additive attention bias `[batch, 1, seq, seq]`: a query may
/// attend to every *real* key column, and sliding layers additionally
/// require `|q - kv| <= window` (inclusive, upstream's
/// `sliding_window_bidirectional_overlay`). Padded query rows are not
/// blocked -- only the key axis carries the padding mask, exactly like
/// upstream's `and_masks(bidirectional, padding)`.
fn attention_bias(
    batch: usize,
    seq: usize,
    real: &[bool],
    sliding_window: Option<usize>,
    dtype: DType,
    device: &Device,
) -> Result<Tensor> {
    // Upstream fills blocked positions with `finfo.min`; any value that
    // underflows to zero after the softmax subtraction does the same
    // job, and -1e9 keeps the row finite.
    const BLOCKED: f32 = -1e9;
    let mut data = vec![0f32; batch * seq * seq];
    for b in 0..batch {
        for q in 0..seq {
            for k in 0..seq {
                let column_ok = real[b * seq + k];
                let band_ok = match sliding_window {
                    None => true,
                    Some(w) => q.abs_diff(k) <= w,
                };
                data[(b * seq + q) * seq + k] = if column_ok && band_ok { 0.0 } else { BLOCKED };
            }
        }
    }
    match dtype {
        DType::F64 => {
            let wide: Vec<f64> = data.into_iter().map(|v| v as f64).collect();
            Tensor::from_vec(wide, (batch, 1, seq, seq), device)
        }
        _ => Tensor::from_vec(data, (batch, 1, seq, seq), device),
    }
}

// ---------------------------------------------------------------------------
// The forward pass
// ---------------------------------------------------------------------------

/// Load a checkpoint tensor as an f32 candle tensor.
fn weight(f: &mut SafeFile, name: &str, dtype: DType, device: &Device) -> Result<Tensor> {
    let shape = f.entry(name)?.shape.clone();
    let data = f.read_f32(name)?;
    match dtype {
        DType::F64 => {
            let wide: Vec<f64> = data.into_iter().map(|v| v as f64).collect();
            Tensor::from_vec(wide, shape, device)
        }
        _ => Tensor::from_vec(data, shape, device),
    }
}

/// Gather the embedding rows for the batch's token ids.
fn embeddings(
    f: &mut SafeFile,
    ids: &Tensor,
    hidden_size: usize,
    dtype: DType,
    device: &Device,
) -> Result<Tensor> {
    let rows = ids.to_dtype(DType::U32)?.to_vec2::<u32>()?;
    let mut data = Vec::with_capacity(rows.len() * hidden_size);
    for row in &rows {
        for &id in row {
            let emb = f.read_row_f32("language_model.embed_tokens.weight", id as usize)?;
            if emb.len() != hidden_size {
                return Err(candle::Error::Msg(format!(
                    "embedding row {id} has {} entries, expected {hidden_size}",
                    emb.len()
                )));
            }
            data.extend_from_slice(&emb);
        }
    }
    let (b, t) = ids.dims2()?;
    match dtype {
        DType::F64 => {
            let wide: Vec<f64> = data.into_iter().map(|v| v as f64).collect();
            Tensor::from_vec(wide, (b, t, hidden_size), device)
        }
        _ => Tensor::from_vec(data, (b, t, hidden_size), device),
    }
}

/// The EmbeddingGemma 2 text tower forward, implemented from the
/// upstream semantics (no product code involved).
fn forward(
    cfg: &TowerCfg,
    f: &mut SafeFile,
    ids: &Tensor,
    mask_values: &[i64],
    dtype: DType,
    device: &Device,
) -> Result<Tensor> {
    let (batch, seq) = ids.dims2()?;
    if cfg.activation != "gelu_pytorch_tanh" {
        return Err(candle::Error::Msg(format!(
            "hidden_activation '{}' is not supported (only 'gelu_pytorch_tanh')",
            cfg.activation
        )));
    }
    let real: Vec<bool> = mask_values.iter().map(|v| *v != 0).collect();
    let any_pad = real.iter().any(|r| !*r);

    // --- token embeddings, scaled by sqrt(hidden_size) -----------------
    let id_values = ids.to_dtype(DType::U32)?.to_vec2::<u32>()?;
    for row in &id_values {
        for &id in row {
            if id as usize >= cfg.vocab_size {
                return Err(candle::Error::Msg(format!(
                    "token id {id} is outside the vocabulary ({})",
                    cfg.vocab_size
                )));
            }
        }
    }
    let embeds = embeddings(f, ids, cfg.hidden_size, dtype, device)?;
    let mut hidden = embeds.affine((cfg.hidden_size as f64).sqrt(), 0.0)?;

    // --- per-layer embeddings (PLE) -------------------------------------
    // projection -> scale by hidden^-0.5 -> reshape [B, T, L, PLI] -> norm
    let ple_w = weight(f, "language_model.ple.per_layer_model_projection.weight", dtype, device)?;
    let projected = linear(&hidden, &ple_w)?;
    let scaled = projected.affine((cfg.hidden_size as f64).powf(-0.5), 0.0)?;
    let ple = scaled.reshape((batch, seq, cfg.num_layers, cfg.ple_dim))?;
    let ple_norm_w = weight(f, "language_model.ple.per_layer_projection_norm.weight", dtype, device)?;
    let ple = rms_norm(&ple, Some(&ple_norm_w), cfg.rms_norm_eps)?;

    // --- attention masks, one per layer type ---------------------------
    let full_bias = if any_pad {
        Some(attention_bias(batch, seq, &real, None, dtype, device)?)
    } else {
        None
    };
    let sliding_bias = attention_bias(batch, seq, &real, Some(cfg.sliding_window), dtype, device)?;

    // --- RoPE tables, one per layer type -------------------------------
    let mut rope: HashMap<bool, (Tensor, Tensor)> = HashMap::new();
    for layer in &cfg.layers {
        if rope.contains_key(&layer.sliding) {
            continue;
        }
        let tables = rope_tables(seq, layer.head_dim, layer.rope_theta, dtype, device)?;
        rope.insert(layer.sliding, tables);
    }

    // --- decoder layers --------------------------------------------------
    for (idx, layer) in cfg.layers.iter().enumerate() {
        let p = format!("language_model.layers.{idx}");
        let head_dim = layer.head_dim;
        let num_heads = layer.num_heads;
        let groups = num_heads / layer.num_kv_heads;

        // attention sub-block
        let norm_w = weight(f, &format!("{p}.input_layernorm.weight"), dtype, device)?;
        let x = rms_norm(&hidden, Some(&norm_w), cfg.rms_norm_eps)?;

        let q_w = weight(f, &format!("{p}.self_attn.q_proj.weight"), dtype, device)?;
        let k_w = weight(f, &format!("{p}.self_attn.k_proj.weight"), dtype, device)?;
        let v_w = weight(f, &format!("{p}.self_attn.v_proj.weight"), dtype, device)?;

        let q = linear(&x, &q_w)?
            .reshape((batch, seq, num_heads, head_dim))?
            .transpose(1, 2)?
            .contiguous()?;
        let k = linear(&x, &k_w)?
            .reshape((batch, seq, layer.num_kv_heads, head_dim))?
            .transpose(1, 2)?
            .contiguous()?;
        let v = linear(&x, &v_w)?
            .reshape((batch, seq, layer.num_kv_heads, head_dim))?
            .transpose(1, 2)?
            .contiguous()?;

        let q_norm_w = weight(f, &format!("{p}.self_attn.q_norm.weight"), dtype, device)?;
        let k_norm_w = weight(f, &format!("{p}.self_attn.k_norm.weight"), dtype, device)?;
        let q = rms_norm(&q, Some(&q_norm_w), cfg.rms_norm_eps)?;
        let k = rms_norm(&k, Some(&k_norm_w), cfg.rms_norm_eps)?;
        // v-norm carries no learned scale
        let v = rms_norm(&v, None, cfg.rms_norm_eps)?;

        let (cos, sin) = &rope[&layer.sliding];
        let q = apply_rope(&q, cos, sin)?;
        let k = apply_rope(&k, cos, sin)?;

        let k = repeat_kv(&k, groups)?;
        let v = repeat_kv(&v, groups)?;

        // scores: no 1/sqrt(head_dim) scaling (the QK norm replaces it)
        let scores = q.matmul(&k.transpose(2, 3)?.contiguous()?)?;
        let bias = if layer.sliding {
            Some(&sliding_bias)
        } else {
            full_bias.as_ref()
        };
        let scores = match bias {
            Some(b) => scores.broadcast_add(b)?,
            None => scores,
        };
        let probs = softmax_last(&scores)?;
        let ctx = probs.matmul(&v.contiguous()?)?; // [B, heads, seq, head_dim]
        let ctx = ctx.transpose(1, 2)?.reshape((batch, seq, num_heads * head_dim))?;
        let o_w = weight(f, &format!("{p}.self_attn.o_proj.weight"), dtype, device)?;
        let attn_out = linear(&ctx, &o_w)?;

        let post_attn_w = weight(f, &format!("{p}.post_attention_layernorm.weight"), dtype, device)?;
        let attn_out = rms_norm(&attn_out, Some(&post_attn_w), cfg.rms_norm_eps)?;
        hidden = hidden.add(&attn_out)?;

        // MLP sub-block
        let pre_ff_w = weight(f, &format!("{p}.pre_feedforward_layernorm.weight"), dtype, device)?;
        let x = rms_norm(&hidden, Some(&pre_ff_w), cfg.rms_norm_eps)?;
        let gate_w = weight(f, &format!("{p}.mlp.gate_proj.weight"), dtype, device)?;
        let up_w = weight(f, &format!("{p}.mlp.up_proj.weight"), dtype, device)?;
        let down_w = weight(f, &format!("{p}.mlp.down_proj.weight"), dtype, device)?;
        if gate_w.dim(0)? != cfg.intermediate_size {
            return Err(candle::Error::Msg(format!(
                "layer {idx}: mlp width {} does not match config intermediate_size {}",
                gate_w.dim(0)?,
                cfg.intermediate_size
            )));
        }
        let gate = gelu_tanh(&linear(&x, &gate_w)?)?;
        let up = linear(&x, &up_w)?;
        let mlp_out = linear(&gate.mul(&up)?, &down_w)?;
        let post_ff_w = weight(f, &format!("{p}.post_feedforward_layernorm.weight"), dtype, device)?;
        let mlp_out = rms_norm(&mlp_out, Some(&post_ff_w), cfg.rms_norm_eps)?;
        hidden = hidden.add(&mlp_out)?;

        // PLE gate sub-block
        let gate_w = weight(f, &format!("{p}.ple_block.per_layer_input_gate.weight"), dtype, device)?;
        let proj_w = weight(f, &format!("{p}.ple_block.per_layer_projection.weight"), dtype, device)?;
        let ple_norm_w = weight(
            f,
            &format!("{p}.ple_block.post_per_layer_input_norm.weight"),
            dtype,
            device,
        )?;
        let layer_input = ple.i((.., .., idx, ..))?;
        let gated = gelu_tanh(&linear(&hidden, &gate_w)?)?;
        let gated = gated.mul(&layer_input)?;
        let gated = linear(&gated, &proj_w)?;
        let gated = rms_norm(&gated, Some(&ple_norm_w), cfg.rms_norm_eps)?;
        hidden = hidden.add(&gated)?;

        // trained per-layer scalar
        let scalar = f.read_f32(&format!("{p}.layer_scalar"))?;
        let scalar = scalar.first().copied().unwrap_or(1.0) as f64;
        hidden = hidden.affine(scalar, 0.0)?;
    }

    // --- final norm + embedding projection ------------------------------
    let final_w = weight(f, "language_model.norm.weight", dtype, device)?;
    let hidden = rms_norm(&hidden, Some(&final_w), cfg.rms_norm_eps)?;
    let proj_w = weight(f, "language_model.embedding_projection.weight", dtype, device)?;
    linear(&hidden, &proj_w)
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn anchor_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("embedding")
        .join("gemma2")
        .join("testdata")
        .join("egemma2_parity.safetensors")
}

fn checkpoint_dir() -> PathBuf {
    if let Ok(p) = std::env::var("GEMMA2_REF_CHECKPOINT") {
        return PathBuf::from(p);
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    PathBuf::from(home)
        .join(".neuron")
        .join("models")
        .join("gemma2")
        .join("embeddinggemma-2")
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_path: Option<PathBuf> = None;
    let mut compare = false;
    let mut diag = false;
    let mut f64_mode = false;
    for arg in &args {
        match arg.as_str() {
            "--compare" => compare = true,
            "--diag" => diag = true,
            "--f64" => f64_mode = true,
            "--help" | "-h" => {
                println!("usage: gemma2_ref_forward [out.safetensors] [--compare] [--diag] [--f64]");
                println!();
                println!("Reads the inputs from the checked-in anchor");
                println!("  {}", anchor_path().display());
                println!("and the weights from the checkpoint, recomputes the upstream");
                println!("last_hidden_state and prints the element-wise difference");
                println!("against the anchor's reference tensor.");
                return Ok(());
            }
            other => {
                if other.starts_with("--") {
                    return Err(candle::Error::Msg(format!("unknown flag '{other}'")));
                }
                out_path = Some(PathBuf::from(other));
            }
        }
    }
    if compare {
        // The comparison is printed in every run; the flag is an
        // explicit request for it, kept for scripted use.
        println!("compare   : requested explicitly");
    }

    let device = Device::Cpu;
    let anchor = anchor_path();
    if !anchor.exists() {
        return Err(candle::Error::Msg(format!(
            "anchor fixture missing: {}",
            anchor.display()
        )));
    }
    let model_dir = checkpoint_dir();
    let weights_path = model_dir.join("model.safetensors");
    if !weights_path.exists() {
        return Err(candle::Error::Msg(format!(
            "checkpoint missing: {} (download google/embeddinggemma-2 there, or set GEMMA2_REF_CHECKPOINT)",
            weights_path.display()
        )));
    }
    println!("anchor    : {}", anchor.display());
    println!("checkpoint: {}", model_dir.display());

    // --- inputs (verbatim from the anchor) ------------------------------
    let mut anchor_file = SafeFile::open(&anchor)?;
    let (ids_flat, ids_shape) = anchor_file.read_i64("input_ids")?;
    let (mask_flat, mask_shape) = anchor_file.read_i64("attention_mask")?;
    let reference_shape = anchor_file.entry("reference")?.shape.clone();
    let reference_flat = anchor_file.read_f32("reference")?;
    let (batch, seq) = (ids_shape[0], ids_shape[1]);
    let ids = Tensor::from_vec(ids_flat.clone(), (batch, seq), &device)?;

    // --- config ----------------------------------------------------------
    let config_bytes = std::fs::read(model_dir.join("config.json"))
        .map_err(|e| candle::Error::Msg(format!("read config.json: {e}")))?;
    let config_json: serde_json::Value = serde_json::from_slice(&config_bytes)
        .map_err(|e| candle::Error::Msg(format!("parse config.json: {e}")))?;
    let text_config = config_json
        .get("text_config")
        .cloned()
        .ok_or_else(|| candle::Error::Msg("config.json has no text_config".into()))?;
    let cfg = TowerCfg::parse(&text_config)?;
    println!(
        "config    : hidden={} layers={} heads={} ple_dim={} embedding_dim={}",
        cfg.hidden_size,
        cfg.num_layers,
        cfg.layers[0].num_heads,
        cfg.ple_dim,
        cfg.embedding_dim
    );

    // --- forward ---------------------------------------------------------
    // The compute dtype: fp32 mirrors upstream (fp32 eager on CPU);
    // `--f64` runs the same forward in double precision, which measures
    // how much of the residual against the fp32 anchor is upstream's
    // own rounding rather than this implementation's.
    let dtype = if f64_mode { DType::F64 } else { DType::F32 };
    println!("compute   : {dtype:?}");
    let mut weights = SafeFile::open(&weights_path)?;
    let output = forward(&cfg, &mut weights, &ids, &mask_flat, dtype, &device)?;
    let dims = output.dims();
    println!("output    : {dims:?}");

    // --- comparison against the anchor -----------------------------------
    let mine: Vec<f64> = if dtype == DType::F64 {
        output.flatten_all()?.to_vec1::<f64>()?
    } else {
        output.flatten_all()?
            .to_vec1::<f32>()?
            .into_iter()
            .map(|v| v as f64)
            .collect()
    };
    let expected: usize = reference_shape.iter().product();
    if mine.len() != expected {
        return Err(candle::Error::Msg(format!(
            "shape mismatch: computed {} elements, anchor has {expected}",
            mine.len()
        )));
    }
    let mut max_abs = 0.0f64;
    let mut max_ref = 0.0f64;
    let mut sum_sq = 0.0f64;
    for (a, b) in mine.iter().zip(reference_flat.iter()) {
        let d = (*a - *b as f64).abs();
        if d > max_abs {
            max_abs = d;
        }
        let m = b.abs() as f64;
        if m > max_ref {
            max_ref = m;
        }
        sum_sq += d * d;
    }
    let rel = max_abs / max_ref.max(1e-12);
    let rms = (sum_sq / mine.len() as f64).sqrt();
    println!(
        "compare   : max_abs={max_abs:.6e}  max_ref={max_ref:.6e}  rel={rel:.6e}  rms={rms:.6e}"
    );
    // Two yardsticks, because they answer different questions:
    //  * absolute: the tolerance the task states (1e-4). At the anchor's
    //    peak magnitude one fp32 ULP is already larger than that, so it
    //    cannot be met by any implementation that is not bit-identical to
    //    upstream's kernel sequence.
    //  * relative: the tolerance the repo's own parity test uses
    //    (rel < 2e-4, src/embedding/gemma2/parity.rs) -- the meaningful
    //    fp32-vs-fp32 yardstick.
    const ABS_TOLERANCE: f64 = 1e-4;
    const REL_TOLERANCE: f64 = 2e-4;
    let ulp_at_max = max_ref * f64::from(f32::EPSILON);
    println!(
        "verdict   : absolute {} (max_abs {:.6e} vs {:.0e}; one fp32 ULP at max_ref is {:.6e})",
        if max_abs <= ABS_TOLERANCE { "PASS" } else { "FAIL" },
        max_abs,
        ABS_TOLERANCE,
        ulp_at_max
    );
    println!(
        "verdict   : relative {} (rel {:.6e} vs {:.0e}, the repo's parity.rs yardstick)",
        if rel < REL_TOLERANCE { "PASS" } else { "FAIL" },
        rel,
        REL_TOLERANCE
    );

    if diag {
        // Where does the residual sit? One fp32 ULP at the anchor's
        // peak magnitude is the floor for *any* implementation that is
        // not bit-identical to upstream's kernel sequence.
        let ulp_at_max = max_ref * f64::from(f32::EPSILON);
        println!(
            "ulp_floor : 1 fp32 ULP at max_ref={max_ref:.6e} is {ulp_at_max:.6e} \
             (a tolerance of {ABS_TOLERANCE:.0e} is below one ULP)"
        );
        let dims = reference_shape.clone();
        let width = dims[2];
        let mut row_max = vec![0.0f64; batch * seq];
        let mut row_ref = vec![0.0f64; batch * seq];
        let mut worst = (0usize, 0usize, 0usize);
        let mut worst_d = 0.0f64;
        for (idx, (a, b)) in mine.iter().zip(reference_flat.iter()).enumerate() {
            let d = (*a - *b as f64).abs();
            let (b_i, t_i) = (idx / (seq * width), (idx / width) % seq);
            let row = b_i * seq + t_i;
            if d > row_max[row] {
                row_max[row] = d;
            }
            let m = b.abs() as f64;
            if m > row_ref[row] {
                row_ref[row] = m;
            }
            if d > worst_d {
                worst_d = d;
                worst = (b_i, t_i, idx % width);
            }
        }
        println!(
            "worst     : batch={} position={} dim={} diff={:.6e} (anchor value there = {:.6e})",
            worst.0, worst.1, worst.2, worst_d, reference_flat[worst.0 * seq * width + worst.1 * width + worst.2]
        );
        let mut max_abs_real = 0.0f64;
        let mut max_ref_real = 0.0f64;
        for b_i in 0..batch {
            for t_i in 0..seq {
                let row = b_i * seq + t_i;
                if mask_flat[row] == 0 {
                    continue; // padded position
                }
                if row_max[row] > max_abs_real {
                    max_abs_real = row_max[row];
                }
                if row_ref[row] > max_ref_real {
                    max_ref_real = row_ref[row];
                }
            }
        }
        println!(
            "real-only : max_abs={max_abs_real:.6e}  max_ref={max_ref_real:.6e}  rel={:.6e}",
            max_abs_real / max_ref_real.max(1e-12)
        );
        for b_i in 0..batch {
            let real_len = (0..seq).filter(|t| mask_flat[b_i * seq + *t] != 0).count();
            let mut worst_row = (0usize, 0.0f64);
            for t_i in 0..seq {
                let row = b_i * seq + t_i;
                if row_max[row] > worst_row.1 {
                    worst_row = (t_i, row_max[row]);
                }
            }
            println!(
                "  batch {b_i}: real_len={real_len}  worst position {} diff={:.6e}  \
                 anchor peak on real tokens={:.6e}",
                worst_row.0,
                worst_row.1,
                (0..real_len)
                    .map(|t| row_ref[b_i * seq + t])
                    .fold(0.0f64, f64::max)
            );
        }
    }

    // --- write the Rust-produced reference -------------------------------
    if let Some(path) = out_path {
        let mut id_bytes = Vec::with_capacity(ids_flat.len() * 8);
        for v in &ids_flat {
            id_bytes.extend_from_slice(&v.to_le_bytes());
        }
        let mut mask_bytes = Vec::with_capacity(mask_flat.len() * 8);
        for v in &mask_flat {
            mask_bytes.extend_from_slice(&v.to_le_bytes());
        }
        let mine_f32: Vec<f32> = mine.iter().map(|v| *v as f32).collect();
        let mut ref_bytes = Vec::with_capacity(mine_f32.len() * 4);
        for v in &mine_f32 {
            ref_bytes.extend_from_slice(&v.to_le_bytes());
        }
        write_safetensors(
            &path,
            &[
                ("input_ids", "I64", ids_shape.clone(), id_bytes),
                ("attention_mask", "I64", mask_shape.clone(), mask_bytes),
                ("reference", "F32", reference_shape.clone(), ref_bytes),
            ],
        )?;
        println!(
            "wrote     : {} ({} bytes)",
            path.display(),
            std::fs::metadata(&path)?.len()
        );
        // Read the file back with the reference safetensors loader
        // (candle-core's wrapper around the `safetensors` crate), so the
        // artifact is proven spec-compliant rather than merely written.
        let written = std::fs::read(&path)?;
        let reloaded = candle::safetensors::load_buffer(&written, &device)?;
        let mut keys: Vec<&String> = reloaded.keys().collect();
        keys.sort();
        for key in keys {
            let t = &reloaded[key];
            println!("  reloaded {key}: {:?} {:?}", t.dims(), t.dtype());
        }
        let back = reloaded["reference"].flatten_all()?.to_vec1::<f32>()?;
        let mut back_max = 0.0f64;
        for (a, b) in back.iter().zip(mine.iter()) {
            let d = (*a as f64 - *b).abs();
            if d > back_max {
                back_max = d;
            }
        }
        println!("  round-trip max_abs vs in-memory output: {back_max:.6e}");
    }

    Ok(())
}
