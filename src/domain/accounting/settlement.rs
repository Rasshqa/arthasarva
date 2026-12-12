//! Pure Rust obligation-to-cash liquidity matcher and SHA-256-sealed
//! payment & DJP e-Billing batch file generator. Zero HTTP or DB dependencies.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceAccountSnapshot {
    pub account_code: String,
    pub account_name: String,
    pub balance_idr: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObligationCandidate {
    pub id: String,
    pub source_system: String,
    pub external_ref: String,
    pub category: String,
    pub counterparty_name: String,
    pub tax_code: Option<String>,
    pub billing_code: Option<String>,
    pub due_date: String,
    pub amount_idr: i64,
    pub debit_account_code: String,
    pub credit_account_code: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObligationMatchOutcome {
    MatchedSufficient,
    TightBuffer,
    Shortfall,
    DuplicateFlag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BatchLiquidityStatus {
    Sufficient,
    TightBuffer,
    Shortfall,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchedObligationItem {
    pub obligation_id: String,
    pub external_ref: String,
    pub match_outcome: ObligationMatchOutcome,
    pub allocated_account_code: String,
    pub remaining_cash_after_idr: i64,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiquidityMatchSummary {
    pub pre_balance_idr: i64,
    pub total_obligation_idr: i64,
    pub post_balance_idr: i64,
    pub minimum_reserve_idr: i64,
    pub liquidity_status: BatchLiquidityStatus,
    pub payable_ids: Vec<String>,
    pub items: Vec<MatchedObligationItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentBatchArtifacts {
    pub batch_code: String,
    pub csv_payload: String,
    pub iso20022_xml: String,
    pub tax_ebilling_json: serde_json::Value,
    pub bundle_sha256: String,
    pub total_amount_idr: i64,
    pub obligation_count: usize,
}

pub fn match_obligations_to_cash(
    balances: &[BalanceAccountSnapshot],
    obligations: &[ObligationCandidate],
    minimum_reserve_idr: i64,
) -> LiquidityMatchSummary {
    let mut account_map: HashMap<String, i64> = HashMap::new();
    let mut total_liquid_cash_idr: i64 = 0;

    for snap in balances {
        if snap.account_code == "1101" || snap.account_code == "1102" {
            let safe_bal = snap.balance_idr.max(0);
            *account_map.entry(snap.account_code.clone()).or_insert(0) += safe_bal;
            total_liquid_cash_idr += safe_bal;
        }
    }

    let mut seen_refs: HashSet<String> = HashSet::new();
    let mut seen_fingerprints: HashSet<(String, String, i64)> = HashSet::new();
    let mut running_cash_idr = total_liquid_cash_idr;
    let mut total_payable_idr: i64 = 0;
    let mut payable_ids = Vec::new();
    let mut items = Vec::with_capacity(obligations.len());
    let mut has_shortfall = false;
    let mut has_tight_buffer = false;

    for ob in obligations {
        let ref_key = ob.external_ref.trim().to_ascii_lowercase();
        let fingerprint = (
            ob.counterparty_name.trim().to_ascii_lowercase(),
            ob.due_date.trim().to_owned(),
            ob.amount_idr,
        );

        if !seen_refs.insert(ref_key) || !seen_fingerprints.insert(fingerprint) {
            items.push(MatchedObligationItem {
                obligation_id: ob.id.clone(),
                external_ref: ob.external_ref.clone(),
                match_outcome: ObligationMatchOutcome::DuplicateFlag,
                allocated_account_code: ob.credit_account_code.clone(),
                remaining_cash_after_idr: running_cash_idr,
                note: "Potensi tagihan ganda terdeteksi pada lawan transaksi, tanggal, dan nominal yang sama."
                    .to_owned(),
            });
            continue;
        }

        let target_account = if account_map.contains_key(&ob.credit_account_code) {
            ob.credit_account_code.clone()
        } else {
            "1102".to_owned()
        };

        let next_cash = running_cash_idr.saturating_sub(ob.amount_idr);
        running_cash_idr = next_cash;
        total_payable_idr = total_payable_idr.saturating_add(ob.amount_idr);
        payable_ids.push(ob.id.clone());

        let (outcome, note) = if next_cash < 0 {
            has_shortfall = true;
            (
                ObligationMatchOutcome::Shortfall,
                format!(
                    "Saldo kas/bank kurang sebesar Rp {} setelah kewajiban ini.",
                    (-next_cash)
                ),
            )
        } else if next_cash < minimum_reserve_idr {
            has_tight_buffer = true;
            (
                ObligationMatchOutcome::TightBuffer,
                format!(
                    "Saldo mencukupi, namun sisa kas (Rp {next_cash}) di bawah batas cadangan minimum (Rp {minimum_reserve_idr})."
                ),
            )
        } else {
            (
                ObligationMatchOutcome::MatchedSufficient,
                format!("Saldo {target_account} mencukupi; sisa kas aman Rp {next_cash}."),
            )
        };

        items.push(MatchedObligationItem {
            obligation_id: ob.id.clone(),
            external_ref: ob.external_ref.clone(),
            match_outcome: outcome,
            allocated_account_code: target_account,
            remaining_cash_after_idr: next_cash,
            note,
        });
    }

    let liquidity_status = if has_shortfall || running_cash_idr < 0 {
        BatchLiquidityStatus::Shortfall
    } else if has_tight_buffer {
        BatchLiquidityStatus::TightBuffer
    } else {
        BatchLiquidityStatus::Sufficient
    };

    LiquidityMatchSummary {
        pre_balance_idr: total_liquid_cash_idr,
        total_obligation_idr: total_payable_idr,
        post_balance_idr: total_liquid_cash_idr.saturating_sub(total_payable_idr),
        minimum_reserve_idr,
        liquidity_status,
        payable_ids,
        items,
    }
}

pub fn build_payment_batch_artifacts(
    batch_code: &str,
    workspace_name: &str,
    obligations: &[&ObligationCandidate],
    liquidity: &LiquidityMatchSummary,
) -> PaymentBatchArtifacts {
    let mut csv = String::from(
        "external_ref,source_system,category,counterparty_name,tax_code,billing_code,due_date,amount_idr,debit_account,credit_account\n",
    );

    let mut total_amount_idr: i64 = 0;
    let mut total_tax_idr: i64 = 0;
    let mut total_finance_idr: i64 = 0;
    let mut tax_entries = Vec::new();
    let mut obligation_ids = Vec::with_capacity(obligations.len());
    let mut xml_txs = String::new();

    for ob in obligations {
        obligation_ids.push(ob.id.clone());
        total_amount_idr = total_amount_idr.saturating_add(ob.amount_idr);
        if ob.source_system == "TAX_PORTAL" {
            total_tax_idr = total_tax_idr.saturating_add(ob.amount_idr);
            tax_entries.push(json!({
                "externalRef": ob.external_ref,
                "category": ob.category,
                "counterpartyName": ob.counterparty_name,
                "taxCode": ob.tax_code,
                "billingCode": ob.billing_code,
                "dueDate": ob.due_date,
                "amountIdr": ob.amount_idr,
            }));
        } else {
            total_finance_idr = total_finance_idr.saturating_add(ob.amount_idr);
        }

        let _ = writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{},{}",
            csv_cell(&ob.external_ref),
            csv_cell(&ob.source_system),
            csv_cell(&ob.category),
            csv_cell(&ob.counterparty_name),
            csv_cell(ob.tax_code.as_deref().unwrap_or("")),
            csv_cell(ob.billing_code.as_deref().unwrap_or("")),
            csv_cell(&ob.due_date),
            ob.amount_idr,
            csv_cell(&ob.debit_account_code),
            csv_cell(&ob.credit_account_code),
        );

        let billing_note = ob
            .billing_code
            .as_deref()
            .map(|b| format!(" [Billing:{b}]"))
            .unwrap_or_default();
        let _ = writeln!(
            xml_txs,
            "      <CdtTrfTxInf>\n        <PmtId><EndToEndId>{}</EndToEndId></PmtId>\n        <Amt><InstdAmt Ccy=\"IDR\">{}</InstdAmt></Amt>\n        <Cdtr><Nm>{}</Nm></Cdtr>\n        <RmtInf><Ustrd>{}{} Due {}</Ustrd></RmtInf>\n      </CdtTrfTxInf>",
            xml_escape(&ob.external_ref),
            ob.amount_idr,
            xml_escape(&ob.counterparty_name),
            xml_escape(&ob.category),
            xml_escape(&billing_note),
            xml_escape(&ob.due_date),
        );
    }

    let iso20022_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:pain.001.001.03\">\n  <CstmrCdtTrfInitn>\n    <GrpHdr>\n      <MsgId>{}</MsgId>\n      <NbOfTxs>{}</NbOfTxs>\n      <CtrlSum>{}</CtrlSum>\n      <InitgPty><Nm>{}</Nm></InitgPty>\n    </GrpHdr>\n    <PmtInf>\n      <PmtInfId>{}-PMT</PmtInfId>\n      <PmtMtd>TRF</PmtMtd>\n      <ReqdExctnDt>{}</ReqdExctnDt>\n{}    </PmtInf>\n  </CstmrCdtTrfInitn>\n</Document>\n",
        xml_escape(batch_code),
        obligations.len(),
        total_amount_idr,
        xml_escape(workspace_name),
        xml_escape(batch_code),
        obligations.first().map(|o| o.due_date.as_str()).unwrap_or("2026-12-20"),
        xml_txs
    );

    let tax_ebilling_json = json!({
        "batchCode": batch_code,
        "workspaceName": workspace_name,
        "obligationIds": obligation_ids,
        "preBalanceIdr": liquidity.pre_balance_idr,
        "totalAmountIdr": total_amount_idr,
        "postBalanceIdr": liquidity.post_balance_idr,
        "totalTaxIdr": total_tax_idr,
        "totalFinanceIdr": total_finance_idr,
        "taxObligations": tax_entries,
    });

    let bundle_sha256 = compute_bundle_sha256(batch_code, &csv, &iso20022_xml, &tax_ebilling_json);

    PaymentBatchArtifacts {
        batch_code: batch_code.to_owned(),
        csv_payload: csv,
        iso20022_xml,
        tax_ebilling_json,
        bundle_sha256,
        total_amount_idr,
        obligation_count: obligations.len(),
    }
}

pub fn compute_bundle_sha256(
    batch_code: &str,
    csv_payload: &str,
    iso20022_xml: &str,
    tax_ebilling_json: &serde_json::Value,
) -> String {
    let serialized_json = canonical_json_string(tax_ebilling_json);
    let mut hasher = Sha256::new();
    for part in [batch_code, csv_payload, iso20022_xml, &serialized_json] {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hex::encode(hasher.finalize())
}

fn canonical_json_string(value: &serde_json::Value) -> String {
    let mut out = String::new();
    append_canonical_json(value, &mut out);
    out
}

fn append_canonical_json(value: &serde_json::Value, out: &mut String) {
    match value {
        serde_json::Value::Object(map) => {
            let mut entries: Vec<(&String, &serde_json::Value)> = map.iter().collect();
            entries.sort_by_key(|(a, _)| *a);
            out.push('{');
            for (idx, (k, v)) in entries.into_iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).unwrap_or_default());
                out.push(':');
                append_canonical_json(v, out);
            }
            out.push('}');
        }
        serde_json::Value::Array(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                append_canonical_json(item, out);
            }
            out.push(']');
        }
        _ => {
            out.push_str(&serde_json::to_string(value).unwrap_or_default());
        }
    }
}

pub fn verify_bundle_sha256(
    expected_sha256: &str,
    batch_code: &str,
    csv_payload: &str,
    iso20022_xml: &str,
    tax_ebilling_json: &serde_json::Value,
) -> bool {
    let computed = compute_bundle_sha256(batch_code, csv_payload, iso20022_xml, tax_ebilling_json);
    computed == expected_sha256
}

fn csv_cell(raw: &str) -> String {
    if raw.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", raw.replace('"', "\"\""))
    } else {
        raw.to_owned()
    }
}

fn xml_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_balances(cash_idr: i64, bank_idr: i64) -> Vec<BalanceAccountSnapshot> {
        vec![
            BalanceAccountSnapshot {
                account_code: "1101".into(),
                account_name: "Kas".into(),
                balance_idr: cash_idr,
            },
            BalanceAccountSnapshot {
                account_code: "1102".into(),
                account_name: "Bank".into(),
                balance_idr: bank_idr,
            },
        ]
    }

    fn sample_obligation(
        id: &str,
        ext_ref: &str,
        counterparty: &str,
        amount: i64,
        is_tax: bool,
    ) -> ObligationCandidate {
        ObligationCandidate {
            id: id.into(),
            source_system: if is_tax {
                "TAX_PORTAL".into()
            } else {
                "FINANCE_ERP".into()
            },
            external_ref: ext_ref.into(),
            category: if is_tax { "TAX_PPH21".into() } else { "VENDOR_AP".into() },
            counterparty_name: counterparty.into(),
            tax_code: if is_tax { Some("411121-100".into()) } else { None },
            billing_code: if is_tax { Some("820261200012345".into()) } else { None },
            due_date: "2026-12-20".into(),
            amount_idr: amount,
            debit_account_code: if is_tax { "2103".into() } else { "2101".into() },
            credit_account_code: "1102".into(),
        }
    }

    #[test]
    fn matches_obligations_and_detects_shortfall_tight_buffer_and_duplicates() {
        let balances = sample_balances(2_000_000, 10_000_000);
        let obligations = vec![
            sample_obligation("1", "ERP-001", "PT Tepung Jaya", 4_000_000, false),
            sample_obligation("2", "ERP-002", "PT Tepung Jaya", 4_000_000, false),
            sample_obligation("3", "DJP-PPH21", "Kas Negara DJP", 6_500_000, true),
        ];

        let summary = match_obligations_to_cash(&balances, &obligations, 2_000_000);
        assert_eq!(summary.pre_balance_idr, 12_000_000);
        assert_eq!(summary.total_obligation_idr, 10_500_000);
        assert_eq!(summary.post_balance_idr, 1_500_000);
        assert_eq!(summary.liquidity_status, BatchLiquidityStatus::TightBuffer);
        assert_eq!(
            summary.items[0].match_outcome,
            ObligationMatchOutcome::MatchedSufficient
        );
        assert_eq!(summary.items[1].match_outcome, ObligationMatchOutcome::DuplicateFlag);
        assert_eq!(summary.items[2].match_outcome, ObligationMatchOutcome::TightBuffer);

        let low_cash = sample_balances(0, 5_000_000);
        let shortfall_summary = match_obligations_to_cash(&low_cash, &obligations, 1_000_000);
        assert_eq!(shortfall_summary.liquidity_status, BatchLiquidityStatus::Shortfall);
        assert_eq!(
            shortfall_summary.items[2].match_outcome,
            ObligationMatchOutcome::Shortfall
        );
    }

    #[test]
    fn payment_batch_artifacts_escape_xml_and_verify_sha256_integrity() {
        let balances = sample_balances(1_000_000, 15_000_000);
        let ob1 = sample_obligation("1", "ERP-INV-1", "CV Kopi & Roti", 2_500_000, false);
        let ob2 = sample_obligation("2", "DJP-21-DEC", "Direktorat Jenderal Pajak", 750_000, true);
        let summary = match_obligations_to_cash(&balances, &[ob1.clone(), ob2.clone()], 1_000_000);

        let batch =
            build_payment_batch_artifacts("BATCH-202612-001", "Toko Kue & Kopi Nusantara", &[&ob1, &ob2], &summary);

        assert_eq!(batch.total_amount_idr, 3_250_000);
        assert_eq!(batch.obligation_count, 2);
        assert!(batch.iso20022_xml.contains("CV Kopi &amp; Roti"));
        assert!(batch.csv_payload.contains("820261200012345"));
        assert!(verify_bundle_sha256(
            &batch.bundle_sha256,
            &batch.batch_code,
            &batch.csv_payload,
            &batch.iso20022_xml,
            &batch.tax_ebilling_json,
        ));

        let tampered_csv = batch.csv_payload.replace("2500000", "2500001");
        assert!(!verify_bundle_sha256(
            &batch.bundle_sha256,
            &batch.batch_code,
            &tampered_csv,
            &batch.iso20022_xml,
            &batch.tax_ebilling_json,
        ));
    }
}
