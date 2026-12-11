mod inspire;

use laravel::schedule::{self, Schedule};

use crate::actions::demo::cleanup_expired_demo_workspaces;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.call(run_demo_cleanup).every_fifteen_minutes();
}

async fn run_demo_cleanup() -> laravel::Result<()> {
    let removed = cleanup_expired_demo_workspaces().await?;
    tracing::info!(removed, "Cleaned up expired demo workspaces");
    Ok(())
}
