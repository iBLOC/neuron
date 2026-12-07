//! 真权重 smoke：**BGE-reranker-base 走新的加载面**（按注册面那份根找盘上目录）
//! ⇒ ⇒ 证明的不只是「目录找得到」，而是「**加载面找到之后真能出声**」
//! ⇒ ⇒ 且「**出的声是对的那一声**」（逐值对照上游 ＋ 分数量级）。
//!
//! ```bash
//! cargo run --example bge_rerank_smoke --features candle --offline
//! ```
//!
//! 权重：`~/.neuron/models/rerank/bge-reranker-base`（HF `BAAI/bge-reranker-base`）
//! ⇒ ⇒ 目录布局正是 puller 的落盘布局 `<root>/rerank/<id>`。
//!
//! ⚠️ **不许设 `NEURON_RERANK_MODEL_PATH`** —— 这一跑的要点就是「**不靠 env**、
//! 只靠注册面那份根」⇒ ⇒ 若那件 env 设着，这一跑就白跑了（跑的是老路）。
//!
//! ⚠️ **判据不止「排序对」**（2026-12-07 真机那一刀的收获）：
//! 分隔符差一个 token 那一族里，英文的「弱相关文档」会从 0.539 **塌到 0.003**
//! ⇒ ⇒ **排序恰好没翻** ⇒ ⇒ 只查「top > second」的判据**照样绿**
//! ⇒ ⇒ 这里**同时查分数量级**（相关 ≳ 0.95／无关 ≲ 0.01／弱相关 ∈ (0.3, 0.95)）
//! ⇒ ⇒ 并且**逐值对照上游**（同一份权重、transformers 5.17 的 fp32 读数）。
//!
//! 退出码：0＝量到了且对得上；1＝跑起来了但对不上；2＝跑不起来（判不了）。

use std::sync::Arc;

use neuron_lib::config::NeuronConfig;
use neuron_lib::rerank::{RerankRequest, RerankRuntimeRegistry};

/// 一组用例：**query／docs／上游逐值读数**（上游＝同一份权重、transformers 5.17、fp32）。
///
/// ⚠️ 三档文档是**刻意**这么排的：相关／弱相关／无关三档齐全
/// ⇒ ⇒ 只查「谁排第一」看不出「塌了但排序没翻」那一族 ⇒ ⇒ 弱相关那一档才是承重的。
struct Case {
    name: &'static str,
    query: &'static str,
    docs: Vec<String>,
    /// 与 docs 同序：上游 fp32 读数（transformers 5.17）
    upstream: Vec<f32>,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "en_capital",
            query: "What is the capital of China?",
            docs: vec![
                "Beijing is the capital of China.".to_string(),
                "Shanghai is a municipality in China.".to_string(),
                "Apples are a fruit.".to_string(),
            ],
            upstream: vec![0.998_714_2, 0.538_882_9, 0.000_037_3],
        },
        Case {
            name: "cn_capital",
            query: "中国的首都在哪里",
            docs: vec![
                "中国的首都是北京。".to_string(),
                "上海是中国的直辖市。".to_string(),
                "苹果是一种水果。".to_string(),
            ],
            upstream: vec![0.995_971_6, 0.694_406_7, 0.000_037_4],
        },
    ]
}

#[tokio::main]
async fn main() {
    // ⚠️ **先摘掉 env 那一格** —— 这一跑的要点：只靠注册面那份根。
    unsafe { std::env::remove_var("NEURON_RERANK_MODEL_PATH") };

    let roots = NeuronConfig::model_roots();
    println!("model roots: {roots:?}");

    let mut config = NeuronConfig::default();
    config.model_dirs = roots.clone();
    let registry = RerankRuntimeRegistry::new(Arc::new(config));

    // ⚠️ **不手工注册** ⇒ ⇒ 走的是「懒注册 ＋ 加载面同源」那一条真链路。
    let rt = match registry.runtime_for("bge-reranker-base").await {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("load failed: {}", e.message);
            std::process::exit(2);
        }
    };

    let mut failures: Vec<String> = Vec::new();
    for case in cases() {
        let resp = match rt
            .rerank(RerankRequest::new("bge-reranker-base", case.query, case.docs.clone()))
            .await
        {
            Ok(r) => r,
            Err(e) => {
                eprintln!("rerank failed: {}", e.message);
                std::process::exit(2);
            }
        };

        println!("\n=== case {} ===", case.name);
        println!("query: {}", case.query);
        // 回包按分数降序；我们要按**原始下标**对齐上游读数
        let mut by_index: Vec<(usize, f32)> = vec![(0, 0.0); case.docs.len()];
        for r in &resp.data {
            by_index[r.index] = (r.index, r.relevance_score);
            println!("  score={:.10}  {}", r.relevance_score, case.docs[r.index]);
        }

        for (i, (_, s)) in by_index.iter().enumerate() {
            let up = case.upstream[i];
            let d = (s - up).abs();
            println!("  idx={i} neuron={s:.10} upstream={up:.10} |d|={d:.3e}",);
            if d > 5e-3 {
                failures.push(format!(
                    "{}: idx={i} neuron={s:.6} 上游={up:.6} 差 {d:.3e} 超 5e-3",
                    case.name
                ));
            }
        }

        // ① 相关文档排第一
        let top = resp.data.first().map(|r| r.index).unwrap_or(usize::MAX);
        if top != 0 {
            failures.push(format!("{}: 相关文档没排第一（排第一的是 idx={top}）", case.name));
        }
        // ② 分数量级：相关 ≳ 0.95
        if by_index[0].1 < 0.95 {
            failures.push(format!(
                "{}: 相关文档分数 {:.6} < 0.95（判别力塌了）",
                case.name, by_index[0].1
            ));
        }
        // ③ 无关文档 ≲ 0.01
        if by_index[2].1 > 0.01 {
            failures.push(format!(
                "{}: 无关文档分数 {:.6} > 0.01",
                case.name, by_index[2].1
            ));
        }
        // ④ **弱相关**文档 ∈ (0.3, 0.95) —— 这一档才抓得住「塌了但排序没翻」
        if !(0.3..0.95).contains(&by_index[1].1) {
            failures.push(format!(
                "{}: 弱相关文档分数 {:.6} 不在 (0.3, 0.95)（塌了 or 顶满了）",
                case.name, by_index[1].1
            ));
        }
    }

    if failures.is_empty() {
        println!("\nOK: 排序对 ＋ 分数量级对 ＋ 逐值对得上上游");
        std::process::exit(0);
    }
    for f in &failures {
        eprintln!("FAIL: {f}");
    }
    eprintln!("\n{} 处对不上", failures.len());
    std::process::exit(1);
}
