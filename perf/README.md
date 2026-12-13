# Perf ledger (`[neuron:perf]`)

One reading = one line. The format is rigid on purpose: a line must be
parsable without knowing anything about the run that produced it, and the
CI gate must be able to say *why* a line is wrong.

```text
[neuron:perf] surface=<surface> sampler=<sampler> steps=<int> nfe=<int>   wall_ms=<float> peak_rss_mb=<float> quality=<metric>:<float>   [baseline=<sampler>:<float>] [device=<token>] [host=<token>] [date=<token>]   [model=<token>] [input=<token>] [tag=<token>]
```

* the prefix is exactly `[neuron:perf] ` (one trailing space);
* the rest is whitespace-separated `key=value` tokens — no spaces in a value;
* `#` starts a comment line; blank lines are ignored.

## Fields

| field | required | meaning |
|---|---|---|
| `surface` | yes | which diffusion surface the reading came from: `synthetic`, `acestep`, `ming3`, `voxcpm`, `voxcpm2`, `moss` |
| `sampler` | yes | which solver: `euler`, `heun`, `midpoint`, `ab2`, `dpm2m` |
| `steps` | yes | solver steps (integer >= 1) |
| `nfe` | yes | model evaluations the run consumed (integer >= 1) |
| `wall_ms` | yes | wall-clock milliseconds of the **sampling loop** (> 0). On `synthetic` that is the whole loop; on `acestep` it is the diffusion steps only (`GenerateOutput::diffusion_ms`) — the text tower / DCAE / vocoder are a constant per run and would dilute the sampler-to-sampler gap |
| `peak_rss_mb` | yes | peak resident set size of the process, MiB (>= 0) |
| `quality` | yes | `<metric>:<finite float>` — e.g. `rel_l2:0.0012` (error against the closed-form solution), `corr_euler:0.98` (correlation against the Euler rendering) or `rel_l2_ref:0.001` (error against the **official PyTorch reference** audio) |
| `baseline` | no | `<sampler>:<finite float>` — the reference row this one is compared against |
| `device` | no | `cpu` / `cuda` |
| `host` | no | machine the reading was taken on |
| `date` | no | ISO date of the run |
| `model` | no | which checkpoint / field |
| `input` | no | which input (seed, duration, …) |
| `tag` | no | free-ish label, restricted charset — here: what the quality metric is measured **against** (e.g. `official-pytorch-8step`) |

Unknown keys, duplicate keys, missing required keys, non-numeric numbers and
unknown surface/sampler names are all **errors**.

## The gate

```bash
node scripts/perf-lint.mjs perf/neuron-perf.txt   # exit 0 = ok, 1 = red
node scripts/perf-lint.mjs --selftest              # proves the gate can go red
```

CI runs both (see `.github/workflows/rust.yml`, job `perf-lint`).

## Where the readings come from

Same model, same input, one row per sampler. The **report** half (row,
markdown table, JSON dump, ledger line) lives in
`src/sampler/matrix.rs` — one implementation, used by both entry points,
so the ledger format cannot drift between them.

### CPU / synthetic — `examples/sampler_matrix.rs`

```bash
cargo run --release --features candle --example sampler_matrix -- \
  --surface synthetic --steps 16 --out perf/matrix-synthetic.json \
  --ledger perf/neuron-perf.txt

cargo run --release --features candle --example sampler_matrix -- \
  --surface acestep --steps 8 --duration 10 \
  --weights <dir> --out perf/matrix-acestep.json
```

* `synthetic` — a deterministic velocity field whose ODE has a closed-form
  solution, so `quality=rel_l2` is a **true error**, not a proxy.
* `acestep` — the real ACE-Step v1 3.5B checkpoint, same prompt / lyrics /
  seed for every sampler; `quality=corr_euler` is the correlation against
  the Euler rendering.

### GPU / real checkpoint — `tools/acestep-candle-runner`

neuron 本体的 `cuda` feature 在 master 上就编不过
（`src/bench/model_matrix.rs:236`）⇒ ⇒ **GPU 这一档走独立 crate**
（实现本体仍在 `src/music/acestep/`，runner 只是 `#[path]` 引它）:

```bash
cd tools/acestep-candle-runner
scripts\..\..\scripts\cuda-build.bat cargo build --release --offline
target\release\acestep-candle-runner.exe --matrix euler,heun,midpoint,ab2,dpm2m \
  --weights <weights-dir> --out <out-dir> --steps 8 --duration 10 \
  --ledger ..\..\perf\neuron-perf.txt
```

The runner writes `matrix.md`, `matrix.json` and one WAV per sampler
(`matrix_<sampler>.wav`) next to the ledger lines it appends.

### Comparing against the **official** PyTorch reference

Give the runner the official reference noise and the official reference audio
and the quality column becomes a **true error against the official output**
(`quality=rel_l2_ref`) instead of a comparison against Euler:

```bash
target\release\acestep-candle-runner.exe --matrix euler,heun,midpoint,ab2,dpm2m \
  --weights <weights-dir> --out <out-dir> --steps 8 --duration 10 \
  --init-latents <ref>/init_latents.f32 --init-shape 1,8,16,107 \
  --reference-wav <ref>/ref.wav --ledger perf\neuron-perf.txt
```

* `--init-latents` — every row starts from the **same** noise (the official
  one) ⇒ the rows differ only by the integrator;
* `--reference-wav` — 16-bit PCM WAV; read planar so it lines up with
  `result.audio.flatten_all()` (`[B,2,T]` ⇒ planar);
* the `tag` field then says which reference the error is measured against.

The reference used by the checked-in readings is the official PyTorch run of
ACE-Step v1 3.5B (same prompt / lyrics / seed 42 / 8 steps / APG CFG), whose
`ref.wav` is the vocoder's native 44.1 kHz output.

### Reading the numbers

| column | meaning |
|---|---|
| `nfe` | model evaluations the run consumed (Euler/AB2/DPM++2M = 1 per step, Heun/Midpoint = 2) |
| `wall_ms` | wall-clock of the sampling loop only (load time excluded) |
| `peak_rss_mb` | peak resident set size of the process |
| `quality` | `rel_l2` (synthetic, true error) or `corr_euler` (real checkpoint, correlation against the Euler rendering) |
| `baseline` | the row this one is compared against (the first row = Euler) |
```
