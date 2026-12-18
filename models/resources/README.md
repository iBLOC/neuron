# `models/resources/` —— **实测资源档**（磁盘／内存／显存）

这一份是**可得面接口**（`GET /v1/models/available`）里那几个数字的**唯一来源**。

## ⚠️ 纪律（闸脚本逐条判）

❶ **没有出处 ⇒ 没有数字** —— `measurement` 为空 ⇒ 三个数**必须**全空。
❷ **有出处 ⇒ 磁盘与内存必填** —— 任何一次真机跑动都测得到这两个 ⇒ ⇒ 缺一个
   就是记录写漏了。
❸ **显存只在 GPU 档出现** —— CPU 档根本没有显存分配 ⇒ ⇒ 那一格是 `null`
   （**不是** 0）。

⇒ ⇒ **模型卡的标称值、参数量的经验估算、纸面数字，一律不许进这张表。**

## 三个文件

| 文件 | 谁写 | 内容 |
|---|---|---|
| `resource-profiles.json` | **脚本生成**（人手填的只有出处） | 一组实测档：模型 × 档位 × 后端 × 量化 × 加速档 → 磁盘／内存／显存 ＋ 出处 |
| `readings/*.json` | **脚本产出**（原样留档） | 批量实测的**原始输出**（每一枚模型一行）—— 表就是从它算出来的 |
| `measure-spec.json` | **手写** | **CPU 档**的批量测量规格（哪些模型、哪个后端、哪条 warmup 请求） |
| `measure-spec-gpu.json` | **手写** | **GPU 档**的同一份规格（另加 `NEURON_DEVICE=cuda`） |
| `measure-spec-cpu-recheck.json`／`measure-spec-cpu-rest.json` | **手写** | 复测用的两批规格（把量不到的那几枚拆开单跑） |

## 怎么产出

测量脚本是**同一套口径**（`scripts/measure-model-resources.ps1`）⇒ ⇒ 别的真机上
跑同一份脚本 ⇒ ⇒ 产出的记录能直接进这张表。

```powershell
# ① 单条（磁盘 + 加载后的常驻峰值 + 显存峰值）
powershell -File scripts/measure-model-resources.ps1 -Mode load -Engine llm -ModelId qwen3-0.6b -ServerPid <neuron_server 的进程号> -WarmupUrl http://127.0.0.1:8085/v1/chat/completions -Backend candle -Accel cpu

# ② 批量（按规格文件；每枚模型自起一个进程）
powershell -File scripts/measure-model-resources.ps1 -Mode batch -Spec models/resources/measure-spec.json -ServerExe <neuron_server.exe> -Out .local/profiles-batch-cpu.json

# ③ GPU 档（同一个脚本，换规格 ＋ 换二进制）
powershell -File scripts/measure-model-resources.ps1 -Mode batch -Spec models/resources/measure-spec-gpu.json -ServerExe <cuda 版 neuron_server.exe> -Out .local/profiles-batch-gpu.json
```

### 从原始读数复算那张表

```powershell
# 读数 → 表 ＋ 注入两版文档（幂等：文档里那一段有 rows:start / rows:end 围栏）
node scripts/build-resource-profiles.mjs models/resources/readings/cpu-20261217.json models/resources/readings/gpu-20261217.json --inject
```

⚠️ **纪律不满足的行会被剔掉，并且当场喊出来** ⇒ ⇒ ⇒ 剔掉的那几条**在表里
就没有** ⇒ ⇒ ⇒ 表里的每一行都是「有出处、验过纪律」的读数。

### ⚠️ 四个必须知道的坑（都是本机真机读数打出来的）

❶ **每枚模型一个独立进程** —— Windows 的 `PeakWorkingSet64` 是**进程一生**的
   高水位 ⇒ ⇒ 同进程连测 ⇒ ⇒ 后一枚读到的峰值**含着前一枚**⇒ ⇒ 不可比。
❷ **Windows（WDDM）下 `nvidia-smi` 报不出 per-process 显存** —— 实测每一行都是
   `[N/A]` ⇒ ⇒ 脚本改走 **Windows 的 GPU 性能计数器**
   （`GPU Process Memory(pid_<pid>_...)\Dedicated Usage`，单位＝字节）⇒ ⇒
   Linux 那边仍走 `nvidia-smi`。
❸ **采样器要先落第一个样本再开跑** —— `Start-Job` 要另起一个 PowerShell 进程
   （约 1–2 秒）⇒ ⇒ 不等它 ⇒ ⇒ 短测量一个样本都没抓到 ⇒ ⇒ 峰值读成 0
   ⇒ ⇒ **0 会被误读成「这一档不占内存」**⇒ ⇒ 那是最坏的一种错（假的）。
❹ **warmup 一返回就把采样器杀掉 ⇒ ⇒ 峰值会整个漏掉**（2026-12-17 真机读数
   打出来的坑，**差 23 倍**）—— 加载慢的模型（LLM 十几秒）能蹭到加载之后
   那一拍；加载快的（embedding 档 0.4–2.5 s）**蹭不到** ⇒ ⇒ ⇒ 量出来的是
   **加载之前**那个基线（实测：e5-base-v2 量成 36 MB，而同一份权重直连 POST
   是 837 MB）⇒ ⇒ ⇒ 现在的做法是：**① 内存峰值直接问进程的
   `PeakWorkingSet64`**（它本来就是进程一生的高水位，权威值）**② warmup 之后
   再等采样器落两拍**才收（显存那一格靠它）。

## 档位

| 档位 | 类 | 状态 |
|---|---|---|
| `desktop-windows-x64` | 桌面 PC | **已测**（读数见 `docs/reference/resource-measurements.md`） |
| `android-arm64` | 手机 | **未测** ⇒ ⇒ 那一档的数字一律为空并带「未实测」标记 |

⚠️ **档位清单的唯一真源是 `src/models/resources.rs` 的 `KNOWN_TIERS`** ⇒ ⇒
闸脚本从那里读 ⇒ ⇒ 文档、代码、闸三处不会各写一份。

⚠️ **同一档位里 CPU 跑与 GPU 跑是两组数字** ⇒ ⇒ 所以唯一键是
**模型 × 档位 × 后端 × 量化 × 加速档**（`accel`）⇒ ⇒ 客户端按
「档位 ＋ 用不用加速卡」取值 ⇒ ⇒ 不会取到另一组。
