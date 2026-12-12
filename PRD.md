# Product Requirements Document (PRD) -- ArthaSarva v3.0

> **Project Name:** ArthaSarva
> **Competition:** Tech League 2026 -- Software Development Branch (GDGoC IPB University)
> **Theme:** *"Agentic Era: Human-AI Collaboration in the Digital Economy"*
> **Primary Target Persona:** Accountants (UMKM & Corporate Finance Teams)
> **Status:** Authoritative Specification v3.0

---

## 1. Executive Summary

Accountants across Indonesian businesses (from growing UMKM to corporate finance divisions) spend hours repeating fragmented technical steps: logging into company ERP/finance systems, checking official tax portals (DJP e-Billing / Coretax), downloading bank CSVs, matching obligations against real cash balances, preparing bank transfer and tax payment files, and manually typing double-entry journals.

**ArthaSarva** solves this with an **Autonomous Accounting, Finance & Tax Execution Agent** governed by a strict **Human-in-the-Loop (HITL) Approval Gate**:

1. **Connected Systems:** The AI agent connects via pluggable connector interfaces to both the **Company Financial System** (ERP payables, general ledger accounts, and live cash/bank balances) and the **Official Tax Portal** (DJP e-Billing / Coretax obligations for PPh 21, PPh 23, PPh Final 0.5% UMKM, and PPN).
2. **Autonomous Technical Decomposition:** On trigger, a durable Rust workflow decomposes the accounting cycle into autonomous steps:
   - Pull unpaid financial & tax obligations and verify live cash/bank balances.
   - Ingest uploaded receipts (via Gemini Vision OCR + deterministic SHA-256 cache) and irregular bank statements (CSV).
   - Match obligations against cash liquidity, detect duplicate entries and adjacent-digit transposition errors, and rank risk.
   - Prepare deterministic **Payment & Tax Settlement Files** (`ISO 20022 pain.001` XML, Indonesian Bank Transfer CSV batch, and Tax Kode Billing JSON manifest) sealed with a **SHA-256 bundle hash**.
3. **Mandatory Approval Gate & 1-Click Notification:** Before any permanent financial release, tax settlement, or general ledger posting occurs, the agent **stops completely at a durable HITL gate**. It sends the accountant a structured **Approval Notification** (in-app alert + signed 1-click verification link, with optional email/webhook delivery) containing a clear transaction summary, cash balance impact, and file checksum.
4. **Permanent Execution After Human Verification:** Only when the human accountant executes **1-Click Verify & Execute** (or approves individual journal drafts in the review queue) does the workflow resume permanently: dispatching settlement confirmation to the connected connectors, issuing simulated/live NTPN & bank reference IDs, posting immutable `i64` Rupiah double-entry journals, and writing an auditable execution trail.

**Core Principle:** *Full automation on technical preparation and matching; critical control stays strictly in human hands for auditability, liquidity safety, and compliance.*

---

## 2. Target User & UX Survey Findings

Based on field survey feedback from accounting students and practitioners plus usability evaluation:

- **One Unified Accountant Persona:** ArthaSarva serves accountants directly without a confusing dual-mode switcher (`Pemilik UMKM / Akuntan`). Terminology uses standard Indonesian accounting language (`Kas & Bank`, `Kewajiban Pajak`, `Utang Usaha`, `Debit/Kredit`, `Kode Billing`, `NTPN`).
- **3-Step Guided Flow (No Visual Clutter):**
  1. **Step 1 -- Sumber Data & Sinkronisasi Agen:** Connect/sync Company Finance + Tax Portal obligations and upload receipts/bank CSV, then trigger the autonomous agent pipeline (`202 Accepted`).
  2. **Step 2 -- Gerbang Persetujuan & Verifikasi 1-Klik:** Review the agent's matched obligations, cash balance check, prepared payment batch files, and **1-Click Verification Notification**, alongside split-screen proof inspection for OCR/CSV drafts.
  3. **Step 3 -- Eksekusi Permanen, Laporan SAK EMKM & Audit:** View executed settlement receipts (NTPN / Bank Ref), 3-component SAK EMKM financial statements (Laba Rugi, Posisi Keuangan, CALK), and close periods after HITL Gate 2 verification.
- **Technical Trace Behind Demand:** Low-level workflow step spans live inside an on-demand `Log Proses AI` modal so accountants keep a clean workspace while technical judges can still inspect full agent telemetry.
- **Pixel Finance Palette:** High-contrast `#17181A` charcoal borders and ink paired with `#E74C3C` (Expenses), `#2ECC71` (Income), `#3498DB` (Savings), and `#F1C40F` (Assets) across light (`Kertas`) and dark (`Grafit`) monochrome surfaces.

---

## 3. Core Functional Requirements

### 3.1 Connected Finance & Tax Portal Connectors (`Connector Traits`)
To operate safely across both live enterprise integrations and **zero-login public competition judging** (no real corporate credentials or live fund transfers required from judges):

- **`FinanceSystemConnector` Trait:**
  - `fetch_cash_balances(workspace_id)` -> returns live cash/bank account balances (`i64` IDR) and reserve thresholds.
  - `fetch_pending_obligations(workspace_id, period_code)` -> returns unpaid vendor invoices, payroll, and recurring AP bills.
  - `submit_payment_batch(workspace_id, batch_payload)` -> commits approved bank transfer batch and returns bank reference number (`BANK-REF-...`).
- **`TaxPortalConnector` Trait:**
  - `fetch_tax_obligations(workspace_id, period_code)` -> returns DJP tax assessments / drafts (`PPh 21`, `PPh 23`, `PPh Final 0.5%`, `PPN`) with NPWP, tax period, KAP/KJS tax codes, and nominal (`i64` IDR).
  - `create_billing_codes(workspace_id, obligations)` -> generates or validates official e-Billing codes (`Kode Billing` 15-digit) for prepared payment batches.
  - `confirm_tax_settlement(workspace_id, billing_codes, bank_ref)` -> settles tax payment after human verification and returns `NTPN` (Nomor Transaksi Penerimaan Negara).
- **Adapter Modes:**
  - **Built-in Sandbox Portal Adapter (Default):** Ships pre-wired with realistic Indonesian ERP (`ArthaERP Sandbox`) and Tax Portal (`DJP Coretax/e-Billing Sandbox`) HTTP/state adapters so every judge gets an instant end-to-end demo without exposing real credentials.
  - **External HTTP/Webhook Adapter (Optional Config):** Configurable endpoint URL + bearer token via environment/workspace config for live staging ERP & sandbox tax APIs.

### 3.2 Autonomous Task Decomposition Engine (`SettleObligationsV1` & `ReconcilePeriodV1`)
All multi-step orchestration runs on PostgreSQL-backed durable workflows (`laravel::workflow`), returning `202 Accepted` immediately:

1. **Step 1 (`pull_obligations_and_balances`):** Calls `FinanceSystemConnector` and `TaxPortalConnector` in parallel/sequence; snapshots cash balances and normalizes obligations into integer `i64` IDR.
2. **Step 2 (`match_obligations_to_cash`):** Runs pure Rust deterministic verification:
   - Matches each obligation against eligible cash/bank accounts (`1-101 Kas`, `1-102 Bank`).
   - Computes pre-settlement balance, total batch amount, post-settlement ending balance, and safety reserve status (`SUFFICIENT`, `TIGHT_BUFFER`, `SHORTFALL`).
   - Flags duplicate vendor invoices, anomalous tax rate deviations, and adjacent-digit transpositions.
3. **Step 3 (`prepare_payment_files`):** Generates concrete, downloadable settlement artifacts:
   - Bank Transfer Batch CSV (Indonesian corporate bank format) & `ISO 20022 pain.001.001.03` XML.
   - Tax e-Billing Batch JSON (`Kode Billing`, KAP/KJS, NPWP).
   - Seals the entire batch with a cryptographic `bundle_sha256` checksum stored on the settlement batch record.
4. **Step 4 (`dispatch_hitl_notification_and_pause`):**
   - Persists an `ApprovalNotification` record containing: concise Indonesian summary, obligation count, total nominal, post-settlement cash balance, `bundle_sha256`, and a signed **1-click verification URL** generated with `laravel::workflow::resume_url` (plus optional outbound email/webhook notification if configured).
   - Suspends execution via `run.wait_for::<SettlementDecision>(token)`. **Nothing executes until human click.**
5. **Step 5 (`execute_permanent_settlement`):**
   - Triggered ONLY when `ApprovalNotification` receives a valid human decision (`VERIFY_AND_EXECUTE` or `REJECT`).
   - Re-verifies batch `bundle_sha256` integrity and cash balance, calls `submit_payment_batch` + `confirm_tax_settlement`, posts balanced `JournalEntry` + `JournalLine` entries (`SUM(debit) == SUM(credit)`), updates obligation statuses to `SETTLED`, records NTPN + Bank Ref, and appends an immutable `AuditLog`.

### 3.3 Existing Period Reconciliation & OCR Pipeline (Preserved & Integrated)
- **Receipt OCR + Bank CSV Matching (`ReconcilePeriodV1`):** Upload up to 10 MB receipt JPG/PNG and irregular Indonesian bank CSVs. Uses Gemini Vision (`temperature = 0`, 15s timeout, `ocr:v1:<sha256>` cache, multi-model fallback, or manual review fallback when unconfigured) paired with pure Rust CSV parsing, SHA-256 duplicate checks, and adjacent-digit transposition detection (`|a - b| % 9 == 0`, matching digit multiset, 1 adjacent swap).
- **Split-Screen Journal Approval Queue:** Every draft journal requires explicit human **Approve**, **Edit & Approve**, or **Reject** with zoomable proof image, confidence bar, and `Idempotency-Key` protection.

### 3.4 Accounting Standards & Integrity Invariants
- **Integer Math Only:** All currency values use 64-bit signed integers (`i64`) in whole Rupiah (`IDR`). Floating point is forbidden in ledger balances, totals, and tax calculations.
- **Double-Entry Invariant:** Every posted `JournalEntry` satisfies `SUM(debit_idr) == SUM(credit_idr) > 0`.
- **Execution Separation (AI vs Ledger):** AI inference and workflow steps may only create **staged proposals** or **prepared payment batches (`PENDING_APPROVAL`)**. Writing to `journal_entries`, marking obligations `SETTLED`, or confirming payments is physically gated inside verified HITL commit handlers.
- **Tamper-Evident Checksum:** Approving a settlement batch verifies `bundle_sha256` so prepared payment files cannot change between notification and execution.
- **Immutable Audit Trail:** Every approve, edit, reject, 1-click verification, and period close writes an append-only row in `audit_logs` with `idempotency_key`, `actor`, `before_snapshot`, `after_snapshot`, and external reference IDs.

---

## 4. Non-Functional Requirements & Guardrails

- **Zero-Login Demo Sandbox:** Opening `/` provisions an isolated `X-Workspace-ID` (UUIDv4) workspace with 24-hour TTL and a one-click `Reset Demo` that seeds realistic UMKM/corporate receipts, bank CSV, ERP payables, bank balances, and DJP tax obligations.
- **Resource Efficiency (VPS Target: 1 vCPU, 4 GB RAM, 15 GB Storage):**
  - Single compiled Rust binary (`< 100 MB` RSS across web + worker + scheduler), Postgres connection pool cap (`DB_MAX_CONNECTIONS=20`), worker concurrency capped (`--concurrency 4`), and 15-minute automated pruning of expired anonymous workspaces and uploaded files.
- **Security & Repo Hygiene:**
  - Zero real NPWP, bank credentials, or secret tokens in committed code.
  - Signed workflow resume URLs (`APP_KEY` HMAC) + workspace header validation + `Idempotency-Key` deduplication.
  - Strict `./scripts/check-repo-hygiene.sh` enforcement (pinned `Cargo.lock`, zero local machine paths).

---

## 5. Success Criteria (Tech League 2026)

1. **Agentic Autonomy + Human Control:** Judges trigger one workflow that autonomously pulls company ERP + DJP tax obligations, verifies cash balances, prepares ISO 20022/CSV/Kode Billing payment files, stops at an explicit HITL notification gate, and settles permanently on 1-click verification.
2. **Financial & Tax Accuracy:** Zero floating-point drift, 100% double-entry balanced journals, checksum-verified payment batches, and real-time SAK EMKM reports + NTPN settlement proof.
3. **Production Quality:** Zero compiler warnings (`cargo clippy -D warnings`), full automated test suite passing (`cargo test --locked`), crisp Pixel Finance UI verified on desktop (`1440px`) and mobile (`375px`) with zero horizontal overflow or console errors.
