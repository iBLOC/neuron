//! 放置面判据：**哪些块常驻、按需读命中、预算不足时怎么降级**。
//!
//! 这一份是**纯判据级**：不碰真权重、不碰 candle ⇒ ⇒ 在任何构建里都能跑
//! ⇒ ⇒ 「放置策略」这件事本身与后端无关。

use neuron_lib::placement::blocks::BlockKind;
use neuron_lib::placement::index::WeightIndex;
use neuron_lib::placement::policy::{plan, Degrade, PlacementPolicy};
use neuron_lib::placement::store::WeightStore;
use std::io::Write;
use std::path::Path;

/// 手写一个假 checkpoint（**不引 safetensors crate** ⇒ ⇒ 判据自己就是真源）。
///
/// 形状模仿 qwen2：词嵌入 ＋ 每层三个张量 ＋ 末层 norm，全部 F32。
fn write_fake_checkpoint(dir: &Path, layers: u32) {
    let mut tensors: Vec<(String, Vec<usize>, Vec<u8>)> = Vec::new();
    tensors.push((
        "model.embed_tokens.weight".to_string(),
        vec![4, 8],
        vec![0u8; 4 * 8 * 4],
    ));
    for i in 0..layers {
        tensors.push((
            format!("model.layers.{i}.self_attn.q_proj.weight"),
            vec![8, 8],
            vec![0u8; 8 * 8 * 4],
        ));
        tensors.push((
            format!("model.layers.{i}.self_attn.q_proj.bias"),
            vec![8],
            vec![0u8; 8 * 4],
        ));
        tensors.push((
            format!("model.layers.{i}.input_layernorm.weight"),
            vec![8],
            vec![0u8; 8 * 4],
        ));
    }
    tensors.push(("model.norm.weight".to_string(), vec![8], vec![0u8; 8 * 4]));

    let mut offset = 0u64;
    let mut header = String::from("{");
    for (i, (name, shape, data)) in tensors.iter().enumerate() {
        if i > 0 {
            header.push(',');
        }
        let start = offset;
        offset += data.len() as u64;
        let shape_txt: Vec<String> = shape.iter().map(|v| v.to_string()).collect();
        header.push_str(&format!(
            "\"{name}\":{{\"dtype\":\"F32\",\"shape\":[{}],\"data_offsets\":[{start},{offset}]}}",
            shape_txt.join(",")
        ));
    }
    header.push('}');

    let mut file = std::fs::File::create(dir.join("model.safetensors")).expect("create weights");
    file.write_all(&(header.len() as u64).to_le_bytes())
        .expect("write header len");
    file.write_all(header.as_bytes()).expect("write header");
    for (_, _, data) in &tensors {
        file.write_all(data).expect("write tensor data");
    }
}

fn fake_dir(layers: u32) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_fake_checkpoint(dir.path(), layers);
    dir
}

#[test]
fn index_reads_only_the_header_and_maps_every_tensor() {
    let dir = fake_dir(3);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    // 3 层 × 3 张量 ＋ 词嵌入 ＋ 末层 norm ＝ 11 个张量。
    assert_eq!(index.tensors.len(), 11);
    assert_eq!(index.data_start, 8 + index.header_len);
    // 数据区字节 = 各张量字节之和（**头本身不占数据区**）。
    let data_bytes: u64 = index.tensors.iter().map(|t| t.len).sum();
    assert_eq!(data_bytes, 128 + 3 * (256 + 32 + 32) + 32);
    assert_eq!(index.total_bytes(), data_bytes);
    // 偏移必须是**连续的**（本 fixture 里张量按写入顺序排列）。
    let mut expect = index.data_start;
    for t in &index.tensors {
        assert_eq!(t.offset, expect, "tensor {} offset", t.name);
        expect += t.len;
    }
    // 头里没有读数据 ⇒ ⇒ 文件比数据区大（头的部分没被当成张量）。
    let file_len = std::fs::metadata(dir.path().join("model.safetensors")).unwrap().len();
    assert!(file_len > data_bytes);
}

#[test]
fn index_rejects_a_directory_without_weights() {
    let dir = tempfile::tempdir().expect("tempdir");
    let err = WeightIndex::open_dir(dir.path()).expect_err("no weights must fail");
    assert!(
        matches!(err, neuron_lib::placement::PlacementError::NoWeights(_)),
        "expected NoWeights, got {err:?}"
    );
}

#[test]
fn blocks_split_one_placement_unit_per_layer() {
    let dir = fake_dir(3);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let blocks = neuron_lib::placement::blocks::BlockSet::from_index(&index);
    let kinds: Vec<BlockKind> = blocks.blocks.iter().map(|b| b.kind).collect();
    assert_eq!(
        kinds,
        vec![
            BlockKind::Embedding,
            BlockKind::Norm,
            BlockKind::Layer(0),
            BlockKind::Layer(1),
            BlockKind::Layer(2),
        ],
        "canonical order is embedding → norm → layers"
    );
    assert_eq!(blocks.layer_count(), 3);
    // 词嵌入块 ＝ 128 B（4×8 f32）。
    let embed = blocks.blocks[0].bytes;
    assert_eq!(embed, 128);
    // 层块 ＝ 256 ＋ 32 ＋ 32 ＝ 320 B。
    assert_eq!(blocks.blocks[2].bytes, 320);
    // 热块判定：词嵌入与末层 norm 是热的，层不是。
    assert!(BlockKind::Embedding.is_hot());
    assert!(BlockKind::Norm.is_hot());
    assert!(!BlockKind::Layer(0).is_hot());
}

#[test]
fn policy_resident_bytes_never_exceed_the_budget() {
    let dir = fake_dir(4);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let blocks = neuron_lib::placement::blocks::BlockSet::from_index(&index);
    let total = blocks.total_bytes();
    for budget in [0u64, 1, 63, 64, 100, 128, 200, 512, 1000, total, total * 2] {
        let p = plan(&blocks.blocks, &PlacementPolicy::with_budget(budget));
        assert!(
            p.resident_bytes <= budget,
            "budget {budget}: resident bytes {} must not exceed it",
            p.resident_bytes
        );
        assert_eq!(
            p.resident_bytes + p.streamed_bytes,
            total,
            "resident + streamed must account for every byte"
        );
    }
}

#[test]
fn policy_hot_blocks_stay_resident_when_the_budget_allows() {
    let dir = fake_dir(4);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let blocks = neuron_lib::placement::blocks::BlockSet::from_index(&index);
    // 热块 = 词嵌入 128 ＋ 末层 norm 32 ＝ 160 B。
    let hot = 160u64;
    let p = plan(&blocks.blocks, &PlacementPolicy::with_budget(hot));
    assert_eq!(p.degrade, Degrade::None, "hot blocks must fit exactly");
    assert!(p.resident_bytes <= hot);
    // 热块必须在常驻集合里。
    for (i, b) in blocks.blocks.iter().enumerate() {
        if b.kind.is_hot() {
            assert!(p.is_resident(i), "hot block {} must be resident", b.kind.name());
        }
    }
}

#[test]
fn policy_degrades_when_the_budget_cannot_hold_the_hot_blocks() {
    let dir = fake_dir(4);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let blocks = neuron_lib::placement::blocks::BlockSet::from_index(&index);
    // 64 B < 热块 160 B ⇒ ⇒ 降级：热块也要按需读。
    let p = plan(&blocks.blocks, &PlacementPolicy::with_budget(64));
    assert_eq!(
        p.degrade,
        Degrade::HotBlocksStreamed {
            hot_bytes: 160,
            budget_bytes: 64
        }
    );
    // 降级**不许**变成「不干活」：常驻集合里至少还有装得下的块。
    assert!(p.resident_bytes <= 64);
}

#[test]
fn policy_unlimited_resides_everything() {
    let dir = fake_dir(3);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let blocks = neuron_lib::placement::blocks::BlockSet::from_index(&index);
    let p = plan(&blocks.blocks, &PlacementPolicy::unlimited());
    assert_eq!(p.streamed.len(), 0);
    assert_eq!(p.resident_bytes, blocks.total_bytes());
    assert_eq!(p.degrade, Degrade::None);
    assert_eq!(p.bytes_per_token(), 0);
}

#[test]
fn policy_bytes_per_token_equals_the_streamed_weight() {
    let dir = fake_dir(3);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let blocks = neuron_lib::placement::blocks::BlockSet::from_index(&index);
    let p = plan(&blocks.blocks, &PlacementPolicy::with_budget(200));
    assert_eq!(p.bytes_per_token(), p.streamed_bytes);
    assert!(p.bytes_per_token() > 0, "a capped budget must leave work on the disk");
}

#[test]
fn store_reads_the_requested_span_and_counts_the_bytes() {
    let dir = fake_dir(1);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let store = WeightStore::open(&index).expect("store");
    let stats0 = store.stats();
    assert_eq!(stats0.bytes_read, 0, "opening the store must not read weights");

    let embed = index.get("model.embed_tokens.weight").expect("embed tensor");
    let bytes = store.read_span(embed.offset, embed.len).expect("read");
    assert_eq!(bytes.len() as u64, embed.len);
    let stats = store.stats();
    assert_eq!(stats.bytes_read, embed.len);
    assert_eq!(stats.reads, 1);
    assert_eq!(stats.prefetch_misses, 1);
}

#[test]
fn store_prefetch_hit_avoids_a_second_disk_read() {
    let dir = fake_dir(1);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let store = WeightStore::open(&index).expect("store");
    let embed = index.get("model.embed_tokens.weight").expect("embed tensor");

    store.prefetch_span(embed.offset, embed.len);
    // 预取是异步的 ⇒ ⇒ 等它真的读完（读盘字节数会先涨）。
    let mut waited = 0;
    while store.stats().bytes_read < embed.len && waited < 500 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        waited += 1;
    }
    assert_eq!(
        store.stats().bytes_read,
        embed.len,
        "the prefetch thread must have done the read"
    );

    let bytes = store.read_span(embed.offset, embed.len).expect("read after prefetch");
    assert_eq!(bytes.len() as u64, embed.len);
    let stats = store.stats();
    assert_eq!(stats.prefetch_hits, 1, "the read must be served from the prefetch");
    assert_eq!(
        stats.bytes_read, embed.len,
        "a prefetch hit must not read the disk a second time"
    );
    assert_eq!(stats.reads, 1);
}

#[test]
fn store_reads_a_different_span_after_a_prefetch_hit() {
    let dir = fake_dir(1);
    let index = WeightIndex::open_dir(dir.path()).expect("index");
    let store = WeightStore::open(&index).expect("store");
    let embed = index.get("model.embed_tokens.weight").expect("embed tensor");
    let norm = index.get("model.norm.weight").expect("norm tensor");

    store.prefetch_span(embed.offset, embed.len);
    let _ = store.read_span(embed.offset, embed.len).expect("embed read");
    let norm_bytes = store.read_span(norm.offset, norm.len).expect("norm read");
    assert_eq!(norm_bytes.len() as u64, norm.len);
    let stats = store.stats();
    assert_eq!(stats.bytes_read, embed.len + norm.len);
    assert_eq!(stats.reads, 2);
}
