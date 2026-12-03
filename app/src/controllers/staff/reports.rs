//! Sales report screens (AirREGI programme Phase 6, design
//! section 6.2): the day view, the items and categories views
//! over a range, and the per-day range list. Read-only; any
//! signed-in staff member may look (the closing *actions*
//! stay behind register_admin, the figures do not).

use axum::extract::{Query, State};
use axum::response::Response;
use chrono::{Days, NaiveDate};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::pricing::display_price;
use crate::repositories::report_repository as repo;
use crate::session::CurrentStaff;
use crate::views::staff::reports::{
    CategorySalesRowView, ClosingRowView, ItemSalesRowView, MethodRow, RangeDayRowView,
    ReportsCategoriesTemplate, ReportsDayTemplate, ReportsItemsTemplate, ReportsRangeTemplate,
    TaxRow,
};

/// Query of the day view.
#[derive(Deserialize)]
pub struct DayQuery {
    /// Business date to show (`YYYY-MM-DD`); default is the
    /// current business date.
    pub date: Option<String>,
}

/// Query of the items / categories / range views.
#[derive(Deserialize)]
pub struct RangeQuery {
    /// Single business date (`YYYY-MM-DD`): shorthand for
    /// from = to = date.
    pub date: Option<String>,
    /// Range start (`YYYY-MM-DD`).
    pub from: Option<String>,
    /// Range end (`YYYY-MM-DD`).
    pub to: Option<String>,
}

/// Parses a `YYYY-MM-DD` query value; anything unparseable is
/// treated as unset rather than failing the page.
fn parse_date(raw: Option<&str>) -> Option<NaiveDate> {
    raw.and_then(|text| NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok())
}

/// Resolves the range of a range view: an explicit from/to
/// wins, then a single `date`, then the current business
/// date alone (items/categories) or the last 7 business days
/// (range list, `default_span_days` > 0).
#[allow(clippy::result_large_err)]
async fn resolve_range(
    pool: &PgPool,
    branch_id: i64,
    query: &RangeQuery,
    default_span_days: u64,
) -> Result<(NaiveDate, NaiveDate), Response> {
    let today = match repo::current_business_date(pool, branch_id).await {
        Ok(date) => date,
        Err(e) => return Err(super::server_error("report business date failed", &e)),
    };
    if let (Some(from), Some(to)) = (
        parse_date(query.from.as_deref()),
        parse_date(query.to.as_deref()),
    ) {
        return Ok(if from <= to { (from, to) } else { (to, from) });
    }
    if let Some(date) = parse_date(query.date.as_deref()) {
        return Ok((date, date));
    }
    if let Some(from) = parse_date(query.from.as_deref()) {
        return Ok((from, from));
    }
    if let Some(to) = parse_date(query.to.as_deref()) {
        return Ok((to, to));
    }
    if default_span_days > 0 {
        let from = today
            .checked_sub_days(Days::new(default_span_days - 1))
            .unwrap_or(today);
        Ok((from, today))
    } else {
        Ok((today, today))
    }
}

/// GET /admin/reports — the day view for one business date
/// (default: the current business date).
/// The surface's gate (W2): these screens require the
/// sales reports permission, read fresh from the account row
/// on every request — no grant: no page, no save. The
/// account screens' pattern (RP-02).
async fn gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff_id,
        crate::models::staff::PERMISSION_REPORTS,
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            "Sales reports are not permitted",
            "Your staff account does not hold the sales reports permission, \
             which these screens require. It can be granted by an account \
             that holds the settings permission (Staff Accounts \u{2192} Edit \u{2192} Permissions).",
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

pub async fn day(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<DayQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let date = match parse_date(query.date.as_deref()) {
        Some(date) => date,
        None => match repo::current_business_date(&pool, branch_id).await {
            Ok(date) => date,
            Err(e) => return super::server_error("report business date failed", &e),
        },
    };
    let orders = match repo::day_order_totals(&pool, branch_id, date).await {
        Ok(totals) => totals,
        Err(e) => return super::server_error("report order totals failed", &e),
    };
    let methods = match repo::day_payments_by_method(&pool, branch_id, date).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("report payment totals failed", &e),
    };
    let refunds = match repo::day_refund_totals(&pool, branch_id, date).await {
        Ok(totals) => totals,
        Err(e) => return super::server_error("report refund totals failed", &e),
    };
    let tax_bases = match repo::day_tax_bases(&pool, branch_id, date).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("report tax bases failed", &e),
    };
    let closings = match repo::closings_for_date(&pool, branch_id, date).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("report closings failed", &e),
    };

    // A closed date's headline figures are the closing row's
    // frozen values (design 5.5/6.2); the detail stays live.
    let close_row = closings.iter().find(|row| row.kind == "close");
    let (gross_yen, refunds_yen, method_rows) = match close_row {
        Some(close) => (
            close.gross_sales_yen,
            close.refunds_yen,
            vec![
                MethodRow::from_closing("Cash", close.cash_sales_yen),
                MethodRow::from_closing("Card (external)", close.card_sales_yen),
                MethodRow::from_closing("KOMOJU", close.komoju_sales_yen),
            ],
        ),
        None => (
            orders.orders_net_yen,
            refunds.refunds_yen,
            methods.iter().map(MethodRow::from_total).collect(),
        ),
    };
    let payments_total: i64 = match close_row {
        Some(close) => close.cash_sales_yen + close.card_sales_yen + close.komoju_sales_yen,
        None => methods.iter().map(|row| row.amount_yen).sum(),
    };
    let average_spend = if orders.order_count > 0 {
        orders.orders_net_yen / orders.order_count
    } else {
        0
    };

    render(ReportsDayTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name,
        nav: "reports",
        branch_id,
        branches,
        date_value: date.format("%Y-%m-%d").to_string(),
        date_text: date.format("%A, %B %-d, %Y").to_string(),
        prev_date: date
            .checked_sub_days(Days::new(1))
            .unwrap_or(date)
            .format("%Y-%m-%d")
            .to_string(),
        next_date: date
            .checked_add_days(Days::new(1))
            .unwrap_or(date)
            .format("%Y-%m-%d")
            .to_string(),
        is_closed: close_row.is_some(),
        gross_text: display_price(gross_yen),
        refunds_text: display_price(refunds_yen),
        net_text: display_price(gross_yen - refunds_yen),
        orders_total_text: display_price(orders.orders_net_yen),
        payments_total_text: display_price(payments_total),
        discounts_text: display_price(orders.item_discounts_yen + orders.bill_discounts_yen),
        method_rows,
        tax_rows: tax_bases.iter().map(TaxRow::from_base).collect(),
        order_count: orders.order_count,
        dine_in_count: orders.dine_in_count,
        takeout_count: orders.takeout_count,
        counter_entered_count: orders.counter_entered_count,
        refund_count: refunds.refund_count,
        average_spend_text: display_price(average_spend),
        closing_rows: closings.iter().map(ClosingRowView::from_closing).collect(),
    })
}

/// GET /admin/reports/items — per-item sales for a date or
/// range (`?date=` or `?from=&to=`; default: today).
pub async fn items(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<RangeQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let (from, to) = match resolve_range(&pool, branch_id, &query, 0).await {
        Ok(range) => range,
        Err(response) => return response,
    };
    let rows = match repo::item_sales(&pool, branch_id, from, to).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("report item sales failed", &e),
    };
    render(ReportsItemsTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name,
        nav: "reports",
        branch_id,
        branches,
        from_value: from.format("%Y-%m-%d").to_string(),
        to_value: to.format("%Y-%m-%d").to_string(),
        total_qty: rows.iter().map(|row| row.qty_sold - row.qty_returned).sum(),
        total_gross_text: display_price(rows.iter().map(|row| row.gross_yen).sum()),
        total_net_text: display_price(rows.iter().map(|row| row.net_yen).sum()),
        rows: rows.iter().map(ItemSalesRowView::from_row).collect(),
    })
}

/// GET /admin/reports/categories — per-category sales for a
/// date or range (same query shape as the items view).
pub async fn categories(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<RangeQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let (from, to) = match resolve_range(&pool, branch_id, &query, 0).await {
        Ok(range) => range,
        Err(response) => return response,
    };
    let rows = match repo::category_sales(&pool, branch_id, from, to).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("report category sales failed", &e),
    };
    render(ReportsCategoriesTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name,
        nav: "reports",
        branch_id,
        branches,
        from_value: from.format("%Y-%m-%d").to_string(),
        to_value: to.format("%Y-%m-%d").to_string(),
        total_qty: rows.iter().map(|row| row.qty_sold - row.qty_returned).sum(),
        total_gross_text: display_price(rows.iter().map(|row| row.gross_yen).sum()),
        total_net_text: display_price(rows.iter().map(|row| row.net_yen).sum()),
        rows: rows.iter().map(CategorySalesRowView::from_row).collect(),
    })
}

/// GET /admin/reports/range — per-day net sales for a period
/// (default: the last 7 business days), each day linking to
/// its day view.
pub async fn range(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Query(query): Query<RangeQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let (from, to) = match resolve_range(&pool, branch_id, &query, 7).await {
        Ok(range) => range,
        Err(response) => return response,
    };
    let rows = match repo::range_days(&pool, branch_id, from, to).await {
        Ok(rows) => rows,
        Err(e) => return super::server_error("report range failed", &e),
    };
    render(ReportsRangeTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name,
        nav: "reports",
        branch_id,
        branches,
        from_value: from.format("%Y-%m-%d").to_string(),
        to_value: to.format("%Y-%m-%d").to_string(),
        total_orders: rows.iter().map(|row| row.order_count).sum(),
        total_gross_text: display_price(rows.iter().map(|row| row.gross_yen).sum()),
        total_refunds_text: display_price(rows.iter().map(|row| row.refunds_yen).sum()),
        total_net_text: display_price(rows.iter().map(|row| row.net_yen).sum()),
        rows: rows.iter().map(RangeDayRowView::from_row).collect(),
    })
}
