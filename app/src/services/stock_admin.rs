//! Manual stock adjustments (W6, workbook STOCK
//! section 5): the staff-facing set / add / subtract /
//! waste / stop-tracking actions behind the items list
//! and the item editor's stock section. Every adjustment
//! is one transaction — the level write and its ledger
//! movement land together — and the controller adds the
//! audit row. Sales and restores never pass through
//! here; they ride their order transactions.

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::error::AppError;
use crate::repositories::stock_repository;

/// What the staff member asked for, parsed from the
/// adjustment form by the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockAction {
    /// Set the level (starts tracking on an untracked
    /// item).
    Set,
    /// Add units (a delivery, a recount up).
    Add,
    /// Remove units as a correction.
    Subtract,
    /// Remove units as waste (damaged, expired,
    /// dropped): same arithmetic as Subtract, its own
    /// ledger kind so reports can tell them apart.
    Waste,
    /// Stop tracking: the level becomes NULL.
    Stop,
}

/// The outcome of one adjustment, for the audit detail
/// and the caller's redirect.
pub struct Adjustment {
    /// The signed ledger delta that was written.
    pub delta: i64,
    /// The ledger kind written ('adjust' or 'waste').
    pub kind: &'static str,
    /// The resulting level (None = now untracked).
    pub new_level: Option<i64>,
    /// The level before the adjustment (None = was
    /// untracked): the stop-tracking audit line names
    /// what the count was when tracking ended.
    pub previous_level: Option<i64>,
    /// The item's stamps before and after the write, so the
    /// form open beside the stock section stays valid.
    pub stamps: (DateTime<Utc>, DateTime<Utc>),
}

/// Applies one adjustment. `quantity` is the form's
/// number (the set level, or the units to add/remove);
/// it is ignored for Stop. Refusals are Conflicts with
/// staff-readable messages: a missing reason, a
/// subtract on an untracked item, a subtract that would
/// drive the count negative, a non-positive quantity.
pub async fn adjust_stock(
    pool: &PgPool,
    branch_id: i64,
    item_id: i64,
    staff_id: i64,
    action: StockAction,
    quantity: i64,
    reason: &str,
) -> Result<Adjustment, AppError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_a_stock_adjustment_needs_a
                .to_string(),
        ));
    }
    if action != StockAction::Stop && quantity < 0 {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_quantity_must_be_0_or
                .to_string(),
        ));
    }
    if matches!(
        action,
        StockAction::Add | StockAction::Subtract | StockAction::Waste
    ) && quantity == 0
    {
        return Err(AppError::Conflict(
            crate::staff_text::current()
                .msg_quantity_must_be_at_least
                .to_string(),
        ));
    }
    let mut tx = pool.begin().await?;
    // The item row, locked: adjustments serialise with
    // placements' conditional decrements on this row.
    let Some((item_branch, current, before)) =
        stock_repository::lock_item_stock(&mut tx, item_id).await?
    else {
        return Err(AppError::NotFound);
    };
    if item_branch != branch_id {
        // An item of another branch reads as absent (W1).
        return Err(AppError::NotFound);
    }
    let (new_level, delta, kind) = match action {
        StockAction::Set => (
            Some(quantity),
            quantity.saturating_sub(current.unwrap_or(0)),
            "adjust",
        ),
        StockAction::Add => match current {
            Some(level) => (Some(level.saturating_add(quantity)), quantity, "adjust"),
            None => {
                return Err(AppError::Conflict(
                    crate::staff_text::current()
                        .msg_this_item_is_not_tracked
                        .to_string(),
                ));
            }
        },
        StockAction::Subtract | StockAction::Waste => match current {
            Some(level) if level >= quantity => (
                Some(level - quantity),
                -quantity,
                if action == StockAction::Waste {
                    "waste"
                } else {
                    "adjust"
                },
            ),
            Some(_) => {
                return Err(AppError::Conflict(crate::staff_text::current().fill2(
                    crate::staff_text::current().msg_only_in_stock_cannot_remove,
                    current.unwrap_or(0),
                    quantity,
                )));
            }
            None => {
                return Err(AppError::Conflict(
                    crate::staff_text::current()
                        .msg_this_item_is_not_tracked_2
                        .to_string(),
                ));
            }
        },
        StockAction::Stop => (None, 0, "adjust"),
    };
    // The stop-tracking movement's note carries the
    // level at stop, so the ledger alone can answer
    // "what did we last count" (workbook section 5).
    let note = if action == StockAction::Stop {
        format!("{reason} (stopped tracking at {})", current.unwrap_or(0))
    } else {
        reason.to_string()
    };
    let after = stock_repository::write_stock_level(&mut tx, item_id, new_level).await?;
    stock_repository::insert_movement(
        &mut tx,
        item_id,
        branch_id,
        delta,
        kind,
        Some(&note),
        None,
        Some(staff_id),
    )
    .await?;
    tx.commit().await?;
    Ok(Adjustment {
        delta,
        kind,
        new_level,
        previous_level: current,
        stamps: (before, after),
    })
}
