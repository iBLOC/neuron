//! **TTS 的语种** —— 单一真相源。
//!
//! ## 为什么这一族要单开一个模块
//!
//! ⚠️⚠️ **2026-12-08 真机撞出来的真缺陷**：整条 TTS 链路上**没有语种这个字段**
//! —— Dart 的 `speak(text, lang)` 只把 `lang` 递给 Android 腿与外部腿，
//! 走端脑／neuron 那两条本地腿时 **`lang` 直接被丢掉**；neuron 的
//! `SpeechRequest` 与端脑的 `SynthesizeRequest` **都没有 language**；
//! sherpa 的 `synthesize(text, voice)` **也不接语种**。
//!
//! ⇒ ⇒ 后果：**英文文本被喂进纯中文 VITS**（`vits-zh-aishell3`／
//! `vits-zh-hf-fanchen-C` 都是纯中文族）⇒ ⇒ 合成出来的是**胡话**
//! ⇒ ⇒ 而端点回的是 **200 ＋ 非空音频** ⇒ ⇒ **失败长得像成功**。
//!
//! ## 这一族的三条纪律
//!
//! ❶ **语种是判据，不是猜测** —— 文本里的字符构成**可数**（CJK 汉字 vs
//! `ASCII 字母`）⇒ ⇒ 「这段文本是中文还是英文」是**从字节读出来的事实**，
//! 不是模型猜的 ⇒ ⇒ 不许让引擎自己猜。
//!
//! ❷ **能力表只有这一份** —— 每个 TTS 家族**能说哪几种语言**写在
//! [`family_languages`] 里 ⇒ ⇒ 路由面与拒绝面**同吃这一份** ⇒ ⇒
//! 不许两处各写各的（「路由说它行、拒绝说它不行」＝失败长得像成功）。
//!
//! ❸ **不匹配就响亮拒绝** —— 纯中文族拿到英文文本 ⇒ ⇒ **明确报错**
//! （说明该换哪一族）⇒ ⇒ **不许硬合成一段胡话出来**。

/// **一段文本的语种**。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextLanguage {
    /// 中文（含中日韩统一表意文字与扩展区）。
    Chinese,
    /// 英文（以 ASCII 字母为主）。
    English,
    /// **判不出来** —— 两种字符都没有（或只有数字／标点）。
    ///
    /// ⚠️ 「判不出」**不许当成中文** —— 那就是「拿不到就不猜」的
    /// 反面：默认落中文 ⇒ ⇒ 英文纯数字内容会被中文族硬合成。
    Unknown,
}

impl TextLanguage {
    /// **这个语种的规范 id** —— 与上游／客户端的写法对齐
    /// （`zh`／`en`；判不出时给 `None` ⇒ ⇒ 调用方自己决定怎么办）。
    pub fn id(self) -> Option<&'static str> {
        match self {
            Self::Chinese => Some("zh"),
            Self::English => Some("en"),
            Self::Unknown => None,
        }
    }

    /// **这个语种的显示名**（错误文案用）。
    pub fn label(self) -> &'static str {
        match self {
            Self::Chinese => "中文",
            Self::English => "英文",
            Self::Unknown => "未知语种",
        }
    }

    /// ⚠️ **是不是中文** —— Ming-3.0 那一族用它决定走不走
    /// 「保原文」的那条路（`src/tts/ming3/tasks.rs` 里的
    /// `preserve_multilingual_text`）。
    pub fn is_chinese(self) -> bool {
        matches!(self, Self::Chinese)
    }
}

/// **从文本判语种** —— 字符构成**可数** ⇒ ⇒ 这是事实，不是猜测。
///
/// ## 判据
///
/// ❶ 先数 **CJK 汉字**（统一表意文字基本区 4E00–9FFF ＋ 扩展 A 3400–4DBF
/// ＋ 兼容表意文字 F900–FAFF ＋ 扩展 B 及以上 20000–2FA1F）。
/// ❷ 再数 **ASCII 字母**（A-Z／a-z）。
/// ❸ **汉字多 ⇒ 中文；字母多 ⇒ 英文；两边都没有 ⇒ 未知。**
///
/// ⚠️ **不许因为「英文里也可能有几个汉字」就翻转** —— 判据是**相对多数**：
/// 一句英文里夹一个中文词，字母仍然压倒性地多 ⇒ ⇒ 判英文（正确）。
///
/// ## 为什么不用「有没有汉字」当判据
///
/// 「含汉字 ⇒ 中文」这一刀会把 **"请翻译成中文：hello world"** 判成中文
/// ⇒ ⇒ 于是英文那半句被中文族硬合成 ⇒ ⇒ **胡话** ⇒ ⇒
/// 相对多数这一刀才对。
pub fn detect_language(text: &str) -> TextLanguage {
    let mut han = 0usize;
    let mut latin = 0usize;
    for ch in text.chars() {
        if is_cjk_ideograph(ch) {
            han += 1;
        } else if ch.is_ascii_alphabetic() {
            latin += 1;
        }
    }
    if han == 0 && latin == 0 {
        return TextLanguage::Unknown;
    }
    // ⚠️ 相对多数：相等时**判英文** —— 混排时英文侧的容错更高
    // （中文族合成英文会出胡话，英文族合成中文至少是「带口音的中文」）。
    if han > latin {
        TextLanguage::Chinese
    } else {
        TextLanguage::English
    }
}

/// **是不是 CJK 表意文字**（含扩展区与兼容区）。
pub fn is_cjk_ideograph(ch: char) -> bool {
    let c = ch as u32;
    (0x4E00..=0x9FFF).contains(&c)      // 统一表意文字基本区
        || (0x3400..=0x4DBF).contains(&c) // 扩展 A
        || (0xF900..=0xFAFF).contains(&c) // 兼容表意文字
        || (0x20000..=0x2FA1F).contains(&c) // 扩展 B～F ＋ 兼容补充
}

/// **一个 TTS 家族能说哪几种语言** —— **能力表的唯一一份**。
///
/// ## 每一条的依据（不许凭印象写）
///
/// ❶ `vits-zh-aishell3` —— **纯中文**（上游 aishell3 语料）
/// ❷ `vits-zh-hf-fanchen-C` —— **纯中文**（上游 fanchen-C 语料）
/// ❸ `vits-melo-tts-zh_en` —— **中英双语**（上游 melo-tts 的 `zh_en`
///    模型名本身就是那份规格）
/// ❹ VoxCPM 家族（`voxcpm-0.5b`／`voxcpm-1.5`／`voxcpm2`）——
///    **中英双语**（上游模型卡：`supporting Chinese and English`
///    ／`30 languages`）
/// ❺ `ming3` —— **多语种**（上游 Ming-3.0-tts：中文／英文 ＋ 另加五种）
///
/// ## 为什么「纯中文族」不列英文
///
/// 这一族拿到英文文本 ⇒ ⇒ 合成出来是**胡话** ⇒ ⇒ 路由面**不许**把它
/// 当成英文那一档的候选 ⇒ ⇒ 请求那一层**响亮拒绝**（见
/// `TtsRuntimeRegistry::runtime_for_language`）。
pub fn family_languages(model_id: &str) -> &'static [TextLanguage] {
    match model_id {
        // ⚠️ **纯中文**两族 —— 英文文本喂进来就是胡话。
        "vits-zh-aishell3" | "vits-zh-hf-fanchen-C" => &[TextLanguage::Chinese],
        // ⚠️ **中英双语** —— 上游模型名本身就是那份规格。
        "vits-melo-tts-zh_en" => &[TextLanguage::Chinese, TextLanguage::English],
        // VoxCPM 家族 —— 上游模型卡写明支持中英。
        id if id.starts_with("voxcpm") => &[TextLanguage::Chinese, TextLanguage::English],
        // Ming-3.0-tts —— 多语种（中文／英文 ＋ 五种）。
        "ming3" => &[TextLanguage::Chinese, TextLanguage::English],
        // ⚠️ **不认识的家族 ⇒ 不许瞎说它会什么** ⇒ ⇒ 空表 ⇒ ⇒
        // 路由面「一个候选都没有」⇒ ⇒ 请求那一层响亮说「这一族会什么语种，
        // 仓里没有规格」⇒ ⇒ **不许猜**（与 ASR 侧「引擎不猜」同款纪律）。
        _ => &[],
    }
}

/// **这个家族能不能说这一种语种**。
///
/// ⚠️ **未知语种一律放行** —— 数字／标点／纯符号那类内容
/// （例如 "2026"、"，"）任何族都能念 ⇒ ⇒ 拿「判不出」去拒它是**误拒**
/// ⇒ ⇒ **拒的只该是「明确不匹配」**（英文文本喂纯中文族）。
pub fn family_supports_language(model_id: &str, lang: TextLanguage) -> bool {
    if lang == TextLanguage::Unknown {
        return true;
    }
    let langs = family_languages(model_id);
    if langs.is_empty() {
        // ⚠️ **规格缺失 ≠ 不支持** —— 不许因为「查不到」就拒
        // （那会把一个本来能念的族误拒）⇒ ⇒ 放行，让它自己合成。
        return true;
    }
    langs.contains(&lang)
}

/// **解析调用方给的语种提示** —— `zh`／`zh-CN`／`en`／`en-US` 都认。
///
/// ⚠️ **判不出来就返回 `None`** ⇒ ⇒ 「没有提示」与「提示不认识」
/// **不许混成中文**（那会把纯数字／纯标点的英文内容喂给中文族）。
pub fn parse_language_hint(hint: &str) -> Option<TextLanguage> {
    let h = hint.trim().to_ascii_lowercase();
    if h.is_empty() {
        return None;
    }
    if h.starts_with("zh") || h.starts_with("cmn") {
        return Some(TextLanguage::Chinese);
    }
    if h.starts_with("en") {
        return Some(TextLanguage::English);
    }
    None
}

/// **这一段文本到底是什么语种** —— **检测优先，提示兜底**。
///
/// ## 为什么「检测优先」
///
/// ⚠️ 移动端那条腿以前把 `lang` **写死成 `zh-CN`**（调用方从不传）⇒ ⇒
/// 英文回复也被标成中文 ⇒ ⇒ 若这里信客户端的提示 ⇒ ⇒ **胡话照旧**。
/// ⇒ ⇒ **文本的字符构成是事实**（从字节读出来）⇒ ⇒ 提示只在
/// **判不出来**（数字／纯标点）时才用。
///
/// ⇒ ⇒ 这样**客户端那一侧传错语种不会造成胡话**（服务器自己认得文本）。
pub fn resolve_language(text: &str, hint: Option<&str>) -> TextLanguage {
    let detected = detect_language(text);
    if detected != TextLanguage::Unknown {
        return detected;
    }
    hint.and_then(parse_language_hint).unwrap_or(TextLanguage::Unknown)
}

/// **引擎护栏** —— 「这一族能不能说这一段文本的语种」。
///
/// ⚠️ **不许硬合成出胡话**：纯中文族拿到英文文本 ⇒ ⇒ **响亮拒绝**
/// （错误文案要说清该换哪一族）⇒ ⇒ 而不是回一段没人听得懂的音频。
///
/// ⚠️ **未知家族放行**（规格缺失 ≠ 不支持）—— 否则一个本来能念的族
/// 会被误拒（误拒也是失败长得像成功）。
pub fn ensure_family_can_speak(
    model_id: &str,
    text: &str,
    hint: Option<&str>,
) -> Result<TextLanguage, String> {
    let lang = resolve_language(text, hint);
    if family_supports_language(model_id, lang) {
        return Ok(lang);
    }
    let missing = missing_languages(model_id, lang);
    Err(format!(
        "TTS model '{model_id}' cannot speak {} (it only speaks {}) -- \\
         install a bilingual model such as 'vits-melo-tts-zh_en' instead \\
         of synthesizing {} text with a {}-only voice",
        lang.label(),
        missing.join("/"),
        lang.label(),
        model_id
    ))
}

/// **同一语种下的候选排序** —— **确定性**（不许靠文件系统顺序）。
///
/// ⚠️ **为什么要有它**：`auto_register_downloaded` 按 `read_dir` 顺序登记
/// ⇒ ⇒ 「默认腿是哪一枚」取决于**文件系统** ⇒ ⇒ 同一台机器两次启动可能
/// 挑到不同的族 ⇒ ⇒ **失败/成功长得像随机**。
///
/// ⇒ ⇒ 排序表写在**这里**（与能力表同一族、同一份真相）⇒ ⇒ 数字小＝优先。
pub fn family_preference(model_id: &str) -> u32 {
    match model_id {
        // ⚠️ **双语族优先** —— 中英都能念 ⇒ ⇒ 一枚顶两枚。
        "vits-melo-tts-zh_en" => 10,
        "ming3" => 20,
        "voxcpm2" => 30,
        "voxcpm-1.5" => 31,
        "voxcpm-0.5b" => 32,
        // ⚠️ **纯中文族**（会说中文，但**不会英文** ⇒ ⇒ 英文文本不许喂它）。
        "vits-zh-aishell3" => 40,
        "vits-zh-hf-fanchen-C" => 41,
        // ⚠️ **不认识的家族** ⇒ ⇒ 排在最后（**不猜**它会什么）。
        _ => 90,
    }
}

/// **这一族缺哪几种语种**（错误文案用）—— 纯中文族说「不会英文」。
pub fn missing_languages(model_id: &str, lang: TextLanguage) -> Vec<&'static str> {
    let langs = family_languages(model_id);
    langs
        .iter()
        .filter(|l| **l != lang)
        .map(|l| l.label())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_english_is_english() {
        assert_eq!(
            detect_language("The tribal chieftain called for the boy."),
            TextLanguage::English
        );
    }

    #[test]
    fn plain_chinese_is_chinese() {
        assert_eq!(
            detect_language("今天天气不错，我们一起出去走走吧。"),
            TextLanguage::Chinese
        );
    }

    #[test]
    fn numbers_only_is_unknown_not_chinese() {
        // ⚠️ 「判不出」**不许**默认落中文 ⇒ ⇒ 那会把英文纯数字内容
        // 喂给中文族硬合成。
        assert_eq!(detect_language("2026"), TextLanguage::Unknown);
        assert_eq!(detect_language("   "), TextLanguage::Unknown);
    }

    #[test]
    fn mixed_sentence_goes_by_relative_majority() {
        // ⚠️ 「含汉字 ⇒ 中文」这一刀会把这一句判成中文 ⇒ ⇒ 英文那半句
        // 被中文族硬合成 ⇒ ⇒ 胡话 ⇒ ⇒ 相对多数这一刀才对。
        assert_eq!(
            detect_language("请翻译成中文：hello world"),
            TextLanguage::English
        );
        // ⚠️ **样例要真的中文占多数**（这一条曾经写成英文占多数的句子却
        // 断言中文 ⇒ ⇒ 样例与断言配错 ⇒ ⇒ 判据自己红 ⇒ ⇒ 真跑才发现）。
        assert_eq!(
            detect_language("这是一句中文，夹杂少量 English 单词"),
            TextLanguage::Chinese
        );
    }

    #[test]
    fn cjk_extension_blocks_count_as_chinese() {
        assert!(is_cjk_ideograph('\u{20000}')); // 扩展 B
        assert!(is_cjk_ideograph('\u{3400}')); // 扩展 A
        assert!(!is_cjk_ideograph('A'));
    }

    #[test]
    fn pure_chinese_families_reject_english() {
        // ⚠️ 这一族是**承重的**：把「纯中文族能说英文」写成真，
        // 「英文文本喂中文族」那一格就红 ⇒ ⇒ 「胡话」会重新回来。
        assert!(!family_supports_language(
            "vits-zh-aishell3",
            TextLanguage::English
        ));
        assert!(!family_supports_language(
            "vits-zh-hf-fanchen-C",
            TextLanguage::English
        ));
        assert!(family_supports_language(
            "vits-zh-aishell3",
            TextLanguage::Chinese
        ));
    }

    #[test]
    fn bilingual_families_accept_english() {
        assert!(family_supports_language(
            "vits-melo-tts-zh_en",
            TextLanguage::English
        ));
        assert!(family_supports_language(
            "vits-melo-tts-zh_en",
            TextLanguage::Chinese
        ));
        assert!(family_supports_language("voxcpm-0.5b", TextLanguage::English));
        assert!(family_supports_language("voxcpm2", TextLanguage::English));
    }

    #[test]
    fn unknown_language_is_never_rejected() {
        // ⚠️ 「拒的只该是明确不匹配」⇒ ⇒ 数字／标点不许被拒。
        assert!(family_supports_language(
            "vits-zh-aishell3",
            TextLanguage::Unknown
        ));
    }

    #[test]
    fn a_hint_is_only_a_fallback_not_a_verdict() {
        // ⚠️ **文本是事实** ⇒ ⇒ 客户端写死 `zh-CN` 也不许把英文翻成中文。
        assert_eq!(
            resolve_language("hello world", Some("zh-CN")),
            TextLanguage::English
        );
        // ⚠️ 判不出来 ⇒ ⇒ 提示兜底。
        assert_eq!(resolve_language("2026", Some("en")), TextLanguage::English);
        assert_eq!(resolve_language("2026", None), TextLanguage::Unknown);
    }

    #[test]
    fn hints_are_parsed_but_unknown_hints_are_not_guessed() {
        assert_eq!(parse_language_hint("zh-CN"), Some(TextLanguage::Chinese));
        assert_eq!(parse_language_hint("EN-us"), Some(TextLanguage::English));
        assert_eq!(parse_language_hint("  zh  "), Some(TextLanguage::Chinese));
        assert_eq!(parse_language_hint("ja"), None);
        assert_eq!(parse_language_hint(""), None);
    }

    #[test]
    fn the_engine_guard_refuses_loudly_instead_of_speaking_gibberish() {
        // ⚠️ **承重**：这一格红了 ⇒ ⇒ 纯中文族就会硬合成出胡话。
        let err = ensure_family_can_speak(
            "vits-zh-aishell3",
            "The tribal chieftain called for the boy.",
            None,
        )
        .expect_err("pure-Chinese family must refuse English");
        assert!(err.contains("cannot speak"), "要说清是语种不支持：{err}");
        assert!(
            err.contains("vits-melo-tts-zh_en"),
            "要说清该换哪一族：{err}"
        );
        // 中文文本 ⇒ ⇒ 放行。
        assert_eq!(
            ensure_family_can_speak("vits-zh-aishell3", "今天天气不错。", None),
            Ok(TextLanguage::Chinese)
        );
        // ⚠️ **未知家族不许误拒**（规格缺失 ≠ 不支持）。
        assert_eq!(
            ensure_family_can_speak("no-such-tts-family", "hello", None),
            Ok(TextLanguage::English)
        );
    }

    #[test]
    fn unknown_family_does_not_claim_a_capability() {
        // ⚠️ 「规格缺失」⇒ ⇒ 空表 ⇒ ⇒ 不许瞎说它会什么。
        assert!(family_languages("no-such-tts-family").is_empty());
        // 但也**不许因此误拒** ⇒ ⇒ 放行。
        assert!(family_supports_language(
            "no-such-tts-family",
            TextLanguage::English
        ));
    }
}
