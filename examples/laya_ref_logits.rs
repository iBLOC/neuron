//! （占位：laya 决策族的 Rust 基准产生器 —— 由子任务填充）
//!
//! 目标：用 Rust 的 ort（onnxruntime 的 Rust 绑定）跑同一张 Laya ONNX，
//! 连同 MatMulInteger 的整数精确分解那套图改写，重产出
//! tests/fixtures/laya_decision_golden.json 的数值（另存为 *_rust.json，
//! 原文件当锚点保留）。
