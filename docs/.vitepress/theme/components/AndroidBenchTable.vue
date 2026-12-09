<script setup>
/**
 * 基准真机表 —— 由结构化数据渲染的可筛选表格（**所有平台在一张表里**）。
 *
 * ## 唯一事实源
 * 数据源是**提交进 git 的快照副本**（docs/benchmarks/data/<平台目录>/<run_id>/）里的
 * run.json ＋ cells.jsonl。这张表是**渲染**，不许手写任何数字。
 * 组件在**构建期**读快照（?raw ⇒ 纯文本）⇒ ⇒ 文档构建**不依赖 shadow 仓在场**。
 *
 * ## 平台不再分页
 * 基准页**不再按平台分页**：移动端与桌面端的格在**同一张表**里，`platform`（以及
 * `channel`）是**表里的一个筛选维度 + 一列**，不是页面的分页依据。
 * 快照按目录发现（见 ../data/snapshot.ts）⇒ ⇒ 新平台的数据落进来就能显示，
 * 不需要改这份组件。
 *
 * ## 过滤维度
 * 与 schema 的扁平可枚举字段**一一对应**（platform / channel / run_id / model /
 * backend / accel / quantization / dtype / availability / correctness.verdict）
 * —— 不自造维度。维度取值全部由数据现算，不写死。
 *
 * ## 不许假绿
 * 取不到读数的格写「未测到 ＋ 原因」—— 不空白、不估算；内存**不**冒充显存；
 * 「加速档回落」单独落在 availability = partial 这一档，附回落原因。
 */
import { computed, reactive } from 'vue'
import AndroidBenchCharts from './AndroidBenchCharts.vue'
import { loadSnapshot, snapshotPath, snapshotBlobBase } from '../data/snapshot'

const props = defineProps({
  locale: { type: String, default: 'en' },
})

const ZH = props.locale === 'zh'

// ---- 构建期读快照（唯一装载点） -------------------------------------------
const RUNS = loadSnapshot()

const ALL = '__all__'

// ---- 过滤维度（与 schema 扁平字段一一对应） ------------------------------
// `enum` = 该字段按 schema 的**全枚举**（这一批数据里没出现的值也留在选项里，
// 缺席是看得见的）；`observed` = 当前数据实际出现的值。
//
// ⚠️ **值空间从哪来**（2026-12-09 订正）：
//    · 本组件**不复制** shadow 仓 schema 里的枚举清单 —— 跨仓复制必然漂 ⇒ ⇒
//      backend / model / accel / quantization / dtype 这几个维度的选项，取
//      **全部已提交快照里实际出现过的值**（跨 run 现算）⇒ ⇒ 切 run **不会**让
//      某个后端（比如 llamacpp）从下拉里消失，只是那一档筛出零行。
//    · 契约枚举在 shadow 仓那份 schema 里：`backend` / `accel` 是闭集
//      （与后端目录逐字对账，有判据钉住），`quantization` 钉的是 GGUF
//      `general.file_type` 那张权威表 ＋ MNN 的 `int{bit}`。
//    · 这里显式声明的 `enum`（availability / verdict）是**本组件自己那份**
//      —— 它们是闭集，且与 schema 一一对应。
const DIMS = [
  { key: 'platform', field: 'platform', get: (c) => c.platform },
  { key: 'channel', field: 'channel', get: (c) => c.channel },
  { key: 'run_id', field: 'run_id', get: (c) => c.run_id },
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

/** 全表的所有格 —— **所有 run、所有平台**都在这一张表里。 */
const rows = computed(() => {
  const out = []
  for (const r of RUNS) {
    for (const c of r.cells) {
      c.__run = r
      out.push(c)
    }
  }
  return out
})

function valuesOf(dim) {
  const set = new Set()
  for (const c of rows.value) {
    const v = dim.get(c)
    set.add(v === null || v === undefined || v === '' ? null : String(v))
  }
  const observed = Array.from(set)
  const named = observed.filter((v) => v !== null).sort()
  const nulls = observed.filter((v) => v === null)
  const schemaValues = (dim.enum || []).filter((v) => !named.includes(v))
  return schemaValues.concat(named).concat(nulls)
}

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

/** 这一格为什么没有读数：格级 reason 优先，其次 measurement 里的原因。 */
function missingReason(c) {
  if (c.reason) return c.reason
  const m = cellMeasurement(c)
  if (m && typeof m.power_reason === 'string' && m.power_measured === false) return m.power_reason
  return null
}

function ttft(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(missingReason(c) || T.noReading)
  const v = fmtNum(m.ttft_ms_median, 0)
  return v === null ? noReading(T.noReading) : v + ' ms'
}

function tps(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(missingReason(c) || T.noReading)
  const v = fmtNum(m.tokens_per_s_median, 3)
  if (v === null) return noReading(T.noReading)
  // ⚠️ **窗口口径必须显式** —— 不流式的后端（整块到达：首个 token 与末个 token
  //    同时到）只能落「整段窗口」⇒ ⇒ 与「解码窗口」的数字**不可直接并排比**。
  const w = m.tokens_per_s_window
  return w === 'end-to-end' ? v + (ZH ? '（整段窗口）' : ' (end-to-end)') : v
}

function rss(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(missingReason(c) || T.noReading)
  const v = fmtBytes(m.rss_bytes)
  return v === null ? noReading(T.noReading) : v
}

function peak(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(missingReason(c) || T.noReading)
  const v = fmtBytes(m.peak_rss_bytes)
  return v === null ? noReading(T.noReading) : v
}

function vram(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(missingReason(c) || T.noReading)
  // ⚠️ 显存必须**实测**才有值：未实测就写「未测到 ＋ 原因」，**不用内存顶替**。
  if (!m.vram_measured) return noReading(m.vram_reason)
  const v = fmtBytes(m.vram_bytes)
  if (v === null) return noReading(T.noReading)
  // ⚠️ **实测了也要说清「这是什么口径的显存」** —— Windows 侧那格是
  //    「nvidia-smi 整卡已用显存之差」（Windows WDDM 下 per-proc 显存不可得）
  //    ⇒ ⇒ 只印字节数 ⇒ ⇒ 读者会把它当成进程独占值 ⇒ ⇒ **失败长得像成功**
  //    ⇒ ⇒ 口径写在数据里（measurement.vram_reason）⇒ ⇒ 这里**现算**出来。
  return m.vram_reason ? v + '（' + m.vram_reason + '）' : v
}

function power(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(missingReason(c) || T.noReading)
  if (!m.power_measured || m.power_watts === null || m.power_watts === undefined) {
    return noReading(m.power_reason)
  }
  return fmtNum(m.power_watts, 2) + ' W'
}

function cpuBusy(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(missingReason(c) || T.noReading)
  const v = fmtNum(m.cpu_busy_percent, 1)
  return v === null ? noReading(T.noReading) : v + ' %'
}

function gpuBusy(c) {
  const m = cellMeasurement(c)
  if (!m) return noReading(missingReason(c) || T.noReading)
  const v = fmtNum(m.gpu_busy_percent, 1)
  return v === null ? noReading(T.noReading) : v + ' %'
}

function verdict(c) {
  if (!c.correctness) return noReading(missingReason(c) || T.noReading)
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

/** 「旋钮生效」与「后端生效」是两件事；回落单独一档（availability = partial）。 */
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

/** 全表里「未测到 ＋ 原因」的汇总（逐格原因见单元格）。 */
const unmeasuredList = computed(() => {
  const out = []
  const seen = new Set()
  for (const c of rows.value) {
    const m = cellMeasurement(c)
    if (m && Array.isArray(m.unmeasured)) {
      for (const u of m.unmeasured) {
        if (seen.has(u)) continue
        seen.add(u)
        out.push(u)
      }
    }
    const r = missingReason(c)
    if (r && !seen.has(r)) {
      seen.add(r)
      out.push(r)
    }
  }
  return out
})

// ---- 出处（全部取自 run.json，不许手写） ----------------------------------
function deviceLine(run) {
  const d = (run.manifest && run.manifest.device) || {}
  const parts = []
  if (d.model) parts.push(String(d.model))
  if (d.soc) parts.push(String(d.soc))
  if (d.codename) parts.push(String(d.codename))
  if (d.android) parts.push('Android ' + String(d.android))
  if (d.abi) parts.push(String(d.abi))
  return parts.join(' · ')
}

function runCounts(run) {
  const m = run.manifest
  if (m && m.counts) return m.counts
  if (run.index_entry && run.index_entry.counts) return run.index_entry.counts
  return {}
}

/** 图表要用的每 run 元信息（设备随 run 走 —— 设备不在每格数据里）。 */
const runMeta = computed(() =>
  RUNS.map((r) => ({
    run_id: r.run_id,
    platform_dir: r.platform_dir,
    device: (r.manifest && r.manifest.device) || null,
    started_at: r.started_at,
  })),
)

const totals = computed(() => {
  const out = { cells: rows.value.length, runs: RUNS.length, platforms: [] }
  const set = new Set()
  for (const c of rows.value) {
    if (c.platform) set.add(String(c.platform))
  }
  out.platforms = Array.from(set).sort()
  return out
})
</script>

<template>
  <div class="bench-table-block">
    <!-- ===== 跑测清单（出处） ===== -->
    <section class="runs">
      <h2 :id="ZH ? '跑测清单' : 'runs'">{{ ZH ? '跑测清单（每个快照一行）' : 'Runs in the snapshot' }}</h2>
      <p class="src-note">
        <strong>{{ ZH ? '唯一事实源＝结构化数据，这张表是渲染，不许手写。' : 'Single source of truth = the structured data. This table is a rendering — never hand-written.' }}</strong>
        {{
          ZH
            ? '页面上每一个数字都来自下面这些快照的 run.json ＋ cells.jsonl；改了数据就要重跑渲染，页面上不许再抄一遍。'
            : 'Every number on this page comes from the snapshots below (run.json + cells.jsonl). Change the data and re-render — never copy a number into the page by hand.'
        }}
      </p>
      <div class="table-scroll">
        <table class="bench-table prov-table">
          <thead>
            <tr>
              <th>{{ ZH ? '快照' : 'run' }}</th>
              <th>platform</th>
              <th>channel</th>
              <th>{{ ZH ? '设备' : 'device' }}</th>
              <th>{{ ZH ? '开始（UTC）' : 'started (UTC)' }}</th>
              <th>schema</th>
              <th>{{ ZH ? '格数' : 'cells' }}</th>
              <th>{{ ZH ? '快照原文' : 'snapshot files' }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="r in RUNS" :key="r.key">
              <td><code>{{ r.run_id }}</code></td>
              <td>{{ r.platforms.length ? r.platforms.join(' · ') : '—' }}</td>
              <td>{{ r.channels.length ? r.channels.join(' · ') : '—' }}</td>
              <td>{{ deviceLine(r) }}</td>
              <td class="num">
                {{ r.started_at || (ZH ? '未记录（本次跑测没记起止时间）' : 'not recorded (this run recorded no start time)') }}
              </td>
              <td><code>{{ r.schema_version }}</code></td>
              <td class="num">
                total={{ runCounts(r).total !== undefined ? runCounts(r).total : r.cells.length }} ·
                available={{ runCounts(r).available !== undefined ? runCounts(r).available : '—' }} ·
                partial={{ runCounts(r).partial !== undefined ? runCounts(r).partial : '—' }} ·
                unavailable={{ runCounts(r).unavailable !== undefined ? runCounts(r).unavailable : '—' }}
              </td>
              <td>
                <a :href="snapshotBlobBase(r) + '/run.json'"><code>run.json</code></a> ·
                <a :href="snapshotBlobBase(r) + '/cells.jsonl'"><code>cells.jsonl</code></a>
                <div class="muted"><code>{{ snapshotPath(r) }}</code></div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <details v-for="r in RUNS" :key="'d' + r.key" class="run-detail">
        <summary>{{ r.run_id }} — {{ ZH ? '出处详情' : 'provenance' }}</summary>
        <table v-if="r.manifest" class="prov-table">
          <tbody>
            <tr>
              <th>{{ ZH ? '起止时间（UTC）' : 'start → finish (UTC)' }}</th>
              <td>
                <code>{{ r.manifest.started_at || (ZH ? '未记录' : 'not recorded') }}</code> →
                <code>{{ r.manifest.finished_at || (ZH ? '未记录' : 'not recorded') }}</code>
                <span class="muted">({{ ZH ? '生成于' : 'generated' }} <code>{{ r.manifest.generated_at }}</code>)</span>
              </td>
            </tr>
            <tr>
              <th>{{ ZH ? '模式 / 套件 / 提示词集' : 'mode / suite / prompt set' }}</th>
              <td>
                <code>{{ r.manifest.mode }}</code> · <code>{{ r.manifest.suite_id }}</code> ·
                <code>{{ r.manifest.prompt_set_id }}</code>
              </td>
            </tr>
            <tr>
              <th>{{ ZH ? '供电状态 / 序列号' : 'power state / serial' }}</th>
              <td>
                <code>{{ r.manifest.device && r.manifest.device.power_state }}</code> ·
                <code>{{ r.manifest.device && r.manifest.device.serial }}</code>
              </td>
            </tr>
            <tr>
              <th>{{ ZH ? 'shadow 仓' : 'shadow repo' }}</th>
              <td>
                <code>{{ r.manifest.shadow && r.manifest.shadow.repo }}</code>
                @ <code>{{ r.manifest.shadow && r.manifest.shadow.commit }}</code>
                <span v-if="r.manifest.shadow && r.manifest.shadow.dirty" class="muted"
                  >({{ ZH ? '该次跑测时工作树有未提交改动' : 'worktree was dirty at capture time' }})</span
                >
              </td>
            </tr>
            <tr>
              <th>{{ ZH ? 'neuron 仓' : 'neuron repo' }}</th>
              <td>
                <code>{{ r.manifest.neuron && r.manifest.neuron.repo }}</code>
                @ <code>{{ r.manifest.neuron && r.manifest.neuron.commit }}</code>
                <span v-if="r.manifest.neuron && r.manifest.neuron.dirty" class="muted"
                  >({{ ZH ? '该次跑测时工作树有未提交改动' : 'worktree was dirty at capture time' }})</span
                >
              </td>
            </tr>
            <tr v-if="r.manifest.generation">
              <th>{{ ZH ? '生成参数' : 'generation parameters' }}</th>
              <td>
                max_tokens=<code>{{ r.manifest.generation.max_tokens }}</code> ·
                temperature=<code>{{ r.manifest.generation.temperature }}</code> ·
                reps=<code>{{ r.manifest.generation.reps }}</code> ·
                warmup=<code>{{ r.manifest.generation.warmup }}</code>
                <span class="muted"
                  >· seed=<code>{{ r.manifest.generation.seed === null ? 'null' : r.manifest.generation.seed }}</code></span
                >
              </td>
            </tr>
            <tr v-if="r.manifest.matrix">
              <th>{{ ZH ? '矩阵' : 'matrix' }}</th>
              <td>
                <code>{{ r.manifest.matrix.path }}</code>
                <span class="muted"
                  >({{ ZH ? '共' : 'total' }} <code>{{ r.manifest.matrix.total_cells }}</code> ·
                  android <code>{{ r.manifest.matrix.android_cells }}</code> ·
                  schema <code>{{ r.manifest.matrix.schema }}</code>)</span
                >
              </td>
            </tr>
          </tbody>
        </table>
        <ul v-if="r.manifest && (r.manifest.limitations || []).length" class="prov-notes">
          <li v-for="(l, i) in r.manifest.limitations" :key="'l' + i">{{ l }}</li>
        </ul>
        <ul v-if="r.manifest && (r.manifest.notes || []).length" class="prov-notes">
          <li v-for="(n, i) in r.manifest.notes" :key="'n' + i">{{ n }}</li>
        </ul>
      </details>
    </section>

    <!-- ===== 筛选 ===== -->
    <section class="controls">
      <h2 :id="ZH ? '筛选' : 'filters'">{{ ZH ? '筛选' : 'Filters' }}</h2>
      <p class="src-note">
        {{
          ZH
            ? '过滤维度映射到 schema 的扁平字段，不自造维度。但各维度的值空间并不一样：availability 与 correctness.verdict 是闭集，这两个维度给出 schema 的全枚举（当前数据里没出现过的值仍然可选，并标出「当前数据里没出现」）；其余维度的选项取**全部已提交快照**里实际出现过的取值（跨 run 现算）—— 于是像 llamacpp 这样的后端**不会因为某次 run 里没有它**就从下拉里消失，它只是在那次 run 上筛出零行。platform 与 channel 是普通的筛选维度 —— 页面**不再按平台分页**，移动端与桌面端的格在同一张表里。'
            : 'Every filter maps onto a flat field of the schema — no invented dimensions. The value space is not uniform: availability and correctness.verdict are closed sets, so those two list their full schema value space (a value the current data has not produced stays selectable and is marked as absent); the remaining dimensions take their options from every value actually observed across **all committed snapshots** (computed across runs) — so a backend like llamacpp does **not** drop out of the dropdown just because one run has no cell for it; it simply matches zero rows on that run. platform and channel are ordinary filter dimensions: the page is **no longer paginated by platform** — mobile and desktop cells live in one table.'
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
                （{{ ZH ? '当前数据里没出现' : 'absent from the current data' }}）
              </template>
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
        {{ ZH ? '格（按 cell_id 去重的一格一格记录）' : 'cells (one row per cell record)' }} ·
        {{ ZH ? '快照' : 'runs' }} <strong>{{ totals.runs }}</strong> ·
        platform
        <strong>{{ totals.platforms.length ? totals.platforms.join(' · ') : '—' }}</strong>
      </p>
    </section>

    <!-- ===== 柱状图 ===== -->
    <!-- ⚠️ 传的是**同一个** filtered（表与图共用一套筛选状态）＋ 每个 run 的 device
         （只用来如实标注「哪台设备量的」，**不是**新增筛选维度）。 -->
    <AndroidBenchCharts :rows="filtered" :runs="runMeta" :locale="locale" />

    <!-- ===== 表 ===== -->
    <section>
      <h2 :id="ZH ? '逐格读数' : 'per-cell readings'">{{ ZH ? '逐格读数' : 'Per-cell readings' }}</h2>
      <div class="table-scroll">
        <table class="bench-table">
          <thead>
            <tr>
              <th>platform</th>
              <th>channel</th>
              <th>{{ ZH ? '快照' : 'run' }}</th>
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
              <td>{{ c.platform }}</td>
              <td>{{ c.channel }}</td>
              <td class="small"><code>{{ c.run_id }}</code></td>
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
              <td :colspan="20" class="empty">{{ ZH ? '没有满足条件的格' : 'no cell matches the current filters' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <details v-if="unmeasuredList.length" class="unmeasured">
        <summary>{{ ZH ? '未测到的项（逐格原因见单元格）' : 'Not measured (per-cell reasons in the table)' }}</summary>
        <ul>
          <li v-for="(u, i) in unmeasuredList" :key="'u' + i">{{ u }}</li>
        </ul>
      </details>
    </section>
  </div>
</template>

<style scoped>
.bench-table-block {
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
.run-detail {
  margin-top: 10px;
  font-size: 13px;
}
.run-detail summary {
  cursor: pointer;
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
  min-width: 1700px;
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
  min-width: 200px;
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
