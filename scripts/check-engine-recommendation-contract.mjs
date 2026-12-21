#!/usr/bin/env node
// [neuron:recommendation] **最优引擎推荐面**契约闸。
//
// 闸的是**八件事**：
//
//   ❶ **面不许漂** —— 路由、契约版本、artifact schema 三样必须同时在
//      代码里（`/v1/engines/recommendation` ＋ `neuron.models.engine-recommendation/1`
//      ＋ `neuron.engine-recommendation/1`）⇒ ⇒ 文档改了而代码没改 ⇒ ⇒ 闸红。
//
//   ❷ **推荐只从有真读数的候选里选**（不许假绿）—— artifact 的每一条都必须
//      至少有一个候选带 `tok_per_s_p50`；**不可用的候选不许带速度读数**；
//      推荐的那一格必须**在候选表里**。
//
//   ❸ **版本戳四件套** —— 平台（os/arch）、**产出那一轮的 neuron commit**、
//      引擎版本、bench run id，四样都得在 ⇒ ⇒ 版本一动就能认出「该重测」。
//
//   ❹ **空构建指纹不许被说成「变了」** —— 产出时没记指纹 ⇒ ⇒ 面上必须报
//      `neuron_build_unknown`（**判不了**）⇒ ⇒ 代码里少了那条判定 ⇒ ⇒ 闸红。
//
//   ❺ **平台结论分列** —— 条目的 platform 必须与平台戳的 os 一致；条目 id 必须
//      以 `platform:channel:model` 开头 ⇒ ⇒ Android 与 Windows 不合并。
//
//   ❻ **两版文档都要写着面与 artifact 路径** —— 照中文版实现的那一端客户端
//      照样会踩空 ⇒ ⇒ 两版不许漂。
//
//   ❼ **人读那份与程序读那份不许漂** —— 生成的 markdown 片段必须列着 artifact
//      里的每一条 id。
//
//   ❽ **未跑清单在报告里** —— 没跑成的格要逐条写明原因。
//
//   ❾ **「判不了」必须说出来** —— 产出时**没记**的东西（构建指纹／权重件身份）
//      一律不许被当成「没变」⇒ ⇒ 面上必须给出「判不了」那一种判定
//      （`neuron_build_unknown`／`weight_unknown`）⇒ ⇒ 少一种 ⇒ ⇒ 闸红。
//
// 用法：
//   node scripts/check-engine-recommendation-contract.mjs
//   node scripts/check-engine-recommendation-contract.mjs --selftest   # 证明这闸能红
//
// 退出码：0 = 全绿，1 = 有违规（逐条报出来），2 = 用法错。

import { readFileSync, existsSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");

export const CONTRACT = "neuron.models.engine-recommendation/1";
export const SCHEMA = "neuron.engine-recommendation/1";
export const ROUTE = "/v1/engines/recommendation";

const PATHS = {
  server: "src/server/mod.rs",
  rec: "src/models/recommendation.rs",
  artifact: "docs/benchmarks/data/recommendations/recommendations.json",
  generated: "docs/benchmarks/data/recommendations/recommendations.md",
  docEn: "docs/benchmarks/index.md",
  docZh: "docs/zh/benchmarks/index.md",
  report: "docs/benchmarks/engine-recommendation-v1.md",
};

/** 把仓里那几个文件读进来（**纯文本** ⇒ ⇒ 自检可以在内存里改）。 */
export function loadFiles() {
  const files = new Map();
  for (const [key, rel] of Object.entries(PATHS)) {
    const abs = resolve(REPO, rel);
    files.set(key, existsSync(abs) ? readFileSync(abs, "utf8") : null);
  }
  return files;
}

function artifactOf(files) {
  const raw = files.get("artifact");
  if (!raw) return null;
  try {
    return JSON.parse(raw);
  } catch {
    return null;
  }
}

/** ❶ 面不许漂 */
export function checkSurface(files) {
  const bad = [];
  const server = files.get("server") || "";
  const rec = files.get("rec") || "";
  if (!server.includes(ROUTE)) bad.push("❶ 服务器没注册路由 " + ROUTE);
  if (!rec.includes(CONTRACT)) bad.push("❶ 推荐面代码里没有契约版本 " + CONTRACT);
  if (!rec.includes(SCHEMA)) bad.push("❶ 推荐面代码里没有 artifact schema " + SCHEMA);
  return bad;
}

/** ❷ 推荐只从有真读数的候选里选 */
export function checkSelectable(files) {
  const bad = [];
  const a = artifactOf(files);
  if (!a) {
    bad.push("❷ artifact 读不到或不是合法 JSON");
    return bad;
  }
  if (a.schema !== SCHEMA) bad.push("❷ artifact 的 schema 不是 " + SCHEMA);
  if (!Array.isArray(a.entries) || a.entries.length === 0) {
    bad.push("❷ artifact 里一条推荐都没有（不许空着交付）");
    return bad;
  }
  for (const e of a.entries) {
    const id = e.id || "?";
    const cands = Array.isArray(e.candidates) ? e.candidates : [];
    if (cands.length === 0) {
      bad.push("❷ " + id + "：候选表是空的");
      continue;
    }
    if (!cands.some((c) => typeof c.tok_per_s_p50 === "number")) {
      bad.push("❷ " + id + "：没有一个候选带真读数（不许假绿）");
    }
    const win = cands.find((c) => c.cell_id === (e.recommended || {}).evidence_cell);
    if (!win) bad.push("❷ " + id + "：推荐的那一格不在候选表里");
    if (win && ["mismatch", "fail", "error"].includes(String(win.correctness))) {
      bad.push("❷ " + id + "：推荐的那一格没答对（correctness=" + win.correctness + "）");
    }
    for (const c of cands) {
      if (c.availability === "unavailable" && typeof c.tok_per_s_p50 === "number") {
        bad.push("❷ " + id + "：不可用的候选却带着速度读数（" + c.cell_id + "）");
      }
    }
  }
  return bad;
}

/** ❸ 版本戳四件套 */
export function checkVersionStamp(files) {
  const bad = [];
  const a = artifactOf(files);
  if (!a || !Array.isArray(a.entries)) return bad;
  for (const e of a.entries) {
    const id = e.id || "?";
    const s = e.version_stamp || {};
    const p = s.platform || {};
    const n = s.neuron || {};
    const b = s.bench || {};
    if (!p.os || !p.arch) bad.push("❸ " + id + "：平台戳缺 os/arch");
    if (!n.commit) bad.push("❸ " + id + "：缺产出那一轮的 neuron commit");
    if (!s.engines || Object.keys(s.engines).length === 0) bad.push("❸ " + id + "：缺引擎版本");
    if (!b.run_id) bad.push("❸ " + id + "：缺 bench run id");
  }
  return bad;
}

/** ❹ 空构建指纹不许被说成「变了」 */
export function checkUnknownFingerprint(files) {
  const bad = [];
  const rec = files.get("rec") || "";
  if (!rec.includes("neuron_build_unknown")) {
    bad.push("❹ 推荐面代码里没有 `neuron_build_unknown` 那条判定（空指纹会被说成「变了」）");
  }
  const a = artifactOf(files);
  if (a && Array.isArray(a.entries)) {
    for (const e of a.entries) {
      const fp = ((e.version_stamp || {}).neuron || {}).build_fingerprint;
      if (fp === undefined || fp === null) {
        bad.push("❹ " + (e.id || "?") + "：构建指纹缺字段（要么给真值，要么给空串表示「没记」）");
      }
    }
  }
  return bad;
}

/** ❺ 平台结论分列 */
export function checkPlatformSplit(files) {
  const bad = [];
  const a = artifactOf(files);
  if (!a || !Array.isArray(a.entries)) return bad;
  for (const e of a.entries) {
    const id = e.id || "?";
    const os = (((e.version_stamp || {}).platform || {}).os) || null;
    if (os !== e.platform) bad.push("❺ " + id + "：平台戳的 os 与条目平台对不上");
    if (!String(id).startsWith(String(e.platform) + ":")) {
      bad.push("❺ " + id + "：条目 id 必须以 platform:channel:model 开头");
    }
  }
  return bad;
}

/** ❻ 两版文档都要写着面与 artifact 路径 */
export function checkDocs(files) {
  const bad = [];
  for (const key of ["docEn", "docZh"]) {
    const text = files.get(key) || "";
    if (!text.includes(ROUTE)) bad.push("❻ " + PATHS[key] + " 没写面路径 " + ROUTE);
    if (!text.includes("recommendations.json")) bad.push("❻ " + PATHS[key] + " 没写 artifact 路径 recommendations.json");
  }
  return bad;
}

/** ❼ 人读那份与程序读那份不许漂 */
export function checkGeneratedMd(files) {
  const bad = [];
  const md = files.get("generated");
  if (!md) {
    bad.push("❼ 生成的 markdown 片段不在（docs/benchmarks/data/recommendations/recommendations.md）");
    return bad;
  }
  const a = artifactOf(files);
  if (!a || !Array.isArray(a.entries)) return bad;
  for (const e of a.entries) {
    if (!md.includes(String(e.id))) bad.push("❼ 生成的 markdown 里没有 " + e.id + "（人读那份与程序读那份漂了）");
  }
  return bad;
}

/** ❽ 未跑清单在报告里 */
export function checkUnrunList(files) {
  const bad = [];
  const report = files.get("report") || "";
  if (!report.includes("not** run") && !report.includes("not run")) {
    bad.push("❽ 报告里没有「未跑」那一节（没跑成的格必须逐条写明原因）");
  }
  if (!report.includes("desktop-cpu")) {
    bad.push("❽ 报告里没提桌面 CPU 那一对未跑的格");
  }
  return bad;
}

/** ❾ 「判不了」必须说出来 —— 产出时没记的东西不许被当成「没变」 */
export function checkUnknownKinds(files) {
  const bad = [];
  const rec = files.get("rec") || "";
  for (const k of [
    "neuron_build_changed",
    "platform_changed",
    "weight_changed",
    "neuron_build_unknown",
    "weight_unknown",
  ]) {
    if (!rec.includes('"kind": "' + k + '"')) {
      bad.push("❾ 面上的过期判定清单里少了 " + k + "（五样都要在）");
    }
  }
  if (!rec.includes("WeightCheck::Unrecorded")) {
    bad.push("❾ 代码里没有「产出时没记权重件身份」的分支 ⇒ ⇒ 那一格会被当成『没变』⇒ ⇒ 假绿");
  }
  return bad;
}

export function checkAll(files) {
  return [
    ...checkSurface(files),
    ...checkSelectable(files),
    ...checkVersionStamp(files),
    ...checkUnknownFingerprint(files),
    ...checkPlatformSplit(files),
    ...checkDocs(files),
    ...checkGeneratedMd(files),
    ...checkUnrunList(files),
    ...checkUnknownKinds(files),
  ];
}

// ── 自检：每条规则都要能红 ────────────────────────────────

function cloneFiles(files) {
  const out = new Map();
  for (const [k, v] of files.entries()) out.set(k, v);
  return out;
}

function withArtifact(files, mutate) {
  const a = artifactOf(files);
  if (!a) return files;
  mutate(a);
  const next = cloneFiles(files);
  next.set("artifact", JSON.stringify(a, null, 2));
  return next;
}

/** 每条规则一个变异探针 ⇒ ⇒ 证明这闸**不是恒绿的假读数**。 */
export function selftest(files) {
  const probes = [];

  probes.push({
    name: "服务器把路由删了",
    expect: (f) => checkSurface(f).length > 0,
    mutate: () => {
      const f = cloneFiles(files);
      f.set("server", (f.get("server") || "").replace(ROUTE, "/v1/engines/gone"));
      return f;
    },
  });

  probes.push({
    name: "artifact 被清空",
    expect: (f) => checkSelectable(f).length > 0,
    mutate: () => withArtifact(files, (a) => { a.entries = []; }),
  });

  probes.push({
    name: "所有候选都没了读数",
    expect: (f) => checkSelectable(f).length > 0,
    mutate: () =>
      withArtifact(files, (a) => {
        for (const e of a.entries) for (const c of e.candidates || []) c.tok_per_s_p50 = null;
      }),
  });

  probes.push({
    name: "不可用的候选被塞了速度读数",
    expect: (f) => checkSelectable(f).length > 0,
    mutate: () =>
      withArtifact(files, (a) => {
        const e = a.entries[0];
        if (e && e.candidates && e.candidates[0]) {
          e.candidates[0].availability = "unavailable";
          e.candidates[0].tok_per_s_p50 = 12.34;
        }
      }),
  });

  probes.push({
    name: "推荐的那一格被改成答错",
    expect: (f) => checkSelectable(f).length > 0,
    mutate: () =>
      withArtifact(files, (a) => {
        const e = a.entries[0];
        const win = e && e.candidates && e.candidates.find((c) => c.cell_id === (e.recommended || {}).evidence_cell);
        if (win) win.correctness = "mismatch";
      }),
  });

  probes.push({
    name: "版本戳的 neuron commit 被删",
    expect: (f) => checkVersionStamp(f).length > 0,
    mutate: () =>
      withArtifact(files, (a) => {
        for (const e of a.entries) if (e.version_stamp && e.version_stamp.neuron) delete e.version_stamp.neuron.commit;
      }),
  });

  probes.push({
    name: "空指纹那条判定被删",
    expect: (f) => checkUnknownFingerprint(f).length > 0,
    mutate: () => {
      const f = cloneFiles(files);
      // ⚠️ **全量替换**（`replace` 只换第一处 ⇒ ⇒ 另一处还在 ⇒ ⇒ 闸抓不住）
      f.set("rec", (f.get("rec") || "").split("neuron_build_unknown").join("neuron_build_XXX"));
      return f;
    },
  });

  probes.push({
    name: "平台结论被合并（platform 与平台戳对不上）",
    expect: (f) => checkPlatformSplit(f).length > 0,
    mutate: () =>
      withArtifact(files, (a) => {
        if (a.entries[0]) a.entries[0].platform = "merged-platform";
      }),
  });

  probes.push({
    name: "中文文档漏了 artifact 路径",
    expect: (f) => checkDocs(f).length > 0,
    mutate: () => {
      const f = cloneFiles(files);
      f.set("docZh", (f.get("docZh") || "").replace("recommendations.json", "recommendations.txt"));
      return f;
    },
  });

  probes.push({
    name: "人读那份少了一条 id",
    expect: (f) => checkGeneratedMd(f).length > 0,
    mutate: () => {
      const f = cloneFiles(files);
      const md = f.get("generated") || "";
      const a = artifactOf(files);
      if (a && a.entries && a.entries[0]) f.set("generated", md.split(a.entries[0].id).join("removed-entry"));
      return f;
    },
  });

  probes.push({
    name: "报告里的未跑清单被删",
    expect: (f) => checkUnrunList(f).length > 0,
    mutate: () => {
      const f = cloneFiles(files);
      const rep = f.get("report") || "";
      f.set("report", rep.split("not** run").join("done** run").split("desktop-cpu").join("desktop-gpu"));
      return f;
    },
  });

  probes.push({
    name: "面上的「判不了」少了一种（weight_unknown 被删）",
    expect: (f) => checkUnknownKinds(f).length > 0,
    mutate: () => {
      const f = cloneFiles(files);
      f.set("rec", (f.get("rec") || "").split('"kind": "weight_unknown"').join('"kind": "weight_gone"'));
      return f;
    },
  });

  const base = checkAll(files);
  const results = [];
  if (base.length > 0) {
    results.push({ name: "基线（未变异）就该是绿的", ok: false, detail: base.join("｜") });
  } else {
    results.push({ name: "基线（未变异）是绿的", ok: true, detail: "" });
  }
  for (const p of probes) {
    const f = p.mutate();
    const v = p.expect(f);
    results.push({ name: p.name, ok: v, detail: v ? "已变红" : "**没红**（这闸抓不住这一条）" });
  }
  return results;
}

function main() {
  const args = process.argv.slice(2);
  const self = args.includes("--selftest");
  if (args.some((a) => a !== "--selftest")) {
    console.error("用法：node scripts/check-engine-recommendation-contract.mjs [--selftest]");
    process.exit(2);
  }
  const files = loadFiles();
  if (self) {
    const results = selftest(files);
    let failed = 0;
    for (const r of results) {
      if (!r.ok) failed++;
      console.log((r.ok ? "✅" : "❌") + " " + r.name + (r.detail ? " —— " + r.detail : ""));
    }
    console.log("");
    console.log((failed === 0 ? "✅ 自检全绿" : "❌ 自检有 " + failed + " 条没过") + "（" + results.length + " 条）");
    process.exit(failed === 0 ? 0 : 1);
  }
  const bad = checkAll(files);
  if (bad.length > 0) {
    console.error("❌ 契约闸判红（" + bad.length + " 条）：");
    for (const b of bad) console.error("  · " + b);
    process.exit(1);
  }
  console.log("✅ 推荐面契约闸全绿");
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
