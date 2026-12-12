//! **模型目录定位的一份真源** —— 「这一枚模型在盘上的哪个目录」「这个目录里
//! 哪一个文件是它的权重」**各只有一个算法**。
//!
//! # 为什么要有这一层
//!
//! ⚠️ **同一个问题原来有三套答案**（2026-12-10 真机那一刀量出来的）：
//!
//! * **执行面**（`bench::harness::resolve_model_dir`）—— 判据是「目录里有
//!   `config.json`」⇒ ⇒ **GGUF 目录（本来就没有 config.json）永远 404**；
//! * **加载面**（`llamacpp_runtime::resolve_gguf_path`）—— 候选目录是
//!   `<root>/{llamacpp,candle}/<id>`，根只认 `NEURON_MODEL_DIRS` ／
//!   `NEURON_MODEL_DIR` ⇒ ⇒ **不认 `NEURON_MODELS_DIR`**（嵌脑那一格）⇒ ⇒
//!   手机上按 id 加载必然落空；
//! * **注册面**（`server::state` 的启动扫描 ＋ `llm::registry` 的懒注册）——
//!   只扫 `<root>/llm/` 且只认 `model.safetensors` ⇒ ⇒ **GGUF 模型压根不会被
//!   注册** ⇒ ⇒ 「实测读数 ⇒ 下次注册按它走」那条链**在 GGUF 上从未成立**。
//!
//! ⇒ ⇒ 三套答案 ⇒ ⇒ 同一个模型在三个环节被判成三个不同结论 ⇒ ⇒ 所以这一层
//! 把「在哪儿找」「什么算一个模型目录」「目录里哪个文件是它的权重」**收成一份**
//! ⇒ ⇒ 三个环节**必然落在同一个目录、同一个文件上**。
//!
//! # 三条纪律
//!
//! * **纯函数那一半不碰进程环境** —— [`find_model_dir_in`] 接受根的快照 ⇒ ⇒
//!   判据不与别的判据抢环境变量（共享工作树上并行测试互抢 env 是已量过的事：
//!   三条 ASR 判据就是这么红的）。
//! * **不猜** —— 两个量化目录、两个分片集 ⇒ ⇒ 一律「不成立」⇒ ⇒ 不许挑一个。
//! * **根的那一份真源在 `config`** —— 各根的优先级由
//!   [`crate::config::NeuronConfig::model_roots`] 定（`NEURON_MODEL_DIRS` →
//!   `NEURON_MODEL_DIR` → `NEURON_MODELS_DIR` → 默认根）⇒ ⇒ 本模块不另抄
//!   一份 env 名。

use std::path::{Path, PathBuf};

use crate::accel::WeightFormat;

/// **根下的候选子目录约定**（**一份真源** —— 三个环节都从这里取）。
///
/// ⚠️ **为什么是这四个** —— 每一格都是**已存在的约定**，不是新发明的：
///
/// | 子目录 | 谁按它找 |
/// |---|---|
/// | `llm` | candle／mistralrs 那两条腿（`<root>/llm/<id>`） |
/// | `llamacpp` | llama.cpp 那条腿（`<root>/llamacpp/<id>`） |
/// | `candle` | llama.cpp 那条腿的老约定（同一个 crate，两处口径不许各说各话） |
/// | （空） | 直接摆在根下（`<root>/<id>`） |
///
/// ⚠️ **顺序即优先级** —— 同一个 id 在两个子目录下都存在时，先命中的那个赢 ⇒ ⇒
/// **三个环节按同一个顺序走** ⇒ ⇒ 执行面与加载面必然落在同一个目录上。
pub const MODEL_SUBDIRS: [&str; 4] = ["llm", "llamacpp", "candle", ""];

/// 「~」展开（**一份真源** —— 根可以写成 `~/models`）。
pub fn expand_home(p: &str) -> String {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let mut s = std::path::PathBuf::from(home);
            s.push(rest);
            return s.to_string_lossy().to_string();
        }
    } else if p == "~" {
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            return home.to_string_lossy().to_string();
        }
    }
    p.to_string()
}

/// **候选目录**（纯函数，零 env）—— `<root>/<sub>/<model_id>`，顺序 = [`MODEL_SUBDIRS`]。
pub fn candidate_dirs(root: &Path, model_id: &str) -> Vec<PathBuf> {
    MODEL_SUBDIRS
        .iter()
        .map(|sub| {
            if sub.is_empty() {
                root.join(model_id)
            } else {
                root.join(sub).join(model_id)
            }
        })
        .collect()
}

/// **目录里那一个能加载的 GGUF 文件**（纯函数，零 env）。
///
/// ⚠️ **判据只有三种形状** —— `model.gguf` 优先；否则**唯一**一个
/// `*-00001-of-*.gguf` 分片；否则**唯一**一个装着那两样的量化子目录
/// （unsloth 布局）⇒ ⇒ **两个分片集／两个量化目录 ⇒ ⇒ 不成立**（不猜）。
///
/// ⚠️ **这一份是「能不能装进去」的判据** —— 与 [`is_model_dir`]（宽一格：
/// 「这里是不是有模型」）**不是同一件事** ⇒ ⇒ 注册面只注册**装得进去**的目录。
pub fn gguf_file_in(dir: &Path) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    if let Some(found) = gguf_file_in_shallow(dir) {
        return Some(found);
    }
    // Unsloth-style repos keep each quant in its own subdirectory
    // (`.../UD-IQ1_S/Qwen3.8-...-00001-of-00003.gguf`). Look one level
    // down, but only accept it when exactly one subdirectory is loadable
    // — two quant dirs are ambiguous, so we refuse to guess.
    let mut nested: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| gguf_file_in_shallow(&entry.path()))
        .collect();
    match nested.len() {
        1 => nested.pop(),
        _ => None,
    }
}

/// One directory level only: `model.gguf`, or a single split first shard.
fn gguf_file_in_shallow(dir: &Path) -> Option<PathBuf> {
    let legacy = dir.join("model.gguf");
    if legacy.is_file() {
        return Some(legacy);
    }
    let mut shards: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".gguf") && name.contains("-00001-of-") {
                Some(path)
            } else {
                None
            }
        })
        .collect();
    shards.sort();
    match shards.len() {
        1 => shards.pop(),
        _ => None,
    }
}

/// **盘上这个目录的权重是什么形状 ＋ 有多少字节**（纯函数，零 env）。
///
/// ⚠️ **这一份是「权重扫描」的真源** —— `accel::ModelFacts::from_dir` 与
/// [`is_model_dir`] 都从这里取事实 ⇒ ⇒ 「注册面看到的形状」与「策略层算的
/// 体积」不可能是两回事。
///
/// ⚠️ **两个量化目录 ⇒ 形状认不出来**（体积也不给）⇒ ⇒ **不许猜**。
pub fn scan_weights(dir: &Path) -> (WeightFormat, u64) {
    let mut weight_bytes = 0u64;
    let mut format = WeightFormat::Unknown;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name();
            let is_st = name.to_string_lossy().ends_with(".safetensors");
            let is_gguf = name.to_string_lossy().ends_with(".gguf");
            if !is_st && !is_gguf {
                continue;
            }
            format = if is_st {
                WeightFormat::Safetensors
            } else {
                WeightFormat::Gguf
            };
            if let Ok(md) = e.metadata() {
                weight_bytes = weight_bytes.saturating_add(md.len());
            }
        }
    }

    // Unsloth-style GGUF repos keep each quant in a subdirectory
    // (`.../UD-IQ1_S/*.gguf`). Adopt it only when exactly one
    // subdirectory holds weights; multiple quants are ambiguous, so
    // leave the facts unknown rather than guessing a size.
    if weight_bytes == 0 {
        let mut nested: Vec<(WeightFormat, u64)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let sub = e.path();
                if !sub.is_dir() {
                    continue;
                }
                let mut bytes = 0u64;
                let mut fmt = WeightFormat::Unknown;
                if let Ok(files) = std::fs::read_dir(&sub) {
                    for f in files.flatten() {
                        if !f.file_name().to_string_lossy().ends_with(".gguf") {
                            continue;
                        }
                        fmt = WeightFormat::Gguf;
                        if let Ok(md) = f.metadata() {
                            bytes = bytes.saturating_add(md.len());
                        }
                    }
                }
                if bytes > 0 {
                    nested.push((fmt, bytes));
                }
            }
        }
        if nested.len() == 1 {
            let (fmt, bytes) = nested.pop().expect("len == 1");
            format = fmt;
            weight_bytes = bytes;
        }
    }

    // ---- MNN 自己的目录 ----
    //
    // ⚠️ **不覆盖上面已经认出来的格式** —— 一个目录里同时有 safetensors 与
    // MNN 权重 ⇒ ⇒ 那是**歧义** ⇒ ⇒ 不许悄悄挑一个。
    if format == WeightFormat::Unknown {
        let mut mnn_bytes = 0u64;
        for name in ["llm.mnn.weight", "llm.mnn"] {
            if let Ok(md) = std::fs::metadata(dir.join(name)) {
                mnn_bytes = mnn_bytes.saturating_add(md.len());
            }
        }
        if mnn_bytes > 0 {
            format = WeightFormat::Mnn;
            weight_bytes = mnn_bytes;
        }
    }

    (format, weight_bytes)
}

/// **这个目录是不是「一个模型的目录」**（纯函数，零 env）。
///
/// ⚠️ **判据不是「有没有 config.json」** —— GGUF 权重**本来就没有**
/// `config.json` ⇒ ⇒ 用那条判据 ⇒ ⇒ **GGUF 目录会被判成「不是模型目录」**
/// ⇒ ⇒ 那一格永远 404。
///
/// ⚠️ **三形状**：有 `config.json`（BERT／candle 族）／有 `.safetensors`／
/// 有 `.gguf`（含「唯一量化子目录」那种布局）⇒ ⇒ 另加 MNN 那两件套。
pub fn is_model_dir(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    if dir.join("config.json").is_file() {
        return true;
    }
    let (format, bytes) = scan_weights(dir);
    format != WeightFormat::Unknown && bytes > 0
}

/// **这个目录里有没有「装得进去」的权重**（纯函数，零 env）。
///
/// ⚠️ **与 [`is_model_dir`] 的差别就在这一格** —— 注册面只注册**装得进去**的
/// 目录 ⇒ ⇒ 「注册上了、权重找不到」那种失败长得像「模型没下载」的形状，
/// 从源头上不发生。
pub fn has_loadable_weights(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    dir.join("model.safetensors").is_file() || gguf_file_in(dir).is_some()
}

/// **在给定的一组根里找模型目录**（**纯函数那一半**，零 env）。
///
/// ⚠️ **两轮**：先找**装得进去**的（`has_loadable_weights`）⇒ ⇒ 找不到才退到
/// 「只是有模型形状」的（`is_model_dir`）⇒ ⇒ 「同一个 id 在两个子目录下都有」
/// 时，**能装的那个赢**（否则会挑到一个只有 config.json 的空壳）。
pub fn find_model_dir_in(roots: &[PathBuf], model_id: &str) -> Option<PathBuf> {
    // ⚠️ **绝对路径也算** —— 用户可能直接把盘上那个目录指过来 ⇒ ⇒ 先试它。
    let direct = PathBuf::from(model_id);
    if direct.is_dir() && is_model_dir(&direct) {
        return Some(direct);
    }
    let mut fallback: Option<PathBuf> = None;
    for root in roots {
        let raw = root.to_string_lossy();
        let expanded = PathBuf::from(expand_home(raw.as_ref()));
        for cand in candidate_dirs(&expanded, model_id) {
            if !cand.is_dir() {
                continue;
            }
            if has_loadable_weights(&cand) {
                return Some(cand);
            }
            if fallback.is_none() && is_model_dir(&cand) {
                fallback = Some(cand.clone());
            }
        }
    }
    fallback
}

/// **在配好的各根里找模型目录**（读进程环境的那一半）。
///
/// ⚠️ **根的那一份真源在 [`crate::config::NeuronConfig::model_roots`]** ⇒ ⇒
/// 本函数不另抄 env 名 ⇒ ⇒ 嵌脑形态（`NEURON_MODELS_DIR`）与桌面形态
/// （`NEURON_MODEL_DIRS`）走的是**同一条**查找路径。
pub fn find_model_dir(model_id: &str) -> Option<PathBuf> {
    find_model_dir_in(&crate::config::NeuronConfig::model_roots(), model_id)
}

/// **这个根下所有「像模型」的目录**（纯函数，零 env）—— `(model_id, 目录)`。
///
/// ⚠ **子目录约定是**一份真源**（[`MODEL_SUBDIRS`]）⇒ ⇒ 注册面的**启动扫描**
///   与**懒注册**看的是**同一批目录** ⇒ ⇒ 不许「重启能起来、拉下来就用」这种
///   两副面孔。
///
/// ⚠ **只列目录** —— 文件（`campplus.onnx` 那种）不是模型目录 ⇒ ⇒ 跳过。
pub fn scan_model_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for sub in MODEL_SUBDIRS {
        let Ok(entries) = std::fs::read_dir(root.join(sub)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().to_string();
            // ⚠ **容器目录不是模型** —— `llm`／`llamacpp`／`candle` 那三个是
            //   **分类目录**（里面装着别的模型）⇒ ⇒ 裸根那一档扫到它们时 ⇒ ⇒
            //   把它们注册成「一个叫 `llamacpp` 的模型」⇒ ⇒ **注册上了却加载
            //   不了**（那条腿按 id 找的是 `<root>/llamacpp/<id>/`）⇒ ⇒ ⇒
            //   **组织层目录不许当成模型**（与 embedding 那一族同一条纪律）。
            //
            // ⚠ **只对裸根那一档这么判** —— 分类目录**里面**真的可以有一枚模型
            //   恰好叫 `candle`（那不是容器）⇒ ⇒ 不许连坐。
            if sub.is_empty() && MODEL_SUBDIRS.contains(&id.as_str()) {
                continue;
            }
            out.push((id, path));
        }
    }
    out
}