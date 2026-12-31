//! Dining tables for the dine-in QR flow.
//!
//! Each table's QR code carries an unguessable token; only its
//! SHA-256 hash is stored, so a database read never yields a
//! usable ordering link. The raw token is shown to staff exactly
//! once, at creation and at regeneration.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// One dining table. The token hash is deliberately not part of
/// this shape: nothing outside the repository needs it.
#[derive(Debug, Clone, FromRow)]
pub struct DiningTable {
    /// Surrogate table ID.
    pub id: i64,
    /// The branch this row belongs to (W1).
    pub branch_id: i64,
    /// Human label printed on the QR stand (for example "T1").
    pub label: String,
    /// Inactive tables refuse new ordering sessions.
    pub is_active: bool,
    /// The table's place in the billing floor order:
    /// staff arrange the tiles on the billing screen
    /// and the arrangement is the branch's floor.
    pub floor_order: i32,
    /// How many guests the table seats; None when not
    /// recorded (Part B).
    pub seats: Option<i32>,
    /// When the current QR stopped working because the visit's
    /// bill was paid; None while it works.
    pub qr_retired_at: Option<DateTime<Utc>>,
    /// Row creation time.
    pub created_at: DateTime<Utc>,
    /// Last update time, maintained by the shared trigger.
    pub updated_at: DateTime<Utc>,
}
