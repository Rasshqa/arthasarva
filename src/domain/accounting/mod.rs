//! Pure Rust accounting domain (integer i64 IDR math, CSV normalization,
//! SHA-256 deduplication, strict adjacent-digit transposition detection, and
//! 3-component SAK EMKM aggregation). Zero HTTP or database dependencies.

pub mod settlement;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const MAX_STATEMENT_ROWS: usize = 5_000;
pub const OCR_CONFIDENCE_THRESHOLD: f64 = 0.85;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StatementFormat {
    Csv,
    Xlsx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FlowDirection {
    Inflow,
    Outflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DomainAccountCategory {
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DomainNormalBalance {
    Debit,
    Credit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDef {
    pub code: String,
    pub name: String,
    pub category: DomainAccountCategory,
    pub normal_balance: DomainNormalBalance,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankRow {
    pub tx_date: String,
    pub description: String,
    pub amount_idr: i64,
    pub direction: FlowDirection,
    pub fingerprint_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedStatement {
    pub rows: Vec<BankRow>,
    pub skipped_rows: usize,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("Berkas mutasi bank kosong atau tidak memiliki baris transaksi.")]
    EmptyStatement,
    #[error("Format UTF-8 berkas CSV tidak valid.")]
    InvalidUtf8,
    #[error("Header kolom tanggal, keterangan, atau nominal tidak ditemukan pada CSV.")]
    MissingColumns,
    #[error("Jumlah baris mutasi melebihi batas maksimum {0} baris.")]
    TooManyRows(usize),
    #[error("Format XLSX belum didukung oleh parser ringan ini; simpan ulang sebagai CSV.")]
    UnsupportedXlsx,
    #[error("Tidak ada baris transaksi valid yang berhasil dibaca dari mutasi bank.")]
    NoValidRows,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptCandidate {
    pub document_id: String,
    pub vendor: String,
    pub tx_date: String,
    pub amount_idr: i64,
    pub suggested_expense_code: String,
    pub description: String,
    pub confidence_score: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposedLine {
    pub account_code: String,
    pub account_name: Option<String>,
    pub debit_idr: i64,
    pub credit_idr: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DomainProposalType {
    NewEntry,
    Correction,
    DuplicateFlag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DomainRiskLevel {
    Low,
    Medium,
    High,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedProposal {
    pub source_document_id: Option<String>,
    pub bank_row_fingerprint: Option<String>,
    pub proposal_type: DomainProposalType,
    pub risk_level: DomainRiskLevel,
    pub confidence_score: f64,
    pub entry_date: String,
    pub memo: String,
    pub proposed_lines: Vec<ProposedLine>,
    pub anomaly_flags: Vec<String>,
    pub explanation_text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationReport {
    pub matched_bank_fingerprints: Vec<String>,
    pub anomaly_bank_fingerprints: Vec<String>,
    pub proposals: Vec<StagedProposal>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidatedEntry {
    pub lines: Vec<ProposedLine>,
    pub total_debit_idr: i64,
    pub total_credit_idr: i64,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("Jurnal wajib memiliki minimal 2 baris (debit dan kredit).")]
    TooFewLines,
    #[error("Kode akun `{0}` tidak terdaftar pada Bagan Akun SAK EMKM workspace ini.")]
    UnknownAccount(String),
    #[error("Baris jurnal akun `{0}` wajib mengisi tepat satu sisi positif (debit atau kredit saja).")]
    InvalidLineSide(String),
    #[error("Terjadi overflow saat menjumlahkan nominal rupiah jurnal.")]
    ArithmeticOverflow,
    #[error("Jurnal tidak seimbang: Total Debit Rp {debit} != Total Kredit Rp {credit}.")]
    Unbalanced { debit: i64, credit: i64 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostedLine {
    pub account_code: String,
    pub debit_idr: i64,
    pub credit_idr: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodCloseMeta {
    pub workspace_name: String,
    pub period_code: String,
    pub period_status: String,
    pub closed_at: Option<String>,
    pub approved_entries_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementAccountLine {
    pub code: String,
    pub name: String,
    pub balance_idr: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomeStatement {
    pub revenues: Vec<StatementAccountLine>,
    pub expenses: Vec<StatementAccountLine>,
    pub total_revenue_idr: i64,
    pub total_expense_idr: i64,
    pub net_income_idr: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceSheet {
    pub assets: Vec<StatementAccountLine>,
    pub liabilities: Vec<StatementAccountLine>,
    pub equities: Vec<StatementAccountLine>,
    pub current_period_net_income_idr: i64,
    pub total_assets_idr: i64,
    pub total_liabilities_idr: i64,
    pub total_equity_idr: i64,
    pub total_liabilities_and_equity_idr: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalkSummary {
    pub entity_name: String,
    pub accounting_standard: String,
    pub reporting_currency: String,
    pub period_code: String,
    pub period_status: String,
    pub closed_at: Option<String>,
    pub approved_entries_count: usize,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SakEmkmReport {
    pub income_statement: IncomeStatement,
    pub balance_sheet: BalanceSheet,
    pub calk_summary: CalkSummary,
    pub is_balanced: bool,
}

/// Strict adjacent-digit transposition detector (`ARCHITECTURE.md` Section 4.2):
/// Requires `a != b`, `|a - b| % 9 == 0`, identical digit length and multiset,
/// and an exact single adjacent-digit swap (`d[i] <-> d[i+1]`).
pub fn is_transposition_error(a: i64, b: i64) -> bool {
    if a <= 0 || b <= 0 || a == b {
        return false;
    }

    if (a - b).abs() % 9 != 0 {
        return false;
    }

    let sa = a.to_string();
    let sb = b.to_string();
    let ba = sa.as_bytes();
    let bb = sb.as_bytes();

    if ba.len() != bb.len() || ba.len() < 2 {
        return false;
    }

    let diffs: Vec<usize> = (0..ba.len()).filter(|&i| ba[i] != bb[i]).collect();
    if diffs.len() != 2 {
        return false;
    }

    let i = diffs[0];
    let j = diffs[1];
    j == i + 1 && ba[i] == bb[j] && ba[j] == bb[i]
}

pub fn parse_bank_statement(format: StatementFormat, bytes: &[u8]) -> Result<ParsedStatement, ParseError> {
    if format == StatementFormat::Xlsx {
        return Err(ParseError::UnsupportedXlsx);
    }

    let text = std::str::from_utf8(bytes).map_err(|_| ParseError::InvalidUtf8)?;
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(ParseError::EmptyStatement);
    }

    let mut lines = trimmed.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or(ParseError::EmptyStatement)?;
    let delimiter = detect_delimiter(header_line);
    let headers: Vec<String> = split_csv_line(header_line, delimiter)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let date_idx = find_header(&headers, &["tgl", "tanggal", "date"], &[]);
    let desc_idx = find_header(
        &headers,
        &["keterangan", "deskripsi", "uraian", "description", "memo"],
        &date_idx.into_iter().collect::<Vec<_>>(),
    );
    let used: Vec<usize> = date_idx.into_iter().chain(desc_idx).collect();
    let amount_idx = find_header(&headers, &["nominal", "jumlah", "amount", "mutasi"], &used);
    let dir_idx = find_header(&headers, &["tipe", "arah", "jenis", "d/c", "direction", "type"], &used);
    let debit_idx = find_header(&headers, &["debit", "db", "keluar"], &used);
    let credit_idx = find_header(&headers, &["kredit", "credit", "cr", "masuk"], &used);

    let (Some(date_idx), Some(desc_idx)) = (date_idx, desc_idx) else {
        return Err(ParseError::MissingColumns);
    };
    if amount_idx.is_none() && (debit_idx.is_none() || credit_idx.is_none()) {
        return Err(ParseError::MissingColumns);
    }

    let mut rows = Vec::new();
    let mut skipped_rows = 0usize;

    for raw_line in lines {
        if rows.len() >= MAX_STATEMENT_ROWS {
            return Err(ParseError::TooManyRows(MAX_STATEMENT_ROWS));
        }

        let cols = split_csv_line(raw_line, delimiter);
        let raw_date = cols.get(date_idx).map(String::as_str).unwrap_or("").trim();
        let raw_desc = cols.get(desc_idx).map(String::as_str).unwrap_or("").trim();

        let Some(tx_date) = normalize_indonesian_date(raw_date) else {
            skipped_rows += 1;
            continue;
        };

        let parsed_money = if let Some(a_idx) = amount_idx {
            let raw_amt = cols.get(a_idx).map(String::as_str).unwrap_or("");
            let raw_dir = dir_idx.and_then(|idx| cols.get(idx)).map(String::as_str).unwrap_or("");
            parse_idr_amount(raw_amt).map(|amt| {
                let dir = parse_direction(raw_dir, raw_amt);
                (amt, dir)
            })
        } else {
            let d_amt = debit_idx
                .and_then(|i| cols.get(i))
                .and_then(|s| parse_idr_amount(s))
                .unwrap_or(0);
            let c_amt = credit_idx
                .and_then(|i| cols.get(i))
                .and_then(|s| parse_idr_amount(s))
                .unwrap_or(0);
            if d_amt > 0 {
                Some((d_amt, FlowDirection::Outflow))
            } else if c_amt > 0 {
                Some((c_amt, FlowDirection::Inflow))
            } else {
                None
            }
        };

        let Some((amount_idr, direction)) = parsed_money else {
            skipped_rows += 1;
            continue;
        };

        if amount_idr <= 0 {
            skipped_rows += 1;
            continue;
        }

        let description = if raw_desc.is_empty() {
            "Mutasi bank tanpa keterangan".to_owned()
        } else {
            raw_desc.to_owned()
        };

        let fingerprint_hash = compute_bank_fingerprint(&tx_date, direction, amount_idr, &description);

        rows.push(BankRow {
            tx_date,
            description,
            amount_idr,
            direction,
            fingerprint_hash,
        });
    }

    if rows.is_empty() {
        return Err(ParseError::NoValidRows);
    }

    Ok(ParsedStatement { rows, skipped_rows })
}

pub fn reconcile(
    bank_rows: &[BankRow],
    receipts: &[ReceiptCandidate],
    ledger_fingerprints: &[String],
) -> ReconciliationReport {
    let existing_set: HashSet<&str> = ledger_fingerprints.iter().map(String::as_str).collect();
    let mut seen_receipt_keys: HashSet<String> = HashSet::new();
    let mut used_bank_indices: HashSet<usize> = HashSet::new();
    let mut matched_bank_fingerprints = Vec::new();
    let mut anomaly_bank_fingerprints = Vec::new();
    let mut proposals = Vec::new();

    for receipt in receipts {
        let receipt_key = format!(
            "{}|{}|{}",
            normalize_token(&receipt.vendor),
            receipt.tx_date,
            receipt.amount_idr
        );

        let is_duplicate =
            !seen_receipt_keys.insert(receipt_key.clone()) || existing_set.contains(receipt_key.as_str());

        if is_duplicate {
            proposals.push(StagedProposal {
                source_document_id: Some(receipt.document_id.clone()),
                bank_row_fingerprint: None,
                proposal_type: DomainProposalType::DuplicateFlag,
                risk_level: DomainRiskLevel::High,
                confidence_score: receipt.confidence_score,
                entry_date: receipt.tx_date.clone(),
                memo: format!("Duplikat terdeteksi: {} ({})", receipt.vendor, receipt.description),
                proposed_lines: vec![
                    ProposedLine {
                        account_code: receipt.suggested_expense_code.clone(),
                        account_name: None,
                        debit_idr: receipt.amount_idr,
                        credit_idr: 0,
                    },
                    ProposedLine {
                        account_code: "1102".to_owned(),
                        account_name: None,
                        debit_idr: 0,
                        credit_idr: receipt.amount_idr,
                    },
                ],
                anomaly_flags: vec!["DUPLICATE_RECEIPT".to_owned()],
                explanation_text: format!(
                    "Nota {} tanggal {} senilai Rp {} terdeteksi duplikat dengan dokumen sebelumnya. Tolak proposal ini untuk mencegah pencatatan ganda.",
                    receipt.vendor,
                    receipt.tx_date,
                    format_idr(receipt.amount_idr)
                ),
            });
            continue;
        }

        // 1. Try exact match with an unused bank outflow
        let exact_match = bank_rows.iter().enumerate().find(|(idx, row)| {
            !used_bank_indices.contains(idx)
                && row.direction == FlowDirection::Outflow
                && row.amount_idr == receipt.amount_idr
                && dates_within_days(&receipt.tx_date, &row.tx_date, 3)
        });

        if let Some((bank_idx, bank_row)) = exact_match {
            used_bank_indices.insert(bank_idx);
            matched_bank_fingerprints.push(bank_row.fingerprint_hash.clone());

            let low_confidence = receipt.confidence_score < OCR_CONFIDENCE_THRESHOLD;
            let (risk_level, flags, note) = if low_confidence {
                (
                    DomainRiskLevel::Medium,
                    vec!["LOW_OCR_CONFIDENCE".to_owned()],
                    format!(
                        "Cocok dengan mutasi bank ({}), tetapi confidence OCR {:.0}% di bawah ambang 85%. Mohon verifikasi angka pada bukti nota.",
                        bank_row.description,
                        receipt.confidence_score * 100.0
                    ),
                )
            } else {
                (
                    DomainRiskLevel::Low,
                    Vec::new(),
                    format!(
                        "Nota {} cocok persis dengan mutasi bank `{}` senilai Rp {}. Siap dibukukan setelah persetujuan.",
                        receipt.vendor,
                        bank_row.description,
                        format_idr(receipt.amount_idr)
                    ),
                )
            };

            proposals.push(StagedProposal {
                source_document_id: Some(receipt.document_id.clone()),
                bank_row_fingerprint: Some(bank_row.fingerprint_hash.clone()),
                proposal_type: DomainProposalType::NewEntry,
                risk_level,
                confidence_score: receipt.confidence_score,
                entry_date: receipt.tx_date.clone(),
                memo: format!("{} - {}", receipt.vendor, receipt.description),
                proposed_lines: vec![
                    ProposedLine {
                        account_code: receipt.suggested_expense_code.clone(),
                        account_name: None,
                        debit_idr: receipt.amount_idr,
                        credit_idr: 0,
                    },
                    ProposedLine {
                        account_code: "1102".to_owned(),
                        account_name: None,
                        debit_idr: 0,
                        credit_idr: receipt.amount_idr,
                    },
                ],
                anomaly_flags: flags,
                explanation_text: note,
            });
            continue;
        }

        // 2. Try strict adjacent-digit transposition match with unused bank outflow
        let transposition_match = bank_rows.iter().enumerate().find(|(idx, row)| {
            !used_bank_indices.contains(idx)
                && row.direction == FlowDirection::Outflow
                && is_transposition_error(receipt.amount_idr, row.amount_idr)
                && dates_within_days(&receipt.tx_date, &row.tx_date, 3)
        });

        if let Some((bank_idx, bank_row)) = transposition_match {
            used_bank_indices.insert(bank_idx);
            anomaly_bank_fingerprints.push(bank_row.fingerprint_hash.clone());

            proposals.push(StagedProposal {
                source_document_id: Some(receipt.document_id.clone()),
                bank_row_fingerprint: Some(bank_row.fingerprint_hash.clone()),
                proposal_type: DomainProposalType::Correction,
                risk_level: DomainRiskLevel::High,
                confidence_score: receipt.confidence_score.min(0.84),
                entry_date: bank_row.tx_date.clone(),
                memo: format!(
                    "Koreksi selisih tukar digit: {} ({})",
                    receipt.vendor, bank_row.description
                ),
                proposed_lines: vec![
                    ProposedLine {
                        account_code: receipt.suggested_expense_code.clone(),
                        account_name: None,
                        debit_idr: bank_row.amount_idr,
                        credit_idr: 0,
                    },
                    ProposedLine {
                        account_code: "1102".to_owned(),
                        account_name: None,
                        debit_idr: 0,
                        credit_idr: bank_row.amount_idr,
                    },
                ],
                anomaly_flags: vec!["TRANSPOSITION_SWAP".to_owned()],
                explanation_text: format!(
                    "Anomali tukar digit bersebelahan terdeteksi: nota {} terbaca Rp {} sedangkan mutasi bank `{}` mencatat Rp {} (selisih Rp {}, kelipatan 9). Periksa bukti nota lalu pilih Setujui atau Ubah & Setujui.",
                    receipt.vendor,
                    format_idr(receipt.amount_idr),
                    bank_row.description,
                    format_idr(bank_row.amount_idr),
                    format_idr((bank_row.amount_idr - receipt.amount_idr).abs())
                ),
            });
            continue;
        }

        // 3. Cash receipt (no bank mutation): check OCR confidence threshold
        let low_confidence = receipt.confidence_score < OCR_CONFIDENCE_THRESHOLD;
        let (risk_level, flags, explanation_text) = if low_confidence {
            (
                DomainRiskLevel::Medium,
                vec!["LOW_OCR_CONFIDENCE".to_owned()],
                format!(
                    "Nota kontan tulisan tangan {} terbaca Rp {} dengan confidence OCR {:.0}% (< 85%). Wajib diperiksa manusia sebelum masuk buku besar.",
                    receipt.vendor,
                    format_idr(receipt.amount_idr),
                    receipt.confidence_score * 100.0
                ),
            )
        } else {
            (
                DomainRiskLevel::Low,
                Vec::new(),
                format!(
                    "Nota tunai {} senilai Rp {} siap dicatat ke Kas (1101) setelah persetujuan.",
                    receipt.vendor,
                    format_idr(receipt.amount_idr)
                ),
            )
        };

        proposals.push(StagedProposal {
            source_document_id: Some(receipt.document_id.clone()),
            bank_row_fingerprint: None,
            proposal_type: DomainProposalType::NewEntry,
            risk_level,
            confidence_score: receipt.confidence_score,
            entry_date: receipt.tx_date.clone(),
            memo: format!("{} - {}", receipt.vendor, receipt.description),
            proposed_lines: vec![
                ProposedLine {
                    account_code: receipt.suggested_expense_code.clone(),
                    account_name: None,
                    debit_idr: receipt.amount_idr,
                    credit_idr: 0,
                },
                ProposedLine {
                    account_code: "1101".to_owned(),
                    account_name: None,
                    debit_idr: 0,
                    credit_idr: receipt.amount_idr,
                },
            ],
            anomaly_flags: flags,
            explanation_text,
        });
    }

    // 4. Process remaining bank rows (unmatched outflows -> HIGH risk; inflows -> LOW risk revenue)
    for (idx, bank_row) in bank_rows.iter().enumerate() {
        if used_bank_indices.contains(&idx) {
            continue;
        }

        match bank_row.direction {
            FlowDirection::Outflow => {
                anomaly_bank_fingerprints.push(bank_row.fingerprint_hash.clone());
                proposals.push(StagedProposal {
                    source_document_id: None,
                    bank_row_fingerprint: Some(bank_row.fingerprint_hash.clone()),
                    proposal_type: DomainProposalType::NewEntry,
                    risk_level: DomainRiskLevel::High,
                    confidence_score: 0.72,
                    entry_date: bank_row.tx_date.clone(),
                    memo: format!("Mutasi keluar tanpa nota: {}", bank_row.description),
                    proposed_lines: vec![
                        ProposedLine {
                            account_code: "5202".to_owned(),
                            account_name: None,
                            debit_idr: bank_row.amount_idr,
                            credit_idr: 0,
                        },
                        ProposedLine {
                            account_code: "1102".to_owned(),
                            account_name: None,
                            debit_idr: 0,
                            credit_idr: bank_row.amount_idr,
                        },
                    ],
                    anomaly_flags: vec!["UNMATCHED_BANK_OUTFLOW".to_owned()],
                    explanation_text: format!(
                        "Mutasi keluar bank `{}` pada {} senilai Rp {} belum memiliki bukti nota. Verifikasi akun beban (5202) atau unggah nota pendukung sebelum menyetujui.",
                        bank_row.description,
                        bank_row.tx_date,
                        format_idr(bank_row.amount_idr)
                    ),
                });
            }
            FlowDirection::Inflow => {
                matched_bank_fingerprints.push(bank_row.fingerprint_hash.clone());
                proposals.push(StagedProposal {
                    source_document_id: None,
                    bank_row_fingerprint: Some(bank_row.fingerprint_hash.clone()),
                    proposal_type: DomainProposalType::NewEntry,
                    risk_level: DomainRiskLevel::Low,
                    confidence_score: 0.96,
                    entry_date: bank_row.tx_date.clone(),
                    memo: format!("Penerimaan penjualan: {}", bank_row.description),
                    proposed_lines: vec![
                        ProposedLine {
                            account_code: "1102".to_owned(),
                            account_name: None,
                            debit_idr: bank_row.amount_idr,
                            credit_idr: 0,
                        },
                        ProposedLine {
                            account_code: "4101".to_owned(),
                            account_name: None,
                            debit_idr: 0,
                            credit_idr: bank_row.amount_idr,
                        },
                    ],
                    anomaly_flags: Vec::new(),
                    explanation_text: format!(
                        "Mutasi masuk `{}` pada {} senilai Rp {} diklasifikasikan sebagai Pendapatan Penjualan (4101) ke Bank (1102).",
                        bank_row.description,
                        bank_row.tx_date,
                        format_idr(bank_row.amount_idr)
                    ),
                });
            }
        }
    }

    // Sort proposals: HIGH -> MEDIUM -> LOW
    proposals.sort_by_key(|p| match p.risk_level {
        DomainRiskLevel::High => 0,
        DomainRiskLevel::Medium => 1,
        DomainRiskLevel::Low => 2,
    });

    ReconciliationReport {
        matched_bank_fingerprints,
        anomaly_bank_fingerprints,
        proposals,
    }
}

pub fn validate_journal(lines: &[ProposedLine], coa: &[AccountDef]) -> Result<ValidatedEntry, ValidationError> {
    if lines.len() < 2 {
        return Err(ValidationError::TooFewLines);
    }

    let coa_map: HashMap<&str, &AccountDef> = coa.iter().map(|a| (a.code.as_str(), a)).collect();

    let mut total_debit: i64 = 0;
    let mut total_credit: i64 = 0;
    let mut normalized_lines = Vec::with_capacity(lines.len());

    for line in lines {
        let Some(acc) = coa_map.get(line.account_code.as_str()) else {
            return Err(ValidationError::UnknownAccount(line.account_code.clone()));
        };

        let is_debit_only = line.debit_idr > 0 && line.credit_idr == 0;
        let is_credit_only = line.credit_idr > 0 && line.debit_idr == 0;
        if !is_debit_only && !is_credit_only {
            return Err(ValidationError::InvalidLineSide(line.account_code.clone()));
        }

        total_debit = total_debit
            .checked_add(line.debit_idr)
            .ok_or(ValidationError::ArithmeticOverflow)?;
        total_credit = total_credit
            .checked_add(line.credit_idr)
            .ok_or(ValidationError::ArithmeticOverflow)?;

        normalized_lines.push(ProposedLine {
            account_code: acc.code.clone(),
            account_name: Some(acc.name.clone()),
            debit_idr: line.debit_idr,
            credit_idr: line.credit_idr,
        });
    }

    if total_debit != total_credit || total_debit <= 0 {
        return Err(ValidationError::Unbalanced {
            debit: total_debit,
            credit: total_credit,
        });
    }

    Ok(ValidatedEntry {
        lines: normalized_lines,
        total_debit_idr: total_debit,
        total_credit_idr: total_credit,
    })
}

pub fn aggregate_sak_emkm(
    posted_lines: &[PostedLine],
    coa: &[AccountDef],
    period_meta: &PeriodCloseMeta,
) -> SakEmkmReport {
    let mut net_by_code: HashMap<&str, (i64, i64)> = HashMap::new();
    for line in posted_lines {
        let entry = net_by_code.entry(line.account_code.as_str()).or_insert((0, 0));
        entry.0 += line.debit_idr;
        entry.1 += line.credit_idr;
    }

    let mut sorted_coa = coa.to_vec();
    sorted_coa.sort_by(|a, b| a.code.cmp(&b.code));

    let mut assets = Vec::new();
    let mut liabilities = Vec::new();
    let mut equities = Vec::new();
    let mut revenues = Vec::new();
    let mut expenses = Vec::new();

    for acc in &sorted_coa {
        let (debit, credit) = net_by_code.get(acc.code.as_str()).copied().unwrap_or((0, 0));
        if debit == 0 && credit == 0 {
            continue;
        }

        let balance = match acc.normal_balance {
            DomainNormalBalance::Debit => debit - credit,
            DomainNormalBalance::Credit => credit - debit,
        };

        let item = StatementAccountLine {
            code: acc.code.clone(),
            name: acc.name.clone(),
            balance_idr: balance,
        };

        match acc.category {
            DomainAccountCategory::Asset => assets.push(item),
            DomainAccountCategory::Liability => liabilities.push(item),
            DomainAccountCategory::Equity => {
                // Prive Pemilik (normal_balance = Debit) reduces total equity on the balance sheet
                let signed_equity = match acc.normal_balance {
                    DomainNormalBalance::Credit => balance,
                    DomainNormalBalance::Debit => -balance,
                };
                equities.push(StatementAccountLine {
                    code: acc.code.clone(),
                    name: acc.name.clone(),
                    balance_idr: signed_equity,
                });
            }
            DomainAccountCategory::Revenue => revenues.push(item),
            DomainAccountCategory::Expense => expenses.push(item),
        }
    }

    let total_revenue_idr: i64 = revenues.iter().map(|r| r.balance_idr).sum();
    let total_expense_idr: i64 = expenses.iter().map(|e| e.balance_idr).sum();
    let net_income_idr = total_revenue_idr - total_expense_idr;

    let total_assets_idr: i64 = assets.iter().map(|a| a.balance_idr).sum();
    let total_liabilities_idr: i64 = liabilities.iter().map(|l| l.balance_idr).sum();
    let base_equity_idr: i64 = equities.iter().map(|e| e.balance_idr).sum();
    let total_equity_idr = base_equity_idr + net_income_idr;
    let total_liabilities_and_equity_idr = total_liabilities_idr + total_equity_idr;
    let is_balanced = total_assets_idr == total_liabilities_and_equity_idr;

    let mut notes = vec![
        format!(
            "1. Entitas & Standar: Laporan keuangan {} disusun mengacu pada Standar Akuntansi Keuangan Entitas Mikro, Kecil, dan Menengah (SAK EMKM) IAI.",
            period_meta.workspace_name
        ),
        "2. Mata Uang Pelaporan: Seluruh nominal disajikan dalam Rupiah penuh (IDR, integer 64-bit tanpa pembulatan desimal).".to_owned(),
        format!(
            "3. Pengendalian Jurnal: Seluruh {} entri jurnal buku besar pada periode {} bersifat append-only dan telah melalui persetujuan Human-in-the-Loop.",
            period_meta.approved_entries_count, period_meta.period_code
        ),
        format!(
            "4. Ringkasan Posisi: Total Aset Rp {}, Total Liabilitas Rp {}, Total Ekuitas (termasuk Laba/Rugi Berjalan Rp {}) sebesar Rp {}.",
            format_idr(total_assets_idr),
            format_idr(total_liabilities_idr),
            format_idr(net_income_idr),
            format_idr(total_equity_idr)
        ),
    ];

    if let Some(closed_at) = &period_meta.closed_at {
        notes.push(format!(
            "5. Status Tutup Buku: Periode {} telah dikunci (CLOSED) pada {}.",
            period_meta.period_code, closed_at
        ));
    } else {
        notes.push(format!(
            "5. Status Tutup Buku: Periode {} masih berstatus {} (pratinjau laporan berjalan).",
            period_meta.period_code, period_meta.period_status
        ));
    }

    SakEmkmReport {
        income_statement: IncomeStatement {
            revenues,
            expenses,
            total_revenue_idr,
            total_expense_idr,
            net_income_idr,
        },
        balance_sheet: BalanceSheet {
            assets,
            liabilities,
            equities,
            current_period_net_income_idr: net_income_idr,
            total_assets_idr,
            total_liabilities_idr,
            total_equity_idr,
            total_liabilities_and_equity_idr,
        },
        calk_summary: CalkSummary {
            entity_name: period_meta.workspace_name.clone(),
            accounting_standard: "SAK EMKM (Ikatan Akuntan Indonesia)".to_owned(),
            reporting_currency: "IDR (Rupiah penuh)".to_owned(),
            period_code: period_meta.period_code.clone(),
            period_status: period_meta.period_status.clone(),
            closed_at: period_meta.closed_at.clone(),
            approved_entries_count: period_meta.approved_entries_count,
            notes,
        },
        is_balanced,
    }
}

pub fn format_idr(amount: i64) -> String {
    let negative = amount < 0;
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if negative { format!("-{formatted}") } else { formatted }
}

fn detect_delimiter(header: &str) -> char {
    let semicolons = header.matches(';').count();
    let commas = header.matches(',').count();
    let tabs = header.matches('\t').count();
    if semicolons >= commas && semicolons >= tabs && semicolons > 0 {
        ';'
    } else if tabs > commas && tabs > 0 {
        '\t'
    } else {
        ','
    }
}

fn split_csv_line(line: &str, delimiter: char) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            c if c == delimiter && !in_quotes => {
                fields.push(current.trim().to_owned());
                current.clear();
            }
            c => current.push(c),
        }
    }
    fields.push(current.trim().to_owned());
    fields
}

fn find_header(headers: &[String], needles: &[&str], exclude: &[usize]) -> Option<usize> {
    for needle in needles {
        if let Some(pos) = headers
            .iter()
            .enumerate()
            .position(|(idx, h)| !exclude.contains(&idx) && h.contains(needle))
        {
            return Some(pos);
        }
    }
    None
}

pub fn normalize_indonesian_date(raw: &str) -> Option<String> {
    let clean = raw.trim();
    if clean.len() < 8 {
        return None;
    }

    let sep = if clean.contains('/') {
        '/'
    } else if clean.contains('-') {
        '-'
    } else {
        return None;
    };

    let parts: Vec<&str> = clean.split(sep).collect();
    if parts.len() != 3 {
        return None;
    }

    let p0 = parts[0].parse::<u32>().ok()?;
    let p1 = parts[1].parse::<u32>().ok()?;
    let p2 = parts[2].parse::<u32>().ok()?;

    let (year, month, day) = if parts[0].len() == 4 {
        (p0, p1, p2)
    } else {
        let full_year = if p2 < 100 { 2000 + p2 } else { p2 };
        (full_year, p1, p0)
    };

    if !(2000..=2100).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    Some(format!("{year:04}-{month:02}-{day:02}"))
}

pub fn parse_idr_amount(raw: &str) -> Option<i64> {
    let mut s = raw
        .trim()
        .replace("Rp", "")
        .replace("rp", "")
        .replace("IDR", "")
        .replace(",-", "")
        .replace(' ', "");

    if s.starts_with('(') && s.ends_with(')') {
        s = s[1..s.len() - 1].to_owned();
    }
    s = s.trim_start_matches(['+', '-']).to_owned();
    if s.is_empty() {
        return None;
    }

    // Strip decimal cents like `.00` or `,00` at the end
    if let Some(pos) = s.rfind(['.', ',']) {
        let frac = &s[pos + 1..];
        if frac.len() == 2 && frac.chars().all(|c| c.is_ascii_digit()) {
            s.truncate(pos);
        }
    }

    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i64>().ok()
}

fn parse_direction(raw_dir: &str, raw_amount: &str) -> FlowDirection {
    let d = raw_dir.trim().to_ascii_uppercase();
    if matches!(d.as_str(), "CR" | "CREDIT" | "KREDIT" | "MASUK" | "INFLOW" | "C") {
        FlowDirection::Inflow
    } else if matches!(d.as_str(), "DB" | "DEBIT" | "KELUAR" | "OUTFLOW" | "D")
        || raw_amount.trim().starts_with('-')
        || raw_amount.trim().starts_with('(')
    {
        FlowDirection::Outflow
    } else {
        FlowDirection::Inflow
    }
}

fn compute_bank_fingerprint(tx_date: &str, direction: FlowDirection, amount_idr: i64, description: &str) -> String {
    let payload = format!("{tx_date}|{direction:?}|{amount_idr}|{}", normalize_token(description));
    let mut hasher = Sha256::new();
    hasher.update(payload.as_bytes());
    hex::encode(hasher.finalize())
}

fn normalize_token(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn dates_within_days(a: &str, b: &str, max_days: i32) -> bool {
    let Some(da) = date_ordinal(a) else {
        return false;
    };
    let Some(db) = date_ordinal(b) else {
        return false;
    };
    (da - db).abs() <= max_days
}

fn date_ordinal(iso: &str) -> Option<i32> {
    let parts: Vec<&str> = iso.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i32 = parts[0].parse().ok()?;
    let m: i32 = parts[1].parse().ok()?;
    let d: i32 = parts[2].parse().ok()?;
    Some(y * 365 + m * 31 + d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transposition_detector_matches_only_strict_adjacent_swaps() {
        assert!(is_transposition_error(450_000, 540_000));
        assert!(is_transposition_error(540_000, 450_000));
        assert!(is_transposition_error(128_000, 182_000));

        // Ordinary multiples of 9 must NOT trigger false positives
        assert!(!is_transposition_error(450_000, 360_000));
        assert!(!is_transposition_error(500_000, 410_000));
        assert!(!is_transposition_error(100_000, 190_000));

        // Non-adjacent swaps and equal values must NOT match
        assert!(!is_transposition_error(123_456, 321_456));
        assert!(!is_transposition_error(450_000, 450_000));
        assert!(!is_transposition_error(0, 0));
    }

    #[test]
    fn parses_messy_indonesian_bank_csv_into_exact_idr_integers() {
        let csv = "\
Tgl Transaksi;Keterangan Mutasi;Nominal (IDR);Tipe\n\
03/12/2026;TRF TB SUMBER MAKMUR TEPUNG;Rp 540.000,-;DB\n\
2026-12-05;TRF ROASTERY NUSANTARA KOPI;320,000.00;KELUAR\n\
07/12/2026;SETTLEMENT QRIS PENJUALAN;Rp 1.850.000,-;CR\n";

        let parsed = parse_bank_statement(StatementFormat::Csv, csv.as_bytes()).expect("valid messy CSV");

        assert_eq!(parsed.rows.len(), 3);
        assert_eq!(parsed.rows[0].tx_date, "2026-12-03");
        assert_eq!(parsed.rows[0].amount_idr, 540_000);
        assert_eq!(parsed.rows[0].direction, FlowDirection::Outflow);

        assert_eq!(parsed.rows[1].tx_date, "2026-12-05");
        assert_eq!(parsed.rows[1].amount_idr, 320_000);
        assert_eq!(parsed.rows[1].direction, FlowDirection::Outflow);

        assert_eq!(parsed.rows[2].tx_date, "2026-12-07");
        assert_eq!(parsed.rows[2].amount_idr, 1_850_000);
        assert_eq!(parsed.rows[2].direction, FlowDirection::Inflow);
    }

    #[test]
    fn reconciles_all_four_planted_anomalies_and_ranks_risk() {
        let csv = "\
Tgl Transaksi;Keterangan Mutasi;Nominal (IDR);Tipe\n\
03/12/2026;TRF TB SUMBER MAKMUR TEPUNG;Rp 540.000,-;DB\n\
2026-12-05;TRF ROASTERY NUSANTARA KOPI;320,000.00;KELUAR\n\
08-12-2026;TRF BIAYA KEMASAN BOX KUE;Rp 275.000;DB\n";
        let bank = parse_bank_statement(StatementFormat::Csv, csv.as_bytes()).unwrap();

        let receipts = vec![
            ReceiptCandidate {
                document_id: "doc-1".into(),
                vendor: "TB Sumber Makmur".into(),
                tx_date: "2026-12-03".into(),
                amount_idr: 450_000,
                suggested_expense_code: "5101".into(),
                description: "Tepung & mentega".into(),
                confidence_score: 0.96,
            },
            ReceiptCandidate {
                document_id: "doc-2".into(),
                vendor: "Roastery Nusantara".into(),
                tx_date: "2026-12-05".into(),
                amount_idr: 320_000,
                suggested_expense_code: "5101".into(),
                description: "Kopi arabika".into(),
                confidence_score: 0.97,
            },
            ReceiptCandidate {
                document_id: "doc-3".into(),
                vendor: "Roastery Nusantara".into(),
                tx_date: "2026-12-05".into(),
                amount_idr: 320_000,
                suggested_expense_code: "5101".into(),
                description: "Kopi arabika duplikat".into(),
                confidence_score: 0.95,
            },
            ReceiptCandidate {
                document_id: "doc-4".into(),
                vendor: "Toko Kelontong Jaya".into(),
                tx_date: "2026-12-08".into(),
                amount_idr: 185_000,
                suggested_expense_code: "5101".into(),
                description: "Nota tulisan tangan".into(),
                confidence_score: 0.78,
            },
        ];

        let report = reconcile(&bank.rows, &receipts, &[]);
        assert_eq!(report.proposals.len(), 5);

        let flags: Vec<&str> = report
            .proposals
            .iter()
            .flat_map(|p| p.anomaly_flags.iter().map(String::as_str))
            .collect();

        assert!(flags.contains(&"TRANSPOSITION_SWAP"));
        assert!(flags.contains(&"DUPLICATE_RECEIPT"));
        assert!(flags.contains(&"LOW_OCR_CONFIDENCE"));
        assert!(flags.contains(&"UNMATCHED_BANK_OUTFLOW"));

        // Verify HIGH risk comes before MEDIUM and LOW
        assert_eq!(report.proposals[0].risk_level, DomainRiskLevel::High);
        assert_eq!(report.proposals.last().unwrap().risk_level, DomainRiskLevel::Low);
    }

    #[test]
    fn validates_double_entry_and_aggregates_balanced_three_component_sak_emkm() {
        let coa = vec![
            AccountDef {
                code: "1101".into(),
                name: "Kas".into(),
                category: DomainAccountCategory::Asset,
                normal_balance: DomainNormalBalance::Debit,
            },
            AccountDef {
                code: "1102".into(),
                name: "Bank".into(),
                category: DomainAccountCategory::Asset,
                normal_balance: DomainNormalBalance::Debit,
            },
            AccountDef {
                code: "3101".into(),
                name: "Modal Pemilik".into(),
                category: DomainAccountCategory::Equity,
                normal_balance: DomainNormalBalance::Credit,
            },
            AccountDef {
                code: "4101".into(),
                name: "Pendapatan Penjualan".into(),
                category: DomainAccountCategory::Revenue,
                normal_balance: DomainNormalBalance::Credit,
            },
            AccountDef {
                code: "5101".into(),
                name: "Beban Bahan Baku".into(),
                category: DomainAccountCategory::Expense,
                normal_balance: DomainNormalBalance::Debit,
            },
        ];

        let bad = validate_journal(
            &[
                ProposedLine {
                    account_code: "5101".into(),
                    account_name: None,
                    debit_idr: 450_000,
                    credit_idr: 0,
                },
                ProposedLine {
                    account_code: "1102".into(),
                    account_name: None,
                    debit_idr: 0,
                    credit_idr: 540_000,
                },
            ],
            &coa,
        );
        assert!(matches!(bad, Err(ValidationError::Unbalanced { .. })));

        let posted = vec![
            PostedLine {
                account_code: "1101".into(),
                debit_idr: 5_000_000,
                credit_idr: 0,
            },
            PostedLine {
                account_code: "1102".into(),
                debit_idr: 10_000_000,
                credit_idr: 0,
            },
            PostedLine {
                account_code: "3101".into(),
                debit_idr: 0,
                credit_idr: 15_000_000,
            },
            PostedLine {
                account_code: "1102".into(),
                debit_idr: 2_000_000,
                credit_idr: 0,
            },
            PostedLine {
                account_code: "4101".into(),
                debit_idr: 0,
                credit_idr: 2_000_000,
            },
            PostedLine {
                account_code: "5101".into(),
                debit_idr: 500_000,
                credit_idr: 0,
            },
            PostedLine {
                account_code: "1102".into(),
                debit_idr: 0,
                credit_idr: 500_000,
            },
        ];

        let report = aggregate_sak_emkm(
            &posted,
            &coa,
            &PeriodCloseMeta {
                workspace_name: "Toko Kue & Kopi Nusantara".into(),
                period_code: "2026-12".into(),
                period_status: "CLOSED".into(),
                closed_at: Some("2026-12-31T23:59:00Z".into()),
                approved_entries_count: 3,
            },
        );

        assert!(report.is_balanced);
        assert_eq!(report.income_statement.net_income_idr, 1_500_000);
        assert_eq!(report.balance_sheet.total_assets_idr, 16_500_000);
        assert_eq!(report.balance_sheet.total_liabilities_and_equity_idr, 16_500_000);
        assert!(report.calk_summary.notes.len() >= 5);
    }
}
