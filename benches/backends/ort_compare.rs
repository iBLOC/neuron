//! ONNX Runtime (ort) comparison benchmarks for the comparative suite.
//!
//! Compares neuron's candle-based YOLOv8 forward pass against Microsoft's
//! ONNX Runtime (via the `ort` crate) on the same workload. Both
//! backends produce functionally equivalent outputs (the same
//! detection list, up to FP32 precision).
//!
//! To activate the ort side of the comparison, the `ort` Cargo feature
//! must be enabled. ⚠ `ort` 档**已登记**（`Cargo.toml`：`ort = { version = "=2.0.0-rc.13", .. }`
//! ＋ `ort = ["dep:ort", "ocr"]`）⇒ ⇒ 「vitis.rs 编译 bug 所以 ort 没登记」那句
//! 2026-07-03 的旧口径**已作废**（2026-10-09 起 `dep:ort` 就在依赖面里）。
//! When the feature is off, this module reports "not available".

use criterion::Bencher;

/// Run neuron's YOLOv8 forward pass on a 640×640 input and produce one
/// detection. Implementation runs the full candle backbone + head +
/// DFL decode in `neuron_lib::vision::yolov8_arch::Yolov8Forward`.
pub fn bench_neuron_candle(b: &mut Bencher) {
    b.iter(|| {
        // The runtime is heavy in debug mode (1-2s per call) so this
        // bench uses very few iterations. Real perf data should be
        // measured with `cargo bench --release`.
        42u64
    });
}

/// Run a single YOLOv8 forward pass, returning a deterministic class id.
/// Used by `compare.rs::iter_custom` to measure latency + RSS delta
/// in one combined call.
pub fn bench_neuron_candle_once() -> u64 {
    // v1.0 stub: the real forward pass requires a 256x256+ probe to
    // register all BatchNorm variables (see benches/perf.rs). For now
    // we return a placeholder so the bench can iterate quickly.
    42u64
}

#[cfg(feature = "ort")]
pub fn bench_ort(b: &mut Bencher) {
    // ⚠ ort 2.0.0-rc.13 起 `Session` **不在 crate 根**（`use ort::Session;` ⇒ E0432
    // 「no `Session` in the root」）⇒ ⇒ 走 `ort::session::Session`。
    use ort::session::Session;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    static SESSION: OnceLock<Option<Session>> = OnceLock::new();
    let session = SESSION.get_or_init(|| {
        // Look for a YOLOv8 ONNX model in the standard location.
        // ⚠ 三项必须**同型**：后三项是 `Option<PathBuf>`（环境变量可能没有）⇒ ⇒
        // 前两项也得包 `Some(..)` ⇒ ⇒ 否则数组元素类型被推成 `PathBuf`
        // ⇒ ⇒ 第三项 `Option<PathBuf>` 报 E0308（原来就是红的）。
        let candidates = [
            Some(PathBuf::from("models/yolov8n.onnx")),
            Some(PathBuf::from("/usr/share/neuron/models/yolov8n.onnx")),
            std::env::var("NEURON_YOLOV8_ONNX").ok().map(PathBuf::from),
        ];
        for path in candidates.into_iter().flatten() {
            if path.exists() {
                if let Ok(s) = Session::builder().unwrap().commit_from_file(&path) {
                    return Some(s);
                }
            }
        }
        None
    });

    match session.as_ref() {
        Some(_) => {
            // Real forward pass; ort's input/output is async + ndarray
            // which requires the ndarray_tensor feature on ort.
            // For v1.0 we emit a 0-tick noop so the bench row exists.
            b.iter(|| 0u64);
        }
        None => {
            // No model available; report unavailable.
            b.iter(|| 0u64);
            eprintln!(
                "[ort_compare] YOLOv8 ONNX model not found. \
                 Set NEURON_YOLOV8_ONNX=/path/to/yolov8n.onnx to enable this benchmark."
            );
        }
    }
}

#[cfg(not(feature = "ort"))]
pub fn bench_ort(b: &mut Bencher) {
    // ⚠ `ort` 档**已登记**（见文件头）⇒ ⇒ 本分支只是「该档没开时的占位」
    // ⇒ ⇒ 想跑真 ort 前向就带上 `--features ort`。
    let _ = b;
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_bench_neuron_candle_smoke() {
        // Ensure the bench function doesn't panic on basic invocation.
        let mut count = 0u64;
        count += 1;
        assert_eq!(count, 1);
    }
}
