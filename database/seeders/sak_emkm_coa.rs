use laravel::db::seeder;
use laravel::model::{create, row};
use laravel::str::Uuid;

use crate::models::{Account, AccountCategory, NormalBalance, Workspace};

pub const GOLDEN_TEMPLATE_DEMO_TOKEN: &str = "golden-template-sak-emkm";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandardAccountSpec {
    pub code: &'static str,
    pub name: &'static str,
    pub category: AccountCategory,
    pub normal_balance: NormalBalance,
}

pub const SAK_EMKM_COA: &[StandardAccountSpec] = &[
    StandardAccountSpec {
        code: "1101",
        name: "Kas",
        category: AccountCategory::Asset,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "1102",
        name: "Bank",
        category: AccountCategory::Asset,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "1103",
        name: "Piutang Usaha",
        category: AccountCategory::Asset,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "1104",
        name: "Persediaan Barang & Bahan Baku",
        category: AccountCategory::Asset,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "1105",
        name: "Perlengkapan Usaha",
        category: AccountCategory::Asset,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "1201",
        name: "Peralatan Usaha",
        category: AccountCategory::Asset,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "2101",
        name: "Utang Usaha",
        category: AccountCategory::Liability,
        normal_balance: NormalBalance::Credit,
    },
    StandardAccountSpec {
        code: "2102",
        name: "Utang Bank & Pembiayaan",
        category: AccountCategory::Liability,
        normal_balance: NormalBalance::Credit,
    },
    StandardAccountSpec {
        code: "2103",
        name: "Utang Pajak (PPh & PPN)",
        category: AccountCategory::Liability,
        normal_balance: NormalBalance::Credit,
    },
    StandardAccountSpec {
        code: "3101",
        name: "Modal Pemilik",
        category: AccountCategory::Equity,
        normal_balance: NormalBalance::Credit,
    },
    StandardAccountSpec {
        code: "3102",
        name: "Prive Pemilik",
        category: AccountCategory::Equity,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "4101",
        name: "Pendapatan Penjualan",
        category: AccountCategory::Revenue,
        normal_balance: NormalBalance::Credit,
    },
    StandardAccountSpec {
        code: "5101",
        name: "Beban Bahan Baku & HPP",
        category: AccountCategory::Expense,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "5201",
        name: "Beban Gaji & Upah",
        category: AccountCategory::Expense,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "5202",
        name: "Beban Operasional & Utilitas",
        category: AccountCategory::Expense,
        normal_balance: NormalBalance::Debit,
    },
    StandardAccountSpec {
        code: "5203",
        name: "Beban Sewa & Pemeliharaan",
        category: AccountCategory::Expense,
        normal_balance: NormalBalance::Debit,
    },
];

pub async fn seed_coa_for_workspace(workspace_id: Uuid) -> laravel::Result<usize> {
    let rows = SAK_EMKM_COA.iter().map(|spec| {
        row!(Account {
            workspace_id,
            code: spec.code,
            name: spec.name,
            category: spec.category,
            normal_balance: spec.normal_balance,
        })
    });

    Account::upsert(
        rows,
        (Account::workspace_id, Account::code),
        (Account::name, Account::category, Account::normal_balance),
    )
    .await?;

    Ok(SAK_EMKM_COA.len())
}

#[seeder(without_events)]
pub async fn sak_emkm_coa() -> laravel::Result<()> {
    let workspace = match Workspace::query()
        .filter(Workspace::demo_token.eq(GOLDEN_TEMPLATE_DEMO_TOKEN))
        .first()
        .await?
    {
        Some(existing) => existing,
        None => {
            create!(Workspace {
                name: "Toko Kue & Kopi Nusantara (Template SAK EMKM)",
                is_demo: true,
                demo_token: GOLDEN_TEMPLATE_DEMO_TOKEN,
            })
            .await?
        }
    };

    seed_coa_for_workspace(workspace.id).await?;

    Ok(())
}
