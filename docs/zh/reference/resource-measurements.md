---
title: 实测开销读数
---

# 实测开销读数 —— 可得面那些数字的**原始出处**

> **这里只有读数。** 可得面 `resources[]` 里的每一个数都来自本文件的一行
> ⇒ ⇒ 没有估值、没有模型卡标称值、没有参数量的经验换算。

## 测量台

| 事实 | 值 |
|---|---|
| 设备类别 | `desktop-pc` |
| CPU | AMD Ryzen 5 5600X（6C/12T） |
| 内存 | 15.91 GiB（17 086 083 072 B） |
| 显卡 | NVIDIA GeForce RTX 3090，24 576 MiB |
| 操作系统 | Windows 11 专业工作站版 10.0.26300 x64 |
| 工具链 | cargo 1.100.1 / node 25.2.1 / CUDA 13.4（nvcc）/ MSVC（VS 18 Enterprise） |
| 磁盘 | C: 2 047 336 247 296 B，测量时剩余 824 078 401 536 B |
| 脚本 | `scripts/measure-model-resources.ps1` —— 每枚模型一个进程，采常驻集峰值 ＋ 显存峰值 |

## 一次读数怎么取的

1. **每枚模型一个自己的进程** —— `PeakWorkingSet64` 是**进程一生**的高水位
   ⇒ ⇒ 同一个进程里装第二枚模型 ⇒ ⇒ 那一行的数字就被污染了。
2. **采样器要先落下第一个样本** —— 否则峰值读成 0 ⇒ ⇒ 而 0 会被误读成
   「这一档不占内存」。
3. **warmup 必须成功** —— 「加载 ＋ 一次推理」才是权重**变常驻**的那一刻
   ⇒ ⇒ warmup 失败 ⇒ ⇒ 模型压根没加载 ⇒ ⇒ ⇒ 那一行**不记**（也不记 0）。
4. **回来时服务进程必须还活着** —— 它死了 ⇒ ⇒ 说明端口被别人占着 ⇒ ⇒ ⇒
   刚才那个 200 是**别的服务**回的 ⇒ ⇒ ⇒ 数字是别人的 ⇒ ⇒ ⇒ 那一行**不记**。
5. **warmup 回来之后，采样器还要再落两拍** —— warmup 回来 ≠ 峰值被看见 ⇒ ⇒
   加载特别快的那一族（embedding 全部）**否则量到的是「加载之前」那个基线**
   ⇒ ⇒ 实测：`e5-base-v2` 那一档这么量出 **36 MB**，而同一份权重直连 POST
   是 **837 MB** ⇒ ⇒ 差 23 倍 ⇒ ⇒ 整个是假的 ⇒ ⇒ ⇒ 所以内存峰值**直接问进程
   自己的** `PeakWorkingSet64`**（它本来就是进程一生的高水位，漏不掉），
   采样器只许在**又落了两拍之后**才准停 ⇒ ⇒ ⇒ 显存那一格也靠它。
6. **CPU 档的常驻峰值不到权重体积一半 ⇒ ⇒ 剔掉** —— 权重是 mmap 的 ⇒ ⇒
   峰值那么小 ⇒ ⇒ 说明模型压根没真加载。

## 读数

<!-- rows:start -->

<a id="all-minilm-l6-v2"></a>

### all-minilm-l6-v2

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | f32 | cpu | 91,567,395 B (87.3 MiB) | 196,169,728 B (187.1 MiB) | — | 2026-12-17 | 2.646 s |

<a id="bge-base-en-v1-5"></a>

### bge-base-en-v1.5

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | f32 | cpu | 438,899,874 B (418.6 MiB) | 887,115,776 B (846.0 MiB) | — | 2026-12-17 | 3.895 s |

<a id="e5-base-v2"></a>

### e5-base-v2

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | f32 | cpu | 438,899,705 B (418.6 MiB) | 887,009,280 B (845.9 MiB) | — | 2026-12-17 | 3.953 s |

<a id="gte-base"></a>

### gte-base

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | f32 | cpu | 219,935,320 B (209.7 MiB) | 674,852,864 B (643.6 MiB) | — | 2026-12-17 | 4.125 s |

<a id="minicpm5-1b"></a>

### minicpm5-1b

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | bf16 | cpu | 2,171,356,711 B (2070.8 MiB) | 4,332,613,632 B (4131.9 MiB) | — | 2026-12-17 | 17.325 s |
| desktop-windows-x64 | candle | f32 | cpu | 2,171,356,711 B (2070.8 MiB) | 4,951,683,072 B (4722.3 MiB) | — | 2026-12-17 | 17.261 s |
| desktop-windows-x64 | candle | f16 | gpu | 2,171,356,711 B (2070.8 MiB) | 1,981,280,256 B (1889.5 MiB) | 2,748,895,232 B (2621.6 MiB) | 2026-12-17 | 7.952 s |

<a id="minicpm5-2b"></a>

### minicpm5-2b

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | bf16 | cpu | 5,043,809,472 B (4810.2 MiB) | 5,674,246,144 B (5411.4 MiB) | — | 2026-12-17 | 58.828 s |
| desktop-windows-x64 | candle | f16 | gpu | 5,043,809,472 B (4810.2 MiB) | 2,967,298,048 B (2829.8 MiB) | 5,735,264,256 B (5469.6 MiB) | 2026-12-17 | 17.856 s |

<a id="qwen2-5-0-5b"></a>

### qwen2.5-0.5b

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | bf16 | cpu | 999,586,347 B (953.3 MiB) | 1,645,531,136 B (1569.3 MiB) | — | 2026-12-17 | 17.973 s |
| desktop-windows-x64 | candle | f32 | cpu | 999,586,347 B (953.3 MiB) | 2,991,943,680 B (2853.3 MiB) | — | 2026-12-17 | 9.375 s |
| desktop-windows-x64 | candle | f16 | gpu | 999,586,347 B (953.3 MiB) | 1,606,914,048 B (1532.5 MiB) | 1,406,709,760 B (1341.5 MiB) | 2026-12-17 | 5.224 s |

<a id="qwen3-0-6b"></a>

### qwen3-0.6b

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | bf16 | cpu | 1,519,209,243 B (1448.8 MiB) | 2,405,478,400 B (2294.0 MiB) | — | 2026-12-17 | 15.744 s |
| desktop-windows-x64 | candle | f16 | gpu | 1,519,209,243 B (1448.8 MiB) | 1,199,038,464 B (1143.5 MiB) | 1,641,590,784 B (1565.5 MiB) | 2026-12-17 | 6.619 s |

<!-- rows:end -->

## **没**在这里测的 —— 以及还要去哪儿补测

| 缺口 | 为什么 | 还要在哪儿测 |
|---|---|---|
| `android-arm64` 档 —— 每一枚模型 | **本机没有接 arm64 的 Android 设备。** 只接着 `LX04`（ARMv7）⇒ ⇒ 而那一台按约定**不动**。 | 一台 **arm64 的 Android 13+** 设备，装上 neuron 的 `.so`，并把 `NEURON_MODELS_DIR` 指到应用私有目录；跑同一份脚本，档位写 `android-arm64`。 |
| embedding 那一族在 GPU 上 | candle 的 embedding 腿把 `DeviceSelection::Auto` 映射成 **CPU**（`src/embedding/candle.rs:83-85`）⇒ ⇒ CUDA 构建给的是同一组数 ⇒ ⇒ ⇒ 没有 GPU 读数可取。 | 等 embedding 腿学会挑 CUDA 设备。 |
| sherpa 那一族（ASR／TTS／VAD） | `sherpa-onnx` 的 build script 要从 github.com 下预编译包 ⇒ ⇒ 本网络把它挡了 ⇒ ⇒ 构建挂死 ⇒ ⇒ 没有二进制可测。 | 能连上 github.com 的机器（或把那份包 vendor 进来）。 |
| `llamacpp` 那一族 | Windows 上 candle 的 CUDA 构建与 llama.cpp 的 CUDA 构建**链不到一起**（`LNK2038`，`/MT` 与 `/MD`）⇒ ⇒ 那条 GPU 腿本机没编出来。 | 只开 `--features llamacpp-cuda` 的构建。 |
| rerank／ocr／vision／imagegen | 这一轮没编 `ort`／`tract` 档；而 imagegen 的权重（27.8 GB）这台机器的内存装不下。 | 编了那些档的机器。 |
| `wemm-embedding-2b` | embedding 端点对它回 **404** —— 它不在 embedding 注册表里 ⇒ ⇒ 没有东西可加载 ⇒ ⇒ 也就没有东西可测。 | 那枚模型已注册的那台机器。 |
| `qwen3-0.6b` 的 f32 档 | 这台机器上 f32 那一档**加载不出来**（warmup 回 404）⇒ ⇒ ⇒ 只有 bf16 那一行。 | 内存装得下 f32 副本的那台机器。 |
| **Android 上的空间语义** | `statvfs` 已经实现了（`src/models/space.rs`），但**没在 arm64 Android 上取过读数** ⇒ ⇒ 那条 API 语义是照代码写的，不是照真机写的。 | 同一台 arm64 Android：读应用私有目录所在卷的 `f_bavail × f_frsize`，与 Windows 那一侧对读。 |

## 关于这些读数本身

- **桌面 CPU 的数字会随机器状态变** —— 同一台工作机上别的构建会改常驻峰值
  （内存一紧，mmap 的页就被回收）⇒ ⇒ 上面的行是在**能拿到的最安静窗口**里
  取的 ⇒ ⇒ 取不干净的那一行**缺席**，而不是给个近似值。
- **同一份权重，CPU 与 GPU 是两组不同的数** —— 同一枚模型在同一台机器上有两行
  ⇒ ⇒ 靠 `measurement.accel`（`cpu`／`gpu`）区分 ⇒ ⇒ 客户端按**档位＋
  加速档**取。
- **embedding 的权重恒为 f32**（`src/embedding/candle.rs`）⇒ ⇒ 它的
  `quantization` 一律写 `f32`，不管上游仓宣称的是什么。
- **磁盘那一格＝模型目录递归求和的真实字节** —— 是权重**落盘后真占**多少，
  不是上游清单上写的多少。
