# Autonomous Finance, Tax Portal & 1-Click HITL Execution Plan

> **Goal:** Expand ArthaSarva into an autonomous accountant workbench connected to company financial systems and official tax portals, decomposing obligation pulls, cash balance matching, and SHA-256 payment file prep behind a mandatory 1-click verification notification gate.

**Architecture:** Durable PostgreSQL-backed workflows (`SettleObligationsV1` + `ReconcilePeriodV1`) call trait-like Sandbox/HTTP adapters (`FinanceAdapter` + `TaxPortalAdapter`), run pure Rust `i64` IDR matching & ISO 20022/CSV/Tax batch generation, pause cleanly on `run.wait_for`, dispatch signed 1-click verification notifications (`ApprovalNotification` + `workflow::resume_url`), and commit balanced double-entry journals + external references (`NTPN`, `BANK-REF`) + immutable `AuditLog` rows only after human verification.

**Tech Stack:** Rust (`laravel-rust 0.3.0`), PostgreSQL 16, Inertia v3 + React 19 + TypeScript + Tailwind v4.

**Specs:** `PRD.md`, `STRUCTURE.md`, `ARCHITECTURE.md` (v3.0)

## Global Constraints
- Pure `i64` integer whole Rupiah arithmetic (`BIGINT` in PostgreSQL); zero floating point in ledger sums or balances.
- `SUM(debit_idr) == SUM(credit_idr) > 0` enforced at domain, handler, and PostgreSQL CHECK levels.
- Zero literal em dashes in UI/docs; zero personal machine paths (`./scripts/check-repo-hygiene.sh`).
- Zero-login public competition judging via isolated `X-Workspace-ID` demo workspaces + Sandbox ERP/Tax adapters.
- `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `npm run types:check`, `npm run check`, and `npm run build` must all pass cleanly.

---

### Task 1: Schema Migration, CoA Update & ORM Models
- Create `database/migrations/2026_12_12_000005_create_finance_tax_and_settlement_tables.rs` for `external_connections`, `financial_obligations`, `payment_batches`, `approval_notifications`, and extend `audit_logs_action_check`.
- Add `2103 Utang Pajak (PPh & PPN)` (`Liability`, `Credit`) to `database/seeders/sak_emkm_coa.rs`.
- Add models in `src/models/`: `external_connection.rs`, `financial_obligation.rs`, `payment_batch.rs`, `approval_notification.rs`, and extend `AuditAction` in `src/models/audit_log.rs`.
- Register migration in `src/app.rs` (if auto-discovered via `migrations!`, verify) and verify existing schema tests + new model tests pass.

### Task 2: Pure Rust Balance Matcher & Payment Batch Generator
- Create `src/domain/accounting/settlement.rs` and export from `src/domain/accounting/mod.rs`.
- Implement `match_obligations_to_cash` (`i64` liquidity verification, duplicate detection, `SHORTFALL` / `TIGHT_BUFFER` / `MATCHED_SUFFICIENT` classification).
- Implement `build_payment_batch_artifacts` producing Bank CSV, ISO 20022 `pain.001.001.03` XML, Tax e-Billing JSON, and canonical `bundle_sha256`.
- Add comprehensive unit tests covering shortfall, tight buffer, duplicate flag, XML escaping, and SHA-256 tamper verification.

### Task 3: Finance ERP & Official Tax Portal Connectors + Notifier + Durable Workflow
- Create `src/services/connectors.rs` (`FinanceAdapter` + `TaxPortalAdapter` supporting Sandbox ERP/DJP Coretax + optional HTTP REST mode) and `src/services/approval_notifier.rs`.
- Seed realistic corporate/UMKM ERP payables, cash balances, and DJP tax obligations during `demo::bootstrap_workspace`.
- Create `src/workflows/settle_obligations.rs` (`SettleObligationsV1`) decomposing pull -> match -> file prep -> notification + `run.wait_for`.

### Task 4: HTTP API Handlers, Signed 1-Click Verification Route & Permanent Execution
- Create `src/http/handlers/settlements.rs` handling:
  - overview feed (`GET /finance-tax/overview`),
  - connector config update (`PUT /connectors/{system_type}`),
  - autonomous run trigger (`POST /settlement-runs` -> `202 Accepted`),
  - payment artifact downloads (`GET /payment-batches/{batch_id}/download`),
  - 1-click verification & permanent settlement execution (`POST /notifications/{notification_id}/verify` with `bundle_sha256` verification, `Idempotency-Key`, NTPN/Bank Ref issuance, balanced `JournalEntry` + `JournalLine` posting, `workflow::resume`, and `AuditLog`),
  - signed web resume endpoint (`GET /approvals/one-click/{token}` backed by `laravel::workflow::Resume`).
- Wire routes in `src/routes/api.rs` and `src/routes/web.rs`.
- Write integration test suite `tests/settlement_hitl_e2e.rs` verifying pause before approval, tamper rejection, 1-click permanent execution, idempotent repeat-click protection, and balanced ledger posting.

### Task 5: Accountant Frontend UI & Pixel Finance Integration
- Update TypeScript interfaces in `resources/js/types/arthasarva.ts` and client helpers in `resources/js/lib/api.ts`.
- Add `ConnectorsPanel.tsx` and `NotificationGateBanner.tsx`.
- Update `Welcome.tsx`, `ProposalQueue.tsx` (also fixing Step 2 mobile button width polish), and `SakEmkmReports.tsx` (`EXECUTE_SETTLEMENT` / `REJECT_SETTLEMENT` labels + settled NTPN & Bank Ref receipts).
- Verify `npm run check:fix`, `npm run types:check`, `npm run check`, and `npm run build`.

### Task 6: Full Verification Gate, Live Browser E2E Check & VPS Deployment
- Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, and `./scripts/check-repo-hygiene.sh`.
- Run browser verification (`1440x900` & `375x812`) against `http://localhost:8000` covering full autonomous obligation pull -> HITL gate pause -> 1-click verification -> permanent NTPN + ledger report.
- Rebuild Docker `arthasarva:release` and deploy cleanly to VPS (`sg-sgp03.altare.global:25505`).
