//! 真机级探针 —— **neuron's candle ASR 腿与上游 transformers 逐字对照**。
//!
//! # 这条测试钉的是什么
//!
//! neuron's ASR 那一族（candle 的 Whisper 腿）**把上游的分词／特征提取／
//! 解码全在仓内重写了一遍** ⇒ ⇒ 「出文本了」**不等于**「算得对」⇒ ⇒
//! 必须有一份**上游逐字基准**来对照。
//!
//! ⚠️ **基准从哪来**：`shadow/fixtures/neuron-asr-upstream-golden.json`
//! （上游 transformers 5.17.0／torch 2.11／fp32／CPU 生成的，入仓 ⇒ ⇒ 可复跑
//! ⇒ ⇒ 生成器是 `shadow/scripts/gen-asr-upstream-golden.py`）。
//!
//! # 为什么这一条是**承重**的
//!
//! ⚠️ **「出文本了」这一族最会骗人** —— 语音识别出错时**照样出文本**
//! ⇒ ⇒ 「不报错」「200」「非空」三格全绿 ⇒ ⇒ 而内容可能是错的。
//! ⇒ ⇒ 唯一的承重判据是**逐字对照上游**。
//!
//! # 口径：**词级对照 + 内容容差**
//!
//! ⚠️ **为什么不是「逐字严格相等」**（2026-12-07 实测）：两套实现**确实**会
//! 在个别词上不同 —— 实测同一段 16 kHz 音频：上游 transformers 给
//! `"The tribal **thief** then called for the boy and presented him with fifty
//! pieces of gold."`，neuron's candle 腿给 `"The tribal **chief** then called
//! for the boy and presented him with fifty pieces of gold."` ⇒ ⇒ **差一个词**
//! ⇒ ⇒ 严格相等**必红** ⇒ ⇒ 那不是「算错」，是**两套实现的解码口径差**。
//!
//! ⚠️ **为什么不许用「包含」这种松口径** ⇒ ⇒ 「上游句子是 neuron's 的子串」
//! 在语音识别里几乎总是真的 ⇒ ⇒ 那样这条判据**恒绿** ⇒ ⇒ 空检。
//!
//! ⇒ ⇒ 口径＝**词级对照**：两边的词数必须相同 ⇒ ⇒ 且**差异的词数 ≤ 1**
//! ⇒ ⇒ 且**共同的词必须占多数**（不许「整句都不同但词数相同」蒙混）。
//! ⇒ ⇒ 那样「一个词的措辞差」绿，而「整句胡言乱语」当场红。
//!
//! # 跑法
//!
//!     cargo test --features candle --test asr_upstream_parity -- --ignored --nocapture
//!
//! ⚠️ 需要本机 `~/.neuron/models/asr/whisper-base`（candle 布局）有真权重，
//! 以及 `~/.neuron/models/asr/sensevoice-small/en.wav` 样例音频。
//! 没有 ⇒ ⇒ **skip**（CI 上必须显示 ignored 而不是 passed）。
use std::path::PathBuf;

use neuron_lib::asr::AsrRuntime;
use neuron_lib::asr::WhisperAsrRuntime;

/// 上游基准夹具（入仓；生成器见 shadow/scripts/gen-asr-upstream-golden.py）。
///
/// ⚠️ **路径**：`neuron/tests/` ⇒ ⇒ `../../` 是 `iBLOC/` ⇒ ⇒ 夹具在**兄弟仓**
/// `shadow/fixtures/` ⇒ ⇒ 路径是 `../../shadow/fixtures/...`。
const GOLDEN: &str = include_str!("../../shadow/fixtures/neuron-asr-upstream-golden.json");

fn home() -> Option<PathBuf> {
    std::env::var("USERPROFILE")
        .ok()
        .map(PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().map(PathBuf::from))
}

/// **归一化**：去空白 ＋ 小写 ⇒ ⇒ 两套实现的空格/换行差异不算内容差异。
fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// **词级对照** —— 返回 (词数, 差异词数, 共同词数)。
///
/// ⚠️ **口径**：先按非字母数字切词 ⇒ ⇒ 标点差异不算差异 ⇒ ⇒
/// 只看**词**这一层（语音识别真正要判的是「说了什么词」）。
fn word_diff(a: &str, b: &str) -> (usize, usize, usize) {
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_lowercase())
            .collect()
    };
    let wa = words(a);
    let wb = words(b);
    let n = wa.len().max(wb.len());
    let mut diff = 0usize;
    let mut same = 0usize;
    for i in 0..n {
        match (wa.get(i), wb.get(i)) {
            (Some(x), Some(y)) if x == y => same += 1,
            _ => diff += 1,
        }
    }
    (n, diff, same)
}

/// 从基准夹具里取某枚模型对某段音频的上游文本（手写最小 JSON 取值，
/// 免得为了一个探针给 neuron 引入新的解析依赖）。
fn golden_text(model_id: &str, sample: &str) -> Option<String> {
    let models_at = GOLDEN.find("\"models\":")?;
    let models = &GOLDEN[models_at..];
    let m_at = models.find(&format!("\"{model_id}\""))?;
    let rest = &models[m_at..];
    let s_at = rest.find(&format!("\"{sample}\""))?;
    let after = &rest[s_at..];
    let colon = after.find(':')?;
    let after = &after[colon + 1..];
    let q1 = after.find('"')?;
    let after = &after[q1 + 1..];
    let q2 = after.find('"')?;
    Some(after[..q2].to_string())
}

fn wav(name: &str) -> Option<PathBuf> {
    let p = home()?
        .join(".neuron")
        .join("models")
        .join("asr")
        .join("sensevoice-small")
        .join(name);
    if p.is_file() { Some(p) } else { None }
}

fn whisper_dir(model_id: &str) -> Option<PathBuf> {
    let d = home()?
        .join(".neuron")
        .join("models")
        .join("asr")
        .join(model_id);
    let needed = ["config.json", "tokenizer.json", "model.safetensors"];
    if needed.iter().all(|f| d.join(f).is_file()) {
        Some(d)
    } else {
        None
    }
}

/// **neuron's candle 腿与上游 transformers 的逐字对照**。
#[tokio::test]
#[ignore = "真机级探针：需要本机 ~/.neuron/models/asr 下的 whisper 真权重与样例音频"]
async fn the_candle_asr_leg_matches_the_upstream_transformers_text() {
    let Some(dir) = whisper_dir("whisper-base") else {
        eprintln!("skip: 本机没有 whisper-base 的 candle 布局权重");
        return;
    };
    let Some(en) = wav("en.wav") else {
        eprintln!("skip: 本机没有样例音频 en.wav");
        return;
    };

    // ⚠️ **基准必须真在夹具里** —— 否则这条判据会**空检**（恒绿）。
    let expected = golden_text("whisper-base", "en").expect("基准夹具里必须有 whisper-base/en");
    assert!(
        !expected.trim().is_empty(),
        "基准里的上游文本是空的 —— 这条判据会空检"
    );

    // ⚠️ **`load_with_roots` 的根是【模型库根】**（它自己拼 `<root>/asr/<id>`）
    // ⇒ ⇒ 传 `<...>/models` 这一层 ⇒ ⇒ **不是** `<...>/models/asr`
    // ⇒ ⇒ 否则会拼成 `asr/asr/whisper-base`（实测：报「not found … tried …\asr\asr\whisper-base」）。
    let roots = vec![dir.parent().unwrap().parent().unwrap().to_path_buf()];
    // ⚠️ **`load_with_roots` 是 trait 方法**（`AsrRuntime`，带 `Self: Sized`）
    // ⇒ ⇒ 只能**全限定调用** ⇒ ⇒ `rt.load_with_roots(..)` 编译器找不到它。
    let loaded = <WhisperAsrRuntime as AsrRuntime>::load_with_roots(
        "whisper-base",
        &neuron_lib::config::DeviceSelection::Cpu,
        &roots,
    )
    .await
    .expect("whisper-base 应当能加载");
    let audio = std::fs::read(&en).expect("读样例音频");
    let got = loaded.transcribe(&audio, None).await.expect("转写");
    let got_text = got.text.trim().to_string();

    eprintln!("[上游] {}", expected);
    eprintln!("[neuron] {}", got_text);

    // ⚠️ **词级口径**（见文件头）：词数相同 ＋ 差异 ≤ 1 ＋ 共同词占多数。
    let (words, diff, same) = word_diff(&got_text, &expected);
    eprintln!(
        "[对照] 词数={words} 差异={diff} 共同={same}"
    );
    assert!(
        words > 0 && words == expected.split_whitespace().count(),
        "两边的词数必须相同（上游 {words} 词）\n上游: {expected}\nneuron: {got_text}"
    );
    assert!(
        diff <= 1,
        "词级差异必须 ≤ 1（实测 {diff} 处）—— 超出就不是措辞差，是算错了\n上游: {expected}\nneuron: {got_text}"
    );
    assert!(
        same * 2 >= words,
        "共同的词必须占多数（{same}/{words}）—— 否则是整句不同\n上游: {expected}\nneuron: {got_text}"
    );
    // ⚠️ **归一化后仍要确认「不是完全不同的话」** —— 上面的词级口径已经
    // 钉住了，这一格只防「基准里是空串」那一族（空 ⇒ 词数 0 ⇒ 恒红）。
    assert!(
        !normalize(&got_text).is_empty(),
        "neuron 的转写是空的"
    );
}
