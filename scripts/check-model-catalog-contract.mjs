#!/usr/bin/env node
// [neuron:catalog] 模型目录契约闸。
//
// 闸的是**三件事**：
//
//   ❶ **开销字段要么有实测出处、要么显式标未实测** —— 可得面里那三个
//      数字（磁盘／内存／显存）**只认同类真机实测** ⇒ ⇒ 这一条是整个
//      那一刀的核心不变量：没有 measurement 的那一档 **三个数必须全空**
//      （不许填 0、不许填估值）；有 measurement 的那一档 **磁盘与内存
//      必填**；**显存只在 GPU 档出现**（CPU 档那一格必须是空，不是 0）。
//
//   ❷ **目录不变量** —— 档位必须是已知档位（客户端才取得到）、同一个
//      「模型×档位×后端×量化」不许有两组数字（客户端才知道该取哪一组）、
//      每一组数字都必须有出处（device／os／ram／vram／measured_at／source）。
//
//   ❸ **接口契约不许漂** —— 文档里写的路径、契约版本、字段名，必须与
//      代码里真正出的东西一致 ⇒ ⇒ 文档改了而代码没改 ⇒ ⇒ 闸红；代码加了
//      字段而文档没写 ⇒ ⇒ 闸红 ⇒ ⇒ 两端客户端照着文档实现不会踩空。
//
// 用法：
//   node scripts/check-model-catalog-contract.mjs
//   node scripts/check-model-catalog-contract.mjs --selftest   # 证明这闸能红
//
// 退出码：0 = 全绿，1 = 有违规（逐条报出来），2 = 用法错。

import { readFileSync, existsSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");

const PROFILES = resolve(REPO, "models/resources/resource-profiles.json");
const RESOURCES_RS = resolve(REPO, "src/models/resources.rs");
const CONTRACT_RS = resolve(REPO, "src/models/contract.rs");
const ROUTER_RS = resolve(REPO, "src/server/mod.rs");
const DOC = resolve(REPO, "docs/reference/model-catalog-contract.md");
// ⚠️ **中文版也要在闸里**（2026-12-17 补）—— 两版文档是**两份实现指引**
// ⇒ ⇒ 照中文版实现的那一端客户端照样会踩空 ⇒ ⇒ ⇒ 两版不许漂。
const DOC_ZH = resolve(REPO, "docs/zh/reference/model-catalog-contract.md");
const SPACE_RS = resolve(REPO, "src/models/space.rs");
const HANDLERS_RS = resolve(REPO, "src/models/handlers.rs");
const PULLER_RS = resolve(REPO, "src/models/puller.rs");
// ⚠️ **摘要那一格也要在闸里**（2026-12-17 补）—— 「sha256 不符 ⇒ 不许落盘」
// ⇒ ⇒ ⇒ 与「摘要要报给客户端」是**两件事** ⇒ ⇒ ⇒ 都要有判据。
const PLAN_RS = resolve(REPO, "src/models/plan.rs");
const MODELSCOPE_RS = resolve(REPO, "src/models/modelscope.rs");
// ⚠️ **删除面**（2026-12-18 那一刀）—— 删除必须由 neuron 执行 ⇒ ⇒ 判据在
// ⇒ ⇒ 这一层（不是只在文档里写一句）。
const REMOVAL_RS = resolve(REPO, "src/models/removal.rs");
// ⚠️ **类型/分类面**（2026-12-19 那一刀）—— 模型类型与可用性分类的唯一
// 真相源。⚠️ **这一面的实现故意不住在 contract.rs** ⇒ ⇒ 不碰下载面那一段。
const CATEGORY_RS = resolve(REPO, "src/models/category.rs");
// ⚠️ **「明确不支持」那一族的分类声明**（分类与 neuron's 原话同源的地方）。
const CAPABILITIES_RS = resolve(REPO, "src/capabilities/catalog.rs");
// ⚠️ **架构轴与架构筛选**（2026-12-19「架构筛选」那一刀）—— 架构词表的
// 真相源 ＋ 支持面／可得面的 `?architecture=` 筛选。
const FILTERS_RS = resolve(REPO, "src/models/filters.rs");

/** 三个开销字段 —— 契约面与实测表共用的那三个名字。 */
export const COST_FIELDS = ["disk_bytes", "memory_peak_bytes", "vram_peak_bytes"];

/** 三张面 + 它们的契约版本。 */
export const SURFACES = {
  supported: {
    version: "neuron.models.supported/1",
    path: "/v1/models/supported",
    fn: "supported_surface",
  },
  available: {
    version: "neuron.models.available/1",
    path: "/v1/models/available",
    fn: "available_surface",
  },
  download: {
    version: "neuron.models.download/1",
    path: "/v1/models/download",
    fn: "download_descriptor",
  },
  // ⚠️ **删除面**（2026-12-18 那一刀）—— 与下载同一套原则：删除由 neuron
  // ⇒ ⇒ 执行 ⇒ ⇒ 客户端只调接口 ⇒ ⇒ 这一面也要有版本、路由与两版文档。
  removal: {
    version: "neuron.models.removal/1",
    path: "/v1/models/removal",
    fn: "removal_descriptor",
  },
  // ⚠️ **类型/分类面**（2026-12-19 那一刀）—— 「模型类型」与「为什么下不了」
  // ⇒ ⇒ 客户端不再从 capabilities ＋ engine 自行派生档位（那个派生把
  // engine_impl: cloud 变成了一档「Cloud」）。
  categories: {
    version: "neuron.models.categories/1",
    path: "/v1/models/categories",
    fn: "categories_surface",
    // ⚠️ **这一面的实现住在 category.rs**（不是 contract.rs）⇒ ⇒ 闸要从
    // **那个文件**读字段名。
    rs: "category",
  },
};

function read(p) {
  if (!existsSync(p)) return null;
  return readFileSync(p, "utf8");
}

/** 从 `src/models/resources.rs` 里读出**已知档位**（唯一的真相源）。 */
export function knownTiers(resourcesSrc) {
  const m = resourcesSrc.match(/KNOWN_TIERS:\s*&\[&str\]\s*=\s*&\[([^\]]*)\]/);
  if (!m) return [];
  return [...m[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]);
}

/**
 * 从资源表源里抽出**一条实测档**真正会出的字段名。
 *
 * ⚠️ **为什么单独抽**（2026-12-17 补）—— 可得面每一行的 `resources[]` 是
 * `ResourceProfile` 结构体序列化出来的 ⇒ ⇒ **那些字段名不在契约函数的
 * json! 里** ⇒ ⇒ ⇒ 只查 json! 的键 ⇒ ⇒ ⇒ 文档把 `vram_peak_bytes` 改名
 * 都没人管 ⇒ ⇒ ⇒ 这一格补上。
 */
export function resourceFieldNames(resourcesSrc) {
  const names = new Set();
  for (const struct of ["ResourceProfile", "Measurement"]) {
    const m = resourcesSrc.match(new RegExp("pub struct " + struct + "\\s*\\{([\\s\\S]*?)\\n\\}"));
    if (!m) continue;
    for (const f of m[1].matchAll(/pub\s+([a-z_][a-z0-9_]*)\s*:/g)) names.add(f[1]);
  }
  return [...names];
}

/** 从契约源里抽出某一个面**真正会出的**字段名**（json! 的键）。 */
export function surfaceKeys(contractSrc, fnName) {
  const start = contractSrc.indexOf("pub fn " + fnName);
  if (start < 0) return null;
  let depth = 0;
  let began = false;
  let end = contractSrc.length;
  for (let i = start; i < contractSrc.length; i++) {
    const ch = contractSrc[i];
    if (ch === "{") {
      depth++;
      began = true;
    } else if (ch === "}") {
      depth--;
      if (began && depth === 0) {
        end = i;
        break;
      }
    }
  }
  const body = contractSrc.slice(start, end);
  const keys = new Set();
  for (const m of body.matchAll(/"([a-z_][a-z0-9_]*)"\s*:/g)) keys.add(m[1]);
  return [...keys];
}

/**
 * **去掉 Rust 的行注释与文档注释** ⇒ ⇒ 只留**代码**。
 *
 * ⚠️ **为什么需要它** —— 「代码里不许出现某个字面量」这一类判据，注释里
 * **说明**那个字面量（解释它是什么）不算违规。
 */
export function stripRustComments(src) {
  return src
    .split(/\r?\n/)
    .map((l) => l.replace(/\/\/.*$/, ""))
    .join("\n");
}

/**
 * 读出一个分类的 `local` 标记（true／false／null＝读不出来）。
 *
 * ⚠️ **为什么按常量名找** —— 分类元信息表里写的是**常量名**
 * （`id: CLOUD_ONLY`）⇒ ⇒ 先由「常量 ⇒ 线上取值」把两者对上，再在那一块
 * 里找 `local:` ⇒ ⇒ 客户端靠这一格决定「这一族进不进本地模型页」。
 */
export function categoryLocalFlag(categorySrc, id) {
  const m = categorySrc.match(new RegExp('pub const ([A-Z_]+): &str = "' + id + '";'));
  if (!m) return null;
  const idx = categorySrc.indexOf("id: " + m[1]);
  if (idx < 0) return null;
  const block = categorySrc.slice(idx, idx + 600);
  const f = block.match(/local:\s*(true|false)/);
  return f ? f[1] === "true" : null;
}

/** 从文档里抽出某一面**声明的字段表**。 */
export function docFields(docSrc, surface) {
  const re = new RegExp(
    "<!--\\s*fields:" + surface + "\\s*-->([\\s\\S]*?)<!--\\s*/fields\\s*-->"
  );
  const m = docSrc.match(re);
  if (!m) return null;
  const fields = new Set();
  for (const line of m[1].split(/\r?\n/)) {
    if (!line.trim().startsWith("|")) continue;
    const cells = line.split("|").map((c) => c.trim());
    if (cells.length < 2) continue;
    const first = cells[1];
    if (!/^`[a-z_][a-z0-9_]*`$/.test(first)) continue;
    fields.add(first.slice(1, -1));
  }
  return [...fields];
}

/**
 * 核心检查 —— 纯函数（吃文本，出违规清单）⇒ ⇒ 自检能拿改坏的样本喂它。
 */
export function check(input) {
  const violations = [];
  const add = (msg) => violations.push(msg);

  // ---- ❶❷ 实测记录表 ----
  let profiles = null;
  try {
    profiles = JSON.parse(input.profilesJson);
  } catch (e) {
    add("models/resources/resource-profiles.json: 解析失败 — " + e.message);
    profiles = null;
  }

  const tiers = knownTiers(input.resourcesRs);
  // ⚠️ **实测档那一格的字段名**（可得面每行的 resources[] 元素）⇒ ⇒ 文档
  // 改名 ⇒ ⇒ 闸必须红 ⇒ ⇒ 客户端照着改名后的文档实现就踩空。
  const resFieldNames = resourceFieldNames(input.resourcesRs);
  if (tiers.length === 0) {
    add("src/models/resources.rs: 读不出 KNOWN_TIERS（档位清单是唯一的真相源）");
  }

  if (profiles) {
    if (profiles.schema !== "neuron.resource-profiles/1") {
      add(
        "models/resources/resource-profiles.json: schema 不是 neuron.resource-profiles/1（实际 " +
          JSON.stringify(profiles.schema) +
          "）"
      );
    }
    const list = Array.isArray(profiles.profiles) ? profiles.profiles : [];
    if (list.length === 0) {
      add("models/resources/resource-profiles.json: 一条实测都没有 ⇒ ⇒ 这一层等于没做");
    }
    const seen = new Set();
    for (const p of list) {
      const where = p.model_id + "/" + p.tier + "/" + p.backend;
      if (tiers.length && !tiers.includes(p.tier)) {
        add(where + ": 档位不在 KNOWN_TIERS 里（" + tiers.join(" / ") + "）");
      }
      const nums = COST_FIELDS.filter((f) => typeof p[f] === "number");
      if (!p.measurement) {
        if (nums.length) {
          add(where + ": 没有 measurement 却带数字（" + nums.join(", ") + "）⇒ ⇒ 违反「没出处就没数字」");
        }
      } else {
        for (const f of ["disk_bytes", "memory_peak_bytes"]) {
          if (typeof p[f] !== "number") add(where + ": 有 measurement 却缺 " + f + " ⇒ ⇒ 记录写漏了");
        }
        const accel = String(p.measurement.accel || "").toLowerCase();
        if (accel === "gpu") {
          if (typeof p.vram_peak_bytes !== "number") {
            add(where + ": GPU 档却缺 vram_peak_bytes ⇒ ⇒ 记录写漏了");
          }
        } else if (accel === "cpu") {
          if (typeof p.vram_peak_bytes === "number") {
            add(
              where +
                ": CPU 档带了 vram_peak_bytes（" +
                p.vram_peak_bytes +
                "）⇒ ⇒ 这一档根本没有显存分配 ⇒ ⇒ 那一格必须为空"
            );
          }
        } else {
          add(where + ": measurement.accel 必须是 cpu 或 gpu（实际 " + JSON.stringify(accel) + "）");
        }
        for (const f of ["disk_bytes", "memory_peak_bytes"]) {
          if (p[f] === 0) add(where + ": " + f + " 是 0 ⇒ ⇒ 那是「没测」，不许当「占用为零」");
        }
        for (const f of ["device", "os", "ram", "vram", "measured_at", "source", "engine_impl", "quantization"]) {
          if (!p.measurement[f]) {
            add(where + ": measurement 缺 " + f + " ⇒ ⇒ 出处不完整");
          }
        }
      }
      // ⚠️ **键里带 accel**（2026-12-17 实测后补）—— 同一台机器上 CPU 跑
      // 与 GPU 跑是两组数字（档位相同）⇒ ⇒ 不带 accel 就会出现两组
      // ⇒ ⇒ 客户端不知道取哪一组。
      const accel = String((p.measurement && p.measurement.accel) || "");
      const key = [p.model_id, p.tier, p.backend, p.quantization || "", accel].join("|");
      if (seen.has(key)) add(where + ": 重复的实测档 ⇒ ⇒ 客户端不知道该取哪一组");
      seen.add(key);
    }
  }

  // ---- ❸ 契约不许漂（代码 ↔ 文档）----
  for (const [name, spec] of Object.entries(SURFACES)) {
    // ⚠️ **每一面的实现住在哪个文件**（类型面住在 category.rs，其余住在
    // contract.rs）⇒ ⇒ 闸要读对文件，否则字段名读出来是空的。
    const srcPath = spec.rs === "category" ? "src/models/category.rs" : "src/models/contract.rs";
    const srcText = spec.rs === "category" ? (input.categoryRs ?? "") : input.contractRs;
    // ⚠️ **带引号地找**（2026-12-17 补）—— 否则 "/v1/models/available_typo"
    // 里仍**含有** "/v1/models/available" 这个子串 ⇒ ⇒ ⇒ 路由被改坏而闸不红。
    if (!input.routerRs.includes('"' + spec.path + '"')) {
      add("src/server/mod.rs: 没有注册 " + spec.path + "（" + name + " 面）");
    }
    if (!srcText.includes(spec.version)) {
      add(srcPath + ": 没有 " + spec.version + "（" + name + " 面）");
    }
    if (!input.doc.includes(spec.path)) {
      add("docs/reference/model-catalog-contract.md: 没有写 " + spec.path);
    }
    if (!input.doc.includes(spec.version)) {
      add("docs/reference/model-catalog-contract.md: 没有写 " + spec.version);
    }
    const codeKeys = surfaceKeys(srcText, spec.fn);
    if (codeKeys === null) {
      add(srcPath + ": 找不到函数 " + spec.fn + "（" + name + " 面）");
      continue;
    }
    const docF = docFields(input.doc, name);
    if (docF === null) {
      add(
        "docs/reference/model-catalog-contract.md: " +
          name +
          " 面没有 <!-- fields:" +
          name +
          " --> 围起来的字段表 ⇒ ⇒ 闸读不到契约"
      );
      continue;
    }
    for (const k of codeKeys) {
      if (!docF.includes(k)) {
        add(
          "docs/reference/model-catalog-contract.md: " +
            name +
            " 面的字段表缺 " +
            k +
            "（代码里会出这一列）⇒ ⇒ 文档落后于代码"
        );
      }
    }
    // ⚠️ **中文版同样要全**（两份都是实现指引 ⇒ ⇒ 漂了就有一端踩空）。
    const docFZh = docFields(input.docZh, name);
    if (docFZh === null) {
      add(
        "docs/zh/reference/model-catalog-contract.md: " +
          name +
          " 面没有 <!-- fields:" +
          name +
          " --> 围起来的字段表 ⇒ ⇒ 照中文版实现的那一端会踩空"
      );
      continue;
    }
    for (const k of codeKeys) {
      if (!docFZh.includes(k)) {
        add(
          "docs/zh/reference/model-catalog-contract.md: " +
            name +
            " 面的字段表缺 " +
            k +
            "（代码里会出这一列）⇒ ⇒ 中文版落后于代码"
        );
      }
    }
    // ⚠️ **可得面那一行的实测档字段**（resources[] 元素 ⇒ ⇒ 来自
    // resources.rs 的结构体 ⇒ ⇒ 不在上面的 json! 键里）⇒ ⇒ 单独查一遍。
    if (name === "available" && resFieldNames.length) {
      for (const k of resFieldNames) {
        if (!docF.includes(k)) {
          add(
            "docs/reference/model-catalog-contract.md: available 面的字段表缺 " +
              k +
              "（可得面每行都会出这一列）⇒ ⇒ 文档落后于代码"
          );
        }
        if (!docFZh.includes(k)) {
          add(
            "docs/zh/reference/model-catalog-contract.md: available 面的字段表缺 " +
              k +
              "（可得面每行都会出这一列）⇒ ⇒ 中文版落后于代码"
          );
        }
      }
    }
  }

  // ---- ❹ 源清单面 ＋ 进度状态机（客户端照着实现 ⇒ ⇒ 文档必须写全）----
  if (!input.routerRs.includes('"/v1/models/sources"')) {
    add("src/server/mod.rs: 没有注册 /v1/models/sources（源清单面）");
  }
  for (const needle of ["neuron.models.sources/1", "/v1/models/sources"]) {
    if (!input.doc.includes(needle)) {
      add("docs/reference/model-catalog-contract.md: 没有写 " + needle + "（源清单面）");
    }
  }
  // ⚠️ **状态机那六个**（跨端一致）—— 代码与文档必须**都**写着。
  for (const st of [
    "pending",
    "in_progress",
    "verifying",
    "completed",
    "failed",
    "cancelled",
  ]) {
    if (!input.contractRs.includes(st)) {
      add("src/models/contract.rs: 进度面缺状态 " + st);
    }
    if (!input.doc.includes(st)) {
      add("docs/reference/model-catalog-contract.md: 进度面缺状态 " + st);
    }
    // ⚠️ **中文版也要齐**（2026-12-19 补）—— 两版文档都是**实现指引**
    // ⇒ ⇒ 照中文版实现的那一端客户端照样会踩空 ⇒ ⇒ ⇒ 状态机不许只在
    // ⇒ ⇒ 英文版里写全。
    if (!input.docZh.includes(st)) {
      add("docs/zh/reference/model-catalog-contract.md: 进度面缺状态 " + st);
    }
  }

  // ---- ❺ 空间判据（下载前查**目标卷**的剩余空间）----
  //
  // ⚠️ **这一格不许只写在文档里** —— 客户端看到的承诺必须与代码里的判据
  // ⇒ ⇒ 同一份（余量是常量、不足必拒、缺口必报、失败原因可分辨）。
  if (!input.spaceRs) {
    add("src/models/space.rs: 缺这一层 ⇒ ⇒ 下载前没有空间判据");
  } else {
    for (const needle of [
      "DISK_SAFETY_MARGIN_BYTES",
      "SpaceVerdict",
      "Insufficient",
      "Unknown",
      "gap_bytes",
    ]) {
      if (!input.spaceRs.includes(needle)) {
        add("src/models/space.rs: 缺 " + needle + "（空间判据的承重件）");
      }
    }
    // ⚠️ **余量必须是常量**（不许散落成魔法数）⇒ ⇒ 还要判它是个数。
    if (!/DISK_SAFETY_MARGIN_BYTES:\s*u64\s*=\s*[0-9_]+/.test(input.spaceRs)) {
      add("src/models/space.rs: 读不出安全余量常量（DISK_SAFETY_MARGIN_BYTES 必须是个数）");
    }
  }
  // ⚠️ **空间不够 ⇒ ⇒ 发起面必须拒绝**（而不是下到一半才失败）。
  if (!input.handlersRs.includes("SpaceVerdict::Insufficient")) {
    add("src/models/handlers.rs: 发起面没有「空间不够 ⇒ 拒绝」的判据");
  }
  if (!input.handlersRs.includes('"disk_space"')) {
    add("src/models/handlers.rs: 空间不足的错误参数名不是 disk_space");
  }
  // ⚠️ **失败原因必须可分辨**（空间 / 网络 / 校验 / 源 三者不许混成一个串）。
  for (const k of ["InsufficientDiskSpace", "Network", "Verification", "SourceUnavailable"]) {
    if (!input.pullerRs.includes(k)) {
      add("src/models/puller.rs: 缺失败原因类别 " + k);
    }
  }
  for (const wire of ["insufficient_disk_space", "source_unavailable"]) {
    if (!input.contractRs.includes(wire)) {
      add("src/models/contract.rs: 下载契约面缺失败原因 " + wire);
    }
    if (!input.doc.includes(wire)) {
      add("docs/reference/model-catalog-contract.md: 缺失败原因 " + wire);
    }
  }
  // ⚠️ **跨端口径写清**（Windows 与 Android 的可用空间语义不许互相套用）。
  for (const needle of [
    "GetDiskFreeSpaceExW",
    "statvfs",
    "f_bavail",
    "gap_bytes",
    "target_dir",
  ]) {
    if (!input.doc.includes(needle)) {
      add(
        "docs/reference/model-catalog-contract.md: 空间判据缺 " +
          needle +
          "（两端客户端照着实现 ⇒ ⇒ 文档不许省）"
      );
    }
  }

  // ---- ❻ 摘要那一格（2026-12-17 补）——
  //
  // ⚠️ **三件事都要有判据**：
  //   ❶ **对不上 ⇒ 不许落盘**（校验不过 ⇒ ⇒ 删掉 ＋ 响亮失败）
  //   ❷ **摘要要报给客户端**（落盘清单里那一行才敢写 verified: true）
  //   ❸ **CLI 兜底那条腿也要验**（CLI 自己不验 ⇒ ⇒ 不验＝坏字节照样落盘）
  // ⇒ ⇒ ⇒ 三件都不许只写在文档里。
  if (!input.planRs.includes("checksum mismatch")) {
    add("src/models/plan.rs: 没有「摘要对不上 ⇒ 响亮失败」⇒ ⇒ 坏字节会落盘");
  }
  if (!input.planRs.includes("file_sha256: file.sha256.clone()")) {
    add("src/models/plan.rs: 进度事件没有带上逐文件摘要 ⇒ ⇒ 客户端的落盘清单是空的");
  }
  if (!input.modelscopeRs.includes("checksum mismatch")) {
    add("src/models/modelscope.rs: CLI 兜底那条腿没有验摘要 ⇒ ⇒ 那一腿坏字节会落盘");
  }
  if (!input.pullerRs.includes("FailureKind::SourceUnavailable")) {
    add("src/models/puller.rs: 「一个源都探不通」没有归类成 source_unavailable ⇒ ⇒ 客户端分不出");
  }

  // ---- ❼ 删除面（2026-12-18 那一刀）----
  //
  // ⚠️ **四条承重不变量**，每一条都要有判据（不许只写在文档里）：
  //   ❶ **删除必须由 neuron 执行** ⇒ ⇒ 实现里真的有删盘那一动作
  //   ❷ **越界必须拒绝** ⇒ ⇒ 守卫在、理由在（客户端据此分辨）
  //   ❸ **未安装目标的语义明确** ⇒ ⇒ 契约面写着「幂等成功」
  //   ❹ **删完能报出字节数与文件清单** ⇒ ⇒ 报告面与两版文档都写着
  // ⚠️ **空间面复用既有接口** ⇒ ⇒ 删完的可用空间变化要可查 ⇒ ⇒ 但**不许另写
  // 一套卷空间查询**（那会与下载面漂 ⇒ ⇒ 两端读到的数不是同一个）。
  if (!input.removalRs) {
    add(
      "src/models/removal.rs: 缺这一层 ⇒ ⇒ 删除不是 neuron 执行（客户端只能自己删 ⇒ ⇒ 两端各写一套）"
    );
  } else {
    for (const needle of [
      "remove_dir_all", // ❶ 真的删盘
      "resolve_removal_target", // ❷ 安全闸
      "outside_managed_root", // ❷ 越界理由
      "target_too_shallow", // ❷ 形状不对
      "not_installed", // ❸ 没装 ⇒ 幂等成功
      "bytes_deleted", // ❹ 字节数
      "files_deleted", // ❹ 文件清单
      "space::free_bytes_at", // ❹ 空间面复用既有接口
    ]) {
      if (!input.removalRs.includes(needle)) {
        add("src/models/removal.rs: 缺 " + needle + "（删除面的承重件）");
      }
    }
    // ⚠️ **不许另写一套卷空间查询**（那会与下载面漂 ⇒ ⇒ 两端读到的数不是同一个）。
    for (const forbidden of ["GetDiskFreeSpaceExW", "statvfs", "f_bavail"]) {
      if (input.removalRs.includes(forbidden)) {
        add(
          "src/models/removal.rs: 自己写了一套卷空间查询（" +
            forbidden +
            "）⇒ ⇒ 必须复用 space::free_bytes_at（下载面与删除面读同一个数）"
        );
      }
    }
  }
  // ⚠️ **删除动作必须挂在 HTTP 面上**（neuron 执行 ⇒ ⇒ 客户端有路可调）。
  if (!input.routerRs.includes('"/v1/models/delete"')) {
    add("src/server/mod.rs: 没有注册 /v1/models/delete（删除面）");
  }
  if (!input.handlersRs.includes("remove_model")) {
    add("src/models/handlers.rs: 没有 remove_model（删除动作没有处理器）");
  }
  if (!input.handlersRs.includes("RemovalOutcome")) {
    add("src/models/handlers.rs: 删除处理器没有用 RemovalOutcome（结论那一格不许手搓）");
  }
  // ⚠️ **拒绝理由必须可分辨**（客户端要分辨「越界」与「没装」）。
  for (const param of [
    "target_outside_managed_root",
    "invalid_model_id",
    "target_too_shallow",
  ]) {
    if (!input.contractRs.includes(param)) {
      add("src/models/contract.rs: 删除契约面缺拒绝理由 " + param);
    }
    if (!input.doc.includes(param)) {
      add("docs/reference/model-catalog-contract.md: 缺拒绝理由 " + param);
    }
    if (!input.docZh.includes(param)) {
      add("docs/zh/reference/model-catalog-contract.md: 缺拒绝理由 " + param);
    }
  }
  // ⚠️ **报告面与两版文档不许漂**（字节数／文件清单／空间三格）。
  for (const k of [
    "bytes_deleted",
    "file_count",
    "files_deleted",
    "free_bytes_before",
    "free_bytes_after",
    "reclaimed_bytes",
    "outcome",
    "not_installed_semantics",
  ]) {
    if (!input.contractRs.includes(k)) {
      add("src/models/contract.rs: 删除契约面缺 " + k);
    }
    if (!input.doc.includes(k)) {
      add("docs/reference/model-catalog-contract.md: 删除面缺 " + k);
    }
    if (!input.docZh.includes(k)) {
      add("docs/zh/reference/model-catalog-contract.md: 删除面缺 " + k);
    }
  }
  // ⚠️ **「删除由 neuron 执行」这句话要写进两版文档**（客户端照着实现 ⇒ ⇒
  // ⇒ 不许有一端以为「自己删」）。
  if (!input.doc.includes("neuron performs the deletion")) {
    add(
      "docs/reference/model-catalog-contract.md: 没有写「neuron performs the deletion」（客户端不许自己删盘上的文件）"
    );
  }
  if (!input.docZh.includes("删除由 neuron 执行")) {
    add(
      "docs/zh/reference/model-catalog-contract.md: 没有写「删除由 neuron 执行」（客户端不许自己删盘上的文件）"
    );
  }
  // ⚠️ **删除面也要有契约版本与路径**（文档 ↔ 代码不许漂）。
  for (const needle of ["neuron.models.removal/1", "/v1/models/delete"]) {
    if (!input.doc.includes(needle)) {
      add("docs/reference/model-catalog-contract.md: 没有写 " + needle + "（删除面）");
    }
    if (!input.docZh.includes(needle)) {
      add("docs/zh/reference/model-catalog-contract.md: 没有写 " + needle + "（删除面）");
    }
  }

  // ---- ❽ 类型/分类面（2026-12-19「模型类型分类面」那一刀）----
  //
  // ⚠️ **四条承重不变量**（每一条都要有判据，不许只写在文档里）：
  //   ❶ **云端 API 那一族被正确归类** ⇒ ⇒ `cloud_only` ＋ `local: false`
  //   ❷ **类型面里不许出现 engine_impl 的值当类型** ⇒ ⇒ 客户端不会再造出
  //      一档「Cloud」
  //   ❸ **每一族都要带 neuron's 原话** ⇒ ⇒ 客户端不许自己编一句
  //   ❹ **取值表是闭集** ⇒ ⇒ 多一档少一档客户端就不认识那一档
  if (!input.categoryRs) {
    add(
      "src/models/category.rs: 缺这一层 ⇒ ⇒ 模型类型只能由客户端自己派生（两端各派生各的 ⇒ ⇒ 口径会漂）"
    );
  } else {
    for (const needle of [
      "neuron.models.categories/1",
      "categories_surface",
      "describe_categories",
      "model_types",
      "model_categories",
      "local_ready",
      "local_downloadable",
      "local_runtime_only",
      "cloud_only",
      "hardware_insufficient",
      "architecture_unsupported",
    ]) {
      if (!input.categoryRs.includes(needle)) {
        add("src/models/category.rs: 缺 " + needle + "（类型面的承重件）");
      }
    }
    // ⚠️ **类型面不许出现 engine_impl 的值当类型** —— 「cloud」是
    // engine_impl，**不是**模型类型（那一档就是这么长出来的）。
    //
    // ⚠️ **只看代码**（注释与测试模块不算）⇒ ⇒ 文档里说明「cloud 是什么」
    // 不算违规，测试里断言 engine_impl == "cloud" 也不算违规。
    const categoryCore = input.categoryRs.split("#[cfg(test)]")[0];
    if (/"cloud"/.test(stripRustComments(categoryCore))) {
      add(
        'src/models/category.rs: 出现了字面量 "cloud" ⇒ ⇒ 那是 engine_impl，不是模型类型' +
          "（类型面里出现它 ⇒ ⇒ 客户端又会造出一档「Cloud」）"
      );
    }
    // ⚠️ **每一族的 local 标记**（客户端靠它决定「这一族进不进本地模型页」）。
    for (const [id, want] of [
      ["local_ready", true],
      ["local_downloadable", true],
      ["local_runtime_only", true],
      ["cloud_only", false],
      ["hardware_insufficient", false],
      ["architecture_unsupported", false],
    ]) {
      const flag = categoryLocalFlag(input.categoryRs, id);
      if (flag === null) {
        add("src/models/category.rs: 分类 " + id + " 的 local 标记读不出来");
      } else if (flag !== want) {
        add(
          "src/models/category.rs: 分类 " +
            id +
            " 的 local 标记必须是 " +
            want +
            "（实际 " +
            flag +
            "）⇒ ⇒ 客户端会把它装错档"
        );
      }
    }
  }
  // ⚠️ **「明确不支持」那一族的分类声明**（分类与 neuron's 原话**同源**）。
  if (!input.capabilitiesRs) {
    add("src/capabilities/catalog.rs: 读不到 ⇒ ⇒ 分类声明查不了");
  } else {
    const cloudDecl = (
      input.capabilitiesRs.match(/category:\s*UnsupportedCategory::CloudOnly/g) || []
    ).length;
    const hwDecl = (
      input.capabilitiesRs.match(/category:\s*UnsupportedCategory::HardwareInsufficient/g) || []
    ).length;
    if (cloudDecl !== 3) {
      add(
        "src/capabilities/catalog.rs: 有 " +
          cloudDecl +
          " 条被声明成 CloudOnly（应当是 3 条：qwen3.8-max / -flash / -max-prime）"
      );
    }
    if (hwDecl !== 1) {
      add(
        "src/capabilities/catalog.rs: 有 " +
          hwDecl +
          " 条被声明成 HardwareInsufficient（应当是 1 条：Qwen/Qwen3.8-2.4T-A95B）"
      );
    }
    // ⚠️ **原话不许被改写** —— 「没有开放权重」这一句是 neuron's 自己的话。
    if (!input.capabilitiesRs.includes("no open weights")) {
      add(
        "src/capabilities/catalog.rs: 云端那一族的原话（no open weights）不见了 ⇒ ⇒ 理由被改写了"
      );
    }
  }
  // ⚠️ **两版文档都要写全**（客户端照着实现 ⇒ ⇒ 一端缺字段就是那一端踩空）。
  for (const needle of ["/v1/models/categories", "neuron.models.categories/1"]) {
    if (!input.doc.includes(needle)) {
      add("docs/reference/model-catalog-contract.md: 没有写 " + needle + "（类型/分类面）");
    }
    if (!input.docZh.includes(needle)) {
      add("docs/zh/reference/model-catalog-contract.md: 没有写 " + needle + "（类型/分类面）");
    }
  }

  // ⚠️⚠️ **进度面那几格必须钉住**（2026-12-19「桌面端下载模型没有进度」
  // ⇒ ⇒ 那一刀）—— 客户端的规矩是「算不出就不画」⇒ ⇒ ⇒ 服务端这一格
  // ⇒ ⇒ 缺了 ⇒ ⇒ 界面上就是**一根都没有的进度条**⇒ ⇒ ⇒ 这一层要钉住
  // ⇒ ⇒ 「总量／百分比／速度」这几件事（文档那几格由上面的「面 ↔ 文档」
  // ⇒ ⇒ 那条通用判据管着 ⇒ ⇒ 这里只钉**代码这一侧不许删**）。
  for (const k of [
    "bytes_downloaded",
    "total_bytes",
    "percent",
    "speed_bps",
    "elapsed_s",
    "eta_s",
    "current_file",
  ]) {
    if (!input.contractRs.includes('"' + k + '"')) {
      add("src/models/contract.rs: 进度契约面缺 " + k + "（客户端照着它画进度条）");
    }
  }
  // ⚠️⚠️ **客户端的义务要写进两版文档**（这一句是这一刀的产物 ⇒ ⇒
  // ⇒ 客户端照着实现才不会把「校验中」当成终态 ⇒ ⇒ ⇒ 那一格是**实测**
  // ⇒ ⇒ ⇒ 出来的：1.4 GB 的模型在 99.06% 那一格会**整段冻住**）。
  for (const needle of ["not a terminal state", "never a fake percentage"]) {
    if (!input.doc.includes(needle)) {
      add(
        "docs/reference/model-catalog-contract.md: 没有写「" +
          needle +
          "」那句（客户端照着实现才不会把「校验中」当成终态）"
      );
    }
  }
  for (const needle of ["不是终态", "绝不编百分比"]) {
    if (!input.docZh.includes(needle)) {
      add(
        "docs/zh/reference/model-catalog-contract.md: 没有写「" +
          needle +
          "」那句（客户端照着实现才不会把「校验中」当成终态）"
      );
    }
  }

  // ---- ❾ 架构轴与架构筛选（2026-12-19「架构筛选」那一刀）----
  //
  // ⚠️ **五条承重不变量**（每一条都要有判据，不许只写在文档里）：
  //   ❶ **筛选由 neuron 执行** ⇒ ⇒ 服务端那一段不许被掏空（客户端不自己筛）
  //   ❷ **「没说」不许被当成「有」** ⇒ ⇒ 没有架构值的行**永远不命中**
  //   ❸ **未知架构 ⇒ 200 空清单**（不报错）—— 与老面同一口径
  //   ❹ **三根轴都在** ⇒ ⇒ 架构轴不许被删
  //   ❺ **架构轴不许冒充类型轴** ⇒ ⇒ 分档那一维仍然是类型轴
  if (!input.filtersRs) {
    add(
      "src/models/filters.rs: 缺这一层 ⇒ ⇒ 三段筛选只能由客户端自己派生（两端各筛各的 ⇒ ⇒ 口径会漂）"
    );
  } else {
    for (const needle of [
      "architecture_tokens",
      "matches_architecture",
      "parse_filter_values",
      "apply_filters",
      "ARCHITECTURE_PARAM",
      "ACCEL_PARAM",
      "ENGINE_PARAM",
      "ARCHITECTURE_VOCABULARY",
      "ACCEL_VOCABULARY",
      "ENGINE_VOCABULARY",
      "FILTER_MATCH_RULE",
      "ENGINE_ACCELS",
      "backend_token",
      "leg_available",
      "engine_unavailable_reason",
      "NON_LOCAL_BACKENDS",
      "list_supported_models_filtered",
      "list_available_models_filtered",
    ]) {
      if (!input.filtersRs.includes(needle)) {
        add("src/models/filters.rs: 缺 " + needle + "（三段筛选的承重件）");
      }
    }
    // ⚠️ **「没说」不许被当成「有」** —— 没有那一维值的行必须**永不命中**
    // （「没声明」不是「有一个叫 null 的架构」）。
    if (!input.filtersRs.includes("unwrap_or(false)")) {
      add(
        'src/models/filters.rs: 没有「没有这一维的值 ⇒ 永不命中」那条兜底 ⇒ ⇒ 「没说」的条目会被筛进来'
      );
    }
    // ⚠️ **命中口径要写出来**（客户端照着它解释命中）。
    if (!input.filtersRs.includes("never matches")) {
      add(
        "src/models/filters.rs: 命中口径里没有「never matches」那句（客户端照着它解释命中）"
      );
    }
    // ⚠️ **云端那一族没有本地后端** ⇒ ⇒ 「Cloud」那一档在后端引擎轴上
    // ⇒ ⇒ 也长不出来（不许把 cloud 算成一个后端）。
    //
    // ⚠️ **只看代码**（注释与测试模块不算）⇒ ⇒ 注释里说明「cloud 是什么」
    // 不算违规，测试里断言 backend_token("cloud") == None 也不算违规。
    const filtersCore = stripRustComments(input.filtersRs.split("#[cfg(test)]")[0]);
    if (/"cloud"/.test(filtersCore)) {
      add(
        'src/models/filters.rs: 代码里出现了字面量 "cloud" ⇒ ⇒ 云端 API 不是后端 ⇒ ⇒ 那一族会在后端引擎轴上长出来'
      );
    }
    // ⚠️ **后端词表只有腿表一个来源** —— 第二份手写的后端名单就是漂移源
    // （2026-12-22「目录面按本构建真有的腿广告」那一刀把腿表立成了真相源）。
    if (input.filtersRs.includes("EXECUTION_BACKENDS")) {
      add(
        "src/models/filters.rs: 又出现了一份手写的后端名单 EXECUTION_BACKENDS ⇒ ⇒ 后端词表有两个来源 ⇒ ⇒ 必然漂"
      );
    }
    // ⚠️ **后端词元必须从腿表派生** —— backend_token 里不许凭空造词元。
    const tokenBody = (input.filtersRs.split("pub fn backend_token")[1] || "").split("\n}")[0];
    if (!tokenBody.includes("leg_feature") || !tokenBody.includes("leg_owner")) {
      add(
        "src/models/filters.rs: backend_token 没有从腿表（leg_feature／leg_owner）派生 ⇒ ⇒ 后端词元会与腿表漂"
      );
    }
    // ⚠️ **加速档那一张表的键 ＝ 腿的主人**（腿表里别名各占一行、主人排在
    // 最前）⇒ ⇒ 后端词元与加速档那一张表**不会各说各话**。
    const accelTable = (input.filtersRs.split("pub const ENGINE_ACCELS")[1] || "").split("];")[0];
    const accelKeys = [...accelTable.matchAll(/\(\s*"([a-z0-9_-]+)",\s*&\[/g)].map((m) => m[1]);
    const legTable = (input.capabilitiesRs.split("pub const ENGINE_LEGS")[1] || "").split("];")[0];
    const legs = [...legTable.matchAll(/\("([a-z0-9_-]+)",\s*"([^"]*)"\)/g)].map((m) => [m[1], m[2]]);
    const legOwner = new Map();
    for (const [name, leg] of legs) {
      if (leg !== "" && !legOwner.has(leg)) legOwner.set(leg, name);
    }
    const tokenOf = (name) => {
      const hit = legs.find(([n]) => n === name);
      if (!hit) return null;
      if (hit[1] === "") return name;
      return legOwner.get(hit[1]) || name;
    };
    const allTokens = new Set(legs.map(([n]) => tokenOf(n)).filter(Boolean));
    for (const key of accelKeys) {
      if (!allTokens.has(key)) {
        add(
          "src/models/filters.rs: 加速档那一张表的键 " +
            key +
            " 不是腿表里任何一条腿的主人 ⇒ ⇒ 那个后端永远查不到加速档"
        );
      }
    }
    // ⚠️ **反方向**：目录里真在用的后端，加速档那一张表里必须有一行
    // ⇒ ⇒ 否则「按加速档筛」会漏掉它。
    const usedEngines = [
      ...(input.capabilitiesRs || "").matchAll(/cap\(\s*"([a-z0-9_-]+)"/g),
    ].map((m) => m[1]);
    const usedTokens = new Set();
    for (const name of usedEngines) {
      const tok = tokenOf(name);
      if (tok) usedTokens.add(tok);
    }
    for (const tok of usedTokens) {
      if (!accelKeys.includes(tok)) {
        add(
          "src/models/filters.rs: 目录里真在用的后端 " +
            tok +
            " 在加速档那一张表里没有一行 ⇒ ⇒ 按加速档筛会漏掉它"
        );
      }
    }
  }
  // ⚠️ **两张目录面都要吃这个筛选** ⇒ ⇒ 路由必须指向带筛选的处理器。
  for (const handler of [
    "list_supported_models_filtered",
    "list_available_models_filtered",
  ]) {
    if (!input.routerRs.includes(handler)) {
      add("src/server/mod.rs: 路由没有指向 " + handler + "（这一面不吃架构筛选）");
    }
  }
  // ⚠️ **每一行都要带词元**（筛不了 ⇒ ⇒ 客户端拿不到可筛的值）。
  for (const k of ['"architectures"', '"accels"', '"engines"']) {
    if (!input.contractRs.includes(k)) {
      add(
        "src/models/contract.rs: 支持面／可得面没有 " +
          k +
          " 那一格 ⇒ ⇒ 客户端那一维筛不了"
      );
    }
  }
  // ⚠️ **第三根轴**（架构轴）不许被删 ⇒ ⇒ 客户端不用自己派生筛选项。
  for (const needle of [
    "architecture_axis",
    "accel_axis",
    "engine_axis",
    "model_architectures",
    "model_accels",
    "model_engines",
    "local_count",
  ]) {
    if (!input.categoryRs || !input.categoryRs.includes(needle)) {
      add("src/models/category.rs: 缺 " + needle + "（三根筛选轴的承重件）");
    }
  }
  // ⚠️ **两版文档都要写清筛选语义**（客户端照着实现 ⇒ ⇒ 漂了就有一端踩空）。
  for (const needle of ["?architecture=", "?accel=", "?engine_impl="]) {
    if (!input.doc.includes(needle)) {
      add("docs/reference/model-catalog-contract.md: 没有写 " + needle + "（筛选的参数）");
    }
    if (!input.docZh.includes(needle)) {
      add("docs/zh/reference/model-catalog-contract.md: 没有写 " + needle + "（筛选的参数）");
    }
  }
  if (!input.doc.includes("200 with an empty list")) {
    add(
      "docs/reference/model-catalog-contract.md: 没有写「200 with an empty list」那句（未知架构 ⇒ 空清单，不报错）"
    );
  }
  if (!input.docZh.includes("空清单")) {
    add(
      "docs/zh/reference/model-catalog-contract.md: 没有写「空清单」那句（未知架构 ⇒ 空清单，不报错）"
    );
  }

  // ---- ❿ 三根筛选的内容级判据（2026-12-22「与新腿口径对齐」那一刀）----
  //
  // ⚠️ **点名要抓的两条**：
  //   ❶ **「架构筛选这一格没生效」** ⇒ ⇒ 筛选那一段里必须真的按三段筛；
  //   ❷ **「支持面／可得面两处口径不一致」** ⇒ ⇒ 两面必须走**同一段实现**。
  // ⚠️ **另有两条承重不变量**：
  //   ❸ **三面（支持面／可得面／类型面）共用同一段实现** ⇒ ⇒ 两端读到的是
  //      **同一个数**；
  //   ❹ **缺腿的那一行要带一句原因** ⇒ ⇒ 两批目录面语义不许各说各话。
  {
    // ❶ **三段筛选必须真的按三段筛** —— 筛选那一段里三个维度字段名都得在。
    const dimsBlock = (input.filtersRs.split("let dims:")[1] || "").split("];")[0];
    for (const f of ['"architectures"', '"accels"', '"engines"']) {
      if (!dimsBlock.includes(f)) {
        add(
          "src/models/filters.rs: 三段筛选那一段里没有 " +
            f +
            " ⇒ ⇒ 那一维根本没筛（客户端会以为筛了）"
        );
      }
    }
    // ⚠️ **两个包装处理器都必须真的调筛选**（少一个 ⇒ ⇒ 那一面不吃筛选）。
    const applyCalls = (input.filtersRs.match(/apply_filters\(&mut payload, &query\)/g) || []).length;
    if (applyCalls < 2) {
      add(
        "src/models/filters.rs: 两个包装处理器里至少有一个没调 apply_filters ⇒ ⇒ 那一面不吃筛选"
      );
    }
    // ❷ **两面必须走同一段实现** —— contract.rs 里每一处 `"architectures":`
    // 都必须来自 filters::dimensions 的返回值（自己算 ⇒ ⇒ 两面会各说各话）。
    const contractTotal = (input.contractRs.match(/"architectures":/g) || []).length;
    const contractViaDims = (
      input.contractRs.match(/"architectures":\s*[A-Za-z_][A-Za-z0-9_]*\.architectures/g) || []
    ).length;
    if (contractTotal !== contractViaDims) {
      add(
        "src/models/contract.rs: 有一处自己算 architectures ⇒ ⇒ 支持面与可得面可能不是同一段实现 ⇒ ⇒ 两处口径会不一致"
      );
    }
    // ❸ **三面共用同一段实现** —— 走 filters::dimensions 的地方必须够数
    // （支持面两处 ＋ 可得面两处 ＋ 类型面三处）。
    const contractCalls = (input.contractRs.match(/super::filters::dimensions\(/g) || []).length;
    if (contractCalls < 5) {
      add(
        "src/models/contract.rs: 走 filters::dimensions 的地方少于 5 处（支持面两处 ＋ 可得面两处 ＋ 手放那两处）⇒ ⇒ 有一面自己算 ⇒ ⇒ 两处口径会不一致"
      );
    }
    const categoryCalls = (input.categoryRs.match(/super::filters::dimensions\(/g) || []).length;
    if (categoryCalls < 3) {
      add(
        "src/models/category.rs: 走 filters::dimensions 的地方少于 3 处 ⇒ ⇒ 类型面自己算 ⇒ ⇒ 三面口径会不一致"
      );
    }
    // ❹ **缺腿的那一行要带一句原因**（与目录面同源同句）。
    for (const [name, text] of [
      ["src/models/contract.rs", input.contractRs],
      ["src/models/category.rs", input.categoryRs],
    ]) {
      if (!text.includes("engine_unavailable_reason")) {
        add(
          name +
            ": 缺 engine_unavailable_reason 那一格 ⇒ ⇒ 缺腿的那一行只有「unavailable」没有「为什么」⇒ ⇒ 客户端只能说谎"
        );
      }
    }
  }

  // ---- 兼容策略：`/v1/models` 的语义不许被这一刀改掉 ----
  if (!input.routerRs.includes('"/v1/models", get(crate::models::handlers::list_models)')) {
    add("src/server/mod.rs: `/v1/models` 的既有注册被动了 ⇒ ⇒ 兼容策略破功");
  }

  return violations;
}

/** 跑一遍真实的盘上文件。 */
export function run() {
  const input = {
    profilesJson: read(PROFILES) ?? "",
    resourcesRs: read(RESOURCES_RS) ?? "",
    contractRs: read(CONTRACT_RS) ?? "",
    routerRs: read(ROUTER_RS) ?? "",
    doc: read(DOC) ?? "",
    docZh: read(DOC_ZH) ?? "",
    spaceRs: read(SPACE_RS) ?? "",
    handlersRs: read(HANDLERS_RS) ?? "",
    pullerRs: read(PULLER_RS) ?? "",
    planRs: read(PLAN_RS) ?? "",
    modelscopeRs: read(MODELSCOPE_RS) ?? "",
    removalRs: read(REMOVAL_RS) ?? "",
    categoryRs: read(CATEGORY_RS) ?? "",
    capabilitiesRs: read(CAPABILITIES_RS) ?? "",
    filtersRs: read(FILTERS_RS) ?? "",
  };
  const missing = [];
  if (!existsSync(PROFILES)) missing.push(PROFILES);
  if (!existsSync(RESOURCES_RS)) missing.push(RESOURCES_RS);
  if (!existsSync(CONTRACT_RS)) missing.push(CONTRACT_RS);
  if (!existsSync(ROUTER_RS)) missing.push(ROUTER_RS);
  if (!existsSync(DOC)) missing.push(DOC);
  if (!existsSync(DOC_ZH)) missing.push(DOC_ZH);
  if (!existsSync(SPACE_RS)) missing.push(SPACE_RS);
  if (!existsSync(HANDLERS_RS)) missing.push(HANDLERS_RS);
  if (!existsSync(PULLER_RS)) missing.push(PULLER_RS);
  if (!existsSync(PLAN_RS)) missing.push(PLAN_RS);
  if (!existsSync(MODELSCOPE_RS)) missing.push(MODELSCOPE_RS);
  if (!existsSync(REMOVAL_RS)) missing.push(REMOVAL_RS);
  if (!existsSync(CATEGORY_RS)) missing.push(CATEGORY_RS);
  if (!existsSync(CAPABILITIES_RS)) missing.push(CAPABILITIES_RS);
  if (!existsSync(FILTERS_RS)) missing.push(FILTERS_RS);
  if (missing.length) {
    return { violations: ["缺文件: " + missing.join(", ")] };
  }
  return { violations: check(input) };
}

/**
 * **在某个锚点之后**改第一处 —— 变异探针要精确命中那一块。
 */
export function scopedReplace(src, anchor, needle, replacement) {
  const i = src.indexOf(anchor);
  if (i < 0) return src;
  return src.slice(0, i) + src.slice(i).replace(needle, replacement);
}

/** 自检 —— 证明这闸**有牙**。 */
export function selftest() {
  const base = {
    profilesJson: readFileSync(PROFILES, "utf8"),
    resourcesRs: readFileSync(RESOURCES_RS, "utf8"),
    contractRs: readFileSync(CONTRACT_RS, "utf8"),
    routerRs: readFileSync(ROUTER_RS, "utf8"),
    doc: readFileSync(DOC, "utf8"),
    docZh: readFileSync(DOC_ZH, "utf8"),
    spaceRs: readFileSync(SPACE_RS, "utf8"),
    handlersRs: readFileSync(HANDLERS_RS, "utf8"),
    pullerRs: readFileSync(PULLER_RS, "utf8"),
    planRs: readFileSync(PLAN_RS, "utf8"),
    modelscopeRs: readFileSync(MODELSCOPE_RS, "utf8"),
    removalRs: readFileSync(REMOVAL_RS, "utf8"),
    categoryRs: readFileSync(CATEGORY_RS, "utf8"),
    capabilitiesRs: readFileSync(CAPABILITIES_RS, "utf8"),
    filtersRs: readFileSync(FILTERS_RS, "utf8"),
  };
  const cases = [];

  cases.push({ name: "基线（原样）", expect: 0, got: check(base).length });

  {
    const p = JSON.parse(base.profilesJson);
    if (p.profiles.length) {
      const m = JSON.parse(JSON.stringify(p));
      m.profiles[0].measurement = null;
      m.profiles[0].disk_bytes = 123;
      cases.push({
        name: "没出处却带数字",
        expect: 1,
        got: check({ ...base, profilesJson: JSON.stringify(m) }).length,
      });
    }
  }
  {
    const p = JSON.parse(base.profilesJson);
    const m = JSON.parse(JSON.stringify(p));
    const cpu = m.profiles.find(
      (x) => x.measurement && String(x.measurement.accel).toLowerCase() === "cpu"
    );
    if (cpu) {
      cpu.vram_peak_bytes = 1024;
      cases.push({
        name: "CPU 档带显存数字",
        expect: 1,
        got: check({ ...base, profilesJson: JSON.stringify(m) }).length,
      });
    }
  }
  {
    const p = JSON.parse(base.profilesJson);
    const m = JSON.parse(JSON.stringify(p));
    const gpu = m.profiles.find(
      (x) => x.measurement && String(x.measurement.accel).toLowerCase() === "gpu"
    );
    if (gpu) {
      delete gpu.vram_peak_bytes;
      cases.push({
        name: "GPU 档缺显存数字",
        expect: 1,
        got: check({ ...base, profilesJson: JSON.stringify(m) }).length,
      });
    }
  }
  {
    const p = JSON.parse(base.profilesJson);
    const m = JSON.parse(JSON.stringify(p));
    if (m.profiles.length) {
      m.profiles[0].tier = "desktop-linux-x86";
      cases.push({
        name: "未知档位",
        expect: 1,
        got: check({ ...base, profilesJson: JSON.stringify(m) }).length,
      });
    }
  }
  {
    const doc = base.doc.replace(/\| `vram_peak_bytes` \|/g, "| `vram_peak_bytes_renamed` |");
    cases.push({ name: "文档缺字段", expect: 1, got: check({ ...base, doc }).length });
  }
  {
    // ⚠️ **中文版缺字段 ⇒ ⇒ 闸必须红**（两版都是实现指引 ⇒ ⇒ 漂了就有一端踩空）。
    const docZh = base.docZh.replace(/\| `vram_peak_bytes` \|/g, "| `vram_peak_bytes_renamed` |");
    cases.push({
      name: "中文文档缺字段",
      expect: 1,
      got: check({ ...base, docZh }).length,
    });
  }
  {
    const router = base.routerRs.replace("/v1/models/available", "/v1/models/available_typo");
    cases.push({ name: "路由被删", expect: 1, got: check({ ...base, routerRs: router }).length });
  }
  {
    const router = base.routerRs.replace("/v1/models/sources", "/v1/models/sources_typo");
    cases.push({
      name: "源清单面路由被删",
      expect: 1,
      got: check({ ...base, routerRs: router }).length,
    });
  }
  {
    // ⚠️ **空间那一格被改坏 ⇒ ⇒ 闸必须红**（余量常量没了 / 拒绝路径没了）。
    const space = base.spaceRs.replace("DISK_SAFETY_MARGIN_BYTES", "SAFETY_MARGIN");
    cases.push({
      name: "空间余量常量被改名",
      expect: 1,
      got: check({ ...base, spaceRs: space }).length,
    });
  }
  {
    const handlers = base.handlersRs.replace(
      "SpaceVerdict::Insufficient",
      "SpaceVerdict::Sufficient"
    );
    cases.push({
      name: "空间不足不再拒绝",
      expect: 1,
      got: check({ ...base, handlersRs: handlers }).length,
    });
  }
  {
    const doc = base.doc.replace(/insufficient_disk_space/g, "space_problem");
    cases.push({
      name: "文档缺失败原因",
      expect: 1,
      got: check({ ...base, doc }).length,
    });
  }
  {
    // ⚠️ **全量替换**（2026-12-17 补）—— 只替第一处 ⇒ ⇒ 注释里那个先被替掉
    // ⇒ ⇒ 真键还在 ⇒ ⇒ ⇒ 闸不红 ⇒ ⇒ ⇒ 这一格必须全替。
    // ⚠️ **摘要那一格被改坏 ⇒ ⇒ 闸必须红**（不报摘要／源不可达不分类）。
    // ⚠️ **全量替换** —— 那两个词在文件里**各有两处**（跳过路径 ＋ 下载
    // ⇒ ⇒ ⇒ 路径）⇒ ⇒ ⇒ 只替第一处 ⇒ ⇒ ⇒ 判据照样绿 ⇒ ⇒ ⇒ 这闸没牙。
    const plan = base.planRs.replaceAll(
      "file_sha256: file.sha256.clone()",
      "file_sha256: None"
    );
    cases.push({
      name: "进度事件不报摘要",
      expect: 1,
      got: check({ ...base, planRs: plan }).length,
    });
  }
  {
    const puller = base.pullerRs.replaceAll(
      "FailureKind::SourceUnavailable",
      "FailureKind::Network"
    );
    cases.push({
      name: "源不可达不分类",
      expect: 1,
      got: check({ ...base, pullerRs: puller }).length,
    });
  }
  {
    const contract = base.contractRs.replaceAll("verifying", "verifing");
    cases.push({
      name: "状态机少一格",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }

  // ⚠️ **删除面那一组变异探针**（2026-12-18 那一刀）—— 每一格都必须是
  // 「改坏 ⇒ ⇒ 闸红」，否则这一组判据就是摆设。
  {
    const router = base.routerRs.replace('"/v1/models/delete"', '"/v1/models/remove_typo"');
    cases.push({
      name: "删除路由被删",
      expect: 1,
      got: check({ ...base, routerRs: router }).length,
    });
  }
  {
    const removal = base.removalRs.replaceAll("remove_dir_all", "noop_delete");
    cases.push({
      name: "删除动作被掏空",
      expect: 1,
      got: check({ ...base, removalRs: removal }).length,
    });
  }
  {
    const removal = base.removalRs.replaceAll("resolve_removal_target", "locate_target");
    cases.push({
      name: "越界守卫被改名",
      expect: 1,
      got: check({ ...base, removalRs: removal }).length,
    });
  }
  {
    const contract = base.contractRs.replaceAll(
      "not_installed_semantics",
      "missing_target_semantics"
    );
    cases.push({
      name: "未安装语义被删",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    const contract = base.contractRs.replaceAll("bytes_deleted", "removed_bytes");
    cases.push({
      name: "字节数那一格被删",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    const doc = base.doc.replaceAll("bytes_deleted", "removed_bytes");
    cases.push({
      name: "文档缺删除字段",
      expect: 1,
      got: check({ ...base, doc }).length,
    });
  }
  {
    const docZh = base.docZh.replaceAll("bytes_deleted", "removed_bytes");
    cases.push({
      name: "中文文档缺删除字段",
      expect: 1,
      got: check({ ...base, docZh }).length,
    });
  }
  {
    const removal =
      base.removalRs.replaceAll("space::free_bytes_at", "local_free_bytes") +
      "\n// statvfs\n";
    cases.push({
      name: "空间面另写一套",
      expect: 1,
      got: check({ ...base, removalRs: removal }).length,
    });
  }
  {
    const contract = base.contractRs.replaceAll(
      "target_outside_managed_root",
      "target_beyond_managed_root"
    );
    cases.push({
      name: "越界理由被改名",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    const contract = base.contractRs.replaceAll(
      "neuron.models.removal/1",
      "neuron.models.removal/2"
    );
    cases.push({
      name: "删除面版本被改",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    // ⚠️ **进度那一个字段被改名 ⇒ ⇒ 闸必须红**（客户端照着文档实现 ⇒ ⇒
    // ⇒ ⇒ 改了名而闸不红 ⇒ ⇒ 有一端客户端就踩空 ⇒ ⇒ ⇒ 进度条那一格）。
    const contract = base.contractRs.replaceAll('"percent"', '"pct"');
    cases.push({
      name: "进度字段被改名",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    // ⚠️ **英文文档丢了「校验中不是终态」那句 ⇒ ⇒ 闸必须红**（那一格是
    // ⇒ ⇒ 这一刀的产物 ⇒ ⇒ 客户端照着实现才不会把进度条撤掉）。
    const doc = base.doc.replaceAll("not a terminal state", "is a terminal state");
    cases.push({
      name: "英文文档丢了「校验中不是终态」那句",
      expect: 1,
      got: check({ ...base, doc }).length,
    });
  }
  {
    // ⚠️ **中文文档丢了同一句 ⇒ ⇒ 闸必须红**（两版都是实现指引）。
    const docZh = base.docZh.replaceAll("不是终态", "就是终态");
    cases.push({
      name: "中文文档丢了「校验中不是终态」那句",
      expect: 1,
      got: check({ ...base, docZh }).length,
    });
  }


  // ⚠️ **类型/分类面那一组变异探针**（2026-12-19 那一刀）—— 每一格都
  // 必须是「改坏 ⇒ ⇒ 闸红」，否则这一组判据就是摆设。
  {
    const router = base.routerRs.replace("/v1/models/categories", "/v1/models/categories_typo");
    cases.push({
      name: "类型面路由被删",
      expect: 1,
      got: check({ ...base, routerRs: router }).length,
    });
  }
  {
    // ⚠️ **云端那一族被改名** ⇒ ⇒ 取值表少一档 ⇒ ⇒ 闸必须红。
    const category = base.categoryRs.replaceAll("cloud_only", "cloudish");
    cases.push({
      name: "云端族被改名",
      expect: 1,
      got: check({ ...base, categoryRs: category }).length,
    });
  }
  {
    // ⚠️ **云端那一族被标成本地** ⇒ ⇒ 客户端会把它装进本地模型页 ⇒ ⇒ 红。
    const category = scopedReplace(
      base.categoryRs,
      "id: CLOUD_ONLY",
      "local: false",
      "local: true"
    );
    cases.push({
      name: "云端族被标成本地",
      expect: 1,
      got: check({ ...base, categoryRs: category }).length,
    });
  }
  {
    const category = base.categoryRs.replaceAll(
      "neuron.models.categories/1",
      "neuron.models.categories/2"
    );
    cases.push({
      name: "类型面版本被改",
      expect: 1,
      got: check({ ...base, categoryRs: category }).length,
    });
  }
  {
    const doc = base.doc.replaceAll("/v1/models/categories", "/v1/models/typ");
    cases.push({
      name: "文档缺类型面",
      expect: 1,
      got: check({ ...base, doc }).length,
    });
  }
  {
    const docZh = base.docZh.replaceAll("/v1/models/categories", "/v1/models/typ");
    cases.push({
      name: "中文文档缺类型面",
      expect: 1,
      got: check({ ...base, docZh }).length,
    });
  }
  {
    // ⚠️ **云端族的原话被改写** ⇒ ⇒ 客户端显示的理由就不是 neuron's 了。
    const capabilities = base.capabilitiesRs.replaceAll("no open weights", "no weights");
    cases.push({
      name: "云端族原话被改写",
      expect: 1,
      got: check({ ...base, capabilitiesRs: capabilities }).length,
    });
  }
  {
    // ⚠️ **engine_impl 的值当类型** ⇒ ⇒ 「Cloud」那一档又长出来了。
    const category = base.categoryRs.replace(      "pub const CATEGORY_META",      '\nconst CLOUD_TYPE: &str = "cloud";\npub const CATEGORY_META'    );
    cases.push({
      name: "engine_impl 当类型",
      expect: 1,
      got: check({ ...base, categoryRs: category }).length,
    });
  }
  {
    // ⚠️ **查找表被删** ⇒ ⇒ 客户端只能自己从条目反查分类。
    const category = base.categoryRs.replaceAll("model_categories", "model_classification");
    cases.push({
      name: "分类查找表被删",
      expect: 1,
      got: check({ ...base, categoryRs: category }).length,
    });
  }
  {
    // ⚠️ **这一面没有实现** ⇒ ⇒ 路由会 404 ⇒ ⇒ 闸必须红。
    const category = base.categoryRs.replaceAll("categories_surface", "category_surface");
    cases.push({
      name: "类型面没有实现",
      expect: 1,
      got: check({ ...base, categoryRs: category }).length,
    });
  }
  // ⚠️ **架构轴与架构筛选那一组变异探针**（2026-12-19「架构筛选」那一刀）
  // ⇒ ⇒ 每一格都必须是「改坏 ⇒ ⇒ 闸红」，否则这一组判据就是摆设。
  {
    const filters = base.filtersRs.replaceAll("apply_filters", "apply_filter");
    cases.push({
      name: "筛选那一段被掏空",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    const router = base.routerRs.replaceAll(
      "list_supported_models_filtered",
      "list_supported_models"
    );
    cases.push({
      name: "路由不再指向带筛选的处理器",
      expect: 1,
      got: check({ ...base, routerRs: router }).length,
    });
  }
  {
    const category = base.categoryRs.replaceAll("architecture_axis", "arch_axis");
    cases.push({
      name: "架构轴被删",
      expect: 1,
      got: check({ ...base, categoryRs: category }).length,
    });
  }
  {
    // ⚠️ **「没说」的条目被当成有 ⇒ ⇒ 会被筛进来**（那一族明明没有架构）。
    const filters = base.filtersRs.replaceAll("unwrap_or(false)", "unwrap_or(true)");
    cases.push({
      name: "「没说」的条目也会命中",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    const contract = base.contractRs.replaceAll('"architectures"', '"arch"');
    cases.push({
      name: "两面的词元字段被删",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    const doc = base.doc.replaceAll("?architecture=", "?arch=");
    cases.push({
      name: "英文文档缺筛选语义",
      expect: 1,
      got: check({ ...base, doc }).length,
    });
  }
  {
    const docZh = base.docZh.replaceAll("?architecture=", "?arch=");
    cases.push({
      name: "中文文档缺筛选语义",
      expect: 1,
      got: check({ ...base, docZh }).length,
    });
  }
  {
    const filters = base.filtersRs.replaceAll("architecture_tokens", "arch_tokens");
    cases.push({
      name: "架构词表算法被改名",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    const filters = base.filtersRs.replaceAll("never matches", "may match");
    cases.push({
      name: "命中口径被改写",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  // ⚠️ **三维筛选各自的那一组变异探针**（2026-12-19「三维筛选」那一刀）
  // ⇒ ⇒ 每一格都必须是「改坏 ⇒ ⇒ 闸红」。
  {
    const filters = base.filtersRs.replaceAll("ACCEL_PARAM", "ACCEL_FILTER_PARAM");
    cases.push({
      name: "加速方案那一维被掏空",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    const filters = base.filtersRs.replaceAll("ENGINE_PARAM", "ENGINE_FILTER_PARAM");
    cases.push({
      name: "后端引擎那一维被掏空",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    const filters = base.filtersRs.replaceAll("ENGINE_ACCELS", "ENGINE_ACCEL_TABLE");
    cases.push({
      name: "加速档能力表被删",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    // ⚠️ **把 cloud 算成一个后端** ⇒ ⇒ 「Cloud」那一档会在后端引擎轴上长
    // ⇒ ⇒ 出来（那正是这一维要防的那件事）⇒ ⇒ 词元必须**从腿表派生**。
    const filters = base.filtersRs.replace(
      "pub fn backend_token(engine_impl: &str) -> Option<String> {",
      'pub fn backend_token(engine_impl: &str) -> Option<String> {\n    if engine_impl == "cloud" { return Some("cloud".to_string()); }'
    );
    cases.push({
      name: "云端被算成一个后端",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    // ⚠️ **后端词表又变成手编的第二份** ⇒ ⇒ 两个来源 ⇒ ⇒ 必然漂。
    const filters = base.filtersRs.replace(
      "pub const NON_LOCAL_BACKENDS",
      'pub const EXECUTION_BACKENDS: &[&str] = &["candle"];\npub const NON_LOCAL_BACKENDS'
    );
    cases.push({
      name: "后端词表又变成手编的第二份",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    // ⚠️ **加速档那一张表的键不是腿的主人** ⇒ ⇒ 那个后端永远查不到加速档。
    const filters = base.filtersRs.replace('("paddle-ocr", &["cpu"]),', '("paddle_ocr", &["cpu"]),');
    cases.push({
      name: "加速档那一张表的键不是腿的主人",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    // ⚠️ **目录里真在用的后端在加速档那一张表里没有一行** ⇒ ⇒ 按加速档筛会漏。
    // ⚠️ **按行删**（不按字符串匹配）⇒ ⇒ 不受行尾（CRLF／LF）影响。
    const filters = base.filtersRs
      .split("\n")
      .filter((l) => !l.includes('("ort", &["cpu"'))
      .join("\n");
    cases.push({
      name: "目录里真在用的后端在加速档表里没有一行",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    // ⚠️ **架构筛选那一格没生效** ⇒ ⇒ 那一维根本没筛（客户端会以为筛了）。
    const filters = base.filtersRs.replace('("architectures", &arch),', '("arch", &arch),');
    cases.push({
      name: "架构筛选那一格没生效",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    // ⚠️ **两个包装处理器里有一个不调筛选** ⇒ ⇒ 那一面不吃筛选。
    const filters = base.filtersRs.replace(
      "    apply_filters(&mut payload, &query);",
      "    let _ = &query;"
    );
    cases.push({
      name: "有一个包装处理器不调筛选",
      expect: 1,
      got: check({ ...base, filtersRs: filters }).length,
    });
  }
  {
    // ⚠️ **支持面／可得面两处口径不一致** ⇒ ⇒ 一面自己算 ⇒ ⇒ 两端读到的
    // ⇒ ⇒ 不会读到同一个数。
    const contract = base.contractRs.replace(
      '"architectures": dims.architectures,',
      '"architectures": own_architectures(bare),'
    );
    cases.push({
      name: "支持面与可得面两处口径不一致",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    // ⚠️ **有一面不走同一段实现** ⇒ ⇒ 少一处 filters::dimensions 调用。
    const contract = base.contractRs.replace(
      "        let dims = super::filters::dimensions(",
      "        let dims = own_dimensions(bare); // "
    );
    cases.push({
      name: "有一面不走同一段实现",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    // ⚠️ **缺腿的那一行没有理由** ⇒ ⇒ 客户端只知道「unavailable」，不知道为什么。
    const contract = base.contractRs.replaceAll("engine_unavailable_reason", "leg_reason_renamed");
    cases.push({
      name: "缺腿的那一行没有理由",
      expect: 1,
      got: check({ ...base, contractRs: contract }).length,
    });
  }
  {
    const doc = base.doc.replaceAll("?accel=", "?accel_tier=");
    cases.push({
      name: "英文文档缺加速方案筛选语义",
      expect: 1,
      got: check({ ...base, doc }).length,
    });
  }
  {
    const docZh = base.docZh.replaceAll("?engine_impl=", "?engine=");
    cases.push({
      name: "中文文档缺后端引擎筛选语义",
      expect: 1,
      got: check({ ...base, docZh }).length,
    });
  }
  let failed = 0;
  for (const c of cases) {
    const ok = c.expect === 0 ? c.got === 0 : c.got > 0;
    if (!ok) failed++;
    console.log(
      (ok ? "  ✔ " : "  ✘ ") +
        c.name +
        " — 期望 " +
        (c.expect === 0 ? "绿" : "红") +
        "，实得违规 " +
        c.got +
        " 条"
    );
  }
  if (failed) {
    console.error("自检失败：" + failed + " 个用例没有按预期判色 ⇒ ⇒ 这闸没有牙");
    return 1;
  }
  console.log("自检通过：" + cases.length + " 个用例全部按预期判色");
  return 0;
}

const isMain = process.argv[1] && resolve(process.argv[1]) === resolve(fileURLToPath(import.meta.url));
if (isMain) {
  if (process.argv.includes("--selftest")) {
    process.exit(selftest());
  }
  const { violations } = run();
  if (violations.length) {
    console.error("模型目录契约闸：红（" + violations.length + " 条）");
    for (const v of violations) console.error("  ✘ " + v);
    process.exit(1);
  }
  console.log("模型目录契约闸：绿");
  process.exit(0);
}
