#!/usr/bin/env node
// 实测记录表的生成器 —— 把批量实测读数变成仓内那份 `resource-profiles.json`。
//
// ⚠️ **为什么它进仓**（2026-12-17）—— `models/resources/resource-profiles.json`
// 是**入库产物**（客户端与闸都读它）⇒ ⇒ ⇒ 但它**必须能复算** ⇒ ⇒ ⇒ 生成器
// 不能躺在临时目录里 ⇒ ⇒ ⇒ 它跟表放在一起 ⇒ ⇒ ⇒ 别人拿同一批读数跑同一份
// 脚本 ⇒ ⇒ ⇒ 得到同一张表。
//
// ⚠️ **三条纪律由本脚本兜住**（宁缺勿假）——
//   ❶ 磁盘/内存必须为正数；
//   ❷ GPU 档必须有显存读数，CPU 档**不许**有显存读数（那一档根本没有显存分配）；
//   ❸ CPU 档常驻峰值 < 权重体积一半 ⇒ ⇒ **模型没真加载** ⇒ ⇒ 剔掉；
//   ❹ embedding 那一族在 CUDA 构建里恒落 CPU ⇒ ⇒ 「GPU 档」的 embedding
//     读数**不是 GPU 读数** ⇒ ⇒ 剔掉。
//
// 用法：
//   node scripts/build-resource-profiles.mjs <batch.json> [更多 batch.json …] [--inject]
//
//   --inject  ⇒ ⇒ 顺手把读数表注入两版文档（`<!-- rows:start -->` 那一段）。

import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = resolve(REPO, "models/resources/resource-profiles.json");
const DOCS = [
  resolve(REPO, "docs/reference/resource-measurements.md"),
  resolve(REPO, "docs/zh/reference/resource-measurements.md"),
];

const args = process.argv.slice(2);
const inject = args.includes("--inject");
const SRC = args.filter((a) => a !== "--inject");
if (!SRC.length) {
  console.error("用法: node scripts/build-resource-profiles.mjs <batch.json> … [--inject]");
  process.exit(2);
}

const norm = (x) => (Array.isArray(x) ? x : x ? [x] : []);
// ⚠️ **这一族在 CUDA 构建里也不上卡**（embedding 的 Auto 档恒落 CPU）。
const NO_GPU_FAMILY = new Set(["bge-base-en-v1.5", "e5-base-v2", "gte-base", "all-minilm-l6-v2"]);

const all = [];
for (const f of SRC) {
  if (!existsSync(f)) { console.error("缺文件: " + f); process.exit(3); }
  for (const row of norm(JSON.parse(readFileSync(f, "utf8")))) all.push(row);
}
console.log("读到 " + all.length + " 条实测记录");

const profiles = [];
const dropped = [];
for (const row of all) {
  const m = row.measurement || {};
  const accel = String(m.accel || "").toLowerCase();
  const label = row.model_id + "/" + row.tier + "/" + row.backend + "/" + (row.quantization || "-") + "/" + accel;
  if (!row.disk_bytes || row.disk_bytes <= 0) { dropped.push(label + " ⇒ 磁盘字节数不是正数"); continue; }
  if (!row.memory_peak_bytes || row.memory_peak_bytes <= 0) { dropped.push(label + " ⇒ 内存峰值不是正数"); continue; }
  if (accel === "gpu" && !(row.vram_peak_bytes > 0)) { dropped.push(label + " ⇒ GPU 档没有显存读数（这一档没真上卡）"); continue; }
  if (accel === "cpu" && row.vram_peak_bytes !== null && row.vram_peak_bytes !== undefined) { dropped.push(label + " ⇒ CPU 档带了显存数字"); continue; }
  if (!accel) { dropped.push(label + " ⇒ 没有 accel"); continue; }
  if (accel === "gpu" && NO_GPU_FAMILY.has(row.model_id)) {
    dropped.push(label + " ⇒ embedding 的 candle 腿恒落 CPU（src/embedding/candle.rs:83-85）⇒ ⇒ 这一档没真上卡 ⇒ ⇒ 剔掉");
    continue;
  }
  if (accel === "cpu" && row.memory_peak_bytes < row.disk_bytes * 0.5) {
    dropped.push(label + " ⇒ 常驻峰值不到权重体积的一半 ⇒ ⇒ 这一档模型没真加载 ⇒ ⇒ 剔掉");
    continue;
  }
  const anchor = "docs/reference/resource-measurements.md#" + String(row.model_id).replace(/[^a-z0-9]+/gi, "-").toLowerCase();
  profiles.push({
    model_id: row.model_id,
    tier: row.tier,
    backend: row.backend,
    quantization: row.quantization ?? null,
    disk_bytes: row.disk_bytes,
    memory_peak_bytes: row.memory_peak_bytes,
    vram_peak_bytes: accel === "gpu" ? row.vram_peak_bytes : null,
    measurement: {
      device_class: m.device_class, device: m.device, os: m.os, ram: m.ram, vram: m.vram,
      engine_impl: m.engine_impl, quantization: m.quantization, accel: m.accel,
      measured_at: m.measured_at, duration_s: m.duration_s ?? null, source: anchor,
    },
  });
}
if (dropped.length) {
  console.log("—— 剔掉 " + dropped.length + " 条（纪律不许破）——");
  for (const d of dropped) console.log("  ✘ " + d);
}

const seen = new Map();
for (const p of profiles) {
  const k = [p.model_id, p.tier, p.backend, p.quantization || "", p.measurement.accel].join("|");
  if (seen.has(k)) { console.error("重复的实测档: " + k); process.exit(4); }
  seen.set(k, true);
}

profiles.sort((a, b) =>
  a.model_id.localeCompare(b.model_id) ||
  a.tier.localeCompare(b.tier) ||
  a.measurement.accel.localeCompare(b.measurement.accel) ||
  String(a.quantization).localeCompare(String(b.quantization))
);

const file = {
  schema: "neuron.resource-profiles/1",
  generated_at: new Date().toISOString().replace(/\.\d+Z$/, "Z"),
  profiles,
};
writeFileSync(OUT, JSON.stringify(file, null, 2) + "\n", "utf8");
console.log("写出 " + OUT + "（" + profiles.length + " 条）");

// ---- 读数表（文档里那一段）----
const byModel = new Map();
for (const p of profiles) {
  if (!byModel.has(p.model_id)) byModel.set(p.model_id, []);
  byModel.get(p.model_id).push(p);
}
const anchorOf = (id) => id.replace(/[^a-z0-9]+/gi, "-").toLowerCase();
const fmt = (n) => (n === null || n === undefined ? "—" : String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ","));
const mib = (n) => (n === null || n === undefined ? "—" : (n / 1048576).toFixed(1) + " MiB");
const lines = [];
for (const [model, ps] of byModel) {
  lines.push("");
  lines.push("<a id=\"" + anchorOf(model) + "\"></a>");
  lines.push("");
  lines.push("### " + model);
  lines.push("");
  lines.push("| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |");
  lines.push("|---|---|---|---|---|---|---|---|---|");
  for (const p of ps) {
    lines.push(
      "| " + p.tier + " | " + p.backend + " | " + (p.quantization || "—") + " | " +
      p.measurement.accel + " | " + fmt(p.disk_bytes) + " B (" + mib(p.disk_bytes) + ") | " +
      fmt(p.memory_peak_bytes) + " B (" + mib(p.memory_peak_bytes) + ") | " +
      (p.vram_peak_bytes === null ? "—" : fmt(p.vram_peak_bytes) + " B (" + mib(p.vram_peak_bytes) + ")") + " | " +
      p.measurement.measured_at + " | " + (p.measurement.duration_s === null ? "—" : p.measurement.duration_s + " s") + " |"
    );
  }
}
const rows = lines.join("\n").trim();

if (inject) {
  for (const doc of DOCS) {
    if (!existsSync(doc)) { console.error("缺文档: " + doc); process.exit(5); }
    let t = readFileSync(doc, "utf8");
    const re = /(<!-- rows:start -->)[\s\S]*?(<!-- rows:end -->)/;
    if (!re.test(t)) { console.error("文档里没有 rows:start / rows:end 围栏: " + doc); process.exit(6); }
    t = t.replace(re, "$1\n\n" + rows + "\n\n$2");
    writeFileSync(doc, t, "utf8");
    console.log("注入 " + doc);
  }
}
