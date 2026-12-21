/**
 * **最优引擎推荐** artifact 的唯一装载点 —— 页面从这里取数。
 *
 * ## 唯一事实源
 * 提交进本仓的推荐 artifact：
 * `docs/benchmarks/data/recommendations/recommendations.json`
 * （schema `neuron.engine-recommendation/1`）。
 *
 * ⚠️ **这张表是渲染，不许手写任何数字** —— 与设备快照表同一纪律：
 * 页面上出现的每一个 tok/s / TTFT / 字节数都来自那份 artifact。
 * 组件在**构建期**读它（构建期 import ⇒ 不依赖 shadow 仓在场）。
 *
 * ## 为什么它是独立的一份（不是 cell 维度里的一栏）
 * 「这一格跑多快」是**观测**；「这一格该被选」是**结论** ⇒ ⇒ 结论的对象不是格子，
 * 而是「平台 × 渠道 × 模型族」⇒ ⇒ 塞进 cell 维度就要自造一个 cell 维度 ⇒ ⇒
 * 违反「文档页筛选维度只许用 schema 的扁平可枚举字段」那条纪律 ⇒ ⇒ 独立 artifact。
 */
const artifactFiles = import.meta.glob(
  '../../../benchmarks/data/recommendations/recommendations.json',
  { eager: true, import: 'default' },
) as Record<string, any>

export interface RecommendationWeight {
  artifact_id?: string
  sha256_prefix?: string | null
  bytes?: number | null
  quantization?: string | null
  dtype?: string | null
}

export interface RecommendationCandidate {
  backend?: string
  accel?: string
  weight?: RecommendationWeight
  cell_id?: string | null
  availability?: string
  ttft_ms_p50?: number | null
  tok_per_s_p50?: number | null
  peak_rss_bytes?: number | null
  notes?: string[]
  /** 正确性判定 —— 落选的候选也带。 */
  correctness?: string | null
  /** 这一格出自哪一轮 run。 */
  source_run?: string | null
  /** 那一轮的 neuron 源码 commit。 */
  neuron_commit?: string | null
  /** 那一轮的引擎版本（逐候选）。 */
  engines?: Record<string, string>
}

export interface RecommendationEntry {
  id?: string
  platform?: string
  channel?: string
  model?: string
  capability?: string
  recommended?: {
    backend?: string
    accel?: string
    weight?: RecommendationWeight
    reason?: string
    evidence_cell?: string | null
  }
  candidates?: RecommendationCandidate[]
  version_stamp?: Record<string, any>
  notes?: string[]
}

export interface RecommendationArtifact {
  schema?: string
  generated_at?: string
  generator?: string
  source_table?: Record<string, any>
  entries?: RecommendationEntry[]
}

/** 读那份 artifact（构建期）⇒ ⇒ 没读到就如实说「没有」。 */
export function loadRecommendation(): RecommendationArtifact | null {
  for (const key of Object.keys(artifactFiles)) {
    const raw = artifactFiles[key]
    const parsed = typeof raw === 'string' ? JSON.parse(raw) : raw
    if (parsed && Array.isArray(parsed.entries)) return parsed as RecommendationArtifact
  }
  return null
}

/** 人看的表格（**由数据渲染**）。 */
export function renderRecommendationTable(artifact: RecommendationArtifact | null): string {
  if (!artifact || !artifact.entries || artifact.entries.length === 0) {
    return '_(no recommendation entries yet — the artifact carries no entries)_'
  }
  const head =
    '| platform | channel | model | recommended backend | accel | tok/s (p50) | TTFT ms | peak RSS | candidates |\n' +
    '|---|---|---|---|---|---:|---:|---:|---:|'
  const rows = artifact.entries.map((e) => {
    const rec = e.recommended || {}
    const cand = (e.candidates || []).find((c) => c.cell_id === rec.evidence_cell) ||
      (e.candidates || [])[0] || {}
    const num = (v: number | null | undefined) =>
      typeof v === 'number' ? (Math.round(v * 100) / 100).toString() : '—'
    const rss = typeof cand.peak_rss_bytes === 'number'
      ? (cand.peak_rss_bytes / 1048576).toFixed(1) + ' MiB'
      : '—'
    return [
      e.platform ?? '—',
      e.channel ?? '—',
      e.model ?? '—',
      rec.backend ?? '—',
      rec.accel ?? '—',
      num(cand.tok_per_s_p50),
      num(cand.ttft_ms_p50),
      rss,
      String((e.candidates || []).length),
    ].join(' | ')
  })
  return [head, ...rows.map((r) => '| ' + r + ' |')].join('\n')
}

/**
 * **版本戳表** —— 每一档的产出出处（neuron commit／引擎版本／bench run／设备）。
 *
 * ⚠️ **构建指纹为空是有意义的**：那一轮 bench 没记录指纹 ⇒ ⇒ 面上报
 * `neuron_build_unknown`（**判不了是否过期**），不是「变了」，也不是「没变」。
 * ⚠️ **权重件身份为空同理**：那一轮没记权重身份（字节数 0、文件清单为空）⇒ ⇒
 * 面上报 `weight_unknown`（**判不了本机那份是不是同一份**）⇒ ⇒ 沉默 ≠ 已核对。
 */
export function renderRecommendationStamps(artifact: RecommendationArtifact | null): string {
  if (!artifact || !artifact.entries || artifact.entries.length === 0) {
    return '_(no entries — no version stamps)_'
  }
  const head =
    '| entry | neuron | engines | bench run | device |\n' +
    '|---|---|---|---|---|'
  const rows = artifact.entries.map((e) => {
    const s = e.version_stamp || {}
    const neuron = s.neuron || {}
    const platform = s.platform || {}
    const bench = s.bench || {}
    const commit = neuron.commit ? String(neuron.commit).slice(0, 12) : '—'
    const version = neuron.version ? 'v' + neuron.version : '—'
    const fp = neuron.build_fingerprint ? String(neuron.build_fingerprint).slice(0, 12) : '_(not recorded)_'
    const engines = Object.entries(s.engines || {})
      .map(([k, v]) => k + ': ' + v)
      .join('<br>') || '—'
    const device = platform.device || {}
    const devBits = [device.model, device.soc, device.abi].filter(Boolean).join(' · ')
    const run = bench.run_id || '—'
    return [
      e.id ?? '—',
      version + ' @ ' + commit + '<br>fingerprint: ' + fp,
      engines,
      run + (bench.table_run_id ? '<br>table: ' + bench.table_run_id : ''),
      devBits || '—',
    ].join(' | ')
  })
  return [head, ...rows.map((r) => '| ' + r + ' |')].join('\n')
}
