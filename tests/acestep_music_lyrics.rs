//! ACE-Step 歌词链的**权重无关**回归闸。
//!
//! 金标：官方 PyTorch 参照侧产出的 58 个歌词 token
//! （fixtures/acestep-music-lyrics-golden.json，来源 models/lyrics_utils）。
//!
//! 这道闸钉住四件事：结构标签行、语种判定、汉字到拼音的转写、BPE 切分。
//! **不需要任何权重** ⇒ ⇒ CI 可跑 ⇒ ⇒ 「中文歌词这条路通不通」与
//! 「8 GB 权重在不在盘上」解耦。
//!
//! 语种判定有一处**有记录的偏离**：上游用 py3langid，本仓用
//! 「行内含 CJK 汉字 ⇒ zh，否则 en」的确定性启发式。
//! 参照侧逐行实测过（6 行逐行全等）⇒ ⇒ 该偏离对这段歌词不可分辨。

#![cfg(feature = "candle")]

use neuron_lib::music::acestep::lyrics::tokenize_lyrics;

fn golden() -> (String, Vec<u32>) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/acestep-music-lyrics-golden.json"
    );
    let raw = std::fs::read_to_string(path).expect("读歌词金标");
    let v: serde_json::Value = serde_json::from_str(&raw).expect("解析歌词金标");
    let lyrics = v["lyrics"].as_str().expect("金标有 lyrics").to_string();
    let tokens: Vec<u32> = v["tokens"]
        .as_array()
        .expect("金标有 tokens")
        .iter()
        .map(|x| x.as_u64().expect("token 是整数") as u32)
        .collect();
    (lyrics, tokens)
}

#[test]
fn lyric_tokens_match_official_golden() {
    let (lyrics, tokens) = golden();
    let lines: Vec<&str> = lyrics.split('\n').collect();
    let got = tokenize_lyrics(&lines).expect("歌词分词");
    assert_eq!(
        got.len(),
        tokens.len(),
        "歌词 token 长度与官方金标不符：got={} want={}\ngot={:?}\nwant={:?}",
        got.len(),
        tokens.len(),
        got,
        tokens
    );
    assert_eq!(got, tokens, "歌词 token 与官方金标逐字不符");
}

#[test]
fn chinese_line_is_transliterated_to_tone3_pinyin() {
    use neuron_lib::music::acestep::lyrics::LyricTokenizer;
    let tok = LyricTokenizer::from_builtin().expect("装载歌词分词器");
    let got = tok.transliterate_chinese("夜色落在窗台");
    assert_eq!(
        got, "ye4se4luo4zai4chuang1tai2",
        "汉字到 TONE3 拼音的转写与官方 pypinyin 口径不符"
    );
}

#[test]
fn structure_line_is_encoded_as_english_tag() {
    use neuron_lib::music::acestep::lyrics::LyricTokenizer;
    let tok = LyricTokenizer::from_builtin().expect("装载歌词分词器");
    // 上游：结构标签行按 en 编码 ⇒ [259] 是 [en] 的起始 token
    let ids = tok.encode("[verse]", "en").expect("编码结构标签");
    assert_eq!(ids.first().copied(), Some(259));
    // 同一行若按 zh 编码会得到 [zh-cn] 前缀（5023）⇒ ⇒ 语种判定真的在分流
    let ids_zh = tok.encode("[verse]", "zh").expect("编码结构标签");
    assert_eq!(ids_zh.first().copied(), Some(5023));
}

#[test]
fn chinese_line_token_ids_match_official_line() {
    use neuron_lib::music::acestep::lyrics::LyricTokenizer;
    let tok = LyricTokenizer::from_builtin().expect("装载歌词分词器");
    let ids = tok.encode("夜色落在窗台", "zh").expect("编码中文行");
    assert_eq!(
        ids,
        vec![5023, 4676, 4832, 4884, 4597, 2719, 566, 4496, 4776],
        "中文行的 token 序列与官方金标不符"
    );
}
