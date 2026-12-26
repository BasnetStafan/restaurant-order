//! The staff dashboard: the admin home menu — an
//! register-style grid of tiles into every section the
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
    AlertRow, AnalyticsTemplate, DashMethodRow, DashboardTemplate, HomeGroup, HomeGroupsTemplate,
    HomeTile, PopularRow, RecentRow, build_chart, duration_text,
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
        badge: None,
        badge_alert: false,
    }
}

/// The live counts behind the Home badges (UX-M1): the same
/// queries the board's status chips, the billing summary, the
/// print panel and the service view use.
struct HomeCounts {
    in_flight: i64,
    placed: i64,
    ready: i64,
    calls: i64,
    bills_waiting: i64,
    print_problems: i64,
}

async fn home_counts(pool: &PgPool, branch_id: i64) -> Result<HomeCounts, crate::error::AppError> {
    let status = crate::repositories::order_repository::count_today_by_status(
        pool, branch_id, None, None, None,
    )
    .await?;
    let calls = staff_call_repository::list_open(pool, branch_id)
        .await?
        .len() as i64;
    let bills_waiting =
        crate::repositories::table_session_repository::count_bill_requested(pool, branch_id)
            .await?;
    let (failed_today, failed_earlier) =
        crate::repositories::print_job_repository::failed_counts(pool, branch_id).await?;
    Ok(HomeCounts {
        in_flight: status.pending + status.preparing + status.ready,
        placed: status.pending,
        ready: status.ready,
        calls,
        bills_waiting,
        print_problems: failed_today + failed_earlier,
    })
}

/// The Home groups (UX-M1): the tiles under the sidebar's
/// four headings, in the sidebar's order, each tile behind
/// its section's own gate (a tile never leads to a refusal
/// page, exactly as the sidebar shows them), with the live
/// badges. A group with no tile is left out.
async fn home_groups(
    pool: &PgPool,
    staff: &crate::models::staff::StaffIdentity,
    text: &crate::staff_text::StaffText,
    branch_id: i64,
) -> Vec<HomeGroup> {
    let can_order = staff.has_permission(PERMISSION_ORDER_UPDATE);
    let access = crate::views::staff::NavAccess::from_identity(staff);
    let can_settings = staff.has_permission(PERMISSION_SETTINGS);
    let can_register_admin = staff.has_permission(PERMISSION_REGISTER_ADMIN);
    // A count that fails to load shows no badge; Home itself
    // never fails on a badge.
    let counts = home_counts(pool, branch_id).await.ok();
    let badge = |n: Option<i64>, template: &str| -> Option<String> {
        n.filter(|n| *n > 0)
            .map(|n| text.fill(template, &n.to_string()))
    };
    let mut register: Vec<HomeTile> = Vec::new();
    if access.orders {
        let mut t = tile(
            "/admin/orders",
            text.tile_orders_label,
            text.tile_orders_desc,
            "orders",
        );
        t.badge = badge(
            counts.as_ref().map(|c| c.in_flight),
            text.home_badge_in_flight,
        );
        register.push(t);
    }
    if access.kitchen {
        let mut t = tile(
            "/admin/kitchen",
            text.tile_kitchen_label,
            text.tile_kitchen_desc,
            "kitchen",
        );
        t.badge = badge(counts.as_ref().map(|c| c.placed), text.home_badge_new);
        register.push(t);
    }
    if access.service {
        let mut t = tile(
            "/admin/service",
            text.tile_service_label,
            text.tile_service_desc,
            "service",
        );
        // UQ2-4 (b): open calls and orders ready to hand over.
        if let Some(c) = counts.as_ref() {
            let parts: Vec<String> = [
                badge(Some(c.calls), text.home_badge_calls),
                badge(Some(c.ready), text.home_badge_ready),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !parts.is_empty() {
                t.badge = Some(parts.join(text.home_badge_join));
            }
        }
        register.push(t);
    }
    if can_order {
        register.push(tile(
            "/admin/counter-entry?mode=dine_in",
            text.tile_order_tables_label,
            text.tile_order_tables_desc,
            "tables",
        ));
        register.push(tile(
            "/admin/counter-entry?mode=takeout",
            text.tile_order_counter_label,
            text.tile_order_counter_desc,
            "counter",
        ));
        register.push(tile(
            "/admin/counter-entry/drafts",
            text.tile_held_label,
            text.tile_held_desc,
            "held",
        ));
    }
    if access.billing {
        let mut t = tile(
            "/admin/billing",
            text.tile_billing_label,
            text.tile_billing_desc,
            "billing",
        );
        t.badge = badge(
            counts.as_ref().map(|c| c.bills_waiting),
            text.home_badge_waiting,
        );
        register.push(t);
    }
    if can_register_admin {
        register.push(tile(
            "/admin/register/cash",
            text.tile_cash_label,
            text.tile_cash_desc,
            "cash",
        ));
        register.push(tile(
            "/admin/register/closing",
            text.tile_closing_label,
            text.tile_closing_desc,
            "closing",
        ));
    }
    let mut sales: Vec<HomeTile> = Vec::new();
    if access.reports {
        sales.push(tile(
            "/admin/dashboard",
            text.tile_dashboard_label,
            text.tile_dashboard_desc,
            "dashboard",
        ));
        sales.push(tile(
            "/admin/reports",
            text.tile_reports_label,
            text.tile_reports_desc,
            "reports",
        ));
    }
    let mut products: Vec<HomeTile> = Vec::new();
    if access.menu {
        products.push(tile(
            "/admin/items",
            text.tile_products_label,
            text.tile_products_desc,
            "products",
        ));
        products.push(tile(
            "/admin/categories",
            text.tile_categories_label,
            text.tile_categories_desc,
            "categories",
        ));
        products.push(tile(
            "/admin/options",
            text.nav_options,
            text.tile_options_desc,
            "options",
        ));
    }
    let mut settings: Vec<HomeTile> = Vec::new();
    if can_settings {
        settings.push(tile(
            "/admin/branches",
            text.nav_branches,
            text.tile_branches_desc,
            "branches",
        ));
    }
    if access.tables {
        settings.push(tile(
            "/admin/tables",
            text.tile_tables_label,
            text.tile_tables_desc,
            "tables_qr",
        ));
    }
    if can_settings {
        settings.push(tile(
            "/admin/staff",
            text.tile_staff_label,
            text.tile_staff_desc,
            "staff",
        ));
        settings.push(tile(
            "/admin/staff/sessions",
            text.nav_active_sessions,
            text.tile_sessions_desc,
            "sessions",
        ));
        let mut t = tile(
            "/admin/printers",
            text.tile_printers_label,
            text.tile_printers_desc,
            "printer",
        );
        t.badge = badge(
            counts.as_ref().map(|c| c.print_problems),
            text.home_badge_problem,
        );
        t.badge_alert = t.badge.is_some();
        settings.push(t);
    }
    if access.content {
        settings.push(tile(
            "/admin/content/shop",
            text.tile_shop_label,
            text.tile_shop_desc,
            "shop",
        ));
        settings.push(tile(
            "/admin/content/notices",
            text.nav_notices,
            text.tile_notices_desc,
            "notices",
        ));
        settings.push(tile(
            "/admin/content/pages",
            text.nav_pages,
            text.tile_pages_desc,
            "pages",
        ));
    }
    // UX-M2: the setup checklist reopens from Settings for
    // anyone who can fix one of its steps.
    if super::setup::can_use(staff) {
        settings.push(tile(
            "/admin/setup",
            text.setup_title,
            text.setup_tile_desc,
            "setup",
        ));
    }
    // The audit log closes the settings group, as in the
    // sidebar (Directive #3 parity: both carry the same gate,
    // `reports`, since phase 6 SEC-4).
    if staff.has_permission(PERMISSION_REPORTS) {
        settings.push(tile(
            "/admin/audit",
            text.nav_audit_log,
            text.tile_audit_desc,
            "audit",
        ));
    }
    [
        (text.nav_heading_register, register),
        (text.nav_heading_sales, sales),
        (text.nav_heading_products, products),
        (text.nav_heading_settings, settings),
    ]
    .into_iter()
    .filter(|(_, tiles)| !tiles.is_empty())
    .map(|(heading, tiles)| HomeGroup { heading, tiles })
    .collect()
}

/// Renders Home: the grouped tiles with their live badges
/// (UX-M1).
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
    let can_settings = staff.has_permission(PERMISSION_SETTINGS);
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let groups = home_groups(&pool, &staff, &text, branch_id).await;
    // PD-5: an account with no permission sees why Home is
    // empty (the audit log needs `reports` since phase 6).
    let no_areas = staff.permissions.is_empty();
    // UX-M2: the setup card shows while a step this account
    // can fix is open; a read failure only hides the card.
    let setup = match crate::services::setup_checklist::load(&pool, branch_id, &staff).await {
        Ok(steps) if crate::services::setup_checklist::show_on_home(&steps) => {
            Some(super::setup::card_view(&text, &steps))
        }
        Ok(_) => None,
        Err(e) => {
            tracing::warn!("setup checklist load failed: {e}");
            None
        }
    };
    render(DashboardTemplate {
        setup,
        no_areas,
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        can_counter_entry: can_order,
        can_settings,
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name,
        nav: "dashboard",
        branch_id,
        branches,
        groups,
        today_text: crate::staff_text::format_today(locale),
    })
}

/// GET /admin/home/tiles — the Home groups alone, polled
/// every 30 s so the badges stay live (UX-M1).
pub async fn home_tiles(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
) -> Response {
    let text = crate::session::staff_text(&session).await;
    let (branch_id, _) = crate::session::branch_context(&pool, &session, &staff).await;
    let groups = home_groups(&pool, &staff, &text, branch_id).await;
    super::fragment_response(super::fragment(HomeGroupsTemplate { text, groups }))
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
        (
            text.pay_method_square,
            summary.square_sales_yen,
            count_of("square"),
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
            let status_label = text.status_word(&order.status);
            let status_class = crate::staff_text::status_class(&order.status);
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
    // Phase 5 (MONEY-9): open Square payment alerts.
    match crate::repositories::payment_repository::open_alert_summary(&pool, branch_id).await {
        Ok((count, _)) if count > 0 => alerts.push(AlertRow {
            count_text: count.to_string(),
            label: text.dash_alert_payments.to_string(),
            meta: String::new(),
            href: "/admin/billing",
        }),
        Ok(_) => {}
        Err(e) => return super::server_error("dashboard payment alert failed", &e),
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
            summary.cash_sales_yen
                + summary.card_sales_yen
                + summary.komoju_sales_yen
                + summary.square_sales_yen,
        ),
        kitchen_queue: counts.pending + counts.preparing,
        active_staff,
        pending: counts.pending,
        preparing: counts.preparing,
        ready: counts.ready,
        completed: counts.completed,
        cancelled: counts.cancelled,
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
