<script setup>
/**
 * Landing-page data blocks.
 *
 * Everything rendered here is **computed at build time** from committed
 * structured data (the Android benchmark snapshot) and from the repository
 * source (the capability matrix, the model catalog, the route table).
 * The component never contains a literal measurement — see
 * `../data/landing.ts` for the sources and `../styles/landing.css` for
 * the styling.
 *
 * `locale` switches the wording only; both locales render the same facts.
 */
import { buildFacts, plain } from '../data/landing'

const props = defineProps({
  locale: { type: String, default: 'en' },
})

const ZH = props.locale === 'zh'

const facts = buildFacts()

const T = ZH
  ? {
      glance: '一眼看全',
      glanceNote:
        '下面每一个数字都在构建期从仓库里现算 —— 能力面矩阵来自 docs/concepts/capabilities.md，模型目录来自 src/models/supported.rs，路由表来自 src/server/mod.rs，真机读数来自 docs/benchmarks/data/ 下的提交快照。页面上没有手写的数字。',
      surfaces: '能力面（矩阵行数）',
      models: '默认目录里的模型条目',
      backends: '后端实现（engine_impl）',
      routes: '已注册的 HTTP 路由',
      runs: '真机基准快照（次）',
      cells: '快照里的实测格',
      latest: '最新一次快照',
      defaultModel: '平台默认模型',
      matrix: '能力面矩阵',
      matrixNote:
        '这张表直接渲染 docs/concepts/capabilities.md 里那张矩阵 —— 首页与文档共用同一份原文，因此不会漂移。矩阵之外还有每个能力面的细节说明。',
      matrixLink: '看每个能力面的细节',
      engines: '引擎与模型覆盖',
      enginesNote:
        '模型条目与后端归属读自 src/models/supported.rs 的 SupportedModelInfo 块；下表按后端和按能力种类各汇总一次。',
      byBackend: '按后端',
      byKind: '按能力种类',
      backend: '后端',
      kind: '能力种类',
      modelsCol: '模型条目',
      kindsCol: '覆盖的能力种类',
      idsCol: '模型 id',
      sources: '模型下载源（SOURCE_PRIORITY 顺序）',
      http: 'HTTP 面',
      httpNote:
        '路由表读自 src/server/mod.rs 的 routes()，方法名与路径都按源码原样列出。完整语义见 API 参考。',
      httpLink: '看完整 API 参考',
      bench: '真机读数',
      benchNote:
        '读数来自提交进仓的快照副本（run.json ＋ cells.jsonl），构建期渲染，不依赖任何外部仓库。最新的那次快照带原始证据面（evidence），每一格都能回溯到原始文件与 sha256。',
      benchLink: '打开可筛选的完整基准表',
      runsTable: '各次快照',
      run: '快照',
      startedAt: '开始时间（UTC）',
      device: '设备',
      schema: 'schema',
      runCells: '格数',
      avail: '可用',
      partial: '部分',
      unavail: '不可用',
      allCells: '全部实测格',
      model: '模型',
      backendCol: '后端',
      accel: '加速档',
      quant: '量化档',
      availability: '可用性',
      correctness: '正确性',
      ttft: 'TTFT',
      tps: 'tok/s',
      peak: '峰值内存',
      vram: '显存',
      power: '功耗',
      gpu: 'GPU 忙',
      notMeasured: '未测到的项，以及原因',
      notMeasuredNote:
        '下面每一条都是快照里原样记着的「未测到 ＋ 原因」，没有省略。括号里的格数是受影响的实测格数量。',
      cellsAffected: '格',
      notes: '这一次的格注记（原文）',
      noReading: '该格没有读数',
      unavailable: '该格不可用',
      notMeasuredShort: '未测到',
      windowEndToEnd: '（整段窗口）',
      windowEndToEndEn: ' (end-to-end)',
      compareNote:
        '哪一档更快取决于设备与负载，首页不替你下结论：上表只陈述快照里已有的读数，逐格筛选与对比请到',
      compareLink: '基准页的筛选表',
      kindNames: {
        Llm: 'LLM',
        Tts: 'TTS',
        Asr: 'ASR',
        Vad: 'VAD',
        Rerank: 'Rerank',
        Embedding: 'Embedding',
        Vision: 'Vision',
        Decision: 'Decision',
        Ocr: 'OCR',
        ImageGen: '文生图',
      },
    }
  : {
      glance: 'At a glance',
      glanceNote:
        'Every number below is computed at build time out of this repository — the capability matrix from docs/concepts/capabilities.md, the model catalog from src/models/supported.rs, the route table from src/server/mod.rs, the device readings from the committed snapshot under docs/benchmarks/data/. No number on this page is written by hand.',
      surfaces: 'Capability surfaces (matrix rows)',
      models: 'Model entries in the default catalog',
      backends: 'Backend implementations (engine_impl)',
      routes: 'Registered HTTP routes',
      runs: 'Device benchmark snapshots',
      cells: 'Measured cells in the snapshot',
      latest: 'Latest snapshot',
      defaultModel: 'Platform default model',
      matrix: 'Capability matrix',
      matrixNote:
        'This table renders the matrix straight out of docs/concepts/capabilities.md — the home page and the docs page read the same source text, so they cannot drift apart. The prose below the matrix covers each surface in detail.',
      matrixLink: 'Read each surface in detail',
      engines: 'Engine and model coverage',
      enginesNote:
        'Model entries and their backend come from the SupportedModelInfo blocks in src/models/supported.rs; the tables below group them by backend and by capability kind.',
      byBackend: 'By backend',
      byKind: 'By capability kind',
      backend: 'backend',
      kind: 'capability kind',
      modelsCol: 'entries',
      kindsCol: 'kinds covered',
      idsCol: 'model ids',
      sources: 'Model download sources (SOURCE_PRIORITY order)',
      http: 'HTTP surface',
      httpNote:
        'The route table is read from routes() in src/server/mod.rs — method and path are listed exactly as the source has them. Full semantics live in the API reference.',
      httpLink: 'Open the full API reference',
      bench: 'Device readings',
      benchNote:
        'These readings come from the committed snapshot copy (run.json + cells.jsonl) and are rendered at build time — no external repository has to be present. The newest snapshot carries the raw evidence plane (evidence), so every cell can be traced back to its original file and sha256.',
      benchLink: 'Open the filterable full benchmark table',
      runsTable: 'Snapshots',
      run: 'snapshot',
      startedAt: 'started (UTC)',
      device: 'device',
      schema: 'schema',
      runCells: 'cells',
      avail: 'available',
      partial: 'partial',
      unavail: 'unavailable',
      allCells: 'Every measured cell',
      model: 'model',
      backendCol: 'backend',
      accel: 'accel',
      quant: 'quant',
      availability: 'availability',
      correctness: 'correctness',
      ttft: 'TTFT',
      tps: 'tok/s',
      peak: 'peak RSS',
      vram: 'VRAM',
      power: 'power',
      gpu: 'GPU busy',
      notMeasured: 'What was not measured, and why',
      notMeasuredNote:
        'Every entry below is a "not measured + reason" line recorded verbatim in the snapshot; nothing is dropped. The cell count in brackets is how many measured cells it applies to.',
      cellsAffected: 'cells',
      notes: 'Cell notes from this run (verbatim)',
      noReading: 'this cell carries no reading',
      unavailable: 'this cell is unavailable',
      notMeasuredShort: 'not measured',
      windowEndToEnd: '（整段窗口）',
      windowEndToEndEn: ' (end-to-end)',
      compareNote:
        'Which tier is faster depends on the device and the workload, so this page does not pick a winner: the table above only states the readings the snapshot contains. For per-cell filtering and comparison, use the',
      compareLink: 'filter table on the benchmarks page',
      kindNames: {
        Llm: 'LLM',
        Tts: 'TTS',
        Asr: 'ASR',
        Vad: 'VAD',
        Rerank: 'Rerank',
        Embedding: 'Embedding',
        Vision: 'Vision',
        Decision: 'Decision',
        Ocr: 'OCR',
        ImageGen: 'image generation',
      },
    }

// ---- 数值格式化（取不到就写「未测到 ＋ 原因」，不空白、不估算） -----------
function paren(text) {
  return ZH ? '（' + text + '）' : ' (' + text + ')'
}

function notMeasured(reason) {
  return T.notMeasuredShort + (reason ? paren(reason) : '')
}

function fmtNum(v, digits) {
  if (v === null || v === undefined) return null
  return Number(v).toFixed(digits === undefined ? 2 : digits)
}

function fmtBytes(v) {
  if (v === null || v === undefined) return null
  const mb = v / (1024 * 1024)
  return v.toLocaleString('en-US') + ' B' + paren(mb.toFixed(1) + ' MB')
}

function ttft(c) {
  const v = fmtNum(c.ttftMs, 0)
  return v === null ? notMeasured(c.reason ? T.unavailable + ': ' + c.reason : T.noReading) : v + ' ms'
}

function tps(c) {
  if (c.tokensPerS === null) {
    return notMeasured(c.reason ? T.unavailable + ': ' + c.reason : T.noReading)
  }
  const v = fmtNum(c.tokensPerS, 3)
  const window = c.tokensWindow === 'end-to-end' ? (ZH ? T.windowEndToEnd : T.windowEndToEndEn) : ''
  return v + ' tok/s' + window
}

function peakRss(c) {
  const v = fmtBytes(c.peakRssBytes)
  return v === null ? notMeasured(c.reason ? T.unavailable + ': ' + c.reason : T.noReading) : v
}

function vram(c) {
  if (!c.vramMeasured) return notMeasured(c.vramReason)
  const v = fmtBytes(c.vramBytes)
  return v === null ? notMeasured(T.noReading) : v
}

function power(c) {
  if (!c.powerMeasured || c.powerWatts === null) return notMeasured(c.powerReason)
  return fmtNum(c.powerWatts, 2) + ' W'
}

function gpuBusy(c) {
  const v = fmtNum(c.gpuBusy, 1)
  return v === null ? notMeasured(T.noReading) : v + ' %'
}

function availability(c) {
  return c.reason ? c.availability + paren(plain(c.reason)) : c.availability
}

function verdict(c) {
  if (!c.verdict) return notMeasured(c.reason ? T.unavailable + ': ' + c.reason : T.noReading)
  return c.verdictDetail ? c.verdict + paren(plain(c.verdictDetail)) : c.verdict
}

function kindLabel(kind) {
  const names = T.kindNames
  return names[kind] ? names[kind] : kind
}

/** 一次 run 里出现过的 platform 取值（由数据现算）。 */
function platformOf(run) {
  const seen = []
  for (const c of run.cells) {
    if (c.platform && !seen.includes(c.platform)) seen.push(c.platform)
  }
  return seen.length ? seen.join(' · ') : '—'
}

/** 设备行：**只印数据里真有的字段** ⇒ ⇒ 空串字段直接不出现
 *  （Windows 那份 device.android 是空串 ⇒ ⇒ 印出来就是假的「Android 」）。 */
function deviceLine(device) {
  if (!device || !device.model) return ''
  const parts = [device.model]
  if (device.codename) parts.push(device.codename)
  if (device.soc) parts.push(device.soc)
  if (device.android) parts.push('Android ' + device.android)
  if (device.abi) parts.push(device.abi)
  return parts.join(' · ')
}

// ---- 组装 ---------------------------------------------------------------
const stats = [
  { key: 'surfaces', value: facts.matrix.rows.length, label: T.surfaces, source: 'docs/concepts/capabilities.md' },
  { key: 'models', value: facts.catalog.models.length, label: T.models, source: 'src/models/supported.rs' },
  { key: 'backends', value: facts.backends.length, label: T.backends, source: 'src/models/supported.rs' },
  { key: 'routes', value: facts.routes.length, label: T.routes, source: 'src/server/mod.rs' },
  // ⚠️ 出处标注**按平台目录写**（不是写死 android）⇒ ⇒ 快照进了新平台，
  //    首页这行出处不会指着旧目录说「数字来自这里」⇒ ⇒ 那是「假出处」。
  { key: 'runs', value: facts.bench.runs.length, label: T.runs, source: 'docs/benchmarks/data/*/index.json' },
  { key: 'cells', value: facts.bench.cells.length, label: T.cells, source: 'docs/benchmarks/data/*/*/cells.jsonl' },
  {
    key: 'latest',
    value: facts.bench.latestRun ? facts.bench.latestRun.runId : T.notMeasuredShort,
    label: T.latest,
    source: 'docs/benchmarks/data/*/index.json',
  },
  {
    key: 'default',
    value: facts.catalog.defaultModelId || T.notMeasuredShort,
    label: T.defaultModel,
    source: 'src/capabilities/catalog.rs',
  },
]

const benchLink = ZH ? '/zh/benchmarks/android' : '/benchmarks/android'
const matrixLink = ZH ? '/zh/concepts/capabilities' : '/concepts/capabilities'
const apiLink = ZH ? '/zh/reference/api' : '/reference/api'

// 最新一次快照里的格注记（原文，逐条列出，不改写）
const latestNotes = facts.bench.latestRun
  ? facts.bench.latestRun.cells.reduce((acc, c) => acc.concat(c.notes), [])
  : []
</script>

<template>
  <div class="landing">
    <!-- ===== 一眼看全 ===== -->
    <section class="landing-section">
      <h2 :id="ZH ? '一眼看全' : 'at-a-glance'">{{ T.glance }}</h2>
      <p class="landing-note">{{ T.glanceNote }}</p>
      <ul class="stat-grid" role="list">
        <li v-for="s in stats" :key="s.key" class="stat">
          <span class="stat-value" :class="{ 'stat-value-text': typeof s.value === 'string' }">{{ s.value }}</span>
          <span class="stat-label">{{ s.label }}</span>
          <code class="stat-source">{{ s.source }}</code>
        </li>
      </ul>
    </section>

    <!-- ===== 能力面矩阵 ===== -->
    <section class="landing-section">
      <h2 :id="ZH ? '能力面矩阵' : 'capability-matrix'">{{ T.matrix }}</h2>
      <p class="landing-note">{{ T.matrixNote }}</p>
      <div class="landing-scroll">
        <table class="landing-table">
          <thead>
            <tr>
              <th v-for="h in facts.matrix.header" :key="h" scope="col">{{ plain(h) }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(row, i) in facts.matrix.rows" :key="'row' + i">
              <td v-for="(cell, j) in row" :key="'c' + i + '-' + j">{{ plain(cell) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p class="landing-more"><a :href="matrixLink">{{ T.matrixLink }} →</a></p>
    </section>

    <!-- ===== 引擎与模型 ===== -->
    <section class="landing-section">
      <h2 :id="ZH ? '引擎与模型覆盖' : 'engines-and-models'">{{ T.engines }}</h2>
      <p class="landing-note">{{ T.enginesNote }}</p>

      <h3>{{ T.byBackend }}</h3>
      <div class="landing-scroll">
        <table class="landing-table">
          <thead>
            <tr>
              <th scope="col">{{ T.backend }}</th>
              <th scope="col">{{ T.modelsCol }}</th>
              <th scope="col">{{ T.kindsCol }}</th>
              <th scope="col">{{ T.idsCol }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="g in facts.backends" :key="'b' + g.key">
              <td><code>{{ g.key }}</code></td>
              <td class="num">{{ g.count }}</td>
              <td>{{ g.kinds.map(kindLabel).join(' · ') }}</td>
              <td class="ids">{{ g.ids.join(', ') }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <h3>{{ T.byKind }}</h3>
      <div class="landing-scroll">
        <table class="landing-table">
          <thead>
            <tr>
              <th scope="col">{{ T.kind }}</th>
              <th scope="col">{{ T.modelsCol }}</th>
              <th scope="col">{{ T.idsCol }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="g in facts.kinds" :key="'k' + g.key">
              <td>{{ kindLabel(g.key) }}</td>
              <td class="num">{{ g.count }}</td>
              <td class="ids">{{ g.ids.join(', ') }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <p class="landing-note">
        {{ T.sources }}：
        <code v-for="(s, i) in facts.catalog.sources" :key="s">{{ i ? ' → ' : '' }}{{ s }}</code>
      </p>
    </section>

    <!-- ===== HTTP 面 ===== -->
    <section class="landing-section">
      <h2 :id="ZH ? 'http-面' : 'http-surface'">{{ T.http }}</h2>
      <p class="landing-note">{{ T.httpNote }}</p>
      <ul class="route-grid" role="list">
        <li v-for="r in facts.routes" :key="r.path" class="route">
          <span v-for="m in r.methods" :key="m" class="method" :class="'method-' + m">{{ m.toUpperCase() }}</span>
          <code>{{ r.path }}</code>
        </li>
      </ul>
      <p class="landing-more"><a :href="apiLink">{{ T.httpLink }} →</a></p>
    </section>

    <!-- ===== 真机读数 ===== -->
    <section class="landing-section">
      <h2 :id="ZH ? '真机读数' : 'device-readings'">{{ T.bench }}</h2>
      <p class="landing-note">{{ T.benchNote }}</p>

      <h3>{{ T.runsTable }}</h3>
      <div class="landing-scroll">
        <table class="landing-table">
          <thead>
            <tr>
              <th scope="col">{{ T.run }}</th>
              <th scope="col">platform</th>
              <th scope="col">{{ T.startedAt }}</th>
              <th scope="col">{{ T.device }}</th>
              <th scope="col">{{ T.schema }}</th>
              <th scope="col">{{ T.runCells }}</th>
              <th scope="col">{{ T.avail }}</th>
              <th scope="col">{{ T.partial }}</th>
              <th scope="col">{{ T.unavail }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="r in facts.bench.runs" :key="r.runId">
              <td><code>{{ r.runId }}</code></td>
              <td>{{ platformOf(r) }}</td>
              <td class="num">
                {{ r.startedAt || (ZH ? '未记录' : 'not recorded') }}
              </td>
              <td>{{ deviceLine(r.device) }}</td>
              <td><code>{{ r.schemaVersion }}</code></td>
              <td class="num">{{ r.cells.length }}</td>
              <td class="num">{{ r.counts.available !== undefined ? r.counts.available : '—' }}</td>
              <td class="num">{{ r.counts.partial !== undefined ? r.counts.partial : '—' }}</td>
              <td class="num">{{ r.counts.unavailable !== undefined ? r.counts.unavailable : '—' }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <h3>{{ T.allCells }}</h3>
      <div class="landing-scroll">
        <table class="landing-table landing-table-dense">
          <thead>
            <tr>
              <th scope="col">{{ T.run }}</th>
              <th scope="col">platform</th>
              <th scope="col">{{ T.model }}</th>
              <th scope="col">{{ T.backendCol }}</th>
              <th scope="col">{{ T.accel }}</th>
              <th scope="col">{{ T.quant }}</th>
              <th scope="col">{{ T.availability }}</th>
              <th scope="col">{{ T.correctness }}</th>
              <th scope="col">{{ T.ttft }}</th>
              <th scope="col">{{ T.tps }}</th>
              <th scope="col">{{ T.peak }}</th>
              <th scope="col">{{ T.vram }}</th>
              <th scope="col">{{ T.power }}</th>
              <th scope="col">{{ T.gpu }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="c in facts.bench.cells" :key="c.cellId">
              <td><code class="wrap">{{ c.runId }}</code></td>
              <td>{{ c.platform }}</td>
              <td>{{ c.model }}</td>
              <td>{{ c.backend }}</td>
              <td>{{ c.accel }}</td>
              <td>{{ c.quantization }}</td>
              <td :class="c.availability === 'available' ? 'cell-ok' : 'cell-warn'">{{ availability(c) }}</td>
              <td :class="c.verdict === 'pass' ? 'cell-ok' : 'cell-warn'">{{ verdict(c) }}</td>
              <td class="num">{{ ttft(c) }}</td>
              <td class="num">{{ tps(c) }}</td>
              <td class="num">{{ peakRss(c) }}</td>
              <td class="num">{{ vram(c) }}</td>
              <td class="num">{{ power(c) }}</td>
              <td class="num">{{ gpuBusy(c) }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <p class="landing-note">
        {{ T.compareNote }} <a :href="benchLink">{{ T.compareLink }} →</a>
      </p>

      <details v-if="latestNotes.length" class="landing-notes">
        <summary>{{ T.notes }}</summary>
        <ul>
          <li v-for="(n, i) in latestNotes" :key="'n' + i">{{ plain(n) }}</li>
        </ul>
      </details>
    </section>

    <!-- ===== 未测到 ===== -->
    <section class="landing-section">
      <h2 :id="ZH ? '未测到' : 'not-measured'">{{ T.notMeasured }}</h2>
      <p class="landing-note">{{ T.notMeasuredNote }}</p>
      <ul class="unmeasured-list">
        <li v-for="u in facts.bench.unmeasured" :key="u.text">
          {{ u.text }}
          <span class="unmeasured-count">[{{ u.cells }} {{ T.cellsAffected }}]</span>
        </li>
      </ul>
    </section>
  </div>
</template>
