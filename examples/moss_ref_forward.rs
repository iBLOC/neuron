//! 独立的上游基准产生器（MOSS-Image 族）—— 不碰产品代码。
//!
//! # 为什么要有它
//!
//! 上游 MOSS-Image 的两个真身都是 **Python**：
//!
//!   * GDN chunk kernel —— transformers.models.qwen3_5.modeling_qwen3_5::torch_chunk_gated_delta_rule；
//!   * DiT —— 模型仓 OpenMOSS-Team/MOSS-Image-Base 里的 pipeline_moss_image.py::MOSSImageTransformer。
//!
//! 于是「与上游逐值一致」这个判据需要一个**由上游产生**的锚点（已入库的
//! moss_gdn_parity.safetensors / moss_dit_parity.safetensors），但**基准的产生器不必是
//! Python**：本工具是一份**独立的 Rust 实现**。
//!
//! # 独立性怎么保证（逐条对照点）
//!
//!   · **不引用任何产品代码**：本文件不用 crate::、不碰 src/imagegen/ 下的任何
//!     东西（那里面是 neuron 的 candle 移植）；数学全部自己写（std 的 f32/f64 算术
//!     ＋ 一个自写的最小 safetensors 读写器）—— 判据不是「自己和自己比」。
//!   · **语义从上游真身读出来**：GDN kernel 读的是本机 transformers 里那份
//!     torch_chunk_gated_delta_rule 的源码；DiT 读的是 HF 模型仓里那份
//!     pipeline_moss_image.py —— 按**上游语义**用 Rust 表达，而不是把 Python 逐字转写。
//!   · **造数口径逐字复刻**：scripts/gen-moss-parity.py 的 deterministic()
//!     （两个不可通约的正弦叠加，**不是 RNG**）在 Rust 侧一字不差地复刻，于是输入可逐值复现。
//!
//! # 与上游锚点的关系
//!
//! **上游锚点那两份文件不许被本工具覆盖**（它们是上游真身的记录）—— 本工具写
//! **另一份**（moss_gdn_parity_rust.safetensors / moss_dit_parity_rust.safetensors）
//! —— 两份都在，scripts/check-moss-baseline-parity.mjs 把它们逐值对账。
//!
//! # 用法
//!
//!   cargo run --release --example moss_ref_forward --features candle
//!   cargo run --release --example moss_ref_forward --features candle -- --compare
//!
//! --compare 会读**已入库的上游锚点**，逐键打印 max_abs / 参考量级 / 相对误差。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

// ===========================================================================
// 最小 safetensors 读写器（自写；格式：8 字节头长 + JSON 头 + 数据段）
// ===========================================================================

#[derive(Clone, Debug)]
pub struct STTensor {
    pub shape: Vec<usize>,
    pub data: Vec<f32>,
}

fn st_read(path: &Path) -> (BTreeMap<String, STTensor>, BTreeMap<String, String>) {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert!(bytes.len() > 8, "too short: {}", path.display());
    let n = u64::from_le_bytes(bytes[0..8].try_into().unwrap()) as usize;
    let header_text =
        std::str::from_utf8(&bytes[8..8 + n]).unwrap_or_else(|e| panic!("header utf8: {e}"));
    let json: serde_json::Value =
        serde_json::from_str(header_text).unwrap_or_else(|e| panic!("header json: {e}"));
    let base = 8 + n;
    let mut out: BTreeMap<String, STTensor> = BTreeMap::new();
    let mut meta: BTreeMap<String, String> = BTreeMap::new();
    let obj = json.as_object().expect("header is an object");
    for (name, v) in obj {
        if name == "__metadata__" {
            if let Some(m) = v.as_object() {
                for (k, val) in m {
                    meta.insert(k.clone(), val.as_str().unwrap_or_default().to_string());
                }
            }
            continue;
        }
        let dtype = v["dtype"].as_str().unwrap_or("");
        assert_eq!(dtype, "F32", "only F32 is supported (got {dtype} in {name})");
        let shape: Vec<usize> = v["shape"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} has no shape"))
            .iter()
            .map(|x| x.as_u64().unwrap() as usize)
            .collect();
        let offs = v["data_offsets"].as_array().unwrap_or_else(|| panic!("{name}"));
        let s = offs[0].as_u64().unwrap() as usize;
        let e = offs[1].as_u64().unwrap() as usize;
        let mut data = Vec::with_capacity((e - s) / 4);
        for i in (s..e).step_by(4) {
            data.push(f32::from_le_bytes(
                bytes[base + i..base + i + 4].try_into().unwrap(),
            ));
        }
        out.insert(name.clone(), STTensor { shape, data });
    }
    (out, meta)
}

fn st_write(path: &Path, tensors: &BTreeMap<String, STTensor>, meta: &BTreeMap<String, String>) {
    let mut header = serde_json::Map::new();
    let mut offset = 0usize;
    for (name, t) in tensors {
        let bytes = t.data.len() * 4;
        let mut entry = serde_json::Map::new();
        entry.insert("dtype".to_string(), serde_json::Value::String("F32".into()));
        entry.insert(
            "shape".to_string(),
            serde_json::Value::Array(
                t.shape
                    .iter()
                    .map(|d| serde_json::Value::from(*d as u64))
                    .collect(),
            ),
        );
        entry.insert(
            "data_offsets".to_string(),
            serde_json::Value::Array(vec![
                serde_json::Value::from(offset as u64),
                serde_json::Value::from((offset + bytes) as u64),
            ]),
        );
        header.insert(name.clone(), serde_json::Value::Object(entry));
        offset += bytes;
    }
    if !meta.is_empty() {
        let mut m = serde_json::Map::new();
        for (k, v) in meta {
            m.insert(k.clone(), serde_json::Value::String(v.clone()));
        }
        header.insert("__metadata__".to_string(), serde_json::Value::Object(m));
    }
    let mut head = serde_json::to_vec(&serde_json::Value::Object(header)).expect("serialize header");
    // safetensors 规范：JSON 头用空格补齐到 8 字节边界。
    while head.len() % 8 != 0 {
        head.push(b' ');
    }
    let mut blob: Vec<u8> = Vec::with_capacity(8 + head.len() + offset);
    blob.extend_from_slice(&(head.len() as u64).to_le_bytes());
    blob.extend_from_slice(&head);
    for (_, t) in tensors {
        for v in &t.data {
            blob.extend_from_slice(&v.to_le_bytes());
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("mkdir {}: {e}", parent.display()));
    }
    fs::write(path, &blob).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    println!(
        "wrote {} ({} bytes, {} tensors)",
        path.display(),
        blob.len(),
        tensors.len()
    );
}

// ===========================================================================
// 确定性造数 —— 与 scripts/gen-moss-parity.py 的 deterministic() 逐字同口径
// ===========================================================================

/// 两个**不可通约**的正弦叠加（**不是 RNG**）—— 跨机器、跨运行逐值可复现。
///
/// 上游 Python 口径（idx 与 base 的乘积在 **f32** 里算，sin/cos 也是 f32）：
/// values = amplitude * (0.6*sin(idx*base + 0.37) + 0.4*cos(idx*base*0.618 + 1.13))
fn deterministic(shape: &[usize], base: f64, amplitude: f64) -> Vec<f32> {
    let n: usize = shape.iter().product();
    let base32 = base as f32;
    let amp32 = amplitude as f32;
    let mut out = Vec::with_capacity(n);
    for idx in 0..n {
        let i = idx as f32;
        let s = (i * base32 + 0.37f32).sin();
        let c = ((i * base32) * 0.618f32 + 1.13f32).cos();
        out.push(amp32 * (0.6f32 * s + 0.4f32 * c));
    }
    out
}

// ===========================================================================
// GDN chunk kernel —— 上游 torch_chunk_gated_delta_rule 的语义
// ===========================================================================

struct GdnDims {
    b: usize,
    h: usize,
    s: usize,
    dk: usize,
    dv: usize,
}

/// L2 归一化（上游 l2norm：rsqrt(sum(x^2) + 1e-6)）。
fn l2norm_row(row: &mut [f32]) {
    let mut ss = 0f64;
    for v in row.iter() {
        ss += (*v as f64) * (*v as f64);
    }
    let inv = (1.0f64 / (ss + 1e-6).sqrt()) as f32;
    for v in row.iter_mut() {
        *v *= inv;
    }
}

/// softplus（上游 F.softplus：x > 20 ? x : log1p(exp(x))）。
fn softplus(x: f32) -> f32 {
    if x > 20.0 {
        x
    } else {
        x.exp().ln_1p()
    }
}

/// torch_chunk_gated_delta_rule(query, key, value, g, beta, use_qk_l2norm_in_kernel=True)。
///
/// 布局：query/key [b,s,h,dk]、value [b,s,h,dv]、g/beta [b,s,h]。
fn gdn_kernel(
    query: &[f32],
    key: &[f32],
    value: &[f32],
    g: &[f32],
    beta: &[f32],
    d: &GdnDims,
) -> Vec<f32> {
    let GdnDims { b, h, s, dk, dv } = *d;
    let chunk = 64usize;
    let spad = s + ((chunk - s % chunk) % chunk);
    let nchunks = spad / chunk;

    // 转置成 [b,h,spad,*]（上游 x.transpose(1,2)）；l2norm 与 query 的缩放都在
    // **padding 之前**做（上游的顺序）—— 于是 padding 位置是纯 0。
    let mut qp = vec![0f32; b * h * spad * dk];
    let mut kp = vec![0f32; b * h * spad * dk];
    let mut vp = vec![0f32; b * h * spad * dv];
    let mut gp = vec![0f32; b * h * spad];
    let mut bp = vec![0f32; b * h * spad];
    for bi in 0..b {
        for hi in 0..h {
            for si in 0..s {
                let dst = (bi * h + hi) * spad + si;
                for dd in 0..dk {
                    qp[dst * dk + dd] = query[((bi * s + si) * h + hi) * dk + dd];
                    kp[dst * dk + dd] = key[((bi * s + si) * h + hi) * dk + dd];
                }
                for dd in 0..dv {
                    vp[dst * dv + dd] = value[((bi * s + si) * h + hi) * dv + dd];
                }
                gp[dst] = g[(bi * s + si) * h + hi];
                bp[dst] = beta[(bi * s + si) * h + hi];
            }
        }
    }
    // l2norm（query/key）+ query 的 1/sqrt(dk) 缩放
    let scaling = (dk as f32).powf(-0.5);
    for bi in 0..b {
        for hi in 0..h {
            for si in 0..s {
                let dst = (bi * h + hi) * spad + si;
                l2norm_row(&mut qp[dst * dk..(dst + 1) * dk]);
                l2norm_row(&mut kp[dst * dk..(dst + 1) * dk]);
                for dd in 0..dk {
                    qp[dst * dk + dd] *= scaling;
                }
            }
        }
    }

    let mut out = vec![0f32; b * s * h * dv];

    for bi in 0..b {
        for hi in 0..h {
            // 递推状态 S：[dk, dv]
            let mut state = vec![0f32; dk * dv];
            for c in 0..nchunks {
                let cb = (bi * h + hi) * spad + c * chunk;

                // chunk 内累积衰减（上游 decay.cumsum(dim=3)）
                let mut cum = vec![0f32; chunk];
                let mut acc = 0f32;
                for i in 0..chunk {
                    acc += gp[cb + i];
                    cum[i] = acc;
                }

                // 成对衰减（上游 pairwise_decay：严格上三角被 mask 成 0）
                let mut pw = vec![0f32; chunk * chunk];
                for i in 0..chunk {
                    for j in 0..chunk {
                        pw[i * chunk + j] = if j > i { 0.0 } else { (cum[i] - cum[j]).exp() };
                    }
                }

                // beta 加权（上游 v_beta / k_beta）
                let mut kbeta = vec![0f32; chunk * dk];
                let mut vbeta = vec![0f32; chunk * dv];
                for i in 0..chunk {
                    let bta = bp[cb + i];
                    for dd in 0..dk {
                        kbeta[i * dk + dd] = kp[(cb + i) * dk + dd] * bta;
                    }
                    for ee in 0..dv {
                        vbeta[i * dv + ee] = vp[(cb + i) * dv + ee] * bta;
                    }
                }

                // UT 系统与 chunk 内 attention
                let mut ut = vec![0f32; chunk * chunk];
                let mut attn = vec![0f32; chunk * chunk];
                for i in 0..chunk {
                    for j in 0..chunk {
                        let mut s1 = 0f64;
                        let mut s2 = 0f64;
                        for dd in 0..dk {
                            s1 += kbeta[i * dk + dd] as f64 * kp[(cb + j) * dk + dd] as f64;
                            s2 += qp[(cb + i) * dk + dd] as f64 * kp[(cb + j) * dk + dd] as f64;
                        }
                        ut[i * chunk + j] = (s1 as f32) * pw[i * chunk + j];
                        attn[i * chunk + j] = (s2 as f32) * pw[i * chunk + j];
                    }
                }

                // 衰减后的 k_beta
                let mut dkb = vec![0f32; chunk * dk];
                for i in 0..chunk {
                    let e = cum[i].exp();
                    for dd in 0..dk {
                        dkb[i * dk + dd] = kbeta[i * dk + dd] * e;
                    }
                }

                // 单位下三角的前代（上游 solve_triangular(..., upper=False, unitriangular=True)）
                let mut newv = vec![0f32; chunk * dv];
                for i in 0..chunk {
                    for ee in 0..dv {
                        let mut acc = vbeta[i * dv + ee] as f64;
                        for j in 0..i {
                            acc -= ut[i * chunk + j] as f64 * newv[j * dv + ee] as f64;
                        }
                        newv[i * dv + ee] = acc as f32;
                    }
                }
                let mut kcd = vec![0f32; chunk * dk];
                for i in 0..chunk {
                    for dd in 0..dk {
                        let mut acc = dkb[i * dk + dd] as f64;
                        for j in 0..i {
                            acc -= ut[i * chunk + j] as f64 * kcd[j * dk + dd] as f64;
                        }
                        kcd[i * dk + dd] = acc as f32;
                    }
                }

                // chunk 衰减
                let cum_last = cum[chunk - 1];
                let chunk_decay = cum_last.exp();

                // v_new = new_values - k_cumdecay @ S
                let mut vnew = vec![0f32; chunk * dv];
                for i in 0..chunk {
                    for ee in 0..dv {
                        let mut acc = 0f64;
                        for dd in 0..dk {
                            acc += kcd[i * dk + dd] as f64 * state[dd * dv + ee] as f64;
                        }
                        vnew[i * dv + ee] = newv[i * dv + ee] - acc as f32;
                    }
                }

                // 本 chunk 的输出
                for i in 0..chunk {
                    let pos = c * chunk + i;
                    if pos >= s {
                        continue;
                    }
                    let qdec = cum[i].exp();
                    for ee in 0..dv {
                        let mut inter = 0f64;
                        for dd in 0..dk {
                            inter += (qp[(cb + i) * dk + dd] * qdec) as f64 * state[dd * dv + ee] as f64;
                        }
                        let mut intra = 0f64;
                        for l in 0..chunk {
                            intra += attn[i * chunk + l] as f64 * vnew[l * dv + ee] as f64;
                        }
                        out[((bi * s + pos) * h + hi) * dv + ee] = (inter + intra) as f32;
                    }
                }

                // 状态递推：S = S * chunk_decay + key^T @ v_new
                let mut next = vec![0f32; dk * dv];
                for dd in 0..dk {
                    for ee in 0..dv {
                        next[dd * dv + ee] = state[dd * dv + ee] * chunk_decay;
                    }
                }
                for l in 0..chunk {
                    let kdec = (cum_last - cum[l]).exp();
                    for dd in 0..dk {
                        let kd = kp[(cb + l) * dk + dd] * kdec;
                        for ee in 0..dv {
                            next[dd * dv + ee] += kd * vnew[l * dv + ee];
                        }
                    }
                }
                state = next;
            }
        }
    }
    out
}

// ===========================================================================
// MOSSImageTransformer —— 上游 pipeline_moss_image.py 的语义
// ===========================================================================

#[derive(Clone, Copy)]
struct DitCfg {
    dim: usize,
    ffn: usize,
    heads: usize,
    layers: usize,
    text_dim: usize,
    freq_dim: usize,
    latent_ch: usize,
    rope_base: f64,
}

/// 上游 _RMSNorm：y = x * rsqrt(mean(x^2) + 1e-6) * w（沿最后一维）。
fn rms_norm(x: &[f32], rows: usize, dim: usize, w: &[f32]) -> Vec<f32> {
    let mut y = x.to_vec();
    for r in 0..rows {
        let seg = &mut y[r * dim..(r + 1) * dim];
        let mut ss = 0f64;
        for v in seg.iter() {
            ss += (*v as f64) * (*v as f64);
        }
        let mean = (ss / dim as f64) as f32;
        let inv = 1.0f32 / (mean + 1e-6f32).sqrt();
        for j in 0..dim {
            seg[j] = seg[j] * inv * w[j];
        }
    }
    y
}

/// 每头归一化（上游 q_norm(q.unflatten(-1, (heads, -1)))：在 head_dim 上归一化）。
fn rms_norm_heads(x: &[f32], rows: usize, heads: usize, hd: usize, w: &[f32]) -> Vec<f32> {
    let mut y = x.to_vec();
    for r in 0..rows {
        for h in 0..heads {
            let off = (r * heads + h) * hd;
            let seg = &mut y[off..off + hd];
            let mut ss = 0f64;
            for v in seg.iter() {
                ss += (*v as f64) * (*v as f64);
            }
            let mean = (ss / hd as f64) as f32;
            let inv = 1.0f32 / (mean + 1e-6f32).sqrt();
            for j in 0..hd {
                seg[j] = seg[j] * inv * w[j];
            }
        }
    }
    y
}

/// nn.Linear（上游权重布局 [out, in]）：y = x @ W^T + b。
fn linear(
    x: &[f32],
    rows: usize,
    inp: usize,
    w: &[f32],
    out: usize,
    bias: Option<&[f32]>,
) -> Vec<f32> {
    let mut y = vec![0f32; rows * out];
    for r in 0..rows {
        let xi = &x[r * inp..(r + 1) * inp];
        for o in 0..out {
            let row = &w[o * inp..(o + 1) * inp];
            let mut acc = 0f64;
            for j in 0..inp {
                acc += row[j] as f64 * xi[j] as f64;
            }
            let mut v = acc as f32;
            if let Some(b) = bias {
                v += b[o];
            }
            y[r * out + o] = v;
        }
    }
    y
}

/// 上游 _situ(hidden, gate)。
fn situ_vec(hidden: &[f32], gate: &[f32]) -> Vec<f32> {
    hidden
        .iter()
        .zip(gate.iter())
        .map(|(h, g)| {
            let s = 4.0f32 * (g / 4.0).tanh() * (1.0f32 / (1.0f32 + (-g).exp()));
            let t = 25.0f32 * (h / 25.0).tanh();
            s * t
        })
        .collect()
}

/// 上游 _RoPE.forward：4 轴（r/f/h/w）坐标 × num_bands 个频率，于是每个 token 16 维。
fn build_rope(cfg: &DitCfg, height: usize, width: usize, text_len: usize) -> Vec<f32> {
    let hd = cfg.dim / cfg.heads;
    let nb = hd / 8;
    let mut bands = vec![0f32; nb];
    for b in 0..nb {
        bands[b] = 1.0f32 / (cfg.rope_base as f32).powf(b as f32 / nb as f32);
    }
    let n = height * width + text_len;
    let mut rope = vec![0f32; n * hd];
    // ⚠️ 上游的 `torch.cat((phase.sin(), phase.cos()), -2)`：**-2 落在 3 维张量的 dim 1（轴维）**
    // ⇒ ⇒ 于是「4 个轴的 sin」在前、「4 个轴的 cos」在后（**不是**每个轴内部 sin/cos 相邻）。
    // ⇒ ⇒ 这一格搞错 ⇒ ⇒ 整条 DiT 的位置编码全错（但形状仍然对得上 ⇒ ⇒ 只看形状发现不了）。
    let put = |idx: usize, coord: [f32; 4], rope: &mut Vec<f32>| {
        for a in 0..4 {
            for b in 0..nb {
                let ph = coord[a] * bands[b];
                rope[idx * hd + a * nb + b] = ph.sin();
                rope[idx * hd + (4 + a) * nb + b] = ph.cos();
            }
        }
    };
    for i in 0..height {
        for j in 0..width {
            let coord = [
                0.0f32,
                text_len as f32,
                i as f32 - (height as f32 - 1.0) / 2.0,
                j as f32 - (width as f32 - 1.0) / 2.0,
            ];
            put(i * width + j, coord, &mut rope);
        }
    }
    for t in 0..text_len {
        let coord = [0.0f32, t as f32, 0.0f32, 0.0f32];
        put(height * width + t, coord, &mut rope);
    }
    rope
}

/// 上游 _rotate + _attention（SDPA，无 mask，scale = 1/sqrt(head_dim)）。
fn attention(
    q: &[f32],
    k: &[f32],
    v: &[f32],
    rope: &[f32],
    seq: usize,
    dim: usize,
    heads: usize,
) -> Vec<f32> {
    let hd = dim / heads;
    let half = hd / 2;
    let mut ctx = vec![0f32; seq * dim];
    for h in 0..heads {
        // 旋转（rope 的前后两半分别是 sin / cos —— 上游那个「切两半再转」的写法）
        let mut qr = vec![0f32; seq * hd];
        let mut kr = vec![0f32; seq * hd];
        for t in 0..seq {
            let r = &rope[t * hd..(t + 1) * hd];
            let mut sin = vec![0f32; hd];
            let mut cos = vec![0f32; hd];
            for d in 0..hd {
                sin[d] = r[d % half];
                cos[d] = r[half + (d % half)];
            }
            for d in 0..hd {
                let qv = q[t * dim + h * hd + d];
                let kv = k[t * dim + h * hd + d];
                let qb = if d < half {
                    q[t * dim + h * hd + d + half]
                } else {
                    q[t * dim + h * hd + d - half]
                };
                let kb = if d < half {
                    k[t * dim + h * hd + d + half]
                } else {
                    k[t * dim + h * hd + d - half]
                };
                let (qr_, kr_) = if d < half {
                    (qv * cos[d] - qb * sin[d], kv * cos[d] - kb * sin[d])
                } else {
                    (qv * cos[d] + qb * sin[d], kv * cos[d] + kb * sin[d])
                };
                qr[t * hd + d] = qr_;
                kr[t * hd + d] = kr_;
            }
        }
        // scores
        let scale = 1.0f32 / (hd as f32).sqrt();
        let mut scores = vec![0f32; seq * seq];
        for i in 0..seq {
            for j in 0..seq {
                let mut acc = 0f64;
                for d in 0..hd {
                    acc += qr[i * hd + d] as f64 * kr[j * hd + d] as f64;
                }
                scores[i * seq + j] = acc as f32 * scale;
            }
        }
        // softmax（沿 j）
        for i in 0..seq {
            let mut mx = f32::NEG_INFINITY;
            for j in 0..seq {
                if scores[i * seq + j] > mx {
                    mx = scores[i * seq + j];
                }
            }
            let mut sum = 0f64;
            for j in 0..seq {
                let e = (scores[i * seq + j] - mx).exp();
                scores[i * seq + j] = e;
                sum += e as f64;
            }
            let inv = (1.0f64 / sum) as f32;
            for j in 0..seq {
                scores[i * seq + j] *= inv;
            }
        }
        // 加权求和
        for i in 0..seq {
            for d in 0..hd {
                let mut acc = 0f64;
                for j in 0..seq {
                    acc += scores[i * seq + j] as f64 * v[j * dim + h * hd + d] as f64;
                }
                ctx[i * dim + h * hd + d] = acc as f32;
            }
        }
    }
    ctx
}

fn wt<'a>(w: &'a BTreeMap<String, STTensor>, name: &str) -> &'a [f32] {
    &w.get(name)
        .unwrap_or_else(|| panic!("missing weight: {name}"))
        .data
}

/// 上游 _TextBlock.forward。
fn text_block(
    w: &BTreeMap<String, STTensor>,
    p: &str,
    x: &[f32],
    seq: usize,
    cfg: &DitCfg,
    rope: &[f32],
    dump: &mut BTreeMap<String, STTensor>,
) -> Vec<f32> {
    let d = cfg.dim;
    let hd = d / cfg.heads;
    let f = cfg.ffn;
    let normed = rms_norm(x, seq, d, wt(w, &format!("{p}.norm1.weight")));
    dump.insert(
        format!("{p}.norm1"),
        STTensor {
            shape: vec![1, seq, d],
            data: normed.clone(),
        },
    );
    let qkv = linear(
        &normed,
        seq,
        d,
        wt(w, &format!("{p}.qkv.weight")),
        3 * d,
        Some(wt(w, &format!("{p}.qkv.bias"))),
    );
    dump.insert(
        format!("{p}.qkv"),
        STTensor {
            shape: vec![1, seq, 3 * d],
            data: qkv.clone(),
        },
    );
    // ⚠️ 上游的 qkv 是一个 Linear(dim -> 3*dim)，然后 **chunk(3, -1)** ⇒ ⇒
    // q/k/v 是**按行交错**的（每行 3*d 里前 d 个是 q），**不是**三段连续切片。
    // （第一版按连续切片切 ⇒ ⇒ q_norm 那一格当场分叉 ⇒ ⇒ 靠「逐格 dump」定位到。）
    let mut q_in: Vec<f32> = Vec::with_capacity(seq * d);
    let mut k_in: Vec<f32> = Vec::with_capacity(seq * d);
    let mut v_in: Vec<f32> = Vec::with_capacity(seq * d);
    for r in 0..seq {
        let base = r * 3 * d;
        q_in.extend_from_slice(&qkv[base..base + d]);
        k_in.extend_from_slice(&qkv[base + d..base + 2 * d]);
        v_in.extend_from_slice(&qkv[base + 2 * d..base + 3 * d]);
    }
    let q = rms_norm_heads(
        &q_in,
        seq,
        cfg.heads,
        hd,
        wt(w, &format!("{p}.q_norm.weight")),
    );
    let k = rms_norm_heads(
        &k_in,
        seq,
        cfg.heads,
        hd,
        wt(w, &format!("{p}.k_norm.weight")),
    );
    let v = &v_in;
    dump.insert(
        format!("{p}.q_norm"),
        STTensor {
            shape: vec![1, seq, d],
            data: q.clone(),
        },
    );
    dump.insert(
        format!("{p}.k_norm"),
        STTensor {
            shape: vec![1, seq, d],
            data: k.clone(),
        },
    );
    dump.insert(
        format!("{p}.attn_q"),
        STTensor {
            shape: vec![1, seq, d],
            data: q.clone(),
        },
    );
    dump.insert(
        format!("{p}.attn_k"),
        STTensor {
            shape: vec![1, seq, d],
            data: k.clone(),
        },
    );
    dump.insert(
        format!("{p}.attn_v"),
        STTensor {
            shape: vec![1, seq, d],
            data: v.to_vec(),
        },
    );
    let attn = attention(&q, &k, v, rope, seq, d, cfg.heads);
    dump.insert(
        format!("{p}.attn_out"),
        STTensor {
            shape: vec![1, seq, d],
            data: attn.clone(),
        },
    );
    let proj = linear(
        &attn,
        seq,
        d,
        wt(w, &format!("{p}.proj.weight")),
        d,
        Some(wt(w, &format!("{p}.proj.bias"))),
    );
    dump.insert(
        format!("{p}.proj"),
        STTensor {
            shape: vec![1, seq, d],
            data: proj.clone(),
        },
    );
    let mut out: Vec<f32> = x.iter().zip(proj.iter()).map(|(a, b)| a + b).collect();
    let y = rms_norm(&out, seq, d, wt(w, &format!("{p}.norm2.weight")));
    dump.insert(
        format!("{p}.norm2"),
        STTensor {
            shape: vec![1, seq, d],
            data: y.clone(),
        },
    );
    let up = linear(
        &y,
        seq,
        d,
        wt(w, &format!("{p}.ffn_up.weight")),
        f,
        Some(wt(w, &format!("{p}.ffn_up.bias"))),
    );
    let gate = linear(
        &y,
        seq,
        d,
        wt(w, &format!("{p}.ffn_gate.weight")),
        f,
        Some(wt(w, &format!("{p}.ffn_gate.bias"))),
    );
    let situ = situ_vec(&up, &gate);
    let dn = linear(
        &situ,
        seq,
        f,
        wt(w, &format!("{p}.ffn_down.weight")),
        d,
        Some(wt(w, &format!("{p}.ffn_down.bias"))),
    );
    for i in 0..out.len() {
        out[i] += dn[i];
    }
    out
}

/// 上游 _Block.forward（joint 序列 + 时间调制 + _situ 门控 FFN）。
fn dit_block(
    w: &BTreeMap<String, STTensor>,
    p: &str,
    x: &[f32],
    seq: usize,
    cfg: &DitCfg,
    rope: &[f32],
    modulation: &[f32],
    dump: &mut BTreeMap<String, STTensor>,
) -> Vec<f32> {
    let d = cfg.dim;
    let hd = d / cfg.heads;
    let f = cfg.ffn;
    let shift_a = &modulation[0..d];
    let scale_a = &modulation[d..2 * d];
    let gate_a = &modulation[2 * d..3 * d];
    let shift_f = &modulation[3 * d..4 * d];
    let scale_f = &modulation[4 * d..5 * d];
    let gate_f = &modulation[5 * d..6 * d];

    let n1 = rms_norm(x, seq, d, wt(w, &format!("{p}.norm1.weight")));
    let mut y = vec![0f32; seq * d];
    for i in 0..seq * d {
        let c = i % d;
        y[i] = n1[i] * (1.0 + scale_a[c]) + shift_a[c];
    }
    let q = rms_norm_heads(
        &linear(&y, seq, d, wt(w, &format!("{p}.proj.q.weight")), d, None),
        seq,
        cfg.heads,
        hd,
        wt(w, &format!("{p}.q_norm.weight")),
    );
    let k = rms_norm_heads(
        &linear(&y, seq, d, wt(w, &format!("{p}.proj.k.weight")), d, None),
        seq,
        cfg.heads,
        hd,
        wt(w, &format!("{p}.k_norm.weight")),
    );
    let v = linear(&y, seq, d, wt(w, &format!("{p}.proj.v.weight")), d, None);
    dump.insert(
        format!("{p}.attn_q"),
        STTensor {
            shape: vec![1, seq, d],
            data: q.clone(),
        },
    );
    dump.insert(
        format!("{p}.attn_k"),
        STTensor {
            shape: vec![1, seq, d],
            data: k.clone(),
        },
    );
    dump.insert(
        format!("{p}.attn_v"),
        STTensor {
            shape: vec![1, seq, d],
            data: v.clone(),
        },
    );
    dump.insert(
        format!("{p}.attn_rope"),
        STTensor {
            shape: vec![1, seq, hd],
            data: rope[..seq * hd].to_vec(),
        },
    );
    let attn = attention(&q, &k, &v, rope, seq, d, cfg.heads);
    dump.insert(
        format!("{p}.attn_out"),
        STTensor {
            shape: vec![1, seq, d],
            data: attn.clone(),
        },
    );
    let o = linear(&attn, seq, d, wt(w, &format!("{p}.proj.o.weight")), d, None);
    let mut out = x.to_vec();
    for i in 0..seq * d {
        let c = i % d;
        out[i] += o[i] * gate_a[c];
    }
    let n2 = rms_norm(&out, seq, d, wt(w, &format!("{p}.norm2.weight")));
    let mut y2 = vec![0f32; seq * d];
    for i in 0..seq * d {
        let c = i % d;
        y2[i] = n2[i] * (1.0 + scale_f[c]) + shift_f[c];
    }
    let hg = linear(
        &y2,
        seq,
        d,
        wt(w, &format!("{p}.proj.ffn_up_gate.weight")),
        2 * f,
        None,
    );
    // ⚠️ 同 qkv：**chunk(2, -1) 是按行交错的**（每行 2*f 里前 f 个是 hidden）。
    let mut hidden: Vec<f32> = Vec::with_capacity(seq * f);
    let mut gate: Vec<f32> = Vec::with_capacity(seq * f);
    for r in 0..seq {
        let base = r * 2 * f;
        hidden.extend_from_slice(&hg[base..base + f]);
        gate.extend_from_slice(&hg[base + f..base + 2 * f]);
    }
    let situ = situ_vec(&hidden, &gate);
    let dn = linear(
        &situ,
        seq,
        f,
        wt(w, &format!("{p}.proj.ffn_down.weight")),
        d,
        None,
    );
    for i in 0..seq * d {
        let c = i % d;
        out[i] += dn[i] * gate_f[c];
    }
    out
}

/// 上游 MOSSImageTransformer.forward（batch=1，无 autocast，于是全 fp32）。
fn dit_forward(
    w: &BTreeMap<String, STTensor>,
    cfg: &DitCfg,
    latents: &[f32],
    text: &[f32],
    height: usize,
    width: usize,
    text_len: usize,
    timestep: f64,
    skip_layers: &[usize],
    dump: &mut BTreeMap<String, STTensor>,
) -> Vec<f32> {
    let d = cfg.dim;
    let hw = height * width;

    // 时间嵌入（上游：f64 的正弦 -> f32 -> MLP）
    let half = cfg.freq_dim / 2;
    let mut emb = vec![0f32; cfg.freq_dim];
    for i in 0..half {
        let freq = 10000f64.powf(-(i as f64) / (half as f64));
        let ph = timestep * freq;
        emb[i] = ph.cos() as f32;
        emb[half + i] = ph.sin() as f32;
    }
    let t0 = linear(
        &emb,
        1,
        cfg.freq_dim,
        wt(w, "time_embedding.0.weight"),
        d,
        Some(wt(w, "time_embedding.0.bias")),
    );
    let t0: Vec<f32> = t0.iter().map(|x| x / (1.0 + (-x).exp())).collect(); // SiLU
    let time = linear(
        &t0,
        1,
        d,
        wt(w, "time_embedding.2.weight"),
        d,
        Some(wt(w, "time_embedding.2.bias")),
    );
    dump.insert(
        "time_embedding".to_string(),
        STTensor {
            shape: vec![1, d],
            data: time.clone(),
        },
    );
    let mod_v = linear(
        &time,
        1,
        d,
        wt(w, "shared_block_modulation.weight"),
        6 * d,
        Some(wt(w, "shared_block_modulation.bias")),
    );
    dump.insert(
        "shared_mod".to_string(),
        STTensor {
            shape: vec![1, 6 * d],
            data: mod_v.clone(),
        },
    );
    let head_v = linear(
        &time,
        1,
        d,
        wt(w, "video_head_modulation.weight"),
        2 * d,
        Some(wt(w, "video_head_modulation.bias")),
    );

    dump.insert(
        "head_mod".to_string(),
        STTensor {
            shape: vec![1, 2 * d],
            data: head_v.clone(),
        },
    );
    // video 分支
    let mut vid = vec![0f32; hw * cfg.latent_ch];
    for hh in 0..height {
        for ww in 0..width {
            for c in 0..cfg.latent_ch {
                vid[(hh * width + ww) * cfg.latent_ch + c] =
                    latents[(c * height + hh) * width + ww];
            }
        }
    }
    let video = linear(
        &vid,
        hw,
        cfg.latent_ch,
        wt(w, "video_embedder.weight"),
        d,
        Some(wt(w, "video_embedder.bias")),
    );

    dump.insert(
        "video".to_string(),
        STTensor {
            shape: vec![1, hw, d],
            data: video.clone(),
        },
    );
    // rope
    let rope = build_rope(cfg, height, width, text_len);
    dump.insert(
        "rope".to_string(),
        STTensor {
            shape: vec![1, hw + text_len, d / cfg.heads],
            data: rope.clone(),
        },
    );

    // text 分支
    let ctx = &text[0..text_len * cfg.text_dim];
    let mut tseq = linear(
        ctx,
        text_len,
        cfg.text_dim,
        wt(w, "text_embedder.proj.weight"),
        d,
        Some(wt(w, "text_embedder.proj.bias")),
    );
    dump.insert(
        "text_proj".to_string(),
        STTensor {
            shape: vec![1, text_len, d],
            data: tseq.clone(),
        },
    );
    let text_rope = &rope[hw * (d / cfg.heads)..];
    for b in 0..2 {
        tseq = text_block(
            w,
            &format!("text_embedder.blocks.{b}"),
            &tseq,
            text_len,
            cfg,
            text_rope,
            dump,
        );
        dump.insert(
            format!("text_block{b}"),
            STTensor {
                shape: vec![1, text_len, d],
                data: tseq.clone(),
            },
        );
    }
    dump.insert(
        "text_out".to_string(),
        STTensor {
            shape: vec![1, text_len, d],
            data: tseq.clone(),
        },
    );

    // 拼接
    let seq = hw + text_len;
    let mut x = vec![0f32; seq * d];
    x[..hw * d].copy_from_slice(&video);
    x[hw * d..].copy_from_slice(&tseq);

    for li in 0..cfg.layers {
        if skip_layers.contains(&li) {
            continue;
        }
        x = dit_block(
            w,
            &format!("layers.{li}"),
            &x,
            seq,
            cfg,
            &rope,
            &mod_v[0..6 * d],
            dump,
        );
        dump.insert(
            format!("layer{li}"),
            STTensor {
                shape: vec![1, seq, d],
                data: x.clone(),
            },
        );
    }

    // 输出头
    let xv = &x[..hw * d];
    let mut fv = rms_norm(xv, hw, d, wt(w, "final_norm_video.weight"));
    dump.insert(
        "final_norm".to_string(),
        STTensor {
            shape: vec![1, hw, d],
            data: fv.clone(),
        },
    );
    for i in 0..hw * d {
        let c = i % d;
        fv[i] = fv[i] * (1.0 + head_v[d + c]) + head_v[c];
    }
    let outv = linear(
        &fv,
        hw,
        d,
        wt(w, "final_linear_video.weight"),
        cfg.latent_ch,
        None,
    );
    dump.insert(
        "final_linear".to_string(),
        STTensor {
            shape: vec![1, hw, cfg.latent_ch],
            data: outv.clone(),
        },
    );
    let mut out = vec![0f32; cfg.latent_ch * height * width];
    for hh in 0..height {
        for ww in 0..width {
            for c in 0..cfg.latent_ch {
                out[(c * height + hh) * width + ww] = outv[(hh * width + ww) * cfg.latent_ch + c];
            }
        }
    }
    out
}

/// 重建上游那份**确定性权重**（上游脚本按 named_parameters() 的顺序逐个覆盖）。
///
/// 顺序必须与上游 nn.Module 的注册顺序**逐字一致** —— 否则每一枚权重都会拿到
/// 别人的「确定性造数」，对账闸会当场红。
fn dit_weights(cfg: &DitCfg) -> BTreeMap<String, STTensor> {
    let mut out: BTreeMap<String, STTensor> = BTreeMap::new();
    let mut idx = 0usize;
    let d = cfg.dim;
    let f = cfg.ffn;
    let hd = d / cfg.heads;
    macro_rules! w {
        ($name:expr, [$($dd:expr),*]) => {{
            let shape: Vec<usize> = vec![$($dd),*];
            let data = deterministic(&shape, 0.019 * ((idx + 1) as f64), 0.35);
            out.insert($name.to_string(), STTensor { shape, data });
            idx += 1;
        }};
    }
    w!("video_embedder.weight", [d, cfg.latent_ch]);
    w!("video_embedder.bias", [d]);
    w!("text_embedder.proj.weight", [d, cfg.text_dim]);
    w!("text_embedder.proj.bias", [d]);
    for b in 0..2 {
        let p = format!("text_embedder.blocks.{b}");
        w!(&format!("{p}.norm1.weight"), [d]);
        w!(&format!("{p}.norm2.weight"), [d]);
        w!(&format!("{p}.q_norm.weight"), [hd]);
        w!(&format!("{p}.k_norm.weight"), [hd]);
        w!(&format!("{p}.qkv.weight"), [3 * d, d]);
        w!(&format!("{p}.qkv.bias"), [3 * d]);
        w!(&format!("{p}.proj.weight"), [d, d]);
        w!(&format!("{p}.proj.bias"), [d]);
        w!(&format!("{p}.ffn_gate.weight"), [f, d]);
        w!(&format!("{p}.ffn_gate.bias"), [f]);
        w!(&format!("{p}.ffn_up.weight"), [f, d]);
        w!(&format!("{p}.ffn_up.bias"), [f]);
        w!(&format!("{p}.ffn_down.weight"), [d, f]);
        w!(&format!("{p}.ffn_down.bias"), [d]);
    }
    w!("time_embedding.0.weight", [d, cfg.freq_dim]);
    w!("time_embedding.0.bias", [d]);
    w!("time_embedding.2.weight", [d, d]);
    w!("time_embedding.2.bias", [d]);
    w!("shared_block_modulation.weight", [6 * d, d]);
    w!("shared_block_modulation.bias", [6 * d]);
    for l in 0..cfg.layers {
        let p = format!("layers.{l}");
        w!(&format!("{p}.norm1.weight"), [d]);
        w!(&format!("{p}.norm2.weight"), [d]);
        w!(&format!("{p}.q_norm.weight"), [hd]);
        w!(&format!("{p}.k_norm.weight"), [hd]);
        w!(&format!("{p}.proj.q.weight"), [d, d]);
        w!(&format!("{p}.proj.k.weight"), [d, d]);
        w!(&format!("{p}.proj.v.weight"), [d, d]);
        w!(&format!("{p}.proj.o.weight"), [d, d]);
        w!(&format!("{p}.proj.ffn_up_gate.weight"), [2 * f, d]);
        w!(&format!("{p}.proj.ffn_down.weight"), [d, f]);
    }
    w!("final_norm_video.weight", [d]);
    w!("final_linear_video.weight", [cfg.latent_ch, d]);
    w!("video_head_modulation.weight", [2 * d, d]);
    w!("video_head_modulation.bias", [2 * d]);
    let _ = idx;
    // rope.bands 是 **buffer**（不是参数）—— 上游脚本没有覆盖它，于是保持默认值。
    let nb = hd / 8;
    let mut bands = vec![0f32; nb];
    for b in 0..nb {
        bands[b] = 1.0f32 / (cfg.rope_base as f32).powf(b as f32 / nb as f32);
    }
    out.insert(
        "rope.bands".to_string(),
        STTensor {
            shape: vec![nb],
            data: bands,
        },
    );
    out
}

// ===========================================================================
// 对账
// ===========================================================================

/// 与 neuron 仓 src/imagegen/moss_image/parity.rs **同口径**：max_abs 与参考量级
/// 的比值（相对误差）。
fn compare_tensor(a: &[f32], b: &[f32]) -> (f64, f64, f64) {
    assert_eq!(a.len(), b.len(), "length mismatch");
    let mut max_abs = 0f64;
    let mut max_ref = 0f64;
    for (x, y) in a.iter().zip(b.iter()) {
        let d = (*x as f64 - *y as f64).abs();
        if d > max_abs {
            max_abs = d;
        }
        let m = (*y as f64).abs();
        if m > max_ref {
            max_ref = m;
        }
    }
    let rel = if max_ref > 0.0 { max_abs / max_ref } else { max_abs };
    (max_abs, max_ref, rel)
}

fn compare_files(rust: &BTreeMap<String, STTensor>, upstream: &BTreeMap<String, STTensor>) -> bool {
    let mut ok = true;
    for (name, up) in upstream {
        let Some(rs) = rust.get(name) else {
            println!("[moss-parity] {name}: MISSING in the rust baseline");
            ok = false;
            continue;
        };
        if rs.shape != up.shape {
            println!(
                "[moss-parity] {name}: shape {:?} != upstream {:?}",
                rs.shape, up.shape
            );
            ok = false;
            continue;
        }
        let (max_abs, max_ref, rel) = compare_tensor(&rs.data, &up.data);
        let flag = if rel < 1e-4 { "OK " } else { "BAD" };
        println!(
            "[moss-parity] {flag} {name}: max_abs {max_abs:.3e}  |ref| {max_ref:.3e}  rel {rel:.3e}"
        );
        if rel >= 1e-4 {
            ok = false;
        }
    }
    ok
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut out_dir = root
        .join("src")
        .join("imagegen")
        .join("moss_image")
        .join("testdata");
    let mut compare = false;
    let mut dump_path: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out-dir" => {
                out_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--compare" => {
                compare = true;
                i += 1;
            }
            "--dump" => {
                dump_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => panic!("unknown argument: {other}"),
        }
    }

    // ---------------- GDN ----------------
    let (b, s, h, dk, dv) = (2usize, 100usize, 4usize, 16usize, 16usize);
    let query = deterministic(&[b, s, h, dk], 0.37, 1.0);
    let key = deterministic(&[b, s, h, dk], 0.71, 1.0);
    let value = deterministic(&[b, s, h, dv], 1.13, 1.0);
    let beta: Vec<f32> = deterministic(&[b, s, h], 0.29, 1.0)
        .iter()
        .map(|v| v * 0.45 + 0.5)
        .collect();
    let a = deterministic(&[b, s, h], 0.53, 1.0);
    let dt_bias = deterministic(&[h], 0.17, 1.0);
    let a_log: Vec<f32> = deterministic(&[h], 0.23, 1.0)
        .iter()
        .map(|v| v * 0.5 + 0.5)
        .collect();
    // g = -a_log.exp() * softplus(a + dt_bias) —— 上游构造的逐字复刻
    let mut g = vec![0f32; b * s * h];
    for bi in 0..b {
        for si in 0..s {
            for hi in 0..h {
                let idx = (bi * s + si) * h + hi;
                g[idx] = -(a_log[hi].exp()) * softplus(a[idx] + dt_bias[hi]);
            }
        }
    }
    let dims = GdnDims { b, h, s, dk, dv };
    let gdn_out = gdn_kernel(&query, &key, &value, &g, &beta, &dims);

    let mut gdn_file: BTreeMap<String, STTensor> = BTreeMap::new();
    gdn_file.insert(
        "query".into(),
        STTensor {
            shape: vec![b, s, h, dk],
            data: query,
        },
    );
    gdn_file.insert(
        "key".into(),
        STTensor {
            shape: vec![b, s, h, dk],
            data: key,
        },
    );
    gdn_file.insert(
        "value".into(),
        STTensor {
            shape: vec![b, s, h, dv],
            data: value,
        },
    );
    gdn_file.insert(
        "g".into(),
        STTensor {
            shape: vec![b, s, h],
            data: g,
        },
    );
    gdn_file.insert(
        "beta".into(),
        STTensor {
            shape: vec![b, s, h],
            data: beta,
        },
    );
    gdn_file.insert(
        "output".into(),
        STTensor {
            shape: vec![b, s, h, dv],
            data: gdn_out,
        },
    );
    let mut gdn_meta = BTreeMap::new();
    gdn_meta.insert("component".to_string(), "gdn".to_string());
    gdn_meta.insert(
        "reference".to_string(),
        "rust independent implementation of transformers torch_chunk_gated_delta_rule".to_string(),
    );
    gdn_meta.insert("shape_b".to_string(), b.to_string());
    gdn_meta.insert("shape_s".to_string(), s.to_string());
    gdn_meta.insert("shape_h".to_string(), h.to_string());
    gdn_meta.insert("shape_dk".to_string(), dk.to_string());
    gdn_meta.insert("shape_dv".to_string(), dv.to_string());
    st_write(
        &out_dir.join("moss_gdn_parity_rust.safetensors"),
        &gdn_file,
        &gdn_meta,
    );

    // ---------------- DiT ----------------
    let cfg = DitCfg {
        dim: 64,
        ffn: 128,
        heads: 4,
        layers: 2,
        text_dim: 96,
        freq_dim: 32,
        latent_ch: 8,
        rope_base: 10000.0,
    };
    let (height, width, text_len, timestep) = (8usize, 8usize, 12usize, 500.0f64);
    let weights = dit_weights(&cfg);
    let latents = deterministic(&[1, cfg.latent_ch, height, width], 0.41, 1.0);
    let text = deterministic(&[1, text_len, cfg.text_dim], 0.83, 1.0);
    let mut dump: BTreeMap<String, STTensor> = BTreeMap::new();
    let dit_out = dit_forward(
        &weights,
        &cfg,
        &latents,
        &text,
        height,
        width,
        text_len,
        timestep,
        &[],
        &mut dump,
    );
    let mut dump_skip: BTreeMap<String, STTensor> = BTreeMap::new();
    let dit_skip = dit_forward(
        &weights,
        &cfg,
        &latents,
        &text,
        height,
        width,
        text_len,
        timestep,
        &[0],
        &mut dump_skip,
    );
    if let Some(p) = &dump_path {
        dump.insert(
            "output".to_string(),
            STTensor {
                shape: vec![1, cfg.latent_ch, height, width],
                data: dit_out.clone(),
            },
        );
        dump.insert(
            "output_skip0".to_string(),
            STTensor {
                shape: vec![1, cfg.latent_ch, height, width],
                data: dit_skip.clone(),
            },
        );
        st_write(p, &dump, &BTreeMap::new());
    }

    let mut dit_file: BTreeMap<String, STTensor> = BTreeMap::new();
    dit_file.insert(
        "latents".into(),
        STTensor {
            shape: vec![1, cfg.latent_ch, height, width],
            data: latents,
        },
    );
    dit_file.insert(
        "text".into(),
        STTensor {
            shape: vec![1, text_len, cfg.text_dim],
            data: text,
        },
    );
    dit_file.insert(
        "output".into(),
        STTensor {
            shape: vec![1, cfg.latent_ch, height, width],
            data: dit_out,
        },
    );
    dit_file.insert(
        "output_skip0".into(),
        STTensor {
            shape: vec![1, cfg.latent_ch, height, width],
            data: dit_skip,
        },
    );
    for (name, t) in &weights {
        dit_file.insert(format!("weight::{name}"), t.clone());
    }
    let mut dit_meta = BTreeMap::new();
    dit_meta.insert("component".to_string(), "dit".to_string());
    dit_meta.insert(
        "reference".to_string(),
        "rust independent implementation of MOSSImageTransformer (pipeline_moss_image.py)".to_string(),
    );
    dit_meta.insert(
        "config".to_string(),
        format!(
            "{{\"dim\":{},\"ffn_dim\":{},\"num_heads\":{},\"num_layers\":{},\"text_dim\":{},\"freq_dim\":{},\"latent_channels\":{},\"rope_base\":{}}}",
            cfg.dim,
            cfg.ffn,
            cfg.heads,
            cfg.layers,
            cfg.text_dim,
            cfg.freq_dim,
            cfg.latent_ch,
            cfg.rope_base
        ),
    );
    dit_meta.insert("timestep".to_string(), timestep.to_string());
    st_write(
        &out_dir.join("moss_dit_parity_rust.safetensors"),
        &dit_file,
        &dit_meta,
    );

    // ---------------- 对账 ----------------
    if compare {
        let mut ok = true;
        let (up_gdn, _) = st_read(&out_dir.join("moss_gdn_parity.safetensors"));
        ok &= compare_files(&gdn_file, &up_gdn);
        let (up_dit, _) = st_read(&out_dir.join("moss_dit_parity.safetensors"));
        ok &= compare_files(&dit_file, &up_dit);
        if !ok {
            eprintln!("MOSS parity: FAILED against the upstream anchors");
            std::process::exit(1);
        }
        println!("MOSS parity: OK against the upstream anchors (rel < 1e-4)");
    }
}
