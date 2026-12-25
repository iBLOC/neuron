use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::resumable::PART_SUFFIX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EngineType {
    #[default]
    Llm,
    Tts,
    Asr,
    Rerank,
    Embedding,
    Vision,
    Decision,
    Ocr,
    ImageGen,
    /// ⚠️ **VAD（语音活动检测）** —— 大脑的能力词表里**已经有**这一档
    /// （`Capability::Vad` ⇒ 路由 `/v1/audio/vad`）⇒ ⇒ 它不是本刀新造的
    /// 词 ⇒ ⇒ sherpa 的 Silero VAD（**1.8 MB**）落进来就是**补齐**。
    Vad,
    /// ⚠️ **关键词唤醒（KWS）** —— sherpa-onnx 的 zipformer 关键词识别
    /// （**独立一档**，2026-12-23 用户拍板「可以开槽」）⇒ ⇒ 它是**补齐**
    /// 不是新造：引擎真跑 ＋ 目录面真登记 ＋ 端点真在（`/v1/audio/kws`）。
    Kws,
    /// ⚠️ **音乐（音乐生成）** —— 模型库目录规范的「类型段」沿用
    /// `EngineType::as_str()` ⇒ ⇒ 要让 `models/music/…` 这一格**有出处**，
    /// 这里就得有这一档（规范 v1 §2.2 定的词是 `music`，不带下划线，
    /// 与既有的 `imagegen` 平级）。
    Music,
}

impl EngineType {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "llm" => Ok(Self::Llm),
            "tts" => Ok(Self::Tts),
            "asr" => Ok(Self::Asr),
            "rerank" => Ok(Self::Rerank),
            "embedding" => Ok(Self::Embedding),
            "vision" => Ok(Self::Vision),
            "decision" => Ok(Self::Decision),
            "ocr" => Ok(Self::Ocr),
            "imagegen" | "image-gen" | "image_gen" | "t2i" => Ok(Self::ImageGen),
            "vad" => Ok(Self::Vad),
            "kws" => Ok(Self::Kws),
            "music" => Ok(Self::Music),
            _ => Err(format!("unknown engine type: {s}")),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Llm => "llm",
            Self::Tts => "tts",
            Self::Asr => "asr",
            Self::Rerank => "rerank",
            Self::Embedding => "embedding",
            Self::Vision => "vision",
            Self::Decision => "decision",
            Self::Ocr => "ocr",
            Self::ImageGen => "imagegen",
            Self::Vad => "vad",
            Self::Kws => "kws",
            Self::Music => "music",
        }
    }

    /// **全部族型**（11 个）—— 供「遍历所有族」的那些面用。
    ///
    /// ⚠️ **为什么要有这一份**（2026-12-17）—— 大脑的 `neuron` 公开面
    /// （注册 ＋ 推理测试）**曾经手写**一份族词白名单 ⇒ ⇒ 而那份白名单
    /// 落后于本枚举 ⇒ ⇒ `vad`／`decision`／`ocr`／`imagegen`／`music`
    /// 这五族在脑侧被 400 `unknown capability` 挡在门外 ⇒ ⇒ 手机上点
    /// 「推理测试」得到的是「不认识的族」而不是「这一族没探针」。
    /// ⇒ ⇒ 脑侧那份名单**改成引用本仓这一份** ⇒ ⇒ 本枚举加一族 ⇒ ⇒
    /// 脑侧那条对账（`api::neuron_public` 的单测）**当场红** ⇒ ⇒ 漏不掉。
    pub const ALL: [EngineType; 12] = [
        EngineType::Llm,
        EngineType::Tts,
        EngineType::Asr,
        EngineType::Rerank,
        EngineType::Embedding,
        EngineType::Vision,
        EngineType::Decision,
        EngineType::Ocr,
        EngineType::ImageGen,
        EngineType::Vad,
        EngineType::Kws,
        EngineType::Music,
    ];
}

/// **注册面认得的族词**（**唯一真源**）—— 大脑的 `neuron` 公开面直接引用
/// 这一份（`api::neuron_public::VALID_CAPABILITIES`）⇒ ⇒ 脑侧**不再手写**
/// 一份 ⇒ ⇒ 本仓加一族 ⇒ 脑侧自动认（不再 400 `unknown capability`）。
///
/// ⚠️ **`chronos2` 不是 `EngineType`** —— 那一档（时序预测）有自己独立的
/// 注册表，不占 `models/<族>/` 那一格 ⇒ ⇒ 但它**是**注册面认得的族词
/// ⇒ ⇒ 这一份表里必须有它。
///
/// ⚠️ **这一份只说「认得这个词」** —— 「能不能给它发一次最小推理」是
/// **另一件事**（脑侧另有那份探针族表 ⇒ ⇒ 认得 ≠ 有探针）。
pub const REGISTERABLE_CAPABILITIES: &[&str] = &[
    "llm",
    "tts",
    "asr",
    "rerank",
    "embedding",
    "vision",
    "decision",
    "ocr",
    "imagegen",
    "vad",
    "kws",
    "music",
    "chronos2",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadedModel {
    pub engine: EngineType,
    pub id: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub file_count: u32,
    pub files: Vec<String>,
    pub modified_at: DateTime<Utc>,
    pub compatible_engines: Vec<String>,
}

pub struct Registry {
    roots: Vec<PathBuf>,
}

impl Registry {
    /// Construct a registry with a single root directory. Equivalent
    /// to `Registry::multi(vec![root])`.
    pub fn new(root: PathBuf) -> Self {
        Self { roots: vec![root] }
    }

    /// Construct a registry that scans multiple root directories.
    /// `list()` aggregates entries from all roots; on a
    /// `(engine, id)` collision, the first root wins. `get()` and
    /// `delete()` look at every root in order. `model_path()` and
    /// `root()` always refer to the first root (used for
    /// write/delete operations and for the legacy single-root view).
    pub fn multi(roots: Vec<PathBuf>) -> Self {
        Self { roots }
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Return the first root. Kept for backward compatibility with
    /// code that used `Registry` with a single root and accessed
    /// `.root()` directly (e.g. `pull_model` building `dest_dir`).
    pub fn root(&self) -> &Path {
        &self.roots[0]
    }

    pub fn list(&self) -> Vec<DownloadedModel> {
        use std::collections::HashMap;
        let mut by_key: HashMap<(EngineType, String), DownloadedModel> = HashMap::new();
        for root in &self.roots {
            if !root.is_dir() {
                continue;
            }
            for engine in [
                EngineType::Llm,
                EngineType::Tts,
                EngineType::Asr,
                EngineType::Rerank,
                EngineType::Embedding,
                EngineType::Decision,
                EngineType::Ocr,
                EngineType::ImageGen,
                EngineType::Vad,
                EngineType::Kws,
                EngineType::Music,
            ] {
                let engine_dir = root.join(engine.as_str());
                if !engine_dir.is_dir() {
                    continue;
                }
            if let Ok(entries) = fs::read_dir(&engine_dir) {
                for entry in entries.flatten() {
                    // ⚠️⚠️ **容器目录不当模型**（2026-12-04 真机截图那一刀）：
                    // 清单里带组织前缀的 id（`tencent/WeVisOne-VL-4B`）落盘是
                    // **嵌套目录** `llm/tencent/WeVisOne-VL-4B/` ⇒ ⇒ 顶层那一格
                    // 是**组织容器**，不是模型 —— 递归数文件让它「非空」⇒ ⇒
                    // 被当成一枚叫 `tencent` 的模型（真机读数：对话候选里出现
                    // 裸名 `tencent`）。判据：**本层一个直系文件都没有 ⇒ 不是
                    // 模型**（嵌套 id 由 `get` 按路径解析 ⇒ 目录行的绿勾照旧）。
                    let mut probe = DirScan::default();
                    probe.walk(&entry.path(), &entry.path());
                    if probe.has_part {
                        continue;
                    }
                    if probe.files.is_empty() {
                        continue;
                    }
                    if probe.direct_files == 0 {
                        continue;
                    }
                    if let Some(model) = self.scan_model_dir(engine, &entry.path()) {
                        let key = (engine, model.id.clone());
                        by_key.entry(key).or_insert(model);
                    }
                }
            }
            }
        }
        let mut out: Vec<DownloadedModel> = by_key.into_values().collect();
        out.sort_by(|a, b| {
            (a.engine.as_str(), a.id.as_str()).cmp(&(b.engine.as_str(), b.id.as_str()))
        });
        out
    }

    pub fn get(&self, engine: EngineType, id: &str) -> Option<DownloadedModel> {
        for root in &self.roots {
            let path = root.join(engine.as_str()).join(id);
            if path.is_dir()
                && let Some(mut m) = self.scan_model_dir(engine, &path)
            {
                // ⚠️ **身份用请求的那一份**（2026-12-04）—— 嵌套 id
                // （`tencent/WeVisOne-VL-4B`）的落盘路径末段只是**仓名**，
                // `scan_model_dir` 取 `file_name()` 会把组织段丢掉 ⇒ ⇒
                // 判据当场逮到过（id 变成 `WeVisOne-VL-4B`）。调用方
                // 要的就是这个 id ⇒ ⇒ 以它为准。
                m.id = id.to_string();
                return Some(m);
            }
        }
        None
    }

    pub fn delete(&self, engine: EngineType, id: &str) -> Result<(), String> {
        validate_model_id(id)?;
        let path = self.model_path(engine, id);
        if !path.is_dir() {
            return Err(format!("model not found: {}/{}", engine.as_str(), id));
        }
        fs::remove_dir_all(&path).map_err(|e| format!("failed to delete {}: {}", path.display(), e))
    }

    pub fn model_path(&self, engine: EngineType, id: &str) -> PathBuf {
        self.root().join(engine.as_str()).join(id)
    }

    fn scan_model_dir(&self, engine: EngineType, path: &Path) -> Option<DownloadedModel> {
        let id = path.file_name()?.to_str()?.to_string();
        // ⚠️ **递归数文件**（此前只数顶层）—— HF 仓里带子目录的文件
        // （`subdir/model.safetensors`）也是这个模型的一部分；只数顶层
        // ⇒ 那一类**完整**模型 size_bytes=0／file_count=0 ⇒ 绿勾说假话。
        let mut scan = DirScan::default();
        scan.walk(path, path);
        // ⚠️⚠️ **半截不算已下载**（2026-12-03「取消后模型被识别」那一刀）
        // —— 还挂着 `<最终名>.part` 暂存件 ⇒ 有文件没下完 ⇒ 这个目录
        // 不是「已下载的模型」。此前任何目录只要有 ≥1 个文件就报 Some
        // ⇒ 取消／失败留下的半截（顶着最终名）被各张脸当成绿色。
        if scan.has_part {
            return None;
        }
        // ⚠️ **空目录不算**（真机读数：available=true 而 size_bytes=0／
        // file_count=0 ⇒ 绿勾说假话）。
        if scan.files.is_empty() {
            return None;
        }

        let modified_at: DateTime<Utc> = scan.latest_mtime.into();

        Some(DownloadedModel {
            engine,
            id,
            path: path.to_path_buf(),
            size_bytes: scan.size_bytes,
            file_count: scan.files.len() as u32,
            files: scan.files,
            modified_at,
            compatible_engines: detect_compatible_engines(path),
        })
    }
}

/// ⚠️ **一次递归的目录扫描** —— 数真文件、跳过 `.part` 暂存件、
/// 有暂存件就记住（`has_part`）；**直系文件数**（`direct_files`）单独记
/// —— 「本层有没有文件」是**容器目录**（组织前缀那一层）与真模型的
/// 分界线（`list()` 的判据；`get` 按路径解析不吃它）。
struct DirScan {
    size_bytes: u64,
    files: Vec<String>,
    latest_mtime: SystemTime,
    has_part: bool,
    direct_files: usize,
}

impl Default for DirScan {
    fn default() -> Self {
        Self {
            size_bytes: 0,
            files: Vec::new(),
            latest_mtime: SystemTime::UNIX_EPOCH,
            has_part: false,
            direct_files: 0,
        }
    }
}

impl DirScan {
    fn walk(&mut self, root: &Path, dir: &Path) {
        // 读不到的子目录只贡献不了文件（根读不到 ⇒ 空 ⇒ None，
        // 与旧「read_dir().ok()?」同判）。
        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let entry_path = entry.path();
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.is_dir() {
                self.walk(root, &entry_path);
                continue;
            }
            if !metadata.is_file() {
                continue;
            }
            let name = entry.file_name();
            if name.to_string_lossy().ends_with(PART_SUFFIX) {
                // ⚠️ 暂存件不算「盘上真有」——那是半截的形状。
                self.has_part = true;
                continue;
            }
            self.size_bytes += metadata.len();
            if let Ok(rel) = entry_path.strip_prefix(root) {
                let rel_str = rel.to_string_lossy().to_string();
                // ⚠️ **直系文件**（rel 路径里没有分隔符）—— 容器目录的
                // 分界线（`list()` 的判据；Windows 的分隔符是 `\`）。
                if !rel_str.contains('/') && !rel_str.contains('\\') {
                    self.direct_files += 1;
                }
                self.files.push(rel_str);
            }
            if let Ok(mtime) = metadata.modified()
                && mtime > self.latest_mtime
            {
                self.latest_mtime = mtime;
            }
        }
    }
}

fn detect_compatible_engines(path: &Path) -> Vec<String> {
    let mut engines = Vec::new();
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.ends_with(".tflite") {
                    engines.push("litert".to_string());
                } else if name.ends_with(".safetensors") || name == "config.json" {
                    engines.push("candle".to_string());
                } else if name.ends_with(".mpk") {
                    engines.push("burn".to_string());
                } else if name.ends_with(".gguf") {
                    // ⚠️⚠️ **GGUF 那一族**（2026-12-07 刀）—— Qwen3-ASR 走
                    // llama.cpp 那条腿 ⇒ ⇒ 以前 .gguf **不被任何引擎认**
                    // ⇒ ⇒ 盘上放一份 Qwen3-ASR，compatible_engines 是
                    // **空数组** ⇒ ⇒ 客户端自动发现**走不到它** ⇒ ⇒
                    // 「支持」这一格在目录面上是空的。
                    engines.push("llamacpp".to_string());
                }
            }
        }
    }
    engines.sort();
    engines.dedup();
    engines
}

pub fn validate_model_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("model id cannot be empty".to_string());
    }
    if id.starts_with('/') {
        return Err("model id cannot be an absolute path".to_string());
    }
    if id.contains("..") {
        return Err("model id cannot contain '..'".to_string());
    }
    for c in id.chars() {
        if !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_' | '.' | '/' | ':' | '@') {
            return Err(format!("invalid character in model id: {c:?}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn make_fake_model(root: &Path, engine: EngineType, id: &str, files: &[&str]) {
        let dir = root.join(engine.as_str()).join(id);
        fs::create_dir_all(&dir).unwrap();
        for f in files {
            fs::write(dir.join(f), b"fake content").unwrap();
        }
    }

    #[test]
    fn test_engine_type_parse_valid() {
        assert_eq!(EngineType::parse("llm").unwrap(), EngineType::Llm);
        assert_eq!(EngineType::parse("LLM").unwrap(), EngineType::Llm);
        assert_eq!(EngineType::parse("rerank").unwrap(), EngineType::Rerank);
    }

    #[test]
    fn test_engine_type_parse_invalid() {
        assert!(EngineType::parse("foo").is_err());
    }

    #[test]
    fn test_engine_type_as_str_roundtrip() {
        for e in [
            EngineType::Llm,
            EngineType::Tts,
            EngineType::Asr,
            EngineType::Rerank,
            EngineType::Embedding,
        ] {
            assert_eq!(EngineType::parse(e.as_str()).unwrap(), e);
        }
    }

    #[test]
    fn test_engine_type_embedding_parses() {
        assert_eq!(
            EngineType::parse("embedding").unwrap(),
            EngineType::Embedding
        );
        assert_eq!(
            EngineType::parse("EMBEDDING").unwrap(),
            EngineType::Embedding
        );
        assert_eq!(EngineType::Embedding.as_str(), "embedding");
    }

    #[test]
    fn test_registry_list_finds_downloaded_models() {
        let tmp = TempDir::new().unwrap();
        make_fake_model(
            tmp.path(),
            EngineType::Llm,
            "qwen2.5-0.5b",
            &["config.json", "model.safetensors"],
        );
        make_fake_model(tmp.path(), EngineType::Rerank, "bge-base", &["config.json"]);

        let r = Registry::new(tmp.path().to_path_buf());
        let models = r.list();
        assert_eq!(models.len(), 2);

        let llm = models.iter().find(|m| m.engine == EngineType::Llm).unwrap();
        assert_eq!(llm.id, "qwen2.5-0.5b");
        assert_eq!(llm.file_count, 2);

        let rerank = models
            .iter()
            .find(|m| m.engine == EngineType::Rerank)
            .unwrap();
        assert_eq!(rerank.id, "bge-base");
    }

    #[test]
    fn test_registry_get_returns_details() {
        let tmp = TempDir::new().unwrap();
        make_fake_model(tmp.path(), EngineType::Llm, "test-model", &["config.json"]);

        let r = Registry::new(tmp.path().to_path_buf());
        let m = r.get(EngineType::Llm, "test-model").unwrap();
        assert_eq!(m.id, "test-model");
        assert_eq!(m.engine, EngineType::Llm);
    }

    #[test]
    fn test_registry_get_nonexistent_returns_none() {
        let tmp = TempDir::new().unwrap();
        let r = Registry::new(tmp.path().to_path_buf());
        assert!(r.get(EngineType::Llm, "nonexistent").is_none());
    }

    /// ⚠️⚠️ **半截不算已下载**（2026-12-03「取消后模型被识别」那一刀）——
    /// 还挂着 `.part` 暂存件的目录**不是**已下载模型 ⇒ `get`／`list`
    /// 都不许报 Some。此前任何目录只要有 ≥1 个文件就报 Some ⇒ 取消／
    /// 失败留下的半截被目录、`/v1/models`、内置供应商卡当成绿色。
    #[test]
    fn test_registry_dir_with_part_staging_files_is_not_a_model() {
        let tmp = TempDir::new().unwrap();
        let r = Registry::new(tmp.path().to_path_buf());

        // 只有半截（取消落在权重中途）⇒ 完全不算。
        let part_only = tmp.path().join("llm").join("part-only");
        fs::create_dir_all(&part_only).unwrap();
        fs::write(part_only.join("model.safetensors.part"), b"half").unwrap();
        assert!(
            r.get(EngineType::Llm, "part-only").is_none(),
            "只有 .part 的目录不许被当成已下载模型"
        );
        assert!(
            !r.list().iter().any(|m| m.id == "part-only"),
            "list() 与 get() 必须同判"
        );

        // 小文件已落地 ＋ 权重还是半截 ⇒ 模型整体没下完 ⇒ 不算。
        let half_repo = tmp.path().join("llm").join("half-repo");
        fs::create_dir_all(&half_repo).unwrap();
        fs::write(half_repo.join("config.json"), b"{}").unwrap();
        fs::write(half_repo.join("model.safetensors.part"), b"half").unwrap();
        assert!(
            r.get(EngineType::Llm, "half-repo").is_none(),
            "还挂着 .part ⇒ 有文件没下完 ⇒ 不算已下载"
        );

        // 下载走完（.part 改名成最终名）⇒ 算。
        fs::rename(
            half_repo.join("model.safetensors.part"),
            half_repo.join("model.safetensors"),
        )
        .unwrap();
        let m = r.get(EngineType::Llm, "half-repo").unwrap();
        assert_eq!(m.file_count, 2, "改完名才算齐");
    }

    /// ⚠️ **空目录不算**（真机读数：available=true 而 size_bytes=0／
    /// file_count=0 ⇒ 绿勾说假话）。旧实现连空目录都报 Some。
    #[test]
    fn test_registry_empty_dir_is_not_a_model() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("llm").join("empty-model")).unwrap();
        let r = Registry::new(tmp.path().to_path_buf());
        assert!(r.get(EngineType::Llm, "empty-model").is_none());
        assert!(!r.list().iter().any(|m| m.id == "empty-model"));
    }

    /// ⚠️ **递归数文件** —— HF 仓里带子目录的文件也是模型的一部分；
    /// 只数顶层 ⇒ 那一类完整模型 size_bytes=0／file_count=0。
    #[test]
    fn test_registry_scan_walks_subdirectories() {
        let tmp = TempDir::new().unwrap();
        let nested = tmp.path().join("llm").join("nested-model").join("blob");
        fs::create_dir_all(&nested).unwrap();
        fs::write(tmp.path().join("llm").join("nested-model").join("config.json"), b"{}")
            .unwrap();
        fs::write(nested.join("model.safetensors"), b"weights").unwrap();
        let r = Registry::new(tmp.path().to_path_buf());
        let m = r.get(EngineType::Llm, "nested-model").unwrap();
        assert_eq!(m.file_count, 2, "子目录里的文件也要数进来");
        assert!(m.size_bytes >= 2 + 7);
    }

    /// ⚠️⚠️ **组织容器目录不当模型**（2026-12-04 真机截图那一刀）：
    /// 清单里带组织前缀的 id（`tencent/WeVisOne-VL-4B`）落盘是**嵌套
    /// 目录** `llm/tencent/WeVisOne-VL-4B/` ⇒ ⇒ 顶层那一格是**组织容器**
    /// —— 递归数文件让它「非空」⇒ ⇒ 被当成一枚叫 `tencent` 的模型
    /// （真机读数：对话候选里出现裸名 `tencent`，与真模型同图）。
    /// 判据：**本层一个直系文件都没有 ⇒ 容器 ⇒ 不当模型**；嵌套 id 由
    /// `get` 按路径解析 ⇒ 目录行的绿勾照旧。
    #[test]
    fn test_registry_org_container_dir_is_not_a_model() {
        let tmp = TempDir::new().unwrap();
        let nested = tmp.path().join("llm").join("tencent").join("WeVisOne-VL-4B");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("model.safetensors"), b"weights").unwrap();
        fs::write(nested.join("config.json"), b"{}").unwrap();
        let r = Registry::new(tmp.path().to_path_buf());

        // ⚠️ **中毒那一格**：容器不许浮出来（真机那张截图的病）。
        assert!(
            !r.list().iter().any(|m| m.id == "tencent"),
            "组织容器目录不许被当成一枚叫 `tencent` 的模型"
        );
        // ✅ 嵌套 id 照旧按路径解析（目录面绿勾的来源）。
        let m = r
            .get(EngineType::Llm, "tencent/WeVisOne-VL-4B")
            .expect("嵌套 id 必须能按路径解析");
        assert_eq!(m.id, "tencent/WeVisOne-VL-4B");
        assert_eq!(m.file_count, 2);

        // ✅ 正控：顶层模型照旧列出（容器判据不许误伤普通模型）。
        make_fake_model(
            tmp.path(),
            EngineType::Llm,
            "plain-model",
            &["config.json", "model.safetensors"],
        );
        assert!(r.list().iter().any(|m| m.id == "plain-model"));

        // ⚠️ **容器里嵌套着半截**（下载在飞）⇒ 整组都不许出。
        let half = tmp.path().join("llm").join("org2").join("half-nested");
        fs::create_dir_all(&half).unwrap();
        fs::write(half.join("model.safetensors.part"), b"half").unwrap();
        assert!(
            !r.list().iter().any(|m| m.id == "org2"),
            "容器里只有半截 ⇒ 容器也不许出"
        );
        assert!(
            r.get(EngineType::Llm, "org2/half-nested").is_none(),
            "半截的嵌套 id 也不许报绿"
        );
    }

    #[test]
    fn test_registry_delete_removes_dir() {
        let tmp = TempDir::new().unwrap();
        make_fake_model(tmp.path(), EngineType::Llm, "to-delete", &["config.json"]);

        let r = Registry::new(tmp.path().to_path_buf());
        assert!(r.delete(EngineType::Llm, "to-delete").is_ok());
        assert!(!tmp.path().join("llm/to-delete").exists());
    }

    #[test]
    fn test_registry_delete_nonexistent_returns_error() {
        let tmp = TempDir::new().unwrap();
        let r = Registry::new(tmp.path().to_path_buf());
        assert!(r.delete(EngineType::Llm, "nonexistent").is_err());
    }

    #[test]
    fn test_validate_id_accepts_valid() {
        assert!(validate_model_id("qwen2.5-0.5b").is_ok());
        assert!(validate_model_id("bge-reranker-base").is_ok());
        assert!(validate_model_id("model_with.dots").is_ok());
        assert!(validate_model_id("org/model").is_ok());
        assert!(validate_model_id("model:v1").is_ok());
        assert!(validate_model_id("model@v1.0").is_ok());
    }

    #[test]
    fn test_validate_id_rejects_path_traversal() {
        assert!(validate_model_id("../etc/passwd").is_err());
        assert!(validate_model_id("foo/../bar").is_err());
        assert!(validate_model_id("/abs/path").is_err());
        assert!(validate_model_id("").is_err());
        assert!(validate_model_id("foo$bar").is_err());
    }

    // -- multi-root --

    #[test]
    fn test_registry_multi_aggregates_across_roots() {
        let tmp1 = TempDir::new().unwrap();
        let tmp2 = TempDir::new().unwrap();
        make_fake_model(tmp1.path(), EngineType::Llm, "alpha", &["config.json"]);
        make_fake_model(tmp2.path(), EngineType::Llm, "beta", &["config.json"]);
        make_fake_model(tmp2.path(), EngineType::Rerank, "gamma", &["config.json"]);

        let r = Registry::multi(vec![tmp1.path().to_path_buf(), tmp2.path().to_path_buf()]);
        let models = r.list();
        assert_eq!(models.len(), 3);
        let ids: Vec<String> = models.iter().map(|m| m.id.clone()).collect();
        assert!(ids.contains(&"alpha".to_string()));
        assert!(ids.contains(&"beta".to_string()));
        assert!(ids.contains(&"gamma".to_string()));
    }

    #[test]
    fn test_registry_multi_first_root_wins_on_collision() {
        let tmp1 = TempDir::new().unwrap();
        let tmp2 = TempDir::new().unwrap();
        make_fake_model(tmp1.path(), EngineType::Llm, "shared", &["config.json"]);
        make_fake_model(tmp2.path(), EngineType::Llm, "shared", &["config.json"]);

        let r = Registry::multi(vec![tmp1.path().to_path_buf(), tmp2.path().to_path_buf()]);
        let models = r.list();
        let shared: Vec<&DownloadedModel> = models.iter().filter(|m| m.id == "shared").collect();
        assert_eq!(shared.len(), 1);
        assert!(shared[0].path.starts_with(tmp1.path()));
    }

    #[test]
    fn test_registry_multi_get_searches_all_roots() {
        let tmp1 = TempDir::new().unwrap();
        let tmp2 = TempDir::new().unwrap();
        make_fake_model(tmp1.path(), EngineType::Llm, "in-first", &["config.json"]);
        make_fake_model(tmp2.path(), EngineType::Llm, "in-second", &["config.json"]);

        let r = Registry::multi(vec![tmp1.path().to_path_buf(), tmp2.path().to_path_buf()]);
        assert!(r.get(EngineType::Llm, "in-first").is_some());
        assert!(r.get(EngineType::Llm, "in-second").is_some());
        assert!(r.get(EngineType::Llm, "missing").is_none());
    }

    #[test]
    fn test_registry_multi_skips_nonexistent_roots() {
        let tmp = TempDir::new().unwrap();
        make_fake_model(tmp.path(), EngineType::Llm, "real", &["config.json"]);

        let r = Registry::multi(vec![
            PathBuf::from("/nonexistent/path/12345"),
            tmp.path().to_path_buf(),
        ]);
        let models = r.list();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "real");
    }

    /// **族词表不许漏族**（2026-12-17）—— 这一份是**脑侧白名单的唯一真源**
    /// ⇒ ⇒ 本枚举加了族而这张表没加 ⇒ ⇒ 脑侧就会把那一族挡在
    /// 400 `unknown capability` 门外 ⇒ ⇒ 这条判据当场红。
    #[test]
    fn every_engine_type_is_a_registerable_capability_word() {
        for engine in EngineType::ALL {
            assert!(
                REGISTERABLE_CAPABILITIES.contains(&engine.as_str()),
                "族型 {:?}（词 {:?}）不在注册面认得的族词表里 ⇒ ⇒ 脑侧那一族会被 400 挡在门外",
                engine,
                engine.as_str()
            );
        }
        // ⚠️ `chronos2` 不是 `EngineType`（它有自己独立的注册表）⇒ ⇒
        // 这条**必须单独钉**：它少了，脑侧就把「时序预测」那一族挡在门外。
        assert!(
            REGISTERABLE_CAPABILITIES.contains(&"chronos2"),
            "时序预测（chronos2）是注册面认得的族词 ⇒ ⇒ 不许从表里掉出去"
        );
    }

    /// **负控：这张表不是「什么都收」** —— 不认识的词不许在里面。
    #[test]
    fn the_capability_word_table_is_not_a_yes_machine() {
        for bogus in ["stt", "vad2", "", "LLM ", "image_gen"] {
            assert!(
                !REGISTERABLE_CAPABILITIES.contains(&bogus),
                "表里不许有 {bogus:?} ⇒ ⇒ 脑侧会拿它当合法族词收下"
            );
        }
    }
}
