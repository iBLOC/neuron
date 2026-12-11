#!/usr/bin/env node
/**
 * check-docs-links.mjs — 文档链接 / 锚点 / 侧栏目标完整性闸
 *
 * 为什么需要它：docs/.vitepress/config.ts 里 ignoreDeadLinks: true
 * （既有配置，为躲构建期瞬时 HTTPS 错误）⇒ VitePress 自带的死链检测
 * **在本站是关闭的** ⇒ npm run build 绿 **不等于** 链接可点。
 * 本脚本补上那一层，并把 slug 规则与 VitePress 1.6.x 对齐
 * （数字开头的标题会加下划线前缀 —— 这是最容易写错的一条；
 *  em dash 与汉字原样保留）。
 *
 * 零依赖（只用 node 内置）。用法：
 *   node scripts/check-docs-links.mjs             # 查全站
 *   node scripts/check-docs-links.mjs --self-test # 自检（变异注入，证明尺子有牙）
 *
 * 退出码：0 = 无问题；1 = 发现问题（逐条列出）；2 = 自身跑不起来（判不了）。
 */
import { readFileSync, readdirSync, existsSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(SCRIPT_DIR, '..');
const DOCS_DIR = resolve(REPO_ROOT, 'docs');
const SRC_EXCLUDE = /(^|[\\/])superpowers([\\/]|$)/;

/* ---------- VitePress 1.6.x 兼容的 slug 规则（与 @mdit-vue/shared 的 slugify 对齐） ---------- */
export function slugify(text) {
  return String(text)
    .normalize('NFKD')
    .replace(/[\u0000-\u001f]/g, '')
    .replace(/[\s~\x60!@#$%^&*()\-_+=[\]{}|\\;:"'\u201c\u201d\u2018\u2019<>,.?/]+/g, '-')
    .replace(/-{2,}/g, '-')
    .replace(/^-+|-+$/g, '')
    .replace(/^(\d)/, '_$1')
    .toLowerCase();
}

/* ---------- 行内标记 → 纯文本 ----------
 * VitePress 是拿标题的**纯文本内容**去 slugify 的，不是原始 markdown。
 * 证据（真产物）：标题「这些数字**不是**什么」→ id「这些数字不是什么」
 * （不是「这些数字-不是-什么」）；而行内代码的**文本**保留
 * （「2.6 ComfyUI controlnet_aux」→ 「_2-6-comfyui-controlnet-aux-…」）。
 */
export function plainText(raw) {
  let t = raw;
  t = t.replace(/\x60([^\x60]*)\x60/g, '$1');
  t = t.replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1');
  t = t.replace(/\[([^\]]*)\]\([^)]*\)/g, '$1');
  t = t.replace(/<[^>]+>/g, '');
  t = t.replace(/\*\*|__|~~/g, '');
  t = t.replace(/(^|\s)\*(?=\S)/g, '$1');
  t = t.replace(/(?<=\S)\*(?=\s|$)/g, '');
  t = t.replace(/\\([\\*\x60_{}[\]()#+\-.!])/g, '$1');
  return t.trim();
}

/* ---------- 文本抽取：去代码围栏 / 行内代码 ---------- */
function stripFences(text) {
  return text.replace(/^([\t ]*)(\x60{3,}|\x7e{3,})[^\n]*\n[\s\S]*?^\1?\2[^\n]*$/gm, '');
}

function stripCode(text) {
  return stripFences(text).replace(/\x60[^\x60\n]*\x60/g, '\x60\x60');
}

export function headingsOf(content) {
  const out = [];
  const seen = new Map();
  // 标题只去代码围栏：**行内代码要保留** —— VitePress 把代码文本计入 slug
  // （例：2.6 ComfyUI `controlnet_aux` → _2-6-comfyui-controlnet-aux-…）
  const lines = stripFences(content).split(/\r?\n/);
  for (const line of lines) {
    const m = /^(#{1,6})\s+(.*?)\s*$/.exec(line);
    if (!m) continue;
    let text = m[2];
    let explicit = null;
    const em = /\{#([^}]+)\}\s*$/.exec(text);
    if (em) {
      explicit = em[1];
      text = text.slice(0, em.index).trim();
    }
    let slug = explicit || slugify(plainText(text));
    const n = seen.get(slug) || 0;
    seen.set(slug, n + 1);
    if (!explicit && n > 0) slug = slug + '-' + n;
    out.push({ slug, text });
  }
  return out;
}

const LINK_RE = /!?\[[^\]]*\]\(([^()\s]+)(?:\s+"[^"]*")?\)/g;

export function linksOf(content) {
  const out = [];
  const clean = stripCode(content);
  LINK_RE.lastIndex = 0;
  let m;
  while ((m = LINK_RE.exec(clean)) !== null) {
    const target = m[1];
    if (/^(https?:|mailto:|tel:|data:|javascript:)/i.test(target)) continue;
    out.push(target);
  }
  return out;
}

/* ---------- 页面解析 ---------- */
export function pageExists(docsDir, target) {
  const clean = target.split('#')[0].split('?')[0];
  if (!clean) return null;
  const tries = [];
  if (clean.startsWith('/')) {
    const p = join(docsDir, clean.replace(/^\/+/, ''));
    tries.push(p + '.md', join(p, 'index.md'));
  } else {
    tries.push(clean);
  }
  for (const t of tries) {
    try {
      if (existsSync(t) && statSync(t).isFile() && t.endsWith('.md')) return t;
    } catch (e) { /* ignore */ }
  }
  return null;
}

/* ---------- 目标解析：内存文件集优先，其次磁盘 ---------- */
function resolveTarget(docsDir, byPath, fromDir, rawTarget) {
  const clean = rawTarget.split('#')[0].split('?')[0];
  if (!clean) return null;
  const candidates = [];
  if (clean.startsWith('/')) {
    const p = join(docsDir, clean.replace(/^\/+/, ''));
    candidates.push(p + '.md', join(p, 'index.md'));
  } else {
    const p = resolve(fromDir, clean);
    if (p.endsWith('.md')) candidates.push(p);
    else candidates.push(p + '.md', join(p, 'index.md'), p);
  }
  for (const c of candidates) {
    if (byPath.has(c)) return c;
    try {
      if (existsSync(c) && statSync(c).isFile() && c.endsWith('.md')) return c;
    } catch (e) { /* ignore */ }
  }
  return null;
}

/* ---------- 核心检查（纯函数，便于自检注入） ---------- */
export function checkDocs(docsDir, files) {
  const issues = [];
  const byPath = new Map();
  for (const f of files) byPath.set(f.path, f.content);
  const anchorsOf = (path) => {
    const c = byPath.get(path);
    if (c === undefined) return null;
    return new Set(headingsOf(c).map((h) => h.slug));
  };

  for (const f of files) {
    const dir = dirname(f.path);
    for (const target of linksOf(f.content)) {
      const hashAt = target.indexOf('#');
      const rawPath = hashAt === -1 ? target : target.slice(0, hashAt);
      const rawAnchor = hashAt === -1 ? null : decodeURIComponent(target.slice(hashAt + 1));
      if (rawPath === '') {
        if (rawAnchor === null) continue;
        const set = anchorsOf(f.path);
        if (set && !set.has(rawAnchor)) {
          issues.push({ kind: 'dead-anchor', file: f.path, target, detail: '同文件锚点不存在' });
        }
        continue;
      }
      const targetPath = resolveTarget(docsDir, byPath, dir, rawPath);
      if (!targetPath) {
        issues.push({ kind: 'dead-link', file: f.path, target, detail: '目标 md 不存在' });
        continue;
      }
      if (rawAnchor !== null && rawAnchor !== '') {
        const set = anchorsOf(targetPath);
        if (set && !set.has(rawAnchor)) {
          issues.push({ kind: 'dead-anchor', file: f.path, target, detail: '目标文件里没有这个锚点' });
        }
      }
    }
  }
  return issues;
}

/* ---------- 侧栏目标（config.ts 的 link 条目） ---------- */
export function checkSidebar(docsDir, configPath) {
  const issues = [];
  if (!existsSync(configPath)) return issues;
  const src = readFileSync(configPath, 'utf8');
  const re = /link:\s*'([^']+)'/g;
  let m;
  while ((m = re.exec(src)) !== null) {
    const link = m[1];
    if (!link.startsWith('/')) continue;
    const p = join(docsDir, link.replace(/^\/+/, ''));
    const ok = existsSync(p + '.md') || existsSync(join(p, 'index.md'));
    if (!ok) issues.push({ kind: 'dead-sidebar', file: configPath, target: link, detail: '侧栏指向的页面不存在' });
  }
  return issues;
}

/* ---------- 收集文件 ---------- */
export function collectDocs(docsDir) {
  const out = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      if (name === 'node_modules' || name === '.vitepress' || name === 'dist') continue;
      const full = join(dir, name);
      const st = statSync(full);
      if (st.isDirectory()) {
        if (SRC_EXCLUDE.test(full)) continue;
        walk(full);
      } else if (name.endsWith('.md')) {
        out.push({ path: full, content: readFileSync(full, 'utf8') });
      }
    }
  };
  walk(docsDir);
  return out;
}

/* ---------- 自检：变异注入，证明尺子有牙 ---------- */
function selfTest() {
  const failures = [];
  const docsDir = DOCS_DIR;
  const A = join(docsDir, 'a.md');
  const B = join(docsDir, 'b.md');

  const c1 = checkDocs(docsDir, [{ path: A, content: '# A\n\n[x](./b.md)\n' }]);
  if (!c1.some((i) => i.kind === 'dead-link')) failures.push('1 死链未被检出');

  const c2 = checkDocs(docsDir, [
    { path: A, content: '# A\n\n[1](#5-conf)\n' },
    { path: B, content: '## 5. Conf\n' },
  ]);
  if (!c2.some((i) => i.kind === 'dead-anchor')) failures.push('2 死锚点未被检出（真 id 应为 _5-conf）');

  const c3 = checkDocs(docsDir, [
    { path: A, content: '# A\n\n[1](./b.md#_5-conf)\n' },
    { path: B, content: '## 5. Conf\n' },
  ]);
  if (c3.length !== 0) failures.push('3 正确锚点被误报：' + JSON.stringify(c3));

  const cases = [
    ['5. Conf', '_5-conf'],
    ['9. 映射表', '_9-映射表'],
    ['Design goal', 'design-goal'],
    ['2.2 DWPose —— 133 点的全身模型', '_2-2-dwpose-——-133-点的全身模型'],
  ];
  for (const c of cases) {
    const got = slugify(c[0]);
    if (got !== c[1]) failures.push('4 slugify(' + c[0] + ') = ' + JSON.stringify(got) + '，期望 ' + JSON.stringify(c[1]));
  }

  if (!Array.isArray(checkSidebar(docsDir, join(docsDir, '.vitepress', 'config.ts')))) {
    failures.push('5 侧栏检查没跑起来');
  }
  if (failures.length) {
    console.error('自检失败：');
    for (const f of failures) console.error('  ' + f);
    return 2;
  }
  console.log('自检 5/5 通过（死链 / 死锚点 / 无误报 / slugify 规则 / 侧栏检查）');
  return 0;
}

/* ---------- 已知基线债（既有缺陷，不是本刀引入） ----------
 * 站点的 VitePress 关掉了死链检测（ignoreDeadLinks: true）⇒ 这些问题
 * 在 build 里从来不会变红。记在这里，是为了让闸在「有据可查」的前提下
 * 仍然绿：新问题一律判红，基线问题原样列出并写明原因。
 */
const KNOWN_BASELINE = new Map([
  ['dead-link|docs/concepts/capabilities.md|../superpowers/specs/2026-09-24-laya-decision.md',
    'laya spec 文件从未进仓（docs/superpowers/specs 只有 4 个文件），且 superpowers 目录被 VitePress srcExclude 排除 ⇒ 站内本就不渲染 ⇒ 链接没人发现'],
  ['dead-link|docs/concepts/engines.md|../superpowers/specs/2026-09-24-laya-decision.md',
    '同上'],
  ['dead-link|docs/reference/api.md|../superpowers/specs/2026-09-24-laya-decision.md',
    '同上'],
  ['dead-link|docs/zh/concepts/capabilities.md|../../superpowers/specs/2026-09-24-laya-decision.md',
    '同上'],
  ['dead-link|docs/zh/concepts/engines.md|../../superpowers/specs/2026-09-24-laya-decision.md',
    '同上'],
  ['dead-link|docs/zh/reference/api.md|../../superpowers/specs/2026-09-24-laya-decision.md',
    '同上'],
  ['dead-anchor|docs/reference/api.md|/howto/vision-tasks#streammind-gate',
    '真锚点是 streammind-gate-mage-vl（标题「StreamMind gate (Mage-VL)」）'],
  ['dead-anchor|docs/zh/concepts/capabilities.md|/zh/howto/vision-tasks#streammind-gate',
    '同上'],
  ['dead-anchor|docs/zh/reference/api.md|/zh/howto/vision-tasks#streammind-gate',
    '同上'],
  ['dead-anchor|docs/zh/concepts/engines.md|#gpu-代数-老卡能做什么-不能做什么',
    '真锚点含全角顿号：gpu-代数-老卡能做什么、不能做什么'],
]);

function baselineKey(i) {
  return i.kind + '|' + relative(REPO_ROOT, i.file).replace(/\\/g, '/') + '|' + i.target;
}

function main() {
  const argv = process.argv.slice(2);
  if (argv.includes('--self-test')) {
    process.exit(selfTest());
  }
  if (!existsSync(DOCS_DIR)) {
    console.error('判不了：找不到 docs 目录（' + DOCS_DIR + '）');
    process.exit(2);
  }
  const files = collectDocs(DOCS_DIR);
  const issues = checkDocs(DOCS_DIR, files).concat(
    checkSidebar(DOCS_DIR, join(DOCS_DIR, '.vitepress', 'config.ts')),
  );
  const known = [];
  const fresh = [];
  for (const i of issues) {
    const k = baselineKey(i);
    if (KNOWN_BASELINE.has(k)) known.push(i);
    else fresh.push(i);
  }
  if (known.length) {
    console.log('已知基线债（既有缺陷，非本次引入）：' + known.length + ' 条');
    for (const i of known) {
      console.log('  [' + i.kind + '] ' + relative(REPO_ROOT, i.file) + ' -> ' + i.target);
      console.log('      原因：' + KNOWN_BASELINE.get(baselineKey(i)));
    }
  }
  if (fresh.length === 0) {
    console.log('docs 链接闸：' + files.length + ' 个 md，0 个新问题（已知基线 ' + known.length + ' 条已记账）。');
    process.exit(0);
  }
  console.error('docs 链接闸：发现 ' + fresh.length + ' 个新问题：');
  for (const i of fresh) {
    console.error('  [' + i.kind + '] ' + relative(REPO_ROOT, i.file) + ' -> ' + i.target + '（' + i.detail + '）');
  }
  process.exit(1);
}

// 只有被直接执行时才跑闸；被 import（自检 / 修复器）时不跑。
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
