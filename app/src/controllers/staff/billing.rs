//! Staff billing (Session 5): the sessions awaiting
//! payment, the counter fallback (cash with tendered/change,
//! external card), and the unlock back to open.

use crate::models::ordering::{PaymentMethod, PaymentStatus};
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::pricing::display_price;
use crate::repositories::{print_job_repository, table_repository, table_session_repository};
use crate::services::billing_service;
use crate::session::CurrentStaff;
use crate::views::staff::billing::{
    BillPhoneView, BillingDetailTemplate, BillingListTemplate, BillingRow, BillingTile,
    RefundLineView, RefundPaymentView,
};
use crate::views::staff::jst_text;

/// The list/detail query (an error carried over a redirect).
#[derive(Deserialize)]
pub struct BillingQuery {
    /// Page error text.
    pub error: Option<String>,
    /// Page notice text (a confirmation carried over a
    /// redirect, e.g. the change to hand back).
    pub notice: Option<String>,
    /// The list page (1-based; clamped by the pager).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
    /// "1" shows settled (closed) sessions too; they are
    /// hidden by default (HTMX build, audit section 3.7).
    pub settled: Option<String>,
    /// "list" shows the session list; anything else
    /// (including absent) shows the floor tiles.
    pub view: Option<String>,
}

/// Minimal percent-encoding for the error query value.
fn urlencoding(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Redirects to a billing page, carrying an error when set.
fn back(path: &str, error: Option<String>) -> Response {
    match error {
        Some(message) => {
            Redirect::to(&format!("{path}?error={}", urlencoding(&message))).into_response()
        }
        None => Redirect::to(path).into_response(),
    }
}

/// Loads one session for a session-scoped handler and
/// refuses it when it belongs to another branch (W1):
/// cross-branch billing reads as absent.
#[allow(clippy::result_large_err)]
async fn guard_session(
    pool: &PgPool,
    http_session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
) -> Result<crate::models::ordering::TableSession, Response> {
    let (branch_id, _b) = crate::session::branch_context(pool, http_session, staff).await;
    match table_session_repository::find_by_id(pool, id).await {
        Ok(Some(session)) if session.branch_id == branch_id => Ok(session),
        Ok(_) => Err(super::not_found()),
        Err(e) => Err(super::server_error("session load failed", &e)),
    }
}

/// GET /admin/billing — sessions with something to bill:
/// open ones with orders, bill_requested, and today's closed.
/// The surface's gate (W2): these screens require the
/// billing permission, read fresh from the account row
/// on every request — no grant: no page, no save. The
/// account screens' pattern (RP-02).
async fn gate(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
) -> Option<Response> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff.id,
        crate::models::staff::PERMISSION_BILLING,
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(
            super::forbidden_in_shell(
                pool,
                session,
                staff,
                crate::models::staff::PERMISSION_BILLING,
                crate::staff_text::current().msg_billing_is_not_permitted,
                &crate::staff_text::current()
                    .no_permission(crate::models::staff::PERMISSION_BILLING),
            )
            .await,
        ),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

pub async fn list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(query): Query<BillingQuery>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    match build_list(&pool, &session, &staff, &query).await {
        Ok(template) => {
            if hx {
                let crate::views::staff::billing::BillingListTemplate {
                    rows,
                    page_error,
                    pager,
                    show_settled,
                    settled_href,
                    view_tiles,
                    tiles,
                    text,
                    nav_access,
                    ..
                } = template;
                if view_tiles {
                    return super::fragment_response(super::fragment(
                        crate::views::staff::billing::BillingTilesTemplate {
                            tiles,
                            text,
                            nav_access,
                        },
                    ));
                }
                super::fragment_response(super::fragment(
                    crate::views::staff::billing::BillingRowsTemplate {
                        text,
                        rows,
                        page_error,
                        pager,
                        show_settled,
                        settled_href,
                    },
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The list page builder (the full page and the rows
/// fragment share it).
#[allow(clippy::result_large_err)]
async fn build_list(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    query: &BillingQuery,
) -> Result<BillingListTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    // One page of billable sessions (D5); the zero-bill
    // open sessions the list never showed are excluded in
    // the repository's WHERE now, so the pager counts what
    // it displays. Table labels load as one batch (D2).
    let show_settled = query.settled.as_deref() == Some("1");
    let view_tiles = query.view.as_deref() != Some("list");
    let per_page = crate::config::CONFIG.staff_per_page;
    let total = match table_session_repository::count_billable(pool, branch_id, show_settled).await
    {
        Ok(total) => total,
        Err(e) => return Err(super::server_error("billing count failed", &e)),
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let sessions = match table_session_repository::list_billable_paged(
        pool,
        branch_id,
        limit,
        offset,
        show_settled,
    )
    .await
    {
        Ok(sessions) => sessions,
        Err(e) => return Err(super::server_error("billing list load failed", &e)),
    };
    let table_ids: Vec<i64> = sessions.iter().map(|s| s.table_id).collect();
    let labels = match table_repository::labels_by_ids(pool, &table_ids).await {
        Ok(labels) => labels,
        Err(e) => return Err(super::server_error("billing labels load failed", &e)),
    };
    let pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        if show_settled {
            format!("/admin/billing?page={page}&settled=1&view=list")
        } else {
            format!("/admin/billing?page={page}&view=list")
        }
    });
    let text = crate::session::staff_text(session).await;
    let mut rows: Vec<BillingRow> = Vec::new();
    for session in sessions {
        let bill = match billing_service::compute_bill(pool, session.id).await {
            Ok(bill) => bill,
            Err(e) => return Err(super::server_error("bill load failed", &e)),
        };
        let table_label = labels.get(&session.table_id).cloned().unwrap_or_default();
        rows.push(BillingRow {
            session_id: session.id,
            table_label,
            // The catalogue state words the bill page uses,
            // never the raw status code.
            state: match session.status.as_str() {
                "bill_requested" if session.bill_started_by.is_some() => {
                    text.billing_state_bill_started
                }
                "bill_requested" => text.billing_state_bill_requested,
                "closed" => text.billing_state_closed,
                "voided" => text.billing_state_voided,
                _ => text.billing_state_open,
            }
            .to_string(),
            state_class: match session.status.as_str() {
                "bill_requested" => "pay-awaiting",
                "closed" => "pay-muted",
                _ => "",
            },
            total_text: display_price(bill.total),
            paid_text: display_price(bill.paid),
            remaining_text: display_price(bill.remaining),
            register_note: if session.register_pay_at.is_some() {
                text.billing_tile_paying_at_register.to_string()
            } else {
                String::new()
            },
            bill_requested: session.status == "bill_requested",
            // The shared age format (KDS / service), behind
            // the catalogue's waiting wording.
            elapsed_text: if session.status == "bill_requested" {
                let (age, _) = crate::views::staff::age_badge(&text, session.updated_at);
                Some(text.billing_waiting.replace("{}", &age))
            } else {
                None
            },
        });
    }
    // The summary cards: the same compute_bill figures
    // the rows show, aggregated over the unsettled
    // population and today's settled bills. Sums run
    // over at most SUMMARY_CAP sessions; past the cap
    // the money cards show an em dash rather than an
    // approximated figure.
    const SUMMARY_CAP: i64 = 500;
    let open_count = match table_session_repository::count_billable(pool, branch_id, false).await {
        Ok(count) => count,
        Err(e) => return Err(super::server_error("billing summary count failed", &e)),
    };
    let requested_count =
        match table_session_repository::count_bill_requested(pool, branch_id).await {
            Ok(count) => count,
            Err(e) => return Err(super::server_error("billing summary count failed", &e)),
        };
    let all_count = match table_session_repository::count_billable(pool, branch_id, true).await {
        Ok(count) => count,
        Err(e) => return Err(super::server_error("billing summary count failed", &e)),
    };
    let settled_count = all_count - open_count;
    let (sum_open_balance, sum_settled) = if all_count <= SUMMARY_CAP {
        let all_sessions = match table_session_repository::list_billable_paged(
            pool,
            branch_id,
            SUMMARY_CAP,
            0,
            true,
        )
        .await
        {
            Ok(sessions) => sessions,
            Err(e) => return Err(super::server_error("billing summary load failed", &e)),
        };
        let mut open_sum: i64 = 0;
        let mut settled_sum: i64 = 0;
        for entry in &all_sessions {
            let bill = match billing_service::compute_bill(pool, entry.id).await {
                Ok(bill) => bill,
                Err(e) => return Err(super::server_error("billing summary load failed", &e)),
            };
            if entry.status == "closed" {
                settled_sum += bill.total;
            } else {
                open_sum += bill.remaining;
            }
        }
        (display_price(open_sum), display_price(settled_sum))
    } else {
        ("\u{2014}".to_string(), "\u{2014}".to_string())
    };
    let sum_open_sub = text
        .bill_open_balance_sub
        .replace("{}", &open_count.to_string());
    let sum_unsettled_sub = text
        .bill_unsettled_sub
        .replace("{}", &requested_count.to_string());
    let sum_settled_sub = if settled_count == 1 {
        text.bill_settled_sub_one
    } else {
        text.bill_settled_sub
    }
    .replace("{}", &settled_count.to_string());
    let tiles = if view_tiles {
        build_tiles(pool, branch_id, &text).await?
    } else {
        Vec::new()
    };
    Ok(BillingListTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "billing",
        branch_id,
        branches,
        rows,
        page_error: query.error.clone(),
        sum_open_balance,
        sum_open_sub,
        sum_unsettled_count: open_count,
        sum_unsettled_sub,
        sum_settled,
        sum_settled_sub,
        pager,
        show_settled,
        settled_href: if show_settled {
            "/admin/billing?view=list".to_string()
        } else {
            "/admin/billing?settled=1&view=list".to_string()
        },
        view_tiles,
        tiles,
        tiles_href: "/admin/billing?view=tiles".to_string(),
        list_href: if show_settled {
            "/admin/billing?view=list&settled=1".to_string()
        } else {
            "/admin/billing?view=list".to_string()
        },
    })
}

/// Builds the floor tiles for the billing entry: every
/// active table of the branch with its live state. The
/// money figure is the bill's own compute_bill total --
/// the same number the list and the detail page show.
#[allow(clippy::result_large_err)]
async fn build_tiles(
    pool: &PgPool,
    branch_id: i64,
    text: &crate::staff_text::StaffText,
) -> Result<Vec<BillingTile>, Response> {
    let tables = match table_repository::list_tables(pool, branch_id).await {
        Ok(tables) => tables,
        Err(e) => return Err(super::server_error("billing tiles load failed", &e)),
    };
    // KR-1: the access notices — live phones and late joins per
    // open visit, and the latest refused attempt per table today.
    let access =
        match crate::repositories::table_phone_repository::tile_access(pool, branch_id).await {
            Ok(access) => access,
            Err(e) => return Err(super::server_error("billing tile phones failed", &e)),
        };
    let blocked =
        match crate::repositories::table_phone_repository::blocked_today(pool, branch_id).await {
            Ok(rows) => rows,
            Err(e) => return Err(super::server_error("billing tile blocked failed", &e)),
        };
    let mut blocked_at: std::collections::HashMap<i64, chrono::DateTime<chrono::Utc>> =
        std::collections::HashMap::new();
    for row in &blocked {
        blocked_at.entry(row.table_id).or_insert(row.created_at);
    }
    let hm = |at: chrono::DateTime<chrono::Utc>| {
        let full = jst_text(at);
        full.get(11..16).unwrap_or(&full).to_string()
    };
    let live_tables = match table_session_repository::live_table_ids(pool, branch_id).await {
        Ok(ids) => ids,
        Err(e) => return Err(super::server_error("billing tile sessions failed", &e)),
    };
    let mut tiles: Vec<BillingTile> = Vec::new();
    for table in tables {
        // A deactivated table takes no new guests, but the
        // visit still on it has to be paid: its tile stays
        // until that visit is closed.
        if !table.is_active && !live_tables.contains(&table.id) {
            continue;
        }
        let inactive_text = (!table.is_active).then(|| text.msg_inactive.to_string());
        let blocked_text = blocked_at
            .get(&table.id)
            .map(|at| text.fill1(text.tile_blocked, hm(*at)));
        let live = match table_session_repository::find_live_by_table(pool, table.id).await {
            Ok(live) => live,
            Err(e) => return Err(super::server_error("billing tile session failed", &e)),
        };
        match live {
            Some(session) => {
                let bill = match billing_service::compute_bill(pool, session.id).await {
                    Ok(bill) => bill,
                    Err(e) => return Err(super::server_error("billing tile bill failed", &e)),
                };
                if !table.is_active && bill.orders.is_empty() {
                    continue;
                }
                // The shared age format (KDS / service).
                let (elapsed_text, _) = crate::views::staff::age_badge(text, session.opened_at);
                let bill_requested = session.status == "bill_requested";
                tiles.push(BillingTile {
                    table_id: table.id,
                    table_label: table.label.clone(),
                    seats_text: crate::staff_text::seats_text(text, table.seats),
                    status: if bill_requested { "bill" } else { "occupied" },
                    // DV-13: staff starting the bill is not a
                    // guest request.
                    // PD-14: a guest who chose the register leads.
                    status_label: if bill_requested && session.register_pay_at.is_some() {
                        text.billing_tile_paying_at_register.to_string()
                    } else if bill_requested && session.bill_started_by.is_some() {
                        text.billing_state_bill_started.to_string()
                    } else if bill_requested {
                        text.billing_tile_bill_requested.to_string()
                    } else {
                        text.billing_tile_occupied.to_string()
                    },
                    total_text: Some(display_price(bill.total)),
                    elapsed_text: Some(elapsed_text),
                    session_id: Some(session.id),
                    phones_text: access.get(&session.id).map(|a| {
                        if a.phones == 1 {
                            text.tile_phones_one.to_string()
                        } else {
                            text.fill1(text.tile_phones, a.phones)
                        }
                    }),
                    new_phone_text: access
                        .get(&session.id)
                        .and_then(|a| a.late_join_at)
                        .map(|at| text.fill1(text.tile_new_phone, hm(at))),
                    blocked_text,
                    inactive_text,
                });
            }
            // The visit ended between the two reads.
            None if !table.is_active => {}
            None => tiles.push(BillingTile {
                table_id: table.id,
                table_label: table.label.clone(),
                seats_text: crate::staff_text::seats_text(text, table.seats),
                status: "free",
                status_label: text.billing_tile_free.to_string(),
                total_text: None,
                elapsed_text: None,
                session_id: None,
                phones_text: None,
                new_phone_text: None,
                blocked_text,
                inactive_text: None,
            }),
        }
    }
    Ok(tiles)
}

/// The form the rearrange mode posts when the operator
/// taps Done: the table IDs in their new floor order.
#[derive(Deserialize)]
pub struct TileOrderForm {
    /// Comma-separated table IDs in display order.
    pub order: String,
}

/// POST /admin/billing/tiles/reorder — saves the floor
/// arrangement made in the billing tiles' rearrange
/// mode. Branch-scoped like every billing write, and
/// refused whole when the list names a table outside
/// the branch's active floor or leaves one out: a
/// partial save would silently drop tables from the
/// floor. The answer is a plain status the page script
/// reads (200 = saved; a refusal keeps the mode open
/// with the catalogue's failure line).
pub async fn reorder_tiles(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Form(form): Form<TileOrderForm>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    let mut ids: Vec<i64> = Vec::new();
    for part in form.order.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match part.parse::<i64>() {
            Ok(id) => ids.push(id),
            Err(_) => {
                return (axum::http::StatusCode::BAD_REQUEST, "invalid order").into_response();
            }
        }
    }
    let tables = match table_repository::list_tables(&pool, branch_id).await {
        Ok(tables) => tables,
        Err(e) => return super::server_error("tile order load failed", &e),
    };
    let known: std::collections::HashSet<i64> = tables
        .iter()
        .filter(|t| t.is_active)
        .map(|t| t.id)
        .collect();
    let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
    let valid = !ids.is_empty()
        && ids.len() == known.len()
        && ids.iter().all(|id| known.contains(id) && seen.insert(*id));
    if !valid {
        return (axum::http::StatusCode::BAD_REQUEST, "unknown table").into_response();
    }
    match table_repository::update_floor_order(&pool, branch_id, &ids, staff.id).await {
        Ok(()) => (axum::http::StatusCode::OK, "saved").into_response(),
        Err(e) => super::server_error("tile order save failed", &e),
    }
}

/// GET /admin/billing/{id}/receipt — the bill as the
/// customer-facing receipt document, printable from
/// the browser (80mm roll width or A4). The figures
/// are the detail page's own compute_bill output; the
/// header is the branch's shop profile.
pub async fn receipt(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let (branch_id, branches) = crate::session::branch_context(&pool, &session, &staff).await;
    let table_session = match guard_session(&pool, &session, &staff, id).await {
        Ok(found) => found,
        Err(response) => return response,
    };
    let bill = match billing_service::compute_bill(&pool, id).await {
        Ok(bill) => bill,
        Err(e) => return super::server_error("bill load failed", &e),
    };
    let profile = match crate::repositories::cms_repository::get_profile(&pool, branch_id).await {
        Ok(profile) => profile,
        Err(e) => return super::server_error("shop profile load failed", &e),
    };
    let table_label = table_repository::find_table(&pool, table_session.table_id)
        .await
        .map(|t| t.map(|t| t.label).unwrap_or_default())
        .unwrap_or_default();
    // The printed receipt's own data, so the screen (and what
    // the browser prints or saves from it) says the same.
    let paper = match billing_service::session_paper(&pool, id, &bill).await {
        Ok(paper) => paper,
        Err(e) => return super::server_error("receipt load failed", &e),
    };
    let pieces: i64 = paper
        .lines
        .iter()
        .map(|line| i64::from(line.quantity))
        .sum();
    let reduced = crate::escpos::REDUCED_TAX_RATE;
    let lines: Vec<crate::views::staff::billing::ReceiptLine> = paper
        .lines
        .iter()
        .map(|line| crate::views::staff::billing::ReceiptLine {
            title: format!(
                "{} \u{d7}{}{}",
                line.name,
                line.quantity,
                if line.tax_rate == reduced { " ※" } else { "" }
            ),
            options_text: line
                .options
                .iter()
                .map(|(name, value)| format!("{name}: {value}"))
                .collect::<Vec<String>>()
                .join(" / "),
            discount_text: line
                .discount_text
                .as_deref()
                .map(|text| text.trim().to_string())
                .unwrap_or_default(),
            amount_text: display_price(line.line_total_yen),
        })
        .collect();
    let bill_discount = paper.bill_discount.as_ref().map(|(label, yen)| {
        (
            format!("お会計値引き {label}").trim_end().to_string(),
            display_price(-yen),
        )
    });
    // The day the money was taken, not the day the screen is
    // opened; an unpaid bill has no such time yet.
    let issued_at = paper
        .paid_at
        .or(table_session.closed_at)
        .unwrap_or_else(chrono::Utc::now);
    render(crate::views::staff::billing::BillReceiptTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: crate::session::staff_text(&session).await,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(&staff),
        staff_name: staff.display_name.clone(),
        nav: "billing",
        branch_id,
        branches,
        back_href: format!("/admin/billing/{id}"),
        shop_name: profile.shop_name.clone(),
        shop_address: profile.address.clone(),
        shop_phone: profile.phone.clone(),
        invoice_number: profile.invoice_registration_number.clone(),
        table_label,
        issued_text: jst_text(issued_at),
        settled: table_session.status == "closed",
        voided: table_session.voided_at.is_some(),
        has_reduced: paper.lines.iter().any(|line| line.tax_rate == reduced),
        lines,
        pieces,
        subtotal_text: display_price(paper.subtotal_gross.unwrap_or(bill.total)),
        tax_rows: bill
            .tax_rows
            .iter()
            .map(|(rate, subtotal, tax)| {
                (
                    format!("{rate}%"),
                    display_price(*subtotal),
                    display_price(*tax),
                )
            })
            .collect(),
        bill_discount,
        total_text: display_price(bill.total),
        payments: paper
            .payment_rows
            .iter()
            .map(|(label, amount)| (label.clone(), display_price(*amount)))
            .collect(),
        tendered_text: (paper.tendered > 0).then(|| display_price(paper.tendered)),
        change_text: (paper.change > 0).then(|| display_price(paper.change)),
        paid_text: display_price(bill.paid),
        remaining_text: display_price(bill.remaining),
        remaining_yen: bill.remaining,
    })
}

/// GET /admin/billing/{id} — the detail with the counter
/// payment form.
pub async fn detail(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<BillingQuery>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    match build_detail(&pool, &session, &staff, id, &query).await {
        Ok(template) => {
            if hx {
                super::fragment_response(super::fragment(
                    crate::views::staff::billing::BillingBodyTemplate::from_detail(&template),
                ))
            } else {
                render(template)
            }
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The detail page builder (the full page and the body
/// fragment share it).
#[allow(clippy::result_large_err)]
async fn build_detail(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
    query: &BillingQuery,
) -> Result<BillingDetailTemplate, Response> {
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    let staff_text = crate::session::staff_text(session).await;
    let session = match guard_session(pool, session, staff, id).await {
        Ok(session) => session,
        Err(response) => return Err(response),
    };
    let table_label = table_repository::find_table(pool, session.table_id)
        .await
        .map(|t| t.map(|t| t.label).unwrap_or_default())
        .unwrap_or_default();
    let bill = match billing_service::compute_bill(pool, id).await {
        Ok(bill) => bill,
        Err(e) => return Err(super::server_error("bill load failed", &e)),
    };
    // KR-1 (TQ-3): each round says who placed it — "Phone n", or
    // "Staff entry" for a counter round.
    let order_ids: Vec<i64> = bill.orders.iter().map(|order| order.order.id).collect();
    let round_phones =
        match crate::repositories::table_phone_repository::round_phones(pool, &order_ids).await {
            Ok(map) => map,
            Err(e) => return Err(super::server_error("round phones load failed", &e)),
        };
    let mut lines: Vec<String> = Vec::new();
    for order in &bill.orders {
        let who = who_label(
            &staff_text,
            round_phones.get(&order.order.id).copied().flatten(),
            order.order.entered_by_staff_id,
        );
        for line in &order.items {
            let mut text = format!(
                "#{}{} {} ×{} — {}",
                order.order.id,
                who.as_deref()
                    .map(|who| format!(" · {who} ·"))
                    .unwrap_or_default(),
                line.item.name,
                line.item.quantity,
                display_price(line.item.line_total_yen)
            );
            if !line.options.is_empty() {
                let options: Vec<String> = line
                    .options
                    .iter()
                    .map(|o| format!("{}: {}", o.option_name, o.value_name))
                    .collect();
                text.push_str(&format!(" ({})", options.join(" / ")));
            }
            lines.push(text);
        }
    }
    let phones: Vec<BillPhoneView> = if session.status == "closed" {
        Vec::new()
    } else {
        match crate::repositories::table_phone_repository::list_for_session(pool, id).await {
            Ok(rows) => rows
                .into_iter()
                .map(|phone| {
                    let joined = jst_text(phone.joined_at);
                    BillPhoneView {
                        phone_no: phone.phone_no,
                        label: staff_text.fill1(staff_text.who_phone, phone.phone_no),
                        joined_text: staff_text.fill1(
                            staff_text.phones_joined,
                            joined.get(11..16).unwrap_or(&joined),
                        ),
                        state_text: match phone.removal.as_deref() {
                            None => None,
                            Some("reset") => Some(staff_text.phones_state_reset.to_string()),
                            Some(_) => Some(staff_text.phones_state_removed.to_string()),
                        },
                    }
                })
                .collect(),
            Err(e) => return Err(super::server_error("phones load failed", &e)),
        }
    };
    let register_text = match (session.register_pay_at, session.register_pay_amount_yen) {
        (Some(at), Some(amount)) => {
            let text = crate::staff_text::current();
            Some(text.fill2(
                text.msg_paying_at_register_due_at,
                display_price(amount),
                jst_text(at),
            ))
        }
        (Some(at), None) => {
            let text = crate::staff_text::current();
            Some(text.fill1(text.msg_paying_at_register_chosen, jst_text(at)))
        }
        _ => None,
    };
    // The refund panel (design section 2.3): per-payment
    // refundable remainders — online rows render disabled
    // with the guard's reason — the returnable lines with
    // their not-yet-returned quantities, and the history.
    let session_refunds =
        match crate::repositories::refund_repository::list_for_session(pool, id).await {
            Ok(refunds) => refunds,
            Err(e) => return Err(super::server_error("refund load failed", &e)),
        };
    let mut returned_qty: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for refund in &session_refunds {
        match crate::repositories::refund_repository::list_items(pool, refund.id).await {
            Ok(items) => {
                for item in items {
                    *returned_qty.entry(item.order_item_id).or_default() +=
                        i64::from(item.quantity);
                }
            }
            Err(e) => return Err(super::server_error("refund items load failed", &e)),
        }
    }
    let mut refund_payments: Vec<RefundPaymentView> = Vec::new();
    for payment in &bill.payments {
        let remainder =
            match crate::services::refund_service::refundable_remainder(pool, payment.id).await {
                Ok(remainder) => remainder,
                Err(e) => return Err(super::server_error("refundable load failed", &e)),
            };
        let disabled_reason = if payment.method == PaymentMethod::Komoju {
            Some(
                crate::staff_text::current()
                    .msg_paid_online_refunds_for_online
                    .to_string(),
            )
        } else if payment.status != PaymentStatus::Captured {
            Some(
                crate::staff_text::current()
                    .msg_only_captured_payments_can_be
                    .to_string(),
            )
        } else if remainder <= 0 {
            Some(crate::staff_text::current().msg_fully_refunded.to_string())
        } else {
            None
        };
        refund_payments.push(RefundPaymentView {
            id: payment.id,
            method: staff_text.method_word(payment.method.as_str()).to_string(),
            amount_text: display_price(payment.amount_yen),
            remainder_text: display_price(remainder),
            refundable: disabled_reason.is_none(),
            disabled_reason,
        });
    }
    let mut refund_lines: Vec<RefundLineView> = Vec::new();
    for order in &bill.orders {
        for line in &order.items {
            let already = returned_qty.get(&line.item.id).copied().unwrap_or(0);
            let max_quantity = line.item.quantity - already as i32;
            if max_quantity > 0 {
                refund_lines.push(RefundLineView {
                    order_item_id: line.item.id,
                    text: format!(
                        "#{} {} ×{} — {}",
                        order.order.id,
                        line.item.name,
                        line.item.quantity,
                        display_price(line.item.line_total_yen)
                    ),
                    max_quantity,
                });
            }
        }
    }
    // DV-3: the comp panel lists served / ready orders for a
    // register admin while nothing has been paid or started.
    let comp_orders: Vec<(i64, String)> = if staff
        .has_permission(crate::models::staff::PERMISSION_REGISTER_ADMIN)
        && session.voided_at.is_none()
        && matches!(session.status.as_str(), "open" | "bill_requested")
        && !bill
            .payments
            .iter()
            .any(|p| p.status == PaymentStatus::Captured || p.status == PaymentStatus::Pending)
    {
        bill.orders
            .iter()
            .filter(|order| matches!(order.order.status.as_str(), "served" | "ready"))
            .map(|order| {
                let names: Vec<String> = order
                    .items
                    .iter()
                    .map(|line| format!("{} ×{}", line.item.name, line.item.quantity))
                    .collect();
                let total: i64 = order
                    .items
                    .iter()
                    .map(|line| line.item.line_total_yen)
                    .sum();
                (
                    order.order.id,
                    format!(
                        "#{} {} — {}",
                        order.order.id,
                        names.join(", "),
                        display_price(total)
                    ),
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let can_discount = staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE)
        && matches!(session.status.as_str(), "open" | "bill_requested");
    let bill_discount_text = if bill.discount_total > 0 {
        Some(match bill.bill_discount_kind.as_deref() {
            Some("percent") => staff_text.bill_discount_applied_percent.replace(
                "{}",
                &bill.bill_discount_value.unwrap_or_default().to_string(),
            ),
            _ => staff_text
                .bill_discount_applied_yen
                .replace("{}", &display_price(bill.discount_total)),
        })
    } else {
        None
    };
    let change_sum: i64 = bill
        .payments
        .iter()
        .filter(|p| p.status == PaymentStatus::Captured)
        .filter_map(|p| p.change_yen)
        .sum();
    let change_text = if change_sum > 0 {
        Some(display_price(change_sum))
    } else {
        None
    };
    // An exact cash payment records a change of zero:
    // the bill then carries the catalogue's explicit
    // no-change line instead of a blank change block.
    let no_change_text = if change_sum == 0
        && bill
            .payments
            .iter()
            .any(|p| p.status == PaymentStatus::Captured && p.change_yen == Some(0))
    {
        Some(staff_text.billing_no_change.to_string())
    } else {
        None
    };
    let no_change_label = staff_text.billing_no_change.to_string();
    let change_label = staff_text.billing_change.to_string();
    // A voided bill keeps its underlying status (open /
    // bill_requested) with voided_at stamped; the stamp wins so
    // the state label is the page's single voided signal.
    let state_label = if session.voided_at.is_some() {
        staff_text.billing_state_voided.to_string()
    } else {
        match session.status.as_str() {
            "bill_requested" if session.bill_started_by.is_some() => {
                staff_text.billing_state_bill_started.to_string()
            }
            "bill_requested" => staff_text.billing_state_bill_requested.to_string(),
            "closed" => staff_text.billing_state_closed.to_string(),
            "voided" => staff_text.billing_state_voided.to_string(),
            _ => staff_text.billing_state_open.to_string(),
        }
    };
    Ok(BillingDetailTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        text: staff_text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "billing",
        branch_id,
        branches,
        session_id: id,
        table_label,
        state: session.status.clone(),
        state_label,
        lines,
        phones,
        tax_rows: bill
            .tax_rows
            .iter()
            .map(|(rate, subtotal, tax)| {
                (
                    format!("{rate}%"),
                    display_price(*subtotal),
                    display_price(*tax),
                )
            })
            .collect(),
        total_text: display_price(bill.total),
        payments: bill
            .payments
            .iter()
            .map(|p| {
                // Cash payments carry the tendered amount
                // (and the change, when there is any) as a
                // sub-line, so the change stays visible on
                // the page after the moment has passed.
                let detail = p.tendered_yen.map(|tendered| {
                    let strings = crate::staff_text::current();
                    let mut text = strings.fill1(strings.msg_tendered, display_price(tendered));
                    if let Some(change) = p.change_yen.filter(|change| *change > 0) {
                        text += &strings.fill1(strings.msg_change, display_price(change));
                    }
                    text
                });
                (
                    crate::staff_text::current()
                        .method_word(p.method.as_str())
                        .to_string(),
                    display_price(p.amount_yen),
                    crate::staff_text::current()
                        .pay_status_word(p.status.as_str())
                        .to_string(),
                    jst_text(p.created_at),
                    detail,
                )
            })
            .collect(),
        paid_text: display_price(bill.paid),
        tendered_text: match bill
            .payments
            .iter()
            .filter(|p| p.status == PaymentStatus::Captured)
            .filter_map(|p| p.tendered_yen)
            .sum::<i64>()
        {
            0 => None,
            sum => Some(display_price(sum)),
        },
        change_text,
        no_change_text,
        no_change_label,
        change_label,
        remaining_text: display_price(bill.remaining),
        remaining_yen: bill.remaining,
        square_configured: crate::config::CONFIG.square_configured(),
        square_pending: bill
            .payments
            .iter()
            .filter(|p| p.method == PaymentMethod::Square && p.status == PaymentStatus::Pending)
            .map(|p| (p.id, display_price(p.amount_yen)))
            .collect(),
        square_collect_yen: (bill.remaining
            - bill
                .payments
                .iter()
                .filter(|p| p.method == PaymentMethod::Square && p.status == PaymentStatus::Pending)
                .map(|p| p.amount_yen)
                .sum::<i64>())
        .max(0),
        collect_text: display_price(collect_yen(&bill)),
        collect_yen: collect_yen(&bill),
        register_text,
        page_error: query.error.clone(),
        page_notice: query.notice.clone(),
        receipt_job_id: match print_job_repository::find_latest_receipt_for_session(pool, id).await
        {
            Ok(job) => job.map(|job| job.id),
            Err(e) => return Err(super::server_error("receipt job load failed", &e)),
        },
        formal_issued: match billing_service::formal_receipt_count(pool, id).await {
            Ok(count) => count > 0,
            Err(e) => return Err(super::server_error("formal receipt load failed", &e)),
        },
        can_refund: staff.has_permission(crate::models::staff::PERMISSION_REGISTER_ADMIN),
        session_voided: session.voided_at.is_some(),
        refund_payments,
        payment_alerts: match crate::repositories::payment_repository::open_alerts_for_session(
            pool, id,
        )
        .await
        {
            Ok(rows) => {
                let text = crate::staff_text::current();
                rows.iter()
                    .map(|(alert_id, payment_id, reason)| {
                        (
                            *alert_id,
                            format!("#{payment_id} {}", text.pay_alert_text(reason)),
                        )
                    })
                    .collect()
            }
            Err(e) => return Err(super::server_error("payment alert load failed", &e)),
        },
        refund_lines,
        refunds: {
            // Phase 5: a Square refund Square has not answered
            // yet is listed as being confirmed; one Square
            // later failed is tagged.
            let requests = match crate::repositories::refund_repository::square_requests_for_owner(
                pool,
                None,
                Some(id),
            )
            .await
            {
                Ok(rows) => rows,
                Err(e) => return Err(super::server_error("square refund request load failed", &e)),
            };
            let text = crate::staff_text::current();
            let kind_label = |kind: &str| -> String {
                match kind {
                    "return" => text.ui_item_return.to_string(),
                    "void" => text.refund_kind_void.to_string(),
                    other => other.to_string(),
                }
            };
            let mut rows: Vec<(String, String, String, String)> = session_refunds
                .iter()
                .map(|refund| {
                    let failed = requests.iter().any(|request| {
                        request.refund_id == Some(refund.id)
                            && matches!(
                                request.square_status.as_deref(),
                                Some("FAILED" | "REJECTED")
                            )
                    });
                    (
                        if failed {
                            format!(
                                "{} — {}",
                                kind_label(&refund.kind),
                                text.refund_square_failed_tag
                            )
                        } else {
                            kind_label(&refund.kind)
                        },
                        display_price(refund.amount_yen),
                        refund.reason.clone(),
                        jst_text(refund.created_at),
                    )
                })
                .collect();
            rows.extend(
                requests
                    .iter()
                    .filter(|request| request.status == "SENDING")
                    .map(|request| {
                        (
                            format!(
                                "{} — {}",
                                kind_label("return"),
                                text.refund_square_confirming
                            ),
                            display_price(request.amount_yen),
                            request.reason.clone(),
                            jst_text(request.created_at),
                        )
                    }),
            );
            rows
        },
        can_discount,
        bill_discount_text,
        discount_kind: bill.bill_discount_kind.clone().unwrap_or_default(),
        discount_value: bill
            .bill_discount_value
            .map(|value| value.to_string())
            .unwrap_or_default(),
        discount_label: bill.bill_discount_label.clone().unwrap_or_default(),
        comp_orders,
    })
}

/// POST /admin/billing/{id}/reprint-receipt — re-queues the
/// closed session's receipt at the counter printer (RP-01):
/// the customer who asks for another copy after settlement
/// no longer needs the orders board's failed-jobs panel.
pub async fn reprint_receipt(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    let session = match guard_session(&pool, &session, &staff, id).await {
        Ok(session) => session,
        Err(response) => return response,
    };
    if session.voided_at.is_some() {
        let message = crate::staff_text::current().msg_no_receipt_for_a_voided_bill;
        if hx {
            return flash_only(message, true);
        }
        return back(&format!("/admin/billing/{id}"), Some(message.to_string()));
    }
    if session.status != "closed" {
        if hx {
            return flash_only(
                crate::staff_text::current().msg_the_receipt_can_be_reprinted,
                true,
            );
        }
        return back(
            &format!("/admin/billing/{id}"),
            Some(
                crate::staff_text::current()
                    .msg_the_receipt_can_be_reprinted
                    .to_string(),
            ),
        );
    }
    let job = match print_job_repository::find_latest_receipt_for_session(&pool, id).await {
        Ok(Some(job)) => job,
        Ok(None) => {
            if hx {
                return flash_only(
                    crate::staff_text::current().msg_no_receipt_was_printed_for,
                    true,
                );
            }
            return back(
                &format!("/admin/billing/{id}"),
                Some(
                    crate::staff_text::current()
                        .msg_no_receipt_was_printed_for
                        .to_string(),
                ),
            );
        }
        Err(e) => return super::server_error("receipt job load failed", &e),
    };
    match crate::services::print_service::queue_reprint(&pool, job.id).await {
        Ok(new_id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "print.reprint",
                Some("print_job"),
                Some(new_id),
                Some(&format!("reprint of job #{}", job.id)),
            )
            .await;
            if hx {
                return flash_only(
                    crate::staff_text::current().msg_receipt_reprint_queued_at_the,
                    false,
                );
            }
            Redirect::to(&format!(
                "/admin/billing/{id}?notice={}",
                urlencoding(crate::staff_text::current().msg_receipt_reprint_queued_at_the)
            ))
            .into_response()
        }
        Err(crate::error::AppError::Conflict(message)) => {
            if hx {
                return flash_only(&message, true);
            }
            back(&format!("/admin/billing/{id}"), Some(message))
        }
        Err(e) => super::server_error("receipt reprint queue failed", &e),
    }
}

/// POST /admin/billing/{id}/bill-slip — queues another bill
/// slip (お会計票) of a bill_requested session at the counter
/// printer: a second copy when the first is lost. The same
/// queue rule as the bill request (no counter printer, no
/// job).
pub async fn print_bill_slip(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let text = crate::staff_text::current();
    let refusal = match billing_service::queue_bill_slip(&pool, id).await {
        Ok(Ok(job_id)) => {
            super::audit(
                &pool,
                Some(staff.id),
                "print.bill_slip",
                Some("print_job"),
                Some(job_id),
                Some(&format!("bill slip of session #{id}")),
            )
            .await;
            if hx {
                return flash_only(text.msg_bill_slip_queued, false);
            }
            return Redirect::to(&format!(
                "/admin/billing/{id}?notice={}",
                urlencoding(text.msg_bill_slip_queued)
            ))
            .into_response();
        }
        Ok(Err(billing_service::BillSlipRefusal::NotRequested)) => {
            text.msg_session_is_not_awaiting_payment
        }
        Ok(Err(billing_service::BillSlipRefusal::NoPrinter)) => text.msg_station_printer_not_set_up,
        Err(e) => return super::server_error("bill slip queue failed", &e),
    };
    if hx {
        return flash_only(refusal, true);
    }
    back(&format!("/admin/billing/{id}"), Some(refusal.to_string()))
}

/// The formal-receipt form: who the paper is made out
/// to (empty prints 上様) and its 但し書き line (empty
/// falls back to お食事代 in the service).
#[derive(Deserialize)]
pub struct FormalReceiptForm {
    /// 宛名: the recipient name.
    pub recipient_name: String,
    /// 但し書き: what the payment was for.
    pub description: String,
}

/// POST /admin/billing/{id}/formal-receipt — issues the
/// formal receipt (正式な領収書) of a settled session at
/// the counter printer, recording who it was made out to.
pub async fn issue_formal_receipt(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<FormalReceiptForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let text = crate::staff_text::current();
    let refusal = match billing_service::queue_formal_receipt(
        &pool,
        id,
        staff.id,
        &form.recipient_name,
        &form.description,
    )
    .await
    {
        Ok(Ok(job_id)) => {
            super::audit(
                &pool,
                Some(staff.id),
                "print.formal_receipt",
                Some("print_job"),
                Some(job_id),
                Some(&format!("formal receipt of session #{id}")),
            )
            .await;
            if hx {
                return flash_only(text.msg_formal_receipt_queued, false);
            }
            return Redirect::to(&format!(
                "/admin/billing/{id}?notice={}",
                urlencoding(text.msg_formal_receipt_queued)
            ))
            .into_response();
        }
        Ok(Err(billing_service::FormalReceiptRefusal::NotSettled)) => text.msg_formal_not_settled,
        Ok(Err(billing_service::FormalReceiptRefusal::NoPrinter)) => {
            text.msg_station_printer_not_set_up
        }
        Ok(Err(billing_service::FormalReceiptRefusal::Voided)) => {
            text.msg_no_receipt_for_a_voided_bill
        }
        Ok(Err(billing_service::FormalReceiptRefusal::FullyRefunded)) => {
            text.msg_no_receipt_everything_refunded
        }
        Err(e) => return super::server_error("formal receipt queue failed", &e),
    };
    if hx {
        return flash_only(refusal, true);
    }
    back(&format!("/admin/billing/{id}"), Some(refusal.to_string()))
}

/// POST /admin/billing/{id}/start — staff starts billing for
/// a session that is still open (same freeze as the
/// customer's own request).
pub async fn start(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let outcome = match billing_service::request_bill(&pool, id, Some(staff.id)).await {
        Ok(Err(refusal)) => {
            let text = crate::staff_text::current();
            Err(crate::error::AppError::Conflict(
                match refusal {
                    billing_service::BillRefusal::AlreadyStarted => text.msg_bill_already_started,
                    billing_service::BillRefusal::NothingToBill => text.msg_nothing_to_bill,
                }
                .to_string(),
            ))
        }
        Ok(Ok(())) => Ok(()),
        Err(e) => Err(e),
    };
    match outcome {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "billing.start",
                Some("table_session"),
                Some(id),
                None,
            )
            .await;
            if hx {
                bill_body_answer(&pool, &session, &staff, id, None, false).await
            } else {
                back(&format!("/admin/billing/{id}"), None)
            }
        }
        Err(crate::error::AppError::Conflict(message)) => {
            if hx {
                bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
            } else {
                back(&format!("/admin/billing/{id}"), Some(message))
            }
        }
        Err(e) => super::server_error("billing start failed", &e),
    }
}

/// A flash-only HX answer: nothing on the page changes
/// except the confirmation line, swapped out-of-band into
/// the page's `#hx-flash` slot. Used by the feedback-only
/// actions (receipt reprint).
/// Who placed a round (KR-1, TQ-3): "Staff entry" for a counter
/// round, "Phone n" for a phone's, None for a round placed before
/// phones were recorded.
pub fn who_label(
    text: &crate::staff_text::StaffText,
    phone_no: Option<i32>,
    entered_by_staff_id: Option<i64>,
) -> Option<String> {
    if entered_by_staff_id.is_some() {
        return Some(text.who_staff_entry.to_string());
    }
    phone_no.map(|n| text.fill1(text.who_phone, n))
}

/// The phone tools' gate (KR-1): `service` or `billing`, read
/// fresh from the account row like the surface's own gate.
/// Some(refusal) without either; Ok(has_billing) otherwise, which
/// decides the answer (the bill body, or a flash alone for a
/// service-only account that cannot open S-12).
#[allow(clippy::result_large_err)]
async fn phones_gate(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
) -> Result<bool, Response> {
    use crate::models::staff::{PERMISSION_BILLING, PERMISSION_SERVICE};
    use crate::services::staff_auth::has_permission;
    let billing = match has_permission(pool, staff.id, PERMISSION_BILLING).await {
        Ok(granted) => granted,
        Err(e) => return Err(super::server_error("permission check failed", &e)),
    };
    let service = match has_permission(pool, staff.id, PERMISSION_SERVICE).await {
        Ok(granted) => granted,
        Err(e) => return Err(super::server_error("permission check failed", &e)),
    };
    if billing || service {
        return Ok(billing);
    }
    Err(super::forbidden_in_shell(
        pool,
        session,
        staff,
        PERMISSION_BILLING,
        crate::staff_text::current().msg_billing_is_not_permitted,
        &crate::staff_text::current().no_permission(PERMISSION_BILLING),
    )
    .await)
}

/// The phone tools' answer: the rebuilt bill body for a billing
/// account (htmx), else a flash; the bill page with the notice
/// for a plain post (a service-only account returns to the floor).
async fn phones_answer(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
    hx: bool,
    has_billing: bool,
    notice: &str,
) -> Response {
    match (hx, has_billing) {
        (true, true) => {
            bill_body_answer(pool, session, staff, id, Some(notice.to_string()), false).await
        }
        (true, false) => flash_only(notice, false),
        (false, true) => Redirect::to(&format!(
            "/admin/billing/{id}?notice={}",
            urlencoding(notice)
        ))
        .into_response(),
        (false, false) => Redirect::to("/admin/service").into_response(),
    }
}

/// POST /admin/table-sessions/{id}/phones/{phone_no}/remove (KR-1,
/// S-12 Phones panel): ends one phone's right to the visit. The
/// phone then sees C-04c for this visit, even after a rescan.
/// Idempotent: an already-ended phone changes nothing and writes no
/// audit row. Another branch's visit reads as absent (404).
pub async fn remove_phone(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path((id, phone_no)): Path<(i64, i32)>,
) -> Response {
    let hx = super::is_hx(&headers);
    let has_billing = match phones_gate(&pool, &session, &staff).await {
        Ok(has_billing) => has_billing,
        Err(response) => return response,
    };
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    match crate::repositories::table_phone_repository::remove(&pool, id, phone_no, staff.id).await {
        Ok(true) => {
            super::audit(
                &pool,
                Some(staff.id),
                "table.phone_remove",
                Some("table_session"),
                Some(id),
                Some(&phone_no.to_string()),
            )
            .await;
        }
        Ok(false) => {}
        Err(e) => return super::server_error("phone remove failed", &e),
    }
    let text = crate::staff_text::current();
    let notice = text.fill1(text.msg_phone_removed, phone_no);
    phones_answer(&pool, &session, &staff, id, hx, has_billing, &notice).await
}

/// POST /admin/table-sessions/{id}/phones/reset (KR-1): ends every
/// live phone's right; each phone may scan the table QR again and
/// rejoin as a new Phone n. Audited when any phone was live.
pub async fn reset_phones(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let hx = super::is_hx(&headers);
    let has_billing = match phones_gate(&pool, &session, &staff).await {
        Ok(has_billing) => has_billing,
        Err(response) => return response,
    };
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    match crate::repositories::table_phone_repository::reset(&pool, id, staff.id).await {
        Ok(0) => {}
        Ok(count) => {
            super::audit(
                &pool,
                Some(staff.id),
                "table.phone_reset",
                Some("table_session"),
                Some(id),
                Some(&count.to_string()),
            )
            .await;
        }
        Err(e) => return super::server_error("phone reset failed", &e),
    }
    let notice = crate::staff_text::current().msg_phones_reset;
    phones_answer(&pool, &session, &staff, id, hx, has_billing, notice).await
}

fn flash_only(message: &str, is_error: bool) -> Response {
    super::fragment_response(super::oob_flash(message, is_error))
}

/// The HX answer for the detail page's in-place actions
/// (pay, discount): the rebuilt bill body plus an
/// out-of-band flash line, emptied when there is nothing to
/// say so an older message never stays. Falls back to the full-page
/// redirect conversion when the rebuild itself fails.
async fn bill_body_answer(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
    flash: Option<String>,
    is_error: bool,
) -> Response {
    let query = BillingQuery {
        error: None,
        notice: None,
        page: None,
        settled: None,
        view: None,
    };
    match build_detail(pool, session, staff, id, &query).await {
        Ok(template) => {
            let mut html = super::fragment(
                crate::views::staff::billing::BillingBodyTemplate::from_detail(&template),
            );
            match flash {
                Some(message) => html.push_str(&super::oob_flash(&message, is_error)),
                None => html.push_str(&super::oob_flash_clear()),
            }
            super::fragment_response(html)
        }
        Err(response) => super::hx_full_redirect(response),
    }
}

/// The HX answer for a typed value that cannot be taken: the
/// message goes into the form's own `slot`, the rest of the
/// page (and everything typed on it) stays as it is, and an
/// older page message is cleared.
fn field_refusal(slot: &str, message: &str) -> Response {
    let mut response = super::fragment_response(format!(
        "<div id=\"{slot}\" hx-swap-oob=\"true\" aria-live=\"polite\"><p class=\"form-error\" role=\"alert\">{}</p></div>{}",
        super::escape_html_text(message),
        super::oob_flash_clear()
    ));
    response
        .headers_mut()
        .insert("HX-Reswap", axum::http::HeaderValue::from_static("none"));
    response
}

/// The most a cashier can enter as received: nine digits, as
/// the key pad allows.
const MAX_TENDERED_YEN: i64 = 999_999_999;

/// What the cashier's screen showed, read from a payment
/// form: the balance it was drawn with and, when a discount
/// was typed but not yet applied, that discount.
fn seen_bill(
    seen_yen: Option<&str>,
    discount_kind: Option<&str>,
    discount_value: Option<&str>,
) -> billing_service::SeenBill {
    billing_service::SeenBill {
        balance: seen_yen
            .filter(|raw| !raw.trim().is_empty())
            // An unreadable balance matches no bill.
            .map(|raw| crate::validation::whole_number(raw).unwrap_or(-1)),
        discount: discount_kind.map(|kind| {
            let kind = Some(kind.trim())
                .filter(|kind| !kind.is_empty())
                .map(str::to_string);
            let value = discount_number(kind.as_deref(), discount_value.unwrap_or(""));
            (kind, value)
        }),
    }
}

/// A typed discount value by its kind: a percent may carry
/// its sign, a yen amount its commas.
fn discount_number(kind: Option<&str>, raw: &str) -> Option<i64> {
    if kind == Some("percent") {
        crate::validation::percent_number(raw)
    } else {
        crate::validation::whole_number(raw)
    }
}

/// The words for a payment that was not recorded.
fn pay_refusal_text(
    text: &crate::staff_text::StaffText,
    refusal: &billing_service::PayRefusal,
) -> String {
    match refusal {
        billing_service::PayRefusal::AmountOutOfRange { remaining } => {
            text.fill1(text.pay_amount_invalid, display_price(*remaining))
        }
        billing_service::PayRefusal::BillChanged { remaining } => {
            text.fill1(text.msg_bill_balance_changed, display_price(*remaining))
        }
        billing_service::PayRefusal::DiscountNotSaved => text.msg_discount_not_saved.to_string(),
    }
}

/// The counter payment form.
#[derive(Deserialize)]
pub struct CounterPayForm {
    /// cash / card_external.
    pub method: String,
    /// Tendered amount for cash (yen), as typed.
    #[serde(default)]
    pub tendered_yen: Option<String>,
    /// The part to record (DV-20), as typed. Empty or absent
    /// means the whole balance due; anything that is not a
    /// whole yen amount of at least 1 is refused.
    #[serde(default)]
    pub amount_yen: Option<String>,
    /// The balance the screen showed; another balance on the
    /// bill refuses the payment.
    #[serde(default)]
    pub seen_yen: Option<String>,
    /// A discount typed on the screen but not applied yet:
    /// its kind...
    #[serde(default)]
    pub unsaved_discount_kind: Option<String>,
    /// ...and its value, as typed.
    #[serde(default)]
    pub unsaved_discount_value: Option<String>,
}

/// POST /admin/billing/{id}/pay — records one counter
/// payment: the whole balance (closing the session with its
/// receipt) or a part of it (DV-20, the session stays
/// bill_requested until the parts reach the frozen total).
pub async fn pay(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CounterPayForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let text = crate::session::staff_text(&session).await;
    let refuse = |message: String| async {
        if hx {
            bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
        } else {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
    };
    let amount = match form.amount_yen.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(raw) => match crate::validation::whole_number(raw) {
            Some(value) if value >= 1 => Some(value),
            _ => {
                let remaining = billing_service::compute_bill(&pool, id)
                    .await
                    .map(|bill| bill.remaining)
                    .unwrap_or(0);
                return refuse(
                    text.pay_amount_invalid
                        .replace("{}", &display_price(remaining)),
                )
                .await;
            }
        },
    };
    let tendered = match form.tendered_yen.as_deref().map(str::trim) {
        // A card payment has no cash handed over.
        _ if form.method != "cash" => None,
        None | Some("") => None,
        Some(raw) => match crate::validation::whole_number(raw) {
            Some(value) if (0..=MAX_TENDERED_YEN).contains(&value) => Some(value),
            _ if hx => return field_refusal("bill-pay-error", text.pay_tendered_invalid),
            _ => return refuse(text.pay_tendered_invalid.to_string()).await,
        },
    };
    let seen = seen_bill(
        form.seen_yen.as_deref(),
        form.unsaved_discount_kind.as_deref(),
        form.unsaved_discount_value.as_deref(),
    );
    let outcome = match billing_service::record_counter_payment(
        &pool,
        staff.id,
        id,
        &form.method,
        tendered,
        amount,
        &seen,
    )
    .await
    {
        Ok(Ok(outcome)) => Ok(outcome),
        Ok(Err(refusal)) => return refuse(pay_refusal_text(&text, &refusal)).await,
        Err(e) => Err(e),
    };
    match outcome {
        Ok(outcome) => {
            // A cash payment with change earns a notice on
            // the reloaded page: the change is the one
            // number staff must act on while they still
            // hold the money the customer handed them.
            let notice = match &outcome.payment {
                Some(payment) if payment.method == PaymentMethod::Cash => payment
                    .change_yen
                    .filter(|change| *change > 0)
                    .map(|change| {
                        let text = crate::staff_text::current();
                        text.fill1(
                            text.msg_cash_payment_recorded_change_to,
                            display_price(change),
                        )
                    }),
                _ => None,
            };
            // UX-C2: the change card, from the payment row as
            // recorded (cash only; a card payment has none).
            let change_card = outcome.payment.as_ref().and_then(|payment| {
                crate::views::staff::ChangeCardTemplate::for_payment(&text, payment)
            });
            let outcome_open = !outcome.session_closed;
            let part_amount = outcome.payment.as_ref().map_or(0, |p| p.amount_yen);
            // The payment (or zero close) audited itself in
            // its transaction (app review M3).
            // A part of a split bill (DV-20): say what was
            // taken and what is still due.
            let notice = if outcome_open {
                let remaining = billing_service::compute_bill(&pool, id)
                    .await
                    .map(|bill| bill.remaining)
                    .unwrap_or(0);
                let part = text
                    .pay_part_recorded
                    .replacen("{}", &display_price(part_amount), 1)
                    .replacen("{}", &display_price(remaining), 1);
                Some(match notice {
                    Some(change) => format!("{part} {change}"),
                    None => part,
                })
            } else {
                notice
            };
            if hx {
                let flash = notice.or_else(|| {
                    Some(
                        crate::staff_text::current()
                            .msg_payment_recorded
                            .to_string(),
                    )
                });
                let answer = bill_body_answer(&pool, &session, &staff, id, flash, false).await;
                return super::append_html(answer, super::change_card_oob(change_card)).await;
            }
            match notice {
                Some(message) => Redirect::to(&format!(
                    "/admin/billing/{id}?notice={}",
                    urlencoding(&message)
                ))
                .into_response(),
                None => back(&format!("/admin/billing/{id}"), None),
            }
        }
        Err(crate::error::AppError::Conflict(message)) => {
            if hx {
                bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
            } else {
                back(&format!("/admin/billing/{id}"), Some(message))
            }
        }
        Err(e) => super::server_error("counter payment failed", &e),
    }
}

/// POST /admin/billing/{id}/unlock — back to open.
/// Unlocking drops the frozen total and the bill
/// discount, so it is a correction: it needs
/// `register_admin` (spec §6.1) and a reason, which the
/// audit row keeps.
pub async fn unlock(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<UnlockForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    let text = crate::session::staff_text(&session).await;
    match crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_REGISTER_ADMIN,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => {
            return super::forbidden(
                text.ui_unlock_back_to_ordering,
                text.msg_unlock_needs_register_admin,
            );
        }
        Err(e) => return super::server_error("unlock permission check failed", &e),
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let reason = form.reason.as_deref().unwrap_or("").trim().to_string();
    if reason.is_empty() {
        let message = text.msg_an_unlock_needs_a_reason.to_string();
        return if hx {
            bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
        } else {
            back(&format!("/admin/billing/{id}"), Some(message))
        };
    }
    let reason: String = reason.chars().take(200).collect();
    match billing_service::unlock_bill(&pool, id, staff.id).await {
        Ok(()) => {
            super::audit(
                &pool,
                Some(staff.id),
                "billing.unlock",
                Some("table_session"),
                Some(id),
                Some(&reason),
            )
            .await;
            if hx {
                bill_body_answer(&pool, &session, &staff, id, None, false).await
            } else {
                back(&format!("/admin/billing/{id}"), None)
            }
        }
        Err(crate::error::AppError::Conflict(message)) => {
            let message = if message == billing_service::UNLOCK_HAS_PAYMENT {
                crate::session::staff_text(&session)
                    .await
                    .bill_unlock_has_payment
                    .to_string()
            } else {
                message
            };
            if hx {
                bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
            } else {
                back(&format!("/admin/billing/{id}"), Some(message))
            }
        }
        Err(e) => super::server_error("billing unlock failed", &e),
    }
}

/// What the counter would record right now: the
/// remaining balance, never negative.
fn collect_yen(bill: &billing_service::Bill) -> i64 {
    bill.remaining.max(0)
}

/// The bill discount form (design sections 3.2/3.5).
#[derive(Deserialize)]
pub struct DiscountForm {
    /// 'yen', 'percent', or empty to clear.
    pub kind: Option<String>,
    /// The entered value (yen or whole percent), as typed.
    #[serde(default)]
    pub value: Option<String>,
    /// The receipt label.
    pub label: Option<String>,
}

/// The register_admin gate for the refund actions.
async fn refund_gate(pool: &PgPool, staff_id: i64) -> Result<(), String> {
    match crate::services::staff_auth::has_permission(
        pool,
        staff_id,
        crate::models::staff::PERMISSION_REGISTER_ADMIN,
    )
    .await
    {
        Ok(true) => Ok(()),
        Ok(false) => Err(crate::staff_text::current()
            .msg_refunds_need_the_register_admin
            .to_string()),
        Err(e) => {
            // App review L11: the cause goes to the log; the
            // screen shows the catalogue's generic error.
            tracing::error!("refund permission check failed: {e}");
            Err(crate::staff_text::current().err_server_message.to_string())
        }
    }
}

/// POST /admin/billing/{id}/discount — sets or clears the
/// session's bill discount (order_update gate). On a
/// bill_requested session with no payments, the billing
/// service re-freezes with the discount; after a payment
/// exists it refuses. A value that cannot be read, or is out
/// of range, is refused beside its field.
pub async fn discount(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<DiscountForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    let table_session = match guard_session(&pool, &session, &staff, id).await {
        Ok(found) => found,
        Err(response) => return response,
    };
    let permitted = crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_ORDER_UPDATE,
    )
    .await;
    match permitted {
        Ok(true) => {}
        Ok(false) => {
            let message = crate::staff_text::current()
                .msg_discounts_need_the_counter_order
                .to_string();
            if hx {
                return bill_body_answer(&pool, &session, &staff, id, Some(message), true).await;
            }
            return back(&format!("/admin/billing/{id}"), Some(message));
        }
        Err(e) => return super::server_error("permission check failed", &e),
    }
    let kind = form
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|kind| !kind.is_empty());
    let typed = form.value.as_deref().unwrap_or("").trim();
    let value = discount_number(kind, typed);
    let refusal = match kind {
        // Choosing no discount removes the saved one; with none
        // saved, a value alone says a kind is still missing.
        None if !typed.is_empty() && table_session.bill_discount_kind.is_none() => {
            Some(crate::staff_text::current().msg_choose_discount_kind)
        }
        None => None,
        Some("percent") if value.is_some_and(|value| (1..=100).contains(&value)) => None,
        Some("yen") if value.is_some_and(|value| value > 0) => None,
        Some(_) => Some(crate::staff_text::current().msg_enter_a_yen_amount_over),
    };
    if let Some(message) = refusal {
        if hx {
            return field_refusal("bill-discount-error", message);
        }
        return back(&format!("/admin/billing/{id}"), Some(message.to_string()));
    }
    let input = kind.map(|kind| billing_service::BillDiscountInput {
        kind: kind.to_string(),
        value: value.unwrap_or(0),
        label: form
            .label
            .as_deref()
            .map(str::trim)
            .filter(|label| !label.is_empty())
            .map(str::to_string),
    });
    match billing_service::set_session_bill_discount(&pool, id, input.as_ref(), staff.id).await {
        Ok(_) => {
            if hx {
                bill_body_answer(
                    &pool,
                    &session,
                    &staff,
                    id,
                    Some(crate::staff_text::current().msg_discount_saved.to_string()),
                    false,
                )
                .await
            } else {
                back(&format!("/admin/billing/{id}"), None)
            }
        }
        Err(crate::error::AppError::Conflict(message)) => {
            if hx {
                bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
            } else {
                back(&format!("/admin/billing/{id}"), Some(message))
            }
        }
        Err(e) => super::server_error("billing discount failed", &e),
    }
}

/// The unlock form (spec §6.1: a correction, so a reason).
#[derive(Deserialize)]
pub struct UnlockForm {
    /// Why the bill is unlocked (required).
    pub reason: Option<String>,
}

/// The whole-bill void form.
#[derive(Deserialize)]
pub struct VoidBillForm {
    /// Why the bill is voided (required).
    pub reason: String,
}

/// The comp form: which order, and why (DV-3).
#[derive(Debug, serde::Deserialize)]
pub struct CompForm {
    /// The served / ready order to remove from the bill.
    pub order_id: String,
    /// Why (required).
    #[serde(default)]
    pub reason: String,
}

/// POST /admin/billing/{id}/comp — "Remove from bill"
/// (DV-3): register_admin comps a served or ready order of
/// this session with a reason. The order is cancelled with
/// no stock restore; a frozen bill is re-frozen in the same
/// transaction. Refused once the bill has a payment.
pub async fn comp(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CompForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let text = crate::session::staff_text(&session).await;
    let (pool_ref, session_ref, staff_ref) = (&pool, &session, &staff);
    let answer = |message: String, is_error: bool| async move {
        if hx {
            bill_body_answer(
                pool_ref,
                session_ref,
                staff_ref,
                id,
                Some(message),
                is_error,
            )
            .await
        } else if is_error {
            back(&format!("/admin/billing/{id}"), Some(message))
        } else {
            Redirect::to(&format!(
                "/admin/billing/{id}?notice={}",
                urlencoding(&message)
            ))
            .into_response()
        }
    };
    match crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_REGISTER_ADMIN,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => {
            return super::forbidden(text.comp_heading, text.comp_refused_permission);
        }
        Err(e) => return super::server_error("comp permission check failed", &e),
    }
    // The order must belong to this session (and so to the
    // working branch): any other id reads as absent.
    let Ok(order_id) = form.order_id.trim().parse::<i64>() else {
        return super::not_found();
    };
    match crate::repositories::order_repository::find(&pool, order_id).await {
        Ok(Some(order)) if order.table_session_id == Some(id) => {}
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("comp order load failed", &e),
    }
    match billing_service::comp_order(&pool, order_id, staff.id, &form.reason).await {
        Ok(Ok(_previous)) => {
            answer(text.comp_done.replace("{}", &order_id.to_string()), false).await
        }
        Ok(Err(refusal)) => {
            use billing_service::CompRefusal;
            let message = match refusal {
                CompRefusal::NoReason => text.comp_refused_no_reason,
                CompRefusal::WrongStatus => text.comp_refused_status,
                CompRefusal::HasPayment => text.comp_refused_payment,
                CompRefusal::Closed => text.comp_refused_closed,
                CompRefusal::Moved => text.comp_refused_moved,
                CompRefusal::ClosedDate => text.msg_bill_date_closed,
            };
            answer(message.to_string(), true).await
        }
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("comp failed", &e),
    }
}

/// POST /admin/billing/{id}/void — voids the session's
/// bill (register_admin): full-remainder void refunds on
/// every refundable payment, the session stamped voided
/// and its orders moved to voided.
pub async fn void_bill(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
    Form(form): Form<VoidBillForm>,
) -> Response {
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return back(&format!("/admin/billing/{id}"), Some(message));
    }
    match crate::services::refund_service::void_bill(
        &pool,
        staff.id,
        crate::services::refund_service::RefundOwner::Session(id),
        &form.reason,
    )
    .await
    {
        Ok(_refund_ids) => {
            // The void audited itself in its transaction (app review M3).
            back(&format!("/admin/billing/{id}"), None)
        }
        Err(crate::error::AppError::Conflict(message)) => {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("billing void failed", &e),
    }
}

/// POST /admin/billing/{id}/refund — an item return
/// against one of the session's payments
/// (register_admin). The form carries payment_id,
/// reason, and qty_{order_item_id} fields. A refusal is shown
/// in the form, which keeps what was typed.
pub async fn refund(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<std::collections::HashMap<String, String>>,
) -> Response {
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let refuse = |message: String| {
        if hx {
            field_refusal("bill-return-error", &message)
        } else {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
    };
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return refuse(message);
    }
    let Some(payment_id) = form
        .get("payment_id")
        .and_then(|value| value.parse::<i64>().ok())
    else {
        return refuse(
            crate::staff_text::current()
                .msg_choose_the_payment_the_money
                .to_string(),
        );
    };
    let reason = form.get("reason").map(String::as_str).unwrap_or("");
    let lines = match crate::services::refund_service::return_lines_from_form(&form) {
        Ok(lines) => lines,
        Err(crate::error::AppError::Conflict(message)) => return refuse(message),
        Err(e) => return super::server_error("billing refund failed", &e),
    };
    match crate::services::refund_service::create_item_return(
        &pool,
        staff.id,
        crate::services::refund_service::RefundOwner::Session(id),
        payment_id,
        reason,
        &lines,
    )
    .await
    {
        Ok(refund_id) => {
            // The return audited itself in its transaction (app review M3).
            if !hx {
                return back(&format!("/admin/billing/{id}"), None);
            }
            let text = crate::staff_text::current();
            let flash = match crate::repositories::refund_repository::find(&pool, refund_id).await {
                Ok(Some(refund)) => {
                    Some(text.fill1(text.msg_return_recorded, display_price(refund.amount_yen)))
                }
                _ => None,
            };
            bill_body_answer(&pool, &session, &staff, id, flash, false).await
        }
        Err(crate::error::AppError::Conflict(message)) => refuse(message),
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("billing refund failed", &e),
    }
}

/// The Square start form: just the part amount, as typed.
#[derive(serde::Deserialize)]
pub struct SquarePayForm {
    /// The part to send to the terminal (DV-20 shape):
    /// empty means the whole balance still collectable;
    /// anything that is not a whole yen amount of at
    /// least 1 is refused.
    #[serde(default)]
    pub amount_yen: Option<String>,
    /// The balance the screen showed (as on the counter form).
    #[serde(default)]
    pub seen_yen: Option<String>,
    /// A typed discount not applied yet: its kind...
    #[serde(default)]
    pub unsaved_discount_kind: Option<String>,
    /// ...and its value, as typed.
    #[serde(default)]
    pub unsaved_discount_value: Option<String>,
}

/// POST /admin/billing/{id}/square — sends a payment to
/// the Square terminal. The payment settles later, through
/// Square's verified webhook or the reconcile sweep; this
/// handler only starts it and re-renders the bill body,
/// which then shows the waiting panel.
pub async fn square_start(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<SquarePayForm>,
) -> Response {
    // Square is deferred (first-release scope, RS-21): with no
    // credentials configured its routes do not exist.
    if !crate::config::CONFIG.square_configured() {
        return super::not_found();
    }
    let hx = super::is_hx(&headers);
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let text = crate::session::staff_text(&session).await;
    let refuse = |message: String| async {
        if hx {
            bill_body_answer(&pool, &session, &staff, id, Some(message), true).await
        } else {
            back(&format!("/admin/billing/{id}"), Some(message))
        }
    };
    let amount = match form.amount_yen.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(raw) => match crate::validation::whole_number(raw) {
            Some(value) if value >= 1 => Some(value),
            _ => {
                let remaining = billing_service::compute_bill(&pool, id)
                    .await
                    .map(|bill| bill.remaining)
                    .unwrap_or(0);
                return refuse(
                    text.pay_amount_invalid
                        .replace("{}", &display_price(remaining)),
                )
                .await;
            }
        },
    };
    let seen = seen_bill(
        form.seen_yen.as_deref(),
        form.unsaved_discount_kind.as_deref(),
        form.unsaved_discount_value.as_deref(),
    );
    match crate::services::square_service::start_session_payment(&pool, staff.id, id, amount, &seen)
        .await
    {
        Ok(
            crate::services::square_service::SquareStart::Started { .. }
            | crate::services::square_service::SquareStart::Unconfirmed { .. },
        ) => {
            if hx {
                bill_body_answer(&pool, &session, &staff, id, None, false).await
            } else {
                back(&format!("/admin/billing/{id}"), None)
            }
        }
        Ok(crate::services::square_service::SquareStart::Refused { remaining }) => {
            refuse(
                text.pay_amount_invalid
                    .replace("{}", &display_price(remaining)),
            )
            .await
        }
        Ok(crate::services::square_service::SquareStart::BillMoved(refusal)) => {
            refuse(pay_refusal_text(&text, &refusal)).await
        }
        Ok(crate::services::square_service::SquareStart::TerminalUnreachable) => {
            refuse(text.square_unreachable.to_string()).await
        }
        Err(crate::error::AppError::Conflict(message)) => refuse(message).await,
        Err(e) => {
            tracing::error!("square start failed for session {id}: {e:?}");
            refuse(text.square_unreachable.to_string()).await
        }
    }
}

/// GET /admin/billing/{id}/square/status — the waiting
/// panel's poll: re-checks this session's pending Square
/// checkouts against Square, then re-renders the bill
/// body. A lost webhook is healed here within seconds,
/// even before the reconcile worker's next sweep.
pub async fn square_status(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    Path(id): Path<i64>,
) -> Response {
    // Square is deferred (first-release scope, RS-21): with no
    // credentials configured its routes do not exist.
    if !crate::config::CONFIG.square_configured() {
        return super::not_found();
    }
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    if let Ok(bill) = billing_service::compute_bill(&pool, id).await {
        for payment in &bill.payments {
            if payment.method == PaymentMethod::Square && payment.status == PaymentStatus::Pending {
                // Phase 5: a row whose create timed out gets its
                // checkout attached here, then settles.
                let _ = crate::services::square_service::sync_pending_payment(
                    &pool, payment.id, "poll",
                )
                .await;
            }
        }
    }
    bill_body_answer(&pool, &session, &staff, id, None, false).await
}

/// POST /admin/billing/{id}/alerts/{alert_id}/resolve —
/// marks one open payment alert of the bill checked (phase
/// 5). Register admins only, like refunds; audited.
pub async fn alert_resolve(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path((id, alert_id)): Path<(i64, i64)>,
) -> Response {
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return if hx {
            bill_body_answer(&pool, &session, &staff, id, Some(message), false).await
        } else {
            back(&format!("/admin/billing/{id}"), Some(message))
        };
    }
    let result: Result<bool, crate::error::AppError> = async {
        let mut tx = pool.begin().await?;
        let found = crate::repositories::payment_repository::resolve_alert_in_tx(
            &mut tx, alert_id, id, staff.id,
        )
        .await?;
        if found {
            crate::repositories::audit_repository::record(
                &mut *tx,
                Some(staff.id),
                "payment_alert.resolve",
                Some("table_session"),
                Some(id),
                Some(&format!("payment alert #{alert_id} marked checked")),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(found)
    }
    .await;
    match result {
        Ok(true) | Ok(false) => {
            if hx {
                bill_body_answer(&pool, &session, &staff, id, None, false).await
            } else {
                back(&format!("/admin/billing/{id}"), None)
            }
        }
        Err(e) => super::server_error("payment alert resolve failed", &e),
    }
}

/// POST /admin/billing/{id}/square/{payment_id}/cancel —
/// cancels the pending checkout on the terminal and
/// re-renders the bill body (back to the pay panel).
pub async fn square_cancel(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path((id, payment_id)): Path<(i64, i64)>,
) -> Response {
    // Square is deferred (first-release scope, RS-21): with no
    // credentials configured its routes do not exist.
    if !crate::config::CONFIG.square_configured() {
        return super::not_found();
    }
    if let Some(response) = gate(&pool, &session, &staff).await {
        return response;
    }
    if let Err(response) = guard_session(&pool, &session, &staff, id).await {
        return response;
    }
    let owned = crate::repositories::payment_repository::find(&pool, payment_id)
        .await
        .ok()
        .flatten()
        .is_some_and(|p| p.table_session_id == Some(id) && p.method == PaymentMethod::Square);
    if !owned {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    }
    let _ = crate::services::square_service::cancel_session_payment(&pool, payment_id).await;
    let hx = super::is_hx(&headers);
    if hx {
        bill_body_answer(&pool, &session, &staff, id, None, false).await
    } else {
        back(&format!("/admin/billing/{id}"), None)
    }
}
