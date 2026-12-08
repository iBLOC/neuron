<script setup>
/**
 * Android 真机基准 —— 由结构化数据渲染的可筛选表格。
 *
 * ## 唯一事实源
 * 数据源是 **提交进 git 的快照副本**（docs/benchmarks/data/android/<run_id>/）里的
 * run.json ＋ cells.jsonl。这张表是**渲染**，不许手写任何数字。
 * 组件在**构建期**用 import.meta.glob 读快照（?raw）⇒ ⇒ 文档构建**不依赖 shadow 仓在场**。
 *
 * ## 过滤维度
 * 与 schema 的扁平可枚举字段**一一对应**（platform / channel / model / backend /
 * accel / quantization / dtype / availability / correctness.verdict）——
 * 不自造维度。维度取值全部由数据现算，不写死。
 */
import { computed, reactive, ref } from 'vue'
import AndroidBenchCharts from './AndroidBenchCharts.vue'

const props = defineProps({
  locale: { type: String, default: 'en' },
})

// ---- 构建期读快照（?raw ⇒ 纯文本，解析在下面做） --------------------------
const cellFiles = import.meta.glob('../../../benchmarks/data/android/*/cells.jsonl', {
  query: '?raw',
  import: 'default',
  eager: true,
})
const runFiles = import.meta.glob('../../../benchmarks/data/android/*/run.json', {
  eager: true,
  import: 'default',
})
import indexData from '../../../benchmarks/data/android/index.json'

const RUN_INDEX = Array.isArray(indexData && indexData.runs) ? indexData.runs : []

// ---- 解析 ----------------------------------------------------------------
function dirOf(path) {
  const m = path.match(/android\/([^/]+)\/[^/]+$/)
  return m ? m[1] : null
}

const cellsByDir = {}
for (const [path, raw] of Object.entries(cellFiles)) {
  const dir = dirOf(path)
  if (!dir) continue
  const rows = String(raw)
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => JSON.parse(l))
  cellsByDir[dir] = rows
}

const runByDir = {}
for (const [path, obj] of Object.entries(runFiles)) {
  const dir = dirOf(path)
  if (!dir) continue
  runByDir[dir] = obj
}

const ALL = '__all__'

const runs = computed(() =>
  RUN_INDEX.map((entry) => {
    const dir = entry.dir
    return {
      ...entry,
      manifest: runByDir[dir] || null,
      cells: cellsByDir[dir] || null,
      missing:
        !runByDir[dir] ? 'run.json 不在快照里' : !cellsByDir[dir] ? 'cells.jsonl 不在快照里' : null,
    }
  }),
)

// ⚠️ **默认落在「格数最多」的那次 run**（**由数据现算**，不写死任何一个 run 名）。
//    理由：默认视图要能一眼看出「同硬件下不同模型 × 不同后端（× 加速档）」的差异 ——
//    覆盖面太窄的快照（例如只有两格、只覆盖一个模型的两档）当默认，读者进来看到的是
//    两根柱子，横向比较无从谈起 ⇒ ⇒ 落不回「最新一次」。
//    排序规则：**格数降序**；格数相同 ⇒ ⇒ 取 `started_at` 较晚的那次（同为最新）。
//    ⚠️ 这是**默认视图的选择**，不是新增筛选维度 —— 九维筛选体系一字未动。
const defaultDir = computed(() => {
  if (!RUN_INDEX.length) return null
  const scored = RUN_INDEX.map((entry, i) => {
    const manifest = runByDir[entry.dir]
    const total =
      (entry.counts && entry.counts.total) ||
      (manifest && manifest.counts && manifest.counts.total) ||
      (cellsByDir[entry.dir] ? cellsByDir[entry.dir].length : 0)
    return { entry: entry, total: total, i: i, started: String(entry.started_at || '') }
  })
  scored.sort((a, b) => {
    if (b.total !== a.total) return b.total - a.total
    if (a.started !== b.started) return a.started < b.started ? 1 : -1
    return a.i - b.i
  })
  return scored[0].entry.dir
})

const selectedDir = ref(defaultDir.value)
const selected = computed(() => runs.value.find((r) => r.dir === selectedDir.value) || null)
const manifest = computed(() => (selected.value ? selected.value.manifest : null))
const rows = computed(() => (selected.value && selected.value.cells ? selected.value.cells : []))

// ---- 过滤维度（与 schema 扁平字段一一对应） ------------------------------
// `enum` = the field's full value space **per the schema** (so a value the
// current run never produced is still selectable, and its absence is visible);
// `observed` = the values this run actually contains.
const DIMS = [
  { key: 'platform', field: 'platform', get: (c) => c.platform },
  { key: 'channel', field: 'channel', get: (c) => c.channel },
  { key: 'model', field: 'model', get: (c) => c.model },
  { key: 'backend', field: 'backend', get: (c) => c.backend },
  { key: 'accel', field: 'accel', get: (c) => c.accel },
  { key: 'quantization', field: 'quantization', get: (c) => c.quantization },
  { key: 'dtype', field: 'dtype', get: (c) => c.dtype },
  {
    key: 'availability',
    field: 'availability',
    get: (c) => c.availability,
    enum: ['available', 'partial', 'unavailable'],
  },
  {
    key: 'verdict',
    field: 'correctness.verdict',
    get: (c) => (c.correctness ? c.correctness.verdict : null),
    enum: ['pass', 'mismatch', 'fail', 'error'],
  },
]

const filters = reactive(
  DIMS.reduce((acc, d) => {
    acc[d.key] = ALL
    return acc
  }, {}),
)

function valuesOf(dim) {
  const set = new Set()
  for (const c of rows.value) {
    const v = dim.get(c)
    set.add(v === null || v === undefined || v === '' ? null : String(v))
  }
  const observed = Array.from(set)
  const named = observed.filter((v) => v !== null).sort()
  const nulls = observed.filter((v) => v === null)
  // The schema's full value space first — a value this run never produced stays
  // selectable (and reads as "absent here"), so the dimension is exactly the
  // schema's field rather than "whatever happened to show up".
  const schemaValues = (dim.enum || []).filter((v) => !named.includes(v))
  return schemaValues.concat(named).concat(nulls)
}


/** This run's observed values for a dimension (null = the field was absent). */
function observedValues(key) {
  const dim = DIMS.find((d) => d.key === key)
  if (!dim) return []
  const set = new Set()
  for (const c of rows.value) {
    const v = dim.get(c)
    set.add(v === null || v === undefined || v === '' ? null : String(v))
  }
  return Array.from(set)
}

const dimValues = computed(() => {
  const out = {}
  for (const d of DIMS) out[d.key] = valuesOf(d)
  return out
})

const filtered = computed(() =>
  rows.value.filter((c) =>
    DIMS.every((d) => {
      const picked = filters[d.key]
      if (picked === ALL) return true
      const v = d.get(c)
      const norm = v === null || v === undefined || v === '' ? null : String(v)
      return norm === picked
    }),
  ),
)

function reset() {
  for (const d of DIMS) filters[d.key] = ALL
}

// ---- 取值格式化（取不到就写「未测到 ＋ 原因」，不空白、不估算） -----------
const ZH = props.locale === 'zh'
const T = {
  notMeasured: ZH ? '未测到' : 'not measured',
  noReading: ZH ? '该格没有读数' : 'this cell carries no reading',
  unavailable: ZH ? '该格不可用' : 'this cell is unavailable',
  reason: ZH ? '原因' : 'reason',
  none: ZH ? '（无）' : '(none)',
  effYes: ZH ? '生效' : 'in effect',
  effNo: ZH ? '未生效' : 'not in effect',
  effUnknown: ZH ? '未判定' : 'not decided',
  fallback: ZH ? '回落' : 'fell back',
  accelTier: ZH ? '加速档' : 'accel tier',
  backendEff: ZH ? '后端' : 'backend',
}

function noReading(reason) {
  if (!reason) return T.notMeasured
  return T.notMeasured + '（' + reason + '）'
}

function cellMeasurement(c) {
  return c && c.measurement ? c.measurement : null
}

function fmtNum(v, digits) {
  if (v === null || v === undefined) return null
  return Number(v).toFixed(digits === undefined ? 2 : digits)
}

function fmtBytes(v) {
  if (v === null || v === undefined) return null
  const mb = v / (1024 * 1024)
  return v.toLocaleString('en-US') + ' B（' + mb.toFixed(1) + ' MB）'
}

function ttft(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  const v = fmtNum(m.ttft_ms_median, 0)
  return v === null ? noReading(T.noReading) : v + ' ms'
}

function tps(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  const v = fmtNum(m.tokens_per_s_median, 3)
  if (v === null) return noReading(T.noReading)
  // ⚠️ **窗口口径必须显式** —— 不流式的后端（整块到达：首个 token 与末个 token
  //    同时到）只能落「整段窗口」⇒ ⇒ 与「解码窗口」的数字**不可直接并排比**。
  const w = m.tokens_per_s_window
  return w === 'end-to-end' ? v + (ZH ? '（整段窗口）' : ' (end-to-end)') : v
}

function rss(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  const v = fmtBytes(m.rss_bytes)
  return v === null ? noReading(T.noReading) : v
}

function peak(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  const v = fmtBytes(m.peak_rss_bytes)
  return v === null ? noReading(T.noReading) : v
}

function vram(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  if (!m.vram_measured) return noReading(m.vram_reason)
  const v = fmtBytes(m.vram_bytes)
  if (v === null) return noReading(T.noReading)
  return v + (m.vram_reason ? '（实测；' + m.vram_reason + '）' : '（实测）')
}

function power(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  if (!m.power_measured || m.power_watts === null || m.power_watts === undefined) {
    return noReading(m.power_reason)
  }
  return fmtNum(m.power_watts, 2) + ' W'
}

function cpuBusy(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  const v = fmtNum(m.cpu_busy_percent, 1)
  return v === null ? noReading(T.noReading) : v + ' %'
}

function gpuBusy(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  const v = fmtNum(m.gpu_busy_percent, 1)
  return v === null ? noReading(T.noReading) : v + ' %'
}

function verdict(c) {
  if (!c.correctness) return noReading(c.reason ? T.unavailable + '：' + c.reason : T.unavailable)
  const v = c.correctness.verdict
  const detail = c.correctness.detail ? c.correctness.detail : ''
  return detail ? v + '（' + detail + '）' : v
}

function availability(c) {
  const v = c.availability
  return c.reason ? v + '（' + c.reason + '）' : v
}

function accelKind(c) {
  return c.accel_kind ? c.accel_kind : T.none
}

function quantization(c) {
  return c.quantization ? c.quantization : T.none
}

function dtype(c) {
  return c.dtype ? c.dtype : T.none
}

function fallbackCell(c) {
  const parts = []
  const a = c.accel_effective
  if (a === true) parts.push(T.accelTier + '：' + T.effYes)
  else if (a === false) parts.push(T.accelTier + '：' + T.effNo + '（' + T.fallback + '）')
  else parts.push(T.accelTier + '：' + T.effUnknown)
  if (c.accel_fallback_reason) parts.push(c.accel_fallback_reason)
  const b = c.backend_effective
  if (b === true) parts.push(T.backendEff + '：' + T.effYes)
  else if (b === false) parts.push(T.backendEff + '：' + T.effNo + '（' + T.fallback + '）')
  else if (b === null || b === undefined) parts.push(T.backendEff + '：' + T.effUnknown)
  else parts.push(T.backendEff + '：' + String(b))
  if (c.backend_fallback_reason) parts.push(c.backend_fallback_reason)
  return parts.join('；')
}

function weightId(c) {
  if (c.weight_id) return c.weight_id
  if (c.weight && c.weight.total_sha256) return c.weight.total_sha256.slice(0, 12)
  return T.none
}

/** 本次跑测里「未测到 ＋ 原因」的汇总（逐格原因见单元格）。 */
const unmeasuredList = computed(() => {
  const out = []
  const seen = new Set()
  for (const c of rows.value) {
    const m = cellMeasurement(c)
    if (!m || !Array.isArray(m.unmeasured)) continue
    for (const u of m.unmeasured) {
      if (seen.has(u)) continue
      seen.add(u)
      out.push(u)
    }
  }
  return out
})

// ---- 出处（全部取自 run.json，不许手写） ----------------------------------
const provenance = computed(() => {
  const m = manifest.value
  if (!m) return null
  const d = m.device || {}
  const g = m.generation || {}
  return {
    run_id: m.run_id,
    schema_version: m.schema_version,
    mode: m.mode,
    suite_id: m.suite_id,
    prompt_set_id: m.prompt_set_id,
    started_at: m.started_at,
    finished_at: m.finished_at,
    generated_at: m.generated_at,
    device: d,
    shadow: m.shadow || {},
    neuron: m.neuron || {},
    generation: g,
    counts: m.counts || {},
    matrix: m.matrix || {},
    limitations: m.limitations || [],
    notes: m.notes || [],
  }
})

const dirBase = computed(() => 'docs/benchmarks/data/android/' + (selectedDir.value || ''))
// The snapshot is a committed file in this repository; link to its blob so the
// raw bytes are one click away (the built site does not serve the source tree).
const blobBase = computed(
  () => 'https://github.com/iBLOC/neuron/blob/main/docs/benchmarks/data/android/' + (selectedDir.value || ''),
)
const counts = computed(() => provenance.value && provenance.value.counts ? provenance.value.counts : {})
</script>

<template>
  <div class="android-bench">
    <!-- ===== 出处 ===== -->
    <section v-if="provenance" class="prov">
      <h2 :id="ZH ? '出处' : 'provenance'">{{ ZH ? '出处' : 'Provenance' }}</h2>
      <p class="src-note">
        <strong>{{ ZH ? '唯一事实源＝结构化数据，这张表是渲染，不许手写。' : 'Single source of truth = the structured data. This table is a rendering — never hand-written.' }}</strong>
        {{ ZH
          ? '本页每一个数字都来自下面这份快照的 run.json ＋ cells.jsonl；改了数据就要重跑渲染，页面上不许再抄一遍。'
          : 'Every number on this page comes from the snapshot below (run.json + cells.jsonl). Change the data and re-render — never copy a number into the page by hand.' }}
      </p>
      <table class="prov-table">
        <tbody>
          <tr>
            <th>{{ ZH ? 'run_id' : 'run_id' }}</th>
            <td><code>{{ provenance.run_id }}</code></td>
          </tr>
          <tr>
            <th>{{ ZH ? 'schema_version' : 'schema_version' }}</th>
            <td><code>{{ provenance.schema_version }}</code></td>
          </tr>
          <tr>
            <th>{{ ZH ? '模式 / 套件 / 提示词集' : 'mode / suite / prompt set' }}</th>
            <td>
              <code>{{ provenance.mode }}</code> · <code>{{ provenance.suite_id }}</code> ·
              <code>{{ provenance.prompt_set_id }}</code>
            </td>
          </tr>
          <tr>
            <th>{{ ZH ? '起止时间（UTC）' : 'start → finish (UTC)' }}</th>
            <td>
              <code>{{ provenance.started_at }}</code> → <code>{{ provenance.finished_at }}</code>
              <span class="muted">({{ ZH ? '生成于' : 'generated' }} <code>{{ provenance.generated_at }}</code>)</span>
            </td>
          </tr>
          <tr>
            <th>{{ ZH ? '设备' : 'device' }}</th>
            <td>
              {{ provenance.device.model }}
              <span class="muted"
                >({{ provenance.device.codename }} · {{ provenance.device.soc }} ·
                Android {{ provenance.device.android }} · {{ provenance.device.abi }})</span
              >
              <br />
              <span class="muted"
                >{{ ZH ? '供电状态' : 'power state' }}: <code>{{ provenance.device.power_state }}</code> ·
                {{ ZH ? '序列号' : 'serial' }}: <code>{{ provenance.device.serial }}</code></span
              >
            </td>
          </tr>
          <tr>
            <th>{{ ZH ? 'shadow 仓' : 'shadow repo' }}</th>
            <td>
              <code>{{ provenance.shadow.repo }}</code> @ <code>{{ provenance.shadow.commit }}</code>
              <span v-if="provenance.shadow.dirty" class="muted"
                >({{ ZH ? '该次跑测时工作树有未提交改动' : 'worktree was dirty at capture time' }})</span
              >
            </td>
          </tr>
          <tr>
            <th>{{ ZH ? 'neuron 仓' : 'neuron repo' }}</th>
            <td>
              <code>{{ provenance.neuron.repo }}</code> @ <code>{{ provenance.neuron.commit }}</code>
              <span v-if="provenance.neuron.dirty" class="muted"
                >({{ ZH ? '该次跑测时工作树有未提交改动' : 'worktree was dirty at capture time' }})</span
              >
            </td>
          </tr>
          <tr>
            <th>{{ ZH ? '生成参数' : 'generation parameters' }}</th>
            <td>
              max_tokens=<code>{{ provenance.generation.max_tokens }}</code> ·
              temperature=<code>{{ provenance.generation.temperature }}</code> ·
              reps=<code>{{ provenance.generation.reps }}</code> ·
              warmup=<code>{{ provenance.generation.warmup }}</code>
              <span class="muted"
                >· seed=<code>{{ provenance.generation.seed === null ? 'null' : provenance.generation.seed }}</code></span
              >
            </td>
          </tr>
          <tr>
            <th>{{ ZH ? '格数' : 'cells' }}</th>
            <td>
              total=<code>{{ counts.total }}</code> · available=<code>{{ counts.available }}</code> ·
              partial=<code>{{ counts.partial }}</code> · unavailable=<code>{{ counts.unavailable }}</code> ·
              not_measured=<code>{{ counts.not_measured }}</code>
            </td>
          </tr>
          <tr>
            <th>{{ ZH ? '矩阵' : 'matrix' }}</th>
            <td>
              <code>{{ provenance.matrix.path }}</code>
              <span class="muted"
                >({{ ZH ? '共' : 'total' }} <code>{{ provenance.matrix.total_cells }}</code> ·
                android <code>{{ provenance.matrix.android_cells }}</code> ·
                schema <code>{{ provenance.matrix.schema }}</code>)</span
              >
            </td>
          </tr>
          <tr>
            <th>{{ ZH ? '快照原文' : 'snapshot files' }}</th>
            <td>
              <a :href="blobBase + '/run.json'"><code>run.json</code></a> ·
              <a :href="blobBase + '/cells.jsonl'"><code>cells.jsonl</code></a>
              <span class="muted">({{ ZH ? '仓内路径' : 'in-repo path' }}: <code>{{ dirBase }}</code>)</span>
            </td>
          </tr>
        </tbody>
      </table>
      <ul v-if="provenance.limitations.length || provenance.notes.length" class="prov-notes">
        <li v-for="(l, i) in provenance.limitations" :key="'l' + i">{{ l }}</li>
        <li v-for="(n, i) in provenance.notes" :key="'n' + i">{{ n }}</li>
      </ul>
    </section>

    <!-- ===== 运行选择 ===== -->
    <section class="controls">
      <h2 :id="ZH ? '筛选' : 'filters'">{{ ZH ? '筛选' : 'Filters' }}</h2>
      <p class="src-note">
        {{
          ZH
            ? '过滤维度与 schema 的扁平可枚举字段一一对应，不自造维度；取值由数据现算。'
            : 'Every filter maps one-to-one onto a flat, enumerable field of the schema — no invented dimensions; values are computed from the data.'
        }}
      </p>
      <div class="filter-grid">
        <label v-for="d in DIMS" :key="d.key" class="filter">
          <span class="filter-label"><code>{{ d.field }}</code></span>
          <select v-model="filters[d.key]">
            <option :value="ALL">{{ ZH ? '全部' : 'all' }}</option>
            <option v-for="v in dimValues[d.key]" :key="d.key + ':' + v" :value="v">
              {{ v === null ? T.none : v }}
              <template v-if="d.enum && !observedValues(d.key).includes(v)">
                （{{ ZH ? '本次未出现' : 'not in this run' }}）
              </template>
            </option>
          </select>
        </label>
        <label class="filter">
          <span class="filter-label">{{ ZH ? 'run（快照）' : 'run (snapshot)' }}</span>
          <select v-model="selectedDir">
            <option v-for="r in RUN_INDEX" :key="r.dir" :value="r.dir">
              {{ r.run_id }} — {{ r.started_at }} — {{ r.counts ? r.counts.total : '?' }} {{ ZH ? '格' : 'cells' }}
            </option>
          </select>
        </label>
        <div class="filter filter-actions">
          <button type="button" @click="reset">{{ ZH ? '重置筛选' : 'Reset filters' }}</button>
        </div>
      </div>
      <p class="rowcount">
        {{ ZH ? '显示' : 'showing' }} <strong>{{ filtered.length }}</strong> /
        <strong>{{ rows.length }}</strong>
        {{ ZH ? '格（按 cell_id 去重的一格一格记录）' : 'cells (one row per cell record)' }}
      </p>
      <p v-if="selected && selected.missing" class="warn">{{ selected.missing }}</p>
    </section>

    <!-- ===== 柱状图 ===== -->
    <!-- ⚠️ 传的是**同一个** filtered（表与图共用一套筛选状态）＋ run.json 的 device
         （只用来如实标注「同一台设备」，**不是**新增筛选维度）。 -->
    <AndroidBenchCharts
      :rows="filtered"
      :device="provenance ? provenance.device : null"
      :run-id="selectedDir || ''"
      :locale="locale"
    />

    <!-- ===== 表 ===== -->
    <section>
      <h2 :id="ZH ? '逐格读数' : 'per-cell readings'">{{ ZH ? '逐格读数' : 'Per-cell readings' }}</h2>
      <div class="table-scroll">
        <table class="bench-table">
          <thead>
            <tr>
              <th>{{ ZH ? '模型' : 'model' }}</th>
              <th>{{ ZH ? '后端' : 'backend' }}</th>
              <th>{{ ZH ? '加速档' : 'accel' }}</th>
              <th>{{ ZH ? '量化档' : 'quantization' }}</th>
              <th>dtype</th>
              <th>{{ ZH ? '可用性' : 'availability' }}</th>
              <th>{{ ZH ? '正确性' : 'correctness' }}</th>
              <th>{{ ZH ? 'TTFT (ms)' : 'TTFT (ms)' }}</th>
              <th>{{ ZH ? 'tok/s' : 'tok/s' }}</th>
              <th>{{ ZH ? '常驻内存' : 'resident RSS' }}</th>
              <th>{{ ZH ? '峰值' : 'peak RSS' }}</th>
              <th>{{ ZH ? '显存' : 'VRAM' }}</th>
              <th>{{ ZH ? '功耗' : 'power' }}</th>
              <th>{{ ZH ? 'CPU 忙' : 'CPU busy' }}</th>
              <th>{{ ZH ? 'GPU 忙' : 'GPU busy' }}</th>
              <th>{{ ZH ? '回落判定' : 'fallback verdict' }}</th>
              <th>{{ ZH ? '权重件 id' : 'weight artifact id' }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="c in filtered" :key="c.cell_id">
              <td class="model">
                {{ c.model }}
                <div class="muted"><code>{{ c.cell_id }}</code></div>
              </td>
              <td>
                {{ c.backend }}
                <div class="muted">{{ c.backend_family || '' }}</div>
              </td>
              <td>
                {{ c.accel }}
                <div class="muted">
                  {{ ZH ? 'kind' : 'kind' }}: {{ accelKind(c) }}
                  <template v-if="c.accel_env"> · <code>{{ c.accel_env }}</code></template>
                </div>
              </td>
              <td>{{ quantization(c) }}</td>
              <td>{{ dtype(c) }}</td>
              <td :class="c.availability === 'available' ? 'ok' : c.availability === 'partial' ? 'warn-cell' : 'bad'">
                {{ availability(c) }}
              </td>
              <td :class="c.correctness && c.correctness.verdict === 'pass' ? 'ok' : 'warn-cell'">
                {{ verdict(c) }}
              </td>
              <td class="num">{{ ttft(c) }}</td>
              <td class="num">{{ tps(c) }}</td>
              <td class="num">{{ rss(c) }}</td>
              <td class="num">{{ peak(c) }}</td>
              <td class="num">{{ vram(c) }}</td>
              <td class="num">{{ power(c) }}</td>
              <td class="num">{{ cpuBusy(c) }}</td>
              <td class="num">{{ gpuBusy(c) }}</td>
              <td class="small">{{ fallbackCell(c) }}</td>
              <td class="small"><code>{{ weightId(c) }}</code></td>
            </tr>
            <tr v-if="!filtered.length">
              <td :colspan="17" class="empty">{{ ZH ? '没有满足条件的格' : 'no cell matches the current filters' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <details v-if="unmeasuredList.length" class="unmeasured">
        <summary>{{ ZH ? '本次未测到的项（逐格原因见单元格）' : 'Not measured in this run' }}</summary>
        <ul>
          <li v-for="(u, i) in unmeasuredList" :key="'u' + i">{{ u }}</li>
        </ul>
      </details>
    </section>
  </div>
</template>

<style scoped>
.android-bench {
  font-size: 14px;
}
h2 {
  margin-top: 32px;
  font-size: 20px;
  border-top: 1px solid var(--vp-c-divider);
  padding-top: 16px;
}
.src-note {
  color: var(--vp-c-text-2);
  font-size: 13px;
  max-width: 80ch;
}
.warn {
  color: var(--vp-c-danger-1);
  font-weight: 600;
}
.muted {
  color: var(--vp-c-text-3);
  font-size: 12px;
  font-weight: 400;
}
.prov-table {
  border-collapse: collapse;
  width: 100%;
  font-size: 13px;
}
.prov-table th,
.prov-table td {
  border: 1px solid var(--vp-c-divider);
  padding: 6px 10px;
  text-align: left;
  vertical-align: top;
}
.prov-table th {
  white-space: nowrap;
  width: 190px;
  background: var(--vp-c-bg-soft);
  font-weight: 600;
}
.prov-notes {
  font-size: 13px;
  color: var(--vp-c-text-2);
}
.filter-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  gap: 10px 14px;
  margin: 12px 0;
}
.filter {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 12px;
}
.filter-label {
  color: var(--vp-c-text-3);
}
.filter select,
.filter button {
  font: inherit;
  padding: 4px 6px;
  border: 1px solid var(--vp-c-divider);
  border-radius: 4px;
  background: var(--vp-c-bg);
  color: var(--vp-c-text-1);
}
.filter-actions {
  justify-content: flex-end;
}
.rowcount {
  font-size: 13px;
  color: var(--vp-c-text-2);
}
.table-scroll {
  overflow-x: auto;
}
.bench-table {
  border-collapse: collapse;
  font-size: 12.5px;
  min-width: 1500px;
}
.bench-table th,
.bench-table td {
  border: 1px solid var(--vp-c-divider);
  padding: 6px 8px;
  vertical-align: top;
  text-align: left;
}
.bench-table th {
  background: var(--vp-c-bg-soft);
  white-space: nowrap;
}
.bench-table td.num {
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.bench-table td.small {
  min-width: 220px;
  max-width: 420px;
}
.bench-table td.model {
  white-space: nowrap;
}
.bench-table td.model .muted {
  white-space: normal;
  word-break: break-all;
  max-width: 320px;
}
.ok {
  color: var(--vp-c-green-1);
}
.warn-cell {
  color: var(--vp-c-yellow-1);
}
.bad {
  color: var(--vp-c-danger-1);
}
.empty {
  text-align: center;
  color: var(--vp-c-text-3);
}
.unmeasured {
  margin-top: 12px;
  font-size: 13px;
}
</style>
