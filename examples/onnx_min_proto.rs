//! A minimal ONNX protobuf reader/writer - the shared substrate for the Rust
//! ports of the three "scripts/prep-*-onnx.py" tools.
//!
//! Why hand-rolled: the repository has no "prost" / "protobuf" dependency and
//! this knife must not add one (the build may be offline). The precedent to
//! follow is "examples/laya_ref_logits.rs", which already hand-wrote a
//! protobuf reader/writer to rewrite "MatMulInteger" in place; this module is
//! the same idea generalised to the message set the prep tools actually touch:
//! "ModelProto", "GraphProto", "NodeProto", "TensorProto", "ValueInfoProto",
//! "TypeProto" and "AttributeProto".
//!
//! Design notes
//! ------------
//! * Every message keeps a field bag ("Msg"): a flat list of (field number,
//!   wire value) pairs. That gives proto2 presence semantics for free (a field
//!   is "set" iff it appears on the wire), which matters for "Dimension"
//!   ("dim_value" vs "dim_param") and for attributes.
//! * Fields this module does not model are carried verbatim in "extra" bags
//!   and re-emitted, so a read/write round trip is lossless.
//! * Encoding emits fields in ascending field-number order, which is what the
//!   Python protobuf serializer does too - so a Rust-written model is usually
//!   byte-identical to the Python-written one when the content matches.
//! * Repeated numeric fields that the ONNX .proto marks "[packed = true]"
//!   ("float_data", "int32_data", "int64_data", "double_data",
//!   "uint64_data") are written packed and read in either form.
//!
//! The file is also a valid Cargo example target (it ends with a "main" that
//! runs a round-trip self test), because "examples/*.rs" is auto-discovered
//! and a target without a "main" would break "cargo check --all-targets".

use std::collections::HashSet;
use std::fs;
use std::path::Path;

// ---------------------------------------------------------------------------
// Wire format
// ---------------------------------------------------------------------------

/// A decoded protobuf field value.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Varint(u64),
    Fixed64(u64),
    Fixed32(u32),
    Bytes(Vec<u8>),
}

/// A protobuf message as a flat list of (field number, value) pairs.
///
/// Keeping the raw field list (instead of a generated struct per message) is
/// what makes unknown fields survive a round trip, and it keeps the "was this
/// field set?" question (proto2 presence) answerable.
#[derive(Clone, Debug, Default)]
pub struct Msg {
    pub fields: Vec<(u32, Val)>,
}

impl Msg {
    /// Decodes every field of a protobuf message.
    pub fn parse(buf: &[u8]) -> Msg {
        let mut out = Msg::default();
        let mut i = 0usize;
        while i < buf.len() {
            let Some((key, next)) = read_varint(buf, i) else { break };
            i = next;
            let field = (key >> 3) as u32;
            match key & 7 {
                0 => {
                    let Some((v, next)) = read_varint(buf, i) else { break };
                    i = next;
                    out.fields.push((field, Val::Varint(v)));
                }
                1 => {
                    if i + 8 > buf.len() { break }
                    let v = u64::from_le_bytes(buf[i..i + 8].try_into().unwrap());
                    i += 8;
                    out.fields.push((field, Val::Fixed64(v)));
                }
                2 => {
                    let Some((len, next)) = read_varint(buf, i) else { break };
                    i = next;
                    let end = i.saturating_add(len as usize);
                    if end > buf.len() { break }
                    out.fields.push((field, Val::Bytes(buf[i..end].to_vec())));
                    i = end;
                }
                5 => {
                    if i + 4 > buf.len() { break }
                    let v = u32::from_le_bytes(buf[i..i + 4].try_into().unwrap());
                    i += 4;
                    out.fields.push((field, Val::Fixed32(v)));
                }
                _ => break,
            }
        }
        out
    }

    /// Encodes the message: fields in ascending field-number order, repeated
    /// occurrences of one field keeping their relative order.
    pub fn encode(&self) -> Vec<u8> {
        let mut order: Vec<usize> = (0..self.fields.len()).collect();
        order.sort_by_key(|&i| self.fields[i].0);
        let mut out = Vec::new();
        for i in order {
            let (field, value) = &self.fields[i];
            write_val(&mut out, *field, value);
        }
        out
    }

    /// All length-delimited values of a field.
    pub fn bytes_of(&self, field: u32) -> Vec<&[u8]> {
        self.fields
            .iter()
            .filter_map(|(f, v)| match (f, v) {
                (f2, Val::Bytes(b)) if *f2 == field => Some(b.as_slice()),
                _ => None,
            })
            .collect()
    }

    /// All varint values of a field.
    pub fn varints_of(&self, field: u32) -> Vec<u64> {
        self.fields
            .iter()
            .filter_map(|(f, v)| match (f, v) {
                (f2, Val::Varint(n)) if *f2 == field => Some(*n),
                _ => None,
            })
            .collect()
    }

    /// The first length-delimited value of a field.
    pub fn first_bytes(&self, field: u32) -> Option<&[u8]> {
        self.bytes_of(field).into_iter().next()
    }

    /// The first varint value of a field.
    pub fn first_varint(&self, field: u32) -> Option<u64> {
        self.varints_of(field).into_iter().next()
    }

    /// The first value of a field decoded as a UTF-8 string.
    pub fn first_string(&self, field: u32) -> Option<String> {
        self.first_bytes(field).map(|b| String::from_utf8_lossy(b).into_owned())
    }

    /// Replaces every occurrence of a field with a single length-delimited value.
    pub fn set_bytes(&mut self, field: u32, data: &[u8]) {
        self.remove(field);
        self.push_bytes(field, data);
    }

    /// Replaces every occurrence of a field with a single varint value.
    pub fn set_varint(&mut self, field: u32, value: u64) {
        self.remove(field);
        self.push_varint(field, value);
    }

    /// Replaces every occurrence of a field with a single string value.
    pub fn set_string(&mut self, field: u32, value: &str) {
        self.set_bytes(field, value.as_bytes());
    }

    /// Drops every occurrence of a field.
    pub fn remove(&mut self, field: u32) {
        self.fields.retain(|(f, _)| *f != field);
    }

    /// Appends a length-delimited value.
    pub fn push_bytes(&mut self, field: u32, data: &[u8]) {
        self.fields.push((field, Val::Bytes(data.to_vec())));
    }

    /// Appends a varint value.
    pub fn push_varint(&mut self, field: u32, value: u64) {
        self.fields.push((field, Val::Varint(value)));
    }

    /// Appends a string value.
    pub fn push_string(&mut self, field: u32, value: &str) {
        self.push_bytes(field, value.as_bytes());
    }

    /// Appends a packed float field (ONNX marks "float_data" as packed).
    pub fn push_packed_f32(&mut self, field: u32, values: &[f32]) {
        let mut buf = Vec::new();
        for v in values {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        self.push_bytes(field, &buf);
    }

    /// Appends a packed int32 field.
    ///
    /// A packed repeated *varint* field is a concatenation of varint encoded
    /// values, not of fixed-width ones: 114 takes one byte, 128 takes two.
    /// Reading or writing such a field as fixed-width silently drops the
    /// payload of every 8-bit tensor that keeps its values in "int32_data"
    /// (a quantisation zero point, for instance).
    pub fn push_packed_i32(&mut self, field: u32, values: &[i32]) {
        let mut buf = Vec::new();
        for v in values {
            write_varint(&mut buf, *v as i64 as u64);
        }
        self.push_bytes(field, &buf);
    }

    /// Appends a packed int64 field (varint encoded values).
    pub fn push_packed_i64(&mut self, field: u32, values: &[i64]) {
        let mut buf = Vec::new();
        for v in values {
            write_varint(&mut buf, *v as u64);
        }
        self.push_bytes(field, &buf);
    }

    /// Appends a packed double field (ONNX marks "double_data" as packed).
    pub fn push_packed_f64(&mut self, field: u32, values: &[f64]) {
        let mut buf = Vec::new();
        for v in values {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        self.push_bytes(field, &buf);
    }

    /// Appends a packed uint64 field (varint encoded values).
    pub fn push_packed_u64(&mut self, field: u32, values: &[u64]) {
        let mut buf = Vec::new();
        for v in values {
            write_varint(&mut buf, *v);
        }
        self.push_bytes(field, &buf);
    }
}

/// Writes a base-128 varint into the buffer.
pub fn write_varint(buf: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            buf.push(byte);
            return;
        }
        buf.push(byte | 0x80);
    }
}

/// Decodes a run of varints: the payload of a packed repeated varint field.
pub fn decode_varints(buf: &[u8]) -> Vec<u64> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < buf.len() {
        match read_varint(buf, pos) {
            Some((value, next)) => {
                out.push(value);
                pos = next;
            }
            None => break,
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

/// Writes one decoded field.
fn write_val(out: &mut Vec<u8>, field: u32, value: &Val) {
    match value {
        Val::Varint(v) => put_varint_field(out, field, *v),
        Val::Bytes(b) => put_bytes(out, field, b),
        Val::Fixed64(v) => {
            put_tag(out, field, 1);
            out.extend_from_slice(&v.to_le_bytes());
        }
        Val::Fixed32(v) => {
            put_tag(out, field, 5);
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

// ---------------------------------------------------------------------------
// ONNX data types
// ---------------------------------------------------------------------------

/// ONNX "TensorProto.DataType" values used by the prep tools.
pub const DT_UNDEFINED: i64 = 0;
pub const DT_FLOAT: i64 = 1;
pub const DT_UINT8: i64 = 2;
pub const DT_INT8: i64 = 3;
pub const DT_UINT16: i64 = 4;
pub const DT_INT16: i64 = 5;
pub const DT_INT32: i64 = 6;
pub const DT_INT64: i64 = 7;
pub const DT_STRING: i64 = 8;
pub const DT_BOOL: i64 = 9;
pub const DT_FLOAT16: i64 = 10;
pub const DT_DOUBLE: i64 = 11;
pub const DT_UINT32: i64 = 12;
pub const DT_UINT64: i64 = 13;
pub const DT_BFLOAT16: i64 = 16;

/// "TensorProto.DataLocation" values.
pub const DATA_LOCATION_DEFAULT: i64 = 0;
pub const DATA_LOCATION_EXTERNAL: i64 = 1;

/// "AttributeProto.AttributeType" values.
pub const ATTR_UNDEFINED: u64 = 0;
pub const ATTR_FLOAT: u64 = 1;
pub const ATTR_INT: u64 = 2;
pub const ATTR_STRING: u64 = 3;
pub const ATTR_TENSOR: u64 = 4;
pub const ATTR_GRAPH: u64 = 5;
pub const ATTR_FLOATS: u64 = 6;
pub const ATTR_INTS: u64 = 7;
pub const ATTR_STRINGS: u64 = 8;
pub const ATTR_TENSORS: u64 = 9;
pub const ATTR_GRAPHS: u64 = 10;

/// The number of bytes one element of a data type occupies (0 for strings).
pub fn dtype_size(dtype: i64) -> usize {
    match dtype {
        DT_FLOAT | DT_UINT32 | DT_INT32 => 4,
        DT_FLOAT16 | DT_UINT16 | DT_INT16 | DT_BOOL => 2,
        DT_DOUBLE | DT_UINT64 | DT_INT64 => 8,
        DT_INT8 | DT_UINT8 => 1,
        _ => 0,
    }
}
// ---------------------------------------------------------------------------
// TensorProto
// ---------------------------------------------------------------------------

/// A parsed "TensorProto".
#[derive(Clone, Debug, Default)]
pub struct Tensor {
    pub dims: Vec<i64>,
    pub data_type: i64,
    pub name: String,
    pub raw_data: Option<Vec<u8>>,
    pub float_data: Vec<f32>,
    pub int32_data: Vec<i32>,
    pub int64_data: Vec<i64>,
    pub string_data: Vec<Vec<u8>>,
    pub double_data: Vec<f64>,
    pub uint64_data: Vec<u64>,
    /// "external_data" entries: (key, value) pairs such as ("location", path).
    pub external_data: Vec<(String, String)>,
    pub data_location: i64,
    pub doc_string: Option<String>,
    /// Fields this module does not model, carried verbatim.
    pub extra: Vec<(u32, Val)>,
}

impl Tensor {
    /// Parses a "TensorProto".
    pub fn parse(buf: &[u8]) -> Tensor {
        let msg = Msg::parse(buf);
        let mut t = Tensor::default();
        for (field, value) in &msg.fields {
            match (field, value) {
                (1, Val::Varint(v)) => t.dims.push(*v as i64),
                (2, Val::Varint(v)) => t.data_type = *v as i64,
                (4, Val::Bytes(b)) => {
                    for chunk in b.chunks_exact(4) {
                        t.float_data.push(f32::from_le_bytes(chunk.try_into().unwrap()));
                    }
                }
                (5, Val::Bytes(b)) => {
                    // A packed int32 field is a run of varints.
                    for v in decode_varints(b) {
                        t.int32_data.push(v as i32);
                    }
                }
                (6, Val::Bytes(b)) => t.string_data.push(b.clone()),
                (7, Val::Bytes(b)) => {
                    // A packed int64 field is a run of varints.
                    for v in decode_varints(b) {
                        t.int64_data.push(v as i64);
                    }
                }
                (8, Val::Bytes(b)) => t.name = String::from_utf8_lossy(b).into_owned(),
                (9, Val::Bytes(b)) => t.raw_data = Some(b.clone()),
                (10, Val::Bytes(b)) => {
                    for chunk in b.chunks_exact(8) {
                        t.double_data.push(f64::from_le_bytes(chunk.try_into().unwrap()));
                    }
                }
                (11, Val::Bytes(b)) => {
                    // A packed uint64 field is a run of varints.
                    for v in decode_varints(b) {
                        t.uint64_data.push(v);
                    }
                }
                (12, Val::Bytes(b)) => t.doc_string = Some(String::from_utf8_lossy(b).into_owned()),
                (13, Val::Bytes(b)) => {
                    let entry = Msg::parse(b);
                    let key = entry.first_string(1).unwrap_or_default();
                    let val = entry.first_string(2).unwrap_or_default();
                    t.external_data.push((key, val));
                }
                (14, Val::Varint(v)) => t.data_location = *v as i64,
                (f, v) => t.extra.push((*f, v.clone())),
            }
        }
        // Unpacked variants of the repeated numeric fields (a proto2 writer may
        // emit them one element at a time).
        for (field, value) in &msg.fields {
            match (field, value) {
                (4, Val::Fixed32(v)) => t.float_data.push(f32::from_bits(*v)),
                (5, Val::Varint(v)) => t.int32_data.push(*v as i32),
                (7, Val::Varint(v)) => t.int64_data.push(*v as i64),
                (10, Val::Fixed64(v)) => t.double_data.push(f64::from_bits(*v)),
                (11, Val::Varint(v)) => t.uint64_data.push(*v),
                _ => {}
            }
        }
        t
    }

    /// Serialises the tensor back to a "TensorProto".
    pub fn to_msg(&self) -> Msg {
        let mut m = Msg::default();
        for d in &self.dims {
            m.push_varint(1, *d as u64);
        }
        m.push_varint(2, self.data_type as u64);
        if !self.float_data.is_empty() {
            m.push_packed_f32(4, &self.float_data);
        }
        if !self.int32_data.is_empty() {
            m.push_packed_i32(5, &self.int32_data);
        }
        for s in &self.string_data {
            m.push_bytes(6, s);
        }
        if !self.int64_data.is_empty() {
            m.push_packed_i64(7, &self.int64_data);
        }
        if !self.name.is_empty() {
            m.push_string(8, &self.name);
        }
        if let Some(raw) = &self.raw_data {
            m.push_bytes(9, raw);
        }
        if !self.double_data.is_empty() {
            m.push_packed_f64(10, &self.double_data);
        }
        if !self.uint64_data.is_empty() {
            m.push_packed_u64(11, &self.uint64_data);
        }
        if let Some(doc) = &self.doc_string {
            m.push_string(12, doc);
        }
        for (key, value) in &self.external_data {
            let mut entry = Msg::default();
            entry.push_string(1, key);
            entry.push_string(2, value);
            m.push_bytes(13, &entry.encode());
        }
        if self.data_location != DATA_LOCATION_DEFAULT {
            m.push_varint(14, self.data_location as u64);
        }
        for (f, v) in &self.extra {
            m.fields.push((*f, v.clone()));
        }
        m
    }

    /// The number of elements the tensor's shape implies.
    pub fn element_count(&self) -> usize {
        let mut n = 1usize;
        for d in &self.dims {
            n = n.saturating_mul((*d).max(0) as usize);
        }
        n
    }

    /// A float32 scalar tensor.
    pub fn scalar_f32(name: &str, value: f32) -> Tensor {
        Tensor {
            dims: Vec::new(),
            data_type: DT_FLOAT,
            name: name.to_string(),
            raw_data: Some(value.to_le_bytes().to_vec()),
            ..Tensor::default()
        }
    }

    /// An int64 vector tensor.
    pub fn i64_vec(name: &str, values: &[i64]) -> Tensor {
        let mut raw = Vec::with_capacity(values.len() * 8);
        for v in values {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        Tensor {
            dims: vec![values.len() as i64],
            data_type: DT_INT64,
            name: name.to_string(),
            raw_data: Some(raw),
            ..Tensor::default()
        }
    }

    /// The tensor's payload bytes, read from the external sidecar when the
    /// tensor stores its data outside the model file.
    ///
    /// "base_dir" is the directory the model file lives in; the external
    /// "location" is resolved relative to it (ONNX's rule).
    pub fn resolved_bytes(&self, base_dir: &Path) -> Option<Vec<u8>> {
        if let Some(raw) = &self.raw_data {
            return Some(raw.clone());
        }
        if self.data_location == DATA_LOCATION_EXTERNAL {
            let mut location = None;
            let mut offset = 0u64;
            let mut length = None;
            for (key, value) in &self.external_data {
                match key.as_str() {
                    "location" => { location = Some(value.clone()); }
                    "offset" => { offset = value.parse::<u64>().unwrap_or(0); }
                    "length" => { length = value.parse::<u64>().ok(); }
                    _ => {}
                }
            }
            let location = location?;
            let path = base_dir.join(&location);
            let data = fs::read(&path).ok()?;
            let start = offset as usize;
            let end = match length {
                Some(len) => start + len as usize,
                None => data.len(),
            };
            return data.get(start..end.min(data.len())).map(|s| s.to_vec());
        }
        None
    }

    /// The tensor payload as canonical little-endian bytes, whatever storage
    /// form the tensor uses (raw, external or typed fields).
    pub fn canonical_bytes(&self, base_dir: &Path) -> Option<Vec<u8>> {
        if let Some(bytes) = self.resolved_bytes(base_dir) {
            return Some(bytes);
        }
        // Typed-field storage: encode it the same way raw_data would be.
        if dtype_size(self.data_type) == 0 {
            return None;
        }
        let mut out = Vec::new();
        match self.data_type {
            DT_FLOAT => {
                for v in &self.float_data {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            DT_UINT8 | DT_INT8 => {
                // The narrow types keep their values in "int32_data".
                for v in &self.int32_data {
                    out.push(*v as u8);
                }
            }
            DT_UINT16 | DT_INT16 | DT_BOOL | DT_FLOAT16 | DT_BFLOAT16 => {
                for v in &self.int32_data {
                    out.extend_from_slice(&(*v as u16).to_le_bytes());
                }
            }
            DT_INT32 => {
                for v in &self.int32_data {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            DT_INT64 => {
                for v in &self.int64_data {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            DT_UINT32 => {
                for v in &self.uint64_data {
                    out.extend_from_slice(&(*v as u32).to_le_bytes());
                }
            }
            DT_UINT64 => {
                for v in &self.uint64_data {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            DT_DOUBLE => {
                for v in &self.double_data {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            _ => return None,
        }
        Some(out)
    }
}

// ---------------------------------------------------------------------------
// AttributeProto
// ---------------------------------------------------------------------------

/// The value carried by an "AttributeProto".
#[derive(Clone, Debug)]
pub enum AttrKind {
    Undefined,
    Float(f32),
    Int(i64),
    Str(Vec<u8>),
    Tensor(Tensor),
    Graph(Graph),
    Floats(Vec<f32>),
    Ints(Vec<i64>),
    Strings(Vec<Vec<u8>>),
    Tensors(Vec<Tensor>),
    Graphs(Vec<Graph>),
}

/// A parsed "AttributeProto".
#[derive(Clone, Debug)]
pub struct Attribute {
    pub name: String,
    pub kind: AttrKind,
    /// The declared "AttributeProto.type" (0 when the attribute carries none).
    pub attr_type: u64,
    pub doc_string: Option<String>,
    pub extra: Vec<(u32, Val)>,
}

impl Attribute {
    /// Parses an "AttributeProto".
    pub fn parse(buf: &[u8]) -> Attribute {
        let msg = Msg::parse(buf);
        let mut a = Attribute {
            name: String::new(),
            kind: AttrKind::Undefined,
            attr_type: ATTR_UNDEFINED,
            doc_string: None,
            extra: Vec::new(),
        };
        for (field, value) in &msg.fields {
            match (field, value) {
                (1, Val::Bytes(b)) => a.name = String::from_utf8_lossy(b).into_owned(),
                (2, Val::Fixed32(v)) => a.kind = AttrKind::Float(f32::from_bits(*v)),
                (3, Val::Varint(v)) => a.kind = AttrKind::Int(*v as i64),
                (4, Val::Bytes(b)) => a.kind = AttrKind::Str(b.clone()),
                (5, Val::Bytes(b)) => a.kind = AttrKind::Tensor(Tensor::parse(b)),
                (6, Val::Bytes(b)) => a.kind = AttrKind::Graph(Graph::parse(b)),
                (7, Val::Fixed32(v)) => {
                    if let AttrKind::Floats(vs) = &mut a.kind {
                        vs.push(f32::from_bits(*v));
                    } else {
                        a.kind = AttrKind::Floats(vec![f32::from_bits(*v)]);
                    }
                }
                (8, Val::Varint(v)) => {
                    if let AttrKind::Ints(vs) = &mut a.kind {
                        vs.push(*v as i64);
                    } else {
                        a.kind = AttrKind::Ints(vec![*v as i64]);
                    }
                }
                (9, Val::Bytes(b)) => {
                    if let AttrKind::Strings(vs) = &mut a.kind {
                        vs.push(b.clone());
                    } else {
                        a.kind = AttrKind::Strings(vec![b.clone()]);
                    }
                }
                (10, Val::Bytes(b)) => {
                    if let AttrKind::Tensors(vs) = &mut a.kind {
                        vs.push(Tensor::parse(b));
                    } else {
                        a.kind = AttrKind::Tensors(vec![Tensor::parse(b)]);
                    }
                }
                (11, Val::Bytes(b)) => {
                    if let AttrKind::Graphs(vs) = &mut a.kind {
                        vs.push(Graph::parse(b));
                    } else {
                        a.kind = AttrKind::Graphs(vec![Graph::parse(b)]);
                    }
                }
                (12, Val::Bytes(b)) => {
                    a.doc_string = Some(String::from_utf8_lossy(b).into_owned());
                }
                (20, Val::Varint(v)) => a.attr_type = *v,
                (f, v) => a.extra.push((*f, v.clone())),
            }
        }
        a
    }

    /// Serialises the attribute back to an "AttributeProto".
    pub fn to_msg(&self) -> Msg {
        let mut m = Msg::default();
        m.push_string(1, &self.name);
        match &self.kind {
            AttrKind::Undefined => {}
            AttrKind::Float(v) => {
                m.fields.push((2, Val::Fixed32(v.to_bits())));
            }
            AttrKind::Int(v) => m.push_varint(3, *v as u64),
            AttrKind::Str(v) => m.push_bytes(4, v),
            AttrKind::Tensor(t) => m.push_bytes(5, &t.to_msg().encode()),
            AttrKind::Graph(g) => m.push_bytes(6, &g.encode()),
            AttrKind::Floats(vs) => {
                for v in vs {
                    m.fields.push((7, Val::Fixed32(v.to_bits())));
                }
            }
            AttrKind::Ints(vs) => {
                for v in vs {
                    m.push_varint(8, *v as u64);
                }
            }
            AttrKind::Strings(vs) => {
                for v in vs {
                    m.push_bytes(9, v);
                }
            }
            AttrKind::Tensors(vs) => {
                for v in vs {
                    m.push_bytes(10, &v.to_msg().encode());
                }
            }
            AttrKind::Graphs(vs) => {
                for v in vs {
                    m.push_bytes(11, &v.encode());
                }
            }
        }
        if let Some(doc) = &self.doc_string {
            m.push_string(13, doc);
        }
        if self.attr_type != ATTR_UNDEFINED {
            m.push_varint(20, self.attr_type);
        }
        for (f, v) in &self.extra {
            m.fields.push((*f, v.clone()));
        }
        m
    }

    /// An integer attribute (the shape ONNX's helper.make_attribute writes).
    pub fn int(name: &str, value: i64) -> Attribute {
        Attribute {
            name: name.to_string(),
            kind: AttrKind::Int(value),
            attr_type: ATTR_INT,
            doc_string: None,
            extra: Vec::new(),
        }
    }

    /// A float attribute.
    pub fn float(name: &str, value: f32) -> Attribute {
        Attribute {
            name: name.to_string(),
            kind: AttrKind::Float(value),
            attr_type: ATTR_FLOAT,
            doc_string: None,
            extra: Vec::new(),
        }
    }

    /// A string attribute.
    pub fn string(name: &str, value: &str) -> Attribute {
        Attribute {
            name: name.to_string(),
            kind: AttrKind::Str(value.as_bytes().to_vec()),
            attr_type: ATTR_STRING,
            doc_string: None,
            extra: Vec::new(),
        }
    }

    /// A tensor attribute (ONNX's make_attribute(value, tensor) shape).
    pub fn tensor(name: &str, tensor: Tensor) -> Attribute {
        Attribute {
            name: name.to_string(),
            kind: AttrKind::Tensor(tensor),
            attr_type: ATTR_TENSOR,
            doc_string: None,
            extra: Vec::new(),
        }
    }

    /// A canonical text form of the attribute value, used by the semantic
    /// comparison so that two models can be compared field by field.
    pub fn canonical(&self) -> String {
        match &self.kind {
            AttrKind::Undefined => "undefined".to_string(),
            AttrKind::Float(v) => format!("f32:{}", v.to_bits()),
            AttrKind::Int(v) => format!("i64:{}", v),
            AttrKind::Str(v) => format!("bytes:{:?}", v),
            AttrKind::Tensor(t) => format!("tensor:{}", tensor_canonical(t)),
            AttrKind::Graph(g) => format!("graph:{}", g.canonical()),
            AttrKind::Floats(vs) => {
                let parts: Vec<String> = vs.iter().map(|v| v.to_bits().to_string()).collect();
                format!("floats:[{}]", parts.join(","))
            }
            AttrKind::Ints(vs) => {
                let parts: Vec<String> = vs.iter().map(|v| v.to_string()).collect();
                format!("ints:[{}]", parts.join(","))
            }
            AttrKind::Strings(vs) => {
                let parts: Vec<String> = vs.iter().map(|v| format!("{:?}", v)).collect();
                format!("strings:[{}]", parts.join(","))
            }
            AttrKind::Tensors(vs) => {
                let parts: Vec<String> = vs.iter().map(|t| tensor_canonical(t)).collect();
                format!("tensors:[{}]", parts.join(","))
            }
            AttrKind::Graphs(vs) => {
                let parts: Vec<String> = vs.iter().map(|g| g.canonical()).collect();
                format!("graphs:[{}]", parts.join(","))
            }
        }
    }
}
// ---------------------------------------------------------------------------
// ValueInfoProto / TypeProto
// ---------------------------------------------------------------------------

/// One dimension of a tensor shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dim {
    /// A concrete dimension.
    Value(i64),
    /// A symbolic dimension ("dim_param").
    Param(String),
    /// A dimension ONNX could not resolve.
    Unknown,
}

impl Dim {
    /// The canonical text form used by the semantic comparison.
    pub fn canonical(&self) -> String {
        match self {
            Dim::Value(v) => format!("{}", v),
            Dim::Param(p) => format!("param:{}", p),
            Dim::Unknown => "?".to_string(),
        }
    }

    /// True when the dimension is a concrete number.
    pub fn is_concrete(&self) -> bool {
        matches!(self, Dim::Value(_))
    }
}

/// A parsed "ValueInfoProto" (only the tensor-type form is modelled).
#[derive(Clone, Debug, Default)]
pub struct ValueInfo {
    pub name: String,
    pub elem_type: i64,
    /// "None" when the value carries no shape at all.
    pub shape: Option<Vec<Dim>>,
    /// The raw "TypeProto" bytes when the type is not a tensor type.
    pub raw_type: Option<Vec<u8>>,
    pub doc_string: Option<String>,
    pub extra: Vec<(u32, Val)>,
}

impl ValueInfo {
    /// Parses a "ValueInfoProto".
    pub fn parse(buf: &[u8]) -> ValueInfo {
        let msg = Msg::parse(buf);
        let mut vi = ValueInfo::default();
        for (field, value) in &msg.fields {
            match (field, value) {
                (1, Val::Bytes(b)) => vi.name = String::from_utf8_lossy(b).into_owned(),
                (2, Val::Bytes(b)) => {
                    let type_msg = Msg::parse(b);
                    let mut tensor_type = None;
                    for (f2, v2) in &type_msg.fields {
                        if let (1, Val::Bytes(tt)) = (f2, v2) {
                            tensor_type = Some(tt.clone());
                        }
                    }
                    match tensor_type {
                        Some(tt) => {
                            let tt_msg = Msg::parse(&tt);
                            let mut elem_type = 0i64;
                            let mut shape = None;
                            for (f3, v3) in &tt_msg.fields {
                                match (f3, v3) {
                                    (1, Val::Varint(v)) => elem_type = *v as i64,
                                    (2, Val::Bytes(sh)) => {
                                        let sh_msg = Msg::parse(sh);
                                        let mut dims = Vec::new();
                                        for (f4, v4) in &sh_msg.fields {
                                            if let (1, Val::Bytes(d)) = (f4, v4) {
                                                dims.push(Dimension::parse(d).to_dim());
                                            }
                                        }
                                        shape = Some(dims);
                                    }
                                    _ => {}
                                }
                            }
                            vi.elem_type = elem_type;
                            vi.shape = shape;
                        }
                        None => vi.raw_type = Some(b.clone()),
                    }
                }
                (3, Val::Bytes(b)) => vi.doc_string = Some(String::from_utf8_lossy(b).into_owned()),
                (f, v) => vi.extra.push((*f, v.clone())),
            }
        }
        vi
    }

    /// Serialises the value info back to a "ValueInfoProto".
    pub fn to_msg(&self) -> Msg {
        let mut m = Msg::default();
        m.push_string(1, &self.name);
        let mut type_msg = Msg::default();
        match (&self.raw_type, &self.shape) {
            (Some(raw), _) => {
                type_msg.push_bytes(1, raw);
            }
            (None, shape) => {
                let mut tt = Msg::default();
                tt.push_varint(1, self.elem_type as u64);
                if let Some(dims) = shape {
                    let mut sh = Msg::default();
                    for d in dims {
                        sh.push_bytes(1, &Dimension::from_dim(d).encode());
                    }
                    tt.push_bytes(2, &sh.encode());
                }
                type_msg.push_bytes(1, &tt.encode());
            }
        }
        m.push_bytes(2, &type_msg.encode());
        if let Some(doc) = &self.doc_string {
            m.push_string(3, doc);
        }
        for (f, v) in &self.extra {
            m.fields.push((*f, v.clone()));
        }
        m
    }

    /// True when every dimension of the shape is a concrete number.
    ///
    /// A value info with no shape at all is *not* fully concrete: the prep
    /// tools" "drop the symbolic hints" rule keeps a value info only when
    /// every dimension it declares is a number.
    pub fn fully_concrete(&self) -> bool {
        match &self.shape {
            Some(dims) => dims.iter().all(|d| d.is_concrete()),
            None => false,
        }
    }

    /// The canonical text form of the shape.
    pub fn canonical_shape(&self) -> String {
        match &self.shape {
            None => "noshape".to_string(),
            Some(dims) => {
                let parts: Vec<String> = dims.iter().map(|d| d.canonical()).collect();
                format!("[{}]", parts.join(","))
            }
        }
    }

    /// A tensor value info with the given element type and shape.
    pub fn tensor(name: &str, elem_type: i64, dims: Vec<Dim>) -> ValueInfo {
        ValueInfo {
            name: name.to_string(),
            elem_type,
            shape: Some(dims),
            raw_type: None,
            doc_string: None,
            extra: Vec::new(),
        }
    }
}

/// A parsed "Dimension".
#[derive(Clone, Debug)]
pub struct Dimension {
    pub value: Option<i64>,
    pub param: Option<String>,
    pub denotation: Option<String>,
}

impl Dimension {
    /// Parses a "Dimension".
    pub fn parse(buf: &[u8]) -> Dimension {
        let msg = Msg::parse(buf);
        let mut d = Dimension { value: None, param: None, denotation: None };
        for (field, value) in &msg.fields {
            match (field, value) {
                (1, Val::Varint(v)) => d.value = Some(*v as i64),
                (2, Val::Bytes(b)) => d.param = Some(String::from_utf8_lossy(b).into_owned()),
                (3, Val::Bytes(b)) => d.denotation = Some(String::from_utf8_lossy(b).into_owned()),
                _ => {}
            }
        }
        d
    }

    /// Serialises the dimension.
    pub fn encode(&self) -> Vec<u8> {
        let mut m = Msg::default();
        if let Some(v) = self.value {
            m.push_varint(1, v as u64);
        }
        if let Some(p) = &self.param {
            m.push_string(2, p);
        }
        if let Some(d) = &self.denotation {
            m.push_string(3, d);
        }
        m.encode()
    }

    /// The dimension as the shared "Dim" enum.
    pub fn to_dim(&self) -> Dim {
        if let Some(v) = self.value {
            Dim::Value(v)
        } else if let Some(p) = &self.param {
            Dim::Param(p.clone())
        } else {
            Dim::Unknown
        }
    }

    /// Builds a dimension from the shared "Dim" enum.
    pub fn from_dim(d: &Dim) -> Dimension {
        match d {
            Dim::Value(v) => Dimension { value: Some(*v), param: None, denotation: None },
            Dim::Param(p) => Dimension { value: None, param: Some(p.clone()), denotation: None },
            Dim::Unknown => Dimension { value: None, param: None, denotation: None },
        }
    }
}

// ---------------------------------------------------------------------------
// NodeProto
// ---------------------------------------------------------------------------

/// A parsed "NodeProto".
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub name: String,
    pub op_type: String,
    pub domain: String,
    pub attributes: Vec<Attribute>,
    pub doc_string: Option<String>,
    pub extra: Vec<(u32, Val)>,
}

impl Node {
    /// Parses a "NodeProto".
    pub fn parse(buf: &[u8]) -> Node {
        let msg = Msg::parse(buf);
        let mut n = Node::default();
        for (field, value) in &msg.fields {
            match (field, value) {
                (1, Val::Bytes(b)) => n.inputs.push(String::from_utf8_lossy(b).into_owned()),
                (2, Val::Bytes(b)) => n.outputs.push(String::from_utf8_lossy(b).into_owned()),
                (3, Val::Bytes(b)) => n.name = String::from_utf8_lossy(b).into_owned(),
                (4, Val::Bytes(b)) => n.op_type = String::from_utf8_lossy(b).into_owned(),
                (5, Val::Bytes(b)) => n.attributes.push(Attribute::parse(b)),
                (6, Val::Bytes(b)) => n.doc_string = Some(String::from_utf8_lossy(b).into_owned()),
                (7, Val::Bytes(b)) => n.domain = String::from_utf8_lossy(b).into_owned(),
                (f, v) => n.extra.push((*f, v.clone())),
            }
        }
        n
    }

    /// Serialises the node back to a "NodeProto".
    pub fn to_msg(&self) -> Msg {
        let mut m = Msg::default();
        for i in &self.inputs {
            m.push_string(1, i);
        }
        for o in &self.outputs {
            m.push_string(2, o);
        }
        if !self.name.is_empty() {
            m.push_string(3, &self.name);
        }
        m.push_string(4, &self.op_type);
        for a in &self.attributes {
            m.push_bytes(5, &a.to_msg().encode());
        }
        if let Some(doc) = &self.doc_string {
            m.push_string(6, doc);
        }
        if !self.domain.is_empty() {
            m.push_string(7, &self.domain);
        }
        for (f, v) in &self.extra {
            m.fields.push((*f, v.clone()));
        }
        m
    }

    /// The value of an attribute, if present.
    pub fn attr(&self, name: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|a| a.name == name)
    }

    /// The integer value of an attribute, if present and integral.
    pub fn attr_int(&self, name: &str) -> Option<i64> {
        match &self.attr(name)?.kind {
            AttrKind::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// The integer values of an attribute, if present.
    pub fn attr_ints(&self, name: &str) -> Option<Vec<i64>> {
        match &self.attr(name)?.kind {
            AttrKind::Ints(vs) => Some(vs.clone()),
            _ => None,
        }
    }

    /// A node with the given op type, inputs, outputs, name and attributes.
    pub fn build(
        op_type: &str,
        inputs: &[String],
        outputs: &[String],
        name: &str,
        attributes: Vec<Attribute>,
    ) -> Node {
        Node {
            inputs: inputs.to_vec(),
            outputs: outputs.to_vec(),
            name: name.to_string(),
            op_type: op_type.to_string(),
            domain: String::new(),
            attributes,
            doc_string: None,
            extra: Vec::new(),
        }
    }
}
// ---------------------------------------------------------------------------
// GraphProto
// ---------------------------------------------------------------------------

/// A parsed "GraphProto".
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub name: String,
    pub nodes: Vec<Node>,
    pub initializers: Vec<Tensor>,
    pub inputs: Vec<ValueInfo>,
    pub outputs: Vec<ValueInfo>,
    pub value_infos: Vec<ValueInfo>,
    /// Graph-level fields this module does not model, carried verbatim.
    pub extra: Vec<(u32, Val)>,
}

impl Graph {
    /// Parses a "GraphProto".
    pub fn parse(buf: &[u8]) -> Graph {
        let msg = Msg::parse(buf);
        let mut g = Graph::default();
        for (field, value) in &msg.fields {
            match (field, value) {
                (1, Val::Bytes(b)) => g.nodes.push(Node::parse(b)),
                (2, Val::Bytes(b)) => g.name = String::from_utf8_lossy(b).into_owned(),
                (5, Val::Bytes(b)) => g.initializers.push(Tensor::parse(b)),
                (11, Val::Bytes(b)) => g.inputs.push(ValueInfo::parse(b)),
                (12, Val::Bytes(b)) => g.outputs.push(ValueInfo::parse(b)),
                (13, Val::Bytes(b)) => g.value_infos.push(ValueInfo::parse(b)),
                (f, v) => g.extra.push((*f, v.clone())),
            }
        }
        g
    }

    /// Serialises the graph back to a "GraphProto".
    pub fn encode(&self) -> Vec<u8> {
        let mut m = Msg::default();
        for n in &self.nodes {
            m.push_bytes(1, &n.to_msg().encode());
        }
        if !self.name.is_empty() {
            m.push_string(2, &self.name);
        }
        for t in &self.initializers {
            m.push_bytes(5, &t.to_msg().encode());
        }
        for vi in &self.inputs {
            m.push_bytes(11, &vi.to_msg().encode());
        }
        for vi in &self.outputs {
            m.push_bytes(12, &vi.to_msg().encode());
        }
        for vi in &self.value_infos {
            m.push_bytes(13, &vi.to_msg().encode());
        }
        for (f, v) in &self.extra {
            m.fields.push((*f, v.clone()));
        }
        m.encode()
    }

    /// A canonical text summary of the graph, used by the semantic comparison
    /// and by the human-readable reports.
    pub fn canonical(&self) -> String {
        format!(
            "graph {} nodes={} initializers={} inputs={} outputs={} value_info={}",
            self.name,
            self.nodes.len(),
            self.initializers.len(),
            self.inputs.len(),
            self.outputs.len(),
            self.value_infos.len()
        )
    }
}

// ---------------------------------------------------------------------------
// ModelProto
// ---------------------------------------------------------------------------

/// A parsed "ModelProto".
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub ir_version: i64,
    pub opset_imports: Vec<(String, i64)>,
    pub producer_name: String,
    pub producer_version: String,
    pub domain: String,
    pub model_version: i64,
    pub graph: Graph,
    pub doc_string: Option<String>,
    /// Model-level fields this module does not model, carried verbatim.
    pub extra: Vec<(u32, Val)>,
}

impl Model {
    /// Parses a "ModelProto".
    pub fn parse(buf: &[u8]) -> Model {
        let msg = Msg::parse(buf);
        let mut m = Model::default();
        for (field, value) in &msg.fields {
            match (field, value) {
                (1, Val::Varint(v)) => m.ir_version = *v as i64,
                (2, Val::Bytes(b)) => m.producer_name = String::from_utf8_lossy(b).into_owned(),
                (3, Val::Bytes(b)) => m.producer_version = String::from_utf8_lossy(b).into_owned(),
                (4, Val::Bytes(b)) => m.domain = String::from_utf8_lossy(b).into_owned(),
                (5, Val::Varint(v)) => m.model_version = *v as i64,
                (6, Val::Bytes(b)) => m.doc_string = Some(String::from_utf8_lossy(b).into_owned()),
                (7, Val::Bytes(b)) => m.graph = Graph::parse(b),
                (8, Val::Bytes(b)) => {
                    let op = Msg::parse(b);
                    let domain = op.first_string(1).unwrap_or_default();
                    let version = op.first_varint(2).unwrap_or(0) as i64;
                    m.opset_imports.push((domain, version));
                },
                (f, v) => m.extra.push((*f, v.clone())),
            }
        }
        m
    }

    /// Serialises the model back to a "ModelProto".
    pub fn encode(&self) -> Vec<u8> {
        let mut m = Msg::default();
        m.push_varint(1, self.ir_version as u64);
        if !self.producer_name.is_empty() {
            m.push_string(2, &self.producer_name);
        }
        if !self.producer_version.is_empty() {
            m.push_string(3, &self.producer_version);
        }
        if !self.domain.is_empty() {
            m.push_string(4, &self.domain);
        }
        if self.model_version != 0 {
            m.push_varint(5, self.model_version as u64);
        }
        if let Some(doc) = &self.doc_string {
            m.push_string(6, doc);
        }
        m.push_bytes(7, &self.graph.encode());
        for (domain, version) in &self.opset_imports {
            let mut op = Msg::default();
            if !domain.is_empty() {
                op.push_string(1, domain);
            }
            op.push_varint(2, *version as u64);
            m.push_bytes(8, &op.encode());
        }
        for (f, v) in &self.extra {
            m.fields.push((*f, v.clone()));
        }
        m.encode()
    }

    /// Reads a model from disk.
    pub fn load(path: &Path) -> Result<Model, String> {
        let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        Ok(Model::parse(&bytes))
    }

    /// Writes the model to disk.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        fs::write(path, self.encode()).map_err(|e| format!("cannot write {}: {}", path.display(), e))
    }
}

// ---------------------------------------------------------------------------
// Semantic comparison
// ---------------------------------------------------------------------------

/// The canonical text form of a tensor (name, dtype, dims, payload size).
pub fn tensor_canonical(t: &Tensor) -> String {
    format!(
        "name={} dtype={} dims={:?} raw_len={} external={:?} loc={}",
        t.name,
        t.data_type,
        t.dims,
        t.raw_data.as_ref().map(|b| b.len()).unwrap_or(0),
        t.external_data,
        t.data_location
    )
}

/// Compares two graphs field by field and returns the first difference.
///
/// The comparison is *semantic*: it looks at names, op types, attribute values
/// and tensor payloads, not at the byte layout of the protobuf.
pub fn compare_graphs(a: &Graph, b: &Graph, a_dir: &Path, b_dir: &Path, path: &str) -> Result<(), String> {
    compare_graphs_scoped(a, b, a_dir, b_dir, path, true)
}

/// Same as "compare_graphs", but the "value_info" section can be switched
/// off.
///
/// "value_info" is the one part of a graph that records *inferred* shapes, so
/// it depends on how much shape inference the producer ran, not on what the
/// surgery did. A caller that wants to compare the surgery itself can skip
/// it; a caller that wants the shapes compared leaves it on.
pub fn compare_graphs_scoped(
    a: &Graph,
    b: &Graph,
    a_dir: &Path,
    b_dir: &Path,
    path: &str,
    compare_value_info: bool,
) -> Result<(), String> {
    let prefix = if path.is_empty() { String::new() } else { format!("{}.", path) };
    if a.name != b.name {
        return Err(format!("{}graph.name: {:?} != {:?}", prefix, a.name, b.name));
    }
    if a.nodes.len() != b.nodes.len() {
        return Err(format!("{}node count: {} != {}", prefix, a.nodes.len(), b.nodes.len()));
    }
    for (i, (na, nb)) in a.nodes.iter().zip(b.nodes.iter()).enumerate() {
        let p = format!("{}node[{}]", prefix, i);
        if na.op_type != nb.op_type {
            return Err(format!("{}.op_type: {:?} != {:?}", p, na.op_type, nb.op_type));
        }
        if na.domain != nb.domain {
            return Err(format!("{}.domain: {:?} != {:?}", p, na.domain, nb.domain));
        }
        if na.name != nb.name {
            return Err(format!("{}.name: {:?} != {:?}", p, na.name, nb.name));
        }
        if na.inputs != nb.inputs {
            return Err(format!("{}.inputs: {:?} != {:?}", p, na.inputs, nb.inputs));
        }
        if na.outputs != nb.outputs {
            return Err(format!("{}.outputs: {:?} != {:?}", p, na.outputs, nb.outputs));
        }
        compare_attributes(&na.attributes, &nb.attributes, &p)?;
    }
    if a.initializers.len() != b.initializers.len() {
        return Err(format!(
            "{}initializer count: {} != {}",
            prefix,
            a.initializers.len(),
            b.initializers.len()
        ));
    }
    for (i, (ta, tb)) in a.initializers.iter().zip(b.initializers.iter()).enumerate() {
        let p = format!("{}initializer[{}]", prefix, i);
        if ta.name != tb.name {
            return Err(format!("{}.name: {:?} != {:?}", p, ta.name, tb.name));
        }
        if ta.dims != tb.dims {
            return Err(format!("{}.dims: {:?} != {:?}", p, ta.dims, tb.dims));
        }
        if ta.data_type != tb.data_type {
            return Err(format!("{}.data_type: {} != {}", p, ta.data_type, tb.data_type));
        }
        let bytes_a = ta.canonical_bytes(a_dir);
        let bytes_b = tb.canonical_bytes(b_dir);
        if bytes_a != bytes_b {
            let (la, lb) = (bytes_a.as_ref().map(|b| b.len()), bytes_b.as_ref().map(|b| b.len()));
            return Err(format!("{}.raw bytes differ (len {:?} vs {:?})", p, la, lb));
        }
    }
    compare_value_infos(&a.inputs, &b.inputs, &format!("{}input", prefix))?;
    compare_value_infos(&a.outputs, &b.outputs, &format!("{}output", prefix))?;
    if !compare_value_info {
        return Ok(());
    }
    if a.value_infos.len() != b.value_infos.len() {
        return Err(format!(
            "{}value_info count: {} != {}",
            prefix,
            a.value_infos.len(),
            b.value_infos.len()
        ));
    }
    for (i, (va, vb)) in a.value_infos.iter().zip(b.value_infos.iter()).enumerate() {
        let p = format!("{}value_info[{}]", prefix, i);
        if va.name != vb.name {
            return Err(format!("{}.name: {:?} != {:?}", p, va.name, vb.name));
        }
        if va.elem_type != vb.elem_type {
            return Err(format!("{}.elem_type: {} != {}", p, va.elem_type, vb.elem_type));
        }
        if va.canonical_shape() != vb.canonical_shape() {
            return Err(format!("{}.shape: {} != {}", p, va.canonical_shape(), vb.canonical_shape()));
        }
    }
    Ok(())
}

/// Compares two attribute lists as maps (ONNX attributes are keyed by name).
fn compare_attributes(a: &[Attribute], b: &[Attribute], path: &str) -> Result<(), String> {
    if a.len() != b.len() {
        return Err(format!("{}.attribute count: {} != {}", path, a.len(), b.len()));
    }
    for attr in a {
        let other = b.iter().find(|x| x.name == attr.name);
        match other {
            None => return Err(format!("{}.attribute {:?} missing on the other side", path, attr.name)),
            Some(other) => {
                if attr.canonical() != other.canonical() {
                    return Err(format!(
                        "{}.attribute[{}]: {} != {}",
                        path,
                        attr.name,
                        attr.canonical(),
                        other.canonical()
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Compares two value-info lists (name, element type and shape).
fn compare_value_infos(a: &[ValueInfo], b: &[ValueInfo], path: &str) -> Result<(), String> {
    if a.len() != b.len() {
        return Err(format!("{} count: {} != {}", path, a.len(), b.len()));
    }
    for (i, (va, vb)) in a.iter().zip(b.iter()).enumerate() {
        let p = format!("{}[{}]", path, i);
        if va.name != vb.name {
            return Err(format!("{}.name: {:?} != {:?}", p, va.name, vb.name));
        }
        if va.elem_type != vb.elem_type {
            return Err(format!("{}.elem_type: {} != {}", p, va.elem_type, vb.elem_type));
        }
        if va.canonical_shape() != vb.canonical_shape() {
            return Err(format!("{}.shape: {} != {}", p, va.canonical_shape(), vb.canonical_shape()));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Self test (also the "main" of this example target)
// ---------------------------------------------------------------------------

/// Builds a tiny model, encodes it, decodes it and checks the round trip.
///
/// This is the only "main" this file has: "examples/*.rs" is auto-discovered
/// by Cargo, so a file without a "main" would break the "the whole tree
/// compiles" gate.
fn main() {
    let mut graph = Graph { name: "self_test".to_string(), ..Graph::default() };
    graph.nodes.push(Node::build(
        "Add",
        &["a".to_string(), "b".to_string()],
        &["c".to_string()],
        "add0",
        vec![Attribute::int("keepdims", 1)],
    ));
    graph.initializers.push(Tensor::scalar_f32("a", 1.0));
    graph.initializers.push(Tensor::i64_vec("b", &[1, 2, 3]));
    graph.inputs.push(ValueInfo::tensor("x", DT_FLOAT, vec![Dim::Param("batch".to_string())]));
    graph.outputs.push(ValueInfo::tensor("c", DT_FLOAT, vec![Dim::Value(1)]));
    graph.value_infos.push(ValueInfo::tensor("d", DT_FLOAT, vec![Dim::Unknown]));

    let model = Model {
        ir_version: 10,
        opset_imports: vec![(String::new(), 18)],
        producer_name: "onnx_min_proto".to_string(),
        graph,
        ..Model::default()
    };

    // A packed repeated varint field is a run of *varints*, not a run of
    // fixed-width values: an 8-bit tensor keeps its values in "int32_data",
    // and a quantisation zero point of 114 takes a single byte on the wire.
    // Reading such a field as fixed-width silently drops the payload.
    let zero_point = Tensor {
        dims: vec![2],
        data_type: DT_UINT8,
        name: "zp".to_string(),
        int32_data: vec![114, 0],
        ..Tensor::default()
    };
    let encoded = zero_point.to_msg().encode();
    let back = Tensor::parse(&encoded);
    if back.int32_data != zero_point.int32_data {
        println!(
            "onnx_min_proto self test: FAILED (packed int32 round trip: {:?} != {:?})",
            back.int32_data, zero_point.int32_data
        );
        std::process::exit(1);
    }
    match back.canonical_bytes(Path::new(".")) {
        Some(bytes) if bytes == vec![114u8, 0u8] => {}
        other => {
            println!("onnx_min_proto self test: FAILED (canonical bytes: {:?})", other);
            std::process::exit(1);
        }
    }

    let bytes = model.encode();
    let back = Model::parse(&bytes);
    match compare_graphs(&back.graph, &model.graph, Path::new("."), Path::new("."), "") {
        Ok(()) => println!(
            "onnx_min_proto self test: OK ({} bytes, {} nodes, {} initializers)",
            bytes.len(),
            model.graph.nodes.len(),
            model.graph.initializers.len()
        ),
        Err(problem) => {
            println!("onnx_min_proto self test: FAILED: {}", problem);
            std::process::exit(1);
        }
    }
}
// ---------------------------------------------------------------------------
// The DynamicQuantizeLinear decomposition (shared by the prep tool and the
// verifier, the way the Python verifier imports 'prep-laya-onnx.py')
// ---------------------------------------------------------------------------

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
/// (which is what ONNX's 'Round' does). Returns the number of nodes that were
/// rewritten.
pub fn decompose_dynamic_quantize_linear(graph: &mut Graph) -> usize {
    let hits = graph.nodes.iter().filter(|n| n.op_type == "DynamicQuantizeLinear").count();
    if hits == 0 {
        return 0;
    }
    let mut names: HashSet<String> = HashSet::new();
    for tensor in &graph.initializers {
        names.insert(tensor.name.clone());
    }
    for vi in &graph.inputs {
        names.insert(vi.name.clone());
    }
    for vi in &graph.outputs {
        names.insert(vi.name.clone());
    }
    for node in &graph.nodes {
        for name in node.inputs.iter().chain(node.outputs.iter()) {
            if !name.is_empty() {
                names.insert(name.clone());
            }
        }
    }
    let mut counter: u32 = 0;
    let fresh = |stem: &str, names: &mut HashSet<String>, counter: &mut u32| -> String {
        loop {
            *counter += 1;
            let candidate = format!("{}_{}", stem, counter);
            if !names.contains(&candidate) {
                names.insert(candidate.clone());
                return candidate;
            }
        }
    };
    let zero = fresh("__dql_zero", &mut names, &mut counter);
    let one = fresh("__dql_one", &mut names, &mut counter);
    let qmax = fresh("__dql_qmax", &mut names, &mut counter);
    graph.initializers.push(Tensor::scalar_f32(&zero, 0.0));
    graph.initializers.push(Tensor::scalar_f32(&one, 1.0));
    graph.initializers.push(Tensor::scalar_f32(&qmax, 255.0));

    let mut out_nodes: Vec<Node> = Vec::new();
    for (index, node) in graph.nodes.iter().enumerate() {
        let x = node.inputs.first().cloned().unwrap_or_default();
        let y_scale = node.outputs.get(1).cloned().unwrap_or_default();
        let y = node.outputs.first().cloned().unwrap_or_default();
        let y_zp = node.outputs.get(2).cloned().unwrap_or_default();
        if node.op_type != "DynamicQuantizeLinear" {
            out_nodes.push(node.clone());
            continue;
        }
        let xmin = fresh("__dql_xmin", &mut names, &mut counter);
        let xmax = fresh("__dql_xmax", &mut names, &mut counter);
        let lo = fresh("__dql_lo", &mut names, &mut counter);
        let hi = fresh("__dql_hi", &mut names, &mut counter);
        let range = fresh("__dql_range", &mut names, &mut counter);
        let raw = fresh("__dql_raw", &mut names, &mut counter);
        let no_scale = fresh("__dql_noscale", &mut names, &mut counter);
        let scale = if y_scale.is_empty() { fresh("__dql_scale", &mut names, &mut counter) } else { y_scale.clone() };
        let neglo = fresh("__dql_neglo", &mut names, &mut counter);
        let zp_raw = fresh("__dql_zpraw", &mut names, &mut counter);
        let zp_rnd = fresh("__dql_zprnd", &mut names, &mut counter);
        let zp = fresh("__dql_zp", &mut names, &mut counter);
        let t = fresh("__dql_t", &mut names, &mut counter);
        let r = fresh("__dql_r", &mut names, &mut counter);
        let s = fresh("__dql_s", &mut names, &mut counter);
        let yf = fresh("__dql_yf", &mut names, &mut counter);
        let tag = if node.name.is_empty() { format!("dql{}", index) } else { node.name.clone() };
        let mut sequence: Vec<(&str, Vec<String>, Vec<String>, Vec<Attribute>)> = Vec::new();
        sequence.push(("ReduceMin", vec![x.clone()], vec![xmin.clone()], vec![Attribute::int("keepdims", 0)]));
        sequence.push(("ReduceMax", vec![x.clone()], vec![xmax.clone()], vec![Attribute::int("keepdims", 0)]));
        sequence.push(("Min", vec![xmin.clone(), zero.clone()], vec![lo.clone()], Vec::new()));
        sequence.push(("Max", vec![xmax.clone(), zero.clone()], vec![hi.clone()], Vec::new()));
        sequence.push(("Sub", vec![hi.clone(), lo.clone()], vec![range.clone()], Vec::new()));
        sequence.push(("Div", vec![range.clone(), qmax.clone()], vec![raw.clone()], Vec::new()));
        sequence.push(("Equal", vec![raw.clone(), zero.clone()], vec![no_scale.clone()], Vec::new()));
        sequence.push(("Where", vec![no_scale.clone(), one.clone(), raw.clone()], vec![scale.clone()], Vec::new()));
        sequence.push(("Sub", vec![zero.clone(), lo.clone()], vec![neglo.clone()], Vec::new()));
        sequence.push(("Div", vec![neglo.clone(), scale.clone()], vec![zp_raw.clone()], Vec::new()));
        sequence.push(("Round", vec![zp_raw.clone()], vec![zp_rnd.clone()], Vec::new()));
        sequence.push(("Clip", vec![zp_rnd.clone(), zero.clone(), qmax.clone()], vec![zp.clone()], Vec::new()));
        sequence.push(("Div", vec![x.clone(), scale.clone()], vec![t.clone()], Vec::new()));
        sequence.push(("Round", vec![t.clone()], vec![r.clone()], Vec::new()));
        sequence.push(("Add", vec![r.clone(), zp.clone()], vec![s.clone()], Vec::new()));
        sequence.push(("Clip", vec![s.clone(), zero.clone(), qmax.clone()], vec![yf.clone()], Vec::new()));
        if !y.is_empty() {
            sequence.push(("Cast", vec![yf.clone()], vec![y.clone()], vec![Attribute::int("to", DT_UINT8)]));
        }
        if !y_zp.is_empty() {
            sequence.push(("Cast", vec![zp.clone()], vec![y_zp.clone()], vec![Attribute::int("to", DT_UINT8)]));
        }
        for (step, (op, inputs, outputs, attributes)) in sequence.iter().enumerate() {
            out_nodes.push(Node::build(op, inputs, outputs, &format!("{}__dql{}", tag, step), attributes.clone()));
        }
    }
    graph.nodes = out_nodes;
    hits
}

impl Tensor {
    /// A float32 tensor with an explicit shape.
    pub fn f32_with_dims(name: &str, dims: Vec<i64>, values: &[f32]) -> Tensor {
        let mut raw = Vec::with_capacity(values.len() * 4);
        for value in values {
            raw.extend_from_slice(&value.to_le_bytes());
        }
        Tensor {
            dims,
            data_type: DT_FLOAT,
            name: name.to_string(),
            raw_data: Some(raw),
            ..Tensor::default()
        }
    }
}
