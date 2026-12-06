//! Shared tokenization for the VoxCPM family (gen 1 = 0.5B / 1.5, gen 2 = 2B).
//!
//! **Upstream has exactly ONE tokenize path for all three generations**:
//! `src/voxcpm/model/utils.py::mask_multichar_chinese_tokens`, wired into
//! `src/voxcpm/model/voxcpm.py` (gen 1) **and** `src/voxcpm/model/voxcpm2.py`
//! (gen 2). That wrapper:
//!
//! * calls `tokenizer.tokenize(text)` ⇒ HF's fast `tokenize()` runs with
//!   `add_special_tokens=False` (transformers 4.36 → 5.17 all agree) ⇒
//!   **no `<s>`** — and the tokenizer.json post-processor is never reached;
//! * splits a token whose **marker-stripped** form is a multi-character
//!   Chinese vocab entry into single characters — the set is built from the
//!   **raw** vocab keys, so the CJK range is **4E00–9FFF** (Unified only).
//!
//! ⚠️ **The weights repo also ships `tokenization_voxcpm2.py`** (HF
//! `openbmb/VoxCPM2`) — a convenience wrapper for *downstream* frameworks
//! (vLLM & co). It inherits `LlamaTokenizerFast`, so `encode()`/`__call__`
//! run with `add_special_tokens=True` ⇒ **it prepends `<s>`**, and it splits
//! with the **wide** CJK range. Its own docstring says "VoxCPM2 was trained
//! with `mask_multichar_chinese_tokens`" — i.e. it is a downstream helper,
//! **not** the training/inference path, and upstream `core.py` never imports
//! it. Following it shifts every gen-2 sequence by one token ⇒ the model
//! reads positions it was never trained on.
//!
//! ⇒ ⇒ **the product path is the upstream one** (`from_file`): no BOS, CJK
//! Unified only, identical for all three generations. The HF convenience
//! semantics stay available as `from_file_hf_convenience` — for the A/B
//! experiment and as documentation, not as the default.
//!
//! ⚠️ **Why the split matters**: upstream's own docs call the un-split
//! token the cause of "garbled Chinese audio output" — the model receives
//! multi-character tokens it was never trained on.

use std::collections::HashMap;
use std::path::Path;

use tokenizers::Tokenizer;

/// Which CJK blocks count as "Chinese" for the multi-character split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CjkRange {
    /// **Upstream's inference path** (`mask_multichar_chinese_tokens`, used by
    /// gen 1 *and* gen 2): the CJK Unified block only (`4E00..9FFF`) — the
    /// set is built from the **raw** vocab keys, so a token only splits when
    /// its marker-stripped form is itself a vocab entry.
    Basic,
    /// **The HF convenience module's** (`tokenization_voxcpm2.py`, shipped in
    /// the weights repo for downstream frameworks): CJK Unified + Ext-A +
    /// compatibility ideographs + Ext-B, and it splits a marker-prefixed
    /// entry even when its marker-stripped form is **not** a vocab entry.
    Wide,
}

/// **Whether the sequence starts with BOS (`<s>`)**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BosPolicy {
    /// **No BOS** — upstream's inference path for all three generations
    /// (`tokenizer.tokenize(text)` runs with `add_special_tokens=False`).
    None,
    /// **With BOS** — the HF convenience module only (`encode()` /
    /// `__call__` default to `add_special_tokens=True` ⇒ the tokenizer.json
    /// post-processor prepends `<s>`).
    Add,
}

pub fn is_cjk(c: char, range: CjkRange) -> bool {
    match range {
        CjkRange::Basic => matches!(c as u32, 0x4E00..=0x9FFF),
        CjkRange::Wide => matches!(
            c as u32,
            0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF | 0x20000..=0x2A6DF
        ),
    }
}

/// The tokenizer wrapper both generations share.
#[derive(Debug)]
pub struct VoxCpmTokenizer {
    tokenizer: Tokenizer,
    /// token id ⇒ per-character ids (upstream's split map).
    ///
    /// `pub(crate)`: the gen-2 module's own criteria read it directly, and
    /// a shared wrapper must expose one split map to both generations.
    pub(crate) split_map: HashMap<u32, Vec<u32>>,
    /// Whether the encoded sequence starts with `<s>`.
    bos: BosPolicy,
}

impl VoxCpmTokenizer {
    /// **Upstream's inference path — the one the weights were trained and
    /// shipped with** (`mask_multichar_chinese_tokens`): **no BOS**, CJK
    /// Unified only. Upstream uses this *same* wrapper for gen 1 and gen 2
    /// (`core.py` never imports the HF convenience module) ⇒ ⇒ all three
    /// generations tokenize identically.
    pub fn from_file(path: &Path) -> Result<Self, String> {
        Self::from_file_with(path, CjkRange::Basic, BosPolicy::None)
    }

    /// **The HF convenience module's semantics** (`tokenization_voxcpm2.py`
    /// from the `openbmb/VoxCPM2` weights repo): **with BOS** (its
    /// `encode()`/`__call__` run with `add_special_tokens=True`) and the
    /// **wide** CJK range.
    ///
    /// ⚠️ **Not upstream's inference path** — its own docstring says the model
    /// "was trained with `mask_multichar_chinese_tokens`". Kept for the A/B
    /// experiment and as documentation of the difference; the product path
    /// uses `Self::from_file`.
    pub fn from_file_hf_convenience(path: &Path) -> Result<Self, String> {
        Self::from_file_with(path, CjkRange::Wide, BosPolicy::Add)
    }
    pub fn from_file_with(
        path: &Path,
        range: CjkRange,
        bos: BosPolicy,
    ) -> Result<Self, String> {
        let tokenizer = Tokenizer::from_file(path)
            .map_err(|e| format!("failed to load {}: {e}", path.display()))?;
        let vocab = tokenizer.get_vocab(true);
        let unk = vocab.get("<unk>").copied();

        // Upstream `_build_split_map` (gen 2) / `multichar_tokens` (gen 1):
        // judge the token **after** stripping the SentencePiece marker, then
        // expand it with the plain character ids. Judging the raw token
        // misses every `▁中文`-style entry (the marker is not CJK), and the
        // model then receives multi-character tokens it was never trained on.
        let mut split_map = HashMap::new();
        for (token, &id) in vocab.iter() {
            let clean: String = token.chars().filter(|&c| c != '\u{2581}').collect();
            if clean.chars().count() < 2 || !clean.chars().all(|c| is_cjk(c, range)) {
                continue;
            }
            // Gen 1's set is built from the **raw** vocab keys, so a token
            // splits only when its marker-stripped form is itself an entry.
            if range == CjkRange::Basic && !vocab.contains_key(&clean) {
                continue;
            }
            let mut expansion = Vec::with_capacity(clean.chars().count());
            let mut expandable = true;
            for ch in clean.chars() {
                match vocab.get(&ch.to_string()) {
                    Some(&char_id) if Some(char_id) != unk => expansion.push(char_id),
                    _ => {
                        expandable = false;
                        break;
                    }
                }
            }
            if expandable {
                split_map.insert(id, expansion);
            }
        }
        Ok(Self {
            tokenizer,
            split_map,
            bos,
        })
    }

    /// Upstream `CharTokenizerWrapper.__call__`: the multi-character Chinese
    /// tokens are expanded per character, and **the BOS presence follows the
    /// wrapper's own policy**.
    pub fn encode_ids(&self, text: &str) -> Result<Vec<u32>, String> {
        // ⚠️ **BOS 只有上游那一种口径**（2026-12-07 逐字核对）：
        // 上游三代都走 `mask_multichar_chinese_tokens` ⇒ `tokenizer.tokenize(text)`
        // ⇒ HF fast `tokenize()` 一律 `add_special_tokens=False` ⇒ **无 BOS**。
        // 给 gen 1 加 BOS（按 tokenizer.json 的 post_processor 推）⇒ ⇒ 序列整体
        // 错位一位 ⇒ 读到了训练时没见过的位置；给 gen 2 加 BOS（按 HF 便利模块
        // `tokenization_voxcpm2.py` 推）⇒ ⇒ 同样的错位 ⇒ 真权重下输出被截断
        //（0.96 s / rms 0.0020，而同一句的 gen 1 是 4.56 s / rms 0.0426）。
        let add_special_tokens = self.bos == BosPolicy::Add;
        let encoding = self
            .tokenizer
            .encode(text, add_special_tokens)
            .map_err(|e| format!("tokenization failed: {e}"))?;
        let ids = encoding.get_ids();
        let mut out = Vec::with_capacity(ids.len());
        for &id in ids.iter() {
            match self.split_map.get(&id) {
                Some(expansion) => out.extend_from_slice(expansion),
                None => out.push(id),
            }
        }
        Ok(out)
    }
}

#[cfg(all(test, feature = "voxcpm"))]
mod tests {
    use super::*;

    /// A mini `tokenizer.json`: the same `TemplateProcessing` post-processor
    /// the upstream repos ship (it prepends `<s>`), a pure multi-character
    /// CJK entry (`你好`), and a `▁`-prefixed entry whose marker-stripped
    /// form is **not** a vocab entry (`▁你好世界` → `你好世界`).
    const MINI_TOKENIZER_JSON: &str = r#"{
        "version": "1.0",
        "truncation": null,
        "padding": null,
        "added_tokens": [
            {"id": 0, "content": "<unk>", "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true},
            {"id": 5, "content": "<s>", "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true}
        ],
        "normalizer": null,
        "pre_tokenizer": null,
        "post_processor": {
            "type": "TemplateProcessing",
            "single": [{"SpecialToken": {"id": "<s>", "type_id": 0}}, {"Sequence": {"id": "A", "type_id": 0}}],
            "pair": [],
            "special_tokens": {"<s>": {"id": "<s>", "ids": [5], "tokens": ["<s>"]}}
        },
        "decoder": null,
        "model": {
            "type": "WordPiece",
            "vocab": {"<unk>": 0, "你": 1, "好": 2, "你好": 3, "hello": 4, "▁你好世界": 6, "世": 7, "界": 8},
            "unk_token": "<unk>",
            "continuing_subword_prefix": "++",
            "max_input_chars_per_word": 100
        }
    }"#;

    fn write_mini_tokenizer(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("neuron-voxcpm-tok-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tokenizer.json");
        std::fs::write(&path, MINI_TOKENIZER_JSON).unwrap();
        path
    }

    /// **三代共用上游那一条 tokenize 路径** —— 上游 `core.py` 对 gen 2 也
    /// 不引用 HF 便利模块 ⇒ ⇒ 三代的 ids 必须逐字相同，且**都不带 BOS**。
    ///
    /// ⚠️ **这一条推翻过两个错误假设**：
    /// * 「tokenizer.json 的 post_processor 会加 `<s>`」⇒ ⇒ 按它给 gen 1
    ///   加了 BOS ⇒ ⇒ 序列整体错位一位 ⇒ 读到训练时没见过的位置；
    /// * 「HF 权重仓里那份 `tokenization_voxcpm2.py` 就是上游口径」⇒ ⇒
    ///   给 gen 2 加了 BOS ⇒ ⇒ 真权重下输出被截断（0.96 s / rms 0.0020，
    ///   而同一句的 gen 1 是 4.56 s / rms 0.0426）。
    #[test]
    fn all_generations_share_the_upstream_tokenize_path() {
        let path = write_mini_tokenizer("nobos");
        let tok = VoxCpmTokenizer::from_file(&path).expect("tokenizer loads");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        let ids = tok.encode_ids("hello").expect("encode");
        assert!(
            ids.first() != Some(&5),
            "上游口径的序列不许以 <s> 开头（tokenize() 一律 add_special_tokens=False）：{ids:?}"
        );
        assert_eq!(ids, vec![4], "只有那一个词");
    }
    /// **只有 HF 便利模块那份才带 BOS** —— `tokenization_voxcpm2.py`
    /// （随 `openbmb/VoxCPM2` 权重发布，给 vLLM 之类下游用）继承
    /// `LlamaTokenizerFast` ⇒ `encode()`/`__call__` 默认
    /// `add_special_tokens=True` ⇒ ⇒ 走 tokenizer.json 的 post-processor
    /// ⇒ ⇒ 序列以 `<s>` 开头。
    ///
    /// ⚠️ 它**不是**上游推理口径（上游 `core.py` 根本不 import 它，它自己的
    /// docstring 也写「was trained with `mask_multichar_chinese_tokens`」）⇒
    /// ⇒ 产品路径不许走它，只保留它做对照与 A/B。
    #[test]
    fn hf_convenience_module_is_the_only_one_with_bos() {
        let path = write_mini_tokenizer("bos");
        let upstream = VoxCpmTokenizer::from_file(&path).expect("tokenizer loads");
        let convenience = VoxCpmTokenizer::from_file_hf_convenience(&path)
            .expect("convenience tokenizer loads");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());

        assert_eq!(
            convenience.encode_ids("hello").expect("encode"),
            vec![5, 4],
            "HF 便利模块的序列以 <s> 开头"
        );
        assert_eq!(
            upstream.encode_ids("hello").expect("encode"),
            vec![4],
            "上游口径不许带 BOS"
        );
    }
    /// **Multi-character Chinese tokens are split** —— upstream's
    /// `mask_multichar_chinese_tokens` splits `你好` into `你` + `好`;
    /// the model was trained on the split form. Same for all generations.
    #[test]
    fn all_generations_split_multichar_cjk() {
        let path = write_mini_tokenizer("split");
        let tok = VoxCpmTokenizer::from_file(&path).expect("tokenizer loads");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        let ids = tok.encode_ids("你好").expect("encode");
        assert_eq!(ids, vec![1, 2], "你好 must become 你 + 好");
        // Non-CJK tokens pass through unchanged.
        let ids = tok.encode_ids("hello").expect("encode");
        assert_eq!(ids, vec![4]);
    }
    /// **上游的拆分集合按原始词表键建** ⇒ ⇒ 一个 `▁`-前缀条目的
    /// marker-stripped 形式**若不是词表条目**，上游不拆（HF 便利模块会拆）。
    #[test]
    fn upstream_leaves_a_marker_entry_whose_clean_form_is_absent() {
        let path = write_mini_tokenizer("ranges");
        let upstream = VoxCpmTokenizer::from_file(&path).expect("upstream tokenizer");
        let convenience = VoxCpmTokenizer::from_file_hf_convenience(&path)
            .expect("convenience tokenizer");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());

        // `▁你好世界` → clean `你好世界`, which is NOT a vocab entry ⇒ 上游不拆.
        let ids = upstream.encode_ids("▁你好世界").expect("encode");
        assert_eq!(ids, vec![6], "上游: clean 形式不是词表条目 ⇒ 不拆");

        // HF 便利模块按 wide 范围拆它（它不要求 clean 形式在词表里）。
        let ids = convenience.encode_ids("▁你好世界").expect("encode");
        assert_eq!(ids, vec![5, 1, 2, 7, 8], "HF 便利模块: wide 范围会拆");
    }
    /// 上游 Python 那一段（逐字抄 `src/voxcpm/model/utils.py`）。
    const UPSTREAM_PY: &str = r#"
import json, sys
from transformers import LlamaTokenizerFast
tok = LlamaTokenizerFast.from_pretrained(sys.argv[1])
multichar_tokens = {t for t in tok.vocab.keys() if len(t) >= 2 and all("\u4e00" <= c <= "\u9fff" for c in t)}
def upstream_tokenize(text):
    tokens = tok.tokenize(text)
    processed = []
    for t in tokens:
        clean = t.replace("\u2581", "")
        if clean in multichar_tokens:
            processed.extend(list(clean))
        else:
            processed.append(t)
    return processed
texts = json.loads(sys.argv[2])
out = []
for text in texts:
    ids = tok.convert_tokens_to_ids(upstream_tokenize(text))
    out.append({"text": text, "ids": ids, "has_bos": (1 in ids)})
print(json.dumps(out, ensure_ascii=False))
"#;

    /// 跑上游 Python 那段，拿它的逐字 ids。
    fn upstream_python_ids(tokenizer_dir: &std::path::Path, texts: &[&str]) -> Option<Vec<Vec<u32>>> {
        let script = std::env::temp_dir().join(format!("neuron-upstream-tokenize-{}.py", uuid::Uuid::new_v4()));
        std::fs::write(&script, UPSTREAM_PY).expect("write upstream py");
        let payload = serde_json::to_string(&texts).expect("json");
        let out = std::process::Command::new("python")
            .arg(&script)
            .arg(tokenizer_dir)
            .arg(&payload)
            .output()
            .ok()?;
        let _ = std::fs::remove_file(&script);
        if !out.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        let parsed: Vec<serde_json::Value> = serde_json::from_str(&stdout).ok()?;
        Some(
            parsed
                .iter()
                .map(|v| {
                    v["ids"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_u64().map(|n| n as u32))
                                .collect::<Vec<u32>>()
                        })
                        .unwrap_or_default()
                })
                .collect(),
        )
    }

    /// **Rust 的 tokenization 必须与上游 Python 逐字一致 —— 三代都要**。
    ///
    /// ⚠️ 覆盖两件事：**BOS 的有无** ＋ **多字 CJK 是否逐字拆**；而且必须
    /// **三代各跑一遍**：gen 2 的 tokenizer.json 与 gen 1 的不是同一份文件
    /// （词表 73450 vs 73448），只有真跑才知道它们的 ids 是否仍逐字一致。
    #[test]
    #[ignore = "需要本机 python + transformers ＋ 真 tokenizer.json"]
    fn upstream_python_parity() {
        let models_root = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default())
            .join(".neuron")
            .join("models")
            .join("tts");
        let dirs = ["voxcpm-0.5b", "voxcpm-1.5", "voxcpm2"];
        let texts = [
            "你好，这是 VoxCPM1.5 的合成测试。",
            "你好世界",
            "hello world",
            "声纹克隆与长文本合成。",
        ];
        let mut checked = 0usize;
        for dir in dirs {
            let model_root = models_root.join(dir);
            let tokenizer_path = model_root.join("tokenizer.json");
            if !tokenizer_path.exists() {
                eprintln!("跳过：真 tokenizer.json 不在 {}", tokenizer_path.display());
                continue;
            }
            let tok = VoxCpmTokenizer::from_file(&tokenizer_path).expect("tokenizer loads");
            let Some(upstream) = upstream_python_ids(&model_root, &texts) else {
                eprintln!("跳过：本机没有可用的 python/transformers");
                return;
            };
            for (text, expected) in texts.iter().zip(upstream.iter()) {
                let mine = tok.encode_ids(text).expect("encode");
                assert_eq!(
                    &mine, expected,
                    "{dir} 的 tokenization 必须与上游 Python 逐字一致（文本：{text}）"
                );
            }
            checked += 1;
        }
        assert!(checked > 0, "至少要核到一代，否则这一格是空的");
    }
}
