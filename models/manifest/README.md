# `models/manifest/` —— 权重库清单

清单是**进 git** 的（权重本体不进 git）⇒ ⇒ 清单必须能回答：这份权重**是什么**、
**多大**、**是不是那一份**、**从哪来**、**什么许可**。

## 两个文件

| 文件 | 谁写 | 内容 |
|---|---|---|
| `sources.json` | **手写** | 一件权重一行：来源仓／提交／仓内文件名／URL／许可／留证方式 |
| `models.json` | **脚本生成** | 盘上实测 ＋ `sources.json` 合成：字节数／sha256／实测档位／文件清单 |

生成：

```powershell
node scripts/gen-model-manifest.mjs            # 默认：扫主检出的 models/，写到本仓 models/manifest/models.json
node scripts/gen-model-manifest.mjs --root D:\models --out D:\models\manifest\models.json
```

**退出码 2 ＝ 判据没过**（目录名说的档位与权重实测对不上，或某件权重在 `sources.json` 里
没有来源条目）。清单照写，但那一刀没过。

## `models.json` 的字段

```jsonc
{
  "schema": "neuron.model-store/1",
  "generated_at": "…",            // 生成时刻（清单是一次快照，不是实时视图）
  "root": "models/",
  "layout": { "axes": ["type", "model", "tier"], … },
  "totals": { "artifacts": 18, "weight_bytes": …, "files": … },
  "artifacts": [
    {
      "path": "llamacpp/qwen3-0.6b/q8_0",   // 相对 models/ 的档位目录
      "id": "qwen3-0.6b/q8_0",              // 运行时 id ＝ 模型路径/量化档
      "layout": "type/model/tier",           // type/model/tier ｜ type/model ｜ legacy-flat
      "type": "llamacpp",
      "model": "qwen3-0.6b",
      "tier": "q8_0",
      "format": "gguf",
      "quantization": {
        "scheme": "q8_0",                   // 实测档位（GGUF 看张量直方图；safetensors 看 dtype；ONNX 看量化算子；MNN 看 quant_bit）
        "detected": [ { "file": "…", "scheme": "q8_0", "format": "gguf", "meta": {…} } ]
      },
      "bytes": 639446688,                    // 权重字节合计
      "source": {                            // 来自 sources.json（手写）
        "repo": "unsloth/Qwen3-0.6B-GGUF",
        "file": "Qwen3-0.6B-Q8_0.gguf",
        "commit": "23749fef…",
        "url": "https://huggingface.co/…",
        "license": "apache-2.0",
        "base_model": "Qwen/Qwen3-0.6B",
        "evidence": "hf-cache-lfs-sha256"   // 留证方式（见 sources.json 的词表）
      },
      "notes": "…",
      "files": [
        { "path": "…", "role": "weight", "bytes": 639446688, "sha256": "9465e63a…" }
      ]
    }
  ]
}
```

## `role` 的取值

| role | 判定 |
|---|---|
| `weight` | 权重件（`.gguf`／`.safetensors`／`.onnx`／`.mnn`／`.weight`／`.bin`／`.pt`／`.pth`／`.mpk`…） |
| `projector` | `mmproj-*`（多模态投影器；必须与它的主权重同址） |
| `license` | `LICENSE`／`COPYING`… |
| `tokenizer` | `tokens.txt`／`tokenizer*.json`／`vocab.json`／`merges.txt`／`*.mtok`… |
| `config` | `*.json`（配置）／`params`／`template` |
| `other` | 其余（`README.md` 等） |

## 校验

清单里的 sha256 是**实测**的 ⇒ ⇒ 可以当校验和用：

```powershell
# 单件核对
(Get-FileHash 'C:\Projects\iBLOC\neuron\models\llamacpp\qwen3-0.6b\q8_0\Qwen3-0.6B-Q8_0.gguf' -Algorithm SHA256).Hash.ToLower()
```

跑一遍生成器 ＝ 把整棵树的 sha256 重算一遍 ⇒ ⇒ 清单与盘面不一致时，生成器会先在
「档位对不上」那一栏报错（档位读的是权重自身元数据 —— GGUF 读**张量直方图**，与 sha256 无关），
sha256 的不一致要靠上面的命令逐件比。
