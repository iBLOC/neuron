//! 运行物清单的数据模型（scripts/neuron-runtime-artifacts.json 的 schema）。
//!
//! 口径照 scripts/neuron-bundled-models.json 的既有做法：**每条都要能回答
//! 「这是什么／从哪来／是不是那一份字节／落在哪／适用哪台机器／坏了会怎样」**。
//!
//! 两条硬约定：
//!   1. **下载件必须有校验值** —— 没有校验值 ⇒ 下载器 fail-closed（拒绝安装），
//!      宁可这一档 unavailable，也不许装一个来路不明的字节。
//!   2. **kind 决定它从哪来** —— bundled＝随安装包；on-demand＝首次启用时静默下载；
//!      user-provided＝用户/企业已备好的离线目录；user-installed＝用户自己装的驱动。

use std::collections::BTreeMap;
use std::fmt;

use super::archive::ArchiveFormat;

/// 清单错误。
#[derive(Debug)]
pub struct ManifestError(pub String);

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "runtime-artifacts manifest: {}", self.0)
    }
}

impl std::error::Error for ManifestError {}

fn err<T>(msg: impl Into<String>) -> Result<T, ManifestError> {
    Err(ManifestError(msg.into()))
}

/// 运行物的归属。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactKind {
    /// 随安装包一起分发。
    Bundled,
    /// 首次启用该档时静默下载并缓存。
    OnDemand,
    /// 用户/企业已备好（离线目录），不联网。
    UserProvided,
    /// 依赖用户自己装的驱动/运行时（不随包、不下载）。
    UserInstalled,
}

impl ArtifactKind {
    /// 是否需要下载器去取。
    pub fn downloadable(&self) -> bool {
        matches!(self, ArtifactKind::OnDemand)
    }
}

/// 目标平台。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    WinX64,
    LinuxX64,
    #[serde(rename = "macos")]
    MacOs,
    Android,
}

impl Platform {
    /// 当前构建平台。
    pub fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Platform::WinX64
        }
        #[cfg(target_os = "linux")]
        {
            Platform::LinuxX64
        }
        #[cfg(target_os = "macos")]
        {
            Platform::MacOs
        }
        #[cfg(target_os = "android")]
        {
            Platform::Android
        }
        #[cfg(not(any(
            target_os = "windows",
            target_os = "linux",
            target_os = "macos",
            target_os = "android"
        )))]
        {
            Platform::WinX64
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Platform::WinX64 => "win-x64",
            Platform::LinuxX64 => "linux-x64",
            Platform::MacOs => "macos",
            Platform::Android => "android",
        }
    }
}

/// EP 集合的作用域。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EpScope {
    /// ORT 的执行提供方集合（参与 EP 选档）。
    Ort,
    /// 其它后端自己的加速运行物集合（sherpa CUDA 之类 —— **不参与 ORT 选档**）。
    BackendLibrary,
}

impl Default for EpScope {
    fn default() -> Self {
        EpScope::Ort
    }
}

/// 设备类（EP 集合服务的是哪一类硬件）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeviceClass {
    /// CPU。
    Cpu,
    /// NVIDIA 独显（CUDA）。
    NvidiaGpu,
    /// Intel NPU（OpenVINO device_type=NPU）。
    IntelNpu,
    /// 任意 DX12 设备（DirectML：核显也在这里）。
    Dx12Gpu,
    /// 加速运行物本身（cuDNN / cuBLAS 之类，不是 EP）。
    AcceleratorLibrary,
}

/// 换档机制。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SwapMode {
    /// 换一份 onnxruntime.dll 即得（DirectML / OpenVINO）。
    SingleDylib,
    /// 必须整套原子替换（NVIDIA CUDA 栈：dll 与 CUDA 运行时 ABI 锁定）。
    WholeSet,
}

/// 失败语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FailureSemantics {
    /// 坏了 ⇒ 降一档继续跑（CPU 兜底）。
    Fallback,
    /// 坏了 ⇒ 该能力直接不可用（不假装有）。
    Unavailable,
}

/// 校验算法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HashAlgorithm {
    Sha256,
    Sha512,
}

impl HashAlgorithm {
    pub fn as_str(&self) -> &'static str {
        match self {
            HashAlgorithm::Sha256 => "sha256",
            HashAlgorithm::Sha512 => "sha512",
        }
    }
}

/// 一个 EP 集合（= 一套"换档即得"的运行物）。
///
/// **一次只能激活一个 EP 集合** —— ort 是 load-dynamic，一次只 LoadLibrary 一份
/// onnxruntime.dll ⇒ ⇒ DirectML 与 CUDA 不可并存。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EpSet {
    /// 集合 id（如 cuda / directml / openvino / cpu）。
    pub id: String,
    /// 人读标题。
    pub title: String,
    /// 优先级（**大的先用**）—— 这是全局唯一的排序真相源。
    pub priority: u32,
    /// 服务的设备类。
    pub device_class: DeviceClass,
    /// 换档机制。
    pub swap_mode: SwapMode,
    /// 是否必须整套原子替换。
    #[serde(default)]
    pub atomic: bool,
    /// 作用域（默认 ort；backend-library 的集合不参与 ORT 选档）。
    #[serde(default)]
    pub scope: EpScope,
    /// 成员（artifact id）。
    pub members: Vec<String>,
    /// 该集合失败时的语义。
    pub failure: FailureSemantics,
    /// 说明（为什么这么排 / 有什么坑）。
    #[serde(default)]
    pub note: String,
}

/// 一件运行物。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Artifact {
    /// 唯一 id。
    pub id: String,
    /// 组件名（onnxruntime / directml / cuda / cudnn / sherpa / litert …）。
    pub component: String,
    /// 归属。
    pub kind: ArtifactKind,
    /// 属于哪个 EP 集合（None ＝ 不参与 EP 选档）。
    #[serde(default)]
    pub ep_set: Option<String>,
    /// 目标平台。
    pub platform: Platform,
    /// 官方来源 URL。
    #[serde(default)]
    pub url: Option<String>,
    /// sha256（上游发布 sha256 时填）。
    #[serde(default)]
    pub sha256: Option<String>,
    /// sha512（上游只发布 sha512 时填，如 NuGet 包）。
    #[serde(default)]
    pub sha512: Option<String>,
    /// 下载器强制校验哪一个。
    pub hash_algorithm: HashAlgorithm,
    /// 体积字节（查不到就空 ＋ bytes_status 写「未核」）。
    #[serde(default)]
    pub bytes: Option<u64>,
    /// 体积的核验状态（空 ＝ 已核）。
    #[serde(default)]
    pub bytes_status: Option<String>,
    /// 许可标识（MIT / Apache-2.0 / CUDA-Toolkit-EULA / cuDNN …）。
    #[serde(default)]
    pub license: Option<String>,
    /// 随运行物落盘的许可文件名。
    #[serde(default)]
    pub license_files: Vec<String>,
    /// 再分发条件（写清）。
    #[serde(default)]
    pub license_note: Option<String>,
    /// 许可结论是否已实核（false ＝ 未实核＋原因写进 license_note）。
    #[serde(default)]
    pub license_verified: bool,
    /// 归档格式（None ＝ 裸文件）。
    #[serde(default)]
    pub archive: Option<ArchiveFormat>,
    /// 解包后的落盘相对路径（相对缓存根；归档件＝解包目录，裸文件＝文件路径）。
    pub install_path: String,
    /// 归档件里 onnxruntime.dll 的相对路径（相对解包目录）。
    #[serde(default)]
    pub dylib_subpath: Option<String>,
    /// 这一件里需要在运行时可被加载的子目录（相对解包目录；如 CUDA 的 bin/x64）。
    #[serde(default)]
    pub dll_search_paths: Vec<String>,
    /// 这件东西提供什么（文件名 / 能力名）。
    #[serde(default)]
    pub provides: Option<String>,
    /// 依赖别的哪些件。
    #[serde(default)]
    pub requires: Vec<String>,
    /// 失败语义。
    pub failure: FailureSemantics,
    /// 备注。
    #[serde(default)]
    pub note: String,
}

impl Artifact {
    /// 该件应当被校验的（算法, 十六进制）。
    ///
    /// 返回 None ＝ **没有校验值** ⇒ 下载器必须 fail-closed。
    pub fn expected_hash(&self) -> Option<(HashAlgorithm, &str)> {
        match self.hash_algorithm {
            HashAlgorithm::Sha256 => self.sha256.as_deref().map(|h| (HashAlgorithm::Sha256, h)),
            HashAlgorithm::Sha512 => self.sha512.as_deref().map(|h| (HashAlgorithm::Sha512, h)),
        }
    }

    /// 这件运行物里的 onnxruntime.dll 落在哪（相对已解析的落盘根）。
    pub fn dylib_path_under(&self, resolved_root: &std::path::Path) -> Option<std::path::PathBuf> {
        let provides = self.provides.as_deref()?;
        if !provides.eq_ignore_ascii_case("onnxruntime.dll") {
            return None;
        }
        match self.archive {
            None => Some(resolved_root.to_path_buf()),
            Some(_) => {
                let sub = self.dylib_subpath.as_deref()?;
                Some(resolved_root.join(sub))
            }
        }
    }

    /// 体积的显示文本（查不到就写「未核」）。
    pub fn bytes_text(&self) -> String {
        match (self.bytes, self.bytes_status.as_deref()) {
            (Some(b), _) => b.to_string(),
            (None, Some(s)) => format!("未核（{s}）"),
            (None, None) => "未核".to_string(),
        }
    }
}

/// 整份清单。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Manifest {
    /// schema 版本。
    pub schema_version: u32,
    /// 一句话说明。
    #[serde(default)]
    pub note: String,
    /// 纪律条目（照 bundled-models 的做法，把硬约定写进文件本身）。
    #[serde(default)]
    pub discipline: Vec<String>,
    /// EP 集合。
    #[serde(default)]
    pub ep_sets: Vec<EpSet>,
    /// 运行物。
    pub artifacts: Vec<Artifact>,
}

impl Manifest {
    /// 解析 JSON 文本。
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let m: Manifest = serde_json::from_str(text).map_err(|e| ManifestError(format!("JSON 解析失败：{e}")))?;
        m.validate()?;
        Ok(m)
    }

    /// 读文件并解析。
    pub fn load(path: &std::path::Path) -> Result<Self, ManifestError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| ManifestError(format!("读清单失败（{}）：{e}", path.display())))?;
        Self::parse(&text)
    }

    /// 按 id 取运行物。
    pub fn artifact(&self, id: &str) -> Option<&Artifact> {
        self.artifacts.iter().find(|a| a.id == id)
    }

    /// 按 id 取 EP 集合。
    pub fn ep_set(&self, id: &str) -> Option<&EpSet> {
        self.ep_sets.iter().find(|s| s.id == id)
    }

    /// 某一平台上的全部运行物。
    pub fn artifacts_for(&self, platform: Platform) -> Vec<&Artifact> {
        self.artifacts
            .iter()
            .filter(|a| a.platform == platform)
            .collect()
    }

    /// 校验清单自洽性 —— **清单本身写错 ⇒ 当场报错，不许糊过去**。
    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.schema_version == 0 {
            return err("schema_version 必须是正整数");
        }
        let mut ids: BTreeMap<&str, &Artifact> = BTreeMap::new();
        for a in &self.artifacts {
            if ids.insert(&a.id, a).is_some() {
                return err(format!("运行物 id 重复：{}", a.id));
            }
            if a.install_path.is_empty() {
                return err(format!("运行物 {} 缺 install_path", a.id));
            }
            if a.install_path.starts_with('/') || a.install_path.contains("..") {
                return err(format!("运行物 {} 的 install_path 必须是安全的相对路径", a.id));
            }
            if a.kind.downloadable() {
                if a.url.is_none() {
                    return err(format!("按需下载件 {} 缺 url", a.id));
                }
                if a.expected_hash().is_none() {
                    return err(format!(
                        "按需下载件 {} 缺校验值（{}）—— 没有校验值就不许下载（fail-closed）",
                        a.id,
                        a.hash_algorithm.as_str()
                    ));
                }
            }
            if let Some(set) = &a.ep_set {
                if self.ep_set(set).is_none() {
                    return err(format!("运行物 {} 指向不存在的 EP 集合 {}", a.id, set));
                }
            }
        }
        for set in &self.ep_sets {
            if set.members.is_empty() {
                return err(format!("EP 集合 {} 没有成员", set.id));
            }
            for m in &set.members {
                if self.artifact(m).is_none() {
                    return err(format!("EP 集合 {} 指向不存在的运行物 {}", set.id, m));
                }
            }
        }
        Ok(())
    }

    /// 某一平台的 EP 集合，按优先级从高到低排。
    pub fn ep_sets_for(&self, platform: Platform) -> Vec<&EpSet> {
        let mut sets: Vec<&EpSet> = self
            .ep_sets
            .iter()
            .filter(|s| s.scope == EpScope::Ort)
            .filter(|s| {
                s.members
                    .iter()
                    .any(|m| self.artifact(m).map(|a| a.platform == platform).unwrap_or(false))
            })
            .collect();
        sets.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        sets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "schema_version": 1,
      "note": "样例",
      "ep_sets": [
        {"id":"cpu","title":"CPU","priority":0,"device_class":"cpu","swap_mode":"single-dylib","members":["ort-cpu"],"failure":"fallback","note":""},
        {"id":"cuda","title":"CUDA","priority":30,"device_class":"nvidia-gpu","swap_mode":"whole-set","atomic":true,"members":["ort-cuda","cudart"],"failure":"fallback","note":"ABI 锁定"}
      ],
      "artifacts": [
        {"id":"ort-cpu","component":"onnxruntime","kind":"bundled","ep_set":"cpu","platform":"win-x64","sha256":null,"sha512":null,"hash_algorithm":"sha256","install_path":"ort/cpu/onnxruntime.dll","failure":"fallback","note":""},
        {"id":"ort-cuda","component":"onnxruntime","kind":"on-demand","ep_set":"cuda","platform":"win-x64","url":"https://example/ort.zip","sha256":"aabb","sha512":null,"hash_algorithm":"sha256","bytes":123,"install_path":"ort/cuda/onnxruntime.dll","failure":"fallback","note":""},
        {"id":"cudart","component":"cuda","kind":"on-demand","ep_set":"cuda","platform":"win-x64","url":"https://example/cudart.zip","sha256":"ccdd","sha512":null,"hash_algorithm":"sha256","bytes":456,"install_path":"ort/cuda/cudart/lib","failure":"fallback","note":""}
      ]
    }"#;

    #[test]
    fn parses_and_validates() {
        let m = Manifest::parse(SAMPLE).unwrap();
        assert_eq!(m.artifacts.len(), 3);
        assert_eq!(m.ep_sets.len(), 2);
        let sets = m.ep_sets_for(Platform::WinX64);
        assert_eq!(sets[0].id, "cuda");
        assert_eq!(sets[1].id, "cpu");
        assert!(sets[0].atomic);
        assert_eq!(sets[0].swap_mode, SwapMode::WholeSet);
    }

    #[test]
    fn rejects_missing_hash_for_downloadable() {
        let bad = SAMPLE.replace("\"sha256\":\"aabb\"", "\"sha256\":null");
        let err = Manifest::parse(&bad).unwrap_err();
        assert!(err.0.contains("fail-closed"));
    }

    #[test]
    fn rejects_unknown_member() {
        let bad = SAMPLE.replace("\"members\":[\"ort-cpu\"]", "\"members\":[\"nope\"]");
        assert!(Manifest::parse(&bad).is_err());
    }

    #[test]
    fn rejects_escaping_install_path() {
        let bad = SAMPLE.replace("\"install_path\":\"ort/cpu/onnxruntime.dll\"", "\"install_path\":\"../evil.dll\"");
        assert!(Manifest::parse(&bad).is_err());
    }
}
