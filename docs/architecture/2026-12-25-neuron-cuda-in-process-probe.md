# 桌面端启动黑窗：neuron 侧那一刀（GPU 硬件信息一律进程内读）

> 2026-12-25 ｜ 仓＝neuron ｜ 分支＝`feat/cudarc-accel-20261225`
> 基点＝`5823151`（＝ `origin/main` 尖端）｜ 隔离工作树＝`neuron/.worktrees/feat-cudarc-accel-20261225`
> 口径＝**只走乙案**（`cudarc` 进程内查 CUDA，**子进程 0 个**）；**不做**甲案（CREATE_NO_WINDOW 旗标那套）

## ① 这一刀落了什么

### ① 根因：三个 spawn 点都在本仓

桌面端**启动瞬间弹出的三扇黑窗**全是 `nvidia-smi.exe`（**控制台子系统**程序）
⇒ ⇒ 由 `HostCapabilities::detect()` 里的三条探测发起 ⇒ ⇒ **三个 spawn 点都在 neuron 仓**：

⚠️ 下表的行号＝**HEAD（`5823151`）面上 `src/accel.rs` 里 `Command::new(&exe)` 的实际行**
（不是函数定义行 ⇒ ⇒ 「spawn 点」＝ **真正起进程的那一行**）。

| # | 旧 spawn 点（HEAD 面 `src/accel.rs`） | 旧命令 | 数据点 | 新落点（进程内） |
|---|---|---|---|---|
| ① | **`accel.rs:2079`**（`vram_via_nvidia_smi()`，定义在 2077） | `nvidia-smi --query-gpu=index,memory.total --format=csv,noheader,nounits` | 显存总量 | `crate::cuda_probe::total_mem_bytes()`（`cuDeviceTotalMem_v2`） |
| ② | **`accel.rs:1693`**（`nvidia_smi_gpu_count()`，定义在 1691） | `nvidia-smi --query-gpu=index --format=csv,noheader` | 设备数 | `crate::cuda_probe::device_count()`（`cuDeviceGetCount`） |
| ③ | **`accel.rs:1933`**（`detect_compute_capability()`，定义在 1931） | `nvidia-smi --query-gpu=index,compute_cap --format=csv,noheader` | 算力档 | `crate::cuda_probe::compute_capability()`（`cuDeviceGetAttribute`） |
| ④ | **`accel.rs:1956`**（`detect_compute_capabilities_per_gpu()`，定义在 1954） | 同上（逐卡那一档） | 逐卡算力档 | `crate::cuda_probe::compute_capabilities_per_device()` |

⇒ ⇒ **四个 spawn 调用点**（三个数据点，其中算力档被「取最低」与「逐卡」两个函数各问了一次）
⇒ ⇒ 全部退役。

⚠️ 另有两个**次级** spawn 点同属这一族，一并退役：
`nvidia_smi_candidates()`（候选路径枚举）、`parse_nvidia_smi_*`（四组解析器）
⇒ ⇒ 整套 `nvidia-smi` 命令面**整体退役**，不是「换了条命令」。

### ② 新增两个进程内模块

- `src/cuda_probe.rs` —— **`cudarc` 0.19.10** 进程内 CUDA driver 读数。
  ⚠️ **不建 CUDA 上下文**（只 `cuDeviceGetCount`／`cuDeviceGet`／`cuDeviceTotalMem_v2`／
  `cuDeviceGetAttribute`）⇒ ⇒ **不占一格显存**、不绑线程
  ⇒ ⇒ 出厂 CPU 档进程问一句显卡**不会动用户的显存**。
  ⚠️ **不 feature 门控** —— 「这台机器有没有 NVIDIA 卡／显存多大／算力档多少」
  是**机器的事实**，不是 build 的能力 ⇒ ⇒ 每个 build 都问得到。
  ⚠️ **算力档取所有卡里最低**（与旧 `parse_nvidia_smi_compute_cap` 语义**逐字一致**：
  混插不同代卡时**偏保守**，不放行跑不了的卡）。

- `src/nvml_probe.rs` —— **`nvml-wrapper` 0.13** 运行时动态加载
  （`libloading` 加载 `nvml.dll`／`libnvidia-ml.so`）⇒ ⇒ **不需要 `nvml.lib`／CUDA toolkit**
  ⇒ ⇒ 出厂 CPU 档编得过。
  ⚠️ 它只补**一格**：**可用**显存。`cudarc` 的 `cuDeviceTotalMem` 给的是**总量**；
  而「此刻还剩多少」若走 `cuMemGetInfo` 需要一个 CUDA 上下文 ⇒ ⇒ 建上下文会**占掉一格显存**
  ⇒ ⇒ 反而**污染**这个读数 ⇒ ⇒ 那一格走 NVML（不建上下文）。

### ③ 下游依赖同步订正

- `src/runtime_artifacts/device.rs`：`probe_vram()` 改 cuda_probe（总量）＋ nvml_probe（可用量）；
  `source` 由 `"nvidia-smi"` 改 `"cuda-driver"`；删该文件内的 `nvidia_smi_candidates`／
  `parse_nvidia_smi_vram`／`parse_mib`。
- `src/accel_devices.rs:426`：`crate::accel::nvidia_smi_gpu_count()`
  → `crate::cuda_probe::device_count().unwrap_or(0)`；用户可见文案同步订正。
- `src/imagegen/registry.rs`／`src/music/registry.rs`：`device_total_bytes`
  改 `crate::cuda_probe::total_mem_bytes()`（×9/10 口径不变）。
- `VramSource::NvidiaSmi` 变体**删除**（全仓仅 neuron 内部使用，已核 shadow／encephalon／synapse 无引用）。

### ④ 依赖特征：为什么是 `fallback-dynamic-loading`

`cudarc` 的 build.rs **明令** `dynamic-loading` 与 `dynamic-linking` **不可同时开**；
而 candle 的工作区给 cudarc 开的是 `dynamic-linking`（链接 cuda.lib）
⇒ ⇒ 若这里再开 `dynamic-loading`，`--features cuda` 那档会**构建期 panic**。
⇒ ⇒ 这里开 **`fallback-dynamic-loading`**：与 `dynamic-linking` **不冲突**，
且单独使用时 build.rs 会把 cfg 切成动态加载（运行时找 nvcuda.dll）
⇒ ⇒ 出厂 CPU 档**不需要 CUDA toolkit／nvcc**。

## ② 读数（分档，不许用低档冒充高档）

### ① 编译级（**覆盖真正被改的 crate**）—— EXIT=0

```
cd neuron/.worktrees/feat-cudarc-accel-20261225
CARGO_HOME=C:\ct\cargohome CARGO_TARGET_DIR=C:\ct\neuron-check \
  cargo check --lib --tests --message-format short
# ⇒ END=13:33:35 EXIT=0   （Finished dev profile in 36.29 s）
# ⇒ 零 error；warnings 60 条（lib 33 ＋ lib test 60，24 条重复）**全是存量**（未用 import 等）
```

⚠️ **第一遍读数是 EXIT=101**，抓到两个**真实**错误（都是本刀引入的）：

| 错误 | 原文 | 处置 |
|---|---|---|
| `src/cuda_probe.rs:94` | `error[E0277]: the `?` operator can only be used on `Option`s, not `Result`s, in a function that returns `Option`` | `.ok_or(())?` → `.min()?`（`.min()` 本身已返回 `Option`） |
| `src/accel_tier_tests.rs:809` | `error: expected item after doc comment: this doc comment doesn't document anything` | 删测试时留下的**悬空 doc comment**（判据㉗）⇒ ⇒ 补一条退役说明 |

⚠️ **这正是「必须编译真正被改的 crate」的证据** —— 拿别的 crate 的绿当替身
⇒ ⇒ 这两条错会**一直藏着**。

### ② 真机级（RTX 3090，驱动 32.0.16.2147）

**库路**（直挂工作树里**改后的真实源码** `src/cuda_probe.rs`／`src/nvml_probe.rs`，
`#[path]` 挂载，**不复制不���写**）：

| 读数 | 值 |
|---|---|
| **子进程数（内核记账）** | **0** |
| 设备数 | **1** |
| 显存总量 | 25769279488 B ＝ **24575.5 MiB**（显示取整 **24575 MiB**） |
| 算力档 | **8.6** |
| 逐卡算力档 | `[(0, (8, 6))` |
| 可用显存（NVML） | 21922074624 B ＝ 20906 MiB |

**原命令路**（**同一把尺子**、同一进程内跑旧实现的三条查询 ⇒ A/B 对照）：

| 读数 | 值 |
|---|---|
| **子进程数（内核记账）** | **3**（三条 nvidia-smi 查询） |
| 设备数 | `"0"`（一行 ⇒ 一张卡） |
| 显存 | `"0, 24576"` |
| 算力档 | `"0, 8.6"` |

⚠️ **子进程计数用的是内核级 Job Object**（`JOBOBJECT_BASIC_ACCOUNTING_INFORMATION.TotalProcesses`）
—— **累计**分配给 job 的进程数（**含已退出的**）⇒ ⇒ 「0 个」是**内核记账的 0**，不是「没抓到」。

⚠️ **负控**（故意起一个 `cmd` 子进程）⇒ ⇒ 内核记账读到 **2**（cmd ＋ 它的 conhost）
⇒ ⇒ **证明这把尺子确实能抓到子进程** ⇒ ⇒ 库路那档的 0 是**真读数**。

#### 显存 MiB 逐字对照：24576 vs 24575

| 读数路 | 原始输出 | MiB |
|---|---|---|
| 原命令路（`nvidia-smi`） | `0, 24576` | **24576** |
| 库路（CUDA driver） | 25769279488 B | **24575.5**（显示取整 **24575**） |

⇒ ⇒ 差 **0.5 MiB** ＝ **`nvidia-smi` 的取整差**，**不是能力差**
⇒ ⇒ driver 报的是 driver 看到的**总量**；`nvidia-smi` 报的是标称容量**取整**。
⇒ ⇒ 口径变更已写进文档与用户可见文案。

### ③ 判据级（单元测试）—— EXIT=0

```
cd neuron/.worktrees/feat-cudarc-accel-20261225
CARGO_HOME=C:\\ct\\cargohome CARGO_TARGET_DIR=C:\\ct\\neuron-check \
  cargo test --lib -- accel --test-threads=1
# ⇒ running 118 tests
# ⇒ test result: ok. 117 passed; 0 failed; 1 ignored; 0 measured; 1307 filtered out; finished in 0.46s
# ⇒ END=13:42:06 EXIT=0
```

⚠️ **本刀新增的三条判据逐条实跑通过**（不是「被过滤掉」）：

| 判据 | 读数 |
|---|---|
| `accel::tests::no_nvidia_smi_spawn_point_in_src` | **ok** |
| `accel::tests::cuda_probe_readings_are_consistent` | **ok** |
| `accel::tests::per_gpu_compute_capability_comes_from_the_driver` | **ok** |

### ④ 源码级闸级 —— EXIT=0

`scripts/check-neuron-cuda-probe.mjs`：**10 条判据**，真实跑 **判据 10/10，EXIT=0**；
**自检 11/11，EXIT=0**（含 10 条变异探针：塞回 `nvidia-smi`／`nvidia_smi`／`--query-gpu`／
删 cuda_probe／不挂 lib.rs／少一处 driver API／删 nvml_probe／调用点不走 cuda_probe／
去掉运行时加载特征／悄悄新增外部命令 ⇒ ⇒ **十条全部判红**）。

**进 CI**：**是** —— 独立成 `.github/workflows/neuron-cuda-probe.yml`
（**不改共享 `rust.yml`**）；走 `node scripts/run-gate-once.mjs --strict scripts/check-neuron-cuda-probe.mjs`
＋ `node scripts/check-neuron-cuda-probe.mjs --self-test`；判据**单仓可判**（只读本仓 `src/**` ＋ `Cargo.toml`）
⇒ ⇒ 不需要兄弟仓检出。

⚠️ **外部命令白名单**（6 条，每条带理由）：`system_profiler`（macOS Metal，**另案**）、
`pnputil`（Windows NPU 枚举，**另案**）、`cmd`（build 号）、`powershell`（WinML 包位置）、
`tar`（解归档）、`python`（tokenizer）⇒ ⇒ **新增命令一律判红**。

## ③ 仍然欠着的（逐项如实）

| 项 | 状态 | 缺什么 |
|---|---|---|
| **Linux 侧编译判定** | **未测到** | 本机仅 Windows ⇒ ⇒ 需 Linux runner 上 `cargo check`；`libnvidia-ml.so` 动态加载路径未在 Linux 实测 |
| **macOS 侧编译判定** | **未测到** | `cudarc` 0.19 **无 macOS 支持**；`nvml-wrapper` 同理 ⇒ ⇒ macOS 那条腿是 **Metal**（`system_profiler`），**另案** |
| **装机级（肉眼确认黑窗消失）** | **未测到** | 缺「合线 ＋ 重出整包 ＋ 装机 ＋ 再抓一遍窗口」 |
| **CI 级（远端 Actions）** | **未测到** | 本刀**未推远端**；且 `C:\ct\br\neuron`（桌面出包实际用的那份克隆）**尚未同步本改动** ⇒ ⇒ 下一版包要带乙案，**必须先合 neuron master 再把那份克隆切过去** |
| **逐卡算力档序号口径** | **已变更（有意）** | 从 `nvidia-smi` **物理序**改成 **CUDA 序**（默认 FASTEST_FIRST）⇒ ⇒ 与 DXGI 枚举序号未必一致 ⇒ ⇒ 上层只在「只有一张卡」时敢用它（`accel_devices::build_compute` 的既有规则） |

## ④ 回滚

neuron 侧（工作树分支，**未推远端**）：

```powershell
git -C C:\Projects\iBLOC\neuron worktree remove .worktrees/feat-cudarc-accel-20261225
git -C C:\Projects\iBLOC\neuron branch -d feat/cudarc-accel-20261225
```

⚠️ 零远端副作用（未 push、未合主线）⇒ ⇒ 回滚只动本地工作树。
