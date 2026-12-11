#!/usr/bin/env node
/**
 * 把 shadow 侧新跑出来的一次 run **同步进 neuron 仓的快照目录** ＋ 重建快照索引。
 *
 * ## 为什么脚本在 neuron 侧
 * 数据是**提交进 git 的快照副本**（neuron 仓 docs/benchmarks/data/<平台>/）⇒ ⇒
 * 文档构建**不许**依赖 shadow 仓在场。本脚本是**人工同步步骤**（拷文件 ＋ 重建索引），
 * 不是构建步骤：构建只读仓内已有的快照。
 *
 * ## 平台**从数据现算**，不靠参数
 * 快照根目录名（＝平台目录名）由**这批格自己的 platform 字段**决定 ⇒ ⇒
 * 搬 android 的 run 落进 data/android/，搬 windows 的 run 落进 data/windows/。
 * ⚠️ **不许拿平台名当参数传进来** —— 那样参数与数据可以不一致（把 Windows 的读数
 * 搬进 android 目录 ⇒ ⇒ 页面上「Windows 的行」带着 Android 的设备标注
 * ⇒ ⇒ **失败长得像成功**）⇒ ⇒ 这里宁可从数据推导，也不给这个错留入口。
 * 一批格里出现**两个不同的 platform** ⇒ ⇒ 判红（那不是一次跑测 ⇒ ⇒ 不该进一个目录）。
 *
 * ## 用法
 *
 *   node scripts/sync-android-benchmark-snapshot.mjs --source <run 目录> [--target <快照根>] [--dry-run]
 *
 *   --source <dir>   必填。含 run.json ＋ cells.jsonl 的目录
 *                     （shadow 侧：benchmark/reports-neuron-android/<run_id>/
 *                     或 benchmark/reports-neuron-windows/<run_id>/）。
 *   --target <dir>   快照根，默认 docs/benchmarks/data/<平台>（平台由数据现算）。
 *   --dry-run        只校验 ＋ 打印将要做的事，不落盘。
 *
 * ## 它做什么
 * 1. 读 run.json（manifest）＋ cells.jsonl（逐格记录）。
 * 2. 逐条校验：schema_version 一致、run_id 一致、cell_id 不重复、
 *    manifest.counts 与 cells 现算一致（**不许**信 manifest 里的计数）。
 * 3. 把 run.json ＋ cells.jsonl **原样**拷进 <target>/<run_id>/（字节不改）。
 * 4. 把 run 目录里的**原始设备侧证据**（evidence/ 目录，v2 起有）一起拷进去 ——
 *    run.json 里的证据路径是**相对 run 目录**的 ⇒ ⇒ 目录结构原样搬过去，
 *    快照内的相对路径仍然成立 ⇒ ⇒ 拷完逐件核对（存在 ＋ 字节数 ＋ sha256）。
 * 5. 重建 <target>/index.json —— 列出每个可用 run 的出处与时间
 *    （来源仓 ＋ commit ／ 设备 ／ 起止时间 ／ schema_version）。
 * 6. 该 run 目录里**没有** README.md 时，按数据生成一份（不手写数字）。
 *
 * ## 退出码（与仓内其它闸同款）
 * · 0 = 通过；1 = 判红（口径不一致）；2 = 判不了（文件不在／读不了）——**判不了不是绿**。
 *
 * ## 与权威闸的关系
 * 本脚本只做**搬运与索引**的一致性检查；**权威判据**在 shadow 侧：
 *
 *   node scripts/check-neuron-android-data.mjs --run <run.json> --cells <cells.jsonl>
 *
 * 那一道按 schema 逐条校验（schema 与闸都在 shadow 仓的 feat/bench-rust-data 分支）。
 * 建议先跑权威闸，再跑本脚本同步。
 */

import { existsSync, readFileSync, writeFileSync, mkdirSync, copyFileSync, readdirSync, cpSync } from 'node:fs'
import { dirname, resolve, join, basename } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createHash } from 'node:crypto'

const HERE = dirname(fileURLToPath(import.meta.url))
const REPO = resolve(HERE, '..')

/**
 * 数据 schema 的**白名单** —— 不是「钉死某一个」。
 *
 * ⚠️ **v1 与 v2 都合法**：v1 没有原始证据面（仓里已提交的旧快照都是它）；
 *    v2 多了证据面 —— run.json 一份 evidence 清单（相对路径 ＋ 采集时刻 ＋
 *    字节数 ＋ sha256），每格一份 evidence_refs（它引用了哪几件证据）。
 *    **升版不许把已提交的旧快照判死** ⇒ ⇒ 这里按「在不在白名单里」判，
 *    不按「等于某一个版本」判（对标 shadow 侧的 KNOWN_DATA_SCHEMA_VERSIONS）。
 */
const KNOWN_DATA_SCHEMA_VERSIONS = [
  'shadow.neuron-android-data/1',
  'shadow.neuron-android-data/2',
]

/**
 * 索引文件（index.json）**自己**的 schema 版本 —— 与「数据」schema 是两件事。
 *
 * ⚠️ 索引横跨多个数据版本（v1 与 v2 的 run 可以并存）⇒ ⇒ 单一版本号表达不了
 *    ⇒ ⇒ 顶层记索引自己的版本；各 run 的**数据**版本记在 runs[].schema_version。
 */
const INDEX_SCHEMA_VERSION = 'shadow.neuron-android-index/1'

/**
 * **没有**证据面的版本（v1）—— 这些版本本来就没有 evidence 清单 ⇒ ⇒ 那一层不适用
 * （**不是**判它「该有证据却没落」）。
 *
 * ⚠️ 口径**逐字对齐** shadow 侧的 `has_evidence_face`：**除 v1 以外都算有证据面**
 *    ⇒ ⇒ 将来出 v3 时，证据面的义务**自动**生效（**按版本加严，不是按版本放宽**）
 *    ⇒ ⇒ 这里刻意**不**写成「在白名单里才算有证据面」（那样会漏掉未来版本的义务）。
 */
const EVIDENCE_FREE_SCHEMA_VERSIONS = ['shadow.neuron-android-data/1']

/**
 * 这一份数据有没有证据面。
 */
function hasEvidenceFace(schemaVersion) {
  return !EVIDENCE_FREE_SCHEMA_VERSIONS.includes(schemaVersion)
}

function parseArgs(argv) {
  // ⚠️ **target 默认留空** —— 它由**这批格的 platform 现算**（见 platformOf）
  // ⇒ ⇒ 不给「平台名当参数」留入口 ⇒ ⇒ 参数与数据不可能不一致。
  const out = { source: null, target: null, dryRun: false }
  for (let i = 2; i < argv.length; i++) {
    const a = argv[i]
    const next = () => {
      i += 1
      const v = argv[i]
      if (v === undefined) {
        console.error('缺值：' + a)
        process.exit(2)
      }
      return v
    }
    if (a === '--source') out.source = next()
    else if (a === '--target') out.target = resolve(next())
    else if (a === '--dry-run') out.dryRun = true
    else {
      console.error('unknown arg: ' + a)
      process.exit(2)
    }
  }
  if (!out.source) {
    console.error('用法：node scripts/sync-android-benchmark-snapshot.mjs --source <run 目录> [--target <快照根>] [--dry-run]')
    console.error('（目标平台目录由数据里的 platform 现算；--target 只在你要落到别处时才给，且必须是同一个平台目录）')
    process.exit(2)
  }
  out.source = resolve(out.source)
  return out
}

/**
 * 这批格的 platform **现算** —— 快照根目录名（平台目录）由它决定。
 *
 * ## 为什么从数据推导，而不是从参数拿
 * 平台名一旦能靠参数传进来，参数就可能与数据不一致 ⇒ ⇒ 把 Windows 的读数搬进
 * data/android/ ⇒ ⇒ 页面上「Windows 的行」带着 Android 的设备标注
 * ⇒ ⇒ **失败长得像成功**（数字是真的，归属是假的）⇒ ⇒ 这里不给这个错留入口。
 *
 * ## 一批格出现两个 platform ⇒ ⇒ 判红
 * 那不是「一次跑测」⇒ ⇒ 不该落进任何单一平台目录 ⇒ ⇒ 宁可判红也不硬塞。
 */
function platformOf(cells) {
  const seen = []
  for (const cell of cells) {
    const p = cell && cell.platform
    if (p === null || p === undefined || p === '') continue
    if (!seen.includes(String(p))) seen.push(String(p))
  }
  if (!seen.length) {
    console.error('判不了：cells.jsonl 里的格没有 platform 字段 ⇒ ⇒ 不知道该落进哪个平台目录')
    process.exit(2)
  }
  if (seen.length > 1) {
    console.error('判红：这一份 run 的格分属多个平台（' + seen.join(' / ') + '）⇒ ⇒ 那不是一次跑测 ⇒ ⇒ 不该落进一个平台目录')
    process.exit(1)
  }
  return seen[0]
}

/** 计数现算 —— 不信 manifest 里写好的那一份。 */
function countAvailabilities(cells) {
  const c = { total: cells.length, available: 0, partial: 0, unavailable: 0, not_measured: 0 }
  for (const cell of cells) {
    const a = cell.availability
    if (a === 'available') c.available += 1
    else if (a === 'partial') c.partial += 1
    else if (a === 'unavailable') c.unavailable += 1
    else c.not_measured += 1
  }
  return c
}

function readRun(source) {
  const runPath = join(source, 'run.json')
  const cellsPath = join(source, 'cells.jsonl')
  if (!existsSync(runPath)) {
    console.error('判不了：找不到 ' + runPath)
    process.exit(2)
  }
  if (!existsSync(cellsPath)) {
    console.error('判不了：找不到 ' + cellsPath)
    process.exit(2)
  }
  let manifest
  try {
    manifest = JSON.parse(readFileSync(runPath, 'utf8'))
  } catch (e) {
    console.error('判不了：run.json 解析失败：' + e.message)
    process.exit(2)
  }
  let cells
  try {
    cells = readFileSync(cellsPath, 'utf8')
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean)
      .map((l) => JSON.parse(l))
  } catch (e) {
    console.error('判不了：cells.jsonl 解析失败：' + e.message)
    process.exit(2)
  }
  return { manifest, cells, runPath, cellsPath }
}

function check(manifest, cells) {
  const problems = []
  const warnings = []
  if (!KNOWN_DATA_SCHEMA_VERSIONS.includes(manifest.schema_version)) {
    problems.push(
      'run.json 的 schema_version 不在已知版本白名单里（' +
        KNOWN_DATA_SCHEMA_VERSIONS.join(' / ') +
        '）（是 ' + manifest.schema_version + '）'
    )
  }
  for (const [i, cell] of cells.entries()) {
    if (!KNOWN_DATA_SCHEMA_VERSIONS.includes(cell.schema_version)) {
      problems.push(
        '第 ' + (i + 1) + ' 条的 schema_version 不在已知版本白名单里（' +
          KNOWN_DATA_SCHEMA_VERSIONS.join(' / ') +
          '）（是 ' + cell.schema_version + '）'
      )
    } else if (cell.schema_version !== manifest.schema_version) {
      // ⚠️ **只提示、不判红**：权威闸（shadow 侧）**没有**这条比对 ⇒ ⇒ 本脚本
      //    比权威闸更严 ⇒ ⇒ 会出现「权威绿、这里红」的假红 ⇒ ⇒ 不许自造更严的口径。
      warnings.push(
        '第 ' + (i + 1) + ' 条的 schema_version（' + cell.schema_version +
          '）与 manifest（' + manifest.schema_version + '）不一致（权威闸未比这一项 ⇒ ⇒ 只提示）'
      )
    }
    if (cell.run_id !== manifest.run_id) {
      problems.push('第 ' + (i + 1) + ' 条的 run_id（' + cell.run_id + '）与 manifest（' + manifest.run_id + '）不一致')
    }
  }
  const seen = new Set()
  for (const cell of cells) {
    if (seen.has(cell.cell_id)) problems.push('cell_id 重复：' + cell.cell_id)
    seen.add(cell.cell_id)
  }
  const manifestIds = Array.isArray(manifest.cell_ids) ? manifest.cell_ids : []
  const cellIds = cells.map((c) => c.cell_id)
  const missing = manifestIds.filter((id) => !cellIds.includes(id))
  const extra = cellIds.filter((id) => !manifestIds.includes(id))
  if (missing.length) problems.push('manifest 列了但 cells.jsonl 没有的 cell id：' + missing.join(', '))
  if (extra.length) problems.push('cells.jsonl 有但 manifest 没列的 cell id：' + extra.join(', '))
  const counted = countAvailabilities(cells)
  const declared = manifest.counts || {}
  for (const k of Object.keys(counted)) {
    if (declared[k] !== counted[k]) {
      problems.push('manifest.counts.' + k + '＝' + declared[k] + '，但 cells.jsonl 现算是 ' + counted[k])
    }
  }
  return { problems, warnings, counted }
}

/** 证据面：把 run 目录里的 evidence/ 整棵树搬进快照，并逐件核对。
 *
 * ## 为什么必须一起搬
 * run.json 里的证据 `path` 是**相对 run 目录**的（shadow 侧闸按 run.json 所在目录解析）
 * ⇒ ⇒ 只搬 run.json ＋ cells.jsonl 会让快照里的证据路径**全部悬空**
 * ⇒ ⇒ 证据目录必须**原样**跟着进快照，相对路径才继续成立。
 *
 * ## 搬完怎么算「成立」
 * 逐件核对三件事（与 shadow 侧闸的证据面同口径）：
 * ① 文件在快照里真的存在；② 字节数与清单一致；③ sha256 与清单一致
 * ⇒ ⇒ 「已落盘」与「落的是原文」分开钉。
 */
function copyEvidence(sourceDir, destDir, manifest) {
  const problems = []
  const evidenceDir = join(sourceDir, 'evidence')
  const entries = Array.isArray(manifest.evidence) ? manifest.evidence : []
  if (!entries.length) {
    if (hasEvidenceFace(manifest.schema_version) && manifest.mode === 'device') {
      // 有证据面的版本 ＋ device 模式 ⇒ ⇒ 必须带证据清单（与 shadow 侧闸同口径）。
      problems.push(
        '这一份数据有证据面（schema ' + manifest.schema_version + '）且是 device 模式 ⇒ ⇒ 必须带证据清单'
      )
    }
    // v1 本来就没有这一面 ⇒ ⇒ 不搬（**不是**判它「该有却没落」）。
    return { problems, copied: 0 }
  }
  if (!existsSync(evidenceDir)) {
    problems.push('run.json 里有 ' + entries.length + ' 件证据，但源目录没有 evidence/ ⇒ ⇒ 证据面悬空')
    return { problems, copied: 0 }
  }
  const destEvidence = join(destDir, 'evidence')
  mkdirSync(destEvidence, { recursive: true })
  cpSync(evidenceDir, destEvidence, { recursive: true })
  for (const a of entries) {
    const rel = String(a.path || '')
    // 路径必须相对 run 目录（不许绝对路径、不许 .. 跳出目录）—— 与 shadow 侧闸同口径。
    const norm = rel.replace(/\\/g, '/')
    if (!norm || norm.startsWith('/') || norm.includes(':') || norm.split('/').some((s) => s === '..')) {
      problems.push('证据 ' + a.id + ' 的路径必须相对 run 目录（不许绝对路径、不许 ..）：' + rel)
      continue
    }
    const abs = join(destDir, ...norm.split('/'))
    if (!existsSync(abs)) {
      problems.push('证据 ' + a.id + ' 的文件在快照里不存在：' + rel)
      continue
    }
    const data = readFileSync(abs)
    if (typeof a.bytes === 'number' && data.length !== a.bytes) {
      problems.push(
        '证据 ' + a.id + ' 的字节数对不上：清单记 ' + a.bytes + '，快照里实际 ' + data.length
      )
      continue
    }
    if (a.sha256) {
      const sha = createHash('sha256').update(data).digest('hex')
      if (sha !== a.sha256) {
        problems.push(
          '证据 ' + a.id + ' 的 sha256 对不上（原文被改写过？）：清单 ' + a.sha256 + '，快照里 ' + sha
        )
      }
    }
  }
  return { problems, copied: entries.length }
}

/** 按数据生成一份 README（**不手写任何数字**）。
 *
 * ⚠️ **平台中立**：标题与设备行都按数据现算 ⇒ ⇒ Windows 的快照不会印出
 * "Android 15" 这种空串拼出来的假标注（那正是「失败长得像成功」）。
 */
function renderReadme(manifest, cells, counted, platform) {
  const d = manifest.device || {}
  const g = manifest.generation || {}
  // 设备行：**只印数据里真有的字段** ⇒ ⇒ 空串字段直接不出现。
  const deviceParts = []
  if (d.model) deviceParts.push(d.model)
  if (d.soc) deviceParts.push(d.soc)
  if (d.codename) deviceParts.push(d.codename)
  if (d.android) deviceParts.push('Android ' + d.android)
  if (d.abi) deviceParts.push(d.abi)
  const deviceLine = deviceParts.join(' / ')
  const L = []
  L.push('---')
  L.push('title: ' + platform + ' benchmark snapshot — ' + manifest.run_id)
  L.push('---')
  L.push('')
  L.push('# ' + platform + ' benchmark snapshot — ' + manifest.run_id)
  L.push('')
  L.push('> **这个目录是本次跑测的唯一事实源。**')
  L.push('> 人读的 markdown 报告是这两份文件的**投影**，不是反过来。')
  L.push('> 下面的数字由 `cells.jsonl` 渲染而来 —— **不要手改**。')
  L.push('')
  L.push('## 出处')
  L.push('')
  L.push('| 字段 | 值 |')
  L.push('|---|---|')
  L.push('| platform | ' + platform + ' |')
  L.push('| run_id | ' + manifest.run_id + ' |')
  L.push('| schema_version | ' + manifest.schema_version + ' |')
  L.push('| generated_at | ' + manifest.generated_at + ' |')
  L.push('| started_at → finished_at | ' +
    (manifest.started_at || '未记录（本次跑测没记起止时间）') + ' → ' +
    (manifest.finished_at || '未记录（本次跑测没记起止时间）') + ' |')
  L.push('| mode | ' + manifest.mode + ' |')
  L.push('| suite | ' + manifest.suite_id + ' (' + (manifest.suite_path || '') + ') |')
  L.push('| prompt_set_id | ' + manifest.prompt_set_id + ' |')
  L.push('| device | ' + deviceLine + ' |')
  L.push('| device serial | ' + d.serial + ' |')
  L.push('| power state | ' + (d.power_state || '') + ' |')
  L.push('| shadow repo | ' + (manifest.shadow && manifest.shadow.repo) + ' @ ' + (manifest.shadow && manifest.shadow.commit) + ' |')
  L.push('| neuron repo | ' + (manifest.neuron && manifest.neuron.repo) + ' @ ' + (manifest.neuron && manifest.neuron.commit) + ' |')
  L.push('| matrix | ' + ((manifest.matrix && manifest.matrix.path) || '') + ' (' + ((manifest.matrix && manifest.matrix.total_cells) || 0) + ' cells total, ' + ((manifest.matrix && manifest.matrix.android_cells) || 0) + ' on android) |')
  L.push('| generation | max_tokens=' + g.max_tokens + ' · temperature=' + g.temperature + ' · reps=' + g.reps + ' · warmup=' + g.warmup + ' |')
  L.push('| cells | ' + counted.total + ' total — available ' + counted.available + ' · partial ' + counted.partial + ' · unavailable ' + counted.unavailable + ' · not measured ' + counted.not_measured + ' |')
  L.push('')
  L.push('## 文件')
  L.push('')
  L.push('| 文件 | 是什么 |')
  L.push('|---|---|')
  L.push('| `run.json` | 本次跑测的 manifest —— **头部**：run id、schema version、时间戳、两仓 commit、设备、提示词集与生成参数、遥测配置、cell id 清单、汇总计数。 |')
  L.push('| `cells.jsonl` | 逐格记录，一行一条 JSON：稳定 cell id（带权重件身份）、扁平可枚举维度、可用性、读数、正确性判定、回落判定、出处。 |')
  const evidence = Array.isArray(manifest.evidence) ? manifest.evidence : []
  if (evidence.length) {
    // 证据种类**按清单现算** ⇒ ⇒ 不写死某一平台的证据种类（Windows 那批是
    // nvidia_smi ／ windows_system_times，不是 android 的 dumpsys_gpu ／ proc_stat）。
    const kinds = []
    for (const e of evidence) {
      if (e.kind && !kinds.includes(String(e.kind))) kinds.push(String(e.kind))
    }
    L.push(
      '| `evidence/` | 原始设备侧证据 ' + evidence.length + ' 件（' + (kinds.join(' ／ ') || '（清单未记种类）') + '），每件带字节数 ＋ sha256；`run.json` 里的证据路径**相对本目录** ⇒ ⇒ 快照自带原文。 |'
    )
  }
  L.push('')
  L.push('## 怎么验')
  L.push('')
  L.push('权威闸在 **shadow** 仓（schema 与闸都在那条分支上）：')
  L.push('')
  L.push('~~~powershell')
  L.push('node scripts/check-neuron-android-data.mjs --run <run.json> --cells <cells.jsonl>')
  L.push('# 退出码：0 = 通过；1 = 判红；2 = 判不了（判不了不是绿）')
  L.push('~~~')
  L.push('')
  L.push('## 读这份数据时')
  L.push('')
  L.push('* **可用性是三值** —— available / partial（加速旋钮回落）/ unavailable。')
  L.push('  不可用的格带原因，**不带**速度与内存读数。')
  L.push('* **答错了不等于跑不起来。** correctness.verdict 是 pass / mismatch / fail / error；')
  L.push('  跑起来了但答错，仍是 available ＋ mismatch。')
  L.push('* **稳定 cell id 带权重身份**（sha256 前缀 ＋ 字节数 ＋ 量化/dtype）⇒ ⇒ 同一模型的多档量化不会塌成一格。')
  L.push('* **量化与 dtype 从权重件本身读**（GGUF general.file_type / config.json torch_dtype）—— 目录名只是声明，不是事实。')
  L.push('* **出处与自由说明是独立字段**（sources / notes），**不参与过滤**。')
  L.push('')
  return L.join('\n')
}

/** 重建索引：列出每个可用 run 的出处与时间。
 *
 * ⚠️ 索引里的 path **按平台目录现算**（原来写死 'android'）⇒ ⇒ Windows 的快照
 * 索引里写的是 docs/benchmarks/data/windows/<run_id> ⇒ ⇒ 页面链回原文时链到
 * 真实位置（链错位置＝读者点开是「查无此文件」＝ 失败长得像成功）。
 */
function rebuildIndex(target, platformDir) {
  const runs = []
  let entries = []
  try {
    entries = readdirSync(target, { withFileTypes: true })
  } catch (e) {
    console.error('判不了：读不了快照根 ' + target + '：' + e.message)
    process.exit(2)
  }
  for (const dirent of entries) {
    if (!dirent.isDirectory()) continue
    const dir = dirent.name
    const runPath = join(target, dir, 'run.json')
    if (!existsSync(runPath)) continue
    let m
    try {
      m = JSON.parse(readFileSync(runPath, 'utf8'))
    } catch (e) {
      console.error('判不了：' + runPath + ' 解析失败：' + e.message)
      process.exit(2)
    }
    const d = m.device || {}
    runs.push({
      run_id: m.run_id,
      dir,
      path: 'docs/benchmarks/data/' + platformDir + '/' + dir,
      schema_version: m.schema_version,
      mode: m.mode,
      suite_id: m.suite_id,
      prompt_set_id: m.prompt_set_id,
      started_at: m.started_at,
      finished_at: m.finished_at,
      generated_at: m.generated_at,
      device: {
        model: d.model,
        codename: d.codename,
        soc: d.soc,
        android: d.android,
        abi: d.abi,
        power_state: d.power_state,
        serial: d.serial,
      },
      source: {
        shadow: m.shadow || {},
        neuron: m.neuron || {},
      },
      counts: m.counts || {},
    })
  }
  runs.sort((a, b) => String(a.started_at || '').localeCompare(String(b.started_at || '')))
  const index = {
    schema_version: INDEX_SCHEMA_VERSION,
    generated_at: new Date().toISOString().replace(/\.\d+Z$/, 'Z'),
    generator: 'neuron scripts/sync-android-benchmark-snapshot.mjs',
    platform: platformDir,
    runs,
  }
  return index
}

function main() {
  const args = parseArgs(process.argv)
  const { manifest, cells, runPath, cellsPath } = readRun(args.source)
  const { problems, warnings, counted } = check(manifest, cells)
  if (problems.length) {
    console.error('[sync] 判红：')
    for (const p of problems) console.error('  ✖ ' + p)
    process.exit(1)
  }
  for (const w of warnings) console.warn('[sync] 提示：' + w)
  const runId = manifest.run_id
  // ⚠️ **平台从数据现算**（不是参数）⇒ ⇒ 目标目录不可能与数据不一致。
  const platform = platformOf(cells)
  const defaultTarget = join(REPO, 'docs', 'benchmarks', 'data', platform)
  const target = args.target || defaultTarget
  // ⚠️ 显式给了 --target ⇒ ⇒ 它的末段必须是**同一个平台目录**
  // ⇒ ⇒ 否则就是「把 Windows 的读数搬进 android 目录」⇒ ⇒ 当场判红。
  const targetPlatform = basename(target)
  if (targetPlatform !== platform) {
    console.error(
      '判红：--target 的末段是「' + targetPlatform + '」，但这批格的 platform 是「' + platform +
      '」⇒ ⇒ 那会把读数搬进**别的平台**的目录 ⇒ ⇒ 页面上归属就假了'
    )
    process.exit(1)
  }
  const destDir = join(target, runId)
  console.log('[sync] 校验通过：' + runId + '（' + counted.total + ' 格）')
  console.log('[sync] 平台（由数据现算）：' + platform)
  console.log('[sync] 目标目录：' + destDir)
  if (args.dryRun) {
    console.log('[sync] --dry-run：不落盘。')
    return
  }
  mkdirSync(destDir, { recursive: true })
  copyFileSync(runPath, join(destDir, 'run.json'))
  copyFileSync(cellsPath, join(destDir, 'cells.jsonl'))
  // 证据面：**整棵 evidence/ 一起搬** ⇒ ⇒ run.json 里的相对路径在快照内仍然成立。
  const evidence = copyEvidence(args.source, destDir, manifest)
  if (evidence.problems.length) {
    console.error('[sync] 判红（证据面）：')
    for (const p of evidence.problems) console.error('  ✖ ' + p)
    process.exit(1)
  }
  if (evidence.copied) {
    console.log('[sync] 证据面：' + evidence.copied + ' 件原始证据随快照进仓（逐件核对字节数 ＋ sha256 通过）')
  }
  const readmePath = join(destDir, 'README.md')
  if (!existsSync(readmePath)) {
    writeFileSync(readmePath, renderReadme(manifest, cells, counted, platform), 'utf8')
    console.log('[sync] 生成 README.md（按数据渲染）')
  } else {
    console.log('[sync] README.md 已存在，保持原样（不覆盖）')
  }
  const index = rebuildIndex(target, platform)
  writeFileSync(join(target, 'index.json'), JSON.stringify(index, null, 2) + '\n', 'utf8')
  console.log('[sync] 重建 index.json（' + index.runs.length + ' 个 run）')
}

main()
