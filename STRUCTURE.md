# Repository & System Structure (`STRUCTURE.md`) -- ArthaSarva v3.0

This document maps every directory, backend module, database table, connector, durable workflow, frontend view, and operational script in the ArthaSarva repository.

---

## 1. Top-Level Repository Layout

```text
arthasarva/
|-- AGENTS.md                     # Framework conventions & mandatory quality rules for coding agents
|-- ARCHITECTURE.md               # System architecture, security invariants, & data flows (v3.0)
|-- DESIGN.md                     # Pixel Finance visual system tokens, typography, & WCAG guidelines
|-- PRD.md                        # Product Requirements Document v3.0 (Finance + Tax + 1-Click HITL)
|-- README.md                     # Setup, quickstart, API examples, and synthetic demo notes
|-- STRUCTURE.md                  # This canonical project structure guide
|-- Cargo.toml / Cargo.lock       # Rust 2024 crate manifest & pinned dependency lockfile (`laravel-rust 0.3.0`)
|-- package.json / vite.config.ts # Node/Vite Plus frontend build & Biome check configuration
|-- Dockerfile / docker-compose.yml / Caddyfile
|
|-- database/
|   |-- migrations/               # Forward-only PostgreSQL migrations (`laravel migrate`)
|   |-- schema/                   # Snapshot directory managed by laravel-rust
|   `-- seeders/                  # Default SAK EMKM Chart of Accounts & sandbox connector seeds
|
|-- src/                          # Rust full-stack application (`app` library + `arthasarva` binary)
|   |-- app.rs                    # Application builder: migrations, session auth, routing, proxy trust
|   |-- lib.rs / main.rs          # Crate exports and CLI/HTTP server entrypoint
|   |-- testing.rs                # Shared test harness helpers
|   |-- config/                   # Database, CORS, filesystem, & external connector/LLM settings
|   |-- console/                  # Artisan-style console commands & 15-minute cleanup scheduler
|   |-- domain/accounting/        # Pure Rust i64 IDR math, CSV parser, transposition check, balance matcher, payment batch builder, SAK EMKM aggregation
|   |-- services/                 # External I/O: Gemini Vision OCR + Company Finance & Tax Portal Connectors + Notification dispatch
|   |-- workflows/                # Durable PostgreSQL-backed `laravel::workflow` orchestrators
|   |-- actions/                  # Transactional demo bootstrap & workspace hygiene actions
|   |-- models/                   # Typed ORM structs, enums, relationships, & factories
|   |-- http/
|   |   |-- middleware/           # Inertia props sharing (`HandleInertiaRequests`) & `X-Workspace-ID` scoping
|   |   `-- handlers/             # Resource-oriented HTTP/JSON & Inertia page controllers
|   `-- routes/                   # `web.rs` (Inertia + signed 1-click verification views) & `api.rs` (`/api/v1/*`)
|
|-- resources/
|   |-- css/app.css               # Tailwind CSS v4 + Pixel Finance semantic tokens
|   |-- views/app.html            # Root HTML template (fonts, default `Kertas` theme)
|   `-- js/
|       |-- app.tsx               # Inertia v3 React 19 entrypoint
|       |-- types/arthasarva.ts   # Shared TypeScript interfaces matching Rust camelCase JSON contracts
|       |-- lib/api.ts            # Fetch wrapper (`X-Workspace-ID`, `Idempotency-Key`, theme, transient BYOK key)
|       |-- pages/Welcome.tsx     # 3-step Guided Accountant Workbench
|       `-- components/           # Modular UI views (Inbox, Connectors & Batch Gate, Approval Queue, Notifications, Reports, Technical Modal)
|
|-- tests/                        # Integration & HTTP feature tests (`#[laravel::test]`)
`-- scripts/                      # `check-repo-hygiene.sh` and operational checks
```

---

## 2. Database Schema Organization (`database/migrations/`)

| Migration | Tables Created | Purpose |
| :--- | :--- | :--- |
| `0001_01_01_*` | `users`, `cache`, `jobs` | Framework auth, DB cache (`ocr:v1:*` SHA-256 cache), async queue jobs |
| `2026_12_11_000001` | `workflow_runs`, `workflow_steps`, `workflow_waits`, `workflow_claims`, `workflow_logs` | Durable `laravel::workflow` execution & HITL suspension state |
| `2026_12_11_000002` | `workspaces`, `workspace_memberships`, `accounts`, `accounting_periods` | Multi-tenant demo isolation, 15 SAK EMKM CoA accounts, open/closed books |
| `2026_12_11_000003` | `source_documents`, `bank_transactions`, `agent_runs`, `agent_run_steps` | Receipt/CSV uploads, SHA-256 deduplication, workflow step telemetry |
| `2026_12_11_000004` | `journal_proposals`, `journal_entries`, `journal_lines`, `audit_logs` | Staged HITL drafts, posted balanced journals, immutable `Idempotency-Key` logs |
| `v3.0 Finance & Tax` *(planned)* | `external_connections`, `financial_obligations`, `payment_batches`, `approval_notifications` | Synced ERP/Tax obligations, cash liquidity snapshots, SHA-256 payment files, and 1-click verification tokens |

---

## 3. Core Backend Module Responsibilities

### 3.1 Pure Domain Layer (`src/domain/accounting/`)
- Zero database or HTTP dependencies; 100% deterministic unit-testable `i64` Rupiah logic:
  - Indonesian bank CSV normalizer (semicolons/commas, `Rp` formatting, CRLF/BOM handling).
  - Adjacent-digit transposition detector (`|a - b| % 9 == 0`, identical digit multiset, exact 1-adjacent-swap check).
  - Receipt-to-bank reconciliation engine and risk tier classifier (`LOW` / `MEDIUM` / `HIGH`).
  - **Obligation vs Cash Balance Matcher:** Evaluates pulled ERP payables and DJP tax obligations against `1-101 Kas` / `1-102 Bank` liquidity, enforcing configurable safety reserves and flagging shortfalls/duplicates.
  - **Payment & Tax Batch Generator:** Formats deterministic `ISO 20022 pain.001` XML, Indonesian Bank Transfer CSV, and Tax e-Billing Batch JSON + computes `bundle_sha256`.
  - **3-Component SAK EMKM Aggregator:** Produces balanced Income Statement, Balance Sheet, and CALK notes from posted `journal_lines`.

### 3.2 Connector & Service Layer (`src/services/`)
- `gemini_ocr.rs`: Multimodal receipt parser (`temperature = 0`, 15s timeout, DB SHA-256 cache, multi-model fallback, safe manual-review degradation).
- `finance_connector.rs` *(v3.0)*: `FinanceSystemConnector` trait + built-in **ArthaERP Sandbox Adapter** & configurable HTTP REST client for cash balances, AP obligations, and batch payment submission.
- `tax_portal_connector.rs` *(v3.0)*: `TaxPortalConnector` trait + built-in **DJP Coretax/e-Billing Sandbox Adapter** & configurable HTTP client for fetching tax obligations (PPh 21/23/Final, PPN), generating `Kode Billing`, and issuing `NTPN` upon approved settlement.
- `approval_notifier.rs` *(v3.0)*: Builds concise transaction summaries and dispatches in-app persisted `ApprovalNotification` records (plus optional `laravel::mail` / webhook notifications) carrying signed 1-click verification links.

### 3.3 Durable Workflows (`src/workflows/`)
- `reconcile_period.rs`: Document OCR + Bank CSV reconciliation workflow (`ReconcilePeriodV1`), pausing on `run.wait_for` until all staged journal proposals are decided.
- `settle_obligations.rs` *(v3.0)*: Autonomous Finance + Tax orchestration workflow (`SettleObligationsV1`):
  1. Pull ERP payables, bank balances, and DJP tax obligations.
  2. Match obligations against available cash reserves.
  3. Generate SHA-256-sealed bank CSV / ISO 20022 XML / tax billing batch files.
  4. Dispatch 1-click verification notification and **suspend indefinitely at HITL Gate** via `run.wait_for::<SettlementDecision>`.
  5. Upon verified human click, execute permanent bank & tax portal settlement, post balanced `JournalEntry` rows, and emit immutable `AuditLog`.

### 3.4 HTTP Handlers & Routes (`src/http/handlers/`, `src/routes/`)
- Resource-oriented handlers under `/api/v1/workspaces/{workspace_id}/...`:
  - `demo`: `POST /demo/bootstrap`, `POST /demo/reset`
  - `documents`: upload, list, preview raw receipt
  - `agent_runs`: trigger and poll autonomous workflows
  - `proposals` & `audit_logs`: split-screen journal HITL approval & immutable history
  - `obligations` & `payment_batches` *(v3.0)*: connected ERP/Tax obligation feed, balance match summary, downloadable payment batch files (`CSV`/`XML`/`JSON`)
  - `notifications` & signed `approvals/verify` *(v3.0)*: unread/pending notification feed + 1-click signed verification endpoint (`workflow::resume_url` / `POST /decision`)
  - `periods` & `reports`: approval-gated period close & SAK EMKM financial statements

---

## 4. Frontend Component Map (`resources/js/`)

- `pages/Welcome.tsx`: Top-level 3-step Guided Accountant Workspace with header progress stepper, `1-Klik Notifikasi` alert badge/drawer, demo controls, BYOK modal trigger, and `Kertas`/`Grafit` theme switch.
- `components/DocumentInbox.tsx`: Step 1 receipt/CSV dropzone + extracted proof cards.
- `components/ConnectorsPanel.tsx` *(v3.0)*: Step 1 & 2 connected Finance ERP (`ArthaERP`) + Official Tax Portal (`DJP e-Billing`) live obligation & cash balance view + payment batch file preview/download.
- `components/NotificationGateBanner.tsx` *(v3.0)*: Persistent summary card presenting transaction totals, balance impact, `bundle_sha256`, and **1-Click Verify & Execute** / **Reject** action.
- `components/ProposalQueue.tsx`: Step 2 split-screen HITL journal queue (zoomable receipt image, OCR confidence bar, transposition diff card, Approve/Edit/Reject actions).
- `components/AgentPipelineRail.tsx`: Live compact execution strip (`ReconcileProgressStrip`) + on-demand `AgentTechnicalModal` for deep workflow telemetry.
- `components/SakEmkmReports.tsx`: Step 3 SAK EMKM financial statements, settled NTPN/Bank Ref summary, audit ledger, and Period Close HITL Gate 2 modal.
