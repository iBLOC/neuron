//! **删除本地已安装的模型** —— neuron 持有模型状态并执行删除（2026-12-18 那一刀）。
//!
//! ## 为什么要有这一层
//!
//! ⚠️ **与下载同一套原则** —— 落位由 neuron 做、删除也由 neuron 做 ⇒ ⇒
//! ⇒ 客户端只调接口 ⇒ ⇒ 两端（移动端／桌面端）**不各自实现删除逻辑**
//! ⇒ ⇒ （各写一套 ⇒ ⇒ 两端删掉的不是同一份东西、报出来的字节数也不是同一个数）。
//!
//! ## 三条承重不变量
//!
//! ❶ **只删模型目录里的那一份**（权重 ＋ tokenizer／投影器等配套文件）⇒ ⇒
//!    **注册面不动**（目录面照旧报「支持」；盘上事实那一列自然变「不可用」）。
//! ❷ **删除前必须确认目标落在 neuron 管的落位目录内** ⇒ ⇒ 越界 ⇒ ⇒ **拒绝**
//!    （防路径穿越、防误删目录外的文件）。
//! ❸ **删完要报出实际删掉了什么**（字节数 ＋ 文件清单 ＋ 空间变化）⇒ ⇒
//!    客户端不需要自己算、也不需要自己列。

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::registry::{validate_model_id, EngineType};
use super::space;

/// **删除结论** —— 三种，**没有第四种**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemovalOutcome {
    /// 删掉了（目标本来就在盘上）。
    Deleted,
    /// **本来就没装** ⇒ ⇒ **幂等成功**（不是错误）⇒ ⇒ 客户端可以安全重试
    /// ⇒ ⇒ 这一条写进契约（客户端据此分辨「没装」与「删失败」）。
    NotInstalled,
    /// **删到一半失败了** ⇒ ⇒ 已删的那些**如实报出来**（不许说成「删掉了」）。
    Partial,
}

/// **拒绝理由** —— 越界／形状不对 ⇒ ⇒ 一律**拒绝**并报明确原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovalRejection {
    /// 目标落在受管落位目录**之外**（含路径穿越）。
    OutsideManagedRoot { path: String },
    /// 目标**不是模型目录**（太浅：受管根下面的引擎层，不是模型层）。
    TargetTooShallow { path: String },
    /// model id 非法（路径穿越等）。
    InvalidModelId { reason: String },
    /// 既没给 id 也没给落位目录。
    MissingTarget,
    /// 目标存在但**不是目录**。
    TargetNotADirectory { path: String },
    /// **判不了**（真实路径读不出来 ⇒ ⇒ 宁可咬紧也不放行）。
    NotVerifiable { path: String },
}

impl RemovalRejection {
    /// **错误参数名**（客户端据此分辨是哪一条 ⇒ ⇒ 机器可读）。
    pub fn param(&self) -> &'static str {
        match self {
            Self::OutsideManagedRoot { .. } => "target_outside_managed_root",
            Self::TargetTooShallow { .. } => "target_too_shallow",
            Self::InvalidModelId { .. } => "invalid_model_id",
            Self::MissingTarget => "missing_target",
            Self::TargetNotADirectory { .. } => "target_not_a_directory",
            Self::NotVerifiable { .. } => "target_not_verifiable",
        }
    }

    /// **人话原因**（回包正文里逐字给客户端 ⇒ ⇒ 不许只回一个错误码）。
    pub fn describe(&self) -> String {
        match self {
            Self::OutsideManagedRoot { path } => format!(
                "refusing to delete {path}: it is not inside any neuron-managed model root"
            ),
            Self::TargetTooShallow { path } => format!(
                "refusing to delete {path}: a managed model directory is <root>/<engine>/<id> (at least two levels below the root)"
            ),
            Self::InvalidModelId { reason } => {
                format!("refusing to delete: invalid model id ({reason})")
            }
            Self::MissingTarget => {
                "refusing to delete: give either id (with engine) or target_dir".to_string()
            }
            Self::TargetNotADirectory { path } => {
                format!("refusing to delete {path}: it is not a directory")
            }
            Self::NotVerifiable { path } => format!(
                "refusing to delete {path}: the real path could not be verified against the managed roots"
            ),
        }
    }
}

/// **定位到的删除目标** —— 已确认落在受管落位目录内。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalTarget {
    /// 要删的那个目录（模型目录本身）。
    pub path: PathBuf,
    /// 它落在哪个受管根下面。
    pub root: PathBuf,
    /// 引擎（从 id 前缀或引擎层推出来的）。
    pub engine: Option<EngineType>,
    /// 模型 id（相对引擎层的那一段）。
    pub model_id: Option<String>,
}

/// **删除报告** —— 客户端要的全部读数都在这儿。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovalReport {
    /// 结论（`deleted`／`not_installed`／`partial`）。
    pub outcome: RemovalOutcome,
    /// 目标有没有被删掉（`not_installed` ⇒ false）。
    pub deleted: bool,
    /// 引擎。
    pub engine: Option<String>,
    /// 模型 id。
    pub model_id: Option<String>,
    /// 实际处理的那个目录。
    pub target_path: String,
    /// 它落在哪个受管根下面（⇒ ⇒ 客户端看得见「删的是哪儿」）。
    pub managed_root: Option<String>,
    /// **实际删掉了多少字节**。
    pub bytes_deleted: u64,
    /// **实际删掉了几个文件**。
    pub file_count: u32,
    /// **实际删掉了哪些文件**（相对目标目录的路径，斜杠分隔）。
    pub files_deleted: Vec<String>,
    /// 删除前那一刻的卷可用空间（None ＝ 判不了）。
    pub free_bytes_before: Option<u64>,
    /// 删除后那一刻的卷可用空间（None ＝ 判不了）。
    pub free_bytes_after: Option<u64>,
    /// **空间变化**（after − before；None ＝ 判不了或没变）。
    pub reclaimed_bytes: Option<u64>,
    /// 失败原因（只有 `partial` 才有）。
    pub error: Option<String>,
}

/// **把删除目标定位到受管落位目录内** —— 这一步是**安全闸**。
///
/// ⚠️ **两种定位方式**（客户端二选一）：
/// · **按落位目录**（`target_dir`）—— 目录形状对不对由这一层判；
/// · **按模型 id**（`id` ＋ 引擎）—— 目录由 neuron 自己拼 ⇒ ⇒ 但**照样要过
///   这一遍边界检查**（不许假定「自己拼的路径就一定在里面」）。
pub fn resolve_removal_target(
    roots: &[PathBuf],
    engine: Option<EngineType>,
    id: Option<&str>,
    target_dir: Option<&Path>,
) -> Result<RemovalTarget, RemovalRejection> {
    // ---- ❶ 显式给了落位目录 ⇒ ⇒ 按目录定位（但仍要在受管根之下）。----
    if let Some(dir) = target_dir {
        let dir = dir.to_path_buf();
        if !dir.is_absolute() {
            return Err(RemovalRejection::OutsideManagedRoot {
                path: dir.display().to_string(),
            });
        }
        let lexical = normalize_lexical(&dir);
        let (root, path) = locate_in_roots(roots, &lexical)?;
        if path.is_file() {
            return Err(RemovalRejection::TargetNotADirectory {
                path: path.display().to_string(),
            });
        }
        let (engine, model_id) = split_engine_from_path(&path, &root);
        return Ok(RemovalTarget {
            path,
            root,
            engine,
            model_id,
        });
    }

    // ---- ❷ 按模型 id 定位。----
    let raw_id = id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(RemovalRejection::MissingTarget)?;
    // ⚠️ **id 里可能带着引擎前缀**（目录面给的 id 就是 `llm/tencent/X` 这个形状）
    // ⇒ ⇒ 拆出来 ⇒ ⇒ 客户端不必再单独报一遍引擎。
    let (engine_from_id, id_rest) = split_engine_prefix(raw_id);
    let engine = engine.or(engine_from_id);
    validate_model_id(id_rest).map_err(|reason| RemovalRejection::InvalidModelId { reason })?;
    let engine = engine.ok_or(RemovalRejection::MissingTarget)?;

    let primary = roots
        .first()
        .cloned()
        .ok_or_else(|| RemovalRejection::OutsideManagedRoot {
            path: raw_id.to_string(),
        })?;
    // ⚠️ **多根**：哪个根底下真装了它，就删那个（第一个命中的）。
    let mut chosen: Option<PathBuf> = None;
    for root in roots {
        let candidate = root.join(engine.as_str()).join(id_rest);
        if candidate.is_dir() {
            chosen = Some(candidate);
            break;
        }
    }
    let path = chosen.unwrap_or_else(|| primary.join(engine.as_str()).join(id_rest));
    // ⚠️ **安全闸照样要过**（自己拼的路径也要核一遍边界）。
    let (root, path) = locate_in_roots(roots, &path)?;
    Ok(RemovalTarget {
        path,
        root,
        engine: Some(engine),
        model_id: Some(id_rest.to_string()),
    })
}

/// **执行删除** —— 只删目标目录**里面**的东西（权重 ＋ 配套文件）⇒ ⇒
/// **注册面不动**（目录面照旧；盘上事实那一列自然变「不可用」）。
pub async fn remove_installed_model(target: &RemovalTarget) -> RemovalReport {
    let free_before = space::free_bytes_at(&target.path);
    let mut report = RemovalReport {
        outcome: RemovalOutcome::NotInstalled,
        deleted: false,
        engine: target.engine.map(|e| e.as_str().to_string()),
        model_id: target.model_id.clone(),
        target_path: target.path.display().to_string(),
        managed_root: Some(target.root.display().to_string()),
        bytes_deleted: 0,
        file_count: 0,
        files_deleted: Vec::new(),
        free_bytes_before: free_before,
        free_bytes_after: None,
        reclaimed_bytes: None,
        error: None,
    };

    // ⚠️ **本来就没装 ⇒ ⇒ 幂等成功**（不是错误）⇒ ⇒ 客户端重试安全。
    if !target.path.exists() {
        report.free_bytes_after = space::free_bytes_at(&target.path);
        report.reclaimed_bytes = reclaimed(report.free_bytes_before, report.free_bytes_after);
        return report;
    }

    let before_files = list_files(&target.path);
    let before_bytes = space::existing_bytes(&target.path).await;
    match std::fs::remove_dir_all(&target.path) {
        Ok(()) => {
            report.outcome = RemovalOutcome::Deleted;
            report.deleted = true;
            report.bytes_deleted = before_bytes;
            report.file_count = before_files.len() as u32;
            report.files_deleted = before_files;
        }
        Err(e) => {
            // ⚠️ **部分失败** ⇒ ⇒ 已删的那些**如实报出来**（不许说成「删掉了」）。
            let after_files = list_files(&target.path);
            let after_bytes = space::existing_bytes(&target.path).await;
            let remaining: Vec<&String> = after_files.iter().collect();
            report.files_deleted = before_files
                .iter()
                .filter(|f| !remaining.iter().any(|r| *r == *f))
                .cloned()
                .collect();
            report.file_count = report.files_deleted.len() as u32;
            report.bytes_deleted = before_bytes.saturating_sub(after_bytes);
            report.outcome = RemovalOutcome::Partial;
            report.error = Some(format!(
                "failed to delete {}: {}",
                target.path.display(),
                e
            ));
        }
    }
    report.free_bytes_after = space::free_bytes_at(&target.path);
    report.reclaimed_bytes = reclaimed(report.free_bytes_before, report.free_bytes_after);
    report
}

/// **空间变化**（after − before；判不了 ⇒ ⇒ None，不许拿 0 冒充）。
fn reclaimed(before: Option<u64>, after: Option<u64>) -> Option<u64> {
    match (before, after) {
        (Some(a), Some(b)) if b >= a => Some(b - a),
        _ => None,
    }
}

/// **目录里的文件清单**（相对路径，斜杠分隔 ⇒ ⇒ 跨端同一份读法）。
fn list_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    collect_files(root, root, &mut out);
    out.sort();
    out
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            collect_files(root, &path, out);
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        if let Ok(rel) = path.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// **在受管根底下定位** —— 越界 ⇒ ⇒ 拒绝；太浅 ⇒ ⇒ 拒绝。
fn locate_in_roots(
    roots: &[PathBuf],
    target: &Path,
) -> Result<(PathBuf, PathBuf), RemovalRejection> {
    let lexical = normalize_lexical(target);
    for root in roots {
        let root_lex = normalize_lexical(root);
        let Some(rel) = strip_prefix_ci(&root_lex, &lexical) else {
            continue;
        };
        let depth = rel.components().count();
        if depth < 2 {
            // ⚠️ **形状不对**（引擎层，不是模型层）⇒ ⇒ 拒绝（不许整个引擎层删掉）。
            return Err(RemovalRejection::TargetTooShallow {
                path: lexical.display().to_string(),
            });
        }
        // ⚠️ **真实路径也要在根底下**（防符号链接把删除带出根外）⇒ ⇒ 判不了
        // ⇒ ⇒ **不放行**（宁可咬紧）。
        if lexical.exists() {
            let (Ok(c_root), Ok(c_target)) = (
                std::fs::canonicalize(&root_lex),
                std::fs::canonicalize(&lexical),
            ) else {
                return Err(RemovalRejection::NotVerifiable {
                    path: lexical.display().to_string(),
                });
            };
            if !c_target.starts_with(&c_root) {
                return Err(RemovalRejection::OutsideManagedRoot {
                    path: lexical.display().to_string(),
                });
            }
        }
        return Ok((root_lex, lexical));
    }
    Err(RemovalRejection::OutsideManagedRoot {
        path: lexical.display().to_string(),
    })
}

/// **词法规范化** —— 解掉 `.` 与 `..`（不碰盘 ⇒ ⇒ 目标不在盘上也判得了）。
fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                // ⚠️ **不许把根本身弹掉**（`C:\a\..\..` ⇒ ⇒ 仍是 `C:\`）。
                let poppable = matches!(out.components().next_back(), Some(Component::Normal(_)));
                if poppable {
                    out.pop();
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// **大小写不敏感的前缀剥离**（Windows 上文件系统不区分大小写 ⇒ ⇒ 客户端
/// 写的路径大小写与配置里的根不一致时，不许误判成「越界」）。
fn strip_prefix_ci(root: &Path, target: &Path) -> Option<PathBuf> {
    let mut root_comps = root.components().peekable();
    let mut rest: Vec<Component<'_>> = Vec::new();
    for c in target.components() {
        match root_comps.peek() {
            Some(rc) => {
                let a = rc.as_os_str().to_string_lossy();
                let b = c.as_os_str().to_string_lossy();
                let same = if cfg!(windows) {
                    a.as_ref().eq_ignore_ascii_case(b.as_ref())
                } else {
                    a == b
                };
                if same {
                    root_comps.next();
                } else {
                    return None;
                }
            }
            None => rest.push(c),
        }
    }
    // ⚠️ **根必须被完全吃掉** ⇒ ⇒ 否则 target 比 root 还短 ⇒ ⇒ 不算在里面。
    if root_comps.peek().is_some() {
        return None;
    }
    let mut out = PathBuf::new();
    for c in rest {
        out.push(c.as_os_str());
    }
    Some(out)
}

/// **id 里的引擎前缀**（目录面给的 id 是 `llm/tencent/X` 这个形状）。
fn split_engine_prefix(id: &str) -> (Option<EngineType>, &str) {
    match id.split_once('/') {
        Some((head, rest)) if !rest.is_empty() => match EngineType::parse(head) {
            Ok(engine) => (Some(engine), rest),
            Err(_) => (None, id),
        },
        _ => (None, id),
    }
}

/// **从路径反推引擎与 id**（相对受管根：引擎层 ＋ 模型层）。
fn split_engine_from_path(path: &Path, root: &Path) -> (Option<EngineType>, Option<String>) {
    let Some(rel) = path.strip_prefix(root).ok() else {
        return (None, None);
    };
    let mut comps = rel.components();
    let head = comps
        .next()
        .map(|c| c.as_os_str().to_string_lossy().to_string());
    let engine = head.as_deref().and_then(|h| EngineType::parse(h).ok());
    let rest: Vec<String> = comps
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect();
    let model_id = if rest.is_empty() {
        None
    } else {
        Some(rest.join("/"))
    };
    (engine, model_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn root_with_model(name: &str) -> tempfile::TempDir {
        let tmp = tempfile::TempDir::new().unwrap();
        let dir = tmp.path().join("llm").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("model.safetensors"), b"0123456789").unwrap();
        fs::write(dir.join("tokenizer.json"), b"abc").unwrap();
        tmp
    }

    /// ⚠️ **删得掉，且报得出字节数与文件清单** —— 这一格是删除面的承重。
    #[tokio::test]
    async fn removing_a_model_reports_the_bytes_and_the_files() {
        let tmp = root_with_model("qwen3-0.6b");
        let roots = vec![tmp.path().to_path_buf()];
        let target =
            resolve_removal_target(&roots, Some(EngineType::Llm), Some("qwen3-0.6b"), None).unwrap();
        let report = remove_installed_model(&target).await;
        assert_eq!(report.outcome, RemovalOutcome::Deleted);
        assert!(report.deleted);
        assert_eq!(report.bytes_deleted, 13);
        assert_eq!(report.file_count, 2);
        assert_eq!(
            report.files_deleted,
            vec!["model.safetensors".to_string(), "tokenizer.json".to_string()]
        );
        assert!(!target.path.exists(), "目录本身也要删掉（不留空壳）");
    }

    /// ⚠️ **本来就没装 ⇒ ⇒ 幂等成功**（不是错误）⇒ ⇒ 客户端重试安全。
    #[tokio::test]
    async fn removing_a_model_that_is_not_installed_is_an_idempotent_success() {
        let tmp = tempfile::TempDir::new().unwrap();
        let roots = vec![tmp.path().to_path_buf()];
        let target =
            resolve_removal_target(&roots, Some(EngineType::Llm), Some("nope"), None).unwrap();
        let report = remove_installed_model(&target).await;
        assert_eq!(report.outcome, RemovalOutcome::NotInstalled);
        assert!(!report.deleted);
        assert_eq!(report.bytes_deleted, 0);
        assert!(report.files_deleted.is_empty());
    }

    /// ⚠️ **越界必须拒绝** —— 目录外的路径一个字都不许删。
    #[test]
    fn a_target_outside_the_managed_roots_is_refused() {
        let tmp = tempfile::TempDir::new().unwrap();
        let roots = vec![tmp.path().join("models")];
        let outside = tmp.path().join("elsewhere");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("precious.txt"), b"do not delete").unwrap();
        let err = resolve_removal_target(&roots, None, None, Some(&outside)).unwrap_err();
        assert_eq!(err.param(), "target_outside_managed_root");
        assert!(
            outside.join("precious.txt").exists(),
            "越界 ⇒ ⇒ 一个字节都不许动"
        );
    }

    /// ⚠️ **路径穿越必须拒绝**（`..` 逃出受管根）。
    #[test]
    fn a_traversal_in_the_model_id_is_refused() {
        let tmp = tempfile::TempDir::new().unwrap();
        let roots = vec![tmp.path().to_path_buf()];
        let err =
            resolve_removal_target(&roots, Some(EngineType::Llm), Some("../outside"), None)
                .unwrap_err();
        assert_eq!(err.param(), "invalid_model_id");
    }

    /// ⚠️ **引擎层不许整个删掉**（形状不对 ⇒ ⇒ 拒绝）。
    #[test]
    fn the_engine_layer_itself_is_refused() {
        let tmp = tempfile::TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("llm")).unwrap();
        let roots = vec![tmp.path().to_path_buf()];
        let err =
            resolve_removal_target(&roots, None, None, Some(&tmp.path().join("llm"))).unwrap_err();
        assert_eq!(err.param(), "target_too_shallow");
    }

    /// ⚠️ **id 里带引擎前缀也要认**（目录面给的 id 就是那个形状）。
    #[test]
    fn the_engine_prefix_in_the_id_is_understood() {
        let tmp = root_with_model("qwen3-0.6b");
        let roots = vec![tmp.path().to_path_buf()];
        let target =
            resolve_removal_target(&roots, None, Some("llm/qwen3-0.6b"), None).unwrap();
        assert_eq!(target.engine, Some(EngineType::Llm));
        assert_eq!(target.model_id.as_deref(), Some("qwen3-0.6b"));
        assert!(target.path.ends_with("llm/qwen3-0.6b"));
    }
}
