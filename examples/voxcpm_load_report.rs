//! Diagnostic probe: report the checkpoint -> module mapping for a VoxCPM
//! model directory.
//!
//! Three lists, one per line prefix:
//!   MODULE_TENSOR       every tensor the burn module tree looks for
//!   MODULE_MISSING      module tensors that found NO checkpoint source
//!   CHECKPOINT_UNUSED   checkpoint keys that NO module tensor consumed
//!   ERROR               apply errors
//!
//! Why this exists (2026-12-07): `ensure_complete` only checks the
//! module -> checkpoint direction. Checkpoint keys that no module tensor
//! consumes are silently dropped => the corresponding upstream submodule
//! stays randomly initialized in neuron => "load is green" does NOT prove
//! "the weights are right". This probe prints that list.
//!
//! Usage:
//!   cargo run --release --features voxcpm --example voxcpm_load_report -- <model-dir>
//!
//! The model dir is a VoxCPM family directory (config.json + the LM
//! checkpoint). Generation 2 (model.safetensors) and generation 1
//! (pytorch_model.bin) are both handled.

use std::path::{Path, PathBuf};

use burn::backend::ndarray::{NdArray, NdArrayDevice};
use burn_store::ModuleSnapshot;

use neuron_lib::tts::voxcpm_burn::voxcpm2_model::{VoxCPM2, VoxCPM2Config};
use neuron_lib::tts::voxcpm_burn::voxcpm_model::{VoxCPM, VoxCPMConfigJson};
use neuron_lib::tts::voxcpm_burn::weights::{load_checkpoint_reporting, LoadReport};

fn dump(report: &LoadReport) {
    println!(
        "REPORT applied={} missing={} unused={} errors={}",
        report.applied,
        report.missing.len(),
        report.unused.len(),
        report.errors.len()
    );
    for m in &report.missing {
        println!("MODULE_MISSING {}", m);
    }
    for u in &report.unused {
        println!("CHECKPOINT_UNUSED {}", u);
    }
    for e in &report.errors {
        println!("ERROR {}", e);
    }
}

fn run_gen1(dir: &Path, ckpt: &Path, dev: &NdArrayDevice) {
    let json = std::fs::read_to_string(dir.join("config.json")).expect("read config.json");
    let cfg = VoxCPMConfigJson::from_json(&json)
        .expect("parse config.json")
        .to_burn_config();
    let mut model: VoxCPM<NdArray> = cfg.init(dev);
    for s in model.collect(None, None, false) {
        println!("MODULE_TENSOR {}", s.full_path());
    }
    let report = load_checkpoint_reporting(&mut model, ckpt).expect("load");
    dump(&report);
}

fn run_gen2(dir: &Path, ckpt: &Path, dev: &NdArrayDevice) {
    let cfg = VoxCPM2Config::from_dir(dir).expect("parse config.json");
    let mut model: VoxCPM2<NdArray> = cfg.init(dev);
    for s in model.collect(None, None, false) {
        println!("MODULE_TENSOR {}", s.full_path());
    }
    let report = load_checkpoint_reporting(&mut model, ckpt).expect("load");
    dump(&report);
}

fn main() {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: voxcpm_load_report <model-dir>"),
    );
    let dev = NdArrayDevice::Cpu;
    let safetensors = dir.join("model.safetensors");
    if safetensors.exists() {
        run_gen2(&dir, &safetensors, &dev);
    } else {
        let bin = dir.join("pytorch_model.bin");
        run_gen1(&dir, &bin, &dev);
    }
}
