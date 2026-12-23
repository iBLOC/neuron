//! **KWS 那条腿的注册表** —— 与 VAD/TTS/ASR 那几条腿**同形**。
//!
//! ⚠️ **同形的四件事**（不许这一条腿另搞一套）：
//! ❶ **账本用探测值**（`crate::config::ResourceTracker::detect`）—— 与
//!    VAD 那条腿同一把尺 ⇒ ⇒ 「客户端说装不下」与「运行时真拒」是同一个数。
//! ❷ **盘上有 ⇒ ⇒ 自动注册**（懒注册 ＋ boot 扫盘）—— 脑重启后下载好的权重
//!    仍然能用，而不是一个「模型明明在盘上」的 `ModelNotRegistered`。
//! ❸ **加载面同一把尺**（`crate::kws::required`）—— 缺件 ⇒ ⇒ **不注册**
//!    ＋ 把**缺哪几件**说给调用方（不许笼统说「没下载」）。
//! ❹ **引擎不猜** —— 家族认得吗？盘上形状认得吗？⇒ ⇒ 两道闸都不猜。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::config::{DeviceSelection, NeuronConfig, ResourceTracker};
use crate::kws::{KwsImpl, KwsRuntime, RegisteredKws, infer_kws_impl_from_dir};
use crate::llm::NeuronError;

/// **boot 扫盘的结果** —— 一行一条，说清「注册上了」还是「为什么没注册」。
#[derive(Debug, Clone)]
pub struct KwsAutoRegisterOutcome {
    pub model_id: String,
    pub registered: bool,
    pub reason: String,
}

impl KwsAutoRegisterOutcome {
    fn skipped(model_id: &str, reason: impl Into<String>) -> Self {
        Self {
            model_id: model_id.to_string(),
            registered: false,
            reason: reason.into(),
        }
    }
}

pub struct KwsRuntimeRegistry {
    pub registered: Arc<Mutex<Vec<RegisteredKws>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<String, Arc<dyn KwsRuntime>>>>,
    resources: Arc<Mutex<ResourceTracker>>,
    config: Arc<NeuronConfig>,
}

impl Clone for KwsRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
            config: self.config.clone(),
        }
    }
}

impl KwsRuntimeRegistry {
    pub fn new(config: Arc<NeuronConfig>) -> Self {
        Self {
            registered: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            resources: Arc::new(Mutex::new(ResourceTracker::detect())),
            config,
        }
    }

    /// **目录判读用的账本余量** —— 与注册／加载**同一把尺**。
    pub fn available_cpu_bytes(&self) -> u64 {
        self.resources.lock().unwrap().available_cpu_bytes()
    }

    /// **可下载 KWS 家族的预算** —— **唯一一份规格表**。
    ///
    /// ⚠️ int8 那一套的权重只有 **≈ 4.8 MB** ⇒ ⇒ 运行时几乎不占内存 ⇒ ⇒
    /// **64 MB** 预算（与 VAD 那一族同一做法：按量级给，不是按 0）。
    pub fn family_budget(model_id: &str) -> Option<u64> {
        #[cfg(feature = "sherpa")]
        if Self::is_known_family(model_id) {
            return Some(64_000_000);
        }
        let _ = model_id;
        None
    }

    /// **这一族认不认得**（静态规格表 ⇒ ⇒ 不猜）。
    #[cfg(feature = "sherpa")]
    fn is_known_family(model_id: &str) -> bool {
        matches!(
            model_id,
            "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01"
                | "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01"
        )
    }

    /// **从家族 id 推引擎与预算** —— 静态规格表 ⇒ ⇒ 不猜。
    fn infer_kws_registration(model_id: &str) -> Option<(KwsImpl, u64)> {
        #[cfg(feature = "sherpa")]
        if Self::is_known_family(model_id) {
            let budget = Self::family_budget(model_id)?;
            return Some((KwsImpl::Sherpa, budget));
        }
        let _ = model_id;
        None
    }

    pub fn is_registered(&self, model_id: &str) -> bool {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.model_id == model_id)
    }

    pub fn register(
        &self,
        model_id: String,
        impl_id: KwsImpl,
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

        self.registered.lock().unwrap().push(RegisteredKws {
            model_id,
            impl_id,
            device,
            required_memory_bytes,
        });
        Ok(())
    }

    /// ⚠️⚠️ **盘上有 ⇒ ⇒ 自动注册**（懒注册）—— miss 路径上扫一次模型库根。
    fn try_register_downloaded(&self, model_id: &str) -> Result<(), String> {
        if self.is_registered(model_id) {
            return Ok(());
        }
        let Some((impl_id, required)) = Self::infer_kws_registration(model_id) else {
            return Err(format!("no downloadable KWS family for {model_id}"));
        };
        for dir in &self.config.model_dirs {
            let candidate: PathBuf = dir.join("kws").join(model_id);
            if !candidate.is_dir() {
                continue;
            }
            // ⚠️⚠️ **「目录在」与「齐了」是两件事** —— 加载面**同一把尺**。
            if let Some(status) = crate::kws::required::family_dir_status(model_id, &candidate) {
                if !status.is_complete() {
                    return Err(format!(
                        "downloaded KWS model {model_id} is incomplete: {} (in {})",
                        status.describe_missing(),
                        candidate.display()
                    ));
                }
            }
            return self
                .register(
                    model_id.to_string(),
                    impl_id,
                    DeviceSelection::Auto,
                    required,
                )
                .map_err(|e| e.message.clone());
        }
        Err(format!("no downloaded KWS model for {model_id}"))
    }

    /// ⚠️⚠️ **盘上 ⇒ ⇒ 自动注册**（boot 扫盘）—— **四道闸**，每道都**不猜**。
    pub fn auto_register_downloaded(&self, device: DeviceSelection) -> Vec<KwsAutoRegisterOutcome> {
        let mut out: Vec<KwsAutoRegisterOutcome> = Vec::new();
        for dir in &self.config.model_dirs {
            let kws_root = dir.join("kws");
            let Ok(entries) = std::fs::read_dir(&kws_root) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let model_id = entry.file_name().to_string_lossy().to_string();
                if self.is_registered(&model_id) {
                    continue;
                }
                // ❶ 家族认得吗（静态规格表；不认 ⇒ 不注册）。
                let Some((impl_id, budget)) = Self::infer_kws_registration(&model_id) else {
                    out.push(KwsAutoRegisterOutcome::skipped(
                        &model_id,
                        "这一族没编进这一版（引擎不猜）",
                    ));
                    continue;
                };
                // ❷ 盘上形状与族一致吗。
                match infer_kws_impl_from_dir(&path) {
                    None => {
                        out.push(KwsAutoRegisterOutcome::skipped(
                            &model_id,
                            "判不出引擎（盘上形状不认识）",
                        ));
                        continue;
                    }
                    Some(on_disk) if on_disk != impl_id => {
                        out.push(KwsAutoRegisterOutcome::skipped(
                            &model_id,
                            format!(
                                "盘上形状是 {}，但这一族的引擎是 {}（不许注册一个注定加载不了的条目）",
                                on_disk.as_str(),
                                impl_id.as_str()
                            ),
                        ));
                        continue;
                    }
                    Some(_) => {}
                }
                // ❸ 必需文件齐吗（加载面同一把尺）。
                if let Some(status) = crate::kws::required::family_dir_status(&model_id, &path) {
                    if !status.is_complete() {
                        out.push(KwsAutoRegisterOutcome::skipped(
                            &model_id,
                            format!("缺件：{}", status.describe_missing()),
                        ));
                        continue;
                    }
                }
                // ❹ 账本放得过吗。
                match self.register(model_id.clone(), impl_id, device, budget) {
                    Ok(()) => out.push(KwsAutoRegisterOutcome {
                        model_id,
                        registered: true,
                        reason: format!("engine={} bytes={}", impl_id.as_str(), budget),
                    }),
                    Err(e) => out.push(KwsAutoRegisterOutcome::skipped(
                        &model_id,
                        format!("注册被拒：{}", e.message),
                    )),
                }
            }
        }
        out
    }

    pub async fn runtime_for(&self, model_id: &str) -> Result<Arc<dyn KwsRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered.iter().find(|r| r.model_id == model_id).cloned()
        };
        // ⚠️ **没注册 ⇒ ⇒ 先试「盘上有 ⇒ 自动注册」**。
        let entry = match entry {
            Some(e) => e,
            None => {
                let _ = self.try_register_downloaded(model_id);
                let registered = self.registered.lock().unwrap();
                registered
                    .iter()
                    .find(|r| r.model_id == model_id)
                    .cloned()
                    .ok_or_else(|| NeuronError::model_not_registered(model_id))?
            }
        };

        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&entry.model_id) {
            return Ok(rt.clone());
        }
        let result: Arc<dyn KwsRuntime> = match entry.impl_id {
            #[cfg(feature = "sherpa")]
            KwsImpl::Sherpa => {
                let r = crate::kws::SherpaKwsRuntime::load(&entry.model_id, &entry.device).await;
                Arc::from(r.map_err(|e| NeuronError::new(format!("sherpa KWS load failed: {e}")))?)
            }
            #[allow(unreachable_patterns)]
            _ => {
                return Err(NeuronError::new(
                    "this build has no KWS engine compiled in (build with --features sherpa)"
                        .to_string(),
                ));
            }
        };
        loaded.insert(entry.model_id.clone(), result.clone());
        Ok(result)
    }

    /// **`/v1/models` 里这一档的前缀** —— 与 `EngineType::Kws.as_str()`
    /// **必须是同一个词**（两处各写一份 ⇒ ⇒ 客户端按前缀筛就漏掉这一档）。
    pub fn model_id_prefix() -> &'static str {
        crate::models::EngineType::Kws.as_str()
    }

    pub fn list_registered(&self) -> Vec<String> {
        self.registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn config_with_root(root: &std::path::Path) -> Arc<NeuronConfig> {
        let mut cfg = NeuronConfig::default();
        cfg.model_dirs = vec![root.to_path_buf()];
        Arc::new(cfg)
    }

    fn tmp_root(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "neuron-kws-reg-{}-{}-{}",
            tag,
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 造一个 <root>/kws/<id>/ 目录，可选地放入件。
    fn seed_model(root: &std::path::Path, id: &str, files: &[&str]) {
        let dir = root.join("kws").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        for f in files {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
    }

    const INT8_SET: &[&str] = &[
        "encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
        "decoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
        "joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
    ];

    /// ⚠️ **boot 扫盘：齐了 ⇒ 注册**（脑重启后下载好的权重仍然能用）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn boot_scan_registers_a_complete_kws_model() {
        let root = tmp_root("ok");
        let mut files: Vec<&str> = INT8_SET.to_vec();
        files.extend_from_slice(&["tokens.txt", "keywords.txt"]);
        seed_model(
            &root,
            "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01",
            &files,
        );
        let reg = KwsRuntimeRegistry::new(config_with_root(&root));
        let outcomes = reg.auto_register_downloaded(DeviceSelection::Cpu);
        assert_eq!(outcomes.len(), 1, "只该有一条判定：{outcomes:?}");
        assert!(
            outcomes[0].registered,
            "齐了却说不齐：{}",
            outcomes[0].reason
        );
        assert!(
            reg.list_registered()
                .contains(&"sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01".to_string())
        );

        // ⚠️ **再扫一次不重复登记**（幂等 —— 否则注册表会越长越长）。
        let again = reg.auto_register_downloaded(DeviceSelection::Cpu);
        assert!(again.is_empty(), "已注册的必须跳过：{again:?}");
        std::fs::remove_dir_all(&root).ok();
    }

    /// ⚠️⚠️ **boot 扫盘：缺唤醒词表 ⇒ 不注册**，而且理由要点名缺件。
    #[cfg(feature = "sherpa")]
    #[test]
    fn boot_scan_refuses_a_model_without_the_keyword_table() {
        let root = tmp_root("missing");
        seed_model(
            &root,
            "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01",
            INT8_SET,
        );
        let reg = KwsRuntimeRegistry::new(config_with_root(&root));
        let outcomes = reg.auto_register_downloaded(DeviceSelection::Cpu);
        assert!(!outcomes[0].registered);
        let reason = &outcomes[0].reason;
        assert!(
            reason.contains("keywords.txt") || reason.contains("判不出引擎"),
            "拒绝理由必须诚实：{reason}"
        );
        assert!(reg.list_registered().is_empty());
        std::fs::remove_dir_all(&root).ok();
    }

    /// ⚠️ **boot 扫盘：家族不认识 ⇒ 不注册**（引擎不猜）。
    #[test]
    fn boot_scan_refuses_an_unknown_family() {
        let root = tmp_root("unknown");
        seed_model(&root, "some-other-kws", &["tokens.txt"]);
        let reg = KwsRuntimeRegistry::new(config_with_root(&root));
        let outcomes = reg.auto_register_downloaded(DeviceSelection::Cpu);
        assert!(!outcomes[0].registered);
        assert!(
            outcomes[0].reason.contains("引擎不猜") || outcomes[0].reason.contains("没编进"),
            "理由要说清是家族不认：{}",
            outcomes[0].reason
        );
        std::fs::remove_dir_all(&root).ok();
    }

    /// ⚠️ **懒注册（runtime_for 的 miss 路径）也吃同一把尺** —— 缺件 ⇒ 报缺件。
    #[cfg(feature = "sherpa")]
    #[test]
    fn the_lazy_path_refuses_an_incomplete_directory_and_names_what_is_missing() {
        let root = tmp_root("lazy");
        seed_model(
            &root,
            "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01",
            INT8_SET,
        );
        let reg = KwsRuntimeRegistry::new(config_with_root(&root));
        let err = reg
            .try_register_downloaded("sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01")
            .unwrap_err();
        assert!(
            err.contains("incomplete") && err.contains("keywords.txt"),
            "缺件那条路要说清缺哪件：{err}"
        );
        assert!(reg.list_registered().is_empty());
        std::fs::remove_dir_all(&root).ok();
    }

    /// ⚠️ **前缀与能力词同一个词** —— `/v1/models` 里这一档的前缀不许与
    /// `EngineType::Kws` 漂开（客户端按前缀筛那一档）。
    #[test]
    fn the_model_id_prefix_is_the_engine_word() {
        assert_eq!(KwsRuntimeRegistry::model_id_prefix(), "kws");
        assert_eq!(
            KwsRuntimeRegistry::model_id_prefix(),
            crate::models::EngineType::Kws.as_str()
        );
    }
}
