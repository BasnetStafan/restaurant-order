//! Staff orders (floor) page: today's orders with filters,
//! status advance and cancel. The transitions are the spec's
//! state machine; anything else is refused with a page error.

use crate::models::ordering::PaymentStatus;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;

use crate::controllers::render;
use crate::error::AppError;
use crate::pricing::display_price;
use crate::repositories::order_repository::{BoardFilter, BoardPreset, BoardTab};
use crate::repositories::{
    order_repository, payment_repository, print_job_repository, staff_call_repository,
    table_session_repository,
};
use crate::services::line_cancel::{self, LinePick};
use crate::session::CurrentStaff;
use crate::views::staff::items::SelectOption;
use crate::views::staff::jst_text;
use crate::views::staff::orders::{
    BoardLineView, BoardLink, BoardScope, FailedPrintRow, InFlightPrintRow, OpenCallView,
    OrdersBoardTemplate, RefusalView, RowRefusal, StaffOrderRowView, StaffOrdersTemplate,
};

/// Query of the orders page: the filters.
#[derive(Deserialize)]
pub struct ListQuery {
    /// Kind filter: "dine_in" / "takeout" / absent (an
    /// empty value counts as absent: the form's "All").
    pub kind: Option<String>,
    /// Status filter / absent (empty counts as absent).
    pub status: Option<String>,
    /// Table session filter / absent (an empty value
    /// counts as absent: the form's "All tables").
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub table_session: Option<i64>,
    /// Free-text search (W7): pickup number substring,
    /// customer phone suffix, or the exact order ID.
    pub q: Option<String>,
    /// A page error carried over a redirect.
    pub error: Option<String>,
    /// A confirmation carried over a redirect (Reprint all).
    pub notice: Option<String>,
    /// The list page (1-based; clamped by the pager).
    #[serde(default, deserialize_with = "super::empty_as_none_i64")]
    pub page: Option<i64>,
    /// The role preset (UX-K6): "all" / "kitchen" / "service";
    /// absent for the device's last choice.
    pub preset: Option<String>,
    /// The view tab: "all" / "inflight" / "print".
    pub tab: Option<String>,
}

/// The advance form.
#[derive(Deserialize)]
pub struct AdvanceForm {
    /// The status to move to.
    pub to: String,
    /// Pickup payment method (takeout pay-at-pickup
    /// advancing to picked_up, design section 5.4):
    /// cash / card_external.
    pub method: Option<String>,
    /// The status the button was drawn for. The move is refused
    /// when the order has left it since, so a second tap or a
    /// stale screen never moves an order a further step.
    pub from: Option<String>,
    /// Tendered amount for a cash pickup payment, as typed.
    pub tendered_yen: Option<String>,
    /// Where to return to.
    #[serde(flatten)]
    pub ret: BoardReturn,
}

/// The cancel form.
#[derive(Deserialize)]
pub struct CancelForm {
    /// Why the order is cancelled (goes to the audit log).
    #[serde(default)]
    pub reason: String,
    /// One dish of the order, as "line:shown" (see
    /// `line_cancel::LinePick`); absent for the whole order.
    pub what: Option<String>,
    /// How many portions of it; empty for all.
    #[serde(default)]
    pub quantity: String,
    /// Where to return to.
    #[serde(flatten)]
    pub ret: BoardReturn,
}

/// The board's active filters, posted back by every row
/// form so an action returns to the same filtered list
/// (U7 — the house rule for list work).
#[derive(Deserialize, Default)]
pub struct BoardReturn {
    /// Kind filter value ("" when unset).
    pub f_kind: Option<String>,
    /// Status filter value ("" when unset).
    pub f_status: Option<String>,
    /// Table session filter value ("" when unset).
    pub f_table: Option<String>,
    /// The search text.
    pub f_q: Option<String>,
    /// The list page.
    pub f_page: Option<String>,
    /// The role preset.
    pub f_preset: Option<String>,
    /// The view tab.
    pub f_tab: Option<String>,
    /// The originating live screen (W7): "kitchen" or
    /// "service" returns there instead of the board.
    pub ret: Option<String>,
    /// The order and the form this post came from, with what
    /// was typed: a refusal is shown beside that order and the
    /// entry is kept.
    #[serde(skip)]
    pub attempt: Option<RefusalView>,
}

impl BoardReturn {
    /// Records the post's order and form, so a refusal lands
    /// there; the caller adds what was typed.
    fn attempted(&mut self, order_id: i64, form: &'static str) -> &mut RefusalView {
        self.attempt.insert(RefusalView {
            order_id,
            form,
            ..RefusalView::default()
        })
    }

    /// Builds a message in the language of the screen it goes
    /// to: the kitchen display is English for everyone, every
    /// other screen speaks the account's language.
    fn say<T>(&self, make: impl FnOnce(&crate::staff_text::StaffText) -> T) -> T {
        if self.ret.as_deref() == Some("kitchen") {
            make(&crate::staff_text::texts(crate::staff_text::Locale::En))
        } else {
            make(&crate::staff_text::current())
        }
    }

    /// The board query these filters stand for.
    fn query(&self, notice: Option<String>) -> ListQuery {
        ListQuery {
            kind: self.f_kind.clone(),
            status: self.f_status.clone(),
            table_session: self.f_table.as_deref().and_then(|v| v.parse().ok()),
            q: self.f_q.clone(),
            error: None,
            notice,
            page: self.f_page.as_deref().and_then(|v| v.parse().ok()),
            preset: self.f_preset.clone(),
            tab: self.f_tab.clone(),
        }
    }

    /// The board URL carrying these filters (and an error
    /// when given).
    fn url(&self, error: Option<&str>) -> String {
        // W7: actions taken from a live screen (the KDS,
        // the service view) return to that screen, not to
        // the board they were borrowed from.
        if let Some(home) = match self.ret.as_deref() {
            Some("kitchen") => Some("/admin/kitchen"),
            Some("service") => Some("/admin/service"),
            _ => None,
        } {
            return match error {
                Some(message) => format!("{home}?error={}", urlencoding(message)),
                None => home.to_string(),
            };
        }
        let mut params: Vec<String> = Vec::new();
        for (name, value) in [
            ("kind", &self.f_kind),
            ("status", &self.f_status),
            ("table_session", &self.f_table),
            ("q", &self.f_q),
            ("preset", &self.f_preset),
            ("tab", &self.f_tab),
            ("page", &self.f_page),
        ] {
            if let Some(value) = value.as_deref().filter(|v| !v.is_empty()) {
                params.push(format!("{name}={}", urlencoding(value)));
            }
        }
        if let Some(message) = error {
            params.push(format!("error={}", urlencoding(message)));
        }
        if params.is_empty() {
            "/admin/orders".to_string()
        } else {
            format!("/admin/orders?{}", params.join("&"))
        }
    }
}

/// The next status allowed from `status` for `kind`, with its
/// button label; None when the order is in a final state. An
/// order with nothing for the kitchen takes the floor's steps.
fn next_status(kind: &str, status: &str, counter_only: bool) -> Option<(String, String)> {
    // The transition table itself is the ONE machine
    // definition in models::ordering (W7); this wrapper
    // only attaches the board's button labels.
    let next = if counter_only {
        crate::models::ordering::next_floor_status(kind, status)
    } else {
        crate::models::ordering::next_status(kind, status)
    };
    next.map(|status| {
        let label = match status {
            "cooking" => crate::staff_text::current().msg_start_cooking,
            "served" => crate::staff_text::current().msg_mark_served,
            "ready" => crate::staff_text::current().msg_mark_ready,
            "picked_up" => crate::staff_text::current().msg_mark_picked_up,
            _ => crate::staff_text::current().msg_advance,
        };
        (status.to_string(), label.to_string())
    })
}

/// Whether an order may still be cancelled from the board
/// or the KDS (spec §8.5): only before it is served.
fn can_cancel(status: &str) -> bool {
    // DV-3: a served or ready order is no longer cancelled
    // from the board; it is comped ("Remove from bill") by
    // register_admin on its bill, with a reason.
    matches!(status, "placed" | "cooking" | "awaiting_payment")
}

/// A filter value as the repository expects it: the board
/// form's "All" options arrive as empty strings, and an
/// empty (or whitespace-only) value means the filter is
/// unset, never a value to match. Real values pass through
/// untouched.
fn non_empty_filter(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty())
}

/// Select options helper.
fn options(values: Vec<(&str, &str)>, current: &str) -> Vec<SelectOption> {
    values
        .into_iter()
        .map(|(value, label)| SelectOption {
            value: value.to_string(),
            label: label.to_string(),
            selected: value == current,
        })
        .collect()
}

/// The display label for an order status: the same
/// catalogue words the board's status chips use, so one
/// state reads one way across the chips, the row pills and
/// the Status filter. Unknown codes fall back to the code.
fn status_label(text: &crate::staff_text::StaffText, status: &str) -> String {
    text.status_word(status).to_string()
}

/// Refuses an order-scoped handler when the order
/// belongs to another branch (W1): cross-branch orders
/// read as absent on the staff surface.
#[allow(clippy::result_large_err)]
async fn guard_order(
    pool: &PgPool,
    http_session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    id: i64,
) -> Result<crate::models::ordering::Order, Response> {
    let (branch_id, _b) = crate::session::branch_context(pool, http_session, staff).await;
    match order_repository::find(pool, id).await {
        Ok(Some(order)) if order.branch_id == branch_id => Ok(order),
        Ok(_) => Err(super::not_found()),
        Err(e) => Err(super::server_error("order load failed", &e)),
    }
}

/// The orders page.
/// The board's gate (W2): the orders board opens to any
/// of the orders, service and kitchen permissions — the
/// floor and the kitchen work from the same list until
/// W7 gives them their own screens. Read fresh from the
/// account row on every request; voiding and refunding
/// keep their own register_admin gate below.
async fn board_gate(pool: &PgPool, staff_id: i64) -> Option<Response> {
    match crate::services::staff_auth::has_any_permission(
        pool,
        staff_id,
        &[
            crate::models::staff::PERMISSION_ORDERS,
            crate::models::staff::PERMISSION_SERVICE,
            crate::models::staff::PERMISSION_KITCHEN,
        ],
    )
    .await
    {
        Ok(true) => None,
        Ok(false) => Some(super::forbidden(
            crate::staff_text::current().msg_the_orders_board_is_not,
            crate::staff_text::current().msg_orders_board_forbidden,
        )),
        Err(e) => Some(super::server_error("permission check failed", &e)),
    }
}

/// The board's data, built once for the full page and
/// the fragment answers (HTMX build). An early refusal
/// rides Err as the response the page would have
/// returned.
#[allow(clippy::result_large_err)]
async fn build_list(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    mut query: ListQuery,
    mut refusal: Option<RefusalView>,
) -> Result<StaffOrdersTemplate, Response> {
    if let Some(response) = board_gate(pool, staff.id).await {
        return Err(response);
    }
    let (branch_id, branches) = crate::session::branch_context(pool, session, staff).await;
    // The filter form's "All" options submit empty strings;
    // unset filters must reach the repository as None, not
    // as values that match nothing (NEW-BTN-2).
    query.kind = non_empty_filter(query.kind);
    query.status = non_empty_filter(query.status);
    query.q = non_empty_filter(query.q);
    // The preset a device starts from follows the account's
    // role (UX-K6) until one is chosen.
    let role_preset = match staff.role.as_deref() {
        Some(crate::models::staff::ROLE_KITCHEN) => BoardPreset::Kitchen,
        Some(crate::models::staff::ROLE_SERVICE) => BoardPreset::Service,
        _ => BoardPreset::All,
    };
    let preset = query
        .preset
        .as_deref()
        .and_then(BoardPreset::parse)
        .unwrap_or(role_preset);
    let tab = BoardTab::parse(query.tab.as_deref().unwrap_or_default());
    query.preset = Some(preset.as_str().to_string());
    query.tab = (tab != BoardTab::All).then(|| tab.as_str().to_string());
    let search = query.q.as_deref().map(crate::validation::half_width);
    let filter = BoardFilter {
        kind: query.kind.as_deref(),
        status: query.status.as_deref(),
        table_session_id: query.table_session,
        search: search.as_deref(),
        preset,
    };

    // The table filter options come from one DISTINCT query
    // (D3): a table with no orders today is not a useful
    // filter, and the full list no longer loads twice.
    let table_pairs = match order_repository::list_today_table_options(pool, branch_id).await {
        Ok(pairs) => pairs,
        Err(e) => return Err(super::server_error("orders load failed", &e)),
    };
    let mut table_options = vec![SelectOption {
        value: String::new(),
        label: crate::staff_text::current().msg_all_tables.to_string(),
        selected: query.table_session.is_none(),
    }];
    for (ts_id, label) in table_pairs {
        table_options.push(SelectOption {
            value: ts_id.to_string(),
            label: crate::staff_text::current().table_name(&label),
            selected: query.table_session == Some(ts_id),
        });
    }

    // One page of today's orders (D1), with the failed
    // print jobs of the whole page fetched as one set
    // query (D3).
    let per_page = crate::config::CONFIG.staff_per_page;
    // The tab counts cover every matching order, not only the
    // rendered page (DV-8); the open tab's count is the
    // pager's total.
    let (tab_all_count, tab_inflight_count, tab_print_count) =
        match order_repository::count_today_tabs(pool, branch_id, &filter).await {
            Ok(counts) => counts,
            Err(e) => return Err(super::server_error("orders count failed", &e)),
        };
    let total = match tab {
        BoardTab::All => tab_all_count,
        BoardTab::InFlight => tab_inflight_count,
        BoardTab::Print => tab_print_count,
    };
    let (limit, offset) = crate::pagination::page_window(query.page.unwrap_or(1), total, per_page);
    let rows = match order_repository::list_today_paged(
        pool, branch_id, &filter, tab, limit, offset,
    )
    .await
    {
        Ok(rows) => rows,
        Err(e) => return Err(super::server_error("orders load failed", &e)),
    };
    let order_ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let mut failed_by_order: std::collections::HashMap<i64, Vec<i64>> =
        std::collections::HashMap::new();
    match print_job_repository::failed_ids_for_orders(pool, &order_ids).await {
        Ok(pairs) => {
            for (order_id, job_id) in pairs {
                failed_by_order.entry(order_id).or_default().push(job_id);
            }
        }
        Err(e) => return Err(super::server_error("failed print jobs load failed", &e)),
    }
    let paid_orders = match payment_repository::paid_order_ids(pool, &order_ids).await {
        Ok(paid) => paid,
        Err(e) => return Err(super::server_error("paid orders load failed", &e)),
    };
    // W7: the page's status histories in one set query —
    // the rows show the preparation durations they prove.
    let events_by_order =
        match order_repository::list_status_events_for_orders(pool, &order_ids).await {
            Ok(map) => map,
            Err(e) => return Err(super::server_error("order history load failed", &e)),
        };
    // Rail: the page's item lines in one set query, for the
    // cards' line lists.
    let mut items_by_order = match order_repository::list_items_for_orders(pool, &order_ids).await {
        Ok(map) => map,
        Err(e) => return Err(super::server_error("order lines load failed", &e)),
    };
    let pager = crate::pagination::pager(query.page.unwrap_or(1), total, per_page, |page| {
        orders_href(&query, page)
    });
    let text = crate::session::staff_text(session).await;
    let can_correct = staff.has_permission(crate::models::staff::PERMISSION_REGISTER_ADMIN);
    let round_phones =
        match crate::repositories::table_phone_repository::round_phones(pool, &order_ids).await {
            Ok(map) => map,
            Err(e) => return Err(super::server_error("round phones load failed", &e)),
        };
    let mut views: Vec<StaffOrderRowView> = Vec::new();
    for row in rows {
        let refused = RowRefusal(refusal.take_if(|r| r.order_id == row.id));
        let failed_jobs = failed_by_order.get(&row.id).cloned().unwrap_or_default();
        let items = items_by_order.remove(&row.id).unwrap_or_default();
        let correction = if can_correct
            && row.kind == "takeout"
            && paid_orders.contains(&row.id)
            && !matches!(row.status.as_str(), "voided" | "cancelled")
        {
            match takeout_correction(pool, row.id, &items, !text.ja, &refused).await {
                Ok(correction) => correction,
                Err(e) => return Err(super::server_error("takeout correction load failed", &e)),
            }
        } else {
            None
        };
        let counter_only = !items
            .iter()
            .any(|line| line.item.printer_target == "kitchen");
        let (lines, rest) = board_lines(&text, &row.status, items);
        let time_text = jst_text(row.created_at);
        let who_label = if row.kind == "dine_in" {
            super::billing::who_label(
                &text,
                round_phones.get(&row.id).copied().flatten(),
                row.entered_by_name.as_ref().map(|_| 0),
            )
        } else {
            None
        };
        views.push(StaffOrderRowView {
            who_label,
            entered_by_label: row
                .entered_by_name
                .as_ref()
                .map(|name| text.fill(text.board_staff_entry, name)),
            id: row.id,
            kind: row.kind.clone(),
            kind_label: if row.kind == "dine_in" {
                text.kds_dine_in
            } else {
                text.kds_takeout
            }
            .to_string(),
            place_label: row
                .pickup_number
                .clone()
                .or(row.table_label)
                .unwrap_or_else(|| "-".to_string()),
            status: row.status.clone(),
            status_label: status_label(&text, &row.status),
            status_class: crate::staff_text::status_class(&row.status),
            total_text: display_price(row.total_yen),
            total_yen: row.total_yen,
            time_hm: time_text.get(11..16).unwrap_or(&time_text).to_string(),
            time_text,
            lines,
            rest,
            next: next_status(&row.kind, &row.status, counter_only),
            can_cancel: can_cancel(&row.status),
            payment_label: match (row.kind.as_str(), row.payment_method.as_deref()) {
                ("takeout", _) if matches!(row.status.as_str(), "voided" | "cancelled") => None,
                ("takeout", _) if paid_orders.contains(&row.id) => {
                    Some(text.order_paid_badge.to_string())
                }
                ("takeout", Some("pickup")) => Some(text.svc_pay_at_pickup.to_string()),
                _ => None,
            },
            failed_jobs,
            urgent: row.priority == "urgent",
            prep_text: events_by_order
                .get(&row.id)
                .map(|events| crate::models::ordering::prep_durations(events))
                .and_then(|d| d.prep_secs)
                .map(|secs| crate::views::staff::duration_badge(&text, secs)),
            needs_pickup_payment: row.kind == "takeout"
                && row.payment_method.as_deref() == Some("pickup")
                && row.status == "ready"
                && !paid_orders.contains(&row.id),
            in_flight: !matches!(
                row.status.as_str(),
                "served" | "picked_up" | "cancelled" | "voided"
            ),
            correction,
            refusal: refused,
        });
    }
    // The refused order is not among these rows (it left the
    // filter, or the page): the message leads the board.
    if let Some(refusal) = refusal {
        query.error = Some(refusal.message);
    }

    let print_panel = match print_panel(pool, &text, branch_id).await {
        Ok(panel) => panel,
        Err(e) => return Err(super::server_error("print panel load failed", &e)),
    };

    let inflight_print_jobs = match print_job_repository::list_in_flight(pool, branch_id, 20).await
    {
        Ok(jobs) => jobs
            .into_iter()
            .map(|job| InFlightPrintRow {
                id: job.id,
                target: job.target,
                kind: job.kind,
                order_text: job
                    .order_id
                    .map(|id| format!("#{id}"))
                    .unwrap_or_else(|| "-".to_string()),
                status: job.status,
                attempts: job.attempts,
                queued_text: jst_text(job.created_at),
            })
            .collect(),
        Err(e) => return Err(super::server_error("in-flight print jobs load failed", &e)),
    };

    let blocked_attempts =
        match crate::repositories::table_phone_repository::blocked_today(pool, branch_id).await {
            Ok(rows) => rows
                .into_iter()
                .map(|row| {
                    let full = jst_text(row.created_at);
                    crate::views::staff::orders::BlockedAttemptView {
                        table_label: row.table_label,
                        kind_text: match row.kind.as_str() {
                            "join_refused" => text.blocked_kind_join,
                            "add_refused" => text.blocked_kind_add,
                            "order_refused" => text.blocked_kind_order,
                            _ => text.blocked_kind_action,
                        }
                        .to_string(),
                        time_text: full.get(11..16).unwrap_or(&full).to_string(),
                        count_text: if row.attempts > 1 {
                            text.fill1(text.blocked_count, row.attempts.to_string())
                        } else {
                            String::new()
                        },
                    }
                })
                .collect(),
            Err(e) => return Err(super::server_error("blocked attempts load failed", &e)),
        };
    let open_calls = match staff_call_repository::list_open(pool, branch_id).await {
        Ok(calls) => calls
            .into_iter()
            .map(|call| {
                let time_text = jst_text(call.created_at);
                OpenCallView::from_call(call, time_text)
            })
            .collect(),
        Err(e) => return Err(super::server_error("staff calls load failed", &e)),
    };

    // The board's status chips: counts of today's
    // orders under the kind/table/search filters (not
    // the status filter).
    let counts = match order_repository::count_today_by_status(
        pool,
        branch_id,
        query.kind.as_deref(),
        query.table_session,
        search.as_deref(),
    )
    .await
    {
        Ok(counts) => counts,
        Err(e) => return Err(super::server_error("board counts load failed", &e)),
    };
    let status_chips = vec![
        crate::views::staff::orders::StatusChip {
            label: text.board_active.to_string(),
            count: counts.pending + counts.preparing + counts.ready,
            class: "",
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_pending.to_string(),
            count: counts.pending,
            class: "status-placed",
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_preparing.to_string(),
            count: counts.preparing,
            class: "status-cooking",
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_ready.to_string(),
            count: counts.ready,
            class: "status-ready",
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_completed.to_string(),
            count: counts.completed,
            class: "status-served",
        },
        crate::views::staff::orders::StatusChip {
            label: text.dash_status_cancelled.to_string(),
            count: counts.cancelled,
            class: "status-cancelled",
        },
    ];
    let board_poll_url = orders_href(&query, pager.current_page);
    let link = |key: &'static str, label: &str, active: bool, preset: &str, tab: &str| BoardLink {
        key,
        label: label.to_string(),
        active,
        href: orders_href(
            &ListQuery {
                kind: query.kind.clone(),
                status: query.status.clone(),
                table_session: query.table_session,
                q: query.q.clone(),
                error: None,
                notice: None,
                page: None,
                preset: Some(preset.to_string()),
                tab: (tab != "all").then(|| tab.to_string()),
            },
            1,
        ),
    };
    let presets = [
        (BoardPreset::All, text.board_preset_all),
        (BoardPreset::Kitchen, text.board_preset_kitchen),
        (BoardPreset::Service, text.board_preset_service),
    ];
    let scope = BoardScope {
        q: query.q.clone().unwrap_or_default(),
        page: pager.current_page,
        preset: preset.as_str(),
        preset_label: presets
            .iter()
            .find(|(value, _)| *value == preset)
            .map(|(_, label)| label.to_string())
            .unwrap_or_default(),
        tab: tab.as_str(),
        role_preset: role_preset.as_str(),
        presets: presets
            .iter()
            .map(|(value, label)| {
                link(
                    value.as_str(),
                    label,
                    *value == preset,
                    value.as_str(),
                    tab.as_str(),
                )
            })
            .collect(),
        tabs: [
            (BoardTab::All, text.board_tab_all, tab_all_count),
            (
                BoardTab::InFlight,
                text.board_tab_inflight,
                tab_inflight_count,
            ),
            (BoardTab::Print, text.board_tab_print, tab_print_count),
        ]
        .into_iter()
        .map(|(value, label, count)| {
            link(
                value.as_str(),
                &format!("{label} ({count})"),
                value == tab,
                preset.as_str(),
                value.as_str(),
            )
        })
        .collect(),
    };
    let no_change_label = text.billing_no_change.to_string();
    let change_label = text.billing_change.to_string();
    let status_options = {
        let mut status_options = options(
            vec![("", text.board_all_statuses)],
            query.status.as_deref().unwrap_or(""),
        );
        status_options.extend(
            [
                "placed",
                "cooking",
                "served",
                "ready",
                "picked_up",
                "cancelled",
                "voided",
            ]
            .into_iter()
            .map(|code| SelectOption {
                value: code.to_string(),
                label: status_label(&text, code),
                selected: query.status.as_deref() == Some(code),
            }),
        );
        status_options
    };
    let kind_options = options(
        vec![
            ("", text.board_all_kinds),
            ("dine_in", text.kds_dine_in),
            ("takeout", text.kds_takeout),
        ],
        query.kind.as_deref().unwrap_or(""),
    );
    // UX-K3: counted over the whole of today, not this page.
    let all_day = match crate::services::all_day::load(pool, branch_id, !text.ja).await {
        Ok(counts) => counts,
        Err(e) => return Err(super::server_error("all-day counts load failed", &e)),
    };
    Ok(StaffOrdersTemplate {
        all_day,
        asset_version: crate::asset_fingerprint().to_string(),
        no_change_label,
        change_label,
        text,
        can_counter_entry: staff.has_permission(crate::models::staff::PERMISSION_ORDER_UPDATE),
        can_settings: staff.has_permission(crate::models::staff::PERMISSION_SETTINGS),
        nav_access: crate::views::staff::NavAccess::from_identity(staff),
        staff_name: staff.display_name.clone(),
        nav: "orders",
        branch_id,
        branches,
        kind_options,
        status_options,
        table_options,
        q_value: query.q.clone().unwrap_or_default(),
        kind_value: query.kind.unwrap_or_default(),
        status_value: query.status.unwrap_or_default(),
        table_value: query
            .table_session
            .map(|id| id.to_string())
            .unwrap_or_default(),
        rows: views,
        scope,
        tab_all_count,
        page_error: query.error,
        page_notice: query.notice,
        board_poll_url,
        status_chips,
        pager,
        print_panel,
        inflight_print_jobs,
        open_calls,
        blocked_attempts,
    })
}

/// Builds the Printing problems panel (UX-K7) from DV-9's
/// unresolved failed jobs: today's (JST) and earlier ones as
/// two lists of up to 20 each, with the banner while today has
/// a job that is not yet awaiting a reprint.
async fn print_panel(
    pool: &PgPool,
    text: &crate::staff_text::StaffText,
    branch_id: i64,
) -> Result<crate::views::staff::orders::PrintPanel, AppError> {
    let today = print_job_repository::list_failed_part(pool, branch_id, true, 20).await?;
    let earlier = print_job_repository::list_failed_part(pool, branch_id, false, 20).await?;
    let ids: Vec<i64> = today
        .iter()
        .chain(earlier.iter())
        .map(|job| job.id)
        .collect();
    let queued = print_job_repository::reprint_queued_ids(pool, &ids).await?;
    let (banner_count, earlier_count) =
        print_job_repository::failed_counts(pool, branch_id).await?;
    let row = |job: crate::models::ordering::PrintJob| FailedPrintRow {
        id: job.id,
        reprint_queued: queued.contains(&job.id),
        target: job.target,
        kind: job.kind,
        order_text: job
            .order_id
            .map(|id| format!("#{id}"))
            .unwrap_or_else(|| "-".to_string()),
        attempts: job.attempts,
        last_error: job.last_error.unwrap_or_default(),
    };
    Ok(crate::views::staff::orders::PrintPanel {
        banner: match banner_count {
            0 => None,
            1 => Some(text.print_banner_one.to_string()),
            n => Some(text.print_banner_many.replacen("{}", &n.to_string(), 1)),
        },
        earlier_label: text
            .print_earlier
            .replacen("{}", &earlier_count.to_string(), 1),
        today: today.into_iter().map(row).collect(),
        earlier: earlier.into_iter().map(row).collect(),
    })
}

/// The board fragment for a built page (the poll and
/// action answers).
fn board_html(template: StaffOrdersTemplate) -> String {
    let board = OrdersBoardTemplate {
        page_error: template.page_error,
        page_notice: template.page_notice,
        print_panel: template.print_panel,
        inflight_print_jobs: template.inflight_print_jobs,
        open_calls: template.open_calls,
        blocked_attempts: template.blocked_attempts,
        rows: template.rows,
        all_day: template.all_day,
        pager: template.pager,
        kind_value: template.kind_value,
        status_value: template.status_value,
        table_value: template.table_value,
        board_poll_url: template.board_poll_url,
        status_chips: template.status_chips,
        scope: template.scope,
        tab_all_count: template.tab_all_count,
        no_change_label: template.text.billing_no_change.to_string(),
        change_label: template.text.billing_change.to_string(),
        text: template.text,
    };
    super::fragment(board)
}

/// The orders page. An htmx request (the board poll,
/// the filter form) gets the board fragment; anything
/// else gets the full page.
pub async fn list(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Query(mut query): Query<ListQuery>,
) -> Response {
    if query.preset.is_none() {
        query.preset = remembered_preset(&headers);
    }
    match build_list(&pool, &session, &staff, query, None).await {
        Ok(template) => {
            if super::is_hx(&headers) {
                super::fragment_response(board_html(template))
            } else {
                render(template)
            }
        }
        Err(response) => {
            if super::is_hx(&headers) {
                super::hx_full_redirect(response)
            } else {
                response
            }
        }
    }
}

/// The preset last chosen on this device: the page keeps it in
/// a `board_preset` cookie, so the first render already lists
/// the right orders.
fn remembered_preset(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix("board_preset="))
        .map(str::to_string)
}

/// Returns to the originating board, carrying an
/// error when the transition was refused. A plain
/// postback redirects, as always; an htmx post gets
/// the re-rendered fragment of the surface the action
/// came from (orders, kitchen or service), the
/// refusal line riding the fragment.
async fn back(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    hx: bool,
    error: Option<String>,
    ret: &BoardReturn,
) -> Response {
    back_with(pool, session, staff, hx, error, None, ret).await
}

/// [`back`] with a confirmation line instead of (or as well
/// as) an error: the board's Reprint all answer (UX-K7).
///
/// The render runs boxed: it holds all three boards'
/// builders, and this file awaits it from many arms of
/// large handlers. Inline, each arm's copy sat in the
/// handler's own frame, and a debug build's `advance`
/// overran the worker thread's stack (found 2026-12-13).
async fn back_with(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    hx: bool,
    error: Option<String>,
    notice: Option<String>,
    ret: &BoardReturn,
) -> Response {
    Box::pin(render_back(pool, session, staff, hx, error, notice, ret)).await
}

/// The body of [`back_with`].
async fn render_back(
    pool: &PgPool,
    session: &Session,
    staff: &crate::models::staff::StaffIdentity,
    hx: bool,
    error: Option<String>,
    notice: Option<String>,
    ret: &BoardReturn,
) -> Response {
    if !hx {
        let mut url = ret.url(error.as_deref());
        if let Some(message) = notice.as_deref() {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&format!("notice={}", urlencoding(message)));
        }
        return Redirect::to(&url).into_response();
    }
    // A refusal goes beside the order it is about; one that is
    // not about an order leads the board.
    let (error, refusal) = match (error, ret.attempt.clone()) {
        (Some(message), Some(attempt)) => (None, Some(RefusalView { message, ..attempt })),
        (error, _) => (error, None),
    };
    match ret.ret.as_deref() {
        Some("kitchen") => {
            let error = error.or(refusal.map(|r| r.message));
            super::kitchen::board_fragment(pool, session, staff, error).await
        }
        Some("service") => {
            super::service::board_fragment(pool, session, staff, error, refusal).await
        }
        _ => {
            let mut query = ret.query(notice);
            query.error = error;
            match build_list(pool, session, staff, query, refusal).await {
                Ok(template) => super::fragment_response(board_html(template)),
                Err(response) => super::hx_full_redirect(response),
            }
        }
    }
}

/// An order as staff know it, for a message: the table or the
/// pickup number, with the order number.
async fn order_name(
    pool: &PgPool,
    order: &crate::models::ordering::Order,
    ret: &BoardReturn,
) -> String {
    let place = match order.pickup_number.clone() {
        Some(number) => Some(number),
        None => order_repository::table_label(pool, order.id)
            .await
            .unwrap_or_default()
            .map(|label| ret.say(|text| text.table_name(&label))),
    };
    match place {
        Some(place) => format!("{place} (#{})", order.id),
        None => format!("#{}", order.id),
    }
}

/// The refusal for an order another action has moved: where it
/// stands now, read fresh.
async fn moved_message(
    pool: &PgPool,
    order: &crate::models::ordering::Order,
    ret: &BoardReturn,
) -> String {
    let status = match order_repository::find(pool, order.id).await {
        Ok(Some(now)) => now.status,
        _ => order.status.clone(),
    };
    let name = order_name(pool, order, ret).await;
    ret.say(|text| {
        text.fill2(
            text.msg_order_has_already_moved_from,
            &name,
            text.status_word(&status),
        )
    })
}

/// Builds a list href for one page, preserving the
/// active filters (Batch 5's pager links).
fn orders_href(query: &ListQuery, page: i64) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(kind) = &query.kind {
        parts.push(format!("kind={}", urlencoding(kind)));
    }
    if let Some(status) = &query.status {
        parts.push(format!("status={}", urlencoding(status)));
    }
    if let Some(table_session) = query.table_session {
        parts.push(format!("table_session={table_session}"));
    }
    if let Some(q) = &query.q {
        parts.push(format!("q={}", urlencoding(q)));
    }
    if let Some(preset) = &query.preset {
        parts.push(format!("preset={}", urlencoding(preset)));
    }
    if let Some(tab) = &query.tab {
        parts.push(format!("tab={}", urlencoding(tab)));
    }
    parts.push(format!("page={page}"));
    format!("/admin/orders?{}", parts.join("&"))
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

/// Advances one order along its state machine.
pub async fn advance(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<AdvanceForm>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let mut ret = form.ret;
    let attempt = ret.attempted(id, "advance");
    attempt.method = form.method.clone().unwrap_or_default();
    attempt.tendered = form.tendered_yen.clone().unwrap_or_default();
    let order = match guard_order(&pool, &session, &staff, id).await {
        Ok(order) => order,
        Err(response) => return response,
    };
    // One tap is one step: the button says which status it was
    // drawn for, and a second step within a double tap's time
    // of the first is refused even when the two agree (the
    // first answer had already redrawn the button).
    let drawn_for = form.from.as_deref().filter(|from| !from.is_empty());
    if drawn_for.is_some_and(|from| from != order.status) {
        let message = moved_message(&pool, &order, &ret).await;
        return back(&pool, &session, &staff, hx, Some(message), &ret).await;
    }
    if drawn_for.is_some() {
        match order_repository::moved_just_now(&pool, id, staff.id).await {
            Ok(false) => {}
            Ok(true) => {
                let name = order_name(&pool, &order, &ret).await;
                let message = ret.say(|text| {
                    text.fill2(
                        text.msg_order_just_moved,
                        &name,
                        text.status_word(&order.status),
                    )
                });
                return back(&pool, &session, &staff, hx, Some(message), &ret).await;
            }
            Err(e) => return super::server_error("recent move check failed", &e),
        }
    }
    // An order with nothing for the kitchen is the floor's from
    // the start: service serves it, or marks it ready, without
    // the kitchen's steps.
    let floor_move = if crate::models::ordering::next_floor_status(&order.kind, &order.status)
        == Some(form.to.as_str())
    {
        match order_repository::is_counter_only(&pool, id).await {
            Ok(counter_only) => counter_only,
            Err(e) => return super::server_error("order lines check failed", &e),
        }
    } else {
        false
    };
    // UW1-73: a dine-in order from before the business day is
    // closed as served from the KDS leftovers strip, the only
    // screen that still shows it. Any account past the board
    // gate may do it; today's orders keep the machine below.
    // UW1-81: without the day start nothing is a leftover, so
    // a failed lookup refuses the move.
    let closes_leftover = if form.to == "served"
        && crate::models::ordering::can_close_leftover(&order.kind, &order.status)
    {
        match crate::services::all_day::business_day_start(&pool, order.branch_id).await {
            Ok(start) => order.created_at < start,
            Err(e) => return super::server_error("day start load failed", &e),
        }
    } else {
        false
    };
    if !closes_leftover
        && !floor_move
        && !crate::models::ordering::is_valid_transition(&order.kind, &order.status, &form.to)
    {
        let message = if form.to == order.status {
            moved_message(&pool, &order, &ret).await
        } else {
            ret.say(|text| {
                text.fill3(
                    text.msg_order_cannot_move_from_to,
                    id,
                    text.status_word(&order.status),
                    text.status_word(&form.to),
                )
            })
        };
        return back(&pool, &session, &staff, hx, Some(message), &ret).await;
    }
    // W7: the transition's area gate. Holding the orders
    // permission covers every advance (the board's
    // traditional user); an area-only account (kitchen
    // only, service only) may make only its own area's
    // transitions. The machine above said the move
    // exists; this says WHO may make it. A refusal here
    // writes nothing — no status change, no event.
    let area = if floor_move {
        Some(crate::models::ordering::TransitionArea::Service)
    } else {
        crate::models::ordering::transition_area(&order.kind, &order.status, &form.to)
    };
    let area_ok = match area {
        _ if closes_leftover => Ok(true),
        Some(crate::models::ordering::TransitionArea::Kitchen) => {
            crate::services::staff_auth::has_permission(
                &pool,
                staff.id,
                crate::models::staff::PERMISSION_KITCHEN,
            )
            .await
        }
        Some(crate::models::ordering::TransitionArea::Service) => {
            crate::services::staff_auth::has_permission(
                &pool,
                staff.id,
                crate::models::staff::PERMISSION_SERVICE,
            )
            .await
        }
        None => Ok(false),
    };
    let orders_ok = crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_ORDERS,
    )
    .await;
    match (orders_ok, area_ok) {
        (Ok(true), _) | (_, Ok(true)) => {}
        (Err(e), _) | (_, Err(e)) => {
            return super::server_error("permission check failed", &e);
        }
        _ => {
            let message = ret.say(|text| text.msg_transition_forbidden.to_string());
            return back(&pool, &session, &staff, hx, Some(message), &ret).await;
        }
    }
    // Takeout pay-at-pickup (design section 5.4): picking
    // the order up IS the payment moment — record the
    // captured counter payment against the order in the
    // same transaction as the status flip, so the day's
    // pickup cash exists in the payments ledger.
    // DV-19: an order paid at the register (Pay now) carries
    // its own captured payment; its hand-over is a plain
    // status move with no second payment.
    let already_paid = if order.kind == "takeout" && form.to == "picked_up" {
        match payment_repository::paid_order_ids(&pool, &[id]).await {
            Ok(paid) => paid.contains(&id),
            Err(e) => return super::server_error("pickup payment check failed", &e),
        }
    } else {
        false
    };
    if order.kind == "takeout"
        && order.payment_method.as_deref() == Some("pickup")
        && form.to == "picked_up"
        && !already_paid
    {
        let method = form.method.as_deref().unwrap_or("");
        if !matches!(method, "cash" | "card_external") {
            let message = ret.say(|text| text.msg_choose_how_the_customer_paid.to_string());
            return back(&pool, &session, &staff, hx, Some(message), &ret).await;
        }
        let (tendered, change) = if method == "cash" {
            let typed = form.tendered_yen.as_deref().unwrap_or("").trim();
            let tendered = match crate::validation::whole_number(typed) {
                Some(tendered) if tendered >= order.total_yen => tendered,
                refused => {
                    let message = ret.say(|text| match refused {
                        Some(tendered) => text.fill2(
                            text.msg_tendered_is_short_of_the,
                            display_price(tendered),
                            display_price(order.total_yen),
                        ),
                        None if typed.is_empty() => {
                            text.msg_enter_the_tendered_amount_for.to_string()
                        }
                        None => text.fill1(text.msg_tendered_not_an_amount, typed),
                    });
                    return back(&pool, &session, &staff, hx, Some(message), &ret).await;
                }
            };
            (Some(tendered), Some(tendered - order.total_yen))
        } else {
            (None, Some(0))
        };
        let flipped = async {
            let mut tx = pool.begin().await?;
            // App review H3: the payment is today's business
            // day's; a Z-closed day takes no more money.
            if crate::services::register_service::open_business_day_in_tx(&mut tx, order.branch_id)
                .await?
                .is_none()
            {
                return Err(AppError::Conflict(
                    crate::staff_text::current()
                        .msg_day_closed_no_payment
                        .to_string(),
                ));
            }
            let moved = order_repository::set_status_in_tx(
                &mut tx,
                id,
                &order.status,
                "picked_up",
                Some(staff.id),
            )
            .await?;
            if !moved {
                tx.rollback().await?;
                return Ok::<bool, AppError>(false);
            }
            payment_repository::insert_captured_counter_for_order(
                &mut tx,
                id,
                method,
                order.total_yen,
                tendered,
                change,
            )
            .await?;
            // App review M3: audited with the payment.
            crate::repositories::audit_repository::record(
                &mut *tx,
                Some(staff.id),
                "order.pickup_payment",
                Some("order"),
                Some(id),
                Some(&format!(
                    "{method} {} tendered {} change {}",
                    order.total_yen,
                    tendered.unwrap_or_default(),
                    change.unwrap_or_default()
                )),
            )
            .await?;
            // CF-D6: a pickup payment prints like any other counter
            // payment: the receipt, and the drawer for cash. Queued
            // with the payment, so once however often it is tapped.
            if order.total_yen > 0 {
                let kinds: &[&str] = if method == "cash" {
                    &["receipt", "drawer"]
                } else {
                    &["receipt"]
                };
                for kind in kinds {
                    crate::services::print_service::queue_in_tx(
                        &mut tx,
                        order.branch_id,
                        Some(id),
                        None,
                        "counter",
                        kind,
                    )
                    .await?;
                }
            }
            tx.commit().await?;
            Ok(true)
        }
        .await;
        return match flipped {
            Ok(true) => {
                super::audit(
                    &pool,
                    Some(staff.id),
                    "order.advance",
                    Some("order"),
                    Some(id),
                    Some(&format!("{} -> picked_up", order.status)),
                )
                .await;
                // UX-C2: a cash hand-over shows the change card,
                // read back from the payment row just recorded.
                let card = if hx && method == "cash" {
                    let text = crate::session::staff_text(&session).await;
                    payment_repository::list_for_order(&pool, id)
                        .await
                        .unwrap_or_default()
                        .into_iter()
                        .rev()
                        .find(|p| p.status == PaymentStatus::Captured)
                        .and_then(|p| {
                            crate::views::staff::ChangeCardTemplate::for_payment(&text, &p)
                        })
                } else {
                    None
                };
                let answer = back(&pool, &session, &staff, hx, None, &ret).await;
                super::append_html(answer, super::change_card_oob(card)).await
            }
            Ok(false) => {
                let message = moved_message(&pool, &order, &ret).await;
                back(&pool, &session, &staff, hx, Some(message), &ret).await
            }
            Err(AppError::Conflict(message)) => {
                back(&pool, &session, &staff, hx, Some(message), &ret).await
            }
            Err(e) => super::server_error("pickup payment failed", &e),
        };
    }
    // Conditional on the status just read (M9): if another
    // action moved the order first, this one is refused
    // instead of overwriting it.
    match order_repository::set_status(&pool, id, &order.status, &form.to, Some(staff.id)).await {
        Ok(true) => {}
        Ok(false) => {
            let message = moved_message(&pool, &order, &ret).await;
            return back(&pool, &session, &staff, hx, Some(message), &ret).await;
        }
        Err(e) => return super::server_error("order advance failed", &e),
    }
    super::audit(
        &pool,
        Some(staff.id),
        "order.advance",
        Some("order"),
        Some(id),
        Some(&format!("{} -> {}", order.status, form.to)),
    )
    .await;
    back(&pool, &session, &staff, hx, None, &ret).await
}

/// POST /admin/orders/{id}/comp — "Remove from bill" for a
/// ready, unpaid takeout order (DV-3), from the service view
/// or the board. register_admin only, with a reason; the
/// order is cancelled with no stock restore. A dine-in
/// order is comped on its bill instead.
pub async fn comp(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CancelForm>,
) -> Response {
    let hx = super::is_hx(&headers);
    let mut ret = form.ret;
    ret.attempted(id, "comp").reason = form.reason.clone();
    let text = crate::session::staff_text(&session).await;
    match crate::services::staff_auth::has_permission(
        &pool,
        staff.id,
        crate::models::staff::PERMISSION_REGISTER_ADMIN,
    )
    .await
    {
        Ok(true) => {}
        Ok(false) => return super::forbidden(text.comp_heading, text.comp_refused_permission),
        Err(e) => return super::server_error("comp permission check failed", &e),
    }
    let order = match guard_order(&pool, &session, &staff, id).await {
        Ok(order) => order,
        Err(response) => return response,
    };
    if order.kind != "takeout" {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(text.comp_refused_status.to_string()),
            &ret,
        )
        .await;
    }
    match crate::services::billing_service::comp_order(&pool, id, staff.id, &form.reason).await {
        Ok(Ok(_previous)) => back(&pool, &session, &staff, hx, None, &ret).await,
        Ok(Err(refusal)) => {
            use crate::services::billing_service::CompRefusal;
            let message = match refusal {
                CompRefusal::NoReason => text.comp_refused_no_reason,
                CompRefusal::WrongStatus => text.comp_refused_status,
                CompRefusal::HasPayment => text.comp_refused_payment,
                CompRefusal::Closed => text.comp_refused_closed,
                CompRefusal::Moved => text.comp_refused_moved,
                CompRefusal::ClosedDate => text.msg_bill_date_closed,
            };
            back(&pool, &session, &staff, hx, Some(message.to_string()), &ret).await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("takeout comp failed", &e),
    }
}

/// Cancels one order, or the chosen dish of it, with a reason
/// (audited). A cancellation ticket is the kitchen's copy of
/// this decision — Session 3 prints it from the audit trail's
/// companion job (see the print service); here the status and
/// audit are the record.
pub async fn cancel(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CancelForm>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let mut ret = form.ret;
    ret.attempted(id, "cancel").reason = form.reason.clone();
    let reason = form.reason.trim();
    if reason.is_empty() && form.what.is_none() {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(ret.say(|text| text.msg_a_cancellation_needs_a_reason.to_string())),
            &ret,
        )
        .await;
    }
    let order = match guard_order(&pool, &session, &staff, id).await {
        Ok(order) => order,
        Err(response) => return response,
    };
    if matches!(order.status.as_str(), "served" | "ready") {
        // The kitchen may have marked it ready a moment ago: the
        // screen the tap came from is redrawn with the order's
        // real status, and says why nothing was cancelled.
        if hx {
            let name = order_name(&pool, &order, &ret).await;
            let message = ret.say(|text| {
                text.fill2(
                    text.msg_order_too_late_to_cancel,
                    &name,
                    text.status_word(&order.status),
                )
            });
            return back(&pool, &session, &staff, hx, Some(message), &ret).await;
        }
        let text = crate::session::staff_text(&session).await;
        return super::forbidden(text.comp_cancel_refused_heading, text.comp_cancel_refused);
    }
    if !can_cancel(&order.status) {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(ret.say(|text| {
                text.fill2(
                    text.msg_order_in_status_cannot_be,
                    id,
                    text.status_word(&order.status),
                )
            })),
            &ret,
        )
        .await;
    }
    // Design section 2.2's payment guards. The captured
    // payment refusal applies to every cancel: a captured
    // payment makes this a refund/void, never a cancel.
    // The presented-online refusal is scoped to the newly
    // cancellable served/ready states, exactly as section
    // 2.2 scopes it: an online payment already presented
    // to a customer (it carries a hosted session) is left
    // to expire -- cancelling under a customer who may be
    // mid-payment on their phone is how double money
    // happens. Earlier states keep the M1 behaviour: the
    // cancel transaction below fails the pending payment,
    // so it can never capture against a cancelled order.
    // A pending row that was never started stays
    // killable, as before.
    let owner_payments = match (order.table_session_id, order.kind.as_str()) {
        (Some(session_id), _) => {
            match payment_repository::list_for_session(&pool, session_id).await {
                Ok(payments) => payments,
                Err(e) => return super::server_error("cancel payment load failed", &e),
            }
        }
        (None, _) => match payment_repository::list_for_order(&pool, id).await {
            Ok(payments) => payments,
            Err(e) => return super::server_error("cancel payment load failed", &e),
        },
    };
    if owner_payments
        .iter()
        .any(|p| p.status == PaymentStatus::Captured)
    {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(ret.say(|text| text.fill1(text.msg_order_captured_no_cancel, id))),
            &ret,
        )
        .await;
    }
    // The cancellation ticket's destinations, read from
    // the order's job history before the transaction (the
    // history never changes, so the read is safe here).
    let ticket_targets = match print_job_repository::list_for_order(&pool, id).await {
        Ok(jobs) => crate::services::print_service::cancellation_targets(&jobs),
        Err(e) => return super::server_error("cancellation ticket load failed", &e),
    };
    // S3-09: the M6 frozen-bill check happens INSIDE this
    // transaction, under the session row's lock. It used to
    // be read before the transaction began, so a bill
    // requested in the gap (the customer asks for the bill
    // while the cancel is in flight) was frozen around an
    // order that then cancelled out from under it. And the
    // cancellation kitchen ticket is queued inside the
    // same transaction: queued after the commit, a failed
    // insert silently lost the kitchen's only notice.
    enum CancelOutcome {
        /// Cancelled; the dish, when only one was.
        Moved(Option<String>),
        /// The order no longer holds what the page showed.
        Changed,
        Frozen,
        Closed,
        AlreadyMoved,
    }
    let cancelled = async {
        let mut tx = pool.begin().await?;
        // M6, checked in-transaction (S3-09): an order on a
        // frozen bill is not cancellable — the customer has
        // already been shown the total, and the freeze
        // promises it cannot move. Staff unlock the bill
        // first (which clears the freeze), then cancel. A
        // closed bill is final for the same reason. The
        // refusal rolls everything back.
        if let Some(session_id) = order.table_session_id
            && let Some(session) =
                table_session_repository::find_by_id_in_tx(&mut tx, session_id).await?
        {
            match session.status.as_str() {
                "bill_requested" => {
                    tx.rollback().await?;
                    return Ok(CancelOutcome::Frozen);
                }
                "closed" => {
                    tx.rollback().await?;
                    return Ok(CancelOutcome::Closed);
                }
                _ => {}
            }
        }
        // One dish: it leaves for an order of its own, and that
        // one is cancelled below.
        let split = match form.what.as_deref() {
            None => None,
            Some(what) => Some(match LinePick::parse(what, &form.quantity) {
                Some(pick) => line_cancel::split_in_tx(&mut tx, &order, pick).await?,
                None => None,
            }),
        };
        let (id, targets, dish) = match split {
            None => (id, ticket_targets, None),
            Some(split) => match split {
                Some(split) => {
                    let mut targets = ticket_targets;
                    targets.retain(|target| *target == split.printer_target);
                    (split.order_id, targets, Some(split.label))
                }
                None => {
                    tx.rollback().await?;
                    return Ok(CancelOutcome::Changed);
                }
            },
        };
        // Conditional on the status read above (M9): a
        // racing advance wins and this cancel is refused,
        // the transaction rolling back uncommitted.
        let moved = order_repository::set_status_in_tx(
            &mut tx,
            id,
            &order.status,
            "cancelled",
            Some(staff.id),
        )
        .await?;
        if !moved {
            tx.rollback().await?;
            return Ok(CancelOutcome::AlreadyMoved);
        }
        // Persist the reason on the order row (design
        // section 2.2). A served/ready order's stored
        // reason carries the served marker the
        // cancellation ticket prints (取消（提供済）).
        let stored_reason = if matches!(order.status.as_str(), "served" | "ready") {
            format!("（提供済）{reason}")
        } else {
            reason.to_string()
        };
        order_repository::set_cancel_reason_in_tx(&mut tx, id, &stored_reason).await?;
        // W6: an unserved order's stock returns to the
        // shelf inside this same transaction (workbook
        // STOCK section 4); a served/ready order's does
        // not — the food is made, the same boundary as
        // the refund rules. The status read here is the
        // pre-cancel status the conditional move above
        // just proved, so a racing second cancel restores
        // nothing twice.
        if matches!(
            order.status.as_str(),
            "placed" | "cooking" | "awaiting_payment"
        ) {
            crate::repositories::stock_repository::restore_order_in_tx(
                &mut tx,
                order.branch_id,
                id,
                Some(staff.id),
            )
            .await?;
        }
        // Tell the kitchen on paper too, in the same
        // transaction: a cancellation ticket job for every
        // target the order originally printed to.
        crate::services::print_service::queue_cancellation_tickets_in_tx(
            &mut tx,
            order.branch_id,
            id,
            &targets,
        )
        .await?;
        tx.commit().await?;
        Ok::<CancelOutcome, AppError>(CancelOutcome::Moved(dish))
    }
    .await;
    let dish = match cancelled {
        Ok(CancelOutcome::Moved(dish)) => dish,
        Ok(CancelOutcome::Changed) => {
            let message = ret.say(|text| text.fill1(text.msg_order_changed_choose_again, id));
            return back(&pool, &session, &staff, hx, Some(message), &ret).await;
        }
        Ok(CancelOutcome::Frozen) => {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(ret.say(|text| text.fill1(text.msg_order_is_on_a_frozen, id))),
                &ret,
            )
            .await;
        }
        Ok(CancelOutcome::Closed) => {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(ret.say(|text| text.fill1(text.msg_order_is_on_a_closed, id))),
                &ret,
            )
            .await;
        }
        Ok(CancelOutcome::AlreadyMoved) => {
            let message = moved_message(&pool, &order, &ret).await;
            return back(&pool, &session, &staff, hx, Some(message), &ret).await;
        }
        Err(e) => return super::server_error("order cancel failed", &e),
    };
    let (action, detail) = match dish {
        Some(dish) if reason.is_empty() => ("order.line_cancel", dish),
        Some(dish) => ("order.line_cancel", format!("{dish}: {reason}")),
        None => ("order.cancel", reason.to_string()),
    };
    super::audit(
        &pool,
        Some(staff.id),
        action,
        Some("order"),
        Some(id),
        Some(&detail),
    )
    .await;
    back(&pool, &session, &staff, hx, None, &ret).await
}

/// Reprints one failed (or any) print job: a NEW job stamped
/// as a reprint, targeting the same printer. The old row is
/// never mutated (Session 3's rule).
pub async fn reprint(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(job_id): Path<i64>,
    Form(ret): Form<BoardReturn>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // A print job of another branch reads as absent
    // (W1): jobs carry their branch since migration 32. A
    // test print (UX-M3) is never reprinted: it has no paper
    // to copy and belongs to the Printers page alone.
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    let job = match crate::repositories::print_job_repository::find(&pool, job_id).await {
        Ok(Some(job)) if job.branch_id == branch_id && job.kind != "test" => job,
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("print job load failed", &e),
    };
    // FN-6 (owner ruling 2026-12-25): the paper decides who
    // may copy it. Customer paper needs billing, a closing
    // report register_admin; kitchen tickets stay with the
    // board. A drawer opening is never copied.
    let text = crate::session::staff_text(&session).await;
    let needed = match job.kind.as_str() {
        "receipt" | "formal_receipt" | "bill" | "refund" => Some((
            crate::models::staff::PERMISSION_BILLING,
            text.msg_reprint_needs_billing,
        )),
        "report" => Some((
            crate::models::staff::PERMISSION_REGISTER_ADMIN,
            text.msg_reprint_needs_register_admin,
        )),
        _ => None,
    };
    if let Some((permission, message)) = needed
        && !staff.has_permission(permission)
    {
        return super::forbidden(text.board_card_reprint, message);
    }
    if job.kind == "drawer" {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(text.msg_a_drawer_opening_cannot_be_reprinted.to_string()),
            &ret,
        )
        .await;
    }
    // FN-4: no receipt of a voided bill, original or copy.
    if matches!(job.kind.as_str(), "receipt" | "formal_receipt") {
        let voided: bool = match sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM table_sessions WHERE id = $1 AND voided_at IS NOT NULL) \
                 OR EXISTS (SELECT 1 FROM orders WHERE id = $2 AND voided_at IS NOT NULL)",
        )
        .bind(job.table_session_id)
        .bind(job.order_id)
        .fetch_one(&pool)
        .await
        {
            Ok(voided) => voided,
            Err(e) => return super::server_error("reprint void check failed", &e.into()),
        };
        if voided {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(text.msg_no_receipt_for_a_voided_bill.to_string()),
                &ret,
            )
            .await;
        }
    }
    match crate::services::print_service::queue_reprint(&pool, job_id).await {
        Ok(new_id) => {
            super::audit(
                &pool,
                Some(staff.id),
                "print.reprint",
                Some("print_job"),
                Some(new_id),
                Some(&format!("reprint of job #{job_id}")),
            )
            .await;
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(crate::error::AppError::NotFound) => super::not_found(),
        Err(crate::error::AppError::Conflict(message)) => {
            back(&pool, &session, &staff, hx, Some(message), &ret).await
        }
        Err(e) => super::server_error("reprint queue failed", &e),
    }
}

/// POST /admin/print-jobs/reprint-today — Reprint all
/// (UX-K7): one reprint per unresolved failed job of the
/// branch from today (JST) that has no reprint queued, in
/// one transaction. Each copy is linked to its original and
/// audited as a single Reprint is; the originals are not
/// touched (DV-9 resolves them when a copy prints). Nothing
/// to reprint answers "No failed print jobs today."
pub async fn reprint_today(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Form(ret): Form<BoardReturn>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    let text = crate::session::staff_text(&session).await;
    // FN-6: Reprint all copies only the paper this member
    // may reprint one by one; a drawer opening never.
    let mut excluded: Vec<&str> = vec!["drawer"];
    if !staff.has_permission(crate::models::staff::PERMISSION_BILLING) {
        excluded.extend(["receipt", "formal_receipt", "bill", "refund"]);
    }
    if !staff.has_permission(crate::models::staff::PERMISSION_REGISTER_ADMIN) {
        excluded.push("report");
    }
    let queued = async {
        let mut tx = pool.begin().await?;
        let pairs =
            print_job_repository::reprint_today_in_tx(&mut tx, branch_id, &excluded).await?;
        tx.commit().await?;
        Ok::<_, AppError>(pairs)
    }
    .await;
    let pairs = match queued {
        Ok(pairs) => pairs,
        Err(e) => return super::server_error("reprint all failed", &e),
    };
    for (original, copy) in &pairs {
        super::audit(
            &pool,
            Some(staff.id),
            "print.reprint",
            Some("print_job"),
            Some(*copy),
            Some(&format!("reprint of job #{original}")),
        )
        .await;
    }
    let notice = match pairs.len() {
        0 => text.print_none_today.to_string(),
        1 => text.print_reprints_queued_one.to_string(),
        n => text.print_reprints_queued.replacen("{}", &n.to_string(), 1),
    };
    back_with(&pool, &session, &staff, hx, None, Some(notice), &ret).await
}

/// The dismiss form (DV-9): a reason, plus the board's
/// return filters.
#[derive(Deserialize)]
pub struct DismissForm {
    /// Why the job is dismissed (required).
    #[serde(default)]
    pub reason: String,
    /// The board filters to return to.
    #[serde(flatten)]
    pub ret: BoardReturn,
}

/// POST /admin/print-jobs/{id}/dismiss — takes a failed job
/// off the Printing problems panel with a reason (DV-9).
/// Without a reason it is refused. Audited.
pub async fn dismiss_print_job(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(job_id): Path<i64>,
    Form(form): Form<DismissForm>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match crate::repositories::print_job_repository::find(&pool, job_id).await {
        Ok(Some(job)) if job.branch_id == branch_id => {}
        Ok(_) => return super::not_found(),
        Err(e) => return super::server_error("print job load failed", &e),
    }
    let reason = form.reason.trim();
    if reason.is_empty() {
        let text = crate::session::staff_text(&session).await;
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(text.print_dismiss_reason_required.to_string()),
            &form.ret,
        )
        .await;
    }
    let reason: String = reason.chars().take(200).collect();
    match crate::repositories::print_job_repository::dismiss(&pool, job_id, staff.id, &reason).await
    {
        Ok(true) => {
            super::audit(
                &pool,
                Some(staff.id),
                "print.dismiss",
                Some("print_job"),
                Some(job_id),
                Some(&reason),
            )
            .await;
            back(&pool, &session, &staff, hx, None, &form.ret).await
        }
        Ok(false) => back(&pool, &session, &staff, hx, None, &form.ret).await,
        Err(e) => super::server_error("print job dismiss failed", &e),
    }
}

/// Resolves one staff call (a member is on their way) and
/// returns to the floor screen.
pub async fn resolve_call(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(ret): Form<BoardReturn>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    // A call of another branch reads as absent (W1).
    let (branch_id, _b) = crate::session::branch_context(&pool, &session, &staff).await;
    match staff_call_repository::branch_of_call(&pool, id).await {
        Ok(Some(branch)) if branch == branch_id => {}
        Ok(_) => {
            // An htmx post must not swap a full 404 page
            // into the board region: the refusal rides the
            // board fragment as an error line instead.
            if hx {
                return back(
                    &pool,
                    &session,
                    &staff,
                    hx,
                    Some(
                        crate::staff_text::current()
                            .msg_that_staff_call_is_not
                            .to_string(),
                    ),
                    &ret,
                )
                .await;
            }
            return super::not_found();
        }
        Err(e) => return super::server_error("staff call load failed", &e),
    }
    match staff_call_repository::resolve(&pool, id).await {
        Ok(()) => {
            // The actor is part of the record (D12): who
            // answered the table's call matters later.
            super::audit(
                &pool,
                Some(staff.id),
                "staff_call.resolve",
                Some("staff_call"),
                Some(id),
                None,
            )
            .await;
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(e) => super::server_error("staff call resolve failed", &e),
    }
}

/// The whole-bill void form (takeout order detail action
/// on the board).
#[derive(Deserialize)]
pub struct VoidForm {
    /// Why the bill is voided (required).
    #[serde(default)]
    pub reason: String,
    /// Where to return to.
    #[serde(flatten)]
    pub ret: BoardReturn,
}

/// The register_admin gate for the refund actions:
/// refunds are where money leaves the till (design
/// section 2.3). Returns the refusal message when the
/// signed-in member does not hold the permission.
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

/// POST /admin/orders/{id}/void — voids a paid takeout
/// order's bill: full-remainder void refunds on every
/// refundable payment, the order stamped voided.
pub async fn void_order(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<VoidForm>,
) -> Response {
    let mut ret = form.ret;
    ret.attempted(id, "void").reason = form.reason.clone();
    let hx = super::is_hx(&headers);
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return back(&pool, &session, &staff, hx, Some(message), &ret).await;
    }
    if let Err(response) = guard_order(&pool, &session, &staff, id).await {
        return response;
    }
    match crate::services::refund_service::void_bill(
        &pool,
        staff.id,
        crate::services::refund_service::RefundOwner::Order(id),
        &form.reason,
    )
    .await
    {
        Ok(_refund_ids) => {
            // The void audited itself in its transaction (app review M3).
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(AppError::Conflict(message)) => {
            back(&pool, &session, &staff, hx, Some(message), &ret).await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("order void failed", &e),
    }
}

/// POST /admin/orders/{id}/refund — an item return
/// against a paid takeout order. The form carries
/// payment_id, reason, and qty_{order_item_id} fields.
pub async fn refund_order(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<std::collections::HashMap<String, String>>,
) -> Response {
    let mut ret = BoardReturn {
        f_kind: form.get("f_kind").cloned(),
        f_status: form.get("f_status").cloned(),
        f_table: form.get("f_table").cloned(),
        f_q: form.get("f_q").cloned(),
        f_page: form.get("f_page").cloned(),
        f_preset: form.get("f_preset").cloned(),
        f_tab: form.get("f_tab").cloned(),
        ret: form.get("ret").cloned(),
        attempt: None,
    };
    let typed: std::collections::HashMap<i64, String> = form
        .iter()
        .filter_map(|(key, value)| {
            let item_id = key.strip_prefix("qty_")?.parse().ok()?;
            Some((item_id, value.trim().to_string()))
        })
        .collect();
    let attempt = ret.attempted(id, "refund");
    attempt.reason = form.get("reason").cloned().unwrap_or_default();
    attempt.quantities = typed;
    let hx = super::is_hx(&headers);
    if let Err(message) = refund_gate(&pool, staff.id).await {
        return back(&pool, &session, &staff, hx, Some(message), &ret).await;
    }
    if let Err(response) = guard_order(&pool, &session, &staff, id).await {
        return response;
    }
    let Some(payment_id) = form
        .get("payment_id")
        .and_then(|value| value.parse::<i64>().ok())
    else {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(
                crate::staff_text::current()
                    .msg_choose_the_payment_the_money
                    .to_string(),
            ),
            &ret,
        )
        .await;
    };
    let reason = form.get("reason").map(String::as_str).unwrap_or("");
    let lines = match crate::services::refund_service::return_lines_from_form(&form) {
        Ok(lines) => lines,
        Err(AppError::Conflict(message)) => {
            return back(&pool, &session, &staff, hx, Some(message), &ret).await;
        }
        Err(e) => return super::server_error("order refund failed", &e),
    };
    match crate::services::refund_service::create_item_return(
        &pool,
        staff.id,
        crate::services::refund_service::RefundOwner::Order(id),
        payment_id,
        reason,
        &lines,
    )
    .await
    {
        Ok(_refund_id) => {
            // The return audited itself in its transaction (app review M3).
            back(&pool, &session, &staff, hx, None, &ret).await
        }
        Err(AppError::Conflict(message)) => {
            back(&pool, &session, &staff, hx, Some(message), &ret).await
        }
        Err(AppError::NotFound) => super::not_found(),
        Err(e) => super::server_error("order refund failed", &e),
    }
}

/// The priority form (W7): the staff urgency flag on one
/// order, set from the board, the KDS or the service view.
#[derive(Deserialize)]
pub struct PriorityForm {
    /// "urgent" or "normal".
    pub priority: String,
    /// Where to return to.
    #[serde(flatten)]
    pub ret: BoardReturn,
}

/// Sets (or clears) one order's urgency flag. Audited:
/// who marked an order urgent is part of the record.
pub async fn set_priority(
    State(pool): State<PgPool>,
    session: Session,
    CurrentStaff(staff): CurrentStaff,
    headers: axum::http::HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<PriorityForm>,
) -> Response {
    if let Some(response) = board_gate(&pool, staff.id).await {
        return response;
    }
    let hx = super::is_hx(&headers);
    let mut ret = form.ret;
    ret.attempted(id, "priority");
    if !matches!(form.priority.as_str(), "urgent" | "normal") {
        return back(
            &pool,
            &session,
            &staff,
            hx,
            Some(crate::staff_text::current().fill1(
                crate::staff_text::current().msg_unknown_priority,
                &form.priority,
            )),
            &ret,
        )
        .await;
    }
    let order = match guard_order(&pool, &session, &staff, id).await {
        Ok(order) => order,
        Err(response) => return response,
    };
    match order_repository::set_priority(&pool, id, &form.priority).await {
        Ok(true) => {}
        Ok(false) => {
            return back(
                &pool,
                &session,
                &staff,
                hx,
                Some(
                    crate::staff_text::current()
                        .fill1(crate::staff_text::current().msg_order_no_longer_exists, id),
                ),
                &ret,
            )
            .await;
        }
        Err(e) => return super::server_error("priority update failed", &e),
    }
    if order.priority != form.priority {
        super::audit(
            &pool,
            Some(staff.id),
            "order.priority",
            Some("order"),
            Some(id),
            Some(&format!("{} -> {}", order.priority, form.priority)),
        )
        .await;
    }
    back(&pool, &session, &staff, hx, None, &ret).await
}

/// How many item lines an order card shows before "+n more"
/// (Rail): enough for a typical table order, short enough
/// that the card stays scannable.
const BOARD_CARD_LINES: usize = 4;

/// An order's lines as its card shows them (Rail): the first
/// [`BOARD_CARD_LINES`] in placement order, each named in the
/// account's language (Japanese, or English falling back to
/// Japanese), with the chosen option values; and how many
/// lines are left out.
/// The return and void controls of one paid takeout order:
/// the first payment with money left to refund, and the
/// lines with units left to return. None when nothing is
/// left to refund.
async fn takeout_correction(
    pool: &PgPool,
    order_id: i64,
    items: &[crate::models::ordering::OrderItemWithOptions],
    english: bool,
    refused: &RowRefusal,
) -> Result<Option<crate::views::staff::orders::TakeoutCorrectionView>, AppError> {
    let mut payment_id = None;
    for payment in crate::repositories::payment_repository::list_for_order(pool, order_id).await? {
        if crate::services::refund_service::refundable_remainder(pool, payment.id).await? > 0 {
            payment_id = Some(payment.id);
            break;
        }
    }
    let Some(payment_id) = payment_id else {
        return Ok(None);
    };
    let mut returned: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for refund in crate::repositories::refund_repository::list_for_order(pool, order_id).await? {
        for item in crate::repositories::refund_repository::list_items(pool, refund.id).await? {
            *returned.entry(item.order_item_id).or_default() += i64::from(item.quantity);
        }
    }
    let lines = items
        .iter()
        .filter_map(|line| {
            let left =
                i64::from(line.item.quantity) - returned.get(&line.item.id).copied().unwrap_or(0);
            (left > 0).then(|| crate::views::staff::orders::CorrectionLineView {
                order_item_id: line.item.id,
                text: format!(
                    "{} ×{} — {}",
                    crate::services::all_day::line_name(&line.item, english),
                    line.item.quantity,
                    display_price(line.item.line_total_yen)
                ),
                max_quantity: i32::try_from(left).unwrap_or(0),
                value: refused.quantity(line.item.id).to_string(),
            })
        })
        .collect();
    Ok(Some(crate::views::staff::orders::TakeoutCorrectionView {
        payment_id,
        lines,
    }))
}

fn board_lines(
    text: &crate::staff_text::StaffText,
    status: &str,
    items: Vec<crate::models::ordering::OrderItemWithOptions>,
) -> (Vec<BoardLineView>, Vec<BoardLineView>) {
    let english = |en: &Option<String>, ja: &str| -> String {
        match en.as_deref().map(str::trim) {
            Some(value) if !text.ja && !value.is_empty() => value.to_string(),
            _ => ja.to_string(),
        }
    };
    let mut lines: Vec<BoardLineView> = items
        .into_iter()
        .map(|line| BoardLineView {
            cancel: line_cancel::offer(status, &line.item),
            quantity: line.item.quantity,
            name: english(&line.item.name_en, &line.item.name),
            options_text: line
                .options
                .iter()
                .map(|option| english(&option.value_name_en, &option.value_name))
                .collect::<Vec<_>>()
                .join(" · "),
        })
        .collect();
    let rest = lines.split_off(lines.len().min(BOARD_CARD_LINES));
    (lines, rest)
}
