//! **ASR 语种护栏** —— **承载级**判据（跨模块的那一跳）。
//!
//! ## 这一族钉什么（2026-12-10 刀）
//!
//! ❶ **拒绝理由只有一处** —— 注册表报出来的那句「它不会听这一种」必须与
//!    `ensure_family_supports_language` **逐字相同** ⇒ ⇒ 两份文案不许漂
//!    （此前注册表**自己抄了一份**⇒ ⇒ 护栏改了它不跟）。
//!
//! ❷ **路由面真的用了那张能力表** —— 只英的 `whisper-*.en` 注册着时，
//!    中文请求**不许**选中它 ⇒ ⇒ 英文-only 模型不许吃中文音频
//!    （官方卡 `language: [en]` ⇒ ⇒ 此前护栏放行 ⇒ ⇒ 出胡话）。
//!
//! ❸ **Cohere 运行时引用的是同一份 14 语**（不许两处各写一份）。
//!
//! ❹ **「没给语种提示」＋ 单语族 ⇒ ⇒ 推理前拒绝**（2026-12-10 第三刀）——
//!    用户逐字裁决：那一格此前**结构上关不掉**（只英那一版的检测头**只可能**
//!    吐 `<|en|>` ⇒ ⇒ 引擎**自信地错** ⇒ ⇒ 出胡话 ＋ HTTP **200**）⇒ ⇒
//!    现在是**产品级裁决**：**单语族必须由客户端声明语种** ⇒ ⇒ **推理前**
//!    拒绝 ⇒ ⇒ 不烧权重。
//!
//! ⚠ 这一族是**承载级**：`src/asr/language.rs` 里的单测钉的是「能力表本身」
//! ⇒ ⇒ 而这里钉的是「**路由面与护栏真的吃的是那一份**」。

#![cfg(feature = "candle")]

use std::sync::Arc;

use neuron_lib as neuron;
use neuron::asr::language::{ensure_family_supports_language, TextLanguage};
use neuron::asr::{AsrImpl, AsrRuntimeRegistry};
use neuron::config::{DeviceSelection, NeuronConfig};

/// ⚠ **Arc** —— §lazy_default_runtime§ 的接收者是 §&Arc<Self>§（不是
/// §&Self§）⇒ ⇒ 这条 helper 返 Arc ⇒ ⇒ 兜底腿那一格才拿得到它。
fn registry_with(models: &[&str]) -> Arc<AsrRuntimeRegistry> {
    let config = Arc::new(NeuronConfig::new());
    let registry = Arc::new(AsrRuntimeRegistry::new(config));
    for id in models {
        registry
            .register(
                (*id).to_string(),
                AsrImpl::Candle,
                DeviceSelection::Cpu,
                1_000_000,
            )
            .expect("register an ASR engine");
    }
    registry
}

/// ⚠⚠ **拒绝理由只有一处**（承重）—— 注册表与护栏**逐字同源**。
#[test]
fn the_registry_rejection_is_the_guards_rejection_verbatim() {
    let registry = registry_with(&["whisper-tiny.en"]);
    let err = registry
        .select_model_for_language(Some("whisper-tiny.en"), TextLanguage::Chinese)
        .expect_err("只英的模型不许接中文音频");
    let guard = ensure_family_supports_language("whisper-tiny.en", TextLanguage::Chinese)
        .expect_err("护栏也要拒");
    assert_eq!(
        err.message, guard,
        "注册表与护栏的拒绝理由必须逐字相同（不许两处各写一份）"
    );
    assert!(err.message.contains("cannot understand"), "{}", err.message);
    assert!(err.message.contains("英文"), "{}", err.message);
}

/// ⚠⚠ **只英的模型不许被路由面选去吃中文**（承重）。
#[test]
fn an_english_only_model_is_not_picked_for_chinese_audio() {
    let registry = registry_with(&["whisper-tiny.en", "sensevoice-small"]);
    // ⚠ **旧默认腿**（第一个注册的 `whisper-tiny.en`）**不会**中文
    // ⇒ ⇒ 路由面必须退到**同语种**的那一枚 ⇒ ⇒ 不许选中它。
    let picked = registry
        .select_model_for_language(None, TextLanguage::Chinese)
        .expect("中文音频必须有一枚能接的引擎");
    assert_eq!(
        picked, "sensevoice-small",
        "英文-only 的模型不许吃中文音频"
    );
}

/// ⚠ **英文音频照旧走那一枚**（不许因为护栏变严就把英文也拒了）。
#[test]
fn an_english_only_model_is_still_picked_for_english_audio() {
    let registry = registry_with(&["whisper-tiny.en"]);
    let picked = registry
        .select_model_for_language(None, TextLanguage::English)
        .expect("英文音频有那一枚能接");
    assert_eq!(picked, "whisper-tiny.en");
}

/// ⚠⚠⚠ **兜底那条腿（不点名 model）也必须过护栏**（承重）。
///
/// ⚠ **为什么这一格承重**：此前**只有**「显式点名」那条腿过能力表 ⇒ ⇒
/// 而「不点名」那条腿走**兜底 runtime** ⇒ ⇒ **压根不看能力表** ⇒ ⇒ 一枚
/// **只英**的引擎被喂中文音频 ⇒ ⇒ **胡话** ＋ HTTP **200**（失败长得像
/// 成功）⇒ ⇒ 这一格红了 ⇒ ⇒ 那一格就会回到「转出胡话」。
#[tokio::test]
async fn the_fallback_leg_refuses_a_language_its_engine_cannot_do() {
    let registry = registry_with(&["whisper-tiny.en"]);
    let shortcut = registry.lazy_default_runtime();
    let err = match shortcut.transcribe(&[], Some("zh")).await {
        Ok(_) => panic!("兜底腿不许拿只英的引擎转中文音频"),
        Err(e) => e,
    };
    assert!(
        err.message.contains("cannot understand"),
        "兜底腿必须响亮拒绝（不是转出胡话）：{}",
        err.message
    );
    assert!(err.message.contains("英文"), "要说清它只会什么：{}", err.message);
}

/// ⚠⚠⚠ **「没给语种提示」＋ 单语族 ⇒ ⇒ 推理前拒绝**（2026-12-10 第三刀）。
///
/// ⚠ **为什么这一格承重**：此前这一格**结构上关不掉**（只英那一版的语种
/// 检测头**只可能**吐 `<|en|>` ⇒ ⇒ 引擎**自信地错**）⇒ ⇒ 转出来的是
/// **胡话** ＋ HTTP **200**（**失败长得像成功**）⇒ ⇒ 现在是**产品级裁决**
/// （用户逐字）：**单语族必须由客户端声明语种** ⇒ ⇒ **推理前**拒绝。
///
/// ⚠ **不许把 bug 当契约钉住** —— 上一刀那条「没提示 ⇒ 放行」的断言钉的
/// 正是**胡话那一格** ⇒ ⇒ 用户裁决把它推翻了 ⇒ ⇒ 这一条**改写**（不是
/// 删掉 ⇒ ⇒ 判据不许凭空少一条）。
#[tokio::test]
async fn the_fallback_leg_refuses_an_unspecified_language_for_a_single_language_engine() {
    let registry = registry_with(&["whisper-tiny.en"]);
    let shortcut = registry.lazy_default_runtime();
    let err = match shortcut.transcribe(&[], None).await {
        Ok(_) => panic!("单语族不许接一个没声明语种的请求"),
        Err(e) => e,
    };
    // ⚠ **拒绝的理由必须是「不会听」那一族**，而且**说清请递什么**。
    assert!(
        err.message.contains("only understands"),
        "必须是护栏的拒绝（不是「加载不了」）：{}",
        err.message
    );
    assert!(
        err.message.contains("language=en"),
        "要说清请递什么：{}",
        err.message
    );
    // ⚠ **推理前** ⇒ ⇒ 失败的理由里**不许**出现「加载／权重」那一族
    // ⇒ ⇒ 不许烧那 60~95 秒的权重与解码。
    assert!(
        !err.message.contains("load") && !err.message.contains("weight"),
        "推理前拒绝 ⇒ ⇒ 不许碰权重：{}",
        err.message
    );
}

/// ⚠⚠ **路由面不许把单语族选去接「没声明语种」的请求**（承重）。
#[test]
fn the_routing_never_picks_a_single_language_model_for_an_unspecified_language() {
    let registry = registry_with(&["whisper-tiny.en", "sensevoice-small"]);
    // ⚠ **没声明语种** ⇒ ⇒ 单语族不许接 ⇒ ⇒ 路由面必须退到**多语族**。
    let picked = registry
        .select_model_for_language(None, TextLanguage::Unknown)
        .expect("多语族能接没声明语种的请求");
    assert_eq!(
        picked, "sensevoice-small",
        "单语族不许吃一个没声明语种的请求"
    );
    // ⚠ **盘上只有单语族** ⇒ ⇒ 响亮拒绝（并说清怎么改）。
    let solo = registry_with(&["whisper-tiny.en"]);
    let err = solo
        .select_model_for_language(None, TextLanguage::Unknown)
        .expect_err("只有单语族时 ⇒ ⇒ 不许接没声明语种的请求");
    assert!(err.message.contains("only understands"), "{}", err.message);
    assert!(err.message.contains("language=en"), "{}", err.message);
}

/// ⚠⚠ **显式点名那一枚单语族 ＋ 没声明语种 ⇒ ⇒ 拒绝**（承重）。
#[test]
fn the_explicit_leg_refuses_an_unspecified_language_for_a_single_language_model() {
    let registry = registry_with(&["whisper-tiny.en"]);
    let err = registry
        .select_model_for_language(Some("whisper-tiny.en"), TextLanguage::Unknown)
        .expect_err("显式点名 ＋ 没声明语种 ⇒ ⇒ 拒绝");
    assert!(err.message.contains("only understands"), "{}", err.message);
    assert!(err.message.contains("language=en"), "{}", err.message);
    // ⚠ **声明了它会的那一种 ⇒ ⇒ 照旧放行**（不许把英文也拒了）。
    assert_eq!(
        registry
            .select_model_for_language(Some("whisper-tiny.en"), TextLanguage::English)
            .expect("英文照旧放行"),
        "whisper-tiny.en"
    );
}

/// ⚠ **多语族没声明语种 ⇒ ⇒ 照旧放行**（不许误拒）。
#[tokio::test]
async fn the_fallback_leg_still_lets_an_unspecified_language_through_for_a_multilingual_engine() {
    let registry = registry_with(&["sensevoice-small"]);
    let shortcut = registry.lazy_default_runtime();
    let err = match shortcut.transcribe(&[], None).await {
        Ok(_) => panic!("这一格不该成功（权重不在盘上）"),
        Err(e) => e,
    };
    // ⚠ **失败的理由必须是「加载不了」，不是「不会听」** ⇒ ⇒ 护栏没有误拒。
    assert!(
        !err.message.contains("only understands"),
        "多语族没给语种提示 ⇒ ⇒ 不许因语种拒：{}",
        err.message
    );
}

/// ⚠⚠ **兜底那一枚是单语族、但盘上有多语族 ⇒ ⇒ 换它**（不许误拒）。
#[tokio::test]
async fn the_fallback_leg_switches_to_a_multilingual_engine_for_an_unspecified_language() {
    let registry = registry_with(&["whisper-tiny.en", "sensevoice-small"]);
    let shortcut = registry.lazy_default_runtime();
    let err = match shortcut.transcribe(&[], None).await {
        Ok(_) => panic!("这一格不该成功（权重不在盘上）"),
        Err(e) => e,
    };
    // ⚠ **不许是语种拒绝**（那就是误拒）⇒ ⇒ 失败的理由是**换过去那枚**的
    // 「加载不了」⇒ ⇒ 报错里出现的是**多语族**的 model id。
    assert!(
        !err.message.contains("only understands"),
        "有多语族能接 ⇒ ⇒ 不许因语种拒：{}",
        err.message
    );
    assert!(
        err.message.contains("sensevoice-small"),
        "兜底那一枚是单语族 ⇒ ⇒ 应当换多语族那一枚：{}",
        err.message
    );
}

/// ⚠⚠ **Cohere 运行时引用的是同一份 14 语**（不许两处各写一份）。
#[test]
fn the_cohere_runtime_shares_the_one_official_language_list() {
    use neuron::asr::cohere_asr_v2::LANGUAGES;
    use neuron::asr::language::COHERE_TRANSCRIBE_2_TAGS;
    assert_eq!(
        LANGUAGES, COHERE_TRANSCRIBE_2_TAGS,
        "Cohere 运行时那份 14 语必须就是能力表里那一份"
    );
}
