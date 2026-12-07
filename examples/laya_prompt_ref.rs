//! Independent Rust reference for the Laya **prompt grammar**.
//!
//! ## Why this file exists
//!
//! The upstream truth is the **installed Python package** laya 0.3.20 --
//! laya/common.py: serialize_state, render_criterion, render_options,
//! build_sequence. The committed anchor
//! tests/fixtures/laya_prompt_golden.json was produced by that Python
//! implementation and is the **record of the upstream truth**; it must never be
//! overwritten by this tool.
//!
//! This file is a **second, independent implementation** of the same grammar,
//! written from the upstream *semantics* (read out of laya/common.py and
//! laya/onnx_agent.py). It deliberately does **not** import or copy
//! src/decision/prompt.rs (the product implementation): a baseline generated
//! by the product code would compare the product against itself and the
//! judgement would lose its teeth.
//!
//! It writes tests/fixtures/laya_prompt_rust_golden.json (the Rust-produced
//! baseline) and can compare that file against the upstream anchor field by
//! field (--compare).
//!
//! ## What the grammar does (mirrored from upstream)
//!
//! - serialize_state(s)  -- str passes through, anything else becomes
//!   json.dumps(s, ensure_ascii=False).
//! - render_criterion(v) -- str passes through, anything else becomes
//!   json.dumps(v, ensure_ascii=False, separators=(", ", ": "), default=str).
//! - render_options(q)  -- three shapes:
//!   - choice: "<label>" when the criterion is None/"", otherwise
//!     "<label>: <render_criterion(value)>", in **dict insertion order**;
//!   - score:  "level <i>: <render_criterion(value)>";
//!   - noul:   always [false, true], "<label>: <criterion>" or the
//!     fallback sentence when the criterion is None/"".
//! - build_sequence(...) -- [CLS] <type> question: <ins> [SEP] [MASK] opt0
//!   [MASK] opt1 ... [SEP] state [SEP], with the head-budget squeeze, the
//!   48-token per-option cap, left/right state truncation and the
//!   "marker < max_len" filter.
//! - normalise(q) -- mirrors ONNXAgent._to_internal: a choice criterion
//!   that arrives as a list becomes {label: None}; a noul criterion dict
//!   gets lower-cased keys; a non-string ins becomes json.dumps(ins).
//!
//! ## Python-flavoured JSON
//!
//! Python's json.dumps writes ", " between items and ": " after a key.
//! serde_json's compact writer does not, so this file carries its own
//! py_dumps to keep the rendered text byte-identical to the upstream anchor.
//!
//! ## Usage
//!
//!     cargo run --release --example laya_prompt_ref
//!       [--out <path>]            write the Rust baseline (default: tests/fixtures/laya_prompt_rust_golden.json)
//!       [--no-write]              do not write anything
//!       [--compare <anchor.json>] compare against an upstream anchor, field by field
//!       [--tokenizer <path>]      tokenizer.json to load (default: tests/fixtures/laya_test_tokenizer.json)
//!       [--probe]                 print token ids for a few probe strings


// The tokenizers crate is optional in this package (it arrives with the
// "candle" feature), so the whole implementation sits behind that gate.
// Without it the target still COMPILES -- it just refuses to run -- so the
// tree-wide "cargo check --all-targets" gate stays green in a candle-free
// build. The proper Cargo.toml gate is an [[example]] section carrying
// required-features = ["candle"].
#[cfg(feature = "candle")]
mod imp {
    use serde_json::{json, Map, Value};
    use std::path::{Path, PathBuf};
    use tokenizers::Tokenizer;

    const MASK_TOKEN: &str = "[MASK]";
    const CLS_TOKEN: &str = "[CLS]";
    const SEP_TOKEN: &str = "[SEP]";

    /// Per-option token cap enforced by the upstream build_sequence.
    const OPTION_TOKEN_CAP: usize = 48;

    // ---------------------------------------------------------------------------
    // Python-flavoured JSON dumping
    // ---------------------------------------------------------------------------

    /// Quote a string the way Python's json.dumps(..., ensure_ascii=False) does.
    fn py_quote(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{08}' => out.push_str("\\b"),
                '\u{0c}' => out.push_str("\\f"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    /// Format a float the way Python's repr does for the values that matter here.
    ///
    /// Python prints an integral float with a trailing .0 (3.0), Rust's Display
    /// does not (3). No case in the upstream anchor carries a float, so this only
    /// needs to be right for the shapes the grammar can emit.
    fn py_float(f: f64) -> String {
        if f.is_nan() {
            return "NaN".to_string();
        }
        if f.is_infinite() {
            return if f > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
        }
        if f.fract() == 0.0 && f.abs() < 1e16 {
            format!("{:.1}", f)
        } else {
            let s = format!("{}", f);
            // Python renders exponents with an explicit sign: 1e+30.
            if let Some(pos) = s.find('e') {
                let (mantissa, exp) = s.split_at(pos);
                let exp = &exp[1..];
                if exp.starts_with('-') {
                    format!("{}e-{}", mantissa, &exp[1..])
                } else {
                    format!("{}e+{}", mantissa, exp)
                }
            } else {
                s
            }
        }
    }

    /// json.dumps(value, ensure_ascii=False) with Python's default separators.
    fn py_dumps(value: &Value) -> String {
        match value {
            Value::Null => "null".to_string(),
            Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    i.to_string()
                } else if let Some(u) = n.as_u64() {
                    u.to_string()
                } else {
                    py_float(n.as_f64().unwrap_or(f64::NAN))
                }
            }
            Value::String(s) => py_quote(s),
            Value::Array(items) => {
                let parts: Vec<String> = items.iter().map(py_dumps).collect();
                format!("[{}]", parts.join(", "))
            }
            Value::Object(map) => {
                let parts: Vec<String> = map
                    .iter()
                    .map(|(k, v)| format!("{}: {}", py_quote(k), py_dumps(v)))
                    .collect();
                format!("{{{}}}", parts.join(", "))
            }
        }
    }

    // ---------------------------------------------------------------------------
    // The upstream grammar
    // ---------------------------------------------------------------------------

    /// laya.common.serialize_state
    fn serialize_state(state: &Value) -> String {
        match state {
            Value::String(s) => s.clone(),
            other => py_dumps(other),
        }
    }

    /// laya.common.render_criterion
    fn render_criterion(value: &Value) -> String {
        match value {
            Value::String(s) => s.clone(),
            other => py_dumps(other),
        }
    }

    /// Python's "value is None or value == """ -- only None and the empty string
    /// count as "no description". 0 and False are legitimate criteria.
    fn is_empty_criterion(value: &Value) -> bool {
        match value {
            Value::Null => true,
            Value::String(s) => s.is_empty(),
            _ => false,
        }
    }

    /// Python's truthiness of a JSON-shaped value (used by upstream's
    /// "crit = crit or {}"): null / false / 0 / "" / [] / {} are falsy.
    fn is_truthy(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
            Value::String(s) => !s.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
        }
    }

    /// laya.common._resolve_noul_labels
    fn resolve_noul_labels(labels: Option<&Value>) -> Result<(String, String), String> {
        const DEFAULT: (&str, &str) = ("false", "true");
        let Some(labels) = labels else {
            return Ok((DEFAULT.0.to_string(), DEFAULT.1.to_string()));
        };
        let Some(map) = labels.as_object() else {
            return Err("noul labels must map exactly 'false' and 'true' to distinct non-empty strings".into());
        };
        let mut keys: Vec<&String> = map.keys().collect();
        keys.sort();
        if keys.len() != 2 || keys[0] != "false" || keys[1] != "true" {
            return Err("noul labels must map exactly 'false' and 'true' to distinct non-empty strings".into());
        }
        let false_label = map["false"].as_str().ok_or_else(|| {
            "noul labels must map exactly 'false' and 'true' to distinct non-empty strings".to_string()
        })?;
        let true_label = map["true"].as_str().ok_or_else(|| {
            "noul labels must map exactly 'false' and 'true' to distinct non-empty strings".to_string()
        })?;
        let false_label = false_label.trim();
        let true_label = true_label.trim();
        if false_label.is_empty() || true_label.is_empty() || false_label == true_label {
            return Err("noul labels must map exactly 'false' and 'true' to distinct non-empty strings".into());
        }
        Ok((false_label.to_string(), true_label.to_string()))
    }

    /// laya.common.render_options
    fn render_options(q: &Value) -> Result<Vec<String>, String> {
        let t = q
            .get("t")
            .and_then(Value::as_str)
            .ok_or("question has no type")?;
        let crit = q.get("crit").cloned().unwrap_or(Value::Null);
        if t != "noul" && q.get("labels").is_some() {
            return Err("labels is only supported for noul questions".into());
        }
        match t {
            "choice" => {
                let map = crit
                    .as_object()
                    .ok_or("choice criteria must be a mapping")?;
                Ok(map
                    .iter()
                    .map(|(k, v)| {
                        if is_empty_criterion(v) {
                            k.clone()
                        } else {
                            format!("{}: {}", k, render_criterion(v))
                        }
                    })
                    .collect())
            }
            "score" => {
                let items = crit
                    .as_array()
                    .ok_or("score criteria must be a list")?;
                Ok(items
                    .iter()
                    .enumerate()
                    .map(|(i, c)| format!("level {}: {}", i, render_criterion(c)))
                    .collect())
            }
            "noul" => {
                // Upstream: "crit = crit or {}" -- a falsy criterion (null, an
                // empty mapping, an empty list, "", 0, false) becomes an empty
                // mapping before the two lookups.
                let map = if !is_truthy(&crit) {
                    Map::new()
                } else {
                    match crit {
                        Value::Object(m) => m,
                        _ => return Err("noul criteria must be a mapping".into()),
                    }
                };
                let (false_label, true_label) = resolve_noul_labels(q.get("labels"))?;
                let false_crit = map.get("false").cloned().unwrap_or(Value::Null);
                let true_crit = map.get("true").cloned().unwrap_or(Value::Null);
                Ok(vec![
                    format!(
                        "{}: {}",
                        false_label,
                        if is_empty_criterion(&false_crit) {
                            "no, the statement does not hold".to_string()
                        } else {
                            render_criterion(&false_crit)
                        }
                    ),
                    format!(
                        "{}: {}",
                        true_label,
                        if is_empty_criterion(&true_crit) {
                            "yes, the statement holds".to_string()
                        } else {
                            render_criterion(&true_crit)
                        }
                    ),
                ])
            }
            other => Err(format!("unknown question type {:?}", other)),
        }
    }

    /// Mirrors ONNXAgent._to_internal (as spelled out by the upstream generator):
    /// a choice criterion that arrives as a list becomes {label: None}, a noul
    /// criterion dict gets lower-cased keys, and a non-string ins is serialized.
    fn normalise(q_raw: &Value) -> Value {
        let mut q = q_raw.clone();
        let t = q
            .get("t")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let crit = q.get("crit").cloned().unwrap_or(Value::Null);
        let crit = match (t.as_str(), &crit) {
            ("choice", Value::Array(items)) => {
                let mut map = Map::new();
                for item in items {
                    let key = match item {
                        Value::String(s) => s.clone(),
                        other => py_dumps(other),
                    };
                    map.insert(key, Value::Null);
                }
                Value::Object(map)
            }
            ("noul", Value::Object(map)) => {
                let mut out = Map::new();
                for (k, v) in map {
                    out.insert(k.to_lowercase(), v.clone());
                }
                Value::Object(out)
            }
            _ => crit,
        };
        if let Some(map) = q.as_object_mut() {
            map.insert("crit".to_string(), crit);
        }
        let ins = q.get("ins").cloned().unwrap_or(Value::Null);
        if !ins.is_string() {
            let text = py_dumps(&ins);
            if let Some(map) = q.as_object_mut() {
                map.insert("ins".to_string(), Value::String(text));
            }
        }
        q
    }

    // ---------------------------------------------------------------------------
    // Tokenizer shim
    // ---------------------------------------------------------------------------

    /// The tiny surface build_sequence needs from a tokenizer.
    struct Shim {
        tok: Tokenizer,
        mask_id: u32,
        cls_id: u32,
        sep_id: u32,
    }

    impl Shim {
        fn load(path: &Path) -> Result<Self, String> {
            let tok = Tokenizer::from_file(path)
                .map_err(|e| format!("cannot load tokenizer {}: {}", path.display(), e))?;
            let mask_id = tok
                .token_to_id(MASK_TOKEN)
                .ok_or_else(|| format!("tokenizer has no {}", MASK_TOKEN))?;
            let cls_id = tok
                .token_to_id(CLS_TOKEN)
                .ok_or_else(|| format!("tokenizer has no {}", CLS_TOKEN))?;
            let sep_id = tok
                .token_to_id(SEP_TOKEN)
                .ok_or_else(|| format!("tokenizer has no {}", SEP_TOKEN))?;
            Ok(Shim {
                tok,
                mask_id,
                cls_id,
                sep_id,
            })
        }

        /// encode(text, add_special_tokens=False) -- no special tokens are added.
        fn encode(&self, text: &str) -> Vec<u32> {
            self.tok
                .encode(text, false)
                .map(|e| e.get_ids().to_vec())
                .unwrap_or_default()
        }
    }

    // ---------------------------------------------------------------------------
    // build_sequence
    // ---------------------------------------------------------------------------

    /// laya.common.build_sequence
    fn build_sequence(
        shim: &Shim,
        state: &Value,
        q: &Value,
        max_len: usize,
        head_max_len: usize,
        option_order: Option<&[usize]>,
        truncate_left: bool,
    ) -> Result<(Vec<u32>, Vec<usize>), String> {
        let opts = render_options(q)?;
        let order: Vec<usize> = match option_order {
            Some(o) => o.to_vec(),
            None => (0..opts.len()).collect(),
        };
        let qtype = q.get("t").and_then(Value::as_str).unwrap_or_default();
        let ins = q
            .get("ins")
            .and_then(Value::as_str)
            .ok_or("question has no instructions")?
            .replace(MASK_TOKEN, " ");

        let head_text = format!("{} question: {}", qtype, ins);
        let mut head_ids = shim.encode(&head_text);

        let mut opt_ids: Vec<Vec<u32>> = Vec::with_capacity(order.len());
        for i in order {
            let text = format!(" {}", opts[i].replace(MASK_TOKEN, " "));
            // The upstream shim encodes the whole text and then keeps the first
            // max_length tokens -- truncation happens after encoding.
            let mut tokens = shim.encode(&text);
            tokens.truncate(OPTION_TOKEN_CAP);
            let mut with_mask = Vec::with_capacity(tokens.len() + 1);
            with_mask.push(shim.mask_id);
            with_mask.extend(tokens);
            opt_ids.push(with_mask);
        }

        let sum = |opts: &Vec<Vec<u32>>| opts.iter().map(|o| o.len() as i64).sum::<i64>();
        let mut opt_budget = head_max_len as i64 - sum(&opt_ids);
        if opt_budget < 16 {
            let per = std::cmp::max(
                4,
                (head_max_len as i64 - 16).div_euclid(std::cmp::max(1, opt_ids.len() as i64)),
            );
            for o in opt_ids.iter_mut() {
                o.truncate(per as usize);
            }
            opt_budget = head_max_len as i64 - sum(&opt_ids);
        }
        let head_keep = std::cmp::max(8, opt_budget) as usize;
        head_ids.truncate(head_keep);

        let mut ids: Vec<u32> = Vec::with_capacity(max_len);
        ids.push(shim.cls_id);
        ids.extend(head_ids.iter().copied());
        ids.push(shim.sep_id);

        let mut markers: Vec<usize> = Vec::with_capacity(opt_ids.len());
        for o in &opt_ids {
            markers.push(ids.len());
            ids.extend(o.iter().copied());
        }
        ids.push(shim.sep_id);

        let room = std::cmp::max(0, max_len as i64 - ids.len() as i64 - 1) as usize;
        let state_text = serialize_state(state).replace(MASK_TOKEN, " ");
        let state_ids = shim.encode(&state_text);
        let st: Vec<u32> = if truncate_left {
            let start = std::cmp::max(0, state_ids.len() as i64 - room as i64) as usize;
            state_ids[start..].to_vec()
        } else {
            let end = std::cmp::min(room, state_ids.len());
            state_ids[..end].to_vec()
        };
        ids.extend(st);
        ids.push(shim.sep_id);
        ids.truncate(max_len);

        let markers = markers
            .into_iter()
            .filter(|m| *m < max_len)
            .collect::<Vec<usize>>();

        Ok((ids, markers))
    }

    // ---------------------------------------------------------------------------
    // The case table (mirrors the upstream generator's CASES)
    // ---------------------------------------------------------------------------

    struct Case {
        name: String,
        state: Value,
        q_raw: Value,
        option_order: Option<Vec<usize>>,
        truncate_left: bool,
        max_len: usize,
        head_max_len: usize,
    }

    fn cases() -> Vec<Case> {
        let long_state: String = (0..400)
            .map(|i| format!("word{}", i))
            .collect::<Vec<_>>()
            .join(" ");
        let many_words: String = (0..400)
            .map(|i| format!("w{}", i))
            .collect::<Vec<_>>()
            .join(" ");
        let many_options: Map<String, Value> = (0..12)
            .map(|i| (format!("k{}", i), Value::Null))
            .collect();

        vec![
            // --- rendering: criteria shapes and option order ---------------------
            Case {
                name: "choice_rubric_keeps_json_input_order".into(),
                state: json!("The customer wants a refund."),
                q_raw: json!({
                    "t": "choice",
                    "ins": "Which action should the agent take?",
                    "crit": {"zebra": null, "apple": "give money back", "mango": 0, "kiwi": false}
                }),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "choice_list_criteria_are_bare_labels".into(),
                state: json!("ok"),
                q_raw: json!({"t": "choice", "ins": "Pick", "crit": ["refund", "cancel", "escalate"]}),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "choice_structured_criterion_renders_as_json".into(),
                state: json!("ok"),
                q_raw: json!({"t": "choice", "ins": "Pick", "crit": {"a": {"weight": 3, "desc": "x"}}}),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "score_levels".into(),
                state: json!("The reply was curt."),
                q_raw: json!({"t": "score", "ins": "Rate the tone", "crit": ["rude", "neutral", "warm"]}),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "noul_default_labels".into(),
                state: json!("The user has verified their email."),
                q_raw: json!({"t": "noul", "ins": "The user is verified", "crit": null}),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "noul_criteria_and_mixed_case_keys".into(),
                state: json!("ok"),
                q_raw: json!({
                    "t": "noul",
                    "ins": "Ship it?",
                    "crit": {"True": "the tests pass", "False": "the tests fail"}
                }),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "noul_custom_labels".into(),
                state: json!("ok"),
                q_raw: json!({
                    "t": "noul",
                    "ins": "Escalate?",
                    "crit": null,
                    "labels": {"false": "nope", "true": "yep"}
                }),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            // --- grammar details -------------------------------------------------
            Case {
                name: "mask_tokens_are_stripped_from_ins_and_options".into(),
                state: json!("state with a [MASK] in it"),
                q_raw: json!({
                    "t": "choice",
                    "ins": "has [MASK] inside",
                    "crit": {"a[MASK]b": null, "c": null}
                }),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "option_order_permutes_the_markers".into(),
                state: json!("ok"),
                q_raw: json!({"t": "choice", "ins": "Pick", "crit": {"a": null, "b": null, "c": null}}),
                option_order: Some(vec![2, 0, 1]),
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "structured_state_serializes_to_json".into(),
                state: json!({"user": "kim", "score": 3, "tags": ["a", "b"]}),
                q_raw: json!({"t": "choice", "ins": "Pick", "crit": {"a": null, "b": null}}),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "structured_instructions_serialized_by_to_internal".into(),
                state: json!("ok"),
                q_raw: json!({
                    "t": "choice",
                    "ins": {"goal": "ship", "tone": "warm"},
                    "crit": {"a": null, "b": null}
                }),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "list_state_truncates_left".into(),
                state: json!(["e5", "e4", "e3", "e2", "e1"]),
                q_raw: json!({"t": "choice", "ins": "Pick", "crit": {"a": null, "b": null}}),
                option_order: None,
                truncate_left: true,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "list_state_truncates_right_when_asked".into(),
                state: json!(["e5", "e4", "e3", "e2", "e1"]),
                q_raw: json!({"t": "choice", "ins": "Pick", "crit": {"a": null, "b": null}}),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            // --- budget paths ----------------------------------------------------
            Case {
                name: "long_options_squeeze_the_instruction_budget".into(),
                state: json!("s"),
                q_raw: json!({
                    "t": "score",
                    "ins": "a long instruction that has to give up budget to the options below it",
                    "crit": [
                        format!("level criterion with a very long description {}", "filler ".repeat(20)),
                        format!("another long level criterion {}", "padding ".repeat(20)),
                        format!("third {}", "more ".repeat(20))
                    ]
                }),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
            Case {
                name: "long_state_is_truncated_from_the_left".into(),
                state: json!(long_state),
                q_raw: json!({"t": "choice", "ins": "Pick", "crit": {"a": null, "b": null}}),
                option_order: None,
                truncate_left: true,
                max_len: 96,
                head_max_len: 48,
            },
            Case {
                name: "markers_beyond_max_len_are_dropped".into(),
                state: json!(many_words),
                q_raw: json!({
                    "t": "choice",
                    "ins": "Pick one of many",
                    "crit": many_options
                }),
                option_order: None,
                truncate_left: false,
                max_len: 32,
                head_max_len: 64,
            },
            Case {
                name: "short_sequence_is_not_padded".into(),
                state: json!("hi"),
                q_raw: json!({"t": "noul", "ins": "ok", "crit": null}),
                option_order: None,
                truncate_left: false,
                max_len: 512,
                head_max_len: 192,
            },
        ]
    }

    // ---------------------------------------------------------------------------
    // Driver
    // ---------------------------------------------------------------------------

    fn manifest_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    pub fn run() {
        let mut out_path = manifest_dir().join("tests/fixtures/laya_prompt_rust_golden.json");
        let mut tokenizer_path = manifest_dir().join("tests/fixtures/laya_test_tokenizer.json");
        let mut compare: Option<PathBuf> = None;
        let mut write = true;
        let mut probe = false;

        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--out" => {
                    i += 1;
                    out_path = PathBuf::from(args.get(i).cloned().unwrap_or_default());
                }
                "--tokenizer" => {
                    i += 1;
                    tokenizer_path = PathBuf::from(args.get(i).cloned().unwrap_or_default());
                }
                "--compare" => {
                    i += 1;
                    compare = Some(PathBuf::from(args.get(i).cloned().unwrap_or_default()));
                }
                "--no-write" => write = false,
                "--probe" => probe = true,
                other => {
                    eprintln!("unknown argument: {}", other);
                    std::process::exit(2);
                }
            }
            i += 1;
        }

        let shim = match Shim::load(&tokenizer_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("FATAL: {}", e);
                std::process::exit(2);
            }
        };

        if probe {
            for text in [
                "foo",
                " foo",
                "hello world",
                "a[MASK]b",
                "x y z",
                "level 0: rude",
                "{\"user\": \"kim\", \"score\": 3}",
            ] {
                let ids = shim.encode(text);
                println!("probe {:?} -> {:?}", text, ids);
            }
        }

        let mut records: Vec<Value> = Vec::new();
        for case in cases() {
            let q = normalise(&case.q_raw);
            let (ids, markers) = build_sequence(
                &shim,
                &case.state,
                &q,
                case.max_len,
                case.head_max_len,
                case.option_order.as_deref(),
                case.truncate_left,
            )
            .unwrap_or_else(|e| {
                eprintln!("FATAL: case {}: {}", case.name, e);
                std::process::exit(2);
            });

            let rendered_options = render_options(&q).unwrap_or_else(|e| {
                eprintln!("FATAL: case {}: {}", case.name, e);
                std::process::exit(2);
            });

            records.push(json!({
                "name": case.name,
                "qtype": q.get("t").cloned().unwrap_or(Value::Null),
                "q": q,
                "q_raw": case.q_raw,
                "state": case.state,
                "option_order": case.option_order,
                "truncate_left": case.truncate_left,
                "max_len": case.max_len,
                "head_max_len": case.head_max_len,
                "rendered_options": rendered_options,
                "state_text": serialize_state(&case.state),
                "input_ids": ids,
                "marker_pos": markers,
            }));
        }

        let doc = json!({
            "generator": "examples/laya_prompt_ref.rs",
            "reference": "laya.common.build_sequence (independent Rust re-implementation)",
            "tokenizer": tokenizer_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| tokenizer_path.to_string_lossy().to_string()),
            "cases": records,
        });

        if write {
            let text = serde_json::to_string_pretty(&doc).unwrap_or_else(|e| {
                eprintln!("FATAL: cannot serialize baseline: {}", e);
                std::process::exit(2);
            });
            if let Some(parent) = out_path.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    eprintln!("FATAL: cannot create {}: {}", parent.display(), e);
                    std::process::exit(2);
                }
            }
            if let Err(e) = std::fs::write(&out_path, format!("{}\n", text)) {
                eprintln!("FATAL: cannot write {}: {}", out_path.display(), e);
                std::process::exit(2);
            }
            println!("wrote {}", out_path.display());
        }

        if let Some(anchor_path) = compare {
            let anchor_text = match std::fs::read_to_string(&anchor_path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("FATAL: cannot read anchor {}: {}", anchor_path.display(), e);
                    std::process::exit(2);
                }
            };
            let anchor: Value = match serde_json::from_str(&anchor_text) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("FATAL: anchor is not valid JSON: {}", e);
                    std::process::exit(2);
                }
            };
            let anchor_cases = anchor
                .get("cases")
                .and_then(Value::as_array)
                .unwrap_or_else(|| {
                    eprintln!("FATAL: anchor has no cases");
                    std::process::exit(2);
                });
            let rust_cases = doc.get("cases").and_then(Value::as_array).cloned().unwrap_or_default();

            let mut failures = 0usize;
            for (idx, rust_case) in rust_cases.iter().enumerate() {
                let name = rust_case.get("name").and_then(Value::as_str).unwrap_or("?");
                let Some(anchor_case) = anchor_cases.get(idx) else {
                    println!("case {}/{} {}: MISSING in anchor", idx + 1, rust_cases.len(), name);
                    failures += 1;
                    continue;
                };
                let anchor_name = anchor_case.get("name").and_then(Value::as_str).unwrap_or("?");
                let mut marks: Vec<String> = Vec::new();
                let mut bad = false;
                for field in ["rendered_options", "state_text", "input_ids", "marker_pos"] {
                    let a = anchor_case.get(field);
                    let b = rust_case.get(field);
                    if a == b {
                        marks.push(format!("{}=OK", field));
                    } else {
                        marks.push(format!("{}=DIFF", field));
                        bad = true;
                    }
                }
                if bad {
                    failures += 1;
                }
                println!(
                    "case {}/{} {}: anchor={} {}",
                    idx + 1,
                    rust_cases.len(),
                    name,
                    anchor_name,
                    marks.join(" ")
                );
            }
            if anchor_cases.len() != rust_cases.len() {
                failures += 1;
                println!(
                    "FAIL: case count differs: anchor {} vs rust {}",
                    anchor_cases.len(),
                    rust_cases.len()
                );
            }
            if failures == 0 {
                println!("OK: all {} cases match the anchor field by field", rust_cases.len());
            } else {
                println!("FAIL: {} case(s) differ", failures);
                std::process::exit(1);
            }
        }
    }

}

#[cfg(feature = "candle")]
fn main() {
    imp::run();
}

#[cfg(not(feature = "candle"))]
fn main() {
    eprintln!(
        "laya_prompt_ref needs the 'candle' feature (it brings in the 'tokenizers' crate)."
    );
    std::process::exit(2);
}
