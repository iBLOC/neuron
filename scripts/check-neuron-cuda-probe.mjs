#!/usr/bin/env node
/**
 * 闸：**GPU 硬件信息一律进程内**（不许再裸起 `nvidia-smi`）。
 * ============================================================================
 *
 * ## 它守的是什么
 *
 * 2026-12-25 真机读数：桌面端**启动瞬间弹的三扇黑窗**全是 `nvidia-smi.exe`
 * （控制台子系统程序）⇒ ⇒ 由 `HostCapabilities::detect()` 里的三条探测发起
 * ⇒ ⇒ 三个 spawn 点都在 neuron 仓（本仓）⇒ ⇒ 已换成**进程内**的 CUDA driver
 * 读数（`crate::cuda_probe` ＋ `crate::nvml_probe`）⇒ ⇒ **零子进程**
 * ⇒ ⇒ 结构上**不可能**弹控制台窗。
 *
 * ⇒ ⇒ 这一闸把那件事**钉成可回归的纪律**：
 *   ① 生产代码里**不许**再出现 `nvidia-smi`（命令字符串／标识符／查询语法）；
 *   ② 三个数据点（设备数／显存总量／算力档）**必须**经 `cuda_probe`；
 *   ③ 「可用显存」那一格**必须**经 `nvml_probe`（不建 CUDA 上下文）；
 *   ④ 依赖**必须**是「运行时加载」形态（不需要 CUDA toolkit）；
 *   ⑤ **不许**悄悄新增「外部命令取硬件信息」（白名单外的命令一律判红）。
 *
 * ## 退出码
 *
 *   0 ⇒ 绿 ｜ 1 ⇒ 红 ｜ 2 ⇒ **判不了**（源没读全：src/ 不存在等）
 *
 * ## 用法
 *
 *   node scripts/check-neuron-cuda-probe.mjs
 *   node scripts/check-neuron-cuda-probe.mjs --self-test
 */
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/**
 * **登记在册的外部命令**（白名单）。
 *
 * ⚠ 每一条都必须写清**它为什么还在**（⇒ ⇒ 「另案」要写理由）⇒ ⇒
 * 新增一条＝新增一次「外部命令取硬件信息」⇒ ⇒ 必须显式登记。
 * ⚠ `nvidia-smi` **不在名单里**（它已被进程内读数取代）。
 */
export const REGISTERED_EXTERNAL_COMMANDS = new Map([
  ['system_profiler', 'macOS 的 Metal 探测（**另案**：macOS 无 CUDA，那条腿不是 GPU）'],
  ['pnputil', 'Windows 的 NPU 设备枚举（**另案**：NPU 那一族，与 GPU 无关）'],
  ['cmd', 'Windows build 号（cmd /C ver）—— 不是硬件信息'],
  ['powershell', 'WinML 运行时包位置（Get-AppxPackage）—— 不是硬件信息'],
  ['tar', '解 bzip2 归档 —— 不是硬件信息'],
  ['python', '上游 tokenizer 脚本 —— 不是硬件信息'],
]);

/** 三个数据点分别落在哪个函数里（判据⑧）。 */
export const CREAD_SITES = [
  ['detect_vram', '显存总量'],
  ['detect_machine_device', '设备数'],
  ['detect_compute_capability', '算力档'],
];

const isComment = (line) => line.trimStart().startsWith('//');
const isTestFile = (name) => name.endsWith('_tests.rs');

/** 收集 `src/` 下的 `.rs`（**判据文件自己除外** ⇒ 它写着 "nvidia-smi" 字面量）。 */
export function collectRustFiles(dir, out = []) {
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const e of entries) {
    const p = join(dir, e.name);
    if (e.isDirectory()) collectRustFiles(p, out);
    else if (e.name.endsWith('.rs')) out.push(p);
  }
  return out;
}

/** 从一份「文件 → 文本」的快照里，取出所有**非注释行**。 */
export function codeLines(snapshot) {
  const out = [];
  for (const [path, text] of Object.entries(snapshot.files)) {
    const name = path.split('/').pop();
    if (isTestFile(name)) continue;
    text.split('\n').forEach((line, i) => {
      if (isComment(line)) return;
      out.push({ path, line: i + 1, text: line });
    });
  }
  return out;
}

/** 判据本体（**纯函数** ⇒ ⇒ 自检能喂合成夹具）。 */
export function judge(snapshot) {
  const violations = [];
  const passes = [];
  const add = (ok, id, msg) =>
    ok ? passes.push(`${id} ✔ ${msg}`) : violations.push(`${id} ✘ ${msg}`);

  const lines = codeLines(snapshot);
  const prod = (needle) => lines.filter((l) => l.text.includes(needle));

  // ① 零 `nvidia-smi`（命令字符串）
  const a = prod('nvidia-smi');
  add(
    a.length === 0,
    '①',
    a.length === 0
      ? '生产代码里零 `nvidia-smi`（不许再裸起它）'
      : `生产代码里还有 ${a.length} 处 「nvidia-smi」：${a.map((l) => l.path + ':' + l.line).join('、')}`,
  );

  // ② 零 `nvidia_smi`（标识符）
  const b = prod('nvidia_smi');
  add(
    b.length === 0,
    '②',
    b.length === 0
      ? '生产代码里零 `nvidia_smi` 标识符（那套命令面已整体退役）'
      : `生产代码里还有 ${b.length} 处 「nvidia_smi」：${b.map((l) => l.path + ':' + l.line).join('、')}`,
  );

  // ③ 零 `--query-gpu`（nvidia-smi 的查询语法）
  const c = prod('--query-gpu');
  add(
    c.length === 0,
    '③',
    c.length === 0
      ? '生产代码里零 `--query-gpu`（不许再用命令语法查硬件）'
      : `生产代码里还有 ${c.length} 处 「--query-gpu」：${c.map((l) => l.path + ':' + l.line).join('、')}`,
  );

  const has = (p) => Object.prototype.hasOwnProperty.call(snapshot.files, p);

  // ④ cuda_probe.rs 在位
  add(has('src/cuda_probe.rs'), '④', 'src/cuda_probe.rs 在位（进程内 CUDA driver 读数）');

  // ⑤ lib.rs 挂了 cuda_probe
  const lib = snapshot.files['src/lib.rs'] || '';
  add(
    lib.includes('pub mod cuda_probe;'),
    '⑤',
    lib.includes('pub mod cuda_probe;')
      ? 'lib.rs 挂了 `pub mod cuda_probe;`'
      : 'lib.rs **没有**挂 `pub mod cuda_probe;` ⇒ ⇒ 封装不在位',
  );

  // ⑥ 三个数据点的 driver API 都在
  const probe = snapshot.files['src/cuda_probe.rs'] || '';
  const hasCount = probe.includes('get_count') || probe.includes('device_count');
  const hasMem = probe.includes('total_mem');
  const hasCap = probe.includes('compute_capability');
  add(
    hasCount && hasMem && hasCap,
    '⑥',
    hasCount && hasMem && hasCap
      ? 'cuda_probe 里三处 driver API 都在（设备数／显存总量／算力档）'
      : `cuda_probe 里的 driver API 不齐（设备数=${hasCount} 显存=${hasMem} 算力=${hasCap}）`,
  );

  // ⑦ nvml_probe.rs 在位 ＋ lib.rs 挂了它
  const hasNvml = has('src/nvml_probe.rs') && lib.includes('pub mod nvml_probe;');
  add(
    hasNvml,
    '⑦',
    hasNvml
      ? 'src/nvml_probe.rs 在位 ＋ lib.rs 挂了它（「可用显存」那一格走 NVML）'
      : 'nvml_probe 不在位（⇒ ⇒ 「可用显存」那一格要么没了、要么退回建 CUDA 上下文）',
  );

  // ⑧ accel.rs 的三个调用点都经 cuda_probe
  const accel = snapshot.files['src/accel.rs'] || '';
  const missingSites = CREAD_SITES.filter(([fn]) => {
    const at = accel.indexOf(`fn ${fn}(`);
    if (at < 0) return true;
    // ⚠ 函数体**切到列 0 的右花括号**为止（固定窗口会串进下一个函数 ⇒ ⇒ 变异探针会漏过）
    const end = accel.indexOf('\n}', at);
    const body = end < 0 ? accel.slice(at) : accel.slice(at, end);
    return !body.includes('cuda_probe');
  }).map(([fn]) => fn);
  add(
    missingSites.length === 0,
    '⑧',
    missingSites.length === 0
      ? 'accel.rs 的三个调用点（detect_vram／detect_machine_device／detect_compute_capability）都经 cuda_probe'
      : `这些调用点没有经 cuda_probe：${missingSites.join('、')}`,
  );

  // ⑨ 依赖是「运行时加载」形态
  const cargo = snapshot.cargoToml || '';
  const hasCudarc = /^\s*cudarc\s*=/m.test(cargo);
  const hasNvmlDep = /^\s*nvml-wrapper\s*=/m.test(cargo);
  const dynLoad = /cudarc[^\n]*dynamic-loading/.test(cargo);
  add(
    hasCudarc && hasNvmlDep && dynLoad,
    '⑨',
    hasCudarc && hasNvmlDep && dynLoad
      ? 'Cargo.toml 里 cudarc ＋ nvml-wrapper 都在，且 cudarc 走运行时加载（不需要 CUDA toolkit）'
      : `依赖口径不对（cudarc=${hasCudarc} nvml-wrapper=${hasNvmlDep} 运行时加载=${dynLoad}）`,
  );

  // ⑩ 外部命令白名单（不许悄悄新增「外部命令取硬件信息」）
  const cmdRe = /Command::new\(\s*"([^"]+)"/g;
  const used = new Set();
  for (const l of lines) {
    let m;
    cmdRe.lastIndex = 0;
    while ((m = cmdRe.exec(l.text)) !== null) used.add(m[1]);
  }
  const unregistered = [...used].filter((x) => !REGISTERED_EXTERNAL_COMMANDS.has(x));
  add(
    unregistered.length === 0,
    '⑩',
    unregistered.length === 0
      ? `外部命令都在登记清单里（${[...used].join('、') || '一个都没有'}）`
      : `这些外部命令**没登记**：${unregistered.join('、')} ⇒ ⇒ 新增「外部命令取硬件信息」必须先登记理由`,
  );

  return { violations, passes, total: passes.length + violations.length };
}

/** 从真实仓库读一份快照。 */
export function readSnapshot(repo) {
  const files = {};
  const srcDir = join(repo, 'src');
  if (!existsSync(srcDir)) return null;
  for (const p of collectRustFiles(srcDir)) {
    files[p.slice(repo.length + 1).split('\\').join('/')] = readFileSync(p, 'utf8');
  }
  const cargoPath = join(repo, 'Cargo.toml');
  const cargoToml = existsSync(cargoPath) ? readFileSync(cargoPath, 'utf8') : '';
  return { files, cargoToml };
}

// ---------------------------------------------------------------------------
// 判据自检 —— 合成夹具 ⇒ ⇒ 不需要真的仓库
// ---------------------------------------------------------------------------
function selfTest() {
  const good = {
    files: {
      'src/accel.rs':
        'pub fn detect_vram() -> VramReading {\n    let p = crate::cuda_probe::probe();\n    todo!()\n}\n' +
        'pub fn detect_machine_device() -> DeviceKind {\n    crate::cuda_probe::device_count()\n}\n' +
        'pub fn detect_compute_capability() -> Option<ComputeCapability> {\n    crate::cuda_probe::compute_capability()\n}\n',
      'src/cuda_probe.rs':
        'pub fn device_count() -> Option<usize> { let _ = result::device::get_count(); None }\n' +
        'pub fn total_mem_bytes() -> Option<u64> { let _ = result::device::total_mem; None }\n' +
        'pub fn compute_capability() -> Option<(u32,u32)> { None }\n',
      'src/nvml_probe.rs': 'pub fn free_mem_bytes() -> Option<u64> { None }\n',
      'src/lib.rs': 'pub mod cuda_probe;\npub mod nvml_probe;\n',
    },
    cargoToml:
      'cudarc = { version = "0.19.10", default-features = false, features = ["std", "driver", "fallback-dynamic-loading"] }\n' +
      'nvml-wrapper = "0.13"\n',
  };

  const cases = [];
  const add = (name, mutate, expectId) => cases.push({ name, mutate, expectId });

  add('基线：十条判据全绿', (s) => s, null);
  add('① 塞回一条 `Command::new("nvidia-smi")`', (s) => ({
    ...s,
    files: { ...s.files, 'src/accel.rs': s.files['src/accel.rs'] + 'Command::new("nvidia-smi");\n' },
  }), '①');
  add('② 塞回一个 `nvidia_smi_candidates()` 标识符', (s) => ({
    ...s,
    files: { ...s.files, 'src/accel.rs': s.files['src/accel.rs'] + 'let _ = nvidia_smi_candidates();\n' },
  }), '②');
  add('③ 塞回一条 `--query-gpu` 查询', (s) => ({
    ...s,
    files: { ...s.files, 'src/accel.rs': s.files['src/accel.rs'] + '// --query-gpu=index\nlet q = "--query-gpu=index";\n' },
  }), '③');
  add('④ 删掉 cuda_probe.rs', (s) => {
    const files = { ...s.files };
    delete files['src/cuda_probe.rs'];
    return { ...s, files };
  }, '④');
  add('⑤ lib.rs 不挂 cuda_probe', (s) => ({
    ...s,
    files: { ...s.files, 'src/lib.rs': 'pub mod nvml_probe;\n' },
  }), '⑤');
  add('⑥ cuda_probe 少一处 driver API（total_mem）', (s) => ({
    ...s,
    files: { ...s.files, 'src/cuda_probe.rs': s.files['src/cuda_probe.rs'].split('total_mem').join('none') },
  }), '⑥');
  add('⑦ 删掉 nvml_probe.rs', (s) => {
    const files = { ...s.files };
    delete files['src/nvml_probe.rs'];
    return { ...s, files };
  }, '⑦');
  add('⑧ detect_vram 不经 cuda_probe', (s) => ({
    ...s,
    files: { ...s.files, 'src/accel.rs': s.files['src/accel.rs'].replace('crate::cuda_probe::probe()', 'read_the_shell()') },
  }), '⑧');
  add('⑨ cudarc 去掉运行时加载特征', (s) => ({
    ...s,
    cargoToml: s.cargoToml.replace('"fallback-dynamic-loading"', '"std"'),
  }), '⑨');
  add('⑩ 悄悄新增一个外部命令', (s) => ({
    ...s,
    files: { ...s.files, 'src/accel.rs': s.files['src/accel.rs'] + 'Command::new("wmic");\n' },
  }), '⑩');

  let bad = 0;
  for (const c of cases) {
    const snap = c.mutate(JSON.parse(JSON.stringify(good)));
    const r = judge(snap);
    let ok;
    if (c.expectId === null) {
      ok = r.violations.length === 0;
    } else {
      ok = r.violations.some((v) => v.startsWith(c.expectId));
    }
    console.log((ok ? '  [PASS] ' : '  [FAIL] ') + c.name);
    if (!ok) {
      bad += 1;
      console.log('         违规：' + JSON.stringify(r.violations));
    }
  }
  console.log('  判据自检：' + (cases.length - bad) + '/' + cases.length);
  if (bad > 0) {
    console.error('❌ 自检没过 ⇒ 闸门自己不可信');
    process.exit(1);
  }
  console.log('✅ 自检通过');
  process.exit(0);
}

if (process.argv.includes('--self-test')) {
  selfTest();
} else {
  const snapshot = readSnapshot(REPO);
  if (!snapshot) {
    console.error('❌ 判不了：读不到 src/ ⇒ ⇒ 这一格**没验成**');
    process.exit(2);
  }
  const r = judge(snapshot);
  for (const p of r.passes) console.log(p);
  for (const v of r.violations) console.error(v);
  console.log(`判据 ${r.passes.length}/${r.total}`);
  if (r.violations.length > 0) {
    console.error(`❌ ${r.violations.length} 条不成立`);
    process.exit(1);
  }
  console.log('✅ 全绿');
  process.exit(0);
}
