//! Rust-side golden producer for the Laya decision family.
//!
//! The committed fixture ('tests/fixtures/laya_decision_golden.json') was
//! produced by 'scripts/gen-laya-golden.py': it runs the Laya ONNX graph under
//! onnxruntime and records the raw 'logits' / 'act_logits' plus the host-side
//! temperature calibration reference. This program produces the same fixture
//! **from Rust**, through the 'ort' binding (onnxruntime's official Rust
//! binding, 'load-dynamic'), so the golden vectors no longer depend on a
//! Python + onnxruntime + numpy toolchain.
//!
//! # What it has to reproduce, and why it is not just "run the graph"
//!
//! 1. **The exact-integer 'MatMulInteger' decomposition.** onnxruntime's CPU
//!    'MatMulInteger' kernel does not compute the integer product it is
//!    defined to compute (measured 5-25% relative error against exact int64
//!    arithmetic for reduction lengths 8..16384). tract's 'MatMulInteger' IS
//!    exact, so recording onnxruntime's raw output would bake that arithmetic
//!    error into the golden vector. The Python generator therefore rewrites
//!    every 'MatMulInteger' into an explicit 'Cast'/'Sub'/'MatMul' integer
//!    decomposition **in memory**, reusing the original output node name and
//!    the INT32 dtype so no downstream consumer changes. This program performs
//!    the same rewrite, on the ONNX protobuf, in Rust.
//!
//! 2. **The same pseudo-random inputs.** The fixture's inputs are drawn from
//!    'numpy.random.default_rng(20260924)'. Reproducing them bit-exactly
//!    means reproducing numpy's 'SeedSequence' + 'PCG64' (XSL-RR 128/64), its
//!    Lemire bounded-integer rejection sampler, its Fisher-Yates 'shuffle'
//!    and its ziggurat standard normal. That is what the 'nprng' module is: a
//!    numpy-exact reimplementation, validated against numpy itself.
//!
//! # Graph rewrite
//!
//! The ONNX protobuf is edited with a hand-rolled reader/writer for the
//! 'ModelProto' subset that matters ('GraphProto.node', 'GraphProto.initializer',
//! 'NodeProto', 'TensorProto'). No protobuf crate is needed, and no new
//! dependency is added.
//!
//! # Usage
//!
//! cargo run --release --example laya_ref_logits -- <out.json> [model.onnx] [options]
//!
//! * --model PATH - the ONNX graph (default: 'LAYA_MODEL_PATH', else
//!   '<crate>/target/laya-ref/full_int8.onnx').
//! * --compare PATH - compare the produced numbers against an existing
//!   fixture (the committed anchor) and print the max absolute difference
//!   plus the 'tests/decision_parity.rs' tolerance verdict.
//! * --ort-dylib PATH - the 'onnxruntime.dll' to load (default: the
//!   'ORT_DYLIB_PATH' environment variable, else 'onnxruntime.dll' on PATH).
//! * --seed/--seq/--markers/--cases/--tolerance/--vocab-size - the same
//!   knobs the Python generator has, with the same defaults.
//! * --raw-gemm - skip the integer decomposition (diagnostic only; the
//!   result will NOT match tract).
//!
//! Exit codes: 0 success (and, with --compare, within tolerance), 1
//! outside tolerance, 2 bad arguments / I/O failure.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::Serialize;

// ---------------------------------------------------------------------------
// Minimal protobuf reader / writer (the ONNX ModelProto subset)
// ---------------------------------------------------------------------------

/// Protobuf wire types we care about. ONNX uses varint (0), 64-bit (1),
/// length-delimited (2) and 32-bit (5); groups (3/4) are deprecated and never
/// appear in an ONNX file.
mod pb {
    /// One decoded protobuf field.
    pub enum Field<'a> {
        Varint(u64),
        Fixed64(u64),
        Fixed32(u32),
        Bytes(&'a [u8]),
    }

    /// Decodes every field of a protobuf message.
    pub fn fields(buf: &[u8]) -> Vec<(u32, Field<'_>)> {
        let mut out = Vec::new();
        let mut i = 0usize;
        while i < buf.len() {
            let Some((key, next)) = read_varint(buf, i) else { break };
            i = next;
            let field = (key >> 3) as u32;
            match key & 7 {
                0 => {
                    let Some((v, next)) = read_varint(buf, i) else { break };
                    i = next;
                    out.push((field, Field::Varint(v)));
                }
                1 => {
                    if i + 8 > buf.len() { break }
                    let v = u64::from_le_bytes(buf[i..i + 8].try_into().unwrap());
                    i += 8;
                    out.push((field, Field::Fixed64(v)));
                }
                2 => {
                    let Some((len, next)) = read_varint(buf, i) else { break };
                    i = next;
                    let end = i.saturating_add(len as usize);
                    if end > buf.len() { break }
                    out.push((field, Field::Bytes(&buf[i..end])));
                    i = end;
                }
                5 => {
                    if i + 4 > buf.len() { break }
                    let v = u32::from_le_bytes(buf[i..i + 4].try_into().unwrap());
                    i += 4;
                    out.push((field, Field::Fixed32(v)));
                }
                _ => break,
            }
        }
        out
    }

    /// Reads a base-128 varint, returning the value and the offset after it.
    pub fn read_varint(buf: &[u8], mut pos: usize) -> Option<(u64, usize)> {
        let mut value = 0u64;
        let mut shift = 0u32;
        loop {
            let byte = *buf.get(pos)?;
            pos += 1;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some((value, pos));
            }
            shift += 7;
            if shift >= 64 {
                return None;
            }
        }
    }

    /// Appends a varint.
    pub fn put_varint(out: &mut Vec<u8>, mut value: u64) {
        loop {
            let byte = (value & 0x7f) as u8;
            value >>= 7;
            if value == 0 {
                out.push(byte);
                return;
            }
            out.push(byte | 0x80);
        }
    }

    /// Appends a field tag.
    pub fn put_tag(out: &mut Vec<u8>, field: u32, wire: u8) {
        put_varint(out, (u64::from(field) << 3) | u64::from(wire));
    }

    /// Appends a length-delimited field.
    pub fn put_bytes(out: &mut Vec<u8>, field: u32, data: &[u8]) {
        put_tag(out, field, 2);
        put_varint(out, data.len() as u64);
        out.extend_from_slice(data);
    }

    /// Appends a length-delimited string field.
    pub fn put_str(out: &mut Vec<u8>, field: u32, value: &str) {
        put_bytes(out, field, value.as_bytes());
    }

    /// Appends a varint field.
    pub fn put_varint_field(out: &mut Vec<u8>, field: u32, value: u64) {
        put_tag(out, field, 0);
        put_varint(out, value);
    }
}

/// ONNX TensorProto.DataType values used here.
const ONNX_INT32: i64 = 6;
const ONNX_INT64: i64 = 7;

/// ONNX AttributeProto.AttributeType value for a plain integer attribute.
const ATTR_INT: u64 = 2;

/// The parsed pieces of an ONNX NodeProto.
struct OnnxNode {
    op_type: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
}

/// Parses the fields of a NodeProto.
fn parse_node(buf: &[u8]) -> OnnxNode {
    let mut node = OnnxNode { op_type: String::new(), inputs: Vec::new(), outputs: Vec::new() };
    for (field, value) in pb::fields(buf) {
        match (field, value) {
            (1, pb::Field::Bytes(b)) => node.inputs.push(String::from_utf8_lossy(b).into_owned()),
            (2, pb::Field::Bytes(b)) => node.outputs.push(String::from_utf8_lossy(b).into_owned()),
            (4, pb::Field::Bytes(b)) => node.op_type = String::from_utf8_lossy(b).into_owned(),
            _ => {}
        }
    }
    node
}

/// Parses (name, data_type) out of a TensorProto.
fn parse_tensor_meta(buf: &[u8]) -> (String, i64) {
    let mut name = String::new();
    let mut data_type = 0i64;
    for (field, value) in pb::fields(buf) {
        match (field, value) {
            (2, pb::Field::Varint(v)) => data_type = v as i64,
            (8, pb::Field::Bytes(b)) => name = String::from_utf8_lossy(b).into_owned(),
            _ => {}
        }
    }
    (name, data_type)
}

/// Parses the element type out of a ValueInfoProto (graph input fallback).
fn parse_value_info_dtype(buf: &[u8]) -> Option<i64> {
    for (field, value) in pb::fields(buf) {
        if let (2, pb::Field::Bytes(type_proto)) = (field, value) {
            for (f2, v2) in pb::fields(type_proto) {
                if let (1, pb::Field::Bytes(tensor_type)) = (f2, v2) {
                    for (f3, v3) in pb::fields(tensor_type) {
                        if let (1, pb::Field::Varint(elem)) = (f3, v3) {
                            return Some(elem as i64);
                        }
                    }
                }
            }
        }
    }
    None
}

/// Builds a NodeProto.
fn build_node(op_type: &str, inputs: &[String], outputs: &[String], attrs: &[(&str, i64)]) -> Vec<u8> {
    let mut out = Vec::new();
    for input in inputs {
        pb::put_str(&mut out, 1, input);
    }
    for output in outputs {
        pb::put_str(&mut out, 2, output);
    }
    pb::put_str(&mut out, 4, op_type);
    for (name, value) in attrs {
        let mut attr = Vec::new();
        pb::put_str(&mut attr, 1, name);
        pb::put_varint_field(&mut attr, 3, *value as u64);
        pb::put_varint_field(&mut attr, 20, ATTR_INT);
        pb::put_bytes(&mut out, 5, &attr);
    }
    out
}

/// Builds a scalar zero TensorProto of the given element type.
fn build_zero_initializer(name: &str, data_type: i64) -> Vec<u8> {
    let mut out = Vec::new();
    pb::put_varint_field(&mut out, 2, data_type as u64);
    pb::put_str(&mut out, 8, name);
    let raw = if data_type == ONNX_INT32 { vec![0u8; 4] } else { vec![0u8; 8] };
    pb::put_bytes(&mut out, 9, &raw);
    out
}

/// Copies one decoded field verbatim into an output buffer.
fn copy_field(out: &mut Vec<u8>, field: u32, value: &pb::Field<'_>) {
    match value {
        pb::Field::Varint(v) => pb::put_varint_field(out, field, *v),
        pb::Field::Bytes(b) => pb::put_bytes(out, field, b),
        pb::Field::Fixed64(v) => {
            pb::put_tag(out, field, 1);
            out.extend_from_slice(&v.to_le_bytes());
        }
        pb::Field::Fixed32(v) => {
            pb::put_tag(out, field, 5);
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

/// Generates a graph-unique tensor name, mirroring the Python generator's
/// fresh(): 'exact_<stem>_<n>', skipping names already in the graph.
fn fresh_name(base: &str, counter: &mut u32, names: &mut HashSet<String>) -> String {
    *counter += 1;
    let stem: String = base
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    let stem = if stem.is_empty() { "mmi".to_string() } else { stem };
    loop {
        let candidate = format!("exact_{stem}_{}", *counter);
        if !names.contains(&candidate) {
            names.insert(candidate.clone());
            return candidate;
        }
        *counter += 1;
    }
}

/// The lazy zero-point initializers the decomposition may need.
#[derive(Default)]
struct ZeroBank {
    int32: Option<String>,
    int64: Option<String>,
}

impl ZeroBank {
    /// Returns the name of a scalar zero initializer of the type implied by
    /// data_type (INT32 keeps INT32, everything else becomes INT64), creating
    /// it on first use.
    fn get(
        &mut self,
        data_type: i64,
        names: &mut HashSet<String>,
        counter: &mut u32,
        new_initializers: &mut Vec<Vec<u8>>,
    ) -> String {
        if data_type == ONNX_INT32 {
            if let Some(name) = &self.int32 {
                return name.clone();
            }
            let name = fresh_name("zero_i32", counter, names);
            new_initializers.push(build_zero_initializer(&name, ONNX_INT32));
            self.int32 = Some(name.clone());
            name
        } else {
            if let Some(name) = &self.int64 {
                return name.clone();
            }
            let name = fresh_name("zero_i64", counter, names);
            new_initializers.push(build_zero_initializer(&name, ONNX_INT64));
            self.int64 = Some(name.clone());
            name
        }
    }
}

/// Rewrites every MatMulInteger in the model into the exact integer
/// decomposition, in protobuf space.
///
/// MatMulInteger(A, B, a_zp, b_zp) -> int32 becomes
///
///     D  = Sub(Cast(A, int32),  Cast(a_zp, int32))
///     Bc = Sub(Cast(B, int32),  Cast(b_zp, int32))
///     OUT = MatMul(D, Bc)                       -> int32
///
/// The output node name and the INT32 dtype are preserved, so every
/// downstream consumer sees the same tensor it saw before.
fn rewrite_exact_integer_gemm(model: &[u8]) -> Result<(Vec<u8>, usize), String> {
    let model_fields = pb::fields(model);
    let Some(graph) = model_fields.iter().find_map(|(field, value)| match (field, value) {
        (7, pb::Field::Bytes(b)) => Some(*b),
        _ => None,
    }) else {
        return Err("the ONNX file has no graph (ModelProto.graph)".to_string());
    };

    let graph_fields = pb::fields(graph);

    // Element types of the constant weights and of the graph inputs.
    let mut initializer_types: HashMap<String, i64> = HashMap::new();
    let mut input_types: HashMap<String, i64> = HashMap::new();
    for (field, value) in &graph_fields {
        match (field, value) {
            (5, pb::Field::Bytes(b)) => {
                let (name, data_type) = parse_tensor_meta(b);
                initializer_types.insert(name, data_type);
            }
            (11, pb::Field::Bytes(b)) => {
                let mut name = String::new();
                for (f2, v2) in pb::fields(b) {
                    if let (1, pb::Field::Bytes(s)) = (f2, v2) {
                        name = String::from_utf8_lossy(s).into_owned();
                    }
                }
                if let Some(data_type) = parse_value_info_dtype(b) {
                    input_types.insert(name, data_type);
                }
            }
            _ => {}
        }
    }

    // Every tensor name already live in the graph, so the names we mint for
    // the decomposition cannot collide with one.
    let mut names: HashSet<String> = HashSet::new();
    names.extend(initializer_types.keys().cloned());
    names.extend(input_types.keys().cloned());
    for (field, value) in &graph_fields {
        match (field, value) {
            (12, pb::Field::Bytes(b)) => {
                for (f2, v2) in pb::fields(b) {
                    if let (1, pb::Field::Bytes(s)) = (f2, v2) {
                        names.insert(String::from_utf8_lossy(s).into_owned());
                    }
                }
            }
            (1, pb::Field::Bytes(b)) => {
                let node = parse_node(b);
                names.extend(node.inputs.iter().cloned());
                names.extend(node.outputs.iter().cloned());
            }
            _ => {}
        }
    }

    let mut new_graph: Vec<u8> = Vec::with_capacity(graph.len() + 8192);
    let mut new_initializers: Vec<Vec<u8>> = Vec::new();
    let mut zeros = ZeroBank::default();
    let mut counter = 0u32;
    let mut rewritten = 0usize;

    for (field, value) in &graph_fields {
        let pb::Field::Bytes(node_bytes) = value else {
            copy_field(&mut new_graph, *field, value);
            continue;
        };
        if *field != 1 {
            // Initializers, inputs, outputs, value_info: copied verbatim.
            copy_field(&mut new_graph, *field, value);
            continue;
        }
        let node = parse_node(node_bytes);
        if node.op_type != "MatMulInteger" {
            pb::put_bytes(&mut new_graph, 1, node_bytes);
            continue;
        }
        if node.inputs.len() < 2 {
            return Err(format!("MatMulInteger node with {} input(s)", node.inputs.len()));
        }
        if node.outputs.len() != 1 {
            return Err(format!(
                "MatMulInteger node has {} outputs, expected exactly 1",
                node.outputs.len()
            ));
        }

        let a = node.inputs[0].clone();
        let b = node.inputs[1].clone();
        let a_zero_point = node.inputs.get(2).cloned().unwrap_or_default();
        let b_zero_point = node.inputs.get(3).cloned().unwrap_or_default();
        let out = node.outputs[0].clone();

        let a32 = fresh_name("a", &mut counter, &mut names);
        let za32 = fresh_name("za", &mut counter, &mut names);
        let d32 = fresh_name("d", &mut counter, &mut names);
        let b32 = fresh_name("b", &mut counter, &mut names);
        let zb32 = fresh_name("zb", &mut counter, &mut names);
        let bc32 = fresh_name("bc", &mut counter, &mut names);

        // A missing zero point means zero; its element type follows the
        // tensor it would have zeroed.
        let dtype_of = |name: &str| -> Result<i64, String> {
            if let Some(t) = initializer_types.get(name) {
                return Ok(*t);
            }
            if let Some(t) = input_types.get(name) {
                return Ok(*t);
            }
            Err(format!(
                "cannot determine the element type of {name:?}; only constant weights and graph inputs are supported"
            ))
        };
        let a_zp = if a_zero_point.is_empty() {
            let dtype = dtype_of(&a)?;
            zeros.get(dtype, &mut names, &mut counter, &mut new_initializers)
        } else {
            a_zero_point
        };
        let b_zp = if b_zero_point.is_empty() {
            let dtype = dtype_of(&b)?;
            zeros.get(dtype, &mut names, &mut counter, &mut new_initializers)
        } else {
            b_zero_point
        };

        let cast_to_int32 = [("to", ONNX_INT32)];
        let replacement = [
            build_node("Cast", &[a.clone()], &[a32.clone()], &cast_to_int32),
            build_node("Cast", &[a_zp.clone()], &[za32.clone()], &cast_to_int32),
            build_node("Sub", &[a32.clone(), za32.clone()], &[d32.clone()], &[]),
            build_node("Cast", &[b.clone()], &[b32.clone()], &cast_to_int32),
            build_node("Cast", &[b_zp.clone()], &[zb32.clone()], &cast_to_int32),
            build_node("Sub", &[b32.clone(), zb32.clone()], &[bc32.clone()], &[]),
            build_node("MatMul", &[d32.clone(), bc32.clone()], &[out.clone()], &[]),
        ];
        for node_bytes in replacement {
            pb::put_bytes(&mut new_graph, 1, &node_bytes);
        }
        rewritten += 1;
    }

    for initializer in &new_initializers {
        pb::put_bytes(&mut new_graph, 5, initializer);
    }

    let mut new_model: Vec<u8> = Vec::with_capacity(model.len() + 8192);
    for (field, value) in &model_fields {
        if *field == 7 {
            pb::put_bytes(&mut new_model, 7, &new_graph);
        } else {
            copy_field(&mut new_model, *field, value);
        }
    }
    Ok((new_model, rewritten))
}

// ---------------------------------------------------------------------------
// numpy-exact pseudo-random numbers
// ---------------------------------------------------------------------------

/// A numpy-exact reimplementation of the parts of numpy's random stack the
/// golden generator depends on: 'SeedSequence' + 'PCG64' (XSL-RR 128/64), the
/// Lemire bounded-integer sampler, the Fisher-Yates 'shuffle' and the ziggurat
/// standard normal.
///
/// Every routine here was validated bit-for-bit against numpy 2.3.1 itself:
/// the seeded PCG64 state and its raw uint64 stream, 'permutation',
/// 'integers' and 'standard_normal' all reproduce numpy's output exactly.
mod nprng {
    use std::sync::OnceLock;

    const INIT_A: u32 = 0x43b0_d7e5;
    const MULT_A: u32 = 0x931e_8875;
    const INIT_B: u32 = 0x8b51_f9dd;
    const MULT_B: u32 = 0x58f3_8ded;
    const MIX_MULT_L: u32 = 0xca01_f9dd;
    const MIX_MULT_R: u32 = 0x4973_f715;
    const XSHIFT: u32 = 16;

    const PCG_MULT_HI: u64 = 2_549_297_995_355_413_924;
    const PCG_MULT_LO: u64 = 4_865_540_595_714_422_341;

    /// 2^52: the mantissa bound the ziggurat draws from.
    const T: f64 = 4_503_599_627_370_496.0;

    /// numpy's ziggurat radius (ziggurat_nor_r).
    const NOR_R: f64 = 3.654_152_885_361_009;
    /// 1 / NOR_R (ziggurat_nor_inv_r).
    const NOR_INV_R: f64 = 0.273_661_237_329_758_3;

    /// The strip widths of numpy's 256-level ziggurat (wi_double). The other
    /// two tables are derived from it: ki_double is the integer threshold per
    /// strip and fi_double the tail area per strip.
    const WI: [f64; 256] = [
        8.68362706080130616677e-16, 4.77933017572773682428e-17, 6.35435241740526230246e-17, 7.45487048124769627714e-17,
        8.32936681579309972857e-17, 9.06806040505948228243e-17, 9.71486007656776183958e-17, 1.02947503142410192108e-16,
        1.08234302884476839838e-16, 1.13114701961090307945e-16, 1.17663594570229211411e-16, 1.21936172787143633280e-16,
        1.25974399146370927864e-16, 1.29810998862640315416e-16, 1.33472037368241227547e-16, 1.36978648425712032797e-16,
        1.40348230012423820659e-16, 1.43595294520569430270e-16, 1.46732087423644219083e-16, 1.49769046683910367425e-16,
        1.52715150035961979750e-16, 1.55578181694607639484e-16, 1.58364940092908853989e-16, 1.61081401752749279325e-16,
        1.63732852039698532012e-16, 1.66323990584208352778e-16, 1.68859017086765964015e-16, 1.71341701765596607184e-16,
        1.73775443658648593310e-16, 1.76163319230009959832e-16, 1.78508123169767272927e-16, 1.80812402857991522674e-16,
        1.83078487648267501776e-16, 1.85308513886180189386e-16, 1.87504446393738816849e-16, 1.89668097007747596212e-16,
        1.91801140648386198029e-16, 1.93905129306251037069e-16, 1.95981504266288244037e-16, 1.98031606831281739736e-16,
        2.00056687762733300198e-16, 2.02057915620716538808e-16, 2.04036384154802118313e-16, 2.05993118874037063144e-16,
        2.07929082904140197311e-16, 2.09845182223703516690e-16, 2.11742270357603418769e-16, 2.13621152594498681022e-16,
        2.15482589785814580926e-16, 2.17327301775643674990e-16, 2.19155970504272708519e-16, 2.20969242822353175995e-16,
        2.22767733047895534948e-16, 2.24552025294143552381e-16, 2.26322675592856786566e-16, 2.28080213834501706782e-16,
        2.29825145544246839061e-16, 2.31557953510408037008e-16, 2.33279099280043561128e-16, 2.34989024534709550938e-16,
        2.36688152357916037468e-16, 2.38376888404542434981e-16, 2.40055621981350627349e-16, 2.41724727046750252175e-16,
        2.43384563137110286400e-16, 2.45035476226149539878e-16, 2.46677799523270498158e-16, 2.48311854216108767769e-16,
        2.49937950162045242375e-16, 2.51556386532965786439e-16, 2.53167452417135826983e-16, 2.54771427381694417303e-16,
        2.56368581998939683749e-16, 2.57959178339286723500e-16, 2.59543470433517070146e-16, 2.61121704706701939097e-16,
        2.62694120385972564623e-16, 2.64260949884118951286e-16, 2.65822419160830680292e-16, 2.67378748063236329361e-16,
        2.68930150647261591777e-16, 2.70476835481199518794e-16, 2.72019005932773206655e-16, 2.73556860440867908686e-16,
        2.75090592773016664571e-16, 2.76620392269639032183e-16, 2.78146444075954410103e-16, 2.79668929362423005309e-16,
        2.81188025534502074329e-16, 2.82703906432447923059e-16, 2.84216742521840606520e-16, 2.85726701075460149289e-16,
        2.87233946347097994381e-16, 2.88738639737848191815e-16, 2.90240939955384233230e-16, 2.91741003166694553259e-16,
        2.93238983144718163965e-16, 2.94735031409293489611e-16, 2.96229297362806647792e-16, 2.97721928420902891115e-16,
        2.99213070138601307081e-16, 3.00702866332133102993e-16, 3.02191459196806151971e-16, 3.03678989421180184427e-16,
        3.05165596297821922381e-16, 3.06651417830895451744e-16, 3.08136590840829717032e-16, 3.09621251066292253306e-16,
        3.11105533263689296831e-16, 3.12589571304399892784e-16, 3.14073498269944617203e-16, 3.15557446545280064031e-16,
        3.17041547910402852545e-16, 3.18525933630440648871e-16, 3.20010734544401137886e-16, 3.21496081152744704901e-16,
        3.22982103703941557538e-16, 3.24468932280169778077e-16, 3.25956696882307838340e-16, 3.27445527514370671802e-16,
        3.28935554267536967851e-16, 3.30426907403912838589e-16, 3.31919717440175233652e-16, 3.33414115231237245918e-16,
        3.34910232054077845412e-16, 3.36408199691876507948e-16, 3.37908150518594979994e-16, 3.39410217584148914282e-16,
        3.40914534700312603713e-16, 3.42421236527501816058e-16, 3.43930458662583133920e-16, 3.45442337727858401604e-16,
        3.46957011461378353333e-16, 3.48474618808741370700e-16, 3.49995300016538099813e-16, 3.51519196727607440975e-16,
        3.53046452078274009054e-16, 3.54577210797743572160e-16, 3.56111619309838843415e-16, 3.57649825837265051035e-16,
        3.59191980508602994994e-16, 3.60738235468235137839e-16, 3.62288744989419151904e-16, 3.63843665590734438546e-16,
        3.65403156156136995766e-16, 3.66967378058870090021e-16, 3.68536495289491401456e-16, 3.70110674588289834952e-16,
        3.71690085582382297792e-16, 3.73274900927794352614e-16, 3.74865296456848868882e-16, 3.76461451331202869131e-16,
        3.78063548200896037651e-16, 3.79671773369794425924e-16, 3.81286316967837738238e-16, 3.82907373130524317507e-16,
        3.84535140186095955858e-16, 3.86169820850914927119e-16, 3.87811622433558721164e-16, 3.89460757048192620674e-16,
        3.91117441837820542060e-16, 3.92781899208054153270e-16, 3.94454357072087711446e-16, 3.96135049107613542983e-16,
        3.97824215026468259474e-16, 3.99522100857856502444e-16, 4.01228959246062907451e-16, 4.02945049763632792393e-16,
        4.04670639241074995115e-16, 4.06406002114225038723e-16, 4.08151420790493873480e-16, 4.09907186035326643447e-16,
        4.11673597380302570170e-16, 4.13450963554423599878e-16, 4.15239602940268833891e-16, 4.17039844056831587498e-16,
        4.18852026071011229572e-16, 4.20676499339901510978e-16, 4.22513625986204937320e-16, 4.24363780509307796137e-16,
        4.26227350434779809917e-16, 4.28104737005311666397e-16, 4.29996355916383230161e-16, 4.31902638100262944617e-16,
        4.33824030562279080411e-16, 4.35760997273684900553e-16, 4.37714020125858747008e-16, 4.39683599951052137423e-16,
        4.41670257615420348435e-16, 4.43674535190656726604e-16, 4.45696997211204306674e-16, 4.47738232024753387312e-16,
        4.49798853244554968009e-16, 4.51879501313005876278e-16, 4.53980845187003400947e-16, 4.56103584156742206384e-16,
        4.58248449810956667052e-16, 4.60416208163115281428e-16, 4.62607661954784567754e-16, 4.64823653154320737780e-16,
        4.67065065671263059081e-16, 4.69332828309332890697e-16, 4.71627917983835129766e-16, 4.73951363232586715165e-16,
        4.76304248053313737663e-16, 4.78687716104872284247e-16, 4.81102975314741720538e-16, 4.83551302941152515162e-16,
        4.86034051145081195402e-16, 4.88552653135360343280e-16, 4.91108629959526955862e-16, 4.93703598024033454728e-16,
        4.96339277440398725619e-16, 4.99017501309182245754e-16, 5.01740226071808946011e-16, 5.04509543081872748637e-16,
        5.07327691573354207058e-16, 5.10197073234156184149e-16, 5.13120268630678373200e-16, 5.16100055774322824569e-16,
        5.19139431175769859873e-16, 5.22241633800023428760e-16, 5.25410172417759732697e-16, 5.28648856950494511482e-16,
        5.31961834533840037535e-16, 5.35353631181649688145e-16, 5.38829200133405320160e-16, 5.42393978220171234073e-16,
        5.46053951907478041166e-16, 5.49815735089281410703e-16, 5.53686661246787600374e-16, 5.57674893292657647836e-16,
        5.61789555355541665830e-16, 5.66040892008242216739e-16, 5.70440462129138908417e-16, 5.75001376891989523684e-16,
        5.79738594572459365014e-16, 5.84669289345547900201e-16, 5.89813317647789942685e-16, 5.95193814964144415532e-16,
        6.00837969627190832234e-16, 6.06778040933344851394e-16, 6.13052720872528159123e-16, 6.19708989458162555387e-16,
        6.26804696330128439415e-16, 6.34412240712750598627e-16, 6.42623965954805540945e-16, 6.51560331734499356881e-16,
        6.61382788509766415145e-16, 6.72315046250558662913e-16, 6.84680341756425875856e-16, 6.98971833638761995415e-16,
        7.15999493483066421560e-16, 7.37242430179879890722e-16, 7.65893637080557275482e-16, 8.11384933765648418565e-16,
    ];

    /// Round-half-to-even on the exact binary value, the way Python's
    /// round() (and therefore the table numpy ships) does.
    fn round_half_even(value: f64) -> f64 {
        let lower = value.floor();
        let fraction = value - lower;
        if fraction == 0.5 {
            if (lower as u64) % 2 == 0 { lower } else { lower + 1.0 }
        } else if fraction > 0.5 {
            lower + 1.0
        } else {
            lower
        }
    }

    /// The integer thresholds (ki_double), derived from WI.
    fn ki() -> &'static [u64; 256] {
        static KI: OnceLock<[u64; 256]> = OnceLock::new();
        KI.get_or_init(|| {
            let mut ki = [0u64; 256];
            ki[0] = round_half_even(NOR_R / WI[0]) as u64;
            ki[1] = 0;
            for i in 2..256 {
                ki[i] = round_half_even(T * WI[i - 1] / WI[i]) as u64;
            }
            ki
        })
    }

    /// The tail areas (fi_double), derived from WI.
    fn fi() -> &'static [f64; 256] {
        static FI: OnceLock<[f64; 256]> = OnceLock::new();
        FI.get_or_init(|| {
            let mut fi = [0.0f64; 256];
            fi[0] = 1.0;
            for i in 1..256 {
                let x = T * WI[i];
                fi[i] = (-0.5 * x * x).exp();
            }
            fi
        })
    }

    /// numpy's SeedSequence hash mix (the multiplier evolves across calls).
    fn hashmix(value: u32, hash_const: &mut u32) -> u32 {
        let mut value = value ^ *hash_const;
        *hash_const = hash_const.wrapping_mul(MULT_A);
        value = value.wrapping_mul(*hash_const);
        value ^= value >> XSHIFT;
        value
    }

    /// numpy's SeedSequence mix.
    fn mix(x: u32, y: u32) -> u32 {
        let mut result = MIX_MULT_L.wrapping_mul(x).wrapping_sub(MIX_MULT_R.wrapping_mul(y));
        result ^= result >> XSHIFT;
        result
    }

    /// numpy's SeedSequence entropy pool.
    fn seed_pool(words: &[u32]) -> [u32; 4] {
        let mut mixer = [0u32; 4];
        let mut hash_const = INIT_A;
        for (i, slot) in mixer.iter_mut().enumerate() {
            *slot = hashmix(words.get(i).copied().unwrap_or(0), &mut hash_const);
        }
        for i_src in 0..4 {
            for i_dst in 0..4 {
                if i_src != i_dst {
                    let mixed = hashmix(mixer[i_src], &mut hash_const);
                    mixer[i_dst] = mix(mixer[i_dst], mixed);
                }
            }
        }
        for &word in words.iter().skip(4) {
            for i_dst in 0..4 {
                let mixed = hashmix(word, &mut hash_const);
                mixer[i_dst] = mix(mixer[i_dst], mixed);
            }
        }
        mixer
    }

    /// numpy's SeedSequence.generate_state(n, uint64).
    fn generate_state(words: &[u32]) -> [u64; 4] {
        let pool = seed_pool(words);
        let mut hash_const = INIT_B;
        let mut words32 = [0u32; 8];
        for (i, slot) in words32.iter_mut().enumerate() {
            let mut value = pool[i % pool.len()] ^ hash_const;
            hash_const = hash_const.wrapping_mul(MULT_B);
            value = value.wrapping_mul(hash_const);
            value ^= value >> XSHIFT;
            *slot = value;
        }
        let mut out = [0u64; 4];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = u64::from(words32[2 * i]) | (u64::from(words32[2 * i + 1]) << 32);
        }
        out
    }

    /// 128-bit multiply, the PCG XSL-RR 128/64 step.
    fn mul128(a_hi: u64, a_lo: u64, b_hi: u64, b_lo: u64) -> (u64, u64) {
        let product = u128::from(a_lo) * u128::from(b_lo);
        let hi = ((product >> 64) as u64)
            .wrapping_add(a_hi.wrapping_mul(b_lo))
            .wrapping_add(a_lo.wrapping_mul(b_hi));
        (hi, product as u64)
    }

    /// numpy's PCG64 bit generator (XSL-RR 128/64).
    pub struct Pcg64 {
        state_hi: u64,
        state_lo: u64,
        inc_hi: u64,
        inc_lo: u64,
        has_u32: bool,
        u32_buffer: u32,
    }

    impl Pcg64 {
        /// Seeds the generator the way 'np.random.default_rng(seed)' does.
        pub fn new(seed: u64) -> Self {
            let mut words = Vec::new();
            let mut rest = seed;
            loop {
                words.push((rest & 0xffff_ffff) as u32);
                rest >>= 32;
                if rest == 0 {
                    break;
                }
            }
            let state = generate_state(&words);
            let mut generator = Pcg64 {
                state_hi: 0,
                state_lo: 0,
                inc_hi: (state[2] << 1) | (state[3] >> 63),
                inc_lo: (state[3] << 1) | 1,
                has_u32: false,
                u32_buffer: 0,
            };
            generator.step();
            generator.state_hi = generator.state_hi.wrapping_add(state[0]);
            generator.state_lo = generator.state_lo.wrapping_add(state[1]);
            generator.step();
            generator
        }

        /// One LCG step.
        ///
        /// numpy's `pcg128_add` propagates the carry of the low word into the
        /// high word (`result.high = a.high + b.high + (result.low < b.low)`,
        /// numpy/random/src/pcg64/pcg64.h). Dropping it changes the rotation
        /// amount of the XSL-RR output, so the stream diverges as soon as the
        /// first carry happens.
        fn step(&mut self) {
            let (hi, lo) = mul128(self.state_hi, self.state_lo, PCG_MULT_HI, PCG_MULT_LO);
            let low_sum = lo.wrapping_add(self.inc_lo);
            let carry = u64::from(low_sum < self.inc_lo);
            self.state_hi = hi.wrapping_add(self.inc_hi).wrapping_add(carry);
            self.state_lo = low_sum;
        }

        /// The next 64 raw bits.
        pub fn next_u64(&mut self) -> u64 {
            self.step();
            let value = self.state_hi ^ self.state_lo;
            value.rotate_right((self.state_hi >> 58) as u32)
        }

        /// The next 32 raw bits (numpy's buffered uint32 path).
        pub fn next_u32(&mut self) -> u32 {
            if self.has_u32 {
                self.has_u32 = false;
                return self.u32_buffer;
            }
            let next = self.next_u64();
            self.has_u32 = true;
            self.u32_buffer = (next >> 32) as u32;
            next as u32
        }

        /// The next double in [0, 1).
        pub fn next_f64(&mut self) -> f64 {
            (self.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
        }

        /// Lemire's bounded sampler, 32-bit variant.
        fn bounded_lemire32(&mut self, range: u32) -> u32 {
            let range_exclusive = u64::from(range) + 1;
            let mut product = u64::from(self.next_u32()) * range_exclusive;
            let mut leftover = product & 0xffff_ffff;
            if leftover < range_exclusive {
                let threshold = (0xffff_ffff - u64::from(range)) % range_exclusive;
                while leftover < threshold {
                    product = u64::from(self.next_u32()) * range_exclusive;
                    leftover = product & 0xffff_ffff;
                }
            }
            (product >> 32) as u32
        }

        /// Lemire's bounded sampler, 64-bit variant.
        fn bounded_lemire64(&mut self, range: u64) -> u64 {
            let range_exclusive = range.wrapping_add(1);
            let mut product = u128::from(self.next_u64()) * u128::from(range_exclusive);
            let mut leftover = product & u128::from(u64::MAX);
            if leftover < u128::from(range_exclusive) {
                let threshold = (u64::MAX - range) % range_exclusive;
                while leftover < u128::from(threshold) {
                    product = u128::from(self.next_u64()) * u128::from(range_exclusive);
                    leftover = product & u128::from(u64::MAX);
                }
            }
            (product >> 64) as u64
        }

        /// 'Generator.integers(low, high, size)' with numpy's default
        /// (endpoint excluded) semantics.
        pub fn integers(&mut self, low: i64, high: i64, count: usize) -> Vec<i64> {
            let range = (high - low - 1) as u64;
            let offset = low as u64;
            if range == 0 {
                return vec![low; count];
            }
            if range == 0xffff_ffff {
                return (0..count).map(|_| (offset + u64::from(self.next_u32())) as i64).collect();
            }
            if range <= 0xffff_ffff {
                (0..count)
                    .map(|_| (offset + u64::from(self.bounded_lemire32(range as u32))) as i64)
                    .collect()
            } else {
                (0..count).map(|_| (offset + self.bounded_lemire64(range)) as i64).collect()
            }
        }

        /// numpy's 'gen_mask': the smallest 2^k-1 that covers the argument.
        fn gen_mask(value: u64) -> u64 {
            let mut mask = value;
            mask |= mask >> 1;
            mask |= mask >> 2;
            mask |= mask >> 4;
            mask |= mask >> 8;
            mask |= mask >> 16;
            mask |= mask >> 32;
            mask
        }

        /// numpy's 'random_bounded_uint64(bitgen, off, rng)': one draw from the
        /// closed interval [off, off + rng]. For rng <= 0xFFFFFFFF numpy routes
        /// this through the 32-bit Lemire sampler, so 'rng' is the INCLUSIVE
        /// maximum and the sampler multiplies by rng + 1.
        fn bounded_inclusive(&mut self, rng: u32) -> u32 {
            if rng == 0xffff_ffff {
                return self.next_u32();
            }
            self.bounded_lemire32(rng)
        }

        /// 'Generator.choice(values, size, replace=False)' the way numpy 2.3.1
        /// implements it: Floyd's algorithm over the population indices with
        /// an open-addressed hash set, followed by '_shuffle_int' (a Fisher-
        /// Yates pass driven by the same inclusive bounded draw), and finally
        /// sorted the way 'np.sort' sorts them.
        pub fn choice_without_replacement(&mut self, values: &[i64], size: usize) -> Vec<i64> {
            let population = values.len();
            if size > population {
                return Vec::new();
            }
            if size == 0 {
                return Vec::new();
            }

            let mut idx: Vec<usize> = vec![0; size];
            // numpy sizes the hash table as 1 + gen_mask((uint64)(1.2 * size)).
            let set_size = 1 + Pcg64::gen_mask((1.2f64 * size as f64) as u64);
            let mask = set_size - 1;
            let mut hash_set: Vec<u64> = vec![u64::MAX; set_size as usize];

            for j in (population - size)..population {
                let value = u64::from(self.bounded_inclusive(j as u32));
                let mut loc = (value & mask) as usize;
                while hash_set[loc] != u64::MAX && hash_set[loc] != value {
                    loc = ((loc as u64 + 1) & mask) as usize;
                }
                if hash_set[loc] == u64::MAX {
                    hash_set[loc] = value;
                    idx[j - population + size] = value as usize;
                } else {
                    // 'value' is taken; numpy falls back to 'j' itself.
                    let mut loc = (j as u64 & mask) as usize;
                    while hash_set[loc] != u64::MAX {
                        loc = ((loc as u64 + 1) & mask) as usize;
                    }
                    hash_set[loc] = j as u64;
                    idx[j - population + size] = j;
                }
            }

            // '_shuffle_int(bitgen, size, 1, idx)': i runs n-1 .. 1.
            for i in (1..size).rev() {
                let j = self.bounded_inclusive(i as u32) as usize;
                idx.swap(i, j);
            }

            let mut picked: Vec<i64> = idx.iter().map(|&index| values[index]).collect();
            picked.sort_unstable();
            picked
        }

        /// numpy's ziggurat standard normal.
        pub fn standard_normal(&mut self) -> f64 {
            let ki = ki();
            let fi = fi();
            loop {
                let mut raw = self.next_u64();
                let index = (raw & 0xff) as usize;
                raw >>= 8;
                let sign = raw & 1;
                let magnitude = (raw >> 1) & 0x000f_ffff_ffff_ffff;
                let mut x = magnitude as f64 * WI[index];
                if sign == 1 {
                    x = -x;
                }
                if magnitude < ki[index] {
                    return x;
                }
                if index == 0 {
                    loop {
                        let xx = -NOR_INV_R * (-self.next_f64()).ln_1p();
                        let yy = -(-self.next_f64()).ln_1p();
                        if yy + yy > xx * xx {
                            return if (magnitude >> 8) & 1 == 1 {
                                -(NOR_R + xx)
                            } else {
                                NOR_R + xx
                            };
                        }
                    }
                } else {
                    let u = self.next_f64();
                    if (fi[index - 1] - fi[index]) * u + fi[index] < (-0.5 * x * x).exp() {
                        return x;
                    }
                }
            }
        }

        /// 'Generator.normal(loc, scale, size)'.
        pub fn normal(&mut self, loc: f64, scale: f64, count: usize) -> Vec<f64> {
            (0..count).map(|_| loc + scale * self.standard_normal()).collect()
        }
    }
}

// ---------------------------------------------------------------------------
// The fixture shape (identical to the Python generator's output)
// ---------------------------------------------------------------------------

/// The fixture root.
#[derive(Serialize)]
struct Fixture {
    schema: u32,
    kind: String,
    generated_by: String,
    source_model: String,
    reference_gemm: String,
    seed: u64,
    tolerance: f64,
    numerics: Vec<NumericsCase>,
    postprocess: Vec<PostprocessCase>,
}

/// One graph-forward case.
#[derive(Serialize)]
struct NumericsCase {
    name: String,
    seq: usize,
    markers: usize,
    inputs: CaseInputs,
    outputs: CaseOutputs,
}

/// The five graph inputs of one case.
#[derive(Serialize)]
struct CaseInputs {
    input_ids: serde_json::Value,
    attention_mask: serde_json::Value,
    marker_pos: serde_json::Value,
    marker_mask: serde_json::Value,
    qtype: serde_json::Value,
}

/// The two graph outputs of one case.
#[derive(Serialize)]
struct CaseOutputs {
    logits: serde_json::Value,
    act_logits: serde_json::Value,
}

/// One calibration case (the host-side postprocess reference).
#[derive(Serialize)]
struct PostprocessCase {
    name: String,
    qtype: String,
    qtype_index: usize,
    option_count: usize,
    logits: Vec<f64>,
    act_logits: Vec<f64>,
    temperature_raw: Vec<f64>,
    temperature_by_options_raw: serde_json::Map<String, serde_json::Value>,
    expected_scale: f64,
    expected_probs: Vec<f64>,
    expected_act_probs: Vec<f64>,
}

/// Builds a nested JSON array from a flat buffer and a shape.
fn nest_i64(flat: &[i64], shape: &[i64]) -> serde_json::Value {
    fn build(flat: &[i64], shape: &[i64], offset: usize) -> (serde_json::Value, usize) {
        if shape.is_empty() {
            return (serde_json::Value::from(flat[offset]), offset + 1);
        }
        let dim = shape[0] as usize;
        let mut items = Vec::with_capacity(dim);
        let mut cursor = offset;
        for _ in 0..dim {
            let (value, next) = build(flat, &shape[1..], cursor);
            items.push(value);
            cursor = next;
        }
        (serde_json::Value::Array(items), cursor)
    }
    build(flat, shape, 0).0
}

/// Builds a nested JSON array of booleans from a flat buffer and a shape.
fn nest_bool(flat: &[bool], shape: &[i64]) -> serde_json::Value {
    fn build(flat: &[bool], shape: &[i64], offset: usize) -> (serde_json::Value, usize) {
        if shape.is_empty() {
            return (serde_json::Value::from(flat[offset]), offset + 1);
        }
        let dim = shape[0] as usize;
        let mut items = Vec::with_capacity(dim);
        let mut cursor = offset;
        for _ in 0..dim {
            let (value, next) = build(flat, &shape[1..], cursor);
            items.push(value);
            cursor = next;
        }
        (serde_json::Value::Array(items), cursor)
    }
    build(flat, shape, 0).0
}

/// Builds a nested JSON array of floats from a flat buffer and a shape.
fn nest_f64(flat: &[f64], shape: &[i64]) -> serde_json::Value {
    fn build(flat: &[f64], shape: &[i64], offset: usize) -> (serde_json::Value, usize) {
        if shape.is_empty() {
            return (serde_json::Value::from(flat[offset]), offset + 1);
        }
        let dim = shape[0] as usize;
        let mut items = Vec::with_capacity(dim);
        let mut cursor = offset;
        for _ in 0..dim {
            let (value, next) = build(flat, &shape[1..], cursor);
            items.push(value);
            cursor = next;
        }
        (serde_json::Value::Array(items), cursor)
    }
    build(flat, shape, 0).0
}

/// The product of a shape.
fn num_elements(shape: &[i64]) -> usize {
    shape.iter().map(|&d| d as usize).product()
}

// ---------------------------------------------------------------------------
// Command line and main flow
// ---------------------------------------------------------------------------

/// The command line.
struct Args {
    out: PathBuf,
    model: PathBuf,
    compare: Option<PathBuf>,
    ort_dylib: Option<PathBuf>,
    seed: u64,
    seq: usize,
    markers: usize,
    cases: usize,
    tolerance: f64,
    vocab_size: usize,
    raw_gemm: bool,
    threads: Option<usize>,
}

/// Parses the command line.
fn parse_args() -> Result<Args, String> {
    let mut model: Option<PathBuf> = None;
    let mut compare: Option<PathBuf> = None;
    let mut ort_dylib: Option<PathBuf> = None;
    // The committed fixture was produced with '--markers 5' (the Python
    // generator's own default is 4, which yields a different fixture), so the
    // defaults here reproduce the committed anchor.
    let mut seed = 20_260_924u64;
    let mut seq = 64usize;
    let mut markers = 5usize;
    let mut cases = 3usize;
    let mut tolerance = 0.25f64;
    let mut vocab_size = 256_000usize;
    let mut raw_gemm = false;
    let mut threads: Option<usize> = None;

    let mut positional: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        let mut take_value = |name: &str| -> Result<String, String> {
            args.next().ok_or_else(|| format!("{name} needs a value"))
        };
        match argument.as_str() {
            "--model" => model = Some(PathBuf::from(take_value("--model")?)),
            "--compare" => compare = Some(PathBuf::from(take_value("--compare")?)),
            "--ort-dylib" => ort_dylib = Some(PathBuf::from(take_value("--ort-dylib")?)),
            "--seed" => seed = take_value("--seed")?.parse().map_err(|_| "--seed must be an integer")?,
            "--seq" => seq = take_value("--seq")?.parse().map_err(|_| "--seq must be an integer")?,
            "--markers" => markers = take_value("--markers")?.parse().map_err(|_| "--markers must be an integer")?,
            "--cases" => cases = take_value("--cases")?.parse().map_err(|_| "--cases must be an integer")?,
            "--tolerance" => tolerance = take_value("--tolerance")?.parse().map_err(|_| "--tolerance must be a number")?,
            "--vocab-size" => vocab_size = take_value("--vocab-size")?.parse().map_err(|_| "--vocab-size must be an integer")?,
            "--threads" => threads = Some(take_value("--threads")?.parse().map_err(|_| "--threads must be an integer")?),
            "--raw-gemm" => raw_gemm = true,
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            other => positional.push(other.to_string()),
        }
    }

    let out = match positional.first() {
        Some(path) => PathBuf::from(path),
        None => return Err("the output JSON path is missing".to_string()),
    };
    if let Some(path) = positional.get(1) {
        model = Some(PathBuf::from(path));
    }
    let model = match model {
        Some(path) => path,
        None => match std::env::var("LAYA_MODEL_PATH") {
            Ok(path) if !path.trim().is_empty() => PathBuf::from(path),
            _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/laya-ref/full_int8.onnx"),
        },
    };

    Ok(Args {
        out,
        model,
        compare,
        ort_dylib,
        seed,
        seq,
        markers,
        cases,
        tolerance,
        vocab_size,
        raw_gemm,
        threads,
    })
}

/// The usage text.
const USAGE: &str = "\
laya_ref_logits -- Rust-side golden producer for the Laya decision family

usage: laya_ref_logits <out.json> [model.onnx] [options]

options:
  --model PATH       the ONNX graph (default: $LAYA_MODEL_PATH, else
                     <crate>/target/laya-ref/full_int8.onnx)
  --compare PATH     compare against a committed fixture and report the max
                     absolute difference plus the tests/decision_parity.rs
                     tolerance verdict
  --ort-dylib PATH   the onnxruntime library to load (default: $ORT_DYLIB_PATH)
  --seed N           RNG seed (default 20260924)
  --seq N            sequence length (default 64)
  --markers N        option count (default 5, the value the committed fixture
                     was generated with)
  --cases N          number of numerics cases (default 3)
  --tolerance F      tolerance recorded in the fixture (default 0.25)
  --vocab-size N     vocabulary size for the token ids (default 256000)
  --threads N        onnxruntime intra-op threads (default: onnxruntime's own)
  --raw-gemm         keep onnxruntime's lossy MatMulInteger (diagnostic only)
";

/// Runs one forward pass and returns the two outputs as nested JSON.
fn run_case(
    session: &mut ort::session::Session,
    inputs: &[(String, InputValue)],
) -> Result<(serde_json::Value, serde_json::Value), String> {
    let mut values: Vec<ort::session::SessionInputValue> = Vec::with_capacity(inputs.len());
    for (_, input) in inputs {
        let value = match input {
            InputValue::Int64 { shape, data } => ort::value::Tensor::from_array((shape.clone(), data.clone()))
                .map_err(|error| format!("input tensor: {error}"))?
                .into(),
            InputValue::Float32 { shape, data } => ort::value::Tensor::from_array((shape.clone(), data.clone()))
                .map_err(|error| format!("input tensor: {error}"))?
                .into(),
            InputValue::Bool { shape, data } => ort::value::Tensor::from_array((shape.clone(), data.clone()))
                .map_err(|error| format!("input tensor: {error}"))?
                .into(),
        };
        values.push(value);
    }
    let names: Vec<String> = session.outputs().iter().map(|outlet| outlet.name().to_string()).collect();
    let outputs = session
        .run(&values[..])
        .map_err(|error| format!("ort run: {error}"))?;
    let mut extracted = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let (shape, data) = outputs[index]
            .try_extract_tensor::<f32>()
            .map_err(|error| format!("ort extract {name}: {error}"))?;
        let flat: Vec<f64> = data.iter().map(|value| f64::from(*value)).collect();
        let dims: Vec<i64> = shape.iter().copied().collect();
        extracted.push((name.clone(), nest_f64(&flat, &dims)));
    }
    let logits = extracted
        .iter()
        .find(|(name, _)| name == "logits")
        .map(|(_, value)| value.clone())
        .ok_or("the graph has no 'logits' output")?;
    let act_logits = extracted
        .iter()
        .find(|(name, _)| name == "act_logits")
        .map(|(_, value)| value.clone())
        .ok_or("the graph has no 'act_logits' output")?;
    Ok((logits, act_logits))
}

/// Produces the fixture.
fn run(args: Args) -> Result<i32, String> {
    if let Some(dylib) = &args.ort_dylib {
        // ort reads ORT_DYLIB_PATH when it loads the dynamic library.
        unsafe { std::env::set_var("ORT_DYLIB_PATH", dylib) };
    }
    if let Ok(dylib) = std::env::var("ORT_DYLIB_PATH") {
        println!("onnxruntime library: {dylib}");
    }

    let model_bytes = std::fs::read(&args.model)
        .map_err(|error| format!("cannot read the model {}: {error}", args.model.display()))?;
    println!("model: {} ({} bytes)", args.model.display(), model_bytes.len());

    let (graph_bytes, rewritten) = if args.raw_gemm {
        println!("raw-gemm: keeping onnxruntime's lossy MatMulInteger (diagnostic only)");
        (model_bytes, 0usize)
    } else {
        let (bytes, count) = rewrite_exact_integer_gemm(&model_bytes)?;
        println!("rewrote {count} MatMulInteger node(s) into exact integer MatMul");
        (bytes, count)
    };
    let reference_gemm = if !args.raw_gemm && rewritten > 0 {
        format!("exact-decomposition ({rewritten} MatMulInteger)")
    } else {
        "onnxruntime-matmulinteger".to_string()
    };

    let mut builder = ort::session::Session::builder().map_err(|error| format!("ort builder: {error}"))?;
    builder = builder
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Disable)
        .map_err(|error| format!("ort optimization level: {error}"))?;
    if let Some(threads) = args.threads {
        builder = builder
            .with_intra_threads(threads)
            .map_err(|error| format!("ort intra threads: {error}"))?;
    }
    let mut session = builder
        .commit_from_memory(&graph_bytes)
        .map_err(|error| format!("ort load: {error}"))?;
    println!("onnxruntime: {}", ort::info());

    let mut rng = nprng::Pcg64::new(args.seed);
    let mut numerics = Vec::with_capacity(args.cases);
    for case_index in 0..args.cases {
        let inputs = synthesize_inputs(&session, &mut rng, args.seq, args.markers, args.vocab_size)?;
        let (logits, act_logits) = run_case(&mut session, &inputs)?;
        let name = format!("case_{case_index:03}");
        println!("  {name}: logits {logits}, act_logits {act_logits}");
        let mut case_inputs = CaseInputs {
            input_ids: serde_json::Value::Null,
            attention_mask: serde_json::Value::Null,
            marker_pos: serde_json::Value::Null,
            marker_mask: serde_json::Value::Null,
            qtype: serde_json::Value::Null,
        };
        for (input_name, input) in &inputs {
            let value = match input {
                InputValue::Int64 { shape, data } => nest_i64(data, shape),
                InputValue::Float32 { shape, data } => nest_f64(
                    &data.iter().map(|value| f64::from(*value)).collect::<Vec<f64>>(),
                    shape,
                ),
                InputValue::Bool { shape, data } => nest_bool(data, shape),
            };
            // The slot is picked by name, so the fixture's key order is the
            // session's input order.
            match input_name.as_str() {
                "input_ids" => case_inputs.input_ids = value,
                "attention_mask" => case_inputs.attention_mask = value,
                "marker_pos" | "marker_positions" => case_inputs.marker_pos = value,
                "marker_mask" => case_inputs.marker_mask = value,
                "qtype" => case_inputs.qtype = value,
                _ => {}
            }
        }
        numerics.push(NumericsCase {
            name,
            seq: args.seq,
            markers: args.markers,
            inputs: case_inputs,
            outputs: CaseOutputs { logits, act_logits },
        });
    }

    // The host-side calibration reference: the same draws, in the same order.
    let mut temperature_by_options_raw = serde_json::Map::new();
    for (key, value) in TEMPERATURE_BY_OPTIONS {
        temperature_by_options_raw.insert(key.to_string(), serde_json::Value::from(value));
    }
    let mut postprocess = Vec::with_capacity(POSTPROCESS_SPECS.len());
    for (name, qtype, options) in POSTPROCESS_SPECS {
        let logits = rng.normal(0.0, 3.0, options);
        let act_logits = rng.normal(0.0, 2.0, 2);
        let (scale, probs) = reference_probs(&logits, qtype, options);
        let act = reference_act_probs(&act_logits);
        postprocess.push(PostprocessCase {
            name: name.to_string(),
            qtype: qtype.to_string(),
            qtype_index: QTYPE_INDEX
                .iter()
                .find(|(candidate, _)| *candidate == qtype)
                .map(|(_, index)| *index)
                .unwrap_or(0),
            option_count: options,
            logits,
            act_logits,
            temperature_raw: TEMPERATURE_RAW.to_vec(),
            temperature_by_options_raw: temperature_by_options_raw.clone(),
            expected_scale: scale,
            expected_probs: probs,
            expected_act_probs: act,
        });
    }

    let fixture = Fixture {
        schema: 1,
        kind: "laya-decision-golden".to_string(),
        generated_by: "examples/laya_ref_logits.rs".to_string(),
        source_model: args
            .model
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| args.model.to_string_lossy().into_owned()),
        reference_gemm,
        seed: args.seed,
        tolerance: args.tolerance,
        numerics,
        postprocess,
    };

    let mut buffer = Vec::new();
    let mut serializer = serde_json::ser::Serializer::with_formatter(
        &mut buffer,
        serde_json::ser::PrettyFormatter::with_indent(b" "),
    );
    serde::Serialize::serialize(&fixture, &mut serializer)
        .map_err(|error| format!("cannot serialize the fixture: {error}"))?;
    std::fs::write(&args.out, &buffer)
        .map_err(|error| format!("cannot write {}: {error}", args.out.display()))?;
    println!(
        "{}: {} numerics case(s), {} postprocess case(s)",
        args.out.display(),
        fixture.numerics.len(),
        fixture.postprocess.len()
    );

    if let Some(anchor) = &args.compare {
        let within = compare(&fixture, &anchor.to_string_lossy(), args.tolerance)?;
        if !within {
            return Ok(1);
        }
    }
    Ok(0)
}

fn main() {
    let code = match parse_args().and_then(run) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            2
        }
    };
    std::process::exit(code);
}

// ---------------------------------------------------------------------------
// Input synthesis (the Python generator's synth_inputs, draw for draw)
// ---------------------------------------------------------------------------

/// One synthesised graph input.
enum InputValue {
    Int64 { shape: Vec<i64>, data: Vec<i64> },
    Float32 { shape: Vec<i64>, data: Vec<f32> },
    Bool { shape: Vec<i64>, data: Vec<bool> },
}

/// The model's declared shape when it is fully concrete, else the fallback.
fn declared_or(declared: &[i64], fallback: &[i64]) -> Vec<i64> {
    if !declared.is_empty() && declared.iter().all(|&d| d > 0) {
        declared.to_vec()
    } else {
        fallback.to_vec()
    }
}

/// Builds one structurally valid input set for the graph, drawing from the
/// generator in exactly the order the Python generator does.
fn synthesize_inputs(
    session: &ort::session::Session,
    rng: &mut nprng::Pcg64,
    seq: usize,
    markers: usize,
    vocab_size: usize,
) -> Result<Vec<(String, InputValue)>, String> {
    let mut inputs = Vec::new();
    for inlet in session.inputs() {
        let name = inlet.name().to_string();
        let ort::value::ValueType::Tensor { ty, shape, .. } = inlet.dtype() else {
            return Err(format!("input {name:?} is not a tensor"));
        };
        let declared: Vec<i64> = shape.iter().copied().collect();
        let is_float = matches!(
            ty,
            ort::value::TensorElementType::Float32
                | ort::value::TensorElementType::Float16
                | ort::value::TensorElementType::Float64
        );

        if matches!(ty, ort::value::TensorElementType::Bool) {
            // marker_mask: the first 'markers' entries of the last axis are true.
            let shape = declared_or(&declared, &[1, markers as i64]);
            let total = num_elements(&shape);
            let mut data = vec![false; total];
            if shape.len() >= 2 {
                let last = shape[shape.len() - 1] as usize;
                let take = markers.min(last);
                for row in 0..total / last {
                    for column in 0..take {
                        data[row * last + column] = true;
                    }
                }
            }
            inputs.push((name.clone(), InputValue::Bool { shape, data }));
        } else if name == "marker_pos" || name == "marker_positions" {
            // Strictly increasing positions inside the sequence.
            let shape = declared_or(&declared, &[1, markers as i64]);
            let count = shape[shape.len() - 1] as usize;
            let low: i64 = if seq > 2 { 1 } else { 0 };
            let high = std::cmp::max(seq as i64 - 1, low + 1);
            let values: Vec<i64> = (low..high).collect();
            if count > values.len() {
                return Err(format!(
                    "cannot place {count} marker(s) in {} position(s)",
                    values.len()
                ));
            }
            let data = rng.choice_without_replacement(&values, count);
            inputs.push((name.clone(), InputValue::Int64 { shape, data }));
        } else if name == "qtype" {
            let data = rng.integers(0, 3, 1);
            inputs.push((name.clone(), InputValue::Int64 { shape: vec![1], data }));
        } else if name == "attention_mask" {
            let shape = declared_or(&declared, &[1, seq as i64]);
            let data = vec![1i64; num_elements(&shape)];
            inputs.push((name.clone(), InputValue::Int64 { shape, data }));
        } else if name == "input_ids" || name == "hidden" || name == "input" || name == "token_ids" {
            let fallback: Vec<i64> = if is_float {
                vec![1, seq as i64, 1024]
            } else {
                vec![1, seq as i64]
            };
            let shape = declared_or(&declared, &fallback);
            let count = num_elements(&shape);
            if is_float {
                let data: Vec<f32> = rng
                    .normal(0.0, 0.5, count)
                    .into_iter()
                    .map(|v| v as f32)
                    .collect();
                inputs.push((name.clone(), InputValue::Float32 { shape, data }));
            } else {
                let high = std::cmp::max(vocab_size, 2) as i64;
                let data = rng.integers(1, high, count);
                inputs.push((name.clone(), InputValue::Int64 { shape, data }));
            }
        } else {
            return Err(format!("do not know how to synthesise input {name:?}"));
        }
    }
    Ok(inputs)
}

// ---------------------------------------------------------------------------
// The host-side calibration reference (the Python generator's postprocess half)
// ---------------------------------------------------------------------------

const TEMPERATURE_RAW: [f64; 3] = [0.8, 1.35, 2.25];

const TEMPERATURE_BY_OPTIONS: [(&str, f64); 4] = [
    ("choice:2", 0.1006),
    ("choice:3-5", 1.75),
    ("choice:11+", 9.0),
    ("noul:2", 0.2),
];

const QTYPE_INDEX: [(&str, usize); 3] = [("choice", 0), ("score", 1), ("noul", 2)];

const POSTPROCESS_SPECS: [(&str, &str, usize); 10] = [
    ("choice_k2_hits_bucket_and_clamps_up", "choice", 2),
    ("choice_k3_hits_3-5_bucket", "choice", 3),
    ("choice_k5_hits_3-5_bucket", "choice", 5),
    ("choice_k6_hits_6-10_fallback", "choice", 6),
    ("choice_k11_hits_11+_and_clamps_down", "choice", 11),
    ("choice_k4_missing_bucket_falls_back", "choice", 4),
    ("score_k3_hits_3-5_bucket", "score", 3),
    ("score_k4_missing_bucket_falls_back", "score", 4),
    ("noul_k2_hits_bucket_and_clamps_up", "noul", 2),
    ("k1_single_option", "choice", 1),
];

/// Clamps a temperature into [0.5, 5.0]; NaN and infinities become 1.0.
fn clamp_temperature(value: f64) -> f64 {
    if !value.is_finite() {
        return 1.0;
    }
    value.clamp(0.5, 5.0)
}

/// The temperature bucket for a question type and option count.
fn temp_bucket(qtype: &str, options: usize) -> String {
    let size = if options <= 2 {
        "2"
    } else if options <= 5 {
        "3-5"
    } else if options <= 10 {
        "6-10"
    } else {
        "11+"
    };
    format!("{qtype}:{size}")
}

/// numpy's pairwise summation, so the fixture's probabilities are bit-exact.
fn pairwise_sum(values: &[f64]) -> f64 {
    const BLOCK: usize = 8;
    let n = values.len();
    if n < BLOCK {
        let mut sum = 0.0;
        for value in values {
            sum += value;
        }
        return sum;
    }
    if n <= 128 {
        let mut partial = [0.0f64; BLOCK];
        partial.copy_from_slice(&values[..BLOCK]);
        let mut i = BLOCK;
        while i < n - (n % BLOCK) {
            for j in 0..BLOCK {
                partial[j] += values[i + j];
            }
            i += BLOCK;
        }
        let mut sum = ((partial[0] + partial[1]) + (partial[2] + partial[3]))
            + ((partial[4] + partial[5]) + (partial[6] + partial[7]));
        while i < n {
            sum += values[i];
            i += 1;
        }
        return sum;
    }
    let mut sum = 0.0;
    for value in values {
        sum += value;
    }
    sum
}

/// The reference calibration: scale and probabilities for one question.
fn reference_probs(logits: &[f64], qtype: &str, options: usize) -> (f64, Vec<f64>) {
    let index = QTYPE_INDEX
        .iter()
        .find(|(name, _)| *name == qtype)
        .map(|(_, index)| *index)
        .unwrap_or(0);
    let temperature: Vec<f64> = TEMPERATURE_RAW.iter().copied().map(clamp_temperature).collect();
    let bucket = temp_bucket(qtype, options);
    let scale = TEMPERATURE_BY_OPTIONS
        .iter()
        .find(|(key, _)| *key == bucket)
        .map(|(_, value)| clamp_temperature(*value))
        .unwrap_or(temperature[index]);
    let z: Vec<f64> = logits.iter().take(options).map(|value| value / scale).collect();
    let max = z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let exponentials: Vec<f64> = z.iter().map(|value| (value - max).exp()).collect();
    let sum = pairwise_sum(&exponentials);
    (scale, exponentials.iter().map(|value| value / sum).collect())
}

/// The reference action-head softmax.
fn reference_act_probs(act_logits: &[f64]) -> Vec<f64> {
    let max = act_logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let exponentials: Vec<f64> = act_logits.iter().map(|value| (value - max).exp()).collect();
    let sum = pairwise_sum(&exponentials);
    exponentials.iter().map(|value| value / sum).collect()
}

// ---------------------------------------------------------------------------
// Comparison against an existing fixture
// ---------------------------------------------------------------------------

/// Flattens a JSON array of numbers.
fn flatten_f64(value: &serde_json::Value) -> Vec<f64> {
    let mut out = Vec::new();
    fn walk(value: &serde_json::Value, out: &mut Vec<f64>) {
        match value {
            serde_json::Value::Array(items) => items.iter().for_each(|item| walk(item, out)),
            serde_json::Value::Number(number) => {
                if let Some(v) = number.as_f64() {
                    out.push(v);
                }
            }
            _ => {}
        }
    }
    walk(value, &mut out);
    out
}

/// Counts the elements of two JSON trees that differ.
fn count_differences(left: &serde_json::Value, right: &serde_json::Value) -> usize {
    match (left, right) {
        (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
            if a.len() != b.len() {
                return a.len().max(b.len());
            }
            a.iter().zip(b.iter()).map(|(x, y)| count_differences(x, y)).sum()
        }
        _ => usize::from(left != right),
    }
}

/// Compares the produced fixture against a committed one, using the tolerance
/// rule of 'tests/decision_parity.rs': '|got - want| <= tol * max(|want|, 1.0)'.
fn compare(fixture: &Fixture, anchor_path: &str, tolerance: f64) -> Result<bool, String> {
    let text = std::fs::read_to_string(anchor_path)
        .map_err(|error| format!("cannot read the anchor {anchor_path}: {error}"))?;
    let anchor: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("cannot parse the anchor {anchor_path}: {error}"))?;

    let mut worst_abs = 0.0f64;
    let mut worst_relative = 0.0f64;
    let mut checked = 0usize;
    let mut outside = 0usize;
    let mut input_differences = 0usize;

    let anchor_numerics = anchor["numerics"]
        .as_array()
        .ok_or("the anchor has no numerics group")?;
    if anchor_numerics.len() != fixture.numerics.len() {
        return Err(format!(
            "the anchor has {} numerics case(s), this run has {}",
            anchor_numerics.len(),
            fixture.numerics.len()
        ));
    }
    for (case, anchor_case) in fixture.numerics.iter().zip(anchor_numerics) {
        let name = case.name.as_str();
        for (field, got) in [
            ("logits", &case.outputs.logits),
            ("act_logits", &case.outputs.act_logits),
        ] {
            let want = &anchor_case["outputs"][field];
            let got_flat = flatten_f64(got);
            let want_flat = flatten_f64(want);
            if got_flat.len() != want_flat.len() {
                return Err(format!(
                    "{name}: {field} width differs (this run {}, anchor {})",
                    got_flat.len(),
                    want_flat.len()
                ));
            }
            for (index, (g, w)) in got_flat.iter().zip(want_flat.iter()).enumerate() {
                let absolute = (g - w).abs();
                let relative = absolute / w.abs().max(1.0);
                worst_abs = worst_abs.max(absolute);
                worst_relative = worst_relative.max(relative);
                checked += 1;
                if absolute > tolerance * w.abs().max(1.0) {
                    outside += 1;
                    println!(
                        "  {name}: {field}[{index}] got {g} want {w} (abs {absolute:.3e}, tol {tolerance})"
                    );
                }
            }
        }
        // The inputs are compared exactly: they are the RNG's output, so any
        // difference here means the two runs did not draw the same tensors.
        for (field, got) in [
            ("input_ids", &case.inputs.input_ids),
            ("attention_mask", &case.inputs.attention_mask),
            ("marker_pos", &case.inputs.marker_pos),
            ("marker_mask", &case.inputs.marker_mask),
            ("qtype", &case.inputs.qtype),
        ] {
            let want = &anchor_case["inputs"][field];
            let differences = count_differences(got, want);
            input_differences += differences;
            if differences > 0 {
                println!("  {name}: input {field} differs in {differences} element(s)");
            }
        }
    }

    // The postprocess group: the same formula, so the probabilities must match.
    let anchor_postprocess = anchor["postprocess"]
        .as_array()
        .ok_or("the anchor has no postprocess group")?;
    if anchor_postprocess.len() != fixture.postprocess.len() {
        return Err(format!(
            "the anchor has {} postprocess case(s), this run has {}",
            anchor_postprocess.len(),
            fixture.postprocess.len()
        ));
    }
    for (case, anchor_case) in fixture.postprocess.iter().zip(anchor_postprocess) {
        for (field, got) in [
            ("expected_probs", &case.expected_probs),
            ("expected_act_probs", &case.expected_act_probs),
        ] {
            let want = flatten_f64(&anchor_case[field]);
            for (g, w) in got.iter().zip(want.iter()) {
                let absolute = (g - w).abs();
                let relative = absolute / w.abs().max(1.0);
                worst_abs = worst_abs.max(absolute);
                worst_relative = worst_relative.max(relative);
                checked += 1;
                if absolute > tolerance * w.abs().max(1.0) {
                    outside += 1;
                    println!(
                        "  {}: {field} got {g} want {w} (abs {absolute:.3e}, tol {tolerance})",
                        case.name
                    );
                }
            }
        }
        let logits = flatten_f64(&anchor_case["logits"]);
        for (g, w) in case.logits.iter().zip(logits.iter()) {
            let absolute = (g - w).abs();
            worst_abs = worst_abs.max(absolute);
            checked += 1;
            if absolute > 1e-12 {
                outside += 1;
                println!(
                    "  {}: logits got {g} want {w} (abs {absolute:.3e})",
                    case.name
                );
            }
        }
    }

    println!(
        "compare: {checked} element(s) checked, max abs diff {worst_abs:.6e}, \
         worst relative {worst_relative:.6e} (tolerance {tolerance})"
    );
    println!(
        "compare: input tensors identical: {}",
        if input_differences == 0 { "yes" } else { "no" }
    );
    let within = outside == 0 && input_differences == 0;
    println!(
        "compare: {}",
        if within {
            "within tolerance (and the inputs are bit-identical)"
        } else {
            "OUTSIDE tolerance"
        }
    );
    Ok(within)
}
