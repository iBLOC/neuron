use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{
    EmbeddingImpl, EmbeddingRegistryKey, EmbeddingRequest, EmbeddingResponse, NeuronError,
    RegisteredEmbedding,
};
use crate::config::{DeviceSelection, NeuronConfig, ResourceTracker};
use crate::embedding::EmbeddingRuntime;
use crate::llm::ModelInfo;

#[cfg(feature = "candle")]
use crate::embedding::candle::MiniLmL6V2EmbeddingRuntime;

#[cfg(feature = "candle")]
use crate::embedding::gemma2::runtime::EmbeddingGemma2Runtime;

#[cfg(feature = "llamacpp")]
use crate::embedding::llamacpp::LlamaCppEmbeddingRuntime;

use crate::embedding::gguf::{has_embedding_text_gguf, memory_budget_for_shape, shape_for_model_id};

/// **boot 扫盘的结果** —— 一行一条，说清「注册上了」还是「为什么没注册」。
#[derive(Debug, Clone)]
pub struct EmbeddingAutoRegisterOutcome {
    pub model_id: String,
    pub registered: bool,
    pub reason: String,
}

impl EmbeddingAutoRegisterOutcome {
    fn skipped(model_id: &str, reason: impl Into<String>) -> Self {
        Self {
            model_id: model_id.to_string(),
            registered: false,
            reason: reason.into(),
        }
    }
}

pub struct EmbeddingRuntimeRegistry {
    pub registered: Arc<Mutex<Vec<RegisteredEmbedding>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<EmbeddingRegistryKey, Arc<dyn EmbeddingRuntime>>>>,
    resources: Arc<Mutex<ResourceTracker>>,
    /// **盘上模型目录**（懒注册要用）—— 构造时留住（旧版丢弃）：
    /// 「脑重启 ⇒ 注册表空 ⇒ 下载好的权重报 ModelNotRegistered」那一族
    /// 的治法（LLM/ASR 两条腿同形）。
    config: Arc<NeuronConfig>,
}

impl Clone for EmbeddingRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
            config: self.config.clone(),
        }
    }
}

/// **盘上这个目录是不是「一个模型的目录」** —— 纯函数，零 env。
///
/// ⚠️ **判据只有三个形状**（与加载面那份校验同源）：
///   · **GGUF 族** ⇒ ⇒ 目录里有 `.gguf`；
///   · **BERT 族** ⇒ ⇒ 目录里有 `config.json`；
///   · **safetensors 族** ⇒ ⇒ 目录里有 `.safetensors`。
///
/// ⚠️ **为什么不能「看到目录就算模型目录」** —— 那会把**组织层**目录
/// （`embedding/Qwen/`）也当成一个模型 ⇒ ⇒ model_id 变成组织名 ⇒ ⇒
/// 「判不出引擎」⇒ ⇒ 「盘上有权重却注册不上」。
fn is_embedding_model_dir(dir: &std::path::Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case("config.json") {
            return true;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "gguf" || ext == "safetensors" {
            return true;
        }
    }
    false
}

/// **把 `<root>/embedding` 下面**所有模型目录**连同它们的 model id 找出来**
/// —— 纯函数，零 env。
///
/// ⚠️ **model id 由相对路径拼出**（分隔符统一成 `/`）⇒ ⇒ 一层目录的
/// BERT 族得到 `all-MiniLM-L6-v2`，两层目录的 GGUF 族得到
/// `Qwen/Qwen3-Embedding-0.6B-GGUF` ⇒ ⇒ 与**加载面**那份
/// `<root>/embedding/<model_id>` 逐字对齐 ⇒ ⇒ 注册面与加载面判成同一个结论。
///
/// ⚠️ **深度上限 3 层** —— id 最多两段（`org/name`）⇒ ⇒ 再深就是别的意思了。
fn collect_embedding_model_dirs(root: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    let mut out = Vec::new();
    collect_embedding_model_dirs_into(root, root, 0, &mut out);
    out
}

fn collect_embedding_model_dirs_into(
    base: &std::path::Path,
    dir: &std::path::Path,
    depth: usize,
    out: &mut Vec<(String, std::path::PathBuf)>,
) {
    const MAX_DEPTH: usize = 3;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut dirs: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for path in dirs {
        if is_embedding_model_dir(&path) {
            let id = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((id, path.clone()));
            continue;
        }
        if depth + 1 < MAX_DEPTH {
            collect_embedding_model_dirs_into(base, &path, depth + 1, out);
        }
    }
}

impl EmbeddingRuntimeRegistry {
    pub fn new(config: Arc<NeuronConfig>) -> Self {
        Self {
            registered: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            // ⚠️ **账本必须用探测值**（2026-12-05）—— `default()` 是 16 GB
            // 兜底常数，Android 余量系数（MemTotal × 0.6）从未上岗；与
            // TTS 注册表同刀接上（LLM 那条腿本来就是 `detect()`）。
            resources: Arc::new(Mutex::new(ResourceTracker::detect())),
            config,
        }
    }

    fn is_registered(&self, model_id: &str) -> bool {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.model_id == model_id)
    }

    pub fn register(
        &self,
        model_id: String,
        impl_id: EmbeddingImpl,
        device: DeviceSelection,
        required_memory_bytes: u64,
    ) -> Result<(), NeuronError> {
        let mut res = self.resources.lock().unwrap();
        if !res.can_load(required_memory_bytes, &device) {
            let available = match &device {
                DeviceSelection::Cpu | DeviceSelection::Auto => res.available_cpu_bytes(),
                _ => res.available_gpu_bytes(),
            };
            return Err(NeuronError::new(format!(
                "InsufficientResources: model={model_id}, required={required_memory_bytes}, available={available}"
            )));
        }
        res.allocate(required_memory_bytes, &device)
            .map_err(NeuronError::new)?;

        self.registered.lock().unwrap().push(RegisteredEmbedding {
            model_id,
            impl_id,
            device,
            required_memory_bytes,
        });
        Ok(())
    }

    /// **从盘上目录推引擎与预算**（ASR 那条腿同形：从**盘上的事实**推，
    /// 不猜）—— candle 两族都住在 `embedding/{id}/`：Gemma2 的
    /// `config.json` 写着 gemma 家族 ⇒ 按 config.json 的内容分；预算沿用
    /// **boot 注册的同一批数字**（MiniLM 200 MB / Gemma2 1.7 GB）。
    #[cfg(any(feature = "candle", feature = "llamacpp"))]
    fn infer_embedding_registration(dir: &std::path::Path) -> Option<(EmbeddingImpl, u64)> {
        if !dir.is_dir() {
            return None;
        }
        // ⚠️⚠️ **GGUF 那两族先判**（2026-12-12）—— 这两族是**解码器型**
        // （Qwen3 骨干）⇒ ⇒ 权重是 **.gguf** ⇒ ⇒ **目录里没有 config.json**
        // ⇒ ⇒ 旧写法（先读 config.json）⇒ ⇒ 读到 None 就 return ⇒ ⇒
        // **GGUF 家族永远被判不出引擎** ⇒ ⇒ 「盘上有权重却注册不上」
        // ⇒ ⇒ 而那正是「失败长得像成功」那一族。
        #[cfg(feature = "llamacpp")]
        {
            if has_embedding_text_gguf(dir) {
                let family = dir
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if let Some(shape) = shape_for_model_id(&family) {
                    return Some((
                        EmbeddingImpl::LlamaCpp,
                        memory_budget_for_shape(shape),
                    ));
                }
            }
        }
        #[cfg(feature = "candle")]
        {
            let config = std::fs::read_to_string(dir.join("config.json")).ok()?;
            if config.to_lowercase().contains("gemma") {
                Some((EmbeddingImpl::Gemma2, 1_700_000_000))
            } else {
                Some((EmbeddingImpl::Candle, 200_000_000))
            }
        }
        #[cfg(not(feature = "candle"))]
        {
            None
        }
    }

    /// ⚠️⚠️ **盘上有 ⇒ ⇒ 自动注册**（LLM/ASR 两条腿同形）—— 脑一重启，
    /// 注册表是空的 ⇒ ⇒ 下载好的 embedding 权重报 `ModelNotRegistered`
    /// ⇒ ⇒ 「模型明明在盘上」却像「没下载」。miss 路径上扫一次
    /// `model_dirs`，命中就**就地注册**再继续解析。
    fn try_register_downloaded(&self, model_id: &str) -> Result<(), String> {
        #[cfg(any(feature = "candle", feature = "llamacpp"))]
        {
            if self.is_registered(model_id) {
                return Ok(());
            }
            for dir in &self.config.model_dirs {
                let candidate: PathBuf = dir.join("embedding").join(model_id);
                let Some((impl_id, required)) = Self::infer_embedding_registration(&candidate)
                else {
                    continue;
                };
                return self
                    .register(model_id.to_string(), impl_id, DeviceSelection::Auto, required)
                    .map_err(|e| e.message.clone());
            }
            Err(format!("no downloaded embedding model for {model_id}"))
        }
        #[cfg(not(any(feature = "candle", feature = "llamacpp")))]
        {
            let _ = model_id;
            Err("no embedding engine compiled in (candle / llamacpp)".to_string())
        }
    }

    /// ⚠️⚠️ **盘上 ⇒ ⇒ 自动注册**（boot 扫盘）—— 与 TTS／VAD／ASR 那几条腿
    /// **同形**（2026-12-09）。
    ///
    /// ⚠️ **为什么这一格此前是空的** —— embedding 这张注册表**只认 env 与
    /// `config.registrations`** ⇒ ⇒ 脑一重启，注册表就是空的 ⇒ ⇒ 端脑下发的
    /// 「这一档此刻注册了哪些 id」**恒空** ⇒ ⇒ 客户端那一档的下拉**永远合成
    /// 不出来** ⇒ ⇒ 界面如实说「此刻这台大脑没有已注册的这类引擎」⇒ ⇒
    /// **失败长得像成功**（权重就在盘上、界面说没有）。
    ///
    /// ⚠️ **判据只有一处** —— 引擎与预算走注册面那份推断
    /// （[Self::infer_embedding_registration]），齐备与否走加载面那份校验
    /// （`validate_embedding_model_dir`）⇒ ⇒ 不另造第二把尺子。
    ///
    /// ⚠️ **加载仍然懒** —— 这里只**登记**，权重在第一次请求时才加载 ⇒ ⇒
    /// 不在 boot 期占真内存（与 TTS／VAD 同款纪律）。
    pub fn auto_register_downloaded(
        &self,
        device: DeviceSelection,
    ) -> Vec<EmbeddingAutoRegisterOutcome> {
        let mut out: Vec<EmbeddingAutoRegisterOutcome> = Vec::new();
        #[cfg(any(feature = "candle", feature = "llamacpp"))]
        {
            for dir in &self.config.model_dirs {
                let embedding_root = dir.join("embedding");
                // ⚠️ **扫描在下面那个纯函数里**（它自己递归）⇒ ⇒ 这里不再
                // 先 read_dir 一层 ⇒ ⇒ 否则组织层目录会被当模型目录。
                // ⚠️⚠️ **模型 id 可能带 org 前缀**（2026-12-12 修判）——
                // `Qwen/Qwen3-Embedding-0.6B-GGUF` 这种 id 在盘上是
                // **两层**目录（`<root>/embedding/Qwen/Qwen3-Embedding-0.6B-GGUF`）
                // ⇒ ⇒ 旧写法只看**一层** ⇒ ⇒ 拿到的 model_id 是**组织名**
                // （"Qwen"）⇒ ⇒ 「盘上有权重却注册不上」⇒ ⇒ 而那正是
                // 「失败长得像成功」那一族 ⇒ ⇒ 这里改成**递归到叶子模型目录**。
                for (model_id, path) in collect_embedding_model_dirs(&embedding_root) {
                    if self.is_registered(&model_id) {
                        continue;
                    }
                    // ❶ 引擎认得吗（盘上形状认得出吗；认不出 ⇒ 不注册）。
                    let Some((impl_id, budget)) = Self::infer_embedding_registration(&path)
                    else {
                        out.push(EmbeddingAutoRegisterOutcome::skipped(
                            &model_id,
                            "判不出引擎（盘上形状不认识）",
                        ));
                        continue;
                    };
                    // ❷ 齐了吗（加载面同一把尺 ⇒ 缺件说清缺哪几件）。
                    if let Err(why) = crate::embedding::validate_embedding_model_dir(&path) {
                        out.push(EmbeddingAutoRegisterOutcome::skipped(
                            &model_id,
                            format!("盘上但不齐：{why}"),
                        ));
                        continue;
                    }
                    // ❸ 账本放得下吗（注册面同一把尺 ⇒ 与运行时同一个拒）。
                    match self.register(model_id.clone(), impl_id, device, budget) {
                        Ok(()) => out.push(EmbeddingAutoRegisterOutcome {
                            model_id,
                            registered: true,
                            reason: format!("盘上 ⇒ 已登记（{budget} B 预算）"),
                        }),
                        Err(e) => out.push(EmbeddingAutoRegisterOutcome::skipped(
                            &model_id,
                            e.message.clone(),
                        )),
                    }
                }
            }
        }
        #[cfg(not(any(feature = "candle", feature = "llamacpp")))]
        {
            let _ = device;
        }
        out
    }

    pub async fn runtime_for(
        &self,
        model_id: &str,
    ) -> Result<Arc<dyn EmbeddingRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered
                .iter()
                .find(|r| r.model_id == model_id)
                .cloned()
        };
        // ⚠️⚠️ **没注册 ⇒ ⇒ 先试「盘上有 ⇒ 自动注册」**（LLM/ASR 两条腿
        // 同形）⇒ ⇒ 脑重启后下载好的权重仍然能用。
        //
        // ⚠️⚠️ **懒注册为什么没成，要能出仓**（2026-12-07 真机读数驱动，与 rerank
        // 同款）：旧写法 `let _ = self.try_register_downloaded(model_id);` 把原因
        // **整个丢掉** ⇒ ⇒「盘上有目录却注册不上」被报成一句
        // `ModelNotRegistered: xxx` ⇒ ⇒ 真因出不了仓。
        let entry = match entry {
            Some(e) => e,
            None => {
                let lazy = self.try_register_downloaded(model_id).err();
                let registered = self.registered.lock().unwrap();
                registered
                    .iter()
                    .find(|r| r.model_id == model_id)
                    .cloned()
                    .ok_or_else(|| {
                        NeuronError::new(match lazy {
                            Some(why) => {
                                format!("ModelNotRegistered: {model_id}（懒注册失败：{why}）")
                            }
                            None => format!("ModelNotRegistered: {model_id}"),
                        })
                    })?
            }
        };

        let key = EmbeddingRegistryKey {
            model_id: entry.model_id.clone(),
            impl_id: entry.impl_id,
            device: entry.device,
        };

        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&key) {
            return Ok(rt.clone());
        }

        // ⚠️⚠️ **加载面用注册面同一份根**（2026-12-07 真机读数驱动）⇒ ⇒
        // 否则「注册上了、权重找不到」⇒ ⇒ 而盘上明明有那份权重（真机逐字：
        // `not_implemented: set NEURON_EMBEDDING_MODEL_PATH`）。
        let rt: Arc<dyn EmbeddingRuntime> = match entry.impl_id {
            #[cfg(feature = "candle")]
            EmbeddingImpl::Candle => {
                let loaded: Box<dyn EmbeddingRuntime> =
                    MiniLmL6V2EmbeddingRuntime::load_with_roots(
                        &entry.model_id,
                        &entry.device,
                        &self.config.model_dirs,
                    )
                    .await
                    .map_err(|e| {
                        NeuronError::new(format!("MiniLmL6V2EmbeddingRuntime load failed: {e}"))
                    })?;
                Arc::from(loaded)
            }
            #[cfg(feature = "candle")]
            EmbeddingImpl::Gemma2 => {
                let loaded: Box<dyn EmbeddingRuntime> = EmbeddingGemma2Runtime::load_with_roots(
                    &entry.model_id,
                    &entry.device,
                    &self.config.model_dirs,
                )
                .await
                .map_err(|e| {
                    NeuronError::new(format!("EmbeddingGemma2Runtime load failed: {e}"))
                })?;
                Arc::from(loaded)
            }
            #[cfg(feature = "llamacpp")]
            EmbeddingImpl::LlamaCpp => {
                let shape = shape_for_model_id(&entry.model_id).ok_or_else(|| {
                    NeuronError::new(format!(
                        "no GGUF embedding family for {:?}",
                        entry.model_id
                    ))
                })?;
                let mut rt = LlamaCppEmbeddingRuntime::new_with_id(&entry.model_id, shape);
                rt.load_with_roots(&entry.model_id, &entry.device, &self.config.model_dirs)
                    .await
                    .map_err(|e| {
                        NeuronError::new(format!("LlamaCppEmbeddingRuntime load failed: {e}"))
                    })?;
                let loaded: Box<dyn EmbeddingRuntime> = Box::new(rt);
                Arc::from(loaded)
            }
        };

        loaded.insert(key, rt.clone());
        Ok(rt)
    }

    pub fn list_registered(&self) -> Vec<String> {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .collect()
    }

    #[cfg(all(test, feature = "candle"))]
    fn with_dirs(dirs: Vec<std::path::PathBuf>) -> Self {
        let mut config = NeuronConfig::default();
        config.model_dirs = dirs;
        Self::new(Arc::new(config))
    }

    /// **默认 runtime** —— ⚠️⚠️ **不在这里加载**（2026-12-07 真机读数驱动）。
    ///
    /// 旧写法在**异步上下文**里 `Handle::block_on` ⇒ ⇒ **启动即 panic**
    /// （真机逐字：`panicked at src\embedding\registry.rs:224:48: Cannot start
    /// a runtime from within a runtime`）⇒ ⇒ 只要注册表里有一枚模型（哪怕只是
    /// 设了 `NEURON_EMBEDDING_RUNTIME`）⇒ ⇒ **整个端脑在 boot 时崩掉**。
    ///
    /// ⇒ ⇒ 改成**只返回 stub**：真正的加载走 `runtime_for()`（那是在 HTTP
    /// 处理器里、异步上下文里做的）⇒ ⇒ 与 LLM／decision／ocr 三族同款
    /// （见 `llm/registry.rs` 的 `default_runtime`）。
    pub fn default_runtime(&self) -> Arc<dyn EmbeddingRuntime> {
        Arc::new(UnavailableEmbeddingRuntime)
    }
}

struct UnavailableEmbeddingRuntime;

#[async_trait]
impl EmbeddingRuntime for UnavailableEmbeddingRuntime {
    async fn load(_: &str, _: &DeviceSelection) -> crate::llm::ChatResult<Box<dyn EmbeddingRuntime>>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one Embedding model",
        ))
    }
    async fn embed(&self, _req: EmbeddingRequest) -> crate::llm::ChatResult<EmbeddingResponse> {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one Embedding model",
        ))
    }
    fn list_models(&self) -> Vec<ModelInfo> {
        vec![]
    }
    fn name(&self) -> &str {
        "unavailable"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️⚠️ **两层目录（带 org 前缀的 id）必须被注册成带 org 的 id**
    /// （2026-12-12 修判）—— `Qwen/Qwen3-Embedding-0.6B-GGUF` 在盘上是
    /// `<root>/embedding/Qwen/Qwen3-Embedding-0.6B-GGUF` ⇒ ⇒ 旧写法只看
    /// 一层 ⇒ ⇒ 拿到的 model_id 是**组织名** ⇒ ⇒ 「盘上有权重却注册不上」
    /// ⇒ ⇒ 而那正是「失败长得像成功」那一族。
    #[test]
    fn test_collect_embedding_model_dirs_finds_org_prefixed_ids() {
        let root = std::env::temp_dir().join(format!(
            "neuron-emb-scan-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        // ⚠️ **两层**：组织层 → 模型层。
        let nested = root.join("embedding").join("Qwen").join("Qwen3-Embedding-0.6B-GGUF");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("model.gguf"), b"x").unwrap();
        // ⚠️ **一层**：BERT 族那种没有 org 前缀的 id。
        let flat = root.join("embedding").join("all-MiniLM-L6-v2");
        std::fs::create_dir_all(&flat).unwrap();
        std::fs::write(flat.join("config.json"), b"{}").unwrap();

        let found = collect_embedding_model_dirs(&root.join("embedding"));
        let ids: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
        assert!(
            ids.contains(&"Qwen/Qwen3-Embedding-0.6B-GGUF"),
            "两层目录必须拼出带 org 的 id；got {ids:?}"
        );
        assert!(ids.contains(&"all-MiniLM-L6-v2"), "got {ids:?}");
        // ⚠️ **组织层目录本身不许被当成模型** ⇒ ⇒ 否则 model_id 变成 "Qwen"。
        assert!(!ids.contains(&"Qwen"), "got {ids:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn test_runtime_for_unregistered_returns_error() {
        let config = Arc::new(NeuronConfig::new());
        let reg = EmbeddingRuntimeRegistry::new(config);
        let result = reg.runtime_for("nonexistent").await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(err.message.contains("ModelNotRegistered"));
    }

    /// ⚠️ **懒注册那一格**（LLM/ASR 两条腿同形）—— 盘上有模型目录 ⇒
    /// miss 路径就地注册；推断按 config.json 的事实（gemma ⇒ Gemma2，
    /// 其余 ⇒ Candle/MiniLM）。
    #[test]
    fn test_try_register_downloaded_infers_from_config() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-lazy-{}", std::process::id()));
        let dir = tmp.join("embedding").join("all-minilm-l6-v2");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"model_type": "bert"}"#).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        assert!(!reg.is_registered("all-minilm-l6-v2"));
        reg.try_register_downloaded("all-minilm-l6-v2")
            .expect("盘上有目录 ⇒ 就地注册");
        let entry = reg
            .registered
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.model_id == "all-minilm-l6-v2")
            .cloned()
            .unwrap();
        assert_eq!(entry.impl_id, EmbeddingImpl::Candle);
        assert_eq!(entry.required_memory_bytes, 200_000_000);
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn test_try_register_downloaded_infers_gemma2_from_config() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-lazy-g-{}", std::process::id()));
        let dir = tmp.join("embedding").join("embeddinggemma-2");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"model_type": "gemma2"}"#).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        reg.try_register_downloaded("embeddinggemma-2")
            .expect("盘上有目录 ⇒ 就地注册");
        let entry = reg
            .registered
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.model_id == "embeddinggemma-2")
            .cloned()
            .unwrap();
        assert_eq!(entry.impl_id, EmbeddingImpl::Gemma2);
        assert_eq!(entry.required_memory_bytes, 1_700_000_000);
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **启动即 panic 那一格**（2026-12-07 真机读数驱动）—— 旧写法在
    /// **异步上下文**里 `Handle::block_on` ⇒ ⇒ **panic** ⇒ ⇒ 一注册模型，整个
    /// 端脑在 boot 时崩掉（真机逐字：`panicked at src\embedding\registry.rs:224`）。
    ///
    /// **判据的手法**：这个测试**本身**就身处一个 tokio 运行时 ⇒ ⇒ 旧写法在
    /// 下一行就会 panic ⇒ ⇒ 这一格是承重的。
    #[tokio::test]
    async fn test_default_runtime_does_not_panic_inside_a_runtime() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-def-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join("embedding").join("all-minilm-l6-v2")).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);
        reg.register(
            "all-minilm-l6-v2".into(),
            EmbeddingImpl::Candle,
            DeviceSelection::Auto,
            // ⚠️ 只验「注册表里有一项」⇒ ⇒ 预算取极小值（不与真机的内存账本
            // 抢口径，也不受本机余量影响）。
            1_000,
        )
        .unwrap();

        // ⚠️ 这里正身处 tokio 运行时 ⇒ ⇒ 旧写法（`handle.block_on`）在这一行
        // panic ⇒ ⇒ 新写法必须只返回 stub。
        let rt = reg.default_runtime();
        assert_eq!(
            rt.name(),
            "unavailable",
            "默认 runtime 应当是 stub（真正的加载在请求路径上）"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **boot 扫盘那一格**（2026-12-09）—— **海马体那两档「没有可选的
    /// 模型」的根因**。
    ///
    /// ⚠️ **承重的是这一格**：盘上有**齐**的权重 ⇒ ⇒ 开机扫盘后**注册表里有
    /// 它** ⇒ ⇒ 端脑下发的「这一档此刻注册了哪些 id」**非空** ⇒ ⇒ 客户端那
    /// 一档的下拉**合成得出来** ⇒ ⇒ 界面**不再**说「此刻这台大脑没有已注册的
    /// 这类引擎」。
    ///
    /// ⚠️ **缺件不注册** —— 负控：目录在、但**不齐**（缺 tokenizer.json）
    /// ⇒ ⇒ **不注册**（注册了就是「存得进去、用不了」＝失败长得像成功）。
    #[cfg(feature = "candle")]
    #[test]
    fn test_boot_scan_registers_a_complete_downloaded_embedding_model() {
        let tmp = std::env::temp_dir().join(format!(
            "neuron-emb-boot-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let dir = tmp.join("embedding").join("all-minilm-l6-v2");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), r#"{"model_type": "bert"}"#).unwrap();
        std::fs::write(dir.join("tokenizer.json"), r#"{"model": {"vocab": {}}}"#).unwrap();
        std::fs::write(dir.join("model.safetensors"), b"fake-weights").unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        // ⚠️ **开机前**：注册表是空的（这正是此前失败的那一格）。
        assert!(
            reg.list_registered().is_empty(),
            "开机前注册表应当是空的"
        );

        let outcomes = reg.auto_register_downloaded(DeviceSelection::Cpu);
        assert!(
            outcomes.iter().any(|o| o.registered && o.model_id == "all-minilm-l6-v2"),
            "盘上有齐的权重 ⇒ 开机扫盘必须登记它: {outcomes:?}"
        );
        // ⚠️ **承重那一格** —— 注册表里真的有它 ⇒ ⇒ 端脑下发的候选非空。
        assert!(
            reg.list_registered().contains(&"all-minilm-l6-v2".to_string()),
            "盘上有 ⇒ 注册表里必须有 ⇒ 否则端脑下发的候选恒空 ⇒ 界面永远说「没有可选的模型」"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️ **缺件不注册**（负控）—— 目录在但不齐 ⇒ ⇒ 不许登记（注册了就是
    /// 「选得进、用不了」＝失败长得像成功）。
    #[cfg(feature = "candle")]
    #[test]
    fn test_boot_scan_refuses_an_incomplete_downloaded_embedding_model() {
        let tmp = std::env::temp_dir().join(format!(
            "neuron-emb-boot-inc-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let dir = tmp.join("embedding").join("all-minilm-l6-v2");
        std::fs::create_dir_all(&dir).unwrap();
        // ⚠️ **只有 config.json** ⇒ 缺 tokenizer.json 与权重 ⇒ 不齐。
        std::fs::write(dir.join("config.json"), r#"{"model_type": "bert"}"#).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        let outcomes = reg.auto_register_downloaded(DeviceSelection::Cpu);
        assert!(
            !outcomes.iter().any(|o| o.registered),
            "不齐的目录不许登记: {outcomes:?}"
        );
        assert!(
            reg.list_registered().is_empty(),
            "不齐 ⇒ 注册表必须仍为空"
        );
        // ⚠️ **理由要出仓**（说清缺哪几件 ⇒ 不许笼统说「没下载」）。
        let reason = outcomes
            .iter()
            .find(|o| o.model_id == "all-minilm-l6-v2")
            .map(|o| o.reason.clone())
            .unwrap_or_default();
        assert!(
            reason.contains("tokenizer.json"),
            "缺件要说清缺哪个: {reason}"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// 负控：盘上没有 ⇒ 照旧失败（不许瞎注册）。
    #[test]
    fn test_try_register_downloaded_refuses_when_not_on_disk() {
        let tmp = std::env::temp_dir().join(format!("neuron-emb-lazy-e-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let reg = EmbeddingRuntimeRegistry::with_dirs(vec![tmp.clone()]);

        let err = reg
            .try_register_downloaded("all-minilm-l6-v2")
            .unwrap_err();
        assert!(
            err.contains("no downloaded embedding model"),
            "盘上没有 ⇒ 照旧失败: {err}"
        );
        assert!(!reg.is_registered("all-minilm-l6-v2"));
        std::fs::remove_dir_all(&tmp).ok();
    }
}
