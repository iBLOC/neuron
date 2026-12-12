//! **自动选优** —— 把「实测读数」与「已落盘的加速工具匹配结果」汇成一条提示，
//! 交给策略层（[`super::resolve_strategy_with`]）。
//!
//! # 优先级（**实测 > 落盘配置 > 启发式**）
//!
//! 1. **实测读数**（[`crate::bench::selection`] 的 bench.json）—— 这一枚模型 ×
//!    某条腿真的量过 ⇒ ⇒ 那条腿最快 ⇒ ⇒ 用它（**但要这一枚模型读得了那条腿**）。
//! 2. **已落盘的加速工具匹配**（accel.json）—— 模式匹配探到了、而且**这个 build**
//!    编了对应的腿 ⇒ ⇒ 用那一档设备。
//! 3. 都没有 ⇒ ⇒ 回落启发式（按权重格式挑引擎、按探测到的设备挑档位）。
//!
//! ⚠ **用户显式指定的那一格永远压过这一层** —— 「自动」＝「用户没说话」，
//! 不是「可以不听用户的」（与 [`super::StrategyRequest`] 同一条纪律）。
//!
//! ⚠ **实测优先，但不许越权** —— 实测说「mnn × vulkan 最快」时，只有**这个 build**
//! 真编进了那条腿才采用 ⇒ ⇒ 否则回落并说真话（「机器有 ≠ build 能用」的引擎侧对应物）。

use crate::config::DeviceSelection;
use crate::llm::LlmImpl;

use super::{MnnDevice, ModelFacts, WeightFormat};

/// 自动匹配出来的**一条腿**（引擎 ＋ 设备档 ＋ 理由）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoHint {
    /// 引擎腿（`None` ＝ 不动引擎那一格）。
    pub engine: Option<LlmImpl>,
    /// 引擎那一格的**理由**（人话，进 `reasons`）。
    pub engine_reason: Option<String>,
    /// 设备档（`None` ＝ 不动设备那一格）。
    pub device: Option<DeviceSelection>,
    /// 设备那一格的**理由**（人话，进 `reasons`）。
    ///
    /// ⚠ **两格各有各的理由，不许合成一句** —— 引擎那一格说的是「**哪条腿**
    /// 最快」，设备那一格说的是「**哪一档设备**」⇒ ⇒ 合成一句 ⇒ ⇒ 两处各念
    /// 一遍 ⇒ ⇒ 读起来像说错了 ⇒ ⇒ 而且「（11.5 tok/s）」会被念两次。
    pub device_reason: Option<String>,
}

/// 这一枚模型**读得了**哪些引擎（与策略层的口径同源）。
///
/// ⚠ **只按权重格式判** —— 「架构覆盖」「feature 编没编」那些门槛由策略层
/// 自己判（[`super::resolve_engine_with`]）⇒ ⇒ 两边不许各说各的。
pub fn engines_for_format(format: WeightFormat) -> Vec<LlmImpl> {
    let mut out: Vec<LlmImpl> = Vec::new();
    match format {
        WeightFormat::Gguf => {
            #[cfg(feature = "llamacpp")]
            out.push(LlmImpl::LlamaCpp);
        }
        WeightFormat::Safetensors => {
            #[cfg(feature = "candle")]
            out.push(LlmImpl::Candle);
            #[cfg(feature = "mistralrs")]
            out.push(LlmImpl::MistralRs);
        }
        WeightFormat::Mnn => {
            // ⚠ **MNN 那条腿是 neuron 唯一承载 Vulkan 的腿** —— 它读的是
            // MNN 自己的布局（`config.json` ＋ `llm.mnn`）⇒ ⇒ 所以它这一档
            // **必须单列**，否则落盘的 Vulkan 加速档**落不到实处**。
            #[cfg(feature = "mnn")]
            out.push(LlmImpl::Mnn);
        }
        WeightFormat::Unknown => {}
    }
    out
}

/// 这一枚模型**读得了**这条腿吗（权重格式 ＋ 架构覆盖）。
///
/// ⚠ **两件事都要过** —— ① 权重格式对得上（[`engines_for_format`]，它按
/// **编译期 feature** 过滤 ⇒ ⇒ 「这个 build 没编那条腿」天然过不了）；
/// ② candle 腿还有一道**架构覆盖**的门槛（[`crate::accel::candle_supported_arch`]）
/// ⇒ ⇒ 提示不许越过它。
pub fn engine_readable(engine: LlmImpl, model: &ModelFacts) -> bool {
    if !engines_for_format(model.format).contains(&engine) {
        return false;
    }
    match engine {
        #[cfg(feature = "candle")]
        LlmImpl::Candle => crate::accel::candle_supported_arch(&model.arch),
        _ => true,
    }
}

/// 为这一枚模型算一条**自动提示**（读盘 ⇒ ⇒ 不是纯函数）。
///
/// ⚠ **读不到 ⇒ ⇒ `None`**（不是「猜一条」）⇒ ⇒ 策略层照旧走启发式。
pub fn auto_hint_for(model_id: &str, model: &ModelFacts) -> Option<AutoHint> {
    let allowed = engines_for_format(model.format);
    let allowed_names: Vec<&str> = allowed.iter().map(|e| e.as_str()).collect();

    // ---- 1. 实测读数 ----
    let index = crate::bench::selection::saved_index();
    if let crate::bench::selection::Selection::Measured {
        engine,
        device,
        tok_per_s,
        reason,
    } = crate::bench::selection::choose(&index, model_id, None)
    {
        // ⚠ **这一档在这个 build 里真的开得了吗** —— 实测读数**可能来自别的
        // 机器**（bench.json 是跟着「这台机器」走的，但文件可以被拷过来）⇒ ⇒
        // 别的机器量到的 `vulkan` 那一格，在**这个** build 里可能压根没有那条
        // 腿 ⇒ ⇒ 不许照抄 ⇒ ⇒ 这一格**不算数**（回落，不出声）。
        let dev = crate::accel::patterns::device_from_str(&device)
            .filter(|d| crate::accel::patterns::device_available(*d));
        let device_reason = dev.map(|d| {
            format!(
                "实测选出来的那一档：{}（同一份读数，{:.1} tok/s）",
                crate::accel::patterns::device_to_str(d),
                tok_per_s
            )
        });
        return Some(AutoHint {
            engine: Some(engine),
            // ⚠ **剥掉那句自带的前缀** —— `choose` 的理由是为了**单独**念的
            //   （它自带「引擎：」）⇒ ⇒ 而策略层那一格已经加了「引擎：」⇒ ⇒
            //   不剥 ⇒ ⇒ 读出来是「引擎：引擎：……」⇒ ⇒ 看着像说错了。
            engine_reason: Some(
                reason
                    .strip_prefix("引擎：")
                    .map(str::to_string)
                    .unwrap_or(reason),
            ),
            device: dev,
            device_reason,
        });
    }

    // ---- 2. 已落盘的加速工具匹配 ----
    let cfg = crate::accel::patterns::saved_config()?;
    let mut best: Option<(crate::accel::patterns::SavedBackend, DeviceSelection)> = None;
    for entry in &cfg.entries {
        if !allowed_names.contains(&entry.engine.as_str()) {
            continue;
        }
        let Some(pattern) = crate::accel::patterns::BackendPattern::parse(&entry.pattern) else {
            continue;
        };
        let Some(spec) = pattern.leg_spec() else {
            continue;
        };
        let Some(dev) = entry.device_selection() else {
            continue;
        };
        if dev != spec.device {
            continue;
        }
        // ⚠ **再验一次「这个 build 真有那条腿」** —— 落盘是**另一个时刻**
        // 写的 ⇒ ⇒ 那个时刻的 build 也许编了，也许没编 ⇒ ⇒ 漂了不算数
        // （`leg_spec()` 本身也按 feature 门控，但**两道**才够：配置不能
        // 带着「这个 build 编不出那条腿」的事实生效）。
        if !crate::accel::patterns::device_available(dev) {
            continue;
        }
        let better = match &best {
            None => true,
            Some((b, _)) => {
                pattern.priority()
                    < crate::accel::patterns::BackendPattern::parse(&b.pattern)
                        .map(|p| p.priority())
                        .unwrap_or(u8::MAX)
            }
        };
        if better {
            best = Some((entry.clone(), dev));
        }
    }
    let (entry, dev) = best?;
    Some(AutoHint {
        engine: None,
        engine_reason: None,
        device: Some(dev),
        device_reason: Some(format!(
            "加速工具：**已落盘的匹配结果**（{} × {}，证据：{}）⇒ ⇒ 走这一档",
            entry.pattern,
            entry.device,
            entry.evidence
        )),
    })
}

/// MNN 腿的加速档（从**已落盘的匹配结果**里还原；没有 ⇒ ⇒ `None`）。
///
/// ⚠ **这一格只认「这个 build 编了那条腿」的档** —— 落盘时编了、现在没编
/// ⇒ ⇒ 那份配置对现在这台 build **不算数**（配置漂了长得像配置）。
pub fn saved_mnn_tier() -> Option<MnnDevice> {
    let cfg = crate::accel::patterns::saved_config()?;
    let (entry, _) = crate::accel::patterns::resolve_saved(&cfg.entries, Some("mnn"))?;
    entry.tier()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_set_follows_the_weight_format() {
        let gguf = engines_for_format(WeightFormat::Gguf);
        #[cfg(feature = "llamacpp")]
        assert!(gguf.contains(&LlmImpl::LlamaCpp));
        #[cfg(not(feature = "llamacpp"))]
        assert!(gguf.is_empty());

        let st = engines_for_format(WeightFormat::Safetensors);
        #[cfg(feature = "candle")]
        assert!(st.contains(&LlmImpl::Candle));
        assert!(
            !engines_for_format(WeightFormat::Unknown).contains(&LlmImpl::Candle),
            "认不出来的权重格式不许许诺任何引擎"
        );
    }

    #[test]
    fn a_format_nobody_can_read_yields_no_engines() {
        // 负控：Unknown 格式（读不出来）⇒ ⇒ 一条腿都许诺不了 ⇒ ⇒
        // 策略层会照实说「认不出来」，不许在这里偷偷给一条。
        assert!(engines_for_format(WeightFormat::Unknown).is_empty());
    }
}
