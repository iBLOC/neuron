/**
 * 把散落在各处的模型权重搬进统一存放处（`models/`）。
 *
 * ⚠️ **只做同盘 rename（`fs.renameSync`）** —— 绝不拷贝：
 *   跨盘（EXDEV）时本脚本**报错停下**，不静默退化成拷贝。
 *
 * 用法：
 *   node scripts/migrate-to-model-store.mjs            # 干跑：打印计划，不动盘
 *   node scripts/migrate-to-model-store.mjs --apply    # 真搬
 *
 * 表驱动：加一件权重＝往 MIGRATIONS 里加一行；不改逻辑。
 */
import { existsSync, mkdirSync, renameSync, statSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, '..');
/**
 * **存放处＝主检出的 `models/`**（不是当前工作树的那一份）——
 * 工作树是易失的副本 ⇒ ⇒ 权重的真源只有一个。
 * 主检出的位置由 `git rev-parse --git-common-dir` 反推（`--git-common-dir`
 * 指的是主仓的 `.git`，它的父目录就是主检出根）。
 * 需要别的根时用 `--store <dir>` 或 `NEURON_MODEL_STORE_ROOT`。
 */
function mainWorktreeRoot() {
  try {
    const out = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8' }).trim();
    return dirname(out);
  } catch {
    return REPO;
  }
}
const STORE = process.env.NEURON_MODEL_STORE_ROOT || join(mainWorktreeRoot(), 'models');

/**
 * 每行一件：`from` 绝对路径（现位置） → `to` 相对 `models/` 的目标路径。
 * 目标路径的形状恒为 `<类型>/<模型路径>/<量化档>/`（类型段＝引擎目录名，
 * 量化档段＝这一份权重的量化档；需要消歧时用 `<档位>-<标签>`）。
 */
export const MIGRATIONS = [
  // ---- LLM · GGUF 族（llama.cpp 腿：<root>/llamacpp/<id>/） ----
  { from: 'C:\\t\\models\\gguf\\qwen2.5-0.5b-q4_0',        to: 'llamacpp/qwen2.5-0.5b/q4_0' },
  { from: 'C:\\t\\models\\gguf\\qwen2.5-0.5b-q8_0',        to: 'llamacpp/qwen2.5-0.5b/q8_0' },
  { from: 'C:\\t\\models\\gguf\\qwen3-0.6b-bf16',           to: 'llamacpp/qwen3-0.6b/bf16' },
  { from: 'C:\\t\\models\\gguf\\qwen3-0.6b-q8_0',           to: 'llamacpp/qwen3-0.6b/q8_0' },
  { from: 'C:\\t\\models\\Qwen3.5-4B-Q8_0',                  to: 'llamacpp/Qwen/Qwen3.5-4B/q8_0' },

  // ---- LLM · HF safetensors 族（candle 腿：<root>/llm/<id>/） ----
  { from: 'C:\\t\\models\\Qwen3-0.6B',                      to: 'llm/qwen3-0.6b/hf-bf16' },

  // ---- LLM · MNN 族（<root>/mnn/<id>/，四件套同址） ----
  { from: 'C:\\t\\host-models6\\mnn\\qwen2.5-1.5b',         to: 'mnn/qwen2.5-1.5b/int4' },

  // ---- ASR · GGUF 族（文本 GGUF ＋ mmproj 投影器必须同址） ----
  { from: 'C:\\t\\models\\qwen3-asr-gguf-official',         to: 'asr/qwen3-asr-0.6b/q8_0-ggml-org' },
  { from: 'C:\\t\\models\\qwen3-asr-gguf\\mmproj-Qwen3-ASR-0.6B-Q8_0.gguf', to: 'asr/qwen3-asr-0.6b/q8_0/mmproj-Qwen3-ASR-0.6B-Q8_0.gguf' },
  { from: 'C:\\t\\models\\qwen3-asr-gguf\\Qwen3-ASR-0.6B-Q8_0.gguf',           to: 'asr/qwen3-asr-0.6b/q8_0/Qwen3-ASR-0.6B-Q8_0.gguf' },
  { from: 'C:\\t\\models\\qwen3-asr-gguf\\official-Qwen3-ASR-0.6B-Q8_0.gguf', to: 'asr/qwen3-asr-0.6b/q8_0-orphan/official-Qwen3-ASR-0.6B-Q8_0.gguf' },
  { from: 'C:\\t\\models\\qwen3-asr-hf',                    to: 'asr/qwen3-asr-0.6b/hf-bf16' },

  // ---- ASR · ONNX 族（sherpa 腿：model.onnx ＋ tokens.txt 同址） ----
  { from: 'C:\\t\\asr-int8-model',                          to: 'asr/sensevoice-small/int8' },

  // ---- VAD ----
  { from: 'C:\\t\\vad-model',                               to: 'vad/silero-vad/fp32' },

  // ---- Embedding（GGUF 族；投影器与主权重同址） ----
  { from: 'C:\\t\\emb-root\\embedding\\Qwen\\Qwen3-Embedding-0.6B-GGUF',             to: 'embedding/Qwen/Qwen3-Embedding-0.6B-GGUF/q8_0' },
  { from: 'C:\\t\\emb-root\\embedding\\lainsoykaf\\WeMM-Embedding-2B-GGUF',        to: 'embedding/lainsoykaf/WeMM-Embedding-2B-GGUF/q8_0' },
];

function sizeOf(p) {
  try { return statSync(p).size; } catch { return 0; }
}

function dirBytes(p) {
  let total = 0;
  const walk = (d) => {
    for (const e of readdirSync(d, { withFileTypes: true })) {
      const full = join(d, e.name);
      if (e.isDirectory()) walk(full); else if (e.isFile()) total += sizeOf(full);
    }
  };
  try { walk(p); } catch { /* 源不在 ⇒ 报 0 */ }
  return total;
}

const apply = process.argv.includes('--apply');
const storeArgIdx = process.argv.indexOf('--store');
if (storeArgIdx !== -1 && process.argv[storeArgIdx + 1]) {
  process.env.NEURON_MODEL_STORE_ROOT = resolve(process.argv[storeArgIdx + 1]);
}
const store = resolve(STORE);
let moved = 0, skipped = 0;
const failures = [];

for (const m of MIGRATIONS) {
  const src = resolve(m.from);
  const dst = join(store, m.to);
  const exists = existsSync(src);
  if (!exists) { skipped++; console.log(`SKIP  源不在：${src}`); continue; }
  if (existsSync(dst)) { failures.push(`目标已存在（不覆盖）：${dst}`); console.log(`FAIL  目标已存在：${dst}`); continue; }
  console.log(`${apply ? 'MOVE ' : 'PLAN '} ${src}  ->  ${dst}   (${dirBytes(src)} B)`);
  if (!apply) continue;
  mkdirSync(dirname(dst), { recursive: true });
  try {
    renameSync(src, dst);
    moved++;
  } catch (e) {
    if (e && e.code === 'EXDEV') {
      failures.push(`跨盘移动被拒绝（EXDEV）——本脚本只做 rename，不拷贝：${src}`);
      console.log(`FAIL  EXDEV（跨盘）：${src}`);
    } else {
      failures.push(`${src} -> ${dst}：${e && e.message}`);
      console.log(`FAIL  ${e && e.message}`);
    }
  }
}

console.log('');
console.log(`模式：${apply ? 'APPLY' : 'DRY-RUN'}  成功搬走 ${moved} 件，跳过 ${skipped} 件，失败 ${failures.length} 件`);
if (failures.length) {
  for (const f of failures) console.log('  ! ' + f);
  process.exit(1);
}
