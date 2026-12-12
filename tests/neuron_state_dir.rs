//! neuron's **落盘根**（`state_dir`）—— 一份真源的判据。
//!
//! ⚠️ **为什么这一格值得钉**：bench 读数与 accel 匹配结果原先各自「猜模型库
//! 的父目录」⇒ ⇒ 而**嵌脑形态**里模型库是**宿主给的**⇒ ⇒ 猜的那一处猜不到
//! ⇒ ⇒ Android 上没有 `$HOME` ⇒ ⇒ 真机读数是 `./.neuron/bench.json`（相对
//! 路径 ⇒ ⇒ 工作目录 `/` 不可写）⇒ ⇒ 「跑一遍 benchmark」那条链在手机上断了。
//!
//! ⚠️ **判据不许抢进程环境** ⇒ ⇒ 这里全部走**纯函数**那一半 ⇒ ⇒ 与别的
//! 判据不互抢环境变量（共享工作树上并行测试互抢 env 是已量过的事）。

use neuron_lib::accel::patterns::default_config_path_from;
use neuron_lib::bench::selection::default_index_path_from;
use neuron_lib::config::NeuronConfig;
use std::path::PathBuf;

/// 宿主指的那个根**赢**（嵌脑那一格就是靠它把落盘点搬到 App 私有目录）。
#[test]
fn the_state_dir_prefers_the_host_override() {
    let got = NeuronConfig::state_dir_from(
        |key| {
            if key == "NEURON_STATE_DIR" {
                Some("/data/user/0/com.ibloc.shadow/files/neuron".to_string())
            } else {
                None
            }
        },
        PathBuf::from("/home/x/.neuron"),
    );
    assert_eq!(
        got,
        PathBuf::from("/data/user/0/com.ibloc.shadow/files/neuron")
    );
}

/// 宿主没指 ⇒ ⇒ 回落默认根（桌面端那一档 `~/.neuron` 逐字不变）。
#[test]
fn the_state_dir_falls_back_to_the_default_root() {
    let got = NeuronConfig::state_dir_from(|_| None, PathBuf::from("/home/x/.neuron"));
    assert_eq!(got, PathBuf::from("/home/x/.neuron"));
}

/// 指了**空串** ⇒ ⇒ 当作没指（不是「空目录」）—— 空目录会让写盘落在一个
/// 看不见的地方 ⇒ ⇒ 失败长得像成功。
#[test]
fn an_empty_state_dir_override_is_treated_as_absent() {
    let got = NeuronConfig::state_dir_from(
        |key| {
            if key == "NEURON_STATE_DIR" {
                Some("   ".to_string())
            } else {
                None
            }
        },
        PathBuf::from("/home/x/.neuron"),
    );
    assert_eq!(got, PathBuf::from("/home/x/.neuron"));
}

/// **两个落盘点共用同一个根** ⇒ ⇒ 「读数」与「匹配结果」落在同一处 ⇒ ⇒
/// 两份名单不会漂成两个地方。
#[test]
fn the_bench_index_and_the_accel_config_share_one_root() {
    let dir = PathBuf::from("/data/user/0/com.ibloc.shadow/files/neuron");
    assert_eq!(default_index_path_from(&dir), dir.join("bench.json"));
    assert_eq!(default_config_path_from(&dir), dir.join("accel.json"));
}