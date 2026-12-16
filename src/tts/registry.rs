use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{RegisteredTts, TtsAudio, TtsImpl, TtsRegistryKey, VoiceInfo};
use crate::config::{DeviceSelection, NeuronConfig, ResourceTracker};
use crate::llm::NeuronError;
use crate::tts::TtsRuntime;

pub struct TtsRuntimeRegistry {
    pub registered: Arc<Mutex<Vec<RegisteredTts>>>,
    loaded: Arc<tokio::sync::Mutex<HashMap<TtsRegistryKey, Arc<dyn TtsRuntime>>>>,
    resources: Arc<Mutex<ResourceTracker>>,
    /// **盘上模型目录**（懒注册要用）—— 构造时留住的，不像旧版那样丢弃：
    /// 「脑重启 ⇒ 注册表空 ⇒ 下载好的权重报 ModelNotRegistered」那一族的
    /// 治法（LLM/ASR 那两条腿同形）就是 miss 路径上扫一次 `model_dirs`。
    config: Arc<NeuronConfig>,
}

/// **boot 扫盘的结果** —— 一行一条，说清「注册上了」还是「为什么没注册」。
#[derive(Debug, Clone)]
pub struct TtsAutoRegisterOutcome {
    /// 目录名（＝模型 id）。
    pub model_id: String,
    /// 注册上了吗。
    pub registered: bool,
    /// 注册上了：**是什么**（引擎／预算）；没注册：**为什么**。
    pub reason: String,
}

impl TtsAutoRegisterOutcome {
    fn skipped(model_id: &str, reason: impl Into<String>) -> Self {
        Self {
            model_id: model_id.to_string(),
            registered: false,
            reason: reason.into(),
        }
    }
}

impl Clone for TtsRuntimeRegistry {
    fn clone(&self) -> Self {
        Self {
            registered: self.registered.clone(),
            loaded: self.loaded.clone(),
            resources: self.resources.clone(),
            config: self.config.clone(),
        }
    }
}

impl TtsRuntimeRegistry {
    pub fn new(config: Arc<NeuronConfig>) -> Self {
        Self {
            registered: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            // ⚠️⚠️ **账本必须用探测值**（2026-12-05 真机收口）—— 㦳 那一刀把
            // Android 余量系数（MemTotal × 0.6）写进了 [`ResourceTracker::detect`]
            // 并配了判据，**但只接进了 LLM 注册表** ⇒ ⇒ TTS 这一格的账本一直是
            // `default()` 的 **16 GB 兜底常数** ⇒ ⇒ 手机上 voxcpm2（预算 10 GB）
            // 在 8 GB 机型**照样过账** ⇒ ⇒ 真加载时把进程压死／LMK 收走
            // ⇒ ⇒ 「声音没有正常播放」——「如实拒绝」那一格从未真正上过岗。
            // 探测（`detect_cached`）有缓存 ⇒ 每注册表各建一份不算贵。
            resources: Arc::new(Mutex::new(ResourceTracker::detect())),
            config,
        }
    }

    /// **目录判读用的账本余量** —— 与 `register`/加载时**同一把尺**
    /// （同一份 `ResourceTracker` 实例）⇒ ⇒ 客户端「装不下」的置灰判定
    /// 与运行时真拒的是同一个数，不许两处各算各的。
    pub fn available_cpu_bytes(&self) -> u64 {
        self.resources.lock().unwrap().available_cpu_bytes()
    }

    /// **可下载 TTS 家族的预算** —— **唯一一份规格表**：boot 注册（
    /// `ServerState::new`）、懒注册（[`Self::infer_tts_registration`]）与
    /// 目录判读（`ServerState::memory_fit_for`）三处同吃这批数字
    /// （voxcpm 2 GB / voxcpm-1.5 4 GB / voxcpm2 10 GB / ming3 7 GB）。
    ///
    /// ⚠️ **家族的 feature 没编进这一版 ⇒ `None`**（宁可「不判」，不摆一个
    /// 引擎都不存在的预算）。
    pub fn family_budget(model_id: &str) -> Option<u64> {
        // ⚠️ **sherpa VITS 那一族**（`sherpa` feature）—— **小体积档**：
        // int8 onnx 39.9 MB ＋ 词表 2 MB ＋ 规则 FST ≈ 42 MB 权重 ⇒ ⇒
        // 运行时再留一点余量 ⇒ ⇒ **300 MB 预算** ⇒ ⇒ 手机上装得下、
        // 账本放得过（对比 voxcpm-0.5b 的 2 GB 预算）。
        #[cfg(feature = "sherpa")]
        if model_id == "vits-zh-aishell3" {
            return Some(300_000_000);
        }
        // ⚠️ **melo-tts**（中英双语）—— int8 onnx 53,517,430 B ＋ 词表
        // 6,837,671 B ＋ 规则 FST ⇒ ⇒ ≈ 60.6 MB ⇒ ⇒ 与 aishell3 同档。
        #[cfg(feature = "sherpa")]
        if model_id == "vits-melo-tts-zh_en" {
            return Some(300_000_000);
        }
        // ⚠️ **fanchen-C**（187 说话人）—— fp32 onnx 121,266,652 B ＋ 词表
        // 2,457,843 B ＋ 规则 FST ⇒ ⇒ ≈ 124 MB ⇒ ⇒ 比 int8 那两族大一档。
        #[cfg(feature = "sherpa")]
        if model_id == "vits-zh-hf-fanchen-C" {
            return Some(400_000_000);
        }
        #[cfg(any(feature = "voxcpm", feature = "ming3"))]
        {
            if model_id == "ming3" {
                cfg!(feature = "ming3").then_some(7_000_000_000)
            } else if model_id == "voxcpm2" {
                cfg!(feature = "voxcpm").then_some(10_000_000_000)
            } else if model_id == "voxcpm-1.5" {
                // 4 GB: the 1.5 LM checkpoint is 1.60 GB bf16 (measured
                // from the upstream model.safetensors) => ~3.2 GB once
                // materialized as f32 on the ndarray backend, plus the
                // 346 MB AudioVAE => ~3.6 GB, plus a little headroom.
                cfg!(feature = "voxcpm").then_some(4_000_000_000)
            } else if model_id.starts_with("voxcpm") {
                cfg!(feature = "voxcpm").then_some(2_000_000_000)
            } else {
                None
            }
        }
        #[cfg(not(any(feature = "voxcpm", feature = "ming3")))]
        {
            let _ = model_id;
            None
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
        impl_id: TtsImpl,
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

        self.registered.lock().unwrap().push(RegisteredTts {
            model_id,
            impl_id,
            device,
            required_memory_bytes,
        });
        Ok(())
    }

    /// **从家族 id 推引擎与预算** —— 目录证明「下载过」；id→家族的映射
    /// 就是**本文件那份静态规格**（[`Self::family_budget`]：voxcpm2 /
    /// voxcpm-0.5b / voxcpm-1.5 / ming3）⇒ ⇒ 不猜。预算沿用 **boot 注册的
    /// 同一批数字**
    ///
    /// ⚠️ **真相源只有 [`Self::family_budget`] 一份**（boot 注册 / 懒注册 /
    /// 目录判读三处同吃）⇒ ⇒ **别再看 `models/catalog.rs`**（那是**下载
    /// 目录**的清单，2026-12-13 之前它**没有** ming3 ⇒ ⇒ 这一句注释曾经
    /// 是假的）。
    /// ⇒ ⇒ 「重启能起来、拉下来就能用」是**同一副面孔**，不许两处各算各的
    /// （规格表只有 [`Self::family_budget`] 那一份：boot 注册 / 懒注册 /
    /// 目录判读三处同吃）。
    /// 家族的 feature 没编进这一版 ⇒ ⇒ `None`（宁可 404，不注册一个注定
    /// 在 load 时才炸的条目）。
    fn infer_tts_registration(model_id: &str) -> Option<(TtsImpl, u64)> {
        // ⚠️ 预算数字只在 [`Self::family_budget`] 那一份规格表里（boot 注册 /
        // 懒注册 / 目录判读三处同吃，不许两处各算各的）。
        //
        // ⚠️ `TtsImpl::Burn` 变体本身是 feature 门控的（`tts/mod.rs`）⇒ ⇒
        // 没有 voxcpm/ming3 的构建里**整个推理**都不可用（这一臂整体按 cfg
        // 分档，无 feature 构建里不引用那个变体）。
        //
        // ⚠️⚠️ **两条腿 ⇒ 引擎按 id 分派**（2026-12-06 sherpa TTS 那一刀）：
        // 此前这里**只**产出 `Burn` ⇒ ⇒ 新增的 VITS 家族会被**注册成
        // burn** ⇒ ⇒ 加载面去找 VoxCPM 的 checkpoint ⇒ ⇒ 「引擎注册上了、
        // 权重找不到」—— 与 ASR 那条腿**同形**的错 ⇒ ⇒ 这里必须**按家族
        // 分派**，不许「一律 Burn」。
        #[cfg(feature = "sherpa")]
        if matches!(
            model_id,
            "vits-zh-aishell3" | "vits-melo-tts-zh_en" | "vits-zh-hf-fanchen-C"
        ) {
            let budget = Self::family_budget(model_id)?;
            return Some((TtsImpl::Sherpa, budget));
        }
        #[cfg(any(feature = "voxcpm", feature = "ming3"))]
        {
            let budget = Self::family_budget(model_id)?;
            Some((TtsImpl::Burn, budget))
        }
        #[cfg(not(any(feature = "voxcpm", feature = "ming3")))]
        {
            let _ = model_id;
            None
        }
    }

    /// ⚠️⚠️ **盘上有 ⇒ ⇒ 自动注册**（LLM/ASR 那两条腿同形）——
    /// 脑一重启，注册表是空的 ⇒ ⇒ 下载好的 TTS 权重报
    /// `ModelNotRegistered` ⇒ ⇒ 「模型明明在盘上」却像「没下载」
    /// （失败长得像成功的又一族）。miss 路径上扫一次 `model_dirs`，
    /// 命中就**就地注册**再继续解析。
    ///
    /// ⚠️ **引擎不猜**：id 不在静态 catalog 的 TTS 家族里 ⇒ ⇒ 不注册。
    fn try_register_downloaded(&self, model_id: &str) -> Result<(), String> {
        if self.is_registered(model_id) {
            return Ok(());
        }
        let Some((impl_id, required)) = Self::infer_tts_registration(model_id) else {
            return Err(format!("no downloadable TTS family for {model_id}"));
        };
        for dir in &self.config.model_dirs {
            let candidate: PathBuf = dir.join("tts").join(model_id);
            if !candidate.is_dir() {
                continue;
            }
            // ⚠️⚠️ **「目录在」与「齐了」是两件事**（2026-12-07）—— 目录在
            // 只说明「下过」⇒ ⇒ 一个**下了一半**的目录（取消下载后残留）
            // 会被注册 ⇒ ⇒ 请求那一层才在 load 时才炸 ⇒ ⇒ 「**注册上了、
            // 加载不了**」（㧚 条那族同形）⇒ ⇒ 这里用**加载面同一把尺**
            // （[`crate::tts::required`]）核一遍，缺件就**不注册**并把
            // **缺哪几件**说给调用方。
            if let Some(status) = crate::tts::required::family_dir_status(model_id, &candidate) {
                if !status.is_complete() {
                    return Err(format!(
                        "downloaded TTS model {model_id} is incomplete: {} (in {})",
                        status.describe_missing(),
                        candidate.display()
                    ));
                }
            }
            return self
                .register(model_id.to_string(), impl_id, DeviceSelection::Auto, required)
                .map_err(|e| e.message.clone());
        }
        Err(format!("no downloaded TTS model for {model_id}"))
    }

    /// ⚠️⚠️ **盘上 ⇒ ⇒ 自动注册**（boot 扫盘；**LLM 那条腿同形**）——
    /// 脑一重启，注册表是空的 ⇒ ⇒ 大脑下发的「这一档此刻注册了哪些 id」
    /// **恒空** ⇒ ⇒ 客户端只能靠「盘上」那一层看得到它 ⇒ ⇒ 大脑自己说
    /// 「这一档没有模型」⇒ ⇒ **界面说一个地方、大脑心里是另一个**。
    ///
    /// ⚠️ **四道闸**（每道都**不猜**）：
    /// ❶ **家族认得吗**（静态规格表；不认 ⇒ 不注册，引擎不猜）；
    /// ❷ **盘上形状与族一致吗**（[`infer_tts_impl_from_dir`] 推引擎 ⇒ 推
    ///    出来与族映射**不一致** ⇒ 不注册）—— 这一道挡住「目录名说它是
    ///    VITS、盘上却是 burn 那族的形状」；
    /// ❸ **必需文件齐吗**（加载面**同一把尺**）—— 缺件 ⇒ 不注册并说缺哪几件；
    /// ❹ **账本放得过吗**（[`Self::register`]）—— 放不过 ⇒ 记理由。
    ///
    /// ⚠️ **已经注册过的跳过**（env／config 注册的那批）⇒ ⇒ 不重复登记。
    pub fn auto_register_downloaded(
        &self,
        device: DeviceSelection,
    ) -> Vec<TtsAutoRegisterOutcome> {
        let mut out: Vec<TtsAutoRegisterOutcome> = Vec::new();
        for dir in &self.config.model_dirs {
            let tts_root = dir.join("tts");
            let Ok(entries) = std::fs::read_dir(&tts_root) else {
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
                let Some((impl_id, budget)) = Self::infer_tts_registration(&model_id) else {
                    out.push(TtsAutoRegisterOutcome::skipped(
                        &model_id,
                        "这一族没编进这一版（引擎不猜）",
                    ));
                    continue;
                };
                // ❷ 盘上形状与族一致吗。
                match crate::tts::infer_tts_impl_from_dir(&path) {
                    None => {
                        out.push(TtsAutoRegisterOutcome::skipped(
                            &model_id,
                            "判不出引擎（盘上形状不认识）",
                        ));
                        continue;
                    }
                    Some(on_disk) if on_disk != impl_id => {
                        out.push(TtsAutoRegisterOutcome::skipped(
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
                if let Some(status) = crate::tts::required::family_dir_status(&model_id, &path) {
                    if !status.is_complete() {
                        out.push(TtsAutoRegisterOutcome::skipped(
                            &model_id,
                            format!("缺件：{}", status.describe_missing()),
                        ));
                        continue;
                    }
                }
                // ❹ 账本放得过吗。
                match self.register(model_id.clone(), impl_id, device, budget) {
                    Ok(()) => out.push(TtsAutoRegisterOutcome {
                        model_id,
                        registered: true,
                        reason: format!("engine={} bytes={}", impl_id.as_str(), budget),
                    }),
                    Err(e) => out.push(TtsAutoRegisterOutcome::skipped(
                        &model_id,
                        format!("注册被拒：{}", e.message),
                    )),
                }
            }
        }
        out
    }

    /// **按语种挑一枚已注册的模型 id** —— **纯逻辑**（不加载权重 ⇒ ⇒ 可判据）。
    ///
    /// ⚠️ **显式点名 ⇒ ⇒ 就用它**（不许静默换别的族）；但这一族**不会说**
    /// 这一种语种 ⇒ ⇒ **响亮拒绝**（说清该换哪一族）。
    ///
    /// ⚠️ **不点名 ⇒ ⇒ 旧默认腿优先**（第一个注册的 ⇒ ⇒ 中文那档的老行为
    /// 不变）⇒ ⇒ 否则按 [`crate::tts::language::family_preference`]
    /// **确定性**排序取第一个（**不许靠文件系统顺序**）。
    pub fn select_model_for_language(
        &self,
        explicit: Option<&str>,
        lang: crate::tts::language::TextLanguage,
    ) -> Result<String, NeuronError> {
        if let Some(id) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            if !crate::tts::language::family_supports_language(id, lang) {
                let missing = crate::tts::language::missing_languages(id, lang);
                return Err(NeuronError::invalid_input(format!(
                    "TTS model '{id}' cannot speak {} (it only speaks {}) -- \\
                     install a bilingual model such as 'vits-melo-tts-zh_en' \\
                     instead of synthesizing {} text with a {}-only voice",
                    lang.label(),
                    missing.join("/"),
                    lang.label(),
                    id
                )));
            }
            return Ok(id.to_string());
        }
        let registered: Vec<String> = self
            .registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .collect();
        if registered.is_empty() {
            // ⚠️ **一个模型都没注册 ⇒ ⇒ 说清「没装」**（不是「不会说这一种」）
            // ⇒ ⇒ 沿用仓里既有的那句口径（`UnavailableTtsRuntime` 也用它）
            // ⇒ ⇒ 不许让「没装」被读成「这一族不会说」⇒ ⇒ **失败要说真话**。
            return Err(NeuronError::invalid_input(format!(
                "NoRegisteredModel: register at least one TTS model (none of them can speak {})",
                lang.label()
            )));
        }
        // ⚠️ **旧默认腿（第一个注册的）会这一种语种 ⇒ ⇒ 就用它**
        // ⇒ ⇒ 中文那档的**老行为不变**（不因为这一刀改掉默认腿）。
        if let Some(legacy) = registered.first() {
            if crate::tts::language::family_supports_language(legacy, lang) {
                return Ok(legacy.clone());
            }
        }
        // ⚠️ **只有「会说这一种语种」的族才是候选** ⇒ ⇒ 英文文本**不会**
        // 被喂进纯中文族。
        let mut candidates: Vec<String> = registered
            .iter()
            .filter(|id| crate::tts::language::family_supports_language(id, lang))
            .cloned()
            .collect();
        if candidates.is_empty() {
            return Err(NeuronError::invalid_input(format!(
                "no registered TTS model can speak {} -- install a bilingual model \\
                 such as 'vits-melo-tts-zh_en' first",
                lang.label()
            )));
        }
        // ⚠️⚠️ **确定性排序**（不许靠文件系统顺序 ⇒ ⇒ 默认腿不确定）。
        //
        // ⚠️ `auto_register_downloaded` 按 `read_dir` 顺序登记 ⇒ ⇒ 注册表
        // 的**先后**取决于**文件系统** ⇒ ⇒ 「默认腿是哪一枚」不可复现
        // ⇒ ⇒ 所以这里**按规格表排序**（[`crate::tts::language::family_preference`]）
        // ⇒ ⇒ **同一台机器两次启动挑到同一枚**。
        candidates.sort_by_key(|id| {
            (
                crate::tts::language::family_preference(id),
                id.clone(),
            )
        });
        Ok(candidates.remove(0))
    }

    /// **按语种选引擎** —— 英文文本**不许**被喂进纯中文族。
    ///
    /// ## 顺序（硬约束）
    ///
    /// 1. **显式点名** ⇒ ⇒ 就用它；但这一族**不会说**这一种语种 ⇒ ⇒
    ///    **响亮拒绝**（说清该换哪一族）⇒ ⇒ 不许静默换别的族。
    /// 2. **不点名** ⇒ ⇒ 在已注册的模型里挑一个**会说**这一种语种的：
    ///    - 旧默认腿（**第一个注册的**）会这一种 ⇒ ⇒ 就用它（**老行为不变**）；
    ///    - 否则 ⇒ ⇒ 按 [`crate::tts::language::family_preference`] **确定性**
    ///      排序取第一个（**不许靠文件系统顺序** ⇒ ⇒ 默认腿不确定那族病）；
    ///    - 一个都没有 ⇒ ⇒ **响亮拒绝**（说清该装哪一族）。
    ///
    /// ⚠️ **能力表只有一份**（[`crate::tts::language::family_languages`]）
    /// ⇒ ⇒ 路由面与拒绝面**同吃这一张** ⇒ ⇒ 不许两处各写各的。
    pub async fn runtime_for_language(
        &self,
        explicit: Option<&str>,
        lang: crate::tts::language::TextLanguage,
    ) -> Result<Arc<dyn TtsRuntime>, NeuronError> {
        // ⚠️ **先挑 id（纯逻辑）** ⇒ ⇒ 语种不匹配 ⇒ ⇒ **响亮拒绝**（400）。
        let picked = self.select_model_for_language(explicit, lang)?;
        // ⚠️ **点名的那一枚加载不了 ⇒ ⇒ 照它的原话报错**（不许静默换族）。
        if explicit.map(str::trim).filter(|s| !s.is_empty()).is_some() {
            return self.runtime_for(&picked).await;
        }
        // ⚠️ **不点名 ⇒ ⇒ 挑中的那枚加载不了就退到下一枚**（**同语种**的下一枚）
        // ⇒ ⇒ 但**只在这一族里退**（不许退到纯中文族去念英文）。
        let mut candidates: Vec<String> = self
            .registered
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model_id.clone())
            .filter(|id| crate::tts::language::family_supports_language(id, lang))
            .collect();
        candidates.sort_by_key(|id| {
            (
                crate::tts::language::family_preference(id),
                id.clone(),
            )
        });
        let mut last_err: Option<NeuronError> = None;
        for id in candidates {
            match self.runtime_for(&id).await {
                Ok(rt) => return Ok(rt),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| {
            NeuronError::invalid_input("no usable TTS model for the requested language")
        }))
    }

    pub async fn runtime_for(&self, model_id: &str) -> Result<Arc<dyn TtsRuntime>, NeuronError> {
        let entry = {
            let registered = self.registered.lock().unwrap();
            registered
                .iter()
                .find(|r| r.model_id == model_id)
                .cloned()
        };
        // ⚠️⚠️ **没注册 ⇒ ⇒ 先试「盘上有 ⇒ 自动注册」**（LLM/ASR 那两条腿
        // 同形；见 [`Self::try_register_downloaded`] 的口径）⇒ ⇒ 脑重启后
        // 下载好的权重仍然能用，而不是一个「模型明明在盘上」的
        // `ModelNotRegistered`。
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

        let key = TtsRegistryKey {
            model_id: entry.model_id.clone(),
            impl_id: entry.impl_id,
            device: entry.device,
        };

        let mut loaded = self.loaded.lock().await;
        if let Some(rt) = loaded.get(&key) {
            return Ok(rt.clone());
        }

        // Each match arm handles its own return path so the wildcard
        // doesn't make the post-match code unreachable.
        match entry.impl_id {
            #[cfg(any(feature = "voxcpm", feature = "ming3"))]
            TtsImpl::Burn => {
                // All burn TTS runtimes share the `burn` engine impl; the
                // catalog id picks the model family/generation.
                let result = if entry.model_id == "voxcpm2" {
                    #[cfg(feature = "voxcpm")]
                    {
                        super::VoxCpm2TtsRuntime::load(&entry.model_id, &entry.device).await
                    }
                    #[cfg(not(feature = "voxcpm"))]
                    {
                        Err(NeuronError::new(
                            "model 'voxcpm2' requires building neuron with --features voxcpm"
                                .to_string(),
                        ))
                    }
                } else if entry.model_id == "ming3" {
                    #[cfg(feature = "ming3")]
                    {
                        super::ming3::runtime::Ming3TtsRuntime::load(&entry.model_id, &entry.device)
                            .await
                    }
                    #[cfg(not(feature = "ming3"))]
                    {
                        Err(NeuronError::new(
                            "model 'ming3' requires building neuron with --features ming3"
                                .to_string(),
                        ))
                    }
                } else {
                    #[cfg(feature = "voxcpm")]
                    {
                        super::VoxCpmTtsRuntime::load(&entry.model_id, &entry.device).await
                    }
                    #[cfg(not(feature = "voxcpm"))]
                    {
                        Err(NeuronError::new(
                            "legacy voxcpm ids require building neuron with --features voxcpm"
                                .to_string(),
                        ))
                    }
                };
                // `load` returns a boxed trait object; the cache stores
                // `Arc<dyn TtsRuntime>`. Coerce via `Arc::from` (the blanket
                // `impl<T: ?Sized> From<Box<T>> for Arc<T>`).
                let rt: Arc<dyn TtsRuntime> =
                    Arc::from(result.map_err(|e| {
                        NeuronError::new(format!("burn TTS load failed: {e}"))
                    })?);
                loaded.insert(key, rt.clone());
                return Ok(rt);
            }
            #[cfg(feature = "sherpa")]
            TtsImpl::Sherpa => {
                // ⚠️ **sherpa-onnx VITS 那一族**（小体积档：~42 MB 权重）。
                let result = super::SherpaTtsRuntime::load(&entry.model_id, &entry.device).await;
                let rt: Arc<dyn TtsRuntime> =
                    Arc::from(result.map_err(|e| {
                        NeuronError::new(format!("sherpa TTS load failed: {e}"))
                    })?);
                loaded.insert(key, rt.clone());
                return Ok(rt);
            }
            #[allow(unreachable_patterns)]
            _ => {
                Err(NeuronError::new("TTS implementation 'burn' requires building neuron with --features voxcpm or ming3".to_string()))
            }
        }
    }

    /// A shortcut handle that resolves the first registered TTS model on
    /// **first use** rather than at construction time.
    ///
    /// The eager variant cannot work: `ServerState::new` runs inside the
    /// host's tokio runtime, where blocking on the load panics with
    /// "Cannot start a runtime from within a runtime". The proxy defers the
    /// load to the first async call, so the weights are still materialized
    /// on demand (as the registry's lazy loading intends) and the shortcut
    /// still resolves to a working runtime.
    pub fn lazy_default_runtime(self: &Arc<Self>) -> Arc<dyn TtsRuntime> {
        let first = self.registered.lock().unwrap().first().cloned();
        match first {
            Some(entry) => {
                let model_id = entry.model_id.clone();
                Arc::new(LazyTtsRuntime {
                    registry: self.clone(),
                    model_id,
                    resolved: Mutex::new(None),
                })
            }
            None => Arc::new(UnavailableTtsRuntime),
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

    pub fn default_runtime(&self) -> Arc<dyn TtsRuntime> {
        let first = self.registered.lock().unwrap().first().cloned();
        match first {
            Some(entry) => {
                let id = entry.model_id.clone();
                match tokio::runtime::Handle::try_current() {
                    Ok(handle) => match handle.block_on(async { self.runtime_for(&id).await }) {
                        Ok(rt) => rt,
                        Err(e) => {
                            eprintln!("[neuron] tts: failed to load default runtime for {id}: {e}");
                            Arc::new(UnavailableTtsRuntime)
                        }
                    },
                    Err(_) => Arc::new(UnavailableTtsRuntime),
                }
            }
            None => Arc::new(UnavailableTtsRuntime),
        }
    }
}

/// A TTS runtime handle that resolves the registry's default model on the
/// first call and delegates everything to it afterwards.
///
/// The resolved runtime is cached in the registry itself, so the second
/// call is a hash lookup; the local cache only serves the synchronous
/// `list_voices` accessor.
struct LazyTtsRuntime {
    registry: Arc<TtsRuntimeRegistry>,
    model_id: String,
    resolved: Mutex<Option<Arc<dyn TtsRuntime>>>,
}

impl LazyTtsRuntime {
    async fn resolve(&self) -> Result<Arc<dyn TtsRuntime>, NeuronError> {
        let rt = self.registry.runtime_for(&self.model_id).await?;
        *self.resolved.lock().unwrap() = Some(rt.clone());
        Ok(rt)
    }
}

#[async_trait]
impl TtsRuntime for LazyTtsRuntime {
    async fn load(
        _model: &str,
        _device: &DeviceSelection,
    ) -> Result<Box<dyn TtsRuntime>, NeuronError>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "the default TTS shortcut is not loadable — request a registered model id instead",
        ))
    }

    async fn synthesize(
        &self,
        text: &str,
        voice: Option<&str>,
        lang: Option<&str>,
    ) -> Result<TtsAudio, NeuronError> {
        self.resolve().await?.synthesize(text, voice, lang).await
    }

    async fn synthesize_clone(
        &self,
        text: &str,
        reference_audio: Option<&[f32]>,
        prompt_text: Option<&str>,
    ) -> Result<TtsAudio, NeuronError> {
        self.resolve()
            .await?
            .synthesize_clone(text, reference_audio, prompt_text)
            .await
    }

    async fn synthesize_stream_incremental(
        &self,
        text: &str,
        options: super::TtsStreamOptions<'_>,
    ) -> Result<
        futures_util::stream::BoxStream<'static, Result<bytes::Bytes, NeuronError>>,
        NeuronError,
    > {
        self.resolve()
            .await?
            .synthesize_stream_incremental(text, options)
            .await
    }

    fn list_voices(&self) -> Vec<VoiceInfo> {
        match self.resolved.lock().unwrap().as_ref() {
            Some(rt) => rt.list_voices(),
            None => Vec::new(),
        }
    }

    fn name(&self) -> &str {
        "lazy-tts-default"
    }
}

struct UnavailableTtsRuntime;

#[async_trait]
impl TtsRuntime for UnavailableTtsRuntime {
    async fn load(_: &str, _: &DeviceSelection) -> crate::llm::ChatResult<Box<dyn TtsRuntime>>
    where
        Self: Sized,
    {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one TTS model",
        ))
    }
    async fn synthesize(
        &self,
        _text: &str,
        _voice: Option<&str>,
        _lang: Option<&str>,
    ) -> crate::llm::ChatResult<TtsAudio> {
        Err(NeuronError::new(
            "NoRegisteredModel: register at least one TTS model",
        ))
    }
    fn list_voices(&self) -> Vec<VoiceInfo> {
        vec![]
    }
    fn name(&self) -> &str {
        "unavailable"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lazy shortcut must not panic when the registry is empty — the
    /// eager `default_runtime` used to `Handle::block_on` a load, which
    /// panics with "Cannot start a runtime from within a runtime" inside
    /// `ServerState::new`.
    #[tokio::test]
    async fn test_lazy_default_runtime_without_registration_is_unavailable() {
        let registry = Arc::new(TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default())));
        let shortcut = registry.lazy_default_runtime();
        assert_eq!(shortcut.name(), "unavailable");
        let err = shortcut.synthesize("hello", None, None).await.unwrap_err();
        assert!(
            err.message.contains("NoRegisteredModel"),
            "got: {}",
            err.message
        );
    }

    /// Constructing the shortcut inside a runtime must not panic — that is
    /// exactly the situation `ServerState::new` runs in.
    #[tokio::test]
    async fn test_lazy_default_runtime_construction_inside_runtime_does_not_panic() {
        let registry = Arc::new(TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default())));
        let _shortcut = registry.lazy_default_runtime();
    }

    /// The lazy shortcut resolves the registered model on the first call.
    /// Registration is skipped here (it needs a real model on disk), so the
    /// proxy must surface the registry's "not registered" error rather than
    /// panicking.
    #[tokio::test]
    async fn test_lazy_default_runtime_propagates_unregistered_error() {
        let registry = Arc::new(TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default())));
        let shortcut = registry.lazy_default_runtime();
        // No model registered → the unavailable stub, not a panic.
        let err = shortcut.synthesize("hello", None, None).await.unwrap_err();
        assert!(
            err.message.contains("NoRegisteredModel"),
            "got: {}",
            err.message
        );
    }

    /// ⚠️ **懒注册那一格**（LLM/ASR 两条腿同形）—— 盘上有家族目录 ⇒
    /// miss 路径就地注册；目录不在 ⇒ 照旧报「没注册」（不许瞎注册）。
    /// ⚠️ ming3/voxcpm 是 feature 家族：测试跟 feature 走。
    #[cfg(feature = "ming3")]
    #[test]
    fn test_try_register_downloaded_registers_a_downloaded_family() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-lazy-{}", std::process::id()));
        let dir = tmp.join("tts").join("ming3");
        std::fs::create_dir_all(&dir).unwrap();
        // ⚠️⚠️ **2026-12-13：这一族的目录必须「齐了」才注册** —— ming3
        // 进了 `tts::required` 的必需文件清单（加载面与登记面同一把尺）
        // ⇒ ⇒ **空目录 / 缺件目录一律不注册**（否则就是「注册上了、加载
        // 不了」那一族）⇒ ⇒ 夹具必须摆齐那三件。
        for name in ["config.json", "tokenizer.json", "model.safetensors"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        assert!(!registry.is_registered("ming3"));
        registry
            .try_register_downloaded("ming3")
            .expect("盘上有 ming3 目录 ⇒ 就地注册");
        assert!(
            registry.is_registered("ming3"),
            "注册表里必须真的有这一条"
        );
        // 预算沿用 boot 同一批数字（ming3 = 7 GB）。
        let entry = registry
            .registered
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.model_id == "ming3")
            .cloned()
            .unwrap();
        assert_eq!(entry.required_memory_bytes, 7_000_000_000);
        assert_eq!(entry.impl_id, TtsImpl::Burn);
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **半份下载 ⇒ 不注册，而且要说清缺哪几件**（2026-12-13 ming3 那一刀
    /// 补出来的行为）—— 「注册上了、加载不了」那一族的治法。
    #[cfg(feature = "ming3")]
    #[test]
    fn test_try_register_downloaded_refuses_an_incomplete_family() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-lazy-partial-{}", std::process::id()));
        let dir = tmp.join("tts").join("ming3");
        std::fs::create_dir_all(&dir).unwrap();
        // ⚠️ **只有权重，没有 config.json / tokenizer.json** ⇒ ⇒ 齐不了。
        std::fs::write(dir.join("model.safetensors"), b"x").unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let err = registry
            .try_register_downloaded("ming3")
            .expect_err("缺件的目录不许注册");
        assert!(
            err.contains("incomplete"),
            "必须说清是「不齐」：{err}"
        );
        assert!(
            err.contains("config.json"),
            "必须点名缺哪一件：{err}"
        );
        assert!(
            !registry.is_registered("ming3"),
            "缺件目录不许进注册表"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn test_try_register_downloaded_refuses_an_unknown_family() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-lazy-x-{}", std::process::id()));
        let dir = tmp.join("tts").join("totally-unknown-tts");
        std::fs::create_dir_all(&dir).unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let err = registry
            .try_register_downloaded("totally-unknown-tts")
            .unwrap_err();
        assert!(
            err.contains("no downloadable TTS family"),
            "未知家族不许注册（引擎不猜）: {err}"
        );
        assert!(!registry.is_registered("totally-unknown-tts"));
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **VITS 家族 ⇒ ⇒ 引擎必须是 sherpa**（不许落回 burn）。
    ///
    /// ⚠️ **为什么这一格必须钉**：此前 `infer_tts_registration` **只**产出
    /// `Burn` ⇒ ⇒ 新增的 VITS 家族会被**注册成 burn** ⇒ ⇒ 加载面去找
    /// VoxCPM 的 checkpoint（`config.json` ＋ safetensors）⇒ ⇒ 「引擎注册
    /// 上了、权重找不到」⇒ ⇒ 与 ASR 那条腿**同形**的错。
    ///
    /// ⚠️ **期望值取自实现的真值**（`family_budget` 与 `infer_tts_registration`
    /// 说的同一个数）⇒ ⇒ 不写死字面量以外的东西。
    #[cfg(feature = "sherpa")]
    #[test]
    fn the_vits_family_is_registered_with_the_sherpa_engine_and_its_own_budget() {
        let (impl_id, budget) = TtsRuntimeRegistry::infer_tts_registration("vits-zh-aishell3")
            .expect("VITS 家族认得");
        assert_eq!(
            impl_id,
            TtsImpl::Sherpa,
            "VITS 家族 ⇒ ⇒ 引擎必须是 sherpa ⇒ ⇒ 落回 burn 就是「注册上了、权重找不到」"
        );
        assert_eq!(
            budget,
            TtsRuntimeRegistry::family_budget("vits-zh-aishell3").expect("预算存在"),
            "预算必须与 `family_budget` 说的是同一个数（两处不许各算各的）"
        );
        assert!(
            budget < 1_000_000_000,
            "这一档是**小体积兜底档** ⇒ ⇒ 预算必须在 1 GB 以下（真值：{}",
            budget
        );
    }
    /// ⚠️⚠️ **boot 扫盘 ⇒ ⇒ 自动注册**（2026-12-07；LLM 那条腿同形）——
    /// 盘上那一族**齐了** ⇒ ⇒ 注册表里真的有这一条 ⇒ ⇒ 大脑的「已注册面」
    /// 不再恒空 ⇒ ⇒ 客户端的「此刻能不能用」与「盘上有」不再打架。
    ///
    /// ⚠️ **期望值取自实现的真值**（引擎与预算都问实现本身）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn boot_scan_registers_a_downloaded_and_complete_vits_model() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-boot-ok-{}", std::process::id()));
        let dir = tmp.join("tts").join("vits-zh-aishell3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("vits-aishell3.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("lexicon.txt"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let outcomes = registry.auto_register_downloaded(DeviceSelection::Auto);
        assert!(
            registry.is_registered("vits-zh-aishell3"),
            "boot 扫盘之后注册表里必须有这一条（大脑的已注册面不许恒空）"
        );
        let entry = registry
            .registered
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.model_id == "vits-zh-aishell3")
            .cloned()
            .unwrap();
        assert_eq!(entry.impl_id, TtsImpl::Sherpa, "引擎必须是 sherpa");
        assert_eq!(
            entry.required_memory_bytes,
            TtsRuntimeRegistry::family_budget("vits-zh-aishell3").expect("预算存在"),
            "预算必须与 family_budget 说的是同一个数"
        );
        assert!(
            outcomes.iter().any(|o| o.registered),
            "扫盘结果里必须有「注册上了」这一条"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **缺件 ⇒ ⇒ 不注册**（这一族同形：注册上了、加载不了）——
    /// 下了一半的目录（取消下载后残留）**不许**被登记 ⇒ ⇒ 而且要**说清
    /// 缺哪几件**。
    #[cfg(feature = "sherpa")]
    #[test]
    fn boot_scan_refuses_an_incomplete_vits_model_and_names_what_is_missing() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-boot-miss-{}", std::process::id()));
        let dir = tmp.join("tts").join("vits-zh-aishell3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("vits-aishell3.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let outcomes = registry.auto_register_downloaded(DeviceSelection::Auto);
        assert!(
            !registry.is_registered("vits-zh-aishell3"),
            "缺件的一枚不许被登记（那正是「注册上了、加载不了」）"
        );
        let skipped = outcomes
            .iter()
            .find(|o| o.model_id == "vits-zh-aishell3")
            .expect("扫盘结果里必须有这一条");
        assert!(!skipped.registered, "这一条必须是「没注册」");
        assert!(
            skipped.reason.contains("lexicon.txt"),
            "必须说清缺哪几件：{}",
            skipped.reason
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️ **形状与族不符 ⇒ ⇒ 不注册** —— 目录名说它是 VITS、盘上却是 burn
    /// 那族的形状 ⇒ ⇒ 注册它就是「注册上了、加载不了」。
    #[cfg(feature = "sherpa")]
    #[test]
    fn boot_scan_refuses_a_directory_whose_shape_does_not_match_its_family() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-boot-shape-{}", std::process::id()));
        let dir = tmp.join("tts").join("vits-zh-aishell3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), b"{}").unwrap();
        std::fs::write(dir.join("model.safetensors"), b"x").unwrap();
        std::fs::write(dir.join("tokenizer.json"), b"{}").unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let outcomes = registry.auto_register_downloaded(DeviceSelection::Auto);
        assert!(
            !registry.is_registered("vits-zh-aishell3"),
            "形状与族不符 ⇒ ⇒ 不许注册"
        );
        let skipped = outcomes
            .iter()
            .find(|o| o.model_id == "vits-zh-aishell3")
            .expect("扫盘结果里必须有这一条");
        assert!(!skipped.registered, "这一条必须是「没注册」");
        // ⚠️ **为什么是「或」**：盘上那些文件（config.json ＋ safetensors）是
        // **burn 那一族**的形状 ⇒ ⇒ 这一格命中的是「**判不出引擎**」那一支
        // （只编了 sherpa 时 burn 那一支压根不存在）⇒ ⇒ 或者命中「**缺件**」
        // 那一支（sherpa 的必需文件不在）⇒ ⇒ 两条都算「说清了为什么」。
        assert!(
            skipped.reason.contains("判不出引擎") || skipped.reason.contains("缺件"),
            "必须说清为什么（判不出引擎／缺件）：{}",
            skipped.reason
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// 负控：**未知家族 ⇒ ⇒ 不注册**（引擎不猜）。
    #[test]
    fn boot_scan_refuses_an_unknown_family() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-boot-unk-{}", std::process::id()));
        let dir = tmp.join("tts").join("totally-unknown-tts");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("something.onnx"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let outcomes = registry.auto_register_downloaded(DeviceSelection::Auto);
        assert!(
            !registry.is_registered("totally-unknown-tts"),
            "未知家族不许被登记"
        );
        assert!(
            outcomes
                .iter()
                .any(|o| o.model_id == "totally-unknown-tts" && !o.registered),
            "扫盘结果里必须说清这一条为什么没注册"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️ **懒注册那一格也要说真话** —— 目录在但**缺件** ⇒ ⇒ 不许注册，
    /// 而且要把**缺哪几件**说给请求那一层（不许笼统说「没下载」）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn lazy_registration_refuses_an_incomplete_download_and_names_what_is_missing() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-lazy-miss-{}", std::process::id()));
        let dir = tmp.join("tts").join("vits-zh-aishell3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("vits-aishell3.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let err = registry
            .try_register_downloaded("vits-zh-aishell3")
            .expect_err("缺件 ⇒ ⇒ 不许注册成功");
        assert!(
            err.contains("lexicon.txt"),
            "必须说清缺哪几件：{err}"
        );
        assert!(
            !registry.is_registered("vits-zh-aishell3"),
            "缺件的一枚不许留在注册表里"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// 负控：家族认得、但盘上没有 ⇒ 照旧失败（不许瞎注册）。
    /// ⚠️ 跟 positive 同一门控（家族推断要 feature 在场）。
    #[cfg(feature = "ming3")]
    #[test]
    fn test_try_register_downloaded_refuses_when_not_on_disk() {
        let tmp = std::env::temp_dir().join(format!("neuron-tts-lazy-e-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let mut config = NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let registry = TtsRuntimeRegistry::new(Arc::new(config));

        let err = registry.try_register_downloaded("ming3").unwrap_err();
        assert!(
            err.contains("no downloaded TTS model"),
            "盘上没有 ⇒ 照旧失败: {err}"
        );
        assert!(!registry.is_registered("ming3"));
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// ⚠️⚠️ **家族预算规格表只有一份**（2026-12-05「选得进 ≠ 跑得动」刀）
    /// —— boot 注册 / 懒注册 / 目录判读三处同吃
    /// [`TtsRuntimeRegistry::family_budget`]；各家族跟着自己的 feature 走
    /// （feature 没编 ⇒ None ⇒ 不判，也不摆一个引擎都不存在的预算）。
    #[test]
    fn test_family_budget_is_the_single_spec_for_all_three_callers() {
        #[cfg(feature = "voxcpm")]
        {
            assert_eq!(
                TtsRuntimeRegistry::family_budget("voxcpm2"),
                Some(10_000_000_000)
            );
            assert_eq!(
                TtsRuntimeRegistry::family_budget("voxcpm-0.5b"),
                Some(2_000_000_000)
            );
            // VoxCPM1.5: 1.60 GB bf16 LM => ~3.2 GB as f32, plus the 346 MB
            // AudioVAE => ~3.6 GB => 4 GB budget (a separate number from
            // 0.5B's 2 GB, and far below voxcpm2's 10 GB).
            assert_eq!(
                TtsRuntimeRegistry::family_budget("voxcpm-1.5"),
                Some(4_000_000_000)
            );
        }
        #[cfg(feature = "ming3")]
        assert_eq!(TtsRuntimeRegistry::family_budget("ming3"), Some(7_000_000_000));
        #[cfg(not(any(feature = "voxcpm", feature = "ming3")))]
        {
            assert_eq!(TtsRuntimeRegistry::family_budget("voxcpm2"), None);
            assert_eq!(TtsRuntimeRegistry::family_budget("ming3"), None);
        }
        // 不认识的家族 ⇒ None（不判 ≠ 判成装得下）。
        assert_eq!(TtsRuntimeRegistry::family_budget("no-such-tts"), None);
    }

    /// ⚠️⚠️ **TTS 账本必须用探测值**（2026-12-05 真机收口）—— 㦳 那刀把
    /// Android 余量系数写进了 `ResourceTracker::detect` 并配了判据，但只有
    /// LLM 注册表接了它 ⇒ ⇒ TTS 这一格的账本一直是 `default()` 的 16 GB
    /// 兜底常数 ⇒ ⇒ 手机上 voxcpm2（10 GB）在 8 GB 机型照样过账 ⇒ ⇒ 真加载
    /// 时把进程压死（「声音没有正常播放」的真身）。本判据钉住：**注册表的
    /// 账本与探测同源**（退回 `default()` ⇒ 本判据红）。
    #[test]
    fn test_registry_ledger_uses_detected_totals_not_the_fallback_constant() {
        let registry = TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default()));
        assert_eq!(
            registry.available_cpu_bytes(),
            crate::config::ResourceTracker::detect().available_cpu_bytes(),
            "TTS 账本必须与探测同一把尺（16 GB 兜底常数不许回来）"
        );
    }

    /// ⚠️⚠️ **语种路由**（2026-12-08）—— 「英文文本不许被喂进纯中文族」。
    ///
    /// ⚠️ **这一族是承重的**：把「路由会挑纯中文族」写成真 ⇒ ⇒ 英文文本
    /// 就会落进中文族 ⇒ ⇒ **胡话** ⇒ ⇒ 而端点回 200 ＋ 非空音频 ⇒ ⇒
    /// **失败长得像成功**。
    ///
    /// ⚠️ **纯逻辑**（不加载权重）⇒ ⇒ 判据不需要真模型。
    #[cfg(feature = "sherpa")]
    #[test]
    fn the_language_router_never_picks_a_pure_chinese_family_for_english() {
        use crate::tts::language::TextLanguage;

        let registry = TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default()));
        registry
            .register(
                "vits-zh-aishell3".into(),
                TtsImpl::Sherpa,
                DeviceSelection::Cpu,
                1024,
            )
            .unwrap();
        registry
            .register(
                "vits-melo-tts-zh_en".into(),
                TtsImpl::Sherpa,
                DeviceSelection::Cpu,
                1024,
            )
            .unwrap();

        let picked = registry
            .select_model_for_language(None, TextLanguage::English)
            .expect("英文 ⇒ ⇒ 挑得到一枚会说英文的族");
        assert_eq!(
            picked, "vits-melo-tts-zh_en",
            "英文文本不许落到纯中文族（那正是「胡话」那一族）"
        );
    }

    /// ⚠️ **中文那档的老行为不变** —— 不点名且**旧默认腿**（第一个注册的）
    /// 会这一种语种 ⇒ ⇒ 就用它（不许因为这一刀把默认腿换掉）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn the_legacy_default_leg_still_serves_chinese() {
        use crate::tts::language::TextLanguage;

        let registry = TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default()));
        registry
            .register(
                "vits-zh-aishell3".into(),
                TtsImpl::Sherpa,
                DeviceSelection::Cpu,
                1024,
            )
            .unwrap();
        registry
            .register(
                "vits-melo-tts-zh_en".into(),
                TtsImpl::Sherpa,
                DeviceSelection::Cpu,
                1024,
            )
            .unwrap();

        let picked = registry
            .select_model_for_language(None, TextLanguage::Chinese)
            .expect("中文 ⇒ ⇒ 挑得到");
        assert_eq!(
            picked, "vits-zh-aishell3",
            "中文那档的老行为不变（默认腿仍是第一个注册的那枚）"
        );
    }

    /// ⚠️ **显式点名纯中文族 ＋ 英文 ⇒ ⇒ 响亮拒绝**（不许静默换族 ⇒ ⇒
    /// 不许硬合成胡话 ⇒ ⇒ 错误文案要说清该换哪一族）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn an_explicit_pure_chinese_family_refuses_english_loudly() {
        use crate::tts::language::TextLanguage;

        let registry = TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default()));
        registry
            .register(
                "vits-zh-aishell3".into(),
                TtsImpl::Sherpa,
                DeviceSelection::Cpu,
                1024,
            )
            .unwrap();

        let err = registry
            .select_model_for_language(Some("vits-zh-aishell3"), TextLanguage::English)
            .expect_err("纯中文族 ＋ 英文 ⇒ ⇒ 必须拒绝");
        assert!(
            err.message.contains("cannot speak"),
            "要说清是语种不支持：{}",
            err.message
        );
        assert!(
            err.message.contains("vits-melo-tts-zh_en"),
            "要说清该换哪一族：{}",
            err.message
        );
        assert_eq!(
            err.error_type, "invalid_request_error",
            "语种不匹配是请求方的问题 ⇒ ⇒ 那一格必须映射成 400"
        );
    }

    /// ⚠️ **盘上只有纯中文族 ＋ 英文文本 ⇒ ⇒ 响亮拒绝**（说清该装哪一族）
    /// —— 不许「挑不到就随便挑一个」。
    #[cfg(feature = "sherpa")]
    #[test]
    fn a_registry_with_only_a_chinese_family_refuses_english() {
        use crate::tts::language::TextLanguage;

        let registry = TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default()));
        registry
            .register(
                "vits-zh-aishell3".into(),
                TtsImpl::Sherpa,
                DeviceSelection::Cpu,
                1024,
            )
            .unwrap();

        let err = registry
            .select_model_for_language(None, TextLanguage::English)
            .expect_err("只有纯中文族 ⇒ ⇒ 英文必须被拒");
        assert!(
            err.message.contains("vits-melo-tts-zh_en"),
            "要说清该装哪一族：{}",
            err.message
        );
    }

    /// ⚠️ **一个模型都没注册 ⇒ ⇒ 说清「没装」**（不是「不会说这一种」）
    /// —— 不许让「没装」被读成「这一族不会说」。
    #[test]
    fn an_empty_registry_says_not_registered_not_a_language_problem() {
        use crate::tts::language::TextLanguage;

        let registry = TtsRuntimeRegistry::new(Arc::new(NeuronConfig::default()));
        let err = registry
            .select_model_for_language(None, TextLanguage::English)
            .expect_err("没有模型 ⇒ ⇒ 必须报错");
        assert!(
            err.message.contains("NoRegisteredModel"),
            "要说清是没装模型：{}",
            err.message
        );
    }
}
