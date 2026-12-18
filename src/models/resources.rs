//! **实测资源档**（磁盘／内存／显存）—— 可得面接口里那几个数字的**唯一来源**。
//!
//! ## 为什么要有这一层（2026-12-17「neuron 成为模型目录与下载的唯一来源」那一刀）
//!
//! 用户要的是「**所有模型的推荐磁盘/内存/显存开销**」⇒ ⇒ 而这三个数字**只有
//! 一类来源是真的**：**同类真机实测**。模型卡的标称值、参数量的经验估算、
//! 纸面数字都**不许**进接口 ⇒ ⇒ 所以这一层**不是**一张「估出来的表」，
//! 而是**一份带出处的实测记录表**。
//!
//! ## 三条纪律（闸脚本逐条判）
//!
//! ❶ **没有出处 ⇒ 没有数字** —— `measurement` 为空 ⇒ 三个数**必须**全空。
//!    ⇒ ⇒ 消费方看到 `null` 就知道「这一格没测」，**不会**把它读成 0。
//! ❷ **有出处 ⇒ 磁盘与内存必填** —— 磁盘（落盘体积）与内存（加载后常驻
//!    峰值）在任何一次真机跑动里**都测得到** ⇒ ⇒ 缺一个就是**记录写漏了**。
//! ❸ **显存只在 GPU 档出现** —— CPU 档的跑动**根本没有显存分配** ⇒ ⇒
//!    那一格是 `null`（不是 0）⇒ ⇒ 闸据此判「这一档没有显存读数」，
//!    而不是「这一档显存占用为 0」。
//!
//! ## 档位（tier）
//!
//! 同一枚模型在**不同档位**上数字不同（桌面 PC 的显存峰值与手机 arm64 的
//! 不是一个量级）⇒ ⇒ 每一组数字都带一个 `tier` ⇒ ⇒ 客户端按自己的档位
//! 取那一组 ⇒ ⇒ 取不到就是「这一档没测」⇒ ⇒ 客户端**不许**拿别的档位的
//! 数字顶。
//!
//! ## 补测怎么做
//!
//! `scripts/measure-model-resources.ps1` 是**同一套口径**的测量脚本
//! （落盘体积 → 加载 → 采进程常驻峰值 → 采显存占用）⇒ ⇒ 在别的真机上跑
//! 同一份脚本 ⇒ ⇒ 产出的记录可以直接进这份表 ⇒ ⇒ 「手机 arm64 档」不是
//! 一句「以后再说」，而是**一条已铺好的路**。

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// 档位清单 —— 本仓知道的两类真机档。
///
/// ⚠️ **为什么只有两档** —— 数字必须来自**同类真机**⇒ ⇒ 「同类」的第一层
/// 划分就是「桌面 PC」与「手机」⇒ ⇒ 再细分（内存档／GPU 型号）写进
/// `Measurement` 里，不另开档位（档位太多 ⇒ ⇒ 接口读起来像日志）。
pub const KNOWN_TIERS: &[&str] = &["desktop-windows-x64", "android-arm64"];

/// **一次实测的出处** —— 三个数字的**共同**来源记录。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    /// `desktop-pc` / `phone` —— 「同类真机」的类。
    pub device_class: String,
    /// 机器的逐字描述（CPU／内存／显卡）。
    pub device: String,
    /// 操作系统逐字版本。
    pub os: String,
    /// 内存规格。
    pub ram: String,
    /// 显存规格（CPU 档也照写，因为「这一档本来就没有显存」是事实）。
    pub vram: String,
    /// 服务这条模型的后端实现（`candle` / `sherpa` / `llamacpp` / …）。
    pub engine_impl: String,
    /// 量化档（`bf16` / `Q4_K_M` / `int8` …）。
    pub quantization: String,
    /// `cpu` / `gpu` —— **这一档跑动有没有碰显存**。
    pub accel: String,
    /// 实测日期（`YYYY-MM-DD`）。
    pub measured_at: String,
    /// 跑动时长（秒）—— 加载＋一次推理的墙钟。
    pub duration_s: Option<f64>,
    /// 出处的**逐字**位置（文档锚点）—— 原始读数在那里。
    pub source: String,
}

impl Measurement {
    /// 这一档跑动有没有碰显存。
    pub fn is_gpu(&self) -> bool {
        self.accel.eq_ignore_ascii_case("gpu")
    }
}

/// 一组实测数字 —— **一个模型 × 一个档位 × 一个后端 × 一个量化档**。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResourceProfile {
    /// 模型 id（与 `SupportedModel::id()` 同口径，不带引擎前缀）。
    pub model_id: String,
    /// 档位（见 `KNOWN_TIERS`）。
    pub tier: String,
    /// 后端实现。
    pub backend: String,
    /// 量化档（`None` = 这一族没有量化概念，例如 safetensors 原档）。
    pub quantization: Option<String>,
    /// **推荐磁盘占用**（字节）—— 模型落盘后的目录体积。
    pub disk_bytes: Option<u64>,
    /// **推荐内存峰值**（字节）—— 加载后常驻内存峰值。
    pub memory_peak_bytes: Option<u64>,
    /// **推荐显存峰值**（字节）—— GPU 档才有；CPU 档是 `None`。
    pub vram_peak_bytes: Option<u64>,
    /// 出处 —— **没有它，上面的数字一个都不许有**。
    pub measurement: Option<Measurement>,
}

impl ResourceProfile {
    /// 这一组数字是否**带出处**（消费方据此判断「可不可信」）。
    pub fn is_measured(&self) -> bool {
        self.measurement.is_some()
    }

    /// 三条纪律的**代码级**判据（闸脚本逐条复刻这一份口径）。
    ///
    /// ⚠️ **返回 `Err` 的第一句就是闸的判红理由** ⇒ ⇒ 改这一处 ⇒ ⇒ 闸与
    /// 实现**不可能分叉**。
    pub fn check_invariants(&self) -> Result<(), String> {
        match &self.measurement {
            None => {
                if self.disk_bytes.is_some()
                    || self.memory_peak_bytes.is_some()
                    || self.vram_peak_bytes.is_some()
                {
                    return Err(format!(
                        "{}/{}: 数字没有出处（measurement 为空）⇒ ⇒ 不许带任何数字",
                        self.model_id, self.tier
                    ));
                }
                Ok(())
            }
            Some(m) => {
                if self.disk_bytes.is_none() {
                    return Err(format!(
                        "{}/{}: 有出处却没有磁盘字节数 ⇒ ⇒ 记录写漏了",
                        self.model_id, self.tier
                    ));
                }
                if self.memory_peak_bytes.is_none() {
                    return Err(format!(
                        "{}/{}: 有出处却没有内存峰值 ⇒ ⇒ 记录写漏了",
                        self.model_id, self.tier
                    ));
                }
                if m.is_gpu() {
                    if self.vram_peak_bytes.is_none() {
                        return Err(format!(
                            "{}/{}: GPU 档却没有显存峰值 ⇒ ⇒ 记录写漏了",
                            self.model_id, self.tier
                        ));
                    }
                } else if self.vram_peak_bytes.is_some() {
                    return Err(format!(
                        "{}/{}: CPU 档不该有显存峰值（这一档根本没有显存分配）⇒ ⇒ 那一格必须是 null",
                        self.model_id, self.tier
                    ));
                }
                // 0 字节的磁盘/内存是**不可能**的 ⇒ ⇒ 0 只能当「没测」写，
                // 不许当「占用为零」。
                if self.disk_bytes == Some(0) {
                    return Err(format!(
                        "{}/{}: 磁盘字节数为 0 ⇒ ⇒ 那是「没测」",
                        self.model_id, self.tier
                    ));
                }
                if self.memory_peak_bytes == Some(0) {
                    return Err(format!(
                        "{}/{}: 内存峰值为 0 ⇒ ⇒ 那是「没测」",
                        self.model_id, self.tier
                    ));
                }
                Ok(())
            }
        }
    }
}

/// 整张表 —— 从仓内那份**版本化的 JSON** 读进来。
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProfileFile {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    generated_at: String,
    #[serde(default)]
    profiles: Vec<ResourceProfile>,
}

/// 仓内那份实测记录表（**进 git** ⇒ ⇒ 出处与数字一起被版本控制）。
const PROFILES_JSON: &str = include_str!("../../models/resources/resource-profiles.json");

static PROFILES: OnceLock<ProfileFile> = OnceLock::new();

/// 读那份表（**只读一次**）。
fn file() -> &'static ProfileFile {
    PROFILES.get_or_init(|| {
        serde_json::from_str(PROFILES_JSON)
            .unwrap_or_else(|e| panic!("models/resources/resource-profiles.json 解析失败: {e}"))
    })
}

/// **某一枚模型的全部实测档**（跨档位／后端／量化）。
pub fn profiles_for(model_id: &str) -> Vec<&'static ResourceProfile> {
    file()
        .profiles
        .iter()
        .filter(|p| p.model_id == model_id)
        .collect()
}

/// **整张表**（闸与「哪些条目一条都没测过」那一条用）。
pub fn all_profiles() -> &'static [ResourceProfile] {
    &file().profiles
}

/// 这份表的 schema 版本（接口面与闸都读它 ⇒ ⇒ 不许各写一份）。
pub fn schema() -> &'static str {
    &file().schema
}

/// 这份表的生成时间（接口面报出来 ⇒ ⇒ 客户端知道这批数字有多旧）。
pub fn generated_at() -> &'static str {
    &file().generated_at
}

/// **这一枚模型在哪些档位上有实测**。
pub fn measured_tiers(model_id: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for p in all_profiles() {
        if p.model_id == model_id && p.is_measured() && !out.contains(&p.tier.as_str()) {
            out.push(p.tier.as_str());
        }
    }
    out
}

/// **哪些已知档位对这一枚模型还没测** —— 客户端据此知道「这一档的数字缺」。
pub fn unmeasured_tiers(model_id: &str) -> Vec<&'static str> {
    let measured = measured_tiers(model_id);
    KNOWN_TIERS
        .iter()
        .copied()
        .filter(|t| !measured.contains(t))
        .collect()
}

/// **这一枚模型的实测推荐磁盘占用**（字节）＋ **它的出处**。
///
/// ⚠️ **优先取本机档位** —— 同一枚模型在桌面与手机上的落盘体积可能不同
/// ⇒ ⇒ ⇒ 取不到本机档 ⇒ ⇒ 退到「任一有实测的档」⇒ ⇒ ⇒ **但出处跟着换**
/// ⇒ ⇒ ⇒ 不许拿别处的数字而不说。
pub fn recommended_disk_bytes(model_id: &str) -> (Option<u64>, Option<String>) {
    let tier = super::contract::tier_for_platform();
    let mut fallback: Option<&ResourceProfile> = None;
    for p in all_profiles() {
        if p.model_id != model_id || !p.is_measured() {
            continue;
        }
        if p.tier == tier {
            let src = p.measurement.as_ref().map(|m| m.source.clone());
            return (p.disk_bytes, src);
        }
        if fallback.is_none() {
            fallback = Some(p);
        }
    }
    match fallback {
        Some(p) => (
            p.disk_bytes,
            p.measurement.as_ref().map(|m| m.source.clone()),
        ),
        None => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **判据钉的是「仓内那份表本身合法」** —— 闸脚本判的是**同一份
    /// JSON**，两条判据读的是**同一个文件** ⇒ ⇒ 不可能一个绿一个红。
    #[test]
    fn every_committed_profile_satisfies_the_three_disciplines() {
        for p in all_profiles() {
            p.check_invariants()
                .unwrap_or_else(|e| panic!("仓内那份表有一条不合纪律: {e}"));
        }
    }

    /// ⚠️ **表不许是空的** —— 一条实测都没有 ⇒ ⇒ 那这一层就是空壳
    /// ⇒ ⇒ 闸会判红（表格存在但没数据 ⇒ 等于没做）。
    #[test]
    fn the_table_is_not_empty() {
        assert!(
            !all_profiles().is_empty(),
            "实测记录表是空的 ⇒ ⇒ 这一层等于没做"
        );
    }

    /// ⚠️ **档位只能是已知的两档** —— 冒出一档「desktop-linux-x86」却不
    /// 在 `KNOWN_TIERS` 里 ⇒ ⇒ 客户端**取不到**那一档（它只认已知档）
    /// ⇒ ⇒ 数字白录。
    #[test]
    fn every_profile_uses_a_known_tier() {
        for p in all_profiles() {
            assert!(
                KNOWN_TIERS.contains(&p.tier.as_str()),
                "{}: 档位 `{}` 不在 KNOWN_TIERS 里 ⇒ ⇒ 客户端取不到",
                p.model_id,
                p.tier
            );
        }
    }

    /// ⚠️ **同一个「模型×档位×后端×量化×加速档」不许有两组数字** ——
    /// 两组 ⇒ ⇒ 客户端不知道该取哪一组 ⇒ ⇒ 取「第一条」就是「随便挑一条」。
    ///
    /// ⚠️ **为什么键里带 accel**（2026-12-17 实测后补）—— **同一台机器上
    /// CPU 跑与 GPU 跑是两组不同的数字**（磁盘一样，内存/显存差一个量级）
    /// ⇒ ⇒ 而它们**档位相同**（都是 desktop-windows-x64）⇒ ⇒ 不带
    /// accel 的话，同一档位就会出现两组数字 ⇒ ⇒ 客户端按「档位」取值时
    /// 不知道取哪一组 ⇒ ⇒ ⇒ 键必须带 accel（客户端按「档位＋用不用
    /// 加速卡」取值）。
    #[test]
    fn one_model_tier_backend_quantization_and_accel_has_at_most_one_profile() {
        let mut seen: Vec<(String, String, String, String, String)> = Vec::new();
        for p in all_profiles() {
            let key = (
                p.model_id.clone(),
                p.tier.clone(),
                p.backend.clone(),
                p.quantization.clone().unwrap_or_default(),
                p.measurement
                    .as_ref()
                    .map(|m| m.accel.clone())
                    .unwrap_or_default(),
            );
            assert!(
                !seen.contains(&key),
                "重复的实测档 {key:?} ⇒ ⇒ 客户端不知道取哪一组"
            );
            seen.push(key);
        }
    }

    /// ⚠️ **「没测」的那一格必须是 `null`，不许是 0** —— 这是消费方读法
    /// 的承重点 ⇒ ⇒ 钉在类型层。
    #[test]
    fn an_unmeasured_profile_carries_no_number_at_all() {
        let p = ResourceProfile {
            model_id: "x".into(),
            tier: "android-arm64".into(),
            backend: "candle".into(),
            quantization: None,
            disk_bytes: None,
            memory_peak_bytes: None,
            vram_peak_bytes: None,
            measurement: None,
        };
        assert!(p.check_invariants().is_ok());
        assert!(!p.is_measured());
    }

    /// ⚠️ **GPU 档必须带显存读数** —— 缺了就红（纪律 ❸）。
    #[test]
    fn a_gpu_measurement_without_a_vram_number_is_rejected() {
        let p = ResourceProfile {
            model_id: "x".into(),
            tier: "desktop-windows-x64".into(),
            backend: "candle".into(),
            quantization: Some("bf16".into()),
            disk_bytes: Some(100),
            memory_peak_bytes: Some(200),
            vram_peak_bytes: None,
            measurement: Some(Measurement {
                device_class: "desktop-pc".into(),
                device: "d".into(),
                os: "o".into(),
                ram: "r".into(),
                vram: "v".into(),
                engine_impl: "candle".into(),
                quantization: "bf16".into(),
                accel: "gpu".into(),
                measured_at: "2026-12-17".into(),
                duration_s: Some(1.0),
                source: "s".into(),
            }),
        };
        assert!(p.check_invariants().is_err());
    }

    /// ⚠️ **CPU 档带显存数字 ⇒ ⇒ 红** —— 那是「假装测过」。
    #[test]
    fn a_cpu_measurement_with_a_vram_number_is_rejected() {
        let p = ResourceProfile {
            model_id: "x".into(),
            tier: "desktop-windows-x64".into(),
            backend: "candle".into(),
            quantization: Some("bf16".into()),
            disk_bytes: Some(100),
            memory_peak_bytes: Some(200),
            vram_peak_bytes: Some(0),
            measurement: Some(Measurement {
                device_class: "desktop-pc".into(),
                device: "d".into(),
                os: "o".into(),
                ram: "r".into(),
                vram: "v".into(),
                engine_impl: "candle".into(),
                quantization: "bf16".into(),
                accel: "cpu".into(),
                measured_at: "2026-12-17".into(),
                duration_s: Some(1.0),
                source: "s".into(),
            }),
        };
        assert!(p.check_invariants().is_err());
    }
}
