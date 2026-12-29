# Rust Agent Team (`fastapi-autogen-team`)

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Native Rust (`Axum` + `Rig`) microservice exposing OpenAI-compatible streaming SSE endpoints for multi-agent squads (`Planner`, `Searcher`, `QA`) integrated with R2R and LiteLLM.

**Status (`checked 2026-12-29`):** `CI tested` / `Live observed` on lab cluster · No third-party certification is claimed.

## What / Why / Status
- **What:** A Rust HTTP/SSE service (`rust-agent-team`) implementing `Planner` -> `Searcher` (R2R) -> `QA` streaming responses.
- **Why:** Replaces Python FastAPI/AutoGen overhead with a low-memory native Rust binary while keeping OpenAI-compatible SSE endpoints.
- **Status:** Deployed on lab Kubernetes (`llm-apps/rust-agent-team`) behind LiteLLM.

## Architecture

```mermaid
flowchart LR
  Client["OpenWebUI / LiteLLM"] -->|"POST /agent/api/v1beta/chat/completions"| Axum["Axum SSE Server"]
  Axum --> P["Planner"]
  P --> S["Searcher (R2R)"]
  S --> Q["QA (Streaming SSE)"]
```

## Quickstart

**Prerequisites:** Rust `>= 1.85`, `cargo`.

```bash
git clone https://github.com/lgcorzo/fastapi-autogen-team.git
cd fastapi-autogen-team
cargo test --quiet
```

## Evidence Table

| Claim | Assurance Level | Evidence | Reproduce |
| :--- | :--- | :--- | :--- |
| Unit & HTTP validation tests pass | `CI tested` | [`tests/`](tests/) | `cargo test --quiet` |
| OpenAI SSE `finish_reason: stop` & OTLP export | `Live observed` | [`src/interface/http/handlers.rs`](src/interface/http/handlers.rs) | `cargo test --quiet` |

## Limitations & Non-Goals
- Repository name (`fastapi-autogen-team`) is retained for historical URL stability; the runtime implementation is native Rust (`Axum` + `Rig`).
- Provenance & Copyright: preserves `Copyright (c) 2024 Linea Labs, Inc.` alongside `Copyright (c) 2024-2026 Luis Galo Corzo (lgcorzo)` in [`LICENSE`](LICENSE); see [`FORK_NOTICE.md`](FORK_NOTICE.md).

## License
MIT License ([`LICENSE`](LICENSE)).
