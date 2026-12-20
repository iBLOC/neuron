// build.rs — neuron
//
// Force-link MNN's Vulkan self-registering translation units on Android.
//
// Why this is needed
// ------------------
// MNN registers its Vulkan backend through a file-scope static initializer in
// source/backend/vulkan/runtime/VulkanRuntime.cpp:
//
//     static bool gResistor = []() {
//         MNNInsertExtraRuntimeCreator(MNN_FORWARD_VULKAN, ...);
//         return true;
//     }();
//
// A static archive only pulls in an object file when something references it, so
// the linker drops that translation unit, MNNGetExtraRuntimeCreator() returns
// nullptr, and every operator silently falls back to CPU (MNN's "Can't Find type
// 7 backend, use 0 instead"). Measured on the product binary: the Vulkan symbols
// were present only in the "image" variant build, and the buffer variant that
// carries the LLM operators had vkCreateInstance == 0.
//
// Whole-archive linking is not an option: mnn-rs-sys compiles MNN's sources into
// an rlib, so "-Wl,--whole-archive -lmnn" collides with the rlib's own copies
// (ld.lld: error: duplicate symbol: MNN::Transformer::Tokenizer::cache_special_tokens).
//
// The portable fix is to force one strong symbol per self-registering translation
// unit with "-Wl,--undefined=<sym>". The anchor list is generated from the exact
// libmnn.a that gets linked; see scripts/gen-mnn-vulkan-anchors.mjs for the
// selection rule and how to regenerate it.

use std::env;

const ANCHORS: &str = include_str!("mnn-vulkan-anchors.txt");

// ---------------------------------------------------------------------------
// 构建指纹 ＋ 引擎版本（2026-12-20「最优引擎推荐」那一刀）
// ---------------------------------------------------------------------------
//
// 推荐必须带版本戳（引擎版本／模型版本／平台／构建指纹）⇒ ⇒ 其中「构建」与
// 「引擎版本」这两样**只有 build.rs 说得准** ⇒ ⇒ 在这里算出来、编进产物 ⇒ ⇒
// 运行时就有一个可读回的确定值。
//
// ⚠️ **为什么指纹里含引擎 crate 的版本**：引擎是**编进** neuron 的 ⇒ ⇒ 引擎升了
// 版本 ⇒ 产物就变了 ⇒ ⇒ 「引擎版本变了 ⇒ 这条推荐过期了」这条规则**不需要**运行时
// 去问引擎自己 ⇒ ⇒ 一条规则同时管住「引擎版本」与「构建」两样。

/// **引擎实现 ⇒ 它背后那个 crate**（版本戳要按**真版本**说话）。
const ENGINE_CRATES: &[(&str, &[&str])] = &[
    ("candle", &["candle-core", "candle-nn", "candle-transformers"]),
    ("llamacpp", &["llama-cpp-2"]),
    ("mistralrs", &["mistralrs", "mistralrs-core"]),
    ("litert", &["litert-lm"]),
    ("mnn", &["mnn-rs"]),
    ("ort", &["ort"]),
    ("tract", &["tract-onnx"]),
    ("sherpa", &["sherpa-onnx-sys"]),
];

/// 从 Cargo.lock 里读出某个 crate 的版本（读不到 ⇒ None ⇒ **不编数字**）。
fn lock_version(lock: &str, name: &str) -> Option<String> {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == format!("name = \"{name}\"") {
            for l in lines.by_ref() {
                let l = l.trim();
                if let Some(rest) = l.strip_prefix("version = \"") {
                    return rest.split('"').next().map(|s| s.to_string());
                }
            }
            return None;
        }
    }
    None
}

/// FNV-1a 128 位（两条 64 位 lane）—— 指纹用，**不是**安全哈希 ⇒ ⇒ 不引依赖。
fn fnv128(data: &str) -> String {
    let mut a: u64 = 0xcbf2_9ce4_8422_2325;
    let mut b: u64 = 0x9dc5_bb5a_1f2d_04b5;
    for byte in data.as_bytes() {
        a ^= *byte as u64;
        a = a.wrapping_mul(0x0000_0100_0000_01b3);
        b ^= *byte as u64;
        b = b.wrapping_mul(0x0000_0100_0000_01b3);
        b ^= a >> 27;
    }
    format!("{a:016x}{b:016x}")
}

/// 把**构建指纹**与**引擎版本**编进产物 —— 推荐面的版本戳靠它们。
fn emit_build_stamp() {
    println!("cargo:rerun-if-changed=Cargo.lock");

    let lock = std::fs::read_to_string("Cargo.lock").unwrap_or_default();
    let mut engines: Vec<(String, String)> = Vec::new();
    for (engine, crates) in ENGINE_CRATES {
        let mut parts: Vec<String> = Vec::new();
        for c in *crates {
            if let Some(v) = lock_version(&lock, c) {
                parts.push(format!("{c} {v}"));
            }
        }
        if !parts.is_empty() {
            engines.push(((*engine).to_string(), parts.join(" + ")));
        }
    }

    let mut features: Vec<String> = env::vars()
        .filter_map(|(k, _)| k.strip_prefix("CARGO_FEATURE_").map(|f| f.to_string()))
        .collect();
    features.sort();

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let profile = if env::var("CARGO_CFG_DEBUG_ASSERTIONS").as_deref() == Ok("true") {
        "debug"
    } else {
        "release"
    };
    let engines_json = {
        let body: Vec<String> = engines
            .iter()
            .map(|(k, v)| format!("\"{k}\":\"{v}\""))
            .collect();
        format!("{{{}}}", body.join(","))
    };

    let material = format!(
        "neuron|{version}|{profile}|{}|{}",
        features.join(","),
        engines_json
    );
    let fingerprint = fnv128(&material);

    println!("cargo:rustc-env=NEURON_BUILD_FINGERPRINT={fingerprint}");
    println!("cargo:rustc-env=NEURON_ENGINE_VERSIONS={engines_json}");
    println!("cargo:rustc-env=NEURON_BUILD_PROFILE={profile}");
    println!("cargo:rustc-env=NEURON_BUILD_FEATURES={}", features.join(","));
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=mnn-vulkan-anchors.txt");

    // ⚠️ **先出指纹，再谈 Android** —— 指纹在所有平台上都要（推荐面到处都能答）。
    emit_build_stamp();

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "android" {
        return;
    }
    // The anchors only exist when MNN is built with MNN_VULKAN=ON, i.e. when the
    // "mnn-vulkan" feature is on. Emitting them otherwise would break the link.
    if env::var("CARGO_FEATURE_MNN_VULKAN").is_err() {
        return;
    }

    let mut count = 0usize;
    for line in ANCHORS.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // -bins: every binary target of this package (examples/neuron_server ...).
        // -arg  : this package's own link step (staticlib / cdylib).
        println!("cargo:rustc-link-arg-bins=-Wl,--undefined={}", line);
        println!("cargo:rustc-link-arg=-Wl,--undefined={}", line);
        count += 1;
    }
    if count == 0 {
        panic!("mnn-vulkan-anchors.txt is empty — regenerate it with scripts/gen-mnn-vulkan-anchors.mjs");
    }
}
