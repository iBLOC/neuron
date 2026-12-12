//! **GGUF 向量化的承载级探针**（2026-12-12）—— 真权重 ＋ 真推理 ＋
//! 逐值可对账的回包。
//!
//! ## 它量的是什么
//!
//! ⚠️ **不是「能加载」** —— 加载成功只证明「文件在」⇒ ⇒ 而**向量对不对**
//! 才是那一族真正承重的地方（池化口径差一个 token ⇒ ⇒ 向量全错 ⇒ ⇒
//! 而失败长得像成功）。
//!
//! ⇒ ⇒ 所以这个探针**打印向量本体**（维度 ＋ 前若干个分量 ＋ L2 范数）
//! ⇒ ⇒ 供上游 Python 逐值对账。
//!
//! ## 用法
//!
//! ```bash
//! NEURON_EMBEDDING_PROBE_MODEL=Qwen/Qwen3-Embedding-0.6B-GGUF \
//! NEURON_EMBEDDING_PROBE_ROOT=C:/t/emb-root \
//! NEURON_EMBEDDING_PROBE_TEXT="hello world" \
//! NEURON_EMBEDDING_PROBE_INSTRUCT="Given a web search query, retrieve relevant passages" \
//! cargo run --release --example gguf_embedding_probe --features llamacpp
//! ```
//!
//! ## 输出形状（机器可读）
//!
//! ```text
//! NEURON_EMBEDDING_PROBE model=... dims=1024 l2=1.000000
//! NEURON_EMBEDDING_PROBE_VEC 0.123456,-0.234567,...
//! ```

use neuron_lib::config::DeviceSelection;
use neuron_lib::embedding::gguf::shape_for_model_id;
use neuron_lib::embedding::llamacpp::LlamaCppEmbeddingRuntime;
use neuron_lib::embedding::{EmbeddingRequest, EmbeddingRuntime, EmbeddingVector};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = std::env::var("NEURON_EMBEDDING_PROBE_MODEL")
        .unwrap_or_else(|_| "Qwen/Qwen3-Embedding-0.6B-GGUF".to_string());
    let root = std::env::var("NEURON_EMBEDDING_PROBE_ROOT")
        .unwrap_or_else(|_| "C:/t/emb-root".to_string());
    let text = std::env::var("NEURON_EMBEDDING_PROBE_TEXT")
        .unwrap_or_else(|_| "hello world".to_string());
    let instruct = std::env::var("NEURON_EMBEDDING_PROBE_INSTRUCT").ok();
    let dims = std::env::var("NEURON_EMBEDDING_PROBE_DIMS")
        .ok()
        .and_then(|v| v.parse::<u32>().ok());

    let shape = shape_for_model_id(&model)
        .ok_or_else(|| format!("no GGUF embedding family for {model}"))?;

    let mut rt = LlamaCppEmbeddingRuntime::new_with_id(&model, shape);
    rt.load_with_roots(
        &model,
        &DeviceSelection::Cpu,
        &[std::path::PathBuf::from(root)],
    )
    .await?;

    let mut req = EmbeddingRequest::new(&model, text.clone());
    req.instruction = instruct;
    req.dimensions = dims;

    // ⚠️ **图像那一支**（可选）—— 给一张图 ⇒ ⇒ 走 mtmd 那条路。
    if let Some(image_path) = std::env::var("NEURON_EMBEDDING_PROBE_IMAGE").ok()
        && !image_path.trim().is_empty()
    {
        let bytes = std::fs::read(&image_path)
            .map_err(|e| format!("read image {image_path}: {e}"))?;
        req.image = Some(neuron_lib::canonical::content::MediaAttachment {
            bytes,
            mime_type: "image/png".to_string(),
            detail: None,
        });
        println!("NEURON_EMBEDDING_PROBE image={}", image_path);
    }

    let resp = rt.embed(req).await?;
    let first = resp
        .data
        .first()
        .ok_or("no embedding data in response")?;
    let vec = match &first.embedding {
        EmbeddingVector::Float(v) => v.clone(),
        EmbeddingVector::Base64(_) => {
            return Err("base64 encoding not supported by this probe".into())
        }
    };

    let l2: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    println!(
        "NEURON_EMBEDDING_PROBE model={} dims={} l2={:.6} prompt_tokens={}",
        model,
        vec.len(),
        l2,
        resp.usage.prompt_tokens
    );
    let joined: Vec<String> = vec.iter().map(|v| format!("{v:.6}")).collect();
    println!("NEURON_EMBEDDING_PROBE_VEC {}", joined.join(","));
    Ok(())
}
