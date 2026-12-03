//! The staff dashboard: the admin home menu — an
//! AirREGI-style grid of tiles into every section the
//! signed-in staff member may open. The analytics home
//! is a later workstream (W4); this landing is the menu.

use axum::extract::State;
use axum::response::Response;
use chrono::Days;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::models::staff::{
    PERMISSION_ORDER_UPDATE, PERMISSION_REGISTER_ADMIN, PERMISSION_REPORTS, PERMISSION_SETTINGS,
};
use crate::pricing::display_price;
use crate::repositories::dashboard_repository as dash_repo;
use crate::repositories::report_repository as repo;
use crate::repositories::staff_call_repository;
use crate::services::register_service;
use crate::session::CurrentStaff;
use crate::views::staff::dashboard::{
    AlertRow, AnalyticsTemplate, DashMethodRow, DashboardTemplate, HomeTile, PopularRow, RecentRow,
    build_chart, duration_text,
};

/// One home tile (see `HomeTile`).
fn tile(
    href: &'static str,
    label: &'static str,
    description: &'static str,
    icon: &'static str,
) -> HomeTile {
    HomeTile {
        href,
        label: label.to_string(),
        description: description.to_string(),
        icon,
    }
}

/// Renders the dashboard: the tiles follow the sections'
/// own gates — the two order entries and Held receipts
/// ride the register's order_update gate, Register cash
/// and Checks & closing ride the register pages'
/// register_admin gate, Staff and Printer settings ride
/// settings, and since W2 every other tile rides its
/// section's own permission (Orders the board's any-of
/// gate, Billing billing, Tables tables, Sales reports
/// reports, Products and Categories menu, Shop settings
/// content) — a tile never leads to a refusal page,
/// exactly as the sidebar shows them.
pub async fn dashboard(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    _headers: axum::http::HeaderMap,
    _search: Option<String>,
) -> Response {
    let locale = crate::session::staff_locale(&session).await;
    let text = crate::staff_text::texts(locale);
    let can_order = staff.has_permission(PERMISSION_ORDER_UPDATE);
    let access = crate::views::staff::NavAccess::from_identity(&staff);
    let can_settings = staff.has_permission(PERMISSION_SETTINGS);
    let can_register_admin = staff.has_permission(PERMISSION_REGISTER_ADMIN);
    let mut tiles: Vec<HomeTile> = Vec::new();
    if can_order {
        tiles.push(tile(
            "/admin/counter-entry?mode=dine_in",
            text.tile_order_tables_label,
            text.tile_order_tables_desc,
            "tables",
        ));
        tiles.push(tile(
            "/admin/counter-entry?mode=takeout",
            text.tile_order_counter_label,
            text.tile_order_counter_desc,
            "counter",
        ));
    }
    if access.reports {
        tiles.push(tile(
            "/admin/dashboard",
            text.tile_dashboard_label,
            text.tile_dashboard_desc,
            "dashboard",
        ));
    }
    if access.orders {
        tiles.push(tile(
            "/admin/orders",
            text.tile_orders_label,
            text.tile_orders_desc,
            "orders",
        ));
    }
    if access.kitchen {
        tiles.push(tile(
            "/admin/kitchen",
            text.tile_kitchen_label,
            text.tile_kitchen_desc,
            "kitchen",
        ));
    }
    if access.service {
        tiles.push(tile(
            "/admin/service",
            text.tile_service_label,
            text.tile_service_desc,
            "service",
        ));
    }
    if can_order {
        tiles.push(tile(
            "/admin/counter-entry/drafts",
            text.tile_held_label,
            text.tile_held_desc,
            "held",
        ));
    }
    if access.tables {
        tiles.push(tile(
            "/admin/tables",
            text.tile_tables_label,
            text.tile_tables_desc,
            "tables_qr",
        ));
    }
    if access.billing {
        tiles.push(tile(
            "/admin/billing",
            text.tile_billing_label,
            text.tile_billing_desc,
            "billing",
        ));
    }
    if can_register_admin {
        tiles.push(tile(
            "/admin/register/cash",
            text.tile_cash_label,
            text.tile_cash_desc,
            "cash",
        ));
        tiles.push(tile(
            "/admin/register/closing",
            text.tile_closing_label,
            text.tile_closing_desc,
            "closing",
        ));
    }
    if access.reports {
        tiles.push(tile(
            "/admin/reports",
            text.tile_reports_label,
            text.tile_reports_desc,
            "reports",
        ));
    }
    if access.menu {
        tiles.push(tile(
            "/admin/items",
            text.tile_products_label,
            text.tile_products_desc,
            "products",
        ));
        tiles.push(tile(
            "/admin/categories",
            text.tile_categories_label,
            text.tile_categories_desc,
            "categories",
        ));
        tiles.push(tile(
            "/admin/options",
            text.nav_options,
            text.tile_options_desc,
            "options",
        ));
    }
    if can_settings {
        tiles.push(tile(
            "/admin/branches",
            text.nav_branches,
            text.tile_branches_desc,
            "branches",
        ));
        tiles.push(tile(
            "/admin/staff",
            text.tile_staff_label,
            text.tile_staff_desc,
            "staff",
        ));
        tiles.push(tile(
            "/admin/staff/sessions",
            text.nav_active_sessions,
            text.tile_sessions_desc,
            "sessions",
        ));
        tiles.push(tile(
            "/admin/printers",
            text.tile_printers_label,
            text.tile_printers_desc,
            "printer",
        ));
    }
    if access.content {
        tiles.push(tile(
            "/admin/content/shop",
            text.tile_shop_label,
            text.tile_shop_desc,
            "shop",
        ));
        tiles.push(tile(
            "/admin/content/notices",
            text.nav_notices,
            text.tile_notices_desc,
            "notices",
        ));
        tiles.push(tile(
            "/admin/content/pages",
            text.nav_pages,
            text.tile_pages_desc,
            "pages",
        ));
    }
    // The audit log closes the settings group, as in the
    // sidebar (Directive #3 parity: it carries no gate
    // there, so it carries none here).
    tiles.push(tile(
        "/admin/audit",
        text.nav_audit_log,
        text.tile_audit_desc,
        "audit",
    ));
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    render(DashboardTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        can_counter_entry: can_order,
        can_settings,
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name,
        nav: "dashboard",
        branch_id,
        branches,
        tiles,
        today_text: crate::staff_text::format_today(locale),
    })
}

/// GET /admin/dashboard — the analytics dashboard (W4,
/// WORKBOOK_DASHBOARD): today's figures from the closing's
/// own daily summary and the reports repository, the 14-day
/// net-sales chart, popular items and categories, table
/// occupancy, operational alerts and the recent orders.
/// Gate: the reports permission, read fresh from the
/// account row on every request (the reports screens'
/// pattern) — sales figures are sensitive, so a role
/// without `reports` never sees this page, its home tile
/// or its sidebar entry.
pub async fn analytics(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    let locale = crate::session::staff_locale(&session).await;
    let text = crate::staff_text::texts(locale);
    match crate::services::staff_auth::has_permission(&pool, staff.id, PERMISSION_REPORTS).await {
        Ok(true) => {}
        Ok(false) => {
            return super::forbidden(text.dash_forbidden_title, text.dash_forbidden_body);
        }
        Err(e) => return super::server_error("dashboard permission check failed", &e),
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let branch_name = branches
        .iter()
        .find(|b| b.id == branch_id)
        .map(|b| b.name.clone())
        .unwrap_or_default();
    let today = match repo::current_business_date(&pool, branch_id).await {
        Ok(date) => date,
        Err(e) => return super::server_error("dashboard business date failed", &e),
    };
    let summary = match register_service::daily_summary(&pool, branch_id, today).await {
        Ok(summary) => summary,
        Err(e) => return super::server_error("dashboard daily summary failed", &e),
    };
    let refund_totals = match repo::day_refund_totals(&pool, branch_id, today).await {
        Ok(totals) => totals,
        Err(e) => return super::server_error("dashboard refund totals failed", &e),
    };
    let method_totals = match repo::day_payments_by_method(&pool, branch_id, today).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("dashboard payment methods failed", &e),
    };
    let count_of = |method: &str| {
        method_totals
            .iter()
            .find(|row| row.method == method)
            .map(|row| row.payment_count)
            .unwrap_or(0)
    };
    let mut method_rows: Vec<DashMethodRow> = Vec::new();
    for (label, amount, count) in [
        (
            text.dash_method_cash,
            summary.cash_sales_yen,
            count_of("cash"),
        ),
        (
            text.dash_method_card,
            summary.card_sales_yen,
            count_of("card_external"),
        ),
        (
            text.dash_method_komoju,
            summary.komoju_sales_yen,
            count_of("komoju"),
        ),
    ] {
        if count > 0 {
            method_rows.push(DashMethodRow {
                label: label.to_string(),
                amount_text: display_price(amount),
                count,
            });
        }
    }
    let counts = match dash_repo::status_counts(&pool, branch_id, today).await {
        Ok(counts) => counts,
        Err(e) => return super::server_error("dashboard status counts failed", &e),
    };
    let active_staff = match dash_repo::active_staff_count(&pool).await {
        Ok(count) => count,
        Err(e) => return super::server_error("dashboard staff count failed", &e),
    };
    let from = today.checked_sub_days(Days::new(27)).unwrap_or(today);
    let days = match repo::range_days(&pool, branch_id, from, today).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("dashboard range days failed", &e),
    };
    let split = days.len().saturating_sub(14);
    let (prev_days, last_days) = days.split_at(split);
    let prev_total: i64 = prev_days.iter().map(|d| d.net_yen).sum();
    let last_total: i64 = last_days.iter().map(|d| d.net_yen).sum();
    let change_text = if prev_total != 0 {
        format!(
            "{:+.1}%",
            (last_total - prev_total) as f64 / prev_total as f64 * 100.0
        )
    } else {
        "\u{2014}".to_string()
    };
    let today_net = last_days.last().map(|d| d.net_yen).unwrap_or(0);
    let last_week = today.checked_sub_days(Days::new(7)).unwrap_or(today);
    let last_week_net = days
        .iter()
        .find(|d| d.business_date == last_week)
        .map(|d| d.net_yen)
        .unwrap_or(0);
    let week_from = today.checked_sub_days(Days::new(6)).unwrap_or(today);
    let items_today = match repo::item_sales(&pool, branch_id, today, today).await {
        Ok(rows) => rows
            .iter()
            .take(10)
            .map(PopularRow::from_item)
            .collect::<Vec<_>>(),
        Err(e) => return super::server_error("dashboard item sales failed", &e),
    };
    let items_week = match repo::item_sales(&pool, branch_id, week_from, today).await {
        Ok(rows) => rows
            .iter()
            .take(10)
            .map(PopularRow::from_item)
            .collect::<Vec<_>>(),
        Err(e) => return super::server_error("dashboard item sales (week) failed", &e),
    };
    let cats_today = match repo::category_sales(&pool, branch_id, today, today).await {
        Ok(rows) => rows
            .iter()
            .take(10)
            .map(PopularRow::from_category)
            .collect::<Vec<_>>(),
        Err(e) => return super::server_error("dashboard category sales failed", &e),
    };
    let cats_week = match repo::category_sales(&pool, branch_id, week_from, today).await {
        Ok(rows) => rows
            .iter()
            .take(10)
            .map(PopularRow::from_category)
            .collect::<Vec<_>>(),
        Err(e) => {
            return super::server_error("dashboard category sales (week) failed", &e);
        }
    };
    let occupancy = match dash_repo::occupancy(&pool, branch_id).await {
        Ok(occupancy) => occupancy,
        Err(e) => return super::server_error("dashboard occupancy failed", &e),
    };
    let occupancy_percent = if occupancy.total_tables > 0 {
        occupancy.occupied_tables * 100 / occupancy.total_tables
    } else {
        0
    };
    let recent = match dash_repo::recent_orders(&pool, branch_id, 10).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("dashboard recent orders failed", &e),
    };
    let recent_rows: Vec<RecentRow> = recent
        .iter()
        .map(|order| {
            let (status_label, status_class) = match order.status.as_str() {
                "placed" => (text.dash_status_pending, ""),
                "cooking" => (text.dash_status_preparing, ""),
                "ready" => (text.dash_status_ready, ""),
                "served" => (text.dash_status_served, "status-delivered"),
                "picked_up" => (text.dash_status_picked_up, "status-delivered"),
                "cancelled" | "voided" => (text.dash_status_cancelled, "status-cancelled"),
                "awaiting_payment" => (text.dash_status_awaiting, ""),
                other => (other, ""),
            };
            RecentRow {
                id: order.id,
                time_text: crate::views::staff::jst_text(order.created_at),
                kind_label: if order.kind == "dine_in" {
                    text.dash_kind_dine_in.to_string()
                } else {
                    text.dash_kind_takeout.to_string()
                },
                place_text: order
                    .table_label
                    .clone()
                    .or_else(|| order.pickup_number.clone())
                    .unwrap_or_else(|| "-".to_string()),
                status_label: status_label.to_string(),
                status_class: status_class.to_string(),
                total_text: display_price(order.total_yen),
            }
        })
        .collect();
    let mut alerts: Vec<AlertRow> = Vec::new();
    match dash_repo::failed_print_count(&pool, branch_id).await {
        Ok(failed) if failed > 0 => alerts.push(AlertRow {
            count_text: failed.to_string(),
            label: text.dash_alert_print_label.to_string(),
            meta: String::new(),
            href: "/admin/orders",
        }),
        Ok(_) => {}
        Err(e) => return super::server_error("dashboard print alert failed", &e),
    }
    let now = chrono::Utc::now();
    match staff_call_repository::list_open(&pool, branch_id).await {
        Ok(calls) if !calls.is_empty() => {
            let oldest = (now - calls[0].created_at).num_minutes();
            alerts.push(AlertRow {
                count_text: calls.len().to_string(),
                label: text.dash_alert_calls_label.to_string(),
                meta: format!(
                    "{}: {}",
                    text.dash_alert_oldest,
                    duration_text(locale, oldest)
                ),
                href: "/admin/orders",
            });
        }
        Ok(_) => {}
        Err(e) => return super::server_error("dashboard call alert failed", &e),
    }
    match dash_repo::long_open_sessions(&pool, branch_id).await {
        Ok(sessions) if !sessions.is_empty() => {
            let first = &sessions[0];
            let age = (now - first.opened_at).num_minutes();
            alerts.push(AlertRow {
                count_text: sessions.len().to_string(),
                label: text.dash_alert_long_label.to_string(),
                meta: format!("{} · {}", first.table_label, duration_text(locale, age)),
                href: "/admin/tables",
            });
        }
        Ok(_) => {}
        Err(e) => return super::server_error("dashboard session alert failed", &e),
    }
    let yesterday = today.checked_sub_days(Days::new(1)).unwrap_or(today);
    match repo::closings_for_date(&pool, branch_id, yesterday).await {
        Ok(closings) if closings.iter().all(|row| row.kind != "close") => {
            match repo::day_order_totals(&pool, branch_id, yesterday).await {
                Ok(totals) if totals.order_count > 0 => alerts.push(AlertRow {
                    count_text: String::new(),
                    label: text.dash_alert_unclosed_label.to_string(),
                    meta: String::new(),
                    href: "/admin/register/closing",
                }),
                Ok(_) => {}
                Err(e) => {
                    return super::server_error("dashboard unclosed check failed", &e);
                }
            }
        }
        Ok(_) => {}
        Err(e) => return super::server_error("dashboard closings check failed", &e),
    }
    match crate::repositories::staff_repository::count_active_permission_holders(
        &pool,
        crate::models::staff::PERMISSION_REGISTER_ADMIN,
    )
    .await
    {
        Ok(0) => alerts.push(AlertRow {
            count_text: String::new(),
            label: text.dash_alert_no_register_admin_label.to_string(),
            meta: String::new(),
            href: "/admin/staff",
        }),
        Ok(_) => {}
        Err(e) => return super::server_error("dashboard holder check failed", &e),
    }
    match dash_repo::low_stock_count(&pool, branch_id).await {
        Ok(low) if low > 0 => alerts.push(AlertRow {
            count_text: low.to_string(),
            label: text.dash_alert_stock_label.to_string(),
            meta: String::new(),
            href: "/admin/items?stock=low",
        }),
        Ok(_) => {}
        Err(e) => return super::server_error("dashboard stock alert failed", &e),
    }
    let aov = if summary.order_count > 0 {
        summary.gross_sales_yen / summary.order_count
    } else {
        0
    };
    let can_counter_entry = staff.has_permission(PERMISSION_ORDER_UPDATE);
    let can_settings = staff.has_permission(PERMISSION_SETTINGS);
    let nav_access = crate::views::staff::NavAccess::from_identity(&staff);
    render(AnalyticsTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        staff_name: staff.display_name,
        can_counter_entry,
        can_settings,
        nav_access,
        nav: "analytics",
        branch_id,
        branches,
        date_text: crate::staff_text::format_date(locale, today),
        branch_name,
        gross_text: display_price(summary.gross_sales_yen),
        net_text: display_price(summary.net_sales_yen),
        refunds_text: display_price(summary.refunds_yen),
        refund_count: refund_totals.refund_count,
        order_count: summary.order_count,
        aov_text: display_price(aov),
        payments_text: display_price(
            summary.cash_sales_yen + summary.card_sales_yen + summary.komoju_sales_yen,
        ),
        kitchen_queue: counts.pending + counts.preparing,
        active_staff,
        pending: counts.pending,
        preparing: counts.preparing,
        ready: counts.ready,
        completed: counts.completed,
        cancelled: counts.cancelled,
        awaiting: counts.awaiting_payment,
        method_rows,
        chart: build_chart(last_days),
        chart_last14_text: display_price(last_total),
        chart_prev14_text: display_price(prev_total),
        chart_change_text: change_text,
        chart_today_text: display_price(today_net),
        chart_last_week_text: display_price(last_week_net),
        items_today,
        items_week,
        cats_today,
        cats_week,
        occupied_tables: occupancy.occupied_tables,
        total_tables: occupancy.total_tables,
        occupancy_percent,
        active_sessions: occupancy.active_sessions,
        recent_rows,
        alerts,
    })
}
