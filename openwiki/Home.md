---
iso_doc_type: "architecture_description"
iso_viewpoint: "context"
type: "wiki_home"
generated: true
verified: "false"
visibility: "public"
---

# Architecture Wiki (`lgcorzo-fastapi-autogen-team-275`)

## System Overview

This repository is governed by the Dark Gravity Autonomous CA/CD Factory (`Title: [Mission] Add unit tests for HTTP handlers in src/interface/http/handlers.rs
Description: ## Goal
Add focused unit tests for the HTTP handler layer in `src/interface/http/handlers.rs` to verify response shape and status codes without external service dependencies.

## Scope
- Target file: `src/interface/http/handlers.rs`
- Test `get_models()` returns HTTP `200 OK` with valid OpenAI-compatible `{"object": "list", "data": [...]}` JSON containing `minimax-m2.7:cloud`.
- Test `route_query()` returns HTTP `422 UNPROCESSABLE_ENTITY` when `messages` is empty.
- Keep existing behavior unchanged; do not modify production logic.

## Acceptance Criteria
- Real unit tests added to `src/interface/http/handlers.rs`.
- Delivered via Pull Request (Vertex 4 HITL — do not merge directly to `main`).`). All specification, coding, validation, security review, and knowledge indexing stages execute as an orchestrated workflow in Hatchet.

## Core Components & Relationships

- **RustantAgent** orchestrates Stage 2 planning (`rustant-plan`) by querying R2R GraphRAG via `retrieve_context` and producing Spec-Kit SDD task graphs.
- **ZeroClawAgent** executes Stage 3 TDD tasks (`zeroclaw-execute`) and verification (`zeroclaw-validate`) inside isolated gVisor Kubernetes sandbox pods.
- **Aethelgard Security Gate** performs Stage 4 LLM-as-a-Judge SAST forensic review (`rustant-review`) prior to Pull Request delivery (`factory-deliver`).
- **R2R Knowledge Engine** ingests repository AST maps, OKF wikis, and mission evidence into dedicated pgvector collections and builds Leiden community knowledge graphs for cross-agent retrieval.
