<script setup>
/**
 * Android 真机基准 —— 同硬件下的性能对比柱状图（手写 SVG，不引第三方图表库）。
 *
 * ## 唯一事实源
 * 与 AndroidBenchTable 同一份快照：**提交进 git 的**
 * docs/benchmarks/data/android/<run>/ 里的 run.json ＋ cells.jsonl。
 * 本组件**不自己读数据**：它接收父组件（AndroidBenchTable）算好的 rows ——
 * 那就是表格用的**同一个**筛选结果 ⇒ ⇒ **同一个筛选状态驱动表与图**：
 * 九维筛选（platform / channel / model / backend / accel / quantization /
 * dtype / availability / correctness.verdict）＋ run 选择器一变，表和图一起变。
 *
 * ## 横轴：权重件分组（不许苹果比橘子）
 * 不同模型若权重件不同 ⇒ ⇒ 不许并排比速度。本图把**权重件**（cells.jsonl 里
 * 已有的扁平字段 weight_id）当横轴分组：一簇＝一枚权重件 ⇒ ⇒ 簇内（同一权重件
 * 换后端 / 加速档）可并排比；跨簇是不同权重件 ⇒ ⇒ 簇间加分隔线并标出权重件 id，
 * 不假装可比。
 *
 * ## 设备
 * 设备**不在 cells.jsonl 里**（只在 run.json 的 device 里）⇒ ⇒ 这里只如实标注
 * 「同一台设备」，**不自造**设备筛选维度（是否把设备做成筛选器交回 Bunny 定）。
 *
 * ## 语义分层
 * - availability 三值：available / partial（加速档回落）/ unavailable；
 *   partial 的柱用「回落」色 ＋ ⚠ 标记，并把回落原因写在柱下说明里。
 * - 「加速档位标签生效」≠「后端真的生效」⇒ ⇒ accel_effective /
 *   backend_effective 各自成徽标；correctness.verdict 非 pass 也成徽标。
 * - 取不到的组合**不画柱子**：留一个空槽位写「未测到 ＋ 原因」，不用 0 顶替、
 *   不估算、不拿内存冒充显存。
 */
import { computed } from 'vue'

const props = defineProps({
  /** 父组件算好的、与表格完全相同的筛选结果 */
  rows: { type: Array, default: () => [] },
  /** 每个快照的元信息（run_id / 平台目录 / 设备）—— 设备随 run 走，不在每格数据里 */
  runs: { type: Array, default: () => [] },
  locale: { type: String, default: 'en' },
})

const ZH = props.locale === 'zh'

const T = {
  heading: ZH ? '性能对比图（柱状图）' : 'Performance charts (bars)',
  intro: ZH
    ? '下面三张图与上表**共用同一套筛选状态**：改筛选，表和图一起变。柱子不是手写的 —— 每个数值都来自本次快照的结构化数据（run.json ＋ cells.jsonl）。'
    : 'The charts below share the table filter state: change a filter and both the table and the charts follow. No bar is hand-written — every value comes from the selected snapshot (run.json + cells.jsonl).',
  empty: ZH ? '当前筛选下没有可画的格' : 'no cell to plot under the current filters',
  weightGroup: ZH ? '横轴：权重件分组' : 'X axis: weight-artifact groups',
  weightNote: ZH
    ? '同一簇＝同一枚权重件（簇内可并排比）；跨簇是**不同权重件**，簇间已分隔并标出权重件 id —— 跨簇的柱高不可直接比速度。'
    : 'One cluster = one weight artifact (comparable inside a cluster). Across clusters the weight artifacts differ — clusters are separated and labelled with the weight id, so bar heights across clusters are not directly comparable.',
  sameDevice: ZH ? '本次筛选里各快照的设备' : 'devices of the runs in this filter',
  noDevice: ZH ? '（这些快照没有记录设备）' : '(these runs record no device)',
  run: ZH ? '快照' : 'runs',
  higher: ZH ? '越高越好' : 'higher is better',
  lower: ZH ? '越低越好' : 'lower is better',
  avail: ZH ? '可用' : 'available',
  partial: ZH ? '回落（partial）' : 'partial (fell back)',
  unavail: ZH ? '不可用' : 'unavailable',
  fallbackBadge: ZH ? '加速档或后端未生效（回落）' : 'accel tier or backend not in effect (fell back)',
  verdictBadge: ZH ? '结果不符' : 'result mismatch',
  e2eBadge: ZH ? '整段窗口 tok/s（与解码窗口不可直接并排比）' : 'end-to-end window tok/s (not comparable with the decode window)',
  notMeasured: ZH ? '未测到' : 'not measured',
  evidence: ZH ? '证据' : 'evidence',
  rssName: ZH ? '常驻内存 RSS' : 'resident RSS',
  fallbackNotes: ZH ? '本次筛选里的回落 / 未测到（原因取自数据）' : 'Fallbacks and missing readings in the current filter (reasons come from the data)',
}

const METRICS = [
  {
    key: 'tps',
    label: 'tok/s',
    better: 'higher',
    unit: '',
    get: (c) => (c.measurement ? c.measurement.tokens_per_s_median : null),
    fmt: (v) => v.toFixed(2),
  },
  {
    key: 'ttft',
    label: 'TTFT (ms)',
    better: 'lower',
    unit: ' ms',
    get: (c) => (c.measurement ? c.measurement.ttft_ms_median : null),
    fmt: (v) => String(Math.round(v)),
  },
  {
    key: 'rss',
    label: 'resident RSS',
    better: 'lower',
    unit: ' MB',
    get: (c) => (c.measurement ? c.measurement.rss_bytes : null),
    fmt: (v) => (v / 1048576).toFixed(0),
  },
]

// ---- 几何常量 -------------------------------------------------------------
const BAR_W = 66
const CLUSTER_GAP = 32
const PAD_L = 58
const PAD_R = 18
const PLOT_TOP = 48
const PLOT_H = 240
const AXIS_H = 140

function num(v) {
  if (v === null || v === undefined || v === '') return null
  const n = Number(v)
  return Number.isFinite(n) ? n : null
}

/** 权重件身份：cells.jsonl 里已有的扁平字段 weight_id，回退到权重件 sha256。 */
function weightKey(c) {
  if (c.weight_id) return String(c.weight_id)
  if (c.weight && c.weight.total_sha256) return String(c.weight.total_sha256).slice(0, 12)
  return [c.model, c.quantization, c.dtype].map((x) => (x === null || x === undefined ? '' : String(x))).join('|')
}

/**
 * 簇主键＝**run + platform + channel + 权重件**。
 *
 * ⚠️ 平台必须在键里：同一枚权重件在 Windows（CUDA 档）与 Android（QNN / Adreno 档）
 * 上是**两次不同的测量、不同档**，绝不并到一簇里假装可比。
 * 簇内＝同一次跑测、同一平台渠道、同一枚权重件 ⇒ 簇内可并排比；跨簇不可直接比。
 */
function clusterKey(c) {
  return [
    String(c.run_id || ''),
    String(c.platform || ''),
    String(c.channel || ''),
    weightKey(c),
  ].join('::')
}


function quantLabel(c) {
  if (c.quantization) return String(c.quantization)
  if (c.dtype) return String(c.dtype)
  return '—'
}

/** 同一模型 / 后端 / 加速档下若有多个格（预算档等），用 cell 里已有的后缀区分。 */
function cellSuffix(c) {
  const m = c.matrix_cell_id || ''
  const prefix = 'android:' + (c.channel || '') + ':' + (c.model || '') + '@' + (c.backend || '') + '/' + (c.accel || '')
  if (m.startsWith(prefix)) return m.slice(prefix.length).replace(/^\//, '')
  return ''
}

/** 加速档标签拆成两行（"mnn-device" / "cpu"）—— 标签太长会互相压住。 */
function accelParts(c) {
  const s = String(c.accel || '')
  const i = s.indexOf('=')
  if (i < 0) return [s, '']
  return [s.slice(0, i + 1), s.slice(i + 1)]
}

function isEndToEnd(c) {
  const m = c.measurement
  return !!(m && m.tokens_per_s_window && String(m.tokens_per_s_window) === 'end-to-end')
}

function badgeList(c) {
  const out = []
  if (c.accel_effective === false) out.push(T.fallbackBadge)
  if (c.backend_effective === false) out.push(T.fallbackBadge)
  if (c.correctness && c.correctness.verdict && c.correctness.verdict !== 'pass') out.push(T.verdictBadge)
  return out
}

/** 回落（加速档 / 后端没真的生效）与「答错了」是两件事 ⇒ ⇒ 图上分开标。 */
function isFallback(c) {
  return c.accel_effective === false || c.backend_effective === false || c.availability === 'partial'
}

function isMismatch(c) {
  return !!(c.correctness && c.correctness.verdict && c.correctness.verdict !== 'pass')
}

/** 三态原文（true / false / 未判定）—— tooltip 里如实给出，不合并。 */
function triState(v) {
  if (v === true) return 'in effect'
  if (v === false) return 'not in effect'
  return 'not decided'
}

/** 证据原文链接：v2 快照每格带 evidence_refs（"kind:path"）；原文在仓里，不在 Pages 产物里。 */
function evidenceLinks(c) {
  const refs = c.evidence_refs
  if (!Array.isArray(refs) || !refs.length) return []
  const base =
    'https://github.com/iBLOC/neuron/blob/main/docs/benchmarks/data/' +
    (c.__platform_dir || '') +
    '/' +
    (c.__run_dir || '')
  return refs
    .map((r) => String(r))
    .filter((r) => r.indexOf('/') > 0)
    .map((r) => {
      const i = r.indexOf(':')
      const path = i >= 0 ? r.slice(i + 1) : r
      return { kind: i >= 0 ? r.slice(0, i) : '', path: path, href: base + '/' + path }
    })
    .filter((e) => e.path && e.path.indexOf('/') > 0)
}

// ---- 分组（按权重件）------------------------------------------------------
const clusters = computed(() => {
  const map = new Map()
  props.rows.forEach((c) => {
    const key = clusterKey(c)
    if (!map.has(key)) map.set(key, { key: key, cells: [] })
    map.get(key).cells.push(c)
  })
  const list = Array.from(map.values())
  list.forEach((cl) => {
    cl.cells.sort((a, b) => {
      const ba = String(a.backend || '') + '|' + String(a.accel || '') + '|' + cellSuffix(a)
      const bb = String(b.backend || '') + '|' + String(b.accel || '') + '|' + cellSuffix(b)
      return ba < bb ? -1 : ba > bb ? 1 : 0
    })

  })
  // 排序：**先按模型、再按权重件** ⇒ ⇒ 同一模型的簇挨着（便于横向读同一模型的不同
  // 后端 / 加速档），不同模型之间不混排。权重件身份（weight_id）是簇的主键。
  return list
    .map((cl, i) => ({ cl: cl, i: i }))
    .sort((a, b) => {
      const ap = String(a.cl.cells[0].platform || '')
      const bp = String(b.cl.cells[0].platform || '')
      if (ap !== bp) return ap < bp ? -1 : 1
      const am = String(a.cl.cells[0].model || '')
      const bm = String(b.cl.cells[0].model || '')
      if (am !== bm) return am < bm ? -1 : 1
      if (a.cl.key !== b.cl.key) return a.cl.key < b.cl.key ? -1 : 1
      return a.i - b.i
    })
    .map((x) => x.cl)
})

function niceMax(v) {
  if (!v || v <= 0) return 1
  const exp = Math.floor(Math.log(v) / Math.LN10)
  const base = Math.pow(10, exp)
  const f = v / base
  const nf = f <= 1 ? 1 : f <= 2 ? 2 : f <= 2.5 ? 2.5 : f <= 5 ? 5 : 10
  return nf * base
}

/** 每张指标图一份布局（x 坐标、柱高、刻度全部由数据现算）。 */
function buildChart(metric) {
  const cs = clusters.value.map((cl) => {
    const bars = cl.cells.map((cell) => {
      const v = num(metric.get(cell))
      return {
        cell: cell,
        value: v,
        accelKey: accelParts(cell)[0],
        accelValue: accelParts(cell)[1],
        avail: String(cell.availability || ''),
        partial: cell.availability === 'partial',
        fallback: isFallback(cell),
        mismatch: isMismatch(cell),
        e2e: metric.key === 'tps' && isEndToEnd(cell),
        badges: badgeList(cell),
        reason: cell.reason || '',
        suffix: cellSuffix(cell),
        evidence: evidenceLinks(cell),
        verdict: cell.correctness ? cell.correctness.verdict : null,
        accelEff: triState(cell.accel_effective),
        backendEff: triState(cell.backend_effective),
      }
    })
    return { key: cl.key, cells: cl.cells, bars: bars }
  })

  let x = PAD_L
  cs.forEach((cl) => {
    const model = String(cl.cells[0].model || '')
    const ql = quantLabel(cl.cells[0])
    cl.model = model
    cl.quantLabel = ql
    // ⚠️ 平台必须**逐簇**标出：Windows 的 CUDA 档与 Android 的 QNN / Adreno 档
    //    是不同的档，不许在图上混成同一个「GPU 档」。
    cl.platform = String(cl.cells[0].platform || '')
    cl.channel = String(cl.cells[0].channel || '')
    cl.runId = String(cl.cells[0].run_id || '')
    cl.platformLabel = cl.platform
    cl.platformTitle = [cl.platform, cl.channel, cl.runId].filter(Boolean).join(' · ')
    // 簇宽＝至少放得下模型名（模型名是簇的主标签，不能被截成没用的省略号）
    cl.w = Math.max(cl.bars.length * BAR_W, Math.min(280, model.length * 6.4 + 22))
    cl.x = x
    cl.bars.forEach((b, i) => {
      b.x = x + (cl.w - cl.bars.length * BAR_W) / 2 + i * BAR_W
      b.w = BAR_W - 10
    })
    x += cl.w + CLUSTER_GAP
  })

  const width = Math.max(x - CLUSTER_GAP + PAD_R, 360)

  // 模型分组头：同一模型的簇在图上连成一段（顶部的模型名）。
  // 模型名可能很长 ⇒ ⇒ 按**这一段实际有多宽**截断（估宽 6.6px/字符 @12px），
  // 太窄就整条不画（宁可少画，也不要和邻居叠在一起）。
  const groups = []
  cs.forEach((cl, i) => {
    const model = String(cl.cells[0].model || '')
    const groupKey = String(cl.cells[0].platform || '') + '::' + model
    const last = groups[groups.length - 1]
    if (last && last.groupKey === groupKey) {
      last.endX = cl.x + cl.w
      last.keys.push(cl.key)
    } else {
      groups.push({
        model: model,
        groupKey: groupKey,
        platform: String(cl.cells[0].platform || ''),
        startX: cl.x,
        endX: cl.x + cl.w,
        keys: [cl.key],
        first: i,
      })
    }
  })
  // 一个模型可能对应**多枚权重件**（多个簇）⇒ ⇒ 这时才需要顶部那个分组头；
  // 只对应一枚权重件时，模型名直接写在簇标签上（省掉一行、也不会被截没）。
  const modelClusterCount = {}
  cs.forEach((cl) => {
    const m = String(cl.cells[0].platform || '') + '::' + String(cl.cells[0].model || '')
    modelClusterCount[m] = (modelClusterCount[m] || 0) + 1
  })
  groups.forEach((g) => {
    g.multi = modelClusterCount[g.model] > 1
    const span = g.endX - g.startX
    const maxChars = Math.floor((span - 10) / 6.6)
    if (!g.multi || maxChars < 4) {
      g.label = ''
    } else if (g.model.length > maxChars) {
      g.label = g.model.slice(0, maxChars - 1) + '…'
    } else {
      g.label = g.model
    }
  })
  cs.forEach((cl) => {
    const m = String(cl.cells[0].platform || '') + '::' + String(cl.cells[0].model || '')
    cl.multiModel = modelClusterCount[m] > 1
    cl.modelLabel = cl.multiModel ? '' : String(cl.cells[0].model || '')
    // 权重件 id 也要按簇宽截断（长 id 会压到邻居身上）⇒ ⇒ 完整 id 放 title
    const maxW = Math.floor((cl.w - 8) / 5.7)
    cl.weightLabel =
      cl.key.length > maxW && maxW >= 6 ? cl.key.slice(0, maxW - 1) + '…' : cl.key
  })
  let maxV = 0
  cs.forEach((cl) =>
    cl.bars.forEach((b) => {
      if (b.value !== null && b.value > maxV) maxV = b.value
    }),
  )
  const yMax = niceMax(maxV)
  const ticks = []
  for (let i = 0; i <= 4; i++) ticks.push((yMax / 4) * i)

  function y(v) {
    return PLOT_TOP + PLOT_H - (v / yMax) * PLOT_H
  }

  cs.forEach((cl) =>
    cl.bars.forEach((b) => {
      b.y = b.value === null ? null : y(b.value)
      b.h = b.value === null ? 0 : PLOT_TOP + PLOT_H - y(b.value)
      b.valueText = b.value === null ? null : metric.fmt(b.value)
    }),
  )

  return {
    metric: metric,
    clusters: cs,
    groups: groups,
    width: width,
    height: PLOT_TOP + PLOT_H + AXIS_H,
    yMax: yMax,
    ticks: ticks,
    y: y,
    baselineY: PLOT_TOP + PLOT_H,
  }
}

const charts = computed(() => METRICS.map(buildChart))

const hasRows = computed(() => props.rows.length > 0)

/** 当前筛选里出现过的 run（图表只标这些 run 的设备）。 */
const shownRuns = computed(() => {
  const ids = new Set(props.rows.map((c) => String(c.run_id || '')))
  return props.runs.filter((r) => ids.has(String(r.run_id)))
})

const deviceText = computed(() => {
  const lines = []
  for (const r of shownRuns.value) {
    const d = r.device
    if (!d) continue
    const parts = []
    if (d.model) parts.push(String(d.model))
    if (d.soc) parts.push(String(d.soc))
    if (d.codename) parts.push(String(d.codename))
    if (d.android) parts.push('Android ' + String(d.android))
    const line = parts.join(' · ')
    if (line && !lines.includes(line)) lines.push(line)
  }
  return lines.length ? lines.join(' | ') : T.noDevice
})

/** 回落 / 未测到的格：原因逐条列出（原因取自数据，不是手写）。 */
const fallbackNotes = computed(() => {
  const out = []
  props.rows.forEach((c) => {
    if (c.availability === 'available' && c.accel_effective !== false && c.backend_effective !== false) return
    out.push({
      cell_id: c.cell_id,
      model: c.model,
      backend: c.backend,
      accel: c.accel,
      availability: c.availability,
      reason: c.reason || (c.accel_fallback_reason || c.backend_fallback_reason || ''),
    })
  })
  return out
})
</script>
<template>
  <div class="bench-charts">
    <h2 :id="ZH ? '性能对比图' : 'performance-charts'">{{ T.heading }}</h2>
    <p class="src-note">{{ T.intro }}</p>
    <p class="src-note chart-meta">
      <strong>{{ T.sameDevice }}：</strong>{{ deviceText }}
      <span class="muted">· {{ T.run }}：<code v-for="r in shownRuns" :key="r.run_id">{{ r.run_id }}</code></span>
    </p>

    <p v-if="!hasRows" class="warn">{{ T.empty }}</p>

    <template v-else>
      <section v-for="ch in charts" :key="ch.metric.key" class="chart-block">
        <h3>
          {{ ch.metric.key === 'rss' ? T.rssName : ch.metric.label }}
          <span class="muted">
            （{{ ch.metric.better === 'higher' ? T.higher : T.lower }} · {{ ch.metric.label }}{{ ch.metric.unit }}）
          </span>
        </h3>
        <div class="chart-scroll">
          <svg
            :width="ch.width"
            :height="ch.height"
            :viewBox="'0 0 ' + ch.width + ' ' + ch.height"
            role="img"
            :aria-label="ch.metric.label"
          >
            <defs>
              <pattern id="hatch-e2e" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                <rect width="6" height="6" fill="transparent" />
                <line x1="0" y1="0" x2="0" y2="6" stroke="currentColor" stroke-width="1.6" opacity="0.55" />
              </pattern>
            </defs>

            <g class="axis">
              <line
                v-for="t in ch.ticks"
                :key="'t' + t"
                :x1="PAD_L - 8"
                :x2="ch.width - PAD_R"
                :y1="ch.y(t)"
                :y2="ch.y(t)"
              />
              <text v-for="t in ch.ticks" :key="'tt' + t" :x="PAD_L - 12" :y="ch.y(t) + 4" text-anchor="end">
                {{ t }}
              </text>
              <line class="baseline" :x1="PAD_L - 8" :x2="ch.width - PAD_R" :y1="ch.baselineY" :y2="ch.baselineY" />
            </g>

            <!-- 模型分组头：同一模型的一段（顶部一行） -->
            <g class="model-groups">
              <g v-for="(g, gi) in ch.groups" :key="'g' + gi">
                <text
                  v-if="g.label"
                  class="model-group-label"
                  :x="(g.startX + g.endX) / 2"
                  :y="PLOT_TOP - 26"
                  text-anchor="middle"
                >
                  <title>{{ g.model }}</title>
                  {{ g.label }}
                </text>
                <line
                  class="model-group-rule"
                  :x1="g.startX - (gi === 0 ? 0 : 6)"
                  :x2="g.endX + (gi === ch.groups.length - 1 ? 0 : 6)"
                  :y1="PLOT_TOP - 18"
                  :y2="PLOT_TOP - 18"
                />
              </g>
            </g>

            <g v-for="(cl, ci) in ch.clusters" :key="cl.key">
              <line
                v-if="ci > 0"
                class="cluster-sep"
                :x1="cl.x - CLUSTER_GAP / 2"
                :x2="cl.x - CLUSTER_GAP / 2"
                :y1="PLOT_TOP - 14"
                :y2="ch.baselineY"
              />
              <g v-for="(b, bi) in cl.bars" :key="cl.key + '-' + bi">
                <title>{{ b.cell.model }} · {{ b.cell.backend }} · {{ b.cell.accel }}
platform: {{ b.cell.platform }} · channel: {{ b.cell.channel }} · run: {{ b.cell.run_id }}
weight artifact: {{ b.cell.weight_id }}
availability: {{ b.cell.availability }}{{ b.reason ? ' — ' + b.reason : '' }}
{{ b.value === null ? T.notMeasured : ch.metric.label + ': ' + b.valueText }}
accel tier: {{ b.accelEff }} · backend: {{ b.backendEff }} · correctness: {{ b.verdict || '—' }}</title>
                <g v-if="b.value === null" class="missing">
                  <rect
                    :x="b.x"
                    :y="ch.baselineY - 26"
                    :width="b.w"
                    :height="26"
                    fill="none"
                    stroke="currentColor"
                    stroke-dasharray="3 3"
                    opacity="0.6"
                  />
                  <text :x="b.x + b.w / 2" :y="ch.baselineY - 32" text-anchor="middle">{{ T.notMeasured }}</text>
                </g>
                <g v-else>
                  <rect
                    :x="b.x"
                    :y="b.y"
                    :width="b.w"
                    :height="Math.max(b.h, 1)"
                    :class="'bar avail-' + (b.avail || 'unknown')"
                  />
                  <rect
                    v-if="b.e2e"
                    :x="b.x"
                    :y="b.y"
                    :width="b.w"
                    :height="Math.max(b.h, 1)"
                    fill="url(#hatch-e2e)"
                    class="e2e-overlay"
                  />
                  <text class="bar-value" :x="b.x + b.w / 2" :y="b.y - 6" text-anchor="middle">
                    {{ b.valueText }}
                  </text>
                  <text
                    v-if="b.fallback"
                    class="bar-flag"
                    :x="b.x + b.w / 2"
                    :y="b.y - 20"
                    text-anchor="middle"
                  >
                    ⚠
                  </text>
                  <text
                    v-if="b.mismatch"
                    class="bar-flag-mismatch"
                    :x="b.x + b.w / 2"
                    :y="b.y - (b.fallback ? 32 : 20)"
                    text-anchor="middle"
                  >
                    ✗
                  </text>
                </g>
                <text class="bar-label" :x="b.x + b.w / 2" :y="ch.baselineY + 14" text-anchor="middle">
                  <tspan :x="b.x + b.w / 2">{{ b.cell.backend }}</tspan>
                  <tspan :x="b.x + b.w / 2" :dy="12">{{ b.accelKey }}</tspan>
                  <tspan v-if="b.accelValue" :x="b.x + b.w / 2" :dy="12">{{ b.accelValue }}</tspan>
                  <tspan v-if="b.suffix" :x="b.x + b.w / 2" :dy="12">{{ b.suffix }}</tspan>
                </text>
                <text
                  v-if="b.evidence.length"
                  class="evidence-link"
                  :x="b.x + b.w / 2"
                  :y="ch.baselineY + (b.suffix ? 74 : 62)"
                  text-anchor="middle"
                >
                  <a :href="b.evidence[0].href" target="_blank" rel="noopener">{{ T.evidence }}·{{ b.evidence.length }}</a>
                </text>
              </g>
              <text class="cluster-label" :x="cl.x + cl.w / 2" :y="ch.baselineY + (AXIS_H - 52)" text-anchor="middle">
                <title>{{ cl.model }} · {{ cl.quantLabel }}</title>
                {{ cl.modelLabel || cl.quantLabel }}
              </text>
              <text class="cluster-weight" :x="cl.x + cl.w / 2" :y="ch.baselineY + (AXIS_H - 38)" text-anchor="middle">
                <title>{{ cl.key }}</title>
                {{ cl.weightLabel }}
              </text>
              <text class="cluster-platform" :x="cl.x + cl.w / 2" :y="ch.baselineY + (AXIS_H - 24)" text-anchor="middle">
                <title>{{ cl.platformTitle }}</title>
                {{ cl.platformLabel }}
              </text>
            </g>
          </svg>
        </div>
      </section>

      <div class="legend">
        <span><i class="swatch avail-available"></i>{{ T.avail }}</span>
        <span><i class="swatch avail-partial"></i>{{ T.partial }}</span>
        <span><i class="swatch avail-unavailable"></i>{{ T.unavail }}</span>
        <span><i class="swatch hatch"></i>{{ T.e2eBadge }}</span>
        <span class="muted">⚠ {{ T.fallbackBadge }}</span>
        <span class="muted">✗ {{ T.verdictBadge }}</span>
      </div>
      <p class="src-note">{{ T.weightGroup }} —— {{ T.weightNote }}</p>

      <details v-if="fallbackNotes.length" class="fallback-notes">
        <summary>{{ T.fallbackNotes }}</summary>
        <ul>
          <li v-for="(n, i) in fallbackNotes" :key="n.cell_id + '-' + i">
            <code>{{ n.model }}</code> · {{ n.backend }} · {{ n.accel }} ·
            <strong>{{ n.availability }}</strong>
            <span v-if="n.reason"> —— {{ n.reason }}</span>
          </li>
        </ul>
      </details>
    </template>
  </div>
</template>

<style scoped>
.bench-charts {
  font-size: 14px;
}
h2 {
  margin-top: 32px;
  font-size: 20px;
  border-top: 1px solid var(--vp-c-divider);
  padding-top: 16px;
}
h3 {
  font-size: 14px;
  margin: 18px 0 6px;
  font-weight: 600;
}
.src-note {
  color: var(--vp-c-text-2);
  font-size: 13px;
  max-width: 80ch;
}
.chart-meta {
  color: var(--vp-c-text-2);
}
.muted {
  color: var(--vp-c-text-3);
  font-size: 12px;
  font-weight: 400;
}
.warn {
  color: var(--vp-c-danger-1);
  font-weight: 600;
}
.chart-scroll {
  overflow-x: auto;
  border: 1px solid var(--vp-c-divider);
  border-radius: 6px;
  padding: 6px 4px 2px;
  background: var(--vp-c-bg-soft);
}
svg {
  display: block;
}
.axis line {
  stroke: var(--vp-c-divider);
  stroke-width: 1;
}
.axis line.baseline {
  stroke: var(--vp-c-text-3);
}
.axis text {
  fill: var(--vp-c-text-3);
  font-size: 10px;
}
.cluster-sep {
  stroke: var(--vp-c-divider);
  stroke-width: 1;
  stroke-dasharray: 4 4;
}
.bar {
  stroke: var(--vp-c-bg);
  stroke-width: 1;
}
.bar.avail-available {
  fill: var(--vp-c-green-1);
}
.bar.avail-partial {
  fill: var(--vp-c-yellow-1);
}
.bar.avail-unavailable {
  fill: var(--vp-c-gray-1);
}
.bar.avail-unknown {
  fill: var(--vp-c-text-3);
}
.e2e-overlay {
  color: var(--vp-c-text-1);
  pointer-events: none;
}
.bar-value {
  fill: var(--vp-c-text-1);
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}
.bar-flag {
  fill: var(--vp-c-yellow-1);
  font-size: 11px;
}
.bar-flag-mismatch {
  fill: var(--vp-c-danger-1);
  font-size: 10px;
}
.bar-label {
  fill: var(--vp-c-text-2);
  font-size: 9.5px;
}
.cluster-label {
  fill: var(--vp-c-text-2);
  font-size: 10px;
}
.model-group-label {
  fill: var(--vp-c-text-1);
  font-size: 12px;
  font-weight: 600;
}
.model-group-rule {
  stroke: var(--vp-c-divider);
  stroke-width: 1;
}
.cluster-weight {
  fill: var(--vp-c-text-3);
  font-size: 9.5px;
  font-family: var(--vp-font-family-mono);
}
.cluster-platform {
  fill: var(--vp-c-text-2);
  font-size: 9.5px;
  font-family: var(--vp-font-family-mono);
}
.evidence-link {
  font-size: 9px;
}
.evidence-link a {
  color: var(--vp-c-brand-1);
  text-decoration: none;
}
.missing text {
  fill: var(--vp-c-text-3);
  font-size: 9px;
}
.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 16px;
  margin-top: 10px;
  font-size: 12px;
  color: var(--vp-c-text-2);
}
.legend .swatch {
  display: inline-block;
  width: 11px;
  height: 11px;
  margin-right: 5px;
  vertical-align: -1px;
  border-radius: 2px;
}
.swatch.avail-available {
  background: var(--vp-c-green-1);
}
.swatch.avail-partial {
  background: var(--vp-c-yellow-1);
}
.swatch.avail-unavailable {
  background: var(--vp-c-gray-1);
}
.swatch.hatch {
  background: repeating-linear-gradient(45deg, var(--vp-c-text-3) 0 2px, transparent 2px 5px);
}
.fallback-notes {
  margin-top: 12px;
  font-size: 13px;
}
.fallback-notes ul {
  padding-left: 20px;
}
.fallback-notes li {
  margin: 4px 0;
}
</style>



