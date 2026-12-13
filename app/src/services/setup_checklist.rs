//! UX-M2: the branch setup checklist (owner answers UQ4-1,
//! UQ4-2, 2026-12-12; workbook W4-31..37).
//!
//! Seven steps, each read from the data it describes, so a
//! step is done the moment the work is done wherever it was
//! done. The one stored thing is a step marked "not
//! applicable" (`setup_checklist_marks`, migration 59),
//! which counts as done and can be undone.

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::staff::{
    PERMISSION_CONTENT, PERMISSION_MENU, PERMISSION_SETTINGS, PERMISSION_TABLES, StaffIdentity,
};

/// The steps in their display order: key, the page that
/// fixes it, the permission that page requires.
pub const STEPS: &[(&str, &str, &str)] = &[
    ("shop", "/admin/content/shop", PERMISSION_CONTENT),
    ("invoice", "/admin/content/shop", PERMISSION_CONTENT),
    ("day_start", "/admin/content/shop", PERMISSION_CONTENT),
    ("printers", "/admin/printers", PERMISSION_SETTINGS),
    ("menu", "/admin/items", PERMISSION_MENU),
    ("tables", "/admin/tables", PERMISSION_TABLES),
    ("staff", "/admin/staff", PERMISSION_SETTINGS),
];

/// Whether `step` is one of the seven.
pub fn is_step(step: &str) -> bool {
    STEPS.iter().any(|(key, _, _)| *key == step)
}

/// The permission that fixes `step` (None for an unknown
/// step).
pub fn permission_for(step: &str) -> Option<&'static str> {
    STEPS
        .iter()
        .find(|(key, _, _)| *key == step)
        .map(|(_, _, permission)| *permission)
}

/// One step's state for a branch.
#[derive(Debug, Clone)]
pub struct StepState {
    /// The step key (see [`STEPS`]).
    pub key: &'static str,
    /// The page that fixes it.
    pub href: &'static str,
    /// The data says it is done.
    pub done: bool,
    /// Marked not applicable for this branch.
    pub not_applicable: bool,
    /// The viewing account holds the permission that fixes it.
    pub can_fix: bool,
}

impl StepState {
    /// Done, or marked not applicable: either way, settled.
    pub fn settled(&self) -> bool {
        self.done || self.not_applicable
    }
}

/// Reads every step's state for `branch_id`, as `staff`
/// sees it.
pub async fn load(
    pool: &PgPool,
    branch_id: i64,
    staff: &StaffIdentity,
) -> Result<Vec<StepState>, AppError> {
    let (shop, invoice, day_start, printers, menu, tables, staff_count): (
        bool,
        bool,
        bool,
        bool,
        bool,
        bool,
        i64,
    ) = sqlx::query_as(
        "SELECT \
           COALESCE((SELECT btrim(shop_name) <> '' AND btrim(address) <> '' AND btrim(phone) <> '' \
                     FROM shop_profile WHERE branch_id = $1), false), \
           COALESCE((SELECT btrim(invoice_registration_number) <> '' \
                     FROM shop_profile WHERE branch_id = $1), false), \
           COALESCE((SELECT updated_by IS NOT NULL FROM shop_profile WHERE branch_id = $1), false), \
           EXISTS (SELECT 1 FROM print_jobs WHERE branch_id = $1 AND kind = 'test' AND status = 'printed'), \
           EXISTS (SELECT 1 FROM menu_items WHERE branch_id = $1 AND is_active), \
           EXISTS (SELECT 1 FROM dining_tables WHERE branch_id = $1 AND is_active), \
           (SELECT count(*) FROM staff s WHERE s.is_active AND ( \
                s.home_branch_id = $1 OR s.role IN ('owner', 'super_admin') \
                OR (s.role = 'administrator' AND EXISTS ( \
                    SELECT 1 FROM staff_branches sb WHERE sb.staff_id = s.id AND sb.branch_id = $1))))",
    )
    .bind(branch_id)
    .fetch_one(pool)
    .await?;
    let marks: Vec<String> =
        sqlx::query_scalar("SELECT step FROM setup_checklist_marks WHERE branch_id = $1")
            .bind(branch_id)
            .fetch_all(pool)
            .await?;
    let done = [
        shop,
        invoice,
        day_start,
        printers,
        menu,
        tables,
        staff_count >= 2,
    ];
    Ok(STEPS
        .iter()
        .zip(done)
        .map(|((key, href, permission), done)| StepState {
            key,
            href,
            done,
            not_applicable: marks.iter().any(|m| m == key),
            can_fix: staff.has_permission(permission),
        })
        .collect())
}

/// Whether the Home card shows: some step is open and the
/// account can fix at least one open step (W4-34, W4-35).
pub fn show_on_home(steps: &[StepState]) -> bool {
    steps.iter().any(|s| !s.settled() && s.can_fix)
}

/// Marks `step` not applicable for the branch. True when the
/// mark is new.
pub async fn mark_not_applicable(
    pool: &PgPool,
    branch_id: i64,
    step: &str,
    staff_id: i64,
) -> Result<bool, AppError> {
    let inserted = sqlx::query(
        "INSERT INTO setup_checklist_marks (branch_id, step, marked_by) VALUES ($1, $2, $3) \
         ON CONFLICT (branch_id, step) DO NOTHING",
    )
    .bind(branch_id)
    .bind(step)
    .bind(staff_id)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(inserted == 1)
}

/// Removes a "not applicable" mark. True when one was there.
pub async fn unmark(pool: &PgPool, branch_id: i64, step: &str) -> Result<bool, AppError> {
    let removed =
        sqlx::query("DELETE FROM setup_checklist_marks WHERE branch_id = $1 AND step = $2")
            .bind(branch_id)
            .bind(step)
            .execute(pool)
            .await?
            .rows_affected();
    Ok(removed == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(done: bool, na: bool, can_fix: bool) -> StepState {
        StepState {
            key: "shop",
            href: "/",
            done,
            not_applicable: na,
            can_fix,
        }
    }

    #[test]
    fn home_card_needs_an_open_step_the_viewer_can_fix() {
        assert!(!show_on_home(&[
            step(true, false, true),
            step(false, true, true)
        ]));
        assert!(!show_on_home(&[step(false, false, false)]));
        assert!(show_on_home(&[
            step(false, false, false),
            step(false, false, true)
        ]));
    }

    #[test]
    fn steps_are_known_and_permissioned() {
        assert_eq!(STEPS.len(), 7);
        assert!(is_step("invoice") && !is_step("nope"));
        assert_eq!(permission_for("printers"), Some(PERMISSION_SETTINGS));
    }
}
