---
title: Runtime Contracts
---

# Runtime Contracts

neuron exposes three runtime contracts on the HTTP surface. Each one is a
**written semantics plus a queryable reading**. None of them is a gate: they
never block a request, and no one of them may be substituted for another.

| Contract | Surface | The question it answers |
|---|---|---|
| Residency | `/v1/runtime/*` | When are the weights released, and did the second request reuse them? |
| Readiness | `/v1/readiness` | Is the process alive, is the model loaded, which tier does the engine report? |
| Jobs | `/v1/jobs` | Submit → poll → fetch → cancel for long generations |

The implementation lives in `src/runtime_contract/` (three modules, one per
contract) and the HTTP wiring in `src/server/contract_handlers.rs`.

## 1. Residency — active release and resident reuse

### The two paths

- **`release`** — after inference the weights are dropped **immediately**:
  the GPU memory goes back to the device without waiting for the process to
  exit and without waiting for the scheduler's idle recycle. (Non-streaming
  requests only — see *Where the release happens*.)
- **`resident`** — the weights stay in the process, so the **second request for
  the same model neither reloads nor re-allocates**: it pays inference only.

> **`resident` is not `pinned`.** It means *we do not release it*. The scheduler
> may still evict the model when the memory budget is tight. When that happens
> the next request reloads the weights — visible in the readings as
> `loads` going up while `reuse_hits` does not.

### Endpoints

| Endpoint | Body | Answer |
|---|---|---|
| `GET /v1/runtime/residency` | — | The ledger (`slots[]`) plus a fresh memory reading (`memory`) |
| `POST /v1/runtime/residency/policy` | `{"slot":"llm","model":"<id>","policy":"resident\|release"}` | The policy now in force |
| `POST /v1/runtime/release` | `{"slot":"llm","model":"<id>"}` | The release report: readings before and after |

`POST /v1/runtime/release` returns **409** when the model cannot be released
right now (it is in use) — that is *not* a server fault; retry later.

### The readings

Every release is recorded with the memory state on both sides of the drop:

```json
{
  "object": "release_report",
  "slot": "llm",
  "model_id": "qwen3-0.6b",
  "released_entries": 1,
  "before": { "vram_used_bytes": 3215, "vram_total_bytes": 24576, "vram_source": "cuda-driver", "rss_bytes": 2411, "measured_at_ms": 0 },
  "after":  { "vram_used_bytes": 1597, "vram_total_bytes": 24576, "vram_source": "cuda-driver", "rss_bytes": 900,  "measured_at_ms": 0 },
  "freed_vram_bytes": 1618,
  "freed_rss_bytes": 1511
}
```

Two rules govern every number in that object:

1. **Not measured is not zero.** Every memory field is optional; `null` means
   *we could not measure it*, never *there was nothing there*. A fallback
   constant must never be presented as a measurement.
2. **The GPU leg is in-process.** The used-VRAM figure comes from the CUDA
   driver (`cuMemGetInfo`, total − free, device-wide) — no helper process is
   spawned. Without a CUDA build or without an NVIDIA device the field is
   `null`, honestly.

The per-model ledger (`GET /v1/runtime/residency` → `slots[]`) carries the
counters that make the two paths comparable: `loads` (cold loads),
`reuse_hits` (requests that found the weights already there), `releases`,
`last_load_ms` (cold cost) and `last_reuse_request_ms` (warm cost).

### Where the release happens

- **Explicitly**: `POST /v1/runtime/release` releases a model now.
- **By policy**: a model whose policy is `release` is dropped right after its
  request completes — the request path records the load/reuse hit and then
  releases, so the *next* request pays the cold cost again.

Only the `llm` slot has an active-release path today; other slots answer with
an error that says so rather than pretending to release something.

⚠️ **Where the accounting happens** — the load/reuse hit is recorded, and the
`release` policy is applied, **only on the non-streaming LLM branch**
(`src/server/dispatch.rs:196-228`). A **streaming** request (`stream: true`)
rides its lease on the response body and returns before that block runs
(`src/server/dispatch.rs:153-177`) ⇒ ⇒ a streaming request **does not enter
the ledger** and **does not trigger** the policy-driven release ⇒ ⇒ the
ledger reflects **non-streaming traffic only**.

## 2. Readiness — layered probes

`/health` answers exactly one question: *is the process alive?* It is **not**
a readiness gate, and no readiness criterion may be replaced by it — the model
is loaded on first use, so a healthy `/health` can precede a cold load by
minutes.

`GET /v1/readiness` splits that into three layers, each independently
queryable, with the granularity of a **model slot**:

| Layer | Name | Asks | When it cannot answer |
|---|---|---|---|
| L0 | `process` | Is the process alive (pid, start time, uptime)? | never — the process is its own evidence |
| L1 | `model_loaded` | Are a slot's weights in memory right now? | `unknown` (**not** `not_loaded`) |
| L2 | `engine_effective` | Which tier does the engine say it runs on? | `unknown` (**not** *unavailable*) |

Query with `?layer=model_loaded` or `?slot=llm` to narrow the answer.

### The degradation path

Each layer names where a client should fall back to when that layer cannot
answer (`degraded_to`):

- L1 unknown or degraded → fall back to **`process`** (at least the process
  is alive).
- L2 unknown or degraded → fall back to **`model_loaded`**.

A degradation path is a **pointer on a reading**, not a gate: nothing blocks
because a probe could not answer.

### Unknown is not unavailable

The discipline that matters most here: a slot that cannot report residency
is reported as `unknown`, never as `not_loaded`, and an engine that has not
reported its tier is reported as `unknown`, never as *unavailable*. Clients
must treat `unknown` as *not known yet* (retry, keep waiting).

Today only the `llm` slot has a residency reading surface (the scheduler's
resident set plus the LLM weight cache); the other slots answer `unknown`
with a note saying so.

## 3. Jobs — the async contract

Long generations (image, music, speech) have a synchronous counterpart that
stays exactly as it was. The async contract is an **additional** surface on
top of the same handlers, so the two faces cannot drift.

| Step | Endpoint | Answer |
|---|---|---|
| Submit | `POST /v1/jobs` | **202** with the job id (`created: true`) |
| Poll | `GET /v1/jobs/{id}` | The job record (state, timestamps, result, error) |
| Fetch | `GET /v1/jobs/{id}/result` | The result — **409** while the job is not finished |
| Cancel | `DELETE /v1/jobs/{id}` | Cancels — **409** if the job already reached a terminal state |
| List | `GET /v1/jobs` | Every job, oldest first |

Submit body:

```json
{ "kind": "image", "request": { "model": "moss-image", "prompt": "..." },
  "idempotency_key": "client-key-1", "timeout_ms": 600000 }
```

`request` has the **same shape as the synchronous endpoint's body** — the
client does not have to learn a second vocabulary.

### The state machine

```
queued ──▶ running ──▶ succeeded
   │          ├──────▶ failed
   │          ├──────▶ cancelled
   └──────────┴──────▶ timed_out
```

- Terminal states are terminal: a finished job cannot be cancelled (**409**),
  and the record is never rewritten.
- `cancelled` is **not** an error — it carries no error payload.
- `timed_out` is a **different terminal state** from `failed`: a timeout is
  usually retryable, a wrong parameter is not. The distinction is in the
  state name, not in the prose.
- `GET /v1/jobs/{id}/result` answers **409** while the job has **not** succeeded —
  never an empty 200. There are **two** 409 shapes (`job_not_ready` /
  `job_failed`); see *Error semantics* below.

### Error semantics

A failed job carries `code`, `message` and `retryable`:

```json
{ "code": "http_404", "message": "{\"error\":{\"type\":\"model_not_found\"...}}",
  "retryable": false }
```

The service's own words are passed through verbatim, so the client sees why
the job failed instead of a bare *failed*.

`GET /v1/jobs/{id}/result` has **two** 409 shapes and they mean different
things (`src/server/contract_handlers.rs:378-408`):

| shape | when | body |
|---|---|---|
| `job_failed` | the job reached the `failed` terminal state | `{"error":{"type":"job_failed","message":…,"job_error":{code,message,retryable}}}` |
| `job_not_ready` | the job is in **any other** state (`queued` / `running` / `cancelled` / `timed_out`) | `{"error":{"type":"job_not_ready","message":"job '<id>' is <state>"}}` |

`job_failed` carries the service's own words; `job_not_ready` carries the
current state ⇒ ⇒ a client that only handles `job_not_ready` **misses** the
failure case.

### Idempotency

The idempotency key is scoped to the job kind: the same key submitted twice
for the same kind returns **the same job** (`created: false`) and **does not
run the work again** — a client retry cannot make the GPU work twice.

### Timeout

`timeout_ms` is measured **from submission**. A job that exceeds it lands in
`timed_out`; the running task is aborted. Timeouts are also evaluated lazily
when a job is polled, so a job that never started does not stay `queued`
forever.

### Scope

The job table is **process-level**: it tracks the jobs running in this
process. It is not a cross-restart queue — that is the model download job
table (`src/models/jobs_store.rs`), which persists.
