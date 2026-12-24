#!/usr/bin/env node
// [neuron:accel-device-identity] **设备身份面**（第 0 期）的契约闸。
//
// 闸的是**八件事**：
//
//   ❶ **卡要有身份** —— `GpuAdapter` 必须带**设备 id**（`gpu:<n>`）＋
//      **稳定指纹**（可选别名）＋ **物理槽位** ＋ **显存来源**（证词）
//      ⇒ ⇒ 缺一 ⇒ ⇒ 闸红（枚举出来的卡**没法被指名**）。
//
//   ❷ **id 的格式不许各处硬编** —— 必须由 `gpu_device_id` 一处产出
//      ⇒ ⇒ 格式被改 ⇒ ⇒ 闸红。
//
//   ❸ **卡级参数已贯穿三条腿** —— candle／ORT／llama.cpp 都必须接受
//      `device_index`；**任何一条腿把设备序号写死 0** ⇒ ⇒ 闸红
//      （这正是「把 device_index 硬编回 0 ⇒ ⇒ 闸红」那条变异探针）。
//
//   ❹ **新端点上线** —— `GET /v1/accel/devices` 必须注册，且新面模块在位。
//
//   ❺ **三态纪律** —— 新面必须同时出现 `measured`／`absent`／`undetectable`；
//      **显存余量**今天没有读数 ⇒ ⇒ 必须是 `undetectable` ＋ 有 why
//      ⇒ ⇒ 谁把它写成 `measured` ⇒ ⇒ 闸红（不许拿总量冒充余量）。
//
//   ❻ **既有面一字未改** —— `/v1/accel/status` 的既有键必须逐字还在
//      ⇒ ⇒ 移动端（在读那一面）零影响。
//
//   ❼ **ROCm 的入口留好，但不许开** —— `ort` 依赖的 feature 列表里不许出现
//      `rocm`；`ort-rocm` 这一档必须存在（入口留着）且**不在** default 里。
//
//   ❽ **请求通道存在** —— `requested_device_index()`（`NEURON_DEVICE_INDEX`）
//      必须存在，且**默认 0** ⇒ ⇒ 行为逐字不变。
//
// 用法：
//   node scripts/check-accel-device-identity.mjs
//   node scripts/check-accel-device-identity.mjs --selftest   # 证明这闸能红
//
// 退出码：0 = 全绿，1 = 有违规（逐条报出来），2 = 用法错。

import { readFileSync, existsSync, mkdtempSync, writeFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");

const REL = {
  accel: "src/accel.rs",
  accelDevices: "src/accel_devices.rs",
  serverAccelDevices: "src/server/accel_devices.rs",
  serverMod: "src/server/mod.rs",
  handlers: "src/server/handlers.rs",
  ortEp: "src/runtime_artifacts/ort_ep.rs",
  llama: "src/llm/llamacpp_runtime.rs",
  cargo: "Cargo.toml",
};

/** ⚠️ candle 各腿的设备构造落点（**逐条腿**钉住，不许只查一条）。 */
const CANDLE_LEGS = [
  "src/llm/candle_runtime.rs",
  "src/embedding/candle.rs",
  "src/embedding/gemma2/runtime.rs",
  "src/rerank/candle.rs",
  "src/rerank/jina.rs",
  "src/rerank/mxbai.rs",
  "src/asr/whisper.rs",
  "src/chronos2/candle_runtime.rs",
  "src/mage_vl/runtime.rs",
  "src/music/ace_step_runtime.rs",
  "src/imagegen/moss_image/mod.rs",
];

/** ⚠️ **写死 0** 的设备构造（⇒ ⇒ 就是「没贯穿卡级参数」的样子）。 */
const HARD_CODED = [
  "Device::new_cuda(0)",
  "Device::new_metal(0)",
  "Device::cuda_if_available(0)",
];

/** ⚠️ `/v1/accel/status` 的**既有键**（移动端在读 ⇒ ⇒ 一字不许少）。 */
const STATUS_KEYS = [
  '"object": "accel_status"',
  '"platform"',
  '"requested"',
  '"engine_effective"',
  '"probe"',
  '"probe_notes"',
  '"capability_matrix"',
  '"engine"',
  '"provider"',
  '"device"',
  '"device_class"',
  '"note"',
];

/** ⚠️ 行尾归一 —— 仓里是 CRLF ⇒ ⇒ 判据与变异都按 LF 走 ⇒ ⇒ 不被行尾坑。 */
const norm = (s) => s.replace(/\r\n/g, "\n");

/** ⚠️ 压掉空白 —— 「逐字比对」要**忽略排版**（缩进／换行），但**不许**忽略键名。 */
const flatOf = (s) => s.replace(/\s+/g, " ").trim();

function readOrNull(root, rel) {
  const p = join(root, rel);
  if (!existsSync(p)) return null;
  return norm(readFileSync(p, "utf8"));
}

export function checkAccelDeviceIdentity(root) {
  const findings = [];
  const add = (rule, msg) => findings.push({ rule, msg });

  const accel = readOrNull(root, REL.accel);
  if (!accel) { add("D1", "缺 " + REL.accel + " ⇒ ⇒ 判不了"); return findings; }

  // ❶ 卡要有身份。
  for (const field of [
    "pub id: String",
    "pub fingerprint: Option<String>",
    "pub pci_slot: Option<String>",
    "pub memory_source: GpuMemorySource",
  ]) {
    if (!accel.includes(field)) {
      add("D1", "GpuAdapter 缺「" + field + "」⇒ ⇒ 枚举出来的卡**没法被指名**");
    }
  }

  // ❷ id 的格式不许各处硬编。
  if (!/pub fn gpu_device_id\(index: usize\) -> String \{\s*format!\("gpu:\{index\}"\)/.test(accel)) {
    add("D2", "设备 id 必须由 gpu_device_id() 一处产出（格式 gpu:<n>）⇒ ⇒ 现在这一处不认");
  }

  // ❽ 请求通道存在 ＋ 默认 0。
  if (!accel.includes("pub fn requested_device_index() -> u32")) {
    add("D8", "缺 requested_device_index() ⇒ ⇒ 卡级序号没有入口");
  }
  if (!accel.includes("NEURON_DEVICE_INDEX")) {
    add("D8", "缺 NEURON_DEVICE_INDEX 通道 ⇒ ⇒ 客户端点名的卡没有落点");
  }
  if (!/fn requested_device_index\(\) -> u32 \{[\s\S]{0,900}?Err\(_\) => 0/.test(accel)) {
    add("D8", "requested_device_index() 的**缺省必须是 0** ⇒ ⇒ 否则「改动前的行为」被改了");
  }

  // ❸ candle 各腿：接受 device_index ＋ **不许**写死 0。
  for (const leg of CANDLE_LEGS) {
    const src = readOrNull(root, leg);
    if (!src) { add("D3", "缺 " + leg + " ⇒ ⇒ 判不了"); continue; }
    if (!src.includes("device_index")) {
      add("D3", leg + "：没有 device_index ⇒ ⇒ 这一条腿**没**接受卡级参数");
    }
    for (const hard of HARD_CODED) {
      if (src.includes(hard)) {
        add("D3", leg + "：设备构造写死「" + hard + "」⇒ ⇒ 卡级参数没贯穿到这一条腿");
      }
    }
  }

  // ❸ ORT 那条腿。
  const ortEp = readOrNull(root, REL.ortEp);
  if (!ortEp) { add("D3", "缺 " + REL.ortEp + " ⇒ ⇒ 判不了"); }
  else {
    if (!/pub fn attach_ep\([\s\S]*?device_index: u32/.test(ortEp)) {
      add("D3", "ORT 的 attach_ep 没接受 device_index ⇒ ⇒ ORT 那条腿**没**接受卡级参数");
    }
    if (!ortEp.includes("set_gpu_device")) {
      add("D3", "ORT 没接上游的 ort::ep::set_gpu_device ⇒ ⇒ 指名卡**到不了** EP");
    } else if (!/set_gpu_device\(\s*device_index/.test(ortEp)) {
      add("D3", "ORT 的 set_gpu_device 没带 device_index ⇒ ⇒ 指名卡**到不了** EP");
    }
    if (!ortEp.includes("with_device_id")) {
      add("D3", "ORT 的 EP 没带 with_device_id ⇒ ⇒ 指名卡**到不了** EP");
    }
    if (!ortEp.includes("get_gpu_device")) {
      add("D3", "ORT 没有上游读回（get_gpu_device）⇒ ⇒ 「实际生效的卡」读不回来");
    }
  }

  // ❸ llama.cpp 那条腿。
  const llama = readOrNull(root, REL.llama);
  if (!llama) { add("D3", "缺 " + REL.llama + " ⇒ ⇒ 判不了"); }
  else {
    if (!llama.includes("list_llama_ggml_backend_devices")) {
      add("D3", "llama.cpp 侧没有设备枚举（list_llama_ggml_backend_devices）⇒ ⇒ 从不向 llama.cpp 问「有几张卡」");
    }
    if (!llama.includes("max_devices")) {
      add("D3", "llama.cpp 侧没有设备上限（max_devices）⇒ ⇒ 枚举没做完");
    }
    if (!llama.includes("with_devices")) {
      add("D3", "llama.cpp 侧没有承接 devices ⇒ ⇒ 指名卡**到不了** llama.cpp");
    } else if (!/\.with_devices\(&\[[^\]]*ggml_index[^\]]*\]\)/.test(llama)) {
      add("D3", "llama.cpp 侧 with_devices 没带那张卡（ggml 序号）⇒ ⇒ 指名卡**到不了** llama.cpp");
    }
    // ⚠ **上游口径**（实读 llama.cpp `llama_prepare_model_devices` ＋ `llama_model_params`）：
    //   **指名卡的真正载体是 `params.devices`**（显式设备表 ⇒ 模型只用这几张设备）
    //   ⇒ ⇒ 上面那两条 `with_devices` 判据就是「指名卡到得了 llama.cpp」的落点；
    //   而 `main_gpu` 是「**模型设备表里的下标**」，且只在 `split_mode == NONE`
    //   时才被消费（默认是 LAYER）⇒ ⇒ **拿卡号当 main_gpu 传是错的** ⇒ ⇒ 钉死它。
    const mainGpu = llama.match(/with_main_gpu\(([^)]*)\)/);
    if (mainGpu && !/^\s*(0|0i32)\s*$/.test(mainGpu[1])) {
      add("D3", "llama.cpp 侧的 with_main_gpu 传的不是 0 ⇒ ⇒ main_gpu 是**模型设备表里的下标**（本刀只钉一张 ⇒ 下标恒为 0），拿卡号当它传是错的");
    }
    if (llama.includes("with_split_mode") || llama.includes("with_tensor_split")) {
      add("D3", "llama.cpp 侧出现 split_mode／tensor_split ⇒ ⇒ **多卡切分是第 6 期**，本刀不许越界");
    }
  }

  // ❹ 新端点上线。
  const serverAccel = readOrNull(root, REL.serverAccelDevices);
  if (!serverAccel) { add("D4", "缺 " + REL.serverAccelDevices + " ⇒ ⇒ 新端点没上线"); }
  else {
    if (!serverAccel.includes("accel_device_list")) {
      add("D4", "新端点没接设备面（accel_device_list）⇒ ⇒ 它答的不是「这台机器有什么」");
    }
    if (!serverAccel.includes("probe_unavailable")) {
      add("D4", "新端点没有 probe_unavailable ⇒ ⇒ 探不到时会**谎报「只有 CPU」**");
    }
    if (!serverAccel.includes("SERVICE_UNAVAILABLE")) {
      add("D4", "新端点没有 503 ⇒ ⇒ 探不到时不会回「判不了」");
    }
  }
  const serverMod = readOrNull(root, REL.serverMod);
  if (!serverMod) { add("D4", "缺 " + REL.serverMod + " ⇒ ⇒ 判不了"); }
  else if (!serverMod.includes('"/v1/accel/devices"')) {
    add("D4", "路由 /v1/accel/devices 没注册 ⇒ ⇒ 新端点没上线");
  }
  const accelDevices = readOrNull(root, REL.accelDevices);
  if (!accelDevices) { add("D4", "缺 " + REL.accelDevices + " ⇒ ⇒ 设备面模块没在位"); }

  // ❺ 三态纪律。
  if (accelDevices) {
    for (const state of ["measured", "absent", "undetectable"]) {
      if (!accelDevices.includes('"' + state + '"')) {
        add("D5", "设备面缺三态里的「" + state + "」⇒ ⇒ 三态词表被改窄了");
      }
    }
    if (!/free_bytes:\s*AccelFreeBytes \{[\s\S]{0,400}?state: "undetectable"/.test(accelDevices)) {
      add("D5", "显存余量（free_bytes）必须是 undetectable ⇒ ⇒ 今天全仓没有这条读数，不许拿总量冒充");
    }
    if (!/free_bytes:\s*AccelFreeBytes \{[\s\S]{0,600}?why: Some\(/.test(accelDevices)) {
      add("D5", "显存余量必须带 why ⇒ ⇒ 「探不到」不许没有原因");
    }
    for (const backend of ["candle", "llamacpp", "ort"]) {
      if (!accelDevices.includes('backend: "' + backend + '"')) {
        add("D5", "设备面缺后端「" + backend + "」⇒ ⇒ 「哪张卡能跑哪条腿」答不全");
      }
    }
    for (const field of ["pub tier: String", "pub availability: String", "pub state: String", "pub why: String"]) {
      if (!accelDevices.includes(field)) {
        add("D5", "设备面缺后端字段「" + field + "」⇒ ⇒ 后端支持度那一格形状不全");
      }
    }
    if (!accelDevices.includes("pub device_class_basis: AccelDeviceClassBasis")) {
      add("D5", "设备类必须带依据（device_class_basis）⇒ ⇒ 启发式不许当实测写");
    }
    if (!accelDevices.includes("pub source: String")) {
      add("D5", "显存必须记来源（source）⇒ ⇒ 兜底值会被当成读数");
    }
  }

  // ❻ 既有面一字未改。
  const handlers = readOrNull(root, REL.handlers);
  if (!handlers) { add("D6", "缺 " + REL.handlers + " ⇒ ⇒ 判不了"); }
  else {
    const at = handlers.indexOf("pub async fn accel_status");
    if (at < 0) add("D6", "读不到 accel_status ⇒ ⇒ 判不了");
    else {
      const body = handlers.slice(at, handlers.indexOf("\n}\n", at) + 3);
      for (const key of STATUS_KEYS) {
        if (!body.includes(key)) {
          add("D6", "/v1/accel/status 的既有键 " + key + " 不在了 ⇒ ⇒ 移动端（在读那一面）会崩");
        }
      }
      // ⚠ **逐字比对 engine_effective 那一格**（**不许**只看「键名在不在」——
      // 键名在别处也会出现 ⇒ ⇒ 那样的判据是假绿）。
      const flat = body.replace(/\s+/g, " ");
      const expected = flatOf([
        '"engine": r.engine,',
        '"provider": r.provider,',
        '"device": r.device.map(|d| d.name()),',
        '"device_class": r.device_class.name(),',
        '"note": r.note,',
      ].join(" "));
      if (!flat.includes(expected)) {
        add("D6", "/v1/accel/status 的 engine_effective 那一格**逐字**变了 ⇒ ⇒ 既有面必须一字未改");
      }
      if (body.includes("accel_device") || body.includes('"devices"')) {
        add("D6", "/v1/accel/status 被塞进了新面的内容 ⇒ ⇒ 既有面必须一字未改（新面是另一条路由）");
      }
    }
  }

  // ❼ ROCm：入口留好，但不许开。
  const cargo = readOrNull(root, REL.cargo);
  if (!cargo) { add("D7", "缺 " + REL.cargo + " ⇒ ⇒ 判不了"); }
  else {
    const depLine = cargo.split("\n").find((l) => l.trim().startsWith("ort = {"));
    if (!depLine) add("D7", "读不到 ort 依赖行 ⇒ ⇒ 判不了");
    else if (depLine.includes("rocm")) {
      add("D7", "ort 依赖的 feature 列表里出现了 rocm ⇒ ⇒ ROCm 是第 3 期，许可与真机条件都还没到位");
    }
    if (!cargo.includes("ort-rocm = [")) {
      add("D7", "缺 ort-rocm 这一档 ⇒ ⇒ ROCm 的 with_device_id 入口没留着");
    }
    const defaultLine = cargo.split("\n").find((l) => l.trim().startsWith("default = ["));
    if (defaultLine && defaultLine.includes("ort-rocm")) {
      add("D7", "default 里含 ort-rocm ⇒ ⇒ 今天**所有**构建都会带上 ROCm 入口");
    }
  }

  return findings;
}

// ---------------------------------------------------------------------------
// 变异探针（**改坏 ⇒ ⇒ 闸必须红**）—— 逐条在**副本**上做，主检出不受影响。
// ---------------------------------------------------------------------------

const MUTATIONS = [
  {
    id: "M1",
    rule: "D3",
    what: "把 candle 那条腿的 device_index 硬编回 0",
    file: "src/llm/candle_runtime.rs",
    apply: (s) => s.replace("Device::new_cuda(device_index as usize)", "Device::new_cuda(0)"),
  },
  {
    id: "M2",
    rule: "D1",
    what: "把 GpuAdapter 的设备 id 字段删掉",
    file: "src/accel.rs",
    apply: (s) => s.replace("    pub id: String,\n", ""),
  },
  {
    id: "M3",
    rule: "D4",
    what: "把 /v1/accel/devices 的路由删掉",
    file: "src/server/mod.rs",
    apply: (s) => s.replace('"/v1/accel/devices"', '"/v1/accel/devices-x"'),
  },
  {
    id: "M4",
    rule: "D5",
    what: "把显存余量（free_bytes）写成 measured（拿总量冒充余量）",
    file: "src/accel_devices.rs",
    apply: (s) => {
      // ⚠ **只动 free_bytes 那一格** —— 别的三态格也写着 undetectable
      // ⇒ ⇒ 不锚定的话，这条探针改的是**别处** ⇒ ⇒ 假探针。
      const at = s.indexOf("free_bytes: AccelFreeBytes {");
      if (at < 0) return s;
      return s.slice(0, at) + s.slice(at).replace('state: "undetectable".to_string(),', 'state: "measured".to_string(),');
    },
  },
  {
    id: "M5",
    rule: "D6",
    what: "把 /v1/accel/status 的既有键 device_class 删掉",
    file: "src/server/handlers.rs",
    apply: (s) => {
      // ⚠ **只动 accel_status 那一处** —— 同一个键名在别的 handler 里也有
      // ⇒ ⇒ 不锚定的话，这条探针改的是**别处** ⇒ ⇒ 假探针。
      const at = s.indexOf("pub async fn accel_status");
      if (at < 0) return s;
      return s.slice(0, at) + s.slice(at).replace('"device_class": r.device_class.name(),\n', "");
    },
  },
  {
    id: "M6",
    rule: "D3",
    what: "把 ORT 的 set_gpu_device 调用删掉",
    file: "src/runtime_artifacts/ort_ep.rs",
    apply: (s) => s.replace("ort::ep::set_gpu_device(device_index as i32)", "ort::ep::set_gpu_device(0)"),
  },
  {
    id: "M7",
    rule: "D3",
    what: "把 llama.cpp 的 with_devices 承接删掉",
    file: "src/llm/llamacpp_runtime.rs",
    apply: (s) => s.replace(".with_devices(&[ggml_index])", ".with_devices(&[])"),
  },
  {
    id: "M8",
    rule: "D7",
    what: "在 ort 依赖上打开 rocm feature",
    file: "Cargo.toml",
    apply: (s) => s.replace('features = ["load-dynamic", "cuda", "directml", "openvino"]', 'features = ["load-dynamic", "cuda", "directml", "openvino", "rocm"]'),
  },
  {
    id: "M9",
    rule: "D3",
    what: "把卡号当 main_gpu 的下标传给 llama.cpp（上游语义错位）",
    file: "src/llm/llamacpp_runtime.rs",
    apply: (s) => s.replace("params = p;", "params = p.with_main_gpu(device_index as i32);"),
  },
];

/** 把闸要读的文件**复制**一份到临时目录（主检出一个字节不许碰）。 */
function stageCopy(root, dest) {
  const files = new Set([
    ...Object.values(REL),
    ...CANDLE_LEGS,
  ]);
  for (const rel of files) {
    const src = join(root, rel);
    if (!existsSync(src)) continue;
    const dst = join(dest, rel);
    mkdirSync(dirname(dst), { recursive: true });
    writeFileSync(dst, readFileSync(src));
  }
}

function runSelftest() {
  let bad = 0;
  const tmp = mkdtempSync(join(tmpdir(), "neuron-accel-device-identity-"));
  // 正控：未变异的副本必须全绿。
  const clean = join(tmp, "clean");
  mkdirSync(clean, { recursive: true });
  stageCopy(REPO, clean);
  const base = checkAccelDeviceIdentity(clean);
  if (base.length === 0) {
    console.log("✅ 正控：未变异的副本全绿");
  } else {
    bad++;
    console.log("❌ 正控：未变异的副本竟然红了 ⇒ ⇒ 这闸有病（先修闸再谈别的）");
    for (const f of base) console.log("   [" + f.rule + "] " + f.msg);
  }
  // 变异探针：每一条都必须把闸弄红。
  for (const mut of MUTATIONS) {
    const dir = join(tmp, mut.id);
    mkdirSync(dir, { recursive: true });
    stageCopy(REPO, dir);
    const p = join(dir, mut.file);
    // ⚠ 归一到 LF 再改 —— 仓里是 CRLF ⇒ ⇒ 不然这一条探针**改不到东西**（假探针）。
    const before = norm(readFileSync(p, "utf8"));
    const after = mut.apply(before);
    if (before === after) {
      bad++;
      console.log("❌ " + mut.id + "（" + mut.rule + "）：变异**没生效**（源里找不到那一处）⇒ ⇒ 这条探针是假的");
      continue;
    }
    writeFileSync(p, after);
    const found = checkAccelDeviceIdentity(dir);
    if (found.length === 0) {
      bad++;
      console.log("❌ " + mut.id + "（" + mut.rule + "）：" + mut.what + " ⇒ ⇒ 闸**没红** ⇒ ⇒ 这条判据形同虚设");
    } else {
      console.log("✅ " + mut.id + "（" + mut.rule + "）：" + mut.what + " ⇒ ⇒ 闸红了（" + found.length + " 条）");
    }
  }
  console.log(bad === 0 ? "✅ 自检全绿：" + (MUTATIONS.length + 1) + "/" + (MUTATIONS.length + 1) : "❌ 自检有 " + bad + " 处不对");
  return bad === 0 ? 0 : 1;
}

const argv = process.argv.slice(2);
if (argv.includes("--selftest")) {
  process.exit(runSelftest());
}
if (argv.length > 0) {
  console.error("用法：node scripts/check-accel-device-identity.mjs [--selftest]");
  process.exit(2);
}
const findings = checkAccelDeviceIdentity(REPO);
if (findings.length === 0) {
  console.log("✅ 设备身份面：卡级身份 ＋ 三腿贯穿 ＋ 新端点 ＋ 三态纪律 —— 全绿");
  process.exit(0);
}
console.log("❌ 设备身份面：发现 " + findings.length + " 处问题");
for (const f of findings) console.log("   [" + f.rule + "] " + f.msg);
process.exit(1);
