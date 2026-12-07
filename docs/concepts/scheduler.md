---
title: The Model Scheduler
---

# The Model Scheduler

neuron hosts are often memory-constrained (edge boxes, desktop apps). The
model scheduler makes a bounded memory budget serve *more models than fit*:
LLM requests queue instead of OOMing, resident weights are evicted
least-recently-used when a different model needs the room, and idle models
recycle themselves.

## The mental model

- A model whose weights are resident is a **resident**. Each in-flight
  request holds a **lease** on its resident; leases cap at
  `NEURON_SCHEDULER_MAX_CONCURRENCY` per model.
- **Same-model requests run immediately** (a lease is taken). A request for
  a *different* model loads alongside if the budget fits; otherwise it
  queues while resident-model work drains, then idle residents are evicted
  LRU-first until the swap fits (**drain-then-swap**).
- Residents with zero leases and no queued demand recycle after
  `NEURON_SCHEDULER_IDLE_SECS` (default 120).
- The budget defaults to 80% of system RAM; reference per-model sizes ship
  in `assets/model_memory_profiles.json` and are corrected at runtime by
  observed unload RSS (an EWMA persisted to
  `<model_dir>/scheduler/observed_profiles.json`) — the scheduler gets
  better at guessing your models as it runs.

### How a model size is estimated

The scheduler needs a resident-size number *before* it loads anything, and
it gets one in this order:

1. **The number the engine can give.** A GGUF leg knows the file it is
   about to open, so it reports the real on-disk weight bytes
   (`src/llm/llamacpp_runtime.rs`: `gguf_bytes_on_disk`, summed over a
   split set). The estimate is then *file bytes x the profile table
   overhead factor* (1.3 - room for the KV cache and the runtime).
2. **The shipped reference table** (`assets/model_memory_profiles.json`),
   keyed by model id and platform.
3. **The parameter-count heuristic** - and here the **weight form
   matters**: an id that names a precision (`...-q8_0`, `...-bf16`,
   `...-q4_k_m`) is priced at the bytes-per-parameter of that format, not
   at the platform default (f32). Without this a **2.68 GB Q8_0 GGUF** was
   estimated at **~10.4 GB** - a 3.9x over-estimate that made a phone
   with a 9.35 GB budget refuse a model it could actually hold.
4. **A flat fallback** (2 GB) when the id names neither a table entry nor
   a parameter count.

The client-facing fit view (`/v1/models` -> `memory`) and the admission
gate read **the same number** - one ruler, two callers
(`src/server/state.rs` -> `memory_fit_for`, and the dispatch path that
acquires the lease).

## What it covers

The scheduler is capability-generic by design, but v1 wires **LLM only**
(`/v1/chat/completions` + `/v1/messages`, streaming and non-streaming).
Streaming responses hold their lease until the SSE body completes or the
client disconnects, so a model swap never unloads weights out from under a
live stream.

## Observing it

```bash
curl http://localhost:8085/v1/scheduler/status
```

```json
{
  "capability": "llm",
  "enabled": true,
  "budget_mb": 12800,
  "residents": [
    { "model": "minicpm5-1b", "leases": 2, "idle_secs": 14 }
  ],
  "queue": []
}
```

Administrators can force-evict a resident (409 while leases or queued work
remain):

```bash
curl -X DELETE http://localhost:8085/v1/scheduler/models/minicpm5-1b
```

## Knobs

| Env var | Default | Purpose |
|---|---|---|
| `NEURON_SCHEDULER_ENABLED` | `true` | `false` restores the legacy always-load path (no queue, no eviction) — the escape hatch for hosts that manage memory themselves |
| `NEURON_SCHEDULER_BUDGET_MB` | 80% RAM | Resident-weights budget |
| `NEURON_SCHEDULER_IDLE_SECS` | `120` | Idle recycle age |
| `NEURON_SCHEDULER_MAX_CONCURRENCY` | `4` | Leases per resident |
| `NEURON_SCHEDULER_MAX_QUEUE_WAIT_SECS` | `300` | Queue dwell before `503 queue_timeout` |
| `NEURON_SCHEDULER_PLATFORM` | from `NEURON_DEVICE` | Memory-profile key (`cpu` / `cuda` / `metal`) |

GPU-resident weights are invisible to process RSS, so on `cuda`/`metal`
platforms the shipped reference estimates are used as-is; RSS-driven
correction runs on `cpu` only.

## Test pins vs. the scheduler

Two **test-only** variables can override what a host process picks, so a
benchmark can measure one cell at a time:

| Variable | Overrides | Read back at |
|---|---|---|
| `NEURON_TEST_BACKEND=llm=mnn` | the production runtime selection of the `llm` slot (`NEURON_LLM_RUNTIME`) | `GET /v1/test/pin` → `backend_pins.llm` |
| `NEURON_TEST_ACCEL=device=vulkan,mnn-device=cpu` | the accelerator knob of the same name (`NEURON_DEVICE`, `NEURON_MNN_DEVICE`, …) | `GET /v1/test/pin` → `accel_pins` |

**The boundary**: a pin changes **which backend / which tier is asked for** — it
does **not** change the scheduler's *policy*. The memory budget, the lease
accounting, the LRU eviction and the idle recycle are untouched, and with both
variables unset the automatic scheduling behaves exactly as before.

⚠️ Pinning a backend is also **not** a guarantee that the backend ran: the
readback face reports the **requested** tier, so a silent accelerator fallback
stays invisible there. See [/reference/api](/reference/api).

⚠️ Because a pin **overrides** the production switch, it is a **test knob, not
a configuration surface** — the backend pin is consumed when the server state
is built (`src/server/state.rs:121`), the accelerator pins are read wherever
the corresponding knob is read.

## Next steps

- [/howto/ocr](/howto/ocr) — the OCR pipeline (not scheduler-managed; its
  models are small and explicitly registered)
- [/reference/env-vars](/reference/env-vars) — the full knob list
