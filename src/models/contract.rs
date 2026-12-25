//! **两个目录面**（支持面／可得面）＋ **下载契约面** —— neuron 成为
//! 「模型目录与下载的唯一来源」之后，客户端照着这三面实现就够了。
//!
//! ## 三张面的关系
//!
//! · **支持面**（`GET /v1/models/supported`）—— **neuron 的引擎/后端当前真能
//!   跑的模型**。它**包含**那些**下载不了**的（runtime-only：OCR 那种
//!   「det/rec/dict 分居三个上游仓、还要本地 prep」的）⇒ ⇒ 因为
//!   「不能一键下载」≠「不支持」⇒ ⇒ 那一格必须显式出现并写明原因。
//! · **可得面**（`GET /v1/models/available`）—— **此刻真能下载或已经就绪**
//!   的条目 ⇒ ⇒ **它是支持面的真子集**（判据钉死这一条）⇒ ⇒ 每个条目还带
//!   **实测的磁盘/内存/显存**（见 `super::resources`）。
//! · **下载契约面**（`GET /v1/models/download`）—— 下载怎么发起、进度怎么
//!   读、断点怎么续、校验怎么做、**文件落哪儿**（跨端统一表达）。
//!
//! ## ⚠️ **为什么不在 `/v1/models` 上直接改语义**
//!
//! 既有客户端已经按 `/v1/models` 的形状解析了 ⇒ ⇒ 改语义＝把客户端打崩
//! ⇒ ⇒ 这一刀**只加面、不改面** ⇒ ⇒ 迁移方案见
//! `docs/reference/model-catalog-contract.md`。

use serde_json::{json, Value};

use super::catalog::Catalog;
use super::registry::EngineType;
use super::resources;
use super::space;
use super::supported::SupportedModel;

/// 支持面的契约版本（客户端按它判「这一版我认识」）。
pub const SUPPORTED_CONTRACT: &str = "neuron.models.supported/1";
/// 可得面的契约版本。
pub const AVAILABLE_CONTRACT: &str = "neuron.models.available/1";
/// 下载契约面的版本。
pub const DOWNLOAD_CONTRACT: &str = "neuron.models.download/1";
/// **删除契约面**（`GET /v1/models/removal`）—— 2026-12-18 那一刀。
///
/// ⚠️ **与下载同一套原则** —— 删除由 neuron 执行 ⇒ ⇒ 客户端只调接口 ⇒ ⇒
/// ⇒ 两端不各自实现删除逻辑（各写一套 ⇒ ⇒ 删掉的不是同一份、报出来的字节数
/// ⇒ ⇒ 也不是同一个数）。
pub const REMOVAL_CONTRACT: &str = "neuron.models.removal/1";

/// **删除契约面** —— 客户端照着这一份实现「删除本地已装模型」。
pub fn removal_descriptor(catalog: &Catalog) -> Value {
    let roots: Vec<String> = catalog
        .registry()
        .roots()
        .iter()
        .map(|r| r.to_string_lossy().to_string())
        .collect();
    json!({
        "object": "model_removal_contract",
        "contract": REMOVAL_CONTRACT,
        "endpoint": "/v1/models/delete",
        "method": "POST",
        "descriptor_endpoint": "/v1/models/removal",
        "performs_deletion": "neuron",
        "request_fields": ["id", "engine", "target_dir"],
        "outcomes": ["deleted", "not_installed", "partial"],
        "not_installed_semantics": "idempotent_success",
        "rejections": [
            {"param": "target_outside_managed_root", "reason": "the target is not inside any neuron-managed model root"},
            {"param": "target_too_shallow", "reason": "a managed model directory is <root>/<engine>/<id>"},
            {"param": "invalid_model_id", "reason": "the model id contains a traversal or an illegal character"},
            {"param": "missing_target", "reason": "neither id nor target_dir was given"},
            {"param": "target_not_a_directory", "reason": "the target exists but is not a directory"},
            {"param": "target_not_verifiable", "reason": "the real path could not be verified against the managed roots"}
        ],
        "managed_roots": roots,
        "safety_rule": "the target must be <root>/<engine>/<id> under a neuron-managed model root; anything else is refused",
        "path_rule": PATH_RULE,
        "report_fields": [
            "outcome", "deleted", "engine", "model_id", "target_path", "managed_root",
            "bytes_deleted", "file_count", "files_deleted",
            "free_bytes_before", "free_bytes_after", "reclaimed_bytes", "error"
        ],
        "space": {
            "free_bytes_before": "the volume's free bytes right before the deletion (null = unknown)",
            "free_bytes_after": "the volume's free bytes right after the deletion (null = unknown)",
            "reclaimed_bytes": "after minus before (null = unknown)"
        }
    })
}


/// 本机平台名（客户端据此选落位规则）。
pub fn platform_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

/// **模型库根的来源**（哪颗旋钮定的）—— 客户端拿它判断「落位由谁说了算」。
pub fn model_root_source() -> &'static str {
    for var in ["NEURON_MODEL_DIRS", "NEURON_MODEL_DIR", "NEURON_MODELS_DIR"] {
        if let Ok(v) = std::env::var(var)
            && !v.is_empty()
        {
            return var;
        }
    }
    "default"
}

/// **落位范围** —— 这一格决定「手机端无 root 时能不能落」。
///
/// ⚠️ **android ⇒ 一律 `app-private`** —— 因为在 Android 上，没有 root 就
/// 写不了 `/sdcard` 以外的地方 ⇒ ⇒ 落位必须由**宿主**用
/// `NEURON_MODELS_DIR` 指到应用私有目录 ⇒ ⇒ neuron 自己**不自造路径**
/// （自造＝落到一个 app 读不到、别的 app 也读不到的地方）。
pub fn target_scope() -> &'static str {
    if platform_name() == "android" {
        "app-private"
    } else if model_root_source() != "default" {
        "custom"
    } else {
        "user-home"
    }
}

/// 根目录**是否可写**（探针式判定：根存在且能建临时文件）。
pub fn root_writable(root: &std::path::Path) -> bool {
    if !root.is_dir() {
        return false;
    }
    let probe = root.join(".neuron-write-probe");
    match std::fs::File::create(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// **一个模型在盘上的落点**（跨端统一的那条规则）。
///
/// ⚠️ **规则只有一条，两端一样**：`<root>/<engine>/<id>`
/// ⇒ ⇒ 差别只在 `<root>` 是谁给的（桌面＝`%USERPROFILE%\.neuron\models`，
/// 手机＝宿主给的 `NEURON_MODELS_DIR`）⇒ ⇒ 客户端**不许自己拼路径**，
/// 也不许假设目录名 ⇒ ⇒ **问 neuron 要**（可得面里那一格）。
pub fn target_path(root: &std::path::Path, engine: EngineType, id: &str) -> std::path::PathBuf {
    root.join(engine.as_str()).join(id)
}

/// 落位规则的一句话说明（面面上写出来 ⇒ ⇒ 客户端不必猜）。
pub const PATH_RULE: &str = "<model_root>/<engine>/<id>";

/// **本机档位**（资源表里的档位名）—— 「桌面 PC 档」与「手机 arm64 档」。
pub fn tier_for_platform() -> &'static str {
    match platform_name() {
        "android" => "android-arm64",
        _ => "desktop-windows-x64",
    }
}

/// 各平台的落位口径（写进下载契约面 ⇒ ⇒ 两端客户端照着实现）。
pub fn platform_notes() -> Value {
    json!({
        "windows": r"默认 %USERPROFILE%\.neuron\models；宿主可用 NEURON_MODELS_DIR 覆盖；目录对当前用户可读写",
        "android-arm64": "无 root：宿主必须把 NEURON_MODELS_DIR 指到应用私有目录（例如 /data/data/<pkg>/files/neuron/models）；neuron 只按该根落盘，不自造路径，也不写 /sdcard",
        "linux": "默认 $HOME/.neuron/models；宿主可用 NEURON_MODELS_DIR 覆盖",
        "macos": "默认 $HOME/.neuron/models；宿主可用 NEURON_MODELS_DIR 覆盖"
    })
}

/// **下载源清单**（可得面与下载契约面共用同一份 ⇒ ⇒ 不会两处漂）。
fn sources_json(catalog: &Catalog) -> Vec<Value> {
    catalog
        .sources()
        .list_endpoints()
        .into_iter()
        .map(|(id, endpoint)| {
            json!({
                "id": id,
                "name": match id.as_str() {
                    "huggingface" => "HuggingFace",
                    "hf-mirror" => "HF Mirror",
                    "modelscope" => "ModelScope",
                    _ => id.as_str(),
                },
                "endpoint": endpoint,
            })
        })
        .collect()
}

/// **支持面** —— neuron 的引擎/后端当前真能跑的模型。
///
/// ⚠️ **这一面比 `/v1/models` 多两类行**：
/// ❶ **runtime-only**（OCR 那种）—— 「支持，但下载不了」⇒ ⇒ 带
///    `runtime_only_reason`。
/// ❷ **明确不支持**（2.4T／云端那几条）—— 带 `supported: false` ＋
///    `unsupported_reason`。
///
/// ⇒ ⇒ 不列出来＝用户只得到一个 `model not found` ⇒ ⇒ 误以为「换个
/// loader 就能跑」。
pub fn supported_surface(catalog: &Catalog) -> Value {
    let registry = catalog.registry();
    let mut data: Vec<Value> = Vec::new();

    for model in SupportedModel::ALL.iter().copied() {
        let engine = model.engine();
        let engine_str = engine.as_str();
        let bare = model.id();
        let on_disk = registry.get(engine, bare);
        let sources = catalog.sources_of(model);
        let default_repo = sources.first().map(|s| s.reference.clone());
        let caps = model.capabilities();
        // ⚠️ **三个筛选维度一次算齐** ⇒ ⇒ 支持面／可得面／类型面三处不会
        // 各说各的（同一段实现）。
        let dims = super::filters::dimensions(
            super::supported::model_architecture(bare),
            model.families(),
            model.engine_impl(),
            &caps.iter().map(|c| c.engine_impl.as_str()).collect::<Vec<&str>>(),
        );

        // 能力目录里可能有多行（同一枚模型两个引擎）⇒ ⇒ 模态/样式取并集。
        let mut api_styles: Vec<String> = Vec::new();
        let mut output_modalities: Vec<String> = Vec::new();
        let mut supports_streaming = false;
        let mut supports_tools = false;
        for c in &caps {
            for s in &c.api_styles {
                let s = s.as_str().to_string();
                if !api_styles.contains(&s) {
                    api_styles.push(s);
                }
            }
            for m in &c.output_modalities {
                let m = m.as_str().to_string();
                if !output_modalities.contains(&m) {
                    output_modalities.push(m);
                }
            }
            supports_streaming |= c.supports_streaming;
            supports_tools |= c.supports_tools;
        }

        // ⚠️ **量化档**：优先取**盘上事实**（权重文件名里的那一档）⇒ ⇒ 目录面
        // 不加载权重也能说清「盘上是哪一档」；盘上没有 ⇒ ⇒ 空＝没说。
        let quantization = on_disk
            .as_ref()
            .and_then(|m| super::catalog::quantization_of(&m.path));

        // ⚠️ **缺腿的那一枚要「明确不支持」＋原因**（2026-12-22 刀）——
        // 这一枚要的那条腿本构建没编 ⇒ ⇒ 目录面不能还说它能服务。
        let leg_reason =
            crate::capabilities::catalog::leg_unavailable_reason(model.engine_impl(), engine_str);

        data.push(json!({
            "id": format!("{}/{}", engine_str, bare),
            "model_id": bare,
            "engine": engine_str,
            // ⚠️ **广告那一格按「本构建真有的腿」**（2026-12-22 刀）。
            "engine_impl": model.advertised_engine_impl(),
            "capabilities": vec![engine_str],
            "api_styles": api_styles,
            "input_modalities": model.input_modalities(),
            "output_modalities": output_modalities,
            "supports_streaming": supports_streaming,
            "supports_tools": supports_tools,
            "architecture": super::supported::model_architecture(bare),
            "architectures": dims.architectures,
            "accels": dims.accels,
            "engines": dims.engines,
            "dimensions": super::supported::model_embedding_dimensions(bare),
            "quantization": quantization,
            // ⚠️ **缺腿的那一枚不许还说它「支持」**（2026-12-22 刀）——
            // 「不支持」＋一句原因才是「不误导」。
            "supported": leg_reason.is_none(),
            "unsupported_reason": leg_reason.clone().map(Value::String).unwrap_or(Value::Null),
            // ⚠️ **同一句话另起一格**（与 `unsupported_reason` **同源同句**）⇒ ⇒
            // 两张目录面（支持面／可得面）**形状一致** ⇒ ⇒ 客户端读哪一面都
            // 拿得到「这台大脑没编那条腿」这句话。
            "engine_unavailable_reason": leg_reason.map(Value::String).unwrap_or(Value::Null),
            "downloadable": model.is_downloadable(),
            "runtime_only_reason": model.runtime_only_reason(),
            "recommended": !model.is_legacy(),
            "is_default": model.is_default(),
            "families": model.families(),
            "sources": sources,
            "default_repo": default_repo,
            "on_disk": on_disk.is_some(),
            "path": on_disk.as_ref().map(|m| m.path.to_string_lossy().to_string()),
            "size_bytes": on_disk.as_ref().map(|m| m.size_bytes),
            "file_count": on_disk.as_ref().map(|m| m.file_count),
        }));
    }

    // ⚠️ **「明确不支持」的那几条也要出现** —— 「不列」＝用户只得到
    // `model not found` ⇒ ⇒ 会误以为「只是没下／换个 loader 就能跑」。
    for u in crate::capabilities::catalog::UNSUPPORTED_MODELS {
        // ⚠️ **云端那一族没有本地后端** ⇒ ⇒ 它的 `engines` 是**空数组**
        // ⇒ ⇒ 「Cloud」那一档在后端引擎轴上也长不出来。
        let unsupported_dims = super::filters::dimensions(None, &[u.family], u.engine_impl, &[]);
        data.push(json!({
            "id": format!("{}/{}", u.engine_impl, u.id),
            "model_id": u.id,
            "engine": u.engine_impl,
            "engine_impl": u.engine_impl,
            "capabilities": vec![u.engine_impl],
            "api_styles": Vec::<String>::new(),
            "input_modalities": Vec::<String>::new(),
            "output_modalities": Vec::<String>::new(),
            "supports_streaming": false,
            "supports_tools": false,
            "architecture": Value::Null,
            "architectures": unsupported_dims.architectures,
            "accels": unsupported_dims.accels,
            "engines": unsupported_dims.engines,
            "dimensions": Value::Null,
            "quantization": Value::Null,
            "supported": false,
            "unsupported_reason": u.reason,
            // ⚠️ **云端那一族没有本地后端** ⇒ ⇒ 这一格恒为 null（没有腿可缺）。
            "engine_unavailable_reason": Value::Null,
            "downloadable": false,
            "runtime_only_reason": u.reason,
            "recommended": false,
            "is_default": false,
            "families": vec![u.family],
            "sources": Vec::<Value>::new(),
            "default_repo": Value::Null,
            "on_disk": false,
            "path": Value::Null,
            "size_bytes": Value::Null,
            "file_count": Value::Null,
        }));
    }

    // ⚠️ **盘上有、但不在下载清单里的那些** —— 它们**能服务**（加载面认
    // 盘上事实）⇒ ⇒ 必须出现在支持面里 ⇒ ⇒ 否则客户端以为「盘上这份是
    // 野生的、不受管」。
    let known: Vec<(EngineType, String)> = SupportedModel::ALL
        .iter()
        .map(|m| (m.engine(), m.id().to_string()))
        .collect();
    for m in registry.list() {
        if known.contains(&(m.engine, m.id.clone())) {
            continue;
        }
        // ⚠️ **盘上、清单外** ⇒ ⇒ 不知道由谁服务 ⇒ ⇒ 那一格的 `engines` 是
        // **空数组**（「没说」）。
        let hand_dims =
            super::filters::dimensions(super::supported::model_architecture(&m.id), &[], "", &[]);
        data.push(json!({
            "id": format!("{}/{}", m.engine.as_str(), m.id),
            "model_id": m.id,
            "engine": m.engine.as_str(),
            "engine_impl": "",
            "capabilities": vec![m.engine.as_str()],
            "api_styles": Vec::<String>::new(),
            "input_modalities": crate::capabilities::catalog::default_input_modalities(&m.id),
            "output_modalities": Vec::<String>::new(),
            "supports_streaming": false,
            "supports_tools": false,
            "architecture": super::supported::model_architecture(&m.id),
            "architectures": hand_dims.architectures,
            "accels": hand_dims.accels,
            "engines": hand_dims.engines,
            "dimensions": super::supported::model_embedding_dimensions(&m.id),
            "quantization": super::catalog::quantization_of(&m.path),
            "supported": true,
            "unsupported_reason": Value::Null,
            // ⚠️ **盘上、清单外** ⇒ ⇒ 不知道由谁服务 ⇒ ⇒ 没有腿可缺 ⇒ ⇒ 恒为 null。
            "engine_unavailable_reason": Value::Null,
            "downloadable": false,
            "runtime_only_reason": "not in the download catalog — shipped or dropped on disk by hand",
            "recommended": !super::catalog::is_legacy_model(&m.id),
            "is_default": false,
            "families": Vec::<String>::new(),
            "sources": Vec::<Value>::new(),
            "default_repo": Value::Null,
            "on_disk": true,
            "path": m.path.to_string_lossy().to_string(),
            "size_bytes": m.size_bytes,
            "file_count": m.file_count,
        }));
    }

    data.sort_by(|a, b| {
        let ka = (a["engine"].as_str().unwrap_or(""), a["model_id"].as_str().unwrap_or(""));
        let kb = (b["engine"].as_str().unwrap_or(""), b["model_id"].as_str().unwrap_or(""));
        ka.cmp(&kb)
    });

    json!({
        "object": "list",
        "contract": SUPPORTED_CONTRACT,
        "generated_at": chrono::Utc::now().to_rfc3339(),
        "count": data.len(),
        "data": data,
    })
}

/// **可得面** —— 此刻真能下载或已经就绪的条目。
///
/// ⚠️ **每个条目都带 `resources`** —— 推荐磁盘/内存/显存 ⇒ ⇒ 数字**只**
/// 来自实测（`super::resources` 的三条纪律）⇒ ⇒ **没测过的那一格是
/// `null`，不是 0，也不是估值**。
pub fn available_surface(catalog: &Catalog) -> Value {
    let registry = catalog.registry();
    let root = registry.root();
    let writable = root_writable(root);
    let mut data: Vec<Value> = Vec::new();

    for model in SupportedModel::ALL.iter().copied() {
        let engine = model.engine();
        let engine_str = engine.as_str();
        let bare = model.id();
        let sources = catalog.sources_of(model);
        let on_disk = registry.get(engine, bare);
        // ⚠️ **可得面的定义**：**能下载**（有地址）**或** **已经在盘上**
        // ⇒ ⇒ 其余（既没地址又没盘上）不在这一面里。
        if sources.is_empty() && on_disk.is_none() {
            continue;
        }
        let state = if on_disk.is_some() {
            "downloaded"
        } else {
            "downloadable"
        };
        let quantization = on_disk
            .as_ref()
            .and_then(|m| super::catalog::quantization_of(&m.path));
        let profiles = resources::profiles_for(bare);
        let target = target_path(root, engine, bare);
        // ⚠️ **三个筛选维度一次算齐**（与支持面同一段实现 ⇒ ⇒ 两面读到的是
        // 同一个数）。
        let dims = super::filters::dimensions(
            super::supported::model_architecture(bare),
            model.families(),
            model.engine_impl(),
            &model
                .capabilities()
                .iter()
                .map(|c| c.engine_impl.as_str())
                .collect::<Vec<&str>>(),
        );

        // ⚠️ **「这台大脑没编那条腿」那句话** —— 与支持面**同源同句**
        // （`catalog::leg_unavailable_reason`）⇒ ⇒ 可得面那一格 `engine_impl`
        // 变成 `"unavailable"` 时，客户端拿得到**为什么**（支持面那一格叫
        // `unsupported_reason`；这里另起一个同句的名字 ⇒ ⇒ 两面形状一致）。
        let leg_reason =
            super::filters::engine_unavailable_reason(model.engine_impl(), engine_str);

        data.push(json!({
            "id": format!("{}/{}", engine_str, bare),
            "model_id": bare,
            "engine": engine_str,
            // ⚠️ **广告那一格按「本构建真有的腿」**（2026-12-22 刀）——
            // 可得面是客户端真读的那张面 ⇒ ⇒ 客户端不许从这儿拿到一条
            // 这台大脑认不得的腿名。
            "engine_impl": model.advertised_engine_impl(),
            "capabilities": vec![engine_str],
            "input_modalities": model.input_modalities(),
            "architecture": super::supported::model_architecture(bare),
            "architectures": dims.architectures,
            "accels": dims.accels,
            "engines": dims.engines,
            // ⚠️ **2026-12-21（可得面补上向量维数）** —— 可得面是**客户端读的那张面**
            // ⇒ ⇒ 没有这一列，客户端就**只能猜**向量维数（384）⇒ ⇒ 这里给**实测值**
            // ⇒ ⇒ 「没说」的那一枚（`gte-base`）仍然是 **null**（＝没说，不许拍）。
            "dimensions": super::supported::model_embedding_dimensions(bare),
            // ⚠️ **「这台大脑没编那条腿」那句话**（与支持面同源同句）⇒ ⇒ 这一格
            // 是 `engine_impl` 变成 `"unavailable"` 时客户端唯一能拿到的**原因**。
            "engine_unavailable_reason": leg_reason.map(Value::String).unwrap_or(Value::Null),
            "quantization": quantization,
            "state": state,
            "on_disk": on_disk.is_some(),
            "path": on_disk.as_ref().map(|m| m.path.to_string_lossy().to_string()),
            "size_bytes": on_disk.as_ref().map(|m| m.size_bytes),
            "file_count": on_disk.as_ref().map(|m| m.file_count),
            "download": {
                "reference": sources.first().map(|s| s.reference.clone()),
                "sources": sources,
                "target_path": target.to_string_lossy(),
                "target_root": root.to_string_lossy(),
                "target_writable": writable,
                "path_rule": PATH_RULE,
                "scope": target_scope(),
                "space_check": space_check_json(),
            },
            "resources": profiles,
            "measured_tiers": resources::measured_tiers(bare),

            "unmeasured_tiers": resources::unmeasured_tiers(bare),
        }));
    }

    // ⚠️ **盘上有、但不在下载清单里的** —— 它们**此刻就可服务**⇒ ⇒ 也在
    // 这一面里（否则客户端在「已就绪」这一格上会漏掉它们）。
    let known: Vec<(EngineType, String)> = SupportedModel::ALL
        .iter()
        .map(|m| (m.engine(), m.id().to_string()))
        .collect();
    for m in registry.list() {
        if known.contains(&(m.engine, m.id.clone())) {
            continue;
        }
        let target = target_path(root, m.engine, &m.id);
        let profiles = resources::profiles_for(&m.id);
        let hand_dims =
            super::filters::dimensions(super::supported::model_architecture(&m.id), &[], "", &[]);
        data.push(json!({
            "id": format!("{}/{}", m.engine.as_str(), m.id),
            "model_id": m.id,
            "engine": m.engine.as_str(),
            "engine_impl": "",
            "capabilities": vec![m.engine.as_str()],
            "input_modalities": crate::capabilities::catalog::default_input_modalities(&m.id),
            "architecture": super::supported::model_architecture(&m.id),
            "architectures": hand_dims.architectures,
            "accels": hand_dims.accels,
            "engines": hand_dims.engines,
            "dimensions": super::supported::model_embedding_dimensions(&m.id),
            // ⚠️ **盘上、清单外** ⇒ ⇒ 不知道由谁服务 ⇒ ⇒ 没有腿可缺 ⇒ ⇒ 恒为 null。
            "engine_unavailable_reason": Value::Null,
            "quantization": super::catalog::quantization_of(&m.path),
            "state": "downloaded",
            "on_disk": true,
            "path": m.path.to_string_lossy(),
            "size_bytes": m.size_bytes,
            "file_count": m.file_count,
            "download": {
                "reference": Value::Null,
                "sources": Vec::<Value>::new(),
                "target_path": target.to_string_lossy(),
                "target_root": root.to_string_lossy(),
                "target_writable": writable,
                "path_rule": PATH_RULE,
                "scope": target_scope(),
                "space_check": space_check_json(),
            },
            "resources": profiles,
            "measured_tiers": resources::measured_tiers(&m.id),

            "unmeasured_tiers": resources::unmeasured_tiers(&m.id),
        }));
    }

    data.sort_by(|a, b| {
        let ka = (a["engine"].as_str().unwrap_or(""), a["model_id"].as_str().unwrap_or(""));
        let kb = (b["engine"].as_str().unwrap_or(""), b["model_id"].as_str().unwrap_or(""));
        ka.cmp(&kb)
    });

    json!({
        "object": "list",
        "contract": AVAILABLE_CONTRACT,
        "generated_at": chrono::Utc::now().to_rfc3339(),
        "count": data.len(),
        "data": data,
    })
}

/// **空间判据的口径**（每个可得条目都带这一格 ⇒ ⇒ 客户端照着实现 ⇒ ⇒
/// ⇒ 两端不用各写一套）。
pub fn space_check_json() -> Value {
    json!({
        "margin_bytes": space::DISK_SAFETY_MARGIN_BYTES,
        "required_bytes_formula": "needed_bytes × copies + margin_bytes",
        "copies": "1 when the target directory is empty; 2 when an old copy is still there (old and new coexist for a moment)",
        "volume": "the volume that contains target_path — not any other volume",
        "free_bytes_api": {
            "windows": "GetDiskFreeSpaceExW → free bytes available to the caller",
            "android": "statvfs → f_bavail × f_frsize"
        },
        "semantics": "both platforms report the space a normal user can still write — one number for both ends",
        "refuse": "a pull is refused when the volume cannot hold it (need / have / short are reported)"
    })
}

/// **下载契约面** —— 客户端照着这一面实现下载。
pub fn download_descriptor(catalog: &Catalog) -> Value {
    let registry = catalog.registry();
    let root = registry.root();
    let roots = registry.roots();
    json!({
        "object": "model_download_contract",
        "contract": DOWNLOAD_CONTRACT,
        "generated_at": chrono::Utc::now().to_rfc3339(),
        "platform": platform_name(),
        "sources": sources_json(catalog),
        "endpoints": {
            "start": {
                "method": "POST",
                "path": "/v1/models/pull",
                "body": {
                    "reference": "<source>:<owner/repo>",
                    "engine": "llm|tts|asr|rerank|embedding|vision|ocr|decision|imagegen|vad|kws|music",
                    "id": "<model id (no engine prefix)>",
                    "revision": "optional",
                    "source": "optional source id override",
                    "target_dir": "optional absolute root override (the volume it lives on is the one the space check uses)"
                }
            },
            "status": {"method": "GET", "path": "/v1/models/pull/{job_id}"},
            "list_jobs": {"method": "GET", "path": "/v1/models/pull"},
            "cancel": {"method": "DELETE", "path": "/v1/models/pull/{job_id}"},
            "sources": {
                "method": "GET",
                "path": "/v1/models/sources",
                "query": "model_id=<model id>&engine=<engine>",
                "purpose": "per-model source list: priority, kind, reachability and the per-file sha256 of every candidate source"
            }
        },
        "progress": {
            "bytes_downloaded": "u64 — bytes already on disk (whole files + partials); never decreases",
            "total_bytes": "u64|null — total after the engine's file filter; null when the source reports no size",
            "percent": "f64|null — computed by the server; null when the total is unknown (never a fake percentage)",
            "speed_bps": "u64|null — average bytes per second since the job started; null while nothing is known yet",
            "elapsed_s": "f64 — wall-clock seconds since the job started",
            "eta_s": "f64|null — estimated seconds left; null when the total or the speed is unknown",
            "current_file": "string — the repo-relative path currently being fetched",
            "status": "pending|in_progress|verifying|completed|failed|cancelled",
            "terminal": "boolean — true once the job will not change any more",
            "source_used": "string|null — the source that actually served the bytes (may differ from the requested one after a fallback)",
            "fallback_reason": "string|null — why the source changed: which sources were refused and why",
            "error": "string|null — the failure reason; never empty on a failed job",
            "retryable": "boolean — a failed job can be retried (resume, not restart)",
            "files": "array — the landed files with their digest and whether each one was verified",
            "path": "string — the repo-relative path of that file",
            "bytes": "u64 — the landed size of that file",
            "sha256": "string|null — the digest the source reported; null when the source reports none",
            "verified": "boolean — true only when a digest was present AND it matched",
            "byte_unit": "bytes — every byte field is a raw byte count (decimal; 1 KB = 1000 B)",
            "poll_interval_ms": "int — recommended polling interval: 500 ms while downloading, 2000 ms while verifying",
            "failure_kind": "string|null — insufficient_disk_space|network|verification|source_unavailable|other — the client tells them apart (disk space means: clean up or pick another place)",
            "space": "object|null — the disk-space verdict taken before the download: verdict, needed_bytes, copies, margin_bytes, required_bytes, free_bytes_at_check, gap_bytes, volume, checked_path, recommended_disk_bytes, recommended_source; free_bytes is re-read on every query so the client sees the remaining space while it downloads"
        },

        "resume": {
            "http_range": "the fetcher re-issues GET with 'Range: bytes=<n>-' and appends to <file>.part",
            "part_suffix": ".part",
            "skip_complete": "a file already on disk with the exact planned size is not requested again",
            "cross_retry": "partials survive a failed or cancelled job — retrying continues, it does not restart",
            "no_content_range": "a 200 without Content-Range means the server ignored the range → restart from the top"
        },
        "source_selection": {
            "policy": "auto = try the candidate sources in priority order and fall back on an unreachable one; a named source = that source only",
            "priority_order": "modelscope, hf-mirror, huggingface — mainland-China reachable first (the upstream direct link is unreachable on some networks)",
            "auto": "auto — the default; the job reports which source actually served the bytes",
            "specified": "a source id — that source only; if it is unreachable the job FAILS (no silent swap)",
            "fallback": "the job reports source_used and fallback_reason; the reason names every source that was refused and why",
            "digest_source": "the source's own file listing (ModelScope Sha256 / HuggingFace lfs.oid)",
            "sha256": "per-file digests; GET /v1/models/sources?model_id=… materialises them (they live upstream, so they are never frozen into the static catalog)",
            "unreachable": "a source that cannot list the repo is skipped, with its reason recorded"
        },
        "idempotency": {
            "key": "engine + model id",
            "behaviour": "a second start for a model that is already downloading returns the SAME job id and already_in_progress=true",
            "concurrency": "one live job per model; a second start does not create a second writer for the same directory"
        },
        "cancel": {
            "method": "DELETE",
            "path": "/v1/models/pull/{job_id}",
            "effect": "the job stops and its status becomes cancelled — never overwritten by completed/failed",
            "partials": "the partials stay on disk; a later retry resumes from them"
        },
        "retry": {
            "trigger": "POST /v1/models/pull again with the same body (the failed job is no longer active, so a new job starts)",
            "resume": "complete files are skipped (after a sha256 check) and partial files continue with a Range request",
            "restart": "nothing is downloaded twice — the byte counters never go backwards"
        },
        "readiness": {
            "method": "GET",
            "path": "/v1/models/available",
            "field": "on_disk / state — a client that finds the model already on disk must NOT start a download",
            "per_model": "GET /v1/models/{engine}/{id}"
        },
        "checksum": {
            "algorithm": "sha256",
            "source": "the source's own file listing (ModelScope 'Sha256', HuggingFace 'lfs.oid')",
            "verification": "after a file completes, its sha256 is recomputed and compared; a mismatch fails the job",
            "not_verifiable": "files whose source reports no sha256 are downloaded but not checksum-verified"
        },
        "disk_space": {
            "checked_when": "before the first byte is written; the request is REFUSED when the volume cannot hold it",
            "volume": "the volume that contains the target path (not any other volume) — a client-specified target_dir is checked on ITS volume",
            "needed_bytes": "the larger of the source plan total and the measured recommended disk usage of that model",
            "copies": "1 when the target directory is empty; 2 when an old copy is still there (the old and the new coexist for a moment)",
            "margin_bytes": "the safety margin (DISK_SAFETY_MARGIN_BYTES) — the volume is never filled to the brim",
            "required_bytes": "needed_bytes × copies + margin_bytes",
            "gap_bytes": "required_bytes − free_bytes when it is short; the three numbers (need / have / short) are always reported",
            "free_bytes_api": {
                "windows": "GetDiskFreeSpaceExW → free bytes available to the caller (excludes the system reserve)",
                "android": "statvfs → f_bavail × f_frsize (free for unprivileged users, excludes the root-reserved blocks)"
            },
            "semantics": "both platforms report the space a NORMAL user can still write — the same number on both ends, so a client never converts between platforms",
            "during_download": "free_bytes is re-read on every status query so the client sees the remaining space shrink",
            "failure": "a job that runs out of space fails with failure_kind=insufficient_disk_space — distinct from network and verification failures"
        },
        "target": {
            "rule": PATH_RULE,

            "root": root.to_string_lossy(),
            "roots": roots.iter().map(|r| r.to_string_lossy().to_string()).collect::<Vec<_>>(),
            "root_source": model_root_source(),
            "scope": target_scope(),
            "writable": root_writable(root),
            "platform": platform_name(),
            "platform_notes": platform_notes(),
            "client_rule": "the client must NOT compose the path itself — read target_path from /v1/models/available"
        },
        "errors": [
            {"code": "unknown source", "when": "the reference's source id is not registered"},
            {"code": "unknown model", "when": "the id is not in the catalog"},
            {"code": "unsupported model", "when": "the model is in UNSUPPORTED_MODELS — the reason is returned and the pull is refused"},
            {"code": "download failed", "when": "the source or the link failed — the job carries the message, partials stay on disk"},
            {"code": "cancelled", "when": "the client called DELETE /v1/models/pull/{job_id}"},
            {"code": "insufficient disk space", "when": "the volume holding the target path cannot hold the download — the request is refused with need / have / short, or the job fails with failure_kind=insufficient_disk_space"}
        ]

    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::catalog::{Catalog, CatalogConfig};
    use crate::models::registry::Registry;
    use crate::models::source::SourceRegistry;
    use std::sync::Arc;

    fn catalog_with(tmp: &std::path::Path) -> Catalog {
        let mut sources = SourceRegistry::with_defaults();
        // 只保留默认源（测试里不触网）。
        let _ = &mut sources;
        Catalog::new(
            Registry::new(tmp.to_path_buf()),
            Arc::new(sources),
            CatalogConfig::default(),
        )
    }

    /// ⚠️ **可得面必须是支持面的真子集** —— 这一条是三张面的**承重**关系
    /// ⇒ ⇒ 客户端「先问支持、再问可得」不会拿到矛盾的两份清单。
    #[test]
    fn the_available_surface_is_a_subset_of_the_supported_surface() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let supported = supported_surface(&catalog);
        let available = available_surface(&catalog);

        let sup_ids: Vec<&str> = supported["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        for e in available["data"].as_array().unwrap() {
            let id = e["id"].as_str().unwrap();
            assert!(
                sup_ids.contains(&id),
                "可得面里的 `{id}` 不在支持面里 ⇒ ⇒ 两面不一致"
            );
        }
    }

    /// ⚠️ **可得面每一条都要么能下载、要么已在盘上** —— 否则「可得」这个词
    /// 就是假的。
    #[test]
    fn every_available_entry_is_downloadable_or_on_disk() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let available = available_surface(&catalog);
        for e in available["data"].as_array().unwrap() {
            let downloadable = !e["download"]["sources"].as_array().unwrap().is_empty();
            let on_disk = e["on_disk"].as_bool().unwrap();
            assert!(
                downloadable || on_disk,
                "{}: 既不能下载又不在盘上 ⇒ ⇒ 它凭什么在可得面里",
                e["id"].as_str().unwrap()
            );
        }
    }

    /// ⚠️ **OCR 必须出现在支持面里，并带不可下载的原因** —— 这是用户
    /// 点名的那一格（「OCR 这类 runtime-only 能力要在支持面里显式出现，
    /// 并写明不可下载的原因」）。
    #[test]
    fn ocr_appears_in_the_supported_surface_with_a_runtime_only_reason() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let supported = supported_surface(&catalog);
        let ocr: Vec<&Value> = supported["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["engine"].as_str() == Some("ocr"))
            .collect();
        assert!(
            !ocr.is_empty(),
            "OCR 不在支持面里 ⇒ ⇒ 用户看不到「这一族支持但下不了」"
        );
        for e in &ocr {
            assert_eq!(e["downloadable"].as_bool(), Some(false));
            let reason = e["runtime_only_reason"].as_str().unwrap_or("");
            assert!(
                !reason.is_empty(),
                "OCR 行没有不可下载的原因 ⇒ ⇒ 用户不知道该干什么"
            );
        }
    }

    /// ⚠️ **每个可得面条目都要带 `resources` 这一格** —— 缺了就等于「这
    /// 一格没做」⇒ ⇒ 客户端读不到开销。
    #[test]
    fn every_available_entry_carries_the_resources_slot() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let available = available_surface(&catalog);
        for e in available["data"].as_array().unwrap() {
            assert!(
                e.get("resources").is_some(),
                "{}: 缺 resources 那一格",
                e["id"].as_str().unwrap()
            );
            assert!(e.get("measured_tiers").is_some());
            assert!(e.get("unmeasured_tiers").is_some());
        }
    }

    /// ⚠️ **可得面里出现的数字必须合三条纪律** —— 「数字要么有出处、要么
    /// 显式标未实测」⇒ ⇒ 在**接口这一层**再钉一遍（不只钉在表那一层）。
    #[test]
    fn every_resource_number_on_the_wire_has_a_provenance() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let available = available_surface(&catalog);
        for e in available["data"].as_array().unwrap() {
            for p in e["resources"].as_array().unwrap() {
                let has_any = p["disk_bytes"].is_number()
                    || p["memory_peak_bytes"].is_number()
                    || p["vram_peak_bytes"].is_number();
                let has_prov = p["measurement"].is_object();
                assert_eq!(
                    has_any, has_prov,
                    "{}: 数字与出处必须同时在 / 同时不在",
                    e["id"].as_str().unwrap()
                );
            }
        }
    }

    /// ⚠️ **下载契约面必须把落位规则写清楚** —— 客户端照着它实现 ⇒ ⇒
    /// 两端不许各拼一套路径。
    #[test]
    fn the_download_contract_states_the_target_rule_and_platform_notes() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let d = download_descriptor(&catalog);
        assert_eq!(d["target"]["rule"], PATH_RULE);
        assert!(d["target"]["platform_notes"]["android-arm64"].is_string());
        assert_eq!(d["checksum"]["algorithm"], "sha256");
        assert!(d["endpoints"]["start"]["path"].is_string());
    }
}
