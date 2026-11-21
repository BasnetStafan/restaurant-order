//! The staff dashboard: master-data counts and the most
//! recent audit activity.

use axum::extract::State;
use axum::response::Response;
use sqlx::PgPool;

use crate::controllers::render;
use crate::repositories::{audit_repository, menu_repository, table_repository};
use crate::session::CurrentStaff;
use crate::views::staff::dashboard::{AuditRow, DashboardTemplate};
use crate::views::staff::jst_text;

/// Renders the dashboard.
pub async fn dashboard(State(pool): State<PgPool>, CurrentStaff(staff): CurrentStaff) -> Response {
    let categories = match menu_repository::list_categories(&pool).await {
        Ok(categories) => categories,
        Err(e) => return super::server_error("dashboard category load failed", &e),
    };
    let item_count = match menu_repository::count_items(&pool).await {
        Ok(count) => count,
        Err(e) => return super::server_error("dashboard item count failed", &e),
    };
    let table_count = match table_repository::count_tables(&pool).await {
        Ok(count) => count,
        Err(e) => return super::server_error("dashboard table count failed", &e),
    };
    let audit_entries = match audit_repository::list_recent(&pool, 10).await {
        Ok(entries) => entries,
        Err(e) => return super::server_error("dashboard audit load failed", &e),
    };
    let audit_rows = audit_entries
        .into_iter()
        .map(|entry| AuditRow {
            time_text: jst_text(entry.created_at),
            staff_name: entry.staff_name.unwrap_or_else(|| "-".to_string()),
            action: entry.action,
            target_text: match (entry.target_type, entry.target_id) {
                (Some(kind), Some(id)) => format!("{kind} #{id}"),
                (Some(kind), None) => kind,
                _ => String::new(),
            },
            detail: entry.detail.unwrap_or_default(),
        })
        .collect();
    render(DashboardTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        staff_name: staff.display_name,
        nav: "dashboard",
        category_count: categories.len() as i64,
        item_count,
        table_count,
        audit_rows,
        today_text: crate::models::jst::jst_today()
            .format("%A, %B %-d, %Y")
            .to_string(),
    })
}
