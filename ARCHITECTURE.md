# System Architecture Document (SAD) -- ArthaSarva v3.0

> **Project:** ArthaSarva
> **Runtime:** Single-binary Rust (`laravel-rust 0.3.0`) + Inertia v3 / React 19 + PostgreSQL 16
> **Architecture Pattern:** Autonomous Connector-Driven Agent + Pure Functional Accounting Core + Cryptographically Gated HITL Workflows

---

## 1. Architectural Overview

ArthaSarva separates **untrusted/external I/O and AI planning** from **deterministic accounting math and permanent financial execution**.

```text
+---------------------------------------------------------------------------+
|               Frontend: Inertia v3 + React 19 + Tailwind v4               |
|    3-Step Accountant UI  |  1-Click Approval Notifications  |  Pixel UI   |
+------------------------------------+--------------------------------------+
                                     | HTTPS / JSON + Signed Verify URL
+------------------------------------v--------------------------------------+
|                Laravel for Rust (Axum HTTP + Workers)                     |
|                                                                           |
|  [HTTP Handlers]      [Durable Workflows (`laravel::workflow`)]           |
|   - Workspace Guard    - ReconcilePeriodV1 (OCR + Bank CSV)               |
|   - Idempotency Check  - SettleObligationsV1 (ERP + Tax + Balance + Prep) |
|   - Signed Resume URL  - Suspends cleanly on `run.wait_for(token)`        |
+------------+----------------------------------------+---------------------+
             |                                        |
+------------v------------------+      +--------------v---------------------+
| Connector & Service Layer     |      | Pure Rust Accounting Core (`i64`)    |
|  - FinanceSystemConnector     |      |  - CSV & Transposition Engine      |
|  - TaxPortalConnector         |      |  - Obligation vs Cash Matcher      |
|  - Gemini Vision OCR + Cache  |      |  - Payment File Builder + SHA-256  |
|  - Approval Notifier          |      |  - 3-Component SAK EMKM Aggregator |
+------------+------------------+      +--------------+---------------------+
             |                                        |
+------------v----------------------------------------v---------------------+
|                   PostgreSQL 16 (System of Record)                        |
|  Domain Tables (Obligations, Batches, Journals, Audit) + Workflow Tables  |
+---------------------------------------------------------------------------+
```

---

## 2. End-to-End Autonomous Execution & 1-Click HITL Flow

1. **Connector Ingestion:**
   - The accountant clicks **Tarik Kewajiban & Jalankan Agen** (or uploads receipts/CSVs).
   - `POST /api/v1/workspaces/{id}/settlement-runs` (or `/agent-runs`) returns `202 Accepted` immediately and enqueues a `laravel::workflow` run on PostgreSQL.
2. **Autonomous Decomposition (`SettleObligationsV1`):**
   - **Task A (Finance System Pull):** `FinanceSystemConnector::fetch_pending_obligations` & `fetch_cash_balances` retrieve unpaid AP vendor bills and live balances of `1-101 Kas` and `1-102 Bank`.
   - **Task B (Tax Portal Pull):** `TaxPortalConnector::fetch_tax_obligations` & `create_billing_codes` retrieve due Indonesian taxes (`PPh 21`, `PPh 23`, `PPh Final 0.5%`, `PPN`) and generate official 15-digit `Kode Billing`.
   - **Task C (Deterministic Balance Match):** Pure Rust `match_obligations_to_cash` verifies liquidity coverage using exact integer `i64` math (`pre_balance - total_obligations = post_balance`), flags `SHORTFALL` / `TIGHT_BUFFER` items, and attaches risk metadata.
   - **Task D (Payment File Preparation):** `build_payment_batch` produces:
     - Indonesian Bank Transfer CSV batch
     - `ISO 20022 pain.001.001.03` XML payment initiation payload
     - DJP e-Billing JSON manifest
     - Computes `bundle_sha256` across the canonical serialized payment artifacts.
3. **Mandatory HITL Approval Gate & Notification:**
   - The workflow persists an `ApprovalNotification` row summarizing the exact obligations, cash impact, downloadable batch artifacts, `bundle_sha256`, and a signed 1-click resume URL (`laravel::workflow::resume_url` signed by `APP_KEY` with expiration).
   - Optional external notifications (Mail / Slack / Webhook) fire through `approval_notifier.rs` when configured.
   - The workflow calls `run.wait_for::<SettlementDecision>(token)`. Worker slots free completely; zero permanent writes occur.
4. **1-Click Verification & Permanent Settlement:**
   - When the human clicks **Verifikasi & Eksekusi Permanen (1-Klik)** (via the in-app notification banner or the signed verification URL), the server verifies:
     - Cryptographic signature (for link) and/or `X-Workspace-ID` scope,
     - `Idempotency-Key` uniqueness,
     - Re-computed `bundle_sha256` matches the approved batch (`tamper-evident check`),
     - No pending `SHORTFALL` blockers unless explicitly excluded/approved.
   - The workflow resumes cleanly, calls `FinanceSystemConnector::submit_payment_batch` and `TaxPortalConnector::confirm_tax_settlement` to generate final `BANK-REF` and `NTPN` numbers, inserts balanced double-entry `JournalEntry` + `JournalLine` rows inside a SQL transaction, marks obligations `SETTLED`, and writes an immutable `AuditLog`.

---

## 3. Connector Architecture (Sandbox + Enterprise Extensibility)

Using Rust async traits lets ArthaSarva ship an immediately runnable, competition-safe **Sandbox Portal Suite** alongside pluggable **Live HTTP Connector Adapters**:

| Connector Trait | Built-in Sandbox Adapter (Zero-Login Ready) | Live / Staging External Mode |
| :--- | :--- | :--- |
| `FinanceSystemConnector` | Deterministic `ArthaERP` state backed by workspace DB & realistic corporate AP + bank balance fixtures | HTTP REST / Webhook client (`FINANCE_API_BASE_URL`, bearer auth, 10s timeout) |
| `TaxPortalConnector` | Deterministic `DJP Coretax / e-Billing` simulator producing 15-digit `Kode Billing` & 16-char `NTPN` receipts | HTTP REST client (`TAX_PORTAL_BASE_URL`, API key / OAuth, 10s timeout) |
| `ApprovalNotifier` | Persisted in-app `approval_notifications` table + immediate UI toast/banner | Optional `laravel::mail` SMTP + signed `resume_url` webhook POST |

This satisfies two critical constraints simultaneously:
- Judges click **1 button** on `/` without entering sensitive company ERP credentials or real NPWP certificates.
- Real companies can point the exact same workflow engine at staging/production finance and tax APIs cleanly.

---

## 4. Database & Ledger Security Invariants

1. **Whole Rupiah Integer Arithmetic (`i64`):** Monetary fields across PostgreSQL (`BIGINT`), Rust structs (`i64`), and JSON payloads represent exact whole IDR. No `f64` is ever added to balances or tax sums.
2. **Double-Entry Enforcement:** Every `post_journal_entry` transactional helper asserts `sum(debit) == sum(credit) && sum(debit) > 0`.
3. **Bundle Tamper Resistance:** `payment_batches.bundle_sha256` is computed at preparation time and verified again at execution time. If a batch payload were modified on disk or in DB before execution, permanent execution aborts with `409 Conflict`.
4. **One-Time 1-Click Consumption:** Clicking the verification link/button consumes the token atomically (`status` transitions `PENDING -> EXECUTED` or `REJECTED`, paired with `workflow::resume` returning `Resumed::Delivered` vs `Resumed::NotFound`). Duplicate clicks return cleanly without double-paying.
5. **Single-VPS Resource Budget (`1 vCPU / 4 GB RAM / 15 GB Disk`):**
   - `DB_MAX_CONNECTIONS=20`, PostgreSQL `max_connections = 50`, worker `--concurrency 4 --sleep 1`.
   - Scheduled 15-minute purge (`console/mod.rs`) clears expired anonymous workspaces (`WORKSPACE_DEMO_TTL_HOURS=24`) and orphaned uploaded/batch files from disk.
