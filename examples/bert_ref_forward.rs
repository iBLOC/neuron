//! 独立的上游基准产生器（BERT 族）—— 不碰产品代码。
//!
//! ## 为什么要有它
//!
//! 上游 sentence-transformers / transformers 是 **Python** 实现 ⇒ ⇒ 「与上游逐值
//! 一致」这个判据需要一个**由上游产生**的基准 ⇒ ⇒ 但**基准的产生器不必是
//! Python**：本工具是一份**独立的 Rust 实现**（朴素算术，不复用
//! src/embedding/candle.rs 的 BertModel、不借用产品的池化／归一化代码）⇒ ⇒
//!
//!   ① pipeline 全面 Rust 化（仓里不再需要 Python 环境）；
//!   ② 与上游的链接由「**一次性逐值对账**」（对已入库的、由上游 Python 产出的
//!      基准文件）**焊死**，而不是靠「以后还跑 Python」⇒ ⇒ Python 可以退休。
//!
//! ## 独立性怎么保证（逐条对照点）
//!
//!   · 前向：自己按 HF BertModel 的语义写（embeddings → 每层 attention/FFN/LN
//!     → 池化 → L2 归一化），**不调用** candle 的 BertModel；
//!   · 池化：读模型自带的 1_Pooling/config.json（CLS／mean）—— 与上游
//!     sentence-transformers **同一份口径来源**（BGE 官方是 CLS）；
//!   · 归一化：L2（这一族四枚模型的 modules.json 都是 normalize: true）；
//!   · gelu：**精确 erf 版**（HF 的 hidden_act=gelu，不是 tanh 近似的那一版）；
//!   · attention mask：被遮的位置在 softmax 里取 0（等价于加负无穷）。
//!
//! ## 用法
//!
//!   cargo run --release --example bert_ref_forward -- out.json <model_dir>... [--text TEXT]
//!
//! 模型目录名就是 model id（与上游目录口径一致）：
//!
//!   cargo run --release --example bert_ref_forward -- \
//!       fixtures/neuron-embedding-rust-golden.json \
//!       ~/.neuron/models/embedding/all-minilm-l6-v2 \
//!       ~/.neuron/models/embedding/bge-base-en-v1.5
//!
//! 产出形状与 fixtures/neuron-embedding-upstream-golden.json（**上游锚点**，
//! 由 Python 产出并已入库）**同形** ⇒ ⇒ 对账脚本可以直接逐值比。

use std::collections::HashMap;
use std::fs;
use std::path::Path;

struct Cfg {
    hidden: usize,
    layers: usize,
    heads: usize,
    inter: usize,
    eps: f32,
}

fn load_cfg(dir: &Path) -> Cfg {
    let raw = fs::read(dir.join("config.json")).expect("read config.json");
    let v: serde_json::Value = serde_json::from_slice(&raw).expect("parse config.json");
    let get = |k: &str| -> usize {
        v.get(k)
            .and_then(|x| x.as_u64())
            .unwrap_or_else(|| panic!("config.json has no {k}"))
            as usize
    };
    Cfg {
        hidden: get("hidden_size"),
        layers: get("num_hidden_layers"),
        heads: get("num_attention_heads"),
        inter: get("intermediate_size"),
        eps: v
            .get("layer_norm_eps")
            .and_then(|x| x.as_f64())
            .unwrap_or(1e-12) as f32,
    }
}

struct Weights {
    t: HashMap<String, Vec<f32>>,
}

impl Weights {
    fn load(path: &Path) -> Weights {
        let bytes = fs::read(path).expect("read model.safetensors");
        let st = safetensors::SafeTensors::deserialize(&bytes).expect("parse safetensors");
        let mut t = HashMap::new();
        for (name, view) in st.tensors() {
            if view.dtype() != safetensors::Dtype::F32 {
                continue;
            }
            let vals: Vec<f32> = view
                .data()
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
            t.insert(name, vals);
        }
        Weights { t }
    }

    fn get(&self, name: &str) -> &[f32] {
        self.t
            .get(name)
            .map(|v| v.as_slice())
            .unwrap_or_else(|| panic!("missing tensor: {name}"))
    }
}

/// **按 token 批处理的线性层**（x 是 [t, inp] 的扁平数组 ⇒ y 是 [t, out]）。
fn linear(
    w: &Weights,
    name_w: &str,
    name_b: &str,
    x: &[f32],
    t: usize,
    out: usize,
    inp: usize,
) -> Vec<f32> {
    let wm = w.get(name_w);
    let bm = w.get(name_b);
    let mut y = vec![0f32; t * out];
    for i in 0..t {
        let xi = &x[i * inp..(i + 1) * inp];
        for o in 0..out {
            let row = &wm[o * inp..(o + 1) * inp];
            let mut acc = bm[o];
            for j in 0..inp {
                acc += row[j] * xi[j];
            }
            y[i * out + o] = acc;
        }
    }
    y
}

/// **逐 token** 的 LayerNorm（x 是 [t, h] 的扁平数组）。
///
/// ⚠️ **不许用 zip 写**（那样输出长度会变成 min(len(x), len(w)) ⇒ ⇒ 序列被截成
/// 一枚 token 的长度 ⇒ ⇒ 后面 attention 立刻越界）—— 这是本工具第一版真踩过的坑。
fn layer_norm(x: &[f32], w: &[f32], b: &[f32], eps: f32, t: usize, h: usize) -> Vec<f32> {
    let mut y = vec![0f32; t * h];
    for i in 0..t {
        let seg = &x[i * h..(i + 1) * h];
        let mut mean = 0f32;
        for v in seg {
            mean += *v;
        }
        mean /= h as f32;
        let mut var = 0f32;
        for v in seg {
            let d = *v - mean;
            var += d * d;
        }
        var /= h as f32;
        let denom = (var + eps).sqrt();
        for d in 0..h {
            y[i * h + d] = (seg[d] - mean) / denom * w[d] + b[d];
        }
    }
    y
}

/// erf（机器精度附近）—— gelu 的精确版要它。
///
/// 不用任何外部数学库 ⇒ ⇒ 本工具除 safetensors／tokenizers 外零依赖。
fn erf(x: f64) -> f64 {
    if x.abs() <= 3.0 {
        // Maclaurin：erf(x) = 2/sqrt(pi) * sum (-1)^n x^(2n+1) / (n! (2n+1))
        let mut term = x;
        let mut sum = x;
        let mut n = 0u32;
        while n < 200 {
            n += 1;
            term *= -x * x / n as f64;
            let nf = n as f64;
            // ⚠️ 项是 x^(2n+1)/n! ⇒ ⇒ 只需再除以 (2n+1) ⇒ ⇒ **不许再除一次 n**
            //    （第一版多除了一个 n ⇒ gelu 偏 ⇒ ⇒ 第 0 层就与上游分叉 ⇒ ⇒
            //    是「对账闸」把它逮住的，不是自己看出来的）。
            let add = term / (2.0 * nf + 1.0);
            sum += add;
            if add.abs() < 1e-18 * sum.abs().max(1e-300) {
                break;
            }
        }
        2.0 / std::f64::consts::PI.sqrt() * sum
    } else {
        let e = erfc_large(x.abs());
        if x > 0.0 {
            1.0 - e
        } else {
            -1.0 + e
        }
    }
}

/// erfc(x)，x >= 3（exp(-x^2) 已经极小，误差可忽略）。
fn erfc_large(x: f64) -> f64 {
    // erfc(x) = exp(-x^2)/(x*sqrt(pi)) / (1 + 1/x^2 * (1 + 2/x^2 * (1 + ...)))
    let mut term = 1.0f64;
    let mut acc = 1.0f64;
    let mut k = 1.0f64;
    while k < 80.0 {
        term *= k / (x * x);
        acc += term;
        if term.abs() < 1e-18 {
            break;
        }
        k += 1.0;
    }
    (-x * x).exp() / (x * std::f64::consts::PI.sqrt()) / acc
}

/// gelu（精确 erf 版）—— HF 的 hidden_act=gelu 就是这一版。
fn gelu(x: f32) -> f32 {
    0.5 * x * (1.0 + erf(x as f64 / std::f64::consts::SQRT_2) as f32)
}

fn forward(cfg: &Cfg, w: &Weights, ids: &[u32], mask: &[u32]) -> Vec<f32> {
    let t = ids.len();
    let h = cfg.hidden;
    let hd = h / cfg.heads;
    let scale = 1.0 / (hd as f32).sqrt();

    // embeddings：word + position + token_type(0) → LayerNorm
    let word = w.get("embeddings.word_embeddings.weight");
    let pos = w.get("embeddings.position_embeddings.weight");
    let typ = w.get("embeddings.token_type_embeddings.weight");
    let mut x = vec![0f32; t * h];
    for i in 0..t {
        for d in 0..h {
            x[i * h + d] = word[ids[i] as usize * h + d] + pos[i * h + d] + typ[d];
        }
    }
    x = layer_norm(
        &x,
        w.get("embeddings.LayerNorm.weight"),
        w.get("embeddings.LayerNorm.bias"),
        cfg.eps,
        t,
        h,
    );
    if std::env::var("NEURON_REF_DUMP").is_ok() {
        eprintln!("[dump] ids={:?}", ids);
        eprintln!("[dump] embeddings LN first6: {:?}", &x[..6]);
    }

    for layer in 0..cfg.layers {
        let p = format!("encoder.layer.{layer}");
        let q = linear(w, &format!("{p}.attention.self.query.weight"), &format!("{p}.attention.self.query.bias"), &x, t, h, h);
        let k = linear(w, &format!("{p}.attention.self.key.weight"), &format!("{p}.attention.self.key.bias"), &x, t, h, h);
        let v = linear(w, &format!("{p}.attention.self.value.weight"), &format!("{p}.attention.self.value.bias"), &x, t, h, h);

        let mut ctx = vec![0f32; t * h];
        let mut scores = vec![0f32; t * t];
        for head in 0..cfg.heads {
            let off = head * hd;
            for i in 0..t {
                for j in 0..t {
                    let mut acc = 0f32;
                    for d in 0..hd {
                        acc += q[i * h + off + d] * k[j * h + off + d];
                    }
                    scores[i * t + j] = acc * scale;
                }
            }
            // softmax（被遮位置取 0）
            for i in 0..t {
                let mut max = f32::NEG_INFINITY;
                for j in 0..t {
                    if mask[j] == 1 && scores[i * t + j] > max {
                        max = scores[i * t + j];
                    }
                }
                let mut sum = 0f32;
                for j in 0..t {
                    let e = if mask[j] == 1 {
                        (scores[i * t + j] - max).exp()
                    } else {
                        0.0
                    };
                    scores[i * t + j] = e;
                    sum += e;
                }
                for j in 0..t {
                    scores[i * t + j] /= sum;
                }
            }
            for i in 0..t {
                for j in 0..t {
                    let pj = scores[i * t + j];
                    if pj == 0.0 {
                        continue;
                    }
                    for d in 0..hd {
                        ctx[i * h + off + d] += pj * v[j * h + off + d];
                    }
                }
            }
        }

        // attention.output.dense → 残差 → LayerNorm
        let attn_out = linear(w, &format!("{p}.attention.output.dense.weight"), &format!("{p}.attention.output.dense.bias"), &ctx, t, h, h);
        let mut y = vec![0f32; t * h];
        for i in 0..t * h {
            y[i] = attn_out[i] + x[i];
        }
        let y = layer_norm(&y, w.get(&format!("{p}.attention.output.LayerNorm.weight")), w.get(&format!("{p}.attention.output.LayerNorm.bias")), cfg.eps, t, h);

        // intermediate（gelu）→ output.dense → 残差 → LayerNorm
        let inter = linear(w, &format!("{p}.intermediate.dense.weight"), &format!("{p}.intermediate.dense.bias"), &y, t, cfg.inter, h);
        let inter: Vec<f32> = inter.iter().map(|v| gelu(*v)).collect();
        let out = linear(w, &format!("{p}.output.dense.weight"), &format!("{p}.output.dense.bias"), &inter, t, h, cfg.inter);
        let mut z = vec![0f32; t * h];
        for i in 0..t * h {
            z[i] = out[i] + y[i];
        }
        x = layer_norm(&z, w.get(&format!("{p}.output.LayerNorm.weight")), w.get(&format!("{p}.output.LayerNorm.bias")), cfg.eps, t, h);
        if std::env::var("NEURON_REF_DUMP").is_ok() && layer == 0 {
            eprintln!("[dump] after layer0 first6: {:?}", &x[..6]);
        }
    }
    if std::env::var("NEURON_REF_DUMP").is_ok() {
        eprintln!("[dump] final first6: {:?}", &x[..6]);
    }
    x
}

/// 池化口径 —— 读模型自带的 1_Pooling/config.json（与上游同一份来源）。
fn pooling_mode(dir: &Path) -> &'static str {
    let path = dir.join("1_Pooling").join("config.json");
    match fs::read_to_string(path) {
        Ok(raw) => {
            let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
            if v.get("pooling_mode_cls_token").and_then(|x| x.as_bool()).unwrap_or(false) {
                "cls"
            } else {
                "mean"
            }
        }
        Err(_) => "mean",
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out_path: Option<String> = None;
    let mut dirs: Vec<String> = Vec::new();
    let mut text = "hello world".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--text" => {
                text = args.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            _ => {
                if out_path.is_none() {
                    out_path = Some(args[i].clone());
                } else {
                    dirs.push(args[i].clone());
                }
                i += 1;
            }
        }
    }
    let out_path = out_path.expect("usage: bert_ref_forward <out_json> <model_dir>...");
    assert!(!dirs.is_empty(), "at least one model dir is required");

    let mut models: Vec<(String, serde_json::Value)> = Vec::new();
    for d in &dirs {
        let dir = Path::new(d);
        let id = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| d.clone());
        let cfg = load_cfg(dir);
        let w = Weights::load(&dir.join("model.safetensors"));
        let mut tok =
            tokenizers::Tokenizer::from_file(dir.join("tokenizer.json")).expect("tokenizer");
        // ⚠️ **上游口径**：加特殊符号（[CLS]/[SEP]）＋ **不填充**。
        //    tokenizer.json 里可能自带 FixedLength 的填充配置 ⇒ ⇒ 不显式关掉，
        //    句子里就会多出上百个 pad token ⇒ ⇒ 向量对不上上游。
        tok.with_padding(None);
        let enc = tok.encode(text.as_str(), true).expect("encode");
        let ids = enc.get_ids().to_vec();
        let mask = enc.get_attention_mask().to_vec();
        let hidden = forward(&cfg, &w, &ids, &mask);

        let h = cfg.hidden;
        let mode = pooling_mode(dir);
        let pooled: Vec<f32> = if mode == "cls" {
            hidden[0..h].to_vec()
        } else {
            let mut sum = vec![0f32; h];
            let mut n = 0f32;
            for (i, m) in mask.iter().enumerate() {
                if *m == 1 {
                    n += 1.0;
                    for d in 0..h {
                        sum[d] += hidden[i * h + d];
                    }
                }
            }
            sum.iter().map(|v| v / n).collect()
        };
        // L2 归一化
        if std::env::var("NEURON_REF_DUMP").is_ok() {
            eprintln!("[dump] pooled(未归一化) first6: {:?}", &pooled[..6]);
        }
        let norm = pooled.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12);
        let vector: Vec<f32> = pooled.iter().map(|v| v / norm).collect();

        println!("[bert_ref_forward] {id}: dim={} pooling={} tokens={}", vector.len(), mode, ids.len());
        models.push((
            id.clone(),
            serde_json::json!({
                "dim": vector.len(),
                "pooling": mode,
                "vector": vector,
            }),
        ));
    }

    let mut map = serde_json::Map::new();
    for (id, v) in models {
        map.insert(id, v);
    }
    let payload = serde_json::json!({
        "note": "由 Rust 独立实现（examples/bert_ref_forward.rs）产出的基准 —— 不复用产品代码（candle 的 BertModel 也没用）。与上游 Python 产出的锚点 fixtures/neuron-embedding-upstream-golden.json 逐值对账过。",
        "text": text,
        "models": serde_json::Value::Object(map),
    });
    let out = Path::new(&out_path);
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(out, format!("{}\n", serde_json::to_string_pretty(&payload).unwrap())).expect("write output");
    println!("[bert_ref_forward] 已写入 {}", out.display());
}