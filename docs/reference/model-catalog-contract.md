---
title: Model Catalog & Download Contract
---

# Model Catalog & Download Contract

> **This is the contract both clients implement against.** neuron is the
> single source of truth for *which models exist* and *how to fetch them*.
> Clients must not keep their own model tables.

Five faces, one server:

| Face | Path | What it answers |
|---|---|---|
| **Supported** | `GET /v1/models/supported` | Which models neuron's engines/backends can actually run — including the ones you **cannot download**. |
| **Available** | `GET /v1/models/available` | Which models you can get *right now* (downloadable or already on disk), each with **measured** disk/memory/VRAM cost. |
| **Download contract** | `GET /v1/models/download` | How a download is started, reported, resumed, verified, and **where the bytes land**. |
| **Removal contract** | `GET /v1/models/removal` | How an installed model is **deleted** — by neuron — and what the deletion actually removed. |
| **Type & category** | `GET /v1/models/categories` | **What kind of model** each entry is, and — when it cannot run or download here — **why not**, in neuron's own words. |

## Inclusion relationship

```text
Supported  ⊇  Available
```

Every `id` on the available face also appears on the supported face — that
is enforced by a test, not by convention. A client may therefore ask the
supported face first ("what could this device ever run?") and the available
face second ("what can I install right now?") without the two answers
contradicting each other.

## Authentication

neuron's HTTP server has **no authentication of its own**. The desktop
brain mounts it behind an admin-token gate, so a client talking to a
mounted deployment must send the token header the mount expects:

| Deployment | Header | Notes |
|---|---|---|
| Direct neuron (desktop standalone, CI) | *none* | Plain HTTP on the configured port. |
| Desktop brain mount | `X-Admin-Token: <token>` | **Not** `Authorization: Bearer` — a Bearer header is rejected with 401. The token lives in `%APPDATA%\shadow\admin.key`. |
| Android (in-process) | *none* | The brain and neuron share the process; there is no network hop. |

The catalog faces are **read-only** and carry no side effects; treat them as
safe to call on every app foreground. **The removal face is the exception**:
it describes a write (the deletion is carried out by `POST
/v1/models/delete`, never by the client).

---

## Face 1 — Supported models

`GET /v1/models/supported`

This face answers *"what does neuron know how to run?"*. It deliberately
contains **more** than `/v1/models` does:

- **runtime-only models** — supported, but there is no one-click download
  (PP-OCR is the canonical example: the det / rec / dict graphs live in
  three different upstream repositories and the ONNX graphs need a local
  prep step). They appear with `downloadable: false` and a
  `runtime_only_reason`.
- **explicitly unsupported models** — e.g. `Qwen/Qwen3.8-2.4T-A95B` (2.4 TB
  of weights, no single host can serve it) and the three cloud-only ids.
  They appear with `supported: false` and an `unsupported_reason`.

Not listing them would only produce a `model not found`, which users
misread as "not downloaded yet" or "just needs a different loader".

<!-- fields:supported -->
| Field | Type | Meaning | Empty-value semantics |
|---|---|---|---|
| `object` | string | Always `"list"`. | never empty |
| `contract` | string | Contract version, `neuron.models.supported/1`. | never empty |
| `filter` | object | Echo of the filter this response applied: `{architecture, accel, engine_impl}`. | never empty (each key is `null` when that dimension was not filtered) |
| `generated_at` | string | RFC 3339 timestamp of this response. | never empty |
| `count` | number | Number of entries in `data`. | never empty |
| `data` | array | The entries. | never empty |
| `id` | string | Catalog id, `<engine>/<model_id>` — this is the `model` field a request takes. | never empty |
| `model_id` | string | Bare model id (no engine prefix). | never empty |
| `engine` | string | Capability slot: `llm` / `tts` / `asr` / `rerank` / `embedding` / `vision` / `ocr` / `decision` / `imagegen` / `vad` / `music`. | never empty |
| `engine_impl` | string | The backend that serves it (`candle`, `sherpa`, `burn`, `llamacpp`, `ort`, `tract`, …). | `""` = on disk only, not in the download catalog |
| `capabilities` | array\<string\> | Capability slots this entry occupies. | never empty |
| `api_styles` | array\<string\> | Protocol styles (`openai-chat`, `openai-audio`, `openai-embeddings`, `openai-rerank`, `openai-vision`, `openai-images`, `openai-music`, `anthropic-messages`). | empty = the engine declared none |
| `input_modalities` | array\<string\> | Canonical input modalities the implementation accepts (`text`, `image`, `audio`, `video`). | **empty = "not declared"**, not "text only" |
| `output_modalities` | array\<string\> | Canonical output modalities. | empty = not declared |
| `supports_streaming` | boolean | Whether the implementation streams. | never empty |
| `supports_tools` | boolean | Whether the implementation supports tool calls. | never empty |
| `architecture` | string | Architecture / weight-format family. | `null` = not declared |
| `architectures` | array\<string\> | The **filterable** architecture tokens of this entry: the declared `architecture` plus the model-family tags (`families`). These are the values `?architecture=` matches against. | empty = not declared — such an entry never matches any architecture filter |
| `accels` | array\<string\> | The **filterable** acceleration tiers of this entry — the acceleration backends the serving leg can run on (`cpu` / `cuda` / `metal` / `vulkan` / `directml` / `openvino` / `nnapi` / `qnn`). A **static capability declaration**, not a measurement. | empty = not declared — such an entry never matches any acceleration filter |
| `engines` | array\<string\> | The **filterable** execution backends of this entry (`candle` / `llamacpp` / `mistralrs` / `ort` / `paddle-ocr` / `sherpa` / `burn` / `mnn` / `litert` / `tract`). The tokens are **derived from the leg table** (`catalog::ENGINE_LEGS`): model families hosted on candle (`mage_vl` / `gemma2` / `mxbai` / `jina` / `bge` / `moss-image` …) fold into `candle`, aliases fold into their leg owner (`gguf` → `llamacpp`, `onnx` → `tract`), a name whose leg is unconditional is its own token (`ort` / `paddle-ocr`); an entry served by two engines lists **both**. | empty = not declared (a cloud API entry — `engine_impl = cloud` — and a remote-API runtime — `cohere` — have **no** local backend) |
| `engine_unavailable_reason` | string | Why this build cannot serve the entry's own leg — the **same sentence** as `unsupported_reason` (one source, one wording). | `null` = the leg is compiled in, or there is no leg to miss (a cloud entry, an on-disk entry outside the catalog) |
| `dimensions` | number | Embedding dimensions (vector families only). | `null` = not applicable |
| `quantization` | string | The quantization tier **as found on disk**. | `null` = the disk cannot tell / nothing on disk |
| `supported` | boolean | Whether neuron can serve it. | never empty |
| `unsupported_reason` | string | Why not. User-facing, self-contained. | `null` = supported |
| `downloadable` | boolean | Whether a one-click download exists. | never empty |
| `runtime_only_reason` | string | Why there is no download address. | `null` = downloadable |
| `recommended` | boolean | False for the historical library (still downloadable, no longer recommended). | never empty |
| `is_default` | boolean | Whether this is the platform default. | never empty |
| `families` | array\<string\> | Model-family tags. | empty = none declared |
| `sources` | array | Download addresses in **fallback order** — each with `priority` (1 = first) and `kind` (`mirror`/`upstream`). | empty = no address |
| `default_repo` | string | The address a client should use by default (`<source>:<owner/repo>`). | `null` = no address |
| `on_disk` | boolean | Whether the weights are already present. | never empty |
| `path` | string | Absolute path of the model directory. | `null` = not on disk |
| `size_bytes` | number | Bytes occupied by the model directory. | `null` = not on disk |
| `file_count` | number | Files in the model directory. | `null` = not on disk |
<!-- /fields -->

### Filtering by architecture, acceleration and backend engine

Both directory faces accept **three** query parameters — one per filter
dimension:

| Parameter | Dimension | Match | Unknown value |
|---|---|---|---|
| `architecture` | **基础架构** — which family / weight format | Case-insensitive **exact** match against the entry's `architectures` list. | **200 with an empty list** — never an error (the same rule as the legacy `?engine=` on `/v1/models`). |
| `accel` | **加速方案** — which acceleration tier | Case-insensitive **exact** match against the entry's `accels` list. | same |
| `engine_impl` | **后端引擎** — which execution backend | Case-insensitive **exact** match against the entry's `engines` list. | same |

Several values may be given at once — comma-separated means **OR**
(`?architecture=bert,whisper`). The three dimensions combine with **AND**.

The response echoes what was applied in `filter` (`{architecture, accel,
engine_impl}`; each key is `null` when that dimension was not filtered), and
`count` always matches the length of `data`.

⚠️ **The three dimensions answer three different questions.** `architecture`
answers *which family*, `accel` answers *which acceleration tier can run it*,
and `engine_impl` answers *which backend serves it* — and **none of them
answers "what kind of model is it"** ⇒ ⇒ that is the type axis, and the type
axis is what the local-models page tabs on.

⚠️ **An entry with no value in a dimension never matches that dimension.**
`architectures` / `accels` / `engines` are empty arrays for such an entry,
and "not declared" is not "an architecture named null" — the filter never
invents a match.

⚠️ **The architecture vocabulary is the union of two declared sources**: the
declared weight architecture (`architecture` — only the handful of models the
repo can vouch for) and the model-family tags (`families` — every entry has
those). Both are static declarations, because the catalog face does not load
weights; the runtime truth is read back from the GGUF header by the loading
face, and the loading face wins when the two disagree.

⚠️ **The acceleration vocabulary is a static capability declaration, not a
measurement.** `accels` says which tiers the serving leg *can* run on (the
candle leg's own error message is "this leg runs on CPU/CUDA/Metal only");
what actually runs on this machine is decided by the runtime admission gate.
The **measured** acceleration of a model — and only where a same-class
real-device measurement exists — stays in `resources[].measurement.accel`.

⚠️ **The backend vocabulary is the execution backends only, and it is derived
from the leg table** (`catalog::ENGINE_LEGS` — the same table the catalog face
advertises with). Model families hosted on candle (`mage_vl` / `gemma2` /
`mxbai` / `jina` / `bge` / `moss-image` …) fold into `candle`; aliases fold
into their leg owner (`gguf` → `llamacpp`, `onnx` → `tract`); a name whose
leg is unconditional is its own token (`ort` / `paddle-ocr`). A cloud API
entry (`engine_impl = cloud`) and a remote-API runtime (`cohere`) have **no**
local backend ⇒ ⇒ their `engines` is an empty array ⇒ ⇒ the "Cloud" family
cannot grow a tab on the backend-engine axis either. A model served by two
engines (e.g. `sensevoice-small` — sherpa and tract) lists **both** ⇒ ⇒ that
is what "multiple engines for one model" means on the wire.

⚠️ **A missing leg is explained, never silently dropped.** When this build has
not compiled the leg an entry needs, that row's `engine_impl` advertises
`"unavailable"` and `engine_unavailable_reason` carries the sentence ("this
brain did not compile the sherpa leg ⇒ ⇒ this asr entry cannot be served"). The
same sentence appears on all three faces (supported / available / categories)
⇒ ⇒ two batches of catalog semantics cannot disagree.

The token vocabularies themselves are published on the type/category face
(`architectures[]`, `accels[]`, `engines[]` — each with `count` and
`local_count`), so a client renders the filter options from neuron's data
instead of hard-coding a list. Each **engine** token additionally carries
`available` — whether this build has that leg compiled in ⇒ ⇒ a client can
mark the option "this brain did not compile that leg" instead of offering a
filter that leads nowhere. (The acceleration axis has no such flag: whether
*this machine* has a tier is a runtime fact, and a static face must not claim
it.)

### Example

```json
{
  "object": "list",
  "contract": "neuron.models.supported/1",
  "generated_at": "2026-12-17T11:04:22.913Z",
  "count": 55,
  "data": [
    {
      "id": "llm/qwen3-0.6b",
      "model_id": "qwen3-0.6b",
      "engine": "llm",
      "engine_impl": "candle",
      "capabilities": ["llm"],
      "api_styles": ["openai-chat"],
      "input_modalities": ["text"],
      "output_modalities": ["text"],
      "supports_streaming": true,
      "supports_tools": true,
      "architecture": "qwen3",
      "dimensions": null,
      "quantization": null,
      "supported": true,
      "unsupported_reason": null,
      "downloadable": true,
      "runtime_only_reason": null,
      "recommended": true,
      "is_default": false,
      "families": ["qwen3"],
      "sources": [
        {
          "id": "modelscope",
          "endpoint": "https://modelscope.cn/api/v1",
          "reference": "modelscope:Qwen/Qwen3-0.6B"
        }
      ],
      "default_repo": "modelscope:Qwen/Qwen3-0.6B",
      "on_disk": false,
      "path": null,
      "size_bytes": null,
      "file_count": null
    }
  ]
}
```

---

## Face 2 — Available models (with measured cost)

`GET /v1/models/available`

This face answers *"what can I install right now?"*. An entry is included
when it has a **download address** or is **already on disk**. Each entry
carries the **measured** resource cost.

### The cost rules (read this before using the numbers)

The three numbers are **only** accepted from a same-class real-device
measurement. Concretely:

- A profile with a `measurement` block **must** have `disk_bytes` and
  `memory_peak_bytes`.
- A profile **without** a `measurement` block has **all three numbers
  absent** (`null`). It never carries `0` and never carries an estimate.
- `vram_peak_bytes` is present **only** for a GPU run. A CPU run has no
  GPU allocation at all, so that slot is `null` — **not** `0`.
- `measured_tiers` lists the device tiers that have a measurement for
  this model; `unmeasured_tiers` lists the known tiers that do **not**.
  A client on an unmeasured tier must not substitute another tier's
  numbers.
- A device tier is one of `desktop-windows-x64` / `android-arm64`.
- `resources` can hold **more than one** profile for the same model: the
  same weights on the same machine give different memory and VRAM numbers
  on CPU and GPU. A client therefore selects by **`tier` (device class)
  plus the `measurement.accel` of its own run** (`cpu` when it runs
  without an accelerator, `gpu` when it uses one). If nothing matches,
  the cost is **unknown** — the slot is absent, never `0`, never an
  estimate.

<!-- fields:available -->
| Field | Type | Meaning | Empty-value semantics |
|---|---|---|---|
| `object` | string | Always `"list"`. | never empty |
| `contract` | string | Contract version, `neuron.models.available/1`. | never empty |
| `filter` | object | Echo of the filter this response applied: `{architecture, accel, engine_impl}`. | never empty (each key is `null` when that dimension was not filtered) |
| `generated_at` | string | RFC 3339 timestamp of this response. | never empty |
| `count` | number | Number of entries in `data`. | never empty |
| `data` | array | The entries. | never empty |
| `id` | string | Catalog id, `<engine>/<model_id>`. | never empty |
| `model_id` | string | Bare model id. | never empty |
| `engine` | string | Capability slot. | never empty |
| `engine_impl` | string | Backend that serves it. | `""` = on disk only |
| `capabilities` | array\<string\> | Capability slots. | never empty |
| `input_modalities` | array\<string\> | Canonical input modalities. | **empty = "not declared"** |
| `architecture` | string | Architecture family. | `null` = not declared |
| `architectures` | array\<string\> | The **filterable** architecture tokens of this entry: the declared `architecture` plus the model-family tags. These are the values `?architecture=` matches against. | empty = not declared — such an entry never matches any architecture filter |
| `accels` | array\<string\> | The **filterable** acceleration tiers of this entry — the acceleration backends the serving leg can run on. A **static capability declaration**, not a measurement. | empty = not declared — such an entry never matches any acceleration filter |
| `engines` | array\<string\> | The **filterable** execution backends of this entry — the tokens are **derived from the leg table** (`catalog::ENGINE_LEGS`), exactly like on the supported face. | empty = not declared (a cloud API entry — `engine_impl = cloud` — and a remote-API runtime — `cohere` — have **no** local backend) |
| `engine_unavailable_reason` | string | Why this build cannot serve the entry's own leg — the **same sentence** as the supported face's `unsupported_reason`. | `null` = the leg is compiled in, or there is no leg to miss |
| `dimensions` | number | Embedding dimensions (vector families only) — the **measured** vector length where one exists, never a nominal guess. | `null` = not declared / not measured |
| `quantization` | string | Quantization tier as found on disk. | `null` = not on disk / not derivable |
| `state` | string | `downloaded` (already on disk) or `downloadable` (can be fetched). | never empty |
| `on_disk` | boolean | Whether the weights are present. | never empty |
| `path` | string | Absolute path of the model directory. | `null` = not on disk |
| `size_bytes` | number | Bytes occupied on disk. | `null` = not on disk |
| `file_count` | number | Files on disk. | `null` = not on disk |
| `download` | object | How to fetch it and where it lands. | never empty |
| `reference` | string | The address to hand to `POST /v1/models/pull`. | `null` = no address |
| `sources` | array | All addresses, best first. | empty = no address |
| `target_path` | string | **Resolved** absolute destination directory. | never empty |
| `target_root` | string | The model-library root this device uses. | never empty |
| `target_writable` | boolean | Whether that root is writable right now. | never empty |
| `path_rule` | string | The rule, always `<model_root>/<engine>/<id>`. | never empty |
| `scope` | string | `user-home` / `app-private` / `custom`. | never empty |
| `space_check` | object | The disk-space rule the client must honour before it starts a download (margin, copies, which volume, which API). | never empty |
| `resources` | array | Measured cost profiles (see below). | empty = nothing measured for this model yet |
| `measured_tiers` | array\<string\> | Tiers with a measurement. | empty = nothing measured yet |
| `unmeasured_tiers` | array\<string\> | Known tiers **without** a measurement. | empty = every known tier is measured |
| `disk_bytes` | number | Measured on-disk size of the model directory. | `null` = not measured for this tier |
| `memory_peak_bytes` | number | Measured peak resident memory of the serving process. | `null` = not measured for this tier |
| `vram_peak_bytes` | number | Measured peak GPU memory of the serving process. | `null` = CPU run, or not measured |
| `measurement` | object | Provenance of the three numbers. | `null` = no measurement ⇒ the three numbers are `null` too |
| `device_class` | string | `desktop-pc` / `phone`. | never empty |
| `device` | string | Machine description. | never empty |
| `os` | string | OS version. | never empty |
| `ram` | string | RAM spec. | never empty |
| `vram` | string | GPU spec. | never empty |
| `engine_impl` | string | Backend used for the run. | never empty |
| `quantization` | string | Quantization tier used for the run. | never empty |
| `accel` | string | `cpu` or `gpu` — whether the run touched GPU memory. | never empty |
| `measured_at` | string | Date of the run (`YYYY-MM-DD`). | never empty |
| `duration_s` | number | Wall-clock seconds of the load + one inference. | `null` = not recorded |
| `source` | string | Where the raw reading is recorded. | never empty |
| `tier` | string | Device tier of this profile. | never empty |
| `backend` | string | Backend of this profile. | never empty |
<!-- /fields -->

### Filtering by architecture, acceleration and backend engine

The available face takes the **same three** parameters (`?architecture=`,
`?accel=`, `?engine_impl=`) as the supported face, with the same matching
rules and the same echo in `filter` — one implementation, two faces, one
number. The `count` always matches the length of `data`.

⚠️ The available face only holds entries that can be downloaded or are
already on disk, so an explicitly-unsupported entry (the cloud-only family)
is never in it — filtering by architecture returns nothing for those.

### Example

```json
{
  "object": "list",
  "contract": "neuron.models.available/1",
  "generated_at": "2026-12-17T11:04:22.913Z",
  "count": 41,
  "data": [
    {
      "id": "llm/qwen3-0.6b",
      "model_id": "qwen3-0.6b",
      "engine": "llm",
      "engine_impl": "candle",
      "capabilities": ["llm"],
      "input_modalities": ["text"],
      "architecture": "qwen3",
      "dimensions": null,
      "quantization": null,
      "state": "downloaded",
      "on_disk": true,
      "path": "C:\Users\87462\.neuron\models\llm\qwen3-0.6b",
      "size_bytes": 1519209243,
      "file_count": 10,
      "download": {
        "reference": "modelscope:Qwen/Qwen3-0.6B",
        "sources": [
          { "id": "modelscope", "endpoint": "https://modelscope.cn/api/v1", "reference": "modelscope:Qwen/Qwen3-0.6B" }
        ],
        "target_path": "C:\Users\87462\.neuron\models\llm\qwen3-0.6b",
        "target_root": "C:\Users\87462\.neuron\models",
        "target_writable": true,
        "path_rule": "<model_root>/<engine>/<id>",
        "scope": "user-home"
      },
      "resources": [
        {
          "model_id": "qwen3-0.6b",
          "tier": "desktop-windows-x64",
          "backend": "candle",
          "quantization": null,
          "disk_bytes": 1519209243,
          "memory_peak_bytes": 1610612736,
          "vram_peak_bytes": null,
          "measurement": {
            "device_class": "desktop-pc",
            "device": "AMD Ryzen 5 5600X (6C/12T) / 16 GiB RAM",
            "os": "Windows 11 Pro for Workstations 10.0.26300 64 位",
            "ram": "16.00 GiB (17086083072 B)",
            "vram": "NVIDIA GeForce RTX 3090, 24576 MiB",
            "engine_impl": "candle",
            "quantization": "bf16",
            "accel": "cpu",
            "measured_at": "2026-12-17",
            "duration_s": 7.4,
            "source": "docs/reference/resource-measurements.md"
          }
        }
      ],
      "measured_tiers": ["desktop-windows-x64"],
      "unmeasured_tiers": ["android-arm64"]
    }
  ]
}
```

---

## Face 3 — Download contract

`GET /v1/models/download`

A machine-readable description of the whole download chain, so that the
mobile and the desktop client implement the **same** behaviour.

<!-- fields:download -->
| Field | Type | Meaning | Empty-value semantics |
|---|---|---|---|
| `object` | string | Always `"model_download_contract"`. | never empty |
| `contract` | string | Contract version, `neuron.models.download/1`. | never empty |
| `generated_at` | string | RFC 3339 timestamp of this response. | never empty |
| `platform` | string | The platform this neuron runs on. | never empty |
| `sources` | array | Registered download sources with their endpoints. | never empty |
| `id` | string | Source id (`modelscope`, `hf-mirror`, `huggingface`). | never empty |
| `name` | string | Display name. | never empty |
| `endpoint` | string | Base URL of the source. | `null` = the source has no configurable endpoint |
| `endpoints` | object | The four HTTP endpoints of the chain. | never empty |
| `start` | object | Start a download. | never empty |
| `status` | object | Poll one job. | never empty |
| `list_jobs` | object | List all jobs. | never empty |
| `cancel` | object | Cancel one job. | never empty |
| `method` | string | HTTP method. | never empty |
| `path` | string | HTTP path. | never empty |
| `body` | object | Request body of the start call. | never empty |
| `reference` | string | `<source>:<owner/repo>`. | never empty |
| `engine` | string | Capability slot of the target. | never empty |
| `id` | string | Target model id (no engine prefix). | never empty |
| `revision` | string | Upstream revision. | optional |
| `source` | string | Source id override. | optional |
| `target_dir` | string | Optional absolute root override — the volume it lives on is the one the space check uses. | optional |
| `query` | string | Query string of the source-list call. | never empty |
| `purpose` | string | What the source-list call is for. | never empty |
| `progress` | object | Progress reporting — the shape `GET /v1/models/pull/{job_id}` returns. | never empty |
| `bytes_downloaded` | string | Bytes already on disk (complete files + partials). Never decreases. | never empty |
| `total_bytes` | string | Total **after** the engine's file filter; `null` when the source reports no size. | `null` = unknown |
| `percent` | string | Computed server-side. `null` when the total is unknown — never a fake percentage. | `null` = unknown |
| `speed_bps` | string | Average bytes per second since the job started. | `null` = not known yet |
| `elapsed_s` | string | Wall-clock seconds since the job started. | never empty |
| `eta_s` | string | Estimated seconds left. | `null` = total or speed unknown |
| `current_file` | string | Repo-relative path currently being fetched. | never empty |
| `status` | string | `pending` / `in_progress` / `verifying` / `completed` / `failed` / `cancelled`. | never empty |
| `terminal` | boolean | True once the job will not change any more. | never empty |
| `source_used` | string | The source that actually served the bytes. | `null` = not chosen yet |
| `fallback_reason` | string | Why the source changed: which sources were refused and why. | `null` = no fallback happened |
| `error` | string | The failure reason. | `null` = not failed; never empty when failed |
| `retryable` | boolean | A failed job can be retried (resume, not restart). | never empty |
| `files` | array | The landed files with their digest and whether each one was verified. | empty = nothing landed yet |
| `path` | string | Repo-relative path of one landed file. | never empty |
| `bytes` | number | Landed size of that file. | never empty |
| `sha256` | string | The digest the source reported for that file. | `null` = the source reports no digest |
| `verified` | boolean | True only when a digest was present **and** matched. | never empty |
| `byte_unit` | string | Always `bytes` — raw byte counts, decimal (1 KB = 1000 B). | never empty |
| `poll_interval_ms` | number | Recommended polling interval. | never empty |
| `space` | string | The disk-space verdict taken before the download (see the disk-space section below). | `null` = no verdict recorded yet |
| `failure_kind` | string | `insufficient_disk_space` / `network` / `verification` / `source_unavailable` / `other` — the client tells them apart (disk space means: clean up or pick another place). | `null` = not failed |
| `resume` | object | How resuming works. | never empty |
| `http_range` | string | The fetcher re-issues GET with `Range: bytes=<n>-`. | never empty |
| `part_suffix` | string | The staging suffix (`.part`). | never empty |
| `skip_complete` | string | A file already on disk with the exact planned size is not requested again. | never empty |
| `cross_retry` | string | Partials survive a failed or cancelled job — retrying continues rather than restarting. | never empty |
| `no_content_range` | string | A 200 without Content-Range means the range was ignored → restart from the top. | never empty |
| `checksum` | object | How integrity is verified. | never empty |
| `algorithm` | string | Always `sha256`. | never empty |
| `source` | string | Where the expected digest comes from. | never empty |
| `verification` | string | When and how it is checked. | never empty |
| `not_verifiable` | string | What happens for files with no digest. | never empty |
| `target` | object | Where the bytes land. | never empty |
| `rule` | string | Always `<model_root>/<engine>/<id>`. | never empty |
| `root` | string | The model-library root this device uses. | never empty |
| `roots` | array | Every root that is searched. | never empty |
| `root_source` | string | Which knob set the root (`NEURON_MODEL_DIRS` / `NEURON_MODEL_DIR` / `NEURON_MODELS_DIR` / `default`). | never empty |
| `scope` | string | `user-home` / `app-private` / `custom`. | never empty |
| `writable` | boolean | Whether the root is writable right now. | never empty |
| `platform` | string | Platform again (for convenience). | never empty |
| `platform_notes` | object | Per-platform landing rules, in prose. | never empty |
| `client_rule` | string | "the client must NOT compose the path itself". | never empty |
| `source_selection` | object | How a source is chosen and when it changes. | never empty |
| `policy` | string | Auto tries the candidates in priority order and falls back; a named source is used alone. | never empty |
| `priority_order` | string | `modelscope, hf-mirror, huggingface` — mainland-China reachable first. | never empty |
| `auto` | string | The default: neuron picks, and reports which one it used. | never empty |
| `specified` | string | A source id: that source only — if it is unreachable the job **fails**, no silent swap. | never empty |
| `fallback` | string | The job reports `source_used` and `fallback_reason`. | never empty |
| `digest_source` | string | Where the expected digests come from (the source's own file listing). | never empty |
| `sha256` | string | Per-file digests; `GET /v1/models/sources` materialises them. | never empty |
| `unreachable` | string | A source that cannot list the repo is skipped, with its reason recorded. | never empty |
| `idempotency` | object | What happens when the same model is requested twice. | never empty |
| `key` | string | The idempotency key: engine + model id. | never empty |
| `behaviour` | string | A second start returns the **same** job id and `already_in_progress=true`. | never empty |
| `concurrency` | string | One live job per model — a second start never becomes a second writer. | never empty |
| `cancel` | object | How a job is cancelled. | never empty |
| `method` | string | HTTP method. | never empty |
| `path` | string | HTTP path. | never empty |
| `effect` | string | The job stops; the status becomes `cancelled` and is never overwritten. | never empty |
| `partials` | string | The partials stay on disk — a later retry resumes from them. | never empty |
| `retry` | object | How a failed download is retried. | never empty |
| `trigger` | string | POST the same body again — the failed job is no longer active. | never empty |
| `resume` | string | Complete files are skipped (after a digest check); partial files continue with a Range request. | never empty |
| `restart` | string | Nothing is downloaded twice — the byte counters never go backwards. | never empty |
| `readiness` | object | How a client learns that a model is already on disk. | never empty |
| `field` | string | The field to read: `on_disk` / `state` on the available face. | never empty |
| `per_model` | string | The per-model read: `GET /v1/models/{engine}/{id}`. | never empty |
| `disk_space` | object | The disk-space rule of this platform. | never empty |
| `checked_when` | string | Before the first byte is written; the request is refused when the volume cannot hold it. | never empty |
| `volume` | string | The volume that contains the target path — not any other volume. | never empty |
| `needed_bytes` | string | The larger of the source plan total and the model's measured recommended disk usage. | never empty |
| `copies` | string | 1 when the target directory is empty; 2 when an old copy is still there (old and new coexist for a moment). | never empty |
| `margin_bytes` | string | The safety margin (DISK_SAFETY_MARGIN_BYTES, 512 MiB) — the volume is never filled to the brim. | never empty |
| `required_bytes` | string | `needed_bytes × copies + margin_bytes`. | never empty |
| `gap_bytes` | string | `required_bytes − free_bytes` when the volume is short — need / have / short are always reported. | `null` = not short, or unknown |
| `free_bytes_api` | object | The per-platform free-space API. | never empty |
| `windows` | string | The Windows API: `GetDiskFreeSpaceExW` → free bytes **available to the caller** (excludes the system reserve). | never empty |
| `android` | string | The Android/Linux API: `statvfs` → `f_bavail × f_frsize` (free for unprivileged users). | never empty |
| `semantics` | string | Both platforms report the space a NORMAL user can still write — one number for both ends. | never empty |
| `during_download` | string | `free_bytes` is re-read on every status query, so the client sees the remaining space shrink. | never empty |
| `failure` | string | A job that runs out of space fails with `failure_kind=insufficient_disk_space` — distinct from network and verification failures. | never empty |
| `errors` | array | The error semantics of the chain. | never empty |
| `code` | string | The code of one entry of the error list. | never empty |
| `when` | string | When that error happens. | never empty |
<!-- /fields -->

### Who does the downloading — **neuron**, not the client

The client does exactly two things: **start** a download and **poll** its
progress. It must **not** implement a downloader — no HTTP chunking, no
resume logic, no checksum code, no path composition. Every number the
client shows about a download comes from this contract.

### The progress state machine

| Wire value | Meaning | Terminal? |
|---|---|---|
| `pending` | Queued — the source has not been picked yet. | no |
| `in_progress` | Bytes are moving. | no |
| `verifying` | The bytes are all down; sha256 is being checked. | no |
| `completed` | Every file landed and every digest matched. | yes |
| `failed` | Something went wrong — `error` says what, `retryable` says whether a retry resumes. | yes |
| `cancelled` | The client cancelled it; the partials stay on disk. | yes |

Polling: **500 ms** while `in_progress`, **2000 ms** while `verifying`.
`bytes_downloaded` never decreases. `total_bytes` may be `null` (the
source reports no size) — and then `percent` and `eta_s` are `null` too,
never a made-up number. All byte fields are **raw byte counts, decimal**
(1 KB = 1000 B); the client formats them.

#### What the client owes the job while it is in flight

**`verifying` is not a terminal state** — the bytes are all down, but the
digests are still being checked. A client **must** keep the job row on
screen and **must** keep polling for as long as the status is `pending`,
`in_progress` **or** `verifying`; only `completed`, `failed` and `cancelled`
mean "done".

This is spelled out because it was measured (2026-12-19): a client that
filters `verifying` out of its "active jobs" list drops the task row **and
its progress bar** the moment the digest check starts. For a 1.4 GB model
that is the whole last stretch of the download, and the percentage sits
frozen at 99.06% for as long as the sha256 runs. The server does report
`verifying` — the bar disappears on the client side.

**never a fake percentage** — when `total_bytes` is `null` the server
returns `percent: null`; the client then shows "N bytes received" and
**no** bar. A bar built out of "bytes so far" alone would say "almost
done" while only the first megabyte is down.

### Choosing a source

`GET /v1/models/sources?model_id=<id>` lists every candidate source for a
model — **in fallback order** — with its kind (`mirror` / `upstream`), its
reachability, and the **per-file sha256** the source reports:

```json
{
  "contract": "neuron.models.sources/1",
  "model_id": "qwen3-0.6b",
  "engine": "llm",
  "count": 3,
  "data": [
    {
      "source_id": "modelscope",
      "repo": "Qwen/Qwen3-0.6B",
      "priority": 1,
      "kind": "mirror",
      "reachable": true,
      "reason": null,
      "total_bytes": 1519209873,
      "file_count": 11,
      "files": [{ "path": "model.safetensors", "size": 1503300328, "sha256": "f47f7117…" }]
    }
  ]
}
```

⚠️ **The digests are fetched live, not frozen into the static catalog** —
they live upstream (ModelScope `Sha256` / HuggingFace `lfs.oid`), and
upstream can re-upload, so a frozen copy would go stale and then *reject a
correct download*. The catalog therefore carries the **choice** (which
sources, in which order); this face carries the **digests**.

`POST /v1/models/pull` takes `"source": "auto"` (default) or a source id:

- **auto** — try the candidates in priority order; the first **reachable**
  one wins. The job then reports `source_used` and, when it moved,
  `fallback_reason` naming every source that was refused and why.
- **a named source** — that source only. If it is unreachable the job
  **fails**; neuron does not silently swap it for another one.

### Why the priority order is what it is

`modelscope` → `hf-mirror` → `huggingface`. The upstream direct link is
**unreachable on some networks** — measured on an Android/arm64 phone:
`huggingface.co` answered `Network is unreachable`, and the repo was not
present on ModelScope either, so the **only** live HF-family endpoint there
was `hf-mirror`. Mirrors first means a phone on a mobile network gets the
same bytes from a reachable endpoint instead of failing outright.

### Idempotency, cancel, retry

- **Idempotent**: starting the same model twice returns the **same** job id
  and `already_in_progress: true`. One live job per model — a second start
  never becomes a second writer for the same directory.
- **Cancel**: `DELETE /v1/models/pull/{job_id}` stops the job; the status
  becomes `cancelled` and is never overwritten by `completed`/`failed`.
  The partials stay on disk.
- **Retry**: POST the same body again. A failed job is no longer active, so
  a new job starts and **resumes** — complete files are skipped (after a
  digest check), partial files continue with a `Range` request. The byte
  counters never go backwards.
- **Ready already?** Ask the available face (`on_disk` / `state`) or
  `GET /v1/models/{engine}/{id}` before starting anything: a model that is
  already on disk must **not** trigger a download.

### Where the bytes land — the cross-platform rule

There is exactly **one** rule, on every platform:

```text
<model_root>/<engine>/<id>
```

Only **`model_root`** differs, and it is decided by the host, never by the
client:

| Platform | `model_root` | Who sets it | Notes |
|---|---|---|---|
| Windows desktop | `%USERPROFILE%\.neuron\models` | neuron by default; a host may override with `NEURON_MODELS_DIR` | User-readable and writable; survives app restarts. |
| Android (arm64, **no root**) | the app-private directory, e.g. `/data/data/<pkg>/files/neuron/models` | **the host must** set `NEURON_MODELS_DIR` | Without root, nothing outside the app sandbox is writable. neuron never writes to `/sdcard` and never composes a path of its own. |
| Linux / macOS | `$HOME/.neuron/models` | neuron by default | Same override as Windows. |

**Client rule:** read `target_path` from the available face. Do not build
the path yourself — the engine segment and the id segment come from
neuron, and the root is whatever *this* device resolved.

### The disk-space check — before a byte is written

A download that fills the volume is worse than a failed download: on
Windows it takes the page file, the temp directories and every other app
down with it. So neuron checks the **volume that holds the target path**
**before** it writes anything, and refuses the download when that volume
cannot hold it.

| Fact | Rule |
|---|---|
| Which volume | The one that contains `target_path` — **not** any other volume. A client that names a `target_dir` is checked on **that** directory's volume. |
| How much is needed | The larger of the source plan total and the model's **measured** recommended disk usage. |
| How many copies | **1** when the target directory is empty; **2** when an old copy is still there — the old and the new coexist for a moment before the staging file is renamed over it. |
| Safety margin | `DISK_SAFETY_MARGIN_BYTES` = 512 MiB. The volume is never filled to the brim. |
| The verdict | `required_bytes = needed_bytes × copies + margin_bytes`; the download is refused when `free_bytes < required_bytes`. |

The refusal is **loud**: the request is rejected with `disk_space` and the
message carries all three numbers — **how much is needed, how much there
is, and how much is missing** — so the client can say "free up 1.4 GB or
pick another location". A job that runs out of space later fails with
`failure_kind: "insufficient_disk_space"`, which is **distinct** from
`network` and `verification` failures.

**Cross-platform semantics — one number on both ends.** Windows
`GetDiskFreeSpaceExW` reports three numbers; neuron takes *free bytes
available to the caller* (it excludes the system reserve). Android/Linux
`statvfs` reports three numbers; neuron takes `f_bavail × f_frsize` (free
for unprivileged users, excluding the root-reserved blocks). Both are "the
space a **normal user** can still write", so a client never converts
between platforms.

While the download runs, `space.free_bytes` is re-read on every status
query, so the client sees the remaining space shrink.

### The download chain

```text
POST /v1/models/pull        → 202 { job_id, status, target_path, target_root, source, already_in_progress, ... }
GET  /v1/models/pull/{id}   → { status, bytes_downloaded, total_bytes, percent, speed_bps, elapsed_s, eta_s, source_used, fallback_reason, files, error, retryable, ... }
GET  /v1/models/sources?model_id=… → candidate sources (priority + reachability + per-source sha256)
DELETE /v1/models/pull/{id} → cancel (partials stay on disk)
GET  /v1/models/pull        → list all jobs
```

**Progress.** `bytes_downloaded` counts bytes already on disk (complete
files **and** partials), so the number never goes backwards across a
resume. `total_bytes` is the total **after** the engine's file filter —
the denominator is "the bytes we are actually going to fetch", not "every
byte in the repository". `percent` is computed server-side and is
`null` when the total is unknown; a client must render "N bytes received"
in that case rather than inventing a percentage.

**Resume.** The fetcher issues `GET` with `Range: bytes=<n>-` and
appends to `<file>.part`; the staging file is renamed to its final name
only when the transfer completes. A file already on disk with the exact
planned size is skipped entirely. Partial files survive a failed or
cancelled job, so **retrying continues instead of restarting**. A `200`
response *without* a `Content-Range` header means the server ignored the
range — the transfer then restarts from the top.

**Checksum.** The expected digest comes from the source's own file listing
(ModelScope's `Sha256`, HuggingFace's `lfs.oid`). After a file
completes, its sha256 is recomputed and compared; a mismatch fails the job
and the bad file is deleted (so a retry re-fetches it instead of treating
it as complete). Files whose source reports no digest are downloaded but
**not** checksum-verified — the client must not report them as verified.

**Errors.** A pull of an unsupported model is refused with the reason
before anything is downloaded (so a 2.4 TB model is never pulled). An
unknown source id, an unknown model id, a failed transfer and a cancellation
are each reported on the job, and the job message is the truth — the
partials stay on disk.

---

## Face 4 — Removal contract (delete an installed model)

`GET /v1/models/removal` describes the face; `POST /v1/models/delete` performs
the deletion.

**neuron performs the deletion.** The bytes on disk are neuron's business:
the client asks, neuron removes the installed copy and reports what actually
went away. A client must not delete model files itself — a second
implementation on the phone and on the desktop would delete different things
and report different byte counts.

### Request

`POST /v1/models/delete` with a JSON body:

| Field | Type | Meaning |
|---|---|---|
| `id` | string, optional | The model id. It may carry the engine prefix (`llm/tencent/WeVisOne-VL-2B`) — the shape the catalog hands out. |
| `engine` | string, optional | The engine, when the id does not carry the prefix. |
| `target_dir` | string, optional | The landing directory to delete. **It must still be inside a neuron-managed model root** — a path outside is refused. |

Give either `id` (with the engine) or `target_dir`.

### Outcome

| `outcome` | Meaning | HTTP |
|---|---|---|
| `deleted` | The installed copy was removed. | 200 |
| `not_installed` | **There was nothing there.** This is an **idempotent success**, not an error — a client may retry safely. | 200 |
| `partial` | The deletion failed halfway. What was already removed is still reported truthfully (`bytes_deleted`, `files_deleted`), and `error` says why. | 500 |

### What gets deleted

Only the model directory under a managed root: the weights **and** the
companion files that live in that same directory (`tokenizer.json`, the
projector `mmproj`, `config.json`, …). The **registration surface is not
touched** — the catalog keeps reporting the model as *supported*; it simply
has no on-disk copy any more, so the on-disk column flips by itself.

### The safety boundary

Before anything is removed, neuron confirms the target really is a managed
model directory — `<root>/<engine>/<id>`, at least two levels below a
neuron-managed root. Anything else is **refused with a reason**, and not one
byte is touched:

| `param` | When |
|---|---|
| `target_outside_managed_root` | The target is not inside any neuron-managed model root (including a traversal that escapes it). |
| `target_too_shallow` | The target is the engine layer, not a model directory. |
| `invalid_model_id` | The model id contains a traversal or an illegal character. |
| `missing_target` | Neither `id` nor `target_dir` was given. |
| `target_not_a_directory` | The target exists but is not a directory. |
| `target_not_verifiable` | The real path could not be verified against the managed roots — **not verifiable is not a pass**. |

### The space afterwards

The report carries the volume's free bytes **before** and **after** the
deletion plus the difference (`free_bytes_before`, `free_bytes_after`,
`reclaimed_bytes`), read through the **same** volume query the download face
uses — one number, one implementation, both platforms.

### The face itself

`GET /v1/models/removal` returns the machine-readable form of everything
above:

<!-- fields:removal -->
| Field | Type | Meaning | Empty-value semantics |
|---|---|---|---|
| `object` | string | Always `"model_removal_contract"`. | never empty |
| `contract` | string | Contract version, `neuron.models.removal/1`. | never empty |
| `endpoint` | string | The action endpoint, `/v1/models/delete`. | never empty |
| `method` | string | `POST`. | never empty |
| `descriptor_endpoint` | string | This face's own path, `/v1/models/removal`. | never empty |
| `performs_deletion` | string | Always `"neuron"` — the client never deletes files itself. | never empty |
| `request_fields` | array | The body fields: `id`, `engine`, `target_dir`. | never empty |
| `outcomes` | array | `deleted`, `not_installed`, `partial`. | never empty |
| `not_installed_semantics` | string | Always `"idempotent_success"` — a target that was not there is a success, not an error. | never empty |
| `rejections` | array | One entry per refusal: `param` + `reason`. | never empty |
| `param` | string | The machine-readable refusal parameter (one per row of `rejections`). | never empty |
| `reason` | string | The human-readable refusal reason. | never empty |
| `managed_roots` | array | The neuron-managed roots this build searches, absolute paths. | never empty |
| `safety_rule` | string | The boundary in one sentence. | never empty |
| `path_rule` | string | `<model_root>/<engine>/<id>`. | never empty |
| `report_fields` | array | The fields the removal report carries. | never empty |
| `space` | object | The volume's free bytes before and after the deletion. | never empty |
| `free_bytes_before` | number | The volume's free bytes right before the deletion. | `null` = unknown |
| `free_bytes_after` | number | The volume's free bytes right after the deletion. | `null` = unknown |
| `reclaimed_bytes` | number | after minus before. | `null` = unknown |
<!-- /fields -->

### Example

```json
{
  "object": "model_removal_report",
  "contract": "neuron.models.removal/1",
  "outcome": "deleted",
  "deleted": true,
  "engine": "llm",
  "model_id": "tencent/WeVisOne-VL-2B",
  "target_path": "C:\\Users\\me\\.neuron\\models\\llm\\tencent\\WeVisOne-VL-2B",
  "managed_root": "C:\\Users\\me\\.neuron\\models",
  "bytes_deleted": 1519209873,
  "file_count": 11,
  "files_deleted": ["config.json", "model.safetensors", "model.safetensors.index.json"],
  "free_bytes_before": 789801426944,
  "free_bytes_after": 791320636817,
  "reclaimed_bytes": 1519209873,
  "error": null
}
```

The legacy `DELETE /v1/models/{engine}/{id}` still exists and still removes
the directory — it is unchanged by this work (compatibility). It answers
`204 No Content` and reports nothing, so **use the removal face** when you
want to know what was deleted.

---

## Face 5 — Type & category face

`GET /v1/models/categories`

This face answers *"what kind of model is this, and — when it cannot run
or download here — why not?"* It exists because clients used to **derive**
the model-type tabs themselves, by collecting the `capabilities` and `engine`
strings of the supported / available faces into one word list. That
derivation was wrong: for the three **cloud-only** ids the supported face
carries `engine_impl: "cloud"` in those same slots, so the client grew a
**"Cloud" tab** — a tab that was not a model type at all, on a page that
lists *local* models, holding three entries that can neither run nor
download locally.

**Two axes, and a client uses one of each:**

| Axis | Field | What it answers | What a client does with it |
|---|---|---|---|
| **Type** | `types[]` | *Which kind of model is this?* (`llm` / `asr` / `ocr` / …) | One tab per type on the local-models page. |
| **Category** | `categories[]` | *What state is it in locally?* (ready / downloadable / runtime-only / cloud-only / hardware / architecture) | Decides whether the entry belongs on the local-models page at all, and shows neuron's own reason when it does not. |

⚠️ **The type axis carries local types only.** It is derived from
`EngineType`, so an `engine_impl` value (`cloud`) can never appear in it —
there is no "Cloud" tab left to grow. The cloud-only family lives on the
**category** axis with `local: false`, which is the client's signal to keep
it **out** of the local-models page (put it on the provider page, or in a
"cannot run here" section — neuron says the classification and the reason,
it does not name client pages).

⚠️ **Every category carries neuron's own wording.** The `reason` of a
category is the verbatim `reason` of its members (when they agree), and every
member carries its own `reason` string — for the cloud family that is
neuron's own sentence:

> Cloud API model only — no open weights, and neuron ships no Qwen Cloud
> adapter, so there is no local loader path at all.

<!-- fields:categories -->
| Field | Type | Meaning | Empty-value semantics |
|---|---|---|---|
| `object` | string | Always `"model_categories"`. | never empty |
| `contract` | string | Contract version, `neuron.models.categories/1`. | never empty |
| `generated_at` | string | RFC 3339 timestamp of this response. | never empty |
| `client_rule` | string | The rule clients must follow: do not derive types or categories from `capabilities` / `engine`. | never empty |
| `type_axis` | object | The model-type axis (its `description`, `local_only`, `count`). | never empty |
| `category_axis` | object | The availability axis (its `description`, `count`). | never empty |
| `types` | array | One entry per non-empty local type, in `EngineType` order. | never empty (may be an empty array on an empty root) |
| `categories` | array | One entry per category of the closed vocabulary — **all six**, even when a family currently holds nothing. | never empty |
| `model_types` | object | Lookup: catalog id → type id. Only ids that have a local type appear. | never empty (may be an empty object) |
| `model_categories` | object | Lookup: catalog id → {category, type, state, reason}. | never empty (may be an empty object) |
| `counts` | object | {types, categories, models, architectures, accels, engines} — how many of each. | never empty |
| `architecture_axis` | object | The architecture axis (its `description`, `count`, `vocabulary`, `filter_param`, `match`). | never empty |
| `architectures` | array | One entry per architecture token — the values a client can filter by. | never empty (may be an empty array) |
| `accel_axis` | object | The acceleration axis (its `description`, `count`, `vocabulary`, `filter_param`, `match`). | never empty |
| `accels` | array | One entry per acceleration tier — the values a client can filter by. | never empty (may be an empty array) |
| `engine_axis` | object | The backend-engine axis (its `description`, `count`, `vocabulary`, `filter_param`, `match`). | never empty |
| `engines` | array | One entry per execution backend — the values a client can filter by. | never empty (may be an empty array) |
| `model_architectures` | object | Lookup: catalog id → its architecture tokens. | never empty (may be an empty object) |
| `model_accels` | object | Lookup: catalog id → its acceleration tiers. | never empty (may be an empty object) |
| `model_engines` | object | Lookup: catalog id → its execution backends. | never empty (may be an empty object) |
| `architecture` | string / null | The declared weight architecture of the entry. | null = not declared |
| `local_count` | number | How many of this architecture's entries are **local** — the client uses it to decide whether the token is worth offering on the local-models page. | never empty |
| `vocabulary` | string | What an architecture token is, in one sentence. | never empty |
| `filter_param` | string | The query parameter the filter uses (`architecture`). | never empty |
| `match` | string | How a filter value is matched against a token. | never empty |
| `description` | string | What the axis answers, in one sentence. | never empty |
| `local_only` | boolean | `true` on the type axis: only local types are listed there. | never empty |
| `count` | number | How many entries the axis / the category holds. | never empty |
| `id` | string | The type id (`llm`) or the category id (`cloud_only`). | never empty |
| `label` | string | A display label. Clients may map it to their own i18n and fall back to the raw `id`. | never empty |
| `kind` | string | `local` / `cloud_api` / `unsupported` — the nature of the family. | never empty |
| `local` | boolean | **Whether this family belongs to the local-models page.** `false` for `cloud_only`, `hardware_insufficient`, `architecture_unsupported`. | never empty |
| `criteria` | string | How the family is decided, in one sentence. | never empty |
| `reason` | string / null | neuron's own wording for the family (the members' reason when they agree). `null` when there is nothing to explain. | null = nothing to explain |
| `models` | array | The entries in this type / this category. | never empty (may be an empty array) |
| `model_id` | string | Bare model id (no engine prefix). | never empty |
| `engine` | string / null | The engine slot (`llm` / `asr` / …). `null` for the explicitly-unsupported family — `cloud` is an `engine_impl`, not a slot. | null = no engine slot |
| `engine_impl` | string | The engine implementation (`candle` / `llamacpp` / `cloud` / …), verbatim. | may be empty for entries found on disk but absent from the catalog |
| `engine_unavailable_reason` | string | Why this build cannot serve the entry's own leg — the **same sentence** as the two catalog faces. | `null` = the leg is compiled in, or there is no leg to miss |
| `available` | boolean | On an **engine-axis** token: whether this build has that leg compiled in (`catalog::feature_on`). | never empty |
| `type` | string / null | The model type of the entry. `null` for the explicitly-unsupported family. | null = no local type |
| `category` | string | The availability category of the entry (see the table below). | never empty |
| `state` | string / null | `downloaded` / `downloadable` / `runtime_only`. `null` when the entry has no local state. | null = no local state |
<!-- /fields -->

### The filter axes (three filter dimensions)

The face carries **five** axes, and each one answers a different question:

| Axis | Question | Used for |
|---|---|---|
| `types[]` | What kind of model is this? (`llm` / `asr` / `embedding` / …) | the **tabs** of the local-models page |
| `categories[]` | Can it run or download locally — and if not, why? | the "why not" reason, in neuron's own words |
| `architectures[]` | Which family / weight format? | the **filter** (`?architecture=`) |
| `accels[]` | Which acceleration tier can run it? | the **filter** (`?accel=`) |
| `engines[]` | Which execution backend serves it? | the **filter** (`?engine_impl=`) |

⚠️ **The three filter axes share one shape** — each entry carries `id`,
`label`, `count`, `local_count` and `models[]` ⇒ ⇒ a client renders all three
dropdowns with one piece of code.

⚠️ **The architecture axis does not replace the type axis.** Filtering by
`qwen3` mixes chat, ASR and embedding models — a user asking "which
embedding models?" is asking the type axis. And the three cloud-only
entries have **no weight architecture** (`architecture` is `null` — they
have no weights at all), so "architecture" can never tell a client *why*
they cannot run locally; only the category axis carries that sentence.

Each token carries `count` (how many entries carry it) and `local_count`
(how many of those are local). A client that only shows local models uses
`local_count` to decide whether the token is worth offering — the cloud-only
family sits under a token whose `local_count` is `0`.

⚠️ **The backend-engine axis cannot grow one either** — a cloud API entry has
**no** local backend ⇒ ⇒ its `engines` is an empty array ⇒ ⇒ `cloud` never
appears as a backend value. And a model served by two engines lists **both**
(`sensevoice-small`: sherpa and tract) ⇒ ⇒ that is what "multiple engines for
one model" looks like on the wire.

### The category vocabulary (closed set)

| Category | `local` | Meaning | How it is decided |
|---|---|---|---|
| `local_ready` | `true` | Runs locally, weights already in a neuron-managed root. | The entry is on disk. |
| `local_downloadable` | `true` | Runs locally, has at least one public download source. | The entry has a download source and is not on disk. |
| `local_runtime_only` | `true` | Runs locally, but there is no one-click download. | The entry has no download source; it carries neuron's `runtime_only_reason`. |
| `cloud_only` | `false` | Cloud API only — no open weights, no neuron adapter. | `UnsupportedCategory::CloudOnly` in the capability catalog. |
| `hardware_insufficient` | `false` | Open weights exist, but no single host can serve them. | `UnsupportedCategory::HardwareInsufficient`. |
| `architecture_unsupported` | `false` | None of neuron's engines ships a loader for this architecture. | `UnsupportedCategory::ArchitectureUnsupported`. |

⚠️ **The vocabulary is closed** — a client that meets an unknown category
shows it verbatim rather than folding it into "other". `count == 0` means
the family exists but holds no entry right now (the category axis lists all
six regardless; the type axis lists only the types that currently hold
entries, so no empty tab is rendered).

### Error semantics

This face is **read-only** and never fails per model: no query parameters,
no body, no 404 for a single id. A client that cannot read it keeps the
available face working — the two faces are independent routes with
independent contracts.

## Static catalog vs runtime-derived — the boundary

| Fact | Where it comes from | Can it be derived at runtime? |
|---|---|---|
| Which model ids exist | `SupportedModel` enum (`src/models/supported.rs`) | **No** — it is the compile-time registry of what neuron knows. |
| Download addresses | The same enum (one source list per model) | **No** — addresses are facts about the upstream repositories. |
| Why a model has no address | The same enum (`runtime_only_reason`) | **No** — it is a statement about upstream layout and prep tooling. |
| Which backend serves it | The enum (`engine_impl`) | Partly — the registry knows what is *registered*, the enum knows what *could* be. |
| Capability styles, input/output modalities, streaming, tools | The capability catalog (`src/capabilities/catalog.rs`) | Partly — these are compile-time declarations, not runtime probes. |
| Architecture, embedding dimensions | `src/models/supported.rs` | **No** — a static declaration, deliberately available without loading weights. |
| Quantization tier | **The weights themselves** (file name) | **Yes** — read from disk. |
| Whether the weights are present, their size and file count | The on-disk registry | **Yes** — scanned. |
| Whether this device can fit the model | The runtime's own admission gate (`memory_fit_for`) | **Yes** — computed against this device's budget. |
| Disk / memory / VRAM cost | `models/manifest/resource-profiles.json` | **No** — only a same-class real-device measurement can produce it. |

The rule of thumb: **what the upstream repository looks like is static; what
this device looks like is measured.** The static part lives in one enum so
there is exactly one copy in the codebase.

**OCR** is the canonical runtime-only case and is therefore visible on the
supported face with `downloadable: false` and a `runtime_only_reason`
explaining that the det / rec / dict graphs live in three separate
upstream repositories and the ONNX graphs must be rewritten locally by
`prep_onnx_refactor --tool ppocr`.

---

## Compatibility with `GET /v1/models`

`GET /v1/models` is **unchanged** by this work: same path, same response
shape, same field semantics, same values. Existing clients keep working
unchanged.

| Client need | Old surface | New surface |
|---|---|---|
| "what can I download?" | `/v1/models` + `sources[]` | `/v1/models/available` |
| "what does neuron support at all?" | `/v1/models` (no runtime-only rows) | `/v1/models/supported` |
| "how heavy is it, and where does it land?" | nothing | `/v1/models/available` → `resources[]` / `download` |

**Migration path for clients:**

1. **Now** — keep reading `/v1/models`. Nothing breaks.
2. **Next** — switch the model-download sheet to `/v1/models/available`
   (it carries the same `id`, `sources`, `default_repo`, plus the cost
   fields and the resolved target path).
3. **Then** — use `/v1/models/supported` for the "why is this not
   available" view, so runtime-only families (OCR) stop looking broken.

neuron keeps serving `/v1/models` for as long as any client uses it.
