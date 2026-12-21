//! **记忆库 defaults** —— 记忆库那一列（向量列）的**实际维度**。
//!
//! ⚠ **为什么要有这一面**（2026-12-21）：客户端**不许自己猜** 384 ⇒ ⇒ 猜错了
//! 写进去的向量就与库里的列对不上 ⇒ ⇒ 这一格必须由**知道真相的那一侧**给。
//!
//! ⚠ **真值来自注册表** —— 只有**真的注册在这台机器上**的向量化模型才会写进
//! 记忆库 ⇒ ⇒ 那一列的宽度就是**它**输出的宽度 ⇒ ⇒ 「读不到」就说读不到
//! （不是 0，也不是标称值）。

use axum::Json;
use axum::extract::State;

use crate::server::state::ServerState;

/// **记忆库那一列的实际维度**（客户端不许自己猜）。
pub async fn storage_defaults(State(state): State<ServerState>) -> Json<serde_json::Value> {
    let registered: Vec<String> = state
        .embedding_registry
        .registered
        .lock()
        .map(|models| models.iter().map(|m| m.model_id.clone()).collect())
        .unwrap_or_default();

    // ⚠ **只报「实测过」的维数** —— 目录里没有声明的那一枚**留空**（= 没说），
    // 不许拿标称值顶上。
    let mut candidates: Vec<(String, u32)> = Vec::new();
    for id in &registered {
        if let Some(dim) = crate::models::supported::model_embedding_dimensions(id) {
            candidates.push((id.clone(), dim));
        }
    }

    let (model, dim) = match candidates.first() {
        Some(first) => (Some(first.0.clone()), Some(first.1)),
        None => (None, None),
    };

    Json(serde_json::json!({
        "memoryEmbeddingDim": dim,
        "memoryEmbeddingModel": model,
        "source": "embedding-registry",
        "registeredEmbeddingModels": candidates
            .iter()
            .map(|(id, dim)| serde_json::json!({"modelId": id, "dimensions": dim}))
            .collect::<Vec<_>>(),
        "ambiguous": candidates.len() > 1,
        "note": "the width of the memory library's vector column — the column width is fixed at the first write; null means it cannot be read, not that it is zero",
        "reason": if candidates.is_empty() {
            Some("no embedding model is registered on this machine — the dimension of the memory column cannot be read".to_string())
        } else {
            None
        },
    }))
}
