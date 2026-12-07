//! 探针：把「成对构造」的三种写法逐 token 打出来（Rust 侧 tokenizers crate 的真实产出）。
//!
//! ```bash
//! cargo run --example _probe_rerank_pair_ids --features candle --offline -- <tokenizer.json>
//! ```
//!
//! ⚠️ 这一跑的要点：**成对分隔符**到底长什么样 ——
//! 上游口径是 `<s> A </s> </s> B </s>`（两个 </s>），
//! 而「各自 encode 再拼接」得到的是 `<s> A </s> <s> B </s>`（多一个 <s>、少一个 </s>）。

use tokenizers::Tokenizer;

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: _probe_rerank_pair_ids <tokenizer.json>");
    let tok = Tokenizer::from_file(&path).expect("load tokenizer");
    println!("vocab_size={}", tok.get_vocab_size(true));
    println!("unk_id={:?}", tok.token_to_id("<unk>"));
    for s in [
        "中国的首都在哪里",
        "中国的首都是北京。",
        "苹果是一种水果。",
        "What is the capital of China?",
    ] {
        let single = tok.encode(s, true).expect("encode single");
        println!("SINGLE {s:?}");
        println!("   ids   = {:?}", single.get_ids());
        println!("   tokens= {:?}", single.get_tokens());
        println!("   types = {:?}", single.get_type_ids());

        let dual = tok.encode((s, "DOC"), true).expect("encode dual");
        println!("DUAL   {s:?} + DOC");
        println!("   ids   = {:?}", dual.get_ids());
        println!("   tokens= {:?}", dual.get_tokens());
        println!("   types = {:?}", dual.get_type_ids());
    }
}
