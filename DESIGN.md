# ArthaSarva Design Direction (`DESIGN.md`)

> **Dial:** `ENERGY 2 / RHYTHM 3 / MOTION 1`
> **Visual Read:** Indonesian UMKM accounting and Human-in-the-Loop reconciliation workbench in a **dark gray and broken white monochrome** palette with **0px pixelated ledger geometry**, inspired by the structural pixel-editorial craft of `gdgocipb.com`.

---

## 1. Visual Identity & Brand Rationale (R-20, R-31)

- **Core Aesthetic:** *Pixelated Monochrome Ledger* (dark charcoal chassis paired with warm broken-white accounting paper). Accounting software needs zero decorative rainbow clutter; strict monochrome creates immediate distinction between structural chrome, raw evidence, and high-risk anomalies.
- **Reference Adaptation (`gdgocipb.com`):**
  - Adopted: `0px` sharp corners everywhere (`R-11`), hard offset pixel shadows (`4px 4px 0`), tilted sticker-slab section callouts (`-1.2deg`), pure-CSS `16px` checkerboard horizon dividers (`repeating-conic-gradient`), stepped `steps(3, end)` retro hover transitions, and pairing `Pixelify Sans` display accents with tight `Space Grotesk` headings and `JetBrains Mono` numerical ledgers.
  - Adapted: Replaced multi-hue Google colors with a strict **dark gray + broken white monochrome** polarity, and swapped marketing sections for a 4-stage operational accounting workbench.
- **Dual Monochrome Polarity (R-21, R-34):**
  - **Default Theme (`dark` / Grafit):** Dark gray primary canvas (`#17181A`), elevated slate surfaces (`#222427`, `#2B2E33`), and broken-white ink/slabs (`#F2EFE7`). Grounded in long-session financial review ergonomics and clear contrast against white scanned receipts.
  - **Toggle Theme (`light` / Kertas):** Broken-white newsprint canvas (`#F3F1EA`), stone surface (`#EAE6DC`), crisp paper card (`#FFFDF7`), and dark charcoal ink (`#191B1E`). Every interactive border and text pair passes WCAG AA in both modes.

---

## 2. Verified Pixel Finance Palette (R-25, R-29)

Built on a dual dark gray (`Grafit`) and broken white (`Kertas`) pixel-grid chassis, accented by 4 semantic Pixel Finance fills with dark charcoal (`#17181A`) ink inside colored tiles (all >= 4.65:1 WCAG AA):
- `--pf-expenses`: `#E74C3C` (`4.65:1` with `#17181A` ink) -> Beban Usaha, `RISIKO TINGGI`, transposition mismatches, Reject actions
- `--pf-income`: `#2ECC71` (`8.45:1` with `#17181A` ink) -> Pendapatan, `OK` / `PARSED` / `APPROVED`, `SEIMBANG`, Approve actions
- `--pf-savings`: `#3498DB` (`5.63:1` with `#17181A` ink) -> Liabilitas & Ekuitas, Primary AI Reconciliation CTA, CSV bank tiles, Edit-Approve actions
- `--pf-assets`: `#F1C40F` (`10.70:1` with `#17181A` ink) -> Aset, `AS` brand stamp, `AWAITING_HUMAN` / `PENDING` HITL badges, `RISIKO SEDANG`

### Dark Mode (Grafit, Default)
- `--bg`: `#17181A` (canvas)
- `--surface`: `#222427` (panels & cards)
- `--surface-alt`: `#2B2E33` (hover & secondary wells)
- `--ink`: `#F2EFE7` (primary broken white text, 15.46:1 on `--bg`, 13.54:1 on `--surface`)
- `--muted`: `#C2BEB5` (secondary metadata, 9.58:1 on `--bg`, 8.39:1 on `--surface`)
- `--border-subtle`: `#4E525A` (table rows)
- `--border-ui`: `#7A7F8A` (interactive boundaries, 3.88:1 on `--surface`)
- `--border-strong`: `#F2EFE7` (1px/2px pixel outlines)
- `--shadow-hard`: `#0B0C0D` (offset block shadows)
- `--slab-bg`: `#F2EFE7` / `--slab-ink`: `#17181A` (inverse CTA & sticker slabs, 15.46:1)

### Light Mode (Kertas)
- `--bg`: `#F3F1EA` (broken white canvas)
- `--surface`: `#EAE6DC` (secondary panels)
- `--surface-alt`: `#FFFDF7` (elevated ledger cards)
- `--ink`: `#191B1E` (primary dark gray text, 15.27:1 on `--bg`, 16.97:1 on `--surface-alt`)
- `--muted`: `#484B52` (secondary labels, 7.73:1 on `--bg`, 7.01:1 on `--surface`)
- `--border-subtle`: `#C7C3B8` (table rules)
- `--border-ui`: `#767A82` (interactive boundaries, 3.81:1 on `--bg`)
- `--border-strong`: `#191B1E` (1px/2px pixel outlines)
- `--shadow-hard`: `#191B1E` (offset block shadows)
- `--slab-bg`: `#191B1E` / `--slab-ink`: `#F3F1EA` (inverse CTA & sticker slabs, 15.27:1)

---

## 3. Typography (R-06, R-31)

- **Display Pixel (`Pixelify Sans`, weights 600–700):** Used selectively on tilted sticker-slab titles, step numbers (`01`..`04`), and status stamps to anchor the pixelated identity without harming table readability.
- **Editorial Headings (`Space Grotesk`, weights 500–700, `letter-spacing: -0.03em`):** Used on section headings and page titles for sharp, compact Indonesian readability.
- **Body (`Plus Jakarta Sans`, weights 400–600, `14px` base, `line-height: 1.6`):** Clean Indonesian UI prose and plain-language anomaly explanations.
- **Tabular Figures & Ledger Codes (`JetBrains Mono`, weights 400–600, `font-variant-numeric: tabular-nums`):** Used exclusively on Rupiah columns (`Rp 450.000`), account codes (`1101`), SHA-256 hashes, and step latency (`42 ms`) so columns align vertically.

---

## 4. Layout & Section Rhythm (R-03, R-05, C-3)

Single cohesive Inertia workspace (`/`) composed of distinct, content-driven bands separated by `16px` monochrome pixel checkerboards:

1. **Compact Sticky Pixel Topbar (`min-h-[64px]`):** Brand pixel mark (`AS` square stamp) + workspace session status (`X-Workspace-ID` short code) + **Plain / Akuntan** mode switch + **Grafit / Kertas** theme switch + **Muat / Reset Demo** action. Collapses cleanly into a mobile-friendly wrapped utility bar with `44px+` tap targets.
2. **Hero Command Band (Asymmetric Split):** Left column holds the tilted broken-white/dark-gray sticker headline (*"Rekonsiliasi Nota & Mutasi Bank, Terkendali Penuh oleh Manusia"*), single primary trigger **"Jalankan Rekonsiliasi Agen"**, and concise 1-line role clarity. Right column holds the live **Workspace Readiness & Period Status Matrix** (real counts from PostgreSQL, zero fake stats).
3. **16px Monochrome Checkerboard Divider (`START` / `ARUS KERJA`):** Pure CSS `repeating-conic-gradient`.
4. **4-Tab Operational Workbench (Keyboard-Accessible Tabs + Direct Anchor Jumps):**
   - **Tab 01: Dokumen & Unggah**: Drag/click dropzone (JPG/PNG/CSV) + document inbox grid showing real thumbnails streamed via `/api/v1/workspaces/{id}/documents/{docId}/file` and status badges.
   - **Tab 02: Jejak Agen (`ReconcilePeriodV1`)**: Live 1.2s short-polling activity rail showing every real tool step (`extract_receipt_ocr`, `normalize_bank_csv`, `query_ledger_duplicates`, `reconcile_and_trace_imbalance`, `stage_proposed_actions`, `finalize_agent_run`), latency in ms, and expandable JSON summary.
   - **Tab 03: Antrean Persetujuan HITL**: Risk-ranked (`HIGH` -> `MEDIUM` -> `LOW`) **Split-Screen Evidence Card**: zoomable receipt proof / bank row on the left; Plain vs. Akuntan explanation, confidence score (`< 85%` flagged `MEDIUM`), editable double-entry IDR lines (`Debit == Credit`), and **Setujui / Ubah & Setujui / Tolak** controls on the right, plus the immutable **Audit Log** table below.
   - **Tab 04: Tutup Buku & SAK EMKM**: Pre-close gate checklist (`0` pending proposals + balanced Trial Balance), **HITL Gate #2** modal (`Setujui & Kunci Tutup Buku`), and all **3 IAI SAK EMKM components**: *Laporan Laba Rugi*, *Laporan Posisi Keuangan (Neraca)*, and *CALK Ringkas*, plus the posted *Buku Besar* entries.

---

## 5. Pixel Component & Motion Rules (R-11, R-12, R-19, R-32)

- **Corners:** `border-radius: 0px` globally (enforced via `.pixel-box` and utility tokens).
- **Hard Pixel Elevation:** Interactive buttons and active evidence panels use `box-shadow: 4px 4px 0 var(--shadow-hard)` with `transform: translate(-2px, -2px)` and `transition-timing-function: steps(3, end)` on hover/active. Static cards sit flat (`box-shadow: none`) so elevation marks real interactivity.
- **Pixel Icons (R-04):** Bespoke crisp `16x16` / `20x20` inline SVG pixel-grid icons (`shape-rendering="crispEdges"`) for document, ledger, warning, check, and zoom controls (zero generic Lucide rounded-stroke imports, zero emojis).
- **Accessibility (R-26, R-32):** All tabs, modal dialogs (closable via `Escape`), zoom toggles, and line editors work via keyboard (`Tab`, `Enter`, `Space`, `Escape`) with a high-contrast `3px solid` `:focus-visible` ring. All data views render explicit empty, loading, and error states (`R-27`).
