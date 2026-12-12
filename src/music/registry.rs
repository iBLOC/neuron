//! 音乐档的运行时注册表。
//!
//! 形状照 src/imagegen/registry.rs：注册表 ＋ 已载入实例缓存 ＋ 资源配额。
//!
//! ## 与其它档的**一处不同**（故意）
//!
//! 其它能力有「第一个注册的引擎」那种兜底；音乐这一档**不许**有
//! （规范 §2.6.2 第 ❸ 级：全局默认没配 ⇒ 显式失败 404）。
//! ⇒ 这里没有「挑第一个」的路径，取而代之的是 resolve_model_id()：
//! 它按规范的四级绑定给出**可分辨**的结果。
//!
//! ## 唯一真源
//!
//! default_id 住在 Arc<Mutex<Option<String>>> 里 ⇒ 注册表的任何克隆
//! （ServerState 的那一份 ＋ 动态注册锁里的那一份）**看到的是同一格**
//! ⇒ 不存在「注册面与加载面两个真相源」。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::config::{DeviceSelection, NeuronConfig, ResourceTracker};
use crate::llm::NeuronError;
use crate::music::{MusicImpl, MusicRuntime};

/// 规范 §2.6.2 的绑定结果（**可分辨**的失败）
#[derive(Debug, Clone)]
pub enum MusicResolveError {
    /// ❸：请求没点名 ＋ 全局默认没配
    NoDefaultConfigured,
    /// ❹：点名（或默认）的那一枚没注册／权重不在盘上
    NotAvailable { model_id: String, tried: Vec<String> },
}

impl std::fmt::Display for MusicResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoDefaultConfigured => write!(
                f,
                "no music model configured: set NEURON_MUSIC_DEFAULT_MODEL, or name a model in the request"
            ),
            Self::NotAvailable { model_id, tried } => write!(
                f,
                "music model not available: {model_id} (tried: {})",
                tried.join(", ")
            ),
        }
    }
}

/// 一枚已注册的音乐模型（注册面的一份登记）
#[derive(Debug, Clone)]
pub struct RegisteredMusic {
    pub model_id: String,
    pub impl_id: MusicImpl,
    pub device: DeviceSelection,
    pub required_memory_bytes: u64,
}

pub struct MusicRuntimeRegistry {
    /// 已注册的模型
    pub registered: Arc<Mutex<Vec<RegisteredMusic>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<(String, MusicImpl, DeviceSelection), Arc<dyn MusicRuntime>>>>,
    /// resources 住在 Arc<Mutex<_>> 里 ⇒ Clone 必须共享它，不许重建
    resources: Arc<Mutex<ResourceTracker>>,
    /// **全局默认音乐模型的唯一真源**
    default_id: Arc<Mutex<Option<String>>>,
}

impl Clone for MusicRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
            default_id: self.default_id.clone(),
        }
    }
}

fn device_total_bytes(device: &DeviceSelection) -> Option<u64> {
    match device {
        DeviceSelection::Nvidia => {
            let output = std::process::Command::new("nvidia-smi")
                .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
                .output()
                .ok()?;
            let text = String::from_utf8(output.stdout).ok()?;
            let mib: u64 = text.lines().next()?.trim().parse().ok()?;
            // 留一刀给 CUDA context 与激活
            Some(mib * 1024 * 1024 / 10 * 9)
        }
        _ => None,
    }
}

impl MusicRuntimeRegistry {
    pub fn new(config: Arc<NeuronConfig>) -> Self {
        let resources = match device_total_bytes(&config.device) {
            Some(gpu) => ResourceTracker::new(16_000_000_000, gpu),
            None => ResourceTracker::default(),
        };
        Self {
            registered: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            resources: Arc::new(Mutex::new(resources)),
            default_id: Arc::new(Mutex::new(None)),
        }
    }

    /// 注册一枚音乐模型。
    ///
    /// as_default ＝ true 时把它标成**全局默认**（唯一真源那一格）。
    pub fn register(
        &self,
        model_id: String,
        impl_id: MusicImpl,
        device: DeviceSelection,
        required_memory_bytes: u64,
        as_default: bool,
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
        drop(res);

        self.registered.lock().unwrap().push(RegisteredMusic {
            model_id: model_id.clone(),
            impl_id,
            device,
            required_memory_bytes,
        });
        if as_default {
            *self.default_id.lock().unwrap() = Some(model_id);
        }
        Ok(())
    }

    /// 把某一枚标成全局默认（唯一真源那一格）
    pub fn set_default(&self, model_id: &str) -> Result<(), NeuronError> {
        let registered = self.registered.lock().unwrap();
        if !registered.iter().any(|r| r.model_id == model_id) {
            return Err(NeuronError::model_not_registered(model_id));
        }
        drop(registered);
        *self.default_id.lock().unwrap() = Some(model_id.to_string());
        Ok(())
    }

    /// **唯一真源**的读面
    pub fn default_id(&self) -> Option<String> {
        self.default_id.lock().unwrap().clone()
    }

    /// 规范 §2.6.2 的四级绑定：
    ///   ❶ requested 非空 ⇒ 用它
    ///   ❷ requested 为空 ＋ 默认已配 ⇒ 取默认
    ///   ❸ requested 为空 ＋ 默认没配 ⇒ NoDefaultConfigured
    ///   ❹ 命中的那一枚没注册 ⇒ NotAvailable
    pub fn resolve_model_id(
        &self,
        requested: Option<&str>,
    ) -> Result<String, MusicResolveError> {
        let model_id = match requested.map(|s| s.trim()).filter(|s| !s.is_empty()) {
            Some(id) => id.to_string(),
            None => match self.default_id() {
                Some(id) => id,
                None => return Err(MusicResolveError::NoDefaultConfigured),
            },
        };
        let registered = self.registered.lock().unwrap();
        if !registered.iter().any(|r| r.model_id == model_id) {
            let tried: Vec<String> = registered.iter().map(|r| r.model_id.clone()).collect();
            return Err(MusicResolveError::NotAvailable { model_id, tried });
        }
        Ok(model_id)
    }

    /// 载入（或复用已载入的）运行时
    pub async fn runtime_for(&self, model_id: &str) -> Result<Arc<dyn MusicRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered
                .iter()
                .find(|r| r.model_id == model_id)
                .cloned()
                .ok_or_else(|| NeuronError::model_not_registered(model_id))?
        };
        let key = (entry.model_id.clone(), entry.impl_id, entry.device);
        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&key) {
            return Ok(rt.clone());
        }
        match entry.impl_id {
            #[cfg(feature = "candle")]
            MusicImpl::AceStep => {
                let result =
                    crate::music::ace_step_runtime::AceStepRuntime::load(&entry.model_id, &entry.device)
                        .await;
                let rt: Arc<dyn MusicRuntime> = Arc::from(result.map_err(|e| {
                    NeuronError::new(format!("ace-step load failed: {e}"))
                })?);
                loaded.insert(key, rt.clone());
                Ok(rt)
            }
            #[cfg(test)]
            MusicImpl::Mock => {
                let rt: Arc<dyn MusicRuntime> = Arc::new(crate::music::mock::MockMusicRuntime::new());
                loaded.insert(key, rt.clone());
                Ok(rt)
            }
            #[allow(unreachable_patterns)]
            _ => Err(NeuronError::new(
                "music generation requires building neuron with the candle feature".to_string(),
            )),
        }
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
    use crate::music::handler::MusicError;

    fn registry() -> MusicRuntimeRegistry {
        MusicRuntimeRegistry::new(Arc::new(NeuronConfig::default()))
    }

    /// 规范 §2.6.2 ❸：没点名 ＋ 全局默认没配 ⇒ **响亮失败**。
    ///
    /// ⚠️ 这一格是本档与其它档的**唯一分歧点**：别的档会回落「第一个注册的引擎」
    /// ⇒ ⇒ 那一格是「界面说能调、实际调出来是别的东西」＝失败长得像成功。
    #[test]
    fn unconfigured_global_default_fails_loudly() {
        let reg = registry();
        // 先注册一枚，但**不**把它设成默认 ⇒ 「第一个注册的引擎」不许被选中
        reg.register(
            "ACE-Music/ACE-Step-v1-3.5B".to_string(),
            MusicImpl::Mock,
            DeviceSelection::Cpu,
            1024,
            false,
        )
        .unwrap();
        let err = reg.resolve_model_id(None).unwrap_err();
        assert!(
            matches!(err, MusicResolveError::NoDefaultConfigured),
            "没配默认时必须响亮失败，实际：{err:?}"
        );
        // 端点那一面必须说的是**哪一种**失败
        let http = MusicError::from(err);
        assert_eq!(http.status, 404);
        assert_eq!(http.code, "no_music_model_configured");
        assert!(http.hint.is_some(), "404 必须带 hint（说清怎么配）");
    }

    /// 规范 §2.6.2 ❹：点名的那一枚没注册 ⇒ 404 ＋ **tried**。
    #[test]
    fn named_model_that_is_not_registered_is_reported_with_tried() {
        let reg = registry();
        reg.register(
            "a".to_string(),
            MusicImpl::Mock,
            DeviceSelection::Cpu,
            1024,
            true,
        )
        .unwrap();
        let err = reg.resolve_model_id(Some("b")).unwrap_err();
        match err {
            MusicResolveError::NotAvailable { model_id, tried } => {
                assert_eq!(model_id, "b");
                assert_eq!(tried, vec!["a".to_string()]);
            }
            other => panic!("点名没注册必须是 NotAvailable，实际：{other:?}"),
        }
        let http = MusicError::from(MusicResolveError::NotAvailable {
            model_id: "b".to_string(),
            tried: vec!["a".to_string()],
        });
        assert_eq!(http.code, "music_model_not_available");
    }

    /// 规范 §2.6.2 ❶：点名最优先。
    #[test]
    fn requested_model_wins_over_the_global_default() {
        let reg = registry();
        reg.register(
            "a".to_string(),
            MusicImpl::Mock,
            DeviceSelection::Cpu,
            1024,
            true,
        )
        .unwrap();
        reg.register(
            "b".to_string(),
            MusicImpl::Mock,
            DeviceSelection::Cpu,
            1024,
            false,
        )
        .unwrap();
        assert_eq!(reg.resolve_model_id(Some("b")).unwrap(), "b");
        assert_eq!(reg.resolve_model_id(None).unwrap(), "a");
        assert_eq!(reg.resolve_model_id(Some("  ")).unwrap(), "a");
    }

    /// **唯一真源**那一格：注册表的任何克隆看到的是**同一格** default_id。
    ///
    /// ⚠️ 这一格是 imagegen 踩过的坑的镜像：那边「注册面」与「加载面」各持一份
    /// ⇒ ⇒ 动态注册那一笔记在锁里、handler 读的是另一份 ⇒ ⇒ 两边预算独立。
    /// ⇒ 这里用 Arc<Mutex<Option<String>>> ⇒ ⇒ 克隆共享 ⇒ ⇒ 不可能有第二个真相源。
    #[test]
    fn the_default_is_one_source_across_clones() {
        let reg = registry();
        let clone = reg.clone();
        reg.register(
            "a".to_string(),
            MusicImpl::Mock,
            DeviceSelection::Cpu,
            1024,
            true,
        )
        .unwrap();
        assert_eq!(
            clone.default_id(),
            Some("a".to_string()),
            "克隆必须看到同一格 default_id ⇒ 注册面与加载面不会各说各话"
        );
        clone.set_default("a").unwrap();
        assert_eq!(reg.default_id(), Some("a".to_string()));
    }

    /// set_default 指向没注册的那一枚 ⇒ **不许**默默接受。
    #[test]
    fn setting_an_unregistered_default_is_refused() {
        let reg = registry();
        assert!(reg.set_default("nope").is_err());
        assert_eq!(reg.default_id(), None);
    }
}