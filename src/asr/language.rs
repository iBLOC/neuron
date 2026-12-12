//! **ASR 的语种** —— 家族能力表在**这一族**；词汇与语义在**语种核心**
//! （`crate::language`）⇒ ⇒ 与 TTS **共用同一套词汇**。
//!
//! ## ⚠⚠ ASR 的语种来源与 TTS **相反** —— 这一条是承重的
//!
//! **TTS** 的输入是**文本** ⇒ ⇒ 语种**从字节读出来**（检测优先）。
//! **ASR** 的输入是**音频** ⇒ ⇒ **音频里没有语种字段** ⇒ ⇒ 语种
//! **只能来自请求提示**（客户端说「这是英文」就是英文）⇒ ⇒
//! **提示优先；没有提示 ⇒ 未知**。
//!
//! ⇒ ⇒ **不许把 TTS 那套「检测优先」抄到 ASR**（音频里没有字可数）。
//!
//! ## ⚠⚠ 「没有提示」那一格：**多语族放行／单语族拒绝**（2026-12-10 第三刀）
//!
//! **未知语种放行**这条老规矩**一个字没改**（规格缺失 ≠ 不支持 ⇒ ⇒ 不许
//! 误拒）⇒ ⇒ **多语族**（`sensevoice`／`whisper` 多语版／`cohere`／
//! `qwen3-asr`）**没给提示照样放行** ⇒ ⇒ 它们**自己会判语种**。
//!
//! ⇒ ⇒ 但**单语族**（官方清单**只有一种**语言：`whisper-*.en` 只英、
//! `paraformer-zh` 只中文）**没给提示 ⇒ ⇒ 推理前拒绝** ——
//! 它的语种检测头**只可能**吐它那一种 ⇒ ⇒ 它**自信地错** ⇒ ⇒ 出来的是
//! **胡话**（HTTP **200** ⇒ ⇒ 失败长得像成功）⇒ ⇒ ⇒ **产品级裁决**
//! （用户逐字）：**单语族必须由客户端声明语种** ⇒ ⇒ 拒绝时**说清请递什么**。
//!
//! ## ⚠ 这张表的真源是**官方模型卡片／随权重发下来的官方产物**
//!
//! （2026-12-10 刀）这一族原先是「凭印象写四条」⇒ ⇒ 于是：
//!
//!   · **`qwen3-asr` 那一族是空表**（注释写「仓里没有一份可查的规格」）
//!     ⇒ ⇒ 而**官方模型卡片一直写着**：30 种语言 ＋ 22 种汉语方言。
//!   · **`whisper-*.en` 被当成了会中／日／韩** ⇒ ⇒ 而官方卡的 YAML
//!     写着 `language: [en]` ⇒ ⇒ **只英** ⇒ ⇒ 显式点名它转写中文
//!     ⇒ ⇒ 护栏放行 ⇒ ⇒ **出胡话**（失败长得像成功）。
//!
//! ⇒ ⇒ 于是本模块把**官方清单**落成**数据**（每族一条 ＋ 逐条钉出处）：
//!
//! | 族 | 官方清单 | 出处（**官方产物**，不是散文） |
//! |---|---|---|
//! | `sensevoice-*` | zh en yue ja ko | 随权重发下来的 `model.onnx` **metadata 的 `lang_*` 键**（自报 5 语 ＋ auto/nospeech） |
//! | `whisper-*`（多语） | 99 种 | 官方 tokenizer 的 `<|xx|>` **语言 token**（恰好 99 枚） |
//! | `whisper-*.en` | en | 官方模型卡 YAML 的 `language:` |
//! | `cohere-transcribe-2*` | 14 种 | 官方 `processor_config.json` 的 `prompt_slots.language.values` |
//! | `qwen3-asr-*` | 30 种 ＋ 22 方言 | 官方模型卡「Supported Languages」一列 |
//!
//! ⇒ ⇒ **一个真源，两个视图**：
//!
//!   · **官方清单**（BCP-47 tag）＝ **能力表的真源** ⇒ ⇒ 见
//!     [`official_language_tags`]。
//!   · **5 语视图**（＝仓里词表 ∩ 官方清单）＝ **路由与护栏用的那张表**
//!     ⇒ ⇒ **它是算出来的**（见 [`family_languages`]）⇒ ⇒ **不许再手写
//!     一张**（两张表 ⇒ ⇒ 必漂 ⇒ ⇒ 官方清单改了视图不跟）。
//!
//! ⚠ **仓里的词表只有 5 种**（中英日韩粤）⇒ ⇒ **词表外的语种一律落
//! Unknown ⇒ ⇒ 放行**（规格缺失 ≠ 不支持）⇒ ⇒ **不许**因为「官方清单
//! 上有 99 种」就擅自扩词表 ⇒ ⇒ 扩词表是**家族 crate**（四个仓共用、
//! 跨仓闸逐字比对）那件事，**不在这一刀**。
//!
//! ⚠ **判据钉住官方清单与上游一致** ⇒ ⇒ 父仓那道闸（`scripts/
//! check-asr-language-tables.mjs`）拿**随权重发下来的官方产物**生成的
//! fixture 与本文件的常量**逐字比对** ⇒ ⇒ 官方清单漂了 ⇒ ⇒ 立刻红。

use std::sync::OnceLock;

use crate::language::{Language, parse_language_hint, supports_language};

/// **ASR 这一族的语种**（＝语种核心的词汇）。
pub use crate::language::Language as TextLanguage;

/// **Whisper（多语版）的官方语种清单** —— **99 种**。
///
/// **出处**：官方 tokenizer 里的 `<|xx|>` **语言 token**（`openai/whisper-*`
/// 的 `tokenizer.json` ⇒ `added_tokens` ⇒ 恰好 99 枚）⇒ ⇒ 这是官方
/// **自己声明**的支持集，不是转述。
///
/// ⚠️ **没有 `yue`** ⇒ ⇒ Whisper **不做粤语** ⇒ ⇒ 5 语视图里不含粤语。
pub const WHISPER_MULTILINGUAL_TAGS: [&str; 99] = [
    "af", "am", "ar", "as", "az", "ba", "be", "bg", "bn", "bo",
    "br", "bs", "ca", "cs", "cy", "da", "de", "el", "en", "es",
    "et", "eu", "fa", "fi", "fo", "fr", "gl", "gu", "ha", "haw",
    "he", "hi", "hr", "ht", "hu", "hy", "id", "is", "it", "ja",
    "jw", "ka", "kk", "km", "kn", "ko", "la", "lb", "ln", "lo",
    "lt", "lv", "mg", "mi", "mk", "ml", "mn", "mr", "ms", "mt",
    "my", "ne", "nl", "nn", "no", "oc", "pa", "pl", "ps", "pt",
    "ro", "ru", "sa", "sd", "si", "sk", "sl", "sn", "so", "sq",
    "sr", "su", "sv", "sw", "ta", "te", "tg", "th", "tk", "tl",
    "tr", "tt", "uk", "ur", "uz", "vi", "yi", "yo", "zh",
];

/// **Whisper 的 `.en` 变体 = 只英** —— 官方模型卡 YAML 写着 `language: [en]`。
///
/// ⚠️ **这一格是承重的**：这一族**只会英文** ⇒ ⇒ 显式点名它转写中文音频
/// ⇒ ⇒ 护栏必须**响亮拒绝** ⇒ ⇒ 否则就是「用 Whisper 的壳转英文，转出胡话」。
pub const WHISPER_EN_TAGS: [&str; 1] = ["en"];

/// **SenseVoice 的官方语种清单** —— **zh en yue ja ko**。
///
/// **出处**：随权重发下来的 `model.onnx` **metadata 里的 `lang_*` 键**
/// （`lang_auto`／`lang_zh`／`lang_en`／`lang_yue`／`lang_ja`／
/// `lang_ko` ⇒ ⇒ 去掉 `auto`／`nospeech` 就是那 5 个）⇒ ⇒ **图自己
/// 报的支持集**。
///
/// ⚠️ **`tokens.txt` 里有一百多个 `<|xx|>` 标记** ⇒ ⇒ 那是**词表**
/// （模型见过那些语种）⇒ ⇒ **不是这一张图的 `language` 输入**
/// ⇒ ⇒ ⇒ 能力表按**图的 metadata** 写（那才是这一份产物真能听懂的）。
pub const SENSEVOICE_TAGS: [&str; 5] = ["zh", "en", "yue", "ja", "ko"];

/// **Cohere Transcribe 2 的官方语种清单** —— **14 种**。
///
/// **出处**：官方 `processor_config.json` 的 `prompt_slots.language.values`
/// ⇒ ⇒ **这一份是唯一真源**：`cohere_asr_v2.rs` 的运行时**引用**它
/// ⇒ ⇒ 两处不许各写一份。
pub const COHERE_TRANSCRIBE_2_TAGS: [&str; 14] = [
    "ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh",
];

/// **Qwen3-ASR 的官方语种清单** —— **30 种**（另有 22 种汉语方言）。
///
/// **出处**：官方模型卡「Supported Languages」一列（`Qwen/Qwen3-ASR-0.6B`
/// 的 README）⇒ ⇒ 30 种语言 ＋ 22 种汉语方言。
///
/// ⚠️ **方言不进这张表** —— 仓里的词表没有「方言」这一维（方言是**中文的
/// 口音** ⇒ ⇒ 归 `zh`）⇒ ⇒ **不许**为它们新增枚举。
pub const QWEN3_ASR_TAGS: [&str; 30] = [
    "zh", "en", "yue", "ar", "de", "fr", "es", "pt", "id", "it",
    "ko", "ru", "th", "vi", "ja", "tr", "hi", "ms", "nl", "sv",
    "da", "fi", "pl", "cs", "fil", "fa", "el", "hu", "mk", "ro",
];

/// **paraformer-zh = 纯中文**（上游 paraformer-zh 的语料）⇒ ⇒ 英文喂进去
/// 是胡话 ⇒ ⇒ 这一族是**拒绝对照**的那一枚。
pub const PARAFORMER_ZH_TAGS: [&str; 1] = ["zh"];

/// **paraformer（非 zh）= 中英**（上游 paraformer 的语料）。
pub const PARAFORMER_TAGS: [&str; 2] = ["zh", "en"];

/// **zipformer = 中英**（上游 sherpa 的 bilingual zipformer）。
pub const ZIPFORMER_TAGS: [&str; 2] = ["zh", "en"];

/// **家族键** —— 官方清单与 5 语视图**共用**的分派键。
///
/// ⚠️ **不许两处各判一次**（官方清单判一次、视图再判一次 ⇒ ⇒ 必漂）。
fn family_key(model_id: &str) -> &'static str {
    let id = model_id.to_ascii_lowercase();
    if id.contains("sensevoice") {
        return "sensevoice";
    }
    if id.contains("cohere-transcribe") {
        return "cohere-transcribe-2";
    }
    if id.contains("whisper") {
        return if is_whisper_english_only(&id) {
            "whisper-en"
        } else {
            "whisper"
        };
    }
    if id.contains("qwen3-asr") {
        return "qwen3-asr";
    }
    if id.contains("paraformer-zh") {
        return "paraformer-zh";
    }
    if id.contains("paraformer") {
        return "paraformer";
    }
    if id.contains("zipformer") {
        return "zipformer";
    }
    // ⚠️ **不认识的家族 ⇒ 空键** ⇒ ⇒ 官方清单与视图都空 ⇒ ⇒ 放行。
    ""
}

/// **Whisper 的 `.en` 变体（**只英**）** —— 官方命名是 `whisper-tiny.en`／
/// `whisper-base.en`／`whisper-large-v3.en` ⇒ ⇒ 判据是**那个 `.en` 后缀**。
///
/// ⚠️ **不许用「名字里含 en」那种松判据** —— 本刀**实测过**：真名
/// `whisper-tiny`／`whisper-medium` 里**并不含** `en` 这个子串 ⇒ ⇒
/// 「含 en」**当下不会误判** ⇒ ⇒ 但它**没有形状**（凭什么这几个名字
/// 特殊、别的名字呢？）⇒ ⇒ 判据钉在**官方命名的那一个后缀**上 ⇒ ⇒
/// 万一将来出现别的写法也不会误伤多语版（**误拒比放行更糟**）。
fn is_whisper_english_only(id: &str) -> bool {
    id.contains(".en")
}

/// **这一族的官方语种清单**（BCP-47 主子标签）—— **能力表的真源**。
///
/// ⚠️ **空表 = 规格缺失** ⇒ ⇒ 不许瞎说它会什么 ⇒ ⇒ 放行。
pub fn official_language_tags(model_id: &str) -> &'static [&'static str] {
    match family_key(model_id) {
        "sensevoice" => &SENSEVOICE_TAGS,
        "cohere-transcribe-2" => &COHERE_TRANSCRIBE_2_TAGS,
        "whisper-en" => &WHISPER_EN_TAGS,
        "whisper" => &WHISPER_MULTILINGUAL_TAGS,
        "qwen3-asr" => &QWEN3_ASR_TAGS,
        "paraformer-zh" => &PARAFORMER_ZH_TAGS,
        "paraformer" => &PARAFORMER_TAGS,
        "zipformer" => &ZIPFORMER_TAGS,
        _ => &[],
    }
}

/// **仓里词表 ∩ 官方清单** —— **视图是算出来的**（不许手写第二张表）。
///
/// ⚠️ **顺序＝词表顺序**（中英日韩粤）⇒ ⇒ 确定性 ⇒ ⇒ 不许跟官方清单的
/// 字母序混着来（否则同一族两种顺序 ⇒ ⇒ 读的人以为有两张表）。
fn intersect_vocabulary<const N: usize>(tags: &[&'static str; N]) -> Vec<TextLanguage> {
    crate::language::LANGUAGES
        .iter()
        .copied()
        .filter(|l| l.id().is_some_and(|t| tags.contains(&t)))
        .collect()
}

/// **5 语视图的缓存** —— **算一次**（官方清单改了 ⇒ ⇒ 视图跟着改 ⇒ ⇒
/// 永远不需要「两张表同步」这种手工活）。
static FAMILY_VIEWS: OnceLock<Vec<(&'static str, Vec<TextLanguage>)>> = OnceLock::new();

fn family_views() -> &'static [(&'static str, Vec<TextLanguage>)] {
    FAMILY_VIEWS.get_or_init(|| {
        vec![
            ("sensevoice", intersect_vocabulary(&SENSEVOICE_TAGS)),
            (
                "cohere-transcribe-2",
                intersect_vocabulary(&COHERE_TRANSCRIBE_2_TAGS),
            ),
            ("whisper-en", intersect_vocabulary(&WHISPER_EN_TAGS)),
            ("whisper", intersect_vocabulary(&WHISPER_MULTILINGUAL_TAGS)),
            ("qwen3-asr", intersect_vocabulary(&QWEN3_ASR_TAGS)),
            ("paraformer-zh", intersect_vocabulary(&PARAFORMER_ZH_TAGS)),
            ("paraformer", intersect_vocabulary(&PARAFORMER_TAGS)),
            ("zipformer", intersect_vocabulary(&ZIPFORMER_TAGS)),
        ]
    })
}

/// **一个 ASR 语言族能听懂哪几种语言**（**仓里词表那 5 种的视图**）。
///
/// ## 这张表与官方清单的关系（**不许各写一份**）
///
/// ⚠️ 这一格是**官方清单 ∩ 仓里词表** ⇒ ⇒ 而且它是**算出来的**
/// ⇒ ⇒ 官方清单改了这里**自动跟着改** ⇒ ⇒ 两张表之间没有「同步」这件事。
///
/// ## 每一族的依据（不许凭印象写）
///
/// ❶ `sensevoice-*` —— **中／英／日／韩／粤**五语 ⇒ ⇒ 出处是随权重发下来
///    的 `model.onnx` **metadata 的 `lang_*` 键**（图自报）。
/// ❷ `whisper-*`（多语）—— 官方 tokenizer 的 **99 枚语言 token** ⇒ ⇒
///    词表内落中／英／日／韩（**没有粤语**）。
/// ❸ `whisper-*.en` —— **只英**（官方卡 YAML）⇒ ⇒ 这一族**不会**中／日／韩。
/// ❹ `cohere-transcribe-2*` —— 官方 **14 语** ⇒ ⇒ 词表内落中／英／日／韩。
/// ❺ `qwen3-asr-*` —— 官方 **30 语 ＋ 22 方言** ⇒ ⇒ 词表内落中／英／日／韩／粤。
/// ❻ `paraformer-zh*` —— **纯中文** ⇒ ⇒ 英文音频喂进去是**胡话**。
/// ❼ `paraformer*`（非 zh）—— 中英。❽ `zipformer*` —— 中英。
pub fn family_languages(model_id: &str) -> &'static [TextLanguage] {
    let key = family_key(model_id);
    if key.is_empty() {
        return &[];
    }
    family_views()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, view)| view.as_slice())
        .unwrap_or(&[])
}

/// **这个家族能不能听懂这一种语种**。
pub fn family_supports_language(model_id: &str, lang: TextLanguage) -> bool {
    supports_language(family_languages(model_id), lang)
}

/// **这一族是「单语族」吗**（官方清单**只有一种**语言）。
///
/// ⚠ **判据是官方清单的长度**（**真源**）⇒ ⇒ **不许**另写一张「哪些族是
/// 单语」的表 ⇒ ⇒ 官方清单一改 ⇒ ⇒ 这一格**自动**跟着改。
/// ⚠ **空清单不算单语族**（规格缺失 ≠ 单语）⇒ ⇒ 放行（不许误拒）。
/// ⚠ 这一族**不是「名字里像单语」**（不许按名字判）⇒ ⇒ 判据只有长度这一处。
pub fn family_is_monolingual(model_id: &str) -> bool {
    official_language_tags(model_id).len() == 1
}

/// **这一族能不能接「这一种请求」**（语种**声明了**或**没声明**都算）。
///
/// ⚠ **声明了** ⇒ ⇒ 必须**会**它（老的那道 ⇒ ⇒
/// [`ensure_family_supports_language`]）。
/// ⚠ **没声明** ⇒ ⇒ **单语族不许接**（2026-12-10 第三刀）⇒ ⇒ 它的语种
/// 检测头**只可能**吐它那一种 ⇒ ⇒ 它**自信地错** ⇒ ⇒ 出来的是**胡话**
/// ⇒ ⇒ **失败长得像成功** ⇒ ⇒ ⇒ **不许它接**。
/// ⚠ **多语族**没声明 ⇒ ⇒ 照旧放行（老行为逐字不变 ⇒ ⇒ 不许误拒）。
pub fn family_accepts_request(model_id: &str, lang: TextLanguage) -> bool {
    if lang != TextLanguage::Unknown {
        return family_supports_language(model_id, lang);
    }
    !family_is_monolingual(model_id)
}

/// **请求给的语种提示 → 语种** —— ⚠️ **没有提示 ⇒ 未知**（不是中文！）。
///
/// ⚠️ 音频里没有语种字段 ⇒ ⇒ 这一格**只能信请求** ⇒ ⇒ 但「没给」与
/// 「给了不认识」**都落未知** ⇒ ⇒ 未知**放行**（不误拒）。
pub fn resolve_requested_language(hint: Option<&str>) -> TextLanguage {
    hint.and_then(parse_language_hint)
        .unwrap_or(TextLanguage::Unknown)
}

/// **引擎护栏** —— 「这一族能不能听懂这一种语种」（**「它不会听这一种」
/// 那句话的唯一出处**）。
///
/// ⚠️ **不许硬转写出胡话**：纯中文族拿到英文（客户端明说 language=en）
/// ⇒ ⇒ **响亮拒绝**（说清该换哪一族）⇒ ⇒ 而不是回一段没人听得懂的文本。
///
/// ⚠️ **未知语种放行**（不许误拒）＋ **未知家族放行**（规格缺失 ≠ 不支持）。
/// ⚠ **「没声明语种」那一格不在这一句里**（那是**另一句**、另一条事实 ⇒ ⇒
/// 拒绝理由**分两句、不分两份实现** ⇒ ⇒ 见 [`ensure_family_accepts_request`]）。
pub fn ensure_family_supports_language(
    model_id: &str,
    lang: TextLanguage,
) -> Result<(), String> {
    if family_supports_language(model_id, lang) {
        return Ok(());
    }
    let missing = crate::language::missing_language_labels(family_languages(model_id), lang);
    Err(format!(
        "ASR model '{model_id}' cannot understand {} (it only understands {}) -- use a multilingual model such as 'sensevoice-small' instead of transcribing {} audio with a {}-only model",
        lang.label(),
        missing.join("/"),
        lang.label(),
        model_id
    ))
}

/// **官方清单里那一个 tag 的显示名** —— 词表内的取词表的标签，词表外的取
/// **原文**（不许编一个显示名）。
fn official_tag_label(tag: &str) -> String {
    crate::language::LANGUAGES
        .iter()
        .copied()
        .find(|l| l.id() == Some(tag))
        .map(|l| l.label().to_string())
        .unwrap_or_else(|| tag.to_string())
}

/// **「单语族 ＋ 没声明语种」那一句拒绝**（**唯一的文案出处**）。
///
/// ⚠ **为什么要有这一句**（2026-12-10 第三刀）：`whisper-*.en` 那一族在
/// **没有语种提示**时 ⇒ ⇒ 引擎的语种检测头**只可能**吐 `<|en|>` ⇒ ⇒
/// 它**自信地错** ⇒ ⇒ 转出来的是**胡话**（HTTP **200** ⇒ ⇒ **失败长得
/// 像成功**）⇒ ⇒ 那一格在**引擎里面关不掉** ⇒ ⇒ 治法是**产品级裁决**
/// （用户逐字）：**单语族必须由客户端声明语种** ⇒ ⇒ 护栏在**推理前**拒绝
/// ⇒ ⇒ **不烧**那 60~95 秒的权重与解码。
///
/// ⚠ **说清请递什么**（不许只说「不行」）⇒ ⇒ 「`language=en`」这种**动作**
/// 才是客户端能照着做的事。
pub fn monolingual_family_rejection(
    model_id: &str,
    declared_hint: Option<&str>,
) -> String {
    let only = official_language_tags(model_id).first().copied().unwrap_or("");
    let label = official_tag_label(only);
    let why = match declared_hint.map(str::trim).filter(|s| !s.is_empty()) {
        Some(d) => format!("the request declared '{d}', which this single-language model cannot transcribe"),
        None => "the request did not declare a language this model can transcribe".to_string(),
    };
    format!(
        "ASR model '{model_id}' only understands {label} -- {why}; pass language={only} explicitly, or use a multilingual model such as 'sensevoice-small' (a single-language model has to guess otherwise, and guessing returns garbage instead of failing)"
    )
}

/// **护栏** —— 「这一枚模型接不了这一种请求」（**这一族唯一的拒绝理由出处**）。
///
/// ⚠ **声明了** ⇒ ⇒ 老的那道（[`ensure_family_supports_language`]）—— 那
/// 一句更细（说清它**不会**哪几种）。
/// ⚠ **没声明** ⇒ ⇒ **单语族** ⇒ ⇒ **推理前**拒绝（**不碰权重、不解码**）；
/// **多语族**照旧放行（老行为逐字不变 ⇒ ⇒ 不许误拒）。
///
/// ⚠ `declared_hint` ＝**客户端声明的语种**（任意写法都收 ⇒ ⇒ 词表外的
/// 那一种也判得出来 ⇒ ⇒ **不许**把「声明了但我们不认」当成「没声明」）。
pub fn ensure_family_accepts_request(
    model_id: &str,
    lang: TextLanguage,
    declared_hint: Option<&str>,
) -> Result<(), String> {
    if lang != TextLanguage::Unknown {
        return ensure_family_supports_language(model_id, lang);
    }
    if !family_is_monolingual(model_id) {
        return Ok(());
    }
    let only = official_language_tags(model_id).first().copied().unwrap_or("");
    if let Some(d) = declared_hint
        .map(crate::language::normalize_tag)
        .filter(|s| !s.is_empty())
        && d == only
    {
        return Ok(());
    }
    Err(monolingual_family_rejection(model_id, declared_hint))
}

/// **请求提示 ⇒ 语种**（护栏的那一面）—— **没有提示 ⇒ 未知**。
///
/// ⚠️ 这一个函数**过去是死的**（只有单测在用）⇒ ⇒ 而注册表那一侧**自己
/// 抄了一份同样的话** ⇒ ⇒ 两份必漂 ⇒ ⇒ 现在**注册表引用这一个**
/// ⇒ ⇒ 拒绝理由只有一处。
/// 「没给提示」那一格现在按族分（2026-12-10 第三刀）⇒ ⇒ **多语族放行**
/// （老行为逐字不变）／**单语族拒绝**（说清请递什么）。
pub fn ensure_family_can_understand(
    model_id: &str,
    hint: Option<&str>,
) -> Result<TextLanguage, String> {
    let lang = resolve_requested_language(hint);
    ensure_family_accepts_request(model_id, lang, hint)?;
    Ok(lang)
}

/// **同一语种下的候选排序** —— **确定性**（不许靠文件系统顺序）。
///
/// ⚠️ 与 TTS 那一族同款理由：默认腿不能取决于 `read_dir` 的顺序
/// ⇒ ⇒ **失败/成功长得像随机**。
pub fn family_preference(model_id: &str) -> u32 {
    let id = model_id.to_ascii_lowercase();
    if id.contains("sensevoice") {
        // ⚠️ **多语族优先**（中英日韩粤五语 ＋ 体积小）⇒ ⇒ 一枚顶多枚。
        return 10;
    }
    if id.contains("whisper") {
        // ⚠️⚠️ **`.en` 那一版排在多语版后面**（2026-12-10 刀）—— 它**只会
        // 英文** ⇒ ⇒ 英文音频两枚都能接 ⇒ ⇒ **多语版优先**（它什么都会）
        // ⇒ ⇒ 排序才是**能力优先**，不是字母序碰巧。
        return if is_whisper_english_only(&id) { 25 } else { 20 };
    }
    if id.contains("paraformer") {
        return 30;
    }
    if id.contains("zipformer") {
        return 31;
    }
    if id.contains("qwen3-asr") {
        // ⚠️ **这一族现在有规格了**（官方 30 语 ＋ 22 方言）⇒ ⇒ 不再是
        // 「不认识的家族」⇒ ⇒ 但它要**成对**的 GGUF 权重（文本 ＋ 投影器）
        // ⇒ ⇒ 仍排在最后 ⇒ ⇒ **默认腿不变**（sensevoice／whisper 在前面）。
        return 40;
    }
    // ⚠️ **不认识的家族** ⇒ ⇒ 排在最后（**不猜**它会什么）。
    90
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠⚠ **5 语视图 == 仓里词表 ∩ 官方清单**（承重）—— 逐族逐字比对。
    ///
    /// ⚠ **视图是算出来的** ⇒ ⇒ 这一格钉的是「**算得对**」⇒ ⇒ 官方清单
    /// 一改 ⇒ ⇒ 视图自动跟着改 ⇒ ⇒ 永不需要手工同步两张表。
    #[test]
    fn the_capability_view_is_exactly_the_vocabulary_intersected_with_the_official_list() {
        type Case = (&'static str, &'static [TextLanguage]);
        let cases: &[Case] = &[
            (
                "sensevoice-small",
                &[
                    TextLanguage::Chinese,
                    TextLanguage::English,
                    TextLanguage::Japanese,
                    TextLanguage::Korean,
                    TextLanguage::Yue,
                ],
            ),
            (
                "cohere-transcribe-2.0",
                &[
                    TextLanguage::Chinese,
                    TextLanguage::English,
                    TextLanguage::Japanese,
                    TextLanguage::Korean,
                ],
            ),
            (
                "cohere-transcribe-2.0-nano",
                &[
                    TextLanguage::Chinese,
                    TextLanguage::English,
                    TextLanguage::Japanese,
                    TextLanguage::Korean,
                ],
            ),
            (
                "whisper-small",
                &[
                    TextLanguage::Chinese,
                    TextLanguage::English,
                    TextLanguage::Japanese,
                    TextLanguage::Korean,
                ],
            ),
            ("whisper-tiny.en", &[TextLanguage::English]),
            (
                "qwen3-asr-0.6b",
                &[
                    TextLanguage::Chinese,
                    TextLanguage::English,
                    TextLanguage::Japanese,
                    TextLanguage::Korean,
                    TextLanguage::Yue,
                ],
            ),
            ("paraformer-zh", &[TextLanguage::Chinese]),
            (
                "paraformer",
                &[TextLanguage::Chinese, TextLanguage::English],
            ),
            (
                "zipformer",
                &[TextLanguage::Chinese, TextLanguage::English],
            ),
            ("no-such-asr-family", &[]),
        ];
        for (id, expected) in cases {
            let view = family_languages(id);
            assert_eq!(view, *expected, "5 语视图对不上：{id}");
            // ⚠ **逐条重算**「词表 ∩ 官方清单」⇒ ⇒ 视图不许比交集多／少。
            let official = official_language_tags(id);
            let recomputed: Vec<TextLanguage> = crate::language::LANGUAGES
                .iter()
                .copied()
                .filter(|l| l.id().is_some_and(|t| official.contains(&t)))
                .collect();
            assert_eq!(view, recomputed.as_slice(), "视图与官方清单漂了：{id}");
        }
    }

    /// ⚠⚠ **官方清单 == 上游自己声明的那一份**（承重）。
    ///
    /// ⚠ 这一格钉的是**逐字**（不是「大概那些」）⇒ ⇒ 官方清单被手改 ⇒ ⇒ 红。
    #[test]
    fn the_official_lists_are_the_upstream_ones() {
        // ⚠ **Whisper 多语版 = 99 种**（官方 tokenizer 的 `<|xx|>` 语言 token）
        // ⇒ ⇒ **没有粤语**（那一族不做粤）⇒ ⇒ 5 语视图里也没有粤。
        assert_eq!(WHISPER_MULTILINGUAL_TAGS.len(), 99);
        for t in ["zh", "en", "ja", "ko"] {
            assert!(
                WHISPER_MULTILINGUAL_TAGS.contains(&t),
                "Whisper 多语版必须会 {t}"
            );
        }
        assert!(
            !WHISPER_MULTILINGUAL_TAGS.contains(&"yue"),
            "Whisper 官方 tokenizer 里没有粤语这一枚语言 token"
        );
        // ⚠ **`.en` 变体 = 只英**（官方模型卡 YAML 的 `language: [en]`）。
        assert_eq!(WHISPER_EN_TAGS, ["en"]);
        // ⚠ **SenseVoice = 5 语**（图自报的 `lang_*` 键）。
        assert_eq!(SENSEVOICE_TAGS, ["zh", "en", "yue", "ja", "ko"]);
        // ⚠ **Cohere Transcribe 2 = 14 语**（官方 processor_config.json）。
        assert_eq!(COHERE_TRANSCRIBE_2_TAGS.len(), 14);
        for t in [
            "ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh",
        ] {
            assert!(
                COHERE_TRANSCRIBE_2_TAGS.contains(&t),
                "Cohere Transcribe 2 必须会 {t}"
            );
        }
        // ⚠ **Qwen3-ASR = 30 语**（官方模型卡的「Supported Languages」一列）
        // ⇒ ⇒ 另有 22 种汉语方言（方言归 `zh`，**不进**这张表）。
        assert_eq!(QWEN3_ASR_TAGS.len(), 30);
        for t in ["zh", "en", "yue", "ja", "ko"] {
            assert!(QWEN3_ASR_TAGS.contains(&t), "Qwen3-ASR 必须会 {t}");
        }
        // ⚠ **上游规格的那几族**（仓里既有规格，不许被改）。
        assert_eq!(PARAFORMER_ZH_TAGS, ["zh"]);
        assert_eq!(PARAFORMER_TAGS, ["zh", "en"]);
        assert_eq!(ZIPFORMER_TAGS, ["zh", "en"]);
    }

    /// ⚠⚠⚠ **只英的那一版必须拒中文**（这一刀修的真缺陷）。
    ///
    /// ⚠ **为什么这一格承重**：官方卡 `language: [en]` ⇒ ⇒ 显式点名它转写
    /// 中文音频 ⇒ ⇒ 此前护栏**放行** ⇒ ⇒ 出来的是**胡话**（失败长得像
    /// 成功）⇒ ⇒ 这一格红了 ⇒ ⇒ 那枚模型不许再接中文。
    #[test]
    fn an_english_only_whisper_variant_refuses_chinese_audio() {
        assert_eq!(
            family_languages("whisper-tiny.en"),
            &[TextLanguage::English]
        );
        assert!(!family_supports_language(
            "whisper-tiny.en",
            TextLanguage::Chinese
        ));
        let err = ensure_family_supports_language("whisper-tiny.en", TextLanguage::Chinese)
            .expect_err("只英的模型不许接中文音频");
        assert!(err.contains("cannot understand"), "{err}");
        assert!(err.contains("英文"), "要说清它只会什么：{err}");
        // ⚠ 英文照旧放行。
        assert!(ensure_family_supports_language("whisper-tiny.en", TextLanguage::English).is_ok());
    }

    /// ⚠⚠⚠ **「名字里含 en」不许被当成「只英」**（承重的反面那一格）。
    ///
    /// ⚠ `whisper-tiny`／`whisper-medium`／`whisper-large-v3` 都含 `en`
    /// 字样 ⇒ ⇒ 用「含 en」判 ⇒ ⇒ 会把**多语版**误当成只英版 ⇒ ⇒ 中文
    /// 音频被**误拒**⇒ ⇒ 误拒比放行更糟（用户被挡住却不知道换哪一族）。
    #[test]
    fn a_whisper_name_that_merely_contains_en_is_not_english_only() {
        for id in [
            "whisper-tiny",
            "whisper-base",
            "whisper-medium",
            "whisper-large-v3",
        ] {
            assert!(
                family_supports_language(id, TextLanguage::Chinese),
                "{id} 是多语版，不许被当成只英版"
            );
            assert!(
                family_supports_language(id, TextLanguage::Japanese),
                "{id} 是多语版，不许被当成只英版"
            );
        }
        // ⚠ **`.en` 后缀那一族才只英**。
        for id in ["whisper-tiny.en", "whisper-base.en", "whisper-large-v3.en"] {
            assert!(
                !family_supports_language(id, TextLanguage::Chinese),
                "{id} 只英，不许接中文"
            );
            assert!(
                family_supports_language(id, TextLanguage::English),
                "{id} 会英文"
            );
        }
    }

    /// ⚠ **`qwen3-asr` 不再是空表**（这一族原先写死「仓里没有一份可查的规格」）。
    #[test]
    fn qwen3_asr_is_no_longer_a_blank_capability_table() {
        assert!(!official_language_tags("qwen3-asr-0.6b").is_empty());
        assert_eq!(family_languages("qwen3-asr-0.6b").len(), 5);
        for l in [
            TextLanguage::Chinese,
            TextLanguage::English,
            TextLanguage::Japanese,
            TextLanguage::Korean,
            TextLanguage::Yue,
        ] {
            assert!(
                family_supports_language("qwen3-asr-0.6b", l),
                "Qwen3-ASR 必须会 {l:?}"
            );
        }
    }

    #[test]
    fn sensevoice_speaks_the_five_languages_its_card_lists() {
        let langs = family_languages("sensevoice-small");
        for l in [
            TextLanguage::Chinese,
            TextLanguage::English,
            TextLanguage::Japanese,
            TextLanguage::Korean,
            TextLanguage::Yue,
        ] {
            assert!(family_supports_language("sensevoice-small", l), "{l:?}");
        }
        assert_eq!(langs.len(), 5);
    }

    #[test]
    fn a_pure_chinese_family_refuses_english_audio() {
        // ⚠️ **承重**：这一格红了 ⇒ ⇒ 纯中文 ASR 就会硬转写出胡话。
        assert!(!family_supports_language(
            "paraformer-zh",
            TextLanguage::English
        ));
        assert!(family_supports_language(
            "paraformer-zh",
            TextLanguage::Chinese
        ));
    }

    #[test]
    fn an_unknown_family_does_not_claim_a_capability() {
        // ⚠️ 「规格缺失」⇒ ⇒ 空表 ⇒ ⇒ 不许瞎说它会什么 ⇒ ⇒ 但也不误拒。
        assert!(family_languages("no-such-asr-family").is_empty());
        assert!(official_language_tags("no-such-asr-family").is_empty());
        assert!(family_supports_language(
            "no-such-asr-family",
            TextLanguage::English
        ));
    }

    #[test]
    fn the_request_hint_is_the_only_source_of_truth_for_audio() {
        // ⚠️ **音频里没有语种字段** ⇒ ⇒ 这一格只能信请求 ⇒ ⇒ 没给 ⇒ 未知。
        assert_eq!(resolve_requested_language(None), TextLanguage::Unknown);
        assert_eq!(
            resolve_requested_language(Some("en-US")),
            TextLanguage::English
        );
        assert_eq!(
            resolve_requested_language(Some("  ")),
            TextLanguage::Unknown
        );
        // ⚠️ 不认识的提示 ⇒ ⇒ 未知（**不许猜成中文**）。
        assert_eq!(
            resolve_requested_language(Some("ru")),
            TextLanguage::Unknown
        );
    }

    #[test]
    fn the_guard_refuses_loudly_instead_of_transcribing_gibberish() {
        let err = ensure_family_can_understand("paraformer-zh", Some("en"))
            .expect_err("a pure-Chinese family must refuse English audio");
        assert!(err.contains("cannot understand"), "{err}");
        assert!(err.contains("sensevoice-small"), "要说清该换哪一族：{err}");
        // 中文 ⇒ ⇒ 放行。
        assert_eq!(
            ensure_family_can_understand("paraformer-zh", Some("zh")),
            Ok(TextLanguage::Chinese)
        );
        // ⚠⚠⚠ **没有提示 ⇒ ⇒ 单语族拒绝**（2026-12-10 第三刀：用户逐字裁决）
        // ⇒ ⇒ 「纯中文族」**也是**单语族 ⇒ ⇒ 同一句规矩（不许给某一族开后门）。
        let err = ensure_family_can_understand("paraformer-zh", None)
            .expect_err("单语族不许接一个没声明语种的请求");
        assert!(err.contains("only understands"), "{err}");
        assert!(err.contains("language=zh"), "要说清请递什么：{err}");
        // ⚠️ **多语族没给提示 ⇒ ⇒ 照旧放行**（老行为逐字不变）。
        assert_eq!(
            ensure_family_can_understand("sensevoice-small", None),
            Ok(TextLanguage::Unknown)
        );
        // ⚠️ **未知家族不许误拒**。
        assert_eq!(
            ensure_family_can_understand("no-such-asr-family", Some("en")),
            Ok(TextLanguage::English)
        );
    }

    /// ⚠ **`.en` 那一版排在多语版后面**（排序口径）。
    #[test]
    fn the_english_only_variant_is_ranked_after_the_multilingual_one() {
        assert!(
            family_preference("whisper-small") < family_preference("whisper-tiny.en"),
            "多语版优先（它什么都会）"
        );
        // ⚠ **默认腿不变** ⇒ ⇒ sensevoice／whisper 仍在 qwen3-asr 前面。
        assert!(family_preference("sensevoice-small") < family_preference("qwen3-asr-0.6b"));
    }

    /// ⚠⚠⚠ **单语族 ＋ 没声明语种 ⇒ ⇒ 推理前拒绝**（2026-12-10 第三刀）。
    ///
    /// ⚠ **为什么这一格承重**：`.en` 那一族的语种检测头**只可能**吐
    /// `<|en|>` ⇒ ⇒ 它**自信地错** ⇒ ⇒ 此前转出来的是**胡话**（HTTP
    /// **200** ⇒ ⇒ 失败长得像成功）⇒ ⇒ 这一格红了 ⇒ ⇒ 那一格就会回到
    /// 「转出胡话」。
    #[test]
    fn a_monolingual_family_refuses_an_undeclared_language() {
        // ⚠ **判据来自官方清单的长度**（真源）⇒ ⇒ 不许按名字判。
        assert!(family_is_monolingual("whisper-tiny.en"));
        assert!(family_is_monolingual("paraformer-zh"));
        assert!(!family_is_monolingual("whisper-small"));
        assert!(!family_is_monolingual("sensevoice-small"));
        assert!(!family_is_monolingual("cohere-transcribe-2.0"));
        assert!(
            !family_is_monolingual("no-such-asr-family"),
            "规格缺失 ≠ 单语族 ⇒ ⇒ 不许误拒"
        );
        // ⚠ **没声明 ⇒ ⇒ 拒绝**（且说清请递什么）。
        let err = ensure_family_accepts_request("whisper-tiny.en", TextLanguage::Unknown, None)
            .expect_err("单语族不许接一个没声明语种的请求");
        assert!(err.contains("only understands"), "{err}");
        assert!(err.contains("英文"), "要说清它只会什么：{err}");
        assert!(err.contains("language=en"), "要说清该怎么改：{err}");
        // ⚠ **多语族没声明 ⇒ ⇒ 放行**（老行为逐字不变 ⇒ ⇒ 不许误拒）。
        assert!(ensure_family_accepts_request("whisper-small", TextLanguage::Unknown, None).is_ok());
        assert!(ensure_family_accepts_request("sensevoice-small", TextLanguage::Unknown, None).is_ok());
        // ⚠ **声明了它会的那一种 ⇒ ⇒ 放行**（任意写法都收）。
        assert!(
            ensure_family_accepts_request("whisper-tiny.en", TextLanguage::English, Some("en")).is_ok()
        );
        assert!(
            ensure_family_accepts_request("whisper-tiny.en", TextLanguage::English, Some("en-US")).is_ok()
        );
        assert!(
            ensure_family_accepts_request("paraformer-zh", TextLanguage::Chinese, Some("zh")).is_ok()
        );
    }

    /// ⚠⚠ **词表外的那一种声明也要判**（不许把「声明了但我们不认」当成
    /// 「没声明」）。
    #[test]
    fn a_declared_language_outside_the_vocabulary_is_still_judged() {
        // ⚠ **只英那一族 ＋ 声明了俄语** ⇒ ⇒ 拒绝（它不会俄语）。
        let err = ensure_family_accepts_request("whisper-tiny.en", TextLanguage::Unknown, Some("ru"))
            .expect_err("只英的模型不会俄语");
        assert!(err.contains("declared 'ru'"), "{err}");
        // ⚠ **多语版 ＋ 俄语**（官方清单里**有**俄语 ⇒ ⇒ 99 枚语言 token）
        // ⇒ ⇒ 放行（老行为逐字不变）。
        assert!(official_language_tags("whisper-small").contains(&"ru"));
        assert!(
            ensure_family_accepts_request("whisper-small", TextLanguage::Unknown, Some("ru")).is_ok()
        );
    }

    /// ⚠⚠ **未知家族不许因为「单语族」那一格被误拒**（规格缺失 ≠ 单语）。
    #[test]
    fn an_unknown_family_is_never_treated_as_a_monolingual_one() {
        assert!(ensure_family_accepts_request("no-such-asr-family", TextLanguage::Unknown, None).is_ok());
        assert!(ensure_family_accepts_request("no-such-asr-family", TextLanguage::Unknown, Some("ru")).is_ok());
        // ⚠ **空表 ⇒ ⇒ 放行**（老规矩：不许因为查不到就拒）。
        assert!(family_accepts_request("no-such-asr-family", TextLanguage::English));
    }
}
