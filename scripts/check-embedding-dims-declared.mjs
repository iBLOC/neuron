#!/usr/bin/env node
// [neuron:embedding-dims] **向量维数声明**的契约闸。
//
// 闸的是**六件事**：
//
//   ❶ **实测过的必须写着** —— 三枚真机实测过的 BERT 族（`all-minilm-l6-v2`
//      ／`bge-base-en-v1.5`／`e5-base-v2`）必须各自声明**实测读回**的向量长度
//      ⇒ ⇒ 少了或值不对 ⇒ ⇒ 闸红。
//
//   ❷ **没测过的必须留空** —— `gte-base` 至今**未实测** ⇒ ⇒ 必须**没有**声明
//      （空＝没说）⇒ ⇒ 谁给它填一个标称值 ⇒ ⇒ 闸红。
//
//   ❸ **每个实测值必须带出处** —— 声明旁必须写明**实测日期** ＋ **实测端点**
//      ⇒ ⇒ 防「塞一个没有出处的数字」。
//
//   ❹ **既有的两枚不许消失** —— `embeddinggemma-2`＝768、`wemm-embedding-2b`
//      ＝2048 是上一刀定下的 ⇒ ⇒ 顺手删掉 ⇒ ⇒ 闸红。
//
//   ❺ **空必须是 `None` 不是 0** —— 返回类型必须仍是 `Option<u32>`
//      ⇒ ⇒ 「0 维」与「没说」不是一回事 ⇒ ⇒ 类型被改 ⇒ ⇒ 闸红。
//
//   ❻ **声明必须真的上线** —— 目录面（可得面／盘上事实两处）必须真的调
//      `model_embedding_dimensions` ⇒ ⇒ 声明了却没吐出去 ⇒ ⇒ 闸红。
//
// 用法：
//   node scripts/check-embedding-dims-declared.mjs
//   node scripts/check-embedding-dims-declared.mjs --selftest   # 证明这闸能红
//
// 退出码：0 = 全绿，1 = 有违规（逐条报出来），2 = 用法错。

import { readFileSync, existsSync, mkdtempSync, writeFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");

const REL = {
  supported: "src/models/supported.rs",
  contract: "src/models/contract.rs",
};

// ⚠️ 实测过的三枚 ⇒ 期望值＝**那次真机跑出来的向量长度**（不是标称值）。
const MEASURED = {
  "all-minilm-l6-v2": 384,
  "bge-base-en-v1.5": 768,
  "e5-base-v2": 768,
};
// ⚠️ 未实测的那一枚 ⇒ 必须**没有**声明（空＝没说）。
const UNMEASURED = ["gte-base"];
// ⚠️ 上一刀定下的两枚 ⇒ 不许消失。
const PREEXISTING = { "embeddinggemma-2": 768, "wemm-embedding-2b": 2048 };
// ⚠️ 实测出处必须同时出现这两样（日期 ＋ 端点）⇒ ⇒ 缺一 ⇒ ⇒ 闸红。
const PROVENANCE = ["2026-12-21", "/v1/embeddings"];

/** ⚠️ 行尾归一 —— 仓里是 CRLF ⇒ ⇒ 判据与变异都按 LF 走 ⇒ ⇒ 不被行尾坑。 */
const norm = (s) => s.replace(/\r\n/g, "\n");

/** 取函数体（到下一个顶格 `}` 为止）⇒ ⇒ 判据只认这一段。 */
function functionBody(src, name) {
  const at = src.indexOf("pub fn " + name);
  if (at < 0) return null;
  const end = src.indexOf("\n}\n", at);
  return src.slice(at, end < 0 ? src.length : end + 3);
}

/** 解析声明表 ⇒ ⇒ { arms: Map<model, {value, comment}>, retType }。 */
export function parseDims(src) {
  const body = functionBody(norm(src), "model_embedding_dimensions");
  if (!body) return null;
  const arms = new Map();
  let pending = [];
  for (const raw of body.split("\n")) {
    const t = raw.trim();
    if (t.startsWith("//")) { pending.push(t); continue; }
    const m = /^"([^"]+)"\s*=>\s*Some\((\d+)\)[:,]?$/.exec(t);
    if (m) { arms.set(m[1], { value: Number(m[2]), comment: pending.join("\n") }); pending = []; continue; }
    if (t === "_ => None," || t === "") { pending = []; continue; }
    pending = [];
  }
  const sig = /pub fn model_embedding_dimensions\(model_id: &str\) -> (Option<\w+>)/.exec(body);
  return { arms, retType: sig ? sig[1] : null, body };
}

/** 可得面（available_surface，**客户端读的那张面**）里带 dimensions 的条目数。 */
function availableSurfaceCalls(src) {
  const at = src.indexOf("pub fn available_surface");
  if (at < 0) return -1;
  const end = src.indexOf("\n}\n", at);
  const body = src.slice(at, end < 0 ? src.length : end + 3);
  return body.split("\"dimensions\": super::supported::model_embedding_dimensions(").length - 1;
}

/** 只把**可得面**里那一处 dimensions 换成 null（变异探针用）。 */
function availMut(src) {
  const at = src.indexOf("pub fn available_surface");
  if (at < 0) return src;
  return src.slice(0, at) + src.slice(at).replace("\"dimensions\": super::supported::model_embedding_dimensions(bare),", "\"dimensions\": Value::Null,");
}

export function checkDims(root) {
  const findings = [];
  const add = (rule, msg) => findings.push({ rule, msg });
  const sPath = join(root, REL.supported);
  const cPath = join(root, REL.contract);
  if (!existsSync(sPath)) { add("D0", "缺 " + REL.supported + " ⇒ ⇒ 判不了"); return findings; }
  const sSrc = norm(readFileSync(sPath, "utf8"));
  const parsed = parseDims(sSrc);
  if (!parsed) { add("D0", "读不到 model_embedding_dimensions ⇒ ⇒ 判不了"); return findings; }
  const arms = parsed.arms;

  // ❶ 实测过的三枚必须声明各自的实测值。
  for (const [model, want] of Object.entries(MEASURED)) {
    const arm = arms.get(model);
    if (!arm) { add("D1", model + "：已真机实测（2026-12-21）却**没有**声明向量维数 ⇒ ⇒ 目录面会说「没说」"); continue; }
    if (arm.value !== want) add("D1", model + "：声明的是 " + arm.value + "，实测读回的是 " + want + " ⇒ ⇒ 值与实测不符");
  }

  // ❷ 没测过的必须留空。
  for (const model of UNMEASURED) {
    if (arms.has(model)) add("D2", model + "：**未实测**却声明了 " + arms.get(model).value + " ⇒ ⇒ 「没说」被拍成了数");
  }

  // ❸ 每个实测值必须带出处。
  for (const model of Object.keys(MEASURED)) {
    const arm = arms.get(model);
    if (!arm) continue;
    const c = arm.comment || "";
    const missing = PROVENANCE.filter((p) => !c.includes(p));
    if (missing.length) add("D3", model + "：实测声明旁缺出处 " + missing.join(" ／ ") + " ⇒ ⇒ 这个数字没有来源");
  }

  // ❹ 既有的两枚不许消失。
  for (const [model, want] of Object.entries(PREEXISTING)) {
    const arm = arms.get(model);
    if (!arm) { add("D4", model + "：上一刀定下的声明不见了 ⇒ ⇒ 目录面凭空少一格"); continue; }
    if (arm.value !== want) add("D4", model + "：上一刀定的是 " + want + "，现在是 " + arm.value);
  }

  // ❺ 返回类型必须仍是 Option<u32>（空＝没说，不是 0）。
  if (parsed.retType !== "Option<u32>") add("D5", "返回类型是 " + (parsed.retType || "读不到") + " ⇒ ⇒ 「没说」与「0 维」必须分得开");

  // ❻ 声明必须真的上线 —— **两张面都要**：支持面（目录面）**与**可得面
  //    （**客户端读的那张**）⇒ ⇒ 只有一张有 ⇒ ⇒ 客户端就还是只能猜向量维数。
  if (!existsSync(cPath)) { add("D6", "缺 " + REL.contract + " ⇒ ⇒ 判不了"); return findings; }
  const cSrc = norm(readFileSync(cPath, "utf8"));
  const calls = cSrc.split("\"dimensions\": super::supported::model_embedding_dimensions(").length - 1;
  const nulls = cSrc.split("\"dimensions\": Value::Null").length - 1;
  const avail = availableSurfaceCalls(cSrc);
  if (calls < 4) add("D6", "整个目录面只有 " + calls + " 处真的调 model_embedding_dimensions（应为 4：支持面 2 ＋ 可得面 2）⇒ ⇒ 声明吐不到某一张面上");
  if (avail < 2) add("D6", "可得面（available_surface，**客户端读的那张**）只有 " + avail + " 处带 dimensions（应为 2）⇒ ⇒ 客户端还是只能猜向量维数");
  if (nulls !== 1) add("D6", "\"dimensions\": Value::Null 有 " + nulls + " 处（应为 1：只有「明确不支持」那一族是 null）");

  return findings;
}

function report(findings, label) {
  if (!findings.length) { console.log("✅ " + label + "：向量维数声明全绿"); return 0; }
  console.log("❌ " + label + "：发现 " + findings.length + " 条问题");
  for (const f of findings) console.log("   · [" + f.rule + "] " + f.msg);
  return 1;
}

function selftest() {
  const sSrc = norm(readFileSync(join(REPO, REL.supported), "utf8"));
  const cSrc = norm(readFileSync(join(REPO, REL.contract), "utf8"));
  const base = mkdtempSync(join(tmpdir(), "neuron-dims-"));
  mkdirSync(join(base, "src", "models"), { recursive: true });
  const mk = (s, c) => {
    writeFileSync(join(base, REL.supported), s, "utf8");
    writeFileSync(join(base, REL.contract), c, "utf8");
  };
  const cases = [
    { name: "正控：原文件 ⇒ ⇒ 绿", s: sSrc, c: cSrc, expect: 0, rule: null },
    { name: "变异 ❶：实测值被改（384→512）⇒ ⇒ 红", s: sSrc.replace("\"all-minilm-l6-v2\" => Some(384)", "\"all-minilm-l6-v2\" => Some(512)"), c: cSrc, expect: 1, rule: "D1" },
    { name: "变异 ❷：未实测的 gte-base 被填上 ⇒ ⇒ 红", s: sSrc.replace("        \"wemm-embedding-2b\" => Some(2048),\n", "        \"wemm-embedding-2b\" => Some(2048),\n        \"gte-base\" => Some(768),\n"), c: cSrc, expect: 1, rule: "D2" },
    { name: "变异 ❸：实测出处被抹掉 ⇒ ⇒ 红", s: sSrc.replace("（2026-12-21）：脑面 `POST /v1/embeddings`、", "："), c: cSrc, expect: 1, rule: "D3" },
    { name: "变异 ❹：既有两枚之一被删 ⇒ ⇒ 红", s: sSrc.replace("        \"wemm-embedding-2b\" => Some(2048),\n", ""), c: cSrc, expect: 1, rule: "D4" },
    { name: "变异 ❺：返回类型被改成 Option<i64> ⇒ ⇒ 红", s: sSrc.replace("pub fn model_embedding_dimensions(model_id: &str) -> Option<u32>", "pub fn model_embedding_dimensions(model_id: &str) -> Option<i64>"), c: cSrc, expect: 1, rule: "D5" },
    { name: "变异 ❻：目录面不再调它 ⇒ ⇒ 红", s: sSrc, c: cSrc.replace("\"dimensions\": super::supported::model_embedding_dimensions(bare)", "\"dimensions\": Value::Null"), expect: 1, rule: "D6" },
    { name: "变异 ❼：**可得面**不再带 dimensions ⇒ ⇒ 红", s: sSrc, c: availMut(cSrc), expect: 1, rule: "D6" },
  ];
  let bad = 0;
  for (const cs of cases) {
    mk(cs.s, cs.c);
    const f = checkDims(base);
    const code = f.length ? 1 : 0;
    const ruleHit = cs.rule ? f.some((x) => x.rule === cs.rule) : true;
    const ok = code === cs.expect && ruleHit;
    if (!ok) bad++;
    console.log((ok ? "  ✅ " : "  ❌ ") + cs.name + "（实得 " + code + "，命中 " + (cs.rule || "—") + "）");
  }
  console.log(bad === 0 ? "✅ 自检 " + cases.length + "/" + cases.length + " 全按预期判色" : "❌ 自检 " + bad + " 条不符预期");
  return bad === 0 ? 0 : 1;
}

const argv = process.argv.slice(2);
if (argv.includes("--selftest")) process.exit(selftest());
if (argv.some((a) => a.startsWith("--"))) { console.log("用法：node scripts/check-embedding-dims-declared.mjs [--selftest]"); process.exit(2); }
process.exit(report(checkDims(REPO), "向量维数声明"));
