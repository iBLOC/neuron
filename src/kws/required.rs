//! **「这一族 KWS 模型要哪几件」—— 一把尺**（加载面与登记面**同吃**）。
//!
//! ⚠️ **与 VAD 那条腿同一纪律**（㧢 条）：加载面（`crate::kws::sherpa` 的
//! `from_dir`）与登记面（`crate::kws::KwsRuntimeRegistry` 的懒注册与
//! boot 扫盘）**同吃**这一个核验函数 ⇒ ⇒ 「登记面说齐了、加载面才炸」不可能
//! 发生。
//!
//! ⚠️ **与 VAD 那一族不同的一处** —— KWS 的三件图**文件名带发布批次**
//! （`encoder-epoch-99-avg-1-chunk-16-left-64.int8.onnx`）⇒ ⇒ 写死一份
//! 文件名清单，等模型换一次发布就**全错** ⇒ ⇒ 所以这里**按角色从盘上解析**
//! （encoder／decoder／joiner 三件凑齐算一组）⇒ ⇒ **不猜文件名，只认角色**。

use std::collections::HashMap;
use std::path::Path;

use crate::models::required::DirStatus;

/// **sherpa 的 KWS 模型家族前缀** —— 模型仓里的目录名都长这样
/// （`sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01`）。
///
/// ⚠️ **为什么用前缀而不是写死一个 id** —— 这一族的发布批次会变
/// （wenetspeech／gigaspeech／bilibili…）⇒ ⇒ 写死一个 id 等于**只认第一枚**
/// ⇒ ⇒ 换一批权重就「家族不认得」⇒ ⇒ **不注册**。
pub const KWS_FAMILY_PREFIX: &str = "sherpa-onnx-kws-";

/// **三件图的角色** —— zipformer transducer 那一条腿。
pub const KWS_GRAPH_ROLES: [&str; 3] = ["encoder", "decoder", "joiner"];

/// **这一族的必需件** —— 建模单元的词表（**不是**权重）。
///
/// ⚠️ **关键词表不在这里** —— `keywords.txt` 是**运行时输入**（喊哪几个词
/// 由调用方定）⇒ ⇒ 它**不进**必需件清单。
pub const KWS_REQUIRED_FILES: &[&str] = &["tokens.txt"];

/// **这一族的规格** —— 按族分派。
#[derive(Debug, Clone, Copy)]
pub struct KwsRequiredSpec {
    /// 一个都不能少的文件。
    pub required_files: &'static [&'static str],
    /// **运行时输入**那份关键词表（**不在**必需件里）。
    pub keywords_file: &'static str,
    /// 缺件时的补充说明（人话）。
    pub missing_note: &'static str,
}

/// **这一族的规格** —— **规格表只有这一份**。
pub fn kws_required_spec(model_id: &str) -> Option<KwsRequiredSpec> {
    if !model_id.starts_with(KWS_FAMILY_PREFIX) {
        return None;
    }
    Some(KwsRequiredSpec {
        required_files: KWS_REQUIRED_FILES,
        keywords_file: "keywords.txt",
        missing_note: "",
    })
}

/// **一组配齐的三件图** —— 一个发布批次的一副。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KwsGraphSet {
    pub encoder: String,
    pub decoder: String,
    pub joiner: String,
}

impl KwsGraphSet {
    /// **这一组的三件**（按角色顺序）。
    pub fn files(&self) -> [&str; 3] {
        [&self.encoder, &self.decoder, &self.joiner]
    }
}

/// ⚠️ **按角色从盘上把三件图配齐** —— **不猜文件名**。
///
/// ⚠️ **配对规则** —— 三件图**文件名里角色前缀之后的部分相同** ⇒ ⇒ 那是
/// **同一个发布批次** ⇒ ⇒ 凑成一组（`encoder-epoch-99-….int8.onnx` ＋
/// `decoder-epoch-99-….int8.onnx` ＋ `joiner-epoch-99-….int8.onnx`）。
///
/// ⚠️ **int8 排前面** —— 同一族里量化那份最小（手机上装得下）。
pub fn resolve_graph_sets(dir: &Path) -> Vec<KwsGraphSet> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut by_suffix: HashMap<String, HashMap<&'static str, String>> = HashMap::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.to_ascii_lowercase().ends_with(".onnx") {
            continue;
        }
        for role in KWS_GRAPH_ROLES {
            if let Some(suffix) = name.strip_prefix(role) {
                by_suffix
                    .entry(suffix.to_string())
                    .or_default()
                    .insert(role, name.clone());
                break;
            }
        }
    }
    let mut sets: Vec<KwsGraphSet> = by_suffix
        .into_iter()
        .filter_map(|(_suffix, roles)| {
            Some(KwsGraphSet {
                encoder: roles.get("encoder")?.clone(),
                decoder: roles.get("decoder")?.clone(),
                joiner: roles.get("joiner")?.clone(),
            })
        })
        .collect();
    sets.sort_by(|a, b| {
        let a_int8 = a.encoder.contains(".int8.");
        let b_int8 = b.encoder.contains(".int8.");
        b_int8
            .cmp(&a_int8)
            .then_with(|| a.encoder.cmp(&b.encoder))
    });
    sets
}

/// ⚠️⚠️ **这个目录齐不齐** —— **唯一一份实现**（加载面与登记面同吃）。
///
/// ⚠️ **为什么这一族的尺是「动态」的** —— 三件图的文件名带发布批次 ⇒ ⇒
/// 写死清单等模型换一次发布就全错 ⇒ ⇒ 这里**按角色解析**，但**解析逻辑
/// 只有这一份** ⇒ ⇒ 两面不会各算各的。
pub fn kws_dir_status(dir: &Path) -> DirStatus {
    let mut status = DirStatus::default();
    for file in KWS_REQUIRED_FILES {
        if !dir.join(file).exists() {
            status.missing_required.push((*file).to_string());
        }
    }
    let sets = resolve_graph_sets(dir);
    if sets.is_empty() {
        // ⚠️ **一件图都没有 ⇒ 说清要哪三件**（不许笼统说「缺权重」）。
        status.weight_set_complete = false;
        status.weight_sets_missing.push(
            KWS_GRAPH_ROLES
                .iter()
                .map(|r| format!("{r}*.onnx"))
                .collect(),
        );
        return status;
    }
    for set in &sets {
        let gaps: Vec<String> = set
            .files()
            .iter()
            .filter(|f| !dir.join(f).exists())
            .map(|f| (*f).to_string())
            .collect();
        if gaps.is_empty() {
            status.weight_set_complete = true;
            return status;
        }
        status.weight_sets_missing.push(gaps);
    }
    status
}

/// **这个目录齐不齐**（按族的规格）—— **没有规格 ⇒ `None`**（判不了 ≠ 没有）。
pub fn family_dir_status(model_id: &str, dir: &Path) -> Option<DirStatus> {
    kws_required_spec(model_id)?;
    Some(kws_dir_status(dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "neuron-kws-req-{}-{}",
            tag,
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 造一组**带发布批次后缀**的三件图（与真模型的命名同形）。
    fn seed_graphs(dir: &Path, suffix: &str) {
        for role in KWS_GRAPH_ROLES {
            std::fs::write(dir.join(format!("{role}{suffix}")), b"x").unwrap();
        }
    }

    /// ⚠️ **齐了 ⇒ complete** —— 三件图 ＋ 词表都在即算齐。
    #[test]
    fn a_complete_kws_directory_is_complete() {
        let dir = tmp_dir("ok");
        seed_graphs(&dir, "-epoch-99-avg-1-chunk-16-left-64.int8.onnx");
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let status = family_dir_status(
            "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01",
            &dir,
        )
        .expect("这一族有清单");
        assert!(status.is_complete(), "齐了却说不齐：{}", status.describe_missing());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **缺词表 ⇒ 不齐，且说清缺哪一件**。
    #[test]
    fn a_kws_directory_without_the_tokens_is_incomplete() {
        let dir = tmp_dir("missing-tokens");
        seed_graphs(&dir, "-epoch-99-avg-1-chunk-16-left-64.int8.onnx");
        let status = family_dir_status(
            "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01",
            &dir,
        )
        .expect("这一族有清单");
        assert!(!status.is_complete(), "缺词表还说齐了");
        assert!(
            status.describe_missing().contains("tokens.txt"),
            "缺件必须点名：{}",
            status.describe_missing()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **缺图 ⇒ 不齐，且说清缺的是哪三件角色**。
    #[test]
    fn a_kws_directory_without_the_graphs_is_incomplete() {
        let dir = tmp_dir("missing-graphs");
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let status = family_dir_status(
            "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01",
            &dir,
        )
        .expect("这一族有清单");
        assert!(!status.is_complete(), "缺图还说齐了");
        let missing = status.describe_missing();
        assert!(
            missing.contains("encoder") && missing.contains("joiner"),
            "缺件必须点名三件角色：{missing}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **只有两件（缺 joiner）⇒ 不算一组** —— 凑不齐就不是一组。
    #[test]
    fn a_half_downloaded_graph_set_is_not_a_set() {
        let dir = tmp_dir("half");
        std::fs::write(dir.join("encoder-a.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("decoder-a.int8.onnx"), b"x").unwrap();
        assert!(
            resolve_graph_sets(&dir).is_empty(),
            "两件不凑成一组"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **int8 那副排前面** —— 手机上装得下的是它。
    #[test]
    fn the_int8_variant_is_preferred() {
        let dir = tmp_dir("prefer");
        seed_graphs(&dir, "-epoch-12-avg-2-chunk-16-left-64.onnx");
        seed_graphs(&dir, "-epoch-99-avg-1-chunk-16-left-64.int8.onnx");
        let sets = resolve_graph_sets(&dir);
        assert_eq!(sets.len(), 2, "两副都该认出来：{sets:?}");
        assert!(
            sets[0].encoder.contains(".int8."),
            "int8 那副必须排前面：{sets:?}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **没有清单的族 ⇒ `None`**（判不了 ≠ 没有）⇒ ⇒ 登记面照旧。
    #[test]
    fn a_family_without_a_spec_is_not_judged() {
        let dir = tmp_dir("unknown");
        assert!(
            family_dir_status("totally-unknown-kws", &dir).is_none(),
            "没有清单的族不许被 judge 成「缺件」"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
