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
types[]          one entry per **non-empty** local type (order = EngineType order)
categories[]     one entry per category of the closed vocabulary — **all six**
architectures[]  one entry per architecture token (the filter vocabulary)
model_types      { catalog id → type id }
model_categories { catalog id → {category, type, state, reason} }
model_architectures { catalog id → its architecture tokens }
counts           { types, categories, models, architectures }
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

| # | File | Where | Today | Change to |
|---|---|---|---|---|
| D1 | `src/lib/encephalonClient.ts` | the `neuron` namespace (next to `catalog()` / `supported()` / `available()`, ~3294–3313) | three faces only | add `categories(): Promise<NeuronCategoryFace>` hitting `GET /v1/models/categories`; **catch it on its own** so it cannot take the available face down |
| D2 | `src/lib/encephalonClient.ts` | the type declarations (near `NeuronSupportedEntry`, ~1367) | two entry types | add `NeuronCategoryFace`, `NeuronCategory`, `NeuronModelType` mirroring this face |
| D3 | `src/lib/neuronModelSurface.ts` | `neuronCapabilityWords()` (135–147) | collects `capabilities` **and** `engine` as tab words ⇒ ⇒ `cloud` became a tab | **stop deriving tabs here**; take the tab names from `types[].id`. The function may stay as a legacy-brain fallback, but the new page must not call it |
| D4 | `src/lib/neuronModelSurface.ts` | `neuronUnavailableReason()` | reads `unsupported_reason` / `runtime_only_reason` off the entry | read the category axis `reason` instead (pick the family by `category`), **verbatim** |
| D5 | `src/stores/modelDownloadStore.ts` | state (42–58) + `init()` (~180–191) | `available` / `supported` / `catalog` | add a `categories` slot; fetch it with its **own** `.catch(() => null)` ⇒ ⇒ a failed type-face read leaves the list working |
| D6 | `src/pages/LocalModelsPage.tsx` | the `tabs` derivation (256–267) | `neuronCapabilityWords(supported) + neuronCapabilityWords(available)` → dedupe → `modelCapabilityTabs` | use `categories?.types.map(t => t.id)` (**neuron's order, not re-sorted**); when the face is unavailable fall back to `NEURON_FALLBACK_CAPABILITY` (llm) — **never** derive from `capabilities` again |
| D7 | `src/pages/LocalModelsPage.tsx` | `rows = available.filter((e) => e.engine === capability)` (~281) | filters by `engine` | filter by **type**: `modelTypes[e.id] === capability` (available entries do **not** carry `type`; use the `model_types` lookup) |
| D8 | `src/pages/LocalModelsPage.tsx` | `unavailable` (~284–287) — the not-installable family is **flat** | flat, uncategorised | group by the category axis: the three `local === false` families each get a section, each entry showing neuron's own reason; those families must **not** become tabs of the local-models page |
| D9 | `src/components/models/modelCapabilityTabs.tsx` | `modelCapabilityTabs(words)` (67–72) + `ICONS` | word → tab (the icon table is open) | **no logic change** (a type id *is* an engine slot, already covered by the eleven icons); feed it `types[].id`; **keep the fallback icon** so a future neuron family shows up immediately |
| D10 | `src/pages/ProvidersPage.tsx` | the provider page | its own data sources | to surface the cloud family there, read the `cloud_only` family from the category axis (`local: false` ⇒ explicitly **not** a local model) and show neuron's own reason |

### Mobile (`shadow-mobile`)

| # | File | Where | Today | Change to |
|---|---|---|---|---|
| M1 | `lib/services/encephalon/encephalon_client.dart` | the `neuron` namespace (~2630–2740, next to `neuronCatalogJson()` / `neuronSupported()`) | three faces only | add `neuronCategories()` hitting `GET /v1/models/categories` |
| M2 | `lib/services/models/neuron_model_surface.dart` | `neuronCapabilityWords()` (100–108, line-for-line twin of the desktop one) | collects `capabilities` + `engine` as tab words | **stop using it** (or keep it only as a legacy fallback); add `neuronTypeLabel()` / `neuronCategoryLabel()`: label from the face's `type` / `category`, **unknown values shown verbatim** (same discipline as `catalogCapabilityLabel`) |
| M3 | `lib/providers/neuron_pull_provider.dart` | state (35–46) + `_loadSupported()` (186–193) | `catalog` / `supported` | add `categories`; `_loadCategories()` follows the same "a failed read only loses that family" pattern |
| M4 | `lib/screens/model_management_screen.dart` | the card's secondary line (451–455) | `for (final c in entry.capabilities) catalogCapabilityLabel(l10n, c)` | render the face's `type` instead (look it up by id in `model_types`); `capabilities` is **no longer** a type source |
| M5 | `lib/widgets/models/capability_labels.dart` | `catalogCapabilityLabel()` | capability → user language (unknown shown verbatim) | the table **can stay** (a type id *is* an engine slot); but **add** a category → user-language mapping for the six categories, unknown shown verbatim |
| M6 | `lib/widgets/models/` (`neuron_download_sheet.dart` / `neuron_delete_confirm.dart` …) | everywhere that consumes `capabilities` | as above | same batch: types via `model_types`, categories via `model_categories` |
| M7 | `lib/services/models/known_models.dart` | the header comment (13–20) | lists three faces | add the fourth (type & category face) and note that the static table takes no part in type rendering |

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
| `counts` | `{types: 9, categories: 6, models: 60}` |
| Type axis | **9 families**: llm 19／tts 7／asr 9／rerank 3／embedding 6／vision 7／ocr 3／imagegen 1／vad 1 |
| **Is "cloud" in the type axis** | **no** (`TYPE_AXIS_HAS_CLOUD = 0`) |
| **Cloud-family entries inside any local type** | **0** |
| `cloud_only` | `local=false` ｜ count=**3** ｜ `reason` = neuron's wording, verbatim |
| `hardware_insufficient` | `local=false` ｜ count=**1** ｜ `reason` = neuron's wording, verbatim |
| `architecture_unsupported` | `local=false` ｜ count=**0** (the vocabulary declares it) |
| Those three cloud entries on the face | `type=null`, `engine=null`, `engine_impl=cloud`, `category=cloud_only` |
| **Architecture axis** | `counts={types: 9, categories: 6, models: 60, architectures: 47}` ｜ **47** tokens |
| `?architecture=bert` (supported) | **5** entries — the strict `architecture` declaration covers only 4 of them (`rerank/mxbai-rerank-base-v2` is found through its family tags) |
| `?architecture=BERT` | the **same** list, item for item (case-insensitive) |
| `?architecture=bert,whisper` | **10** entries (comma = OR) |
| `?architecture=no-such-architecture` | **200** ｜ `count=0` ｜ empty list ｜ echo = the value sent — **not an error** |
| `?architecture=qwen3` (available) | **2** entries |
| Tokens with `local_count == 0` | **exactly one**: `qwen3.8` (count=4 — three `cloud_only` + one `hardware_insufficient`) |
| The three cloud entries | `architecture=null` ｜ `architectures=["qwen3.8"]` — **no weight architecture** (they have no weights) |
| Supported face (for contrast) | those three rows keep the **old shape**: `capabilities=["cloud"]`, `engine="cloud"` ⇒ ⇒ that is **not** a model type ⇒ ⇒ clients must not use it as a tab word |

⚠️ **The clients have not switched yet** ⇒ ⇒ **the "Cloud" tab actually disappearing from the UI still needs a client-side reading**.

## Boundaries of this cut

**Touched**:

- **new** `src/models/category.rs` (the classification kernel + the handler).
- **new** `src/models/architecture.rs` (the architecture vocabulary kernel,
  the filter, and the two filtered handlers).
- `src/models/mod.rs` (one `pub mod category;`).
- `src/capabilities/catalog.rs` (the `UnsupportedCategory` enum,
  `UnsupportedModel.category`, and the four `category:` declarations).
- `src/server/mod.rs` (the `/v1/models/categories` route, registered right
  after `/v1/models/available`; the two directory faces now point at the
  **filtered** handlers in `src/models/architecture.rs`).
- `src/models/contract.rs` (every supported/available entry carries
  `architectures`) — the only pre-existing implementation file this cut
  touches.
- `tests/model_catalog_contract.rs` (six HTTP-level judgements appended).
- `scripts/check-model-catalog-contract.mjs` (the new face, rule ❽ and ten
  mutation probes).
- `docs/reference/model-catalog-contract.md` + the Chinese twin (face 5 and
  its field table).

**Implementation files untouched** (⇒ ⇒ **zero implementation overlap** with the in-flight pull-progress cut):

`src/models/contract.rs`, `src/models/handlers.rs`, `src/models/puller.rs`,
`src/models/job.rs`, `src/models/jobs_store.rs`, `src/models/plan.rs`,
`src/models/source.rs`.

⚠️ **But four shared files overlap** (that cut has landed in local main as `4b5af28`): both contract docs ＋ `scripts/check-model-catalog-contract.mjs` ＋ `tests/model_catalog_contract.rs` ⇒ ⇒ a trial merge shows **two mechanical conflicts** (each cut appended its own block at the end of the file) ⇒ ⇒ this branch **merges local main in** (`--no-ff`) and **resolves both by hand** (both blocks kept) ⇒ ⇒ **merging this branch into main is now conflict-free**.

⚠️ **The only shared file is `src/server/mod.rs`** — the route added here sits
about 15 lines away from the pull routes and is **not** in that neighbourhood.

**A known old shape (not changed here, only written down)**: on the supported
face the explicitly-unsupported rows carry their `engine_impl` (`cloud`) in
`capabilities` ⇒ ⇒ **that slot is not a model type** ⇒ ⇒ clients must not
use it as a tab word (this cut replaces that derivation with the face).

**Remaining gaps**:

- The `architecture_unsupported` family holds **no entry today** (the
  capability catalog only has the cloud and hardware families) ⇒ ⇒ the
  vocabulary declares it so clients know it.
- This cut is neuron-side only; **the client migration is not written yet**
  (the plan is the table above).
