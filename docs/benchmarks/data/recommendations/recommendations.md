<!-- 本文件由 shadow/scripts/gen-neuron-recommendation.mjs **生成** ⇒ ⇒ 数字不许手改 -->

> 产出时间：2026-12-19T19:40:23.495Z　来源表：`benchmark/suites/neuron-unified-table.json`（schema `shadow.neuron-android-data/2`，表级 run `unified-20261208`）

| platform | channel | 模型族 | 推荐引擎 | 加速档 | 量化 | tok/s (p50) | TTFT (ms) | 峰值常驻 (MiB) | 候选数 |
|---|---|---|---|---|---|---:|---:|---:|---:|
| android | mobile-android | minicpm5-2b | llamacpp | device=cpu | q8_0 | 8.94 | 5622 | 2708.6 | 2 |
| android | mobile-android | qwen2.5-0.5b | llamacpp | device=cpu | q4_k_m | 28.18 | 1236 | 569.5 | 4 |
| android | mobile-android | qwen2.5-1.5b | mnn | mnn-device=cpu | int4 | 37.34 | 418 | 1081.0 | 5 |
| android | mobile-android | qwen3-0.6b | llamacpp | device=cpu | q8_0 | 26 | 1739 | 910.8 | 3 |
| android | mobile-android | qwen3.5-4b | llamacpp | device=cpu | q8_0 | 5.37 | 9341 | 4508.6 | 1 |
| windows | desktop-gpu | microsoft/Mage-VL | candle | device=cuda | — | 23.83 | 2563 | 4430.3 | 1 |

### android:mobile-android:minicpm5-2b

**推荐**：`llamacpp` ＋ `device=cpu`（权重件 `q8_0-8158619571e8-2679712704`，q8_0，未标 dtype，2679712704 B）。

| 引擎 | 加速档 | 可用性 | tok/s (p50) | TTFT (ms) | 峰值常驻 (MiB) | 正确性 | 读数出处 |
|---|---|---|---:|---:|---:|---|---|
| `llamacpp` ✅ | `device=cpu` | available | 8.94 | 5622 | 2708.6 | pass | 20261207-rust-rerun-v6 |
| `llamacpp` | `device=cpu` | available | 4.49 | 11543 | 4956.4 | pass | 20261207-rust-rerun-v6 |

- **为什么是它**：**实测**中位数：tok/s 8.94、TTFT 5622 ms、峰值常驻 2708.6 MiB；候选数 2（按 tok/s 中位数排序），每格重复 3 次取中位数；⚠️ **候选之间的量化档／dtype 不同** ⇒ ⇒ 这是「端到端方案」的对比，**不是**纯引擎对比 ⇒ ⇒ 结论只能读成「这几套方案里哪套快」；未测到：热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone；功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）
- **版本戳**：neuron 0.1.0（commit `257c313a782a`）、平台 android/aarch64、bench run `20261207-rust-rerun-v6`
- **引擎版本**：candle → candle-core 0.10.2 + candle-nn 0.11.0 + candle-transformers 0.11.0；llamacpp → llama-cpp-2 0.1.162；mistralrs → mistralrs 0.9.5 + mistralrs-core 0.9.5；litert → litert-lm 0.1.0；mnn → mnn-rs 0.1.7；ort → ort 2.0.0-rc.13；tract → tract-onnx 0.21.10；sherpa → sherpa-onnx-sys 1.13.8
- 这一档的结论只覆盖 **android / mobile-android** ⇒ ⇒ 别的平台不共用这一条
- 落选的候选也带读数 ⇒ ⇒ 客户端能自己复核为什么是它赢
- ⚠️ 产出时**没有记录构建指纹**（那一轮 bench 没记）⇒ ⇒ neuron 侧只能判「是否已过期＝判不了」⇒ ⇒ 需重测确认

### android:mobile-android:qwen2.5-0.5b

**推荐**：`llamacpp` ＋ `device=cpu`（权重件 `q4_k_m-4ebf6ebd5837-491400032`，q4_k_m，未标 dtype，491400032 B）。

| 引擎 | 加速档 | 可用性 | tok/s (p50) | TTFT (ms) | 峰值常驻 (MiB) | 正确性 | 读数出处 |
|---|---|---|---:|---:|---:|---|---|
| `llamacpp` ✅ | `device=cpu` | available | 28.18 | 1236 | 569.5 | pass | 20261207-rust-rerun-v6 |
| `llamacpp` | `device=cpu` | available | 26.71 | 1325 | 744.8 | pass | 20261207-rust-rerun-v6 |
| `llamacpp` | `device=cpu` | available | 26.08 | 1354 | 510.3 | mismatch | 20261207-rust-rerun-v6 |
| `candle` | `device=cpu` | available | 5.84 | 1038 | 2854.6 | pass | 20261207-rust-rerun-v6 |

- **为什么是它**：**实测**中位数：tok/s 28.18、TTFT 1236 ms、峰值常驻 569.5 MiB；候选数 4（按 tok/s 中位数排序），每格重复 3 次取中位数；⚠️ **候选之间的量化档／dtype 不同** ⇒ ⇒ 这是「端到端方案」的对比，**不是**纯引擎对比 ⇒ ⇒ 结论只能读成「这几套方案里哪套快」；未测到：热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone；功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）
- **版本戳**：neuron 0.1.0（commit `257c313a782a`）、平台 android/aarch64、bench run `20261207-rust-rerun-v6`
- **引擎版本**：candle → candle-core 0.10.2 + candle-nn 0.11.0 + candle-transformers 0.11.0；llamacpp → llama-cpp-2 0.1.162；mistralrs → mistralrs 0.9.5 + mistralrs-core 0.9.5；litert → litert-lm 0.1.0；mnn → mnn-rs 0.1.7；ort → ort 2.0.0-rc.13；tract → tract-onnx 0.21.10；sherpa → sherpa-onnx-sys 1.13.8
- 这一档的结论只覆盖 **android / mobile-android** ⇒ ⇒ 别的平台不共用这一条
- 落选的候选也带读数 ⇒ ⇒ 客户端能自己复核为什么是它赢
- ⚠️ 产出时**没有记录构建指纹**（那一轮 bench 没记）⇒ ⇒ neuron 侧只能判「是否已过期＝判不了」⇒ ⇒ 需重测确认

### android:mobile-android:qwen2.5-1.5b

**推荐**：`mnn` ＋ `mnn-device=cpu`（权重件 `int4-46adba0ea280-829299098`，int4，fp16，829299098 B）。

| 引擎 | 加速档 | 可用性 | tok/s (p50) | TTFT (ms) | 峰值常驻 (MiB) | 正确性 | 读数出处 |
|---|---|---|---:|---:|---:|---|---|
| `mnn` ✅ | `mnn-device=cpu` | available | 37.34 | 418 | 1081.0 | pass | 20261208-mnn-rerun-v8 |
| `mnn` | `mnn-device=npu` | partial | 35.46 | 329 | 1080.7 | pass | 20261208-mnn-rerun-v8 |
| `mnn` | `mnn-device=vulkan` | partial | 33.77 | 334 | 1081.0 | pass | 20261208-mnn-rerun-v8 |
| `llamacpp` | `device=cpu` | available | 12.61 | 3747 | 1199.9 | pass | 20261207-rust-rerun-v6 |
| `mnn` | `mnn-device=opencl` | partial | 8.87 | 1783 | 1081.0 | pass | 20261208-mnn-rerun-v8 |

- **为什么是它**：**实测**中位数：tok/s 37.34、TTFT 418 ms、峰值常驻 1081.0 MiB；候选数 5（按 tok/s 中位数排序），每格重复 3 次取中位数；⚠️ **候选之间的量化档／dtype 不同** ⇒ ⇒ 这是「端到端方案」的对比，**不是**纯引擎对比 ⇒ ⇒ 结论只能读成「这几套方案里哪套快」；未测到：热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone；功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）
- **版本戳**：neuron 0.1.0（commit `5712b1665c69`）、平台 android/aarch64、bench run `20261208-mnn-rerun-v8`
- **引擎版本**：candle → candle-core 0.10.2 + candle-nn 0.11.0 + candle-transformers 0.11.0；llamacpp → llama-cpp-2 0.1.162；mistralrs → mistralrs 0.9.5 + mistralrs-core 0.9.5；litert → litert-lm 0.1.0；mnn → mnn-rs 0.1.7；ort → ort 2.0.0-rc.13；tract → tract-onnx 0.21.10；sherpa → sherpa-onnx-sys 1.13.8
- 这一档的结论只覆盖 **android / mobile-android** ⇒ ⇒ 别的平台不共用这一条
- 落选的候选也带读数 ⇒ ⇒ 客户端能自己复核为什么是它赢
- ⚠️ 产出时**没有记录构建指纹**（那一轮 bench 没记）⇒ ⇒ neuron 侧只能判「是否已过期＝判不了」⇒ ⇒ 需重测确认
- ⚠️ 本档的候选来自**不同轮 run**（20261207-rust-rerun-v6）⇒ ⇒ 各候选的引擎版本戳**逐候选**记在 candidates 里

### android:mobile-android:qwen3-0.6b

**推荐**：`llamacpp` ＋ `device=cpu`（权重件 `q8_0-83b9128978cc-639446688`，q8_0，未标 dtype，639446688 B）。

| 引擎 | 加速档 | 可用性 | tok/s (p50) | TTFT (ms) | 峰值常驻 (MiB) | 正确性 | 读数出处 |
|---|---|---|---:|---:|---:|---|---|
| `llamacpp` ✅ | `device=cpu` | available | 26 | 1739 | 910.8 | mismatch | 20261207-rust-rerun-v6 |
| `llamacpp` | `device=cpu` | available | 4.5 | 11840 | 1444.3 | mismatch | 20261207-rust-rerun-v6 |
| `candle` | `device=cpu` | available | 4.21 | 1430 | 3447.6 | mismatch | 20261207-rust-rerun-v6 |

- **为什么是它**：**实测**中位数：tok/s 26、TTFT 1739 ms、峰值常驻 910.8 MiB；候选数 3（按 tok/s 中位数排序），每格重复 3 次取中位数；⚠️ **候选之间的量化档／dtype 不同** ⇒ ⇒ 这是「端到端方案」的对比，**不是**纯引擎对比 ⇒ ⇒ 结论只能读成「这几套方案里哪套快」；未测到：热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone；功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）
- **版本戳**：neuron 0.1.0（commit `257c313a782a`）、平台 android/aarch64、bench run `20261207-rust-rerun-v6`
- **引擎版本**：candle → candle-core 0.10.2 + candle-nn 0.11.0 + candle-transformers 0.11.0；llamacpp → llama-cpp-2 0.1.162；mistralrs → mistralrs 0.9.5 + mistralrs-core 0.9.5；litert → litert-lm 0.1.0；mnn → mnn-rs 0.1.7；ort → ort 2.0.0-rc.13；tract → tract-onnx 0.21.10；sherpa → sherpa-onnx-sys 1.13.8
- 这一档的结论只覆盖 **android / mobile-android** ⇒ ⇒ 别的平台不共用这一条
- 落选的候选也带读数 ⇒ ⇒ 客户端能自己复核为什么是它赢
- ⚠️ 产出时**没有记录构建指纹**（那一轮 bench 没记）⇒ ⇒ neuron 侧只能判「是否已过期＝判不了」⇒ ⇒ 需重测确认

### android:mobile-android:qwen3.5-4b

**推荐**：`llamacpp` ＋ `device=cpu`（权重件 `q8_0-a182a41c57a2-4482403488`，q8_0，未标 dtype，4482403488 B）。

| 引擎 | 加速档 | 可用性 | tok/s (p50) | TTFT (ms) | 峰值常驻 (MiB) | 正确性 | 读数出处 |
|---|---|---|---:|---:|---:|---|---|
| `llamacpp` ✅ | `device=cpu` | available | 5.37 | 9341 | 4508.6 | mismatch | 20261207-rust-rerun-v6 |

- **为什么是它**：**实测**中位数：tok/s 5.37、TTFT 9341 ms、峰值常驻 4508.6 MiB；候选数 1（按 tok/s 中位数排序），每格重复 3 次取中位数；⚠️ 这一族目前**只有 1 个可用的候选** ⇒ ⇒ 这是「本族现在只有这一套可跑方案」，**不是**「它比别的快」；未测到：热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone；功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）
- **版本戳**：neuron 0.1.0（commit `257c313a782a`）、平台 android/aarch64、bench run `20261207-rust-rerun-v6`
- **引擎版本**：candle → candle-core 0.10.2 + candle-nn 0.11.0 + candle-transformers 0.11.0；llamacpp → llama-cpp-2 0.1.162；mistralrs → mistralrs 0.9.5 + mistralrs-core 0.9.5；litert → litert-lm 0.1.0；mnn → mnn-rs 0.1.7；ort → ort 2.0.0-rc.13；tract → tract-onnx 0.21.10；sherpa → sherpa-onnx-sys 1.13.8
- 这一档的结论只覆盖 **android / mobile-android** ⇒ ⇒ 别的平台不共用这一条
- 落选的候选也带读数 ⇒ ⇒ 客户端能自己复核为什么是它赢
- ⚠️ 产出时**没有记录构建指纹**（那一轮 bench 没记）⇒ ⇒ neuron 侧只能判「是否已过期＝判不了」⇒ ⇒ 需重测确认

### windows:desktop-gpu:microsoft/Mage-VL

**推荐**：`candle` ＋ `device=cuda`（权重件 `microsoft/Mage-VL`，未标量化，未标 dtype，0 B）。

| 引擎 | 加速档 | 可用性 | tok/s (p50) | TTFT (ms) | 峰值常驻 (MiB) | 正确性 | 读数出处 |
|---|---|---|---:|---:|---:|---|---|
| `candle` ✅ | `device=cuda` | available | 23.83 | 2563 | 4430.3 | pass | mage-vl-gpu |

- **为什么是它**：**实测**中位数：tok/s 23.83、TTFT 2563 ms、峰值常驻 4430.3 MiB；候选数 1（按 tok/s 中位数排序），每格重复 3 次取中位数；⚠️ 这一族目前**只有 1 个可用的候选** ⇒ ⇒ 这是「本族现在只有这一套可跑方案」，**不是**「它比别的快」
- **版本戳**：neuron 0.1.0（commit `68c8c8c46bac`）、平台 windows/x86_64、bench run `mage-vl-gpu`
- **引擎版本**：candle → candle-core 0.10.2 + candle-nn 0.11.0 + candle-transformers 0.11.0；llamacpp → llama-cpp-2 0.1.162；mistralrs → mistralrs 0.9.5 + mistralrs-core 0.9.5；litert → litert-lm 0.1.0；mnn → mnn-rs 0.1.7；ort → ort 2.0.0-rc.13；tract → tract-onnx 0.21.10；sherpa → sherpa-onnx-sys 1.13.8
- 这一档的结论只覆盖 **windows / desktop-gpu** ⇒ ⇒ 别的平台不共用这一条
- 落选的候选也带读数 ⇒ ⇒ 客户端能自己复核为什么是它赢
- ⚠️ 产出时**没有记录构建指纹**（那一轮 bench 没记）⇒ ⇒ neuron 侧只能判「是否已过期＝判不了」⇒ ⇒ 需重测确认
