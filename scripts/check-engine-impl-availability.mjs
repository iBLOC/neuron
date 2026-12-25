#!/usr/bin/env node
// [neuron:engine-impl-availability] **目录面广告的 engine_impl ↔ 注册面受理集合**
// 的判据闸（2026-12-22 刀）。
//
// ⚠️ **这一族病的一句话**（这一刀真正的收获）：
//
//   **目录面广告的每一枚 engine_impl，必须是注册面 parse() 在本构建里受理的
//   那一枚** —— 不受理 ⇒ ⇒ 客户端照目录面递 ⇒ ⇒ 冒泡 500。
//
// 闸的是**六件事**：
//
//   ❶ **受理** —— supported.rs 广告的每一枚 engine_impl，必须是对应能力槽
//      parse() 的受理臂之一（不许是压根不受理的名字）。
//   ❷ **同名同源** —— 受理臂挂在哪些 feature 上，目录面那一格的门控就必须是
//      同一组 feature ⇒ ⇒ 「目录面说这条腿在、注册面说没这条腿」不许发生。
//   ❸ **出仓走那一格** —— /v1/models、/v1/models/supported、/v1/models/available
//      三处出仓的 engine_impl 必须走 advertised_engine_impl()。
//   ❹ **缺腿要说明** —— 缺腿的那一行必须带「不支持」＋一句原因。
//   ❺ **注册面不许 500** —— 引擎名认不得 ⇒ ⇒ 400（invalid_input），不许 500。
//   ❻ **腿名要认全** —— LlmImpl::parse 必须受理 "mage_vl"（candle 宿主族）。
//
// 用法：
//   node scripts/check-engine-impl-availability.mjs
//   node scripts/check-engine-impl-availability.mjs --selftest   # 证明这闸能红
//
// 退出码：0 = 全绿，1 = 有违规（逐条报出来），2 = 用法错。

import {
  readFileSync,
  writeFileSync,
  existsSync,
  mkdtempSync,
  mkdirSync,
  copyFileSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");

/** ⚠️ 行尾归一 —— 仓里是 CRLF ⇒ ⇒ 判据与变异都按 LF 走 ⇒ ⇒ 不被行尾坑。 */
const norm = (s) => s.replace(/\r\n/g, "\n");

/** 能力槽 ↔ 源码文件（注册面 parse() 在哪）。 */
const SLOTS = [
  ["asr", "src/asr/mod.rs", "AsrImpl"],
  ["llm", "src/llm/mod.rs", "LlmImpl"],
  ["tts", "src/tts/mod.rs", "TtsImpl"],
  ["rerank", "src/rerank/mod.rs", "RerankImpl"],
  ["embedding", "src/embedding/mod.rs", "EmbeddingImpl"],
  ["vision", "src/vision/mod.rs", "VisionImpl"],
  ["ocr", "src/ocr/mod.rs", "OcrImpl"],
  ["vad", "src/vad/mod.rs", "VadImpl"],
  // ⚠️ **KWS 那一档**（2026-12-23）—— 关键词唤醒是独立一档（`src/kws/mod.rs`
  // 的 `KwsImpl`）⇒ ⇒ 本闸得认它 ⇒ ⇒ 不认 ⇒ ⇒ 新族进了目录面却判不了。
  ["kws", "src/kws/mod.rs", "KwsImpl"],
  ["imagegen", "src/imagegen/mod.rs", "ImageGenImpl"],
  ["music", "src/music/mod.rs", "MusicImpl"],
  ["decision", "src/decision/mod.rs", "DecisionImpl"],
];

/** supported.rs 里的 EngineType 变体 ↔ 能力槽。 */
const ENGINE_TYPE_TO_SLOT = {
  Asr: "asr",
  Llm: "llm",
  Tts: "tts",
  Rerank: "rerank",
  Embedding: "embedding",
  Vision: "vision",
  Ocr: "ocr",
  Decision: "decision",
  ImageGen: "imagegen",
  Vad: "vad",
  Kws: "kws",
  Music: "music",
};

function readN(root, rel) {
  const p = join(root, rel);
  if (!existsSync(p)) return null;
  return norm(readFileSync(p, "utf8"));
}

/**
 * 取 parse() 的受理臂 ⇒ ⇒ 每条臂：**受理哪几个字面量** ＋ **挂在哪些 feature 上**。
 * ⚠️ cfg(test) 的臂不算生产受理面（mock 那条）；not(...) 的臂是兜底，不是受理。
 */
export function extractArms(src, typeName) {
  // ⚠️ **同一个文件里可能有好几个 parse()**（vision/mod.rs 就有 VisionTask 与
  // VisionImpl 两个）⇒ ⇒ 必须**按 impl 块**取臂 ⇒ ⇒ 否则取到的是另一枚枚举的臂。
  let scope = src;
  if (typeName) {
    const implAt = src.indexOf("impl " + typeName);
    if (implAt < 0) return null;
    const implEnd = src.indexOf("\n}", implAt);
    scope = src.slice(implAt, implEnd < 0 ? src.length : implEnd);
  }
  const at = scope.indexOf("pub fn parse(s: &str) -> Result<Self, String>");
  if (at < 0) return null;
  const end = scope.indexOf("\n    }", at);
  const body = scope.slice(at, end < 0 ? scope.length : end);
  const arms = [];
  let pending = null;
  for (const raw of body.split("\n")) {
    const t = raw.trim();
    const cfgm = /^#\[cfg\((.*)\)\]$/.exec(t);
    if (cfgm) {
      const pred = cfgm[1];
      pending = {
        features: (pred.match(/feature\s*=\s*"([^"]+)"/g) || []).map((x) =>
          /"([^"]+)"/.exec(x)[1],
        ),
        negated: /^\s*not\s*\(/.test(pred),
        testOnly: /^test$/.test(pred),
      };
      continue;
    }
    if (!t || t.startsWith("//")) continue;
    const m = /^((?:"[^"]+"\s*\|\s*)*"[^"]+")\s*=>\s*(Ok\(|\{)/.exec(t);
    if (m) {
      const lits = [...m[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]);
      arms.push({
        literals: lits,
        features: pending ? pending.features : [],
        negated: pending ? pending.negated : false,
        testOnly: pending ? pending.testOnly : false,
      });
      pending = null;
      continue;
    }
    if (/^(other|_)\s*=>/.test(t)) pending = null;
  }
  return arms;
}

/** supported.rs 的目录面条目 ⇒ ⇒ [{ id, engine, engineImpl }]。 */
export function extractSupported(src) {
  const out = [];
  const re = /Self::(\w+)\s*=>\s*SupportedModelInfo\s*\{([\s\S]*?)\n {12}\},/g;
  let m;
  while ((m = re.exec(src)) !== null) {
    const block = m[2];
    const id = /id:\s*"([^"]+)"/.exec(block);
    const eng = /engine:\s*EngineType::(\w+)/.exec(block);
    const impl = /engine_impl:\s*"([^"]+)"/.exec(block);
    if (!id || !eng || !impl) continue;
    out.push({ variant: m[1], id: id[1], engine: eng[1], engineImpl: impl[1] });
  }
  return out;
}

/** ENGINE_LEGS 表 ⇒ ⇒ Map<引擎名, 腿名>。 */
export function extractEngineLegs(src) {
  const at = src.indexOf("pub const ENGINE_LEGS");
  if (at < 0) return new Map();
  const end = src.indexOf("];", at);
  const block = src.slice(at, end < 0 ? src.length : end);
  const map = new Map();
  for (const m of block.matchAll(/\("([^"]+)",\s*"([^"]*)"\)/g)) map.set(m[1], m[2]);
  return map;
}

/** CAPABILITY_ENGINE_NAMES 表 ⇒ ⇒ Map<能力槽, [引擎名…]>。 */
export function extractSlotNames(src) {
  const at = src.indexOf("pub const CAPABILITY_ENGINE_NAMES");
  if (at < 0) return new Map();
  const end = src.indexOf("];", at);
  const block = src.slice(at, end < 0 ? src.length : end);
  const map = new Map();
  const re = /"([a-z0-9]+)",\s*&\[([\s\S]*?)\]/g;
  let m;
  while ((m = re.exec(block)) !== null) {
    map.set(m[1], [...m[2].matchAll(/"([^"]+)"/g)].map((x) => x[1]));
  }
  return map;
}

/** Cargo.toml 的 default 特征集 ⇒ ⇒ 这台机器默认编出来的那台大脑有哪几条腿。 */
export function defaultFeatures(cargoToml) {
  const m = /^\s*default\s*=\s*\[([^\]]*)\]/m.exec(cargoToml);
  if (!m) return [];
  return [...m[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]);
}

const sameSet = (a, b) => a.slice().sort().join(",") === b.slice().sort().join(",");

export function checkEngineImplAvailability(root) {
  const findings = [];
  const add = (rule, msg) => findings.push({ rule, msg });
  const need = (rel) => {
    const s = readN(root, rel);
    if (s === null) add("E0", "缺 " + rel + " ⇒ ⇒ 判不了");
    return s;
  };

  const sup = need("src/models/supported.rs");
  const cap = need("src/capabilities/catalog.rs");
  const cargo = need("Cargo.toml");
  if (!sup || !cap || !cargo) return { findings, rows: [], defaults: [] };

  const armsOf = {};
  for (const [slot, rel, typeName] of SLOTS) {
    const s = need(rel);
    if (s === null) continue;
    const arms = extractArms(s, typeName);
    if (!arms) {
      add("E0", "读不到 " + rel + " 的 parse() ⇒ ⇒ 判不了");
      continue;
    }
    armsOf[slot] = arms;
  }

  const models = extractSupported(sup);
  if (!models.length) {
    add("E0", "读不到 supported.rs 的目录面条目 ⇒ ⇒ 判不了");
    return { findings, rows: [], defaults: [] };
  }
  const legs = extractEngineLegs(cap);
  const slotNames = extractSlotNames(cap);
  const defaults = defaultFeatures(cargo);

  // ── ❶ 受理 ＋ ❷ 同名同源 ──
  const rows = [];
  for (const m of models) {
    const slot = ENGINE_TYPE_TO_SLOT[m.engine];
    if (!slot) {
      add("E1", m.id + "：EngineType::" + m.engine + " 没有对应能力槽 ⇒ ⇒ 判不了");
      continue;
    }
    const arms = armsOf[slot] || [];
    const hit = arms.find((a) => a.literals.includes(m.engineImpl));
    if (!hit) {
      add(
        "E1",
        m.id +
          "（" +
          slot +
          "）：目录面广告 \"" +
          m.engineImpl +
          "\"，注册面 parse() 压根不受理 ⇒ ⇒ 客户端照目录面递 ⇒ ⇒ 500",
      );
      continue;
    }
    if (hit.testOnly) {
      add("E2", m.id + "（" + slot + "）：受理臂 \"" + m.engineImpl + "\" 挂在 cfg(test) 上 ⇒ ⇒ 生产构建不受理");
      continue;
    }
    const leg = legs.get(m.engineImpl);
    if (leg === undefined) {
      add("E7", "ENGINE_LEGS 里没有 \"" + m.engineImpl + "\" ⇒ ⇒ 目录面那一格没有腿的出处 ⇒ ⇒ 门控无处可对");
      continue;
    }
    const legFeatures = leg === "" ? [] : leg.split("|");
    if (!sameSet(legFeatures, hit.features)) {
      add(
        "E2",
        m.id +
          "（" +
          slot +
          "）：受理臂 \"" +
          m.engineImpl +
          "\" 挂在 [" +
          (hit.features.join(",") || "无条件") +
          "] 上，而目录面那一格的门控是 [" +
          (legFeatures.join(",") || "无条件") +
          "] ⇒ ⇒ 不是同名同源",
      );
    }
    const inBuild = leg === "" ? true : legFeatures.some((f) => defaults.includes(f));
    rows.push({ id: m.id, slot, engineImpl: m.engineImpl, leg, inBuild });
  }

  // ── ❼ 两张表要对得上注册面 ──
  for (const [slot, names] of slotNames) {
    const arms = armsOf[slot] || [];
    for (const n of names) {
      if (!legs.has(n)) {
        add("E7", "CAPABILITY_ENGINE_NAMES 的 " + slot + " 列了 \"" + n + "\"，ENGINE_LEGS 里却没有它 ⇒ ⇒ 那条腿没有出处");
      }
      const hit = arms.find((a) => a.literals.includes(n));
      if (!hit) {
        add("E7", "CAPABILITY_ENGINE_NAMES 的 " + slot + " 列了 \"" + n + "\"，注册面 parse() 不受理它 ⇒ ⇒ 表与代码漂开了");
      }
    }
  }
  for (const slot of Object.keys(armsOf)) {
    for (const arm of armsOf[slot]) {
      if (arm.testOnly || arm.negated) continue;
      for (const lit of arm.literals) {
        const names = slotNames.get(slot) || [];
        if (!names.includes(lit)) {
          add("E7", "注册面 " + slot + " 受理 \"" + lit + "\"，CAPABILITY_ENGINE_NAMES 里没有它 ⇒ ⇒ 表与代码漂开了");
        }
      }
    }
  }

  // ── ❸ 出仓走那一格 ＋ ❹ 缺腿要说明 ──
  const catSrc = need("src/models/catalog.rs");
  const conSrc = need("src/models/contract.rs");
  if (catSrc !== null) {
    if (!catSrc.includes("model.advertised_engine_impl()")) {
      add("E3", "src/models/catalog.rs：/v1/models 出仓的 engine_impl 必须走 advertised_engine_impl()（缺腿 ⇒ 广告 unavailable）⇒ ⇒ 现在走的是声明名");
    }
    if (catSrc.includes("engine_impl: model.engine_impl(),")) {
      add("E3", "src/models/catalog.rs：/v1/models 出仓的 engine_impl 不许直接用声明名 model.engine_impl() ⇒ ⇒ 缺腿时会广告一条本构建认不得的腿名");
    }
    if (!catSrc.includes("leg_unavailable_reason(")) {
      add("E4", "src/models/catalog.rs：缺腿的那一行必须带「不支持」＋一句原因（leg_unavailable_reason）⇒ ⇒ 不然就是「看着能下、下完用不了」");
    }
  }
  if (conSrc !== null) {
    const adv = conSrc.split("model.advertised_engine_impl()").length - 1;
    if (adv < 2) {
      add("E3", "src/models/contract.rs：支持面与可得面两处出仓都必须走 advertised_engine_impl()（现在 " + adv + " 处）⇒ ⇒ 缺腿时会广告一条本构建认不得的腿名");
    }
    if (conSrc.includes('"engine_impl": model.engine_impl(),')) {
      add("E3", "src/models/contract.rs：出仓的 engine_impl 不许直接用声明名 model.engine_impl() ⇒ ⇒ 缺腿时会广告一条本构建认不得的腿名");
    }
    if (!conSrc.includes("leg_unavailable_reason(")) {
      add("E4", "src/models/contract.rs：支持面缺腿的那一行必须带「不支持」＋一句原因（leg_unavailable_reason）⇒ ⇒ 不然就是「目录面说它支持」");
    }
  }

  // ── ❺ 注册面不许 500 ──
  const stSrc = need("src/server/state.rs");
  const errSrc = need("src/server/error.rs");
  if (stSrc !== null) {
    if (/NeuronError::new\(format!\("Invalid /.test(stSrc)) {
      add("E5", "src/server/state.rs：注册面不许用 NeuronError::new 造 parse 失败（那是 500）⇒ ⇒ 引擎名认不得是事实错误 ⇒ ⇒ 必须 400");
    }
    const n = stSrc.split("Self::engine_error(").length - 1;
    if (n < 11) {
      add("E5", "src/server/state.rs：十一条能力槽的注册面都必须走 engine_error（现在 " + n + " 处）⇒ ⇒ 有的槽还在冒 500");
    }
    const fnAt = stSrc.indexOf("fn engine_error(");
    const fnBody = fnAt < 0 ? "" : stSrc.slice(fnAt, stSrc.indexOf("\n    }", fnAt));
    if (!fnBody.includes("NeuronError::invalid_input")) {
      add("E5", "src/server/state.rs：engine_error 必须用 invalid_input（⇒ 400）⇒ ⇒ 现在还在用 new（⇒ 500）");
    }
  }
  if (errSrc !== null && !/"invalid_request_error"\s*=>\s*ServerError::BadRequest/.test(errSrc)) {
    add("E5", "src/server/error.rs：invalid_request_error 必须映到 BadRequest（⇒ 400）⇒ ⇒ 现在不是 ⇒ ⇒ 400 的读数不成立");
  }

  // ── ❻ 腿名要认全（mage_vl） ──
  const llmArms = armsOf["llm"] || [];
  if (llmArms.length && !llmArms.some((a) => a.literals.includes("mage_vl"))) {
    add("E6", "src/llm/mod.rs：LlmImpl::parse 必须受理 \"mage_vl\"（candle 上的模型族实现）⇒ ⇒ 目录面广告它、注册面认不得 ⇒ ⇒ 任何构建注册它都 500");
  }

  return { findings, rows, defaults };
}

// ---------------------------------------------------------------------------
// 自检：**变异探针** ⇒ ⇒ 证明这闸能红。
// ---------------------------------------------------------------------------
const COPY_FILES = [
  "Cargo.toml",
  "src/models/supported.rs",
  "src/models/catalog.rs",
  "src/models/contract.rs",
  "src/capabilities/catalog.rs",
  "src/server/state.rs",
  "src/server/error.rs",
  ...SLOTS.map(([, rel]) => rel),
];

function copyTree(root, dest) {
  for (const rel of COPY_FILES) {
    const from = join(root, rel);
    if (!existsSync(from)) continue;
    const to = join(dest, rel);
    mkdirSync(dirname(to), { recursive: true });
    copyFileSync(from, to);
  }
}

function patchFile(root, rel, from, to) {
  const p = join(root, rel);
  const src = norm(readFileSync(p, "utf8"));
  if (!src.includes(from)) return false;
  writeFileSync(p, src.replace(from, to));
  return true;
}

const MUTATIONS = [
  {
    name: "❶ 目录面那一格改成注册面压根不受理的名字",
    rule: "E1",
    apply: (root) =>
      patchFile(
        root,
        "src/models/supported.rs",
        'engine_impl: "llamacpp",',
        'engine_impl: "llamacpp_zzz",',
      ),
  },
  {
    name: "❷ 注册面删掉 LlmImpl::parse 的 mage_vl 那一臂",
    rule: "E6",
    apply: (root) =>
      patchFile(
        root,
        "src/llm/mod.rs",
        '            "mage_vl" => Ok(Self::Candle),\n',
        "",
      ),
  },
  {
    name: "❸ ENGINE_LEGS 把 llamacpp 那条腿写成 sherpa（门控不同源）",
    rule: "E2",
    apply: (root) =>
      patchFile(
        root,
        "src/capabilities/catalog.rs",
        '("llamacpp", "llamacpp"),',
        '("llamacpp", "sherpa"),',
      ),
  },
  {
    name: "❹ 注册面把 400 那句改回 500",
    rule: "E5",
    apply: (root) =>
      patchFile(
        root,
        "src/server/state.rs",
        "crate::llm::NeuronError::invalid_input(msg)",
        "crate::llm::NeuronError::new(msg)",
      ),
  },
  {
    name: "❺ /v1/models 出仓改回声明名",
    rule: "E3",
    apply: (root) =>
      patchFile(
        root,
        "src/models/catalog.rs",
        "engine_impl: model.advertised_engine_impl(),",
        "engine_impl: model.engine_impl(),",
      ),
  },
  {
    name: "❻ 缺腿的那一行不标「不支持」了",
    rule: "E4",
    apply: (root) =>
      patchFile(
        root,
        "src/models/catalog.rs",
        "unsupported: crate::capabilities::catalog::leg_unavailable_reason(\n                    model.engine_impl(),\n                    engine_str.as_str(),\n                ),",
        "unsupported: None,",
      ),
  },
];

function selftest(root) {
  let ok = 0;
  let bad = 0;
  for (const m of MUTATIONS) {
    const tmp = mkdtempSync(join(tmpdir(), "neuron-engine-impl-"));
    try {
      copyTree(root, tmp);
      const applied = m.apply(tmp);
      if (!applied) {
        console.error("  ✗ " + m.name + " ⇒ 变异没打上（锚点不在）");
        bad += 1;
        continue;
      }
      const r = checkEngineImplAvailability(tmp);
      const hit = r.findings.some((f) => f.rule === m.rule);
      if (hit) {
        console.log("  ✓ " + m.name + " ⇒ 闸红（" + m.rule + "）");
        ok += 1;
      } else {
        console.error("  ✗ " + m.name + " ⇒ 闸没红（期望 " + m.rule + "）");
        bad += 1;
      }
    } finally {
      rmSync(tmp, { recursive: true, force: true });
    }
  }
  console.log("");
  console.log(
    "自检：" +
      ok +
      "/" +
      (ok + bad) +
      " 枚变异被逮到" +
      (bad ? " ⇒ ⇒ 闸有漏" : " ⇒ ⇒ 闸咬得住"),
  );
  return bad === 0;
}

function main() {
  const args = process.argv.slice(2);
  const root = REPO;
  if (args.includes("--selftest")) {
    const ok = selftest(root);
    process.exit(ok ? 0 : 1);
  }
  if (args.length > 0 && !args.includes("--check")) {
    console.error("用法：node scripts/check-engine-impl-availability.mjs [--selftest]");
    process.exit(2);
  }
  const r = checkEngineImplAvailability(root);
  const unavailable = r.rows.filter((x) => !x.inBuild);
  console.log("默认 feature 集：" + (r.defaults.join(",") || "（空）"));
  console.log(
    "目录面条目：" +
      r.rows.length +
      " 枚｜其中本构建缺腿 ⇒ 广告 unavailable：" +
      unavailable.length +
      " 枚",
  );
  for (const u of unavailable) {
    console.log("  · " + u.id + "（" + u.slot + "）要 " + u.leg + " 那条腿 ⇒ 这一枚本构建服务不了");
  }
  if (r.findings.length) {
    console.log("");
    console.log("违规 " + r.findings.length + " 条：");
    for (const f of r.findings) console.log("  [" + f.rule + "] " + f.msg);
    process.exit(1);
  }
  console.log("");
  console.log("目录面 ↔ 注册面：逐条对上了（受理 ＋ 同名同源 ＋ 出仓 ＋ 缺腿说明 ＋ 400 ＋ 腿名认全）");
  process.exit(0);
}

main();