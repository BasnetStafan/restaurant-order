//! Sales report screens (register programme Phase 6, design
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
    /// Sort order for the items/categories views
    /// (HTMX build): "worst" flips the default
    /// gross-descending "best" order.
    pub sort: Option<String>,
    /// Name filter for the items/categories views.
    pub q: Option<String>,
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
            crate::staff_text::current().msg_sales_reports_are_not_permitted,
            &crate::staff_text::current().no_permission(crate::models::staff::PERMISSION_REPORTS),
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The name filter + best/worst sort for the sales
/// views (HTMX build): rows arrive gross-descending
/// ("best"); "worst" flips them; `q` narrows by name.
/// Totals are computed over the rows this returns.
fn filter_sort_sales<T: SalesRow>(
    mut rows: Vec<T>,
    query: &RangeQuery,
) -> (Vec<T>, String, String) {
    let search_value = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .unwrap_or_default()
        .to_string();
    if !search_value.is_empty() {
        let needle = search_value.to_lowercase();
        rows.retain(|row| row.sales_name().to_lowercase().contains(&needle));
    }
    let sort_value = if query.sort.as_deref() == Some("worst") {
        rows.sort_by_key(|row| row.sales_gross_yen());
        "worst".to_string()
    } else {
        rows.sort_by_key(|row| std::cmp::Reverse(row.sales_gross_yen()));
        "best".to_string()
    };
    (rows, sort_value, search_value)
}

/// The two sales-row shapes' shared filter/sort surface.
trait SalesRow {
    /// The row's display name.
    fn sales_name(&self) -> &str;
    /// The row's gross sales in yen.
    fn sales_gross_yen(&self) -> i64;
}

impl SalesRow for crate::repositories::report_repository::ItemSalesRow {
    fn sales_name(&self) -> &str {
        &self.name
    }
    fn sales_gross_yen(&self) -> i64 {
        self.gross_yen
    }
}

impl SalesRow for crate::repositories::report_repository::CategorySalesRow {
    fn sales_name(&self) -> &str {
        &self.category_name
    }
    fn sales_gross_yen(&self) -> i64 {
        self.gross_yen
    }
}

pub async fn day(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<DayQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match build_day(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                let crate::views::staff::reports::ReportsDayTemplate {
                    date_value,
                    date_text,
                    prev_date,
                    next_date,
                    is_closed,
                    gross_text,
                    refunds_text,
                    net_text,
                    orders_total_text,
                    payments_total_text,
                    discounts_text,
                    method_rows,
                    tax_rows,
                    order_count,
                    dine_in_count,
                    takeout_count,
                    counter_entered_count,
                    refund_count,
                    voids,
                    average_spend_text,
                    closing_check,
                    closing_rows,
                    tab_day_href,
                    tab_items_href,
                    tab_categories_href,
                    tab_range_href,
                    text,
                    ..
                } = template;
                super::fragment_response(super::fragment(
                    crate::views::staff::reports::ReportsDayBodyTemplate {
                        text,
                        date_value,
                        date_text,
                        prev_date,
                        next_date,
                        is_closed,
                        gross_text,
                        refunds_text,
                        net_text,
                        orders_total_text,
                        payments_total_text,
                        discounts_text,
                        method_rows,
                        tax_rows,
                        order_count,
                        dine_in_count,
                        takeout_count,
                        counter_entered_count,
                        refund_count,
                        voids,
                        average_spend_text,
                        closing_check,
                        closing_rows,
                        tab_day_href,
                        tab_items_href,
                        tab_categories_href,
                        tab_range_href,
                    },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

#[allow(clippy::result_large_err)]
async fn build_day(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &DayQuery,
) -> Result<crate::views::staff::reports::ReportsDayTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let date = match parse_date(query.date.as_deref()) {
        Some(date) => date,
        None => match repo::current_business_date(pool, branch_id).await {
            Ok(date) => date,
            Err(e) => return Err(super::server_error("report business date failed", &e)),
        },
    };
    let orders = match repo::day_order_totals(pool, branch_id, date).await {
        Ok(totals) => totals,
        Err(e) => return Err(super::server_error("report order totals failed", &e)),
    };
    let methods = match repo::day_payments_by_method(pool, branch_id, date).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("report payment totals failed", &e)),
    };
    let refunds = match repo::day_refund_totals(pool, branch_id, date).await {
        Ok(totals) => totals,
        Err(e) => return Err(super::server_error("report refund totals failed", &e)),
    };
    let mut tax_bases = match repo::day_tax_bases(pool, branch_id, date).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("report tax bases failed", &e)),
    };
    // WQ-3 / M5: a Z-closed date's tax rows are the ones its
    // close certified, so the Day report and the closing
    // never drift apart after the fact.
    let certified = match crate::repositories::register_repository::list_closings(
        pool, branch_id, date,
    )
    .await
    {
        Ok(rows) => rows.into_iter().find(|row| row.kind == "close"),
        Err(e) => return Err(super::server_error("report closing load failed", &e)),
    };
    if let Some(close) = certified {
        match crate::services::register_service::closing_tax_rows(pool, &close).await {
            Ok(rows) => {
                tax_bases = rows
                    .into_iter()
                    .map(|row| repo::TaxRateBase {
                        rate_percent: row.rate_percent,
                        base_yen: row.base_yen,
                        tax_yen: row.tax_yen,
                    })
                    .collect();
            }
            Err(e) => return Err(super::server_error("report certified tax failed", &e)),
        }
    }
    let closings = match repo::closings_for_date(pool, branch_id, date).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("report closings failed", &e)),
    };

    // A closed date's headline figures are the closing row's
    // frozen values (design 5.5/6.2); the detail stays live.
    let close_row = closings.iter().find(|row| row.kind == "close");
    let (gross_yen, refunds_yen, method_rows) = match close_row {
        Some(close) => (close.gross_sales_yen, close.refunds_yen, {
            let mut rows = vec![
                MethodRow::from_closing(
                    crate::staff_text::current().msg_cash,
                    close.cash_sales_yen,
                ),
                MethodRow::from_closing(
                    crate::staff_text::current().msg_card_external,
                    close.card_sales_yen,
                ),
            ];
            // Online payment was removed (DV-18); its row
            // stays only for a date that has such sales.
            if close.komoju_sales_yen != 0 {
                rows.push(MethodRow::from_closing(
                    crate::staff_text::current().msg_online_payment,
                    close.komoju_sales_yen,
                ));
            }
            // Phase 5 (MONEY-6): Square keeps its row once the
            // date is closed.
            if close.square_sales_yen != 0 {
                rows.push(MethodRow::from_closing(
                    crate::staff_text::current().pay_method_square,
                    close.square_sales_yen,
                ));
            }
            rows
        }),
        None => (
            orders.orders_net_yen,
            refunds.refunds_yen,
            methods.iter().map(MethodRow::from_total).collect(),
        ),
    };
    let text = crate::session::staff_text(session).await;
    // DV-22: voids are shown, not subtracted. A date closed
    // before the change certified refunds with its voids in
    // them; its Voids line stays hidden so nothing shows twice.
    let voids = crate::views::staff::reports::voids_line(
        &text,
        refunds.voids_yen,
        refunds.void_count,
        close_row.is_none_or(|close| close.refunds_yen == refunds.refunds_yen),
    );
    let payments_total: i64 = match close_row {
        Some(close) => {
            close.cash_sales_yen
                + close.card_sales_yen
                + close.komoju_sales_yen
                + close.square_sales_yen
        }
        None => methods.iter().map(|row| row.amount_yen).sum(),
    };
    // UX-M9 (UQ3-6): a closed date is recounted live with the
    // closing's own formula; any figure that moved since the
    // close is listed beside the certified headline.
    let closing_check = match close_row {
        Some(close) => {
            let live = match crate::services::register_service::daily_summary(pool, branch_id, date)
                .await
            {
                Ok(summary) => summary,
                Err(e) => return Err(super::server_error("report recount failed", &e)),
            };
            // A date closed before DV-22 certified refunds with
            // its voids in them; either reading matches.
            let refunds_match = close.refunds_yen == live.refunds_yen
                || close.refunds_yen == live.refunds_yen + live.voids_yen;
            let mut rows = Vec::new();
            let mut compare = |label: &str, certified: i64, now: i64, same: bool| {
                if !same {
                    rows.push(crate::views::staff::reports::ClosingDiffRow {
                        label: label.to_string(),
                        certified_text: display_price(certified),
                        live_text: display_price(now),
                        difference_text: display_price(now - certified),
                    });
                }
            };
            compare(
                text.ui_gross_sales,
                close.gross_sales_yen,
                live.gross_sales_yen,
                close.gross_sales_yen == live.gross_sales_yen,
            );
            compare(
                text.ui_refunds,
                close.refunds_yen,
                live.refunds_yen,
                refunds_match,
            );
            compare(
                text.ui_cash_sales,
                close.cash_sales_yen,
                live.cash_sales_yen,
                close.cash_sales_yen == live.cash_sales_yen,
            );
            compare(
                text.report_card_sales,
                close.card_sales_yen,
                live.card_sales_yen,
                close.card_sales_yen == live.card_sales_yen,
            );
            Some(crate::views::staff::reports::ClosingCheck {
                rows,
                audit_href: format!("/admin/audit?date={}", date.format("%Y-%m-%d")),
            })
        }
        None => None,
    };
    let average_spend = if orders.order_count > 0 {
        orders.orders_net_yen / orders.order_count
    } else {
        0
    };

    Ok(ReportsDayTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "reports",
        branch_id,
        branches,
        date_value: date.format("%Y-%m-%d").to_string(),
        date_text: crate::staff_text::format_date(
            crate::session::staff_locale(session).await,
            date,
        ),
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
        voids,
        average_spend_text: display_price(average_spend),
        closing_check,
        closing_rows: closings.iter().map(ClosingRowView::from_closing).collect(),
        tab_day_href: format!("/admin/reports?date={}", date.format("%Y-%m-%d")),
        tab_items_href: format!("/admin/reports/items?date={}", date.format("%Y-%m-%d")),
        tab_categories_href: format!("/admin/reports/categories?date={}", date.format("%Y-%m-%d")),
        tab_range_href: "/admin/reports/range".to_string(),
    })
}

/// GET /admin/reports/items — per-item sales for a date or
/// range (`?date=` or `?from=&to=`; default: today).
pub async fn items(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<RangeQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match build_items(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                let crate::views::staff::reports::ReportsItemsTemplate {
                    from_value,
                    to_value,
                    rows,
                    total_qty,
                    total_gross_text,
                    total_net_text,
                    bill_discount_text,
                    net_after_text,
                    bill_discount_label,
                    net_after_label,
                    sort_value,
                    search_value,
                    tab_day_href,
                    tab_items_href,
                    tab_categories_href,
                    tab_range_href,
                    text,
                    ..
                } = template;
                super::fragment_response(super::fragment(
                    crate::views::staff::reports::ReportsItemsBodyTemplate {
                        text,
                        from_value,
                        to_value,
                        rows,
                        total_qty,
                        total_gross_text,
                        total_net_text,
                        bill_discount_text,
                        net_after_text,
                        bill_discount_label,
                        net_after_label,
                        sort_value,
                        search_value,
                        tab_day_href,
                        tab_items_href,
                        tab_categories_href,
                        tab_range_href,
                    },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

#[allow(clippy::result_large_err)]
async fn build_items(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &RangeQuery,
) -> Result<crate::views::staff::reports::ReportsItemsTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let (from, to) = match resolve_range(pool, branch_id, query, 0).await {
        Ok(range) => range,
        Err(response) => return Err(response),
    };
    let rows = match repo::item_sales(pool, branch_id, from, to).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("report item sales failed", &e)),
    };
    let (rows, sort_value, search_value) = filter_sort_sales(rows, query);
    // PD-31: the range's bill discounts, the same shares the
    // range report deducts.
    let bill_discounts_yen = match repo::net_parts(pool, branch_id, from, to).await {
        Ok((_, shares_yen)) => shares_yen,
        Err(e) => return Err(super::server_error("report bill discounts failed", &e)),
    };
    let text = crate::session::staff_text(session).await;
    let rows_net_yen: i64 = rows.iter().map(|row| row.net_yen).sum();
    Ok(ReportsItemsTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        bill_discount_text: deduction_text(bill_discounts_yen),
        net_after_text: search_value
            .is_empty()
            .then(|| display_price(rows_net_yen - bill_discounts_yen)),
        bill_discount_label: text.report_bill_discounts_label,
        net_after_label: text.report_net_after_bill_discounts,
        text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "reports",
        branch_id,
        branches,
        from_value: from.format("%Y-%m-%d").to_string(),
        to_value: to.format("%Y-%m-%d").to_string(),
        total_qty: rows.iter().map(|row| row.qty_sold - row.qty_returned).sum(),
        total_gross_text: display_price(rows.iter().map(|row| row.gross_yen).sum()),
        total_net_text: display_price(rows_net_yen),
        rows: rows.iter().map(ItemSalesRowView::from_row).collect(),
        sort_value,
        search_value,
        tab_day_href: format!("/admin/reports?date={}", from.format("%Y-%m-%d")),
        tab_items_href: format!(
            "/admin/reports/items?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
        tab_categories_href: format!(
            "/admin/reports/categories?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
        tab_range_href: format!(
            "/admin/reports/range?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
    })
}

/// GET /admin/reports/categories — per-category sales for a
/// date or range (same query shape as the items view).
pub async fn categories(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<RangeQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match build_categories(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                let crate::views::staff::reports::ReportsCategoriesTemplate {
                    from_value,
                    to_value,
                    rows,
                    total_qty,
                    total_gross_text,
                    total_net_text,
                    bill_discount_text,
                    net_after_text,
                    bill_discount_label,
                    net_after_label,
                    sort_value,
                    search_value,
                    tab_day_href,
                    tab_items_href,
                    tab_categories_href,
                    tab_range_href,
                    text,
                    ..
                } = template;
                super::fragment_response(super::fragment(
                    crate::views::staff::reports::ReportsCategoriesBodyTemplate {
                        text,
                        from_value,
                        to_value,
                        rows,
                        total_qty,
                        total_gross_text,
                        total_net_text,
                        bill_discount_text,
                        net_after_text,
                        bill_discount_label,
                        net_after_label,
                        sort_value,
                        search_value,
                        tab_day_href,
                        tab_items_href,
                        tab_categories_href,
                        tab_range_href,
                    },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

#[allow(clippy::result_large_err)]
async fn build_categories(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &RangeQuery,
) -> Result<crate::views::staff::reports::ReportsCategoriesTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let (from, to) = match resolve_range(pool, branch_id, query, 0).await {
        Ok(range) => range,
        Err(response) => return Err(response),
    };
    let rows = match repo::category_sales(pool, branch_id, from, to).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("report category sales failed", &e)),
    };
    let (rows, sort_value, search_value) = filter_sort_sales(rows, query);
    // PD-31: the range's bill discounts, the same shares the
    // range report deducts.
    let bill_discounts_yen = match repo::net_parts(pool, branch_id, from, to).await {
        Ok((_, shares_yen)) => shares_yen,
        Err(e) => return Err(super::server_error("report bill discounts failed", &e)),
    };
    let text = crate::session::staff_text(session).await;
    let rows_net_yen: i64 = rows.iter().map(|row| row.net_yen).sum();
    Ok(ReportsCategoriesTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        bill_discount_text: deduction_text(bill_discounts_yen),
        net_after_text: search_value
            .is_empty()
            .then(|| display_price(rows_net_yen - bill_discounts_yen)),
        bill_discount_label: text.report_bill_discounts_label,
        net_after_label: text.report_net_after_bill_discounts,
        text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "reports",
        branch_id,
        branches,
        from_value: from.format("%Y-%m-%d").to_string(),
        to_value: to.format("%Y-%m-%d").to_string(),
        total_qty: rows.iter().map(|row| row.qty_sold - row.qty_returned).sum(),
        total_gross_text: display_price(rows.iter().map(|row| row.gross_yen).sum()),
        total_net_text: display_price(rows_net_yen),
        rows: rows.iter().map(CategorySalesRowView::from_row).collect(),
        sort_value,
        search_value,
        tab_day_href: format!("/admin/reports?date={}", from.format("%Y-%m-%d")),
        tab_items_href: format!(
            "/admin/reports/items?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
        tab_categories_href: format!(
            "/admin/reports/categories?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
        tab_range_href: format!(
            "/admin/reports/range?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
    })
}

/// GET /admin/reports/range — per-day net sales for a period
/// (default: the last 7 business days), each day linking to
/// its day view.
pub async fn range(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<RangeQuery>,
) -> Response {
    if let Some(response) = gate(&pool, staff.id).await {
        return response;
    }
    match build_range(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                let crate::views::staff::reports::ReportsRangeTemplate {
                    from_value,
                    to_value,
                    total_orders,
                    total_gross_text,
                    total_refunds_text,
                    total_net_text,
                    rows,
                    tab_day_href,
                    tab_items_href,
                    tab_categories_href,
                    tab_range_href,
                    text,
                    ..
                } = template;
                super::fragment_response(super::fragment(
                    crate::views::staff::reports::ReportsRangeBodyTemplate {
                        text,
                        from_value,
                        to_value,
                        total_orders,
                        total_gross_text,
                        total_refunds_text,
                        total_net_text,
                        rows,
                        tab_day_href,
                        tab_items_href,
                        tab_categories_href,
                        tab_range_href,
                    },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

#[allow(clippy::result_large_err)]
async fn build_range(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &RangeQuery,
) -> Result<crate::views::staff::reports::ReportsRangeTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let (from, to) = match resolve_range(pool, branch_id, query, 7).await {
        Ok(range) => range,
        Err(response) => return Err(response),
    };
    let rows = match repo::range_days(pool, branch_id, from, to).await {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("report range failed", &e)),
    };
    Ok(ReportsRangeTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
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
        tab_day_href: format!("/admin/reports?date={}", from.format("%Y-%m-%d")),
        tab_items_href: format!(
            "/admin/reports/items?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
        tab_categories_href: format!(
            "/admin/reports/categories?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
        tab_range_href: format!(
            "/admin/reports/range?from={}&to={}",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        ),
    })
}

/// A deduction amount as shown in a report footer (PD-31):
/// a minus sign before the amount, plain zero when none.
fn deduction_text(amount_yen: i64) -> String {
    if amount_yen > 0 {
        format!("−{}", display_price(amount_yen))
    } else {
        display_price(0)
    }
}
