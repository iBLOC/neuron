//! Rust port of the Python ONNX preparation tools.
//!
//! Three tools in one binary, each the port of one 'scripts/prep-*-onnx.py':
//!
//!   --tool laya       port of 'scripts/prep-laya-onnx.py'
//!   --tool sensevoice port of 'scripts/prep-sensevoice-onnx.py'
//!   --tool ppocr      port of 'scripts/prep-ppocr-onnx.py'
//!
//! plus the semantic comparison mode the equivalence readings need:
//!
//!   --verify A.onnx B.onnx
//!
//! The comparison is *semantic*, never byte-wise: protobuf field order and
//! the layout of an external-data sidecar are implementation details, so the
//! comparison looks at the graph name, the node list (op type, inputs,
//! outputs, attributes with normalised values), the initializers (name,
//! dims, dtype, payload bytes - resolving external data), the graph inputs
//! and outputs (name, element type, shape) and the value info (count and
//! shapes). It reports the *first* difference, down to the field.
//!
//! Exit codes: 0 success (and, for --verify, no difference), 1 a difference
//! was found (or the tool failed), 2 bad arguments / I/O failure.
//!
//! One criterion for the residual `value_info` difference of the *default*
//! mode (no `--seq` / `--markers`, so the sequence stays dynamic): ONNX's
//! `value_info` is a shape hint and not execution semantics - the runtime
//! recomputes every shape from the graph - the default mode leaves the same
//! hint present on one side only while every shared entry has a bit-for-bit
//! identical shape, and the hints that differ are concrete numbers rather
//! than the `unk__*` symbols that would fight a real engine's own
//! inference, so that difference is metadata and changes no tensor's value.
//!
//! One flag of the retired Python tool has no counterpart here, and that is
//! not an omission: the only version of 'scripts/prep-sensevoice-onnx.py' that
//! ever existed mentioned '--t-max 2000' in its docstring but never parsed
//! it (its 'main()' reads '--dim' only), and the PE table that docstring
//! describes ('pe_table Constant [T_MAX, 560]') was never baked into the
//! model either - the surgery replaces the chain with a graph input 'pe' of
//! the symbolic shape [1, P, dim] and the table itself is computed by the
//! runtime ('src/asr/sensevoice.rs::positional_encoding') on every call. There
//! is therefore no row count in the artifact to reproduce: the patched model
//! carries no 2000-row tensor and no 'T_MAX' at all, which is why this port's
//! product is byte-for-byte identical to the Python one.
//!
//! '--verify-ort' is the forward cross-check the retired Python tool ran
//! before it wrote its artifact (it re-ran the original export and the
//! patched graph on the same inputs under onnxruntime and compared the
//! logits), so the insurance does not disappear with the script. It loads
//! both graphs, feeds them the same tensor and takes three readings per
//! frame count, because the original graph computes the position encoding
//! inside itself while the patched graph receives it as an input:
//!
//!   * surgery: the patched graph fed the table the original graph itself
//!     computes (the export's chain, rebuilt as a standalone model) must
//!     reproduce the original's logits bit for bit - this is the reading
//!     that says the surgery changed nothing;
//!   * table gap: how far the table the runtime computes
//!     ('src/asr/sensevoice.rs::positional_encoding') is from that table -
//!     the last-bits difference between two evaluations of the same
//!     formula;
//!   * runtime: the patched graph fed the runtime's table, compared with
//!     the original's logits - the path the product takes.
//!
//! The gate is the surgery reading (bit for bit) plus the per-frame argmax
//! of the runtime reading: the argmax is what the decoder consumes. The
//! runtime reading's absolute difference is reported, not gated, and the
//! reason is measured rather than assumed: the two tables differ by
//! 3.7e-06 to 1.5e-05 over the 37..250 sweep (the export's constant
//! 9.2103405 and its 'Sin'/'Cos' kernels against Rust's 'ln' and 'sin'),
//! the encoder amplifies that to a median of 4.2e-05 and a worst of
//! 1.7e-03 (at T=67, the only frame count of that sweep above 1e-03), and
//! a 1e-03 absolute threshold has no resolving power against a
//! perturbation of a few e-06 (a 1e-04 perturbation of the table moves the
//! logits by only 1.2e-05, while a one-row shift of the table moves them
//! by 1.5). The retired Python tool compared only the runtime reading with
//! that absolute threshold, so at a frame count like 67 it would have
//! aborted on a difference that the surgery reading shows to be exactly
//! zero.
//!
//! The random input comes from this program's own generator (xorshift64* +
//! Box-Muller), so the sample stream differs from the Python one (numpy's
//! PCG64) - what the check needs is that both graphs see the same tensor.
//! The mode is behind the optional 'ort' feature: without it the build
//! cannot decide and says so, exiting 2 rather than passing (the same
//! convention as 'verify_laya_dql').
//!
//! '--tool sensevoice --mutate pe-slot' is a deliberate mistake in the
//! surgery (the consumer's embedding slot is rewired to the position
//! encoding as well, so it adds the table to itself). It exists so that the
//! cross-check can be shown to have resolving power: the surgery reading
//! leaves the bit-exact state and the mode reports the difference.

#[allow(dead_code)]
#[path = "onnx_min_proto.rs"]
mod onnx_min_proto;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use onnx_min_proto::*;

/// Prints the usage text and exits with the 'bad arguments' code.
fn usage() -> ! {
    eprintln!(
        "usage:\n  prep_onnx_refactor --tool laya <in.onnx> <out.onnx> [options]\n  prep_onnx_refactor --tool sensevoice <in.onnx> <out.onnx> [--dim N] [--mutate pe-slot]\n  prep_onnx_refactor --tool ppocr <in.onnx> <out.onnx>\n  prep_onnx_refactor --verify <a.onnx> <b.onnx> [--scope full|graph|value-info]\n  prep_onnx_refactor --verify-ort <original.onnx> <prepped.onnx> [--t N] [--t-range A..B] [--dim N] [--tol X] [--per-frame]\n\noptions (laya):\n  --batch N        ground the batch dimension to N (default 1)\n  --seq N          ground the sequence length to N (default: leave dynamic)\n  --markers N      ground the marker count to N (default: leave dynamic)\n  --set NAME=VAL   ground an arbitrary dim_param by name (repeatable)\n  --no-fold        skip the constant-folding step\n  --no-clip-swap   skip the Clip -> Identity step\n  --no-dql-decompose skip the DynamicQuantizeLinear decomposition\n  --inline-data    write the weights inline instead of an external sidecar\n\noptions (sensevoice):\n  --dim N        the model width (default 560)\n  --mutate NAME  introduce a deliberate mistake in the surgery (pe-slot: the\n                 consumer's embedding slot is rewired to the position encoding\n                 as well) - for the cross-check's own mutation test\n\noptions (verify):\n  --scope full      compare everything, value_info included (default)\n  --scope graph     compare the surgery only: skip the inferred value_info\n  --scope value-info  compare only the inferred value_info, keyed by name\n\noptions (verify-ort):\n  --t N          the frame count to compare (default 64)\n  --t-range A..B sweep the frame count from A to B (inclusive)\n  --dim N        the model width (default 560)\n  --tol X        the tolerance the runtime reading is reported against\n                 (default 1e-3); the gate is the bit-exact surgery reading plus\n                 the per-frame argmax, not this absolute threshold\n  --per-frame    print every frame's argmax pair and difference"
    );
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    match args[0].as_str() {
        "--tool" => {
            if args.len() < 2 {
                usage();
            }
            let tool = args[1].clone();
            let rest: Vec<String> = args[2..].to_vec();
            let code = match tool.as_str() {
                "laya" => cmd_laya(&rest),
                "sensevoice" => cmd_sensevoice(&rest),
                "ppocr" => cmd_ppocr(&rest),
                _ => {
                    eprintln!("unknown tool {:?}", tool);
                    2
                }
            };
            std::process::exit(code);
        }
        "--verify" => {
            if args.len() < 3 {
                usage();
            }
            let mut scope = Scope::Full;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--scope" => {
                        if i + 1 >= args.len() {
                            usage();
                        }
                        scope = match args[i + 1].as_str() {
                            "full" => Scope::Full,
                            "graph" => Scope::Graph,
                            "value-info" => Scope::ValueInfo,
                            other => {
                                eprintln!("unknown scope {:?}", other);
                                std::process::exit(2);
                            }
                        };
                        i += 2;
                    }
                    other => {
                        eprintln!("unknown argument {:?}", other);
                        usage();
                    }
                }
            }
            std::process::exit(cmd_verify(Path::new(&args[1]), Path::new(&args[2]), scope));
        }
        "--verify-ort" => {
            if args.len() < 3 {
                usage();
            }
            std::process::exit(cmd_verify_ort(&args[1..]));
        }
        "--help" | "-h" => usage(),
        other => {
            eprintln!("unknown argument {:?}", other);
            usage();
        }
    }
}

/// Which part of a graph a comparison covers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scope {
    /// Everything: nodes, attributes, initializers, inputs, outputs, value info.
    Full,
    /// The surgery itself: everything but the inferred value info.
    Graph,
    /// Only the inferred value info, compared by name.
    ValueInfo,
}

/// The number of comparison points a semantic comparison covers.
fn criterion_count(a: &Graph, b: &Graph, scope: Scope) -> usize {
    let mut n = 0;
    if scope != Scope::ValueInfo {
        n += 3; // graph name, node count, initializer count
        n += a.nodes.len().min(b.nodes.len()) * 6; // op type, domain, name, inputs, outputs, attributes
        for (na, nb) in a.nodes.iter().zip(b.nodes.iter()) {
            n += na.attributes.len().min(nb.attributes.len());
        }
        n += a.initializers.len().min(b.initializers.len()) * 4; // name, dims, dtype, payload
        n += (a.inputs.len() + a.outputs.len()).min(b.inputs.len() + b.outputs.len()) * 3;
    }
    if scope != Scope::Graph {
        n += a.value_infos.len().min(b.value_infos.len()) * 3;
    }
    n
}

/// Compares two ONNX models semantically and prints the verdict.
fn cmd_verify(path_a: &Path, path_b: &Path, scope: Scope) -> i32 {
    let a = match Model::load(path_a) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("[verify] {}", e);
            return 2;
        }
    };
    let b = match Model::load(path_b) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("[verify] {}", e);
            return 2;
        }
    };
    let dir_a = path_a.parent().unwrap_or(Path::new(".")).to_path_buf();
    let dir_b = path_b.parent().unwrap_or(Path::new(".")).to_path_buf();
    println!("[verify] A: {}", path_a.display());
    println!("[verify] B: {}", path_b.display());
    println!("[verify] scope: {:?}", scope);
    println!("[verify] A: {}", a.graph.canonical());
    println!("[verify] B: {}", b.graph.canonical());
    let criteria = criterion_count(&a.graph, &b.graph, scope);
    if scope == Scope::ValueInfo {
        let differences = diff_value_infos(&a.graph.value_infos, &b.graph.value_infos);
        if differences.is_empty() {
            println!(
                "[verify] EQUIVALENT: no semantic difference over {} comparison points",
                criteria
            );
            return 0;
        }
        for line in &differences {
            println!("[verify] DIFFERENT: {}", line);
        }
        println!("[verify] (compared {} comparison points)", criteria);
        return 1;
    }
    let with_value_info = scope == Scope::Full;
    match compare_graphs_scoped(&a.graph, &b.graph, &dir_a, &dir_b, "", with_value_info) {
        Ok(()) => {
            if !with_value_info {
                println!(
                    "[verify] NOTE: value_info NOT compared (scope=graph): A has {} entries, B has {}",
                    a.graph.value_infos.len(),
                    b.graph.value_infos.len()
                );
            }
            println!(
                "[verify] EQUIVALENT: no semantic difference over {} comparison points",
                criteria
            );
            0
        }
        Err(difference) => {
            println!("[verify] DIFFERENT: {}", difference);
            println!("[verify] (compared {} comparison points)", criteria);
            1
        }
    }
}

/// Compares two value-info lists *by name* and returns the differences.
///
/// The value info of a graph is a set of named entries; the order carries no
/// meaning, so the comparison keys on the name. The returned list is empty
/// when the two sets describe the same shapes.
fn diff_value_infos(a: &[ValueInfo], b: &[ValueInfo]) -> Vec<String> {
    let mut map_a: HashMap<&str, &ValueInfo> = HashMap::new();
    let mut map_b: HashMap<&str, &ValueInfo> = HashMap::new();
    for vi in a {
        map_a.entry(vi.name.as_str()).or_insert(vi);
    }
    for vi in b {
        map_b.entry(vi.name.as_str()).or_insert(vi);
    }
    let mut only_a: Vec<&str> = Vec::new();
    let mut only_b: Vec<&str> = Vec::new();
    let mut shape_diff: Vec<String> = Vec::new();
    let mut identical = 0usize;
    for (name, va) in &map_a {
        match map_b.get(name) {
            None => only_a.push(name),
            Some(vb) => {
                if va.elem_type != vb.elem_type || va.canonical_shape() != vb.canonical_shape() {
                    shape_diff.push(format!(
                        "value_info[{}]: {}:{} != {}:{}",
                        name,
                        va.elem_type,
                        va.canonical_shape(),
                        vb.elem_type,
                        vb.canonical_shape()
                    ));
                } else {
                    identical += 1;
                }
            }
        }
    }
    for name in map_b.keys() {
        if !map_a.contains_key(name) {
            only_b.push(name);
        }
    }
    only_a.sort();
    only_b.sort();
    shape_diff.sort();
    if a.len() == b.len() && only_a.is_empty() && only_b.is_empty() && shape_diff.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    out.push(format!("value_info count: {} != {}", a.len(), b.len()));
    out.push(format!(
        "value_info by name: {} only in A, {} only in B, {} differing in shape, {} identical",
        only_a.len(),
        only_b.len(),
        shape_diff.len(),
        identical
    ));
    for name in only_a.iter().take(20) {
        out.push(format!("only in A: {}", name));
    }
    if only_a.len() > 20 {
        out.push(format!("... and {} more only in A", only_a.len() - 20));
    }
    for name in only_b.iter().take(20) {
        out.push(format!("only in B: {}", name));
    }
    if only_b.len() > 20 {
        out.push(format!("... and {} more only in B", only_b.len() - 20));
    }
    for line in shape_diff.iter().take(20) {
        out.push(line.clone());
    }
    if shape_diff.len() > 20 {
        out.push(format!("... and {} more differing in shape", shape_diff.len() - 20));
    }
    out
}

// ---------------------------------------------------------------------------
// PP-OCR: two metadata-only surgeries
// ---------------------------------------------------------------------------

/// Ports 'scripts/prep-ppocr-onnx.py'.
///
/// Two cosmetic fixes, no compute semantics touched:
///
/// 1. Rename '.' in *input* dim params ('DynamicDimension.0' ->
///    'DynamicDimension_0'); tract's TDim parser rejects identifiers with
///    dots.
/// 2. Delete every value info and clear the output dim params. Paddle2ONNX
///    decorates intermediates with symbolic shape hints that tract's TDim
///    parser cannot read; they are metadata, not computation.
fn prep_ppocr(model: &mut Model) -> (usize, usize, usize) {
    let mut renamed = 0usize;
    for vi in model.graph.inputs.iter_mut() {
        if let Some(dims) = vi.shape.as_mut() {
            for dim in dims.iter_mut() {
                if let Dim::Param(param) = dim {
                    if param.contains('.') {
                        *dim = Dim::Param(param.replace('.', "_"));
                        renamed += 1;
                    }
                }
            }
        }
    }
    let dropped = model.graph.value_infos.len();
    model.graph.value_infos.clear();
    let mut stripped = 0usize;
    for vi in model.graph.outputs.iter_mut() {
        if let Some(dims) = vi.shape.as_mut() {
            for dim in dims.iter_mut() {
                // The Python tool assigns an empty string, which in proto2
                // still marks the field as present: keep that shape.
                if matches!(dim, Dim::Param(_)) {
                    *dim = Dim::Param(String::new());
                    stripped += 1;
                }
            }
        }
    }
    (renamed, dropped, stripped)
}

/// The 'ppocr' sub-command.
fn cmd_ppocr(args: &[String]) -> i32 {
    if args.len() != 2 {
        usage();
    }
    let src = PathBuf::from(&args[0]);
    let dst = PathBuf::from(&args[1]);
    let mut model = match Model::load(&src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("[prep-ppocr] {}", e);
            return 2;
        }
    };
    let (renamed, dropped, stripped) = prep_ppocr(&mut model);
    if let Err(e) = model.save(&dst) {
        eprintln!("[prep-ppocr] {}", e);
        return 2;
    }
    println!(
        "[prep-ppocr] {} -> {}: renamed {} input dims, stripped value_info ({} entries) + {} output dims",
        src.display(),
        dst.display(),
        renamed,
        dropped,
        stripped
    );
    0
}
// ---------------------------------------------------------------------------
// SenseVoice: move the position-encoding chain out of the graph
// ---------------------------------------------------------------------------

/// The root of the position-encoding chain.
const SV_CHAIN_FIRST: &str = "/encoder/embed/Range";
/// The chain's output, consumed by 'Add_1'.
const SV_CHAIN_LAST: &str = "/encoder/embed/Cast_6_output_0";
/// The node that consumes the position encoding.
const SV_PE_CONSUMER: &str = "/encoder/embed/Add_1";
/// The scaled input embedding the position encoding is added to.
const SV_PE_INPUT_EMBEDDING: &str = "/encoder/Mul_output_0";
/// The declared cut points: the two runtime inputs the chain needs.
const SV_RUNTIME_INPUTS: [&str; 2] = ["/encoder/embed/Cast_output_0", "/encoder/embed/Gather_1_output_0"];
/// The PE formula constants the Rust runtime hardcodes.
const SV_EXPECTED_CONSTANTS: [(&str, f64); 5] = [
    ("/encoder/embed/Constant_7_output_0", 2.0),
    ("/encoder/embed/Constant_8_output_0", 1.0),
    ("/encoder/embed/Constant_9_output_0", 9.2103405),
    ("/encoder/embed/Constant_10_output_0", 0.0),
    ("/encoder/embed/Constant_11_output_0", 1.0),
];

/// The float32 values of a tensor, whatever storage form it uses.
fn tensor_f32_values(t: &Tensor) -> Vec<f32> {
    if let Some(raw) = &t.raw_data {
        return raw.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    }
    t.float_data.clone()
}

/// Walks the position-encoding chain upward from its output.
///
/// Returns the set of chain node names and the sorted boundary inputs (the
/// tensors the chain needs from outside).
fn sv_collect_chain(graph: &Graph) -> Result<(HashSet<String>, Vec<String>), String> {
    let mut by_output: HashMap<&str, usize> = HashMap::new();
    for (i, node) in graph.nodes.iter().enumerate() {
        for out in &node.outputs {
            by_output.insert(out.as_str(), i);
        }
    }
    let graph_inputs: HashSet<&str> = graph.inputs.iter().map(|vi| vi.name.as_str()).collect();
    let mut chain: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut boundary: HashSet<String> = HashSet::new();
    let Some(&root) = by_output.get(SV_CHAIN_LAST) else {
        return Err(format!("the graph has no producer for {:?}", SV_CHAIN_LAST));
    };
    let mut stack: Vec<usize> = vec![root];
    while let Some(index) = stack.pop() {
        let node = &graph.nodes[index];
        if !seen.insert(node.name.clone()) {
            continue;
        }
        chain.push(node.name.clone());
        for input in &node.inputs {
            if SV_RUNTIME_INPUTS.contains(&input.as_str()) {
                boundary.insert(input.clone());
                continue;
            }
            match by_output.get(input.as_str()) {
                Some(&producer_index) => {
                    let producer = &graph.nodes[producer_index];
                    if producer.op_type == "Constant" {
                        if seen.insert(producer.name.clone()) {
                            chain.push(producer.name.clone());
                        }
                    } else {
                        stack.push(producer_index);
                    }
                }
                None => {
                    if graph_inputs.contains(input.as_str()) {
                        boundary.insert(input.clone());
                    } else {
                        return Err(format!("chain node {} consumes unknown tensor {:?}", node.name, input));
                    }
                }
            }
        }
    }
    if !chain.iter().any(|name| name == SV_CHAIN_FIRST) {
        return Err(format!("the chain does not reach the root {:?}", SV_CHAIN_FIRST));
    }
    // A chain output that leaks into a node outside the chain would leave a
    // dangling producer: the Python tool refuses that case, so we do too.
    let mut consumers: HashMap<&str, Vec<&str>> = HashMap::new();
    for node in &graph.nodes {
        for input in &node.inputs {
            consumers.entry(input.as_str()).or_default().push(node.name.as_str());
        }
    }
    for name in &chain {
        let node = graph.nodes.iter().find(|n| &n.name == name).expect("chain node");
        for out in &node.outputs {
            if out == SV_CHAIN_LAST {
                continue;
            }
            for consumer in consumers.get(out.as_str()).map(|c| c.as_slice()).unwrap_or(&[]) {
                if !seen.contains(*consumer) {
                    return Err(format!("chain output {:?} leaks into {:?} - aborting", out, consumer));
                }
            }
        }
    }
    let mut boundary: Vec<String> = boundary.into_iter().collect();
    boundary.sort();
    Ok((seen, boundary))
}

/// Asserts that the export's PE constants still match the hardcoded formula.
fn sv_assert_known_constants(graph: &Graph) -> Result<(), String> {
    let mut by_output: HashMap<&str, &Node> = HashMap::new();
    for node in &graph.nodes {
        for out in &node.outputs {
            by_output.insert(out.as_str(), node);
        }
    }
    for (tensor, want) in SV_EXPECTED_CONSTANTS {
        let node = by_output.get(tensor).ok_or_else(|| format!("{} is not produced by any node", tensor))?;
        if node.op_type != "Constant" {
            return Err(format!("{} is not a plain Constant", tensor));
        }
        let attribute = node.attr("value").ok_or_else(|| format!("{} carries no value attribute", tensor))?;
        let AttrKind::Tensor(value) = &attribute.kind else {
            return Err(format!("{} is not a plain Constant", tensor));
        };
        let got = tensor_f32_values(value);
        let ok = got.len() == 1 && (got[0] as f64 - want).abs() <= 1e-5 * want.abs().max(1.0);
        if !ok {
            return Err(format!("PE constant {} = {:?}, expected {:?}", tensor, got, want));
        }
    }
    Ok(())
}

/// Ports 'scripts/prep-sensevoice-onnx.py'.
///
/// The sinusoidal position encoding the export computes at runtime (a
/// 'Range' -> 'Shape' -> 'Gather' chain whose length comes from the input)
/// is replaced by a graph input 'pe' of shape [1, P, dim]: the chain's
/// nodes are removed and the consumer is rewired.
fn prep_sensevoice(model: &mut Model, dim: i64, mutate: Option<&str>) -> Result<(), String> {
    let (chain_names, boundary) = sv_collect_chain(&model.graph)?;
    let expected: Vec<String> = SV_RUNTIME_INPUTS.iter().map(|s| s.to_string()).collect();
    if boundary != expected {
        return Err(format!("unexpected runtime inputs {:?}", boundary));
    }
    sv_assert_known_constants(&model.graph)?;
    let mut keep: Vec<Node> = model.graph.nodes.iter().filter(|n| !chain_names.contains(&n.name)).cloned().collect();
    // The replacement: 'pe' arrives as a graph input of shape [1, P, dim].
    model.graph.inputs.push(ValueInfo::tensor("pe", DT_FLOAT, vec![Dim::Value(1), Dim::Param("P".to_string()), Dim::Value(dim)]));
    let mut consumer: Option<usize> = None;
    for (i, node) in keep.iter().enumerate() {
        if node.name == SV_PE_CONSUMER {
            consumer = Some(i);
        }
    }
    let index = consumer.ok_or_else(|| format!("the graph has no node named {:?}", SV_PE_CONSUMER))?;
    if !keep[index].inputs.iter().any(|i| i == SV_PE_INPUT_EMBEDDING) {
        return Err(format!("unexpected {:?} inputs {:?}", SV_PE_CONSUMER, keep[index].inputs));
    }
    let slot = keep[index].inputs.iter().position(|i| i == SV_CHAIN_LAST).ok_or_else(|| format!("{:?} does not consume {:?}", SV_PE_CONSUMER, SV_CHAIN_LAST))?;
    keep[index].inputs[slot] = "pe".to_string();
    if let Some(kind) = mutate {
        match kind {
            // A deliberate mistake, for the cross-check's own mutation test:
            // the consumer's embedding slot is rewired to 'pe' as well, so
            // the consumer adds the position encoding to itself.
            "pe-slot" => {
                let embedding = keep[index]
                    .inputs
                    .iter()
                    .position(|i| i == SV_PE_INPUT_EMBEDDING)
                    .ok_or_else(|| {
                        format!("{:?} does not consume {:?}", SV_PE_CONSUMER, SV_PE_INPUT_EMBEDDING)
                    })?;
                keep[index].inputs[embedding] = "pe".to_string();
            }
            other => return Err(format!("unknown mutation {:?}", other)),
        }
    }
    model.graph.nodes = keep;
    Ok(())
}

/// The 'sensevoice' sub-command.
fn cmd_sensevoice(args: &[String]) -> i32 {
    let mut dim: i64 = 560;
    let mut mutate: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--dim" {
            i += 1;
            if i >= args.len() {
                usage();
            }
            dim = args[i].parse().unwrap_or(560);
        } else if args[i] == "--mutate" {
            i += 1;
            if i >= args.len() {
                usage();
            }
            mutate = Some(args[i].clone());
        } else {
            positional.push(args[i].clone());
        }
        i += 1;
    }
    if positional.len() != 2 {
        usage();
    }
    let src = PathBuf::from(&positional[0]);
    let dst = PathBuf::from(&positional[1]);
    let mut model = match Model::load(&src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("[prep-sensevoice] {}", e);
            return 2;
        }
    };
    let before_nodes = model.graph.nodes.len();
    if let Err(e) = prep_sensevoice(&mut model, dim, mutate.as_deref()) {
        eprintln!("[prep-sensevoice] {}", e);
        return 2;
    }
    if let Err(e) = model.save(&dst) {
        eprintln!("[prep-sensevoice] {}", e);
        return 2;
    }
    println!(
        "[prep-sensevoice] {} -> {}: removed {} chain node(s), rewired {:?} to the graph input 'pe' [1, P, {}]",
        src.display(),
        dst.display(),
        before_nodes - model.graph.nodes.len(),
        SV_PE_CONSUMER,
        dim
    );
    0
}
// ---------------------------------------------------------------------------
// The optional onnxruntime forward cross-check of the sensevoice surgery
// ---------------------------------------------------------------------------

/// The position encoding the runtime feeds the patched graph.
///
/// This is the formula of `src/asr/sensevoice.rs::positional_encoding`, not
/// a re-derivation of it: the check has to feed the table the *runtime*
/// feeds, or it would test the wrong thing.
#[cfg_attr(not(feature = "ort"), allow(dead_code))]
fn sv_positional_encoding(t_enc: usize, dim: usize) -> Vec<f32> {
    let half = dim / 2;
    if dim == 0 || half == 0 {
        return Vec::new();
    }
    let scale = (10000.0f32).ln() / (half - 1) as f32;
    let freq: Vec<f32> = (0..half).map(|i| (-(i as f32) * scale).exp()).collect();
    let mut pe = vec![0f32; t_enc * dim];
    for (p, row) in pe.chunks_mut(dim).enumerate() {
        let pos = (p + 1) as f32;
        for (i, &f) in freq.iter().enumerate() {
            let angle = pos * f;
            row[i] = angle.sin();
            row[half + i] = angle.cos();
        }
    }
    pe
}

/// A deterministic pseudo-random normal input.
///
/// The Python verifier drew its input from numpy's PCG64; this program uses
/// its own generator (xorshift64* + Box-Muller), so the stream differs from
/// the Python one. What the check needs is that *both* graphs see the same
/// tensor and that the tensor is not degenerate.
#[cfg_attr(not(feature = "ort"), allow(dead_code))]
fn sv_pseudo_normal(count: usize, seed: u64) -> Vec<f32> {
    let mut state = seed | 1;
    let mut next = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_F491_4F6C_DD1)
    };
    let mut out: Vec<f32> = Vec::with_capacity(count);
    while out.len() < count {
        let u1 = (next() >> 11) as f64 / ((1u64 << 53) as f64);
        let u2 = (next() >> 11) as f64 / ((1u64 << 53) as f64);
        let radius = (-2.0 * u1.max(1e-300).ln()).sqrt();
        let angle = std::f64::consts::TAU * u2;
        out.push((radius * angle.cos()) as f32);
        if out.len() < count {
            out.push((radius * angle.sin()) as f32);
        }
    }
    out
}

/// The argmax of every frame of a `[1, frames, vocab]` tensor.
///
/// numpy's `argmax` returns the *first* maximum and propagates a NaN, so
/// this does the same.
#[cfg_attr(not(feature = "ort"), allow(dead_code))]
fn sv_frame_argmax(shape: &[i64], data: &[f32]) -> Vec<i64> {
    if shape.len() != 3 {
        return Vec::new();
    }
    let frames = shape[1].max(0) as usize;
    let vocab = shape[2].max(0) as usize;
    if vocab == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(frames);
    for frame in 0..frames {
        let row = &data[frame * vocab..(frame + 1) * vocab];
        let mut best = 0usize;
        let mut best_value = row[0];
        for (index, &value) in row.iter().enumerate().skip(1) {
            if value.is_nan() {
                if !best_value.is_nan() {
                    best = index;
                    best_value = value;
                }
            } else if !best_value.is_nan() && value > best_value {
                best = index;
                best_value = value;
            }
        }
        out.push(best as i64);
    }
    out
}

/// Runs one graph under onnxruntime and returns the logits.
#[cfg(feature = "ort")]
fn sv_ort_logits(
    session: &mut ort::session::Session,
    x: &[f32],
    frames: usize,
    dim: usize,
    pe: Option<&[f32]>,
) -> Result<(Vec<i64>, Vec<f32>), String> {
    use ort::value::Tensor;
    let x_tensor = Tensor::from_array((vec![1i64, frames as i64, dim as i64], x.to_vec()))
        .map_err(|e| format!("x tensor: {e}"))?;
    let length = Tensor::from_array((vec![1i64], vec![frames as i32]))
        .map_err(|e| format!("x_length tensor: {e}"))?;
    let language = Tensor::from_array((vec![1i64], vec![0i32]))
        .map_err(|e| format!("language tensor: {e}"))?;
    let norm = Tensor::from_array((vec![1i64], vec![14i32]))
        .map_err(|e| format!("text_norm tensor: {e}"))?;
    let outputs = match pe {
        Some(pe) => {
            let pe_tensor = Tensor::from_array((vec![1i64, (frames + 4) as i64, dim as i64], pe.to_vec()))
                .map_err(|e| format!("pe tensor: {e}"))?;
            session
                .run(ort::inputs![
                    "x" => x_tensor,
                    "x_length" => length,
                    "language" => language,
                    "text_norm" => norm,
                    "pe" => pe_tensor,
                ])
                .map_err(|e| format!("ort run: {e}"))?
        }
        None => session
            .run(ort::inputs![
                "x" => x_tensor,
                "x_length" => length,
                "language" => language,
                "text_norm" => norm,
            ])
            .map_err(|e| format!("ort run: {e}"))?,
    };
    let value = outputs
        .get("logits")
        .ok_or_else(|| "the graph has no 'logits' output".to_string())?;
    // `try_extract_tensor` borrows from the output value, so the data is
    // copied out before the session outputs are dropped.
    let (shape, data) = value
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("logits dtype: {e}"))?;
    let dims: Vec<i64> = shape.iter().copied().collect();
    Ok((dims, data.to_vec()))
}

/// The maximum absolute difference between two slices of equal length.
#[cfg_attr(not(feature = "ort"), allow(dead_code))]
fn sv_max_abs_diff(left: &[f32], right: &[f32]) -> f32 {
    left.iter()
        .zip(right.iter())
        .fold(0f32, |acc, (a, b)| acc.max((a - b).abs()))
}

/// Rebuilds the position-encoding chain as a standalone model.
///
/// The chain is the export's own computation of the position encoding (a
/// 'Range' -> 'Shape' -> 'Gather' -> ... -> 'Cast' chain of 39 nodes). As a
/// separate model it can be run on its own, which is what the surgery
/// reading of '--verify-ort' needs: the table the *original* graph computes
/// internally, so the patched graph can be fed exactly that table and its
/// logits compared with the original's, bit for bit.
///
/// The chain needs two scalars from outside; the export computes them from
/// the shape of the padded embedding:
///
///   * '/encoder/embed/Cast_output_0' - the row count plus one. The 'Range'
///     node uses it as an exclusive limit, so the table has one row fewer;
///   * '/encoder/embed/Gather_1_output_0' - the model width, taken from
///     'Shape(embedding)[2]'.
///
/// No initializer is carried over: the chain reads none (the build fails if
/// it does), so the standalone model stays small.
#[cfg_attr(not(feature = "ort"), allow(dead_code))]
fn sv_chain_model_bytes(original: &Path, dim: i64) -> Result<Vec<u8>, String> {
    let model = Model::load(original)?;
    let (chain_names, boundary) = sv_collect_chain(&model.graph)?;
    let expected: Vec<String> = SV_RUNTIME_INPUTS.iter().map(|s| s.to_string()).collect();
    if boundary != expected {
        return Err(format!("unexpected runtime inputs {:?}", boundary));
    }
    let mut nodes: Vec<Node> = Vec::new();
    for node in &model.graph.nodes {
        if chain_names.contains(&node.name) {
            nodes.push(node.clone());
        }
    }
    let graph = Graph {
        name: format!("{}_pe_chain", model.graph.name),
        nodes,
        initializers: Vec::new(),
        inputs: vec![
            ValueInfo::tensor(SV_RUNTIME_INPUTS[0], DT_INT64, Vec::new()),
            ValueInfo::tensor(SV_RUNTIME_INPUTS[1], DT_INT64, Vec::new()),
        ],
        outputs: vec![ValueInfo::tensor(
            SV_CHAIN_LAST,
            DT_FLOAT,
            vec![Dim::Value(1), Dim::Param("P".to_string()), Dim::Value(dim)],
        )],
        value_infos: Vec::new(),
        extra: Vec::new(),
    };
    let chain_model = Model {
        ir_version: model.ir_version,
        opset_imports: model.opset_imports.clone(),
        producer_name: "prep_onnx_refactor (position-encoding chain)".to_string(),
        graph,
        ..Model::default()
    };
    Ok(chain_model.encode())
}

/// Runs the position-encoding chain and returns its table.
#[cfg(feature = "ort")]
fn sv_ort_chain_pe(
    session: &mut ort::session::Session,
    rows: usize,
    dim: usize,
) -> Result<Vec<f32>, String> {
    use ort::value::Tensor;
    // The chain's 'Range' limit is exclusive and the export feeds it the row
    // count plus one, so the table has 'rows' rows.
    let limit = Tensor::from_array(((), vec![(rows + 1) as i64]))
        .map_err(|e| format!("chain limit tensor: {e}"))?;
    let width = Tensor::from_array(((), vec![dim as i64]))
        .map_err(|e| format!("chain width tensor: {e}"))?;
    let outputs = session
        .run(ort::inputs![
            SV_RUNTIME_INPUTS[0] => limit,
            SV_RUNTIME_INPUTS[1] => width,
        ])
        .map_err(|e| format!("chain run: {e}"))?;
    let value = outputs
        .get(SV_CHAIN_LAST)
        .ok_or_else(|| "the chain model has no output".to_string())?;
    let (shape, data) = value
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("chain dtype: {e}"))?;
    let dims: Vec<i64> = shape.iter().copied().collect();
    let expected = (rows * dim) as i64;
    if dims.iter().product::<i64>() != expected {
        return Err(format!(
            "the chain table has shape {:?}, expected {} values",
            dims, expected
        ));
    }
    Ok(data.to_vec())
}

/// The forward cross-check of the sensevoice surgery.
///
/// The Python tool ran the original export and the patched graph under
/// onnxruntime on the same inputs and required the logits to agree: the
/// maximum absolute difference below the tolerance and the per-frame argmax
/// equal.
///
/// This check takes three readings per frame count, because the original
/// graph computes the position encoding *inside* itself while the patched
/// graph receives it as an input:
///
///   * surgery: the patched graph fed the table the original graph itself
///     computes (the export's own chain, rebuilt as a standalone model)
///     must reproduce the original's logits bit for bit - this is the
///     reading that says the surgery changed nothing;
///   * table gap: how far the table the runtime computes
///     ('src/asr/sensevoice.rs::positional_encoding', a different f32
///     evaluation of the same formula) is from that table - the last-bits
///     difference between two sin/cos implementations;
///   * runtime: the patched graph fed the runtime's table, compared with
///     the original's logits - the path the product takes, whose difference
///     is the table gap amplified by the encoder, so its tolerance is
///     reported rather than used as the gate.
///
/// The gate is the surgery reading (bit for bit) plus the per-frame argmax
/// of the runtime reading: the argmax is what the decoder consumes.
#[cfg(feature = "ort")]
fn sv_ort_cross_check(
    original: &Path,
    prepped: &Path,
    counts: &[usize],
    dim: usize,
    tol: f32,
    per_frame: bool,
) -> i32 {
    let chain_bytes = match sv_chain_model_bytes(original, dim as i64) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("[verify-ort] cannot decide: the position-encoding chain: {e}");
            return 2;
        }
    };
    let mut builder = match ort::session::Session::builder() {
        Ok(builder) => builder,
        Err(e) => {
            eprintln!("[verify-ort] cannot decide: ort builder: {e}");
            return 2;
        }
    };
    let mut chain = match builder.commit_from_memory(&chain_bytes) {
        Ok(session) => session,
        Err(e) => {
            eprintln!("[verify-ort] cannot decide: ort load the chain model: {e}");
            return 2;
        }
    };
    let mut builder = match ort::session::Session::builder() {
        Ok(builder) => builder,
        Err(e) => {
            eprintln!("[verify-ort] cannot decide: ort builder: {e}");
            return 2;
        }
    };
    let mut before = match builder.commit_from_file(original) {
        Ok(session) => session,
        Err(e) => {
            eprintln!("[verify-ort] cannot decide: ort load {}: {e}", original.display());
            return 2;
        }
    };
    let mut builder = match ort::session::Session::builder() {
        Ok(builder) => builder,
        Err(e) => {
            eprintln!("[verify-ort] cannot decide: ort builder: {e}");
            return 2;
        }
    };
    let mut after = match builder.commit_from_file(prepped) {
        Ok(session) => session,
        Err(e) => {
            eprintln!("[verify-ort] cannot decide: ort load {}: {e}", prepped.display());
            return 2;
        }
    };
    let mut failures = 0usize;
    let mut surgery_exact = 0usize;
    let mut total_frames = 0usize;
    let mut equal_frames = 0usize;
    let mut worst_runtime = 0f32;
    let mut worst_runtime_at = 0usize;
    let mut worst_table = 0f32;
    for &count in counts {
        let x: Vec<f32> = sv_pseudo_normal(count * dim, 0x5EED)
            .into_iter()
            .map(|value| value * 0.5)
            .collect();
        let rows = count + 4;
        let pe_runtime = sv_positional_encoding(rows, dim);
        let (shape_before, logits_before) = match sv_ort_logits(&mut before, &x, count, dim, None) {
            Ok(result) => result,
            Err(e) => {
                eprintln!("[verify-ort] cannot decide: the original graph: {e}");
                return 2;
            }
        };
        let pe_graph = match sv_ort_chain_pe(&mut chain, rows, dim) {
            Ok(table) => table,
            Err(e) => {
                eprintln!("[verify-ort] cannot decide: the position-encoding chain: {e}");
                return 2;
            }
        };
        let (shape_surgery, logits_surgery) =
            match sv_ort_logits(&mut after, &x, count, dim, Some(&pe_graph)) {
                Ok(result) => result,
                Err(e) => {
                    eprintln!("[verify-ort] cannot decide: the patched graph: {e}");
                    return 2;
                }
            };
        let (shape_runtime, logits_runtime) =
            match sv_ort_logits(&mut after, &x, count, dim, Some(&pe_runtime)) {
                Ok(result) => result,
                Err(e) => {
                    eprintln!("[verify-ort] cannot decide: the patched graph: {e}");
                    return 2;
                }
            };
        if shape_before != shape_surgery || shape_before != shape_runtime {
            eprintln!(
                "[verify-ort] T={count}: the logits shapes differ: {:?} / {:?} != {:?}",
                shape_surgery, shape_runtime, shape_before
            );
            failures += 1;
            continue;
        }
        let surgery = sv_max_abs_diff(&logits_before, &logits_surgery);
        let runtime = sv_max_abs_diff(&logits_before, &logits_runtime);
        let table = sv_max_abs_diff(&pe_graph, &pe_runtime);
        let scale = logits_before.iter().fold(0f32, |acc, value| acc.max(value.abs()));
        let argmax_before = sv_frame_argmax(&shape_before, &logits_before);
        let argmax_runtime = sv_frame_argmax(&shape_runtime, &logits_runtime);
        let vocab = shape_before.get(2).copied().unwrap_or(0);
        let mut mismatches: Vec<usize> = Vec::new();
        for (frame, (left, right)) in argmax_before.iter().zip(argmax_runtime.iter()).enumerate() {
            if left != right {
                mismatches.push(frame);
            }
        }
        let frames = argmax_before.len();
        let equal = frames - mismatches.len();
        total_frames += frames;
        equal_frames += equal;
        worst_table = worst_table.max(table);
        if runtime > worst_runtime {
            worst_runtime = runtime;
            worst_runtime_at = count;
        }
        let exact = surgery == 0.0;
        if exact {
            surgery_exact += 1;
        }
        let ok = exact && mismatches.is_empty();
        if !ok {
            failures += 1;
        }
        let note = match mismatches.first() {
            Some(&frame) => format!(
                " FIRST MISMATCH at frame {frame} (argmax {} != {})",
                argmax_before[frame], argmax_runtime[frame]
            ),
            None => String::new(),
        };
        println!("[verify-ort] T={count} frames={frames} vocab={vocab}{note}");
        println!(
            "  surgery   : max|diff| = {surgery:.3e} ({})",
            if exact { "bit-exact" } else { "NOT bit-exact" }
        );
        println!("  table gap : max|pe diff| = {table:.3e}");
        println!(
            "  runtime   : max|diff| = {runtime:.3e} (relative {:.3e}) argmax equal = {equal}/{frames}",
            runtime / scale.max(1.0)
        );
        if runtime > tol && ok {
            println!(
                "  note      : the runtime difference is above --tol {tol:.1e}, but the surgery reading is bit-exact and the table gap is only {table:.3e} - the excess is the position-encoding table's last-bit difference, not a change of the graph"
            );
        }
        if per_frame {
            for frame in 0..frames {
                let row = |logits: &[f32]| -> f32 {
                    (0..vocab as usize)
                        .map(|index| (logits[frame * vocab as usize + index]
                            - logits_runtime[frame * vocab as usize + index])
                            .abs())
                        .fold(0f32, f32::max)
                };
                println!(
                    "[verify-ort]   frame {frame}: argmax {} vs {} max|diff| {:.3e}",
                    argmax_before[frame],
                    argmax_runtime[frame],
                    row(&logits_before)
                );
            }
        }
    }
    println!(
        "[verify-ort] {} frame count(s), {} frame(s): surgery bit-exact {}/{}, argmax equal {}/{}, runtime max|diff| = {:.3e} (worst T={}), table gap max = {:.3e}",
        counts.len(),
        total_frames,
        surgery_exact,
        counts.len(),
        equal_frames,
        total_frames,
        worst_runtime,
        worst_runtime_at,
        worst_table
    );
    if failures == 0 {
        println!(
            "[verify-ort] VERDICT: PASS (the surgery is bit-exact on every frame count, and every frame's argmax is equal)"
        );
        0
    } else {
        println!("[verify-ort] VERDICT: FAIL ({failures} frame count(s) failed)");
        1
    }
}

/// The same check without onnxruntime: the build cannot decide.
#[cfg(not(feature = "ort"))]
fn sv_ort_cross_check(
    _original: &Path,
    _prepped: &Path,
    _counts: &[usize],
    _dim: usize,
    _tol: f32,
    _per_frame: bool,
) -> i32 {
    eprintln!("[verify-ort] cannot decide: this build has no 'ort' feature: rebuild with --features ort");
    2
}

/// The '--verify-ort' sub-command: the optional onnxruntime forward
/// cross-check of the sensevoice surgery.
fn cmd_verify_ort(args: &[String]) -> i32 {
    let mut positional: Vec<String> = Vec::new();
    let mut counts: Option<Vec<usize>> = None;
    let mut frames = 64usize;
    let mut dim = 560usize;
    let mut tol = 1e-3f32;
    let mut per_frame = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--t" => {
                i += 1;
                frames = args.get(i).and_then(|value| value.parse().ok()).unwrap_or(frames);
            }
            "--t-range" => {
                i += 1;
                let Some(spec) = args.get(i) else { usage() };
                let Some((low, high)) = spec.split_once("..") else {
                    eprintln!("[verify-ort] --t-range expects A..B");
                    return 2;
                };
                let (Ok(low), Ok(high)) = (low.parse::<usize>(), high.parse::<usize>()) else {
                    eprintln!("[verify-ort] --t-range expects two numbers");
                    return 2;
                };
                if low == 0 || high < low {
                    eprintln!("[verify-ort] --t-range expects 1..N with N >= 1");
                    return 2;
                }
                counts = Some((low..=high).collect());
            }
            "--dim" => {
                i += 1;
                dim = args.get(i).and_then(|value| value.parse().ok()).unwrap_or(dim);
            }
            "--tol" => {
                i += 1;
                tol = args.get(i).and_then(|value| value.parse().ok()).unwrap_or(tol);
            }
            "--per-frame" => per_frame = true,
            other => positional.push(other.to_string()),
        }
        i += 1;
    }
    if positional.len() != 2 {
        usage();
    }
    let counts = counts.unwrap_or_else(|| vec![frames]);
    sv_ort_cross_check(
        Path::new(&positional[0]),
        Path::new(&positional[1]),
        &counts,
        dim,
        tol,
        per_frame,
    )
}
// ---------------------------------------------------------------------------
// A small ONNX shape-inference engine
// ---------------------------------------------------------------------------

/// The shape of one tensor.
#[derive(Clone, Debug)]
struct ShapeInfo {
    elem_type: i64,
    dims: Vec<Dim>,
}

/// The integer values of a tensor, if it stores integers.
fn tensor_int_values(t: &Tensor) -> Option<Vec<i64>> {
    match t.data_type {
        DT_INT64 => Some(match &t.raw_data {
            Some(raw) => raw.chunks_exact(8).map(|c| i64::from_le_bytes(c.try_into().unwrap())).collect(),
            None => t.int64_data.clone(),
        }),
        DT_INT32 => Some(match &t.raw_data {
            Some(raw) => raw.chunks_exact(4).map(|c| i64::from(i32::from_le_bytes(c.try_into().unwrap()))).collect(),
            None => t.int32_data.iter().map(|v| *v as i64).collect(),
        }),
        _ => None,
    }
}

/// The constant integer tensors of a graph (initializers and Constant nodes).
struct Consts {
    ints: HashMap<String, Vec<i64>>,
}

impl Consts {
    fn build(graph: &Graph) -> Consts {
        let mut ints: HashMap<String, Vec<i64>> = HashMap::new();
        for tensor in &graph.initializers {
            if let Some(values) = tensor_int_values(tensor) {
                ints.insert(tensor.name.clone(), values);
            }
        }
        for node in &graph.nodes {
            if node.op_type != "Constant" {
                continue;
            }
            let Some(attribute) = node.attr("value") else { continue };
            let AttrKind::Tensor(tensor) = &attribute.kind else { continue };
            let Some(values) = tensor_int_values(tensor) else { continue };
            if let Some(out) = node.outputs.first() {
                ints.insert(out.clone(), values);
            }
        }
        Consts { ints }
    }

    fn get(&self, name: &str) -> Option<&Vec<i64>> {
        self.ints.get(name)
    }

    fn insert(&mut self, name: String, values: Vec<i64>) {
        self.ints.insert(name, values);
    }
}

/// Adds the value of a node to the constant map when it is computable.
///
/// ONNX's own inference propagates data ("data_prop"): a node whose inputs
/// are all constants gets a value, and that value lets the next node resolve
/// its shape. Two links matter for the Laya export: 'Shape' of a tensor with
/// a known shape, and 'Concat' of constant tensors - the latter is how the
/// 'Reshape' target shape reaches the node that needs it. Without this the
/// chain of shapes behind the first 'Reshape' stays unknown.
///
/// Only exact integer semantics are implemented, so a computed value is the
/// same number ONNX would compute.
fn propagate_consts(node: &Node, shapes: &HashMap<String, ShapeInfo>, consts: &mut Consts) {
    let Some(out) = node.outputs.first() else { return };
    match node.op_type.as_str() {
        "Shape" => {
            let Some(input) = node.inputs.first() else { return };
            let Some(info) = shapes.get(input) else { return };
            if info.dims.iter().any(|d| !d.is_concrete()) {
                return;
            }
            let dims: Vec<i64> = info
                .dims
                .iter()
                .map(|d| match d {
                    Dim::Value(v) => *v,
                    _ => 0,
                })
                .collect();
            // 'Shape(x)[start:end]' - the same slice the Python fold takes.
            let start = node.attr_int("start").unwrap_or(0).max(0) as usize;
            let end = node.attr_int("end").unwrap_or(0).max(0) as usize;
            let end = if end == 0 { dims.len() } else { end.min(dims.len()) };
            if start >= end {
                return;
            }
            consts.insert(out.clone(), dims[start..end].to_vec());
        }
        "Concat" => {
            let axis = node.attr_int("axis").unwrap_or(0);
            // Concatenating along the first axis only stacks the values when
            // every input is one-dimensional.
            for input in &node.inputs {
                let Some(info) = shapes.get(input) else { return };
                if info.dims.len() != 1 {
                    return;
                }
            }
            // A one-dimensional tensor has a single axis, so -1 names it.
            let axis = if axis < 0 { axis + 1 } else { axis };
            if axis != 0 {
                return;
            }
            let mut values: Vec<i64> = Vec::new();
            for input in &node.inputs {
                let Some(part) = consts.get(input) else { return };
                values.extend(part.iter().copied());
            }
            consts.insert(out.clone(), values);
        }
        "Cast" => {
            let Some(input) = node.inputs.first() else { return };
            let Some(values) = consts.get(input) else { return };
            let values = values.clone();
            consts.insert(out.clone(), values);
        }
        "Gather" => {
            let axis = node.attr_int("axis").unwrap_or(0);
            if axis != 0 || node.inputs.len() < 2 {
                return;
            }
            let Some(data) = consts.get(&node.inputs[0]) else { return };
            let Some(indices) = consts.get(&node.inputs[1]) else { return };
            let mut values: Vec<i64> = Vec::new();
            for index in indices {
                let Some(value) = data.get(*index as usize) else { return };
                values.push(*value);
            }
            consts.insert(out.clone(), values);
        }
        "Add" | "Sub" | "Mul" => {
            if node.inputs.len() < 2 {
                return;
            }
            let Some(left) = consts.get(&node.inputs[0]) else { return };
            let Some(right) = consts.get(&node.inputs[1]) else { return };
            if left.len() != right.len() {
                return;
            }
            let values: Vec<i64> = left
                .iter()
                .zip(right.iter())
                .map(|(a, b)| match node.op_type.as_str() {
                    "Add" => a + b,
                    "Sub" => a - b,
                    _ => a * b,
                })
                .collect();
            consts.insert(out.clone(), values);
        }
        // 'Squeeze' and 'Unsqueeze' only move axes around: the values stay
        // the same, and the *shape* of the tensor is what the next node
        // reads.
        //
        // 'Squeeze' without an 'axes' input is left alone: ONNX (opset 13+)
        // requires the axes, and ONNX's own data propagation does not
        // evaluate such a node either. Evaluating it would resolve a
        // dimension ONNX leaves open - and that is exactly what makes this
        // port fold a 'Shape' node the Python tool keeps at run time.
        "Squeeze" | "Unsqueeze" => {
            if node.op_type == "Squeeze" && node.inputs.len() < 2 {
                return;
            }
            let Some(input) = node.inputs.first() else { return };
            let Some(values) = consts.get(input) else { return };
            let values = values.clone();
            consts.insert(out.clone(), values);
        }
        "Slice" => {
            // Only a one-dimensional constant can be sliced without knowing
            // the layout of the tensor.
            let Some(input) = node.inputs.first() else { return };
            let Some(info) = shapes.get(input) else { return };
            if info.dims.len() != 1 {
                return;
            }
            let Some(values) = consts.get(input) else { return };
            let values = values.clone();
            let first_of = |index: usize| -> Option<i64> {
                node.inputs.get(index).and_then(|i| consts.get(i)).and_then(|v| v.first()).copied()
            };
            let axis = first_of(3).unwrap_or(0);
            if axis != 0 {
                return;
            }
            let total = values.len() as i64;
            let step = first_of(4).unwrap_or(1);
            let raw_start = first_of(1).unwrap_or(0);
            let raw_end = first_of(2).unwrap_or(total);
            let mut result: Vec<i64> = Vec::new();
            if step > 0 {
                let start = slice_bound(raw_start, total);
                let end = slice_bound(raw_end, total);
                let mut i = start;
                while i < end {
                    result.push(values[i as usize]);
                    i += step;
                }
            } else {
                // A negative step walks the axis downwards; the bounds keep
                // numpy's rule of counting from the end of the axis.
                let start = if raw_start < 0 {
                    total.saturating_add(raw_start).max(-1)
                } else {
                    raw_start.min(total - 1)
                };
                let end = if raw_end < 0 {
                    total.saturating_add(raw_end).max(-1)
                } else {
                    raw_end.min(total - 1)
                };
                let mut i = start.min(total - 1);
                let stop = end.max(-1);
                while i > stop {
                    result.push(values[i as usize]);
                    i += step;
                }
            }
            consts.insert(out.clone(), result);
        }
        "Size" => {
            let Some(input) = node.inputs.first() else { return };
            let Some(info) = shapes.get(input) else { return };
            if info.dims.iter().any(|d| !d.is_concrete()) {
                return;
            }
            let mut size: i64 = 1;
            for dim in &info.dims {
                let Dim::Value(value) = dim else { return };
                size *= *value;
            }
            consts.insert(out.clone(), vec![size]);
        }
        "Range" => {
            if node.inputs.len() < 3 {
                return;
            }
            let Some(start) = consts.get(&node.inputs[0]) else { return };
            let Some(limit) = consts.get(&node.inputs[1]) else { return };
            let Some(delta) = consts.get(&node.inputs[2]) else { return };
            let (Some(start), Some(limit), Some(delta)) = (start.first(), limit.first(), delta.first()) else {
                return;
            };
            if *delta == 0 {
                return;
            }
            let mut values: Vec<i64> = Vec::new();
            let mut current = *start;
            while (*delta > 0 && current < *limit) || (*delta < 0 && current > *limit) {
                values.push(current);
                current += *delta;
            }
            consts.insert(out.clone(), values);
        }
        _ => {}
    }
}

/// Merges a declared shape with an inferred one.
///
/// This mirrors ONNX's own merge: the declared dimension wins, but a
/// declared dimension that is not a number is replaced by the inferred one
/// when the inference resolved it.
fn merge_dims(declared: &[Dim], inferred: &[Dim]) -> Vec<Dim> {
    let mut out = declared.to_vec();
    for (index, dim) in inferred.iter().enumerate() {
        if index < out.len() {
            if !out[index].is_concrete() && dim.is_concrete() {
                out[index] = dim.clone();
            }
        }
    }
    out
}

/// Normalizes one `Slice` bound against the length of the axis it cuts.
///
/// ONNX counts the end index as *exclusive* (numpy's rule): a negative
/// bound counts from the end of the axis, and a bound past the end of the
/// axis is clipped to it. `INT64_MAX` therefore means "up to the end of the
/// axis", not "one past the end".
fn slice_bound(bound: i64, total: i64) -> i64 {
    if bound < 0 {
        total.saturating_add(bound).max(0)
    } else {
        bound.min(total)
    }
}

/// The shape ONNX would publish for a tensor.
///
/// ONNX's inference *replaces* a declared shape when the inferred one has a
/// different rank: a declared entry of another rank is a stale hint, and a
/// rank mismatch cannot be merged dimension by dimension. Within one rank
/// the declared dimension wins, unless it is symbolic and the inference
/// resolved it (see "merge_dims").
fn merged_shape(declared: &[Dim], inferred: &[Dim]) -> Vec<Dim> {
    if declared.is_empty() {
        return inferred.to_vec();
    }
    let inferred_concrete = !inferred.is_empty() && inferred.iter().all(|d| d.is_concrete());
    if inferred_concrete && inferred.len() != declared.len() {
        return inferred.to_vec();
    }
    merge_dims(declared, inferred)
}

/// Numpy's broadcasting rule for one dimension.
fn broadcast_dim(a: &Dim, b: &Dim) -> Dim {
    match (a, b) {
        (Dim::Value(x), Dim::Value(y)) if x == y => Dim::Value(*x),
        (Dim::Value(1), other) => other.clone(),
        (other, Dim::Value(1)) => other.clone(),
        // A concrete dimension wins over a symbolic one: that is how ONNX's
        // own inference resolves the broadcast (the symbolic dimension is
        // only a hint, the concrete one is a fact). An *unresolved* dimension
        // is not such a hint: it may well be a different size, so the
        // broadcast stays unresolved.
        (Dim::Value(x), Dim::Param(_)) => Dim::Value(*x),
        (Dim::Param(_), Dim::Value(y)) => Dim::Value(*y),
        (Dim::Param(p), Dim::Param(q)) if p == q => Dim::Param(p.clone()),
        _ => Dim::Unknown,
    }
}

/// Numpy's broadcasting rule for two shapes.
fn broadcast_dims(a: &[Dim], b: &[Dim]) -> Vec<Dim> {
    let rank = a.len().max(b.len());
    let mut out = vec![Dim::Value(1); rank];
    for index in 0..rank {
        let left = if index + a.len() >= rank { a[index + a.len() - rank].clone() } else { Dim::Value(1) };
        let right = if index + b.len() >= rank { b[index + b.len() - rank].clone() } else { Dim::Value(1) };
        out[index] = broadcast_dim(&left, &right);
    }
    out
}

/// Numpy's broadcasting rule for several shapes.
fn broadcast_many(shapes: &[Vec<Dim>]) -> Vec<Dim> {
    let mut out: Vec<Dim> = Vec::new();
    for shape in shapes {
        if shape.is_empty() && out.is_empty() {
            continue;
        }
        out = if out.is_empty() { shape.clone() } else { broadcast_dims(&out, shape) };
    }
    out
}

/// The axes of a reduce-style op: an attribute (opset <= 12) or a constant
/// input (opset >= 13).
fn reduce_axes(node: &Node, consts: &Consts) -> Option<Vec<i64>> {
    if let Some(values) = node.attr_ints("axes") {
        return Some(values);
    }
    if let Some(attribute) = node.attr("axes") {
        if let AttrKind::Ints(values) = &attribute.kind {
            return Some(values.clone());
        }
    }
    if let Some(input) = node.inputs.get(1) {
        if let Some(values) = consts.get(input) {
            return Some(values.clone());
        }
    }
    None
}

/// Infers the output shapes of one node.
fn infer_node_outputs(
    node: &Node,
    shapes: &HashMap<String, ShapeInfo>,
    consts: &mut Consts,
) -> Vec<(String, ShapeInfo)> {
    let mut results: Vec<(String, ShapeInfo)> = Vec::new();
    // A tensor the inference could not resolve keeps an 'unknown' marker
    // dimension: an empty shape would be indistinguishable from a scalar.
    let dims_of = |name: &str| shapes.get(name).map(|s| s.dims.clone()).unwrap_or_else(|| vec![Dim::Unknown]);
    let elem_of = |name: &str| shapes.get(name).map(|s| s.elem_type).unwrap_or(DT_UNDEFINED);
    let push = |results: &mut Vec<(String, ShapeInfo)>, name: &str, elem_type: i64, dims: Vec<Dim>| {
        results.push((name.to_string(), ShapeInfo { elem_type, dims }));
    };
    // Constant propagation first: the value a node computes can be the
    // shape input of the next one.
    propagate_consts(node, shapes, consts);
    let first = node.inputs.first().cloned().unwrap_or_default();
    // When the shape of an input is unknown, the ops that rearrange
    // dimensions (gather, transpose, reshape, ...) must not silently invent
    // a shape: the output stays unknown.
    let first_unknown = shapes
        .get(&first)
        .map(|s| s.dims.iter().any(|d| matches!(d, Dim::Unknown)))
        .unwrap_or(false);

    match node.op_type.as_str() {
        // elementwise with broadcasting
        "Add" | "Sub" | "Mul" | "Div" | "Pow" | "Max" | "Min" | "Sum" | "Mean" => {
            let inputs: Vec<Vec<Dim>> = node.inputs.iter().filter_map(|i| shapes.get(i).map(|s| s.dims.clone())).collect();
            // An input whose shape is unknown makes the whole result
            // unknown: dropping it would silently invent a rank.
            let dims = if inputs.len() != node.inputs.len() { vec![Dim::Unknown] } else { broadcast_many(&inputs) };
            let elem = node.inputs.iter().find_map(|i| shapes.get(i).map(|s| s.elem_type)).unwrap_or(DT_UNDEFINED);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Where" => {
            let inputs: Vec<Vec<Dim>> = node.inputs.iter().filter_map(|i| shapes.get(i).map(|s| s.dims.clone())).collect();
            let dims = if inputs.len() != node.inputs.len() { vec![Dim::Unknown] } else { broadcast_many(&inputs) };
            let elem = node.inputs.iter().skip(1).find_map(|i| shapes.get(i).map(|s| s.elem_type)).unwrap_or(DT_UNDEFINED);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        // boolean outputs
        "Equal" | "Greater" | "Less" | "GreaterOrEqual" | "LessOrEqual" | "And" | "Or" | "Xor" => {
            let inputs: Vec<Vec<Dim>> = node.inputs.iter().filter_map(|i| shapes.get(i).map(|s| s.dims.clone())).collect();
            let dims = if inputs.len() != node.inputs.len() { vec![Dim::Unknown] } else { broadcast_many(&inputs) };
            for out in &node.outputs {
                push(&mut results, out, DT_BOOL, dims.clone());
            }
        }
        // same shape as the first input
        "Neg" | "Abs" | "Erf" | "Log" | "Relu" | "Sqrt" | "Exp" | "Tanh" | "Sin" | "Cos"
        | "Round" | "Floor" | "Ceil" | "Sign" | "Sigmoid" | "Softmax" | "LayerNormalization"
        | "BatchNormalization" | "Resize" | "Pad" | "Trilu" | "Dropout" | "Identity" | "Clip"
        | "Celu" | "Gelu" | "LpNormalization" => {
            let dims = dims_of(&first);
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        // The quantized weights are read as floats again.
        "DequantizeLinear" | "QuantizeLinear" => {
            let dims = dims_of(&first);
            for out in &node.outputs {
                push(&mut results, out, DT_FLOAT, dims.clone());
            }
        }
        "Cast" => {
            let dims = dims_of(&first);
            let elem = node.attr_int("to").unwrap_or(DT_UNDEFINED);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "IsNaN" => {
            let dims = dims_of(&first);
            for out in &node.outputs {
                push(&mut results, out, DT_BOOL, dims.clone());
            }
        }
        "Not" => {
            let dims = dims_of(&first);
            for out in &node.outputs {
                push(&mut results, out, DT_BOOL, dims.clone());
            }
        }
        "Shape" => {
            let rank = shapes.get(&first).map(|s| s.dims.len()).unwrap_or(0) as i64;
            for out in &node.outputs {
                push(&mut results, out, DT_INT64, vec![Dim::Value(rank)]);
            }
        }
        "Size" => {
            for out in &node.outputs {
                push(&mut results, out, DT_INT64, vec![Dim::Value(1)]);
            }
        }
        "Range" => {
            let start = consts.get(node.inputs.get(0).map(|s| s.as_str()).unwrap_or("")).cloned();
            let limit = consts.get(node.inputs.get(1).map(|s| s.as_str()).unwrap_or("")).cloned();
            let delta = consts.get(node.inputs.get(2).map(|s| s.as_str()).unwrap_or("")).cloned();
            let count = match (start, limit, delta) {
                (Some(s), Some(l), Some(d)) if !s.is_empty() && !l.is_empty() && !d.is_empty() && d[0] != 0 => {
                    let span = (l[0] - s[0]) as f64;
                    let step = d[0] as f64;
                    Some(((span / step).ceil()) as i64)
                }
                _ => None,
            };
            let dims = match count {
                Some(n) => vec![Dim::Value(n)],
                None => vec![Dim::Unknown],
            };
            for out in &node.outputs {
                push(&mut results, out, DT_INT64, dims.clone());
            }
        }
        "ReduceMin" | "ReduceMax" | "ReduceSum" | "ReduceMean" | "ReduceProd" | "ReduceL1" | "ReduceL2" => {
            let input_dims = dims_of(&first);
            let rank = input_dims.len() as i64;
            let keepdims = node.attr_int("keepdims").unwrap_or(1);
            let axes = reduce_axes(node, consts);
            let mut dims: Vec<Dim> = Vec::new();
            for index in 0..rank {
                let reduced = match &axes {
                    Some(list) => list.iter().any(|a| *a == index || (*a < 0 && *a + rank == index)),
                    None => true,
                };
                if reduced {
                    if keepdims == 1 {
                        dims.push(Dim::Value(1));
                    }
                } else {
                    dims.push(input_dims[index as usize].clone());
                }
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Gather" => {
            let data = dims_of(&first);
            let indices = dims_of(node.inputs.get(1).map(|s| s.as_str()).unwrap_or(""));
            let axis = node.attr_int("axis").unwrap_or(0);
            let mut dims: Vec<Dim> = Vec::new();
            if axis >= 0 && (axis as usize) < data.len() {
                dims.extend_from_slice(&data[..axis as usize]);
                dims.extend(indices);
                dims.extend_from_slice(&data[axis as usize + 1..]);
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "GatherElements" => {
            let dims = dims_of(&first);
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "GatherND" => {
            let data = dims_of(&first);
            let indices = dims_of(node.inputs.get(1).map(|s| s.as_str()).unwrap_or(""));
            let batch_dims = node.attr_int("batch_dims").unwrap_or(0) as usize;
            // ONNX: the output is the batch of the data, then the shape of the
            // indices without its last dimension, then the dimensions of the
            // data the indices did not consume.
            let mut dims: Vec<Dim> = Vec::new();
            let depth = indices.last().and_then(|d| match d {
                Dim::Value(v) => Some(*v as usize),
                _ => None,
            });
            if let Some(depth) = depth {
                dims.extend_from_slice(&data[..batch_dims.min(data.len())]);
                if indices.len() > 1 {
                    dims.extend_from_slice(&indices[..indices.len() - 1]);
                }
                let tail = batch_dims + depth;
                if tail <= data.len() {
                    dims.extend_from_slice(&data[tail..]);
                }
            } else {
                // Without the depth of the indices the rank of the result is
                // unknown, and an empty shape would look like a scalar.
                dims.push(Dim::Unknown);
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Concat" => {
            let axis = node.attr_int("axis").unwrap_or(0);
            let mut dims: Vec<Dim> = Vec::new();
            let mut axis_index: Option<usize> = None;
            let mut total: i64 = 0;
            let mut total_known = true;
            for input in &node.inputs {
                let input_dims = dims_of(input);
                if input_dims.iter().any(|d| matches!(d, Dim::Unknown)) {
                    // An unresolved input leaves the concatenation
                    // unresolved.
                    total_known = false;
                    dims = vec![Dim::Unknown];
                    break;
                }
                if dims.is_empty() {
                    dims = input_dims.clone();
                }
                if input_dims.len() != dims.len() {
                    total_known = false;
                    continue;
                }
                // A negative axis counts from the end of the rank.
                let rank = dims.len() as i64;
                let axis = if axis < 0 { axis + rank } else { axis };
                if axis < 0 || axis >= rank {
                    total_known = false;
                    continue;
                }
                let index = axis as usize;
                axis_index = Some(index);
                // The concatenated axis is the *sum* of the input axes.
                match input_dims.get(index) {
                    Some(Dim::Value(value)) => {
                        if total_known {
                            total += value;
                        }
                    }
                    // A symbolic dimension cannot be summed.
                    _ => total_known = false,
                }
            }
            if let (Some(index), true) = (axis_index, total_known) {
                dims[index] = Dim::Value(total);
            }
            let elem = node.inputs.iter().find_map(|i| shapes.get(i).map(|s| s.elem_type)).unwrap_or(DT_UNDEFINED);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Split" => {
            let input_dims = dims_of(&first);
            let axis = node.attr_int("axis").unwrap_or(0);
            let count = node.outputs.len().max(1) as i64;
            let mut dims = input_dims.clone();
            if axis >= 0 && (axis as usize) < dims.len() {
                if let Dim::Value(total) = dims[axis as usize] {
                    dims[axis as usize] = Dim::Value(total / count);
                }
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Squeeze" => {
            let input_dims = dims_of(&first);
            let axes = reduce_axes(node, consts);
            let mut dims: Vec<Dim> = Vec::new();
            for (index, dim) in input_dims.iter().enumerate() {
                let squeeze = match &axes {
                    Some(list) => list.iter().any(|a| *a == index as i64 || (*a < 0 && *a + input_dims.len() as i64 == index as i64)),
                    None => matches!(dim, Dim::Value(1)),
                };
                if !squeeze {
                    dims.push(dim.clone());
                }
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Unsqueeze" => {
            let input_dims = dims_of(&first);
            let mut axes = reduce_axes(node, consts).unwrap_or_default();
            axes.sort();
            // Since opset 13 the axes name the dimensions of the *output*:
            // the output has the input's rank plus one dimension per axis,
            // and the axes are the ones that are squeezed in.
            let out_rank = input_dims.len() + axes.len();
            let mut dims: Vec<Dim> = Vec::new();
            let mut next_input = 0usize;
            for index in 0..out_rank {
                let position = index as i64;
                let is_axis = axes.iter().any(|a| {
                    let a = if *a < 0 { *a + out_rank as i64 } else { *a };
                    a == position
                });
                if is_axis {
                    dims.push(Dim::Value(1));
                } else {
                    dims.push(input_dims.get(next_input).cloned().unwrap_or(Dim::Unknown));
                    next_input += 1;
                }
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Transpose" => {
            let input_dims = dims_of(&first);
            let perm = node.attr_ints("perm").unwrap_or_else(|| (0..input_dims.len() as i64).rev().collect());
            let mut dims: Vec<Dim> = Vec::new();
            for index in &perm {
                if *index >= 0 && (*index as usize) < input_dims.len() {
                    dims.push(input_dims[*index as usize].clone());
                }
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Reshape" => {
            let input_dims = dims_of(&first);
            let allowzero = node.attr_int("allowzero").unwrap_or(0);
            let requested = node.inputs.get(1).and_then(|i| consts.get(i).cloned());
            // The result has as many dimensions as the shape tensor has
            // elements, and that is known even when the elements themselves
            // are only computed at run time. Without the requested shape
            // the sizes are unknown; an empty shape would look like a
            // scalar.
            let rank_hint = node.inputs.get(1).and_then(|i| shapes.get(i)).and_then(|info| {
                // The number of elements of the shape tensor, not its rank:
                // a one-dimensional vector of three values reshapes into a
                // three-dimensional tensor.
                let mut count: i64 = 1;
                for dim in &info.dims {
                    match dim {
                        Dim::Value(value) => count *= *value,
                        _ => return None,
                    }
                }
                if count > 0 { Some(count as usize) } else { None }
            });
            let mut dims: Vec<Dim> = match requested {
                Some(_) => Vec::new(),
                None => match rank_hint {
                    Some(rank) => vec![Dim::Unknown; rank],
                    None => vec![Dim::Unknown],
                },
            };
            if let Some(values) = requested {
                let mut unknown_at: Option<usize> = None;
                for value in &values {
                    if *value == 0 && allowzero == 0 {
                        // '0' means 'copy the corresponding input dimension'.
                        let index = dims.len();
                        if index < input_dims.len() {
                            dims.push(input_dims[index].clone());
                            continue;
                        }
                    }
                    if *value < 0 {
                        unknown_at = Some(dims.len());
                        dims.push(Dim::Unknown);
                    } else {
                        dims.push(Dim::Value(*value));
                    }
                }
                if let Some(index) = unknown_at {
                    // ONNX resolves the '-1' from the *whole* input: the
                    // unknown dimension is the number of input elements
                    // divided by the product of the known output dimensions.
                    // The input dimension at the same position plays no
                    // part in that rule.
                    let mut total: i64 = 1;
                    for dim in input_dims.iter() {
                        match dim {
                            Dim::Value(v) => total *= v,
                            _ => total = 0,
                        }
                    }
                    let mut known: i64 = 1;
                    for (position, dim) in dims.iter().enumerate() {
                        if position == index {
                            continue;
                        }
                        if let Dim::Value(v) = dim {
                            known *= v;
                        }
                    }
                    if total > 0 && known > 0 && total % known == 0 {
                        dims[index] = Dim::Value(total / known);
                    }
                }
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Expand" => {
            let input_dims = dims_of(&first);
            let requested = node.inputs.get(1).and_then(|i| consts.get(i).cloned());
            let dims = match requested {
                Some(values) => {
                    let target: Vec<Dim> = values.iter().map(|v| Dim::Value(*v)).collect();
                    broadcast_dims(&input_dims, &target)
                }
                None => vec![Dim::Unknown],
            };
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "Slice" => {
            let input_dims = dims_of(&first);
            let starts = node.inputs.get(1).and_then(|i| consts.get(i).cloned());
            let ends = node.inputs.get(2).and_then(|i| consts.get(i).cloned());
            let axes = node.inputs.get(3).and_then(|i| consts.get(i).cloned());
            let steps = node.inputs.get(4).and_then(|i| consts.get(i).cloned());
            let mut dims = input_dims.clone();
            if let (Some(starts), Some(ends), Some(axes)) = (starts, ends, axes) {
                for (position, axis) in axes.iter().enumerate() {
                    let index = if *axis < 0 { *axis + dims.len() as i64 } else { *axis };
                    if index < 0 || index as usize >= dims.len() {
                        continue;
                    }
                    let step = steps.as_ref().and_then(|s| s.get(position)).copied().unwrap_or(1);
                    let start = starts.get(position).copied().unwrap_or(0);
                    let end = ends.get(position).copied().unwrap_or(0);
                    if let Dim::Value(total) = dims[index as usize] {
                        // ONNX clamps the bounds to the dimension before it
                        // counts the elements: an 'end' of INT64_MAX means
                        // "up to the end of the axis", and the end index is
                        // exclusive.
                        let size = if step > 0 {
                            let start = slice_bound(start, total);
                            let end = slice_bound(end, total);
                            ((end - start + step - 1) / step).max(0)
                        } else {
                            let start = start.max(-1).min(total - 1);
                            let end = end.max(-1).min(total - 1);
                            ((start - end + (-step) - 1) / (-step)).max(0)
                        };
                        dims[index as usize] = Dim::Value(size);
                    }
                }
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "MatMul" => {
            let a = dims_of(&first);
            let b = dims_of(node.inputs.get(1).map(|s| s.as_str()).unwrap_or(""));
            let mut a = a;
            let mut b = b;
            let a_was_1d = a.len() == 1;
            let b_was_1d = b.len() == 1;
            if a_was_1d {
                a.insert(0, Dim::Value(1));
            }
            if b_was_1d {
                b.push(Dim::Value(1));
            }
            let mut dims: Vec<Dim> = Vec::new();
            if a.len() >= 2 && b.len() >= 2 {
                let batch_a = &a[..a.len() - 2];
                let batch_b = &b[..b.len() - 2];
                let batch = broadcast_dims(batch_a, batch_b);
                dims.extend(batch);
                dims.push(a[a.len() - 2].clone());
                dims.push(b[b.len() - 1].clone());
            }
            if a_was_1d {
                dims.remove(0);
            }
            if b_was_1d {
                dims.pop();
            }
            let elem = elem_of(&first);
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "MatMulInteger" => {
            let a = dims_of(&first);
            let b = dims_of(node.inputs.get(1).map(|s| s.as_str()).unwrap_or(""));
            let mut a = a;
            let mut b = b;
            let a_was_1d = a.len() == 1;
            let b_was_1d = b.len() == 1;
            if a_was_1d {
                a.insert(0, Dim::Value(1));
            }
            if b_was_1d {
                b.push(Dim::Value(1));
            }
            // The product keeps the rows of A and takes the columns of B.
            let mut dims: Vec<Dim> = Vec::new();
            if a.len() >= 2 && b.len() >= 2 {
                dims.extend(broadcast_dims(&a[..a.len() - 2], &b[..b.len() - 2]));
                dims.push(a[a.len() - 2].clone());
                dims.push(b[b.len() - 1].clone());
            }
            if a_was_1d {
                dims.remove(0);
            }
            if b_was_1d {
                dims.pop();
            }
            // Two integer tensors multiply into an int32 tensor.
            for out in &node.outputs {
                push(&mut results, out, DT_INT32, dims.clone());
            }
        }
        "TopK" => {
            // The output keeps the input's shape with the 'k' axis replaced by
            // the number of elements that were asked for.
            let mut dims = dims_of(&first);
            let axis = node
                .attr_int("axis")
                .or_else(|| {
                    node.inputs
                        .get(2)
                        .and_then(|i| consts.get(i))
                        .and_then(|v| v.first())
                        .copied()
                })
                .unwrap_or(-1);
            let k = node
                .inputs
                .get(1)
                .and_then(|i| consts.get(i))
                .and_then(|v| v.first())
                .copied();
            let axis = if axis < 0 { axis + dims.len() as i64 } else { axis };
            if axis >= 0 && (axis as usize) < dims.len() {
                if let Some(k) = k {
                    dims[axis as usize] = Dim::Value(k);
                }
            }
            let elem = elem_of(&first);
            for (index, out) in node.outputs.iter().enumerate() {
                let out_elem = if index == 0 { elem } else { DT_INT64 };
                push(&mut results, out, out_elem, dims.clone());
            }
        }
        "Constant" => {
            let mut dims: Vec<Dim> = Vec::new();
            let mut elem = DT_UNDEFINED;
            if let Some(attribute) = node.attr("value") {
                if let AttrKind::Tensor(tensor) = &attribute.kind {
                    dims = tensor.dims.iter().map(|d| Dim::Value(*d)).collect();
                    elem = tensor.data_type;
                }
            }
            for out in &node.outputs {
                push(&mut results, out, elem, dims.clone());
            }
        }
        "DynamicQuantizeLinear" => {
            let dims = dims_of(&first);
            let elem = elem_of(&first);
            if let Some(out) = node.outputs.get(0) {
                push(&mut results, out, DT_UINT8, dims.clone());
            }
            if let Some(out) = node.outputs.get(1) {
                push(&mut results, out, DT_FLOAT, Vec::new());
            }
            if let Some(out) = node.outputs.get(2) {
                push(&mut results, out, DT_UINT8, Vec::new());
            }
            let _ = elem;
        }
        _ => {}
    }
    // Only the ops whose output *rank* depends on the input's rank have to
    // give up here; a full reduction still knows its output is a scalar.
    const RANK_SENSITIVE: [&str; 13] = [
        "Gather", "GatherND", "Concat", "Split", "Squeeze", "Unsqueeze", "Transpose",
        "Reshape", "Slice", "MatMul", "MatMulInteger", "Expand", "TopK",
    ];
    if first_unknown && RANK_SENSITIVE.contains(&node.op_type.as_str()) {
        for (_, info) in results.iter_mut() {
            // The *rank* the op established is a fact; only the sizes are
            // unknown. Collapsing the rank to one dimension would throw
            // that fact away and break every op downstream of it.
            let rank = info.dims.len().max(1);
            info.dims = vec![Dim::Unknown; rank];
        }
    }
    results
}

/// Runs the shape inference over a graph.
///
/// The result maps every tensor the inference resolved to its shape. The
/// declared shapes (graph inputs, graph outputs and value info) win over
/// the inferred ones, except where the declaration is not a number and the
/// inference resolved it - that is ONNX's own merge rule.
fn infer_shapes(graph: &Graph) -> HashMap<String, ShapeInfo> {
    let mut consts = Consts::build(graph);
    let mut shapes: HashMap<String, ShapeInfo> = HashMap::new();
    let mut declared: HashMap<String, ShapeInfo> = HashMap::new();
    for vi in &graph.inputs {
        declared.insert(vi.name.clone(), ShapeInfo { elem_type: vi.elem_type, dims: vi.shape.clone().unwrap_or_default() });
    }
    for vi in &graph.outputs {
        declared.insert(vi.name.clone(), ShapeInfo { elem_type: vi.elem_type, dims: vi.shape.clone().unwrap_or_default() });
    }
    for vi in &graph.value_infos {
        declared.insert(vi.name.clone(), ShapeInfo { elem_type: vi.elem_type, dims: vi.shape.clone().unwrap_or_default() });
    }
    for (name, shape) in &declared {
        shapes.insert(name.clone(), shape.clone());
    }
    for tensor in &graph.initializers {
        shapes.insert(
            tensor.name.clone(),
            ShapeInfo {
                elem_type: tensor.data_type,
                dims: tensor.dims.iter().map(|d| Dim::Value(*d)).collect(),
            },
        );
    }
    for node in &graph.nodes {
        let outputs = infer_node_outputs(node, &shapes, &mut consts);
        for (name, inferred) in outputs {
            let merged = match declared.get(&name) {
                Some(declared_shape) => ShapeInfo {
                    elem_type: inferred.elem_type,
                    dims: merged_shape(&declared_shape.dims, &inferred.dims),
                },
                None => inferred,
            };
            shapes.insert(name, merged);
        }
    }
    shapes
}
// ---------------------------------------------------------------------------
// Laya: four mechanical patches
// ---------------------------------------------------------------------------

/// The ops whose outputs the Python tool constant-folds.
const LAYA_FOLDABLE: [&str; 17] = [
    "Shape", "Range", "Gather", "GatherElements", "Squeeze", "Unsqueeze", "Cast", "Concat",
    "Add", "Sub", "Mul", "Div", "Neg", "Abs", "ConstantOfShape", "Equal", "Where",
];

/// The command-line options of the 'laya' tool.
struct LayaOptions {
    batch: Option<i64>,
    seq: Option<i64>,
    markers: Option<i64>,
    explicit: HashMap<String, i64>,
    fold: bool,
    clip_swap: bool,
    dql_decompose: bool,
    inline: bool,
}

/// Decides which dim_param names become concrete numbers.
///
/// The resolution is *semantic*: it looks at where a dimension sits inside
/// a recognised input tensor, never at the parameter's own name.
fn laya_resolve_dims(model: &Model, opts: &LayaOptions) -> HashMap<String, i64> {
    let mut resolved: HashMap<String, i64> = HashMap::new();
    let seq_like = ["input_ids", "hidden", "attention_mask", "input", "token_ids"];
    let marker_like = ["marker_pos", "marker_mask", "marker_positions", "marker"];
    for vi in &model.graph.inputs {
        let dims = vi.shape.clone().unwrap_or_default();
        for (index, dim) in dims.iter().enumerate() {
            let Dim::Param(param) = dim else { continue };
            if param.is_empty() {
                continue;
            }
            if index == 0 && opts.batch.is_some() {
                resolved.insert(param.clone(), opts.batch.unwrap());
            } else if index == 1 && opts.seq.is_some() && seq_like.contains(&vi.name.as_str()) {
                resolved.insert(param.clone(), opts.seq.unwrap());
            } else if index == 1
                && opts.markers.is_some()
                && marker_like.iter().any(|prefix| vi.name.starts_with(prefix))
            {
                resolved.insert(param.clone(), opts.markers.unwrap());
            }
        }
    }
    for (name, value) in &opts.explicit {
        resolved.insert(name.clone(), *value);
    }
    resolved
}

/// Replaces the symbolic dimensions the mapping knows with numbers.
fn laya_ground_dims(model: &mut Model, mapping: &HashMap<String, i64>) -> usize {
    let mut grounded = 0usize;
    for collection in [&mut model.graph.inputs, &mut model.graph.outputs, &mut model.graph.value_infos] {
        for vi in collection.iter_mut() {
            let Some(dims) = vi.shape.as_mut() else { continue };
            for dim in dims.iter_mut() {
                let Dim::Param(param) = dim else { continue };
                if param.is_empty() {
                    continue;
                }
                if let Some(value) = mapping.get(param) {
                    *dim = Dim::Value(*value);
                    grounded += 1;
                }
            }
        }
    }
    grounded
}

/// Names the inputs whose batch dimension is still symbolic.
fn laya_symbolic_batch(model: &Model) -> Vec<String> {
    let mut bad = Vec::new();
    for vi in &model.graph.inputs {
        let dims = vi.shape.clone().unwrap_or_default();
        if let Some(Dim::Param(param)) = dims.first() {
            if !param.is_empty() {
                bad.push(format!("input:{}:{}", vi.name, param));
            }
        }
    }
    bad
}

/// The shapes the graph declares as fully numeric.
fn laya_known_shapes(graph: &Graph) -> HashMap<String, Vec<i64>> {
    let mut out: HashMap<String, Vec<i64>> = HashMap::new();
    let mut take = |vi: &ValueInfo| {
        let Some(dims) = &vi.shape else { return };
        if dims.is_empty() {
            return;
        }
        let mut concrete = Vec::with_capacity(dims.len());
        for dim in dims {
            match dim {
                Dim::Value(v) => concrete.push(*v),
                _ => return,
            }
        }
        out.insert(vi.name.clone(), concrete);
    };
    for vi in &graph.inputs {
        take(vi);
    }
    for vi in &graph.outputs {
        take(vi);
    }
    for vi in &graph.value_infos {
        take(vi);
    }
    out
}

/// Drops the value info entries that still carry a symbolic dimension.
fn laya_drop_symbolic(graph: &mut Graph) -> usize {
    let before = graph.value_infos.len();
    let mut keep: Vec<ValueInfo> = Vec::new();
    for vi in graph.value_infos.drain(..) {
        let symbolic = match &vi.shape {
            Some(dims) => dims.iter().any(|d| matches!(d, Dim::Param(p) if !p.is_empty())),
            None => false,
        };
        if !symbolic {
            keep.push(vi);
        }
    }
    graph.value_infos = keep;
    before - graph.value_infos.len()
}

/// Merges the inferred shapes into the graph's value info and adds the
/// tensors the inference learned about.
fn laya_rebuild_value_info(graph: &mut Graph, shapes: &HashMap<String, ShapeInfo>) {
    let mut existing: Vec<ValueInfo> = Vec::new();
    for vi in &graph.value_infos {
        let mut vi = vi.clone();
        if let Some(inferred) = shapes.get(&vi.name) {
            vi.shape = Some(match &vi.shape {
                Some(declared) => merged_shape(declared, &inferred.dims),
                None => inferred.dims.clone(),
            });
            vi.elem_type = inferred.elem_type;
        }
        existing.push(vi);
    }
    let known: HashSet<String> = existing.iter().map(|vi| vi.name.clone()).collect();
    // A graph input or output already has its own declaration; ONNX does not
    // repeat it in the value info.
    let declared_elsewhere: HashSet<String> = graph
        .inputs
        .iter()
        .chain(graph.outputs.iter())
        .map(|vi| vi.name.clone())
        .collect();
    let mut added: Vec<ValueInfo> = Vec::new();
    for node in &graph.nodes {
        for out in &node.outputs {
            if out.is_empty() || known.contains(out) || declared_elsewhere.contains(out) {
                continue;
            }
            let Some(inferred) = shapes.get(out) else { continue };
            if inferred.dims.iter().any(|d| matches!(d, Dim::Unknown)) {
                continue;
            }
            added.push(ValueInfo::tensor(out, inferred.elem_type, inferred.dims.clone()));
        }
    }
    graph.value_infos = existing;
    graph.value_infos.extend(added);
}

/// Folds the shape-semantic nodes whose input shape is known.
///
/// This port implements the 'Shape' case of the Python fold. Every other
/// foldable op needs its inputs to be constants; when such a node is found
/// the tool reports it instead of folding it silently.
fn laya_fold(graph: &mut Graph) -> (usize, Vec<String>) {
    let mut folded = 0usize;
    let mut warnings: Vec<String> = Vec::new();
    for _ in 0..16 {
        let shapes = laya_known_shapes(graph);
        let constants: HashSet<String> = graph.initializers.iter().map(|t| t.name.clone()).collect();
        let mut to_fold: Vec<(usize, String, Vec<i64>)> = Vec::new();
        for (index, node) in graph.nodes.iter().enumerate() {
            if !LAYA_FOLDABLE.contains(&node.op_type.as_str()) {
                continue;
            }
            if node.outputs.is_empty() {
                continue;
            }
            if node.op_type == "Shape" {
                if let Some(shape) = shapes.get(&node.inputs[0]) {
                    // The Python fold honours the node's 'start' and 'end'
                    // attributes: 'Shape(x)[1:]' is a slice of the shape.
                    let start = node.attr_int("start").unwrap_or(0).max(0) as usize;
                    let end = node.attr_int("end").unwrap_or(0).max(0) as usize;
                    let end = if end == 0 { shape.len() } else { end.min(shape.len()) };
                    if start < end {
                        to_fold.push((index, node.outputs[0].clone(), shape[start..end].to_vec()));
                    }
                }
            } else if !node.inputs.is_empty() && node.inputs.iter().all(|i| constants.contains(i)) {
                warnings.push(format!(
                    "node {} ({}) has only constant inputs; this port does not fold it",
                    node.name, node.op_type
                ));
            }
        }
        if to_fold.is_empty() {
            break;
        }
        for (index, out_name, shape) in to_fold {
            let node = &mut graph.nodes[index];
            node.inputs.clear();
            node.attributes.clear();
            node.outputs.clear();
            node.outputs.push(out_name.clone());
            node.op_type = "Constant".to_string();
            node.domain = String::new();
            node.attributes.push(Attribute::tensor("value", Tensor::i64_vec("", &shape)));
            folded += 1;
        }
    }
    (folded, warnings)
}

/// Replaces every 'Clip' with an 'Identity'.
fn laya_swap_clip(graph: &mut Graph) -> usize {
    let mut count = 0usize;
    for node in graph.nodes.iter_mut() {
        if node.op_type != "Clip" {
            continue;
        }
        node.attributes.clear();
        let keep = node.inputs.first().cloned().unwrap_or_default();
        node.inputs.clear();
        node.inputs.push(keep);
        node.op_type = "Identity".to_string();
        node.domain = String::new();
        count += 1;
    }
    count
}
/// Rewrites every 'DynamicQuantizeLinear' into 'Round'-based primitives.
///
/// The formula reproduced is onnxruntime's:
///
///     lo    = min(min(x), 0)
///     hi    = max(max(x), 0)
///     scale = (hi - lo) / 255, or 1 when that is 0
///     zp    = saturate_uint8(round(-lo / scale))
///     y     = saturate_uint8(round(x / scale) + zp)
///
/// The '+ zp' sits outside the rounding, and every rounding is half-to-even
/// (which is what ONNX's 'Round' does).
/// Rewrites every 'DynamicQuantizeLinear' into 'Round'-based primitives.
///
/// The implementation lives in the shared module so that the verifier
/// ('examples/verify_laya_dql.rs') exercises exactly the code the prep tool
/// ships, the way the Python verifier imports 'prep-laya-onnx.py'.
fn laya_decompose_dql(graph: &mut Graph) -> usize {
    decompose_dynamic_quantize_linear(graph)
}

/// Writes the model, moving the big weights into an external sidecar.
fn laya_save(model: &Model, path: &Path, inline: bool) -> Result<(), String> {
    if inline {
        return model.save(path);
    }
    let mut copy = model.clone();
    let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("model.onnx");
    let sidecar_name = format!("{}.data", file_name);
    let mut blob: Vec<u8> = Vec::new();
    for tensor in copy.graph.initializers.iter_mut() {
        let Some(raw) = tensor.raw_data.clone() else { continue };
        // ONNX's own writer moves a tensor out when its payload is bigger
        // than the threshold (it counts the python bytes object's overhead).
        if raw.len() + 33 <= 1024 {
            continue;
        }
        let offset = blob.len();
        blob.extend_from_slice(&raw);
        tensor.raw_data = None;
        tensor.data_location = DATA_LOCATION_EXTERNAL;
        tensor.external_data = vec![
            ("location".to_string(), sidecar_name.clone()),
            ("offset".to_string(), offset.to_string()),
            ("length".to_string(), raw.len().to_string()),
        ];
    }
    let sidecar = path.with_file_name(&sidecar_name);
    std::fs::write(&sidecar, &blob).map_err(|e| format!("cannot write {}: {}", sidecar.display(), e))?;
    copy.save(path)
}

/// The 'laya' sub-command.
fn cmd_laya(args: &[String]) -> i32 {
    let mut opts = LayaOptions {
        batch: Some(1),
        seq: None,
        markers: None,
        explicit: HashMap::new(),
        fold: true,
        clip_swap: true,
        dql_decompose: true,
        inline: false,
    };
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--batch" => {
                i += 1;
                opts.batch = args.get(i).and_then(|v| v.parse().ok());
            }
            "--seq" => {
                i += 1;
                opts.seq = args.get(i).and_then(|v| v.parse().ok());
            }
            "--markers" => {
                i += 1;
                opts.markers = args.get(i).and_then(|v| v.parse().ok());
            }
            "--set" => {
                i += 1;
                if let Some(item) = args.get(i) {
                    if let Some((name, value)) = item.split_once('=') {
                        if let Ok(value) = value.parse::<i64>() {
                            opts.explicit.insert(name.to_string(), value);
                        }
                    }
                }
            }
            "--no-fold" => opts.fold = false,
            "--no-clip-swap" => opts.clip_swap = false,
            "--no-dql-decompose" => opts.dql_decompose = false,
            "--inline-data" => opts.inline = true,
            other => positional.push(other.to_string()),
        }
        i += 1;
    }
    if positional.len() != 2 {
        usage();
    }
    let src = PathBuf::from(&positional[0]);
    let dst = PathBuf::from(&positional[1]);
    let mut model = match Model::load(&src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("[prep-laya] {}", e);
            return 2;
        }
    };

    let mapping = laya_resolve_dims(&model, &opts);
    println!("[prep-laya] dim resolution: {} dim_param(s) -> {:?}", mapping.len(), mapping);
    let grounded = laya_ground_dims(&mut model, &mapping);
    println!("[prep-laya] grounded {} symbolic dim(s)", grounded);

    // Step 2: infer the shapes, then drop the value info that is still
    // symbolic (tract re-infers those facts itself).
    let shapes = infer_shapes(&model.graph);
    laya_rebuild_value_info(&mut model.graph, &shapes);
    let mut dropped = laya_drop_symbolic(&mut model.graph);

    let leftover = laya_symbolic_batch(&model);
    if !leftover.is_empty() {
        eprintln!(
            "[prep-laya] error: batch dimension still symbolic: {:?}\n       act_head hardcodes batch=1, so tract cannot unify it. Pass --batch N.",
            leftover
        );
        return 4;
    }

    let mut folded = 0usize;
    if opts.fold {
        let (count, warnings) = laya_fold(&mut model.graph);
        folded = count;
        println!("[prep-laya] constant-folded {} shape-semantic node(s)", folded);
        for warning in warnings {
            eprintln!("[prep-laya] warning: {}", warning);
        }
    }

    let mut clip_swapped = 0usize;
    if opts.clip_swap {
        clip_swapped = laya_swap_clip(&mut model.graph);
        println!("[prep-laya] replaced {} Clip node(s) with Identity", clip_swapped);
    }

    let mut dql = 0usize;
    if opts.dql_decompose {
        dql = laya_decompose_dql(&mut model.graph);
        println!("[prep-laya] decomposed {} DynamicQuantizeLinear node(s)", dql);
    }

    // The second inference pass: the new nodes need shapes of their own.
    let shapes = infer_shapes(&model.graph);
    laya_rebuild_value_info(&mut model.graph, &shapes);
    dropped += laya_drop_symbolic(&mut model.graph);

    if let Err(e) = laya_save(&model, &dst, opts.inline) {
        eprintln!("[prep-laya] {}", e);
        return 2;
    }
    println!(
        "[prep-laya] {}: grounded={} dropped_vi={} folded={} clip_swapped={} dql_decomposed={}",
        dst.display(),
        grounded,
        dropped,
        folded,
        clip_swapped,
        dql
    );
    0
}