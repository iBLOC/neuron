//! **模型目录定位的一份真源** —— 判据级（2026-12-10 真机那一刀）。
//!
//! ⚠️ **这些判据全部走纯函数那一半**（`find_model_dir_in` 接受根的快照）⇒ ⇒
//!   **不碰进程环境** ⇒ ⇒ 不与别的判据抢环境变量（共享工作树上并行测试互抢
//!   env 是已量过的事：三条 ASR 判据就是这么红的）。

use std::path::{Path, PathBuf};

use neuron_lib::accel::{ModelFacts, WeightFormat};
use neuron_lib::model_dirs;

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, bytes).expect("write");
}

/// **GGUF 目录没有 config.json** —— 但它是模型目录 ⇒ ⇒ 以前那条判据把它判成
/// 「不是模型」⇒ ⇒ 那一格永远 404。
#[test]
fn gguf_directory_is_a_model_directory_even_without_config_json() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("qwen2.5-0.5b-instruct-q4_k_m");
    write(&dir.join("model.gguf"), &vec![0u8; 64]);
    assert!(!dir.join("config.json").exists());
    assert!(
        model_dirs::is_model_dir(&dir),
        "GGUF 目录没有 config.json，但它是模型目录"
    );
}

/// **没有任何权重的目录不是模型目录** —— 不许「看到目录就算」。
#[test]
fn a_directory_without_any_weight_is_not_a_model_directory() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("empty");
    std::fs::create_dir_all(&dir).expect("mkdir");
    assert!(!model_dirs::is_model_dir(&dir));
}

/// **策略层读得出 GGUF 目录的事实** —— 读不出 ⇒ ⇒ 注册面整条断掉。
#[test]
fn model_facts_reads_a_gguf_directory_without_failing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("qwen2.5-0.5b-instruct-q4_k_m");
    write(&dir.join("model.gguf"), &vec![0u8; 4096]);
    let facts = ModelFacts::from_dir(&dir).expect("GGUF 目录必须读得出事实");
    assert_eq!(facts.format, WeightFormat::Gguf);
    assert_eq!(facts.weight_bytes, 4096);
    assert_eq!(facts.arch, "unknown", "读不出架构就说读不出，不许编一个");
    assert_eq!(facts.model_id, "qwen2.5-0.5b-instruct-q4_k_m");
}

/// **safetensors 缺 config.json 仍然是缺件** —— 只有 GGUF 那一族免这一条。
#[test]
fn safetensors_without_config_json_is_still_a_missing_piece() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("half");
    write(&dir.join("model.safetensors"), &vec![0u8; 16]);
    assert!(
        ModelFacts::from_dir(&dir).is_err(),
        "缺 config.json 的 safetensors 目录是缺件，不许当成齐了"
    );
}

/// **候选布局只有一份** —— 三个环节（执行面／加载面／注册面）都从这里取。
#[test]
fn the_candidate_layout_is_one_list() {
    let root = PathBuf::from("/models");
    let cands = model_dirs::candidate_dirs(&root, "m");
    assert_eq!(
        cands,
        vec![
            root.join("llm").join("m"),
            root.join("llamacpp").join("m"),
            root.join("candle").join("m"),
            root.join("m"),
        ]
    );
}

/// **执行面找到的目录 ＝ 加载面找到的文件** —— 两个面落在同一个答案上。
#[test]
fn the_execution_face_and_the_loading_face_land_on_the_same_file() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().to_path_buf();
    let dir = root.join("llamacpp").join("qwen-x");
    write(&dir.join("model.gguf"), &vec![0u8; 128]);
    let found = model_dirs::find_model_dir_in(&[root.clone()], "qwen-x").expect("找得到");
    assert_eq!(found, dir);
    let file = model_dirs::gguf_file_in(&found).expect("加载面在同一个目录里找得到同一个文件");
    assert_eq!(file, dir.join("model.gguf"));
}

/// **装得进去的那个赢** —— 同一个 id 在两个子目录下都有时，不许挑那个空壳。
#[test]
fn a_loadable_directory_wins_over_an_empty_shell_with_the_same_id() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().to_path_buf();
    let shell = root.join("llm").join("qwen-x");
    let real = root.join("llamacpp").join("qwen-x");
    write(&shell.join("config.json"), br#"{"model_type":"qwen2"}"#);
    write(&real.join("model.gguf"), &vec![0u8; 32]);
    assert_eq!(
        model_dirs::find_model_dir_in(&[root.clone()], "qwen-x"),
        Some(real),
        "空壳不是候选"
    );
}

/// **两个量化目录 ⇒ 歧义 ⇒ 拒绝** —— 不许挑一个。
#[test]
fn two_quant_directories_are_ambiguous_and_refused() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("qwen-x");
    write(&dir.join("Q4_K_M").join("model.gguf"), &vec![0u8; 16]);
    write(&dir.join("Q8_0").join("model.gguf"), &vec![0u8; 16]);
    assert_eq!(model_dirs::gguf_file_in(&dir), None, "两个量化目录 ⇒ 不猜");
}

/// **分片集取第一片** —— llama.cpp 自己会接着读后面的片。
#[test]
fn the_split_shard_first_piece_is_the_loadable_one() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("qwen-x");
    let first = dir.join("qwen-x-00001-of-00002.gguf");
    write(&first, &vec![0u8; 8]);
    write(&dir.join("qwen-x-00002-of-00002.gguf"), &vec![0u8; 8]);
    assert_eq!(model_dirs::gguf_file_in(&dir), Some(first));
}

/// **容器目录不是模型** —— 「llamacpp」是**装着模型的分类目录**，不是一枚模型。
///
/// ⚠️ 这一条是**真机跑出来的**：裸根那一档把分类目录也扫成了模型 ⇒ ⇒ 注册面上
///   多出一个叫 `llamacpp` 的「模型」⇒ ⇒ 注册上了却加载不了 ⇒ ⇒ 「注册上了、
///   权重找不到」那种失败长得像「模型没下载」的形状。
#[test]
fn a_container_directory_is_not_registered_as_a_model() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().to_path_buf();
    let dir = root.join("llamacpp").join("qwen-x");
    write(&dir.join("model.gguf"), &vec![0u8; 8]);
    let scanned = model_dirs::scan_model_dirs(&root);
    let ids: Vec<&str> = scanned.iter().map(|(id, _)| id.as_str()).collect();
    assert!(ids.contains(&"qwen-x"), "真模型必须在：{ids:?}");
    assert!(!ids.contains(&"llamacpp"), "容器目录不是模型：{ids:?}");
}

/// **注册面看得见 llama.cpp 那条布局** —— 只扫 `llm/` ⇒ ⇒ GGUF 压根不被注册。
#[test]
fn the_scan_sees_the_llamacpp_layout() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().to_path_buf();
    let dir = root.join("llamacpp").join("qwen-x");
    write(&dir.join("model.gguf"), &vec![0u8; 8]);
    let scanned = model_dirs::scan_model_dirs(&root);
    assert!(
        scanned.iter().any(|(id, p)| id == "qwen-x" && *p == dir),
        "启动扫描必须看得见 <root>/llamacpp/<id>"
    );
}

/// **「装得进去」的判据** —— 注册面只注册装得进去的目录。
#[test]
fn a_shell_directory_is_not_loadable() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("shell");
    write(&dir.join("config.json"), br#"{"model_type":"qwen2"}"#);
    assert!(model_dirs::is_model_dir(&dir));
    assert!(
        !model_dirs::has_loadable_weights(&dir),
        "有 config.json 不等于装得进去"
    );
}

/// **「~」不是路径的一部分** —— 根写成 `~/models` 时要展开。
#[test]
fn expand_home_leaves_an_explicit_path_alone() {
    assert_eq!(model_dirs::expand_home("/opt/models"), "/opt/models");
}
