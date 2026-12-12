/**
 * 生成模型权重库清单 `models/manifest/models.json`。
 *
 * 清单是**版本化**的（进 git），权重本体不进 git ⇒ ⇒ 清单里必须能
 * 回答三个问题：这份权重**是什么**（类型／模型／量化档）、**多大**、
 * **是不是那一份**（sha256）＋ **从哪来**（来源 URL／许可／提交）。
 *
 * 口径：
 *  · 「档位」不是人写的，是**从权重自己的元数据里读出来的**
 *    （GGUF 的 `general.file_type`／safetensors 的 dtype／ONNX 的量化算子／
 *    MNN 的 `llm_config.json` 里的 `quant_bit`）⇒ ⇒ 目录名与实测档位
 *    对不上 ⇒ ⇒ **当场报错**（不许糊过去）。
 *  · 「来源／许可」是**手写的**（`models/manifest/sources.json`）——
 *    机器读不出许可；每件权重都必须有一份来源条目，缺了就报错。
 *
 * 用法：
 *   node scripts/gen-model-manifest.mjs [--root <models 目录>] [--out <清单路径>]
 *
 * 默认：根＝**主检出**的 `models/`（`git rev-parse --git-common-dir` 反推），
 * 输出＝本仓 `models/manifest/models.json`。
 */
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import {
  closeSync,
  existsSync,
  openSync,
  readFileSync,
  readSync,
  readdirSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, '..');

// ---------------------------------------------------------------- helpers
function sha256(p) {
  const h = createHash('sha256');
  const fd = openSync(p, 'r');
  const buf = Buffer.alloc(1 << 22);
  let n;
  while ((n = readSync(fd, buf, 0, buf.length, null)) > 0) h.update(buf.subarray(0, n));
  closeSync(fd);
  return h.digest('hex');
}

// ---------------------------------------------------------------- GGUF 读档位
const GGUF_TYPES = {
  0: 'f32', 1: 'f16', 2: 'q4_0', 3: 'q4_1', 6: 'q5_0', 7: 'q5_1', 8: 'q8_0',
  9: 'q8_1', 10: 'q2_k', 11: 'q3_k', 12: 'q4_k', 13: 'q5_k', 14: 'q6_k',
  15: 'q8_k', 16: 'iq2_xxs', 17: 'iq2_xs', 18: 'iq3_xxs', 19: 'iq1_s',
  20: 'iq4_nl', 21: 'iq3_s', 22: 'iq2_s', 23: 'iq4_xs', 24: 'int8', 25: 'int16',
  26: 'int32', 27: 'int64', 28: 'f64', 29: 'iq1_m', 30: 'bf16',
};
const GGML_TYPES = {
  0: 'F32', 1: 'F16', 2: 'Q4_0', 3: 'Q4_1', 6: 'Q5_0', 7: 'Q5_1', 8: 'Q8_0',
  9: 'Q8_1', 10: 'Q2_K', 11: 'Q3_K', 12: 'Q4_K', 13: 'Q5_K', 14: 'Q6_K',
  15: 'Q8_K', 16: 'IQ2_XXS', 17: 'IQ2_XS', 18: 'IQ3_XXS', 19: 'IQ1_S',
  20: 'IQ4_NL', 21: 'IQ3_S', 22: 'IQ2_S', 23: 'IQ4_XS', 24: 'I8', 25: 'I16',
  26: 'I32', 27: 'I64', 28: 'F64', 29: 'IQ1_M', 30: 'BF16',
};
const KV_TYPES = {
  0: ['u8', 1], 1: ['i8', 1], 2: ['u16', 2], 3: ['i16', 2], 4: ['u32', 4],
  5: ['i32', 4], 6: ['f32', 4], 7: ['bool', 1], 8: ['string', -1], 9: ['array', -2],
  10: ['u64', 8], 11: ['i64', 8], 12: ['f64', 8],
};

/** 只读到 KV 区（够拿 `general.file_type` 与 license），不做张量表。 */
function readGgufMeta(path) {
  const size = statSync(path).size;
  const want = Math.min(size, 64 * 1024 * 1024);
  const fd = openSync(path, 'r');
  const buf = Buffer.alloc(want);
  const n = readSync(fd, buf, 0, want, 0);
  closeSync(fd);
  let o = 0;
  const u32 = () => { const v = buf.readUInt32LE(o); o += 4; return v; };
  const u64 = () => { const v = Number(buf.readBigUInt64LE(o)); o += 8; return v; };
  const str = () => { const l = u64(); const s = buf.subarray(o, o + l).toString('utf8'); o += l; return s; };
  if (n < 24 || buf.readUInt32LE(0) !== 0x46554747) return null;
  o = 4;
  const version = u32();
  const tensorCount = u64();
  const kvCount = u64();
  const kv = {};
  try {
    for (let i = 0; i < kvCount; i++) {
      const key = str();
      const spec = KV_TYPES[u32()];
      if (!spec) return null;
      const [kind, size] = spec;
      let value = null;
      if (kind === 'string') value = str();
      else if (kind === 'array') {
        const es = KV_TYPES[u32()];
        const count = u64();
        if (!es) return null;
        if (es[0] === 'string') { const items = []; for (let k = 0; k < count; k++) items.push(str()); value = items; }
        else { o += count * es[1]; value = { type: es[0], count }; }
      } else if (kind === 'bool') { value = buf.readUInt8(o) !== 0; o += 1; }
      else if (kind === 'u8') { value = buf.readUInt8(o); o += 1; }
      else if (kind === 'i8') { value = buf.readInt8(o); o += 1; }
      else if (kind === 'u16') { value = buf.readUInt16LE(o); o += 2; }
      else if (kind === 'i16') { value = buf.readInt16LE(o); o += 2; }
      else if (kind === 'u32') value = u32();
      else if (kind === 'i32') { value = buf.readInt32LE(o); o += 4; }
      else if (kind === 'f32') { value = buf.readFloatLE(o); o += 4; }
      else if (kind === 'u64') value = u64();
      else if (kind === 'i64') { o += 8; }
      else if (kind === 'f64') { o += 8; }
      kv[key] = value;
    }
  } catch {
    return null;
  }
  // ⚠️ **张量表才是档位的真相** —— `general.file_type` 这类元数据不可尽信
  // （实测：Q8_0 的文件里写着 7，BF16 的写着 32，与张量直方图对不上）
  const typeCount = {};
  try {
    for (let i = 0; i < tensorCount; i++) {
      str(); // 张量名
      const nd = u32();
      for (let d = 0; d < nd; d++) u64();
      const tt = u32();
      u64(); // 数据偏移
      const label = GGML_TYPES[tt] || ('ggml#' + tt);
      typeCount[label] = (typeCount[label] || 0) + 1;
    }
  } catch {
    return null;
  }
  return { version, tensorCount, kv, typeCount, truncated: size > want };
}

/**
 * **档位从张量直方图取**：哪一档量化，看的是「这张量表里最多的那个量化类型」。
 * 例：Q8_0 的权重 ⇒ 直方图 `Q8_0:198, F32:113` ⇒ 档位 `q8_0`。
 */
function ggufTier(path) {
  const g = readGgufMeta(path);
  if (!g) return null;
  const counts = g.typeCount || {};
  const quantLabels = Object.keys(counts).filter(k => /^(Q\d|IQ\d|I8)/.test(k));
  let label = null;
  let best = 0;
  for (const k of quantLabels) {
    if (counts[k] > best) { best = counts[k]; label = k; }
  }
  if (!label) {
    // 没有量化张量 ⇒ 那就是浮点档（BF16 / F16 / F32），取最多的那个
    const floatLabels = Object.keys(counts).filter(k => /^(BF16|F16|F32|F64)$/.test(k));
    for (const k of floatLabels) {
      if (counts[k] > best) { best = counts[k]; label = k; }
    }
  }
  const scheme = label ? (GGUF_TYPES[label] || label.toLowerCase()) : null;
  const ft = g.kv['general.file_type'];
  return { scheme, format: 'gguf', meta: {
    architecture: g.kv['general.architecture'] || null,
    name: g.kv['general.name'] || null,
    declared_file_type: ft ?? null,
    declared_file_type_raw: ft ?? null,
    tensor_count: g.tensorCount,
    tensor_types: counts,
    license: g.kv['general.license'] || g.kv['general.license.name'] || null,
    quantized_by: g.kv['general.quantized_by'] || null,
    base_model: g.kv['general.base_model.0.repo_url'] || null,
  } };
}

// ------------------------------------------------------- safetensors 读档位
function safetensorsTier(path) {
  const fd = openSync(path, 'r');
  const lenBuf = Buffer.alloc(8);
  readSync(fd, lenBuf, 0, 8, 0);
  const len = Number(lenBuf.readBigUInt64LE(0));
  const head = Buffer.alloc(len);
  readSync(fd, head, 0, len, 8);
  closeSync(fd);
  const json = JSON.parse(head.toString('utf8'));
  const dtypes = new Set();
  for (const [k, v] of Object.entries(json)) {
    if (k === '__metadata__') continue;
    if (v && typeof v.dtype === 'string') dtypes.add(v.dtype.toLowerCase());
  }
  const list = [...dtypes].sort();
  const map = { bf16: 'bf16', f16: 'f16', f32: 'f32', i8: 'int8', u8: 'int8', f8_e4m3: 'f8', f8_e5m2: 'f8' };
  const schemes = list.map(d => map[d] || d);
  return { scheme: schemes.length === 1 ? schemes[0] : (schemes.join('+') || 'unknown'), format: 'safetensors', meta: { dtypes: list } };
}

// ------------------------------------------------------------- ONNX 读档位
const QUANT_OPS = ['MatMulInteger', 'QLinearMatMul', 'DynamicQuantizeLinear', 'ConvInteger', 'MatMulNBits'];
function* pbFields(buf, start, end) {
  let o = start;
  while (o < end) {
    let key = 0, shift = 0, b;
    do { if (o >= end) return; b = buf[o++]; key |= (b & 0x7f) << shift; shift += 7; } while (b & 0x80);
    const no = key >>> 3, wt = key & 7;
    if (wt === 0) {
      let v = 0n, s = 0n, bb;
      do { if (o >= end) return; bb = buf[o++]; v |= BigInt(bb & 0x7f) << s; s += 7n; } while (bb & 0x80);
      yield { no, wt, varint: v };
    } else if (wt === 2) {
      let len = 0, sh = 0, bb;
      do { if (o >= end) return; bb = buf[o++]; len |= (bb & 0x7f) << sh; sh += 7; } while (bb & 0x80);
      if (o + len > end) return;
      yield { no, wt, bytes: buf.subarray(o, o + len) };
      o += len;
    } else if (wt === 5) { if (o + 4 > end) return; yield { no, wt }; o += 4; }
    else if (wt === 1) { if (o + 8 > end) return; yield { no, wt }; o += 8; }
    else return;
  }
}
function onnxTier(path) {
  const size = statSync(path).size;
  const fd = openSync(path, 'r');
  const buf = Buffer.alloc(size);
  const n = readSync(fd, buf, 0, size, 0);
  closeSync(fd);
  const ops = {};
  for (const f of pbFields(buf, 0, n)) {
    if (f.no !== 7 || f.wt !== 2) continue;
    for (const g of pbFields(f.bytes, 0, f.bytes.length)) {
      if (g.no === 1 && g.wt === 2) {
        for (const nd of pbFields(g.bytes, 0, g.bytes.length)) {
          if (nd.no === 4 && nd.wt === 2) { const op = nd.bytes.toString('utf8'); ops[op] = (ops[op] || 0) + 1; }
        }
      }
    }
  }
  const hits = QUANT_OPS.filter(o => ops[o]);
  return {
    scheme: hits.length ? 'int8' : 'fp32',
    format: 'onnx',
    meta: { quant_ops: hits, op_kinds: Object.keys(ops).length },
  };
}

// --------------------------------------------------------------- MNN 读档位
function findNumber(obj, keys) {
  if (!obj || typeof obj !== 'object') return null;
  for (const k of keys) {
    if (typeof obj[k] === 'number') return obj[k];
  }
  for (const v of Object.values(obj)) {
    if (v && typeof v === 'object') {
      const hit = findNumber(v, keys);
      if (hit !== null) return hit;
    }
  }
  return null;
}
function mnnTier(dir) {
  const cfgPath = join(dir, 'llm_config.json');
  if (!existsSync(cfgPath)) return null;
  try {
    const cfg = JSON.parse(readFileSync(cfgPath, 'utf8'));
    // ⚠️ quant_bit 是**嵌套**的（不在顶层）⇒ ⇒ 递归找
    const bits = findNumber(cfg, ['quant_bit', 'quant_bits']);
    const block = findNumber(cfg, ['quant_block']);
    const scheme = bits === 4 ? 'int4' : bits === 8 ? 'int8' : 'fp32';
    return { scheme, format: 'mnn', meta: { quant_bit: bits, quant_block: block } };
  } catch {
    return null;
  }
}

// ----------------------------------------------------------------- 角色判定
const WEIGHT_EXT = new Set(['.gguf', '.safetensors', '.onnx', '.mnn', '.weight', '.bin', '.pt', '.pth', '.mpk', '.npz', '.tflite', '.ort']);
const TOKENIZER_NAMES = new Set(['tokens.txt', 'tokenizer.json', 'tokenizer_config.json', 'tokenizer.model', 'vocab.json', 'merges.txt', 'chat_template.jinja', 'chat_template.json']);
function roleOf(relName) {
  const base = relName.split(/[\\/]/).pop();
  const lower = base.toLowerCase();
  const ext = lower.slice(lower.lastIndexOf('.'));
  if (lower.startsWith('mmproj-')) return 'projector';
  if (WEIGHT_EXT.has(ext)) return 'weight';
  if (lower === 'license' || lower.startsWith('license.') || lower.startsWith('copying')) return 'license';
  if (TOKENIZER_NAMES.has(lower) || lower.endsWith('.mtok')) return 'tokenizer';
  if (lower.endsWith('.json') || lower === 'params' || lower === 'template') return 'config';
  return 'other';
}

// ------------------------------------------------------------------- 扫描
/** 只看**本层**的文件（容器目录不算「一件权重」）。 */
function directFiles(dir) {
  const out = [];
  let entries = [];
  try { entries = readdirSync(dir, { withFileTypes: true }); } catch { return out; }
  for (const e of entries) {
    if (e.name === '.cache' || e.name === '.git') continue;
    const full = join(dir, e.name);
    let st = null;
    try { st = statSync(full); } catch { st = null; }
    if (st && st.isFile()) out.push({ abs: full, rel: e.name });
  }
  return out;
}

function walkFiles(dir, base, acc) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.name === '.cache' || e.name === '.git') continue;
    const full = join(dir, e.name);
    // ⚠️ junction（工作树指向主检出那一份）在 Node 的 Dirent 里是 **symlink**，
    // 不是 directory ⇒ ⇒ 用 stat 兜一次（stat 会跟着 junction 走）
    if (e.isDirectory() || e.isSymbolicLink()) {
      let st = null;
      try { st = statSync(full); } catch { st = null; }
      if (st && st.isDirectory()) { walkFiles(full, base, acc); continue; }
    }
    if (!e.isFile()) continue;
    acc.push({ abs: full, rel: relative(base, full).split(sep).join('/') });
  }
  return acc;
}

function mainWorktreeRoot() {
  try {
    const out = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { encoding: 'utf8', cwd: REPO }).trim();
    return dirname(out);
  } catch { return REPO; }
}

const argOf = (name, dflt) => {
  const i = process.argv.indexOf(name);
  return i !== -1 && process.argv[i + 1] ? resolve(process.argv[i + 1]) : dflt;
};
const ROOT = argOf('--root', join(mainWorktreeRoot(), 'models'));
const OUT = argOf('--out', join(REPO, 'models', 'manifest', 'models.json'));
const SOURCES = argOf('--sources', join(REPO, 'models', 'manifest', 'sources.json'));

if (!existsSync(ROOT)) { console.error('存放处不在：' + ROOT); process.exit(1); }
if (!existsSync(SOURCES)) { console.error('来源台账不在：' + SOURCES); process.exit(1); }
const sourcesDoc = JSON.parse(readFileSync(SOURCES, 'utf8'));
const sources = sourcesDoc.artifacts || {};

// 一件权重＝**直接装着权重文件的那个目录**
const dirs = [];
(function scan(d) {
  const files = walkFiles(d, d, []);
  const own = directFiles(d);
  const hasWeight = own.some(f => roleOf(f.rel) === 'weight' || roleOf(f.rel) === 'projector');
  if (hasWeight) dirs.push({ dir: d, files });
  for (const e of readdirSync(d, { withFileTypes: true })) {
    if (e.name === '.cache' || e.name === 'manifest') continue;
    let st = null;
    try { st = statSync(join(d, e.name)); } catch { st = null; }
    if (!st || !st.isDirectory()) continue;
    scan(join(d, e.name));
  }
})(ROOT);

const artifacts = [];
const problems = [];
for (const { dir, files } of dirs) {
  const relDir = relative(ROOT, dir).split(sep).join('/');
  const segs = relDir === '' ? [] : relDir.split('/');
  let layout, type, model, tier;
  if (segs.length >= 3) {
    layout = 'type/model/tier';
    type = segs[0];
    model = segs.slice(1, -1).join('/');
    tier = segs[segs.length - 1];
  } else if (segs.length === 2) {
    layout = 'type/model';
    type = segs[0];
    model = segs[1];
    tier = null;
  } else {
    layout = 'legacy-flat';
    type = null;
    model = segs[0];
    tier = null;
  }
  // 档位：按权重文件自己的元数据读
  const weightFiles = files.filter(f => roleOf(f.rel) === 'weight' || roleOf(f.rel) === 'projector');
  const textWeights = weightFiles.filter(f => roleOf(f.rel) === 'weight');
  const detected = [];
  for (const f of textWeights) {
    const lower = f.rel.toLowerCase();
    let t = null;
    if (lower.endsWith('.gguf')) t = ggufTier(f.abs);
    else if (lower.endsWith('.safetensors')) t = safetensorsTier(f.abs);
    else if (lower.endsWith('.onnx')) t = onnxTier(f.abs);
    if (t) detected.push({ file: f.rel, ...t });
  }
  if (!detected.length) {
    const mnn = mnnTier(dir);
    if (mnn) detected.push({ file: '(llm_config.json)', ...mnn });
  }
  const schemes = [...new Set(detected.map(d => d.scheme))].sort();
  const scheme = schemes.length === 1 ? schemes[0] : (schemes.join('+') || null);
  const formats = [...new Set(detected.map(d => d.format))].sort();
  // 档位目录名与实测档位对不上 ⇒ ⇒ 当场报错
  if (tier && scheme && !schemes.includes('+')) {
    const ok = tier === scheme || tier === 'hf-' + scheme || tier.startsWith(scheme + '-');
    if (!ok) problems.push(`${relDir}: 目录名说「${tier}」，权重实测是「${scheme}」`);
  }
  const src = sources[relDir];
  if (!src) problems.push(`${relDir}: sources.json 里没有来源条目（每件权重都要有来源＋许可）`);
  const entries = files.map(f => {
    const st = statSync(f.abs);
    return { path: f.rel, role: roleOf(f.rel), bytes: st.size, sha256: sha256(f.abs) };
  }).sort((a, b) => a.path.localeCompare(b.path));
  const bytesTotal = entries.filter(e => e.role === 'weight' || e.role === 'projector').reduce((a, e) => a + e.bytes, 0);
  artifacts.push({
    path: relDir,
    id: tier ? `${model}/${tier}` : model,
    layout,
    type: src && src.type ? src.type : type,
    model,
    tier,
    format: formats.length === 1 ? formats[0] : (formats.join('+') || null),
    quantization: { scheme, detected },
    bytes: bytesTotal,
    files_total_bytes: entries.reduce((a, e) => a + e.bytes, 0),
    source: src ? {
      repo: src.repo || null,
      file: src.file || null,
      commit: src.commit || null,
      url: src.url || null,
      license: src.license || null,
      base_model: src.base_model || null,
      evidence: src.evidence || null,
    } : null,
    notes: src ? (src.notes || null) : null,
    files: entries,
  });
}

artifacts.sort((a, b) => a.path.localeCompare(b.path));
const doc = {
  schema: 'neuron.model-store/1',
  generated_at: new Date().toISOString(),
  root: 'models/',
  layout: {
    axes: ['type', 'model', 'tier'],
    type_dirs: '沿用引擎目录名（EngineType::as_str()），不新造名字',
    tier: '量化档＝权重自身元数据实测出来的档位（目录名必须与实测一致）',
    id: '运行时 id＝<模型路径>/<量化档>（档位写进 id 的最后一段 ⇒ 既有解析面零改动）',
  },
  totals: {
    artifacts: artifacts.length,
    weight_bytes: artifacts.reduce((a, x) => a + x.bytes, 0),
    files: artifacts.reduce((a, x) => a + x.files.length, 0),
  },
  artifacts,
};

writeFileSync(OUT, JSON.stringify(doc, null, 2) + '\n');
console.log(`清单已写：${OUT}`);
console.log(`件数 ${doc.totals.artifacts}｜权重字节 ${doc.totals.weight_bytes}｜文件数 ${doc.totals.files}`);
if (problems.length) {
  console.error('⚠️ 有 ' + problems.length + ' 条对不上：');
  for (const p of problems) console.error('  ! ' + p);
  process.exit(2);
}
console.log('✓ 档位与目录名逐件对得上；每件都有来源条目。');
