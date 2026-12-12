# ArthaSarva

**ArthaSarva** is an autonomous Indonesian accounting, finance, and tax execution workbench built for **Tech League 2026 (GDGoC IPB University)** under the theme *"Agentic Era: Human-AI Collaboration in the Digital Economy"*. Built for **accountants** across UMKM and corporate finance teams, it connects to company financial systems and official tax portals, decomposes technical preparation into durable steps, pauses at a cryptographically signed **1-Click Approval Gate**, and executes permanent settlement only after explicit human verification.

---

## Key Features

- **Company Finance & Official Tax Portal Connectors (`ArthaERP` & `DJP Coretax / e-Billing`)**: Pluggable Rust adapters pull unpaid ERP vendor/payroll obligations, verify live `1101 Kas` & `1102 Bank` liquidity, fetch PPh 21 / PPh Final 0.5% / PPN tax obligations, and generate 15-digit `Kode Billing` & `NTPN` confirmations. Ships with zero-login built-in Sandbox adapters plus configurable HTTP REST endpoints.
- **Autonomous Multi-Step Task Decomposition (`SettleObligationsV1` & `ReconcilePeriodV1`)**: PostgreSQL-backed `laravel::workflow` orchestration decomposes accounting cycles into deterministic steps: pull obligations & cash balances, match liquidity in exact `i64` IDR, prepare downloadable **Bank Transfer CSV**, **ISO 20022 `pain.001.001.03` XML**, and **DJP e-Billing JSON** batches sealed with **SHA-256 checksums**.
- **Mandatory 1-Click Notification Gate & Signed Verification**: Before any permanent payment or journal commit occurs, the agent suspends at `run.wait_for` and dispatches an approval notification containing a concise transaction breakdown, balance before/after metrics, downloadable files, and a cryptographic 1-click verification link (`ValidateSignature`).
- **Receipt OCR, CSV Normalization & Transposition Detection**: Accepts up to 10 MB JPG/PNG receipts and irregular Indonesian bank CSV statements, running Gemini Vision OCR (`temperature = 0`, 15s timeout, `ocr:v1:<sha256>` cache) and strict adjacent-digit transposition checks (`|a - b| % 9 == 0`, matching digit multiset).
- **Tamper-Proof Double-Entry & Audit Trail**: Verifies `bundle_sha256` before execution, enforces `SUM(debit_idr) == SUM(credit_idr) > 0` in whole Rupiah `BIGINT` (`i64`), records `Idempotency-Key` protected `audit_logs`, and generates 3-component **SAK EMKM** statements (**Laba Rugi**, **Posisi Keuangan**, **CALK Ringkas**).
- **Zero-Login Isolated Demo Sandbox (`X-Workspace-ID`)**: Opening `/` automatically provisions an isolated UUIDv4 workspace (24-hour TTL, 15-minute scheduled DB + disk pruning, and instant `Mulai Ulang Demo`).

---

## Tech Stack

| Layer | Technology | Version / Notes |
| :--- | :--- | :--- |
| Backend Framework | `laravel-rust` | `0.3.0` (`database-postgres`, Axum + Tokio, Rust edition `2024`, `rustc 1.99+`) |
| Pure Accounting Core | `src/domain/accounting/` | In-process Rust (`i64` whole Rupiah, balance matcher, ISO 20022/CSV/tax builders, SAK EMKM) |
| Durable Workflows & Queues | `laravel::workflow` + `queue:work` | PostgreSQL-backed (`database` driver, zero Redis) |
| Vision OCR | Gemini Vision REST API | `temperature = 0`, structured JSON schema, `15s` timeout, SHA-256 golden cache, fallback provider |
| Database | PostgreSQL | `16-alpine` (domain + connector/settlement tables + workflow tables) |
| Frontend | Inertia.js v3 + React 19 + TypeScript | `@inertiajs/react` `^3.8.0`, Tailwind CSS `^4.3.3`, Vite Plus `1.8.0` (Pixel Finance UI) |
| Reverse Proxy & Ops | Caddy 2 + Docker Compose | `caddy:2-alpine`, 15 MB upload cap, automatic HTTPS TLS |

---

## Documentation

- [PRD.md](PRD.md) -- Product Requirements Document v3.0 (Finance ERP + Tax Portal + 1-Click HITL Gate)
- [STRUCTURE.md](STRUCTURE.md) -- Complete repository, database, module, workflow, and UI map
- [ARCHITECTURE.md](ARCHITECTURE.md) -- System architecture, connector model, and ledger security invariants
- [DESIGN.md](DESIGN.md) -- Pixel Finance color system (`#E74C3C`, `#2ECC71`, `#3498DB`, `#F1C40F`) & monochrome accessibility rules

---

## Getting Started

### Option A: Docker Compose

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

Run the verification suite:

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm run types:check && npm run check
./scripts/check-repo-hygiene.sh
```

---

## API Quickstart (Isolated `X-Workspace-ID`)

```bash
WS_ID="11111111-1111-4111-8111-111111111111"

# 1. Bootstrap demo workspace (opening cash balances, 5 synthetic docs, Sandbox ERP & Tax connectors)
curl -s -X POST http://127.0.0.1:8000/api/v1/demo/bootstrap -H "X-Workspace-ID: $WS_ID"

# 2. Launch autonomous Finance + Tax obligation pull, balance matching & batch prep (202 Accepted)
curl -s -X POST "http://127.0.0.1:8000/api/v1/workspaces/$WS_ID/settlement-runs" \
  -H "X-Workspace-ID: $WS_ID" -H "Content-Type: application/json" \
  -d '{"periodCode":"2026-12"}'

# 3. Inspect pulled obligations, prepared SHA-256 payment batch & 1-click approval notifications
curl -s "http://127.0.0.1:8000/api/v1/workspaces/$WS_ID/finance-tax/overview" -H "X-Workspace-ID: $WS_ID"
```

---

## License & Acknowledgments

- Licensed under the [MIT License](LICENSE.md).
- Built with [Laravel for Rust](https://laravel.com/rust), [Inertia.js](https://inertiajs.com), React, Tailwind CSS, Vite Plus, PostgreSQL 16, and Caddy.
- Financial statement structure follows **Standar Akuntansi Keuangan Entitas Mikro, Kecil, dan Menengah (SAK EMKM)** by Ikatan Akuntan Indonesia (IAI).
