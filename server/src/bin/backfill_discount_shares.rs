//! One-off history backfill for saved bill-discount shares
//! (workbook spec-alignment §6.3, "History and rollback").
//!
//! Dry run by default: prints what would be written and
//! changes nothing. Pass `--apply` to write it. Z-closed
//! business dates are never touched (owner decision WQ-3).
//! Run with the app's environment loaded, e.g.
//! `scripts/backfill_discount_shares.sh [--apply]`.

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let apply = std::env::args().any(|arg| arg == "--apply");
    let pool = app::db::init_pool().await?;
    let report = app::services::discount_shares::backfill(&pool, apply)
        .await
        .map_err(|e| format!("backfill failed: {e:?}"))?;
    println!(
        "{} discount-share backfill",
        if apply { "APPLIED" } else { "DRY RUN" }
    );
    for line in &report.lines {
        println!("  {line}");
    }
    println!(
        "takeout orders: {}, sessions: {}, share rows: {}, share total: {} yen, \
         sessions skipped (Z-closed): {}",
        report.takeout_orders,
        report.sessions,
        report.share_rows,
        report.share_yen,
        report.skipped_closed
    );
    Ok(())
}
