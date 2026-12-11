# ACE-Step v1 3.5B 在 neuron 的 candle 可行性探针（2026-12-11）

> **状态**：探针结论。本刀只回答「用现有依赖能走到哪一步／到底缺什么／完整路径要多少人日」
> —— **不实现产品功能**（不接端点、不接工具、不出产品链的音频）。
>
> **落点**：neuron 工作树 `C:\Projects\iBLOC\neuron\.worktrees\feat-music-probe-20261211`
> （分支 `feat/music-probe-20261211`；基线＝规范那笔 `feat/music-20261211` 的 c21068c
> ＋ 权重库目录规范那笔 `feat/model-store-20261211` 的 96b646e —— 后者要带 `models/README.md`
> 与 `scripts/gen-model-manifest.mjs` 才能按**现有约定**落位与记账）。
>
> **探针程序**：`tools/acestep-candle-probe/`（**独立 crate**、独立 target 目录、
> **零新增第三方 crate** ⇒ 它的依赖集是 neuron 仓 `Cargo.lock` 的**真子集**）。
>
> **纪律**：① 未测到的写「未测到＋原因」；② 文档只描述**已提交**行为；
> ③ 参照（官方 PyTorch）与移植（candle）**分开记账**，不许混成一句「跑通了」。

---

## 0. 结论速览

| 问 | 答 |
|---|---|
| 权重能按 `neuron/models` 的现有约定落位吗？ | ✅ **能**：三层路径 `music/ACE-Music/ACE-Step-v1-3.5B/hf-bf16+f32`，8.26 GB，sha256 逐件核对，已进 manifest（生成器 EXIT=0） |
| candle 能端到端跑出音频吗？ | ❌ **还不能**。本刀跑通到**文本塔**（UMT5 移植，与官方参照对到 max 差 2.0e-3）；**DiT／DCAE 解码器／声码器三腿未移植** |
| 算力是墙吗？ | ❌ **不是**。官方 PyTorch 参照在本机 **CPU**（无独显）上：10 秒音频 8 步 **3.55 s**，峰值 **7.24 GB** |
| 那墙是什么？ | **移植工作量**（27–41 人日）＋ 一处 dtype 事实（candle CPU 的 BF16 只在 matmul 上验过能算；整链未验） |
| go / no-go | 桌面 CPU 档：**go（有条件）**｜手机档：**no-go**（体量／无 GPU／BF16 运算面未验） |

---

## 1. 落位与清单（读数）

### 1.1 落位路径与字节

```text
C:\Projects\iBLOC\neuron\models\music\ACE-Music\ACE-Step-v1-3.5B\hf-bf16+f32\
  ace_step_transformer.safetensors   6,611,422,728 B   BF16   3.3057 B 参数
  music_dcae_f8c8.safetensors          313,646,516 B   BF16   0.1568 B 参数
  music_vocoder.safetensors            206,350,988 B   BF16   0.1031 B 参数
  umt5-base.safetensors              1,127,460,248 B   F32    0.2819 B 参数
  （＋ 8 个配置/分词器文件，合计 8,275,794,359 B）
```

- **权重字节合计 8,258,880,480 B（8.26 GB）**，文件合计 8,275,794,359 B ⇒ 与官方仓 `usedStorage` 8.28 GB 一致。
- **来源**：`ACE-Music/ACE-Step-v1-3.5B`，提交 `82cd0d7b6322bd28cd4e830fe675ddb6180ce36c`，许可 `apache-2.0`。
- 本机从**魔搭镜像**取（`modelscope.cn/models/ACE-Step/ACE-Step-v1-3.5B`）—— 同一仓同一提交，
  四个 safetensors 的 sha256 与 HF 仓内的 lfs oid **逐字节一致** ⇒ ⇒ 证据档位 `sha256-matches-repo-lfs`。

| 文件 | 字节 | sha256（前 16） | 对得上 HF lfs oid？ |
|---|---|---|---|
| ace_step_transformer.safetensors | 6,611,422,728 | e810f16728d8a2e0 | ✅ |
| music_dcae_f8c8.safetensors | 313,646,516 | 2b0cb469307ac506 | ✅ |
| music_vocoder.safetensors | 206,350,988 | c92c9b46e28ab7b3 | ✅ |
| umt5-base.safetensors | 1,127,460,248 | 779cec0d210b2123 | ✅ |
| umt5-base.tokenizer.json | 16,837,459 | 20a46ac256746594 | ✅ |

### 1.2 「约定里没有音乐这一类」⇒ 按它自己的规则加了什么

模型库目录规范的**类型段**规则是「沿用 `EngineType::as_str()`，不新造名字」⇒ ⇒ 要让 `music/`
这一格**有出处**，就得在类型轴上有 `music`。本刀按规范 v1 §2.6.4 的清单落了六处：

| # | 落点 | 改法 |
|---|---|---|
| 1 | `src/models/registry.rs:26-30` | `enum EngineType` 加 `Music` 变体（带注释：类型段沿用 `as_str()` ⇒ `models/music/…` 才有出处） |
| 2 | `src/models/registry.rs:46` | `parse()` 认 `music` |
| 3 | `src/models/registry.rs:63` | `as_str()` 返 `music` |
| 4 | `src/models/registry.rs:129` | `Registry::list()` 的引擎遍历数组加 `EngineType::Music` |
| 5 | `src/models/source.rs:110` | `preferred_weight_extensions()` 的**穷举 match** 加 `Music` 那一臂（与 Llm 同组 `["safetensors"]`） |
| 6 | `src/engine/registry.rs:101/123` | **穷举面被编译器抓出来的两处**（`Capability` 就是 `EngineType` 的别名）⇒ 如实返回「没有这一格」，**不许拿别的引擎顶上** |

- **档位段为什么是 `hf-bf16+f32`**：这一件权重**含两种 dtype**（三个组件 BF16、umt5-base F32）
  ⇒ ⇒ 清单生成器自己算出的 scheme 就是 `bf16+f32` ⇒ ⇒ 目录名就照它写（约定：目录名不许对权重说假话）。
- **组件文件名为什么带前缀**：上游三个组件**同名** `diffusion_pytorch_model.safetensors`，而约定要求
  「一个档位目录里只放一个模型的那一份权重」⇒ ⇒ 落位时按组件加了前缀；配置与分词器保留上游相对路径。
- **manifest**：`models/manifest/models.json` 已重生成（**19 件／权重 34,905,060,524 B／96 个文件**），
  生成器 **EXIT=0** ⇒ 「档位与目录名逐件对得上；每件都有来源条目」这一格是**真绿**。

### 1.3 C 盘余量（前后读数）

| 时点 | Free |
|---|---|
| 落权重之前（22:1x，任务书给的读数） | 193,723,363,328 B ≈ **180.47 GiB** |
| 本刀收尾时 | 195,887,726,592 B ≈ **182.43 GiB** |

⚠️ **余量反而涨了 1.96 GiB** —— ⇒ ⇒ 期间**有别的进程在放盘**（主检出与别的仓都在动）
⇒ ⇒ 这一格**不能**当成「我的下载没花盘」；本刀**自己**占的盘是：
权重 8.26 GB（`models/music/` 8,275,794,359 B）＋ 探针暂存 `C:\t\acestep-probe` **9.25 GB**
（其中两个 Rust target 目录是大头；参照用的硬链接权重**不占**盘）。

---

## 2. 官方参照在本机 CPU 上跑通了（**PyTorch 那一侧**，不是 candle）

参照实现＝官方 `ace-step/ACE-Step` 仓的 v1 代码（`acestep/pipeline_ace_step.py` ＋
`acestep/models/ace_step_transformer.py` ＋ `acestep/music_dcae/*`），本机 Python 3.13 ＋ torch 2.11（CPU，无独显）。

| 读数 | 值 |
|---|---|
| 权重装载 | **10.67 s** |
| 文本嵌入（umt5-base，12 token） | **0.68 s** |
| **生成 10 秒音频（8 步，CFG/APG，seed 42）** | **3.55 s** |
| **峰值内存** | **7,237 MB** |
| 产物 | `ref10/ref.wav`：9.938 s／48,000 Hz／**双声道** |
| **RMS** | **0.1198**（非静音） |
| **峰值** | **0.7096** |
| 非零占比 | 99.53% |

⇒ ⇒ **一条极重要的读数**：ACE-Step 的 DiT 序列**很短**（DCAE 潜变量帧率＝时长/4096 秒 ⇒
10 秒音频只有 ≈108 个 token）⇒ ⇒ **3.5B 的 DiT 在 CPU 上并不慢** ⇒ ⇒
**这一族桌面 CPU 那一格不是算力墙，是移植工作量墙**。

⚠️ 参照跑用到的三处**环境替身**（**只影响参照，不影响产品面**）：
本机 `torchvision` 与 torch 2.11 ABI 不匹配 ⇒ ⇒ 用一个宽松替身挡住它的 import；
`diffusers` 的 SD3 模块（官方 pipeline 只借它一个 `retrieve_timesteps`）⇒ ⇒ 换成逐字等价的实现；
歌词侧的小依赖（`pypinyin`／`spacy`／`num2words` 等）⇒ ⇒ 替身（本刀走的是**无歌词**那条腿，用不到）。

---

## 3. candle 侧走到哪一步

探针分三段（`tools/acestep-candle-probe/`）：**Stage 1 清单与算子映射**、**Stage 1b dtype 运算面**、
**Stage 2 UMT5 文本塔移植与对账**。

### 3.1 Stage 1 —— 清单＋算子映射（哪些用现成 candle 算子／哪些要手写）

判据是**权重自己的名字与形状**（不是读文档猜的）。四个组件全部能被 candle 的 safetensors 读取面读进来：

| 组件 | 张量 | 字节 | 读入耗时 | 读入后 RSS | 现成 candle 算子 | 需适配 | **要手写** |
|---|---|---|---|---|---|---|---|
| transformer（DiT） | 874 | 6.61 GB | **9.85 s** | 1,451 MB | 815 | 37（adaLN 调制） | **22**（时间步嵌入 4 ＋ Conformer 相对位置 18） |
| dcae（自编码器） | 192 | 313.6 MB | 0.38 s | 301 MB | 180 | 12（倒残差 ConvNeXt 块） | 0 |
| vocoder（声码器） | 713 | 206.4 MB | 0.27 s | 199 MB | 357 | 0 | **356**（权重归一化参数 354 ＋ 梅尔滤波器组 2） |
| umt5-base（文本塔） | 122 | 1.13 GB | 1.02 s | 1,077 MB | 110 | 0 | **12**（相对位置偏置分桶） |

⇒ ⇒ **要手写的东西是四个小块**（不是「整个 DiT 都要手写」）：
**① 时间步正弦嵌入 ② Conformer 的相对位置（u/v 外积）③ T5 式相对位置分桶 ④ 权重归一化（g/v 参数化）＋梅尔滤波器组**。
其余全是现成 candle 算子（线性层／卷积／深度卷积／RMSNorm／gelu_erf／softmax／silu）。

⚠️ **读入是 mmap 惰性的**：6.61 GB 的 transformer 读进来只占 1,451 MB RSS ⇒ ⇒ 「candle 一把materialize 全量权重」
在这一档**不成立**（与仓里 placement 那笔的说法不同 —— 那是 `VarBuilder` 那条路）。

### 3.2 Stage 1b —— dtype 运算面（决定 3.5B 那一档装不装得下）

| 判据 | 结果 |
|---|---|
| candle CPU 在 **BF16** 张量上做 `matmul` | ✅ **成功**（本机 CPU 直接算这一档） |

⚠️ **这一格只验了 matmul** ⇒ ⇒ **不许**据此说「整条 DiT 链在 BF16 上跑得动」
（卷积／softmax／RoPE／adaLN 的 BF16 行为未验；且 torch 那边整条链是 bf16 跑通的 ⇒ ⇒ 方向一致但**未证**）。

### 3.3 Stage 2 —— UMT5-base 文本塔的 candle 移植（**手写**）与对账

仓里**没有**现成的 UMT5 模块（`candle-transformers` 0.11 有 `t5` 但没有 umt5 ⇒ 且 UMT5 用 RMSNorm＋gated-gelu）
⇒ ⇒ 本刀**手写**了一份（`tools/acestep-candle-probe/src/umt5.rs`，约 200 行），口径逐条对着 HF 的 `modeling_umt5.py`。

对账口径：**同一份权重、同一组 token id（12 个）、f32**、与官方 PyTorch 参照逐值比。

| 量 | 值 |
|---|---|
| candle 前向（12 token） | **0.062 s** |
| **max 绝对差（最终嵌入）** | **2.012e-3**（参照 absmax 1.1993 ⇒ 相对 **1.68e-3**） |
| mean 绝对差 | 6.93e-5 |

逐点中间量（同一批导出，Python 侧挂钩子 vs Rust 侧落盘）：

| 中间量 | max 绝对差 | 判读 |
|---|---|---|
| 嵌入查表 | **0**（逐位相同） | ✅ |
| 第 0 层 RMSNorm | 2.98e-7 | ✅ f32 噪声 |
| 第 0 层注意力输出 | 8.39e-5（值域 absmax 204 ⇒ 相对 4e-7） | ✅ f32 噪声 |
| 第 0 层前馈输出 | 1.34e-2（值域 absmax 96 ⇒ 相对 1.4e-4） | ⚠️ 偏大，见下 |
| 第 0 层块输出 | 1.34e-2 | 同上 |
| 最终输出（过 final RMSNorm） | 2.01e-3（相对 1.68e-3） | ⚠️ 同上 |

⚠️ **残差从哪来（如实说）**：T5/UMT5 的中间量级很大（注意力输出 absmax 204、前馈 96），
而最终 RMSNorm 把量级拉回 ≈1.2 ⇒ ⇒ **绝对误差被保留、相对误差被放大**。
本机 **bf16 的相对精度是 1e-2 量级** ⇒ ⇒ 这一格（1.7e-3）**比产品链真正要承受的噪声还小一个量级**。
⚠️ 但**不许**说成「逐位一致」：**这是 f32 下的 1.7e-3 相对差，不是 0**。

**移植过程中被这套对账抓出来的三处真错**（都不是靠读代码看出来的，是靠逐点 diff 定位的）：
① 相对位置偏置**每层各有一张表**（HF 的 `UMT5Attention.forward` 每次都 `compute_bias`）—— 我最初按 T5Stack 的老写法当成「整叠共用第 0 层」；
② 分桶的对数段截断：**HF 截的是「含 max_exact 的总值」**（上界 15），我截了增量再加 8 ⇒ 上限变 23；
③ `(L, L, heads) → (heads, L, L)` 要用 `permute([2,0,1])` —— **三维里的 `transpose(0,2)` 是整轴反转** ⇒ 把 i/j 换掉了。

---

## 4. 缺口清单（缺什么：哪个算子／哪张权重／哪个 crate）

| 组件 | 现状 | 还缺什么 | 缺 crate 吗？ |
|---|---|---|---|
| **UMT5 文本塔** | ✅ **已移植并对账**（本刀） | 接进运行时注册表（未做） | ❌ 不缺 |
| **歌词编码器**（`lyric_encoder`，Conformer 形态 ＋ BPE 分词器） | ❌ 未移植 | ① `pos_bias_u/v` 相对位置 ② `linear_pos` ③ 6 层 Conformer 编码器 ④ BPE 分词器（`vocab.json` 33 万项，**用仓里已有的 `tokenizers` crate**） | ❌ 不缺（`tokenizers` 已在 `Cargo.lock`） |
| **DiT 主干**（`ACEStepTransformer2DModel`：24 层／inner_dim 2560／20 头×128） | ❌ 未移植 | ① 时间步正弦嵌入 ② adaLN 六路调制（现成算子＋组装） ③ RoPE ④ 深度卷积 FFN ⑤ 条件投影（文本／歌词／说话人／流派） ⑥ **采样循环＋CFG/APG 引导**（flow-match Euler ＋ APG） | ❌ 不缺 |
| **DCAE 解码器**（`AutoencoderDC`：3×ResBlock ＋ 1×EfficientViTBlock ＋ interpolate 上采样） | ❌ 未移植 | 倒残差 ConvNeXt 块 ＋ qkv_multiscale 注意力 ＋ RMSNorm ＋ 通道插值上采样 | ❌ 不缺 |
| **声码器**（`ADaMoSHiFiGANV1`） | ❌ 未移植 | ① **weight-norm（g/v 参数化）要合成 w** ② ConvNeXt 主干 ③ HiFiGAN 头（7 级上采样 ＋ 4 组不同 kernel 的残差块） ④ 梅尔滤波器组（若走 encode 面） | ❌ 不缺（`rustfft` 已在 `Cargo.lock`；梅尔滤波器自己写） |

⇒ ⇒ **四个组件都不需要新 crate** ⇒ ⇒ 「不擅自新增第三方依赖」这一条**没有被破**。

---

## 5. 完整路径的人日估算与 go / no-go

### 5.1 按组件拆（一个人，含测试与对账）

| # | 组件 | 人日 | 依据 |
|---|---|---|---|
| R0 | 权重库落位 ＋ 类型轴 ＋ manifest | **0.5**（**本刀已完成**） | 本刀读数 |
| R1 | UMT5 文本塔移植 ＋ 对账 | **1.5**（**本刀已完成**） | 本刀读数（200 行 Rust ＋ 逐点对账基础设施） |
| R2 | 歌词编码器（Conformer ＋ BPE 分词器） | **3–4** | 18 个张量落在「手写」档 ＋ 分词器接线 |
| R3 | **DiT 主干 ＋ 采样循环 ＋ CFG/APG** | **8–12** | 874 张量；手写档只有 22 个，但**组装面最大**（RoPE／adaLN／条件拼接／调度器语义对齐） |
| R4 | DCAE 解码器 | **4–6** | 192 张量；ResBlock ＋ EfficientViTBlock ＋ 插值上采样 |
| R5 | 声码器（含 weight-norm 合成） | **5–7** | 713 张量；**356 个张量在「要手写」档**（354 个是 g/v 参数） |
| R6 | 运行时注册 ＋ 端点 `/v1/audio/music` ＋ 能力表 ＋ 默认模型绑定 | **3–4** | 规范 v1 §2.6.4 已给出逐文件落点 |
| R7 | 数值对账与回归判据（对官方参照逐层对账 ＋ 一道闸） | **2–3** | 本刀已建对账管线（导出中间量 ＋ 逐点 diff），把它变成常驻判据 |
| | **合计（桌面 candle 路径）** | **27–41 人日** | |

### 5.2 go / no-go

| 档 | 结论 | 理由 |
|---|---|---|
| **桌面 CPU（Windows／Linux，无独显）** | ✅ **go（有条件）** | 算力不是墙（10 秒音频 8 步 3.55 s／峰值 7.24 GB）；墙是移植量（27–41 人日） |
| **桌面 GPU** | ✅ go（**更优**：BF16／FP16 面成熟，DiT 那 8–12 人日的主要成本在「组装」而不是「算」） | 本机无独显 ⇒ ⇒ **未测到** |
| **手机（端侧那一格）** | ❌ **no-go** | ① 3.5B 的 BF16 权重 6.61 GB ＋ DCAE／声码器／umt5 ≈ 8.26 GB，超过仓里那条「手机 ≈ 4–5 GB 常驻」的实测口径（⚠️ 那份文档 `docs/reference/placement.md` 在**兄弟分支** `feat/placement-20261211`（commit `cf4ef28`）上，**不在本分支** ⇒ ⇒ 这一格引的是那笔的读数：Fold 5 上 qwen3.5-4b-q8_0 4331 MB RSS／minicpm5-2b f16 4842 MB RSS ⇒ ⇒ 10.9 GiB RAM 大约买得起一个 4–5 GB 常驻模型）；② 端侧无 GPU 加速面；③ 声码器那 356 个「要手写」张量在手机上另算一份工作量 |
| **改用 Stable Audio Open（TFLite）** | ⚠️ **不在本刀范围**，且许可正文本轮 **gated 未取到** ⇒ ⇒ 进产品链前必须再取一次原文 | 规范 v1 §1.2 的结论仍成立 |

**⇒ ⇒ 结论一句话**：**首选路线（candle ＋ 手写移植）成立，但它是「一个 27–41 人日的工程」，不是一个「本刀就能跑通」的东西**；
而**手机那一格对 ACE-Step 是 no-go** ⇒ ⇒ 若产品要手机端能创作，**必须另找候选**（Stable Audio Open 的 TFLite 面，许可待复核）。

---

## 6. 两步走（颞叶 LLM 先写歌词 → 用户确认 → 按歌词生成）要不要改规范 v1／接线设计

**规范 v1（neuron 侧）：不用改。** `lyrics` 本来就是**一等输入**（§3.2 字段表：⭕ 必填于 `mode=song`；
同一张表里 `lyrics` 行写明「歌词正文 ＋ 段落结构标签」）⇒ ⇒
「先由 LLM 写、用户确认、再按歌词生成」**完全落在既有契约内** ⇒ ⇒ 规范 v1 一字不动。

**接线设计（颞叶侧）：要改，改 §2.2「工具形状」（并连带 §1.6「工具面」的举例）。**
现在那份设计是**一步工具**：`create_music`（参数 model／mode／prompt／lyrics／style／duration_seconds／seed，
返回 audio_base64 ＋ capabilities）。两步走要求拆成：

| 步 | 工具 | 需要音乐模型吗？ | 改法 |
|---|---|---|---|
| ① 写歌词 | 新增一个 **LLM 侧**工具（例如 `draft_lyrics`） | **不需要**（走颞叶自己的 LLM） | 工具面加一条；**它不进 `/v1/audio/music`**，也不占音乐槽位 |
| ② 按确认歌词生成 | 现有 `create_music` | 需要 | **形状基本不变**，只是 `lyrics` 的来源从「用户口述」变成「① 的产物 ＋ 用户确认」⇒ ⇒ 参数说明要写清「lyrics 由上一步产出并经用户确认」 |

⚠️ **要连带看的两处**：
① §2.2 的 `capabilities.chinese_lyrics_supported: false` 那一格 ——
用户定的是「音乐模型不必自己会写中文歌词，只要能照着唱清楚」⇒ ⇒ 这一格**说的是「唱」不是「写」**
⇒ ⇒ §2.2 那句「颞叶拿到 false 就不许对用户说『这歌是中文的』」**仍然成立**（它约束的是成品的演唱语言）；
② §2.4「默认绑定与覆盖顺序」—— ① 那一步**不占音乐模型槽位** ⇒ ⇒ 默认绑定规则只作用在 ②。

---

## 7. 诚实边界

- **candle 侧没有产出过音频**。本刀 candle 只跑到**文本塔**（对账到 1.7e-3 相对）⇒ ⇒
  **「candle 能跑出 ACE-Step 音频」这句话今天还没有证据**；有证据的是「**官方 PyTorch 参照在本机 CPU 上跑出了音频**」。
- **DiT／DCAE／声码器三腿的 candle 移植一行都没写** ⇒ ⇒ §4 的算子清单来自**权重名 ＋ 官方源码**，
  **不是**来自「已经跑过」的证据 ⇒ ⇒ §5 的人日是**估算**，其中 R3／R4／R5 的误差可能 ±30%。
- **BF16 只在 matmul 上验过能算**；整链的 BF16 行为未验 ⇒ ⇒ §5.2 的桌面结论里没有「BF16 整链已验」这一格。
- **参照跑用了几处环境替身**（torchvision／SD3 模块／歌词侧小依赖）⇒ ⇒ 那些替身**都在 import 侧**，
  不在计算路径上 ⇒ ⇒ 不影响 §2 的读数；但这一格也意味着**参照跑的是「被替身挡过 import 的官方代码」**。
- **本机没有独显** ⇒ ⇒ GPU 那一档**未测到**。
- **未提交、未推远端、未合 master**；两仓主检出的在飞面一字未动（本刀只碰 `feat/music-probe-20261211` 这棵新工作树，
  ＋ 主检出 `models/` 下**新增**那一格权重，不改任何在飞文件）。

---

## 8. 怎么复现

```powershell
# ① 权重（魔搭镜像；sha256 与 HF 的 lfs oid 一致）
#    落位：models\music\ACE-Music\ACE-Step-v1-3.5B\hf-bf16+f32\

# ② 清单（约定自带的生成器；EXIT=0 才是绿）
cd C:\Projects\iBLOC\neuron\.worktrees\feat-music-probe-20261211
node scripts/gen-model-manifest.mjs

# ③ candle 探针（独立 target 目录）
cd tools\acestep-candle-probe
$env:CARGO_TARGET_DIR = C:\t\acestep-probe\target
cargo run --release --offline -- --
  --weights C:/Projects/iBLOC/neuron/models/music/ACE-Music/ACE-Step-v1-3.5B/hf-bf16+f32 --
  --ref C:/t/acestep-probe/ref/umt5_f32 --
  --out C:/t/acestep-probe/probe_report.json

# ④ 类型轴那一刀的编译面
$env:CARGO_TARGET_DIR = C:\t\acestep-probe\neuron-target
cargo check --offline --lib        # EXIT=0
```

**证据文件**：
- `tools/acestep-candle-probe/` —— 探针源码（Stage 1 清单/算子映射、Stage 1b dtype 面、Stage 2 UMT5 移植）。
- `models/manifest/models.json` —— 重生成后的权重清单（含音乐那一档的 sha256）。
- `docs/benchmarks/acestep/20261211-host-candle/probe_report.json` —— 探针读数（机读）。
- `docs/benchmarks/acestep/20261211-host-candle/ref10-report.json` —— 官方参照读数（机读）。
- `C:\t\acestep-probe\ref10\ref.wav` —— 官方参照的 10 秒音频（**不进 git**；本机路径）。

