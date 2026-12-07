//! Rust port of 'scripts/verify-laya-dql.py'.
//!
//! Proves the 'DynamicQuantizeLinear' decomposition matches onnxruntime
//! exactly. The prep tool rewrites 'DynamicQuantizeLinear' into 'Round'-based
//! primitives so that tract's non-conformant rounding never runs; that is
//! only safe if the rewrite reproduces onnxruntime bit-for-bit.
//!
//! This program builds a graph of 'DynamicQuantizeLinear' nodes over
//! adversarial inputs, records onnxruntime's answer, applies the
//! decomposition and records the answer again. The two must be identical
//! element for element.
//!
//! The inputs deliberately hit every case the formula is sensitive to:
//!
//!   * exact '.5' ties in 'x / scale', with odd and even zero points
//!   * all-nonnegative tensors, where the zero point goes negative and saturates
//!   * zero-point arguments landing exactly on '.5'
//!   * degenerate ranges (constant tensors) and subnormal-scale ranges
//!   * random tensors at several ranks and sizes
//!
//! The fixed cases are ported one for one from the Python tool. The random
//! cases use this program's own deterministic generator (xorshift64*), not
//! numpy's PCG64: the point of the random cases is to hit ties often, not to
//! reproduce a particular stream.
//!
//! Usage:
//!
//!   cargo run --release --features ort --example verify_laya_dql -- [--seed N]
//!       [--random-cases N] [--dump OUT.onnx]
//!
//! Exit codes:
//!
//!   0   bit-exact on every case
//!   2   bad arguments / the onnxruntime library could not be loaded
//!   3   a mismatch - the decomposition is wrong and must not be used

#[allow(dead_code)]
#[path = "onnx_min_proto.rs"]
mod onnx_min_proto;

use std::collections::HashMap;

use onnx_min_proto::*;

/// The adversarial cases, ported one for one from the Python verifier.
fn fixed_cases() -> Vec<(String, Vec<f32>, Vec<i64>)> {
    let cases: Vec<(&str, Vec<f32>)> = vec![
        // min/max pin scale=1.0 and an odd zero point -> ties must round to even
        ("tie_odd_zp", vec![-1.0, 254.0, 0.5, 1.5, -0.5, 2.5, 3.5, 4.5]),
        // zero point at a .5 tie
        ("zp_tie", vec![-0.5, 254.5, 0.25, 1.75, -0.25]),
        ("zp_tie_2", vec![-1.5, 253.5, 0.5, 1.5, 2.5]),
        // all-nonnegative: the raw zero point is negative and must saturate to 0
        ("nonneg", vec![5.0, 260.0, 0.5, 1.5, 128.5]),
        ("nonneg_small", vec![0.0, 1.0, 0.5, 0.25]),
        ("nonneg_tie", vec![2.5, 257.5, 0.5, 1.5, 3.5]),
        // constant tensor: the range is anchored at 0, so scale is 7/255
        ("constant", vec![7.0; 16]),
        // all-zero tensor: the range collapses to 0 and onnxruntime falls back to 1
        ("all_zero", vec![0.0; 16]),
        // entirely negative: hi must be pulled up to 0, not left at max(x)
        ("all_neg", vec![-300.0, -1.0, -50.5]),
        ("all_neg_tie", vec![-255.0, -1.0, -127.5]),
        // subnormal-scale range
        ("tiny_range", vec![-1e-3, 1e-3, -5e-4, 5e-4, 0.0]),
        // exactly representable halves at large magnitude
        ("big_ties", vec![-100.5, 100.5, 2047.5, -2047.5, 0.5]),
        // extreme asymmetry: the zero point saturates at 255
        ("straddle", vec![-10000.0, 1.0, -5000.5]),
    ];
    let mut out: Vec<(String, Vec<f32>, Vec<i64>)> = Vec::new();
    for (name, values) in cases {
        let dims = vec![values.len() as i64];
        out.push((name.to_string(), values, dims));
    }
    // ties across the whole positive and negative half-lines
    let mut wide: Vec<f32> = (-64i32..64).map(|value| value as f32 + 0.5).collect();
    wide.push(-100.0);
    wide.push(100.0);
    let dims = vec![wide.len() as i64];
    out.push(("ties_wide".to_string(), wide, dims));
    out
}

/// A small deterministic generator (xorshift64*) for the random cases.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_unit(&mut self) -> f64 {
        (self.next_u64() as f64) / (u64::MAX as f64)
    }
}

/// The random cases: several ranks and sizes, with half the values snapped
/// to '.5' so that the ties stay common.
fn random_cases(count: usize, seed: u64) -> Vec<(String, Vec<f32>, Vec<i64>)> {
    let mut rng = Rng(seed | 1);
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let rank = 1 + (rng.next_u64() % 3) as usize;
        let mut dims = Vec::with_capacity(rank);
        let mut total = 1usize;
        for _ in 0..rank {
            let dim = 1 + (rng.next_u64() % 6) as usize;
            dims.push(dim as i64);
            total *= dim;
        }
        let scale = [0.1f32, 1.0, 10.0, 100.0][(rng.next_u64() % 4) as usize];
        let mut values = Vec::with_capacity(total);
        for _ in 0..total {
            let u = rng.next_unit() - 0.5;
            let v = rng.next_unit() - 0.5;
            let w = rng.next_unit() - 0.5;
            let mut value = ((u + v + w) as f32) * scale;
            if rng.next_u64() % 2 == 0 {
                value = (value * 2.0).round() / 2.0;
            }
            values.push(value);
        }
        out.push((format!("rand{}", index), values, dims));
    }
    out
}

/// Builds the graph of 'DynamicQuantizeLinear' nodes.
fn build_model(cases: &[(String, Vec<f32>, Vec<i64>)]) -> Model {
    let mut graph = Graph { name: "verify_dql".to_string(), ..Graph::default() };
    let mut outputs: Vec<ValueInfo> = Vec::new();
    for (index, (_, values, dims)) in cases.iter().enumerate() {
        graph.initializers.push(Tensor::f32_with_dims(&format!("x{}", index), dims.clone(), values));
        graph.nodes.push(Node::build(
            "DynamicQuantizeLinear",
            &[format!("x{}", index)],
            &[format!("y{}", index), format!("s{}", index), format!("z{}", index)],
            &format!("dql{}", index),
            Vec::new(),
        ));
        for (suffix, elem_type) in [("y", DT_UINT8), ("s", DT_FLOAT), ("z", DT_UINT8)] {
            outputs.push(ValueInfo {
                name: format!("{}{}", suffix, index),
                elem_type,
                shape: None,
                raw_type: None,
                doc_string: None,
                extra: Vec::new(),
            });
        }
    }
    graph.outputs = outputs;
    Model {
        ir_version: 9,
        opset_imports: vec![(String::new(), 18)],
        graph,
        ..Model::default()
    }
}

/// One output tensor of a run.
#[derive(Clone, Debug)]
#[allow(dead_code)]
enum Output {
    U8(Vec<u8>),
    F32(Vec<f32>),
}

/// Runs a model under onnxruntime and returns its outputs by name.
#[cfg(feature = "ort")]
fn run_onnxruntime(bytes: &[u8]) -> Result<HashMap<String, Output>, String> {
    let mut builder = ort::session::Session::builder().map_err(|error| format!("ort builder: {error}"))?;
    builder = builder
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Disable)
        .map_err(|error| format!("ort optimization level: {error}"))?;
    let mut session = builder
        .commit_from_memory(bytes)
        .map_err(|error| format!("ort load: {error}"))?;
    let names: Vec<String> = session.outputs().iter().map(|outlet| outlet.name().to_string()).collect();
    let empty: &[ort::session::SessionInputValue] = &[];
    let outputs = session.run(empty).map_err(|error| format!("ort run: {error}"))?;
    let mut collected: HashMap<String, Output> = HashMap::new();
    for (index, name) in names.iter().enumerate() {
        let value = &outputs[index];
        if let Ok((_, data)) = value.try_extract_tensor::<u8>() {
            collected.insert(name.clone(), Output::U8(data.to_vec()));
        } else if let Ok((_, data)) = value.try_extract_tensor::<f32>() {
            collected.insert(name.clone(), Output::F32(data.to_vec()));
        } else {
            return Err(format!("ort extract {}: unsupported output type", name));
        }
    }
    Ok(collected)
}

/// Reports that the comparison cannot be decided on this build.
#[cfg(not(feature = "ort"))]
fn run_onnxruntime(_bytes: &[u8]) -> Result<HashMap<String, Output>, String> {
    Err("this build has no 'ort' feature: rebuild with --features ort".to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut seed: u64 = 20260924;
    let mut random = 64usize;
    let mut dump: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--seed" => {
                index += 1;
                seed = args.get(index).and_then(|value| value.parse().ok()).unwrap_or(seed);
            }
            "--random-cases" => {
                index += 1;
                random = args.get(index).and_then(|value| value.parse().ok()).unwrap_or(random);
            }
            "--dump" => {
                index += 1;
                dump = args.get(index).cloned();
            }
            other => {
                eprintln!("unknown argument {:?}", other);
                std::process::exit(2);
            }
        }
        index += 1;
    }

    let mut cases = fixed_cases();
    cases.extend(random_cases(random, seed));
    println!("[verify-dql] {} case(s) ({} fixed + {} random)", cases.len(), fixed_cases().len(), random);

    let mut model = build_model(&cases);
    let reference_bytes = model.encode();
    let reference = match run_onnxruntime(&reference_bytes) {
        Ok(outputs) => outputs,
        Err(error) => {
            eprintln!("[verify-dql] cannot decide: {}", error);
            std::process::exit(2);
        }
    };

    let rewritten = decompose_dynamic_quantize_linear(&mut model.graph);
    if rewritten != cases.len() {
        eprintln!("[verify-dql] rewrote {} nodes, expected {}", rewritten, cases.len());
        std::process::exit(3);
    }
    let rewritten_bytes = model.encode();
    if let Some(path) = &dump {
        if let Err(error) = std::fs::write(path, &rewritten_bytes) {
            eprintln!("[verify-dql] cannot write {}: {}", path, error);
            std::process::exit(2);
        }
        println!("[verify-dql] wrote {}", path);
    }
    let got = match run_onnxruntime(&rewritten_bytes) {
        Ok(outputs) => outputs,
        Err(error) => {
            eprintln!("[verify-dql] cannot decide: {}", error);
            std::process::exit(2);
        }
    };

    let mut bad = 0usize;
    for (case_index, (name, _, _)) in cases.iter().enumerate() {
        for (part, suffix) in [("y", "y"), ("scale", "s"), ("zero_point", "z")] {
            let key = format!("{}{}", suffix, case_index);
            let a = reference.get(&key);
            let b = got.get(&key);
            let (a, b) = match (a, b) {
                (Some(a), Some(b)) => (a, b),
                _ => {
                    println!("  FAIL {:<14} {:<10} missing output {}", name, part, key);
                    bad += 1;
                    continue;
                }
            };
            if !outputs_agree(a, b) {
                println!("  FAIL {:<14} {:<10} the decomposition differs from onnxruntime", name, part);
                bad += 1;
            }
        }
    }

    println!(
        "\n{} case(s) x 3 output(s): {}",
        cases.len(),
        if bad == 0 { "BIT-EXACT vs onnxruntime" } else { "MISMATCH(ES)" }
    );
    std::process::exit(if bad == 0 { 0 } else { 3 });
}

/// True when two outputs agree element for element.
///
/// NaN counts as agreement: the degenerate scale=0 case can legitimately
/// produce NaN in both engines.
fn outputs_agree(a: &Output, b: &Output) -> bool {
    match (a, b) {
        (Output::U8(left), Output::U8(right)) => left == right,
        (Output::F32(left), Output::F32(right)) => {
            if left.len() != right.len() {
                return false;
            }
            left.iter().zip(right.iter()).all(|(x, y)| {
                (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits()
            })
        }
        _ => false,
    }
}