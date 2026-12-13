---
title: 运行时契约
---

# 运行时契约

neuron 在 HTTP 面上收着三件运行时契约。每一件都是**成文的语义 ＋ 可查的读数**：
三件都**不是门**（从不挡住请求），也**不许互相顶替**。

| 契约 | 面 | 答的是哪一句 |
|---|---|---|
| 驻留 | `/v1/runtime/*` | 权重什么时候放掉？第二次请求命中复用了没有？ |
| 就绪 | `/v1/readiness` | 进程活着吗？模型加载了吗？引擎自报跑在哪一档？ |
| 作业 | `/v1/jobs` | 长耗时生成的「提交 → 查状态 → 取结果 → 取消」 |

实现落在 `src/runtime_contract/`（三个模块，一件一个）与 `src/server/contract_handlers.rs`
（HTTP 接线）。

## 一、驻留：主动释放与常驻复用

### 两条路径

- **`release`** —— 推理一完，权重**立刻**放掉：显存当场回到设备，
  **不等进程退出**，也**不等**调度器的空闲回收。
  （只发生在**非流式**请求上 ⇒ ⇒ 见「释放在哪儿发生」。）
- **`resident`** —— 权重留在进程里 ⇒ ⇒ 同一模型的**二次请求不重复加载、
  不重复分配** ⇒ ⇒ 只付推理的钱。

> ⚠️ **「常驻」不是「钉死」** —— 它的语义是「**不主动释放**」⇒ ⇒ 内存预算
> 吃紧时调度器仍然可以逐出它 ⇒ ⇒ 逐出之后下一次请求会重新加载（在读数里
> 看得见：`loads` 涨、`reuse_hits` 不涨）。

### 端点

| 端点 | 请求体 | 回包 |
|---|---|---|
| `GET /v1/runtime/residency` | —— | 驻留账本（`slots[]`）＋ 一份当下的内存读数（`memory`） |
| `POST /v1/runtime/residency/policy` | `{"slot":"llm","model":"<id>","policy":"resident\|release"}` | 生效中的策略 |
| `POST /v1/runtime/release` | `{"slot":"llm","model":"<id>"}` | 释放报告：释放前后的读数 |

`POST /v1/runtime/release` 在**放不掉**时回 **409**（模型正在被用）——
那是「**现在不行**」，不是「服务端坏了」⇒ ⇒ 客户端该重试。

### 读数

每次释放都记下**放掉前**与**放掉后**两份读数：

```json
{
  "object": "release_report",
  "slot": "llm",
  "model_id": "qwen3-0.6b",
  "released_entries": 1,
  "before": { "vram_used_bytes": 3215, "vram_total_bytes": 24576, "vram_source": "cuda-driver", "rss_bytes": 2411, "measured_at_ms": 0 },
  "after":  { "vram_used_bytes": 1597, "vram_total_bytes": 24576, "vram_source": "cuda-driver", "rss_bytes": 900,  "measured_at_ms": 0 },
  "freed_vram_bytes": 1618,
  "freed_rss_bytes": 1511
}
```

两条纪律：

1. **测不到 ≠ 0** —— 每个内存字段都是可选的；`null` ＝「**没测到**」，
   **不是**「那里什么都没有」⇒ ⇒ 兜底常量永远不许冒充实测值。
2. **显存走进程内那条腿** —— 已用显存取自 CUDA driver（`cuMemGetInfo`，
   total − free，**设备级**）⇒ ⇒ **不起子进程**；没有 CUDA 构建或没有
   NVIDIA 设备时那一栏诚实地是 `null`。

每模型的账（`GET /v1/runtime/residency` → `slots[]`）记着两条路径可比的那几个数：
`loads`（冷加载次数）、`reuse_hits`（命中常驻的次数）、`releases`、
`last_load_ms`（冷的那次花了多久）、`last_reuse_request_ms`（热的那次花了多久）。

### 释放在哪儿发生

- **显式**：`POST /v1/runtime/release` 当场释放。
- **按策略**：策略是 `release` 的模型在请求结束后**立刻**放掉 ⇒ ⇒
  请求路径先记下这一次的冷/热命中，再释放 ⇒ ⇒ **下一次**请求又付一次冷启动的钱。

今天只有 `llm` 那一槽有主动释放这条路；别的槽会回一句「没有这条路」的错误，
**而不是**假装释放了什么。

⚠️ **账记在哪儿** —— 冷/热命中与「策略＝`release` ⇒ 立刻放掉」**只发生在非流式
LLM 分支**（`src/server/dispatch.rs:196-228`）。**流式**请求（`stream: true`）
的 lease 挂在响应体上、在记账块之前就返回了（`src/server/dispatch.rs:153-177`）
⇒ ⇒ 流式请求**不进账本**，也**不触发**按策略释放 ⇒ ⇒ 账本反映的是
**非流式**流量。

## 二、就绪探针分层

`/health` 只答一句话：**进程活着吗**。它**不是**就绪闸 ⇒ ⇒ 任何就绪判据
**都不许**拿它顶替 —— 模型是首次请求时才加载的 ⇒ ⇒ `/health` healthy
与「冷加载完成」之间可以隔好几分钟。

`GET /v1/readiness` 把它拆成三层，每层**独立可查**，粒度到**模型槽**：

| 层 | 名字 | 问的是 | 答不出来时 |
|---|---|---|---|
| L0 | `process` | 进程活着吗（pid／启动时刻／已运行多久） | 不会（进程自己就是证据） |
| L1 | `model_loaded` | 某个槽的权重此刻在不在内存里 | `unknown`（**不是** `not_loaded`） |
| L2 | `engine_effective` | 引擎自报跑在哪一档 | `unknown`（**不是**「不可用」） |

可以用 `?layer=model_loaded` 或 `?slot=llm` 收窄答案。

### 降级路径

每一层都写明「答不出来时退到哪一层」（`degraded_to`）：

- L1 `unknown` 或 `degraded` ⇒ ⇒ 退到 **`process`**（至少进程还活着）。
- L2 `unknown` 或 `degraded` ⇒ ⇒ 退到 **`model_loaded`**。

降级路径是**读数上的指引**，**不是**一个门：探针答不出来，不许因此挡住任何请求。

### 未知 ≠ 不可用

这一层最要紧的一条纪律：报不出驻留的槽，报成 `unknown`，**不报** `not_loaded`；
引擎没自报生效档，报成 `unknown`，**不报**「不可用」⇒ ⇒ 客户端必须把 `unknown`
读成「**还不知道**」（重试／继续等）。

今天只有 `llm` 那一槽有驻留读数面（调度器的 resident 集 ＋ LLM 权重缓存）；
别的槽回 `unknown` 并附一句「为什么报不出」。

## 三、作业：异步契约

长耗时生成（图像／音乐／语音）都有**同步** counterparts，**一个字都没改**。
异步契约是**加在**同一批处理器**之上**的一面 ⇒ ⇒ 两面不会走偏。

| 步骤 | 端点 | 回包 |
|---|---|---|
| 提交 | `POST /v1/jobs` | **202** ＋ 作业 id（`created: true`） |
| 查状态 | `GET /v1/jobs/{id}` | 作业记录（状态／时间戳／结果／错误） |
| 取结果 | `GET /v1/jobs/{id}/result` | 结果 —— **没做完 ⇒ 409** |
| 取消 | `DELETE /v1/jobs/{id}` | 取消掉 —— **已终态 ⇒ 409** |
| 列表 | `GET /v1/jobs` | 全部作业（按提交时刻排序） |

提交体：

```json
{ "kind": "image", "request": { "model": "moss-image", "prompt": "..." },
  "idempotency_key": "client-key-1", "timeout_ms": 600000 }
```

`request` 与**同步端点的请求体同形** ⇒ ⇒ 客户端不用学第二套词表。

### 状态机

```
queued ──▶ running ──▶ succeeded
   │          ├──────▶ failed
   │          ├──────▶ cancelled
   └──────────┴──────▶ timed_out
```

- **终态不可回退**：跑完的作业再取消 ⇒ ⇒ **409**，记录**一个字都不改**。
- `cancelled` **不是错误** ⇒ ⇒ 不带错误载荷。
- `timed_out` 与 `failed` 是**两种不同的终态**：超时多半可重试，参数错多半
  不可重试 ⇒ ⇒ 区别在**状态名**里，不在说明文字里。
- `GET /v1/jobs/{id}/result` 在作业**还没成功**时回 **409**，**不是**空 200。
  409 有**两个形状**（`job_not_ready` / `job_failed`）⇒ ⇒ 见下面的「错误语义」。

### 错误语义

失败的作业带 `code`／`message`／`retryable`：

```json
{ "code": "http_404", "message": "{\"error\":{\"type\":\"model_not_found\"...}}",
  "retryable": false }
```

服务端自己说的话**原样带出去** ⇒ ⇒ 客户端看得见「为什么失败」，而不只是一句 failed。

`GET /v1/jobs/{id}/result` 的 409 有**两个形状**，含义不同
（`src/server/contract_handlers.rs:378-408`）：

| 形状 | 什么时候 | 正文 |
|---|---|---|
| `job_failed` | 作业落到 `failed` 终态 | `{"error":{"type":"job_failed","message":…,"job_error":{code,message,retryable}}}` |
| `job_not_ready` | 作业处在**别的**状态（`queued` / `running` / `cancelled` / `timed_out`） | `{"error":{"type":"job_not_ready","message":"job '<id>' is <state>"}}` |

`job_failed` 带的是服务端自己说的话，`job_not_ready` 带的是当前状态 ⇒ ⇒
只认 `job_not_ready` 的客户端会**漏掉**失败那一种。

### 幂等

幂等键的**作用域是作业种类**：同种类 ＋ 同键重复提交 ⇒ ⇒ 回**同一个**作业
（`created: false`）且**不重跑** ⇒ ⇒ 客户端重试**不会**让显卡跑两遍。

### 超时

`timeout_ms` **从提交起**算。超了 ⇒ ⇒ 落 `timed_out`，正在跑的任务被打断；
查状态时还会**惰性判一次** ⇒ ⇒ 一个压根没开跑的作业不会永远停在 `queued`。

### 范围

作业表是**进程级**的：它记的是**这个进程里在跑的作业**⇒ ⇒ **不是**跨重启的
持久队列（跨重启那件事归模型下载任务表 `src/models/jobs_store.rs`）。
