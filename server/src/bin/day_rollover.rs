//! Runs one day-rollover pass now (DV-6, workbook
//! spec-alignment §9.1) and prints what it changed. With
//! `--dry-run` the pass is rolled back: it prints what a
//! real pass would do and changes nothing. The server runs
//! the same pass on its own every five minutes; the suites
//! use this command instead of waiting for the timer.
//! Run with the app's environment loaded, e.g.
//! `scripts/day_rollover.sh [--dry-run]`.

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dry_run = std::env::args().any(|arg| arg == "--dry-run");
    let pool = app::db::init_pool().await?;
    let counts = app::services::day_rollover::run_pass(&pool, !dry_run)
        .await
        .map_err(|e| format!("day rollover failed: {e:?}"))?;
    println!(
        "{} day rollover: {}",
        if dry_run { "DRY RUN" } else { "APPLIED" },
        counts.detail()
    );
    Ok(())
}
