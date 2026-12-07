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

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=mnn-vulkan-anchors.txt");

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
