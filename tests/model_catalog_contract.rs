//! **模型目录契约的 HTTP 级判据**（2026-12-17 那一刀）。
//!
//! ⚠️ **为什么要有这一层** —— `src/models/contract.rs` 里的判据钉的是**函数**
//! 的行为 ⇒ ⇒ 这一层钉的是**HTTP 面上真正出的东西** ⇒ ⇒ 路由没注册、
//! 处理器接错了、字段名写错了 ⇒ ⇒ 这一层会红。
//!
//! ⚠️ **三条承重不变量**：
//! ❶ **可得面 ⊆ 支持面**（客户端先问支持、再问可得，两份清单不许矛盾）。
//! ❷ **可得面每条都带开销那一格**，且**数字要么有出处、要么显式为空**
//!    （绝不许是 0，绝不许是估值）。
//! ❸ **既有 `/v1/models` 照旧可用**（兼容策略不许破功）。

use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::util::ServiceExt;

use neuron_lib::config::NeuronConfig;
use neuron_lib::server::create_router;

async fn get_json(router: axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
    let resp = router
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 32 * 1024 * 1024)
        .await
        .unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

fn router_with(tmp: &std::path::Path) -> axum::Router {
    let cfg = NeuronConfig::default().with_model_dirs(vec![tmp.to_path_buf()]);
    create_router(cfg)
}

/// ⚠️ **三个新面都要 200 且带契约版本** —— 客户端靠 `contract` 判「这一版我
/// 认识」⇒ ⇒ 版本号必须在那儿。
#[tokio::test]
async fn the_three_catalog_faces_answer_with_a_contract_version() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (s, j) = get_json(router_with(tmp.path()), "/v1/models/supported").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(j["contract"], "neuron.models.supported/1");
    assert_eq!(j["object"], "list");
    assert!(j["count"].as_u64().unwrap() > 0, "支持面不该是空的");

    let (s, j) = get_json(router_with(tmp.path()), "/v1/models/available").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(j["contract"], "neuron.models.available/1");
    assert_eq!(j["object"], "list");

    let (s, j) = get_json(router_with(tmp.path()), "/v1/models/download").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(j["contract"], "neuron.models.download/1");
}

/// ⚠️ **可得面必须是支持面的真子集** —— 这是两面的承重关系。
#[tokio::test]
async fn the_available_face_is_a_subset_of_the_supported_face() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (_, sup) = get_json(router_with(tmp.path()), "/v1/models/supported").await;
    let (_, avail) = get_json(router_with(tmp.path()), "/v1/models/available").await;

    let sup_ids: Vec<String> = sup["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_string())
        .collect();
    for e in avail["data"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        assert!(
            sup_ids.iter().any(|s| s == id),
            "可得面里的 {id} 不在支持面里 ⇒ ⇒ 两面不一致"
        );
    }
}

/// ⚠️ **可得面每条都要带开销那一格，且数字与出处同进同出** —— 这是
/// 「不许拿估值冒充实测」在**接口这一层**的钉子。
#[tokio::test]
async fn every_available_entry_carries_the_resource_slot_with_provenance() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (_, j) = get_json(router_with(tmp.path()), "/v1/models/available").await;
    for e in j["data"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        assert!(e.get("resources").is_some(), "{id}: 缺 resources 那一格");
        assert!(e.get("measured_tiers").is_some(), "{id}: 缺 measured_tiers");
        assert!(e.get("unmeasured_tiers").is_some(), "{id}: 缺 unmeasured_tiers");
        // 落位那一格也得在 ⇒ ⇒ 客户端不必自己拼路径。
        assert!(e["download"].get("target_path").is_some(), "{id}: 缺 target_path");
        assert_eq!(e["download"]["path_rule"], "<model_root>/<engine>/<id>");

        for p in e["resources"].as_array().unwrap() {
            let has_num = p["disk_bytes"].is_number()
                || p["memory_peak_bytes"].is_number()
                || p["vram_peak_bytes"].is_number();
            let has_prov = p["measurement"].is_object();
            assert_eq!(
                has_num, has_prov,
                "{id}: 数字与出处必须同时在 / 同时不在（数字={has_num} 出处={has_prov}）"
            );
            if has_prov {
                assert!(p["measurement"]["source"].is_string(), "{id}: 实测没有出处");
                assert!(p["measurement"]["measured_at"].is_string(), "{id}: 实测没有日期");
                // CPU 档不许有显存数字（那一格必须是空，不是 0）。
                if p["measurement"]["accel"] == "cpu" {
                    assert!(
                        p["vram_peak_bytes"].is_null(),
                        "{id}: CPU 档带显存数字 ⇒ ⇒ 那一格必须是 null"
                    );
                }
            }
        }
    }
}

/// ⚠️⚠️ **下载契约面必须把「进度 ＋ 源选择 ＋ 幂等 ＋ 取消 ＋ 重试」说全**
/// —— 2026-12-17「客户端不再各自实现下载功能」那一刀的承重判据。
#[tokio::test]
async fn the_download_contract_covers_progress_source_selection_and_the_lifecycle() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (s, j) = get_json(router_with(tmp.path()), "/v1/models/download").await;
    assert_eq!(s, StatusCode::OK);
    for key in [
        "progress",
        "source_selection",
        "idempotency",
        "cancel",
        "retry",
        "readiness",
    ] {
        assert!(j.get(key).is_some(), "下载契约面缺 {key} 那一格");
    }
    // ⚠️ **进度字段逐个点名** —— 客户端照着这几格实现 ⇒ ⇒ 少一格客户端就
    // ⇒ ⇒ 少一块显示。
    for key in [
        "bytes_downloaded",
        "total_bytes",
        "percent",
        "speed_bps",
        "elapsed_s",
        "eta_s",
        "status",
        "terminal",
        "source_used",
        "fallback_reason",
        "error",
        "retryable",
        "files",
        "byte_unit",
        "poll_interval_ms",
    ] {
        assert!(j["progress"].get(key).is_some(), "进度面缺 {key}");
    }
    // ⚠️ **状态机那六个**（跨端一致的那一套）。
    let states = j["progress"]["status"].as_str().unwrap();
    for st in [
        "pending",
        "in_progress",
        "verifying",
        "completed",
        "failed",
        "cancelled",
    ] {
        assert!(states.contains(st), "状态机缺 {st}: {states}");
    }
    // ⚠️ **字节口径写清** —— 十进制字节 ⇒ ⇒ 两端显示的数**同一个**。
    assert!(j["progress"]["byte_unit"].as_str().unwrap().contains("bytes"));
    // ⚠️ **源选择的两个入口**（auto ＋ 点名）都要在。
    assert!(j["source_selection"].get("auto").is_some());
    assert!(j["source_selection"].get("specified").is_some());
    assert!(j["source_selection"].get("fallback").is_some());
    // ⚠️ **幂等与并发**也要在（客户端据此决定要不要再点一次）。
    assert!(j["idempotency"].get("behaviour").is_some());
    assert!(j["idempotency"].get("concurrency").is_some());
}

/// ⚠️ **源清单面**（2026-12-17「源选择」那一刀）—— 每一枚模型的候选源，
/// **带优先级与种类**，每一条都带可达性与摘要。
#[tokio::test]
async fn the_source_list_face_ranks_the_candidates_and_reports_the_digests() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (s, j) = get_json(
        router_with(tmp.path()),
        "/v1/models/sources?model_id=qwen3-0.6b",
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(j["contract"], "neuron.models.sources/1");
    let data = j["data"].as_array().unwrap();
    assert!(!data.is_empty(), "源清单面不该是空的");
    // ⚠️ **优先级必须排好** —— 1 ＝ 最优先 ⇒ ⇒ 客户端照这个次序选 ⇒ ⇒
    // ⇒ 与服务端回退的次序**同一个**。
    let mut prev = 0u64;
    for e in data {
        assert!(e["source_id"].is_string(), "候选源缺 source_id");
        assert!(e["priority"].is_u64(), "候选源缺 priority");
        assert!(e["kind"].is_string(), "候选源缺 kind");
        assert!(e["reachable"].is_boolean(), "候选源缺 reachable");
        assert!(e["files"].is_array(), "候选源缺 files");
        let p = e["priority"].as_u64().unwrap();
        assert!(p >= prev, "源清单面必须按优先级排好（{p} < {prev}）");
        prev = p;
    }
}

/// ⚠️ **点名了一个不托管该模型的源 ⇒ ⇒ 响亮拒绝**（不许偷换）——
/// 2026-12-17「指定源」那一刀。
#[tokio::test]
async fn naming_a_source_that_does_not_host_the_model_is_refused() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());
    let body = serde_json::json!({
        "reference": "modelscope:Qwen/Qwen3-0.6B",
        "engine": "llm",
        "id": "qwen3-0.6b",
        "source": "not-a-real-source"
    });
    let resp = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/models/pull")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        StatusCode::BAD_REQUEST,
        "点名了一个不托管该模型的源 ⇒ ⇒ 必须响亮拒绝（不许偷换）"
    );
}

/// ⚠️ **OCR 必须在支持面里显式出现，并写明不可下载的原因** —— 用户点名的
/// 那一格（「OCR 这类 runtime-only 能力要在支持面里显式出现，并写明不可下载
/// 的原因」）。
#[tokio::test]
async fn ocr_shows_up_in_the_supported_face_with_its_runtime_only_reason() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (_, j) = get_json(router_with(tmp.path()), "/v1/models/supported").await;
    let ocr: Vec<&serde_json::Value> = j["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["engine"] == "ocr")
        .collect();
    assert!(!ocr.is_empty(), "OCR 不在支持面里 ⇒ ⇒ 用户看不到「支持但下不了」");
    for e in &ocr {
        assert_eq!(e["supported"], true);
        assert_eq!(e["downloadable"], false);
        let reason = e["runtime_only_reason"].as_str().unwrap_or("");
        assert!(!reason.is_empty(), "OCR 行没有不可下载的原因");
    }
}

/// ⚠️ **下载契约面必须把落位规则与校验算法写清楚** —— 两端客户端照着它实现。
#[tokio::test]
async fn the_download_face_states_the_landing_rule_and_the_checksum_policy() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (_, j) = get_json(router_with(tmp.path()), "/v1/models/download").await;
    assert_eq!(j["target"]["rule"], "<model_root>/<engine>/<id>");
    assert!(j["target"]["platform_notes"]["android-arm64"].is_string());
    assert_eq!(j["checksum"]["algorithm"], "sha256");
    assert_eq!(j["endpoints"]["start"]["path"], "/v1/models/pull");
    assert_eq!(j["endpoints"]["start"]["method"], "POST");
    assert_eq!(j["endpoints"]["status"]["path"], "/v1/models/pull/{job_id}");
    assert_eq!(j["endpoints"]["cancel"]["method"], "DELETE");
}

/// ⚠️⚠️ **空间判据**（2026-12-17 追加要求三）—— 三条承重：
///   ❶ 空间不够 ⇒ ⇒ **拒绝**（不许下到一半才失败）；
///   ❷ **缺口数字必须报出来**（需要多少／现在多少／缺多少）；
///   ❸ 失败原因必须**可分辨**（空间 ≠ 网络 ≠ 校验）。
#[test]
fn the_disk_space_judge_refuses_a_short_volume_and_reports_the_gap() {
    use neuron_lib::models::space::{assess, judge, SpaceVerdict, DISK_SAFETY_MARGIN_BYTES};

    // ⚠️ **够** ⇒ ⇒ 够（余量算进了分母）。
    let (v, required, gap) = judge(Some(10_000_000_000), 1_000_000_000, 1);
    assert_eq!(v, SpaceVerdict::Sufficient);
    assert_eq!(required, 1_000_000_000 + DISK_SAFETY_MARGIN_BYTES);
    assert_eq!(gap, Some(0));

    // ⚠️ **不够** ⇒ ⇒ 不够 ＋ **缺口**。
    let (v, required, gap) = judge(Some(1_000_000_000), 4_000_000_000, 1);
    assert_eq!(v, SpaceVerdict::Insufficient);
    assert_eq!(gap, Some(required - 1_000_000_000));

    // ⚠️ **判不了** ⇒ ⇒ 既不是够也不是不够（不许当成够）。
    let (v, _, gap) = judge(None, 4_000_000_000, 1);
    assert_eq!(v, SpaceVerdict::Unknown);
    assert_eq!(gap, None);

    // ⚠️ **报告要带三个数**（客户端直接显示那一句）。
    let report = assess(
        std::path::Path::new("/models/llm/x"),
        Some(4_000_000_000),
        None,
        None,
        0,
        Some(1_000_000_000),
    );
    let d = report.describe();
    assert!(d.contains("insufficient disk space"), "{d}");
    assert!(d.contains("short by"), "{d}");
    assert!(!report.is_enough());
}

/// ⚠️ **旧件在盘上 ⇒ ⇒ 峰值按两份算**（最坏情形，不许按一份算）。
#[test]
fn the_peak_counts_two_copies_when_an_old_one_is_on_disk() {
    use neuron_lib::models::space::{copies_for, required_bytes};
    assert_eq!(copies_for(0), 1);
    assert_eq!(copies_for(1024), 2);
    assert!(
        required_bytes(1000, 2) > required_bytes(1000, 1),
        "旧件在盘上 ⇒ ⇒ 分母必须更大"
    );
}

/// ⚠️ **失败原因类别必须可分辨**（线上的那四个词不许混成一个）。
#[test]
fn the_failure_kinds_are_distinguishable_on_the_wire() {
    use neuron_lib::models::job::FailureKind;
    for (kind, expected) in [
        (FailureKind::InsufficientDiskSpace, "\"insufficient_disk_space\""),
        (FailureKind::Network, "\"network\""),
        (FailureKind::Verification, "\"verification\""),
        (FailureKind::SourceUnavailable, "\"source_unavailable\""),
        (FailureKind::Other, "\"other\""),
    ] {
        assert_eq!(serde_json::to_string(&kind).unwrap(), expected);
    }
}

/// ⚠️ **下载契约面必须把空间判据写给两端**（含两端的 API 语义）——
/// 两端客户端照着它实现 ⇒ ⇒ 少一格客户端就少一块显示。
#[tokio::test]
async fn the_download_contract_states_the_disk_space_rule_for_both_platforms() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (s, j) = get_json(router_with(tmp.path()), "/v1/models/download").await;
    assert_eq!(s, StatusCode::OK);
    let ds = &j["disk_space"];
    assert!(ds.get("margin_bytes").is_some(), "空间判据缺余量");
    assert!(ds.get("required_bytes").is_some(), "空间判据缺「需要多少」");
    assert!(ds.get("gap_bytes").is_some(), "空间判据缺「缺多少」");
    assert!(ds.get("volume").is_some(), "空间判据缺「查哪个卷」");
    assert!(ds["free_bytes_api"]["windows"]
        .as_str()
        .unwrap()
        .contains("GetDiskFreeSpaceExW"));
    assert!(ds["free_bytes_api"]["android"].as_str().unwrap().contains("statvfs"));
    // ⚠️ **进度面要带空间与失败类别**。
    assert!(j["progress"].get("space").is_some(), "进度面缺 space");
    assert!(j["progress"].get("failure_kind").is_some(), "进度面缺 failure_kind");
    // ⚠️ **发起面能指定落位根**（那一格决定查哪个卷）。
    assert!(j["endpoints"]["start"]["body"].get("target_dir").is_some());
}

/// ⚠️ **可得面每个条目的下载格里都带空间口径** —— 客户端照着它实现。
#[tokio::test]
async fn every_available_entry_carries_the_space_check_slot() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (_, j) = get_json(router_with(tmp.path()), "/v1/models/available").await;
    for e in j["data"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        let sc = &e["download"]["space_check"];
        assert!(sc.get("margin_bytes").is_some(), "{id}: 缺 space_check");
        assert!(sc.get("required_bytes_formula").is_some(), "{id}: 缺判据公式");
        assert!(sc.get("volume").is_some(), "{id}: 缺「查哪个卷」");
    }
}

/// ⚠️ **兼容策略**：既有 `/v1/models` **照旧 200 且形状不变** ⇒ ⇒ 既有客户端
/// 不会因这一刀崩。
#[tokio::test]
async fn the_legacy_model_list_still_answers() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (s, j) = get_json(router_with(tmp.path()), "/v1/models").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(j["object"], "list");
    assert!(j.get("data").is_some());
    assert!(j.get("supported_count").is_some());
    assert!(j.get("available_count").is_some());
}

// ══════════════════════════════════════════════════════════════════════
// 删除面（2026-12-18 那一刀）—— HTTP 级判据
// ══════════════════════════════════════════════════════════════════════

/// ⚠️ **POST 也要能发**（删除是写操作 ⇒ ⇒ 不是 GET ⇒ ⇒ 客户端得能调）。
async fn post_json(
    router: axum::Router,
    uri: &str,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let resp = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&body).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 32 * 1024 * 1024)
        .await
        .unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

/// ⚠️ **删除由 neuron 执行，且要报出实际删掉了什么** —— 字节数、文件清单、
/// 目录本身都不许留。
#[tokio::test]
async fn removing_an_installed_model_is_done_by_neuron_and_reports_what_went_away() {
    let tmp = tempfile::TempDir::new().unwrap();
    let dir = tmp.path().join("llm").join("tiny-model");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.safetensors"), b"0123456789").unwrap();
    std::fs::write(dir.join("tokenizer.json"), b"abc").unwrap();

    let (status, j) = post_json(
        router_with(tmp.path()),
        "/v1/models/delete",
        serde_json::json!({"engine": "llm", "id": "tiny-model"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(j["contract"], "neuron.models.removal/1");
    assert_eq!(j["outcome"], "deleted");
    assert_eq!(j["deleted"], true);
    // ⚠️ **字节数那一格不许缺**（客户端要自己排版 ⇒ ⇒ 服务端给准数）。
    assert_eq!(j["bytes_deleted"], 13);
    assert_eq!(j["file_count"], 2);
    let files = j["files_deleted"].as_array().expect("文件清单必须是数组");
    assert_eq!(files.len(), 2);
    assert!(files.iter().any(|f| f == "model.safetensors"));
    assert!(files.iter().any(|f| f == "tokenizer.json"));
    assert!(!dir.exists(), "目录本身也要删掉（不留空壳）");
    // ⚠️ **空间变化要可查**（删前／删后／差值三格）。
    assert!(j.get("free_bytes_before").is_some());
    assert!(j.get("free_bytes_after").is_some());
    assert!(j.get("reclaimed_bytes").is_some());
}

/// ⚠️ **本来就没装 ⇒ ⇒ 幂等成功**（不是错误）⇒ ⇒ 客户端重试安全。
#[tokio::test]
async fn removing_a_model_that_is_not_installed_is_an_idempotent_success() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (status, j) = post_json(
        router_with(tmp.path()),
        "/v1/models/delete",
        serde_json::json!({"engine": "llm", "id": "never-installed"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(j["outcome"], "not_installed");
    assert_eq!(j["deleted"], false);
    assert_eq!(j["bytes_deleted"], 0);
    assert_eq!(j["file_count"], 0);
    assert!(j["files_deleted"].as_array().unwrap().is_empty());
}

/// ⚠️ **越界必须拒绝，而且一个字节都不许动** —— 这是删除面的安全承重。
#[tokio::test]
async fn a_target_outside_the_managed_roots_is_refused_and_nothing_is_deleted() {
    let root = tempfile::TempDir::new().unwrap();
    let outside = tempfile::TempDir::new().unwrap();
    let keep = outside.path().join("keep.txt");
    std::fs::write(&keep, b"precious").unwrap();

    let (status, j) = post_json(
        router_with(root.path()),
        "/v1/models/delete",
        serde_json::json!({"target_dir": outside.path().to_string_lossy()}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(j["error"]["param"], "target_outside_managed_root");
    assert!(
        keep.exists(),
        "越界 ⇒ ⇒ 目录外的文件一个字节都不许动"
    );
}

/// ⚠️ **路径穿越必须拒绝**（id 里的 .. 想逃出受管根）。
#[tokio::test]
async fn a_traversal_in_the_model_id_is_refused() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (status, j) = post_json(
        router_with(tmp.path()),
        "/v1/models/delete",
        serde_json::json!({"engine": "llm", "id": "../escape"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(j["error"]["param"], "invalid_model_id");
}

/// ⚠️ **删除面自己也要有契约版本与语义**（客户端照着它实现）。
#[tokio::test]
async fn the_removal_face_states_that_neuron_performs_the_deletion() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (status, j) = get_json(router_with(tmp.path()), "/v1/models/removal").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(j["contract"], "neuron.models.removal/1");
    assert_eq!(j["performs_deletion"], "neuron");
    assert_eq!(j["not_installed_semantics"], "idempotent_success");
    let outcomes = j["outcomes"].as_array().expect("outcomes 必须是数组");
    assert!(outcomes.iter().any(|o| o == "deleted"));
    assert!(outcomes.iter().any(|o| o == "not_installed"));
    assert!(outcomes.iter().any(|o| o == "partial"));
}

/// ⚠️ **注册面不许被动** —— 删掉盘上那一份之后，**支持面照旧**报这一枚
/// （只是盘上事实那一列翻过去）⇒ ⇒ 客户端不会以为「neuron 不支持这一族」。
#[tokio::test]
async fn deleting_the_weights_does_not_touch_the_registration_surface() {
    let tmp = tempfile::TempDir::new().unwrap();
    let dir = tmp.path().join("llm").join("minicpm5-2b");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.safetensors"), b"0123456789").unwrap();

    let (status, _) = post_json(
        router_with(tmp.path()),
        "/v1/models/delete",
        serde_json::json!({"engine": "llm", "id": "minicpm5-2b"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!dir.exists());

    let (_, sup) = get_json(router_with(tmp.path()), "/v1/models/supported").await;
    let ids: Vec<&str> = sup["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["id"].as_str())
        .collect();
    assert!(
        ids.iter().any(|id| id.contains("minicpm5-2b")),
        "删掉盘上那一份之后，支持面照旧要报这一枚 ⇒ ⇒ 注册面不许被动"
    );
}

// ---------------------------------------------------------------------------
// 类型/分类面（2026-12-19「模型类型分类面」那一刀）
// ---------------------------------------------------------------------------

/// ⚠️ **分类取值的闭集** —— 客户端照着这张表实现 ⇒ ⇒ 多一档少一档客户端就
/// 不认识那一档。
const CATEGORY_IDS: &[&str] = &[
    "local_ready",
    "local_downloadable",
    "local_runtime_only",
    "cloud_only",
    "hardware_insufficient",
    "architecture_unsupported",
];

/// ⚠️ **类型/分类面必须答得出、且带契约版本**（客户端靠 `contract` 判
/// 「这一版我认识」）。
#[tokio::test]
async fn the_category_face_answers_with_a_contract_version() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (status, j) = get_json(router_with(tmp.path()), "/v1/models/categories").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(j["contract"], "neuron.models.categories/1");
    assert_eq!(j["object"], "model_categories");
    assert!(j["types"].is_array(), "类型轴必须是数组");
    assert!(j["categories"].is_array(), "分类轴必须是数组");
    assert!(j["model_types"].is_object(), "必须有 id ⇒ 类型的查找表");
    assert!(j["model_categories"].is_object(), "必须有 id ⇒ 分类的查找表");
}

/// ⚠️⚠️ **云端 API 那一族必须被正确归类** —— 这一条是本刀的承重：
/// `engine_impl: "cloud"` 的那三条**本地既跑不了也下不了** ⇒ ⇒ 它们
/// 归 `cloud_only` ＋ `local: false` ＋ 带 neuron's 原话 ⇒ ⇒ 并且
/// **不许**出现在类型轴（tab 那一维）里。
#[tokio::test]
async fn the_cloud_family_is_classified_as_cloud_only_and_never_appears_as_a_local_type() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (status, j) = get_json(router_with(tmp.path()), "/v1/models/categories").await;
    assert_eq!(status, StatusCode::OK);

    let categories = j["categories"].as_array().unwrap();
    let cloud = categories
        .iter()
        .find(|c| c["id"] == "cloud_only")
        .expect("分类面里必须有 cloud_only 那一档");

    // ❶ **不是本地模型** ⇒ ⇒ 客户端不许把它装进本地模型页的档位。
    assert_eq!(
        cloud["local"], false,
        "云端 API 那一族不是本地模型 ⇒ ⇒ local 必须是 false"
    );

    // ❷ **那三条都在这一档里**。
    let ids: Vec<&str> = cloud["models"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["model_id"].as_str())
        .collect();
    for want in ["qwen3.8-max", "qwen3.8-flash", "qwen3.8-max-prime"] {
        assert!(
            ids.contains(&want),
            "cloud_only 那一档里没有 {want}（实际 {ids:?}）⇒ ⇒ 云端族没被正确归类"
        );
    }

    // ❸ **带 neuron's 原话**（不许改写成一句「不支持」）。
    let reason = cloud["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("no open weights"),
        "云端那一族丢了 neuron's 原话：{reason}"
    );
    for m in cloud["models"].as_array().unwrap() {
        let r = m["reason"].as_str().unwrap_or("");
        assert!(
            r.contains("no open weights"),
            "{} 的理由丢了 neuron's 原话：{r}",
            m["id"].as_str().unwrap_or("")
        );
        // ⚠️ **没有本地类型、没有引擎槽位** —— 「cloud」是 engine_impl。
        assert!(m["type"].is_null(), "{} 不许有本地类型", m["id"]);
        assert!(m["engine"].is_null(), "{} 不许有引擎槽位", m["id"]);
        assert_eq!(m["engine_impl"], "cloud");
    }

    // ❹ **不许出现在任何本地类型里** ⇒ ⇒ 客户端不会再造出一档「Cloud」。
    for t in j["types"].as_array().unwrap() {
        assert_eq!(t["local"], true);
        assert_ne!(t["id"], "cloud", "类型面里不许出现 engine_impl 的值当类型");
        for m in t["models"].as_array().unwrap() {
            assert_ne!(
                m["category"], "cloud_only",
                "云端那一族不许出现在任何本地类型里"
            );
        }
    }
}

/// ⚠️ **「下不了的那族」每一族都要带 neuron's 原话** —— 分类不许是空的，
/// 理由不许是空的。
#[tokio::test]
async fn every_unavailable_family_carries_neurons_own_reason() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (status, j) = get_json(router_with(tmp.path()), "/v1/models/categories").await;
    assert_eq!(status, StatusCode::OK);

    for c in j["categories"].as_array().unwrap() {
        let id = c["id"].as_str().unwrap_or("");
        let count = c["count"].as_u64().unwrap_or(0);
        if c["local"] == true {
            // 本地那三族没有「为什么下不了」这一格。
            continue;
        }
        if count == 0 {
            // ⚠️ **取值表是闭集** —— 空的族也必须**在**表里（客户端要知道
            // 那一族存在），只是此刻没有条目。
            continue;
        }
        assert!(
            !c["reason"].as_str().unwrap_or("").trim().is_empty(),
            "不可用类别 {id} 必须带 neuron's 原话理由"
        );
        for m in c["models"].as_array().unwrap() {
            let r = m["reason"].as_str().unwrap_or("");
            assert!(
                !r.trim().is_empty(),
                "{id} 里的 {} 没有理由 ⇒ ⇒ 客户端只能自己编一句",
                m["id"].as_str().unwrap_or("")
            );
        }
    }

    // ⚠️ **两个当下有成员的不可用族必须真的有成员** —— 「云端」与「硬件
    // 不够」这两族各至少一条（否则这一刀等于没做）。
    let by_id = |want: &str| {
        j["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == want)
            .cloned()
            .unwrap()
    };
    assert!(by_id("cloud_only")["count"].as_u64().unwrap_or(0) >= 3);
    assert!(by_id("hardware_insufficient")["count"].as_u64().unwrap_or(0) >= 1);
}

/// ⚠️ **分类面必须覆盖支持面里的每一条** —— 不许有条目漏掉分类（漏掉的那
/// 一条 ⇒ ⇒ 客户端只能自己猜 ⇒ ⇒ 两端口径会漂）。
#[tokio::test]
async fn the_category_face_covers_every_entry_of_the_supported_face() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (_, sup) = get_json(router_with(tmp.path()), "/v1/models/supported").await;
    let (_, j) = get_json(router_with(tmp.path()), "/v1/models/categories").await;

    let classified = j["model_categories"].as_object().unwrap();
    for e in sup["data"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        assert!(
            classified.contains_key(id),
            "支持面里的 {id} 在分类面里没有分类 ⇒ ⇒ 漏了一条"
        );
        let c = classified[id]["category"].as_str().unwrap();
        assert!(
            CATEGORY_IDS.contains(&c),
            "{id} 的分类 {c} 不在取值表里 ⇒ ⇒ 客户端不认识这一档"
        );
    }
}

/// ⚠️ **类型面读失败不许拖垮可得面** —— 两面是**各自独立**的路由与契约
/// ⇒ ⇒ 客户端读不到类型面时，可得面照旧可用。
#[tokio::test]
async fn the_category_face_never_breaks_the_available_face() {
    let tmp = tempfile::TempDir::new().unwrap();

    // ❶ 类型面那一路由读不到（404）⇒ ⇒
    let (status, _) = get_json(router_with(tmp.path()), "/v1/models/categories_typo").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // ❷ 可得面照旧答得出（客户端在类型面缺席时仍能列模型）。
    let (status, j) = get_json(router_with(tmp.path()), "/v1/models/available").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(j["contract"], "neuron.models.available/1");
    assert!(j["data"].is_array());
}

/// ⚠️ **类型面自述「不许客户端自己派生」** —— 客户端照着这句话实现。
#[tokio::test]
async fn the_category_face_states_that_the_client_must_not_derive_types() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (_, j) = get_json(router_with(tmp.path()), "/v1/models/categories").await;
    let rule = j["client_rule"].as_str().unwrap_or("");
    assert!(
        rule.contains("must NOT derive"),
        "类型面必须自述「客户端不许自己派生档位」：{rule}"
    );
}

// ══════════════════════════════════════════════════════════════════════
// 进度面（2026-12-19「桌面端下载模型没有进度」那一刀）—— HTTP 级判据
// ══════════════════════════════════════════════════════════════════════

/// ⚠️ **本地假上游**（HF 协议那一份：树 API ＋ 文件字节）—— 真跑一遍
/// neuron's HTTP 腿 ⇒ ⇒ 「进度面真的带百分比」不是纸面话。
///
/// ⚠️ **故意不给摘要**（没有 `lfs.oid`）⇒ ⇒ 这一档**不校验** ⇒ ⇒ 判据
/// ⇒ ⇒ 只盯进度那几格 ⇒ ⇒ 摘要那一格另有判据管。
async fn spawn_fake_hf_upstream(payload: Vec<u8>) -> String {
    let tree = serde_json::json!([
        { "type": "file", "path": "model.safetensors", "size": payload.len() }
    ])
    .to_string();
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
        let tree = tree.clone();
        let payload = payload.clone();
        async move {
            let path = uri.path().to_string();
            let body: Vec<u8> = if path.contains("/tree/") {
                tree.into_bytes()
            } else if path.contains("/resolve/") {
                payload
            } else {
                b"not found".to_vec()
            };
            axum::response::Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/octet-stream")
                .body(Body::from(body))
                .unwrap()
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}")
}

/// ⚠️⚠️ **真下一次 ⇒ ⇒ 进度面必须带「总量」与「百分比」** —— 客户端的规矩
/// 是「算不出就不画」（不许拿已收字节冒充百分比）⇒ ⇒ ⇒ **服务端这一格
/// 缺了 ⇒ ⇒ 界面上就是一根都没有的进度条** ⇒ ⇒ ⇒ 这一层要钉住它。
#[tokio::test]
async fn a_real_pull_reports_total_bytes_and_percent_on_both_faces() {
    let tmp = tempfile::TempDir::new().unwrap();
    let payload: Vec<u8> = (0..(64 * 1024u32)).map(|i| (i % 251) as u8).collect();
    let upstream = spawn_fake_hf_upstream(payload.clone()).await;

    let cfg = NeuronConfig::default()
        .with_model_dirs(vec![tmp.path().to_path_buf()])
        .with_source_endpoint("huggingface", upstream);
    let router = create_router(cfg);

    let (status, j) = post_json(
        router.clone(),
        "/v1/models/pull",
        serde_json::json!({
            "reference": "huggingface:fixture/probe-model",
            "engine": "llm",
            "id": "probe-model",
            "source": "huggingface",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let job_id = j["job_id"]
        .as_str()
        .expect("回包要给 job_id（客户端靠它轮询）")
        .to_string();

    // ⚠️ **轮询到终态**（不许固定睡一次 —— 机器一忙就够不着）。
    let mut samples: Vec<serde_json::Value> = Vec::new();
    let mut waited = std::time::Duration::ZERO;
    let final_job = loop {
        let (s, job) = get_json(router.clone(), &format!("/v1/models/pull/{job_id}")).await;
        assert_eq!(s, StatusCode::OK);
        samples.push(job.clone());
        if job["terminal"].as_bool().unwrap_or(false) {
            break job;
        }
        assert!(
            waited.as_millis() < 30_000,
            "任务在 30 s 内没到终态（这一格判不了）"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        waited += std::time::Duration::from_millis(20);
    };

    // ⚠️ **总量那一格必须等于源上真要下的字节**（百分数的分母）。
    assert_eq!(final_job["total_bytes"], payload.len() as u64);
    assert_eq!(final_job["bytes_downloaded"], payload.len() as u64);
    // ⚠️ **最后一拍不许丢** ⇒ ⇒ 百分比必须到 100（终态与进度事件赛跑时
    // ⇒ ⇒ 收尾那一拍可能还没进表 ⇒ ⇒ 那一拍丢了就是「下载完了、进度没走完」）。
    assert_eq!(final_job["percent"], 100.0);
    // ⚠️ **下载途中那几拍也要报得出百分比**。
    assert!(
        samples.iter().any(|s| s["percent"].as_f64().is_some()),
        "下载途中必须报得出百分比 ⇒ ⇒ 否则客户端按纪律就不画 ⇒ ⇒ 界面上没有进度条"
    );
    // ⚠️ **百分比不许倒退**（续传时进度从断点接着长）。
    let mut last = 0.0f64;
    for s in &samples {
        if let Some(p) = s["percent"].as_f64() {
            assert!(p >= last, "百分比不许倒退（续传从断点接着长）");
            last = p;
        }
    }
    // ⚠️ **列表面（桌面端真正轮询的那一面）也要带同一组字段** —— 两面
    // ⇒ ⇒ 共用一份 `job_json` ⇒ ⇒ 不许这里有那里没有。
    let (_, list) = get_json(router.clone(), "/v1/models/pull").await;
    let entry = list["data"][0].clone();
    assert_eq!(entry["total_bytes"], payload.len() as u64);
    assert_eq!(entry["percent"], 100.0);
}
/// ⚠️ **两条新维度的每一格**（加速方案／后端引擎）—— 三维筛选用**同一段**实现
/// ⇒ ⇒ 两张面读到的必须是同一个数。
#[tokio::test]
async fn the_accel_and_engine_filters_narrow_both_catalog_faces() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    for face in ["/v1/models/supported", "/v1/models/available"] {
        // ❶ 加速方案
        let (status, j) = get_json(router.clone(), &format!("{face}?accel=cuda")).await;
        assert_eq!(status, StatusCode::OK, "{face}");
        assert_eq!(j["filter"]["accel"], "cuda");
        let rows = j["data"].as_array().unwrap();
        assert_eq!(j["count"].as_u64().unwrap(), rows.len() as u64);
        for e in rows {
            // ⚠️ **筛选不许凭空多给条目** —— 出来的每一条都得在**那一维**上
            // 真的带着那个词元（架构那把的 tokens_of 读的是 architectures 那一维
            // ⇒ ⇒ 这里必须按维取，不能拿那一维的助手凑）。
            assert!(
                tokens_in(e, "accels").iter().any(|v| v == "cuda"),
                "{}: 不带 cuda 却筛出来了 ⇒ ⇒ 筛选多给了条目",
                e["id"].as_str().unwrap()
            );
        }

        // ❷ 后端引擎
        let (status, j) = get_json(router.clone(), &format!("{face}?engine_impl=candle")).await;
        assert_eq!(status, StatusCode::OK, "{face}");
        assert_eq!(j["filter"]["engine_impl"], "candle");
        for e in j["data"].as_array().unwrap() {
            assert!(
                tokens_in(e, "engines").iter().any(|v| v == "candle"),
                "{}: engines 那一格与筛选口径不一致",
                e["id"].as_str().unwrap()
            );
        }
    }
}

/// ⚠️ **三个维度之间是「与」** —— 每一段都得命中。
#[tokio::test]
async fn the_three_filter_dimensions_combine_with_and() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    let (_, j) = get_json(
        router.clone(),
        "/v1/models/supported?architecture=bert&accel=cpu&engine_impl=candle",
    )
    .await;
    let rows = j["data"].as_array().unwrap();
    for e in rows {
        let id = e["id"].as_str().unwrap();
        assert!(tokens_of(e).contains(&"bert".to_string()), "{id}");
        assert!(
            e["accels"].as_array().unwrap().iter().any(|v| v == "cpu"),
            "{id}"
        );
        assert!(
            e["engines"].as_array().unwrap().iter().any(|v| v == "candle"),
            "{id}"
        );
    }
    // ⚠️ **筛得比单维更少**（交集 ＝ 单维的子集）。
    let (_, one) = get_json(router.clone(), "/v1/models/supported?architecture=bert").await;
    assert!(
        rows.len() <= one["data"].as_array().unwrap().len(),
        "三维交集不许比单维多"
    );
}

/// ⚠️⚠️ **云端那一族没有本地后端** ⇒ ⇒ 「Cloud」那一档在**后端引擎轴上**
/// 也长不出来（它不是引擎，它是「没有引擎」）。
#[tokio::test]
async fn the_cloud_family_has_no_local_backend_and_never_matches_an_engine_filter() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    let (_, sup) = get_json(router.clone(), "/v1/models/supported").await;
    let cloud: Vec<&serde_json::Value> = sup["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["engine_impl"] == "cloud")
        .collect();
    assert_eq!(cloud.len(), 3, "云端那一族应当是三条");
    for e in &cloud {
        assert!(
            e["engines"].as_array().unwrap().is_empty(),
            "{}: 云端条目没有本地后端 ⇒ ⇒ engines 必须是空数组",
            e["id"].as_str().unwrap()
        );
        assert!(
            e["accels"].as_array().unwrap().is_empty(),
            "{}: 云端条目没有权重 ⇒ ⇒ accels 必须是空数组",
            e["id"].as_str().unwrap()
        );
    }

    // ⚠️ **按 engine_impl=cloud 筛 ⇒ 空清单**（不报错）。
    let (status, j) = get_json(router.clone(), "/v1/models/supported?engine_impl=cloud").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(j["count"], 0);
    assert!(j["data"].as_array().unwrap().is_empty());
}

/// ⚠️ **多引擎**：同一枚模型两个后端都服务 ⇒ ⇒ 它在 `engines` 那一格里两个
/// 都列 ⇒ ⇒ 这就是「同一个模型多引擎」在接口上的样子。
#[tokio::test]
async fn a_model_served_by_two_engines_lists_both() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    let (_, sup) = get_json(router.clone(), "/v1/models/supported").await;
    let two: Vec<&serde_json::Value> = sup["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["engines"].as_array().map(|a| a.len() > 1).unwrap_or(false))
        .collect();
    assert!(
        !two.is_empty(),
        "目录里应当至少有一枚模型被两个后端服务（能力目录里那一枚）"
    );
    for e in &two {
        let engines: Vec<String> = e["engines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        // ⚠️ **两个后端各自都要能筛出它**（筛选词表与那一格是同一份）。
        for backend in &engines {
            let (_, j) =
                get_json(router.clone(), &format!("/v1/models/supported?engine_impl={backend}"))
                    .await;
            assert!(
                j["data"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|x| x["id"] == e["id"]),
                "{}: 按 {backend} 筛不出来 ⇒ ⇒ 词表与那一格不一致",
                e["id"].as_str().unwrap()
            );
        }
    }
}

/// ⚠️⚠️ **三根筛选轴都与支持面逐条对得上** —— 客户端照着轴渲染下拉框，
/// 照着支持面筛 ⇒ ⇒ 两者不许对不上。
#[tokio::test]
async fn the_category_face_publishes_three_filter_axes() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    let (_, face) = get_json(router.clone(), "/v1/models/categories").await;
    let (_, sup) = get_json(router.clone(), "/v1/models/supported").await;

    // ⚠️ **三根轴的元信息键名各不相同**（architecture_axis／accel_axis／
    // engine_axis）⇒ ⇒ 这里逐根点名，不许拿轴数组名拼。
    for (axis, meta, param) in [
        ("architectures", "architecture_axis", "architecture"),
        ("accels", "accel_axis", "accel"),
        ("engines", "engine_axis", "engine_impl"),
    ] {
        assert!(
            !face[axis].as_array().unwrap().is_empty(),
            "{axis} 那一轴不该是空的"
        );
        assert_eq!(
            face[axis].as_array().unwrap().len() as u64,
            face["counts"][axis].as_u64().unwrap(),
            "{axis} 轴的条目数与 counts 不一致"
        );
        assert_eq!(face[meta]["filter_param"], param, "{meta} 的筛选参数名不对");
        assert_eq!(
            face[meta]["count"].as_u64().unwrap(),
            face[axis].as_array().unwrap().len() as u64,
            "{meta} 的计数与轴本身不一致"
        );
        // ⚠️ **元信息必须带词表口径**（客户端照着它渲染下拉框的说明）。
        assert!(
            face[meta]["vocabulary"].as_str().is_some(),
            "{meta} 缺词表口径"
        );
        assert!(face[meta]["match"].as_str().is_some(), "{meta} 缺命中口径");
    }

    // ⚠️ **轴上每个词元的成员 ＝ 支持面里带它的条目**（不许拍）。
    for (axis, field) in [
        ("architectures", "architectures"),
        ("accels", "accels"),
        ("engines", "engines"),
    ] {
        for token in face[axis].as_array().unwrap() {
            let id = token["id"].as_str().unwrap();
            let want = sup["data"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| {
                    e[field]
                        .as_array()
                        .map(|a| a.iter().any(|v| v.as_str() == Some(id)))
                        .unwrap_or(false)
                })
                .count();
            assert_eq!(
                token["count"].as_u64().unwrap(),
                want as u64,
                "{axis} 轴上 {id} 的计数与支持面不一致"
            );
        }
    }

    // ⚠️ **查找表 ＝ 支持面每一行的词元**。
    for (lookup, field) in [
        ("model_architectures", "architectures"),
        ("model_accels", "accels"),
        ("model_engines", "engines"),
    ] {
        for e in sup["data"].as_array().unwrap() {
            let id = e["id"].as_str().unwrap();
            assert_eq!(
                face[lookup].get(id).and_then(|v| v.as_array()),
                e[field].as_array(),
                "{lookup} 与支持面的 {field} 不一致（{id}）"
            );
        }
    }
}

// ══════════════════════════════════════════════════════════════════════
// 架构筛选（2026-12-19「架构筛选」那一刀）—— HTTP 级判据
// ══════════════════════════════════════════════════════════════════════

/// ⚠️ **一条条目在某一维上的词元**（小写化 ⇒ ⇒ 比对时不分大小写）。
///
/// ⚠️ **按维取** —— tokens_of 读的是 architectures 那一维 ⇒ ⇒ 加速方案与
/// 后端引擎那两维必须用这一份（拿架构那把的助手凑会判错）。
fn tokens_in(entry: &serde_json::Value, field: &str) -> Vec<String> {
    entry[field]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("").to_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

/// ⚠️ **一条条目的架构词元**（小写化 ⇒ ⇒ 比对时不分大小写）。
fn tokens_of(entry: &serde_json::Value) -> Vec<String> {
    entry["architectures"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("").to_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

/// ⚠️ **筛出来的每一条都必须真的带那个架构** —— 筛选不许凭空多给条目，
/// 两张面吃的也必须是同一个参数、同一个实现。
#[tokio::test]
async fn the_architecture_filter_narrows_both_catalog_faces() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    let (status, all) = get_json(router.clone(), "/v1/models/supported").await;
    assert_eq!(status, StatusCode::OK);
    let total = all["data"].as_array().unwrap().len();
    assert!(total > 0, "支持面不该是空的");

    let (status, j) = get_json(router.clone(), "/v1/models/supported?architecture=bert").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(j["filter"]["architecture"], "bert");
    let rows = j["data"].as_array().unwrap();
    assert!(!rows.is_empty(), "bert 这一族在支持面里得有条目");
    assert_eq!(j["count"].as_u64().unwrap(), rows.len() as u64);
    for e in rows {
        let id = e["id"].as_str().unwrap();
        assert!(
            tokens_of(e).iter().any(|t| t == "bert"),
            "{id} 不带 bert ⇒ ⇒ 筛选多给了条目"
        );
    }
    assert!(rows.len() < total, "筛选后必须比整面少（否则筛了个寂寞）");

    // ⚠️ **可得面吃同一个参数** —— 一段实现、两张面、一个数。
    let (status, a) = get_json(router.clone(), "/v1/models/available?architecture=bert").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(a["filter"]["architecture"], "bert");
    for e in a["data"].as_array().unwrap() {
        assert!(
            tokens_of(e).iter().any(|t| t == "bert"),
            "{} 不带 bert ⇒ ⇒ 筛选多给了条目",
            e["id"].as_str().unwrap()
        );
    }
}

/// ⚠️ **未知架构 ⇒ 200 ＋ 空清单**（不报错）—— 与老面 `?engine=` 同一口径。
#[tokio::test]
async fn an_unknown_architecture_yields_an_empty_list_not_an_error() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    for face in ["/v1/models/supported", "/v1/models/available"] {
        let (status, j) =
            get_json(router.clone(), &format!("{face}?architecture=no-such-architecture")).await;
        assert_eq!(status, StatusCode::OK, "{face}: 未知架构必须是 200，不是错误");
        assert_eq!(j["count"], 0, "{face}: 未知架构的计数必须是 0");
        assert!(
            j["data"].as_array().unwrap().is_empty(),
            "{face}: 未知架构必须给空清单"
        );
        assert_eq!(j["filter"]["architecture"], "no-such-architecture");
    }
}

/// ⚠️ **命中口径 ＝ 大小写不敏感的精确匹配；逗号分隔 ＝ 或**。
#[tokio::test]
async fn the_architecture_filter_is_case_insensitive_and_accepts_several_values() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    let ids = |j: &serde_json::Value| -> Vec<String> {
        j["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap().to_string())
            .collect()
    };

    let (_, lower) = get_json(router.clone(), "/v1/models/supported?architecture=bert").await;
    let (_, upper) = get_json(router.clone(), "/v1/models/supported?architecture=BERT").await;
    assert_eq!(ids(&lower), ids(&upper), "筛选必须是大小写不敏感的");
    assert!(!ids(&lower).is_empty());

    let (_, both) =
        get_json(router.clone(), "/v1/models/supported?architecture=bert,whisper").await;
    let both_ids = ids(&both);
    for id in ids(&lower) {
        assert!(both_ids.contains(&id), "逗号分隔是「或」⇒ ⇒ {id} 不该丢");
    }
    assert!(
        both_ids.len() > ids(&lower).len(),
        "bert,whisper 必须比单 bert 多（whisper 那一族在那儿）"
    );
}

/// ⚠️⚠️ **「没说」的条目永远不命中** —— 「没声明」不是「有一个叫 null 的架构」。
///
/// ⚠️ **这一格是真在盘上放了一枚目录外的模型**（不在下载清单里 ⇒ ⇒ 既没有
/// 声明架构、也没有家族标签 ⇒ ⇒ 它的词元集合是**空的**）⇒ ⇒ 按任何架构
/// 筛都**不许**把它筛进来。
#[tokio::test]
async fn an_entry_without_a_declared_architecture_never_matches_the_filter() {
    let tmp = tempfile::TempDir::new().unwrap();
    let dir = tmp.path().join("llm").join("tiny-hand-made-model");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.safetensors"), b"0123456789").unwrap();

    let router = router_with(tmp.path());

    // ❶ 它**在**整面里（盘上事实 ⇒ 支持面必须列它）。
    let (_, all) = get_json(router.clone(), "/v1/models/supported").await;
    let hand = all["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"].as_str() == Some("llm/tiny-hand-made-model"))
        .expect("盘上那一枚必须在支持面里");
    assert!(
        tokens_of(hand).is_empty(),
        "它没有声明架构 ⇒ ⇒ 词元集合必须是空的（实际 {:?}）",
        tokens_of(hand)
    );
    assert!(hand["architecture"].is_null(), "声明架构那一格必须是 null");

    // ❷ 按任何架构筛都**看不见**它。
    for token in ["bert", "llama", "qwen3", "llm", "tiny-hand-made-model"] {
        let (_, j) =
            get_json(router.clone(), &format!("/v1/models/supported?architecture={token}")).await;
        let ids: Vec<&str> = j["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        assert!(
            !ids.contains(&"llm/tiny-hand-made-model"),
            "「没说」的条目按 {token} 筛出来了 ⇒ ⇒ 「没声明」被当成了「有」"
        );
    }
}

/// ⚠️ **没筛时形状恒定**（回声是 null，清单一字不动）⇒ ⇒ 既有客户端照旧。
#[tokio::test]
async fn without_a_filter_the_face_is_unchanged_and_the_echo_is_null() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    for face in ["/v1/models/supported", "/v1/models/available"] {
        let (status, j) = get_json(router.clone(), face).await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            j["filter"]["architecture"].is_null(),
            "{face}: 没筛时回声必须是 null"
        );
        assert_eq!(
            j["count"].as_u64().unwrap(),
            j["data"].as_array().unwrap().len() as u64,
            "{face}: 计数必须等于清单长度"
        );
        for e in j["data"].as_array().unwrap() {
            assert!(
                e.get("architectures").is_some(),
                "{}: 缺 architectures 那一格 ⇒ ⇒ 客户端筛不了",
                e["id"].as_str().unwrap()
            );
        }
    }
}

/// ⚠️⚠️ **架构轴 ＝ 第三根轴** —— 客户端照着它渲染筛选项 ⇒ ⇒ 它必须与
/// 两张目录面**逐条对得上**（不然客户端画出来的选项是错的）。
#[tokio::test]
async fn the_category_face_publishes_the_architecture_axis() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    let (_, face) = get_json(router.clone(), "/v1/models/categories").await;
    let axis = face["architectures"].as_array().unwrap();
    assert!(!axis.is_empty(), "架构轴不该是空的");
    assert_eq!(
        face["counts"]["architectures"].as_u64().unwrap(),
        axis.len() as u64
    );
    assert_eq!(face["architecture_axis"]["count"].as_u64().unwrap(), axis.len() as u64);
    assert_eq!(face["architecture_axis"]["filter_param"], "architecture");

    // ⚠️ **支持面每一行的词元 ＝ 查找表里那一条**（两面不许各说各的）。
    let (_, sup) = get_json(router.clone(), "/v1/models/supported").await;
    for e in sup["data"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        let lookup = face["model_architectures"]
            .get(id)
            .and_then(|v| v.as_array())
            .unwrap_or_else(|| panic!("{id} 在架构查找表里没有"));
        assert_eq!(
            lookup,
            &e["architectures"].as_array().unwrap().clone(),
            "{id}: 分类面与支持面的词元不一致"
        );
    }

    // ⚠️ **轴上每个词元的 count ＝ 支持面里带它的条目数**（不许拍）。
    for token in axis {
        let id = token["id"].as_str().unwrap();
        let want = sup["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| tokens_of(e).iter().any(|t| t == &id.to_lowercase()))
            .count();
        assert_eq!(token["count"].as_u64().unwrap(), want as u64, "词元 {id} 的计数不对");
        assert!(
            token["local_count"].as_u64().unwrap() <= want as u64,
            "词元 {id} 的本地数不许比总数大"
        );
        assert!(
            token["models"].as_array().unwrap().len() == want,
            "词元 {id} 的成员表与计数不一致"
        );
    }
}

/// ⚠️ **云端那一族没有权重架构** ⇒ ⇒ 「架构」这一维答不了「为什么跑不了」
/// ⇒ ⇒ 那一句只有分类面有（这一格是「架构替代不了类型/分类轴」的实证）。
#[tokio::test]
async fn the_cloud_family_has_no_weight_architecture() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());

    let (_, sup) = get_json(router.clone(), "/v1/models/supported").await;
    let cloud: Vec<&serde_json::Value> = sup["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["engine_impl"] == "cloud")
        .collect();
    assert_eq!(cloud.len(), 3, "云端那一族应当是三条");
    for e in &cloud {
        assert!(
            e["architecture"].is_null(),
            "{}: 云端条目没有权重架构 ⇒ ⇒ 那一格必须是 null",
            e["id"].as_str().unwrap()
        );
        assert_eq!(e["supported"], false);
        assert!(
            !e["unsupported_reason"].as_str().unwrap_or("").is_empty(),
            "它必须带 neuron's 原话"
        );
    }
}

/// ⚠️ **支持面与可得面两处口径必须一致** —— 同一枚模型在两面上的三根筛选
/// 维度必须**逐字相同** ⇒ ⇒ 两端客户端读到的是**同一个数**（这一格是
/// 「两面不许各说各话」的实证；闸里另有一条**内容级**判据盯着同一件事）。
#[tokio::test]
async fn the_two_catalog_faces_report_the_same_filter_dimensions_for_the_same_entry() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());
    let (_, sup) = get_json(router.clone(), "/v1/models/supported").await;
    let (_, avail) = get_json(router.clone(), "/v1/models/available").await;
    let mut checked = 0usize;
    for e in avail["data"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        let Some(s) = sup["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"].as_str() == Some(id))
        else {
            continue;
        };
        for field in ["architectures", "accels", "engines"] {
            assert_eq!(
                s[field], e[field],
                "{id}: 两面在 {field} 那一格不一致 ⇒ ⇒ 两处口径分叉"
            );
        }
        checked += 1;
    }
    assert!(
        checked > 0,
        "可得面与支持面没有可对照的条目 ⇒ ⇒ 这一条判据没钉住东西"
    );
}

/// ⚠️ **模型族不许占后端 id** —— 后端词元**从腿表派生** ⇒ ⇒ candle 上的那些
/// 模型族（`mage_vl` / `gemma2` / `mxbai` / `jina` / `bge` / `moss-image`…）
/// 归回 `candle`；别名归回它的主人（`gguf` → `llamacpp`、`onnx` → `tract`）；
/// 云端 API（`cloud`）与远端 API（`cohere`）压根没有后端。
#[tokio::test]
async fn the_backend_tokens_are_derived_from_the_leg_table() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());
    for face in ["/v1/models/supported", "/v1/models/available"] {
        let (_, j) = get_json(router.clone(), face).await;
        for e in j["data"].as_array().unwrap() {
            let id = e["id"].as_str().unwrap();
            for token in tokens_in(e, "engines") {
                assert!(
                    !matches!(
                        token.as_str(),
                        "cloud" | "cohere" | "stub" | "mage_vl" | "gemma2" | "mxbai" | "jina"
                            | "bge" | "moss-image" | "whisper" | "ace-step" | "gguf" | "onnx"
                    ),
                    "{face} {id}: 后端词元 {token} 不是执行后端 ⇒ ⇒ 模型族／别名／云端占了后端 id"
                );
            }
        }
    }
}

/// ⚠️ **缺腿的那一行要带一句原因** —— 那一行广告 `unavailable` 时，
/// `engine_unavailable_reason` 必须写明「这台大脑没编那条腿」；不缺腿时
/// 那一格是 `null` ⇒ ⇒ 客户端不会拿着一个空 `engines` 自己猜原因。
#[tokio::test]
async fn a_missing_leg_is_explained_on_both_catalog_faces() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());
    for face in ["/v1/models/supported", "/v1/models/available"] {
        let (_, j) = get_json(router.clone(), face).await;
        for e in j["data"].as_array().unwrap() {
            let id = e["id"].as_str().unwrap();
            let reason = e["engine_unavailable_reason"].as_str();
            if e["engine_impl"] == "unavailable" {
                let reason = reason.unwrap_or("");
                assert!(
                    reason.contains("没编"),
                    "{face} {id}: 那一行广告 unavailable ⇒ ⇒ 必须带「这台大脑没编那条腿」那句（实际 {reason:?}）"
                );
            } else {
                assert!(
                    reason.is_none(),
                    "{face} {id}: 不缺腿 ⇒ ⇒ 那一格必须是 null（实际 {reason:?}）"
                );
            }
        }
    }
}

/// ⚠️ **未知值 ⇒ 200 ＋ 空清单**（三段都这样）—— 不报错 ⇒ ⇒ 客户端照着
/// 目录面发一个不存在的词元，不会拿到 500。
#[tokio::test]
async fn an_unknown_filter_value_is_an_empty_list_on_both_faces() {
    let tmp = tempfile::TempDir::new().unwrap();
    let router = router_with(tmp.path());
    for face in ["/v1/models/supported", "/v1/models/available"] {
        for (param, value) in [
            ("architecture", "no-such-architecture"),
            ("accel", "no-such-accel"),
            ("engine_impl", "no-such-backend"),
        ] {
            let (status, j) = get_json(router.clone(), &format!("{face}?{param}={value}")).await;
            assert_eq!(status, StatusCode::OK, "{face}?{param}={value}");
            assert_eq!(j["count"], 0, "{face}?{param}={value}");
            assert!(
                j["data"].as_array().unwrap().is_empty(),
                "{face}?{param}={value}"
            );
            assert_eq!(j["filter"][param], value, "{face}?{param}={value}: 回声不对");
        }
    }
}
