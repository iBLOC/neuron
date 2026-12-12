# ACE-Step candle 可行性探针

> **这是什么**：回答「neuron 现有 candle 后端能不能把 ACE-Step v1 3.5B 端到端跑起来」
> 的**可行性探针**，不是产品代码。
> **现状**：只跑通到 **UMT5 文本塔**（已与官方 PyTorch 参照对账）；**DiT／DCAE 解码器／声码器三腿一行未移植**
> ⇒ ⇒ **「candle 能跑出 ACE-Step 音频」今天还没有证据**。
>
> 完整结论（读数／缺口／人日／go-no-go）见
> `docs/superpowers/architecture/2026-12-11-acestep-candle-feasibility.md`。

## 依赖纪律

**零新增第三方 crate**：本 crate 的 `Cargo.lock` 是 neuron 仓 `Cargo.lock` 的**真子集**
（147 crates ⊂ 1051 crates，唯一多出来的是本探针自己）。

## 跑法

```powershell
cd tools\acestep-candle-probe
$env:CARGO_TARGET_DIR = C:\t\acestep-probe\target   # 独立 target，不塞主检出
cargo run --release --offline -- \
  --weights "C:/Projects/iBLOC/neuron/models/music/ACE-Music/ACE-Step-v1-3.5B/hf-bf16+f32" \
  --ref     "C:/t/acestep-probe/ref/umt5_f32" \
  --out     "C:/t/acestep-probe/probe_report.json"
```

- `--weights` —— 权重档位目录（四个组件的 safetensors 在同一目录）。
- `--ref` —— 官方 PyTorch 参照导出的中间量目录（Stage 2 对账用；没有它就只跑 Stage 1/1b）。
- `--out` —— 机读读数输出（JSON）。

## 三段

| 段 | 文件 | 干什么 |
|---|---|---|
| **Stage 1** | `src/inventory.rs` | 四个组件的权重清单 ＋ **算子映射**（现成 candle 算子／需适配／**要手写**），判定依据是**权重自己的名字与形状**；同时量读入耗时与 RSS |
| **Stage 1b** | `src/main.rs` | dtype 运算面（本机：candle CPU 在 **BF16** 上 matmul **成功**）——⚠️ 只验了 matmul |
| **Stage 2** | `src/umt5.rs` | UMT5-base 文本塔的**手写移植**（约 200 行）＋ 与官方 PyTorch 参照**逐点对账**（嵌入／RMSNorm／注意力／前馈／最终输出） |

## 已知边界

- candle 侧**没有产出过音频**；有证据的是「官方 PyTorch 参照在本机 CPU 上跑出了 10 秒音频」。
- `--ref` 那份金标由**参照脚本**（PyTorch 侧）导出，不在本仓。
- 进程内存读数走 Windows `psapi` FFI（**不引任何新 crate**）；非 Windows 平台该读数缺项。
