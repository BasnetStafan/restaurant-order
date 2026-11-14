//! The staff audit log: an append-only record of who did what
//! on the staff surface (sign-ins, master-data edits, token
//! regeneration). Read back on the dashboard, newest first.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// One audit entry, with the acting staff member's display name
/// joined in for the dashboard list.
#[derive(Debug, Clone, FromRow)]
pub struct AuditEntry {
    /// Surrogate entry ID.
    pub id: i64,
    /// The acting staff ID; null for events with no actor yet
    /// (none in Session 1, kept for later flows).
    pub staff_id: Option<i64>,
    /// The acting staff member's display name, when known.
    pub staff_name: Option<String>,
    /// Dotted action name, for example "staff.login".
    pub action: String,
    /// What the action acted on, for example "menu_item".
    pub target_type: Option<String>,
    /// The acted-on record's ID.
    pub target_id: Option<i64>,
    /// Optional human-readable context (names, never secrets).
    pub detail: Option<String>,
    /// When the action happened.
    pub created_at: DateTime<Utc>,
}
