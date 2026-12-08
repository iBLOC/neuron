---
title: neuron — Neural Inference Runtime
description: Apache-2.0 Rust inference runtime for on-device AI — LLM / TTS / ASR / VAD / Rerank / Embedding / Vision / OCR, OpenAI- and Anthropic-compatible, embedded in your Rust host.
layout: home

hero:
  name: neuron
  text: Neural Inference Runtime
  tagline: OpenAI- and Anthropic-compatible HTTP inference for on-device AI — chat and vision LLMs, speech synthesis, transcription, voice activity detection, rerank, embeddings, detection, OCR and forecasting, embedded directly in your own Rust host.
  actions:
    - theme: brand
      text: Quick Start
      link: /guide/quick-start
    - theme: alt
      text: Capability matrix
      link: /concepts/capabilities
    - theme: alt
      text: Device benchmarks
      link: /benchmarks/android
    - theme: alt
      text: GitHub
      link: https://github.com/ibloc/neuron

features:
  - title: 🤖 One runtime, many surfaces
    details: |
      Chat and vision LLMs, speech synthesis, transcription, voice activity
      detection, rerank, embeddings, detection / classification / segmentation /
      pose, OCR, forecasting and decision scoring — plus model management and
      liveness, all served by one HTTP server.
    link: /concepts/capabilities
    linkText: Capability matrix
  - title: 🔌 OpenAI + Anthropic wire format
    details: |
      The OpenAI chat, audio, embeddings and rerank routes, plus Anthropic
      Messages v1 with vision, tool_use, cache_control, extended thinking and
      streaming SSE. The route table below is read straight from the router.
    link: /reference/api
    linkText: API reference
  - title: 🛠 Backends you pick per model
    details: |
      candle for the default LLM leg, burn for speech synthesis, sherpa for
      recognition and voice activity detection, ONNX executors for the vision,
      OCR and decision surfaces, plus the mistralrs and LiteRT-LM legs — each
      behind a feature flag, each model bound to its backend explicitly.
    link: /concepts/engines
    linkText: Engine selection
  - title: 🧠 Bounded-memory model scheduler
    details: |
      More models than fit in RAM: requests queue while resident work drains,
      weights swap out LRU-first, idle models recycle. Memory profiles
      self-correct at runtime from what is actually observed, and the whole
      scheduler can be switched off.
    link: /concepts/scheduler
    linkText: The scheduler
  - title: 📦 Library-only, embedded
    details: |
      No standalone daemon. The host calls neuron::run_embedded(...) and gets
      back a NeuronHandle that owns the axum server lifetime. Drop neuron into
      a Tauri desktop shell, a Flutter app built with cargo-ndk, a server-side
      process or any Rust binary.
    link: /howto/embed-into-host
    linkText: Embed into a host
  - title: 🌍 Multi-source model registry
    details: |
      Plug-in download sources with a documented priority order, per-engine and
      per-model source overrides, catalog deduplication across sources, and a
      pull API with resumable jobs.
    link: /howto/multi-source-registry
    linkText: Registry how-to
---

## What is neuron?

`neuron` is a **library-only** Rust crate that hosts an OpenAI-compatible (and Anthropic Messages v1) HTTP inference server **inside** any Rust embedder process. It is built for AI-avatar shells, agent runtimes, Tauri desktop apps and Flutter mobile apps that need a full inference stack — LLM, TTS, ASR, VAD, rerank, embedding, vision and OCR — without standing up a separate daemon.

The wire format is byte-for-byte OpenAI / vLLM / ollama / llama.cpp / Anthropic SDK compatible, so a client that already talks to those services talks to neuron unchanged.

<LandingData locale="en" />

## Why a library, not a daemon?

Most inference servers (vLLM, ollama, llama.cpp server) are standalone daemons: they bind a port and clients point at them. That is the right model for a shared GPU server, and the wrong one for a desktop app or a mobile binary:

- **Tauri desktop shell** — each app ships neuron inside its own binary instead of spawning a sidecar.
- **Flutter mobile (via cargo-ndk)** — neuron becomes a shared library loaded by a Kotlin/Swift shim.
- **Server-side process** — any HTTP gateway or orchestrator agent that already owns a main loop.

`neuron::run_embedded(NeuronEmbedConfig { ... })` returns a `NeuronHandle` that owns the axum server's lifetime. The host calls `handle.request_shutdown()` and then `handle.join().await` for a graceful drain; drop the handle without shutting down and the bind port leaks — the type system enforces the lifecycle for you.

## Where to next?

- [Quick Start](/guide/quick-start) — embed neuron in a Rust binary
- [Capabilities](/concepts/capabilities) — every surface, its routes and its engines
- [Supported Models & Backends](/reference/models) — the authoritative model × engine matrix
- [Android Device Benchmarks](/benchmarks/android) — filter the committed snapshot by model, backend, accel and availability
- [Architecture](/concepts/architecture) — how the data flows end to end
- [OpenAI-compatible API](/reference/api) — the full route table
