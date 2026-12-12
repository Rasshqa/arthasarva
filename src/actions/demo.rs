use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use laravel::str::{self, Uuid};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::config::services::WorkspaceDemo;
use crate::http::api::sha256_hex;
use crate::models::{
    Account, AccountingPeriod, DocumentStatus, DocumentType, JournalEntry, JournalLine, SourceDocument, Workspace,
};
use crate::seeders;
use crate::services::connectors;

pub const DEFAULT_DEMO_PERIOD_CODE: &str = "2026-12";
pub const DEFAULT_DEMO_WORKSPACE_NAME: &str = "Toko Kue & Kopi Nusantara (Data Sintetis)";

#[derive(Clone, Copy, Debug)]
pub struct GoldenReceiptFixture {
    pub filename: &'static str,
    pub vendor: &'static str,
    pub tx_date: &'static str,
    pub amount_idr: i64,
    pub account_code: &'static str,
    pub description: &'static str,
    pub confidence_score: f64,
    pub seed_byte: u8,
}

pub const GOLDEN_RECEIPTS: &[GoldenReceiptFixture] = &[
    GoldenReceiptFixture {
        filename: "nota-01-tepung-mentega.png",
        vendor: "TB Sumber Makmur",
        tx_date: "2026-12-03",
        amount_idr: 450_000,
        account_code: "5101",
        description: "Pembelian tepung terigu protein tinggi & mentega 15 kg",
        confidence_score: 0.96,
        seed_byte: 11,
    },
    GoldenReceiptFixture {
        filename: "nota-02-kopi-arabika.png",
        vendor: "Roastery Nusantara",
        tx_date: "2026-12-05",
        amount_idr: 320_000,
        account_code: "5101",
        description: "Biji kopi arabika house blend 4 kg",
        confidence_score: 0.97,
        seed_byte: 22,
    },
    GoldenReceiptFixture {
        filename: "nota-03-kopi-duplikat.png",
        vendor: "Roastery Nusantara",
        tx_date: "2026-12-05",
        amount_idr: 320_000,
        account_code: "5101",
        description: "Biji kopi arabika house blend 4 kg (foto ulang nota)",
        confidence_score: 0.95,
        seed_byte: 33,
    },
    GoldenReceiptFixture {
        filename: "nota-04-nota-kontan-gula.png",
        vendor: "Toko Kelontong Jaya",
        tx_date: "2026-12-08",
        amount_idr: 185_000,
        account_code: "5101",
        description: "Nota kontan tulisan tangan gula pasir & susu UHT",
        confidence_score: 0.78,
        seed_byte: 44,
    },
];

pub const GOLDEN_BANK_CSV: &str = "\
Tgl Transaksi;Keterangan Mutasi;Nominal (IDR);Tipe\n\
03/12/2026;TRF TB SUMBER MAKMUR TEPUNG;Rp 540.000,-;DB\n\
2026-12-05;TRF ROASTERY NUSANTARA KOPI;320,000.00;KELUAR\n\
07/12/2026;SETTLEMENT QRIS PENJUALAN HARIAN;Rp 1.850.000,-;CR\n\
08-12-2026;TRF BIAYA KEMASAN BOX KUE;Rp 275.000;DB\n\
2026-12-10;SETTLEMENT QRIS PENJUALAN WEEKEND;Rp 2.400.000;MASUK\n";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapResult {
    pub workspace_id: Uuid,
    pub name: String,
    pub is_demo: bool,
    pub period_id: Uuid,
    pub period_code: String,
    pub expires_at: Option<String>,
    pub documents_count: usize,
    pub created: bool,
}

pub fn golden_receipt_by_sha256(hash: &str) -> Option<&'static GoldenReceiptFixture> {
    GOLDEN_RECEIPTS
        .iter()
        .find(|fixture| sha256_hex(&build_synthetic_receipt_png(fixture.seed_byte)) == hash)
}

pub async fn bootstrap_demo_workspace(workspace_id: Uuid) -> laravel::Result<BootstrapResult> {
    if let Some(existing) = Workspace::find(workspace_id).await? {
        let now: Timestamp = laravel::now().into();
        let is_expired = existing.expires_at.is_some_and(|expires_at| expires_at <= now);

        if !is_expired {
            let period = ensure_default_period(existing.id).await?;
            let documents_count = SourceDocument::query()
                .filter(SourceDocument::workspace_id.eq(existing.id))
                .count()
                .await? as usize;

            return Ok(BootstrapResult {
                workspace_id: existing.id,
                name: existing.name,
                is_demo: existing.is_demo,
                period_id: period.id,
                period_code: period.period_code,
                expires_at: existing.expires_at.map(|ts| ts.to_string()),
                documents_count,
                created: false,
            });
        }

        delete_workspace_data(existing.id).await?;
    }

    let ttl_hours = laravel::config().section::<WorkspaceDemo>().ttl_hours;
    let expires_at: Timestamp = (laravel::now() + (ttl_hours as i64).hours()).into();

    let workspace = create!(Workspace {
        id: workspace_id,
        name: DEFAULT_DEMO_WORKSPACE_NAME,
        is_demo: true,
        expires_at,
    })
    .await?;

    seeders::seed_coa_for_workspace(workspace.id).await?;
    let period = ensure_default_period(workspace.id).await?;
    seed_opening_balance_entry(workspace.id, period.id).await?;
    connectors::ensure_workspace_connections(workspace.id).await?;
    let documents_count = seed_golden_documents(workspace.id).await?;

    Ok(BootstrapResult {
        workspace_id: workspace.id,
        name: workspace.name,
        is_demo: workspace.is_demo,
        period_id: period.id,
        period_code: period.period_code,
        expires_at: workspace.expires_at.map(|ts| ts.to_string()),
        documents_count,
        created: true,
    })
}

pub async fn reset_demo_workspace(workspace_id: Uuid) -> laravel::Result<BootstrapResult> {
    if Workspace::find(workspace_id).await?.is_some() {
        delete_workspace_data(workspace_id).await?;
    }

    bootstrap_demo_workspace(workspace_id).await
}

pub async fn cleanup_expired_demo_workspaces() -> laravel::Result<usize> {
    let now: Timestamp = laravel::now().into();
    let expired = Workspace::query()
        .filter(Workspace::is_demo.eq(true) & Workspace::expires_at.lt(now))
        .get()
        .await?;

    let mut removed = 0usize;
    for ws in expired {
        delete_workspace_data(ws.id).await?;
        removed += 1;
    }

    Ok(removed)
}

async fn delete_workspace_data(workspace_id: Uuid) -> laravel::Result<()> {
    // Delete journal_entries first because period_id and account_id use RESTRICT on delete...
    db::query!("DELETE FROM journal_entries WHERE workspace_id = {workspace_id}")
        .statement()
        .await?;
    db::query!("DELETE FROM workspaces WHERE id = {workspace_id}")
        .statement()
        .await?;

    if let Ok(disk) = storage::disk("uploads") {
        let _ = disk.delete_directory(&workspace_id.to_string()).await;
    }

    Ok(())
}

async fn ensure_default_period(workspace_id: Uuid) -> laravel::Result<AccountingPeriod> {
    if let Some(period) = AccountingPeriod::query()
        .filter(
            AccountingPeriod::workspace_id.eq(workspace_id)
                & AccountingPeriod::period_code.eq(DEFAULT_DEMO_PERIOD_CODE),
        )
        .first()
        .await?
    {
        return Ok(period);
    }

    create!(AccountingPeriod {
        workspace_id,
        period_code: DEFAULT_DEMO_PERIOD_CODE,
    })
    .await
}

async fn seed_opening_balance_entry(workspace_id: Uuid, period_id: Uuid) -> laravel::Result<()> {
    let accounts = Account::query()
        .filter(Account::workspace_id.eq(workspace_id))
        .get()
        .await?;

    let find_account = |code: &str| accounts.iter().find(|acc| acc.code == code).map(|acc| acc.id);

    let (Some(kas), Some(bank), Some(peralatan), Some(modal)) = (
        find_account("1101"),
        find_account("1102"),
        find_account("1201"),
        find_account("3101"),
    ) else {
        return Ok(());
    };

    let entry = create!(JournalEntry {
        workspace_id,
        period_id,
        entry_date: Date::new(2026, 12, 1).expect("valid date"),
        memo: "Saldo awal pembukaan periode Desember 2026 (Toko Kue & Kopi Nusantara)",
        total_debit_idr: 25_000_000,
        total_credit_idr: 25_000_000,
    })
    .await?;

    create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: kas,
        debit_idr: 5_000_000,
        credit_idr: 0,
    })
    .await?;
    create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: bank,
        debit_idr: 12_000_000,
        credit_idr: 0,
    })
    .await?;
    create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: peralatan,
        debit_idr: 8_000_000,
        credit_idr: 0,
    })
    .await?;
    create!(JournalLine {
        journal_entry_id: entry.id,
        account_id: modal,
        debit_idr: 0,
        credit_idr: 25_000_000,
    })
    .await?;

    Ok(())
}

async fn seed_golden_documents(workspace_id: Uuid) -> laravel::Result<usize> {
    let disk = storage::disk("uploads")?;
    let mut count = 0usize;

    for fixture in GOLDEN_RECEIPTS {
        let bytes = build_synthetic_receipt_png(fixture.seed_byte);
        let hash = sha256_hex(&bytes);
        let doc_id = str::uuid();
        let storage_key = format!("{workspace_id}/{doc_id}.png");

        disk.put(&storage_key, bytes).await?;

        create!(SourceDocument {
            id: doc_id,
            workspace_id,
            doc_type: DocumentType::ReceiptImage,
            storage_key,
            sha256_hash: hash,
            status: DocumentStatus::Uploaded,
            extracted_payload: serde_json::json!({
                "filename": fixture.filename,
                "syntheticGolden": true
            }),
        })
        .await?;

        count += 1;
    }

    let csv_bytes = GOLDEN_BANK_CSV.as_bytes().to_vec();
    let csv_hash = sha256_hex(&csv_bytes);
    let csv_doc_id = str::uuid();
    let csv_key = format!("{workspace_id}/{csv_doc_id}.csv");

    disk.put(&csv_key, csv_bytes).await?;

    create!(SourceDocument {
        id: csv_doc_id,
        workspace_id,
        doc_type: DocumentType::BankCsv,
        storage_key: csv_key,
        sha256_hash: csv_hash,
        status: DocumentStatus::Uploaded,
        extracted_payload: serde_json::json!({
            "filename": "mutasi-bank-bca-2026-12.csv",
            "syntheticGolden": true
        }),
    })
    .await?;

    count += 1;
    Ok(count)
}

/// Generates a deterministic, browser-renderable monochrome receipt PNG (160x200 RGB)
/// with distinct pixel patterns per `seed_byte` so each synthetic receipt has a unique SHA-256.
pub fn build_synthetic_receipt_png(seed_byte: u8) -> Vec<u8> {
    const WIDTH: u32 = 160;
    const HEIGHT: u32 = 200;

    let mut raw = Vec::with_capacity((HEIGHT as usize) * (1 + (WIDTH as usize) * 3));
    for y in 0..HEIGHT {
        raw.push(0u8); // filter type None
        for x in 0..WIDTH {
            let is_border = !(4..WIDTH - 4).contains(&x) || !(4..HEIGHT - 4).contains(&y);
            let is_header = (12..26).contains(&y) && (14..WIDTH - 14).contains(&x);
            let is_rule = (y == 34 || y == 150 || y == 176) && (12..WIDTH - 12).contains(&x);
            let line_band = (48..140).contains(&y)
                && (y % 16) < 6
                && (16..(WIDTH - 20 - ((y + u32::from(seed_byte) * 7) % 36))).contains(&x);
            let total_bar = (158..168).contains(&y) && (72..WIDTH - 16).contains(&x);
            let stamp_bit =
                (182..190).contains(&y) && (16..56).contains(&x) && ((x / 4 + u32::from(seed_byte)) % 2 == 0);

            let (r, g, b) = if is_border || is_header || total_bar {
                (28u8, 28u8, 28u8)
            } else if is_rule || line_band || stamp_bit {
                (72u8, 72u8, 72u8)
            } else {
                (244u8, 243u8, 238u8)
            };
            raw.extend_from_slice(&[r, g, b]);
        }
    }

    encode_uncompressed_png(WIDTH, HEIGHT, &raw)
}

fn encode_uncompressed_png(width: u32, height: u32, raw_scanlines: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // color type RGB
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_png_chunk(&mut out, b"IHDR", &ihdr);

    // Wrap raw scanlines in valid stored-block zlib stream
    let mut zlib = Vec::with_capacity(raw_scanlines.len() + 64);
    zlib.push(0x78);
    zlib.push(0x01);

    let chunks = raw_scanlines.chunks(65_535);
    let total_chunks = chunks.len();
    for (idx, chunk) in chunks.enumerate() {
        let is_last = idx + 1 == total_chunks;
        zlib.push(if is_last { 0x01 } else { 0x00 });
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }

    let adler = adler32(raw_scanlines);
    zlib.extend_from_slice(&adler.to_be_bytes());
    write_png_chunk(&mut out, b"IDAT", &zlib);
    write_png_chunk(&mut out, b"IEND", &[]);

    out
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
