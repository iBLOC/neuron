//! **Ming-3.0-tts-0.5B 的支持面判据**（2026-12-13 那一刀）。
//!
//! 这一刀把这一族补进三张登记表（模型枚举／能力目录／下载目录）＋模型库
//! 下载链 ⇒ ⇒ 下面这几条把「补齐了」这件事**钉住**（不是靠人读代码）：
//!
//! ❶ **目录面** —— 模型枚举里有它，且两条仓地址（ModelScope ＋ HF）都在；
//! ❷ **能力面** —— 引擎实现 ＝ `burn`，输入 text、输出 audio、api_style ＝
//!    `openai_audio`；
//! ❸ **下载面** —— 白名单**只**留那四件（`config.json`／`tokenizer.json`／
//!    `model.safetensors`／`campplus.onnx`）⇒ ⇒ 那个 390 KB 的 PDF ＋
//!    figures ＋ README **一个都不下**；
//! ❹ **负控** —— 只靠扩展名粗口径会**只**留下 `model.safetensors`（三件
//!    被削掉）⇒ ⇒ 这就是「清单优先」那条次序存在的理由；
//! ❺ **登记面与加载面同一把尺** —— 必需文件逐字引用加载面的常量。

use neuron_lib::capabilities::catalog::default_capabilities;
use neuron_lib::models::plan::{DownloadPlan, PlannedFile};
use neuron_lib::models::registry::EngineType;
use neuron_lib::models::source::required_files_for_model;
use neuron_lib::models::supported::SupportedModel;

/// **这一族的 id** —— 运行时侧全用它（预算表／语种表／懒注册／目录名）。
const ID: &str = "ming3";

/// **官方仓的文件清单**（ModelScope 与 HF 两边逐字实测 2026-12-13，
/// sha256 逐字节相同）—— 下载面**只**该留其中四件。
fn upstream_repo_files() -> Vec<PlannedFile> {
    let f = |p: &str, s: u64| PlannedFile {
        path: p.to_string(),
        size: s,
        // ⚠️ **摘要**（2026-12-17）—— 源给了才有 ⇒ ⇒ 这一族按「没摘要」记
        // ⇒ ⇒ 判定落进「下完但不校验」那一格（不许报成校验通过）。
        sha256: None,
    };
    vec![
        f("campplus.onnx", 28_303_423),
        f("config.json", 4_754),
        f("model.safetensors", 2_959_055_504),
        f("tokenizer.json", 11_431_389),
        f("Ming-3.0-tts-0.5B-TDS2026.pdf", 390_569),
        f("README.md", 54_759),
        f("configuration.json", 51),
        f("vocab.json", 2_776_833),
        f("merges.txt", 1_671_853),
        f("tokenizer_config.json", 16_260),
        f("special_tokens_map.json", 2_726),
        f("added_tokens.json", 1_785),
        f("figures/ming_3.0_tts.png", 629_806),
        f("figures/ant-bailing.png", 58_712),
    ]
}

/// **❶ 目录面** —— 模型枚举里有它，且两条仓地址都在。
#[test]
fn the_model_enum_lists_the_family_with_both_hubs() {
    let model = SupportedModel::ALL
        .iter()
        .copied()
        .find(|m| m.id() == ID)
        .expect("ming3 must be in the model enum");
    assert!(matches!(model.engine(), EngineType::Tts));
    assert_eq!(model.engine_impl(), "burn");
    let refs: Vec<String> = model.sources().iter().map(|s| s.reference()).collect();
    assert_eq!(
        refs,
        vec![
            "modelscope:inclusionAI/Ming-3.0-tts-0.5b".to_string(),
            "huggingface:inclusionAI/Ming-3.0-tts-0.5B".to_string(),
        ],
        "两条地址都要在 —— 仓名尾巴的大小写不同（0.5b / 0.5B）"
    );
}

/// **❷ 能力面** —— 引擎实现、输入输出模态、api_style。
#[test]
fn the_capability_row_says_burn_and_openai_audio() {
    let rows = default_capabilities();
    let row = rows
        .iter()
        .find(|c| c.model_id == ID)
        .expect("ming3 must be in the capability catalog");
    assert_eq!(row.engine_impl, "burn");
    assert!(
        row.input_modalities.iter().any(|m| m.as_str() == "text_input"),
        "输入模态必须有 text_input"
    );
    assert!(
        row.output_modalities.iter().any(|m| m.as_str() == "audio_output"),
        "输出模态必须有 audio_output"
    );
    assert!(
        row.api_styles.iter().any(|s| s.as_str() == "openai-audio"),
        "api_style 必须是 openai-audio（`ApiStyle::openai_audio()` 的字面值）"
    );
}

/// **❸ 下载面** —— 白名单只留那四件，PDF／figures／README 一个都不下。
#[test]
fn the_download_whitelist_keeps_exactly_the_four_files() {
    for repo in [
        "inclusionAI/Ming-3.0-tts-0.5b",
        "inclusionAI/Ming-3.0-tts-0.5B",
    ] {
        let required = required_files_for_model(repo)
            .expect("the family must have a download whitelist");
        assert_eq!(required.len(), 4, "白名单必须点名四件：{required:?}");
        let plan = DownloadPlan::new(upstream_repo_files()).apply_engine_filters(repo, &["safetensors"]);
        let mut kept: Vec<String> = plan.files.iter().map(|f| f.path.clone()).collect();
        kept.sort();
        assert_eq!(
            kept,
            vec![
                "campplus.onnx".to_string(),
                "config.json".to_string(),
                "model.safetensors".to_string(),
                "tokenizer.json".to_string(),
            ],
            "repo={repo}：只该留那四件"
        );
        assert_eq!(
            plan.total_bytes(),
            28_303_423 + 4_754 + 2_959_055_504 + 11_431_389,
            "总量按过滤后算（进度条的分母不能是仓里所有字节）"
        );
    }
}

/// **❹ 负控** —— **没有白名单**时那些杂物**全都跟着下来**。
///
/// ⚠️ 扩展名粗口径的真实语义是「**剔掉同权重的替代格式**」⇒ ⇒ 它**不剔**
/// `config.json`／`tokenizer.json`／`campplus.onnx` ⇒ ⇒ **挡住那个 PDF ＋
/// figures ＋ README ＋ vocab/merges 的只有白名单** ⇒ ⇒ 白名单不是装饰。
#[test]
fn without_the_whitelist_the_junk_files_come_along() {
    let plan = DownloadPlan::new(upstream_repo_files()).filter_preferred(&["safetensors"]);
    let kept: Vec<&str> = plan.files.iter().map(|f| f.path.as_str()).collect();
    assert!(
        kept.contains(&"Ming-3.0-tts-0.5B-TDS2026.pdf"),
        "负控：那个 390 KB 的 PDF 会跟着下来"
    );
    assert!(
        kept.contains(&"figures/ming_3.0_tts.png"),
        "负控：figures 也会跟着下来"
    );
    assert!(
        kept.contains(&"README.md"),
        "负控：README 也会跟着下来"
    );
    assert!(
        kept.contains(&"config.json"),
        "粗口径**不剔**它（它只剔替代格式那种文件名）"
    );
}

/// **❺ 登记面与加载面同一把尺** —— 必需文件逐字引用加载面的常量。
#[test]
fn the_registration_ruler_is_the_loading_ruler() {
    #[cfg(feature = "ming3")]
    {
        let spec = neuron_lib::tts::required::tts_required_spec(ID)
            .expect("ming3 must have a required-files spec");
        assert_eq!(
            spec.required_files,
            neuron_lib::tts::ming3::runtime::REQUIRED_FILES,
            "登记面必须逐字引用加载面那一处的常量（两处不许各写一份）"
        );
        assert_eq!(
            spec.required_files,
            &["config.json", "tokenizer.json", "model.safetensors"]
        );
        // 预算表：这一族的内存预算（boot 注册 / 懒注册 / 目录判读三处同吃）。
        assert_eq!(
            neuron_lib::tts::TtsRuntimeRegistry::family_budget(ID),
            Some(7_000_000_000),
            "这一族的预算必须与 boot 注册那一处同数"
        );
    }
}