mod sak_emkm_coa;

use laravel::db::seeder;

pub use sak_emkm_coa::{
    GOLDEN_TEMPLATE_DEMO_TOKEN, SAK_EMKM_COA, StandardAccountSpec, sak_emkm_coa, seed_coa_for_workspace,
};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    sak_emkm_coa().await
}
