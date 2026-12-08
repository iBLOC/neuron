---
title: neuron —— 神经网络推理运行时
description: Apache-2.0 Rust 推理运行时——LLM / TTS / ASR / VAD / Rerank / Embedding / Vision / OCR,OpenAI 与 Anthropic 线格式兼容,进程内嵌入你的 Rust 宿主。
layout: home

hero:
  name: neuron
  text: 神经网络推理运行时
  tagline: OpenAI 与 Anthropic 线格式兼容的端侧 HTTP 推理——对话与视觉大模型、语音合成、语音转写、语音活动检测、重排、向量、检测、OCR 与时序预测,直接嵌入你自己的 Rust 宿主进程。
  actions:
    - theme: brand
      text: 快速开始
      link: /zh/guide/quick-start
    - theme: alt
      text: 能力面矩阵
      link: /zh/concepts/capabilities
    - theme: alt
      text: 真机基准
      link: /zh/benchmarks/android
    - theme: alt
      text: GitHub
      link: https://github.com/iBLOC/neuron

features:
  - title: 🤖 一个运行时,多张能力面
    details: |
      对话与视觉大模型、语音合成、语音转写、语音活动检测、重排、向量嵌入、
      检测 / 分类 / 分割 / 姿态、OCR、时序预测与决策打分——再加上模型管理与存活探针,
      全部由同一个 HTTP 服务提供。
    link: /zh/concepts/capabilities
    linkText: 能力面矩阵
  - title: 🔌 OpenAI + Anthropic 线格式兼容
    details: |
      OpenAI 的对话、音频、向量与重排路由,加上 Anthropic Messages v1(vision、
      tool_use、cache_control、extended thinking、SSE 流式)。下面的路由表直接读自
      路由器源码。
    link: /zh/reference/api
    linkText: API 参考
  - title: 🛠 后端按模型挑
    details: |
      默认 LLM 腿走 candle,语音合成走 burn,语音识别与语音活动检测走 sherpa,
      视觉 / OCR / 决策打分走 ONNX 执行器,另有 mistralrs 与 LiteRT-LM 两条腿——
      每条腿一个 feature flag,每个模型显式绑定自己的后端。
    link: /zh/concepts/engines
    linkText: 引擎选择
  - title: 🧠 有界内存模型调度器
    details: |
      内存装不下的模型也能服务:请求排队等常驻任务排空,权重按 LRU 换出,空闲模型
      自动回收。内存画像按运行时实际观测自校正,整个调度器也可以一键关闭。
    link: /zh/concepts/scheduler
    linkText: 模型调度器
  - title: 📦 纯库设计,进程内嵌入
    details: |
      没有独立守护进程。宿主调用 neuron::run_embedded(...) 拿到 NeuronHandle,
      由它管理 axum 服务生命周期。把 neuron 放进 Tauri 桌面壳、用 cargo-ndk 构建的
      Flutter 应用、服务端进程或任意 Rust 二进制。
    link: /zh/howto/embed-into-host
    linkText: 嵌入宿主
  - title: 🌍 多源模型仓库
    details: |
      插件化下载源并给出明确的优先顺序,支持按引擎 / 按模型覆盖下载源,目录按源去重,
      下载 API 支持可续传的作业。
    link: /zh/howto/multi-source-registry
    linkText: 仓库实操
---

## neuron 是什么?

`neuron` 是一个**纯库**形态的 Rust crate,把 OpenAI 兼容(以及 Anthropic Messages v1)的 HTTP 推理服务**直接开在**你的 Rust 宿主进程内部。它面向 AI 数字人外壳、Agent 运行时、Tauri 桌面应用与 Flutter 移动应用——这些场景需要一整套推理栈(LLM、TTS、ASR、VAD、重排、向量、视觉、OCR),但不想再单独拉起一个守护进程。

线格式与 OpenAI / vLLM / ollama / llama.cpp / Anthropic SDK 逐字节兼容,所以原本就对接这些服务的客户端,原样就能对接 neuron。

<LandingData locale="zh" />

## 为什么是库,不是二进制?

多数推理服务(vLLM、ollama、llama.cpp server)都是独立守护进程:占一个端口,客户端指过去就行。对共享 GPU 服务器来说这是对的模型,对桌面应用和移动二进制来说却是错的:

- **Tauri 桌面壳**——每个应用把 neuron 编进自己的二进制,而不是拉起一个 sidecar。
- **Flutter 移动端(经 cargo-ndk)**——neuron 变成共享库,由 Kotlin/Swift 侧加载。
- **服务端进程**——任何已经有主循环的 HTTP 网关或编排型 Agent。

`neuron::run_embedded(NeuronEmbedConfig { ... })` 返回一个 `NeuronHandle`,由它持有 axum 服务的生命周期。宿主调用 `handle.request_shutdown()` 再 `handle.join().await` 就能优雅排空;不关闭就直接丢掉 handle,端口会泄漏——类型系统替你把关生命周期。

## 接下来去哪?

- [快速开始](/zh/guide/quick-start)——在 Rust 二进制里嵌入 neuron
- [能力面](/zh/concepts/capabilities)——每一张能力面、它的路由与它的引擎
- [支持的模型与后端](/zh/reference/models)——权威的模型 × 引擎矩阵
- [Android 真机基准](/zh/benchmarks/android)——按模型、后端、加速档、可用性筛选提交快照
- [架构](/zh/concepts/architecture)——数据在内部怎么流动
- [OpenAI 兼容 API](/zh/reference/api)——完整路由表
