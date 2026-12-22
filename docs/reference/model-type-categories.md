---
title: Model Type & Category Face
---

# Model Type & Category Face (neuron's single source for *model type*)

> This face answers two things: *what kind of model is this*, and — when it
> cannot run or download here — *why*. neuron owns the model type and the
> availability category; clients must **not** derive tabs from
> `capabilities` + `engine` any more.

## Why this face exists

The user said:

> what model type is the Cloud tab on the local models page — every bit of data
> on that page should come from neuron's interfaces, including the model types
> and the available models, on mobile and on desktop alike.

**The root cause, in three steps (each verifiable in the tree):**

1. On neuron's supported face, the **explicitly-unsupported** rows carry their
   `engine_impl` in `capabilities` and `engine` — for the three **cloud-only**
   ids that is `cloud` (`UNSUPPORTED_MODELS` in
   `src/capabilities/catalog.rs`).
2. The client collected the words of `capabilities` **and** `engine` into one
   list and called them tabs (`neuronCapabilityWords` in
   `shadow-desktop/src/lib/neuronModelSurface.ts`, and the line-for-line
   twin in `shadow-mobile/lib/services/models/neuron_model_surface.dart`).
3. ⇒ ⇒ the **local models** page grew a **"Cloud" tab** — not a model type
   at all, holding three entries that can neither run nor download locally.

**This cut's answer**: neuron serves a **fifth face**
(`GET /v1/models/categories`). The type axis carries **local types only** ⇒
⇒ there is **structurally** no "Cloud" tab left to grow; the cloud-only
family lands on the category axis as `cloud_only` with `local: false` ⇒ ⇒
the client has an explicit signal to keep it **out** of the local-models page
and to show neuron's own reason.

## Interface contract

| Item | Value |
|---|---|
| **Path** | `GET /v1/models/categories` |
| **Method** | `GET` (read-only, no side effects, no query parameters, no body) |
| **Contract version** | `neuron.models.categories/1` (the `contract` field of the response) |
| **Authentication** | Same as the other two catalog faces |
| **Response** | `object=model_categories` + two axes + two lookup tables |
| **Errors** | **No per-model 404** (there are no query parameters); a failed read is a **route-level** failure and does **not** affect the available face |
| **Compatibility** | `GET /v1/models/supported` and `GET /v1/models/available` are **byte-for-byte unchanged** ⇒ ⇒ existing clients keep working |

### Response shape

```text
object           "model_categories"
contract         "neuron.models.categories/1"
generated_at     <RFC 3339>
client_rule      "the client must NOT derive types or categories from capabilities / engine"
type_axis        { description, local_only: true, count }
category_axis    { description, count }
architecture_axis{ description, count, vocabulary, filter_param, match }
accel_axis       { description, count, vocabulary, filter_param, match }
engine_axis      { description, count, vocabulary, filter_param, match }
types[]          one entry per **non-empty** local type (order = EngineType order)
categories[]     one entry per category of the closed vocabulary — **all six**
architectures[]  one entry per architecture token (the filter vocabulary)
accels[]         one entry per acceleration-tier token (the filter vocabulary)
engines[]        one entry per backend-engine token (the filter vocabulary)
model_types      { catalog id → type id }
model_categories { catalog id → {category, type, state, reason} }
model_architectures { catalog id → its architecture tokens }
model_accels     { catalog id → its acceleration-tier tokens }
model_engines    { catalog id → its backend-engine tokens }
counts           { types, categories, models, architectures, accels, engines }
```

Each `types[]` / `categories[]` entry:

```text
id        type id (llm) or category id (cloud_only)
label     display label (clients may map it to their own i18n; fall back to the raw id)
kind      local | cloud_api | unsupported
local     **whether this family belongs to the local-models page**
criteria  how the family is decided, in one sentence
reason    neuron's own wording (the members' reason when they agree) | null
count     how many entries the family holds
models[]  entries: { id, model_id, engine, engine_impl, type, category, state, reason }
```

### The two axes

| Axis | Field | Answers | The client uses it for |
|---|---|---|---|
| **Type** | `types[]` | Which kind of model is this | One tab per type on the local-models page |
| **Category** | `categories[]` | What state is it in locally | Whether the family belongs on the local-models page at all, and neuron's reason when it does not |
| **Architecture** | `architectures[]` | Which family / weight format | The **filter** dropdown — not a tab |
| **Acceleration** | `accels[]` | Which acceleration tiers can serve the leg | The **filter** dropdown — not a tab |
| **Backend engine** | `engines[]` | Which execution backends can serve it (multi-engine lives here) | The **filter** dropdown, plus side-by-side multi-engine comparison |

## The architecture axis and the architecture filter

The follow-up question was:

> the supported architecture could just be returned in the model list, and the
> interface could support filtering by architecture

**Both halves are now true** — and the second half was the missing one:

- **returned**: every entry of the supported face and the available face
  carries `architecture` (the declared weight architecture) **and**
  `architectures` (the filterable token set).
- **filterable**: both faces accept `?architecture=<token>`.

| Item | Value |
|---|---|
| **Parameter** | `?architecture=<token>` on `GET /v1/models/supported` and `GET /v1/models/available` |
| **Match** | case-insensitive **exact** match against the entry's `architectures` list |
| **Several values** | comma-separated = OR (`?architecture=bert,whisper`) |
| **Unknown value** | **200 with an empty list** — never an error (the same rule as the legacy `?engine=`) |
| **Echo** | `filter.architecture` (`null` when nothing was filtered) |
| **Count** | `count` always equals the length of `data` |

⚠️ **The vocabulary is the union of two declared sources** — the declared
weight architecture (`architecture`: only the handful of models the repo can
vouch for) **and** the model-family tags (`families`: every entry has those).
Both are static declarations, because the catalog face does not load weights;
the runtime truth is read back from the GGUF header by the loading face, and
the loading face wins when the two disagree.

⚠️ **An entry with no declared architecture never matches.** Its
`architectures` list is empty, and "not declared" is not "an architecture
named null".

### The third axis — `architectures[]`

The face publishes the token vocabulary itself, so a client renders the filter
options from neuron's data instead of hard-coding a list:

| Field | Meaning |
|---|---|
| `architectures[]` | One entry per token: `id`, `label`, `count`, `local_count`, `models[]` |
| `local_count` | How many of that token's entries are **local** — the client uses it to decide whether the token is worth offering on the local-models page |
| `model_architectures` | Lookup: catalog id → its token list |

⚠️ **The architecture axis does not replace the type axis.** Filtering by
`qwen3` mixes chat, ASR and embedding models — a user asking "which
embedding models?" is asking the type axis. And the three cloud-only entries
have **no weight architecture** (`architecture` is `null` — they have no
weights at all), so "architecture" can never tell a client *why* they cannot
run locally; only the category axis carries that sentence.

⚠️ **On the real server exactly one token has `local_count == 0`** — and it
is `qwen3.8`, whose four members are the three cloud-only entries plus the
2.4T hardware-insufficient one ⇒ ⇒ a client that filters the local-models
page by architecture cannot grow a "Cloud" tab out of it.

## The three filter dimensions: acceleration and backend engine

The user's cut was:

> 基础架构 加速方案 后端引擎都支持筛选

⇒ ⇒ **All three filter axes** are server-side filters now, and **the three share
one implementation** (the client does not filter) ⇒ ⇒ the client renders three
filter dropdowns from neuron's data instead of hard-coding a list.

### What each axis answers

| Axis | Filter parameter | Answers | Vocabulary source |
|---|---|---|---|
| **Architecture** | `?architecture=` | Which family / weight format | declared architecture ∪ family tags (`architecture_tokens`) |
| **Acceleration** | `?accel=` | Which acceleration tiers can serve the leg | the engine capability declaration (`ENGINE_ACCELS`) |
| **Backend engine** | `?engine_impl=` | Which execution backends can serve it (**multi-engine** lives here) | the capability catalog rows (`model_engines`) |

⚠️ **Filtering ≠ tabbing** — the type axis (`types[]`) is still the tab dimension of
the local-models page ⇒ ⇒ none of the three axes answers "which kind of model is
this" ⇒ ⇒ filtering by `qwen3` still mixes chat / ASR / embedding together (only the
type axis answers that question).

### The one matching rule the three share

| Item | Value |
|---|---|
| **Parameters** | `?architecture=` / `?accel=` / `?engine_impl=` on `GET /v1/models/supported` and `GET /v1/models/available` |
| **Match** | case-insensitive **exact** match against the entry's own token list **in that dimension** |
| **Several values** | comma-separated = OR (`?accel=cpu,cuda`) |
| **Between the three** | **AND** (every dimension has to match) |
| **Unknown value** | **200 with an empty list** — never an error (the same rule as the legacy `?engine=`) |
| **Echo** | `filter.architecture` / `filter.accel` / `filter.engine_impl` (`null` when that dimension was not filtered) — **all three slots are always present** |
| **Count** | `count` always equals the length of `data` |
| **"not declared"** | an entry whose list for that dimension is **empty** ⇒ ⇒ **never matches** (empty ≠ "a value named null") |

⚠️ **The parameter names are the wire field names** (`architecture` / `accel` /
`engine_impl`) ⇒ ⇒ they avoid the legacy `?engine=` (the **capability slot**)
meaning ⇒ ⇒ the two parameter families cannot cross.

### The acceleration dimension (a static capability declaration, not a measurement)

| Backend leg | Acceleration tiers that can serve it | Evidence in the repo |
|---|---|---|
| `candle` | cpu／cuda／metal | `llm/candle_runtime.rs`: "this leg runs on CPU/CUDA/Metal only" |
| `mistralrs` | cpu／cuda | `llm/mistralrs_runtime.rs`: `Nvidia`⇒`Cuda(0)`; `Apple`／`Vulkan` have no counterpart |
| `litert` | cpu | `llm/litert_runtime.rs`'s `load(model, _device)` **drops the device argument** |
| `llamacpp` | cpu／cuda | `accel.rs`: the llama.cpp side does **not** forward `llama-cpp-2/vulkan` today |
| `ort` | cpu／cuda／directml／nnapi／openvino | `accel::detect_ort_providers` ＋ `DeviceKind::Nnapi if self.features.ort` |
| `sherpa` | cpu／cuda／directml／nnapi／openvino／qnn／vulkan | `asr/sherpa.rs`'s `SherpaProvider`, seven tiers verbatim |
| `burn` | cpu／vulkan | the `CompiledFeatures.vulkan` leg says "burn wgpu" verbatim |
| `mnn` | cpu／vulkan | `accel.rs`: the Vulkan tier ships with the backend (MNN's Vulkan is statically compiled in) |
| `tract` | cpu | tract has a CPU leg only |
| `paddle-ocr` | cpu | PP-OCR's **default executor is tract** (`src/ocr/paddle_runtime.rs` says it verbatim: "Default is tract — pure Rust, no external runtime binary — with `ort` as the explicit fast path") ⇒ ⇒ the default leg is CPU only; the `ort` path is picked by a **runtime** environment variable ⇒ ⇒ not a static capability declaration ⇒ ⇒ not in this table |

⚠️ **A tier without evidence is never written** (conservative) ⇒ ⇒ this dimension is
a **capability declaration**, **not** a measurement ⇒ ⇒ what actually runs here is
decided by the runtime admission gate (`accel::resolve_device_tier`) ⇒ ⇒ a client may
render filter options from it but must **not** treat it as "available on this machine".

⚠️ **The acceleration set is the union over the engines that serve the entry** — not
over the entry's own leg. On the real server `imagegen/moss-image` has
`engine_impl = moss-image` (a **model family**, not a backend) while the capability
catalog registers `candle` for it ⇒ ⇒ it is served by candle ⇒ ⇒ its tiers are
candle's. Getting this wrong makes the two grids disagree, and the entry becomes
invisible under every acceleration filter.

### The backend-engine dimension

**The backend tokens are derived from the leg table** (`catalog::ENGINE_LEGS` — the
same table the catalog face advertises with) ⇒ ⇒ **there is no second hand-written
backend list any more** (a second list is a drift source):

· **A leg's owner is the first row of that leg** ⇒ ⇒ aliases fold into their owner
(`gguf` → `llamacpp`, `onnx` → `tract`; the `burn` leg is called `voxcpm|ming3`
and its owner is `burn`).
· **Everything on the candle leg is `candle`** — `mage_vl` / `gemma2` / `mxbai` /
`jina` / `bge` / `whisper` / `moss-image` … ⇒ ⇒ **a model family is not a backend
id**.
· **A name whose leg is unconditional is its own token** — `ort` / `paddle-ocr`
(any build accepts them).
· **`cloud` gets no token** — it is not in the leg table at all ⇒ ⇒ those three
entries carry an **empty** `engines` array ⇒ ⇒ the "Cloud" family cannot grow on
the backend-engine axis either.
· **A remote API gets no token** — `cohere` is a **hosted endpoint**
(`src/rerank/cohere.rs` says it verbatim: it forwards requests to Cohere's hosted
endpoint instead of running weights in-process) ⇒ ⇒ it is not a local execution
backend ⇒ ⇒ it sits next to `cloud` (`NON_LOCAL_BACKENDS`).

⚠️ **The empty string gets no token either** — the entries that are on disk but
not in the download catalog (dropped in by hand) are served by nobody we know of
⇒ ⇒ their `engines` is an **empty** array ("not declared").

⚠️ **A missing leg is explained, never silently dropped** — when this build has
not compiled the leg an entry needs, that row's `engine_impl` advertises
`unavailable` (the 2026-12-22 "advertise only the legs this build really has"
cut) and the **same sentence** lands in `engine_unavailable_reason` ⇒ ⇒ all three
faces (supported / available / categories) carry **one** wording ⇒ ⇒ two batches
of catalog semantics cannot disagree. Each backend token on the type face also
carries `available` (does this build have that leg) ⇒ ⇒ a client can mark the
option "this brain did not compile that leg".

### Multi-engine (`engines[]` may hold two values)

**Source = the capability catalog rows** — one model may have two rows ⇒ ⇒ two
values in `engines[]` (e.g. `sensevoice-small` = `sherpa` ＋ `tract`; `supported.rs`
says it verbatim: "usually one, two when two engines serve the same id") ⇒ ⇒ this
dimension **natively supports multi-engine comparison**: filter once by
`?engine_impl=sherpa` and once by `?engine_impl=tract` ⇒ ⇒ the client puts the two
results side by side ⇒ ⇒ that is the candidate set for one model on two backends.

⚠️ **This is "which backends can serve it" (a static declaration), not "which one
ran faster" (a measurement)** ⇒ ⇒ the measured side is the other cut (neuron's
multi-engine benchmark & recommendation, `GET /v1/engines/recommendation`) ⇒ ⇒ the two
sides must share one backend-id domain (see below).

### ⚠️ Alignment with the "multi-engine benchmark & recommendation" cut

That cut lives in another worktree (`.worktrees/feat-bench-recommendation-20261220`,
`src/models/recommendation.rs` in flight) ⇒ ⇒ **the two sides do not speak the same
vocabulary today** ⇒ ⇒ they must be aligned before merging (**now is the cheapest
moment** — that cut's recommendation artifact is still an **empty shell**:
`docs/benchmarks/data/recommendations/recommendations.json` is 433 B with
`entries` = 0 ⇒ ⇒ its vocabulary is **not fixed yet**):

| Item | This cut (three-dimension filter) | That cut (multi-engine recommendation) | The gap |
|---|---|---|---|
| **Backend field name** | `engines[]` (filter parameter `engine_impl`) | `backend` (`recommended.backend` / `candidates[].backend`) | **two names for the same family of things** |
| **Backend-id domain** | **derived from the leg table** (`catalog::ENGINE_LEGS` ⇒ the leg's owner): candle-hosted families fold into `candle`; aliases fold into their owner (`gguf` → `llamacpp`, `onnx` → `tract`); `cloud` / `cohere` / the empty string **get no token** | `bench/model_matrix.rs`'s `Engine.id` = `candle`／`mistralrs`／`litert`／`mnn`／`sherpa`／`tract` ＋ **`candle-bge`／`candle-mxbai`／`candle-jina`／`cohere`** | **that side mixes model families and capability names in** ⇒ ⇒ its `candle-bge` has **no counterpart** in this cut's domain |
| **Acceleration shape** | `accels[]` = **bare tier tokens** (`cpu`／`cuda`／`metal`／`directml`／`nnapi`／`openvino`／`qnn`／`vulkan`) | `RecommendedOption.accel` = a **compound expression** (`device=cpu`／`device=cuda`／`dtype=bf16`) | **same field name, different value shape** ⇒ ⇒ `?accel=cuda` does not line up with `candidates[].accel` |
| **What "multi-engine" means** | the capability catalog has **several rows for one model** ⇒ ⇒ two values in `engines[]` (**which backends can serve it**, static) | the bench **runs one cell per backend for the same model** (**which one ran faster**, measured) | **two sides of the same thing** (candidate set vs measurement) ⇒ ⇒ different sources ⇒ ⇒ "can serve it" ≠ "ran it" |

⚠️ **The alignment this cut proposes (three items)**:

1. **One backend-id domain** — that cut's `Engine.id` should use this cut's nine
   values (`candle-bge`／`candle-mxbai`／`candle-jina`／`cohere` are **not**
   backends ⇒ ⇒ they are **model families on some backend** ⇒ ⇒ they belong in a
   "model family" column, not in a backend id).
2. **Split the acceleration into two columns** — that cut's `device=cpu` compound
   string becomes `device` ＋ `dtype` (its `WeightIdentity` already keeps
   `quantization` and `dtype` apart ⇒ ⇒ the same ruler) ⇒ ⇒ the extracted `device`
   is on the same dimension as this cut's `accels[]` ⇒ ⇒ the client does not have to
   split strings.
3. **Let the recommendation face take the three filters too** — its query parameters
   are only `platform` / `model` / `capability` / `include_stale` today ⇒ ⇒ adding
   `backend` / `accel` is what makes "multi-engine comparison" **line up with the
   catalog filters** (the filtered candidates = the compared candidates).

⚠️ **`cloud` must never enter the backend-id domain** — this cut already keeps
`cloud` (not in the leg table at all) and `cohere` (a remote API) out of the
token set (a gate judgement pins it: **the code must not contain the literal
`"cloud"`**, and the backend vocabulary must **not** be hand-written a second
time) ⇒ ⇒ that cut's candidates must not name a cloud API either.

## The type vocabulary

A type id **is** neuron's `EngineType` wire name ⇒ ⇒ it lines up one-for-one
with the eleven families the clients already know:

| Type id | What it is |
|---|---|
| `llm` | chat / text LLM |
| `tts` | text to speech |
| `asr` | speech recognition |
| `rerank` | reranking |
| `embedding` | embeddings |
| `vision` | vision |
| `decision` | decision models |
| `ocr` | optical character recognition |
| `imagegen` | image generation |
| `vad` | voice activity detection |
| `music` | music generation |

⚠️ **The type axis carries local types only** — it is derived from
`EngineType`, so an `engine_impl` value (`cloud`) can never appear in it.
⚠️ **A type with no entry right now is not listed** ⇒ ⇒ no empty tab.

## The category vocabulary (closed set)

| Category | `local` | Meaning | How it is decided | neuron's own wording (do not rewrite) |
|---|---|---|---|---|
| `local_ready` | `true` | Runs locally, weights already in a managed root. | On-disk fact. | — (nothing to explain) |
| `local_downloadable` | `true` | Runs locally, has a public download source. | Has a source and is not on disk. | — (nothing to explain) |
| `local_runtime_only` | `true` | Runs locally, but there is no one-click download. | No download source; the entry carries neuron's `runtime_only_reason`. | the entry's own `runtime_only_reason` (e.g. PP-OCR: det / rec / dict live in three upstream repos and need a local prep) |
| `cloud_only` | `false` | **Cloud API only** — no open weights, no neuron adapter. | `UnsupportedCategory::CloudOnly` in the capability catalog. | *Cloud API model only — no open weights, and neuron ships no Qwen Cloud adapter, so there is no local loader path at all.* |
| `hardware_insufficient` | `false` | Open weights exist, but no single host can serve them. | `UnsupportedCategory::HardwareInsufficient`. | *Open weights exist, but no single host can serve them: ~2.4T total / ~95B active parameters means bf16 ≈4.8 TB (FP8 ≈2.4 TB, NVFP4 ≈1.2 TB). neuron has no tensor/pipeline/expert parallelism or multi-node serving. The Qwen3.5 MoE loader can parse the config, but parsing is not serving.* |
| `architecture_unsupported` | `false` | None of neuron's engines ships a loader for this architecture. | `UnsupportedCategory::ArchitectureUnsupported`. | — (**no entry today**: the vocabulary declares the family so clients know it) |

⚠️ **Category and reason are the same source** — the category is declared next
to the reason (`UnsupportedModel::category`) ⇒ ⇒ a family's `reason` is its
members' `reason` ⇒ ⇒ the client shows neuron's sentence **verbatim**.

## Client migration checklist (plan only — no client code in this cut)

### Desktop (`shadow-desktop`)

| # | File | Where (**which lines**) | Today (self-derived / old shape) | Change to (which interface call replaces it) | What **local capability is lost** by the replacement | Landed? |
|---|---|---|---|---|---|---|
| D1 | `src/lib/encephalonClient.ts` | the `neuron` namespace, `categories()` at **3441** (next to `catalog()`/`supported()`/`available()`) | three faces only | `categories(): Promise<NeuronCategoryFace | null>` hitting `GET /v1/models/categories`; a failed read returns **null** (it cannot take the available face down) | the assumption that "three faces are enough" — there is now a fourth to wait for; in exchange the type is no longer self-derived | ✅ landed in `b79d3dc0` |
| D2 | `src/lib/encephalonClient.ts` | the type declarations, **1375–1472** (`NeuronCategoryFace` / `parseNeuronCategoriesFace`) | two entry types | add `NeuronCategoryFace` / `NeuronCategory` / `NeuronModelType` mirroring this face | the freedom to define the type fields client-side — **the parser drops undeclared fields** (see D11) | ✅ landed in `b79d3dc0` |
| D3 | `src/lib/neuronModelSurface.ts` | `neuronCapabilityWords()` at **151** | collects `capabilities` **and** `engine` as tab words ⇒ ⇒ `cloud` became a tab | **stop deriving tabs here** (the comment now says "the new page must not call it"); take the tab names from `types[].id` | **the local fallback that read the capability words off the entries** — when the type face cannot be read there is no second source any more (the UI says so instead); in exchange the "Cloud" tab cannot grow | ✅ landed in `b79d3dc0` (now **dead code**: no call site in the repo) |
| D4 | `src/lib/neuronModelSurface.ts` | `neuronCategoryById()` near **353** (＋ `neuronUnavailableReason()`) | reads `unsupported_reason` / `runtime_only_reason` off the entry | read the category axis `reason` instead, **verbatim** | the ability to phrase the reason client-side — the words shown must be neuron's own | ✅ landed in `b79d3dc0` |
| D5 | `src/stores/modelDownloadStore.ts` | state **64–66** (`categories` / `categoriesError`) + `init()` **197–223** | `available` / `supported` / `catalog` | add a `categories` slot; fetch it with its **own** catch (the `categoriesPromise` at **197**) ⇒ ⇒ a failed type-face read leaves the list working | the old possibility that a failed type-face read takes the whole page down — now only that family is lost | ✅ landed in `b79d3dc0` |
| D6 | `src/pages/LocalModelsPage.tsx` | the `tabs` derivation, **316–319** (`neuronLocalTypeIds(categories)`) | `neuronCapabilityWords(supported) + neuronCapabilityWords(available)` → dedupe → `modelCapabilityTabs` | use `categories?.types.map(t => t.id)` (**neuron's order, not re-sorted**); when the face is unavailable fall back to `NEURON_FALLBACK_CAPABILITY` (llm) | **the client's own say over which tabs exist and in what order** — that now belongs to neuron; in exchange a new neuron family shows up on both ends at once | ✅ landed in `b79d3dc0` |
| D7 | `src/pages/LocalModelsPage.tsx` | the row filter, **341–347** | filters by `engine` | filter by **type**: `neuronTypeOf(categories, e.id) === capability`; ⚠️ **when the type face is unavailable it still falls back to filtering by `engine`**, with a visible note | the precedence of "filter by `engine` slot" while the type face is available (⚠️ an `engine` slot is a **capability slot**, **not** a model type) | ✅ landed in `b79d3dc0` |
| D8 | `src/pages/LocalModelsPage.tsx` | `unavailableGroups` **369–390** + the rendering at **521–535** | the not-installable family is **flat** | group by the category axis: the three `local === false` families each get a section, each entry showing neuron's own reason; ⚠️ entries the face does not classify **stay in the old section** (they must not vanish silently) | the "one flat list" layout — replaced by one section per family | ✅ landed in `b79d3dc0` |
| D9 | `src/components/models/modelCapabilityTabs.tsx` | `modelCapabilityTabs(words)` **72–78** + `ICONS` from **54** | word → tab (the icon table is open) | **no logic change**; feed it `types[].id`; **keep the fallback icon** (`ICONS[w] ?? <Boxes/>` at **76**) | the limit that a family outside the local word list is unrecognised — the fallback icon shows it immediately | ✅ landed in `b79d3dc0` |
| D10 | `src/pages/ProvidersPage.tsx` | the provider page | its own data sources | to surface the cloud family there, read the `cloud_only` family from the category axis (`local: false` ⇒ explicitly **not** a local model) and show neuron's own reason | —— (not done ⇒ no change) | ⬜ **not landed** (`b79d3dc0` did not touch this file) |
| D11 | `src/lib/encephalonClient.ts` | `NeuronCategoryFace` **1375** + `parseNeuronCategoriesFace()` **1450–1472** | the parser keeps **only** `types`/`categories`/`model_types`/`model_categories` ⇒ ⇒ **undeclared fields are dropped** | add `architectures`/`accels`/`engines` (the three axes' token lists) ＋ `model_architectures`/`model_accels`/`model_engines` (the three lookups), and let the parser keep them | **the protection that silently hid a new dimension** — the parser **must** be changed in the same commit, or the three filter dropdowns stay empty | ⬜ **to do** (new in this cut) |
| D12 | `src/lib/encephalonClient.ts` | the `neuron` namespace, next to `categories()` **3441** | only `categories()` | add `supportedFiltered({architecture, accel, engine_impl})` / `availableFiltered(...)` ⇒ ⇒ **hand the three parameters to the server** (`?architecture=`/`?accel=`/`?engine_impl=`) | the local "filter once more in the browser" fallback — filtering is **performed by neuron**; in exchange both ends read the same number | ⬜ **to do** (new in this cut) |
| D13 | `src/lib/neuronModelSurface.ts` | new (next to `neuronLocalTypeIds`) | none | add `neuronFilterTokens(face, dim)`: read the tokens of the three axes ＋ `local_count` (the client uses it to decide whether a token is worth offering on the local-models page) | the possibility of hard-coding an architecture / acceleration / backend list client-side (it never should have) — the vocabulary belongs to neuron | ⬜ **to do** (new in this cut) |
| D14 | `src/pages/LocalModelsPage.tsx` | the local-models toolbar (near **316**, next to the tabs) | no filters | add three filter dropdowns (architecture / acceleration / backend engine) fed by D13; ⚠️ **filtering ≠ tabbing** (the filters and the type tabs **coexist**); a selection goes through D12's server-side filter | the old "list everything and filter in the browser" — replaced by a server-side filter (the list gets shorter, but the **count matches the server's**) | ⬜ **to do** (new in this cut) |
| D15 | `src/lib/encephalonClient.ts` | the **axis-entry** type of `NeuronCategoryFace` ＋ the axis-entry parsing in `parseNeuronCategoriesFace()` (same place as D11) | the parser does **not** know the `available` slot on an axis entry ⇒ ⇒ the client cannot tell "this brain did not compile that leg" | parse `available` (boolean) on the axis entries ＋ `engine_unavailable_reason` (string | null) on the entries ⇒ ⇒ a row with a missing leg **carries its reason** | the old "show a row with a missing leg like any other row" — now the **reason must be shown**, otherwise the user sees a dropdown that leads nowhere and is not told why | ⬜ **to do** (new in the alignment cut) |
| D16 | `src/pages/LocalModelsPage.tsx` | the **option rendering** of the backend-engine dropdown (next to the three dropdowns D14 adds) | no way to say "this brain did not compile that leg" | read the `available` D15 parses ⇒ ⇒ mark that option "this brain did not compile that leg" and **do not preselect it** | the old "offer a leg this machine cannot run as a normal option" — now it **must** be marked | ⬜ **to do** (new in the alignment cut) |

### Mobile (`shadow-mobile`)

| # | File | Where (**which lines**) | Today (self-derived / old shape) | Change to (which interface call replaces it) | What **local capability is lost** by the replacement | Landed? |
|---|---|---|---|---|---|---|
| M1 | `lib/services/encephalon/encephalon_client.dart` | the `neuron` namespace, `neuronCategories()` at **2756** (next to `neuronSupported()` at **2735**) | three faces only | `neuronCategories(): Future<NeuronCategoryFace?>` hitting `GET /v1/models/categories`; a failed read returns **null** (not an empty face) | the assumption that "three faces are enough" — there is now a fourth to wait for; in exchange the type is no longer self-derived | ✅ landed in `b79d3dc0` |
| M2 | `lib/services/models/neuron_model_surface.dart` | `neuronCapabilityWords()` at **107** (line-for-line twin of the desktop one) ＋ `neuronTypeOf()` near **137** | collects `capabilities` + `engine` as tab words | **stop using it** (the comment now says "the new page must not call it"); `neuronTypeOf()` reads **only** the face's `model_types` | **the local fallback that read the capability words off the entries** — when the type face cannot be read there is no second source any more (the UI says so instead); in exchange the "Cloud" tab cannot grow | ✅ landed in `b79d3dc0` (now **dead code**: no call site in the repo) |
| M3 | `lib/providers/neuron_pull_provider.dart` | state **44–55** (`categories` / `categoriesError`) + `_loadCategories()` **226–239** | `catalog` / `supported` | add a `categories` slot; `_loadCategories()` **does not block the list** (a failed read only loses the tab grouping, the catalog still shows) | the old possibility that a failed type-face read takes the whole page down — now only that family is lost | ✅ landed in `b79d3dc0` |
| M4 | `lib/screens/model_management_screen.dart` | the card's secondary line, `neuronTypeWords(...)` at **300–302** (the field at **435–436**, the rendering at **467–469**) | `for (final c in entry.capabilities) catalogCapabilityLabel(l10n, c)` | render the face's `type` instead (look it up by id in `model_types`); `capabilities` is **no longer** a type source | the ability to treat an entry's own `capabilities` as its type — ⚠️ **the price**: an entry the face does not classify (empty `typeWords`) shows **no type word at all** (`capabilities` must not step in) | ✅ landed in `b79d3dc0` |
| M5 | `lib/widgets/models/capability_labels.dart` | `catalogCapabilityLabel()` at **13** ＋ `neuronTypeLabel()` at **65–66** | capability → user language (unknown shown verbatim) | a type id *is* an engine slot ⇒ ⇒ **reuse the same table** (a second table would drift); unknown values shown verbatim | the possibility of a second type → user-language table (in exchange the phone and the desktop show the same word) | ✅ landed in `b79d3dc0` |
| M6 | `lib/widgets/models/neuron_download_sheet.dart` | `neuronCategoryOf(...)` at **360–363** ＋ the grouping at **510–514** | everywhere that consumes `capabilities` | types via `model_types`, categories via `model_categories`; group by family and show neuron's own reason | the "one flat list of the not-installable family" layout — replaced by one section per family | ✅ landed in `b79d3dc0` |
| M7 | `lib/services/models/known_models.dart` | the header comment **27–29** | lists three faces | add the fourth (type & category face) and note that the static table takes no part in type rendering | the possibility of the static table taking part in type rendering — that file now keeps only the **factory defaults** (context window / max output / input modalities / inference tier and mappings) | ✅ landed in `b79d3dc0` |
| M8 | `lib/services/encephalon/encephalon_client.dart` | `NeuronCategoryFace` **4483** + `parseNeuronCategoriesFace()` **4515–4600** | the parser keeps **only** `types`/`categories`/`modelTypes`/`modelCategories` ⇒ ⇒ **undeclared fields are dropped** | add `architectures`/`accels`/`engines` (the three axes' token lists) ＋ `modelArchitectures`/`modelAccels`/`modelEngines` (the three lookups), and let the parser keep them | **the protection that silently hid a new dimension** — the parser **must** be changed in the same commit, or the three filter dropdowns stay empty | ⬜ **to do** (new in this cut) |
| M9 | `lib/services/encephalon/encephalon_client.dart` | next to `neuronCategories()` **2756** | only `neuronCategories()` | add `neuronSupportedFiltered({architecture, accel, engineImpl})` / `neuronAvailableFiltered(...)` ⇒ ⇒ **hand the three parameters to the server** (`?architecture=`/`?accel=`/`?engine_impl=`) | the local "filter once more on the device" fallback — filtering is **performed by neuron**; in exchange both ends read the same number | ⬜ **to do** (new in this cut) |
| M10 | `lib/services/models/neuron_model_surface.dart` | new (next to `neuronTypeOf()` **137**) | none | add `neuronFilterTokens(face, dim)`: read the tokens of the three axes ＋ `local_count` (the client uses it to decide whether a token is worth offering on the local-models page) | the possibility of hard-coding an architecture / acceleration / backend list client-side (it never should have) — the vocabulary belongs to neuron | ⬜ **to do** (new in this cut) |
| M11 | `lib/screens/model_management_screen.dart` | the filter area of the model-management screen (next to the type tabs) | no filters | add three filter dropdowns (architecture / acceleration / backend engine) fed by M10; ⚠️ **filtering ≠ tabbing** (the filters and the type tabs **coexist**); a selection goes through M9's server-side filter | the old "list everything and filter on the device" — replaced by a server-side filter (the list gets shorter, but the **count matches the server's**) | ⬜ **to do** (new in this cut) |
| M12 | `lib/services/encephalon/encephalon_client.dart` | `NeuronCategoryFace` ＋ `parseNeuronCategoriesFace()` (same place as M8) | the parser does **not** know the `available` slot on an axis entry ⇒ ⇒ the client cannot tell "this brain did not compile that leg" | parse `available` (boolean) on the axis entries ＋ `engine_unavailable_reason` (string | null) on the entries ⇒ ⇒ a row with a missing leg **carries its reason** | the old "show a row with a missing leg like any other row" — now the **reason must be shown** | ⬜ **to do** (new in the alignment cut) |
| M13 | `lib/screens/model_management_screen.dart` | the **option rendering** of the backend-engine dropdown (next to the three dropdowns M11 adds) | no way to say "this brain did not compile that leg" | read the `available` M12 parses ⇒ ⇒ mark that option "this brain did not compile that leg" and **do not preselect it** | the old "offer a leg this machine cannot run as a normal option" — now it **must** be marked | ⬜ **to do** (new in the alignment cut) |

### What the migration must **not** do

- Do not derive tabs from `capabilities` / `engine` any more (the face is the
  only source).
- Do not let the three `local: false` families become tabs of the local-models
  page.
- Do not rewrite neuron's wording (show `reason` verbatim).
- Do not paint the whole page as "no models" when the type face cannot be
  read (a failure that looks like success is worse than an open error).

## Readings (real server, real HTTP)

neuron **really running** ( `cargo run --example neuron_server` ):

| Item | Reading |
|---|---|
| `GET /health` | 200 `{"status":"healthy","service":"neuron"}` |
| `GET /v1/models/categories` | 200 ｜ `contract=neuron.models.categories/1` ｜ `object=model_categories` |
| `counts` | `{types: 9, categories: 6, models: 61}` |
| Type axis | **9 families**: llm **20**／tts 7／asr 9／rerank 3／embedding 6／vision 7／ocr 3／imagegen 1／vad 1 (sum 57) |
| **Is "cloud" in the type axis** | **no** (`TYPE_AXIS_HAS_CLOUD = 0`) |
| **Cloud-family entries inside any local type** | **0** |
| `cloud_only` | `local=false` ｜ count=**3** ｜ `reason` = neuron's wording, verbatim |
| `hardware_insufficient` | `local=false` ｜ count=**1** ｜ `reason` = neuron's wording, verbatim |
| `architecture_unsupported` | `local=false` ｜ count=**0** (the vocabulary declares it) |
| The three **local** families | `local_ready` **33**｜`local_downloadable` **21**｜`local_runtime_only` **3** (all `local=true`; 57 local entries in total) |
| Those three cloud entries on the face | `type=null`, `engine=null`, `engine_impl=cloud`, `category=cloud_only` |
| **Architecture axis** | `counts={types: 9, categories: 6, models: 61, architectures: 47}` ｜ **47** tokens |
| `?architecture=bert` (supported) | **5** entries — the strict `architecture` declaration covers only 4 of them (`rerank/mxbai-rerank-base-v2` is found through its family tags) |
| `?architecture=BERT` | the **same** list, item for item (case-insensitive) |
| `?architecture=bert,whisper` | **10** entries (comma = OR) |
| `?architecture=no-such-architecture` | **200** ｜ `count=0` ｜ empty list ｜ echo = the value sent — **not an error** |
| `?architecture=qwen3` (available) | **2** entries |
| Tokens with `local_count == 0` | **exactly one**: `qwen3.8` (count=4 — three `cloud_only` + one `hardware_insufficient`) |
| The three cloud entries | `architecture=null` ｜ `architectures=["qwen3.8"]` — **no weight architecture** (they have no weights) |
| Supported face (for contrast) | those three rows keep the **old shape**: `capabilities=["cloud"]`, `engine="cloud"` ⇒ ⇒ that is **not** a model type ⇒ ⇒ clients must not use it as a tab word |
| **The three filter axes** | `counts={types: 9, categories: 6, models: 61, architectures: 47, accels: 8, engines: 9}` — **8** acceleration tokens and **9** backend-engine tokens |
| Acceleration tokens (count／local_count) | cpu **55/54**｜cuda **45/44**｜metal **23/23**｜directml **12/12**｜nnapi **12/12**｜openvino **12/12**｜qnn **5/5**｜vulkan **9/9** |
| Backend-engine tokens (count／local_count) | burn **4/4**｜candle **23/23**｜litert **3/3**｜llamacpp **3/3**｜mistralrs **7/6**｜ort **7/7**｜**paddle-ocr 3/3**｜sherpa **5/5**｜tract **1/1** |
| The same tokens, `available` (does this build have that leg) | burn `false`｜candle **`true`**｜litert `false`｜llamacpp `false`｜mistralrs `false`｜ort **`true`**｜paddle-ocr **`true`**｜sherpa `false`｜tract `false` ⇒ ⇒ this build compiled **only** the candle／ort／paddle-ocr legs |
| Tokens with `local_count == 0` | **none** on either of the two axes ⇒ ⇒ the "Cloud" family cannot grow on **these two axes** either |
| the leg table's owners vs the tokens that grow on the axis | the axis grows the ones the catalog **really uses** (`burn`／`candle`／`litert`／`llamacpp`／`mistralrs`／`ort`／`paddle-ocr`／`sherpa`／`tract`); the leg table also has `mnn`, but no catalog entry is served by mnn ⇒ ⇒ it does not show up on the axis |
| `?accel=cuda` (supported) | **45** entries |
| `?accel=CUDA` | the **same** list, item for item (case-insensitive) = 45 entries |
| `?accel=metal` | **23** entries｜`?accel=vulkan` **9**｜`?accel=qnn` **5**｜`?accel=directml`／`?accel=nnapi`／`?accel=openvino` **12** each |
| `?accel=cpu,cuda` | **55** entries (comma = OR) |
| `?accel=no-such-accel` | **200** ｜ `count=0` ｜ empty list — **not an error** |
| `?engine_impl=candle` | **23** entries｜`?engine_impl=sherpa` **5**｜`?engine_impl=tract` **1**｜`?engine_impl=paddle-ocr` **3**｜`?engine_impl=ort` **7** |
| `?engine_impl=cloud` | **200** ｜ `count=0` ｜ empty list ⇒ ⇒ the "Cloud" family cannot grow on the backend-engine axis either |
| `?engine_impl=no-such-backend` | **200** ｜ `count=0` ｜ empty list — **not an error** |
| `?engine_impl=sherpa,tract` | **5** entries (comma = OR) |
| **The multi-engine entry** | `asr/sensevoice-small` ⇒ `engines=["sherpa","tract"]` ⇒ ⇒ filtering by either backend finds it |
| Three-way intersection `?architecture=bert&accel=cpu&engine_impl=candle` | **5** entries (four embedding ＋ `rerank/mxbai-rerank-base-v2`) |
| `?architecture=bert&accel=vulkan` | **0** entries (the intersection is an AND) |
| Available face | `?accel=cuda` **43** entries｜`?engine_impl=candle` **23**｜`?engine_impl=paddle-ocr` **1**｜unfiltered **54** |
| Entries with an **empty** `engines` | **6** = the three cloud ones ＋ three **dropped on disk by hand** (`asr/cohere-transcribe-2.0`／`-nano`、`llm/qwen2.5-0.5b-q4_k_m`) ⇒ ⇒ no backend filter ever finds them ("not declared" is never "declared") — the three OCR entries are **no longer** among them (the `paddle-ocr` leg gives them one) |
| Entries with an **empty** `accels` | **the same 6** (three cloud ＋ three by hand) ⇒ ⇒ no acceleration filter ever finds them |
| **Entries with a missing leg** | **21** rows carry `engine_impl="unavailable"` ＋ `engine_unavailable_reason` (one sentence, the same source as the catalog face) — e.g. `asr/qwen3-asr-0.6b` ⇒ 「这台大脑没编 llamacpp 那条腿 ⇒ ⇒ 这一枚 asr 服务不了（这一枚要的是 llamacpp 那条实现）」；`asr/sensevoice-small` ⇒ the same sentence for the **sherpa** leg while its `engines` still read `["sherpa","tract"]` ⇒ ⇒ the static grid keeps the declared backends, the row-level reason says what this build cannot serve |
| `imagegen/moss-image` | `engines=["candle"]` ｜ `accels=["cpu","cuda","metal"]` ⇒ ⇒ **the two grids agree** (its `engine_impl` is the model family `moss-image`; the capability catalog registers `candle` for it) |
| The three echo slots | unfiltered: `{"architecture":null,"accel":null,"engine_impl":null}`; all three filtered ⇒ ⇒ all three echo the value sent |

⚠️ **The clients have switched** — shadow master's `b79d3dc0` (merge
`feat/model-type-surface-20261219`) moved both the desktop and the mobile end onto
the face ⇒ ⇒ **the "Cloud" tab really is gone on both ends** (`neuronCapabilityWords`
is now **dead code** with no call site) ⇒ ⇒ ⚠️ **but the three filter axes are not
wired client-side yet** (see D11–D14 / M8–M11) ⇒ ⇒ the filter dropdowns are still
owed.

⚠️ **"The clients have not switched yet" was the previous cut's reading** — it is
overturned by `b79d3dc0` ⇒ ⇒ this cut rewrites it to match reality.

⚠️ **The supported face is 61 entries this time (the previous cut read 60)** ⇒ ⇒
the difference is **on-disk fact** (`asr/cohere-transcribe-2.0`／
`asr/cohere-transcribe-2.0-nano`／`llm/qwen2.5-0.5b-q4_k_m` are the three "on disk,
outside the catalog") ⇒ ⇒ the row count follows the disk ⇒ ⇒ **the contract did not
change**.

⚠️ **This reading supersedes the previous cut's numbers on three rows** — the
backend-engine axis grew from **8** to **9** tokens (`paddle-ocr` is now derived from
the leg table), `accel=cpu` grew from **52/51** to **55/54** (the three OCR entries
now carry `accels=["cpu"]`), and the entries with an empty `engines`/`accels`
shrank from **9** to **6** (the OCR entries moved into the grid) ⇒ ⇒ all three come
from one fact: **the OCR leg is `paddle-ocr` and its default executor is tract**
⇒ ⇒ one derivation (`catalog::ENGINE_LEGS` ＋ `ENGINE_ACCELS`) ⇒ ⇒ three
consequences ⇒ ⇒ no row was hand-edited.

## Boundaries of this cut

**Touched** (this cut = **the three filter dimensions**: architecture ＋ acceleration
＋ backend engine):

- **new** `src/models/filters.rs` (the three axes' vocabulary kernel, the three
  filters, the two filtered wrappers, and **11** unit tests).
- **deleted** `src/models/architecture.rs` (the previous cut's kernel — this cut
  **folds it into** `filters.rs` ⇒ ⇒ architecture filtering no longer lives in its
  own file ⇒ ⇒ **one implementation, one vocabulary**).
- `src/models/mod.rs` (`pub mod architecture;` → `pub mod filters;`).
- `src/models/contract.rs` (every supported/available entry carries `accels` and
  `engines` — `architectures` was already there ⇒ ⇒ this cut **only adds**).
- `src/models/category.rs` (`ClassifiedModel` gains `accels`／`engines`; the face
  gains `accel_axis`／`engine_axis`, the `accels[]`／`engines[]` token lists, the
  `model_accels`／`model_engines` lookups, and `counts` grows to six slots).
- `src/server/mod.rs` (the two directory routes now point at
  `crate::models::filters::…`'s **filtered** handlers).
- `tests/model_catalog_contract.rs` (**10** HTTP-level judgements appended ⇒ ⇒ the
  table is now **43** — **6** from the three-dimension cut ＋ **4** from the
  alignment with the new leg semantics).
- `scripts/check-model-catalog-contract.mjs` (`ARCHITECTURE_RS` → `FILTERS_RS`;
  rule ❾ widened to three dimensions; the **new rule ❿** (❶ the architecture
  filter does not take effect ＋ ❷ the two faces disagree ＋ ❸ the backend tokens
  must be derived from the leg table ＋ ❹ an acceleration-table key must be a leg
  owner) ＋ **+8** mutation probes ⇒ ⇒ selftest **61/61**; ⚠️ **red before the
  change**: the same gate copied into a clean export of `origin/main` (4cc36e1)
  ⇒ ⇒ **red (1: `src/models/filters.rs` is missing) EXIT=1** ⇒ ⇒ this ruler is
  not a constant-green fake reading).
- `docs/reference|zh/reference/model-catalog-contract.md` (the three parameters,
  the three new field rows, the face's field table and axis sections).
- `docs/reference|zh/reference/model-type-categories.md` (this file ＋ the Chinese
  twin).

⚠️ **Untouched**: `src/models/handlers.rs` (an **in-flight** file of the main
checkout)｜`src/models/catalog.rs` (in flight)｜**any client repo** (not one line
of shadow code was written).

⚠️ **The alignment cut touched three more places** (all **inside neuron**, all
**semantics-preserving**): `src/capabilities/catalog.rs` ＋
`src/models/supported.rs` (**de-`const`** — the previous cut wrote five
functions as `const fn`, and **comparing `str` inside a `const fn` is still
unstable** (E0658) ⇒ ⇒ the whole repo **did not compile** ⇒ ⇒ de-`const`;
**not one behaviour changed**, and nothing in the repo calls them from a `const`
context)｜`src/models/contract.rs` (`leg_reason` was moved ⇒ ⇒ one
`clone()`).

⚠️ **What the alignment cut actually changed** (alignment with the new leg
semantics): **deleted** the hand-written `EXECUTION_BACKENDS` from
`src/models/filters.rs` ⇒ ⇒ the backend tokens are **derived from the leg table**
(`backend_token`: a leg's owner is the first row of that leg)｜added
`leg_available` (a build-time fact) ＋ `engine_unavailable_reason` (**one source,
one sentence** with `catalog::leg_unavailable_reason`)｜`ENGINE_ACCELS` gains
`paddle-ocr` ⇒ cpu (PP-OCR's **default executor is tract**)｜**changed**
`src/models/contract.rs` ＋ `src/models/category.rs` (all three faces carry
`engine_unavailable_reason`; the backend tokens on the type face carry
`available`).

⚠️ **The legacy `/v1/models` face is unchanged** — its handler lives in
`src/models/handlers.rs` (an **in-flight** file of the main checkout) ⇒ ⇒ this cut
**routes around it** ⇒ ⇒ the three filters land only on the two faces the clients
really read (supported / available).

⚠️ **The previous cut's implementation file is folded in here** —
`src/models/architecture.rs` is **deleted** and its content moved into
`src/models/filters.rs` ⇒ ⇒ the two cuts are **one implementation** ⇒ ⇒ merging is
"a rename ＋ a move", **not two vocabularies**.

⚠️ **No existing field was touched** — the two directory faces' **existing fields
are unchanged**; this cut **only adds** each entry's `architectures` (previous cut)
／`accels`／`engines` (this cut) ＋ the top-level `filter` echo ⇒ ⇒ existing clients
keep working.

⚠️ **A real defect this cut found and fixed**: the acceleration grid was computed
from the entry's **own leg** while the backend grid was the **union** over "own leg
＋ the extra capability-catalog rows" ⇒ ⇒ **the two grids disagreed** ⇒ ⇒ on the
real server `imagegen/moss-image` is served by candle yet carried `accels=[]` ⇒ ⇒
**no acceleration filter ever found it** ⇒ ⇒ this cut computes the acceleration set
as the **union over the engines that serve the entry** ⇒ ⇒ after the fix
`accels=["cpu","cuda","metal"]` = `engines=["candle"]` ⇒ ⇒ the two grids must agree
(a unit test pins it).

⚠️ **A pre-existing defect cleaned up on the way**: the three source files this cut
touches carried **26** literal ` characters where a backtick belonged (of which **8**
came from this cut and **18** were already in the baseline) ⇒ ⇒ every one of them is
back to a backtick (literal count **0**) ⇒ ⇒ **zero new** (it **removes** existing
defects, it does not add one).

**A known old shape (not changed here, only written down)**: on the supported
face the explicitly-unsupported rows carry their `engine_impl` (`cloud`) in
`capabilities` ⇒ ⇒ **that slot is not a model type** ⇒ ⇒ clients must not
use it as a tab word (this cut replaces that derivation with the face).

**Still owed**:

- The `architecture_unsupported` family has **no entry today** (the capability
  catalog only has "cloud only" and "hardware insufficient") ⇒ ⇒ the vocabulary
  declares it so clients know the family.
- **The three filter axes are not wired client-side yet** (D11–D14 / M8–M11).
- **The acceleration dimension is a static capability declaration, not a
  measurement** — what actually runs here is decided by the runtime admission gate
  (`accel::resolve_device_tier`) ⇒ ⇒ a client must not treat it as "available on
  this machine".
- **No catalog entry is served by `mnn`** ⇒ ⇒ it does not show up on the axis (the leg
  table has that leg, the catalog has no entry for it ⇒ ⇒ the axis only grows the
  backends the catalog **really uses**).
- **The backend-id domain still disagrees with the "multi-engine benchmark &
  recommendation" cut** (see the alignment section above) ⇒ ⇒ that side still mixes
  model-family ids (`candle-bge` …) in ⇒ ⇒ align before merging.
- This cut is neuron-side only; **no client migration code was written** (the plan
  is the tables above; the type-face half **has landed** in shadow master
  `b79d3dc0`, the three filter axes **have not**).

**Remaining gaps**:

- The `architecture_unsupported` family holds **no entry today** (the
  capability catalog only has the cloud and hardware families) ⇒ ⇒ the
  vocabulary declares it so clients know it.
- This cut is neuron-side only; **the client migration is not written yet**
  (the plan is the table above).
