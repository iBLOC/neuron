---
title: Low-VRAM Inference Mode v1 and MiniMax-H3 Integration
---

# 低显存推理模式 v1 ＋ MiniMax-H3 接入（取证与设计）

> **状态**：2026-12-14 取证与设计草案。**H3 未实跑**（原因逐条见 §7）。
> **基线**：`main@9b5016c`（含运行时契约三件 `7263f17`、放置面 `68a7471`）。
> **分支 / 工作树**：`feat/lowvram-h3-design-20261214` / `.worktrees/feat-lowvram-h3-design-20261214`。
> **本刀范围**：取证 ＋ 架构定义 ＋ 一份可评审文档 ＋ 一小段可核骨架（`src/lowvram/`）。
> **口径**：每条事实标注 **实测**（本机跑出来的）／**上游一手**（逐字引用 ＋ 行号）／**估算**（我算的）／**推断**（我推的）。
> **tela 的性能数字一律是「厂商自测口径」** —— 本机一次都没复跑过。

---

## 0. 这一刀是什么，不是什么

**是**：把「neuron 的低显存推理模式 v1」定义清楚（分层、契约、落点、复用边界），
把 MiniMax-H3 作为第一个落地模型来算缺口，给出分期、人日、第一刀范围与验收读数，
并把**许可与地域门**写成产品契约要求。

**不是**：不是把低显存模式实现出来（只有 L1 计算层落了骨架）；
不是把 H3 跑起来（**未实跑**）；不是给地域门做最终裁决（策略要用户拍板，见 §6）。

**硬边界三条**（本刀全程遵守）：

1. **借模式，不借代码**。tela 本体是 BUSL-1.1（见 §2.3）⇒ ⇒ 不引入它的代码、kernel、二进制。
2. **不引入第三方依赖**。本刀新增代码只用 Rust std；要新 crate 的地方停在设计层并写明理由。
3. **不推远端、不合主线**。合并由主对话核对后执行。

---

## 1. 结论（先给结论）

| # | 结论 | 依据等级 |
|---|---|---|
| 1 | **H3 在 neuron 里不是「加一个模型」，是「加一个引擎族」**。`EngineType` 里没有 video（`src/models/registry.rs:11-30`），而 `Modality` 已有 `VideoInput`／`VideoOutput`。⇒ ⇒ 至少 4 处**穷举 match** 必须加臂（§4.5）。 | 仓内实测 |
| 2 | **手机端 0 人日**：H3 单个 transformer 就 66.28 GB（实测自上游文件清单），BF16 全仓 498.47 GB。 | 上游一手 |
| 3 | **本机（RTX 3090 24 GB）跑不了 H3 的 BF16 全链路，两个独立的硬理由**：① 显存：66.28 GB 的热组件 ≫ 24 GB ⇒ 必须每步从 NVMe 流式读；② **磁盘**：C 盘空余（取样时 **108.4 GiB**），而最小必需权重集 ≈ 144.02 GB（134.2 GiB）⇒ ⇒ **连下载都放不下**。 | 实测 ＋ 上游一手 |
| 4 | **H3 在 3090 上真正可行的路径是 INT4 档**（transformer ≈ 11.8 GB，能进 24 GB 显存）⇒ ⇒ 但那是**第三方派生的量化权重**（Model Derivative，地域限制照旧）＋ **我们自己实现量化是另一刀** ⇒ ⇒ 这是拍板点（§6.2）。 | 上游一手 ＋ 推断 |
| 5 | **借模式在许可上是干净的**：tela 的 BUSL-1.1 第 50–53 行写明「This License applies solely to the Licensed Work (software)」⇒ ⇒ 它的许可约束的是**软件**，不是「流式低显存」这个模式；我们要做的本来就不是抄它的 kernel。真正的硬边界在 **H3 权重许可的地域门**。 | 上游一手 |
| 6 | **地域门的数据源比简报假设的强**：家族里**已经有**一个离线国家判定实现（`encephalon/crates/geo-country`，零依赖、内嵌 Natural Earth 边界、`detect()` 返回 `determined/iso2/confidence`），HTTP 面是 `POST /shadow/v1/geo/country`。⚠️ 但它是**坐标 → 国家**，不是 IP → 国家 ⇒ ⇒ 桌面场景只有弱信号 ⇒ ⇒ **默认必须「判不了 ⇒ 拒绝」**。 | 仓内实测 |
| 7 | **采样器层不用重写**：H3 的调度是 `MiniMaxH3Scheduler`（video `shift=12.0`、audio `shift=3.0`），而采样器分支里**已经有** `shifted_flow_grid(steps, shift, num_train_timesteps)`（`src/sampler/grid.rs:118`）⇒ ⇒ 直接可构造 H3 的时间轴。真正要补的是「台账 surface 词表加 `h3`」与「shift 怎么进台账」。 | 仓内实测（采样器分支） |
| 8 | **第一刀建议不碰 H3 权重**：先做低显存内核（L1＋L2）并在**既有小模型**上实跑读数（把预算压到 128 MB／512 MB 档，仓内已有同类读数），把 H3 端到端放到后面几刀。理由：H3 端到端在本机**不可实跑**（第 3 条），先做它＝先写一堆没法验证的代码。 | 推断（基于实测约束） |
| 9 | **既有的放置面对 H3 有三处硬缺口**（这一条是本刀新查出来的）：① `src/placement/index.rs:233-239` **直接拒绝多分片 checkpoint**（H3 的 transformer 是 14 片）；② `src/placement/blocks.rs:144` **只认 Qwen2 那套张量命名**，H3 的 DiT 命名全部会落进 `Other`；③ 放置面**尚未接进产品路径**（实测：仓内无产品调用点）。⇒ ⇒ 第一刀必须补这三样，否则 H3 接不进来。 | 仓内实测 |

---

## 2. 证据台账

### 2.1 H3 权重量级（上游一手，逐文件求和）

来源：`https://huggingface.co/MiniMaxAI/MiniMax-H3`（经 hf-mirror 取的仓文件清单
`api/models/MiniMaxAI/MiniMax-H3?blobs=true`，本地副本 `evidence/H3-api.json`）。
**未下载任何权重** —— 只读清单。

| 组件 | 体积 | 分片 | 备注 |
|---|---|---|---|
| `transformer/`（DiT 主干） | **66.28 GB** | 14 片 | 每步都要用 ⇒ **热组件** |
| `text_encoder/`（Qwen3-VL） | **66.71 GB** | 14 片 | 文本塔 |
| `vae/`（Video VAE） | **10.42 GB** | 3 片 | `AutoencoderKLMiniMaxH3` |
| `audio_vae/`（DAC） | **0.61 GB** | 1 片 | 32 kHz，latent 40 Hz |
| `transformer_ref/` | 66.28 GB | 14 片 | 参考条件那一路 |
| `FL2VA/`、`Ref2VA/` | 各 144.05 GB | — | 与根目录同构的两套子目录 |
| **全仓合计** | **498.47 GB** | — | 与简报口径一致 |

**最小必需集**（一次 t2va 推理：文本塔 ＋ DiT ＋ 两个 VAE）＝
66.71 ＋ 66.28 ＋ 10.42 ＋ 0.61 ≈ **144.02 GB（134.2 GiB）**。

架构参数（上游 `transformer/config.json`、`vae/config.json`、`audio_vae/config.json` 实读）：

- DiT：`MiniMaxH3Transformer3DModel`，hidden **5376**、**50** 层 ＋ 2 层 refiner、
  56 头 × 128、FFN 14336、`in_channels=24`（视频 latent）、`audio_in_channels=32`（音频 latent）、
  patch `[1,2,2]`、rope_theta 10000。
- Video VAE：latent 24 通道、空间下采样 16×、时间下采样 4×、decoder 36 层、`clip_length=17`。
- Audio VAE：32 kHz 采样、编码比 800×（⇒ latent 40 Hz）、32 latent 通道。
- 调度：`MiniMaxH3Scheduler`，**video `shift=12.0`**、**audio `shift=3.0`** ⇒ ⇒ 移位 flow-matching。

⇒ ⇒ **音画是同一个 3D DiT 的两条 latent 流**（视频 24 通道 ＋ 音频 32 通道一起走），
这是 H3 的关键结构事实：**音画同步是模型内生的**，不是后期对齐出来的
（但**帧调度／采样步分配／封装**仍然要我们自己写，§4.1）。

### 2.2 H3 许可（上游一手，逐字引用）

来源：`https://huggingface.co/MiniMaxAI/MiniMax-H3/raw/main/LICENSE`
（17,604 B；本地副本 `evidence/H3-LICENSE.txt`，行号即该文件行号）。
许可名：**MiniMax H3 Community License Agreement**，发布/许可日 **2026-08-02**，
主体 **Nanonoble Pte. Ltd.**。

| 行 | 原文（节选） | 对产品的含义 |
|---|---|---|
| L3 | 「The scope of this License Agreement … is expressly limited to the "Applicable Territory"」 | 地域门是**许可的前置条件**，不是附加条款 |
| L8 | 「"Applicable Territory" means worldwide, excluding the Excluded Territories.」 | 默认可用域＝全世界减去排除域 |
| L10 | 「"Excluded Territories" means the European Union, the United Kingdom, the Republic of Korea and the United States of America.」 | **EU／UK／韩国／美国** 四个排除域 |
| L22 | 「**Solely within the Applicable Territory**, we grant you a non-exclusive, non-transferable, royalty-free, limited license…」 | 授权本身是地域限定的 |
| L25–26 | 「solely within the Applicable Territory, you may distribute … 1. You must provide a copy of this Agreement to all such Third Parties…」 | 分发时必须把许可原文交给第三方 |
| L27 | 「2. You must cause any modified files to carry prominent notices stating that you have modified such files」 | **改动文件必须带显著声明** |
| L29 | 「3. You are encouraged to: a. display a notice on any product or service developed using MiniMax H3 indicating that the product or service is "Powered by MiniMax H3"」 | 产品上标注「Powered by MiniMax H3」 |
| L32–33 | 「4. All distributions to Third Parties (other than through Hosted Services) must be accompanied by a "NOTICE" text file containing the following notice: "MiniMax H3 is licensed under the MiniMax H3 Community License Agreement, Copyright © 2026 MiniMax. All Rights Reserved."」 | **NOTICE 原文**（逐字照抄，见 §4.3） |
| L36 | 「IV.1 … if your commercial products and services generate more than 20 million US dollars … in yearly revenue」 ⇒ 需事先书面授权 | 营收门槛 |
| L37 | 「IV.2 You shall prominently display "MiniMax H3" on the user interface of commercial product or service that uses MiniMax H3」 | **UI 显著标注**（商业产品硬义务） |
| L40 | 「V.2 Before providing access … you must bind each recipient or user to enforceable terms at least as protective as … Section V and Exhibit A, and you must notify each recipient or user that those restrictions apply」 | **下游用户必须被绑定**（面向用户的条款义务） |
| L41 | 「V.3 You may not use the MiniMax H3 Works or any of their Outputs or results to improve any other artificial intelligence model」 | 输出不得用于训练别的模型 |
| **L42** | 「**V.4 You may not use, reproduce, modify, distribute, or display the MiniMax H3 Works or any of their Outputs or results outside the Applicable Territory. Any such use outside the Applicable Territory is not authorized by this Agreement.**」 | ★ **输出侧也要拦** —— 不只是「别在那儿用模型」，连**产物的使用与展示**都被禁 |
| L43 | 「V.5 … you must, before making that product or service available and throughout its operation, implement, maintain, test, and periodically review reasonable and proportionate technical and organizational safeguards … You must maintain a reasonably accessible mechanism for reporting suspected violations…」 | **持续运行期的保障措施义务**（不是一次性开关）＋ 举报通道 |
| L46 | 「VI.2 … the Licensee may use the "MiniMax H3" mark … **within the Applicable Territory** solely for the purpose of complying with Section III.3」 | 商标标注义务**也带地域限定** |
| L48 | 「VI.4 MiniMax claims no rights over the Outputs you generate」 | 输出归生成者，但**地域限制照旧**（L42） |
| L65 | 「Exhibit A — 1. Use outside the Applicable Territory」 | AUP 里第一条就是地域 |

**上游另有一份 `docs/QA-about-License.md`（3,917 B，本地副本 `evidence/H3-license-QA.md`）**，
里面 MiniMax 自己写明三点，对我们很有用：

- 排除域的原因**不是「永久排除」**，而是「视频生成模型的监管环境在快速变化」
  （EU AI Act 开始执法；美方有生成式视频版权诉讼）⇒ ⇒ 官方口径是「not yet, not never」。
- **API 全球可用、开放权重受限** —— 差别在于托管侧能做护栏，开权重之后就难做了。
  ⇒ ⇒ 这正好印证 **§V(5) 为什么要求持续护栏**。
- 排除域的组织**可以申请正式许可**（`https://platform.minimax.io/h3-license`）
  ⇒ ⇒ 我们的产品应当留一个「已获授权」的通道（§4.4）。

### 2.3 tela：许可与可借的模式要素（一手）

上游：`https://github.com/sfumato-ai/tela`（本机到 github.com 的 git 通道不通，
HTTP 抓取走服务端读取器，文件内容经 GitHub API base64 取回后本地解码；
本地副本 `evidence/tela-LICENSE.decoded.md`、`evidence/tela-README.md`、`evidence/tela-cli.md`）。

**许可（BUSL-1.1，Licensor = ScrapeGraphAI Inc. d/b/a Sfumato AI）**：

| 行 | 原文（节选） | 含义 |
|---|---|---|
| L5–7 | 「Additional Use Grant: You may make production use of the Licensed Work without a commercial license, provided that all of the following conditions are met」 | 附加使用授权（附条件） |
| L16 | 「… a legal entity whose **Total Finances are strictly less than USD $1,000,000**」 | 营收门槛 100 万美元 |
| L19–27 | 「"Total Finances" means the highest of: (i) TTM or most recent fiscal year gross revenue; (ii) total cumulative external funding raised …; or (iii) annual operating budget …」 | 三者取最高，合并口径（含关联方） |
| L30–37 | 「2. Exclusions from Production Grant: … (b) offering the Licensed Work primarily as a **standalone, general-purpose hosted model inference API** or managed compute service to third parties in direct competition with Licensor's hosted services」 | 不得包装成对外独立通用推理 API |
| L39–43 | 「3. Growth Grace Period: … You have **sixty (60) calendar days** to either obtain a Commercial License … or cease production use」 | 突破后 60 天买许可或停用 |
| **L50–53** | 「**Note on Third-Party Model Weights: This License applies solely to the Licensed Work (software)** and grants no rights to third-party pretrained model weights, checkpoints, or datasets, which remain subject to their respective licenses.」 | ★ **它管的是软件，不管别人的权重** ⇒ ⇒ H3 权重许可（地域门）与 tela 许可**是两件独立的事** |
| L55–58 | 「Change Date: Four (4) years from the date of first public distribution of this version (for this release: **2030-12-07**). Change License: Apache License, Version 2.0」 | 四年后转 Apache-2.0 |

⇒ ⇒ **借模式（架构思想）在许可上干净**：我们要做的是「自己写一套流式低显存内核」，
不是「用 tela 的二进制」；而「流式低显存」这个模式本身也不受 BUSL 约束。
**但反过来也成立**：即便我们抄了它的代码，它 2030-12-07 转 Apache-2.0 之前，
我们也不能把它当 Apache 代码用 —— 所以「不借代码」这条边界是对的，不只是保守。

**可借的模式要素（全部为厂商自测口径，本机未复跑）**：

| 出处 | 内容 | 我们借什么 |
|---|---|---|
| README L17 | 「Supported GPUs: **NVIDIA RTX 30 / 40 / 50 series only**（`sm_86`、`sm_89`、`sm_120`／`sm_121`、RTX PRO 6000、DGX Spark）。Older architectures（`sm_75` Turing / RTX 20xx, `sm_80` A100/H100）are not supported.」 | 支持矩阵（**注意：不含 A100/H100**） |
| README L63 | 「Roofline VRAM streaming and sharded NVMe `O_DIRECT` spillover run the full 54B stack under **2.82 GiB VRAM and 3.57 GiB host RAM with zero swap**」 | 「Roofline 规划器 ＋ 分片 NVMe 溢写」这两件 |
| README L276 | 「A unified Roofline planner coordinates DiT, Qwen3-VL, and Video VAE streaming down to **2.69 GiB VRAM** with zero temporal windowing」 | 三个子模型**统一**规划（我们对应 DiT／文本塔／Video VAE） |
| README L316 | 「Measured cgroup `memory.peak` … **3.67 GiB** at 6 GB + 16 GiB, **3.59 GiB** at 3 GB + 16 GiB, **3.57 GiB** at 3 GB + 8 GiB」 | 硬上限下的实测峰值（口径） |
| README L909 | 「**2 MiB hugepage-aligned pinned rings** stream DiT blocks, Qwen3-VL, Video VAE, and `:ref` LoRAs at **26.9 GB/s on RTX 4090 and 24.0 GB/s on RTX 3090**. A Roofline VRAM planner, linear-ring streaming, head-group QKV slicing, and sharded NVMe `O_DIRECT` spillover fit the 54B stack under 2.82 GiB VRAM and 3.57 GiB host RAM. A **CUDA Driver VMM heap reclaims 12.69 GiB on `POST /free` and restores in 473 ms**.」 | pinned ring 流式搬、线性环、QKV slicing、VMM 回收 |
| README L65 | 「Searches `$TELA_MODELS` first, falls back read-only to `$COMFYUI_MODELS`, … with **zero symlinks**」 | 权重查找零 symlink |
| README L804／L907 | 「Performance Profiling（`nsys`, `[tela:perf]`, `perf_lint`)」「… zero `scripts/perf_lint.py` violations」 | 台账 ＋ CI 静态门禁的**形态**（我们要用 `[neuron:perf]` ＋ `perf-lint.mjs`，不抄它的） |
| cli L809–812 | 「`POST /free` — Unload/park VRAM on demand while keeping the process alive」「`GET /readyz` — 200 once models are loaded and not draining, otherwise 503 with `status` `loading`／`draining`」「`GET /metrics` — Prometheus text metrics: `tela_ready`, `tela_jobs_queued`, `tela_jobs_active`, `tela_requests_total`, `tela_renders_total`, `tela_vram_free_bytes`」 | 释放／就绪／可观测的**面**（neuron 已有等价物，见 §3.5） |
| cli L817–819 | 「`POST /v1/videos` — async（`202`）… returns `{"id":"vid_...","object":"video","status":"queued",...}`」「`GET /v1/videos/{id}` — Poll … `status`, live `progress`（0..100）, `elapsed_s`, and `error`」「`GET /v1/videos/{id}/content` — Stream completed `video/mp4` bytes」 | 异步作业 202→轮询→取内容（neuron 的 `runtime_contract::jobs` 已覆盖同形） |
| cli L804 | 「… warm across requests with **0 MiB VRAM drift over 10 renders**」 | 「常驻复用不漂移」这个验收目标 |

### 2.4 家族既有能力（仓内实测）

| 面 | 位置 | 关键事实 |
|---|---|---|
| 权重分层放置面 | `src/placement/{mod,index,store,policy,blocks,qwen2}.rs`；文档 `docs/reference/placement.md` ＋ `docs/zh/reference/placement.md` | `plan(blocks, policy)` 是**纯函数**（`src/placement/policy.rs:77`），返回 `PlacementPlan{resident,streamed,resident_bytes,streamed_bytes,degrade}`（`:55`）；热块＝embedding/lm_head/norm，每 token 都要用（`docs/reference/placement.md:118-124`）；预算不够时热块也按需读并给出 `Degrade::HotBlocksStreamed`（`policy.rs:46-51,108-115`） |
| 放置面的已知天花板 | 同上文档 `:64-67` | 「整个 `src/` 里 `use_mmap`／`use_mlock`／`madvise`／`readahead` **零命中**」⇒ ⇒ **今天没有任何后端有字节区间读路径**；放置面只落在 candle 腿（`:75-92`） |
| **放置面对 H3 的三处硬缺口** | `src/placement/index.rs:233-239`、`src/placement/blocks.rs:144`、全仓调用点 | ① `WeightIndex::open_dir` **直接拒绝多分片 checkpoint**（H3 的 transformer 是 14 片）；② 块的分类**只认 Qwen2 家族那套命名**，其余归 `Other`；③ **放置面尚未接进产品路径**（实测：仓内无产品调用点，只有 `src/placement/qwen2.rs` 自己的实验腿） |
| 运行时契约三件 | `src/runtime_contract/{mod,residency,readiness,jobs}.rs` ＋ `src/server/contract_handlers.rs`；文档 `docs/concepts/runtime-contract.md` ＋ zh 镜像 | 驻留台账（`GET /v1/runtime/residency`、`POST /v1/runtime/release`、policy，文档 `:40-42`）；释放报告带 `freed_vram_bytes`（`:57-62`）；**「测不到 ≠ 0」** 与 **GPU 读数在进程内**（`cuMemGetInfo`，`:64-72`）；就绪三层 L0/L1/L2（`:104-111`）；作业 409 两个形状（`job_failed`／`job_not_ready`） |
| 采样器层 ＋ 台账 | 分支 `feat/diffusion-sampler-perf-20261213`（**未合主线**，`git merge-base --is-ancestor HEAD main` → exit 1；本刀读到 tip 已 rebase 到 `8116b96`） | `SamplerKind{Euler,Heun,Midpoint,Ab2,Dpm2m}`（`src/sampler/kind.rs:58-79`）；时间轴 `shifted_flow_grid(steps, shift, num_train_timesteps)`（`src/sampler/grid.rs:118`）、`snapped_flow_grid`（`:194`）、`epss_sway_flow_grid`（`:283`）；台账格式见 `perf/README.md:8`；闸 `scripts/perf-lint.mjs`（必需键 `:38-46`、可选键 `:48-57`、surface 词表 `:61-68`、sampler 词表 `:70`） |
| 模型登记面 | `src/models/registry.rs`、`src/models/supported.rs`、`src/models/source.rs`、`src/capabilities/*` | `EngineType`（`registry.rs:11-30`）、`parse`（`:34-49`）、`as_str`（`:51-65`）、`Registry::list()` 里的**硬编码引擎数组**（`:119-130`）；`SupportedModel`（`supported.rs:137`，51 个变体）；**目录是纯 Rust 代码**，没有驱动登记的机读清单；但 `assets/model_memory_profiles.json`（经 `src/scheduler/profile.rs:79`）给每个模型 id 定内存预算 ⇒ ⇒ **低显存模式应当接进这个既有口径** |
| 视频能力 | 全 `src/` | **零** ffmpeg／h264／av1／mp4 复用器；`video/mp4` 只作为 mime 字符串出现在 `src/adapter/openai_chat.rs:226-230,993` ＋ `src/llm/translators.rs:424` ⇒ ⇒ **没有 VideoVAE、没有帧调度、没有音画同步、没有封装** |
| 离线国家判定 | `C:\Projects\iBLOC\encephalon\crates\geo-country` ＋ `src/api/geo.rs`；shadow 侧 `shadow-mobile/lib/services/location/` ＋ `docs/superpowers/architecture/2026-12-11-geo-country-offline-lookup.md` | **零依赖**（单测断言依赖表为空）、边界表 `include_bytes!` 内嵌（`crates/geo-country/src/lib.rs:50-51`）、`detect()` 返回 `determined/iso2/confidence/evidence/distance_to_border_km`（`lookup.rs:144-164`）、HTTP 面 `POST /shadow/v1/geo/country`（`src/api/geo.rs:36`）、响应含 `offline:true`（`:84`） |

---

## 3. 低显存推理模式 v1：架构定义

### 3.1 分层总图

```text
┌──────────────────────────────────────────────────────────────┐
│ L5 许可/地域门  判定「能不能在这里用、能不能把产物给出去」      │
│    新增：纯函数策略 ＋ 拒绝路径（fail-closed）                 │
├──────────────────────────────────────────────────────────────┤
│ L4 采样/调度层  时间轴 ＋ 积分规则（**已在采样器分支**）        │
│    H3：shift=12.0 / 3.0 ⇒ 直接用 shifted_flow_grid           │
├──────────────────────────────────────────────────────────────┤
│ L3 契约层      驻留台账／就绪三层／异步作业（**已合入主线**）    │
├──────────────────────────────────────────────────────────────┤
│ L2 承载层      host staging 池／预取／换页／KV 分档             │
│    新增（本刀只出设计）                                        │
├──────────────────────────────────────────────────────────────┤
│ L1 计算层      预算计算 ＋ 驻留计划 ＋ 峰值计算（**纯函数**）    │
│    本刀已落骨架 src/lowvram/                                  │
└──────────────────────────────────────────────────────────────┘
        ↓ 依赖方向：上层可以用下层的产物；下层不知道上层是谁
```

**分层的判据**：L1／L5 是**纯函数**（可单测、不碰设备、不碰网络）⇒ ⇒ 第一刀就能拿读数；
L2 是**搬运**（唯一需要真设备与真权重的一层）⇒ ⇒ 第二刀；
L3／L4 是**既有面**，我们只加不改（§3.5）。

### 3.2 L1 计算层（**本刀已落骨架**）

落点：`src/lowvram/mod.rs` ＋ `src/lowvram/budget.rs`，接线 `src/lib.rs:20`（`pub mod lowvram;`）。

| 项 | 内容 |
|---|---|
| 作用 | 给定「设备额度（VRAM／主存）」与「权重组件清单」，算出**谁常驻显存／谁溢写主存／谁必须从 NVMe 读**；再算一串串行阶段的**显存峰值**。 |
| 输入 | `DeviceBudget{vram_total_bytes, vram_reserved_bytes, host_total_bytes, host_reserved_bytes}`；`&[WeightComponent{name, bytes, kind}]`；`&[Stage{name, device_bytes, host_bytes}]`。 |
| 输出 | `ResidencyPlan{placements, resident_bytes, host_bytes, nvme_bytes, verdict}`；`PeakUsage{peak_device_bytes, peak_host_bytes, peak_stage}`。 |
| 判据 | ① 热组件先占显存，冷组件按序补空档；② 装不下就**跳过**（不中止）；③ 溢写顺序：热优先占主存，主存满了落 NVMe；④ 结论取最差档（四档：`Fits` → `HotSpilled` → `DiskStreamed` → `TooLarge`）。 |
| 边界 | 只吃字节数，**不查 `cuMemGetInfo`**、不读盘、不起线程 ⇒ ⇒ 单测不需要 GPU。 |

**为什么它和 `src/placement/policy.rs` 不重复**：放置面的 `plan()` 算的是
**host RAM 内的块级驻留**（块＝embedding／lm_head／norm／layer.N，预算＝一块 host RAM）；
本模块算的是**设备额度内的组件级驻留 ＋ 溢写分级**（组件＝一个子模型，预算＝显存＋主存两级）。
两者是**不同维度**（§3.5 表第一行）。

### 3.3 L2 承载层（设计，本刀未实现）

| 子层 | 作用 | 输入 → 输出 | 落点（新增／改造） | 复用边界 |
|---|---|---|---|---|
| **权重分片格式** | 让「一块」在盘上是**流式友好**的：按算子分组、对齐到设备友好粒度、带索引 | 组件清单 → 分片计划 | 新增 `src/lowvram/shard.rs` | H3 的 `*.safetensors.index.json` 已经给了文件名与偏移 ⇒ ⇒ **复用 safetensors 索引，不发明新格式**（与放置面的口径一致：`docs/reference/placement.md:77-80`）；⚠️ 但 `src/placement/index.rs:233-239` 现在**拒绝多分片** ⇒ ⇒ 这一层是**必做**不是可选 |
| **块分类扩展** | H3 的 DiT 张量命名不是 Qwen2 那套 ⇒ ⇒ 要按 DiT 的层命名分块 | 索引 → 块集 | 改造 `src/placement/blocks.rs`（现只认 Qwen2，`:144`） | 保留既有分类，新增「按家族命名规则」的注册点 |
| **host staging 池** | 固定的 pinned／对齐缓冲环形池，承接「盘 → 主机 → 设备」两段搬运 | staging 池配置 → 环形缓冲 | 新增 `src/lowvram/staging.rs` | ⚠️ pinned 内存要绑 CUDA 驱动 ⇒ ⇒ **需要 CUDA 调用面** ⇒ ⇒ 见 §6.3 D10 |
| **预取 ＋ 换页** | 下一块提前读；缺页时按优先级挤掉一块 | 访问序列 → 预取窗口 | 新增 `src/lowvram/prefetch.rs` | 放置面**已有**顺序预取机制（下一层是已知的）⇒ ⇒ **复用它的顺序性**，只把粒度从「层」换成「分片」 |
| **常驻预算计算器** | 按设备算可驻留预算（总显存 − 保留 − 激活峰值） | 设备事实 → 预算 | **本刀已落**：`src/lowvram/budget.rs` | 保留量口径要接 `src/runtime_artifacts/device.rs` 的设备探测 |
| **KV 分档** | KV cache 是显存大户 ⇒ 分档（full／partial／offload） | 序列长 → 档位 | 新增 `src/lowvram/kv.rs` | H3 的文本塔是 Qwen3-VL ⇒ ⇒ KV 分档要跟文本塔的上下文长度挂钩 |
| **释放与复用路径** | 推理后按策略释放；下一次请求复用常驻块 | 作业结束 → 释放报告 | 改造 `src/runtime_contract/residency.rs` ＋ `src/server/dispatch.rs:196-228` | ⚠️ 现状：**只有非流式 LLM 分支记账**（`docs/concepts/runtime-contract.md:89-95`）⇒ ⇒ 视频作业是异步的，**必须走非流式路径**，否则台账会漏 |
| **作业队列** | 视频是长作业 ⇒ 异步队列 | 提交 → 202 → 轮询 | **复用** `src/runtime_contract/jobs.rs` | 契约已覆盖 submit→poll→cancel；H3 只要实现后端 |
| **就绪语义** | 「模型已就绪」＝引擎真的能出活 | — | **复用** `/v1/readiness` 三层 | 已是 L0／L1／L2；低显存档只需补 L2 的 `engine_effective` 读数 |

### 3.4 L5 许可／地域门（新增，纯函数 ＋ 拒绝路径）

见 §4.4 的完整契约。这里只强调**分层位置**：地域门在 L5，
因为它是**策略**（能不能用），不是**机制**（怎么装得下）；
它必须在**作业提交前**生效，而不是在产物出来后才判。

### 3.5 复用边界表（什么不重复造）

| 需求 | 已有面 | 本刀结论 |
|---|---|---|
| 块级 host RAM 驻留 | `src/placement/policy.rs:77` `plan()` | **复用**（别重写策略层） |
| 字节区间读 | `src/placement/store.rs` `read_span` ＋ `src/placement/index.rs` | **复用**（safetensors 头解析现成）；⚠️ 但要**扩多分片** |
| 顺序预取 | 放置面的下一层预取 ＋ `StoreStats` 的 `prefetch_hits/misses` 计数 | **复用机制，换粒度** |
| 显存释放／常驻复用 | `src/runtime_contract/residency.rs` ＋ `POST /v1/runtime/release` | **复用**；只需把视频作业接进记账路径 |
| 就绪三层 | `src/runtime_contract/readiness.rs` | **复用** |
| 异步作业 | `src/runtime_contract/jobs.rs` | **复用**（409 两个形状已在） |
| 时间轴 ＋ 积分规则 | 采样器分支 `src/sampler/{grid,plan,kind}.rs` | **复用**（H3 用 `shifted_flow_grid`） |
| 台账格式 ＋ CI 闸 | 采样器分支 `perf/README.md` ＋ `scripts/perf-lint.mjs` | **复用格式**；**扩词表**（§3.7） |
| 每模型内存预算 | `assets/model_memory_profiles.json`（`src/scheduler/profile.rs:79`） | **复用／扩写**，不要另建一套口径 |
| 权重查找 | `src/models/registry.rs` 的目录布局 | **复用**；借鉴 tela「零 symlink」（README L65） |
| 离线国家判定 | `encephalon/crates/geo-country` | **复用**（§4.4）；⚠️ 跨仓依赖需拍板（§6.3 D9） |
| 设备探测 | `src/runtime_artifacts/device.rs` | **复用** |

### 3.6 就绪语义（低显存档怎么落进 L0／L1／L2）

| 层 | 现有语义 | 低显存模式下的补充 |
|---|---|---|
| L0 `process` | 进程活着（pid／启动时间／uptime） | 不变 |
| L1 `model_loaded` | 某 slot 的权重此刻在不在内存 | 新增**分档**：`resident`／`host_staged`／`disk_only` ⇒ ⇒ 「在不在内存」对低显存档必须是**三态**，不是布尔 |
| L2 `engine_effective` | 引擎实际跑在哪一档 | 新增 `lowvram_v1` 一档：说明当前跑的是「全常驻／主存 staging／NVMe 分片」哪一档，以及**预估的每步搬运字节数** |

⚠️ 口径纪律（沿用 `docs/concepts/runtime-contract.md:64-72`）：**测不到 ≠ 0**。
低显存档的所有显存／主存读数，测不到就写 `null`，不许拿预算值冒充实测。

### 3.7 台账格式（对接 `[neuron:perf]`）

现有格式（`perf/README.md:8`）：

```text
[neuron:perf] surface=<surface> sampler=<sampler> steps=<int> nfe=<int> wall_ms=<float> peak_rss_mb=<float> quality=<metric>:<float> [baseline=…] [device=…] [host=…] [date=…] [model=…] [input=…] [tag=…]
```

**H3 接入需要三处扩展（都在采样器分支上做，不在本刀）**：

1. **surface 词表加 `h3`**（闸在 `scripts/perf-lint.mjs:61-68`，是封闭词表 ⇒ 不加就红）。
2. **shift 怎么进台账**：`shift=12.0`（video）／`shift=3.0`（audio）是**调度参数**，
   而现有可选键里**没有** shift（`:48-57`）⇒ ⇒ 要么加一个 `shift` 键（闸要同步放宽），
   要么塞进 `input=`（语义脏）。**建议加键**，并把 `shift` 加进 `OPTIONAL_KEYS`。
3. **低显存专有读数**：`peak_rss_mb` 已经有了，但低显存档真正要看的是
   **显存峰值**、**每步搬运字节数**、**预取命中率** ⇒ ⇒ 建议加可选键
   `vram_peak_mb`／`stream_bytes_per_step`／`prefetch_hit_ratio`
   （同样要同步改 `OPTIONAL_KEYS` ＋ 闸的自检用例）。

⚠️ **本刀没有改采样器分支的任何一行** —— 那是另一刀的地盘；这里只把接口要求写成契约。

### 3.8 KV 分档、释放与复用（要点）

- **KV 分档**：H3 的文本塔是 Qwen3-VL（66.71 GB 权重 ＋ KV cache）；
  低显存档必须能「KV 在显存／KV 在主存／KV 丢弃重算」三档。
  分档键：`seq_len × layers × kv_heads × head_dim × 2(K,V) × dtype_bytes`。
- **释放与复用**：沿用 runtime-contract 的 `release`／`resident` 两种策略，
  但**记账必须落在非流式路径**上（现状只有非流式 LLM 记账，`:89-95`）。
- **不重复造**：`POST /v1/runtime/release` 与 `freed_vram_bytes` 已存在 ⇒ ⇒
  低显存档只是把「释放」做得更细（按组件粒度），**不是新造一个释放面**。

---

## 4. H3 接入缺口清单

### 4.1 组件缺口（要写什么）

| 组件 | 现状 | 缺口 | 量级（估算） |
|---|---|---|---|
| **DiT 主干**（`MiniMaxH3Transformer3DModel`：50 层 ＋ 2 refiner，hidden 5376，56×128 头，视频 24 ch ＋ 音频 32 ch 双流，patch [1,2,2]，rope） | 仓内**无** | candle 手写移植 ＋ 权重装载 ＋ 移位调度接 `shifted_flow_grid` | 25–40 人日 |
| **Video VAE**（`AutoencoderKLMiniMaxH3`，24 latent ch，空间 16×／时间 4×，decoder 36 层，`clip_length=17`） | 仓内**无**（`src/imagegen/moss_image/vae.rs` 是 2D 图 VAE，不是它） | 解码器移植 ＋ 时空分块解码（否则 24 GB 卡放不下解码激活） | 8–15 人日 |
| **Audio VAE**（`AutoencoderKLMiniMaxH3Audio`，32 kHz，800× 编码，32 latent ch） | 仓内**无** | 解码器移植（比 Video VAE 小得多） | 3–6 人日 |
| **帧调度**（latent 帧 ↔ 输出帧、时间分块、tail 帧处理） | 仓内**无** | 帧调度器 ＋ 与 `clip_length=17` 对齐的尾帧策略 | 4–8 人日 |
| **音画同步** | **模型内生**（同一 DiT 两条 latent 流）⇒ ⇒ 只需保证两条流的步调度一致 ＋ 输出对齐 | 对齐检查 ＋ 落盘时两轨时长一致 | 2–4 人日 |
| **封装／muxer** | 仓内**零** 视频复用器 | MP4（ISO BMFF）容器写入 ＋ 音视频交错 ＋ 可流式输出 | 6–12 人日（自写）｜⚠️ 若引 ffmpeg 则另议（§6.3 D11） |
| **作业接入** | `runtime_contract::jobs` 已有 202→轮询→取内容同形 | 把视频后端挂进现有作业机（不新造） | 2–3 人日 |
| **文本塔**（Qwen3-VL 32B 级，66.71 GB） | neuron 有 candle LLM 腿（Qwen 系），但没有 Qwen3-VL | 要么复用并扩到 VL，要么走文本塔降档（tela 的 Plato Keys 思路：32B→8B/4B/2B） | 8–15 人日 |
| **多分片权重支持** | `src/placement/index.rs:233-239` **拒绝多分片** | 读 `*.safetensors.index.json`，逐片登记 ＋ 逐片校验 ＋ 部分下载 | 3–5 人日 |
| **引擎族登记** | `EngineType` 无 video；4 处穷举 match | 加 `EngineType::Video` ＋ parse／as_str／list 数组／各 match 分支 | 1–2 人日 |

### 4.2 不可行路线（为什么不能走）

| 路线 | 为什么不行 |
|---|---|
| **gguf ／ llama.cpp** | llama.cpp 只跑 llama 系解码器；H3 是 3D flow-matching DiT ＋ 双模态 VAE ⇒ ⇒ 架构不匹配。而且 neuron 的 llama.cpp 腿**没有**字节区间读路径（放置面文档 `:87-90`）⇒ ⇒ 就算架构对，也没法做低显存流式。 |
| **ONNX ／ ORT** | `src/ocr/ort_session.rs` 与 `src/vision/ort_runtime.rs` 的 session 抽象只回 `(Vec<f32>, Vec<i64>)` 单输出 ⇒ ⇒ 多输出 DiT 跑不了；且 ORT 拿走文件自己管内存 ⇒ ⇒ 我们控制不了分片流式。 |
| **MNN（手机腿）** | MNN 源文件明确不能运行时流式（放置面文档 `:91-92`）；且 H3 体量与 MNN 的定位（手机）不是一个量级 ⇒ ⇒ 手机端 0 人日不是「来不及」，是**算不过来**。 |
| **直接把 tela 当后端调用** | ① 它的 BUSL-1.1 明确**不得包装成对外独立通用推理 API**（L30–37）；② 它的权重许可**不覆盖第三方权重**（L50–53）⇒ ⇒ H3 的地域门仍在我们这边；③ 依赖一个外部二进制的可用性 ⇒ ⇒ 与「neuron 自己跑」的产品定位冲突。**结论：只借模式，不接二进制。** |
| **先跑 H3 再做低显存** | H3 的 transformer 66.28 GB ≫ 24 GB ⇒ ⇒ 没有低显存内核就**连装都装不下** ⇒ ⇒ 顺序不能反。 |

### 4.3 权重分片与分发要求（NOTICE 原文 ＋ 标注义务）

**分发形态**（本刀建议，待拍板 §6.2 D6）：**按需下载**，不随包。

**必须随分发一起交付的东西**（许可硬要求，逐条对应）：

1. **许可原文副本**（§III.1，L26）：「You must provide a copy of this Agreement to all such Third Parties who receive the MiniMax H3 Works or use your products or services related thereto」
   ⇒ ⇒ 产品内必须能取到 H3 LICENSE 全文。
2. **NOTICE 文件**（§III.4，L32–33）—— 原文**逐字**：

   ```text
   MiniMax H3 is licensed under the MiniMax H3 Community License Agreement, Copyright © 2026 MiniMax. All Rights Reserved.
   ```

3. **改动文件显著声明**（§III.2，L27）：「You must cause any modified files to carry prominent notices stating that you have modified such files」
   ⇒ ⇒ 我们若对权重做任何转换（INT4／FP8／分片重排），**产物必须带显著改动声明**。
4. **UI 显著标注「MiniMax H3」**（§IV.2，L37）—— 商业产品/服务**硬义务**；
   §III.3（L29）另**鼓励**标注「Powered by MiniMax H3」。
   ⇒ ⇒ 产品契约里要有一条：任何调用 H3 的界面必须出现「MiniMax H3」字样。
5. **AI 生成标识**（§III.3.b，L30）：「add an AI-generation identifier to files produced using generative AI models including MiniMax H3」
   ⇒ ⇒ **产物文件**（mp4）要带生成标识（容器 metadata ＋ 伴随文件）。

**分片要求**（工程侧，与 §2.1 的上游分片一致）：
上游已经是分片形态（transformer 14 片、text_encoder 14 片、vae 3 片）⇒ ⇒
**不需要我们重新分片**；需要的是：① 按 `*.safetensors.index.json` 逐片登记；
② 每片独立校验值（neuron 已有 sha256 manifest 口径）；③ 支持**部分下载**（只下需要的片，
不必拉 `transformer_ref/` 与 `FL2VA/`／`Ref2VA/` 三套重复 ⇒ ⇒ **可省 288.6 GB**）。

### 4.4 地域门的产品契约

**判定输入（离线国家归属）**：家族里已有实现 ⇒ ⇒ **不自研**：

| 项 | 事实 | 出处 |
|---|---|---|
| 判定函数 | `geo_country::detect(&DetectInput) -> Result<DetectOutcome, GeoError>` | `encephalon/crates/geo-country/src/lookup.rs:164` |
| 输入 | 坐标（强信号）＋ 时区／locale（弱信号） | `lookup.rs:127` |
| 输出 | `determined`、`iso2`、`confidence`（high/medium/low/undetermined）、`evidence[]`、`distance_to_border_km` | `lookup.rs:144-164`；HTTP 响应 `encephalon/src/api/geo.rs:68-86` |
| 离线证明 | 边界表 `include_bytes!` 内嵌（`lib.rs:50-51`）；单测断言**零依赖**、源码里**不许出现** `reqwest/TcpStream/std::net/std::fs` | `lib.rs:96-140` |
| HTTP 面 | `POST /shadow/v1/geo/country` | `encephalon/src/api/geo.rs:36` |
| 数据集 | Natural Earth 10m Admin-0（公共领域）＋ IANA `zone1970.tab`（公共领域） | `lib.rs:75-84` |

⚠️ **但它不是 IP 定位**：桌面端服务器**没有坐标**，只有时区／locale ⇒ ⇒
置信度只能到 `low`；而 `low` 的边界误差可达**几十公里** ⇒ ⇒
**不能拿 `low` 去判「用户在不在欧盟」**。

**契约要求（写进产品）**：

| # | 要求 | 默认策略（待拍板 §6.1） |
|---|---|---|
| G1 | 判定**必须在作业提交前**发生，不是在产物生成后 | fail-closed |
| G2 | 判定**判不了**（`determined=false`、置信度不足、数据集不可用）⇒ ⇒ **拒绝**并说清原因 | **拒绝**（默认） |
| G3 | 判定**命中排除域**（EU／UK／KR／US）⇒ ⇒ **拒绝** | 拒绝 |
| G4 | 判定**在允许域**且置信度足够 ⇒ ⇒ 放行，并在产物元数据里**记录判定依据**（iso2 ＋ confidence ＋ dataset_version） | 放行 |
| G5 | **输出侧也要拦**（§V(4) L42）：产物若要**跨境分发／展示**，同样受地域限制 ⇒ ⇒ 产物的分发通道必须带同样的门 | **拒绝**（默认）；若用户自述用途为「已在排除域」⇒ ⇒ 需要另一条路径（§6.1 D3／D4） |
| G6 | 每一次判定落地都要留审计行（谁、什么依据、什么版本、放行还是拒绝） | 必留 |
| G7 | 判定依据必须**可见**给用户（不能默默拒绝，也不能默默放行） | 必显式 |

**判定失败时的默认策略**：本刀建议 **拒绝（fail-closed）**，理由三条：
① §V(5)（L43）要求的是「implement, maintain, **test**, and periodically review … safeguards」
—— 审计与测试要求一个**确定的**判定结果，`undetermined` 无法被测试成「合规」；
② 地域门是**许可前置**（L3），不是风控 ⇒ ⇒ 误放行的代价（无授权地使用／展示）
远大于误拒绝的代价；
③ 家族既有口径已经是「判不了就说判不了」（`geo.rs` 模块文档：「不许把界面语言说成用户在某国」）
⇒ ⇒ 与家族口径一致。

⚠️ 这条要用户拍板（§6.1）—— 尤其「桌面端只有弱信号 ⇒ 默认全拒」会不会让产品不可用。
**缓解方案（建议）**：允许**管理员在部署时声明**产品运行地区（自证），
并在声明时记录自证依据 ＋ 责任人 ⇒ ⇒ 自证通道算 G4 的一个证据来源，
而不是让弱信号去猜。

---

## 5. 分期与人日表

**人日＝估算**（按仓内同类移植的量级估：ACE-Step candle 移植那一刀实测 27–41 人日，
见家族台账；DiT 主干规模与它同量级或更大）。

| 刀 | 范围 | 落点 | 依赖 | 验收读数 | 人日（估算） | 本机可实跑？ |
|---|---|---|---|---|---|---|
| **第 0 刀（本刀）** | 取证 ＋ 架构文档 ＋ L1 纯函数骨架 | `src/lowvram/{mod,budget}.rs`、`docs/architecture/low-vram-inference-mode-v1.md` | 已合入主线三件 ＋ 采样器分支（只读） | L1 单测全绿；文档评审 | **0.5–1** | ✅ 已跑（§7.3） |
| **第 1 刀（建议下一个）** | 低显存内核 L2 最小承载：分片支持 ＋ 块分类扩展 ＋ 字节区间读 ＋ 预取 ＋ 阶段峰值，接进**既有 candle 小模型** | 新增 `src/lowvram/{shard,prefetch}.rs`；改造 `src/placement/{index,blocks}.rs` ＋ `src/placement/qwen2.rs` | 第 0 刀；已合入放置面 | ① 128 MB／512 MB 预算档的 RSS、tok/s（仓内已有基线：512 MB 档 RSS 1025 MB／0.61–0.64 tok/s；128 MB 档 RSS 245 MB／0.21–0.24 tok/s）② 预取命中率 ③ 峰值显存曲线 | **6–9** | ✅ **能**（本机 RTX 3090；权重不用新下） |
| **第 2 刀** | 引擎族登记 ＋ DiT 主干移植（candle）＋ 移位调度接 `shifted_flow_grid` | 新增 `src/video/h3/`；改造 `src/models/registry.rs` 等 4 处 match | 第 1 刀；采样器分支合入主线 | 单步延迟、每步搬运字节、显存峰值；与上游 diffusers 逐张量对账（容差 2e-2 rel_l2） | **26–42** | ⚠️ **不能**（权重放不下，§5.2） |
| **第 3 刀** | Video VAE ＋ Audio VAE ＋ 帧调度 ＋ 音画同步 | `src/video/h3/{vae,frames}.rs` | 第 2 刀 | 解码一帧的显存峰值、音频 32 kHz 落盘时长一致性 | **17–33** | ⚠️ 不能（同上） |
| **第 4 刀** | 封装／muxer（自写 ISO BMFF）＋ 产物元数据（AI 生成标识 ＋ 判定依据） | `src/video/mux.rs` | 第 3 刀；⚠️ 若引 ffmpeg 需另拍板 | 产出的 mp4 能被外部播放器放；音画时长差 ≤ 1 帧 | **6–12** | ⚠️ 不能 |
| **第 5 刀** | 地域门 ＋ 分发面（NOTICE／标注／许可原文随包）＋ 审计行 | 新增 `src/licensing/{geo_gate,notice}.rs` | 跨仓依赖决策（§6.3 D9） | 排除域判定用例全绿；判定失败 ⇒ 拒绝；产物带标识 | **4–6** | ✅ **能**（纯函数 ＋ 判定夹具） |
| **第 6 刀（可选）** | 量化档（INT8／INT4）让 24 GB 卡跑得动 | `src/lowvram/quant.rs` ＋ 权重转换 | 第 2 刀；⚠️ 权重来源与许可需拍板（§6.2 D7） | 量化后 transformer 体积、逐张量误差、端到端出片 | **10–20** | ⚠️ 需要第三方 INT4 权重（11.8 GB，可下） |
| **第 7 刀（可选）** | 文本塔降档（Plato Keys 思路：32B → 8B/4B/2B） | — | 第 2 刀 | 冷启编码耗时、显存 | **8–15** | ⚠️ 需要额外权重 |

**合计（不含可选刀）**：**≈ 59.5–102 人日**（估算）。

### 5.1 第一刀建议（明确）

**第一刀 ＝ 上表的「第 1 刀」：低显存内核 L2 最小承载，跑在既有小模型上。**

理由：

1. **它是唯一在本机可实跑、能拿到真读数的刀**（§1.8）；
2. H3 的每一刀都压在它上面（没有流式内核，第 2 刀连装都装不下）；
3. 它不碰 H3 许可 ⇒ ⇒ 不触发任何地域门／分发义务；
4. 它能把「低显存模式」这个词从**概念**变成**有读数的面**（读数形态与 `[neuron:perf]` 对齐）。

**第一刀的范围边界**（明确不做）：不做量化；不做视频栈；不做地域门；
不改采样器分支；不改 HTTP 面；只做**内部承载层 ＋ 读数**。

**第一刀的验收读数（具体到可核）**：

| 读数 | 采集方式 | 目标形态 |
|---|---|---|
| 预算档 → RSS／峰值显存 | 进程采样 ＋ `cuMemGetInfo`（复用 `runtime_contract` 的读数面） | 128 MB 档 RSS 应显著低于 512 MB 档 |
| tok/s（每档） | 既有 candle 腿基准 | 与台账基线同量级（0.21–0.24 ／ 0.61–0.64 tok/s） |
| 预取命中率 | `placement::store` 的 `prefetch_hits/misses` 计数器 | ≥ 90%（顺序访问） |
| 每步搬运字节 | 新计数器 | ＝ 计划里被换出的字节 |
| 台账行 | `[neuron:perf]` 格式 | 一行一读数，闸 `perf-lint.mjs` 绿 |

### 5.2 本机可实跑性判定（逐刀）

| 刀 | 判定 | 原因 |
|---|---|---|
| 第 0 刀 | ✅ **已实跑** | 纯函数；单测在本机跑过（§7.3） |
| 第 1 刀 | ✅ **能实跑** | RTX 3090 24 GB 在位；权重用既有的，不新下；C 盘够 |
| 第 2–4 刀 | ❌ **不能实跑** | ① 最小权重集 144.02 GB ＞ C 盘空余（取样时 108.4 GiB）（**连下载都放不下**）；② BF16 transformer 66.28 GB ＞ 24 GB 显存，每步都要从盘流式搬（**估算**：按 tela 自述 24.0 GB/s 带宽口径，单步搬运 ≈ 2.76 s，20 步 ≈ 55 s **纯搬运**，未计计算）⇒ ⇒ 要么等量化（第 6 刀），要么换机器（≥ 96 GB 显存 ＋ ≥ 200 GB 盘） |
| 第 5 刀 | ✅ **能实跑** | 纯函数 ＋ 判定夹具；⚠️ 跨仓依赖（§6.3 D9）待拍板 |
| 第 6 刀 | ⚠️ **半能** | 需要第三方 INT4 权重（11.8 GB，可下）＋ 许可确认（§6.2 D7） |

---

## 6. 需用户拍板（**本刀不自行决定**）

### 6.1 地域门与合规

| # | 问题 | 我的建议 | 备选 | 后果 |
|---|---|---|---|---|
| **D1** | 判定失败（`determined=false`／置信度不足）时的默认行为？ | **拒绝**（fail-closed） | 放行但打标 | 放行＝可能无授权地使用／展示（§V(4)）；拒绝＝桌面端初期几乎不可用 |
| **D2** | 桌面端只有弱信号（时区／locale）⇒ ⇒ 要不要允许**部署时自证地区**（管理员声明 ＋ 留痕）？ | **允许**，作为独立证据源（不进 `low` 判定） | 不允许，只认坐标 | 不允许 ⇒ ⇒ 桌面端永久不可用；允许 ⇒ ⇒ 需要一条「自证 ＋ 审计」的流程 |
| **D3** | 输出侧（§V(4) L42）要不要也拦**跨境分发／展示**？ | **拦**（产物带判定依据；跨境分发需另行声明） | 只拦使用、不拦分发 | 「只拦使用」在法理上站不住：输出被拿到排除域展示＝违约 |
| **D4** | 是否要支持「**已获 MiniMax 正式授权**」的通道（上游有申请入口 `platform.minimax.io/h3-license`）？ | 支持（一个显式授权标记 ＋ 证据） | 不支持（第一版只做排除域判定） | 不支持 ⇒ ⇒ 排除域用户只能申请后被拒 |
| **D5** | 产品是否按**商业产品**口径做（触发 §IV.2 UI 标注硬义务）？ | 是（按商业口径设计，标注成本低） | 否 | 若产品商业化而没标注，直接违约 |

### 6.2 权重与量化

| # | 问题 | 我的建议 | 备选 | 后果 |
|---|---|---|---|---|
| **D6** | H3 权重的分发形态？ | **按需下载**（不随包），只下需要的分片（省 288.6 GB） | 随包／仅中国区镜像 | 随包 ⇒ ⇒ 包体 ＋ 许可面（分发必须附 NOTICE）都爆 |
| **D7** | 走哪个权重档？ | 官方 BF16（地域清楚）＋ **我们自研量化**（第 6 刀） | 直接用第三方 INT4 权重（tela 发布的 `MiniMax-H3-INT4`，11.8 GB） | 第三方 INT4 是 **Model Derivative** ⇒ ⇒ 地域限制照旧，且要额外核它的许可／NOTICE；自研量化更干净但多 10–20 人日 |
| **D8** | 下载源？ | **魔搭优先／hf-mirror 次之**（家族既定偏好） | 仅 hf-mirror | 与家族偏好一致 |

### 6.3 工程边界

| # | 问题 | 我的建议 | 备选 | 后果 |
|---|---|---|---|---|
| **D9** | 地域判定怎么接：neuron **直接依赖** `encephalon/crates/geo-country`（跨仓 path 依赖）还是**HTTP 调端脑**？ | 直接依赖（纯函数、零依赖、可单测、无网络） | HTTP | HTTP ⇒ ⇒ neuron 就此依赖端脑在跑 ⇒ ⇒ 嵌入式用法（neuron 是 library）会破 |
| **D10** | 是否**只做 NVIDIA 单线**（低显存内核的 pinned 内存要绑 CUDA 驱动）？ | 是（第一刀只做 NVIDIA；AMD／Intel 留到后面） | 同时做多后端 | 多后端 ⇒ ⇒ 第一刀人日 ×1.6 |
| **D11** | 视频封装：自写 ISO BMFF 还是**引入 ffmpeg**？ | **自写**（本刀不引第三方依赖；MP4 容器可自写，6–12 人日） | 引 ffmpeg（更省事，但违反本刀约束且增大发行面） | 引 ffmpeg ⇒ ⇒ 需要额外授权与打包体积决策 |
| **D12** | H3 的落点目录：新增 `EngineType::Video`（放盘目录 `models/video/`）还是复用别的轴？ | 新增 `EngineType::Video`（与「音乐能力落在能力轴」的家族先例一致） | 复用 imagegen | 复用 ⇒ ⇒ 语义混乱（视频不是图） |
| **D13** | 文案口径：对外是否在 H3 相关界面统一标注「MiniMax H3」（§IV.2 硬义务）？ | 是 | 否 | 商业化后是违约项 |

---

## 7. 诚实度与证据边界

### 7.1 本刀**实跑**了什么

- `src/lowvram/budget.rs` 的单测（本机 `cargo test`，读数见最终回复）。
- H3 上游的**文件清单与体积**（读 API，不下载权重）。
- H3 的**许可全文**与上游 `docs/QA-about-License.md`。
- tela 的**许可全文／README／cli.md**（经服务端读取器 ＋ GitHub API 取回后本地解码）。
- 家族既有面的代码事实（放置面／运行时契约／采样器分支／模型登记面／视频缺口）。
- `encephalon` 的 geo-country 实现与 HTTP 面（逐行读）。
- C 盘空余读数（起测）：`Used 1930939551744 / Free 116396630016`（≈ **108.4 GiB**）；
  本刀的构建产物定向到独立 target 目录 `.target-lowvram/`，实测占 **2,996,743,368 B（≈ 2.79 GiB）**
  ⇒ ⇒ 磁盘账目与构建面是分开的，未污染主仓的 `target/`。

### 7.2 本刀**没有**实跑什么（逐条原因）

| 项 | 为什么没跑 |
|---|---|
| H3 任何推理 | ① 权重未下载（最小集 144.02 GB ＞ C 盘空余 108.4 GiB）；② 无 VideoVAE／muxer 移植；③ 24 GB 显存装不下 66.28 GB 热组件 |
| 低显存模式（真搬运） | 本刀只落 L1 纯函数；L2 承载层是设计 |
| tela 的任何性能数字 | **厂商自测口径**（README L63／L276／L316／L909、cli L804）—— 本机一次都没复跑过；且 tela 的 prebuilt fatbin 是 sm_86／89／120 专用，本机 3090 是 sm_86（理论可跑，但未装、未跑） |
| 采样器分支的编译与台账 | 分支未合主线；本刀只读其源码与格式，未合、未编 |
| 地域门的真实判定 | 跨仓依赖未拍板（§6.3 D9）；且本机无坐标输入 |
| 量化路径 | 未做（第 6 刀） |

### 7.3 本刀的验证方法（怎么核）

| 级别 | 手段 | 本刀读数 |
|---|---|---|
| 判据自检 | `cargo test --offline --lib lowvram`（独立 target 目录 `.target-lowvram/`） | **9 passed / 0 failed**（EXIT=0） |
| 全库回归 | 同一条命令去掉过滤器 | **1317 passed / 0 failed / 17 ignored**（1334 条；主检出同命令 1325 条 ⇒ ⇒ 差 **+9** ＝ 本刀新增） |
| warning 面 | 同一次编译的输出 | **60 条**，与主检出同命令**逐条同数** ⇒ ⇒ **零新增 warning** |
| 磁盘面 | Get-PSDrive C ＋ 目录求和 | 构建产物 **2,996,743,368 B（≈2.79 GiB）** 定向在 .target-lowvram/，**未碰主仓 target/** |
| 文档面 | 人工评审：本文件的每个「上游一手」条目都带 URL ＋ 行号；本地副本在 `evidence/`（**不入库**，工作树内） | — |
| 真机面 | **未取得**（§7.2） | — |

### 7.4 本刀的遗留与下一步

- `evidence/` 目录（上游文本本地副本）是取证材料，**不入库**；工作树清理时应一并删。
- L2 承载层（本刀只出设计）：分片格式、staging 池、预取、KV 分档 —— 见 §3.3。
- 采样器分支的三处台账扩展（surface 加 `h3`、`shift` 键、低显存专有键）—— 属那把刀。
- `EngineType::Video` 的四处穷举 match —— 属第 2 刀之前的一步（登记面）。
- 放置面的三处硬缺口（多分片、块分类、未接产品路径）—— 属第 1 刀。
