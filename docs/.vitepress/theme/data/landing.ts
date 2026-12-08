/**
 * Home-page facts — every number the landing page shows is computed **here**,
 * at build time, out of material that is committed to this repository:
 *
 *  - the Android device benchmark snapshot
 *    (`docs/benchmarks/data/android/**` → `index.json`, `run.json`,
 *    `cells.jsonl`),
 *  - the capability matrix in `docs/concepts/capabilities.md`,
 *  - the model catalog in `src/models/supported.rs`,
 *  - the HTTP route table in `src/server/mod.rs`,
 *  - the platform default model in `src/capabilities/catalog.rs`.
 *
 * There is no hand-written measurement in this file: change a source and the
 * landing page changes with it. A value that cannot be read is reported as
 * "not measured" with its reason — never estimated, never filled in.
 */

import indexJson from '../../../benchmarks/data/android/index.json'
import capsEnRaw from '../../../concepts/capabilities.md?raw'
import capsZhRaw from '../../../zh/concepts/capabilities.md?raw'
import supportedSrc from '../../../../src/models/supported.rs?raw'
import serverSrc from '../../../../src/server/mod.rs?raw'
import catalogSrc from '../../../../src/capabilities/catalog.rs?raw'

const cellFiles = import.meta.glob(
  '../../../benchmarks/data/android/*/cells.jsonl',
  { query: '?raw', import: 'default', eager: true },
) as Record<string, string>

const runFiles = import.meta.glob(
  '../../../benchmarks/data/android/*/run.json',
  { eager: true, import: 'default' },
) as Record<string, any>

// ---------------------------------------------------------------------------
// Parsing helpers
// ---------------------------------------------------------------------------

function splitTableRow(line: string): string[] {
  return line
    .trim()
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split('|')
    .map((c) => c.trim())
}

function isSeparatorRow(cells: string[]): boolean {
  return cells.length > 0 && cells.every((c) => /^:?-{2,}:?$/.test(c))
}

/** Strip the markdown emphasis the docs use inside table cells. */
export function plain(cell: string | null | undefined): string {
  if (cell === null || cell === undefined) return ''
  return String(cell).replace(/\*\*/g, '').replace(/`/g, '')
}

export interface Matrix {
  header: string[]
  rows: string[][]
}

/** Read the capability matrix table out of a docs markdown file. */
export function parseCapabilityMatrix(md: string, headerKey: string): Matrix {
  const lines = md.split(/\r?\n/)
  let head = -1
  for (let i = 0; i < lines.length; i++) {
    const t = lines[i].trim()
    if (!t.startsWith('|')) continue
    const cells = splitTableRow(t)
    if (cells[0] === headerKey) {
      head = i
      break
    }
  }
  if (head < 0) return { header: [], rows: [] }
  const header = splitTableRow(lines[head])
  const rows: string[][] = []
  for (let i = head + 1; i < lines.length; i++) {
    const t = lines[i].trim()
    if (!t.startsWith('|')) break
    const cells = splitTableRow(t)
    if (isSeparatorRow(cells)) continue
    rows.push(cells)
  }
  return { header, rows }
}

export interface RouteInfo {
  path: string
  methods: string[]
}

/**
 * Read the registered HTTP routes out of the router builder.
 *
 * The scan is deliberately confined to `routes()` in `src/server/mod.rs`:
 * the test-only routers elsewhere in the tree are not part of the server.
 */
export function parseRoutes(src: string): RouteInfo[] {
  const start = src.indexOf('pub fn routes()')
  const end = src.indexOf('pub fn create_router')
  const body = start >= 0 ? src.slice(start, end > start ? end : undefined) : src
  const out: RouteInfo[] = []
  const re = /\.route\(/g
  let m: RegExpExecArray | null
  while ((m = re.exec(body))) {
    // Walk the argument list by paren depth so one route never swallows the
    // next one's method.
    let i = m.index + m[0].length
    let depth = 1
    let args = ''
    while (i < body.length && depth > 0) {
      const ch = body[i]
      if (ch === '(') depth++
      else if (ch === ')') depth--
      if (depth > 0) args += ch
      i++
    }
    const pathMatch = /^\s*"([^"]+)"/.exec(args)
    if (!pathMatch) continue
    const methods: string[] = []
    const methodRe = /\b(get|post|put|patch|delete)\(/g
    let mm: RegExpExecArray | null
    while ((mm = methodRe.exec(args))) {
      if (!methods.includes(mm[1])) methods.push(mm[1])
    }
    out.push({ path: pathMatch[1], methods })
  }
  return out
}

export interface ModelInfo {
  variant: string
  id: string
  kind: string
  backend: string
}

export interface CatalogFacts {
  variants: number
  models: ModelInfo[]
  sources: string[]
  defaultModelId: string | null
}

/** Read the default model catalog out of `src/models/supported.rs`. */
export function parseCatalog(src: string, catalogSrcText: string): CatalogFacts {
  const models: ModelInfo[] = []
  const re =
    /Self::(\w+)\s*=>\s*SupportedModelInfo\s*\{\s*id:\s*"([^"]+)",\s*engine:\s*EngineType::(\w+),\s*engine_impl:\s*"([^"]+)"/g
  let m: RegExpExecArray | null
  while ((m = re.exec(src))) {
    models.push({ variant: m[1], id: m[2], kind: m[3], backend: m[4] })
  }

  let variants = 0
  const enumStart = src.indexOf('pub enum SupportedModel {')
  if (enumStart >= 0) {
    const body = src.slice(enumStart)
    const end = body.indexOf('\n}')
    const inner = end > 0 ? body.slice(0, end) : body
    const vre = /^\s{4}([A-Z][A-Za-z0-9_]*),\s*$/gm
    let vm: RegExpExecArray | null
    while ((vm = vre.exec(inner))) variants++
  }

  const sources: string[] = []
  const sm = /SOURCE_PRIORITY[^=]*=\s*&\[([^\]]*)\]/.exec(src)
  if (sm) {
    for (const part of sm[1].split(',')) {
      const v = part.trim().replace(/^"|"$/g, '')
      if (v) sources.push(v)
    }
  }

  const dm = /DEFAULT_MODEL_ID[^=\n]*=\s*"([^"]+)"/.exec(catalogSrcText)
  const defaultModelId = dm ? dm[1] : null

  return { variants, models, sources, defaultModelId }
}

// ---------------------------------------------------------------------------
// Benchmark snapshot
// ---------------------------------------------------------------------------

export interface Cell {
  runId: string
  cellId: string
  model: string
  capability: string
  backend: string
  backendFamily: string
  accel: string
  quantization: string
  dtype: string
  availability: string
  reason: string | null
  verdict: string | null
  verdictDetail: string | null
  ttftMs: number | null
  tokensPerS: number | null
  tokensWindow: string | null
  rssBytes: number | null
  peakRssBytes: number | null
  vramBytes: number | null
  vramMeasured: boolean
  vramReason: string | null
  powerWatts: number | null
  powerMeasured: boolean
  powerReason: string | null
  cpuBusy: number | null
  gpuBusy: number | null
  weightId: string | null
  unmeasured: string[]
  notes: string[]
}

export interface Run {
  runId: string
  dir: string
  schemaVersion: string
  startedAt: string
  finishedAt: string
  generatedAt: string
  device: Record<string, any>
  counts: Record<string, number>
  matrix: Record<string, any>
  generation: Record<string, any>
  cells: Cell[]
}

export interface UnmeasuredItem {
  text: string
  cells: number
}

function dirOf(path: string): string | null {
  const m = path.match(/android\/([^/]+)\/[^/]+$/)
  return m ? m[1] : null
}

function num(v: unknown): number | null {
  if (v === null || v === undefined) return null
  const n = Number(v)
  return Number.isFinite(n) ? n : null
}

function str(v: unknown): string | null {
  if (v === null || v === undefined || v === '') return null
  return String(v)
}

function normalizeCell(raw: any, runId: string): Cell {
  const m = raw && raw.measurement ? raw.measurement : {}
  return {
    runId: raw.run_id || runId,
    cellId: raw.cell_id || '',
    model: raw.model || '',
    capability: raw.capability || '',
    backend: raw.backend || '',
    backendFamily: raw.backend_family || '',
    accel: raw.accel || '',
    quantization: raw.quantization || '',
    dtype: raw.dtype || '',
    availability: raw.availability || '',
    reason: str(raw.reason),
    verdict: raw.correctness ? str(raw.correctness.verdict) : null,
    verdictDetail: raw.correctness ? str(raw.correctness.detail) : null,
    ttftMs: num(m.ttft_ms_median),
    tokensPerS: num(m.tokens_per_s_median),
    tokensWindow: str(m.tokens_per_s_window),
    rssBytes: num(m.rss_bytes),
    peakRssBytes: num(m.peak_rss_bytes),
    vramBytes: num(m.vram_bytes),
    vramMeasured: m.vram_measured === true,
    vramReason: str(m.vram_reason),
    powerWatts: num(m.power_watts),
    powerMeasured: m.power_measured === true,
    powerReason: str(m.power_reason),
    cpuBusy: num(m.cpu_busy_percent),
    gpuBusy: num(m.gpu_busy_percent),
    weightId: str(raw.weight_id),
    unmeasured: Array.isArray(m.unmeasured) ? m.unmeasured.map(String) : [],
    notes: Array.isArray(raw.notes) ? raw.notes.map(String) : [],
  }
}

export interface BenchFacts {
  runs: Run[]
  cells: Cell[]
  availability: { available: number; partial: number; unavailable: number }
  verdict: { pass: number; other: number }
  unmeasured: UnmeasuredItem[]
  latestRun: Run | null
  matrix: Record<string, any>
}

export function parseBench(): BenchFacts {
  const index = (indexJson && (indexJson as any).runs) || []
  const cellsByDir: Record<string, any[]> = {}
  for (const [path, raw] of Object.entries(cellFiles)) {
    const dir = dirOf(path)
    if (!dir) continue
    cellsByDir[dir] = String(raw)
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean)
      .map((l) => JSON.parse(l))
  }
  const runByDir: Record<string, any> = {}
  for (const [path, obj] of Object.entries(runFiles)) {
    const dir = dirOf(path)
    if (!dir) continue
    runByDir[dir] = obj
  }

  const runs: Run[] = index.map((entry: any) => {
    const manifest = runByDir[entry.dir] || {}
    const rawCells = cellsByDir[entry.dir] || []
    return {
      runId: entry.run_id || entry.dir,
      dir: entry.dir,
      schemaVersion: manifest.schema_version || entry.schema_version || '',
      startedAt: manifest.started_at || entry.started_at || '',
      finishedAt: manifest.finished_at || entry.finished_at || '',
      generatedAt: manifest.generated_at || entry.generated_at || '',
      device: manifest.device || entry.device || {},
      counts: manifest.counts || entry.counts || {},
      matrix: manifest.matrix || {},
      generation: manifest.generation || {},
      cells: rawCells.map((c) => normalizeCell(c, entry.run_id || entry.dir)),
    }
  })

  const cells = runs.reduce((acc: Cell[], r) => acc.concat(r.cells), [])
  const availability = { available: 0, partial: 0, unavailable: 0 }
  for (const c of cells) {
    if (c.availability === 'available') availability.available++
    else if (c.availability === 'partial') availability.partial++
    else availability.unavailable++
  }
  const verdict = { pass: 0, other: 0 }
  for (const c of cells) {
    if (c.verdict === 'pass') verdict.pass++
    else verdict.other++
  }

  const unmeasuredMap = new Map<string, number>()
  for (const c of cells) {
    for (const u of c.unmeasured) {
      const key = plain(u)
      if (!key) continue
      unmeasuredMap.set(key, (unmeasuredMap.get(key) || 0) + 1)
    }
  }
  const unmeasured: UnmeasuredItem[] = Array.from(unmeasuredMap.entries())
    .map(([text, n]) => ({ text, cells: n }))
    .sort((a, b) => b.cells - a.cells || a.text.localeCompare(b.text))

  const latestRun = runs.length ? runs[runs.length - 1] : null

  return {
    runs,
    cells,
    availability,
    verdict,
    unmeasured,
    latestRun,
    matrix: latestRun ? latestRun.matrix : {},
  }
}

// ---------------------------------------------------------------------------
// The assembled facts
// ---------------------------------------------------------------------------

export interface EngineGroup {
  key: string
  count: number
  ids: string[]
  kinds: string[]
}

export interface LandingFacts {
  matrix: Matrix
  catalog: CatalogFacts
  routes: RouteInfo[]
  bench: BenchFacts
  backends: EngineGroup[]
  kinds: EngineGroup[]
}

function groupBy(items: ModelInfo[], keyOf: (m: ModelInfo) => string): EngineGroup[] {
  const map = new Map<string, ModelInfo[]>()
  for (const m of items) {
    const k = keyOf(m)
    if (!map.has(k)) map.set(k, [])
    map.get(k)!.push(m)
  }
  const out: EngineGroup[] = []
  for (const [key, list] of map.entries()) {
    out.push({
      key,
      count: list.length,
      ids: list.map((m) => m.id).sort(),
      kinds: Array.from(new Set(list.map((m) => m.kind))).sort(),
    })
  }
  return out.sort((a, b) => b.count - a.count || a.key.localeCompare(b.key))
}

export function buildFacts(): LandingFacts {
  const matrix = parseCapabilityMatrix(capsEnRaw, 'Capability')
  const matrixZh = parseCapabilityMatrix(capsZhRaw, '能力面')
  const catalog = parseCatalog(supportedSrc, catalogSrc)
  const routes = parseRoutes(serverSrc)
  const bench = parseBench()
  return {
    matrix: { header: matrix.header, rows: matrix.rows.length ? matrix.rows : matrixZh.rows },
    catalog,
    routes,
    bench,
    backends: groupBy(catalog.models, (m) => m.backend),
    kinds: groupBy(catalog.models, (m) => m.kind),
  }
}
