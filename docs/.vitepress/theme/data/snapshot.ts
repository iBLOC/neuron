/**
 * 基准快照的**唯一装载点** —— 页面与图表都从这里取数。
 *
 * ## 唯一事实源
 * 提交进本仓的快照副本：`docs/benchmarks/data/<平台目录>/<run_id>/` 下的
 * `run.json` ＋ `cells.jsonl`，以及每个平台目录下的 `index.json`。
 * 组件在**构建期**读它们（?raw ⇒ 纯文本）⇒ ⇒ 文档构建**不依赖 shadow 仓在场**。
 *
 * ## 平台不再分页
 * 装载按**目录**发现：每个平台目录下的 index.json、以及每个 run 目录下的
 * run.json 与 cells.jsonl 全部收进来 ⇒ ⇒ 哪个平台的数据落在哪个目录都能被读到，
 * 页面不需要为新平台改代码，也**不预设**任何平台目录名。
 * 平台本身是**格里的一个字段**（`platform` / `channel`），是表里的筛选维度，
 * 不是页面的分页依据。
 */
const indexFiles = import.meta.glob('../../../benchmarks/data/*/index.json', {
  eager: true,
  import: 'default',
}) as Record<string, any>

const runFiles = import.meta.glob('../../../benchmarks/data/*/*/run.json', {
  eager: true,
  import: 'default',
}) as Record<string, any>

const cellFiles = import.meta.glob('../../../benchmarks/data/*/*/cells.jsonl', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>

export interface SnapshotCell {
  run_id?: string
  platform?: string
  channel?: string
  model?: string
  backend?: string
  accel?: string
  quantization?: string
  dtype?: string
  availability?: string
  reason?: string | null
  correctness?: { verdict?: string; detail?: string } | null
  measurement?: Record<string, any> | null
  [key: string]: any
}

export interface SnapshotRun {
  /** 快照目录名（run 目录） */
  dir: string
  /** 快照平台目录名（data/<platform_dir>/<dir>/） */
  platform_dir: string
  /** run_id：优先取 run.json，其次 index.json，最后退回目录名 */
  run_id: string
  /** 合并后的键：<platform_dir>/<dir> */
  key: string
  manifest: any
  cells: SnapshotCell[]
  index_entry: any
  started_at: string
  schema_version: string
  /** 这一格里出现过的 platform 取值（由数据现算） */
  platforms: string[]
  /** 这一格里出现过的 channel 取值（由数据现算） */
  channels: string[]
}

const PLATFORM_RE = /benchmarks\/data\/([^/]+)\/([^/]+)\//
const INDEX_RE = /benchmarks\/data\/([^/]+)\/index\.json/

function parseCells(raw: string, platformDir: string, runDir: string): SnapshotCell[] {
  return String(raw)
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => JSON.parse(l) as SnapshotCell)
    .map((c) => {
      // 快照自己的 run_id 为准；缺失时退回目录名（目录名就是 run_id）。
      if (!c.run_id) c.run_id = runDir
      // 装载期打标：这两个字段不是 schema 的字段，只用来把格挂回它的快照目录。
      c.__platform_dir = platformDir
      c.__run_dir = runDir
      return c
    })
}

export function loadSnapshot(): SnapshotRun[] {
  const manifests: Record<string, any> = {}
  for (const [path, obj] of Object.entries(runFiles)) {
    const m = PLATFORM_RE.exec(path)
    if (!m) continue
    manifests[m[1] + '/' + m[2]] = obj
  }

  const cellsByKey: Record<string, SnapshotCell[]> = {}
  for (const [path, raw] of Object.entries(cellFiles)) {
    const m = PLATFORM_RE.exec(path)
    if (!m) continue
    cellsByKey[m[1] + '/' + m[2]] = parseCells(raw, m[1], m[2])
  }

  const indexByKey: Record<string, any> = {}
  for (const [path, obj] of Object.entries(indexFiles)) {
    const m = INDEX_RE.exec(path)
    if (!m || !obj || !Array.isArray(obj.runs)) continue
    for (const entry of obj.runs) {
      if (!entry || !entry.dir) continue
      indexByKey[m[1] + '/' + entry.dir] = entry
    }
  }

  const keys = new Set<string>([
    ...Object.keys(cellsByKey),
    ...Object.keys(manifests),
    ...Object.keys(indexByKey),
  ])

  const runs: SnapshotRun[] = []
  for (const key of keys) {
    const slash = key.indexOf('/')
    const platform_dir = key.slice(0, slash)
    const dir = key.slice(slash + 1)
    const manifest = manifests[key] || null
    const cells = cellsByKey[key] || []
    const entry = indexByKey[key] || null
    const platforms: string[] = []
    const channels: string[] = []
    for (const c of cells) {
      if (c.platform && !platforms.includes(String(c.platform))) platforms.push(String(c.platform))
      if (c.channel && !channels.includes(String(c.channel))) channels.push(String(c.channel))
    }
    runs.push({
      dir: dir,
      platform_dir: platform_dir,
      run_id:
        (manifest && manifest.run_id) || (entry && entry.run_id) || dir,
      key: key,
      manifest: manifest,
      cells: cells,
      index_entry: entry,
      started_at:
        (manifest && manifest.started_at) || (entry && entry.started_at) || '',
      schema_version:
        (manifest && manifest.schema_version) || (entry && entry.schema_version) || '',
      platforms: platforms,
      channels: channels,
    })
  }

  // 排序：按开始时间升序（同一次读数不混排；最晚的一次在最后）。
  runs.sort((a, b) => {
    const sa = String(a.started_at || '')
    const sb = String(b.started_at || '')
    if (sa === sb) return a.key < b.key ? -1 : 1
    return sa < sb ? -1 : 1
  })
  return runs
}

/** 仓内路径（页面里链回原始文件用）。 */
export function snapshotPath(run: SnapshotRun): string {
  return 'docs/benchmarks/data/' + run.platform_dir + '/' + run.dir + '/'
}

/** GitHub 上的原文（构建产物里没有源码树，所以链到仓里的 blob）。 */
export function snapshotBlobBase(run: SnapshotRun): string {
  return 'https://github.com/iBLOC/neuron/blob/main/docs/benchmarks/data/' + run.platform_dir + '/' + run.dir
}
