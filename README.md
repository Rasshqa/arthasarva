# ArthaSarva

**ArthaSarva** is an Indonesian UMKM (MSME) accounting and bank reconciliation workbench built for **Tech League 2026 (GDGoC IPB University)** under the theme *"Agentic Era: Human-AI Collaboration in the Digital Economy"*. It pairs an autonomous, durable `laravel::workflow` agent with strict Human-in-the-Loop (HITL) approval gates and exact 64-bit integer Rupiah (`i64`) accounting under Indonesia's **SAK EMKM** standard.

---

## Key Features

- **Zero-Login Isolated Demo Sandbox (`X-Workspace-ID`)**: Every visitor receives an isolated UUIDv4 workspace backed by PostgreSQL and local upload storage (24-hour TTL, hourly automated DB + disk cleanup, and single-workspace `Reset Demo`).
- **Messy Receipt & Bank CSV Ingestion**: Accepts JPG/PNG receipt photos (up to 10 MB) and irregular Indonesian bank CSV statements (mixed delimiters, `dd/mm/yyyy` and `yyyy-mm-dd` dates, `Rp 150.000,-` and `150,000.00` strings), with SHA-256 duplicate file detection.
- **Durable Autonomous Reconciliation (`ReconcilePeriodV1`)**: Non-blocking `202 Accepted` workflow executing ordered, persistent steps (`extract_receipt_ocr`, `normalize_bank_csv`, `query_ledger_duplicates`, `reconcile_and_trace_imbalance`, `stage_proposed_actions`, `finalize_agent_run`) with 1.2s short polling.
- **Strict Adjacent-Digit Transposition Detection**: Flags single adjacent-digit swaps (such as `450000` vs `540000`) only when `|a - b| % 9 == 0`, digit multisets match, and exactly two adjacent positions are swapped.
- **Split-Screen HITL Approval Queue & Immutable Audit Log**: AI tools physically cannot mutate `journal_entries`. Workflows suspend via `run.wait_for` until a human reviews the zoomable proof image, toggles **Pemilik UMKM / Akuntan** mode, and selects **Approve**, **Edit & Approve**, or **Reject** (enforced with `Idempotency-Key`).
- **Approval-Gated Period Close & 3-Component SAK EMKM Reports**: Blocks period closing while proposals remain pending or unbalanced, requires **HITL Gate 2** confirmation, and generates **Laporan Laba Rugi**, **Laporan Posisi Keuangan (Neraca)**, and **Catatan atas Laporan Keuangan (CALK Ringkas)**.

---

## Tech Stack

| Layer | Technology | Version / Notes |
| :--- | :--- | :--- |
| Backend Framework | `laravel-rust` | `0.3.0` (`database-postgres`, Axum + Tokio, Rust edition `2024`, `rustc 1.99+`) |
| Pure Accounting Engine | `src/domain/accounting/` | In-process Rust (`i64` whole Rupiah, zero HTTP/DB dependencies) |
| Durable Workflows & Queues | `laravel::workflow` + `queue:work` | PostgreSQL-backed (`database` driver, zero Redis) |
| Vision OCR | Gemini Vision REST API | `temperature = 0`, structured JSON schema, `15s` timeout, SHA-256 golden cache, fallback model |
| Database | PostgreSQL | `16-alpine` (12 domain tables + 5 workflow tables) |
| Frontend | Inertia.js v3 + React 19 + TypeScript | `@inertiajs/react` `^3.8.0`, Tailwind CSS `^4.3.3`, Vite Plus `1.8.0` |
| Reverse Proxy & Ops | Caddy 2 + Docker Compose | `caddy:2-alpine`, 15 MB upload cap, automatic HTTPS TLS |

---

## System Prerequisites

- **Local Development**: Rust `1.99+` (`cargo`, `rustfmt`, `clippy`), Node.js `22.18+` or `24+`, `npm`, and PostgreSQL `16`.
- **Containerized Deployment**: Docker Engine with Docker Compose v2 (`docker compose`).

---

## Environment Variables

Copy `.env.example` to `.env` and configure:

| Variable | Purpose | Default / Example |
| :--- | :--- | :--- |
| `APP_KEY` | 32-byte encryption key for sessions/cookies | Generate with `openssl rand -base64 32` |
| `APP_URL` / `APP_DOMAIN` | Public URL and Caddy TLS domain | `http://localhost:8000` / `:80` |
| `DATABASE_URL` | PostgreSQL connection string | `postgres://arthasarva:arthasarva@postgres:5432/arthasarva` |
| `UPLOAD_STORAGE_PATH` | Persistent local directory for receipt/CSV files | `/data/uploads` (or `storage/app/uploads` locally) |
| `WORKSPACE_DEMO_TTL_HOURS` | Auto-expiry TTL for anonymous demo workspaces | `24` |
| `GEMINI_API_KEY` | Primary Gemini Vision API key (optional for golden demo cache) | *(unset -> falls back to golden cache / manual review)* |
| `GEMINI_MODEL` / `GEMINI_FALLBACK_MODEL` | Vision OCR primary & fallback models | `gemini-2.5-flash` / `gemini-2.5-flash-lite` |
| `GEMINI_TEMPERATURE` / `GEMINI_TIMEOUT_SECS` | Determinism & timeout guardrails | `0` / `15` |

---

## Getting Started

### Option A: Docker Compose (Recommended Always-On Stack)

```bash
cp .env.example .env
# Set APP_KEY and optional GEMINI_API_KEY in .env
docker compose up -d --build
curl -fsS http://127.0.0.1/up
```

### Option B: Local Development

```bash
cp .env.example .env
npm ci
npm run build
cargo run --locked -- migrate --force
npm run dev
```

Verify code quality and tests:

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm run types:check && npm run check
./scripts/check-repo-hygiene.sh
```

---

## Usage Example

All `/api/v1/*` endpoints require an isolated `X-Workspace-ID: <uuid>` header:

```bash
WS_ID="11111111-1111-4111-8111-111111111111"

# 1. Bootstrap isolated synthetic UMKM demo workspace (5 golden files + 15 SAK EMKM accounts)
curl -s -X POST http://127.0.0.1:8000/api/v1/demo/bootstrap -H "X-Workspace-ID: $WS_ID"

# 2. Trigger asynchronous durable reconciliation workflow (202 Accepted)
curl -s -X POST "http://127.0.0.1:8000/api/v1/workspaces/$WS_ID/agent-runs" \
  -H "X-Workspace-ID: $WS_ID" -H "Content-Type: application/json" \
  -d '{"periodCode":"2026-12"}'

# 3. Fetch risk-ranked HITL proposals and SAK EMKM financial statements
curl -s "http://127.0.0.1:8000/api/v1/workspaces/$WS_ID/proposals" -H "X-Workspace-ID: $WS_ID"
curl -s "http://127.0.0.1:8000/api/v1/workspaces/$WS_ID/reports/sak-emkm?periodCode=2026-12" -H "X-Workspace-ID: $WS_ID"
```

---

## Demo Credentials & Synthetic Data

- **Zero-Login Public Access**: No username or password is required. Opening `/` automatically provisions an isolated anonymous workspace (`Toko Kue & Kopi Nusantara (Data Sintetis)`) stored in `localStorage` under `arthasarva_workspace_id`.
- **100% Synthetic Dataset**: Contains 4 synthetic receipts and 1 messy bank CSV with 4 planted test anomalies (handwritten low-confidence receipt `0.78`, duplicate receipt, `450.000` vs `540.000` adjacent-digit transposition swap, and an unmatched bank outflow). Zero real PII or real bank accounts are used.

---

## License & Acknowledgments

- Licensed under the [MIT License](LICENSE.md).
- Built with [Laravel for Rust](https://laravel.com/rust), [Inertia.js](https://inertiajs.com), React, Tailwind CSS, Vite Plus, PostgreSQL 16, and Caddy.
- Financial statement structure follows **Standar Akuntansi Keuangan Entitas Mikro, Kecil, dan Menengah (SAK EMKM)** by Ikatan Akuntan Indonesia (IAI).
