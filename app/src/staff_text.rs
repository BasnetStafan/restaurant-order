//! Staff-surface UI strings in English and Japanese (W3).
//!
//! The admin counterpart of [`crate::customer_text`]: one
//! resolved [`StaffText`] per render, built by [`texts`]
//! from the staff session's language (see
//! [`crate::session::staff_text`]). W3 converts the shell —
//! the shared layout, the home menu, the login page; the
//! per-page sweep is W11, which adds its fields here in the
//! same shape.
//!
//! The field name is the catalogue key. Keys are grouped by
//! prefix: `shell_*` (layout chrome), `nav_*` (sidebar),
//! `side_*` (sidebar foot), `home_*` (dashboard tiles),
//! `login_*` (the login page), `dash_*` (the W4 analytics
//! dashboard — the first per-page group; W11 adds its own
//! in the same shape), `kds_*` / `svc_*` (the W7 kitchen
//! display and service view).

use chrono::{Datelike, NaiveDate};

use crate::models::jst::jst_today;

/// The staff UI language. English is the default and the
/// fallback for every unknown value, so no stored or
/// submitted string can break a render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    /// English (default).
    En,
    /// Japanese.
    Ja,
}

impl Locale {
    /// Parses a stored or submitted language value: only
    /// the exact strings `"en"` and `"ja"` are known;
    /// anything else (missing, empty, bogus) is English.
    pub fn parse(raw: Option<&str>) -> Locale {
        match raw {
            Some("ja") => Locale::Ja,
            _ => Locale::En,
        }
    }

    /// The stored string for this locale.
    pub fn as_str(&self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Ja => "ja",
        }
    }

    /// Whether this is the Japanese locale.
    pub fn is_ja(&self) -> bool {
        matches!(self, Locale::Ja)
    }
}

/// Picks one catalogue entry for the locale: the Japanese
/// string when the locale is Japanese and the entry is
/// non-empty, otherwise the English string. A missing
/// translation degrades to English per-string — never
/// blank, never a panic.
fn pick(en: &'static str, ja: &'static str, locale: Locale) -> &'static str {
    match locale {
        Locale::Ja if !ja.is_empty() => ja,
        _ => en,
    }
}

/// "N seats" in the staff language (Part B); None when the
/// table's seats are not recorded.
pub fn seats_text(text: &StaffText, seats: Option<i32>) -> Option<String> {
    match seats {
        Some(1) => Some(text.table_seats_one.to_string()),
        Some(n) if n > 1 => Some(text.table_seats_count.replace("{}", &n.to_string())),
        _ => None,
    }
}

/// The resolved staff strings for one render.
#[derive(Debug, Clone)]
pub struct StaffText {
    /// Whether the resolved locale is Japanese (the
    /// language switcher marks its active side from this).
    pub ja: bool,
    /// The locale's stored string ("en" / "ja"), also the
    /// `<html lang>` value.
    pub locale: &'static str,
    /// Skip-link label.
    pub shell_skip_link: &'static str,
    /// The brand suffix beside the shop name ("Admin").
    pub shell_brand_suffix: &'static str,
    /// Sidebar collapse button.
    pub shell_close_menu: &'static str,
    /// Sidebar reopen button (after the ☰ glyph).
    pub shell_open_menu: &'static str,
    /// Nav search box placeholder.
    pub shell_nav_search_placeholder: &'static str,
    /// Nav search box aria-label.
    pub shell_nav_search_label: &'static str,
    /// Top bar orders search placeholder.
    pub shell_global_search_placeholder: &'static str,
    /// Top bar orders search aria-label.
    pub shell_global_search_label: &'static str,
    /// The sidebar nav's aria-label.
    pub shell_nav_label: &'static str,
    /// Nav search: nothing matched.
    pub shell_nav_no_match: &'static str,
    /// Sidebar: Dashboard link.
    pub nav_dashboard: &'static str,
    /// Sidebar: Audit Log link.
    pub nav_audit_log: &'static str,
    /// Error backstop heading (a request the framework
    /// could not read).
    pub error_unreadable_heading: &'static str,
    /// Error backstop explanation line.
    pub error_unreadable_message: &'static str,
    /// Sidebar: Orders link.
    pub nav_orders: &'static str,
    /// Sidebar: Billing link.
    pub nav_billing: &'static str,
    /// Sidebar: Counter Entry link.
    pub nav_counter_entry: &'static str,
    /// Sidebar: Tables link.
    pub nav_tables: &'static str,
    /// Sidebar: Register Cash link.
    pub nav_register_cash: &'static str,
    /// Sidebar: Day Closing link.
    pub nav_day_closing: &'static str,
    /// Sidebar: Sales Reports link.
    pub nav_reports: &'static str,
    /// Sidebar: Categories link.
    pub nav_categories: &'static str,
    /// Sidebar: Items link.
    pub nav_items: &'static str,
    /// Sidebar: Options link.
    pub nav_options: &'static str,
    /// Sidebar: Shop Profile link.
    pub nav_shop_profile: &'static str,
    /// Sidebar: Notices link.
    pub nav_notices: &'static str,
    /// Sidebar: Pages link.
    pub nav_pages: &'static str,
    /// Sidebar: Staff Accounts link.
    pub nav_staff_accounts: &'static str,
    /// Sidebar: Active Sessions link.
    pub nav_active_sessions: &'static str,
    /// Sidebar: Printers link.
    pub nav_printers: &'static str,
    /// Sidebar heading: Register (reskin build).
    pub nav_heading_register: &'static str,
    /// Sidebar heading: Sales (reskin build).
    pub nav_heading_sales: &'static str,
    /// Sidebar heading: Products (reskin build).
    pub nav_heading_products: &'static str,
    /// Sidebar heading: Settings (reskin build).
    pub nav_heading_settings: &'static str,
    /// Sidebar: the home menu link (reskin build).
    pub nav_menu_home: &'static str,
    /// Sidebar: Held receipts link (reskin build).
    pub nav_held: &'static str,
    /// Sidebar: Branches link (reskin build).
    pub nav_branches: &'static str,
    /// Home menu: sold-out badge (reskin build).
    pub home_sold_out: &'static str,
    /// Category screen: colour column (reskin build).
    pub cat_colour: &'static str,
    /// Category screen: short-name column (reskin build).
    pub cat_short_name: &'static str,
    /// Category screen: code column (reskin build).
    pub cat_code: &'static str,
    /// Category screen: visible column (reskin build).
    pub cat_visible: &'static str,
    /// Category screen: delete column (reskin build).
    pub cat_delete: &'static str,
    /// Category screen: save-all button (reskin build).
    pub cat_save_all: &'static str,
    /// Category screen: add-row button (reskin build).
    pub cat_add_row: &'static str,
    /// Category screen: automatic colour (reskin build).
    pub cat_auto_colour: &'static str,
    /// Category screen: saved notice (reskin build).
    pub cat_saved: &'static str,
    /// Category screen: delete semantics note (reskin).
    pub cat_delete_note: &'static str,
    /// Category screen: full-edit link (reskin build).
    pub cat_full_edit: &'static str,
    /// Items: quick-register heading (reskin build).
    pub menu_item_name: &'static str,
    pub menu_price: &'static str,
    /// Items: the tax-class field label and column heading
    /// (spec section 5.4).
    pub tax_class_label: &'static str,
    /// Tax class option: standard.
    pub tax_class_standard: &'static str,
    /// Tax class option: reduced-eligible.
    pub tax_class_reduced: &'static str,
    /// Tax class, short form for list pills: standard.
    pub tax_class_standard_short: &'static str,
    /// Tax class, short form for list pills: reduced.
    pub tax_class_reduced_short: &'static str,
    /// Register slip: clears the new-line tax choice back to
    /// the order's default (eat-in at a table, takeout at the
    /// counter).
    pub pos_tax_context_default: &'static str,
    pub item_quick_title: &'static str,
    /// Items: quick-register submit (reskin build).
    pub item_quick_submit: &'static str,
    /// Items: product code label (reskin build).
    pub item_code: &'static str,
    /// Items: barcode label (reskin build).
    pub item_barcode: &'static str,
    /// Items: cost price label (reskin build).
    pub item_cost_price: &'static str,
    /// Sidebar foot: branch switcher label.
    pub side_branch_label: &'static str,
    /// Sidebar foot: language switcher aria-label.
    pub side_lang_label: &'static str,
    /// Sidebar foot: Change password link.
    pub side_change_password: &'static str,
    /// Sidebar foot: Log out button.
    pub side_log_out: &'static str,
    /// Sidebar foot: View the storefront link.
    pub side_view_storefront: &'static str,
    /// Dashboard heading / title.
    pub home: &'static str,
    /// Dashboard nav aria-label.
    pub home_label: &'static str,
    /// Tile: Order entry (tables) label.
    pub tile_order_tables_label: &'static str,
    /// Tile: Order entry (tables) description.
    pub tile_order_tables_desc: &'static str,
    /// Tile: Order entry (counter) label.
    pub tile_order_counter_label: &'static str,
    /// Tile: Order entry (counter) description.
    pub tile_order_counter_desc: &'static str,
    /// Tile: Orders label.
    pub tile_orders_label: &'static str,
    /// Tile: Orders description.
    pub tile_orders_desc: &'static str,
    /// Tile: Held receipts label.
    pub tile_held_label: &'static str,
    /// Tile: Held receipts description.
    pub tile_held_desc: &'static str,
    /// Tile: Tables & QR label.
    pub tile_tables_label: &'static str,
    /// Tile: Tables & QR description.
    pub tile_tables_desc: &'static str,
    /// Tile: Billing label.
    pub tile_billing_label: &'static str,
    /// Tile: Billing description.
    pub tile_billing_desc: &'static str,
    /// Tile: Register cash label.
    pub tile_cash_label: &'static str,
    /// Tile: Register cash description.
    pub tile_cash_desc: &'static str,
    /// Tile: Checks & closing label.
    pub tile_closing_label: &'static str,
    /// Tile: Checks & closing description.
    pub tile_closing_desc: &'static str,
    /// Tile: Sales reports label.
    pub tile_reports_label: &'static str,
    /// Tile: Sales reports description.
    pub tile_reports_desc: &'static str,
    /// Tile: Products label.
    pub tile_products_label: &'static str,
    /// Tile: Products description.
    pub tile_products_desc: &'static str,
    /// Tile: Categories label.
    pub tile_categories_label: &'static str,
    /// Tile: Categories description.
    pub tile_categories_desc: &'static str,
    /// Tile: Staff label.
    pub tile_staff_label: &'static str,
    /// Tile: Staff description.
    pub tile_staff_desc: &'static str,
    /// Tile: Printer settings label.
    pub tile_printers_label: &'static str,
    /// Tile: Printer settings description.
    pub tile_printers_desc: &'static str,
    /// Tile: Shop settings label.
    pub tile_shop_label: &'static str,
    /// Tile: Shop settings description.
    pub tile_shop_desc: &'static str,
    /// Tile: Options description (Directive #3 parity:
    /// every sidebar destination is a Home tile).
    pub tile_options_desc: &'static str,
    /// Tile: Branches description.
    pub tile_branches_desc: &'static str,
    /// Tile: Active Sessions description.
    pub tile_sessions_desc: &'static str,
    /// Tile: Notices description.
    pub tile_notices_desc: &'static str,
    /// Tile: Pages description.
    pub tile_pages_desc: &'static str,
    /// Tile: Audit Log description.
    pub tile_audit_desc: &'static str,
    /// Login page heading / submit button.
    pub login_title: &'static str,
    /// Login form: email field label.
    pub login_email: &'static str,
    /// Login form: password field label.
    pub login_password: &'static str,
    /// Required-field badge.
    pub login_required: &'static str,
    /// Sidebar: Analytics (the W4 dashboard) link.
    pub nav_analytics: &'static str,
    /// Tile: Dashboard label.
    pub tile_dashboard_label: &'static str,
    /// Tile: Dashboard description.
    pub tile_dashboard_desc: &'static str,
    /// Dashboard page heading / title.
    pub dash_title: &'static str,
    /// Dashboard intro note: figures match reports and closing.
    pub dash_note: &'static str,
    /// Card: gross sales.
    pub dash_gross: &'static str,
    /// Card: net sales.
    pub dash_net: &'static str,
    /// Card: refunds.
    pub dash_refunds: &'static str,
    /// Card: refunds count suffix (after the number).
    pub dash_refunds_count: &'static str,
    /// Card: order count.
    pub dash_orders: &'static str,
    /// Card: average order value.
    pub dash_aov: &'static str,
    /// Card: captured payments total.
    pub dash_payments_received: &'static str,
    /// Section: orders by status.
    pub dash_status_heading: &'static str,
    /// Status: pending (placed).
    pub dash_status_pending: &'static str,
    /// Status: preparing (cooking).
    pub dash_status_preparing: &'static str,
    /// Status: ready.
    pub dash_status_ready: &'static str,
    /// Status: completed (served + picked up).
    pub dash_status_completed: &'static str,
    /// Status: cancelled (+ voided).
    pub dash_status_cancelled: &'static str,
    /// Status: awaiting payment.
    pub dash_status_awaiting: &'static str,
    /// Status: served (recent-orders rows).
    pub dash_status_served: &'static str,
    /// Staff status word for a voided order (DV-7).
    pub dash_status_voided: &'static str,
    /// Status: picked up (recent-orders rows).
    pub dash_status_picked_up: &'static str,
    /// Section: payments by method.
    pub dash_methods_heading: &'static str,
    /// Table column: method.
    pub dash_col_method: &'static str,
    /// Table column: amount.
    pub dash_col_amount: &'static str,
    /// Table column: payment count.
    pub dash_col_payments: &'static str,
    /// Method: cash.
    pub dash_method_cash: &'static str,
    /// Method: card (external).
    pub dash_method_card: &'static str,
    /// Method: online payment.
    pub dash_method_komoju: &'static str,
    /// Empty state: no captured payments today.
    pub dash_no_payments: &'static str,
    /// Section: net sales, last 14 days.
    pub dash_chart_heading: &'static str,
    /// Chart comparison: last 14 days.
    pub dash_chart_last14: &'static str,
    /// Chart comparison: previous 14 days.
    pub dash_chart_prev14: &'static str,
    /// Label: today.
    pub dash_today: &'static str,
    /// Chart note: same day last week.
    pub dash_same_weekday: &'static str,
    /// Section: popular items.
    pub dash_popular_items: &'static str,
    /// Section: popular categories.
    pub dash_popular_categories: &'static str,
    /// Label: last 7 days.
    pub dash_last7: &'static str,
    /// Table column: item.
    pub dash_col_item: &'static str,
    /// Table column: category.
    pub dash_col_category: &'static str,
    /// Table column: units.
    pub dash_col_units: &'static str,
    /// Table column: revenue.
    pub dash_col_revenue: &'static str,
    /// Empty state: no sales in the period.
    pub dash_no_sales: &'static str,
    /// Empty state: no orders yet.
    pub dash_no_orders: &'static str,
    /// Section: tables right now.
    pub dash_occupancy_heading: &'static str,
    /// Occupancy: tables occupied.
    pub dash_occupied: &'static str,
    /// Occupancy: active sessions.
    pub dash_active_sessions: &'static str,
    /// Section: recent orders.
    pub dash_recent_heading: &'static str,
    /// Table column: time.
    pub dash_col_time: &'static str,
    /// Table column: order.
    pub dash_col_order: &'static str,
    /// Table column: table / pickup.
    pub dash_col_place: &'static str,
    /// Table column: status.
    pub dash_col_status: &'static str,
    /// Table column: total.
    pub dash_col_total: &'static str,
    /// Kind: dine-in.
    pub dash_kind_dine_in: &'static str,
    /// Kind: takeout.
    pub dash_kind_takeout: &'static str,
    /// Section: needs attention.
    pub dash_alerts_heading: &'static str,
    /// Alert: failed print jobs.
    pub dash_alert_print_label: &'static str,
    /// Dashboard alert when NO active account holds the
    /// register_admin permission (HTMX build, P1).
    pub dash_alert_no_register_admin_label: &'static str,
    /// Alert: open staff calls.
    pub dash_alert_calls_label: &'static str,
    /// Alert: sessions open over 3 hours.
    pub dash_alert_long_label: &'static str,
    /// Alert: yesterday was not closed.
    pub dash_alert_unclosed_label: &'static str,
    /// Alert meta: oldest.
    pub dash_alert_oldest: &'static str,
    /// Dashboard gate: forbidden heading.
    pub dash_forbidden_title: &'static str,
    /// Dashboard gate: forbidden body.
    pub dash_forbidden_body: &'static str,
    /// Category form: parent category label (W5).
    pub menu_parent_category: &'static str,
    /// Category form: the top-level choice.
    pub menu_no_parent: &'static str,
    /// Menu forms: availability window section heading (W5).
    pub menu_availability_heading: &'static str,
    /// Availability: start date label.
    pub menu_avail_from: &'static str,
    /// Availability: end date label.
    pub menu_avail_to: &'static str,
    /// Availability: weekday mask label.
    pub menu_avail_weekdays: &'static str,
    /// Availability: weekday short names, Mon-first, |-joined.
    pub menu_weekdays_short: &'static str,
    /// Availability: start time label.
    pub menu_avail_start: &'static str,
    /// Availability: end time label.
    pub menu_avail_end: &'static str,
    /// Availability: the blank-means-always hint.
    pub menu_avail_hint: &'static str,
    /// Option group form: selection rules heading (W5).
    pub menu_selection_heading: &'static str,
    /// Option group form: selection type label.
    pub menu_selection_kind: &'static str,
    /// Option group form: single choice.
    pub menu_kind_single: &'static str,
    /// Option group form: multiple choice.
    pub menu_kind_multi: &'static str,
    /// Option group form: minimum picks label.
    pub menu_min_select: &'static str,
    /// Option group form: maximum picks label.
    pub menu_max_select: &'static str,
    /// Item options: the attachment required toggle (W5).
    pub menu_required_on_item: &'static str,
    /// Marker: required.
    pub menu_required: &'static str,
    /// Marker: optional.
    pub menu_optional: &'static str,
    /// The "no choice" radio label of an optional
    /// single-select group on the register item page (W5).
    pub menu_option_none: &'static str,
    /// Items page: link to the bulk / CSV page (W5).
    pub menu_bulk_link: &'static str,
    /// Bulk page heading.
    pub menu_bulk_title: &'static str,
    /// Bulk: scope label.
    pub menu_bulk_scope: &'static str,
    /// Bulk: the whole-branch scope choice.
    pub menu_bulk_whole_branch: &'static str,
    /// Bulk: operation label.
    pub menu_bulk_op: &'static str,
    /// Bulk: activate choice.
    pub menu_bulk_activate: &'static str,
    /// Bulk: deactivate choice.
    pub menu_bulk_deactivate: &'static str,
    /// Bulk: price adjustment choice.
    pub menu_bulk_price: &'static str,
    /// Bulk price: adjustment mode label.
    pub menu_bulk_mode: &'static str,
    /// Bulk price: fixed yen mode.
    pub menu_bulk_fixed: &'static str,
    /// Bulk price: percent mode.
    pub menu_bulk_percent: &'static str,
    /// Bulk price: amount label.
    pub menu_bulk_amount: &'static str,
    /// Bulk: preview submit.
    pub menu_bulk_preview_button: &'static str,
    /// Bulk: apply submit.
    pub menu_bulk_apply_button: &'static str,
    /// Bulk preview: affected count label.
    pub menu_bulk_count_label: &'static str,
    /// CSV import page heading (W5).
    pub menu_import_title: &'static str,
    /// Bulk page: items export link.
    pub menu_export_items: &'static str,
    /// Bulk page: categories export link.
    pub menu_export_categories: &'static str,
    /// Import: file type label.
    pub menu_import_kind: &'static str,
    /// Import: items kind.
    pub menu_import_kind_items: &'static str,
    /// Import: categories kind.
    pub menu_import_kind_categories: &'static str,
    /// Import: file input label.
    pub menu_import_file: &'static str,
    /// Import: upload submit.
    pub menu_import_upload_button: &'static str,
    /// Import preview: apply submit.
    pub menu_import_apply_button: &'static str,
    /// Import preview: already-applied marker.
    pub menu_import_applied: &'static str,
    /// Import report: new rows.
    pub menu_import_new: &'static str,
    /// Import report: updated rows.
    pub menu_import_updated: &'static str,
    /// Import report: error rows.
    pub menu_import_errors: &'static str,
    /// Register tile: outside-window badge (W5).
    pub menu_unavailable_badge: &'static str,
    /// Admin lists: has-a-window marker (W5).
    pub menu_scheduled_badge: &'static str,
    /// Items list: low-stock badge (W6).
    pub menu_stock_badge_low: &'static str,
    /// Dashboard alert A5: low-stock label (W6).
    pub dash_alert_stock_label: &'static str,
    /// Sidebar: Kitchen link (W7).
    pub nav_kitchen: &'static str,
    /// Sidebar: Service link (W7).
    pub nav_service: &'static str,
    /// Kitchen tile label (W7).
    pub tile_kitchen_label: &'static str,
    /// Kitchen tile description (W7).
    pub tile_kitchen_desc: &'static str,
    /// Service tile label (W7).
    pub tile_service_label: &'static str,
    /// Service tile description (W7).
    pub tile_service_desc: &'static str,
    /// Advance refusal: the transition belongs to another
    /// work area (W7).
    pub msg_transition_forbidden: &'static str,
    /// KDS: page title (W7).
    pub kds_title: &'static str,
    /// KDS: Placed column heading (W7).
    pub kds_placed: &'static str,
    /// KDS: Cooking column heading (W7).
    pub kds_cooking: &'static str,
    /// KDS: Ready column heading (W7).
    pub kds_ready: &'static str,
    /// KDS: start-cooking button (W7).
    pub kds_start_cooking: &'static str,
    /// KDS: mark-ready button (W7).
    pub kds_mark_ready: &'static str,
    /// KDS: dine-in cooking chip — service's move (W7).
    pub kds_with_service: &'static str,
    /// KDS: ready chip (W7).
    pub kds_ready_for_pickup: &'static str,
    /// KDS: dine-in badge (W7).
    pub kds_dine_in: &'static str,
    /// KDS: takeout badge (W7).
    pub kds_takeout: &'static str,
    /// KDS: urgent badge (W7).
    pub kds_urgent: &'static str,
    /// KDS: mark-urgent button (W7).
    pub kds_make_urgent: &'static str,
    /// KDS: clear-urgent button (W7).
    pub kds_clear_urgent: &'static str,
    /// KDS: reject (cancel) disclosure label (W7).
    pub kds_reject: &'static str,
    /// KDS: reject reason label (W7).
    pub kds_reject_reason: &'static str,
    /// KDS: cancel-order button (W7).
    pub kds_cancel_order: &'static str,
    /// KDS: back-to-admin link (W7).
    pub kds_back: &'static str,
    /// KDS: empty column note (W7).
    pub kds_empty: &'static str,
    /// KDS: minutes suffix (W7).
    pub kds_min: &'static str,
    /// KDS: hours suffix (HTMX build: ages past an hour
    /// read as h:mm).
    pub kds_hour: &'static str,
    /// KDS: leftovers strip heading (HTMX build).
    pub kds_leftovers: &'static str,
    /// "+N more older orders" suffix on the leftovers strip.
    pub kds_leftovers_more: &'static str,
    /// KDS: prep-time label (W7).
    pub kds_prep: &'static str,
    /// KDS: sub-minute duration label (W7).
    pub kds_under_minute: &'static str,
    /// Service view: page title (W7).
    pub svc_title: &'static str,
    /// Service view: ready-for-pickup heading (W7).
    pub svc_ready_for_pickup: &'static str,
    /// Service view: to-serve heading (W7).
    pub svc_to_serve: &'static str,
    /// Service view: just-served heading (W7).
    pub svc_just_served: &'static str,
    /// Service view: chip on a dine-in order the kitchen has
    /// marked ready (UW1-78).
    pub svc_ready_to_serve: &'static str,
    /// Service view: mark-served button (W7).
    pub svc_mark_served: &'static str,
    /// Service view: mark-picked-up button (W7).
    pub svc_mark_picked_up: &'static str,
    /// Service: chip of an order with nothing for the kitchen.
    pub svc_from_counter: &'static str,
    /// Service: when a just-served order was served.
    pub svc_served_at: &'static str,
    /// Service view: open-calls heading (W7).
    pub svc_open_calls: &'static str,
    /// Service view: resolve-call button (W7).
    pub svc_resolve: &'static str,
    /// Service view: empty-section note (W7).
    pub svc_empty: &'static str,
    /// Service view: pay-at-pickup label (W7).
    pub svc_pay_at_pickup: &'static str,
    /// Service view: cash option (W7).
    pub svc_method_cash: &'static str,
    /// Service view: card option (W7).
    pub svc_method_card: &'static str,
    /// Service view: tendered placeholder (W7).
    pub svc_tendered: &'static str,
    /// Service view: prep-time label (W7).
    pub svc_prep: &'static str,
    /// Billing list: open-balance card label.
    pub bill_open_balance: &'static str,
    /// Billing list: open-balance card sub-line, {} = open session count.
    pub bill_open_balance_sub: &'static str,
    /// Billing list: unsettled-bills card label.
    pub bill_unsettled: &'static str,
    /// Billing list: unsettled card sub-line, {} = bill-requested count.
    pub bill_unsettled_sub: &'static str,
    /// Billing list: settled-today card label.
    pub bill_settled_today: &'static str,
    pub billing_view_tiles: &'static str,
    pub billing_view_list: &'static str,
    pub billing_tile_free: &'static str,
    pub billing_tile_occupied: &'static str,
    pub billing_tile_bill_requested: &'static str,
    /// Bill detail: discount block heading.
    pub bill_discount_head: &'static str,
    /// Bill detail: discount kind option - none.
    pub bill_discount_none: &'static str,
    /// Bill detail: discount kind option - yen off.
    pub bill_discount_yen_off: &'static str,
    /// Bill detail: discount kind option - percent off.
    pub bill_discount_percent_off: &'static str,
    /// Bill detail: discount kind label (sr-only).
    pub bill_discount_kind_label: &'static str,
    /// Bill detail: discount value label (sr-only).
    pub bill_discount_value_label: &'static str,
    /// Bill detail: discount value placeholder.
    pub bill_discount_value_placeholder: &'static str,
    /// Bill detail: discount receipt-label label (sr-only).
    pub bill_discount_label_label: &'static str,
    /// Bill detail: discount receipt-label placeholder.
    pub bill_discount_label_placeholder: &'static str,
    /// Bill detail: applied summary, yen ({} = amount off).
    pub bill_discount_applied_yen: &'static str,
    /// Bill detail: applied summary, percent ({} = rate).
    pub bill_discount_applied_percent: &'static str,
    /// Bill detail: session state label (open).
    pub billing_state_open: &'static str,
    /// Bill detail: session state label (bill requested).
    pub billing_state_bill_requested: &'static str,
    /// Billing: staff started the bill (DV-13).
    pub billing_state_bill_started: &'static str,
    /// Bill detail: session state label (settled).
    pub billing_state_closed: &'static str,
    /// Bill detail: session state label (voided).
    pub billing_state_voided: &'static str,
    /// Board cancel of a served order: refusal heading (DV-3).
    pub comp_cancel_refused_heading: &'static str,
    /// Board cancel of a served order: refusal message (DV-3).
    pub comp_cancel_refused: &'static str,
    /// Bill detail: the comp panel's heading (DV-3).
    pub comp_heading: &'static str,
    /// Bill detail: what a comp does (DV-3).
    pub comp_note: &'static str,
    /// Bill detail: the comp panel's order picker label.
    pub comp_order_label: &'static str,
    /// Bill detail / service view: the comp reason label.
    pub comp_reason_label: &'static str,
    /// Bill detail / service view: the comp submit button.
    pub comp_button: &'static str,
    /// Bill detail / service view: the comp confirmation prompt.
    pub comp_confirm: &'static str,
    /// Comp confirmation; {} is the order number.
    pub comp_done: &'static str,
    /// Comp refused: no reason.
    pub comp_refused_no_reason: &'static str,
    /// Comp refused: the order is not served or ready.
    pub comp_refused_status: &'static str,
    /// Comp refused: the bill has a payment.
    pub comp_refused_payment: &'static str,
    /// Comp refused: the bill is closed or voided.
    pub comp_refused_closed: &'static str,
    /// Comp refused: the order changed meanwhile.
    pub comp_refused_moved: &'static str,
    pub bill_unlock_has_payment: &'static str,
    /// Comp refused: register_admin missing.
    pub comp_refused_permission: &'static str,
    /// Counter payment: the part amount field (DV-20).
    pub pay_amount_label: &'static str,
    /// Counter payment: how the amount splits a bill (DV-20).
    pub pay_amount_hint: &'static str,
    /// Counter payment: the method select label.
    pub pay_method_label: &'static str,
    /// Counter payment: cash.
    pub pay_method_cash: &'static str,
    /// Counter payment: external card terminal.
    pub pay_method_card: &'static str,
    pub pay_method_square: &'static str,
    pub square_send_button: &'static str,
    pub square_waiting_title: &'static str,
    pub square_waiting_note: &'static str,
    pub square_cancel_button: &'static str,
    pub square_unreachable: &'static str,
    pub msg_square_refund_unconfirmed: &'static str,
    pub msg_square_refund_failed: &'static str,
    /// Counter payment: the cash tendered field.
    pub pay_tendered_label: &'static str,
    /// Counter payment: the submit button.
    pub pay_record_button: &'static str,
    /// Counter payment refused: amount out of range; {} is the balance due.
    pub pay_amount_invalid: &'static str,
    /// Counter payment: a part recorded; {} amount, {} still due.
    pub pay_part_recorded: &'static str,
    /// Register takeout slip: the payment choice heading (DV-19).
    pub pos_pay_heading: &'static str,
    /// Register takeout slip: pay when the order is picked up.
    pub pos_pay_at_pickup: &'static str,
    /// Register takeout slip: pay now, before placing.
    pub pos_pay_now: &'static str,
    /// Register takeout slip: record the payment and place.
    pub pos_pay_place_button: &'static str,
    /// Pay now refused: cash without the tendered amount.
    pub pos_pay_tendered_missing: &'static str,
    /// Pay now refused: {} tendered, {} total.
    pub pos_pay_short: &'static str,
    /// Pay now refused: a posted amount that is not the server's total.
    pub pos_pay_mismatch: &'static str,
    /// Pay now refused: today's register is already closed.
    pub pos_pay_day_closed: &'static str,
    /// Pay now refused: the amount shown is not the total any
    /// more; {} = the total now.
    pub pos_pay_total_changed: &'static str,
    /// Pay now refused: the amount received is not a number.
    pub pos_pay_tendered_unreadable: &'static str,
    /// Takeout slip: the total after the typed bill discount {1}
    /// and the discount {2}.
    pub pos_quote_after: &'static str,
    /// Counter entry refused: the table's bill was requested.
    pub pos_session_frozen: &'static str,
    /// Slip footer: {1} lines taxed at {2} percent.
    pub pos_lines_at_rate: &'static str,
    /// Slip line: {1} percent off, {2} the amount.
    pub pos_line_percent_off: &'static str,
    /// Counter entry: the line was already at its limit.
    pub pos_add_full: &'static str,
    /// Counter entry: only {} went in before the line's limit.
    pub pos_add_partly: &'static str,
    /// Branch switch refused: heading (DV-4).
    pub branch_switch_refused_heading: &'static str,
    /// Branch switch refused: explanation (DV-4).
    pub branch_switch_refused_body: &'static str,
    /// Account form: the additional-branches fieldset (DV-4).
    pub staff_extra_branches_label: &'static str,
    /// Account form: what additional branches mean (DV-4).
    pub staff_extra_branches_hint: &'static str,
    /// Branch form: the takeout code field (DV-5).
    pub branch_code_label: &'static str,
    /// Branch form: what the takeout code is for.
    pub branch_code_hint: &'static str,
    /// Branch form: label before the branch's takeout link.
    pub branch_code_link_label: &'static str,
    /// Branch form: the code was left blank on edit.
    pub branch_code_required: &'static str,
    /// Branch form: the code has a bad shape.
    pub branch_code_invalid: &'static str,
    /// Branch form: another branch uses the code.
    pub branch_code_taken: &'static str,
    /// Closing page: the intro sentence (DV-6).
    pub closing_intro: &'static str,
    /// Closing page: the open-work section heading.
    pub closing_open_heading: &'static str,
    /// Closing page: what the open bills list means.
    pub closing_open_bills_note: &'static str,
    /// Closing page: open bills column.
    pub closing_open_col_table: &'static str,
    /// Closing page: open bills column.
    pub closing_open_col_opened: &'static str,
    /// Closing page: open bills column.
    pub closing_open_col_total: &'static str,
    /// Closing page: open bills column.
    pub closing_open_col_balance: &'static str,
    /// Closing page: {} live sessions without orders.
    pub closing_open_empty_sessions: &'static str,
    /// Closing page: {} held receipts.
    pub closing_open_drafts: &'static str,
    /// Closing form: the confirmation box (DV-6).
    pub closing_open_bills_check: &'static str,
    /// Closing: refusal while open bills are unconfirmed (DV-6).
    pub closing_open_bills_unconfirmed: &'static str,
    /// Register: Hold refused on an empty receipt (DV-10).
    pub counter_hold_empty: &'static str,
    /// Held receipts: the Delete button (PD-11).
    pub drafts_delete: &'static str,
    /// Held receipts: Delete confirmation (PD-11).
    pub drafts_delete_confirm: &'static str,
    /// Held receipts: after a delete (PD-11).
    pub drafts_deleted: &'static str,
    /// Closing: the Z-close confirmation (PD-16).
    pub closing_close_confirm: &'static str,
    /// Closing page: label over the date being closed.
    pub closing_day_label: &'static str,
    /// Closing page: the label once that date is closed.
    pub closing_day_closed_label: &'static str,
    /// Closing page: the label over an earlier date.
    pub closing_day_past_label: &'static str,
    /// Closing page, between midnight and the day start; {1}
    /// is the day start, {2} the business date.
    pub closing_after_midnight: &'static str,
    /// Confirm: delete an option group (PD-16).
    pub confirm_delete_option_group: &'static str,
    /// Confirm: void a bill (PD-16).
    pub confirm_void_bill: &'static str,
    /// Confirm: delete a notice (PD-16).
    pub confirm_delete_notice: &'static str,
    /// Confirm: delete a page (PD-16).
    pub confirm_delete_page: &'static str,
    /// Payment keypad: set the amount due (DV-11).
    pub pay_pad_exact: &'static str,
    /// Payment keypad: clear to 0 (DV-11).
    pub pay_pad_clear: &'static str,
    /// Printing problems: the Dismiss button (DV-9).
    pub print_dismiss: &'static str,
    /// Printing problems: the dismiss reason field (DV-9).
    pub print_dismiss_reason: &'static str,
    /// Printing problems: dismiss refused without a reason (DV-9).
    pub print_dismiss_reason_required: &'static str,
    /// Home: the account holds no permission (PD-5).
    pub home_no_areas: &'static str,
    /// Billing: the guest chose to pay at the register (PD-14).
    pub billing_tile_paying_at_register: &'static str,
    /// QR sheet: page title.
    pub qr_title: &'static str,
    /// QR sheet: the print button.
    pub qr_print: &'static str,
    /// QR sheet: back to the tables list.
    pub qr_back: &'static str,
    /// QR sheet: the one-time display note.
    pub qr_one_time_note: &'static str,
    /// Shop profile: warning beside the business-day changeover (PD-26).
    pub shop_day_start_warning: &'static str,
    /// Item / category reports: the bill-discount row (PD-31).
    pub report_bill_discounts_label: &'static str,
    /// Item / category reports: net after bill discounts (PD-31).
    pub report_net_after_bill_discounts: &'static str,
    /// Staff form: the account language field (PD-33).
    pub staff_lang_label: &'static str,
    /// Staff form: the account language help (PD-33).
    pub staff_lang_help: &'static str,
    /// Orders board: the status filter's all option (DV-16).
    pub board_all_statuses: &'static str,
    /// Orders board: the kind filter's all option (DV-16).
    pub board_all_kinds: &'static str,
    /// Orders board: preparation time badge; {} is the duration (DV-16).
    pub board_prep: &'static str,
    /// Orders board: staff-entered badge; {} is the name (DV-16).
    pub board_staff_entry: &'static str,
    /// Confirm: delete an option value (DV-16).
    pub confirm_delete_value: &'static str,
    /// Confirm: cancel an order on the board (DV-16).
    pub confirm_cancel_order: &'static str,
    /// Confirm: detach an option group from an item (DV-16).
    pub confirm_detach_group: &'static str,
    /// Confirm: deactivate a table; {} is the table (DV-16).
    pub confirm_table_deactivate: &'static str,
    /// Billing: the tendered-amount keypad's accessible name (DV-16).
    pub pay_pad_label: &'static str,
    /// Counter entry: page title (DV-16).
    pub ce_title: &'static str,
    /// Counter entry: the custom item panel (DV-16).
    pub ce_custom_item: &'static str,
    /// Counter entry: custom item name (DV-16).
    pub ce_custom_name: &'static str,
    /// Counter entry: custom item price (DV-16).
    pub ce_custom_price: &'static str,
    /// Counter entry: custom item quantity (DV-16).
    pub ce_custom_quantity: &'static str,
    /// Counter entry: add the custom item (DV-16).
    pub ce_custom_add: &'static str,
    /// Counter entry: delete the slip (DV-16).
    pub pos_delete_slip: &'static str,
    /// Counter entry: hold the slip (DV-16).
    pub pos_hold: &'static str,
    /// Counter entry: place the order; the slip's pay choice decides payment (DV-16).
    pub pos_place_order: &'static str,
    /// Counter entry on a phone: the closed slip's main button, which
    /// opens the takeout customer and payment fields.
    pub pos_customer_step: &'static str,
    /// Counter entry: no table chosen yet (DV-16).
    pub pos_choose_table: &'static str,
    /// Counter entry slip: the mode line (DV-16).
    pub pos_mode_label: &'static str,
    /// Counter entry slip: the tax context for new lines (DV-16).
    pub pos_tax_new_lines: &'static str,
    /// Counter entry slip: eat-in tax context (DV-16).
    pub pos_eat_in: &'static str,
    /// Counter entry slip: accessible name of the slip (DV-16).
    pub pos_aria_current_order: &'static str,
    /// Counter entry slip: a line's eat-in / takeout switch (DV-16).
    pub pos_aria_line_tax: &'static str,
    /// Counter entry slip: a line's discount kind (DV-16).
    pub pos_aria_discount_kind: &'static str,
    /// Counter entry slip: a line's discount value (DV-16).
    pub pos_aria_discount_value: &'static str,
    /// Counter entry slip: select a line for deletion (DV-16).
    pub pos_aria_select_line: &'static str,
    /// Reports / closing: the voids line (DV-22).
    pub report_voids_label: &'static str,
    /// Reports: the count of void refunds recorded.
    pub report_voids_count_label: &'static str,
    /// Reports / closing: voids are shown, not subtracted.
    pub report_voids_note: &'static str,
    /// Pay now confirmation; {} total, {} change.
    pub pos_paid_notice: &'static str,
    /// Service view / board: the order is already paid (DV-19).
    pub order_paid_badge: &'static str,
    /// Tables: the seats field / column (Part B).
    pub table_seats_label: &'static str,
    /// Tables: what the seats field means.
    pub table_seats_hint: &'static str,
    /// Tables / floor tile: {} is the number of seats (2 or more).
    pub table_seats_count: &'static str,
    /// Tables / floor tile: exactly one seat.
    pub table_seats_one: &'static str,
    /// Tables: the seats value is not 1–99 or blank.
    pub table_seats_error: &'static str,
    /// Tables: save a row's label and seats.
    pub table_save: &'static str,
    /// Bill detail / payment forms: the exact-payment
    /// confirmation (tendered equals the amount due, so
    /// no change is handed back).
    pub billing_no_change: &'static str,
    /// Bill detail / payment forms: the change block's
    /// label (the amount handed back to the customer).
    pub billing_change: &'static str,
    /// Orders board tab: every order on the board.
    pub board_tab_all: &'static str,
    /// Orders board tab: orders still being worked (not
    /// served, picked up, cancelled or voided).
    pub board_tab_inflight: &'static str,
    /// Orders board tab: orders carrying a failed print
    /// job (the row's print-failed badge derivation).
    pub board_tab_print: &'static str,
    /// Orders board: the line shown when the active tab
    /// holds none of the rendered orders.
    pub board_tab_empty: &'static str,
    /// Order card Rail: the order ID row label inside the details block.
    pub board_card_order_id: &'static str,
    /// Order card Rail: the always-visible alert line of an order whose print job failed.
    pub board_card_print_failed: &'static str,
    /// UX-K3: the label leading the all-day strip (kitchen display and orders board).
    pub all_day_label: &'static str,
    /// UX-K5: the service view's per-table section heading.
    pub svc_tables: &'static str,
    /// UX-K5: a table card's order count; {} = how many orders to serve.
    pub svc_card_serve: &'static str,
    /// UX-K5: a table card's calls; {} = the call reasons.
    pub svc_card_call: &'static str,
    /// UX-C8: the slip's Undo toast after removing one line.
    pub pos_undo_removed_one: &'static str,
    /// UX-C8: the Undo toast after removing several lines; {} = how many.
    pub pos_undo_removed_many: &'static str,
    /// UX-C8: the Undo toast's button.
    pub pos_undo_button: &'static str,
    /// UX-C8: Undo refused (window passed, or the cart was placed or closed).
    pub pos_undo_too_late: &'static str,
    /// UX-C5: a scanned code no tile carries; {} = the code.
    pub pos_scan_not_found: &'static str,
    /// UX-C5: a scanned code of a sold-out item (never added); {} = the item.
    pub pos_scan_sold_out: &'static str,
    /// UX-M5: the item form's folded Advanced section.
    pub item_form_advanced: &'static str,
    /// UX-M5: what Advanced holds, after its title.
    pub item_form_advanced_hint: &'static str,
    /// UX-M5: the codes, cost and printer group inside Advanced.
    pub item_form_codes_printing: &'static str,
    /// UX-M5: the guest preview beside the item form (wide screens).
    pub item_preview_title: &'static str,
    /// UX-M5: under the preview title.
    pub item_preview_note: &'static str,
    /// UX-M5: the Japanese preview card's label.
    pub item_preview_ja: &'static str,
    /// UX-M5: the English preview card's label.
    pub item_preview_en: &'static str,
    /// UX-M2: the setup checklist's title (Home card and page).
    pub setup_title: &'static str,
    /// UX-M2: the Settings tile that reopens the checklist.
    pub setup_tile_desc: &'static str,
    /// UX-M2: progress; {1} done of {2}.
    pub setup_progress: &'static str,
    /// UX-M2 step.
    pub setup_step_shop: &'static str,
    /// UX-M2 step.
    pub setup_step_invoice: &'static str,
    /// UX-M2 step.
    pub setup_step_day_start: &'static str,
    /// UX-M2 step.
    pub setup_step_printers: &'static str,
    /// UX-M2 step.
    pub setup_step_menu: &'static str,
    /// UX-M2 step.
    pub setup_step_tables: &'static str,
    /// UX-M2 step.
    pub setup_step_staff: &'static str,
    /// UX-M2 state chip.
    pub setup_state_done: &'static str,
    /// UX-M2 state chip.
    pub setup_state_na: &'static str,
    /// UX-M2 state chip.
    pub setup_state_open: &'static str,
    /// UX-M2 button.
    pub setup_mark_na: &'static str,
    /// UX-M2 button.
    pub setup_unmark_na: &'static str,
    /// UX-M2 Home card link to the full page.
    pub setup_open_page: &'static str,
    /// UX-M2 page, every step settled.
    pub setup_all_done: &'static str,
    /// Audit sentence (KR-1): {1} staff, {2} the visit.
    /// The invoice section heading on shop settings (RS-10).
    pub shop_invoice_heading: &'static str,
    /// What the invoice section feeds (RS-10).
    pub shop_invoice_help: &'static str,
    /// The issuer name field label (RS-10).
    pub ui_invoice_issuer_name: &'static str,
    /// The issuer name field help (RS-10).
    pub shop_invoice_issuer_help: &'static str,
    /// The registration number mismatch warning (RS-11).
    pub shop_invoice_number_warning: &'static str,
    /// The issuer name, naming the field in a length error.
    pub msg_invoice_issuer_name: &'static str,
    /// The takeout section heading on shop settings (RS-01).
    pub shop_takeout_heading: &'static str,
    /// The takeout switch label (RS-01).
    pub shop_takeout_label: &'static str,
    /// What the takeout switch does (RS-01).
    pub shop_takeout_help: &'static str,
    /// The legal items that reopen with takeout (RS-01; REL-16, REL-17).
    pub shop_takeout_legal_note: &'static str,
    /// Audit sentence: the takeout switch turned on (RS-06).
    pub audit_s_takeout_on: &'static str,
    /// Audit sentence: the takeout switch turned off (RS-06).
    pub audit_s_takeout_off: &'static str,
    pub audit_s_phones_reset: &'static str,
    /// Audit sentence (KR-1): {1} staff, {2} the visit, {3} the phone number.
    pub audit_s_phone_remove: &'static str,
    /// Blocked attempt kind: tried to call staff or ask for the bill.
    pub blocked_kind_action: &'static str,
    /// Blocked attempt kind: tried to place an order.
    pub blocked_kind_order: &'static str,
    /// Blocked attempt kind: tried to add to the cart.
    pub blocked_kind_add: &'static str,
    /// Blocked attempt kind: reopened the table link after the visit ended.
    pub blocked_kind_join: &'static str,
    /// Orders board (KR-1): the list of refused attempts today.
    pub board_blocked_heading: &'static str,
    /// A blocked-attempt line's repeat count ("×5").
    pub blocked_count: &'static str,
    /// Flash: every phone reset.
    pub msg_phones_reset: &'static str,
    /// Flash: one phone removed; {} is its number.
    pub msg_phone_removed: &'static str,
    /// Confirm detail: what a reset does.
    pub confirm_phones_reset_detail: &'static str,
    /// Confirm: reset every phone of the visit (KR-1).
    pub confirm_phones_reset: &'static str,
    /// Confirm detail: what removing a phone does.
    pub confirm_phone_remove_detail: &'static str,
    /// Confirm: remove one phone from the visit (KR-1).
    pub confirm_phone_remove: &'static str,
    /// S-12 Phones panel: reset every phone (button).
    pub phones_reset: &'static str,
    /// S-12 Phones panel: remove one phone (button).
    pub phones_remove: &'static str,
    /// S-12 Phones panel: a phone ended by a reset.
    pub phones_state_reset: &'static str,
    /// S-12 Phones panel: a phone staff removed.
    pub phones_state_removed: &'static str,
    /// S-12 Phones panel: when a phone joined; {} is the time.
    pub phones_joined: &'static str,
    /// S-12 Phones panel help (KR-1).
    pub phones_help: &'static str,
    /// S-12 Phones panel heading (KR-1).
    pub phones_heading: &'static str,
    /// Round label (KR-1): a round entered at the counter.
    pub who_staff_entry: &'static str,
    /// Round label (KR-1): the phone that placed it; {} is its number.
    pub who_phone: &'static str,
    /// S-11 tile and board (KR-1): a refused attempt today; {} is the time.
    pub tile_blocked: &'static str,
    /// S-11 tile (KR-1, TQ-2): a phone joined late; {} is the time.
    pub tile_new_phone: &'static str,
    /// S-11 tile (KR-1): one live phone.
    pub tile_phones_one: &'static str,
    /// S-11 tile (KR-1): live phones at the visit; {} is the count.
    pub tile_phones: &'static str,
    /// MONEY-5 OD-3: the Z-close refuses while a bill is partly paid
    pub msg_close_part_paid: &'static str,
    /// MONEY-5: a bill counting on a Z-closed business date is frozen
    pub msg_bill_date_closed: &'static str,
    /// Phase 6: audit log refused without the reports permission
    pub audit_forbidden_title: &'static str,
    /// Phase 5: button marking a payment alert checked
    pub pay_alert_resolve: &'static str,
    /// Phase 5: refund history kind, a void
    pub refund_kind_void: &'static str,
    /// Phase 5: refund history tag when Square did not complete the refund
    pub refund_square_failed_tag: &'static str,
    /// Phase 5: refund history tag while Square has not answered
    pub refund_square_confirming: &'static str,
    /// Phase 5: dashboard attention item label (count shown beside it)
    pub dash_alert_payments: &'static str,
    /// Phase 5: alert reason fallback
    pub pay_alert_other: &'static str,
    /// Phase 5: alert reason
    pub pay_alert_refund_failed: &'static str,
    /// Phase 5: alert reason
    pub pay_alert_capture_on_closed_day: &'static str,
    /// Phase 5: alert reason
    pub pay_alert_capture_on_closed_bill: &'static str,
    /// Phase 5: alert reason
    pub pay_alert_capture_on_failed: &'static str,
    /// Phase 5: alert reason
    pub pay_alert_capture_after_cancel: &'static str,
    /// Phase 5: alert reason
    pub pay_alert_amount_mismatch: &'static str,
    /// Phase 5: bill page heading for open payment alerts
    pub pay_alerts_title: &'static str,
    /// Phase 5: closing row, Square sales
    pub ui_square_sales_not_drawer: &'static str,
    /// Phase 5: Z-close refused while a Square refund awaits Square
    pub msg_close_square_refund_sending: &'static str,
    /// Phase 5: Z-close refused, {} is the pending Square payment number
    pub msg_close_square_pending: &'static str,
    /// Phase 5: void refused while Square money is outstanding
    pub msg_void_square_outstanding: &'static str,
    /// Phase 5: a Square refund is recorded but Square has not answered yet
    pub msg_square_refund_confirming: &'static str,
    /// Phase 4: story item not in the list
    pub hp_bad_item: &'static str,
    /// Homepage: hero photo not in the list
    pub hp_bad_hero: &'static str,
    /// Homepage: hero photo field
    pub hp_hero_photo: &'static str,
    /// Homepage: no hero photo chosen
    pub hp_hero_photo_auto: &'static str,
    /// Homepage: hero photo list toggle
    pub hp_hero_photo_open: &'static str,
    /// Homepage: hero photo help
    pub hp_hero_photo_help: &'static str,
    /// Homepage: hero photo preview caption
    pub hp_hero_photo_current: &'static str,
    /// Homepage: food and drink sections heading
    pub hp_sections_title: &'static str,
    /// Homepage: what a section is and when it shows
    pub hp_sections_help: &'static str,
    /// Homepage: no sections yet
    pub hp_sections_empty: &'static str,
    /// Homepage: section story field
    pub hp_sections_story: &'static str,
    /// Homepage: section story help
    pub hp_sections_story_help: &'static str,
    /// Homepage: section order help
    pub hp_sections_order_help: &'static str,
    /// Homepage: add-a-section heading
    pub hp_sections_add_title: &'static str,
    /// Homepage: section category list toggle
    pub hp_sections_category_open: &'static str,
    /// Homepage: section category not chosen
    pub hp_sections_category_none: &'static str,
    /// Homepage: every category already has a section
    pub hp_sections_no_choices: &'static str,
    /// Homepage: add-section button
    pub hp_sections_add: &'static str,
    /// Homepage: remove-section confirmation title
    pub hp_sections_remove_confirm: &'static str,
    /// Homepage: remove-section confirmation detail
    pub hp_sections_remove_detail: &'static str,
    /// Homepage: section category not in the list
    pub hp_sections_bad_category: &'static str,
    /// Homepage: section category already used
    pub hp_sections_taken: &'static str,
    /// Homepage: section order not a number in range
    pub hp_sections_bad_order: &'static str,
    /// Shop: map section heading
    pub shop_map_heading: &'static str,
    /// Shop: map section help
    pub shop_map_help: &'static str,
    /// Shop: map image field
    pub shop_map_image: &'static str,
    /// Shop: current map image caption
    pub shop_map_current: &'static str,
    /// Shop: maps link field
    pub shop_map_link: &'static str,
    /// Shop: maps link help
    pub shop_map_link_help: &'static str,
    /// Shop settings: the maps link field's placeholder.
    pub shop_map_link_placeholder: &'static str,
    /// Shop: maps link refused
    pub shop_map_link_bad: &'static str,
    /// Shop: map save button
    pub shop_map_save: &'static str,
    /// Shop: refused map picture, over the size limit
    pub shop_map_too_large: &'static str,
    /// Shop: refused map picture, not an accepted image
    pub shop_map_unsupported: &'static str,
    /// Shop: the map picture could not be stored
    pub shop_map_store_failed: &'static str,
    /// Shop: map image remove button
    pub shop_map_remove: &'static str,
    /// Phase 4: field over its cap; {} is the cap
    pub hp_too_long: &'static str,
    /// Phase 4: shop page link to the homepage copy
    pub hp_link: &'static str,
    /// Phase 4: field language mark, English
    pub hp_en: &'static str,
    /// Phase 4: field language mark, Japanese
    pub hp_ja: &'static str,
    /// Phase 4: no story item chosen
    pub hp_story_photo_none: &'static str,
    /// Phase 4: story photo list toggle
    pub hp_story_photo_open: &'static str,
    /// Phase 4: story photo field
    pub hp_story_photo: &'static str,
    /// Phase 4: story text field
    pub hp_story_body: &'static str,
    /// Phase 4: story heading field
    pub hp_story_title: &'static str,
    /// Phase 4: moving band help
    pub hp_marquee_help: &'static str,
    /// Phase 4: moving band field
    pub hp_marquee: &'static str,
    /// Phase 4: main title help
    pub hp_hero_help: &'static str,
    /// Phase 4: main title field
    pub hp_hero: &'static str,
    /// Phase 4: tagline help
    pub hp_tagline_help: &'static str,
    /// Phase 4: tagline field
    pub hp_tagline: &'static str,
    /// Phase 4: form section, story
    pub hp_section_story: &'static str,
    /// Phase 4: form section, top of the page
    pub hp_section_top: &'static str,
    /// Phase 4: the branch has no shop profile yet
    pub hp_no_profile: &'static str,
    /// Phase 4: back link to the shop profile
    pub hp_back_to_shop: &'static str,
    /// Phase 4: link to the guest homepage
    pub hp_view: &'static str,
    /// Phase 4: homepage copy page intro
    pub hp_intro: &'static str,
    /// Phase 4: homepage copy page title
    pub hp_title: &'static str,
    /// UX-2: the board filter disclosure on a phone.
    pub board_filters_toggle: &'static str,
    /// UX-2: the disclosure holding the failed print jobs on the board.
    pub print_show_jobs: &'static str,
    /// BUG-4: the disclosure holding the raw printer error.
    pub print_err_details: &'static str,
    /// BUG-4: any other print failure.
    pub print_err_other: &'static str,
    /// BUG-4: a print job taken off the queue.
    pub print_err_retired: &'static str,
    /// BUG-4: a failed print job stopped by paper or the cover.
    pub print_err_paper: &'static str,
    /// BUG-4: a failed print job whose printer address was not found.
    pub print_err_address: &'static str,
    /// BUG-4: a failed print job whose printer did not answer.
    pub print_err_unreachable: &'static str,
    /// Comfort pass: the bill disclosure holding the return and void forms.
    pub bill_more_returns: &'static str,
    /// Comfort pass: the closed disclosure that holds a page's intro text.
    pub page_help: &'static str,
    /// UX-M2 page intro.
    pub setup_page_help: &'static str,
    /// UX-M2 step another role fixes.
    pub setup_no_fix: &'static str,
    /// UX-M2 audit sentence; {1} who, {3} step.
    pub audit_s_setup_na: &'static str,
    /// UX-M2 audit sentence; {1} who, {3} step.
    pub audit_s_setup_applicable: &'static str,
    /// UX-X6: the bar while the connection is down.
    pub conn_reconnecting: &'static str,
    /// UX-X6: the bar while a send that failed is checked with the server.
    pub conn_checking: &'static str,
    /// UX-M4: the progress row's accessible name.
    pub closing_steps_label: &'static str,
    /// UX-M4 step 1.
    pub closing_step_bills: &'static str,
    /// UX-M4 step 1 settled.
    pub closing_step_bills_none: &'static str,
    /// UX-M4 step 1; {} = open bills.
    pub closing_step_bills_count: &'static str,
    /// UX-M4 step 2.
    pub closing_step_check: &'static str,
    /// UX-M4 step 3.
    pub closing_step_count: &'static str,
    /// UX-M4 step 4.
    pub closing_step_close: &'static str,
    /// UX-M4 step state.
    pub closing_step_done: &'static str,
    /// UX-M4 step state.
    pub closing_step_todo: &'static str,
    /// UX-M4 step state for the X-check.
    pub closing_step_optional: &'static str,
    /// UX-M4: opens the no-count reason.
    pub closing_no_count_summary: &'static str,
    /// UX-M4: the reason field's label.
    pub closing_no_count_reason: &'static str,
    /// UX-M4: under the reason field.
    pub closing_no_count_help: &'static str,
    /// UX-M4: the server refusal.
    pub closing_count_or_reason: &'static str,
    /// W4-46: refuses carry forward on a close without a count.
    pub closing_carry_needs_count: &'static str,
    /// UX-M4: stored note prefix; {} = reason.
    pub closing_uncounted_note: &'static str,
    /// UX-M4 audit sentence; {1} who, {2} date, {3} reason.
    pub audit_s_close_uncounted: &'static str,
    /// Order card Rail: the Reprint pill on the print-failed line when the order has one failed job.
    pub board_card_reprint: &'static str,
    /// Order card Rail: the preparation-time row label inside the details block.
    pub board_card_prep: &'static str,
    /// Order card Rail: the label of the card's details block.
    pub board_card_details: &'static str,
    /// Order card Rail: the count of item lines not shown on the card ({} is the count).
    pub board_card_more_lines: &'static str,
    /// Order card Rail: the print-state row label inside the details block.
    pub board_card_print: &'static str,
    /// Order card Rail: the print state when no print job of the order failed.
    pub board_card_print_ok: &'static str,
    /// Order card Rail: accessible name of the card's item list.
    pub board_card_items: &'static str,
    /// Orders board: the tab bar's accessible name.
    pub board_tabs_label: &'static str,
    /// Billing floor: the rearrange mode's Done button.
    pub billing_rearrange_done: &'static str,
    /// Billing floor: the rearrange mode's hint line.
    pub billing_rearrange_hint: &'static str,
    /// Billing floor: the rearrange save failure line.
    pub billing_rearrange_failed: &'static str,
    /// Billing list: settled card sub-line, {} = settled bill count.
    pub bill_settled_sub: &'static str,
    /// Billing: settled-today sub line for exactly one
    /// bill (singular form of bill_settled_sub).
    pub bill_settled_sub_one: &'static str,
    /// Billing list: a bill-requested session's wait,
    /// wrapping the shared age text ("waiting 1 h 05").
    pub billing_waiting: &'static str,
    /// Items list: active-items stat label.
    pub items_stat_active: &'static str,
    /// Items list: sold-out stat label.
    pub items_stat_sold_out: &'static str,
    /// Items list: categories stat label.
    pub items_stat_categories: &'static str,
    /// Items list: option-groups stat label.
    pub items_stat_option_groups: &'static str,
    /// Items page: page heading.
    pub items_heading: &'static str,
    /// Items page: new-item button.
    pub items_new_item: &'static str,
    /// Items page: the intro note under the heading.
    pub items_intro: &'static str,
    /// Items page: category combobox input placeholder.
    pub items_combobox_placeholder: &'static str,
    /// Items page: category combobox toggle label.
    pub items_combobox_open_label: &'static str,
    /// Items page: name search input placeholder.
    pub items_search_placeholder: &'static str,
    /// Items page: name search field label.
    pub items_filter_name_label: &'static str,
    /// Items page: filter submit button.
    pub items_filter_button: &'static str,
    /// Items page: photos toggle button.
    pub items_photos_button: &'static str,
    /// Items list: photo column header.
    pub items_col_photo: &'static str,
    /// Items list: name column header.
    pub items_col_name: &'static str,
    /// Items list: category column header.
    pub items_col_category: &'static str,
    /// Items list: tax column header.
    pub items_col_tax: &'static str,
    /// Items list: printer column header.
    pub items_col_printer: &'static str,
    /// Items list: status column header.
    pub items_col_status: &'static str,
    /// Items list: stock column header.
    pub items_col_stock: &'static str,
    /// Items list: stock-adjust column header.
    pub items_col_adjust_stock: &'static str,
    /// Items list: the empty state.
    pub items_empty: &'static str,
    /// Items list: pager previous link.
    pub items_pager_prev: &'static str,
    /// Items list: pager next link.
    pub items_pager_next: &'static str,
    /// Items list: pager label, {} = current page, {} = page count.
    pub items_page_text: &'static str,
    /// Items list: active status badge.
    pub items_status_active: &'static str,
    /// Items list: inactive status badge.
    pub items_status_inactive: &'static str,
    /// Items list: mark-sold-out button.
    pub items_mark_sold_out: &'static str,
    /// Items list: back-on-sale button.
    pub items_back_on_sale: &'static str,
    /// Items list: stock action "add".
    pub items_stock_add: &'static str,
    /// Items list: stock action "set".
    pub items_stock_set: &'static str,
    /// Items list: stock action "subtract".
    pub items_stock_subtract: &'static str,
    /// Items list: stock action "waste".
    pub items_stock_waste: &'static str,
    /// Items list: stock action "stop tracking".
    pub items_stock_stop_tracking: &'static str,
    /// Items list: stock action select label.
    pub items_stock_action_label: &'static str,
    /// Items list: stock quantity field label.
    pub items_stock_quantity_label: &'static str,
    /// Register slip: quantity stepper decrease button label.
    pub register_qty_decrease_label: &'static str,
    /// Register slip: quantity stepper increase button label.
    pub register_qty_increase_label: &'static str,
    /// Items list: stock reason field label.
    pub items_stock_reason_label: &'static str,
    /// Items list: stock reason input placeholder.
    pub items_stock_reason_placeholder: &'static str,
    /// Items list: stock adjust submit button.
    pub items_stock_adjust_button: &'static str,
    /// Items page: category filter's all-entry.
    pub items_filter_all_categories: &'static str,
    /// Items page: stock filter's all-entry.
    pub items_filter_all_stock: &'static str,
    /// Items page: stock filter's low entry.
    pub items_filter_low_stock: &'static str,
    /// Items page: stock filter's out entry.
    pub items_filter_out_of_stock: &'static str,
    /// Items page: stock filter's tracked entry.
    pub items_filter_tracked: &'static str,
    /// Items page: stock filter's untracked entry.
    pub items_filter_untracked: &'static str,
    /// Audit page: CSV export button.
    pub audit_export_csv: &'static str,
    /// Billing detail: receipt-preview link label.
    pub receipt_link: &'static str,
    /// Receipt preview: page title.
    pub receipt_title: &'static str,
    /// Receipt preview: print button.
    pub receipt_print: &'static str,
    /// Receipt preview: 80mm format toggle.
    pub receipt_80mm: &'static str,
    /// Receipt preview: A4 format toggle.
    pub receipt_a4: &'static str,
    /// Receipt preview: back link.
    pub receipt_back: &'static str,
    /// Orders board: active-tickets chip label.
    pub board_active: &'static str,
    /// Dashboard: kitchen-queue stat label.
    pub dash_kitchen_queue: &'static str,
    /// Dashboard: active-staff stat label.
    pub dash_active_staff: &'static str,
    /// Confirm sheet: the safe button (UX-X2).
    pub confirm_go_back: &'static str,
    /// Print cluster D: a counter print request when no counter printer is set up.
    pub msg_counter_printer_not_set_up: &'static str,
    /// Print cluster D: a reprint for a station with no printer set up.
    pub msg_station_printer_not_set_up: &'static str,
    /// UX-M7 audit: {1} who, {3} the table count.
    pub audit_s_regen_all: &'static str,
    /// Audit: table QR slips sent to a printer; {1} who, {3} how many.
    pub audit_s_print_qr: &'static str,
    /// UX-M7 audit: a refused regenerate-all post; {1} who.
    pub audit_s_regen_all_refused: &'static str,
    /// UX-M7: the panel's title.
    pub qr_all_title: &'static str,
    /// UX-M7: the warning; {} the branch name.
    pub qr_all_warning: &'static str,
    /// UX-M7 / UQ5-10: {1} tables, {2} with guests seated.
    pub qr_all_counts: &'static str,
    /// UX-M7: the typed confirmation's label.
    pub qr_all_confirm: &'static str,
    /// UX-M7: the run button.
    pub qr_all_button: &'static str,
    /// UX-M7: a typed name that does not match.
    pub qr_all_mismatch: &'static str,
    /// UX-M7 / UQ5-9: the 403 heading for a non-holder.
    pub qr_all_not_permitted: &'static str,
    /// UX-M7: the screen-only line on the all-tables sheet; {} the count.
    pub qr_all_sheet_head: &'static str,
    /// UX-M7: a double or stale submit.
    pub qr_all_stale: &'static str,
    /// UX-M7 / UQ5-9: the qr_reset permission's label.
    pub perm_qr_reset: &'static str,
    /// UX-M7 / UQ5-9: why the qr_reset row cannot be ticked.
    pub perm_qr_reset_help: &'static str,
    /// UX-G2 audit: {1} who, {2} the item, {3} the change.
    pub audit_s_item_tags: &'static str,
    /// UX-G2 audit: tags added; {} the labels.
    pub audit_tags_added: &'static str,
    /// UX-G2 audit: tags removed; {} the labels.
    pub audit_tags_removed: &'static str,
    /// UX-G2 audit: allergens checked.
    pub audit_tags_checked: &'static str,
    /// UX-G2 audit: allergens not checked.
    pub audit_tags_unchecked: &'static str,
    /// UX-G2 / UQ5-8: an unknown tag code in the items CSV; {} the code.
    pub csv_tags_unknown: &'static str,
    /// UX-G2 / UQ5-6: allergen tags without allergens_checked in the CSV.
    pub csv_tags_need_check: &'static str,
    /// UX-G2 tag: egg.
    pub tag_egg: &'static str,
    /// UX-G2 tag: milk.
    pub tag_milk: &'static str,
    /// UX-G2 tag: wheat.
    pub tag_wheat: &'static str,
    /// UX-G2 tag: buckwheat.
    pub tag_buckwheat: &'static str,
    /// UX-G2 tag: peanut.
    pub tag_peanut: &'static str,
    /// UX-G2 tag: shrimp.
    pub tag_shrimp: &'static str,
    /// UX-G2 tag: crab.
    pub tag_crab: &'static str,
    /// UX-G2 tag: walnut.
    pub tag_walnut: &'static str,
    /// UX-G2 tag: vegetarian.
    pub tag_vegetarian: &'static str,
    /// UX-G2 tag: spicy.
    pub tag_spicy: &'static str,
    /// UX-G2: the item form's tags section.
    pub item_tags_heading: &'static str,
    /// UX-G2: the allergen group legend.
    pub item_tags_allergens: &'static str,
    /// UX-G2: the dietary group legend.
    pub item_tags_dietary: &'static str,
    /// UX-G2 / UQ5-6: the checked tick.
    pub item_tags_checked: &'static str,
    /// UX-G2: help under the tags section.
    pub item_tags_help: &'static str,
    /// UX-G2 / UQ5-6: allergens ticked without the checked tick.
    pub item_tags_need_check: &'static str,
    /// UX-G2 / UQ5-2: the boxed row on the kitchen display; {} the allergens.
    pub kds_allergens: &'static str,
    /// UX-G3 call reason on the floor screens: water.
    pub call_reason_water: &'static str,
    /// UX-G3 call reason: cutlery.
    pub call_reason_cutlery: &'static str,
    /// UX-G3 call reason: a question.
    pub call_reason_question: &'static str,
    /// UX-G3 call reason: anything else.
    pub call_reason_other: &'static str,
    /// UX-G3: a call made before reasons existed.
    pub call_reason_none: &'static str,
    /// UX-G3: the reason column and label.
    pub ui_call_reason: &'static str,
    /// UX-C4: the split-evenly entry on the bill's payment panel.
    pub split_evenly: &'static str,
    /// UX-C4: the split count label.
    pub split_people: &'static str,
    /// UX-C4: the split stepper's minus button.
    pub split_fewer: &'static str,
    /// UX-C4: the split stepper's plus button.
    pub split_more: &'static str,
    /// UX-C4: one part button; {n} the part number, {amount} its yen.
    pub split_part: &'static str,
    /// UX-C4: a part already paid; {n} the part number, {amount} the yen paid.
    pub split_part_paid: &'static str,
    /// UX-C4: leaves the split helper.
    pub split_cancel: &'static str,
    /// UX-C4: under the parts.
    pub split_hint: &'static str,
    /// Print station name: kitchen.
    pub print_target_kitchen: &'static str,
    /// Print station name: counter.
    pub print_target_counter: &'static str,
    /// Print job kind: the order slip.
    pub print_kind_kitchen: &'static str,
    /// Print job kind: the receipt.
    pub print_kind_receipt: &'static str,
    /// Print job kind: a reprint.
    pub print_kind_reprint: &'static str,
    /// Print job kind: the refund slip.
    pub print_kind_refund: &'static str,
    /// Print job kind: the drawer opening.
    pub print_kind_drawer: &'static str,
    /// Print job kind: a report.
    pub print_kind_report: &'static str,
    /// Print job kind: a test print.
    pub print_kind_test: &'static str,
    /// Print job kind: the pre-payment bill slip.
    pub print_kind_bill: &'static str,
    /// Print job kind: a table's QR slip.
    pub print_kind_table_qr: &'static str,
    /// Print job kind: a guest's staff call slip.
    pub print_kind_staff_call: &'static str,
    /// Permission name: counter order entry.
    pub perm_order_update: &'static str,
    /// Permission name: billing.
    pub perm_billing: &'static str,
    /// Permission name: the orders board.
    pub perm_orders: &'static str,
    /// Permission name: the kitchen display.
    pub perm_kitchen: &'static str,
    /// Permission name: the service view.
    pub perm_service: &'static str,
    /// Permission name: menu management.
    pub perm_menu: &'static str,
    /// Permission name: tables and QR.
    pub perm_tables: &'static str,
    /// Permission name: shop content.
    pub perm_content: &'static str,
    /// Permission name: sales reports.
    pub perm_reports: &'static str,
    /// Permission name: register closing, cash and refunds.
    pub perm_register_admin: &'static str,
    /// Permission name: settings and staff accounts.
    pub perm_settings: &'static str,
    /// Role name.
    pub role_super_admin: &'static str,
    /// Role name.
    pub role_owner: &'static str,
    /// Role name.
    pub role_branch_manager: &'static str,
    /// Role name.
    pub role_administrator: &'static str,
    /// Role name.
    pub role_cashier: &'static str,
    /// Role name.
    pub role_kitchen: &'static str,
    /// Role name.
    pub role_service: &'static str,
    /// The account list's role when the grants were ticked by hand.
    pub role_custom: &'static str,
    /// A permission refusal; {} is the permission's name.
    pub msg_no_permission: &'static str,
    /// The orders board's refusal.
    pub msg_orders_board_forbidden: &'static str,
    /// The closing page's order count line: total, dine-in, takeout, counter-entered.
    pub register_orders_summary: &'static str,
    /// Category sales: lines whose item or category is gone.
    pub report_uncategorised: &'static str,
    /// UX-X1: the 403 message for the kitchen display.
    pub msg_kitchen_forbidden: &'static str,
    /// UX-X1: the 403 message for the service view.
    pub msg_service_forbidden: &'static str,
    /// UX-M9: the card sales figure name.
    pub report_card_sales: &'static str,
    /// UX-M9: the ⓘ button's name; {} is the figure.
    pub report_info_about: &'static str,
    /// UX-M9: the gross sales note.
    pub report_note_gross: &'static str,
    /// UX-M9: the refunds note.
    pub report_note_refunds: &'static str,
    /// UX-M9: the voids note.
    pub report_note_voids: &'static str,
    /// UX-M9: the net sales note.
    pub report_note_net: &'static str,
    /// UX-M9: the average spend note.
    pub report_note_average: &'static str,
    /// UX-M9: the orders vs payments note.
    pub report_note_ledgers: &'static str,
    /// UX-M9: the payment method note.
    pub report_note_methods: &'static str,
    /// UX-M9: the tax by rate note.
    pub report_note_tax: &'static str,
    /// UX-M9: the order counts note.
    pub report_note_orders: &'static str,
    /// UX-M9: the register closing note.
    pub report_note_closing: &'static str,
    /// UX-M9: a closed date that still matches.
    pub report_close_matches: &'static str,
    /// UX-M9: a closed date with later changes.
    pub report_close_changed: &'static str,
    /// UX-M9: what to do about a change after the close.
    pub report_close_changed_note: &'static str,
    /// UX-M9: column, the figure.
    pub report_close_col_figure: &'static str,
    /// UX-M9: column, the certified value.
    pub report_close_col_certified: &'static str,
    /// UX-M9: column, the live value.
    pub report_close_col_live: &'static str,
    /// UX-M9: link to the audit log for the date.
    pub report_close_audit_link: &'static str,
    /// UX-M8 audit: the actor of an entry with no staff member.
    pub audit_system: &'static str,
    /// UX-M8 audit: a sentence followed by its stored detail.
    pub audit_with_detail: &'static str,
    /// UX-M8 audit: a quoted name.
    pub audit_quote: &'static str,
    /// UX-M8 audit: the separator between listed words.
    pub audit_list_sep: &'static str,
    /// UX-M8 audit: the item target by name.
    pub audit_t_item: &'static str,
    /// UX-M8 audit: the item target by number.
    pub audit_t_item_id: &'static str,
    /// UX-M8 audit: the category target by name.
    pub audit_t_category: &'static str,
    /// UX-M8 audit: the category target by number.
    pub audit_t_category_id: &'static str,
    /// UX-M8 audit: the table target by name.
    pub audit_t_table: &'static str,
    /// UX-M8 audit: the table target by number.
    pub audit_t_table_id: &'static str,
    /// UX-M8 audit: the bill target by name.
    pub audit_t_bill: &'static str,
    /// UX-M8 audit: the bill target by number.
    pub audit_t_bill_id: &'static str,
    /// UX-M8 audit: the staff target by name.
    pub audit_t_staff: &'static str,
    /// UX-M8 audit: the staff target by number.
    pub audit_t_staff_id: &'static str,
    /// UX-M8 audit: the branch target by name.
    pub audit_t_branch: &'static str,
    /// UX-M8 audit: the branch target by number.
    pub audit_t_branch_id: &'static str,
    /// UX-M8 audit: the group target by name.
    pub audit_t_group: &'static str,
    /// UX-M8 audit: the group target by number.
    pub audit_t_group_id: &'static str,
    /// UX-M8 audit: the notice target by name.
    pub audit_t_notice: &'static str,
    /// UX-M8 audit: the notice target by number.
    pub audit_t_notice_id: &'static str,
    /// UX-M8 audit: the page target by name.
    pub audit_t_page: &'static str,
    /// UX-M8 audit: the page target by number.
    pub audit_t_page_id: &'static str,
    /// UX-M8 audit: the held target by name.
    pub audit_t_held: &'static str,
    /// UX-M8 audit: the held target by number.
    pub audit_t_held_id: &'static str,
    /// UX-M8 audit: order #{}
    pub audit_t_order: &'static str,
    /// UX-M8 audit: print job #{}
    pub audit_t_print_job: &'static str,
    /// UX-M8 audit: call #{}
    pub audit_t_call: &'static str,
    /// UX-M8 audit: the call from Table {}
    pub audit_t_call_table: &'static str,
    /// UX-M8 audit: {1}, received {2}, change {3}
    pub audit_pay_cash_detail: &'static str,
    /// UX-M8 audit: expected {1}, counted {2}, difference {3}
    pub audit_figures: &'static str,
    /// UX-M8 audit: {1}% ({2})
    pub audit_percent_yen: &'static str,
    /// UX-M8 audit: set to {}
    pub audit_stock_set: &'static str,
    /// UX-M8 audit: +{1}, now {2}
    pub audit_stock_added: &'static str,
    /// UX-M8 audit: −{1}, now {2}
    pub audit_stock_removed: &'static str,
    /// UX-M8 audit: {1} wasted, now {2}
    pub audit_stock_wasted: &'static str,
    /// UX-M8 audit: “{1}” {2} ×{3}
    pub audit_custom_item: &'static str,
    /// UX-M8 audit: dine-in (10%)
    pub audit_tax_eat_in: &'static str,
    /// UX-M8 audit: takeout (8%)
    pub audit_tax_takeout: &'static str,
    /// UX-M8 audit: kitchen
    pub audit_station_kitchen: &'static str,
    /// UX-M8 audit: counter
    pub audit_station_counter: &'static str,
    /// UX-M8 audit: a staff change word (profile).
    pub audit_staff_profile: &'static str,
    /// UX-M8 audit: a staff change word (permissions).
    pub audit_staff_permissions: &'static str,
    /// UX-M8 audit: a staff change word (role).
    pub audit_staff_role: &'static str,
    /// UX-M8 audit: a staff change word (branches).
    pub audit_staff_branches: &'static str,
    /// UX-M8 audit: a staff change word (language).
    pub audit_staff_language: &'static str,
    /// UX-M8 audit: a staff change word (password reset).
    pub audit_staff_password: &'static str,
    /// UX-M8 audit: a staff change word (activated).
    pub audit_staff_activated: &'static str,
    /// UX-M8 audit: a staff change word (deactivated).
    pub audit_staff_deactivated: &'static str,
    /// UX-M8 audit: {1} took a cash payment on {2} — {3}
    pub audit_s_pay_cash: &'static str,
    /// UX-M8 audit: {1} took a card payment on {2} — {3}
    pub audit_s_pay_card: &'static str,
    /// UX-M8 audit: {1} set a bill discount on {2} — {3}
    pub audit_s_bill_discount: &'static str,
    /// UX-M8 audit: {1} cleared the bill discount on {2}
    pub audit_s_bill_discount_cleared: &'static str,
    /// UX-M8 audit: {1} set a line discount — {3}
    pub audit_s_line_discount: &'static str,
    /// UX-M8 audit: {1} cleared a line discount
    pub audit_s_line_discount_cleared: &'static str,
    /// UX-M8 audit: {1} started billing for {2}
    pub audit_s_billing_start: &'static str,
    /// UX-M8 audit: {1} unlocked {2}
    pub audit_s_billing_unlock: &'static str,
    /// UX-M8 audit: {1} closed {2} with nothing to pay
    pub audit_s_billing_zero_close: &'static str,
    /// UX-M8 audit: {1} added {2}
    pub audit_s_added: &'static str,
    /// UX-M8 audit: {1} updated {2}
    pub audit_s_updated: &'static str,
    /// UX-M8 audit: {1} deleted {2}
    pub audit_s_deleted: &'static str,
    /// UX-M8 audit: {1} activated {2}
    pub audit_s_activated: &'static str,
    /// UX-M8 audit: {1} deactivated {2}
    pub audit_s_deactivated: &'static str,
    /// UX-M8 audit: {1} was refused a switch to {2}
    pub audit_s_switch_refused: &'static str,
    /// UX-M8 audit: {2} expired at the day change
    pub audit_s_call_expire: &'static str,
    /// UX-M8 audit: {1} added the custom item {3} to a slip
    pub audit_s_custom_item: &'static str,
    /// UX-M8 audit: {1} discarded {2}
    pub audit_s_draft_delete: &'static str,
    /// UX-M8 audit: {1} held {2}
    pub audit_s_hold: &'static str,
    /// UX-M8 audit: {1} entered takeout {2}
    pub audit_s_place_takeout: &'static str,
    /// UX-M8 audit: {1} entered takeout {2}, paid at the counter
    pub audit_s_place_takeout_paid: &'static str,
    /// UX-M8 audit: {1} entered {2} for a table
    pub audit_s_place_dine_in: &'static str,
    /// UX-M8 audit: {1} entered {2}
    pub audit_s_place: &'static str,
    /// UX-M8 audit: The business day rolled over: {1} bills closed, {2} calls expired, {3} held rece
    pub audit_s_day_rollover: &'static str,
    /// UX-M8 audit: {1} imported items from CSV: {2} new, {3} updated
    pub audit_s_csv_import_items: &'static str,
    /// UX-M8 audit: {1} imported categories from CSV: {2} new, {3} updated
    pub audit_s_csv_import_categories: &'static str,
    /// UX-M8 audit: {1} activated {3} items at once
    pub audit_s_bulk_activate: &'static str,
    /// UX-M8 audit: {1} deactivated {3} items at once
    pub audit_s_bulk_deactivate: &'static str,
    /// UX-M8 audit: {1} changed the price of {3} items by {2}
    pub audit_s_bulk_price: &'static str,
    /// UX-M8 audit: {1} quick-registered {2}
    pub audit_s_quick_register: &'static str,
    /// UX-M8 audit: {1} uploaded a photo for {2}
    pub audit_s_image: &'static str,
    /// UX-M8 audit: {1} removed the photo of {2}
    pub audit_s_image_remove: &'static str,
    /// UX-M8 audit: {1} attached {3} to {2}
    pub audit_s_option_attach: &'static str,
    /// UX-M8 audit: {1} detached {3} from {2}
    pub audit_s_option_detach: &'static str,
    /// UX-M8 audit: {1} reordered the options of {2}
    pub audit_s_option_reorder: &'static str,
    /// UX-M8 audit: {1} made {3} required on {2}
    pub audit_s_option_required: &'static str,
    /// UX-M8 audit: {1} made {3} optional on {2}
    pub audit_s_option_optional: &'static str,
    /// UX-M8 audit: {1} marked {2} sold out
    pub audit_s_sold_out: &'static str,
    /// UX-M8 audit: {1} put {2} back on sale
    pub audit_s_back_on_sale: &'static str,
    /// UX-M8 audit: {1} adjusted the stock of {2} — {3}
    pub audit_s_stock_adjust: &'static str,
    /// UX-M8 audit: {1} added the choice {3} to {2}
    pub audit_s_value_create: &'static str,
    /// UX-M8 audit: {1} deleted a choice from {2}
    pub audit_s_value_delete: &'static str,
    /// UX-M8 audit: {1} moved {2} to {3}
    pub audit_s_order_advance: &'static str,
    /// UX-M8 audit: {1} cancelled {2}
    pub audit_s_order_cancel: &'static str,
    /// The Cancel button beside a dish.
    pub cancel_dish: &'static str,
    /// That button's spoken name; {} the dish.
    pub cancel_dish_label: &'static str,
    /// Confirm: cancel one dish; {} its name.
    pub confirm_cancel_dish: &'static str,
    /// Confirm: what cancelling a dish does.
    pub confirm_cancel_dish_detail: &'static str,
    /// Confirm: the button that cancels the dish.
    pub confirm_cancel_dish_action: &'static str,
    /// Confirm: how many portions to cancel.
    pub cancel_how_many: &'static str,
    /// Confirm: the reason for a dish.
    pub cancel_reason_optional: &'static str,
    /// Audit: one dish of an order cancelled; {1} who, {2} the order.
    pub audit_s_order_line_cancel: &'static str,
    /// Refusal: the order changed since the page was shown; {} its number.
    pub msg_order_changed_choose_again: &'static str,
    /// UX-M8 audit: {1} removed {2} from the bill
    pub audit_s_order_comp: &'static str,
    /// UX-M8 audit: {1} marked {2} urgent
    pub audit_s_order_urgent: &'static str,
    /// UX-M8 audit: {1} set {2} back to normal
    pub audit_s_order_normal: &'static str,
    /// UX-M8 audit: {1} changed a line's tax to {3}
    pub audit_s_tax_kind: &'static str,
    /// UX-M8 audit: {1} dismissed the failed {2}
    pub audit_s_print_dismiss: &'static str,
    /// UX-M8 audit: {1} saved the printer settings
    pub audit_s_printers_save: &'static str,
    /// UX-M8 audit: {1} reprinted {3}
    pub audit_s_print_reprint: &'static str,
    /// UX-M8 audit: {1} sent a test print to the {3} printer
    pub audit_s_print_test: &'static str,
    /// UX-M8 audit: {1} refunded {3} on {2}
    pub audit_s_refund_return: &'static str,
    /// UX-M8 audit: {1} voided {2}
    pub audit_s_refund_void: &'static str,
    /// UX-M8 audit: {1} put {3} into the drawer
    pub audit_s_cash_in: &'static str,
    /// UX-M8 audit: {1} took {3} out of the drawer
    pub audit_s_cash_out: &'static str,
    /// UX-M8 audit: {1} ran the check (X) for {2} — {3}
    pub audit_s_register_check: &'static str,
    /// UX-M8 audit: {1} closed the day (Z) for {2} — {3}
    pub audit_s_register_close: &'static str,
    /// UX-M8 audit: {1} opened the cash drawer
    pub audit_s_drawer_open: &'static str,
    /// UX-M8 audit: {1} set the opening float for {2} to {3}
    pub audit_s_float_set: &'static str,
    /// UX-M8 audit: {1} printed the closing report
    pub audit_s_report_print: &'static str,
    /// UX-M8 audit: {1} updated the shop profile
    pub audit_s_shop_profile: &'static str,
    /// UX-M8 audit: {1} updated {2} — {3}
    pub audit_s_staff_update: &'static str,
    /// UX-M8 audit: {1} reset the password of {2}
    pub audit_s_password_reset: &'static str,
    /// UX-M8 audit: {1} answered {2}
    pub audit_s_call_resolve: &'static str,
    /// UX-M8 audit: {1} registered {2}
    pub audit_s_staff_create: &'static str,
    /// UX-M8 audit: {1} signed in
    pub audit_s_login: &'static str,
    /// UX-M8 audit: {1} signed out
    pub audit_s_logout: &'static str,
    /// UX-M8 audit: Failed sign-in for {3}
    pub audit_s_login_failed: &'static str,
    /// UX-M8 audit: {1} changed their own password
    pub audit_s_password_change: &'static str,
    /// UX-M8 audit: {1} ended a session of {2}
    pub audit_s_session_revoke: &'static str,
    /// UX-M8 audit: {1} renamed a table to {3}
    pub audit_s_table_rename: &'static str,
    /// UX-M8 audit: {1} issued a new QR code for {2}
    pub audit_s_token_regenerate: &'static str,
    /// UX-X1: the combobox's empty list line.
    pub js_no_matching_items: &'static str,
    /// UX-X1: the styled select's filter field name.
    pub js_filter_options: &'static str,
    /// UX-X1: the audit log intro note.
    pub ui_audit_intro: &'static str,
    /// UX-X1 message: an order with a captured payment cannot be cancelled; {} is the order id.
    pub msg_order_captured_no_cancel: &'static str,
    /// UX-X1 message: a discount cannot change once a payment exists.
    pub msg_discount_after_payment: &'static str,
    /// A payment refused because today's business day is closed.
    pub msg_day_closed_no_payment: &'static str,
    /// A payment refused because the balance moved; {} is the balance now.
    pub msg_bill_balance_changed: &'static str,
    /// A payment refused because the typed discount was never applied.
    pub msg_discount_not_saved: &'static str,
    /// A discount value typed with no kind chosen.
    pub msg_choose_discount_kind: &'static str,
    /// An amount received that cannot be read.
    pub pay_tendered_invalid: &'static str,
    /// A return refused because a quantity cannot be read.
    pub msg_return_quantity_unreadable: &'static str,
    /// A recorded return; {} is the amount refunded.
    pub msg_return_recorded: &'static str,
    /// Confirm: an item return; {} is the number of units.
    pub confirm_return: &'static str,
    /// Confirm: what an item return does.
    pub confirm_return_detail: &'static str,
    /// Confirm: the item return action.
    pub confirm_return_action: &'static str,
    /// Bill summary: the sales at one tax rate; {} is the rate.
    pub ui_rate_items: &'static str,
    /// Payment status: started, not settled.
    pub pay_status_pending: &'static str,
    /// Payment status: money taken.
    pub pay_status_captured: &'static str,
    /// Payment status: refused.
    pub pay_status_failed: &'static str,
    /// Payment status: given up before it was taken.
    pub pay_status_cancelled: &'static str,
    /// UX-X1 message: Edit Staff
    pub msg_edit_staff: &'static str,
    /// UX-X1 message: Custom (individual permissions)
    pub msg_custom_individual_permissions: &'static str,
    /// UX-X1 message: Staff accounts are not permitted
    pub msg_staff_accounts_are_not_permitted: &'static str,
    /// UX-X1 message: Active
    pub msg_active: &'static str,
    /// UX-X1 message: Inactive
    pub msg_inactive: &'static str,
    /// UX-X1 message: Never
    pub msg_never: &'static str,
    /// UX-X1 message: Register Staff
    pub msg_register_staff: &'static str,
    /// UX-X1 message: Staff #{}
    pub msg_staff: &'static str,
    /// UX-X1 message: That session no longer exists.
    pub msg_that_session_no_longer_exists: &'static str,
    /// UX-X1 message: You cannot revoke your own current session. Use Log out instead.
    pub msg_you_cannot_revoke_your_own: &'static str,
    /// UX-X1 message: That session is not a staff session and cannot be revoked here.
    pub msg_that_session_is_not_a: &'static str,
    /// UX-X1 message: Session revoked.
    pub msg_session_revoked: &'static str,
    /// UX-X1 message: Orders
    pub msg_orders: &'static str,
    /// UX-X1 message: Billing
    pub msg_billing: &'static str,
    /// UX-X1 message: Counter entry
    pub msg_counter_entry: &'static str,
    /// UX-X1 message: Menu items
    pub msg_menu_items: &'static str,
    /// UX-X1 message: Categories
    pub msg_categories: &'static str,
    /// UX-X1 message: Register
    pub msg_register: &'static str,
    /// UX-X1 message: Staff accounts
    pub msg_staff_accounts: &'static str,
    /// UX-X1 message: Branches
    pub msg_branches: &'static str,
    /// UX-X1 message: Tables
    pub msg_tables: &'static str,
    /// UX-X1 message: Content pages
    pub msg_content_pages: &'static str,
    /// UX-X1 message: Printing
    pub msg_printing: &'static str,
    /// UX-X1 message: Anyone
    pub msg_anyone: &'static str,
    /// UX-X1 message: All actions
    pub msg_all_actions: &'static str,
    /// UX-X1 message: Billing is not permitted
    pub msg_billing_is_not_permitted: &'static str,
    /// UX-X1 message: Paying at register - {1} due at the register (chosen {2})
    pub msg_paying_at_register_due_at: &'static str,
    /// UX-X1 message: Paying at register (chosen {})
    pub msg_paying_at_register_chosen: &'static str,
    /// UX-X1 message: Only captured payments can be refunded.
    pub msg_only_captured_payments_can_be: &'static str,
    /// UX-X1 message: Fully refunded.
    pub msg_fully_refunded: &'static str,
    /// UX-X1 message: Tendered {}
    pub msg_tendered: &'static str,
    /// UX-X1 message:  · Change {}
    pub msg_change: &'static str,
    /// UX-X1 message: The receipt can be reprinted once the session is closed.
    pub msg_the_receipt_can_be_reprinted: &'static str,
    /// UX-X1 message: No receipt was printed for this session.
    pub msg_no_receipt_was_printed_for: &'static str,
    /// UX-X1 message: Receipt reprint queued at the counter printer.
    pub msg_receipt_reprint_queued_at_the: &'static str,
    /// Notice: a bill slip went to the counter printer.
    pub msg_bill_slip_queued: &'static str,
    /// Notice: table QR slips went to a printer ({} = count).
    pub msg_qr_print_queued: &'static str,
    /// Refusal: the QR print ticket's links are no longer held.
    pub msg_qr_link_not_held: &'static str,
    /// Notice: a formal receipt went to the counter printer.
    pub msg_formal_receipt_queued: &'static str,
    /// Refusal: a formal receipt needs a settled bill.
    pub msg_formal_not_settled: &'static str,
    /// UX-X1 message: Cash payment recorded. Change to return: {}
    pub msg_cash_payment_recorded_change_to: &'static str,
    /// UX-X1 message: Payment recorded.
    pub msg_payment_recorded: &'static str,
    /// UX-X1 message: Refunds need the register admin permission (Register closing, cash & refunds).
    pub msg_refunds_need_the_register_admin: &'static str,
    /// UX-X1 message: Discounts need the counter order entry permission.
    pub msg_discounts_need_the_counter_order: &'static str,
    /// UX-X1 message: Discount saved.
    pub msg_discount_saved: &'static str,
    /// UX-X1 message: Choose the payment the money goes back through.
    pub msg_choose_the_payment_the_money: &'static str,
    /// UX-X1 message: Branches are not permitted
    pub msg_branches_are_not_permitted: &'static str,
    /// UX-X1 message: Edit Branch
    pub msg_edit_branch: &'static str,
    /// UX-X1 message: New Branch
    pub msg_new_branch: &'static str,
    /// UX-X1 message: Menu management is not permitted
    pub msg_menu_management_is_not_permitted: &'static str,
    /// UX-X1 message: Edit Category
    pub msg_edit_category: &'static str,
    /// UX-X1 message: New Category
    pub msg_new_category: &'static str,
    /// UX-X1 message: Edit Notice
    pub msg_edit_notice: &'static str,
    /// UX-X1 message: Edit Page
    pub msg_edit_page: &'static str,
    /// UX-X1 message: Published
    pub msg_published: &'static str,
    /// UX-X1 message: Hidden
    pub msg_hidden: &'static str,
    /// UX-X1 message: Draft
    pub msg_draft: &'static str,
    /// UX-X1 message: Enter the business-day changeover time as HH:MM.
    pub msg_enter_the_business_day_changeover: &'static str,
    /// UX-X1 message: Shop content is not permitted
    pub msg_shop_content_is_not_permitted: &'static str,
    /// UX-X1 message: New Notice
    pub msg_new_notice: &'static str,
    /// UX-X1 message: New Page
    pub msg_new_page: &'static str,
    /// UX-X1 message: Counter entry is not permitted
    pub msg_counter_entry_is_not_permitted: &'static str,
    /// UX-X1 message: That item is not available (sold out or inactive).
    pub msg_that_item_is_not_available: &'static str,
    /// UX-X1 message: Choose one option in every option group.
    pub msg_choose_one_option_in_every: &'static str,
    /// UX-X1 message: Choose at least {1} options in “{2}”.
    pub msg_choose_at_least_options_in: &'static str,
    /// UX-X1 message: Choose no more than {1} options in “{2}”.
    pub msg_choose_no_more_than_options: &'static str,
    /// UX-X1 message: Quantity must be between 1 and 20.
    pub msg_quantity_must_be_between_1: &'static str,
    /// UX-X1 message: The order is empty — add at least one item first.
    pub msg_the_order_is_empty_add: &'static str,
    /// UX-X1 message: That table is not in use — choose another table.
    pub msg_that_table_is_not_in: &'static str,
    /// UX-X1 message: That table no longer exists — choose another table.
    pub msg_that_table_no_longer_exists: &'static str,
    /// UX-X1 message: Table {}
    pub msg_table: &'static str,
    /// UX-X1 message: Takeout order #{1} placed — pickup number {2}. It is on the orders board.
    pub msg_takeout_order_placed_pickup_number: &'static str,
    /// UX-X1 message: Order #{} placed. It is on the orders board.
    pub msg_order_placed_it_is_on: &'static str,
    /// UX-X1 message: Open
    pub msg_open: &'static str,
    /// UX-X1 message: Bill requested (frozen)
    pub msg_bill_requested_frozen: &'static str,
    /// UX-X1 message: Discount −{}
    pub msg_discount: &'static str,
    /// UX-X1 message: Reduced rate (8%) applies
    pub msg_reduced_rate_8_applies: &'static str,
    /// UX-X1 message: Standard rate (10%)
    pub msg_standard_rate_10: &'static str,
    /// UX-X1 message: Already on this slip: ×{}
    pub msg_already_on_this_slip: &'static str,
    /// UX-X1 message: Enter the customer's name (up to 50 characters).
    pub msg_enter_the_customer_s_name: &'static str,
    /// UX-X1 message: Enter a valid phone number (10–11 digits, starting with 0).
    pub msg_enter_a_valid_phone_number: &'static str,
    /// UX-X1 message: A percent discount must be between 1 and 100.
    pub msg_a_percent_discount_must_be: &'static str,
    /// UX-X1 message: Enter a discount value over 0, or leave the discount blank.
    pub msg_enter_a_discount_value_over: &'static str,
    /// UX-X1 message: That line is no longer in the cart.
    pub msg_that_line_is_no_longer: &'static str,
    /// UX-X1 message: Enter a yen discount over 0.
    pub msg_enter_a_yen_discount_over: &'static str,
    /// UX-X1 message: Enter a percent discount between 1 and 100.
    pub msg_enter_a_percent_discount_between: &'static str,
    /// UX-X1 message: Unknown discount kind.
    pub msg_unknown_discount_kind: &'static str,
    /// UX-X1 message: Unknown tax kind.
    pub msg_unknown_tax_kind: &'static str,
    /// UX-X1 message: Enter a name for the custom item (up to 50 characters).
    pub msg_enter_a_name_for_the: &'static str,
    /// UX-X1 message: Enter a price between ¥1 and ¥999,999.
    pub msg_enter_a_price_between_1: &'static str,
    /// UX-X1 message: Choose the tax class.
    pub msg_choose_the_tax_class: &'static str,
    /// UX-X1 message: Kitchen
    pub msg_kitchen: &'static str,
    /// UX-X1 message: Counter
    pub msg_counter: &'static str,
    /// UX-X1 message: None
    pub msg_none: &'static str,
    /// UX-X1 message: Popular
    pub msg_popular: &'static str,
    /// UX-X1 message: Recommended
    pub msg_recommended: &'static str,
    /// UX-X1 message: New Item
    pub msg_new_item: &'static str,
    /// UX-X1 message: Not tracked
    pub msg_not_tracked: &'static str,
    /// UX-X1 message: Edit Item
    pub msg_edit_item: &'static str,
    /// UX-X1 message: Choose a stock action.
    pub msg_choose_a_stock_action: &'static str,
    /// UX-X1 message: Quantity must be a whole number.
    pub msg_quantity_must_be_a_whole: &'static str,
    /// UX-X1 message: Kitchen display
    pub msg_kitchen_display: &'static str,
    /// UX-X1 message: Applied: {} item(s) changed.
    pub msg_applied_item_s_changed: &'static str,
    /// UX-X1 message: Activate items
    pub msg_activate_items: &'static str,
    /// UX-X1 message: Deactivate items
    pub msg_deactivate_items: &'static str,
    /// UX-X1 message: Adjust prices by {}%
    pub msg_adjust_prices_by: &'static str,
    /// UX-X1 message: Adjust prices by {} yen
    pub msg_adjust_prices_by_yen: &'static str,
    /// UX-X1 message: Choose a CSV file.
    pub msg_choose_a_csv_file: &'static str,
    /// UX-X1 message: The file is too large (2 MB maximum).
    pub msg_the_file_is_too_large: &'static str,
    /// UX-X1 message: Multi
    pub msg_multi: &'static str,
    /// UX-X1 message: Single
    pub msg_single: &'static str,
    /// UX-X1 message: Edit Option Group
    pub msg_edit_option_group: &'static str,
    /// UX-X1 message: New Option Group
    pub msg_new_option_group: &'static str,
    /// UX-X1 message: Start cooking
    pub msg_start_cooking: &'static str,
    /// UX-X1 message: Mark served
    pub msg_mark_served: &'static str,
    /// UX-X1 message: Mark ready
    pub msg_mark_ready: &'static str,
    /// UX-X1 message: Mark picked up
    pub msg_mark_picked_up: &'static str,
    /// UX-X1 message: Advance
    pub msg_advance: &'static str,
    /// UX-X1 message: The orders board is not permitted
    pub msg_the_orders_board_is_not: &'static str,
    /// UX-X1 message: All tables
    pub msg_all_tables: &'static str,
    /// UX-X1 message: Order #{1} cannot move from {2} to {3}.
    pub msg_order_cannot_move_from_to: &'static str,
    /// UX-X1 message: Choose how the customer paid (cash or card) before marking the order picked up.
    pub msg_choose_how_the_customer_paid: &'static str,
    /// UX-X1 message: Enter the tendered amount for a cash pickup payment.
    pub msg_enter_the_tendered_amount_for: &'static str,
    /// UX-X1 message: Tendered {1} is short of the {2} due.
    pub msg_tendered_is_short_of_the: &'static str,
    /// Pickup payment: a tendered amount that cannot be read.
    pub msg_tendered_not_an_amount: &'static str,
    /// UX-X1 message: Order #{1} has already moved from {2}; reload the board.
    pub msg_order_has_already_moved_from: &'static str,
    /// Order advance: a second step straight after the first ({1} order, {2} status).
    pub msg_order_just_moved: &'static str,
    /// Order cancel: the order is ready or served ({1} order, {2} status).
    pub msg_order_too_late_to_cancel: &'static str,
    /// UX-X1 message: A cancellation needs a reason.
    pub msg_a_cancellation_needs_a_reason: &'static str,
    /// UX-X1 message: Order #{1} in status {2} cannot be cancelled.
    pub msg_order_in_status_cannot_be: &'static str,
    /// UX-X1 message: Order #{} is on a frozen bill; unlock the bill before cancelling it.
    pub msg_order_is_on_a_frozen: &'static str,
    /// UX-X1 message: Order #{} is on a closed bill and can no longer be cancelled.
    pub msg_order_is_on_a_closed: &'static str,
    /// UX-X1 message: That staff call is not on this board.
    pub msg_that_staff_call_is_not: &'static str,
    /// UX-X1 message: Unknown priority {}.
    pub msg_unknown_priority: &'static str,
    /// UX-X1 message: Order #{} no longer exists.
    pub msg_order_no_longer_exists: &'static str,
    /// UX-X1 message: Printer setup is not permitted
    pub msg_printer_setup_is_not_permitted: &'static str,
    /// UX-X1 message: Setup page
    pub msg_setup_page: &'static str,
    /// UX-X1 message: Config file
    pub msg_config_file: &'static str,
    /// UX-X1 message: TCP (the app pushes jobs to the printer)
    pub msg_tcp_the_app_pushes_jobs: &'static str,
    /// UX-X1 message: CloudPRNT (the printer polls the app)
    pub msg_cloudprnt_the_printer_polls_the: &'static str,
    /// UX-X1 message: ESC/POS (Epson TM series)
    pub msg_esc_pos_epson_tm_series: &'static str,
    /// UX-X1 message: StarPRNT (Star mC-Print series)
    pub msg_starprnt_star_mc_print_series: &'static str,
    /// UX-X1 message: This station has its own CloudPRNT login
    pub msg_this_station_has_its_own: &'static str,
    /// UX-X1 message: Station login half set — the shared login stays in force
    pub msg_station_login_half_set_the: &'static str,
    /// UX-X1 message: Uses the shared CloudPRNT login below
    pub msg_uses_the_shared_cloudprnt_login: &'static str,
    /// UX-X1 message: Set for this station (hidden — type a new one to replace it)
    pub msg_set_for_this_station_hidden: &'static str,
    /// UX-X1 message: Not set for this station
    pub msg_not_set_for_this_station: &'static str,
    /// UX-X1 message: Set on this page (hidden — type a new one to replace it)
    pub msg_set_on_this_page_hidden: &'static str,
    /// UX-X1 message: Set in the server environment (hidden)
    pub msg_set_in_the_server_environment: &'static str,
    /// UX-X1 message: Not set — CloudPRNT stays closed until one is
    pub msg_not_set_cloudprnt_stays_closed: &'static str,
    /// UX-X1 message: Kitchen printer
    pub msg_kitchen_printer: &'static str,
    /// UX-X1 message: Counter printer
    pub msg_counter_printer: &'static str,
    /// UX-X1 message: Register administration is not permitted
    pub msg_register_administration_is_not_permitted: &'static str,
    /// UX-X1 message: Enter the amount as a whole number of yen.
    pub msg_enter_the_amount_as_a: &'static str,
    /// UX-X1 message: The input was refused.
    pub msg_the_input_was_refused: &'static str,
    /// UX-X1 message: Not set
    pub msg_not_set: &'static str,
    /// UX-X1 message: Float
    pub msg_float: &'static str,
    /// App review: Carried forward from the {} closing
    pub msg_carried_forward_from: &'static str,
    /// UX-X1 message: Cash in
    pub msg_cash_in: &'static str,
    /// UX-X1 message: Cash out
    pub msg_cash_out: &'static str,
    /// UX-X1 message: Float saved.
    pub msg_float_saved: &'static str,
    /// UX-X1 message: Cash in recorded.
    pub msg_cash_in_recorded: &'static str,
    /// UX-X1 message: Cash out recorded.
    pub msg_cash_out_recorded: &'static str,
    /// UX-X1 message: Drawer kick queued.
    pub msg_drawer_kick_queued: &'static str,
    /// UX-X1 message: Denomination counts must be whole numbers.
    pub msg_denomination_counts_must_be_whole: &'static str,
    /// UX-X1 message: Denomination counts cannot be negative.
    pub msg_denomination_counts_cannot_be_negative: &'static str,
    /// UX-X1 message: Enter the counted amount — by denomination, or as a single total.
    pub msg_enter_the_counted_amount_by: &'static str,
    /// UX-X1 message: The business date is invalid.
    pub msg_the_business_date_is_invalid: &'static str,
    /// UX-X1 message: Close (Z)
    pub msg_close_z: &'static str,
    /// UX-X1 message: Check (X)
    pub msg_check_x: &'static str,
    /// UX-X1 message: Check recorded: expected {1}, counted {2}, difference {3}.
    pub msg_check_recorded_expected_counted_difference: &'static str,
    /// UX-X1 message: Day closed: expected {1}, counted {2}, difference {3}.
    pub msg_day_closed_expected_counted_difference: &'static str,
    /// UX-X1 message: That closing record is not on this page.
    pub msg_that_closing_record_is_not: &'static str,
    /// UX-X1 message: Report print queued.
    pub msg_report_print_queued: &'static str,
    /// UX-X1 message: Sales reports are not permitted
    pub msg_sales_reports_are_not_permitted: &'static str,
    /// UX-X1 message: Cash
    pub msg_cash: &'static str,
    /// UX-X1 message: Card (external)
    pub msg_card_external: &'static str,
    /// UX-X1 message: Online payment
    pub msg_online_payment: &'static str,
    /// UX-X1 message: Service
    pub msg_service: &'static str,
    /// UX-X1 message: Table management is not permitted
    pub msg_table_management_is_not_permitted: &'static str,
    /// UX-X1 message: This session is closed; its bill can no longer be discounted.
    pub msg_this_session_is_closed_its: &'static str,
    /// UX-X1 message: Enter a yen amount over 0, or a percent between 1 and 100.
    pub msg_enter_a_yen_amount_over: &'static str,
    /// UX-X1 message: This bill changed while you were editing it. Reload and try again.
    pub msg_this_bill_changed_while_you: &'static str,
    /// UX-X1 message: Session is not in bill_requested state.
    pub msg_session_is_not_in_bill: &'static str,
    /// UX-X1 message: Session is already closed.
    pub msg_session_is_already_closed: &'static str,
    /// UX-X1 message: Session is not awaiting payment.
    pub msg_session_is_not_awaiting_payment: &'static str,
    /// App review: This bill is already in progress or finished.
    pub msg_bill_already_started: &'static str,
    /// App review: There are no orders to bill.
    pub msg_nothing_to_bill: &'static str,
    /// App review: created {1} · updated {2}
    pub msg_draft_age: &'static str,
    /// UX-X1 message: Unknown counter method.
    pub msg_unknown_counter_method: &'static str,
    /// UX-X1 message: Cash needs the tendered amount.
    pub msg_cash_needs_the_tendered_amount: &'static str,
    /// UX-X1 message: Branch name
    pub msg_branch_name: &'static str,
    /// UX-X1 message: English name
    pub msg_english_name: &'static str,
    /// UX-X1 message: Address
    pub msg_address: &'static str,
    /// UX-X1 message: Phone
    pub msg_phone: &'static str,
    /// UX-X1 message: Display order must be a whole number.
    pub msg_display_order_must_be_a: &'static str,
    /// UX-X1 message: The last active branch cannot be deactivated.
    pub msg_the_last_active_branch_cannot: &'static str,
    /// UX-X1 message: Available from
    pub msg_available_from: &'static str,
    /// UX-X1 message: Available to
    pub msg_available_to: &'static str,
    /// UX-X1 message: Available to must not be before available from.
    pub msg_available_to_must_not_be: &'static str,
    /// UX-X1 message: Start time
    pub msg_start_time: &'static str,
    /// UX-X1 message: End time
    pub msg_end_time: &'static str,
    /// UX-X1 message: Start and end times must differ; leave both blank for all day.
    pub msg_start_and_end_times_must: &'static str,
    /// UX-X1 message: Choose a colour from the palette.
    pub msg_choose_a_colour_from_the: &'static str,
    /// UX-X1 message: Name
    pub msg_name: &'static str,
    /// UX-X1 message: Short name
    pub msg_short_name: &'static str,
    /// UX-X1 message: Category code
    pub msg_category_code: &'static str,
    /// UX-X1 message: Choose an existing parent category.
    pub msg_choose_an_existing_parent_category: &'static str,
    /// UX-X1 message: A category cannot be its own parent.
    pub msg_a_category_cannot_be_its: &'static str,
    /// UX-X1 message: Subcategories nest one level only: choose a top-level category.
    pub msg_subcategories_nest_one_level_only: &'static str,
    /// UX-X1 message: This category has subcategories and cannot become one.
    pub msg_this_category_has_subcategories_and: &'static str,
    /// UX-X1 message: The uncategorised category cannot be edited.
    pub msg_the_uncategorised_category_cannot_be: &'static str,
    /// UX-X1 message: Choose an existing category.
    pub msg_choose_an_existing_category: &'static str,
    /// UX-X1 message: Description
    pub msg_description: &'static str,
    /// UX-X1 message: English description
    pub msg_english_description: &'static str,
    /// UX-X1 message: Price must be a whole number of yen (0 or more).
    pub msg_price_must_be_a_whole: &'static str,
    /// UX-X1 message: Choose a tax class.
    pub msg_choose_a_tax_class: &'static str,
    /// UX-X1 message: Choose a printer target.
    pub msg_choose_a_printer_target: &'static str,
    /// UX-X1 message: Choose a highlight.
    pub msg_choose_a_highlight: &'static str,
    /// UX-X1 message: Low-stock threshold
    pub msg_low_stock_threshold: &'static str,
    /// UX-X1 message: Initial stock
    pub msg_initial_stock: &'static str,
    /// UX-X1 message: Product code
    pub msg_product_code: &'static str,
    /// UX-X1 message: Barcode
    pub msg_barcode: &'static str,
    /// UX-X1 message: Cost price
    pub msg_cost_price: &'static str,
    /// UX-X1 message: Row {}
    pub msg_row: &'static str,
    /// UX-X1 message: Enter at least one item to register.
    pub msg_enter_at_least_one_item: &'static str,
    /// UX-X1 message: Shop name
    pub msg_shop_name: &'static str,
    /// UX-X1 message: Opening hours
    pub msg_opening_hours: &'static str,
    /// UX-X1 message: Enter the registration number as T followed by 13 digits, or leave it blank.
    pub msg_enter_the_registration_number_as: &'static str,
    /// UX-X1 message: Title
    pub msg_title: &'static str,
    /// UX-X1 message: Body
    pub msg_body: &'static str,
    /// UX-X1 message: English title
    pub msg_english_title: &'static str,
    /// UX-X1 message: English body
    pub msg_english_body: &'static str,
    /// UX-X1 message: Slug
    pub msg_slug: &'static str,
    /// UX-X1 message: Slug must be lowercase letters, digits and hyphens, 3 to 60 characters.
    pub msg_slug_must_be_lowercase_letters: &'static str,
    /// UX-X1 message: Another page already uses this slug.
    pub msg_another_page_already_uses_this: &'static str,
    /// UX-X1 message: Choose an operation.
    pub msg_choose_an_operation: &'static str,
    /// UX-X1 message: Choose an adjustment mode.
    pub msg_choose_an_adjustment_mode: &'static str,
    /// UX-X1 message: Amount must be a whole number.
    pub msg_amount_must_be_a_whole: &'static str,
    /// UX-X1 message: Amount must not be zero.
    pub msg_amount_must_not_be_zero: &'static str,
    /// UX-X1 message: Percent must be between -99 and 1000.
    pub msg_percent_must_be_between_99: &'static str,
    /// UX-X1 message: Amount must be between -1,000,000 and 1,000,000 yen.
    pub msg_amount_must_be_between_1: &'static str,
    /// UX-X1 message: Header must be exactly: {}
    pub msg_header_must_be_exactly: &'static str,
    /// UX-X1 message: The file is empty.
    pub msg_the_file_is_empty: &'static str,
    /// UX-X1 message: Unreadable row: {}
    pub msg_unreadable_row: &'static str,
    /// UX-X1 message: Too many rows: at most {} data rows per file.
    pub msg_too_many_rows_at_most: &'static str,
    /// UX-X1 message: Item id {} appears twice in the file.
    pub msg_item_id_appears_twice_in: &'static str,
    /// UX-X1 message: Item id {} does not exist in this branch.
    pub msg_item_id_does_not_exist: &'static str,
    /// UX-X1 message: Category id {} appears twice in the file.
    pub msg_category_id_appears_twice_in: &'static str,
    /// UX-X1 message: Subcategories nest one level only: the parent must be top-level.
    pub msg_subcategories_nest_one_level_only_2: &'static str,
    /// Form error: a required field is empty; {} is its label.
    pub err_required: &'static str,
    /// Form error: {1} is the label, {2} the most characters.
    pub err_too_long: &'static str,
    /// Form error: {} must be a date.
    pub err_bad_date: &'static str,
    /// Form error: {} must be a time.
    pub err_bad_time: &'static str,
    /// Form error: {} must be a count, or blank.
    pub err_count_or_blank: &'static str,
    /// Form error: {} must be a whole number.
    pub err_whole_number: &'static str,
    /// A refused stale save, the page showing the stored values.
    pub stale_form: &'static str,
    /// A refused stale save, the form keeping what was typed.
    pub stale_form_kept: &'static str,
    /// An empty stored value in a "saved now" note.
    pub stale_blank: &'static str,
    /// The stored value under a refused field; {} is the value.
    pub stale_saved_now: &'static str,
    /// A ticked box in a "saved now" note.
    pub stale_box_on: &'static str,
    /// An unticked box in a "saved now" note.
    pub stale_box_off: &'static str,
    /// Image upload: no file was chosen.
    pub msg_image_file_required: &'static str,
    /// Image upload: {} is the most megapixels taken.
    pub msg_image_too_many_pixels: &'static str,
    /// Notices: a notice without a title in the list.
    pub msg_no_title: &'static str,
    /// Password hashing failed inside the server.
    pub msg_password_failed: &'static str,
    /// Staff: the last account able to manage staff.
    pub staff_last_settings: &'static str,
    /// Category sheet: one category posted on two rows.
    pub cat_sheet_twice: &'static str,
    /// Categories: the Uncategorised category stays.
    pub cat_system_no_delete: &'static str,
    /// Category sheet: the row changed since it was opened.
    pub cat_sheet_changed: &'static str,
    /// Category sheet: the row changed; {} is what is saved now.
    pub cat_sheet_changed_to: &'static str,
    /// Category sheet: the row's category was deleted.
    pub cat_sheet_gone: &'static str,
    /// Category sheet: the save was refused.
    pub cat_sheet_refused: &'static str,
    /// Category sheet: the mark on a row to be deleted.
    pub cat_delete_pending: &'static str,
    /// Category sheet: takes a delete mark off.
    pub cat_delete_undo: &'static str,
    /// Items: the quick register was refused.
    pub item_quick_refused: &'static str,
    /// Bulk prices: prices moved after the preview.
    pub bulk_prices_moved: &'static str,
    /// Option values: guests can choose this value.
    pub option_value_on_offer: &'static str,
    /// Audit: {1} changed the choice {3} of {2}.
    pub audit_s_value_update: &'static str,
    /// Confirm: deactivating a table with an open visit; {} is
    /// the amount still to pay.
    pub confirm_table_deactivate_visit: &'static str,
    /// Tables: the visit changed since the question was asked.
    pub table_visit_changed: &'static str,
    /// Confirm: delete an inactive table; {} is the table.
    pub confirm_table_delete: &'static str,
    /// Confirm: what deleting a table does.
    pub confirm_table_delete_detail: &'static str,
    /// Tables: {} was deleted.
    pub table_deleted: &'static str,
    /// Tables: an active table cannot be deleted.
    pub table_delete_active: &'static str,
    /// A table whose QR stopped with its paid bill.
    pub table_qr_used: &'static str,
    /// The button that makes a table's new QR and prints it.
    pub table_qr_new: &'static str,
    /// Tables: a table with an unsettled visit cannot be deleted.
    pub table_delete_visit_open: &'static str,
    /// A new QR went to the receipt printer; {} is the table.
    pub table_qr_sent: &'static str,
    /// Tables: a new QR was made but not printed; {} is the table.
    pub table_qr_not_sent: &'static str,
    /// Print QR refused: guests sat down since; {} is the table.
    pub table_qr_seated: &'static str,
    /// CSV import: the file is not text.
    pub csv_not_text: &'static str,
    /// CSV import: {} is a true/false column.
    pub csv_bool: &'static str,
    /// CSV import: the availability dates are reversed.
    pub csv_dates_order: &'static str,
    /// CSV import: the availability times are the same.
    pub csv_times_differ: &'static str,
    /// CSV import: the weekdays column.
    pub csv_weekdays: &'static str,
    /// CSV import: an item row's id column.
    pub csv_item_id: &'static str,
    /// CSV import: an item row's category column.
    pub csv_category_ref: &'static str,
    /// CSV import: the price column.
    pub csv_price: &'static str,
    /// CSV import: the tax class column.
    pub csv_tax_class: &'static str,
    /// CSV import: the printer column.
    pub csv_printer_target: &'static str,
    /// CSV import: the highlight column.
    pub csv_highlight: &'static str,
    /// CSV import: a category row's id column.
    pub csv_category_id: &'static str,
    /// CSV import: the parent column.
    pub csv_parent_id: &'static str,
    /// CSV import: {} is a parent category id not in the branch.
    pub csv_parent_missing: &'static str,
    /// UX-X1 message: Name is required.
    pub msg_name_is_required: &'static str,
    /// UX-X1 message: Name must be 100 characters or fewer.
    pub msg_name_must_be_100_characters: &'static str,
    /// UX-X1 message: Choose a selection type.
    pub msg_choose_a_selection_type: &'static str,
    /// UX-X1 message: Minimum picks
    pub msg_minimum_picks: &'static str,
    /// UX-X1 message: Maximum picks
    pub msg_maximum_picks: &'static str,
    /// UX-X1 message: Minimum picks cannot be negative.
    pub msg_minimum_picks_cannot_be_negative: &'static str,
    /// UX-X1 message: Maximum picks must be at least 1.
    pub msg_maximum_picks_must_be_at: &'static str,
    /// UX-X1 message: Minimum picks cannot exceed maximum picks.
    pub msg_minimum_picks_cannot_exceed_maximum: &'static str,
    /// UX-X1 message: This group is attached to {} item(s). Detach it from every item before deleting it.
    pub msg_this_group_is_attached_to: &'static str,
    /// UX-X1 message: Price change must be a whole number of yen.
    pub msg_price_change_must_be_a: &'static str,
    /// UX-X1 message: This value is in a customer's cart right now and cannot be deleted.
    pub msg_this_value_is_in_a: &'static str,
    /// UX-X1 message: Choose a group to attach.
    pub msg_choose_a_group_to_attach: &'static str,
    /// UX-X1 message: That group is already attached to this item.
    pub msg_that_group_is_already_attached: &'static str,
    /// UX-X1 message: Channel must be TCP or CloudPRNT.
    pub msg_channel_must_be_tcp_or: &'static str,
    /// UX-X1 message: Host is required for TCP printing.
    pub msg_host_is_required_for_tcp: &'static str,
    /// UX-X1 message: Port must be a number between 1 and 65535.
    pub msg_port_must_be_a_number: &'static str,
    /// UX-X1 message: MAC address is not valid — use 12 hex digits, e.g. 00:11:62:0D:82:98.
    pub msg_mac_address_is_not_valid: &'static str,
    /// UX-X1 message: MAC address is required for CloudPRNT — it is how the printer is recognised.
    pub msg_mac_address_is_required_for: &'static str,
    /// UX-X1 message: Format must be ESC/POS or StarPRNT.
    pub msg_format_must_be_esc_pos: &'static str,
    /// UX-X1 message: Kitchen and counter printers must not share a MAC address — CloudPRNT routes by MAC.
    pub msg_kitchen_and_counter_printers_must: &'static str,
    /// UX-X1 message: Paid online — refunds for online payments are handled in the payment provider's dashboard,
    pub msg_paid_online_refunds_for_online: &'static str,
    /// UX-X1 message: A refund needs a reason.
    pub msg_a_refund_needs_a_reason: &'static str,
    /// UX-X1 message: Choose at least one line and quantity to return.
    pub msg_choose_at_least_one_line: &'static str,
    /// UX-X1 message: That business day is already closed; refunds for it are no longer accepted.
    pub msg_that_business_day_is_already: &'static str,
    /// UX-X1 message: Only a captured cash or card payment can be refunded.
    pub msg_only_a_captured_cash_or: &'static str,
    /// UX-X1 message: The payment has no bill to refund against.
    pub msg_the_payment_has_no_bill: &'static str,
    /// UX-X1 message: One of the returned lines no longer exists.
    pub msg_one_of_the_returned_lines: &'static str,
    /// UX-X1 message: One of the returned lines is not on this bill.
    pub msg_one_of_the_returned_lines_2: &'static str,
    /// UX-X1 message: A return quantity exceeds what is left of its line.
    pub msg_a_return_quantity_exceeds_what: &'static str,
    /// UX-X1 message: The return totals zero yen; nothing to refund.
    pub msg_the_return_totals_zero_yen: &'static str,
    /// UX-X1 message: The return of {1} yen exceeds this payment's refundable remainder of {2} yen; split it acr
    pub msg_the_return_of_yen_exceeds: &'static str,
    /// UX-X1 message: A void needs a reason.
    pub msg_a_void_needs_a_reason: &'static str,
    /// UX-X1 message: This bill has already been voided.
    pub msg_this_bill_has_already_been: &'static str,
    /// UX-X1 message: That business day is already closed.
    pub msg_that_business_day_is_already_2: &'static str,
    /// UX-X1 message: A reason is required for cash in/out.
    pub msg_a_reason_is_required_for: &'static str,
    /// UX-X1 message: The float cannot be negative.
    pub msg_the_float_cannot_be_negative: &'static str,
    /// UX-X1 message: The amount must be more than zero.
    pub msg_the_amount_must_be_more: &'static str,
    /// UX-X1 message: Only the current business day can be checked or closed.
    pub msg_only_the_current_business_day: &'static str,
    /// UX-X1 message: Business day {} is already closed — a day can be closed only once.
    pub msg_business_day_is_already_closed: &'static str,
    /// UX-X1 message: Choose a valid role.
    pub msg_choose_a_valid_role: &'static str,
    /// UX-X1 message: Display name is required.
    pub msg_display_name_is_required: &'static str,
    /// UX-X1 message: Display name must be 100 characters or fewer.
    pub msg_display_name_must_be_100: &'static str,
    /// UX-X1 message: Email is required.
    pub msg_email_is_required: &'static str,
    /// UX-X1 message: Enter a valid email address.
    pub msg_enter_a_valid_email_address: &'static str,
    /// UX-X1 message: Another staff account already uses this email.
    pub msg_another_staff_account_already_uses: &'static str,
    /// UX-X1 message: Choose the account's home branch.
    pub msg_choose_the_account_s_home: &'static str,
    /// UX-X1 message: Password must be at least 12 characters.
    pub msg_password_must_be_at_least: &'static str,
    /// UX-X1 message: You cannot deactivate your own account. Ask another staff member to do it.
    pub msg_you_cannot_deactivate_your_own: &'static str,
    /// UX-X1 message: The last active staff account cannot be deactivated.
    pub msg_the_last_active_staff_account: &'static str,
    /// UX-X1 message: The current password is not correct.
    pub msg_the_current_password_is_not: &'static str,
    /// UX-X1 message: The new password and its confirmation do not match.
    pub msg_the_new_password_and_its: &'static str,
    /// UX-X1 message: The new password must differ from the current one.
    pub msg_the_new_password_must_differ: &'static str,
    /// UX-X1 message: A stock adjustment needs a reason.
    pub msg_a_stock_adjustment_needs_a: &'static str,
    /// UX-X1 message: Quantity must be 0 or more.
    pub msg_quantity_must_be_0_or: &'static str,
    /// UX-X1 message: Quantity must be at least 1.
    pub msg_quantity_must_be_at_least: &'static str,
    /// UX-X1 message: This item is not tracked yet — set its stock level first.
    pub msg_this_item_is_not_tracked: &'static str,
    /// UX-X1 message: Only {1} in stock — cannot remove {2}.
    pub msg_only_in_stock_cannot_remove: &'static str,
    /// UX-X1 message: This item is not tracked — there is no stock to remove.
    pub msg_this_item_is_not_tracked_2: &'static str,
    /// UX-X1 message: Label is required.
    pub msg_label_is_required: &'static str,
    /// UX-X1 message: Label must be 50 characters or fewer.
    pub msg_label_must_be_50_characters: &'static str,
    /// UX-X1 message: Seats must be a whole number from 1 to 99, or blank.
    pub msg_seats_must_be_a_whole: &'static str,
    /// UX-X1 message: A table with this label already exists.
    pub msg_a_table_with_this_label: &'static str,
    /// UX-X1: register cash intro; {} is the business date.
    pub ui_cash_intro: &'static str,
    /// UX-X1: shop form invoice number help.
    pub ui_invoice_number_help: &'static str,
    /// UX-X1: shop form changeover help.
    pub ui_changeover_help: &'static str,
    /// UX-X1: the 500 page heading.
    pub err_server_heading: &'static str,
    /// UX-X1: the 500 page message.
    pub err_server_message: &'static str,
    /// UX-X1: the 404 page heading.
    pub err_not_found_heading: &'static str,
    /// UX-X1: the 404 page message.
    pub err_not_found_message: &'static str,
    /// UX-X1: Audit Log
    pub ui_audit_log: &'static str,
    /// UX-X1: Person
    pub ui_person: &'static str,
    /// UX-X1: Kind of action
    pub ui_kind_of_action: &'static str,
    /// UX-X1: Date
    pub ui_date: &'static str,
    /// UX-X1: Text
    pub ui_text: &'static str,
    /// UX-X1: Action or target kind
    pub ui_action_or_target_kind: &'static str,
    /// UX-X1: Filter
    pub ui_filter: &'static str,
    /// UX-X1: TEL {}
    pub ui_tel: &'static str,
    /// UX-X1: Billing
    pub ui_billing: &'static str,
    /// UX-X1: One row per live table session with something to settle. Open a session to freeze its bill
    pub ui_one_row_per_live_table: &'static str,
    /// UX-X1: Billing #{}
    pub ui_billing_2: &'static str,
    /// UX-X1: ← Back to billing list
    pub ui_back_to_billing_list: &'static str,
    /// UX-X1: Billing — Table {1} (session #{2})
    pub ui_billing_table_session: &'static str,
    /// UX-X1: Branches
    pub ui_branches: &'static str,
    /// UX-X1: New Branch
    pub ui_new_branch: &'static str,
    /// UX-X1: A branch is one physical location: its own tables, menu, register and reports. Staff work
    pub ui_a_branch_is_one_physical: &'static str,
    /// UX-X1: Branch saved.
    pub ui_branch_saved: &'static str,
    /// UX-X1: Showing every branch, including inactive ones.
    pub ui_showing_every_branch_including_inactive: &'static str,
    /// UX-X1: Show active branches only
    pub ui_show_active_branches_only: &'static str,
    /// UX-X1: Inactive branches are hidden.
    pub ui_inactive_branches_are_hidden: &'static str,
    /// UX-X1: Show all branches
    pub ui_show_all_branches: &'static str,
    /// UX-X1: Name
    pub ui_name: &'static str,
    /// UX-X1: English name
    pub ui_english_name: &'static str,
    /// UX-X1: Order
    pub ui_order: &'static str,
    /// UX-X1: Status
    pub ui_status: &'static str,
    /// UX-X1: Updated (JST)
    pub ui_updated_jst: &'static str,
    /// UX-X1: Current
    pub ui_current: &'static str,
    /// UX-X1: Edit
    pub ui_edit: &'static str,
    /// UX-X1: Categories
    pub ui_categories: &'static str,
    /// UX-X1: New Category
    pub ui_new_category: &'static str,
    /// UX-X1: ← Back to categories
    pub ui_back_to_categories: &'static str,
    /// UX-X1: Only active categories appear on the customer menu. The Japanese name is what customers se
    pub ui_only_active_categories_appear_on: &'static str,
    /// UX-X1: ← Back to content pages
    pub ui_back_to_content_pages: &'static str,
    /// UX-X1: Only published pages are visible to customers, at /info/ followed by the slug. Bodies are
    pub ui_only_published_pages_are_visible: &'static str,
    /// UX-X1: Content Pages
    pub ui_content_pages: &'static str,
    /// UX-X1: New Page
    pub ui_new_page: &'static str,
    /// UX-X1: Published pages appear on the customer surface at the address shown, linked from the foote
    pub ui_published_pages_appear_on_the: &'static str,
    /// UX-X1: Table
    pub ui_table: &'static str,
    /// UX-X1: Type to search, or open the list
    pub ui_type_to_search_or_open: &'static str,
    /// UX-X1: Open the list
    pub ui_open_the_list: &'static str,
    /// UX-X1: Choose a table…
    pub ui_choose_a_table: &'static str,
    /// UX-X1: Open register
    pub ui_open_register: &'static str,
    /// UX-X1: Session: {}
    pub ui_session: &'static str,
    /// UX-X1: — ordering is closed while the bill is frozen, exactly as on the customer's phone. Unlock
    pub ui_ordering_is_closed_while_the: &'static str,
    /// UX-X1: ‹ Admin home
    pub ui_admin_home: &'static str,
    /// UX-X1: Order entry
    pub ui_order_entry: &'static str,
    /// UX-X1: In charge: {}
    pub ui_in_charge: &'static str,
    /// UX-X1: Receipts ({})
    pub ui_receipts: &'static str,
    /// UX-X1: Menu
    pub ui_menu: &'static str,
    /// UX-X1: Menu view
    pub ui_menu_view: &'static str,
    /// UX-X1: Tile
    pub ui_tile: &'static str,
    /// UX-X1: List
    pub ui_list: &'static str,
    /// UX-X1: Search
    pub ui_search: &'static str,
    /// UX-X1: Custom item
    pub ui_custom_item: &'static str,
    /// UX-X1: Menu settings
    pub ui_menu_settings: &'static str,
    /// UX-X1: Search items…
    pub ui_search_items: &'static str,
    /// UX-X1: Search items
    pub ui_search_items_2: &'static str,
    /// UX-X1: Add
    pub ui_add: &'static str,
    /// UX-X1: {} — Counter Entry
    pub ui_counter_entry: &'static str,
    /// UX-X1: ← Back to the register
    pub ui_back_to_the_register: &'static str,
    /// UX-X1: This item is sold out and cannot be added — the same rule as the customer's menu.
    pub ui_this_item_is_sold_out: &'static str,
    /// UX-X1: This item is outside its availability window and cannot be added — the same rule as the cu
    pub ui_this_item_is_outside_its: &'static str,
    /// UX-X1: Quantity
    pub ui_quantity: &'static str,
    /// UX-X1: Note
    pub ui_note: &'static str,
    /// UX-X1: Allergies or requests, as the customer states them.
    pub ui_allergies_or_requests_as_the: &'static str,
    /// UX-X1: Add to order
    pub ui_add_to_order: &'static str,
    /// UX-X1: Cancel
    pub ui_cancel: &'static str,
    /// UX-X1: Held Receipts
    pub ui_held_receipts: &'static str,
    /// UX-X1: ← Back to counter entry
    pub ui_back_to_counter_entry: &'static str,
    /// UX-X1: Receipts held at the register. Any staff member with counter entry can recall any held rec
    pub ui_receipts_held_at_the_register: &'static str,
    /// UX-X1: Held receipts
    pub ui_held_receipts_2: &'static str,
    /// UX-X1: Receipt
    pub ui_receipt: &'static str,
    /// UX-X1: Created by
    pub ui_created_by: &'static str,
    /// UX-X1: Lines
    pub ui_lines: &'static str,
    /// UX-X1: Total
    pub ui_total: &'static str,
    /// UX-X1: Age
    pub ui_age: &'static str,
    /// UX-X1: Recall
    pub ui_recall: &'static str,
    /// UX-X1: Back to the admin home
    pub ui_back_to_the_admin_home: &'static str,
    /// UX-X1: Who can do this
    pub ui_who_can_do_this: &'static str,
    /// UX-X1: This screen needs the
    pub ui_this_screen_needs_the: &'static str,
    /// UX-X1: permission.
    pub ui_permission: &'static str,
    /// UX-X1: No active account currently holds this permission. An account holding the settings permiss
    pub ui_no_active_account_currently_holds: &'static str,
    /// UX-X1: Ask one of these accounts — they hold it:
    pub ui_ask_one_of_these_accounts: &'static str,
    /// UX-X1: ← Back to items
    pub ui_back_to_items: &'static str,
    /// UX-X1: Prices are tax-included yen, exactly as the customer pays. The printer target decides whic
    pub ui_prices_are_tax_included_yen: &'static str,
    /// UX-X1: Item Options
    pub ui_item_options: &'static str,
    /// UX-X1: ← Back to the item
    pub ui_back_to_the_item: &'static str,
    /// UX-X1: Options — {}
    pub ui_options: &'static str,
    /// UX-X1: This item offers the option groups attached below, in order. Groups and their values are r
    pub ui_this_item_offers_the_option: &'static str,
    /// UX-X1: Options registry
    pub ui_options_registry: &'static str,
    /// UX-X1: and shared by every item that attaches them — edit them there, not here.
    pub ui_and_shared_by_every_item: &'static str,
    /// UX-X1: ← Back to bulk operations
    pub ui_back_to_bulk_operations: &'static str,
    /// UX-X1: Upload a CSV file in the export format (UTF-8 or Shift_JIS). The file is validated first a
    pub ui_upload_a_csv_file_in: &'static str,
    /// UX-X1: ← Back to import
    pub ui_back_to_import: &'static str,
    /// UX-X1: ← Back to notices
    pub ui_back_to_notices: &'static str,
    /// UX-X1: Only published notices appear on the customer menus. Turn publishing off to hide a notice
    pub ui_only_published_notices_appear_on: &'static str,
    /// UX-X1: Notices
    pub ui_notices: &'static str,
    /// UX-X1: New Notice
    pub ui_new_notice: &'static str,
    /// UX-X1: Published notices appear in the band at the top of the customer menu (dine-in and takeout)
    pub ui_published_notices_appear_in_the: &'static str,
    /// UX-X1: ← Back to options
    pub ui_back_to_options: &'static str,
    /// UX-X1: A group is a single-choice question on the item page (size, spiciness, toppings). Its valu
    pub ui_a_group_is_a_single: &'static str,
    /// UX-X1: Delete this group
    pub ui_delete_this_group: &'static str,
    /// UX-X1: Options
    pub ui_options_2: &'static str,
    /// UX-X1: New Option Group
    pub ui_new_option_group: &'static str,
    /// UX-X1: Option groups are registered once here, then attached to menu items from each item's Optio
    pub ui_option_groups_are_registered_once: &'static str,
    /// UX-X1: Group name
    pub ui_group_name: &'static str,
    /// UX-X1: Filter by name
    pub ui_filter_by_name: &'static str,
    /// UX-X1: Orders
    pub ui_orders: &'static str,
    /// UX-X1: Today's Orders
    pub ui_today_s_orders: &'static str,
    /// UX-X1: The floor board for today: advance each order as the kitchen works it, and answer table ca
    pub ui_the_floor_board_for_today: &'static str,
    /// UX-X1: Kind
    pub ui_kind: &'static str,
    /// UX-X1: Pickup no., phone, order #
    pub ui_pickup_no_phone_order: &'static str,
    /// UX-X1: Change password
    pub ui_change_password: &'static str,
    /// UX-X1: Your password
    pub ui_your_password: &'static str,
    /// UX-X1: Current password
    pub ui_current_password: &'static str,
    /// UX-X1: Required
    pub ui_required: &'static str,
    /// UX-X1: New password
    pub ui_new_password: &'static str,
    /// UX-X1: At least 12 characters, and different from the current one.
    pub ui_at_least_12_characters_and: &'static str,
    /// UX-X1: New password (again)
    pub ui_new_password_again: &'static str,
    /// UX-X1: Printer Setup
    pub ui_printer_setup: &'static str,
    /// UX-X1: Printer settings take effect on the next job or poll — no restart. Values saved here win o
    pub ui_printer_settings_take_effect_on: &'static str,
    /// UX-X1: Register Cash
    pub ui_register_cash: &'static str,
    /// UX-X1: This business day is already closed — no further cash movements can be recorded for it.
    pub ui_this_business_day_is_already: &'static str,
    /// UX-X1: Float
    pub ui_float: &'static str,
    /// UX-X1: Opening float
    pub ui_opening_float: &'static str,
    /// UX-X1: No float has been set for today yet — the expected amount above starts from zero until one
    pub ui_no_float_has_been_set: &'static str,
    /// UX-X1: Float amount (yen)
    pub ui_float_amount_yen: &'static str,
    /// UX-X1: Set float
    pub ui_set_float: &'static str,
    /// UX-X1: Open drawer
    pub ui_open_drawer: &'static str,
    /// UX-X1: Cash movement type
    pub ui_cash_movement_type: &'static str,
    /// UX-X1: Cash in
    pub ui_cash_in: &'static str,
    /// UX-X1: Cash out
    pub ui_cash_out: &'static str,
    /// UX-X1: Amount (yen)
    pub ui_amount_yen: &'static str,
    /// UX-X1: Reason
    pub ui_reason: &'static str,
    /// UX-X1: Record cash in
    pub ui_record_cash_in: &'static str,
    /// UX-X1: Record cash out
    pub ui_record_cash_out: &'static str,
    /// UX-X1: Go to day closing →
    pub ui_go_to_day_closing: &'static str,
    /// UX-X1: Day Closing
    pub ui_day_closing: &'static str,
    /// UX-X1: Business date
    pub ui_business_date: &'static str,
    /// UX-X1: View date
    pub ui_view_date: &'static str,
    /// UX-X1: This is a past business date — shown read-only. Checks and closes apply to the current bus
    pub ui_this_is_a_past_business: &'static str,
    /// UX-X1: This business day is already closed.
    pub ui_this_business_day_is_already_2: &'static str,
    /// UX-X1: Count and close
    pub ui_count_and_close: &'static str,
    /// UX-X1: Count the drawer
    pub ui_count_the_drawer: &'static str,
    /// UX-X1: Count by denomination, or enter a single total instead — denominations win when both are f
    pub ui_count_by_denomination_or_enter: &'static str,
    /// UX-X1: {} count
    pub ui_count: &'static str,
    /// UX-X1: Counted total (single-total alternative)
    pub ui_counted_total_single_total_alternative: &'static str,
    /// UX-X1: Optional
    pub ui_optional: &'static str,
    /// UX-X1: Carry the counted amount forward as the next business day's float (close only)
    pub ui_carry_the_counted_amount_forward: &'static str,
    /// UX-X1: Counted:
    pub ui_counted: &'static str,
    /// UX-X1: · Difference:
    pub ui_difference: &'static str,
    /// UX-X1: Record check (X)
    pub ui_record_check_x: &'static str,
    /// UX-X1: Close the day (Z)
    pub ui_close_the_day_z: &'static str,
    /// UX-X1: ← Back to register cash
    pub ui_back_to_register_cash: &'static str,
    /// UX-X1: Sales Report — Categories
    pub ui_sales_report_categories: &'static str,
    /// UX-X1: Sales by Category
    pub ui_sales_by_category: &'static str,
    /// UX-X1: Sales Report — Day
    pub ui_sales_report_day: &'static str,
    /// UX-X1: Sales Report
    pub ui_sales_report: &'static str,
    /// UX-X1: Sales Report — Items
    pub ui_sales_report_items: &'static str,
    /// UX-X1: Sales by Item
    pub ui_sales_by_item: &'static str,
    /// UX-X1: Sales Report — Daily List
    pub ui_sales_report_daily_list: &'static str,
    /// UX-X1: Daily Sales
    pub ui_daily_sales: &'static str,
    /// UX-X1: Shop Profile
    pub ui_shop_profile: &'static str,
    /// UX-X1: The shop's name and contact details as customers see them, in the footer of every customer
    pub ui_the_shop_s_name_and: &'static str,
    /// UX-X1: ← Back to staff accounts
    pub ui_back_to_staff_accounts: &'static str,
    /// UX-X1: Staff Accounts
    pub ui_staff_accounts: &'static str,
    /// UX-X1: Register Staff
    pub ui_register_staff: &'static str,
    /// UX-X1: Everyone who can sign in to this admin. Deactivating an account ends its access on its nex
    pub ui_everyone_who_can_sign_in: &'static str,
    /// UX-X1: Active Sessions
    pub ui_active_sessions: &'static str,
    /// UX-X1: — see who is signed in and revoke a session.
    pub ui_see_who_is_signed_in: &'static str,
    /// UX-X1: Name or email
    pub ui_name_or_email: &'static str,
    /// UX-X1: Search staff
    pub ui_search_staff: &'static str,
    /// UX-X1: Every staff sign-in that is still live. Revoking a session signs that browser out on its n
    pub ui_every_staff_sign_in_that: &'static str,
    /// UX-X1: Tables
    pub ui_tables: &'static str,
    /// UX-X1: Dining Tables
    pub ui_dining_tables: &'static str,
    /// UX-X1: Each table has one ordering URL, printed as the QR code on the table. The URL is shown onc
    pub ui_each_table_has_one_ordering: &'static str,
    /// UX-X1: Time (JST)
    pub ui_time_jst: &'static str,
    /// UX-X1: Staff
    pub ui_staff: &'static str,
    /// UX-X1: Action
    pub ui_action: &'static str,
    /// UX-X1: ← Previous
    pub ui_previous: &'static str,
    /// UX-X1: Next →
    pub ui_next: &'static str,
    /// UX-X1: Summary
    pub ui_summary: &'static str,
    /// UX-X1: Remaining
    pub ui_remaining: &'static str,
    /// UX-X1: Paid
    pub ui_paid: &'static str,
    /// UX-X1: Go to payment ↓
    pub ui_go_to_payment: &'static str,
    /// UX-X1: State
    pub ui_state: &'static str,
    /// UX-X1: Bill discount
    pub ui_bill_discount: &'static str,
    /// UX-X1: {} items
    pub ui_items: &'static str,
    /// UX-X1: {1} (tax included: {2})
    pub ui_tax_included: &'static str,
    /// UX-X1: Tendered
    pub ui_tendered: &'static str,
    /// UX-X1: Close session
    pub ui_close_session: &'static str,
    /// UX-X1: Nothing is due on this bill. Close the session explicitly — no payment is recorded.
    pub ui_nothing_is_due_on_this: &'static str,
    /// UX-X1: Close session (nothing to pay)
    pub ui_close_session_nothing_to_pay: &'static str,
    /// UX-X1: Counter payment
    pub ui_counter_payment: &'static str,
    /// UX-X1: The rest of this bill is being paid by phone; there is nothing for the counter to collect
    pub ui_the_rest_of_this_bill: &'static str,
    /// UX-X1: Unlock (back to ordering)
    pub ui_unlock_back_to_ordering: &'static str,
    /// UX-X1: Items
    pub ui_items_2: &'static str,
    /// UX-X1: Item
    pub ui_item: &'static str,
    /// UX-X1: Payments
    pub ui_payments: &'static str,
    /// UX-X1: Method
    pub ui_method: &'static str,
    /// UX-X1: Amount
    pub ui_amount: &'static str,
    /// UX-X1: Refunds
    pub ui_refunds: &'static str,
    /// UX-X1: Payment
    pub ui_payment: &'static str,
    /// UX-X1: Refundable
    pub ui_refundable: &'static str,
    /// UX-X1: Item return
    pub ui_item_return: &'static str,
    /// UX-X1: Refund through payment
    pub ui_refund_through_payment: &'static str,
    /// UX-X1: #{1} {2} — refundable {3}
    pub ui_refundable_2: &'static str,
    /// UX-X1: {1} (up to {2})
    pub ui_up_to: &'static str,
    /// UX-X1: Record return & print refund slip
    pub ui_record_return_print_refund_slip: &'static str,
    /// UX-X1: Void this bill
    pub ui_void_this_bill: &'static str,
    /// UX-X1: Voiding refunds every refundable payment in full and marks the bill voided.
    pub ui_voiding_refunds_every_refundable_payment: &'static str,
    /// UX-X1: Void bill
    pub ui_void_bill: &'static str,
    /// UX-X1: Refunds and voids need the register admin permission.
    pub ui_refunds_and_voids_need_the: &'static str,
    /// UX-X1: Actions
    pub ui_actions: &'static str,
    /// UX-X1: Start billing (freeze ordering)
    pub ui_start_billing_freeze_ordering: &'static str,
    /// UX-X1: Session closed.
    pub ui_session_closed: &'static str,
    /// UX-X1: Reprint receipt
    pub ui_reprint_receipt: &'static str,
    /// Button: print the bill slip of a requested bill.
    pub ui_print_bill_slip: &'static str,
    /// Button: print the shown table QR(s) on a shop printer.
    pub ui_qr_print_on_printer: &'static str,
    /// Button: print one table's QR from the all-tables sheet
    /// ({} = the table label).
    pub ui_qr_print_this_table: &'static str,
    /// Button: print every table's QR from the all-tables sheet.
    pub ui_qr_print_all_tables: &'static str,
    /// Label: the printer a table QR prints on.
    pub ui_qr_print_station: &'static str,
    /// Option: the receipt (counter) printer — the default.
    pub ui_qr_station_counter: &'static str,
    /// Option: the kitchen printer.
    pub ui_qr_station_kitchen: &'static str,
    /// Heading: the formal receipt panel.
    pub ui_formal_receipt: &'static str,
    /// Label: who a formal receipt is made out to.
    pub ui_formal_recipient: &'static str,
    /// Label: a formal receipt's description line.
    pub ui_formal_description: &'static str,
    /// Button: issue a formal receipt.
    pub ui_formal_issue: &'static str,
    /// Note: a formal receipt was already issued; the
    /// next prints as a reissue.
    pub ui_formal_reissue_note: &'static str,
    /// UX-X1: Hide settled sessions
    pub ui_hide_settled_sessions: &'static str,
    /// UX-X1: Show settled (closed today)
    pub ui_show_settled_closed_today: &'static str,
    /// UX-X1: Session
    pub ui_session_2: &'static str,
    /// UX-X1: Open
    pub ui_open: &'static str,
    /// UX-X1: Branch details
    pub ui_branch_details: &'static str,
    /// UX-X1: Branch name
    pub ui_branch_name: &'static str,
    /// UX-X1: Address
    pub ui_address: &'static str,
    /// UX-X1: Phone
    pub ui_phone: &'static str,
    /// UX-X1: Display order
    pub ui_display_order: &'static str,
    /// UX-X1: Branches are listed in this order in the switcher.
    pub ui_branches_are_listed_in_this: &'static str,
    /// UX-X1: Save
    pub ui_save: &'static str,
    /// UX-X1: Back to branches
    pub ui_back_to_branches: &'static str,
    /// UX-X1: Branch status
    pub ui_branch_status: &'static str,
    /// UX-X1: This branch is active. Deactivating it hides its tables from customers and removes it from
    pub ui_this_branch_is_active_deactivating: &'static str,
    /// UX-X1: Deactivate branch
    pub ui_deactivate_branch: &'static str,
    /// UX-X1: This branch is inactive: its tables refuse new customer sessions and it does not appear in
    pub ui_this_branch_is_inactive_its: &'static str,
    /// UX-X1: Activate branch
    pub ui_activate_branch: &'static str,
    /// UX-X1: Now
    pub ui_now: &'static str,
    /// UX-X1: After
    pub ui_after: &'static str,
    /// UX-X1: Resulting prices: {1} – {2}
    pub ui_resulting_prices: &'static str,
    /// UX-X1: {} item(s) would drop below ¥0. Lower the adjustment or narrow the scope.
    pub ui_item_s_would_drop_below: &'static str,
    /// UX-X1: For price adjustments: a signed amount, e.g. 100 or -10. Percent rounds half-up to whole y
    pub ui_for_price_adjustments_a_signed: &'static str,
    /// UX-X1: Expected drawer
    pub ui_expected_drawer: &'static str,
    /// UX-X1: Expected in drawer
    pub ui_expected_in_drawer: &'static str,
    /// UX-X1: Cash sales
    pub ui_cash_sales: &'static str,
    /// UX-X1: Cash refunds
    pub ui_cash_refunds: &'static str,
    /// UX-X1: Today's movements
    pub ui_today_s_movements: &'static str,
    /// UX-X1: Time
    pub ui_time: &'static str,
    /// UX-X1: Move up
    pub ui_move_up: &'static str,
    /// UX-X1: Move down
    pub ui_move_down: &'static str,
    /// UX-X1: Basics
    pub ui_basics: &'static str,
    /// UX-X1: Japanese name
    pub ui_japanese_name: &'static str,
    /// UX-X1: The category heading on the menu board.
    pub ui_the_category_heading_on_the: &'static str,
    /// UX-X1: Shown on the English menu; the Japanese name is used when this is blank.
    pub ui_shown_on_the_english_menu: &'static str,
    /// UX-X1: Display
    pub ui_display: &'static str,
    /// UX-X1: Categories appear in ascending order on the menu.
    pub ui_categories_appear_in_ascending_order: &'static str,
    /// UX-X1: {}: this category has subcategories, so it stays top-level.
    pub ui_this_category_has_subcategories_so: &'static str,
    /// UX-X1: Active (shown on the menu)
    pub ui_active_shown_on_the_menu: &'static str,
    /// UX-X1: Unsaved changes
    pub ui_unsaved_changes: &'static str,
    /// UX-X1: Checks and closes
    pub ui_checks_and_closes: &'static str,
    /// UX-X1: Checks and closes for this date
    pub ui_checks_and_closes_for_this: &'static str,
    /// UX-X1: Expected
    pub ui_expected: &'static str,
    /// UX-X1: Counted
    pub ui_counted_2: &'static str,
    /// UX-X1: Difference
    pub ui_difference_2: &'static str,
    /// UX-X1: Denominations
    pub ui_denominations: &'static str,
    /// UX-X1: Print report
    pub ui_print_report: &'static str,
    /// UX-X1: Day summary
    pub ui_day_summary: &'static str,
    /// UX-X1: No opening float was set for this date — the expected amount counts it as zero.
    pub ui_no_opening_float_was_set: &'static str,
    /// UX-X1: Card sales (not drawer money)
    pub ui_card_sales_not_drawer_money: &'static str,
    /// UX-X1: Online payment sales (not drawer money)
    pub ui_online_payment_sales_not_drawer: &'static str,
    /// UX-X1: Gross sales
    pub ui_gross_sales: &'static str,
    /// UX-X1: Refunds (all methods)
    pub ui_refunds_all_methods: &'static str,
    /// UX-X1: Net sales
    pub ui_net_sales: &'static str,
    /// UX-X1: Tax rate
    pub ui_tax_rate: &'static str,
    /// UX-X1: Post-discount base
    pub ui_post_discount_base: &'static str,
    /// UX-X1: Tax included
    pub ui_tax_included_2: &'static str,
    /// UX-X1: By
    pub ui_by: &'static str,
    /// UX-X1: All held receipts
    pub ui_all_held_receipts: &'static str,
    /// UX-X1: Line
    pub ui_line: &'static str,
    /// UX-X1: Error
    pub ui_error: &'static str,
    /// UX-X1: Category
    pub ui_category: &'static str,
    /// UX-X1: The dish name on the menu card, tickets and receipts.
    pub ui_the_dish_name_on_the: &'static str,
    /// UX-X1: Japanese description
    pub ui_japanese_description: &'static str,
    /// UX-X1: English description
    pub ui_english_description: &'static str,
    /// UX-X1: Price and printing
    pub ui_price_and_printing: &'static str,
    /// UX-X1: Price (yen, tax included)
    pub ui_price_yen_tax_included: &'static str,
    /// UX-X1: Printer target
    pub ui_printer_target: &'static str,
    /// UX-X1: Kitchen for food, counter for drinks and counter-served items.
    pub ui_kitchen_for_food_counter_for: &'static str,
    /// UX-X1: Highlight (menu card badge)
    pub ui_highlight_menu_card_badge: &'static str,
    /// UX-X1: Badges ride on the card photo on the customer menu.
    pub ui_badges_ride_on_the_card: &'static str,
    /// UX-X1: Items appear in ascending order inside their category.
    pub ui_items_appear_in_ascending_order: &'static str,
    /// UX-X1: Stock
    pub ui_stock: &'static str,
    /// UX-X1: Stock counting is optional: leave the count untracked and the item sells until you mark it
    pub ui_stock_counting_is_optional_leave: &'static str,
    /// UX-X1: Low-stock threshold
    pub ui_low_stock_threshold: &'static str,
    /// UX-X1: Staff see a Low badge at or below this count. Blank = no warning.
    pub ui_staff_see_a_low_badge: &'static str,
    /// UX-X1: Initial stock
    pub ui_initial_stock: &'static str,
    /// UX-X1: Start counting from this many. Blank = not tracked.
    pub ui_start_counting_from_this_many: &'static str,
    /// UX-X1: Item image
    pub ui_item_image: &'static str,
    /// UX-X1: Remove image
    pub ui_remove_image: &'static str,
    /// UX-X1: Upload a new image (PNG, JPEG or WebP, up to 20 MB)
    pub ui_upload_a_new_image_png: &'static str,
    /// UX-X1: Upload image
    pub ui_upload_image: &'static str,
    /// UX-X1: Group
    pub ui_group: &'static str,
    /// UX-X1: Values
    pub ui_values: &'static str,
    /// UX-X1: Display order for {}
    pub ui_display_order_for: &'static str,
    /// UX-X1: Save order
    pub ui_save_order: &'static str,
    /// UX-X1: Detach
    pub ui_detach: &'static str,
    /// UX-X1: Attach a registered group
    pub ui_attach_a_registered_group: &'static str,
    /// UX-X1: Every registered group is already attached to this item. Register more groups in the
    pub ui_every_registered_group_is_already: &'static str,
    /// UX-X1: Option group
    pub ui_option_group: &'static str,
    /// UX-X1: Open the group list
    pub ui_open_the_group_list: &'static str,
    /// UX-X1: Select a group
    pub ui_select_a_group: &'static str,
    /// UX-X1: Where the group appears among this item's groups; lower comes first.
    pub ui_where_the_group_appears_among: &'static str,
    /// UX-X1: Attach
    pub ui_attach: &'static str,
    /// UX-X1: Close
    pub ui_close: &'static str,
    /// UX-X1: Stock adjustment
    pub ui_stock_adjustment: &'static str,
    /// UX-X1: Current stock:
    pub ui_current_stock: &'static str,
    /// UX-X1: Set
    pub ui_set: &'static str,
    /// UX-X1: Subtract
    pub ui_subtract: &'static str,
    /// UX-X1: Waste
    pub ui_waste: &'static str,
    /// UX-X1: Stop tracking
    pub ui_stop_tracking: &'static str,
    /// UX-X1: Adjust stock
    pub ui_adjust_stock: &'static str,
    /// UX-X1: Adjustments apply at once and are recorded in the stock history and the audit log. Saving
    pub ui_adjustments_apply_at_once_and: &'static str,
    /// UX-X1: Japanese
    pub ui_japanese: &'static str,
    /// UX-X1: Title
    pub ui_title: &'static str,
    /// UX-X1: Body
    pub ui_body: &'static str,
    /// UX-X1: English (optional)
    pub ui_english_optional: &'static str,
    /// UX-X1: English title
    pub ui_english_title: &'static str,
    /// UX-X1: English body
    pub ui_english_body: &'static str,
    /// UX-X1: Shown on the English menu; the Japanese body is used when this is blank.
    pub ui_shown_on_the_english_menu_2: &'static str,
    /// UX-X1: Notices appear in ascending order in the band.
    pub ui_notices_appear_in_ascending_order: &'static str,
    /// UX-X1: Published (shown on the menus)
    pub ui_published_shown_on_the_menus: &'static str,
    /// UX-X1: Delete this notice
    pub ui_delete_this_notice: &'static str,
    /// UX-X1: Delete
    pub ui_delete: &'static str,
    /// UX-X1: Shown when a customer switches the menu to English; the Japanese name is used when blank.
    pub ui_shown_when_a_customer_switches: &'static str,
    /// UX-X1: Value
    pub ui_value: &'static str,
    /// UX-X1: Price change
    pub ui_price_change: &'static str,
    /// UX-X1: Value name (Japanese)
    pub ui_value_name_japanese: &'static str,
    /// UX-X1: Price change (yen)
    pub ui_price_change_yen: &'static str,
    /// UX-X1: Added to the item price when this value is chosen. Blank means no change; negative values
    pub ui_added_to_the_item_price: &'static str,
    /// UX-X1: Add value
    pub ui_add_value: &'static str,
    /// UX-X1: Selection
    pub ui_selection: &'static str,
    /// UX-X1: Attached to
    pub ui_attached_to: &'static str,
    /// UX-X1: {} item(s)
    pub ui_item_s: &'static str,
    /// UX-X1: Order status counts
    pub ui_order_status_counts: &'static str,
    /// UX-X1: Staff calls
    pub ui_staff_calls: &'static str,
    /// UX-X1: Called at
    pub ui_called_at: &'static str,
    /// UX-X1: On my way
    pub ui_on_my_way: &'static str,
    /// UX-X1: Place
    pub ui_place: &'static str,
    /// UX-X1: Advance
    pub ui_advance: &'static str,
    /// UX-X1: print failed
    pub ui_print_failed: &'static str,
    /// UX-X1: Reprint #{}
    pub ui_reprint: &'static str,
    /// UX-X1: Pickup payment method
    pub ui_pickup_payment_method: &'static str,
    /// UX-X1: Cash
    pub ui_cash: &'static str,
    /// UX-X1: Card (external terminal)
    pub ui_card_external_terminal: &'static str,
    /// UX-X1: Tendered (cash)
    pub ui_tendered_cash: &'static str,
    /// UX-X1: Change to return:
    pub ui_change_to_return: &'static str,
    /// UX-X1: Clear urgent
    pub ui_clear_urgent: &'static str,
    /// UX-X1: Mark urgent
    pub ui_mark_urgent: &'static str,
    /// UX-X1: Slug
    pub ui_slug: &'static str,
    /// UX-X1: The page address is /info/ plus this slug: lowercase letters, digits and hyphens, 3 to 60
    pub ui_the_page_address_is_info: &'static str,
    /// UX-X1: Shown on the English customer surface; the Japanese text is used when this is blank.
    pub ui_shown_on_the_english_customer: &'static str,
    /// UX-X1: Published (visible to customers)
    pub ui_published_visible_to_customers: &'static str,
    /// UX-X1: Delete this page
    pub ui_delete_this_page: &'static str,
    /// UX-X1: Customer address
    pub ui_customer_address: &'static str,
    /// UX-X1: The settings were not saved — fix the fields marked below. The previous values are unchang
    pub ui_the_settings_were_not_saved: &'static str,
    /// UX-X1: CloudPRNT connection
    pub ui_cloudprnt_connection: &'static str,
    /// UX-X1: On each Star mC-Print printer's own web page, set the CloudPRNT server URL to:
    pub ui_on_each_star_mc_print: &'static str,
    /// UX-X1: On each printer, enter the user name and credential of that station's own login (in its se
    pub ui_on_each_printer_enter_the: &'static str,
    /// UX-X1: Channel
    pub ui_channel: &'static str,
    /// UX-X1: Currently: {}
    pub ui_currently: &'static str,
    /// UX-X1: Host (TCP)
    pub ui_host_tcp: &'static str,
    /// UX-X1: Port (TCP)
    pub ui_port_tcp: &'static str,
    /// UX-X1: MAC address (CloudPRNT)
    pub ui_mac_address_cloudprnt: &'static str,
    /// UX-X1: Any spelling is accepted (colons, dashes, dots, any case); it is stored in one canonical f
    pub ui_any_spelling_is_accepted_colons: &'static str,
    /// UX-X1: Format
    pub ui_format: &'static str,
    /// UX-X1: CloudPRNT user name for this station (optional)
    pub ui_cloudprnt_user_name_for_this: &'static str,
    /// UX-X1: Give this station its own CloudPRNT login and its polls answer to it alone — the other sta
    pub ui_give_this_station_its_own: &'static str,
    /// UX-X1: CloudPRNT credential for this station
    pub ui_cloudprnt_credential_for_this_station: &'static str,
    /// UX-X1: Leave blank to keep the current one
    pub ui_leave_blank_to_keep_the: &'static str,
    /// UX-X1: {}. It is never shown back.
    pub ui_it_is_never_shown_back: &'static str,
    /// UX-X1: Must differ from the kitchen printer's MAC — CloudPRNT routes by MAC.
    pub ui_must_differ_from_the_kitchen: &'static str,
    /// UX-X1: Shared CloudPRNT credentials
    pub ui_shared_cloudprnt_credentials: &'static str,
    /// UX-X1: The fallback login: it authenticates any station that has no login of its own. Once both s
    pub ui_the_fallback_login_it_authenticates: &'static str,
    /// UX-X1: User name
    pub ui_user_name: &'static str,
    /// UX-X1: Credential
    pub ui_credential: &'static str,
    /// UX-X1: Save printer settings
    pub ui_save_printer_settings: &'static str,
    /// UX-X1: Sales reports
    pub ui_sales_reports: &'static str,
    /// UX-X1: Day
    pub ui_day: &'static str,
    /// UX-X1: Daily list
    pub ui_daily_list: &'static str,
    /// UX-X1: The item sales rolled up by menu category.
    pub ui_the_item_sales_rolled_up: &'static str,
    /// UX-X1: Sort
    pub ui_sort: &'static str,
    /// UX-X1: Best first
    pub ui_best_first: &'static str,
    /// UX-X1: Worst first
    pub ui_worst_first: &'static str,
    /// UX-X1: From
    pub ui_from: &'static str,
    /// UX-X1: To
    pub ui_to: &'static str,
    /// UX-X1: Show
    pub ui_show: &'static str,
    /// UX-X1: Qty sold
    pub ui_qty_sold: &'static str,
    /// UX-X1: Returned
    pub ui_returned: &'static str,
    /// UX-X1: Gross
    pub ui_gross: &'static str,
    /// UX-X1: Item discounts
    pub ui_item_discounts: &'static str,
    /// UX-X1: Returns
    pub ui_returns: &'static str,
    /// UX-X1: Net
    pub ui_net: &'static str,
    /// UX-X1: One business date, two ledgers: what was sold (orders, after discounts) and how it was pai
    pub ui_one_business_date_two_ledgers: &'static str,
    /// UX-X1: ← Prev
    pub ui_prev: &'static str,
    /// UX-X1: Closed (Z).
    pub ui_closed_z: &'static str,
    /// UX-X1: The headline figures below are the values frozen on the closing record; the detail tables
    pub ui_the_headline_figures_below_are: &'static str,
    /// UX-X1: Headline figures
    pub ui_headline_figures: &'static str,
    /// UX-X1: Average spend / order
    pub ui_average_spend_order: &'static str,
    /// UX-X1: The two ledgers
    pub ui_the_two_ledgers: &'static str,
    /// UX-X1: Orders vs payments
    pub ui_orders_vs_payments: &'static str,
    /// UX-X1: Sales from orders (after discounts)
    pub ui_sales_from_orders_after_discounts: &'static str,
    /// UX-X1: Captured payments
    pub ui_captured_payments: &'static str,
    /// UX-X1: Discounts given (items + order bills)
    pub ui_discounts_given_items_order_bills: &'static str,
    /// UX-X1: Sales by payment method
    pub ui_sales_by_payment_method: &'static str,
    /// UX-X1: Tax by rate
    pub ui_tax_by_rate: &'static str,
    /// UX-X1: Post-discount bases (bill discounts as saved on each bill); refunds subtracted per returne
    pub ui_post_discount_bases_bill_discounts: &'static str,
    /// UX-X1: Rate
    pub ui_rate: &'static str,
    /// UX-X1: Base (tax incl.)
    pub ui_base_tax_incl: &'static str,
    /// UX-X1: Tax (sum of receipts)
    pub ui_tax_sum_of_receipts: &'static str,
    /// UX-X1: Order counts
    pub ui_order_counts: &'static str,
    /// UX-X1: Orders placed
    pub ui_orders_placed: &'static str,
    /// UX-X1: Dine-in
    pub ui_dine_in: &'static str,
    /// UX-X1: Takeout
    pub ui_takeout: &'static str,
    /// UX-X1: Counter-entered
    pub ui_counter_entered: &'static str,
    /// UX-X1: Refunds recorded
    pub ui_refunds_recorded: &'static str,
    /// UX-X1: Register closing
    pub ui_register_closing: &'static str,
    /// UX-X1: Per menu item over the period: quantity sold, gross, item discounts, returns and net. Bill
    pub ui_per_menu_item_over_the: &'static str,
    /// UX-X1: Best sellers first
    pub ui_best_sellers_first: &'static str,
    /// UX-X1: Worst sellers first
    pub ui_worst_sellers_first: &'static str,
    /// UX-X1: Net sales per business date. Open a date for its day view.
    pub ui_net_sales_per_business_date: &'static str,
    /// UX-X1: Shop information
    pub ui_shop_information: &'static str,
    /// UX-X1: Shop name
    pub ui_shop_name: &'static str,
    /// UX-X1: Contact and hours
    pub ui_contact_and_hours: &'static str,
    /// UX-X1: Opening hours
    pub ui_opening_hours: &'static str,
    /// UX-X1: For example: 11:00–22:00 (last order 21:30), closed Tuesdays.
    pub ui_for_example_11_00_22: &'static str,
    /// UX-X1: Invoice registration number
    pub ui_invoice_registration_number: &'static str,
    /// UX-X1: Business-day changeover time
    pub ui_business_day_changeover_time: &'static str,
    /// UX-X1: Branches: this profile belongs to the branch you are working in. Manage the shop's branche
    pub ui_branches_this_profile_belongs_to: &'static str,
    /// UX-X1: page.
    pub ui_page: &'static str,
    /// UX-X1: Receipt info
    pub ui_receipt_info: &'static str,
    /// UX-X1: Order list
    pub ui_order_list: &'static str,
    /// UX-X1: New receipt
    pub ui_new_receipt: &'static str,
    /// UX-X1: Not chosen
    pub ui_not_chosen: &'static str,
    /// UX-X1: Opened
    pub ui_opened: &'static str,
    /// UX-X1: In charge
    pub ui_in_charge_2: &'static str,
    /// UX-X1: Separate accounting
    pub ui_separate_accounting: &'static str,
    /// UX-X1: Custom
    pub ui_custom: &'static str,
    /// UX-X1: Unavailable now (sold out or inactive)
    pub ui_unavailable_now_sold_out_or: &'static str,
    /// UX-X1: Update
    pub ui_update: &'static str,
    /// UX-X1: Remove
    pub ui_remove: &'static str,
    /// UX-X1: {} each
    pub ui_each: &'static str,
    /// UX-X1: Discount
    pub ui_discount: &'static str,
    /// UX-X1: No discount
    pub ui_no_discount: &'static str,
    /// UX-X1: ¥ off
    pub ui_off: &'static str,
    /// UX-X1: % off
    pub ui_off_2: &'static str,
    /// UX-X1: Set discount
    pub ui_set_discount: &'static str,
    /// UX-X1: {1} items: {2} (incl. tax {3})
    pub ui_items_incl_tax: &'static str,
    /// UX-X1: (incl. tax)
    pub ui_incl_tax: &'static str,
    /// UX-X1: Customer name
    pub ui_customer_name: &'static str,
    /// UX-X1: Ask the customer and type it as stated; it is printed on the ticket and shown on the order
    pub ui_ask_the_customer_and_type: &'static str,
    /// UX-X1: Bill discount kind
    pub ui_bill_discount_kind: &'static str,
    /// UX-X1: No bill discount
    pub ui_no_bill_discount: &'static str,
    /// UX-X1: ¥ off the bill
    pub ui_off_the_bill: &'static str,
    /// UX-X1: % off the bill
    pub ui_off_the_bill_2: &'static str,
    /// UX-X1: Bill discount value
    pub ui_bill_discount_value: &'static str,
    /// UX-X1: Bill discount label
    pub ui_bill_discount_label: &'static str,
    /// UX-X1: e.g. coupon name
    pub ui_e_g_coupon_name: &'static str,
    /// UX-X1: Hold label
    pub ui_hold_label: &'static str,
    /// UX-X1: e.g. customer name
    pub ui_e_g_customer_name: &'static str,
    /// UX-X1: Account
    pub ui_account: &'static str,
    /// UX-X1: Display name
    pub ui_display_name: &'static str,
    /// UX-X1: Email
    pub ui_email: &'static str,
    /// UX-X1: The sign-in address. Changing it signs the account out everywhere.
    pub ui_the_sign_in_address_changing: &'static str,
    /// UX-X1: Password
    pub ui_password: &'static str,
    /// UX-X1: Leave blank to keep the current password. A new password signs the account out everywhere.
    pub ui_leave_blank_to_keep_the_2: &'static str,
    /// UX-X1: At least 12 characters. The account is active as soon as it is registered.
    pub ui_at_least_12_characters_the: &'static str,
    /// UX-X1: Role
    pub ui_role: &'static str,
    /// UX-X1: Choosing a role applies its permission bundle when you save. Custom keeps the ticked permi
    pub ui_choosing_a_role_applies_its: &'static str,
    /// UX-X1: Permissions
    pub ui_permissions: &'static str,
    /// UX-X1: Permissions are granted per account and take effect on the account's next request — revoki
    pub ui_permissions_are_granted_per_account: &'static str,
    /// UX-X1: Access
    pub ui_access: &'static str,
    /// UX-X1: Home branch
    pub ui_home_branch: &'static str,
    /// UX-X1: The branch this account starts in when it signs in.
    pub ui_the_branch_this_account_starts: &'static str,
    /// UX-X1: English
    pub ui_english: &'static str,
    /// UX-X1: Active (can sign in)
    pub ui_active_can_sign_in: &'static str,
    /// UX-X1: You cannot deactivate your own account, and the last active account cannot be deactivated.
    pub ui_you_cannot_deactivate_your_own: &'static str,
    /// UX-X1: Hide inactive accounts
    pub ui_hide_inactive_accounts: &'static str,
    /// UX-X1: Show inactive accounts
    pub ui_show_inactive_accounts: &'static str,
    /// UX-X1: Last login (JST)
    pub ui_last_login_jst: &'static str,
    /// UX-X1: (you)
    pub ui_you: &'static str,
    /// UX-X1: Staff member
    pub ui_staff_member: &'static str,
    /// UX-X1: Expires (JST)
    pub ui_expires_jst: &'static str,
    /// UX-X1: — this session
    pub ui_this_session: &'static str,
    /// UX-X1: Current session
    pub ui_current_session: &'static str,
    /// UX-X1: Revoke
    pub ui_revoke: &'static str,
    /// UX-X1: Ordering URL for {} (shown once — print it for the QR code now):
    pub ui_ordering_url_for_shown_once: &'static str,
    /// UX-X1: Open the printable QR sheet
    pub ui_open_the_printable_qr_sheet: &'static str,
    /// UX-X1: — opening it ends this one-time display. It works on this server's address. It will not be
    pub ui_opening_it_ends_this_one: &'static str,
    /// UX-X1: Table label
    pub ui_table_label: &'static str,
    /// UX-X1: Deactivate
    pub ui_deactivate: &'static str,
    /// UX-X1: Activate
    pub ui_activate: &'static str,
    /// UX-X1: New table
    pub ui_new_table: &'static str,
    /// UX-X1: The name staff and customers see for the table, for example T1 or Counter 2.
    pub ui_the_name_staff_and_customers: &'static str,
    /// UX-X1: Add table
    pub ui_add_table: &'static str,
    /// UX-X1: Label
    pub ui_label: &'static str,
    /// UX-X1: Rename
    pub ui_rename: &'static str,
    /// UX-X1: Token
    pub ui_token: &'static str,
    /// UX-X1: Activation
    pub ui_activation: &'static str,
    /// Sold-outs list: title and the Items page button (UX-M6, UQ2-5).
    pub soldouts_title: &'static str,
    /// Sold-outs list: what it does (UX-M6).
    pub soldouts_intro: &'static str,
    /// Sold-outs list: the name filter (UX-M6).
    pub soldouts_filter: &'static str,
    /// Sold-outs list: a tracked item at stock 0 (UX-M6).
    pub soldouts_locked: &'static str,
    /// Sold-outs list: save with the change count (UX-M6).
    pub soldouts_save: &'static str,
    /// Sold-outs list: save, before any change (UX-M6).
    pub soldouts_save_plain: &'static str,
    /// Sold-outs list: leave without saving (UX-M6).
    pub soldouts_cancel: &'static str,
    /// Sold-outs list: the result toast (UX-M6).
    pub soldouts_updated: &'static str,
    /// Sold-outs list: refused, changed elsewhere (UX-M6).
    pub soldouts_stale: &'static str,
    /// Home badge: orders in flight (UX-M1).
    pub home_badge_in_flight: &'static str,
    /// Home badge: placed orders on the kitchen display (UX-M1).
    pub home_badge_new: &'static str,
    /// Home badge: bills waiting (UX-M1).
    pub home_badge_waiting: &'static str,
    /// Home badge: unresolved print failures (UX-M1).
    pub home_badge_problem: &'static str,
    /// Home badge: open staff calls (UX-M1, UQ2-4).
    pub home_badge_calls: &'static str,
    /// Home badge: orders ready to hand over (UX-M1, UQ2-4).
    pub home_badge_ready: &'static str,
    /// Home badge: joins two counts (UX-M1).
    pub home_badge_join: &'static str,
    /// Board presets: the group's name (UX-K6).
    pub board_preset_label: &'static str,
    /// Board preset: everything (UX-K6).
    pub board_preset_all: &'static str,
    /// Board preset: placed and cooking (UX-K6).
    pub board_preset_kitchen: &'static str,
    /// Board preset: ready, to serve and calls (UX-K6).
    pub board_preset_service: &'static str,
    /// Board preset with nothing to show (UX-K6).
    pub board_preset_empty: &'static str,
    /// Board preset empty state: back to All (UX-K6).
    pub board_preset_show_all: &'static str,
    /// Register: the Popular today row heading (UX-C6).
    pub pos_popular_today: &'static str,
    /// Billing floor: the tile's payment shortcut (UX-C3).
    pub billing_take_payment: &'static str,
    /// Payment panel: the amount this payment collects (UX-C1).
    pub pay_to_collect: &'static str,
    /// Payment panel: cash tendered below the amount (UX-C1).
    pub pay_short: &'static str,
    /// Payment panel: cash with no tendered amount yet (UX-C1).
    pub pay_enter_tendered: &'static str,
    /// Payment panel: open the part-payment amount (UX-C1, DV-20).
    pub pay_part_toggle: &'static str,
    /// Empty state: notices list (UX-X7).
    pub empty_notices: &'static str,
    /// Empty state action: notices list (UX-X7).
    pub empty_notices_action: &'static str,
    /// Empty state: content pages list (UX-X7).
    pub empty_pages: &'static str,
    /// Empty state action: content pages list (UX-X7).
    pub empty_pages_action: &'static str,
    /// Empty state: staff accounts list (UX-X7).
    pub empty_staff: &'static str,
    /// Empty state: active sessions list (UX-X7).
    pub empty_staff_sessions: &'static str,
    /// Empty state: audit log (UX-X7).
    pub empty_audit: &'static str,
    /// Empty state: tables list and billing floor (UX-X7).
    pub empty_tables: &'static str,
    /// Empty state action: add a table (UX-X7).
    pub empty_tables_action: &'static str,
    /// Empty state: billing list view (UX-X7).
    pub empty_billing_rows: &'static str,
    /// Empty state: register slip (UX-X7).
    pub empty_slip: &'static str,
    /// Empty state: held receipts (UX-X7).
    pub empty_held: &'static str,
    /// Empty state: orders board (UX-X7).
    pub empty_orders: &'static str,
    /// Empty state action: clear the board filters (UX-X7).
    pub empty_orders_clear: &'static str,
    /// Empty state: bill items (UX-X7).
    pub empty_bill_items: &'static str,
    /// Empty state: bill payments (UX-X7).
    pub empty_bill_payments: &'static str,
    /// Empty state: bill refunds (UX-X7).
    pub empty_bill_refunds: &'static str,
    /// Empty state: option registry (UX-X7).
    pub empty_options: &'static str,
    /// Empty state action: new option group (UX-X7).
    pub empty_options_action: &'static str,
    /// Empty state: option values (UX-X7).
    pub empty_option_values: &'static str,
    /// Empty state: an item's option groups (UX-X7).
    pub empty_item_options: &'static str,
    /// Empty state: branches (UX-X7).
    pub empty_branches: &'static str,
    /// Empty state: today's cash movements (UX-X7).
    pub empty_cash_movements: &'static str,
    /// Empty state: checks and closes for the date (UX-X7).
    pub empty_closing_history: &'static str,
    /// Empty state: day report, checks and closes (UX-X7).
    pub empty_report_closing: &'static str,
    /// Empty state: range report (UX-X7).
    pub empty_report_days: &'static str,
    /// Empty state: item sales report (UX-X7).
    pub empty_report_items: &'static str,
    /// Empty state: category sales report (UX-X7).
    pub empty_report_categories: &'static str,
    /// Empty state: day report, payments (UX-X7).
    pub empty_report_payments: &'static str,
    /// Empty state: day report, taxable sales (UX-X7).
    pub empty_report_tax: &'static str,
    /// Toast: the dismiss control's name (UX-X3).
    pub toast_dismiss: &'static str,
    /// Toast: the live region's label (UX-X3).
    pub toast_region: &'static str,
    /// Toast: the request never reached the server (UX-X3).
    pub toast_conn_error: &'static str,
    /// An htmx action the server refused without its own words.
    pub toast_action_error: &'static str,
    /// Confirm sheet: the generic Delete action (UX-X2).
    pub confirm_delete: &'static str,
    /// Confirm sheet: the fallback action label (UX-X2).
    pub confirm_continue: &'static str,
    /// Confirm: log out (UX-X2).
    pub confirm_logout: &'static str,
    /// Confirm: branch switch with a slip open; {} is the branch (UX-X2).
    pub confirm_branch_switch: &'static str,
    /// Confirm: branch switch consequence; {} is the slip's branch (UX-X2).
    pub confirm_branch_switch_detail: &'static str,
    /// Confirm: branch switch action (UX-X2).
    pub confirm_branch_switch_action: &'static str,
    /// Confirm: cancel order consequence (UX-X2).
    pub confirm_cancel_order_detail: &'static str,
    /// Confirm: cancel order action (UX-X2).
    pub confirm_cancel_order_action: &'static str,
    /// Confirm: remove order consequence on the bill (UX-X2).
    pub confirm_comp_detail: &'static str,
    /// Confirm: remove order action (UX-X2).
    pub confirm_comp_action: &'static str,
    /// Confirm: delete the register slip (UX-X2).
    pub confirm_delete_slip: &'static str,
    /// Confirm: delete slip consequence (UX-X2).
    pub confirm_delete_slip_detail: &'static str,
    /// Confirm: delete the selected slip lines (UX-X2).
    pub confirm_delete_selected: &'static str,
    /// Counter entry: delete the ticked lines (UX-X2).
    pub pos_delete_selected: &'static str,
    /// Confirm: delete held receipt consequence (UX-X2).
    pub drafts_delete_confirm_detail: &'static str,
    /// Confirm: record a cash payment; {} is the amount (UX-X2).
    pub confirm_pay_cash: &'static str,
    /// Confirm: record a card payment; {} is the amount (UX-X2).
    pub confirm_pay_card: &'static str,
    /// Confirm: void bill consequence (UX-X2).
    pub confirm_void_bill_detail: &'static str,
    /// Confirm: void bill action (UX-X2).
    pub confirm_void_bill_action: &'static str,
    /// Reprint refused: customer paper needs billing (SF-17).
    pub msg_reprint_needs_billing: &'static str,
    /// Reprint refused: a closing report needs register_admin.
    pub msg_reprint_needs_register_admin: &'static str,
    /// Reprint refused: drawer jobs are not copied (SF-18).
    pub msg_a_drawer_opening_cannot_be_reprinted: &'static str,
    /// Board card: return items of a paid takeout order (FN-8).
    pub board_takeout_return: &'static str,
    /// Board card: void a paid takeout order (FN-8).
    pub board_takeout_void: &'static str,
    /// Confirm: void a takeout order.
    pub confirm_void_takeout: &'static str,
    /// Confirm: takeout void consequence.
    pub confirm_void_takeout_detail: &'static str,
    /// Receipt refused: the bill was voided (SF-12).
    pub msg_no_receipt_for_a_voided_bill: &'static str,
    /// Formal receipt refused: everything paid was refunded (SF-13).
    pub msg_no_receipt_everything_refunded: &'static str,
    /// Order void refused for a table order (SF-04).
    pub msg_table_orders_void_with_the_bill: &'static str,
    /// Void refused on an unsettled bill (SF-04).
    pub msg_void_only_settled_bills: &'static str,
    /// Unlock refused: no register_admin (SF-01).
    pub msg_unlock_needs_register_admin: &'static str,
    /// Unlock refused: empty reason (SF-03).
    pub msg_an_unlock_needs_a_reason: &'static str,
    /// Unlock form: reason label.
    pub ui_unlock_reason: &'static str,
    /// Confirm: unlock a frozen bill.
    pub confirm_unlock_bill: &'static str,
    /// Confirm: unlock consequence.
    pub confirm_unlock_bill_detail: &'static str,
    /// Confirm: unlock action.
    pub confirm_unlock_bill_action: &'static str,
    /// Confirm: Z-close consequence (UX-X2).
    pub closing_close_confirm_detail: &'static str,
    /// Confirm: Z-close action (UX-X2).
    pub closing_close_action: &'static str,
    /// Confirm: delete a category; {} is its name (UX-X2).
    pub confirm_delete_category: &'static str,
    /// Confirm: delete category consequence (UX-X2).
    pub confirm_delete_category_detail: &'static str,
    /// Confirm: change an item price; {} is the new price (UX-X2).
    pub confirm_price_change: &'static str,
    /// Confirm: price change consequence; {} is the old price (UX-X2).
    pub confirm_price_change_detail: &'static str,
    /// Confirm: price change action (UX-X2).
    pub confirm_price_change_action: &'static str,
    /// Confirm: detach group consequence (UX-X2).
    pub confirm_detach_group_detail: &'static str,
    /// Confirm: detach action (UX-X2).
    pub confirm_detach_action: &'static str,
    /// Confirm: delete option group consequence (UX-X2).
    pub confirm_delete_option_group_detail: &'static str,
    /// Confirm: deactivate table consequence (UX-X2).
    pub confirm_table_deactivate_detail: &'static str,
    /// Confirm: the Deactivate action (UX-X2).
    pub confirm_deactivate: &'static str,
    /// Confirm: delete notice consequence (UX-X2).
    pub confirm_delete_notice_detail: &'static str,
    /// Confirm: delete page consequence (UX-X2).
    pub confirm_delete_page_detail: &'static str,
    /// Confirm: deactivate a staff account (UX-X2).
    pub confirm_staff_deactivate: &'static str,
    /// Confirm: staff deactivate consequence (UX-X2).
    pub confirm_staff_deactivate_detail: &'static str,
    /// Change card: the label (UX-C2).
    pub change_card_label: &'static str,
    /// Change card: {} is the tendered amount (UX-C2).
    pub change_card_tendered: &'static str,
    /// Change card: {} is the amount paid (UX-C2).
    pub change_card_paid: &'static str,
    /// Change card: the close hint (UX-C2).
    pub change_card_close: &'static str,
    /// Change card: between the tendered and paid figures (UX-C2).
    pub change_card_sep: &'static str,
    /// Counter entry: why Hold is disabled on an empty slip (UX-C7).
    pub pos_hold_reason: &'static str,
    /// Printing problems banner: exactly one failure today (UX-K7).
    pub print_banner_one: &'static str,
    /// Printing problems banner; {} is the count, 2 or more (UX-K7).
    pub print_banner_many: &'static str,
    /// Printing problems: the panel heading (UX-K7).
    pub print_heading: &'static str,
    /// Printing problems: reprint today's failures (UX-K7).
    pub print_reprint_all: &'static str,
    /// Printing problems: older failures; {} is the count (UX-K7).
    pub print_earlier: &'static str,
    /// Printing problems: the per-row Reprint button (UX-K7).
    pub print_reprint: &'static str,
    /// Printing problems: a reprint of this job is queued (UX-K7).
    pub print_reprint_pending: &'static str,
    /// Reprint all: {} reprints queued (UX-K7).
    pub print_reprints_queued: &'static str,
    /// Reprint all: exactly one reprint queued (UX-K7).
    pub print_reprints_queued_one: &'static str,
    /// Reprint all with nothing to reprint (UX-K7).
    pub print_none_today: &'static str,
    /// Print job tables: job column (UX-K7).
    pub print_col_job: &'static str,
    /// Print job tables: station column (UX-K7).
    pub print_col_station: &'static str,
    /// Print job tables: kind column (UX-K7).
    pub print_col_kind: &'static str,
    /// Print job tables: order column (UX-K7).
    pub print_col_order: &'static str,
    /// Print job tables: attempts column (UX-K7).
    pub print_col_attempts: &'static str,
    /// Print job tables: last error column (UX-K7).
    pub print_col_last_error: &'static str,
    /// Print job tables: status column (UX-K7).
    pub print_col_status: &'static str,
    /// Print job tables: queued time column (UX-K7).
    pub print_col_queued: &'static str,
    /// In-flight print jobs: heading (UX-K7).
    pub print_inflight_heading: &'static str,
    /// In-flight print jobs: what the list means (UX-K7).
    pub print_inflight_note: &'static str,
    /// Print jobs: queued, not yet taken by the printer.
    pub print_status_waiting: &'static str,
    /// Print jobs: taken by the printer, not yet confirmed.
    pub print_status_sending: &'static str,
    /// KDS: one kitchen slip failed today.
    pub kds_print_failed_one: &'static str,
    /// KDS: kitchen slips that failed today.
    pub kds_print_failed_many: &'static str,
    /// KDS: one kitchen slip is waiting for the printer.
    pub kds_print_waiting_one: &'static str,
    /// KDS: kitchen slips waiting for the printer.
    pub kds_print_waiting_many: &'static str,
    /// KDS: what to do while the kitchen printer is not printing.
    pub kds_print_check: &'static str,
    /// KDS: the ⋯ More button's accessible name (UX-K4).
    pub kds_more: &'static str,
    /// KDS and service: the tag on a newly arrived card (UX-K1).
    pub kds_new: &'static str,
    /// KDS and service: the sound toggle while off (UX-K1).
    pub alert_sound_off: &'static str,
    /// KDS and service: the sound toggle while on (UX-K1).
    pub alert_sound_on: &'static str,
    /// KDS and service: the browser blocked audio after a
    /// reload; one tap restores it (UX-K1).
    pub alert_sound_blocked: &'static str,
    /// KDS: the dark theme toggle (UX-K2).
    pub kds_dark: &'static str,
    /// KDS: the accessible name of the portrait column tabs.
    pub kds_columns_label: &'static str,
    /// KDS: the accessible name of the display toggles (UX-K1, K2).
    pub kds_display_options: &'static str,
    /// Printers: the per-station Test print button (UX-M3).
    pub printers_test_button: &'static str,
    /// Printers: the hint under Test print (UX-M3).
    pub printers_test_hint: &'static str,
    /// Printers: a TCP test in flight (UX-M3).
    pub printers_test_sending: &'static str,
    /// Printers: a CloudPRNT test not yet collected (UX-M3).
    pub printers_test_waiting: &'static str,
    /// Printers: the test printed; {} is the JST time (UX-M3).
    pub printers_test_printed: &'static str,
    /// Printers: the test failed; {} is the error (UX-M3).
    pub printers_test_failed: &'static str,
    /// Printers: no answer within 60 s (UX-M3).
    pub printers_test_no_answer: &'static str,
}

tokio::task_local! {
    /// The staff language of the request being handled, set
    /// once per staff request by the routes' locale scope
    /// (UX-X1), so error pages and handler messages built
    /// away from the session still speak the member's
    /// language.
    static REQUEST_LOCALE: Locale;
    /// The shop's name (the default branch's profile, else the
    /// configured name) for the staff request being handled:
    /// the admin shell names the shop, not a fixed brand.
    static REQUEST_SHOP_NAME: String;
}

/// Runs a staff request's handling with the shop's name in
/// scope.
pub async fn with_request_shop_name<F: std::future::Future>(name: String, work: F) -> F::Output {
    REQUEST_SHOP_NAME.scope(name, work).await
}

/// The shop's name for the request being handled; the
/// configured name outside a staff request.
pub fn shop_name() -> String {
    REQUEST_SHOP_NAME
        .try_with(Clone::clone)
        .unwrap_or_else(|_| crate::config::CONFIG.shop_name.clone())
}

impl StaffText {
    /// The shop's name, for templates (`{{ text.shop() }}`).
    pub fn shop(&self) -> String {
        shop_name()
    }
}

/// Runs a staff request's handling with its language in
/// scope (UX-X1).
pub async fn with_request_locale<F: std::future::Future>(locale: Locale, work: F) -> F::Output {
    REQUEST_LOCALE.scope(locale, work).await
}

/// The staff strings for the request being handled: the
/// member's language inside a staff request, English
/// outside one (UX-X1).
pub fn current() -> StaffText {
    texts(current_locale())
}

/// The language itself behind [`current`], for the few places
/// that choose between two stored names.
pub fn current_locale() -> Locale {
    REQUEST_LOCALE
        .try_with(|locale| *locale)
        .unwrap_or(Locale::En)
}

/// Resolves the string set for the locale.
pub fn texts(locale: Locale) -> StaffText {
    let p = |en: &'static str, ja: &'static str| pick(en, ja, locale);
    StaffText {
        ja: locale.is_ja(),
        locale: locale.as_str(),
        shell_skip_link: p("Skip to content", "コンテンツへスキップ"),
        shell_brand_suffix: p("Admin", "管理画面"),
        shell_close_menu: p("Close menu", "メニューを閉じる"),
        shell_open_menu: p("Open menu", "メニューを開く"),
        shell_nav_search_placeholder: p("Search the menu", "メニューを検索"),
        shell_global_search_placeholder: p("Search orders", "注文を検索"),
        shell_global_search_label: p("Search orders", "注文を検索"),
        shell_nav_search_label: p("Search the admin menu", "管理メニューを検索"),
        shell_nav_label: p("Admin menu", "管理メニュー"),
        shell_nav_no_match: p("No matching menu entries", "一致するメニューがありません"),
        nav_dashboard: p("Dashboard", "ダッシュボード"),
        nav_audit_log: p("Audit Log", "監査ログ"),
        error_unreadable_heading: p(
            "That request could not be read",
            "\u{30ea}\u{30af}\u{30a8}\u{30b9}\u{30c8}\u{3092}\u{8aad}\u{307f}\u{53d6}\u{308c}\u{307e}\u{305b}\u{3093}\u{3067}\u{3057}\u{305f}",
        ),
        error_unreadable_message: p(
            "A field was left empty, or a value arrived in a format this page cannot use. Nothing was saved \u{2014} go back, check the entries, and try again.",
            "\u{5165}\u{529b}\u{6b04}\u{304c}\u{7a7a}\u{3001}\u{307e}\u{305f}\u{306f}\u{5f62}\u{5f0f}\u{304c}\u{6b63}\u{3057}\u{304f}\u{3042}\u{308a}\u{307e}\u{305b}\u{3093}\u{3002}\u{4fdd}\u{5b58}\u{306f}\u{3055}\u{308c}\u{3066}\u{3044}\u{307e}\u{305b}\u{3093}\u{3002}\u{623b}\u{3063}\u{3066}\u{5165}\u{529b}\u{3092}\u{78ba}\u{8a8d}\u{3057}\u{3001}\u{3082}\u{3046}\u{4e00}\u{5ea6}\u{304a}\u{8a66}\u{3057}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}",
        ),
        nav_orders: p("Orders", "注文ボード"),
        nav_billing: p("Billing", "会計"),
        nav_counter_entry: p("Counter Entry", "注文入力"),
        nav_tables: p("Tables", "テーブル"),
        nav_register_cash: p("Register Cash", "レジ現金"),
        nav_day_closing: p("Day Closing", "点検・精算"),
        nav_reports: p("Sales Reports", "売上レポート"),
        nav_categories: p("Categories", "カテゴリー"),
        nav_items: p("Items", "商品"),
        nav_options: p("Options", "オプション"),
        nav_shop_profile: p("Shop Profile", "店舗情報"),
        nav_notices: p("Notices", "お知らせ"),
        nav_pages: p("Pages", "ページ"),
        nav_staff_accounts: p("Staff Accounts", "スタッフアカウント"),
        nav_active_sessions: p("Active Sessions", "ログインセッション"),
        nav_printers: p("Printers", "プリンター"),
        nav_heading_register: p("Register", "レジ"),
        nav_heading_sales: p("Sales", "売上"),
        nav_heading_products: p("Products", "商品管理"),
        nav_heading_settings: p("Settings", "設定"),
        nav_menu_home: p("Menu", "メニュー"),
        nav_held: p("Held Receipts", "一時保存伝票"),
        nav_branches: p("Branches", "店舗"),
        home_sold_out: p("Sold out", "売り切れ"),
        cat_colour: p("Colour", "カラー"),
        cat_short_name: p("Short name", "略称"),
        cat_code: p("Code", "コード"),
        cat_visible: p("Visible", "表示"),
        cat_delete: p("Delete", "削除"),
        cat_save_all: p("Save all", "すべて保存"),
        cat_add_row: p("Add a category", "カテゴリーを追加"),
        cat_auto_colour: p("Auto", "自動"),
        cat_saved: p("Saved.", "保存しました。"),
        cat_delete_note: p(
            "Deleting a category moves its items to Uncategorised — items are never deleted. Subcategories become top-level.",
            "カテゴリーを削除すると、商品は「未設定」へ移動します（商品は削除されません）。サブカテゴリーはトップレベルになります。",
        ),
        cat_full_edit: p("Full edit", "詳細編集"),
        menu_item_name: p("Item name", "\u{5546}\u{54c1}\u{540d}"),
        menu_price: p("Price", "\u{4fa1}\u{683c}"),
        tax_class_label: p("Tax class", "税区分"),
        tax_class_standard: p("Standard (10%)", "標準税率（10%）"),
        tax_class_reduced: p(
            "Reduced-eligible (8% takeout, 10% eat-in)",
            "軽減税率対象（持ち帰り8%・店内10%）",
        ),
        tax_class_standard_short: p("Standard", "標準"),
        tax_class_reduced_short: p("Reduced", "軽減"),
        pos_tax_context_default: p("Order default", "注文の既定"),
        item_quick_title: p("Quick register", "かんたん登録"),
        item_quick_submit: p("Register items", "登録する"),
        item_code: p("Product code", "商品コード"),
        item_barcode: p("Barcode", "バーコード"),
        item_cost_price: p("Cost price (¥)", "原価（円）"),
        side_branch_label: p("Branch", "店舗"),
        side_lang_label: p("Language", "言語"),
        side_change_password: p("Change password", "パスワード変更"),
        side_log_out: p("Log out", "ログアウト"),
        side_view_storefront: p("View the storefront", "お客様向けページを見る"),
        home: p("Home", "ホーム"),
        home_label: p("Admin home", "管理ホーム"),
        tile_order_tables_label: p("Order entry (tables)", "注文入力（テーブル）"),
        tile_order_tables_desc: p(
            "Enter orders for a table — they join the table's session.",
            "テーブルの注文を入力します。そのテーブルの伝票に追加されます。",
        ),
        tile_order_counter_label: p("Order entry (counter)", "注文入力（カウンター）"),
        tile_order_counter_desc: p(
            "Enter takeout orders at the counter.",
            "カウンターでテイクアウトの注文を入力します。",
        ),
        tile_orders_label: p("Orders", "注文ボード"),
        tile_orders_desc: p(
            "Work the orders board: advance, cancel and refund.",
            "注文ボードで進捗の管理、取消、返金を行います。",
        ),
        tile_held_label: p("Held receipts", "保留中の伝票"),
        tile_held_desc: p(
            "Receipts parked at the register, ready to recall.",
            "レジで保留した伝票を呼び出して再開できます。",
        ),
        tile_tables_label: p("Tables & QR", "テーブル・QR"),
        tile_tables_desc: p(
            "Dining tables, their QR codes and live sessions.",
            "テーブルとQRコード、利用中のセッションを管理します。",
        ),
        tile_billing_label: p("Billing", "会計"),
        tile_billing_desc: p(
            "Freeze bills and take payment.",
            "伝票を締めて、お支払いを受け付けます。",
        ),
        tile_cash_label: p("Register cash", "レジ現金"),
        tile_cash_desc: p(
            "Float, cash in and out, and the drawer.",
            "釣銭準備金、入出金、ドロワーの操作を行います。",
        ),
        tile_closing_label: p("Checks & closing", "点検・精算"),
        tile_closing_desc: p(
            "Run the register check and close the day.",
            "レジの点検と、一日の精算を行います。",
        ),
        tile_reports_label: p("Sales reports", "売上レポート"),
        tile_reports_desc: p(
            "Sales by day, item and category.",
            "日別・商品別・カテゴリー別の売上を確認します。",
        ),
        tile_products_label: p("Products", "商品"),
        tile_products_desc: p(
            "Menu items, prices, options and sold-out.",
            "商品、価格、オプション、売り切れを管理します。",
        ),
        tile_categories_label: p("Categories", "カテゴリー"),
        tile_categories_desc: p(
            "Menu categories and their order.",
            "カテゴリーと表示順を管理します。",
        ),
        tile_staff_label: p("Staff", "スタッフ"),
        tile_staff_desc: p(
            "Staff accounts and their permissions.",
            "スタッフアカウントと権限を管理します。",
        ),
        tile_printers_label: p("Printer settings", "プリンター設定"),
        tile_printers_desc: p(
            "Kitchen and receipt printers.",
            "キッチンとレシートのプリンターを設定します。",
        ),
        tile_shop_label: p("Shop settings", "店舗設定"),
        tile_shop_desc: p(
            "Shop profile, hours and tax settings.",
            "店舗情報、営業時間、税の設定を管理します。",
        ),
        tile_options_desc: p(
            "Option groups attached to items.",
            "商品に付けるオプショングループを管理します。",
        ),
        tile_branches_desc: p(
            "Branches and their settings.",
            "店舗（ブランチ）とその設定を管理します。",
        ),
        tile_sessions_desc: p(
            "Signed-in staff sessions.",
            "ログイン中のスタッフセッションを確認します。",
        ),
        tile_notices_desc: p(
            "Notices shown to customers.",
            "お客様向けのお知らせを管理します。",
        ),
        tile_pages_desc: p(
            "Information pages for customers.",
            "お客様向けの案内ページを管理します。",
        ),
        tile_audit_desc: p(
            "Every recorded staff action.",
            "記録されたスタッフの操作を確認します。",
        ),
        login_title: p("Log in", "ログイン"),
        login_email: p("Email", "メールアドレス"),
        login_password: p("Password", "パスワード"),
        login_required: p("Required", "必須"),
        nav_analytics: p("Analytics", "分析"),
        tile_dashboard_label: p("Dashboard", "ダッシュボード"),
        tile_dashboard_desc: p(
            "Today's sales, orders and alerts at a glance.",
            "本日の売上・注文・アラートをひと目で確認します。",
        ),
        dash_title: p("Dashboard", "ダッシュボード"),
        dash_note: p(
            "Every figure matches the sales reports and the day closing — they are computed from the same totals.",
            "数値は売上レポートと一日の精算に使われる集計と一致します。",
        ),
        dash_gross: p("Gross sales", "総売上"),
        dash_net: p("Net sales", "純売上"),
        dash_refunds: p("Refunds", "返金"),
        dash_refunds_count: p("refunds", "件"),
        dash_orders: p("Orders", "注文件数"),
        dash_aov: p("Average order value", "平均注文額"),
        dash_payments_received: p("Payments received", "入金額"),
        dash_status_heading: p("Orders by status", "ステータス別の注文"),
        dash_status_pending: p("Placed", "注文済み"),
        dash_status_preparing: p("Cooking", "調理中"),
        dash_status_ready: p("Ready", "受取可"),
        dash_status_completed: p("Completed", "提供済み"),
        dash_status_cancelled: p("Cancelled", "キャンセル済み"),
        dash_status_awaiting: p("Awaiting payment", "支払待ち"),
        dash_status_served: p("Served", "提供済み"),
        dash_status_voided: p("Voided", "取消済み"),
        dash_status_picked_up: p("Picked up", "受取済み"),
        dash_methods_heading: p("Payments by method", "支払い方法別の入金"),
        dash_col_method: p("Method", "支払い方法"),
        dash_col_amount: p("Amount", "金額"),
        dash_col_payments: p("Payments", "件数"),
        dash_method_cash: p("Cash", "現金"),
        dash_method_card: p("Card (external)", "カード（外部）"),
        dash_method_komoju: p("Online payment", "オンライン決済"),
        dash_no_payments: p(
            "No captured payments today.",
            "本日の入金はまだありません。",
        ),
        dash_chart_heading: p("Net sales — last 14 days", "純売上（直近14日）"),
        dash_chart_last14: p("Last 14 days", "直近14日"),
        dash_chart_prev14: p("Previous 14 days", "前14日"),
        dash_today: p("Today", "本日"),
        dash_same_weekday: p("Same day last week", "先週の同じ曜日"),
        dash_popular_items: p("Popular items", "人気商品"),
        dash_popular_categories: p("Popular categories", "人気カテゴリー"),
        dash_last7: p("Last 7 days", "直近7日"),
        dash_col_item: p("Item", "商品"),
        dash_col_category: p("Category", "カテゴリー"),
        dash_col_units: p("Units", "数量"),
        dash_col_revenue: p("Revenue", "売上"),
        dash_no_sales: p("No sales in this period.", "この期間の売上はありません。"),
        dash_no_orders: p("No orders yet.", "注文はまだありません。"),
        dash_occupancy_heading: p("Tables right now", "現在のテーブル状況"),
        dash_occupied: p("Tables occupied", "使用中のテーブル"),
        dash_active_sessions: p("Active sessions", "進行中のセッション"),
        dash_recent_heading: p("Recent orders", "最近の注文"),
        dash_col_time: p("Time", "日時"),
        dash_col_order: p("Order", "注文"),
        dash_col_place: p("Table / pickup", "テーブル・受付番号"),
        dash_col_status: p("Status", "ステータス"),
        dash_col_total: p("Total", "合計"),
        dash_kind_dine_in: p("Dine-in", "店内"),
        dash_kind_takeout: p("Takeout", "テイクアウト"),
        dash_alerts_heading: p("Needs attention", "要対応"),
        dash_alert_print_label: p("Failed print jobs", "印刷に失敗したジョブ"),
        dash_alert_no_register_admin_label: p(
            "No account can close the register",
            "レジ締めできるアカウントがありません",
        ),
        dash_alert_calls_label: p("Open staff calls", "未対応のスタッフコール"),
        dash_alert_long_label: p(
            "Sessions open over 3 hours",
            "3時間以上開いているセッション",
        ),
        dash_alert_unclosed_label: p("Yesterday was not closed", "昨日の精算が完了していません"),
        dash_alert_oldest: p("oldest", "最古"),
        dash_forbidden_title: p(
            "Dashboard is not permitted",
            "ダッシュボードを表示できません",
        ),
        dash_forbidden_body: p(
            "Your staff account does not hold the sales reports permission, which this page requires. It can be granted by an account that holds the settings permission (Staff Accounts → Edit → Permissions).",
            "このページには売上レポート権限が必要です。設定権限を持つアカウントが、スタッフアカウントの編集画面で権限を付与できます。",
        ),
        menu_parent_category: p("Parent category", "親カテゴリー"),
        menu_no_parent: p(
            "\u{2014} Top level \u{2014}",
            "\u{2014} トップレベル \u{2014}",
        ),
        menu_availability_heading: p("Availability window", "提供期間・時間"),
        menu_avail_from: p("From (date)", "開始日"),
        menu_avail_to: p("To (date)", "終了日"),
        menu_avail_weekdays: p("Days of week", "曜日"),
        menu_weekdays_short: p("Mon|Tue|Wed|Thu|Fri|Sat|Sun", "月|火|水|木|金|土|日"),
        menu_avail_start: p("Start time", "開始時刻"),
        menu_avail_end: p("End time", "終了時刻"),
        menu_avail_hint: p(
            "Leave blank for always available. A start time later than the end time runs past midnight.",
            "空欄の項目は制限なし。開始時刻が終了時刻より遅い場合は、翌日まで継続します。",
        ),
        menu_selection_heading: p("Selection rules", "選択ルール"),
        menu_selection_kind: p("Selection type", "選択方式"),
        menu_kind_single: p("Single choice", "1つだけ選択"),
        menu_kind_multi: p("Multiple choice", "複数選択可"),
        menu_min_select: p("Minimum picks", "最小選択数"),
        menu_max_select: p("Maximum picks", "最大選択数"),
        menu_required_on_item: p("Required on this item", "この商品では必須"),
        menu_required: p("Required", "必須"),
        menu_optional: p("Optional", "任意"),
        menu_option_none: p("None", "指定なし"),
        menu_bulk_link: p("Bulk / CSV", "一括操作・CSV"),
        menu_bulk_title: p("Bulk operations", "一括操作"),
        menu_bulk_scope: p("Scope", "対象"),
        menu_bulk_whole_branch: p("Whole menu", "メニュー全体"),
        menu_bulk_op: p("Operation", "操作"),
        menu_bulk_activate: p("Activate items", "商品を有効化"),
        menu_bulk_deactivate: p("Deactivate items", "商品を無効化"),
        menu_bulk_price: p("Adjust prices", "価格を調整"),
        menu_bulk_mode: p("Adjustment", "調整方法"),
        menu_bulk_fixed: p("Fixed amount (yen)", "金額（円）"),
        menu_bulk_percent: p("Percent (%)", "割合（%）"),
        menu_bulk_amount: p("Amount", "調整値"),
        menu_bulk_preview_button: p("Preview affected items", "対象を確認"),
        menu_bulk_apply_button: p("Apply", "実行する"),
        menu_bulk_count_label: p("Affected items", "対象商品"),
        menu_import_title: p("CSV import", "CSVインポート"),
        menu_export_items: p("Export items (CSV)", "商品CSVをダウンロード"),
        menu_export_categories: p("Export categories (CSV)", "カテゴリーCSVをダウンロード"),
        menu_import_kind: p("File type", "ファイル種別"),
        menu_import_kind_items: p("Items", "商品"),
        menu_import_kind_categories: p("Categories", "カテゴリー"),
        menu_import_file: p("CSV file", "CSVファイル"),
        menu_import_upload_button: p("Upload & validate", "アップロードして検証"),
        menu_import_apply_button: p("Apply import", "インポートを実行"),
        menu_import_applied: p("Applied", "実行済み"),
        menu_import_new: p("New", "新規"),
        menu_import_updated: p("Updated", "更新"),
        menu_import_errors: p("Errors", "エラー"),
        menu_unavailable_badge: p("Unavailable", "時間外"),
        menu_scheduled_badge: p("Scheduled", "期間指定"),
        menu_stock_badge_low: p("Low", "残りわずか"),
        dash_alert_stock_label: p("items are low on stock", "商品の在庫が残りわずかです"),
        nav_kitchen: p("Kitchen", "キッチン"),
        nav_service: p("Service", "サービス"),
        tile_kitchen_label: p("Kitchen display", "キッチンディスプレイ"),
        tile_kitchen_desc: p(
            "Live kitchen orders: start cooking, mark ready.",
            "厨房の注文をライブ表示。調理開始と提供準備ができます。",
        ),
        tile_service_label: p("Service", "サービス"),
        tile_service_desc: p(
            "Ready orders: serving and pickup hand-over.",
            "提供と受け渡しの待ち注文を確認できます。",
        ),
        msg_transition_forbidden: p(
            "Your role cannot make that move — kitchen and service transitions belong to their own areas.",
            "その操作はあなたの担当範囲外です。キッチンとサービスの操作は、それぞれの担当が行います。",
        ),
        kds_title: p("Kitchen", "キッチン"),
        kds_placed: p("Placed", "注文済み"),
        kds_cooking: p("Cooking", "調理中"),
        kds_ready: p("Ready", "受取可"),
        kds_start_cooking: p("Start cooking", "調理開始"),
        kds_mark_ready: p("Mark ready", "提供準備完了"),
        kds_with_service: p("With service", "サービス対応中"),
        kds_ready_for_pickup: p("Ready for pickup", "受け渡し待ち"),
        kds_dine_in: p("Dine-in", "店内"),
        kds_takeout: p("Takeout", "テイクアウト"),
        kds_urgent: p("Urgent", "急ぎ"),
        kds_make_urgent: p("Mark urgent", "急ぎにする"),
        kds_clear_urgent: p("Clear urgent", "急ぎを解除"),
        kds_reject: p("Reject", "お断り"),
        kds_reject_reason: p("Reason", "理由"),
        kds_cancel_order: p("Cancel order", "注文を取消"),
        kds_back: p("Back to admin", "管理画面へ戻る"),
        kds_empty: p("No orders", "注文はありません"),
        kds_min: p("min", "分"),
        kds_hour: p("h", "時間"),
        kds_leftovers: p(
            "Leftovers from earlier days — still open",
            "前日以前の未完了分",
        ),
        kds_leftovers_more: p("more older orders", "件の古い注文"),
        kds_prep: p("Prep", "調理時間"),
        kds_under_minute: p("<1 min", "1分未満"),
        svc_title: p("Service", "サービス"),
        svc_ready_for_pickup: p("Ready for pickup", "受け渡し待ち"),
        svc_to_serve: p("To serve", "提供待ち"),
        svc_just_served: p("Just served", "提供済み"),
        svc_ready_to_serve: p("Ready to serve", "提供準備完了"),
        svc_mark_served: p("Mark served", "提供済みにする"),
        svc_mark_picked_up: p("Mark picked up", "受け渡し完了"),
        svc_from_counter: p("From the counter", "カウンター提供"),
        svc_served_at: p("served {}", "{} 提供"),
        svc_open_calls: p("Open calls", "呼び出し"),
        svc_resolve: p("Resolve", "対応済みにする"),
        svc_empty: p("Nothing waiting", "待ち注文はありません"),
        svc_pay_at_pickup: p("Pay at pickup", "受け渡し時払い"),
        svc_method_cash: p("Cash", "現金"),
        svc_method_card: p("Card", "カード"),
        svc_tendered: p("Tendered", "お預かり"),
        svc_prep: p("Prep", "調理時間"),
        bill_open_balance: p("Open balance", "\u{672a}\u{7cbe}\u{7b97}\u{6b8b}\u{9ad8}"),
        bill_open_balance_sub: p(
            "Remaining across {} open sessions",
            "\u{672a}\u{7cbe}\u{7b97}\u{30bb}\u{30c3}\u{30b7}\u{30e7}\u{30f3}{}\u{4ef6}\u{306e}\u{6b8b}\u{984d}",
        ),
        bill_unsettled: p(
            "Unsettled bills",
            "\u{672a}\u{7cbe}\u{7b97}\u{306e}\u{4f1d}\u{7968}",
        ),
        bill_unsettled_sub: p(
            "{} bill requested",
            "\u{304a}\u{4f1a}\u{8a08}\u{4f9d}\u{983c} {}\u{4ef6}",
        ),
        bill_settled_today: p(
            "Settled today",
            "\u{672c}\u{65e5}\u{7cbe}\u{7b97}\u{6e08}\u{307f}",
        ),
        bill_settled_sub: p(
            "{} bills settled",
            "{}\u{4ef6}\u{7cbe}\u{7b97}\u{6e08}\u{307f}",
        ),
        bill_settled_sub_one: p(
            "{} bill settled",
            "{}\u{4ef6}\u{7cbe}\u{7b97}\u{6e08}\u{307f}",
        ),
        billing_waiting: p("waiting {}", "{}\u{5f85}\u{3061}"),
        billing_view_tiles: p("Tiles", "\u{30bf}\u{30a4}\u{30eb}"),
        billing_view_list: p("List", "\u{30ea}\u{30b9}\u{30c8}"),
        billing_tile_free: p("Free", "\u{7a7a}\u{5e2d}"),
        billing_tile_occupied: p("Occupied", "\u{5229}\u{7528}\u{4e2d}"),
        billing_tile_bill_requested: p(
            "Bill requested",
            "\u{304a}\u{4f1a}\u{8a08}\u{4f9d}\u{983c}",
        ),
        bill_discount_head: p("Bill discount", "\u{4f1a}\u{8a08}\u{5272}\u{5f15}"),
        bill_discount_none: p("No discount", "\u{5272}\u{5f15}\u{306a}\u{3057}"),
        bill_discount_yen_off: p("\u{00a5} off", "\u{5186}\u{5f15}\u{304d}"),
        bill_discount_percent_off: p("% off", "%\u{5f15}\u{304d}"),
        bill_discount_kind_label: p("Discount kind", "\u{5272}\u{5f15}\u{306e}\u{7a2e}\u{985e}"),
        bill_discount_value_label: p(
            "Value (yen or percent)",
            "\u{5024}\u{5f15}\u{304d}\u{984d}\u{ff08}\u{5186}\u{307e}\u{305f}\u{306f}%\u{ff09}",
        ),
        bill_discount_value_placeholder: p("Value", "\u{91d1}\u{984d} / %"),
        bill_discount_label_label: p(
            "Label (printed on the receipt)",
            "\u{30ec}\u{30b7}\u{30fc}\u{30c8}\u{306b}\u{5370}\u{5b57}\u{3059}\u{308b}\u{8868}\u{8a18}",
        ),
        bill_discount_label_placeholder: p(
            "Receipt label",
            "\u{30ec}\u{30b7}\u{30fc}\u{30c8}\u{8868}\u{8a18}",
        ),
        bill_discount_applied_yen: p(
            "Discount applied: {} off",
            "\u{5272}\u{5f15}\u{9069}\u{7528}\u{ff1a}{}\u{5f15}\u{304d}",
        ),
        bill_discount_applied_percent: p(
            "Discount applied: {}% off",
            "\u{5272}\u{5f15}\u{9069}\u{7528}\u{ff1a}{}%\u{5f15}\u{304d}",
        ),
        billing_state_open: p("Open", "\u{5229}\u{7528}\u{4e2d}"),
        billing_state_bill_requested: p(
            "Bill requested",
            "\u{304a}\u{4f1a}\u{8a08}\u{4f9d}\u{983c}",
        ),
        billing_state_bill_started: p("Bill started", "会計開始"),
        billing_state_closed: p("Settled", "\u{7cbe}\u{7b97}\u{6e08}\u{307f}"),
        billing_state_voided: p("Voided", "\u{53d6}\u{6d88}\u{6e08}\u{307f}"),
        billing_no_change: p("No change", "お釣りなし"),
        billing_change: p("Change to return", "お釣り"),
        table_seats_label: p("Seats", "席数"),
        table_seats_hint: p(
            "Optional. How many guests the table seats (1–99).",
            "任意。このテーブルの席数（1〜99）。",
        ),
        table_seats_count: p("{} seats", "{}席"),
        table_seats_one: p("1 seat", "1席"),
        table_seats_error: p(
            "Seats must be a whole number from 1 to 99, or blank.",
            "席数は1〜99の整数で入力するか、空欄にしてください。",
        ),
        table_save: p("Save", "保存"),
        comp_cancel_refused_heading: p("Use Remove from bill", "「会計から除外」を使ってください"),
        comp_cancel_refused: p(
            "This order has been served, so it can no longer be cancelled from the board. A register admin removes it from the bill, with a reason.",
            "この注文は提供済みのため、注文ボードからは取消できません。レジ管理者が理由を添えて会計から除外します。",
        ),
        comp_heading: p("Remove from bill", "会計から除外"),
        comp_note: p(
            "For a served order the guest will not pay for. The order is cancelled with your reason and its stock is not returned. Not possible once a payment is recorded: use a refund.",
            "提供済みで、お客様にご負担いただかない注文に使います。理由とともに注文を取消し、在庫は戻りません。支払いの記録後はできません（返金を使ってください）。",
        ),
        comp_order_label: p("Order", "注文"),
        comp_reason_label: p("Reason", "理由"),
        comp_button: p("Remove from bill", "会計から除外する"),
        comp_confirm: p(
            "Remove this order from the bill?",
            "この注文を会計から除外しますか？",
        ),
        comp_done: p(
            "Order #{} was removed from the bill.",
            "注文 #{} を会計から除外しました。",
        ),
        comp_refused_no_reason: p(
            "Enter a reason to remove an order from the bill.",
            "会計から除外する理由を入力してください。",
        ),
        comp_refused_status: p(
            "Only a served or ready order can be removed from the bill.",
            "会計から除外できるのは、提供済みまたは受け渡し待ちの注文だけです。",
        ),
        comp_refused_payment: p(
            "This bill already has a payment. Use a refund instead.",
            "この会計には支払いが記録されています。返金を使ってください。",
        ),
        comp_refused_closed: p(
            "This bill is closed. Use a refund or a void instead.",
            "この会計は締められています。返金または取消を使ってください。",
        ),
        comp_refused_moved: p(
            "This order has already changed. Reload the page.",
            "この注文はすでに変更されています。ページを再読み込みしてください。",
        ),
        bill_unlock_has_payment: p(
            "A payment is already recorded on this bill, so it cannot be unlocked. Take the rest of the payment, or use a refund.",
            "この会計には支払いが記録済みのため、ロック解除できません。残りをお支払いいただくか、返金をご利用ください。",
        ),
        comp_refused_permission: p(
            "Removing an order from the bill needs the register admin permission.",
            "会計からの除外にはレジ管理の権限が必要です。",
        ),
        pay_amount_label: p("Amount (yen)", "金額（円）"),
        pay_amount_hint: p(
            "Starts at the balance due. Enter less to take part of the bill now (split payment).",
            "初期値は残額です。少なく入力すると、その金額だけを先に受け取ります（分割払い）。",
        ),
        pay_method_label: p("Method", "支払方法"),
        pay_method_cash: p("Cash", "現金"),
        pay_method_card: p("Card (external terminal)", "カード（外部端末）"),
        pay_method_square: p("Card (Square)", "カード（Square）"),
        square_send_button: p("Send to terminal", "端末へ送信"),
        square_waiting_title: p("Waiting for the terminal", "端末でのお支払い待ち"),
        square_waiting_note: p(
            "The amount is showing on the terminal. This page updates on its own when the guest pays.",
            "金額は端末に表示されています。お客様のお支払いが完了すると、この画面は自動で更新されます。",
        ),
        square_cancel_button: p("Cancel the terminal payment", "端末の支払いを取り消す"),
        square_unreachable: p(
            "The terminal could not be reached. Check it is on and online, then try again.",
            "端末に接続できませんでした。端末の電源と通信状態を確認して、もう一度お試しください。",
        ),
        msg_square_refund_unconfirmed: p(
            "This Square payment has no confirmed payment ID at Square yet, so it cannot be refunded.",
            "このSquare支払いは、Square側の決済IDがまだ確認できていないため返金できません。",
        ),
        msg_square_refund_failed: p(
            "Square did not accept the refund, so nothing was recorded. Please try again or check the Square dashboard.",
            "Squareが返金を受け付けなかったため、返金は記録されていません。もう一度お試しいただくか、Squareの管理画面でご確認ください。",
        ),
        pay_tendered_label: p("Tendered (cash only, yen)", "お預かり（現金のみ・円）"),
        pay_record_button: p("Record payment", "支払いを記録"),
        pay_amount_invalid: p(
            "Enter an amount from ¥1 up to the balance due ({}).",
            "1円から残額（{}）までの金額を入力してください。",
        ),
        pay_part_recorded: p(
            "{} recorded. {} still due.",
            "{}を記録しました。残り{}です。",
        ),
        pos_pay_heading: p("Payment", "お支払い"),
        pos_pay_at_pickup: p("Pay at pickup", "受け渡し時に支払い"),
        pos_pay_now: p("Pay now", "今すぐ支払い"),
        pos_pay_place_button: p("Record payment & place", "支払いを記録して注文"),
        pos_pay_tendered_missing: p(
            "Enter the cash tendered.",
            "お預かり金額を入力してください。",
        ),
        pos_pay_short: p(
            "The cash tendered ({}) is less than the total ({}).",
            "お預かり（{}）が合計（{}）に足りません。",
        ),
        pos_pay_mismatch: p(
            "The amount does not match this order's total. Nothing was recorded.",
            "金額が注文の合計と一致しません。何も記録していません。",
        ),
        pos_pay_day_closed: p(
            "Today's register is already closed, so a payment cannot be taken now. Nothing was recorded; choose Pay at pickup.",
            "本日のレジは締め済みのため、今は会計できません。何も記録していません。「受け渡し時に支払い」を選んでください。",
        ),
        pos_pay_total_changed: p(
            "The total is now {}. Nothing was recorded. Check the amount and take the payment again.",
            "合計が{}に変わりました。まだ記録していません。金額を確認して、もう一度支払いを記録してください。",
        ),
        pos_pay_tendered_unreadable: p(
            "Enter the amount received as a whole number of yen.",
            "お預かり金額は円単位の数字で入力してください。",
        ),
        pos_quote_after: p("After the discount: {1} (−{2})", "割引後：{1}（−{2}）"),
        pos_session_frozen: p(
            "This table's bill has been requested, so the session is frozen. Unlock the bill on the Billing screen to enter orders again.",
            "このテーブルは会計依頼済みのため、注文を変更できません。会計画面で会計のロックを解除してから入力してください。",
        ),
        pos_lines_at_rate: p("{1} lines at {2}%", "{2}%対象 {1}行"),
        pos_line_percent_off: p("{1}% off −{2}", "{1}%引き −{2}"),
        pos_add_full: p(
            "This line already has 20, the most it can hold. Nothing was added.",
            "この行はすでに上限の20個です。追加していません。",
        ),
        pos_add_partly: p(
            "Only {} added. One line holds 20 at most.",
            "{}個だけ追加しました。1行の上限は20個です。",
        ),
        branch_switch_refused_heading: p(
            "That branch is not available to this account",
            "このアカウントではその店舗を使えません",
        ),
        branch_switch_refused_body: p(
            "Your role works in your home branch only, or in the branches assigned to you. Ask an owner to assign the branch on your account page.",
            "この役割では、所属店舗または割り当てられた店舗だけを使えます。店舗の割り当てはオーナーにアカウント画面で依頼してください。",
        ),
        staff_extra_branches_label: p("Additional branches", "追加の店舗"),
        staff_extra_branches_hint: p(
            "Administrators can also work in the branches ticked here, besides their home branch. Other roles work in their home branch only; owners and super administrators reach every branch.",
            "管理者は所属店舗に加えて、ここでチェックした店舗でも作業できます。ほかの役割は所属店舗のみ、オーナーとスーパー管理者はすべての店舗を使えます。",
        ),
        branch_code_label: p("Takeout code", "テイクアウト用コード"),
        branch_code_hint: p(
            "Short code for this branch's takeout link: lowercase letters, digits and hyphens, up to 32 characters. Leave blank on a new branch to use b plus its number. Changing it breaks links already printed.",
            "この店舗のテイクアウト用リンクの短いコードです。半角英小文字・数字・ハイフン、32文字まで。新しい店舗で空欄にすると「b＋店舗番号」になります。変更すると印刷済みのリンクは使えなくなります。",
        ),
        branch_code_link_label: p("Takeout link:", "テイクアウト用リンク："),
        branch_code_required: p(
            "Enter a takeout code.",
            "テイクアウト用コードを入力してください。",
        ),
        branch_code_invalid: p(
            "Use lowercase letters, digits and hyphens only (up to 32, not starting with a hyphen).",
            "半角英小文字・数字・ハイフンのみ使えます（32文字まで、先頭にハイフンは使えません）。",
        ),
        branch_code_taken: p(
            "Another branch already uses this code.",
            "このコードはほかの店舗で使われています。",
        ),
        closing_intro: p(
            "A check (点検, X) records a count and changes nothing — run it any number of times. A close (精算, Z) certifies the day: afterwards no cash movements or refunds can be recorded for it. Tables with orders are never closed automatically; while any bill is still open, closing the day needs the confirmation below.",
            "点検（X）は現金を数えて記録するだけで、何も変わりません。何度でも行えます。精算（Z）はその日を確定します。確定後は、その日の入出金や返金を記録できません。注文のあるテーブルが自動で閉じられることはありません。未会計の伝票がある間は、下の確認にチェックを入れないと精算できません。",
        ),
        closing_open_heading: p("Still open", "未完了"),
        closing_open_bills_note: p(
            "These tables have orders and are still open. Settle them on the billing screen, or tick the confirmation to close the day with them open — a table that pays tomorrow is tomorrow's sales.",
            "以下のテーブルには注文があり、まだ会計が終わっていません。会計画面で精算するか、確認にチェックを入れて未会計のまま精算してください。翌日に支払われた分は翌日の売上になります。",
        ),
        closing_open_col_table: p("Table", "テーブル"),
        closing_open_col_opened: p("Opened", "開始"),
        closing_open_col_total: p("Total", "合計"),
        closing_open_col_balance: p("Balance", "未払額"),
        closing_open_empty_sessions: p(
            "{} table session(s) open without orders",
            "注文のないテーブル {} 件",
        ),
        closing_open_drafts: p("{} held receipt(s) still open", "保留中の伝票 {} 件"),
        closing_open_bills_check: p(
            "I have checked the open bills",
            "未会計の伝票を確認しました",
        ),
        closing_open_bills_unconfirmed: p(
            "The day was not closed: bills are still open. Tick “I have checked the open bills” to close it anyway.",
            "精算していません。未会計の伝票があります。このまま精算する場合は「未会計の伝票を確認しました」にチェックを入れてください。",
        ),
        counter_hold_empty: p(
            "Nothing to hold — add items to the receipt first.",
            "保留できません。先に商品を追加してください。",
        ),
        drafts_delete: p("Delete", "削除"),
        drafts_delete_confirm: p("Delete this held receipt?", "この保留伝票を削除しますか？"),
        drafts_deleted: p("Held receipt deleted.", "保留伝票を削除しました。"),
        closing_close_confirm: p("Close {}?", "{}の営業日を精算しますか？"),
        closing_day_label: p("Business day to close", "精算する営業日"),
        closing_day_closed_label: p("Business day (closed)", "営業日（精算済み）"),
        closing_day_past_label: p("Past business day", "過去の営業日"),
        closing_after_midnight: p(
            "It is after midnight, but the business day changes at {1}. Until then you are closing {2}.",
            "日付は変わりましたが、営業日は {1} に切り替わります。それまでは {2} の精算です。",
        ),
        confirm_delete_option_group: p(
            "Delete this option group?",
            "このオプショングループを削除しますか？",
        ),
        confirm_void_bill: p("Void this bill?", "この会計を取り消しますか？"),
        confirm_delete_notice: p("Delete this notice?", "このお知らせを削除しますか？"),
        confirm_delete_page: p("Delete this page?", "このページを削除しますか？"),
        pay_pad_exact: p("Exact", "ちょうど"),
        pay_pad_clear: p("Clear", "クリア"),
        print_dismiss: p("Dismiss", "対応済みにする"),
        print_dismiss_reason: p("Reason (required)", "理由（必須）"),
        print_dismiss_reason_required: p(
            "Enter a reason to dismiss a printing problem.",
            "対応済みにするには理由を入力してください。",
        ),
        home_no_areas: p(
            "No areas have been granted to your account. Ask a manager.",
            "このアカウントには利用できる機能がまだありません。管理者に依頼してください。",
        ),
        billing_tile_paying_at_register: p("Paying at register", "レジ支払い"),
        qr_title: p("Table QR", "テーブルQR"),
        qr_print: p("Print this sheet", "このシートを印刷"),
        qr_back: p("Back to tables", "テーブル一覧へ戻る"),
        qr_one_time_note: p(
            "Opening this sheet consumed the URL's one-time display — it is not shown again. Printing a new QR for the table replaces the URL, and every printed copy of this sheet stops working.",
            "このシートを開いたため、URLの一度限りの表示は終了しました。再表示はされません。テーブルの新しいQRを印刷するとURLが変わり、印刷済みのシートはすべて使えなくなります。",
        ),
        shop_day_start_warning: p(
            "Change this only after the day is closed. From then on, sales and register movements are dated by the new time, and the day-end tidy-up (empty tables, calls, carts, held receipts) runs at it.",
            "変更は当日の締め後に行ってください。変更後は売上とレジの記録が新しい時刻で営業日に振り分けられ、日替わりの整理（空席の伝票・呼び出し・カート・保留伝票）もその時刻に行われます。",
        ),
        report_bill_discounts_label: p("Bill discounts", "会計値引き"),
        report_net_after_bill_discounts: p("Net after bill discounts", "会計値引き後の純売上"),
        staff_lang_label: p("Language", "表示言語"),
        staff_lang_help: p(
            "The language the admin screens use when this account signs in.",
            "このアカウントでサインインしたときの管理画面の表示言語です。",
        ),
        board_all_statuses: p("All statuses", "すべての状態"),
        board_all_kinds: p("All kinds", "すべての種別"),
        board_prep: p("Prep {}", "調理 {}"),
        board_staff_entry: p("Staff entry · {}", "スタッフ入力 · {}"),
        confirm_delete_value: p("Delete this value?", "この選択肢を削除しますか？"),
        confirm_cancel_order: p("Cancel this order?", "この注文を取り消しますか？"),
        confirm_detach_group: p(
            "Detach this group from the item?",
            "このオプショングループを商品から外しますか？",
        ),
        confirm_table_deactivate: p("Deactivate {}?", "{}を無効にしますか？"),
        pay_pad_label: p("Tendered amount keypad", "預かり金額のテンキー"),
        ce_title: p("Counter Order Entry", "カウンター注文入力"),
        ce_custom_item: p("Custom item", "自由入力の商品"),
        ce_custom_name: p("Name", "商品名"),
        ce_custom_price: p("Price (incl. tax)", "価格（税込）"),
        ce_custom_quantity: p("Quantity", "数量"),
        ce_custom_add: p("Add custom item", "自由入力の商品を追加"),
        pos_delete_slip: p("Delete slip", "伝票を削除"),
        pos_hold: p("Hold", "保留"),
        pos_place_order: p("Place order", "注文する"),
        pos_customer_step: p("Name & payment", "お名前・お支払い"),
        pos_choose_table: p("Choose a table first", "先にテーブルを選んでください"),
        pos_mode_label: p("Mode", "区分"),
        pos_tax_new_lines: p("Tax for new lines", "新しい明細の税区分"),
        pos_eat_in: p("Eat-in", "店内飲食"),
        pos_aria_current_order: p("Current order", "現在の注文"),
        pos_aria_line_tax: p("Eat-in or takeout", "店内飲食かテイクアウトか"),
        pos_aria_discount_kind: p("Discount kind", "値引きの種類"),
        pos_aria_discount_value: p("Discount value", "値引きの値"),
        pos_aria_select_line: p("Select line", "明細を選択"),
        report_voids_label: p("Voids", "取消"),
        report_voids_count_label: p("Voids recorded", "取消件数"),
        report_voids_note: p(
            "Voided bills are shown for reference only. Their orders are already out of sales, so voids are not subtracted from net sales.",
            "取消した会計は参考として表示しています。注文はすでに売上から除かれているため、純売上からは差し引きません。",
        ),
        pos_paid_notice: p("Paid {} · change {}", "支払済 {}・お釣り {}"),
        order_paid_badge: p("Paid", "支払済"),
        board_tab_all: p("All", "すべて"),
        board_tab_inflight: p("In flight", "進行中"),
        board_tab_print: p("Orders with print problems", "印刷失敗のある注文"),
        board_tab_empty: p(
            "No orders in this view.",
            "この表示に該当する注文はありません",
        ),
        board_tabs_label: p("Order views", "注文の表示"),
        board_card_order_id: p("Order ID", "注文番号"),
        board_card_print_failed: p("Print failed", "印刷に失敗しました"),
        all_day_label: p("All day", "注文済み・調理中の合計"),
        svc_tables: p("At the tables", "テーブル対応"),
        svc_card_serve: p("Serve {}", "提供 {}件"),
        svc_card_call: p("Call: {}", "呼び出し: {}"),
        pos_undo_removed_one: p("Removed 1 line", "1行を削除しました"),
        pos_undo_removed_many: p("Removed {} lines", "{}行を削除しました"),
        pos_undo_button: p("Undo", "元に戻す"),
        pos_undo_too_late: p("Too late to undo.", "元に戻せる時間を過ぎました。"),
        pos_scan_not_found: p(
            "No item with barcode {}",
            "バーコード {} の商品はありません",
        ),
        pos_scan_sold_out: p("{} is sold out", "{}は売り切れです"),
        item_form_advanced: p("Advanced", "詳細設定"),
        item_form_advanced_hint: p(
            "Codes, cost, printer, display, availability, stock",
            "コード・原価・プリンター・表示・提供時間・在庫",
        ),
        item_form_codes_printing: p("Codes and printing", "コードと印刷"),
        item_preview_title: p("Guest preview", "お客様の画面"),
        item_preview_note: p("Updates as you type.", "入力に合わせて変わります。"),
        item_preview_ja: p("Japanese", "日本語"),
        item_preview_en: p("English", "英語"),
        setup_title: p("Set up this branch", "この店舗の準備"),
        setup_tile_desc: p("Steps to get this branch ready", "開店までの設定項目"),
        setup_progress: p("{1} of {2} done", "{2}項目中 {1}項目 完了"),
        setup_step_shop: p(
            "Shop details: name, address and phone",
            "店舗情報（店名・住所・電話番号）",
        ),
        setup_step_invoice: p("Invoice registration number", "インボイス登録番号"),
        setup_step_day_start: p("Business-day start time", "営業日の切り替え時刻"),
        setup_step_printers: p(
            "Printers: a test print that printed",
            "プリンター（テスト印刷の成功）",
        ),
        setup_step_menu: p(
            "Menu: at least one item on sale",
            "メニュー（販売中の商品1品以上）",
        ),
        setup_step_tables: p("Tables and QR codes", "テーブルとQRコード"),
        setup_step_staff: p("Staff: at least two accounts", "スタッフ（2名以上）"),
        setup_state_done: p("Done", "完了"),
        setup_state_na: p("Not applicable", "対象外"),
        setup_state_open: p("To do", "未完了"),
        setup_mark_na: p("Mark not applicable", "対象外にする"),
        setup_unmark_na: p("Undo", "取り消す"),
        page_help: p("About this page", "このページについて"),
        bill_more_returns: p("Returns and voids", "返品・取消"),
        print_err_unreachable: p(
            "The printer did not answer. Check it is on and connected to the network.",
            "プリンターが応答しません。電源とネットワークの接続を確認してください。",
        ),
        print_err_address: p(
            "The printer address could not be found. Check the printer settings.",
            "プリンターのアドレスが見つかりません。プリンター設定を確認してください。",
        ),
        print_err_paper: p(
            "The printer is out of paper or its cover is open.",
            "用紙切れか、プリンターのカバーが開いています。",
        ),
        print_err_retired: p(
            "This job was taken off the queue.",
            "このジョブは印刷待ちから外されました。",
        ),
        print_err_other: p(
            "The print did not go through. Try Reprint, then check the printer.",
            "印刷できませんでした。再印刷を試してから、プリンターを確認してください。",
        ),
        print_err_details: p("Details", "詳細"),
        print_show_jobs: p("Show the jobs ({})", "ジョブを表示（{}件）"),
        board_filters_toggle: p("Filters", "絞り込み"),
        hp_title: p("Homepage words", "ホームページの文章"),
        hp_intro: p(
            "The words and story photo on your guest homepage. A field left empty is hidden; English falls back to Japanese.",
            "お客様向けホームページの文章とストーリー写真です。空欄の項目は表示されません。英語が空欄のときは日本語を表示します。",
        ),
        hp_view: p("View the homepage", "ホームページを見る"),
        hp_back_to_shop: p("Back to the shop profile", "店舗情報に戻る"),
        hp_no_profile: p(
            "Save the shop profile for this branch first.",
            "先にこの店舗の店舗情報を保存してください。",
        ),
        hp_section_top: p("Top of the page", "ページ上部"),
        hp_section_story: p("Story", "ストーリー"),
        hp_tagline: p("Tagline", "キャッチコピー"),
        hp_tagline_help: p(
            "A short line above the title, for example the kind of food.",
            "タイトルの上に出る短い一行です（例：料理のジャンル）。",
        ),
        hp_hero: p("Main title", "メインタイトル"),
        hp_hero_help: p(
            "Left empty, the page shows a plain ordering line.",
            "空欄のときは、注文の案内文を表示します。",
        ),
        hp_marquee: p("Moving band", "流れる帯の文字"),
        hp_marquee_help: p(
            "Words that scroll across the page, for example dish names. Guests can pause it.",
            "ページを横に流れる文字です（例：料理名）。お客様は止めることができます。",
        ),
        hp_story_title: p("Story heading", "ストーリーの見出し"),
        hp_story_body: p("Story text", "ストーリー本文"),
        hp_story_photo: p("Story photo", "ストーリーの写真"),
        hp_story_photo_open: p("Open the item list", "商品一覧を開く"),
        hp_story_photo_none: p("Use the main photo", "メイン写真を使う"),
        hp_ja: p("Japanese", "日本語"),
        hp_en: p("English", "英語"),
        hp_link: p(
            "Edit the homepage words and story",
            "ホームページの文章とストーリーを編集",
        ),
        hp_too_long: p("Up to {} characters.", "{}文字以内で入力してください。"),
        hp_bad_item: p(
            "Choose an item from the list.",
            "一覧から商品を選んでください。",
        ),
        hp_bad_hero: p(
            "Choose a photo from the list.",
            "一覧から写真を選んでください。",
        ),
        hp_hero_photo: p("Main photo", "メイン写真"),
        hp_hero_photo_auto: p(
            "Choose automatically (a recommended dish)",
            "自動で選ぶ（おすすめの料理）",
        ),
        hp_hero_photo_open: p("Open the photo list", "写真一覧を開く"),
        hp_hero_photo_help: p(
            "Photos come from your menu items. Add or change them on each item's page.",
            "写真は商品に登録したものから選べます。追加・変更は各商品の画面で行います。",
        ),
        hp_hero_photo_current: p("Current main photo", "現在のメイン写真"),
        hp_sections_title: p("Food & drink sections", "料理・ドリンクのセクション"),
        hp_sections_help: p(
            "Each section shows one category on the homepage: its name, your story and a row of its dishes. A section shows only while its category has dishes guests can see, so a Drinks section appears once drinks are added.",
            "各セクションは、ホームページに一つのカテゴリーを表示します（名前・ストーリー・料理の写真の列）。お客様に見える料理がそのカテゴリーにあるときだけ表示されるため、ドリンクのセクションはドリンクを追加すると表示されます。",
        ),
        hp_sections_empty: p(
            "No sections yet. Add one below.",
            "まだセクションはありません。下から追加してください。",
        ),
        hp_sections_story: p("Story", "ストーリー"),
        hp_sections_story_help: p(
            "Up to 1000 characters each. English guests see the Japanese story when the English one is empty.",
            "それぞれ1000文字まで。英語が空欄のときは、英語のお客様にも日本語のストーリーを表示します。",
        ),
        hp_sections_order_help: p(
            "0 to 9999. Lower numbers come first.",
            "0〜9999。小さい数字ほど先に表示します。",
        ),
        hp_sections_add_title: p("Add a section", "セクションを追加"),
        hp_sections_category_open: p("Open the category list", "カテゴリー一覧を開く"),
        hp_sections_category_none: p("Choose a category", "カテゴリーを選んでください"),
        hp_sections_no_choices: p(
            "Every category already has a section.",
            "すべてのカテゴリーにセクションがあります。",
        ),
        hp_sections_add: p("Add section", "セクションを追加"),
        hp_sections_remove_confirm: p("Remove this section?", "このセクションを削除しますか？"),
        hp_sections_remove_detail: p(
            "Only the section leaves the homepage. The category and its dishes stay.",
            "ホームページからセクションだけを外します。カテゴリーと料理はそのまま残ります。",
        ),
        hp_sections_bad_category: p(
            "Choose a category from the list.",
            "一覧からカテゴリーを選んでください。",
        ),
        hp_sections_taken: p(
            "This category already has a section.",
            "このカテゴリーにはすでにセクションがあります。",
        ),
        hp_sections_bad_order: p(
            "Enter a whole number from 0 to 9999.",
            "0〜9999の整数で入力してください。",
        ),
        shop_map_heading: p("Map on the homepage", "ホームページの地図"),
        shop_map_help: p(
            "Shown with the address on the homepage. Without a map, the address shows on its own.",
            "ホームページの住所と一緒に表示します。地図がないときは住所だけを表示します。",
        ),
        shop_map_image: p(
            "Map image (PNG, JPEG or WebP)",
            "地図の画像（PNG・JPEG・WebP）",
        ),
        shop_map_current: p("Current map image", "現在の地図の画像"),
        shop_map_link: p("Maps link", "地図のリンク"),
        shop_map_link_placeholder: p("https://", "https://"),
        shop_map_link_help: p(
            "A link to your shop on a maps site, starting with https://. Guests open it in a new tab.",
            "地図サイトのお店のページへのリンク（https:// で始まるもの）。お客様は新しいタブで開きます。",
        ),
        shop_map_link_bad: p(
            "Enter a link that starts with https:// or http://.",
            "https:// または http:// で始まるリンクを入力してください。",
        ),
        shop_map_save: p("Save map", "地図を保存"),
        shop_map_too_large: p(
            crate::messages::IMAGE_TOO_LARGE_MESSAGE,
            "画像は20 MB以下にしてください。",
        ),
        shop_map_unsupported: p(
            crate::messages::IMAGE_UNSUPPORTED_MESSAGE,
            "対応していない画像形式です。PNG・JPEG・WebPの画像をお使いください。",
        ),
        shop_map_store_failed: p(
            crate::messages::IMAGE_STORE_FAILED_MESSAGE,
            "画像を保存できませんでした。もう一度お試しください。",
        ),
        shop_map_remove: p("Remove map image", "地図の画像を削除"),
        msg_square_refund_confirming: p(
            "The card refund is recorded and is being confirmed with Square. It shows its status here once Square answers.",
            "カード返金を記録しました。Squareに確認中です。Squareから回答があり次第、ここに状況が表示されます。",
        ),
        msg_void_square_outstanding: p(
            "This bill has a card payment through Square that is pending or not fully refunded. Cancel the checkout or refund the card under Returns and voids first.",
            "このお会計には、処理中または未返金のSquareカード決済があります。先にチェックアウトを取り消すか、「返品・取消」からカード返金してください。",
        ),
        msg_close_square_pending: p(
            "The day cannot be closed while a Square card payment is still in progress (payment #{}). Wait for it to finish or cancel it on its bill.",
            "Squareのカード決済が処理中のため、締められません（支払い #{}）。完了を待つか、お会計画面で取り消してください。",
        ),
        msg_close_square_refund_sending: p(
            "The day cannot be closed while a Square card refund is still being confirmed. Try again in a minute.",
            "Squareのカード返金を確認中のため、締められません。少し待ってからもう一度お試しください。",
        ),
        ui_square_sales_not_drawer: p(
            "Card (Square) sales (not drawer money)",
            "カード（Square）売上（ドロワー外）",
        ),
        pay_alerts_title: p("Payment alerts", "決済の確認事項"),
        pay_alert_amount_mismatch: p(
            "Square charged a different amount than this payment. Check the terminal and the Square dashboard.",
            "Squareの請求額がこの支払いと異なります。端末とSquareの管理画面を確認してください。",
        ),
        pay_alert_capture_after_cancel: p(
            "Square completed a payment that was already cancelled here. The guest may have paid twice.",
            "ここで取り消した支払いがSquareで完了しました。二重にお支払いいただいた可能性があります。",
        ),
        pay_alert_capture_on_failed: p(
            "Square completed a payment that had failed here. Check whether the guest also paid another way.",
            "ここで失敗扱いの支払いがSquareで完了しました。別の方法でもお支払いいただいていないか確認してください。",
        ),
        pay_alert_capture_on_closed_bill: p(
            "Square completed a payment after this bill was already settled. The guest may have paid twice.",
            "会計済みのお会計に対してSquareの決済が完了しました。二重にお支払いいただいた可能性があります。",
        ),
        pay_alert_capture_on_closed_day: p(
            "Square completed a payment after the day was closed.",
            "締め後にSquareの決済が完了しました。",
        ),
        pay_alert_refund_failed: p(
            "Square did not complete a card refund. Settle it with the guest another way.",
            "Squareでカード返金が完了しませんでした。別の方法でお客様に返金してください。",
        ),
        pay_alert_other: p(
            "A Square payment needs checking.",
            "Squareの決済に確認が必要です。",
        ),
        dash_alert_payments: p("Square payments to check", "確認が必要なSquare決済"),
        refund_square_confirming: p("being confirmed with Square", "Squareに確認中"),
        refund_square_failed_tag: p("not completed by Square", "Squareで未完了"),
        refund_kind_void: p("Void", "取消"),
        pay_alert_resolve: p("Mark as checked", "確認済みにする"),
        audit_forbidden_title: p(
            "The audit log is not permitted",
            "監査ログは許可されていません",
        ),
        msg_bill_date_closed: p(
            "This bill counts on a business date that is already closed, so it cannot be changed. Refund items with an item return instead.",
            "この会計は締め済みの営業日に計上されているため変更できません。商品の返品で返金してください。",
        ),
        msg_close_part_paid: p(
            "{} is partly paid. Collect the rest, or refund the part paid, before the closing.",
            "{} は一部のみ支払い済みです。締めの前に残りを受け取るか、支払い済みの分を返金してください。",
        ),
        tile_phones: p("{} phones", "スマホ{}台"),
        tile_phones_one: p("1 phone", "スマホ1台"),
        tile_new_phone: p("New phone · {}", "新しいスマホ · {}"),
        tile_blocked: p("Blocked attempt · {}", "ブロックされた操作 · {}"),
        who_phone: p("Phone {}", "スマホ {}"),
        who_staff_entry: p("Staff entry", "スタッフ入力"),
        phones_heading: p("Phones at this table", "このテーブルのスマホ"),
        phones_help: p(
            "Each phone that scanned the table QR during this visit. Remove a phone that should not order; reset to make every phone scan again.",
            "この来店中にテーブルのQRを読み取ったスマホです。注文させたくないスマホは外せます。リセットするとすべてのスマホで読み取り直しが必要になります。",
        ),
        phones_joined: p("Joined {}", "参加 {}"),
        phones_state_removed: p("Removed", "外しました"),
        phones_state_reset: p("Reset", "リセット済み"),
        phones_remove: p("Remove", "外す"),
        phones_reset: p("Reset phones", "スマホをリセット"),
        confirm_phone_remove: p(
            "Remove this phone from the table?",
            "このスマホをテーブルから外しますか？",
        ),
        confirm_phone_remove_detail: p(
            "It can no longer add or order for this visit, even if it scans again.",
            "この来店では、読み取り直しても追加や注文ができなくなります。",
        ),
        confirm_phones_reset: p(
            "Make every phone scan the table QR again?",
            "すべてのスマホでQRを読み取り直してもらいますか？",
        ),
        confirm_phones_reset_detail: p(
            "Each phone keeps the shared cart once it scans again.",
            "読み取り直したスマホは共有カートをそのまま使えます。",
        ),
        msg_phone_removed: p("Phone {} removed.", "スマホ {} を外しました。"),
        msg_phones_reset: p(
            "Phones reset. Each phone must scan the table QR again.",
            "スマホをリセットしました。各スマホでテーブルのQRを読み取り直してください。",
        ),
        board_blocked_heading: p("Blocked attempts today", "本日ブロックされた操作"),
        blocked_count: p("×{}", "{}回"),
        blocked_kind_join: p("Reopened the table link", "テーブルのリンクを再度開いた"),
        blocked_kind_add: p("Tried to add to the cart", "カートへの追加"),
        blocked_kind_order: p("Tried to place an order", "注文の送信"),
        blocked_kind_action: p(
            "Tried to call staff or ask for the bill",
            "呼び出し・お会計の依頼",
        ),
        audit_s_phone_remove: p(
            "{1} removed Phone {3} from {2}",
            "{1}が{2}からスマホ {3}を外しました",
        ),
        shop_invoice_heading: p("Invoice details", "インボイス（適格請求書）の記載事項"),
        shop_invoice_help: p(
            "Formal receipts and refund slips print the issuer name, the address and phone above, and the registration number. A field left empty prints nothing.",
            "領収書と返金伝票には、発行事業者名、上の住所・電話番号、登録番号を印刷します。空欄の項目は印刷しません。",
        ),
        ui_invoice_issuer_name: p(
            "Issuer name (registered name)",
            "発行事業者の氏名または名称",
        ),
        shop_invoice_issuer_help: p(
            "The name registered as a qualified-invoice issuer, when it differs from the shop name (for example, the company name).",
            "適格請求書発行事業者として登録した名称です。店名と異なる場合に入力してください（例: 会社名）。",
        ),
        shop_invoice_number_warning: p(
            "This does not look like T followed by 13 digits. It was saved as entered; check it before receipts are printed.",
            "T と13桁の数字の形式になっていません。入力どおり保存しました。レシートを印刷する前に確認してください。",
        ),
        msg_invoice_issuer_name: p("Issuer name", "発行事業者名"),
        shop_takeout_heading: p("Takeout", "テイクアウト"),
        shop_takeout_label: p(
            "Guests can order takeout themselves",
            "お客様からのテイクアウト注文を受け付ける",
        ),
        shop_takeout_help: p(
            "Off: guests see \"Takeout is not available\" on the takeout pages. Staff can always enter takeout orders at the counter. Nothing is deleted; switching on brings the pages back.",
            "オフの間は、テイクアウトのページに「現在ご利用いただけません」と表示します。スタッフは注文入力からいつでもテイクアウトの注文を入力できます。データは削除しません。オンにすると元に戻ります。",
        ),
        shop_takeout_legal_note: p(
            "Before switching takeout on: the privacy notice for customers' names and phone numbers, and the Specified Commercial Transactions Act page, must be reviewed. Both are on hold while takeout is off.",
            "テイクアウトをオンにする前に、お客様の氏名・電話番号に関するプライバシーポリシーと、特定商取引法に基づく表記の確認が必要です。どちらもテイクアウト停止中は保留にしています。",
        ),
        audit_s_takeout_on: p(
            "{1} switched takeout on",
            "{1}がテイクアウトをオンにしました",
        ),
        audit_s_takeout_off: p(
            "{1} switched takeout off",
            "{1}がテイクアウトをオフにしました",
        ),
        audit_s_phones_reset: p(
            "{1} reset the phones of {2}",
            "{1}が{2}のスマホをリセットしました",
        ),
        setup_open_page: p("Open the checklist", "チェックリストを開く"),
        setup_all_done: p(
            "Every step is done or marked not applicable.",
            "すべての項目が完了または対象外です。",
        ),
        setup_page_help: p(
            "Each step ticks itself when the work is done. Mark a step not applicable if it does not apply to this branch.",
            "各項目は設定が済むと自動で完了になります。この店舗に当てはまらない項目は「対象外」にできます。",
        ),
        setup_no_fix: p("Another role sets this", "別の権限の担当者が設定します"),
        audit_s_setup_na: p(
            "{1} marked “{3}” not applicable on the setup checklist",
            "{1}が準備チェックリストの「{3}」を対象外にしました",
        ),
        audit_s_setup_applicable: p(
            "{1} undid “not applicable” for “{3}” on the setup checklist",
            "{1}が準備チェックリストの「{3}」の対象外を取り消しました",
        ),
        conn_reconnecting: p("Reconnecting…", "再接続しています…"),
        conn_checking: p(
            "Checking whether that went through…",
            "送信できたか確認しています…",
        ),
        closing_steps_label: p("Day-end steps", "締め作業の手順"),
        closing_step_bills: p("Open bills", "未会計の伝票"),
        closing_step_bills_none: p("None open", "未会計なし"),
        closing_step_bills_count: p("{} open", "{}件 未会計"),
        closing_step_check: p("X-check", "点検（X）"),
        closing_step_count: p("Count the drawer", "レジ内の現金を数える"),
        closing_step_close: p("Close (Z)", "締め（Z）"),
        closing_step_done: p("Done", "完了"),
        closing_step_todo: p("To do", "未完了"),
        closing_step_optional: p("Optional", "任意"),
        closing_no_count_summary: p("Can't count the drawer?", "現金を数えられない場合"),
        closing_no_count_reason: p("Reason for closing without a count", "数えずに締める理由"),
        closing_no_count_help: p(
            "The close records ¥0 counted, and the reason goes in the note and the audit log.",
            "計数は0円として記録され、理由はメモと操作履歴に残ります。",
        ),
        closing_count_or_reason: p(
            "Count the drawer, or give a reason for closing without a count.",
            "現金を数えるか、数えずに締める理由を入力してください。",
        ),
        closing_carry_needs_count: p(
            "The day was not closed: without a count there is no amount to carry forward. Count the drawer, or untick carry forward.",
            "締めは完了していません。現金を数えていないため、引き継ぐ金額がありません。現金を数えるか、引き継ぎのチェックを外してください。",
        ),
        closing_uncounted_note: p("Not counted: {}", "未計数: {}"),
        audit_s_close_uncounted: p(
            "{1} closed {2} without counting the drawer: {3}",
            "{1}が{2}を現金を数えずに締めました: {3}",
        ),
        board_card_reprint: p("Reprint", "再印刷"),
        board_card_prep: p("Preparation", "調理時間"),
        board_card_details: p("Details", "詳細"),
        board_card_more_lines: p("+{} more", "ほか{}品"),
        board_card_print: p("Print", "印刷"),
        board_card_print_ok: p("No print problems", "印刷の問題なし"),
        board_card_items: p("Items", "品目"),
        billing_rearrange_done: p("Done", "\u{5b8c}\u{4e86}"),
        billing_rearrange_hint: p(
            "Drag tiles to rearrange. The order is saved when you tap Done.",
            "\u{30bf}\u{30a4}\u{30eb}\u{3092}\u{30c9}\u{30e9}\u{30c3}\u{30b0}\u{3057}\u{3066}\u{4e26}\u{3073}\u{66ff}\u{3048}\u{3001}\u{300c}\u{5b8c}\u{4e86}\u{300d}\u{3067}\u{4fdd}\u{5b58}\u{3057}\u{307e}\u{3059}\u{3002}",
        ),
        billing_rearrange_failed: p(
            "Could not save the tile order. Please try again.",
            "\u{4e26}\u{3073}\u{9806}\u{3092}\u{4fdd}\u{5b58}\u{3067}\u{304d}\u{307e}\u{305b}\u{3093}\u{3067}\u{3057}\u{305f}\u{3002}\u{3082}\u{3046}\u{4e00}\u{5ea6}\u{304a}\u{8a66}\u{3057}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}",
        ),
        items_stat_active: p("Active items", "\u{6709}\u{52b9}\u{306a}\u{5546}\u{54c1}"),
        items_stat_sold_out: p("Sold out", "\u{58f2}\u{308a}\u{5207}\u{308c}"),
        items_stat_categories: p("Categories", "\u{30ab}\u{30c6}\u{30b4}\u{30ea}\u{30fc}"),
        items_stat_option_groups: p(
            "Option groups",
            "\u{30aa}\u{30d7}\u{30b7}\u{30e7}\u{30f3}\u{30b0}\u{30eb}\u{30fc}\u{30d7}",
        ),
        items_heading: p("Menu Items", "商品一覧"),
        items_new_item: p("New Item", "新規商品"),
        items_intro: p(
            "Dishes and drinks as customers see them. Sold-out items stay on the menu, marked and unorderable; inactive items disappear entirely.",
            "お客様に見える料理とドリンクです。売り切れの商品はメニューに表示されたまま注文できなくなります。無効な商品は完全に非表示になります。",
        ),
        items_combobox_placeholder: p(
            "Type to search, or open the list",
            "入力して検索、またはリストを開く",
        ),
        items_combobox_open_label: p("Open the list", "リストを開く"),
        items_search_placeholder: p("Name, code or barcode", "商品名・コード・バーコード"),
        items_filter_name_label: p("Name search", "商品名で検索"),
        items_filter_button: p("Filter", "絞り込み"),
        items_photos_button: p("Photos", "写真"),
        items_col_photo: p("Photo", "写真"),
        items_col_name: p("Name", "商品名"),
        items_col_category: p("Category", "カテゴリー"),
        items_col_tax: p("Tax", "税"),
        items_col_printer: p("Printer", "プリンター"),
        items_col_status: p("Status", "状態"),
        items_col_stock: p("Stock", "在庫"),
        items_col_adjust_stock: p("Adjust stock", "在庫調整"),
        items_empty: p("No items found.", "商品が見つかりません。"),
        items_pager_prev: p("Previous", "前へ"),
        items_pager_next: p("Next", "次へ"),
        items_page_text: p("Page {} of {}", "{}ページ目（全{}ページ）"),
        items_status_active: p("Active", "有効"),
        items_status_inactive: p("Inactive", "無効"),
        items_mark_sold_out: p("Mark sold out", "売り切れにする"),
        items_back_on_sale: p("Back on sale", "販売を再開する"),
        items_stock_add: p("Add", "追加"),
        items_stock_set: p("Set", "設定"),
        items_stock_subtract: p("Subtract", "減らす"),
        items_stock_waste: p("Waste", "廃棄"),
        items_stock_stop_tracking: p("Stop tracking", "追跡をやめる"),
        items_stock_action_label: p("Stock action", "在庫操作"),
        items_stock_quantity_label: p("Quantity", "数量"),
        register_qty_decrease_label: p("Decrease quantity", "数量を減らす"),
        register_qty_increase_label: p("Increase quantity", "数量を増やす"),
        items_stock_reason_label: p("Reason", "理由"),
        items_stock_reason_placeholder: p("Reason (required)", "理由（必須）"),
        items_stock_adjust_button: p("Adjust", "調整する"),
        items_filter_all_categories: p("All categories", "すべてのカテゴリー"),
        items_filter_all_stock: p("All stock", "すべての在庫"),
        items_filter_low_stock: p("Low stock", "在庫わずか"),
        items_filter_out_of_stock: p("Out of stock", "在庫切れ"),
        items_filter_tracked: p("Tracked", "追跡中"),
        items_filter_untracked: p("Untracked", "追跡なし"),
        audit_export_csv: p(
            "Export CSV",
            "CSV\u{30a8}\u{30af}\u{30b9}\u{30dd}\u{30fc}\u{30c8}",
        ),
        receipt_link: p("Customer bill", "\u{304a}\u{4f1a}\u{8a08}\u{7968}"),
        receipt_title: p(
            "Customer bill / Receipt",
            "\u{304a}\u{4f1a}\u{8a08}\u{7968}\u{30fb}\u{30ec}\u{30b7}\u{30fc}\u{30c8}",
        ),
        receipt_print: p(
            "Print / Save PDF",
            "\u{5370}\u{5237}\u{30fb}PDF\u{4fdd}\u{5b58}",
        ),
        receipt_80mm: p("80mm receipt", "80mm\u{30ec}\u{30b7}\u{30fc}\u{30c8}"),
        receipt_a4: p("A4 invoice", "A4\u{8acb}\u{6c42}\u{66f8}"),
        receipt_back: p(
            "Back to the bill",
            "\u{4f1d}\u{7968}\u{306b}\u{623b}\u{308b}",
        ),
        board_active: p("Active", "\u{9032}\u{884c}\u{4e2d}"),
        dash_kitchen_queue: p(
            "Kitchen queue",
            "\u{30ad}\u{30c3}\u{30c1}\u{30f3}\u{5f85}\u{3061}",
        ),
        dash_active_staff: p(
            "Active staff",
            "\u{7a3c}\u{50cd}\u{30b9}\u{30bf}\u{30c3}\u{30d5}",
        ),
        confirm_go_back: p("Go back", "戻る"),
        msg_counter_printer_not_set_up: p(
            "No counter printer is set up, so nothing was sent to print. Set one up on the Printers page.",
            "カウンターのプリンターが設定されていないため、印刷は送られていません。プリンター設定ページで設定してください。",
        ),
        msg_station_printer_not_set_up: p(
            "This station has no printer set up, so nothing was sent to print. Set one up on the Printers page.",
            "この送り先にはプリンターが設定されていないため、印刷は送られていません。プリンター設定ページで設定してください。",
        ),
        audit_s_regen_all: p(
            "{1} issued new QR codes for every table ({3} tables)",
            "{1}が全テーブルのQRコードを再発行しました（{3}テーブル）",
        ),
        audit_s_print_qr: p(
            "{1} sent table QR slips to the printer ({3})",
            "{1}がテーブルのQR票をプリンターに送りました（{3}枚）",
        ),
        audit_s_regen_all_refused: p(
            "{1} was refused regenerating every table QR code (no permission)",
            "{1}の全QRコード再発行は拒否されました（権限なし）",
        ),
        qr_all_title: p(
            "Regenerate and print all QR codes",
            "QRコードをすべて再発行して印刷",
        ),
        qr_all_warning: p(
            "Every printed QR code for {} stops working now.",
            "{}の印刷済みQRコードはすべて、今すぐ使えなくなります。",
        ),
        qr_all_counts: p(
            "{1} tables · {2} have guests seated (their phones must scan the new code).",
            "{1}テーブル · うち{2}テーブルにお客様がいます（新しいコードを読み取っていただく必要があります）。",
        ),
        qr_all_confirm: p(
            "Type the branch name to confirm",
            "確認のため店舗名を入力してください",
        ),
        qr_all_button: p("Regenerate all and print", "すべて再発行して印刷"),
        qr_all_mismatch: p(
            "The branch name does not match. Nothing was changed.",
            "店舗名が一致しません。変更は行われていません。",
        ),
        qr_all_not_permitted: p(
            "Regenerating every QR code is limited to the owner.",
            "QRコードの一括再発行はオーナーのみが行えます。",
        ),
        qr_all_sheet_head: p(
            "{} QR codes · print them now — this sheet can't be opened again",
            "QRコード{}件 · 今すぐ印刷してください（このページは再表示できません）",
        ),
        qr_all_stale: p(
            "This form was already used. Nothing more was changed.",
            "このフォームは使用済みです。これ以上の変更は行われていません。",
        ),
        perm_qr_reset: p(
            "Regenerate all table QR codes",
            "全テーブルのQRコード再発行",
        ),
        perm_qr_reset_help: p(
            "Comes only with the Restaurant Owner and Super Administrator roles.",
            "店舗オーナーとスーパー管理者のロールにのみ付きます。",
        ),
        audit_s_item_tags: p(
            "{1} changed the allergen and dietary tags of {2} ({3})",
            "{1}が{2}のアレルゲン・食事の配慮を変更しました（{3}）",
        ),
        audit_tags_added: p("added {}", "追加：{}"),
        audit_tags_removed: p("removed {}", "削除：{}"),
        audit_tags_checked: p("allergens checked", "アレルゲン確認済み"),
        audit_tags_unchecked: p("allergens not checked", "アレルゲン未確認"),
        csv_tags_unknown: p(
            "tags: \"{}\" is not a known tag. Use egg, milk, wheat, buckwheat, peanut, shrimp, crab, walnut, vegetarian or spicy, joined with ;",
            "tags：「{}」は使えないタグです。egg、milk、wheat、buckwheat、peanut、shrimp、crab、walnut、vegetarian、spicy を ; でつないでください",
        ),
        csv_tags_need_check: p(
            "allergens_checked must be 1 when tags include an allergen.",
            "tags にアレルゲンを含む場合、allergens_checked は 1 にしてください。",
        ),
        tag_egg: p("Egg", "卵"),
        tag_milk: p("Milk", "乳"),
        tag_wheat: p("Wheat", "小麦"),
        tag_buckwheat: p("Buckwheat", "そば"),
        tag_peanut: p("Peanut", "落花生"),
        tag_shrimp: p("Shrimp", "えび"),
        tag_crab: p("Crab", "かに"),
        tag_walnut: p("Walnut", "くるみ"),
        tag_vegetarian: p("Vegetarian", "ベジタリアン"),
        tag_spicy: p("Spicy", "辛い"),
        item_tags_heading: p("Allergens and dietary", "アレルゲン・食事の配慮"),
        item_tags_allergens: p(
            "Allergens (the 8 required)",
            "アレルゲン（特定原材料8品目）",
        ),
        item_tags_dietary: p("Dietary", "食事の配慮"),
        item_tags_checked: p(
            "I have checked this item's allergens",
            "この商品のアレルゲンを確認しました",
        ),
        item_tags_help: p(
            "Guests see these on the menu with the note \"Allergen information is a guide. Please confirm with staff.\" Until the box above is ticked, guests see \"Allergens: ask staff\" and allergen filters hide the item.",
            "メニューには「アレルギー情報は目安です。必ずスタッフにご確認ください。」の注意書きとともに表示されます。上の確認にチェックを入れるまで、お客様には「アレルギー：スタッフにお尋ねください」と表示され、アレルゲンの絞り込みでは非表示になります。",
        ),
        item_tags_need_check: p(
            "Tick \"I have checked this item's allergens\" to save allergens.",
            "アレルゲンを保存するには「この商品のアレルゲンを確認しました」にチェックを入れてください。",
        ),
        kds_allergens: p("Allergens: {}", "アレルゲン：{}"),
        call_reason_water: p("Water", "お水"),
        call_reason_cutlery: p("Cutlery", "カトラリー"),
        call_reason_question: p("Question", "質問"),
        call_reason_other: p("Other", "その他"),
        call_reason_none: p("Call", "呼び出し"),
        ui_call_reason: p("Request", "用件"),
        split_evenly: p("Split evenly", "均等に分ける"),
        split_people: p("Number of people", "人数"),
        split_fewer: p("One person fewer", "人数を減らす"),
        split_more: p("One person more", "人数を増やす"),
        split_part: p("Part {n} · {amount}", "{n}人目 · {amount}"),
        split_part_paid: p("Part {n} paid · {amount}", "{n}人目 支払済み · {amount}"),
        split_cancel: p("Cancel split", "分割をやめる"),
        split_hint: p(
            "Each part is recorded as a normal payment.",
            "各回は通常の支払いとして記録されます。",
        ),
        print_target_kitchen: p("Kitchen", "キッチン"),
        print_target_counter: p("Counter", "カウンター"),
        print_kind_kitchen: p("Order slip", "注文伝票"),
        print_kind_receipt: p("Receipt", "レシート"),
        print_kind_reprint: p("Reprint", "再印刷"),
        print_kind_refund: p("Refund slip", "返金伝票"),
        print_kind_drawer: p("Drawer open", "ドロワー開放"),
        print_kind_report: p("Report", "レポート"),
        print_kind_test: p("Test print", "テスト印刷"),
        print_kind_bill: p("Bill slip", "お会計票"),
        print_kind_table_qr: p("Table QR", "テーブルQR"),
        print_kind_staff_call: p("Staff call", "スタッフ呼び出し"),
        perm_order_update: p("Counter order entry", "注文入力"),
        perm_billing: p("Billing", "会計"),
        perm_orders: p("Orders board", "注文ボード"),
        perm_kitchen: p("Kitchen display", "キッチン画面"),
        perm_service: p("Service (floor)", "サービス（フロア）"),
        perm_menu: p("Menu management", "メニュー管理"),
        perm_tables: p("Tables & QR", "テーブル・QR"),
        perm_content: p("Shop content", "店舗コンテンツ"),
        perm_reports: p("Sales reports", "売上レポート"),
        perm_register_admin: p("Register closing, cash & refunds", "点検・精算、現金、返金"),
        perm_settings: p("Settings & staff accounts", "設定・スタッフアカウント"),
        role_super_admin: p("Super Administrator", "スーパー管理者"),
        role_owner: p("Restaurant Owner", "オーナー"),
        role_branch_manager: p("Branch Manager", "店長"),
        role_administrator: p("Administrator", "管理者"),
        role_cashier: p("Cashier", "レジ担当"),
        role_kitchen: p("Kitchen Staff", "キッチンスタッフ"),
        role_service: p("Service Staff", "ホールスタッフ"),
        role_custom: p("Custom", "カスタム"),
        msg_no_permission: p(
            "Your staff account does not hold the {} permission, which this screen needs. It can be granted by an account that holds the settings permission (Staff accounts → Edit → Permissions).",
            "このスタッフアカウントには「{}」の権限がありません。この画面に必要です。設定の権限を持つアカウントが付与できます（スタッフアカウント → 編集 → 権限）。",
        ),
        msg_orders_board_forbidden: p(
            "Your staff account does not hold the orders, service or kitchen permission, one of which the orders board needs. It can be granted by an account that holds the settings permission (Staff accounts → Edit → Permissions).",
            "このスタッフアカウントには、注文ボードに必要な「注文ボード」「サービス（フロア）」「キッチン画面」のいずれの権限もありません。設定の権限を持つアカウントが付与できます（スタッフアカウント → 編集 → 権限）。",
        ),
        register_orders_summary: p(
            "{} orders ({} dine-in, {} takeout, {} counter-entered)",
            "注文 {} 件（店内 {}・テイクアウト {}・注文入力 {}）",
        ),
        report_uncategorised: p("Uncategorised", "未設定"),
        msg_kitchen_forbidden: p(
            "The kitchen display needs the kitchen permission (Kitchen display). It can be granted by an account that holds the settings permission (Settings & staff accounts).",
            "キッチン画面にはキッチンの権限（キッチン画面）が必要です。設定の権限（設定・スタッフアカウント）を持つアカウントが付与できます。",
        ),
        msg_service_forbidden: p(
            "The service view needs the service permission (Service (floor)). It can be granted by an account that holds the settings permission (Settings & staff accounts).",
            "サービス画面にはサービスの権限（サービス（フロア））が必要です。設定の権限（設定・スタッフアカウント）を持つアカウントが付与できます。",
        ),
        report_card_sales: p("Card sales", "カード売上"),
        report_info_about: p("About {}", "{}について"),
        report_note_gross: p(
            "Sales from orders after every discount, item and bill. Cancelled and voided orders are left out. On a closed date this is the figure the close certified.",
            "商品と伝票のすべての割引を引いた後の注文の売上です。キャンセルと取消の注文は含みません。精算済みの日は、精算で確定した金額です。",
        ),
        report_note_refunds: p(
            "Returns refunded on this business date, all payment methods. Voided bills are not in this figure: they are shown on their own line.",
            "この営業日に返金した返品の合計です（すべての支払方法）。取消した伝票はここに含まず、別の行に表示します。",
        ),
        report_note_voids: p(
            "Bills voided on this date. Their orders already left sales, so this figure is shown for reference and not subtracted again.",
            "この日に取り消した伝票です。その注文はすでに売上から除かれているため、参考として表示し、重ねて差し引くことはしません。",
        ),
        report_note_net: p(
            "Gross sales minus refunds.",
            "総売上から返金を引いた金額です。",
        ),
        report_note_average: p(
            "Sales from orders divided by the number of orders placed on this date.",
            "注文の売上を、この日の注文数で割った金額です。",
        ),
        report_note_ledgers: p(
            "Sales from orders compared with the payments taken. A difference usually means a bill is still open or a payment has not been taken yet.",
            "注文の売上と受け取った支払いを比べます。差がある場合、多くは会計中の伝票か、まだ受け取っていない支払いがあります。",
        ),
        report_note_methods: p(
            "Payments taken, by method. On a closed date, the amounts the close certified.",
            "受け取った支払いを支払方法ごとに表示します。精算済みの日は、精算で確定した金額です。",
        ),
        report_note_tax: p(
            "The tax-included base per rate after discounts, and the tax added up from the receipts, so it matches what the receipts print.",
            "割引後の税率ごとの税込金額と、レシートごとの消費税の合計です。レシートに印字した金額と一致します。",
        ),
        report_note_orders: p(
            "Orders placed on this business date: dine-in, takeout, and how many were entered at the counter.",
            "この営業日の注文数です。店内、テイクアウト、カウンターで入力した数を表示します。",
        ),
        report_note_closing: p(
            "The checks (X) and the close (Z) recorded for this date, with the drawer counted against what was expected.",
            "この日に記録した点検（X）と精算（Z）です。ドロワーの実際の金額と想定の金額を比べます。",
        ),
        report_close_matches: p("Matches the closing", "精算と一致"),
        report_close_changed: p("Changed after the close", "精算後に変更あり"),
        report_close_changed_note: p(
            "The headline figures stay as the close certified them. A difference is a fault to look into: the audit log for this date shows what changed.",
            "見出しの金額は精算で確定した金額のままです。差は調べるべき問題です。この日の監査ログで何が変わったかを確認してください。",
        ),
        report_close_col_figure: p("Figure", "項目"),
        report_close_col_certified: p("At the close", "精算時"),
        report_close_col_live: p("Now", "現在"),
        report_close_audit_link: p("Open the audit log for this date", "この日の監査ログを開く"),
        audit_system: p("System", "システム"),
        audit_with_detail: p("{1} — {2}", "{1} — {2}"),
        audit_quote: p("“{}”", "「{}」"),
        audit_list_sep: p(", ", "、"),
        audit_t_item: p("item “{}”", "商品「{}」"),
        audit_t_item_id: p("item #{}", "商品 #{}"),
        audit_t_category: p("category “{}”", "カテゴリー「{}」"),
        audit_t_category_id: p("category #{}", "カテゴリー #{}"),
        audit_t_table: p("Table {}", "テーブル {}"),
        audit_t_table_id: p("table #{}", "テーブル #{}"),
        audit_t_bill: p("the bill of Table {}", "テーブル {} の伝票"),
        audit_t_bill_id: p("bill #{}", "伝票 #{}"),
        audit_t_staff: p("“{}”", "「{}」"),
        audit_t_staff_id: p("staff member #{}", "スタッフ #{}"),
        audit_t_branch: p("branch “{}”", "店舗「{}」"),
        audit_t_branch_id: p("branch #{}", "店舗 #{}"),
        audit_t_group: p("option group “{}”", "オプショングループ「{}」"),
        audit_t_group_id: p("option group #{}", "オプショングループ #{}"),
        audit_t_notice: p("notice “{}”", "お知らせ「{}」"),
        audit_t_notice_id: p("notice #{}", "お知らせ #{}"),
        audit_t_page: p("page “{}”", "ページ「{}」"),
        audit_t_page_id: p("page #{}", "ページ #{}"),
        audit_t_held: p("held receipt “{}”", "一時保存伝票「{}」"),
        audit_t_held_id: p("held receipt #{}", "一時保存伝票 #{}"),
        audit_t_order: p("order #{}", "注文 #{}"),
        audit_t_print_job: p("print job #{}", "印刷ジョブ #{}"),
        audit_t_call: p("call #{}", "呼び出し #{}"),
        audit_t_call_table: p("the call from Table {}", "テーブル {} の呼び出し"),
        audit_pay_cash_detail: p(
            "{1}, received {2}, change {3}",
            "{1}（お預かり {2}、お釣り {3}）",
        ),
        audit_figures: p(
            "expected {1}, counted {2}, difference {3}",
            "想定 {1}、実際 {2}、差額 {3}",
        ),
        audit_percent_yen: p("{1}% ({2})", "{1}%（{2}）"),
        audit_stock_set: p("set to {}", "{}に設定"),
        audit_stock_added: p("+{1}, now {2}", "+{1}（現在 {2}）"),
        audit_stock_removed: p("−{1}, now {2}", "−{1}（現在 {2}）"),
        audit_stock_wasted: p("{1} wasted, now {2}", "廃棄 {1}（現在 {2}）"),
        audit_custom_item: p("“{1}” {2} ×{3}", "「{1}」{2} ×{3}"),
        audit_tax_eat_in: p("dine-in (10%)", "店内（10%）"),
        audit_tax_takeout: p("takeout (8%)", "テイクアウト（8%）"),
        audit_station_kitchen: p("kitchen", "キッチン"),
        audit_station_counter: p("counter", "カウンター"),
        audit_staff_profile: p("profile", "プロフィール"),
        audit_staff_permissions: p("permissions", "権限"),
        audit_staff_role: p("role", "役割"),
        audit_staff_branches: p("branches", "店舗"),
        audit_staff_language: p("language", "言語"),
        audit_staff_password: p("password reset", "パスワード再設定"),
        audit_staff_activated: p("activated", "有効化"),
        audit_staff_deactivated: p("deactivated", "無効化"),
        audit_s_pay_cash: p(
            "{1} took a cash payment on {2} — {3}",
            "{1}が{2}で現金の支払いを受けました — {3}",
        ),
        audit_s_pay_card: p(
            "{1} took a card payment on {2} — {3}",
            "{1}が{2}でカードの支払いを受けました — {3}",
        ),
        audit_s_bill_discount: p(
            "{1} set a bill discount on {2} — {3}",
            "{1}が{2}に伝票割引を設定しました — {3}",
        ),
        audit_s_bill_discount_cleared: p(
            "{1} cleared the bill discount on {2}",
            "{1}が{2}の伝票割引を解除しました",
        ),
        audit_s_line_discount: p(
            "{1} set a line discount — {3}",
            "{1}が明細に割引を設定しました — {3}",
        ),
        audit_s_line_discount_cleared: p(
            "{1} cleared a line discount",
            "{1}が明細の割引を解除しました",
        ),
        audit_s_billing_start: p(
            "{1} started billing for {2}",
            "{1}が{2}の会計を開始しました",
        ),
        audit_s_billing_unlock: p("{1} unlocked {2}", "{1}が{2}の確定を解除しました"),
        audit_s_billing_zero_close: p(
            "{1} closed {2} with nothing to pay",
            "{1}が{2}を支払いなしで終了しました",
        ),
        audit_s_added: p("{1} added {2}", "{1}が{2}を追加しました"),
        audit_s_updated: p("{1} updated {2}", "{1}が{2}を更新しました"),
        audit_s_deleted: p("{1} deleted {2}", "{1}が{2}を削除しました"),
        audit_s_activated: p("{1} activated {2}", "{1}が{2}を有効にしました"),
        audit_s_deactivated: p("{1} deactivated {2}", "{1}が{2}を無効にしました"),
        audit_s_switch_refused: p(
            "{1} was refused a switch to {2}",
            "{1}の{2}への切り替えは拒否されました",
        ),
        audit_s_call_expire: p(
            "{2} expired at the day change",
            "{2}が日付の切り替えで期限切れになりました",
        ),
        audit_s_custom_item: p(
            "{1} added the custom item {3} to a slip",
            "{1}が自由入力の商品{3}を伝票に追加しました",
        ),
        audit_s_draft_delete: p("{1} discarded {2}", "{1}が{2}を破棄しました"),
        audit_s_hold: p("{1} held {2}", "{1}が{2}を一時保存しました"),
        audit_s_place_takeout: p(
            "{1} entered takeout {2}",
            "{1}がテイクアウトの{2}を入力しました",
        ),
        audit_s_place_takeout_paid: p(
            "{1} entered takeout {2}, paid at the counter",
            "{1}がテイクアウトの{2}を入力し、カウンターで支払いを受けました",
        ),
        audit_s_place_dine_in: p(
            "{1} entered {2} for a table",
            "{1}がテーブルの{2}を入力しました",
        ),
        audit_s_place: p("{1} entered {2}", "{1}が{2}を入力しました"),
        audit_s_day_rollover: p(
            "The business day rolled over: {1} bills closed, {2} calls expired, {3} held receipts cleared",
            "営業日が切り替わりました：終了した伝票 {1}件、期限切れの呼び出し {2}件、削除した一時保存伝票 {3}件",
        ),
        audit_s_csv_import_items: p(
            "{1} imported items from CSV: {2} new, {3} updated",
            "{1}がCSVから商品を取り込みました：新規 {2}件、更新 {3}件",
        ),
        audit_s_csv_import_categories: p(
            "{1} imported categories from CSV: {2} new, {3} updated",
            "{1}がCSVからカテゴリーを取り込みました：新規 {2}件、更新 {3}件",
        ),
        audit_s_bulk_activate: p(
            "{1} activated {3} items at once",
            "{1}が商品{3}件をまとめて有効にしました",
        ),
        audit_s_bulk_deactivate: p(
            "{1} deactivated {3} items at once",
            "{1}が商品{3}件をまとめて無効にしました",
        ),
        audit_s_bulk_price: p(
            "{1} changed the price of {3} items by {2}",
            "{1}が商品{3}件の価格を{2}変更しました",
        ),
        audit_s_quick_register: p("{1} quick-registered {2}", "{1}が{2}をクイック登録しました"),
        audit_s_image: p(
            "{1} uploaded a photo for {2}",
            "{1}が{2}の写真をアップロードしました",
        ),
        audit_s_image_remove: p(
            "{1} removed the photo of {2}",
            "{1}が{2}の写真を削除しました",
        ),
        audit_s_option_attach: p("{1} attached {3} to {2}", "{1}が{2}に{3}を設定しました"),
        audit_s_option_detach: p("{1} detached {3} from {2}", "{1}が{2}から{3}を外しました"),
        audit_s_option_reorder: p(
            "{1} reordered the options of {2}",
            "{1}が{2}のオプションの順番を変更しました",
        ),
        audit_s_option_required: p(
            "{1} made {3} required on {2}",
            "{1}が{2}の{3}を必須にしました",
        ),
        audit_s_option_optional: p(
            "{1} made {3} optional on {2}",
            "{1}が{2}の{3}を任意にしました",
        ),
        audit_s_sold_out: p("{1} marked {2} sold out", "{1}が{2}を品切れにしました"),
        audit_s_back_on_sale: p("{1} put {2} back on sale", "{1}が{2}の販売を再開しました"),
        audit_s_stock_adjust: p(
            "{1} adjusted the stock of {2} — {3}",
            "{1}が{2}の在庫を調整しました — {3}",
        ),
        audit_s_value_create: p(
            "{1} added the choice {3} to {2}",
            "{1}が{2}に選択肢{3}を追加しました",
        ),
        audit_s_value_delete: p(
            "{1} deleted a choice from {2}",
            "{1}が{2}の選択肢を削除しました",
        ),
        audit_s_order_advance: p("{1} moved {2} to {3}", "{1}が{2}を「{3}」にしました"),
        audit_s_order_line_cancel: p(
            "{1} cancelled part of {2}",
            "{1}が{2}の一部をキャンセルしました",
        ),
        msg_order_changed_choose_again: p(
            "Order #{} has changed since this page was shown. Nothing was cancelled; check it and try again.",
            "注文 #{} はこの画面の表示後に変わりました。何も取り消していません。確認して、もう一度お試しください。",
        ),
        cancel_dish: p("Cancel", "取消"),
        cancel_dish_label: p("Cancel {}", "{}を取消"),
        confirm_cancel_dish: p("Cancel {}?", "{}を取り消しますか？"),
        confirm_cancel_dish_detail: p(
            "It leaves the order and the bill, and a cancel slip prints.",
            "注文と会計から外れ、キャンセル伝票が印刷されます。",
        ),
        confirm_cancel_dish_action: p("Cancel item", "この品を取消"),
        cancel_how_many: p("How many to cancel", "取り消す数"),
        cancel_reason_optional: p("Reason (optional)", "理由（任意）"),
        audit_s_order_cancel: p("{1} cancelled {2}", "{1}が{2}をキャンセルしました"),
        audit_s_order_comp: p(
            "{1} removed {2} from the bill",
            "{1}が{2}を会計から除外しました",
        ),
        audit_s_order_urgent: p("{1} marked {2} urgent", "{1}が{2}を急ぎにしました"),
        audit_s_order_normal: p("{1} set {2} back to normal", "{1}が{2}を通常に戻しました"),
        audit_s_tax_kind: p(
            "{1} changed a line's tax to {3}",
            "{1}が明細の税区分を{3}に変更しました",
        ),
        audit_s_print_dismiss: p(
            "{1} dismissed the failed {2}",
            "{1}が失敗した{2}を片付けました",
        ),
        audit_s_printers_save: p(
            "{1} saved the printer settings",
            "{1}がプリンター設定を保存しました",
        ),
        audit_s_print_reprint: p("{1} reprinted {3}", "{1}が{3}を再印刷しました"),
        audit_s_print_test: p(
            "{1} sent a test print to the {3} printer",
            "{1}が{3}プリンターにテスト印刷を送りました",
        ),
        audit_s_refund_return: p("{1} refunded {3} on {2}", "{1}が{2}で{3}を返金しました"),
        audit_s_refund_void: p("{1} voided {2}", "{1}が{2}を取り消しました"),
        audit_s_cash_in: p(
            "{1} put {3} into the drawer",
            "{1}がドロワーに{3}を入金しました",
        ),
        audit_s_cash_out: p(
            "{1} took {3} out of the drawer",
            "{1}がドロワーから{3}を出金しました",
        ),
        audit_s_register_check: p(
            "{1} ran the check (X) for {2} — {3}",
            "{1}が{2}の点検（X）を行いました — {3}",
        ),
        audit_s_register_close: p(
            "{1} closed the day (Z) for {2} — {3}",
            "{1}が{2}の精算（Z）を行いました — {3}",
        ),
        audit_s_drawer_open: p("{1} opened the cash drawer", "{1}がドロワーを開きました"),
        audit_s_float_set: p(
            "{1} set the opening float for {2} to {3}",
            "{1}が{2}の釣銭準備金を{3}に設定しました",
        ),
        audit_s_report_print: p(
            "{1} printed the closing report",
            "{1}が精算レポートを印刷しました",
        ),
        audit_s_shop_profile: p(
            "{1} updated the shop profile",
            "{1}が店舗情報を更新しました",
        ),
        audit_s_staff_update: p("{1} updated {2} — {3}", "{1}が{2}を更新しました — {3}"),
        audit_s_password_reset: p(
            "{1} reset the password of {2}",
            "{1}が{2}のパスワードを再設定しました",
        ),
        audit_s_call_resolve: p("{1} answered {2}", "{1}が{2}に対応しました"),
        audit_s_staff_create: p("{1} registered {2}", "{1}が{2}を登録しました"),
        audit_s_login: p("{1} signed in", "{1}がサインインしました"),
        audit_s_logout: p("{1} signed out", "{1}がサインアウトしました"),
        audit_s_login_failed: p("Failed sign-in for {3}", "{3} のサインインに失敗しました"),
        audit_s_password_change: p(
            "{1} changed their own password",
            "{1}が自分のパスワードを変更しました",
        ),
        audit_s_session_revoke: p(
            "{1} ended a session of {2}",
            "{1}が{2}のセッションを終了しました",
        ),
        audit_s_table_rename: p(
            "{1} renamed a table to {3}",
            "{1}がテーブルの名前を{3}に変更しました",
        ),
        audit_s_token_regenerate: p(
            "{1} issued a new QR code for {2}",
            "{1}が{2}のQRコードを再発行しました",
        ),
        js_no_matching_items: p("No matching items", "一致する項目がありません"),
        js_filter_options: p("Filter options", "選択肢を絞り込む"),
        ui_audit_intro: p(
            "Every recorded staff action, newest first. The dashboard shows the latest few; this page is the full record. Filter by person, kind of action, date or text. The small line under each entry is the technical record that the text filter searches.",
            "記録されたスタッフ操作を新しい順に表示します。ダッシュボードには最新の数件、このページにはすべての記録があります。担当者・操作の種類・日付・文字で絞り込めます。各行の下の小さな行は技術的な記録で、文字での絞り込みはここを検索します。",
        ),
        msg_order_captured_no_cancel: p(
            "Order #{} has a captured payment; it can no longer be cancelled. Use a refund or a whole-bill void instead.",
            "注文 #{} は支払いを受領済みのため、キャンセルできません。代わりに返金か伝票全体の取消を使ってください。",
        ),
        msg_discount_after_payment: p(
            "A discount cannot be applied or changed after a payment has been made or started. To correct the bill, return items or void it once it is settled.",
            "支払いが行われた後、または始まった後は、割引を設定・変更できません。訂正するには、会計の完了後に返品か取消をしてください。",
        ),
        msg_day_closed_no_payment: p(
            "Today's register is already closed (Z), so no more payments can be recorded today.",
            "本日のレジは精算済みのため、これ以上支払いを記録できません。",
        ),
        msg_bill_balance_changed: p(
            "The bill has changed: {} is due now. Nothing was recorded. Check the amount and record the payment again.",
            "会計の金額が変わりました。現在の残額は{}です。支払いは記録していません。金額を確認して、もう一度記録してください。",
        ),
        msg_discount_not_saved: p(
            "The discount typed here had not been applied yet, so nothing was recorded. Check the amount and record the payment again.",
            "入力した割引がまだ反映されていなかったため、支払いは記録していません。金額を確認して、もう一度記録してください。",
        ),
        msg_choose_discount_kind: p(
            "Choose yen off or percent off for this discount.",
            "割引の種類（円引き・%引き）を選んでください。",
        ),
        pay_tendered_invalid: p(
            "Enter the amount received in whole yen, up to 9 digits.",
            "お預かり金額は、円単位の整数（9桁まで）で入力してください。",
        ),
        msg_return_quantity_unreadable: p(
            "Enter each return quantity as a whole number, 0 for items that stay. Nothing was returned.",
            "返品数は整数で入力してください（返品しない商品は0）。返品は記録していません。",
        ),
        msg_return_recorded: p(
            "Return recorded: {} refunded.",
            "返品を記録しました。返金額は{}です。",
        ),
        confirm_return: p(
            "Items to return: {}. Refund them now?",
            "返品は{}点です。返金しますか？",
        ),
        confirm_return_detail: p(
            "The guest gets back what they paid for these items, and a refund slip prints. This cannot be undone.",
            "お客様がこの商品に支払った金額を返金し、返金伝票を印刷します。取り消しはできません。",
        ),
        confirm_return_action: p("Refund", "返金する"),
        ui_rate_items: p("{} items", "{}対象"),
        pay_status_pending: p("In progress", "処理中"),
        pay_status_captured: p("Paid", "支払い済み"),
        pay_status_failed: p("Failed", "失敗"),
        pay_status_cancelled: p("Cancelled", "キャンセル"),
        msg_edit_staff: p("Edit Staff", "スタッフの編集"),
        msg_custom_individual_permissions: p(
            "Custom (individual permissions)",
            "カスタム（個別の権限）",
        ),
        msg_staff_accounts_are_not_permitted: p(
            "Staff accounts are not permitted",
            "スタッフアカウントの管理は許可されていません",
        ),
        msg_active: p("Active", "有効"),
        msg_inactive: p("Inactive", "無効"),
        msg_never: p("Never", "なし"),
        msg_register_staff: p("Register Staff", "スタッフを登録"),
        msg_staff: p("Staff #{}", "スタッフ #{}"),
        msg_that_session_no_longer_exists: p(
            "That session no longer exists.",
            "そのセッションはすでに存在しません。",
        ),
        msg_you_cannot_revoke_your_own: p(
            "You cannot revoke your own current session. Use Log out instead.",
            "現在使っている自分のセッションは取り消せません。ログアウトを使ってください。",
        ),
        msg_that_session_is_not_a: p(
            "That session is not a staff session and cannot be revoked here.",
            "そのセッションはスタッフのセッションではないため、ここでは取り消せません。",
        ),
        msg_session_revoked: p("Session revoked.", "セッションを取り消しました。"),
        msg_orders: p("Orders", "注文"),
        msg_billing: p("Billing", "会計"),
        msg_counter_entry: p("Counter entry", "注文入力"),
        msg_menu_items: p("Menu items", "商品"),
        msg_categories: p("Categories", "カテゴリー"),
        msg_register: p("Register", "レジ"),
        msg_staff_accounts: p("Staff accounts", "スタッフアカウント"),
        msg_branches: p("Branches", "店舗"),
        msg_tables: p("Tables", "テーブル"),
        msg_content_pages: p("Content pages", "ページ"),
        msg_printing: p("Printing", "印刷"),
        msg_anyone: p("Anyone", "全員"),
        msg_all_actions: p("All actions", "すべての操作"),
        msg_billing_is_not_permitted: p("Billing is not permitted", "会計は許可されていません"),
        msg_paying_at_register_due_at: p(
            "Paying at register - {1} due at the register (chosen {2})",
            "レジで支払い — レジでの請求額 {1}（{2}に選択）",
        ),
        msg_paying_at_register_chosen: p(
            "Paying at register (chosen {})",
            "レジで支払い（{}に選択）",
        ),
        msg_only_captured_payments_can_be: p(
            "Only captured payments can be refunded.",
            "返金できるのは受領済みの支払いだけです。",
        ),
        msg_fully_refunded: p("Fully refunded.", "全額返金済みです。"),
        msg_tendered: p("Tendered {}", "お預かり {}"),
        msg_change: p(" · Change {}", "・お釣り {}"),
        msg_the_receipt_can_be_reprinted: p(
            "The receipt can be reprinted once the session is closed.",
            "レシートはセッションを終了した後に再印刷できます。",
        ),
        msg_no_receipt_was_printed_for: p(
            "No receipt was printed for this session.",
            "このセッションではレシートが印刷されていません。",
        ),
        msg_receipt_reprint_queued_at_the: p(
            "Receipt reprint queued at the counter printer.",
            "カウンタープリンターにレシートの再印刷を送りました。",
        ),
        msg_bill_slip_queued: p(
            "Bill slip queued at the counter printer.",
            "カウンタープリンターにお会計票を送りました。",
        ),
        msg_qr_print_queued: p(
            "QR slips sent to the printer: {}.",
            "QR票をプリンターに送りました（{}枚）。",
        ),
        msg_qr_link_not_held: p(
            "This QR link is no longer held for printing. Press Print QR on the Tables page to make a new one.",
            "このQRのリンクは印刷用に保持されていません。テーブル画面の「QRを印刷」で新しいQRを発行してください。",
        ),
        msg_formal_receipt_queued: p(
            "Formal receipt queued at the counter printer.",
            "カウンタープリンターに正式な領収書を送りました。",
        ),
        msg_formal_not_settled: p(
            "A formal receipt can be issued once the bill is settled.",
            "正式な領収書は、お会計が完了した伝票にのみ発行できます。",
        ),
        msg_cash_payment_recorded_change_to: p(
            "Cash payment recorded. Change to return: {}",
            "現金の支払いを記録しました。お返しするお釣り：{}",
        ),
        msg_payment_recorded: p("Payment recorded.", "支払いを記録しました。"),
        msg_refunds_need_the_register_admin: p(
            "Refunds need the register admin permission (Register closing, cash & refunds).",
            "返金には、レジ管理の権限（点検・精算、現金、返金）が必要です。",
        ),
        msg_discounts_need_the_counter_order: p(
            "Discounts need the counter order entry permission.",
            "割引には、注文入力の権限が必要です。",
        ),
        msg_discount_saved: p("Discount saved.", "割引を保存しました。"),
        msg_choose_the_payment_the_money: p(
            "Choose the payment the money goes back through.",
            "返金する支払いを選んでください。",
        ),
        msg_branches_are_not_permitted: p(
            "Branches are not permitted",
            "店舗の管理は許可されていません",
        ),
        msg_edit_branch: p("Edit Branch", "店舗の編集"),
        msg_new_branch: p("New Branch", "新しい店舗"),
        msg_menu_management_is_not_permitted: p(
            "Menu management is not permitted",
            "メニューの管理は許可されていません",
        ),
        msg_edit_category: p("Edit Category", "カテゴリーの編集"),
        msg_new_category: p("New Category", "新しいカテゴリー"),
        msg_edit_notice: p("Edit Notice", "お知らせの編集"),
        msg_edit_page: p("Edit Page", "ページの編集"),
        msg_published: p("Published", "公開"),
        msg_hidden: p("Hidden", "非公開"),
        msg_draft: p("Draft", "下書き"),
        msg_enter_the_business_day_changeover: p(
            "Enter the business-day changeover time as HH:MM.",
            "営業日の切り替え時刻は HH:MM の形で入力してください。",
        ),
        msg_shop_content_is_not_permitted: p(
            "Shop content is not permitted",
            "店舗コンテンツの管理は許可されていません",
        ),
        msg_new_notice: p("New Notice", "新しいお知らせ"),
        msg_new_page: p("New Page", "新しいページ"),
        msg_counter_entry_is_not_permitted: p(
            "Counter entry is not permitted",
            "注文入力は許可されていません",
        ),
        msg_that_item_is_not_available: p(
            "That item is not available (sold out or inactive).",
            "その商品は販売できません（品切れまたは無効）。",
        ),
        msg_choose_one_option_in_every: p(
            "Choose one option in every option group.",
            "すべてのオプショングループで1つずつ選んでください。",
        ),
        msg_choose_at_least_options_in: p(
            "Choose at least {1} options in “{2}”.",
            "「{2}」は{1}個以上選んでください。",
        ),
        msg_choose_no_more_than_options: p(
            "Choose no more than {1} options in “{2}”.",
            "「{2}」は{1}個以内で選んでください。",
        ),
        msg_quantity_must_be_between_1: p(
            "Quantity must be between 1 and 20.",
            "数量は1〜20で入力してください。",
        ),
        msg_the_order_is_empty_add: p(
            "The order is empty — add at least one item first.",
            "注文が空です。先に商品を1つ以上追加してください。",
        ),
        msg_that_table_is_not_in: p(
            "That table is not in use — choose another table.",
            "そのテーブルは使用中ではありません。別のテーブルを選んでください。",
        ),
        msg_that_table_no_longer_exists: p(
            "That table no longer exists — choose another table.",
            "そのテーブルはすでに存在しません。別のテーブルを選んでください。",
        ),
        msg_table: p("Table {}", "テーブル {}"),
        msg_takeout_order_placed_pickup_number: p(
            "Takeout order #{1} placed — pickup number {2}. It is on the orders board.",
            "テイクアウト注文 #{1} を確定しました。受取番号は {2} です。注文ボードに表示されています。",
        ),
        msg_order_placed_it_is_on: p(
            "Order #{} placed. It is on the orders board.",
            "注文 #{} を確定しました。注文ボードに表示されています。",
        ),
        msg_open: p("Open", "受付中"),
        msg_bill_requested_frozen: p("Bill requested (frozen)", "会計待ち（確定中）"),
        msg_discount: p("Discount −{}", "割引 −{}"),
        msg_reduced_rate_8_applies: p("Reduced rate (8%) applies", "軽減税率（8%）対象"),
        msg_standard_rate_10: p("Standard rate (10%)", "標準税率（10%）"),
        msg_already_on_this_slip: p("Already on this slip: ×{}", "この伝票にすでにあります：×{}"),
        msg_enter_the_customer_s_name: p(
            "Enter the customer's name (up to 50 characters).",
            "お客様のお名前を入力してください（50文字まで）。",
        ),
        msg_enter_a_valid_phone_number: p(
            "Enter a valid phone number (10–11 digits, starting with 0).",
            "正しい電話番号を入力してください（0から始まる10〜11桁）。",
        ),
        msg_a_percent_discount_must_be: p(
            "A percent discount must be between 1 and 100.",
            "割合の割引は1〜100で入力してください。",
        ),
        msg_enter_a_discount_value_over: p(
            "Enter a discount value over 0, or leave the discount blank.",
            "0より大きい割引額を入力するか、割引を空欄にしてください。",
        ),
        msg_that_line_is_no_longer: p(
            "That line is no longer in the cart.",
            "その明細はすでにカートにありません。",
        ),
        msg_enter_a_yen_discount_over: p(
            "Enter a yen discount over 0.",
            "0より大きい円引きの額を入力してください。",
        ),
        msg_enter_a_percent_discount_between: p(
            "Enter a percent discount between 1 and 100.",
            "1〜100の割引率を入力してください。",
        ),
        msg_unknown_discount_kind: p("Unknown discount kind.", "不明な割引の種類です。"),
        msg_unknown_tax_kind: p("Unknown tax kind.", "不明な税区分です。"),
        msg_enter_a_name_for_the: p(
            "Enter a name for the custom item (up to 50 characters).",
            "自由入力の商品名を入力してください（50文字まで）。",
        ),
        msg_enter_a_price_between_1: p(
            "Enter a price between ¥1 and ¥999,999.",
            "価格は¥1〜¥999,999で入力してください。",
        ),
        msg_choose_the_tax_class: p("Choose the tax class.", "税区分を選んでください。"),
        msg_kitchen: p("Kitchen", "キッチン"),
        msg_counter: p("Counter", "カウンター"),
        msg_none: p("None", "なし"),
        msg_popular: p("Popular", "人気"),
        msg_recommended: p("Recommended", "おすすめ"),
        msg_new_item: p("New Item", "新しい商品"),
        msg_not_tracked: p("Not tracked", "管理しない"),
        msg_edit_item: p("Edit Item", "商品の編集"),
        msg_choose_a_stock_action: p("Choose a stock action.", "在庫の操作を選んでください。"),
        msg_quantity_must_be_a_whole: p(
            "Quantity must be a whole number.",
            "数量は整数で入力してください。",
        ),
        msg_kitchen_display: p("Kitchen display", "キッチン画面"),
        msg_applied_item_s_changed: p(
            "Applied: {} item(s) changed.",
            "反映しました：{}件の商品を変更しました。",
        ),
        msg_activate_items: p("Activate items", "商品を有効にする"),
        msg_deactivate_items: p("Deactivate items", "商品を無効にする"),
        msg_adjust_prices_by: p("Adjust prices by {}%", "価格を{}%調整"),
        msg_adjust_prices_by_yen: p("Adjust prices by {} yen", "価格を{}円調整"),
        msg_choose_a_csv_file: p("Choose a CSV file.", "CSV ファイルを選んでください。"),
        msg_the_file_is_too_large: p(
            "The file is too large (2 MB maximum).",
            "ファイルが大きすぎます（最大 2 MB）。",
        ),
        msg_multi: p("Multi", "複数選択"),
        msg_single: p("Single", "1つだけ選択"),
        msg_edit_option_group: p("Edit Option Group", "オプショングループの編集"),
        msg_new_option_group: p("New Option Group", "新しいオプショングループ"),
        msg_start_cooking: p("Start cooking", "調理を開始"),
        msg_mark_served: p("Mark served", "提供済みにする"),
        msg_mark_ready: p("Mark ready", "受取可にする"),
        msg_mark_picked_up: p("Mark picked up", "受取済みにする"),
        msg_advance: p("Advance", "進める"),
        msg_the_orders_board_is_not: p(
            "The orders board is not permitted",
            "注文ボードは許可されていません",
        ),
        msg_all_tables: p("All tables", "すべてのテーブル"),
        msg_order_cannot_move_from_to: p(
            "Order #{1} cannot move from {2} to {3}.",
            "注文 #{1} は「{2}」から「{3}」に進められません。",
        ),
        msg_choose_how_the_customer_paid: p(
            "Choose how the customer paid (cash or card) before marking the order picked up.",
            "受取済みにする前に、お客様の支払方法（現金またはカード）を選んでください。",
        ),
        msg_enter_the_tendered_amount_for: p(
            "Enter the tendered amount for a cash pickup payment.",
            "受け取り時の現金払いのお預かり金額を入力してください。",
        ),
        msg_tendered_is_short_of_the: p(
            "Tendered {1} is short of the {2} due.",
            "お預かり {1} では請求額 {2} に足りません。",
        ),
        msg_tendered_not_an_amount: p(
            "“{}” is not an amount. Enter the tendered amount in whole yen.",
            "「{}」は金額として読み取れません。お預かり金額を円の整数で入力してください。",
        ),
        msg_order_has_already_moved_from: p(
            "{1} is already {2}. Nothing was changed.",
            "{1} はすでに「{2}」です。変更はありません。",
        ),
        msg_order_just_moved: p(
            "{1} moved to {2} a moment ago. To move it on, tap again.",
            "{1} は今「{2}」になりました。さらに進める場合は、もう一度押してください。",
        ),
        msg_order_too_late_to_cancel: p(
            "{1} is already {2}, so it was not cancelled. A register admin can remove it from the bill, with a reason.",
            "{1} はすでに「{2}」のため、取消できませんでした。レジ管理者が理由を入力して会計から除外できます。",
        ),
        msg_a_cancellation_needs_a_reason: p(
            "A cancellation needs a reason.",
            "キャンセルには理由が必要です。",
        ),
        msg_order_in_status_cannot_be: p(
            "Order #{1} in status {2} cannot be cancelled.",
            "注文 #{1} は「{2}」の状態のためキャンセルできません。",
        ),
        msg_order_is_on_a_frozen: p(
            "Order #{} is on a frozen bill; unlock the bill before cancelling it.",
            "注文 #{} は確定中の伝票にあります。キャンセルする前に伝票の確定を解除してください。",
        ),
        msg_order_is_on_a_closed: p(
            "Order #{} is on a closed bill and can no longer be cancelled.",
            "注文 #{} は終了した伝票にあるため、キャンセルできません。",
        ),
        msg_that_staff_call_is_not: p(
            "That staff call is not on this board.",
            "その呼び出しはこのボードにありません。",
        ),
        msg_unknown_priority: p("Unknown priority {}.", "不明な優先度です：{}。"),
        msg_order_no_longer_exists: p(
            "Order #{} no longer exists.",
            "注文 #{} はすでに存在しません。",
        ),
        msg_printer_setup_is_not_permitted: p(
            "Printer setup is not permitted",
            "プリンター設定は許可されていません",
        ),
        msg_setup_page: p("Setup page", "設定ページ"),
        msg_config_file: p("Config file", "設定ファイル"),
        msg_tcp_the_app_pushes_jobs: p(
            "TCP (the app pushes jobs to the printer)",
            "TCP（アプリからプリンターへ送信）",
        ),
        msg_cloudprnt_the_printer_polls_the: p(
            "CloudPRNT (the printer polls the app)",
            "CloudPRNT（プリンターがアプリに問い合わせ）",
        ),
        msg_esc_pos_epson_tm_series: p("ESC/POS (Epson TM series)", "ESC/POS（Epson TM シリーズ）"),
        msg_starprnt_star_mc_print_series: p(
            "StarPRNT (Star mC-Print series)",
            "StarPRNT（Star mC-Print シリーズ）",
        ),
        msg_this_station_has_its_own: p(
            "This station has its own CloudPRNT login",
            "この送り先には専用の CloudPRNT ログインがあります",
        ),
        msg_station_login_half_set_the: p(
            "Station login half set — the shared login stays in force",
            "送り先のログインが一部だけ設定されています。共通のログインを使い続けます",
        ),
        msg_uses_the_shared_cloudprnt_login: p(
            "Uses the shared CloudPRNT login below",
            "下の共通の CloudPRNT ログインを使います",
        ),
        msg_set_for_this_station_hidden: p(
            "Set for this station (hidden — type a new one to replace it)",
            "この送り先に設定済み（非表示。置き換えるには新しい値を入力）",
        ),
        msg_not_set_for_this_station: p("Not set for this station", "この送り先には未設定"),
        msg_set_on_this_page_hidden: p(
            "Set on this page (hidden — type a new one to replace it)",
            "このページで設定済み（非表示。置き換えるには新しい値を入力）",
        ),
        msg_set_in_the_server_environment: p(
            "Set in the server environment (hidden)",
            "サーバーの環境で設定済み（非表示）",
        ),
        msg_not_set_cloudprnt_stays_closed: p(
            "Not set — CloudPRNT stays closed until one is",
            "未設定。設定するまで CloudPRNT は使えません",
        ),
        msg_kitchen_printer: p("Kitchen printer", "キッチンプリンター"),
        msg_counter_printer: p("Counter printer", "カウンタープリンター"),
        msg_register_administration_is_not_permitted: p(
            "Register administration is not permitted",
            "レジ管理は許可されていません",
        ),
        msg_enter_the_amount_as_a: p(
            "Enter the amount as a whole number of yen.",
            "金額は円の整数で入力してください。",
        ),
        msg_the_input_was_refused: p("The input was refused.", "入力を受け付けられませんでした。"),
        msg_not_set: p("Not set", "未設定"),
        msg_float: p("Float", "釣銭準備金"),
        msg_carried_forward_from: p("Carried forward from the {} closing", "{}の精算から繰越"),
        msg_cash_in: p("Cash in", "入金"),
        msg_cash_out: p("Cash out", "出金"),
        msg_float_saved: p("Float saved.", "釣銭準備金を保存しました。"),
        msg_cash_in_recorded: p("Cash in recorded.", "入金を記録しました。"),
        msg_cash_out_recorded: p("Cash out recorded.", "出金を記録しました。"),
        msg_drawer_kick_queued: p("Drawer kick queued.", "ドロワーを開く指示を送りました。"),
        msg_denomination_counts_must_be_whole: p(
            "Denomination counts must be whole numbers.",
            "金種の枚数は整数で入力してください。",
        ),
        msg_denomination_counts_cannot_be_negative: p(
            "Denomination counts cannot be negative.",
            "金種の枚数にマイナスは入力できません。",
        ),
        msg_enter_the_counted_amount_by: p(
            "Enter the counted amount — by denomination, or as a single total.",
            "数えた金額を、金種ごとまたは合計で入力してください。",
        ),
        msg_the_business_date_is_invalid: p(
            "The business date is invalid.",
            "営業日が正しくありません。",
        ),
        msg_close_z: p("Close (Z)", "精算（Z）"),
        msg_check_x: p("Check (X)", "点検（X）"),
        msg_check_recorded_expected_counted_difference: p(
            "Check recorded: expected {1}, counted {2}, difference {3}.",
            "点検を記録しました：想定 {1}、実際 {2}、差額 {3}。",
        ),
        msg_day_closed_expected_counted_difference: p(
            "Day closed: expected {1}, counted {2}, difference {3}.",
            "本日を精算しました：想定 {1}、実際 {2}、差額 {3}。",
        ),
        msg_that_closing_record_is_not: p(
            "That closing record is not on this page.",
            "その精算記録はこのページにありません。",
        ),
        msg_report_print_queued: p("Report print queued.", "レポートの印刷を送りました。"),
        msg_sales_reports_are_not_permitted: p(
            "Sales reports are not permitted",
            "売上レポートは許可されていません",
        ),
        msg_cash: p("Cash", "現金"),
        msg_card_external: p("Card (external)", "カード（外部端末）"),
        msg_online_payment: p("Online payment", "オンライン決済"),
        msg_service: p("Service", "サービス"),
        msg_table_management_is_not_permitted: p(
            "Table management is not permitted",
            "テーブルの管理は許可されていません",
        ),
        msg_this_session_is_closed_its: p(
            "This session is closed; its bill can no longer be discounted.",
            "このセッションは終了しているため、割引できません。",
        ),
        msg_enter_a_yen_amount_over: p(
            "Enter a yen amount over 0, or a percent between 1 and 100.",
            "0より大きい円引きの額か、1〜100の割引率を入力してください。",
        ),
        msg_this_bill_changed_while_you: p(
            "This bill changed while you were editing it. Reload and try again.",
            "編集中にこの伝票が変更されました。再読み込みしてからやり直してください。",
        ),
        msg_session_is_not_in_bill: p(
            "Session is not in bill_requested state.",
            "このセッションは会計待ちではありません。",
        ),
        msg_session_is_already_closed: p(
            "Session is already closed.",
            "このセッションはすでに終了しています。",
        ),
        msg_session_is_not_awaiting_payment: p(
            "Session is not awaiting payment.",
            "このセッションは支払い待ちではありません。",
        ),
        msg_bill_already_started: p(
            "This bill is already in progress or finished.",
            "このお会計はすでに進行中か、終了しています。",
        ),
        msg_nothing_to_bill: p(
            "There are no orders to bill.",
            "お会計できる注文がありません。",
        ),
        msg_draft_age: p("created {1} · updated {2}", "作成 {1} · 更新 {2}"),
        msg_unknown_counter_method: p("Unknown counter method.", "不明な支払方法です。"),
        msg_cash_needs_the_tendered_amount: p(
            "Cash needs the tendered amount.",
            "現金ではお預かり金額が必要です。",
        ),
        msg_branch_name: p("Branch name", "店舗名"),
        msg_english_name: p("English name", "英語名"),
        msg_address: p("Address", "住所"),
        msg_phone: p("Phone", "電話番号"),
        msg_display_order_must_be_a: p(
            "Display order must be a whole number.",
            "表示順は整数で入力してください。",
        ),
        msg_the_last_active_branch_cannot: p(
            "The last active branch cannot be deactivated.",
            "最後の1つの有効な店舗は無効にできません。",
        ),
        msg_available_from: p("Available from", "販売開始日"),
        msg_available_to: p("Available to", "販売終了日"),
        msg_available_to_must_not_be: p(
            "Available to must not be before available from.",
            "販売終了日は販売開始日より前にできません。",
        ),
        msg_start_time: p("Start time", "開始時刻"),
        msg_end_time: p("End time", "終了時刻"),
        msg_start_and_end_times_must: p(
            "Start and end times must differ; leave both blank for all day.",
            "開始時刻と終了時刻は別の時刻にしてください。終日販売する場合は両方を空欄にしてください。",
        ),
        msg_choose_a_colour_from_the: p(
            "Choose a colour from the palette.",
            "パレットから色を選んでください。",
        ),
        msg_name: p("Name", "名前"),
        msg_short_name: p("Short name", "短縮名"),
        msg_category_code: p("Category code", "カテゴリーコード"),
        msg_choose_an_existing_parent_category: p(
            "Choose an existing parent category.",
            "既存の親カテゴリーを選んでください。",
        ),
        msg_a_category_cannot_be_its: p(
            "A category cannot be its own parent.",
            "カテゴリーを自分自身の親にはできません。",
        ),
        msg_subcategories_nest_one_level_only: p(
            "Subcategories nest one level only: choose a top-level category.",
            "サブカテゴリーは1段階までです。最上位のカテゴリーを選んでください。",
        ),
        msg_this_category_has_subcategories_and: p(
            "This category has subcategories and cannot become one.",
            "このカテゴリーにはサブカテゴリーがあるため、サブカテゴリーにはできません。",
        ),
        msg_the_uncategorised_category_cannot_be: p(
            "The uncategorised category cannot be edited.",
            "未分類のカテゴリーは編集できません。",
        ),
        msg_choose_an_existing_category: p(
            "Choose an existing category.",
            "既存のカテゴリーを選んでください。",
        ),
        msg_description: p("Description", "説明"),
        msg_english_description: p("English description", "英語の説明"),
        msg_price_must_be_a_whole: p(
            "Price must be a whole number of yen (0 or more).",
            "価格は円の整数（0以上）で入力してください。",
        ),
        msg_choose_a_tax_class: p("Choose a tax class.", "税区分を選んでください。"),
        msg_choose_a_printer_target: p(
            "Choose a printer target.",
            "プリンターの送り先を選んでください。",
        ),
        msg_choose_a_highlight: p("Choose a highlight.", "おすすめ表示を選んでください。"),
        msg_low_stock_threshold: p("Low-stock threshold", "在庫少の基準"),
        msg_initial_stock: p("Initial stock", "初期在庫"),
        msg_product_code: p("Product code", "商品コード"),
        msg_barcode: p("Barcode", "バーコード"),
        msg_cost_price: p("Cost price", "原価"),
        msg_row: p("Row {}", "{}行目"),
        msg_enter_at_least_one_item: p(
            "Enter at least one item to register.",
            "登録する商品を1つ以上入力してください。",
        ),
        msg_shop_name: p("Shop name", "店名"),
        msg_opening_hours: p("Opening hours", "営業時間"),
        msg_enter_the_registration_number_as: p(
            "Enter the registration number as T followed by 13 digits, or leave it blank.",
            "登録番号は T と13桁の数字で入力するか、空欄にしてください。",
        ),
        msg_title: p("Title", "タイトル"),
        msg_body: p("Body", "本文"),
        msg_english_title: p("English title", "英語のタイトル"),
        msg_english_body: p("English body", "英語の本文"),
        msg_slug: p("Slug", "スラッグ"),
        msg_slug_must_be_lowercase_letters: p(
            "Slug must be lowercase letters, digits and hyphens, 3 to 60 characters.",
            "スラッグは小文字の英字・数字・ハイフンで3〜60文字にしてください。",
        ),
        msg_another_page_already_uses_this: p(
            "Another page already uses this slug.",
            "このスラッグはほかのページで使われています。",
        ),
        msg_choose_an_operation: p("Choose an operation.", "操作を選んでください。"),
        msg_choose_an_adjustment_mode: p(
            "Choose an adjustment mode.",
            "調整の方法を選んでください。",
        ),
        msg_amount_must_be_a_whole: p(
            "Amount must be a whole number.",
            "金額は整数で入力してください。",
        ),
        msg_amount_must_not_be_zero: p("Amount must not be zero.", "金額に0は使えません。"),
        msg_percent_must_be_between_99: p(
            "Percent must be between -99 and 1000.",
            "割合は-99〜1000で入力してください。",
        ),
        msg_amount_must_be_between_1: p(
            "Amount must be between -1,000,000 and 1,000,000 yen.",
            "金額は-1,000,000〜1,000,000円で入力してください。",
        ),
        msg_header_must_be_exactly: p(
            "Header must be exactly: {}",
            "見出し行は次のとおりにしてください：{}",
        ),
        msg_the_file_is_empty: p("The file is empty.", "ファイルが空です。"),
        msg_unreadable_row: p("Unreadable row: {}", "読み取れない行です：{}"),
        msg_too_many_rows_at_most: p(
            "Too many rows: at most {} data rows per file.",
            "行が多すぎます。1ファイルのデータ行は最大{}行です。",
        ),
        msg_item_id_appears_twice_in: p(
            "Item id {} appears twice in the file.",
            "商品 ID {} がファイル内に2回あります。",
        ),
        msg_item_id_does_not_exist: p(
            "Item id {} does not exist in this branch.",
            "商品 ID {} はこの店舗にありません。",
        ),
        msg_category_id_appears_twice_in: p(
            "Category id {} appears twice in the file.",
            "カテゴリー ID {} がファイル内に2回あります。",
        ),
        msg_subcategories_nest_one_level_only_2: p(
            "Subcategories nest one level only: the parent must be top-level.",
            "サブカテゴリーは1段階までです。親は最上位のカテゴリーにしてください。",
        ),
        err_required: p("{} is required.", "{}は必須です。"),
        err_too_long: p(
            "{1} must be {2} characters or fewer.",
            "{1}は{2}文字以内で入力してください。",
        ),
        err_bad_date: p(
            "{} must be a date (YYYY-MM-DD).",
            "{}は日付（年-月-日）で入力してください。",
        ),
        err_bad_time: p(
            "{} must be a time (HH:MM).",
            "{}は時刻（時:分）で入力してください。",
        ),
        err_count_or_blank: p(
            "{} must be a whole number (0 or more), or blank.",
            "{}は0以上の整数で入力するか、空欄にしてください。",
        ),
        err_whole_number: p("{} must be a whole number.", "{}は整数で入力してください。"),
        stale_form: p(
            crate::messages::STALE_FORM_MESSAGE,
            "この画面を開いたあとに内容が変更されたため、保存しませんでした（上書きはしていません）。現在の内容を表示しています。確認して、必要ならもう一度保存してください。",
        ),
        stale_form_kept: p(
            "This record was changed after you opened this form, so nothing was saved. What you typed is still here. Check it against the current values, then save again if you still want your change.",
            "この画面を開いたあとに、ほかの操作で内容が変更されたため、保存していません。入力した内容は残っています。現在の内容と見比べて、必要ならもう一度保存してください。",
        ),
        stale_blank: p("(blank)", "（空欄）"),
        stale_saved_now: p("Saved now: {}", "現在の登録内容：{}"),
        stale_box_on: p("On", "オン"),
        stale_box_off: p("Off", "オフ"),
        msg_image_file_required: p(
            "Choose an image file to upload.",
            "アップロードする画像を選んでください。",
        ),
        msg_image_too_many_pixels: p(
            "The picture is too large (over {} megapixels). Make it smaller and try again.",
            "画像が大きすぎます（{}00万画素を超えています）。小さくしてからもう一度お試しください。",
        ),
        msg_no_title: p("(no title)", "（題名なし）"),
        msg_password_failed: p(
            "Password processing failed. Please try again.",
            "パスワードを処理できませんでした。もう一度お試しください。",
        ),
        staff_last_settings: p(
            "At least one active account must keep the settings permission. Grant it to another account first.",
            "設定の権限を持つ有効なアカウントが少なくとも1つ必要です。先に別のアカウントに権限を付けてください。",
        ),
        cat_sheet_twice: p(
            "This category is on the sheet twice. Reload the page.",
            "同じカテゴリーが2行あります。画面を読み込み直してください。",
        ),
        cat_system_no_delete: p(
            "The uncategorised category cannot be deleted.",
            "「未分類」のカテゴリーは削除できません。",
        ),
        cat_sheet_changed: p(
            "Someone else changed this category after you opened the sheet. Check the row, then save all again.",
            "この画面を開いたあとに、ほかの人がこのカテゴリーを変更しました。行を確認して、もう一度すべて保存してください。",
        ),
        cat_sheet_changed_to: p(
            "Someone else changed this category after you opened the sheet. Saved now: {}. Save all again to replace it with your row.",
            "この画面を開いたあとに、ほかの人がこのカテゴリーを変更しました。現在の登録内容：{}。この行の内容に置き換えるには、もう一度すべて保存してください。",
        ),
        cat_sheet_gone: p(
            "This category was deleted after you opened the sheet. Save all again to create it anew, or reload the page to leave it deleted.",
            "この画面を開いたあとに、このカテゴリーは削除されました。新しく作り直すには、もう一度すべて保存してください。削除のままにするには、画面を読み込み直してください。",
        ),
        cat_sheet_refused: p(
            "Nothing was saved. Check the marked rows.",
            "まだ保存していません。印の付いた行を確認してください。",
        ),
        cat_delete_pending: p(
            "Will be deleted when you save all",
            "「すべて保存」で削除されます",
        ),
        cat_delete_undo: p("Undo", "元に戻す"),
        item_quick_refused: p(
            "Nothing was registered. Check the marked rows.",
            "まだ登録していません。印の付いた行を確認してください。",
        ),
        bulk_prices_moved: p(
            "Prices or dishes changed after the preview, so nothing was applied. This is a new preview with the current prices.",
            "プレビューのあとに価格または商品が変わったため、変更していません。現在の価格でプレビューを作り直しました。",
        ),
        option_value_on_offer: p("On offer", "提供中"),
        audit_s_value_update: p(
            "{1} changed the choice {3} of {2}",
            "{1}が{2}の選択肢{3}を変更しました",
        ),
        confirm_table_deactivate_visit: p(
            "A visit is still open on this table, with {} left to pay. Its QR code stops working now; Billing keeps showing the table until the visit is closed.",
            "このテーブルには会計が済んでいないお客様がいます（未払い {}）。QRコードはすぐに使えなくなります。会計が終わるまで、会計画面には表示されます。",
        ),
        confirm_table_delete: p("Delete {}?", "{}を削除しますか？"),
        confirm_table_delete_detail: p(
            "This cannot be undone. The table leaves the list and its printed QR code never works again. Past orders and sales stay.",
            "この操作は取り消せません。テーブルは一覧から消え、印刷済みのQRコードは二度と使えません。過去の注文と売上は残ります。",
        ),
        table_deleted: p("{} was deleted.", "{}を削除しました。"),
        table_qr_used: p("New QR needed", "QRの再発行が必要"),
        table_qr_new: p("Print QR", "QRを印刷"),
        table_delete_active: p(
            "This table is active. Deactivate it before deleting it.",
            "このテーブルは有効です。無効にしてから削除してください。",
        ),
        table_delete_visit_open: p(
            "This table has an open bill. Settle it in Billing, then delete the table.",
            "このテーブルには会計が済んでいないお客様がいます。会計を済ませてから削除してください。",
        ),
        table_visit_changed: p(
            "A visit started on this table after you opened this page. Press Deactivate again to see what is open.",
            "この画面を開いたあとに、このテーブルのご利用が始まりました。もう一度「無効にする」を押すと、現在の状況を確認できます。",
        ),
        table_qr_sent: p(
            "The new QR for {} was sent to the receipt printer.",
            "{}の新しいQRをレシートプリンターに送りました。",
        ),
        table_qr_not_sent: p(
            "The new QR for {} is ready, but it could not be sent to the receipt printer. Print it from this page, and check the Printers page.",
            "{}の新しいQRはできましたが、レシートプリンターに送れませんでした。この画面から印刷し、プリンター設定を確認してください。",
        ),
        table_qr_seated: p(
            "Guests are at {}, so no new QR was made. Theirs still works.",
            "{}はご利用中のため、新しいQRは発行していません。今のQRはそのまま使えます。",
        ),
        csv_not_text: p(
            "This file is not a CSV text file. Save it as CSV and choose it again.",
            "このファイルはCSVではありません。CSV形式で保存してから、もう一度選んでください。",
        ),
        csv_bool: p(
            "{} must be true or false.",
            "{}はtrueかfalseで入力してください。",
        ),
        csv_dates_order: p(
            "available_to must not be before available_from.",
            "available_toはavailable_from以降の日付にしてください。",
        ),
        csv_times_differ: p(
            "available_start_time and available_end_time must differ.",
            "available_start_timeとavailable_end_timeは別の時刻にしてください。",
        ),
        csv_weekdays: p(
            "available_weekdays must be blank or 7 characters of 0/1 (Monday first).",
            "available_weekdaysは空欄か、月曜日から順に0と1の7文字で入力してください。",
        ),
        csv_item_id: p(
            "id must be blank (new item) or an existing item id.",
            "idは空欄（新しい商品）か、登録済みの商品IDにしてください。",
        ),
        csv_category_ref: p(
            "category_id must be an existing category id in this branch.",
            "category_idはこの店舗に登録済みのカテゴリーIDにしてください。",
        ),
        csv_price: p(
            "price_yen must be a whole number of yen (0 or more).",
            "price_yenは0以上の整数（円）で入力してください。",
        ),
        csv_tax_class: p(
            "tax_class must be standard or reduced (or the old 8 / 10).",
            "tax_classはstandardかreduced（以前の8／10も可）で入力してください。",
        ),
        csv_printer_target: p(
            "printer_target must be kitchen or counter.",
            "printer_targetはkitchenかcounterで入力してください。",
        ),
        csv_highlight: p(
            "highlight must be blank, popular or recommended.",
            "highlightは空欄、popular、recommendedのどれかにしてください。",
        ),
        csv_category_id: p(
            "id must be blank (new category) or an existing category id.",
            "idは空欄（新しいカテゴリー）か、登録済みのカテゴリーIDにしてください。",
        ),
        csv_parent_id: p(
            "parent_id must be blank or a category id.",
            "parent_idは空欄か、カテゴリーIDにしてください。",
        ),
        csv_parent_missing: p(
            "parent_id {} does not exist in this branch.",
            "parent_id {}はこの店舗にありません。",
        ),
        msg_name_is_required: p("Name is required.", "名前は必須です。"),
        msg_name_must_be_100_characters: p(
            "Name must be 100 characters or fewer.",
            "名前は100文字以内にしてください。",
        ),
        msg_choose_a_selection_type: p("Choose a selection type.", "選択方式を選んでください。"),
        msg_minimum_picks: p("Minimum picks", "最少選択数"),
        msg_maximum_picks: p("Maximum picks", "最大選択数"),
        msg_minimum_picks_cannot_be_negative: p(
            "Minimum picks cannot be negative.",
            "最少選択数にマイナスは使えません。",
        ),
        msg_maximum_picks_must_be_at: p(
            "Maximum picks must be at least 1.",
            "最大選択数は1以上にしてください。",
        ),
        msg_minimum_picks_cannot_exceed_maximum: p(
            "Minimum picks cannot exceed maximum picks.",
            "最少選択数は最大選択数以下にしてください。",
        ),
        msg_this_group_is_attached_to: p(
            "This group is attached to {} item(s). Detach it from every item before deleting it.",
            "このグループは{}件の商品に設定されています。削除する前に、すべての商品から外してください。",
        ),
        msg_price_change_must_be_a: p(
            "Price change must be a whole number of yen.",
            "価格の変化は円の整数で入力してください。",
        ),
        msg_this_value_is_in_a: p(
            "This value is in a customer's cart right now and cannot be deleted.",
            "この選択肢は今お客様のカートに入っているため、削除できません。",
        ),
        msg_choose_a_group_to_attach: p(
            "Choose a group to attach.",
            "設定するグループを選んでください。",
        ),
        msg_that_group_is_already_attached: p(
            "That group is already attached to this item.",
            "そのグループはすでにこの商品に設定されています。",
        ),
        msg_channel_must_be_tcp_or: p(
            "Channel must be TCP or CloudPRNT.",
            "接続方式は TCP または CloudPRNT にしてください。",
        ),
        msg_host_is_required_for_tcp: p(
            "Host is required for TCP printing.",
            "TCP で印刷するにはホストが必要です。",
        ),
        msg_port_must_be_a_number: p(
            "Port must be a number between 1 and 65535.",
            "ポートは1〜65535の数字にしてください。",
        ),
        msg_mac_address_is_not_valid: p(
            "MAC address is not valid — use 12 hex digits, e.g. 00:11:62:0D:82:98.",
            "MAC アドレスが正しくありません。16進数12桁で入力してください（例：00:11:62:0D:82:98）。",
        ),
        msg_mac_address_is_required_for: p(
            "MAC address is required for CloudPRNT — it is how the printer is recognised.",
            "CloudPRNT には MAC アドレスが必要です。プリンターを見分けるために使います。",
        ),
        msg_format_must_be_esc_pos: p(
            "Format must be ESC/POS or StarPRNT.",
            "印字形式は ESC/POS または StarPRNT にしてください。",
        ),
        msg_kitchen_and_counter_printers_must: p(
            "Kitchen and counter printers must not share a MAC address — CloudPRNT routes by MAC.",
            "キッチンとカウンターのプリンターに同じ MAC アドレスは使えません。CloudPRNT は MAC で送り先を決めます。",
        ),
        msg_paid_online_refunds_for_online: p(
            "Paid online — refunds for online payments are handled in the payment provider's dashboard, not in this app.",
            "オンラインで支払い済みです。オンライン決済の返金は決済事業者の管理画面で行い、このアプリでは行いません。",
        ),
        msg_a_refund_needs_a_reason: p("A refund needs a reason.", "返金には理由が必要です。"),
        msg_choose_at_least_one_line: p(
            "Choose at least one line and quantity to return.",
            "返品する明細と数量を1つ以上選んでください。",
        ),
        msg_that_business_day_is_already: p(
            "That business day is already closed; refunds for it are no longer accepted.",
            "その営業日はすでに精算済みのため、返金を受け付けられません。",
        ),
        msg_only_a_captured_cash_or: p(
            "Only a captured cash or card payment can be refunded.",
            "返金できるのは、受領済みの現金またはカードの支払いだけです。",
        ),
        msg_the_payment_has_no_bill: p(
            "The payment has no bill to refund against.",
            "この支払いには返金の対象となる伝票がありません。",
        ),
        msg_one_of_the_returned_lines: p(
            "One of the returned lines no longer exists.",
            "返品する明細の1つがすでに存在しません。",
        ),
        msg_one_of_the_returned_lines_2: p(
            "One of the returned lines is not on this bill.",
            "返品する明細の1つがこの伝票にありません。",
        ),
        msg_a_return_quantity_exceeds_what: p(
            "A return quantity exceeds what is left of its line.",
            "返品数が、その明細の残りの数を超えています。",
        ),
        msg_the_return_totals_zero_yen: p(
            "The return totals zero yen; nothing to refund.",
            "返品の合計が0円のため、返金するものがありません。",
        ),
        msg_the_return_of_yen_exceeds: p(
            "The return of {1} yen exceeds this payment's refundable remainder of {2} yen; split it across payments.",
            "返品の{1}円は、この支払いの返金可能な残額{2}円を超えています。複数の支払いに分けてください。",
        ),
        msg_a_void_needs_a_reason: p("A void needs a reason.", "取消には理由が必要です。"),
        msg_this_bill_has_already_been: p(
            "This bill has already been voided.",
            "この伝票はすでに取消済みです。",
        ),
        msg_that_business_day_is_already_2: p(
            "That business day is already closed.",
            "その営業日はすでに精算済みです。",
        ),
        msg_a_reason_is_required_for: p(
            "A reason is required for cash in/out.",
            "入出金には理由が必要です。",
        ),
        msg_the_float_cannot_be_negative: p(
            "The float cannot be negative.",
            "釣銭準備金にマイナスは使えません。",
        ),
        msg_the_amount_must_be_more: p(
            "The amount must be more than zero.",
            "金額は0より大きくしてください。",
        ),
        msg_only_the_current_business_day: p(
            "Only the current business day can be checked or closed.",
            "点検と精算は当日の営業日にだけ行えます。",
        ),
        msg_business_day_is_already_closed: p(
            "Business day {} is already closed — a day can be closed only once.",
            "営業日 {} はすでに精算済みです。精算は1日1回だけです。",
        ),
        msg_choose_a_valid_role: p("Choose a valid role.", "正しい役割を選んでください。"),
        msg_display_name_is_required: p("Display name is required.", "表示名は必須です。"),
        msg_display_name_must_be_100: p(
            "Display name must be 100 characters or fewer.",
            "表示名は100文字以内にしてください。",
        ),
        msg_email_is_required: p("Email is required.", "メールアドレスは必須です。"),
        msg_enter_a_valid_email_address: p(
            "Enter a valid email address.",
            "正しいメールアドレスを入力してください。",
        ),
        msg_another_staff_account_already_uses: p(
            "Another staff account already uses this email.",
            "このメールアドレスはほかのスタッフアカウントで使われています。",
        ),
        msg_choose_the_account_s_home: p(
            "Choose the account's home branch.",
            "アカウントの所属店舗を選んでください。",
        ),
        msg_password_must_be_at_least: p(
            "Password must be at least 12 characters.",
            "パスワードは12文字以上にしてください。",
        ),
        msg_you_cannot_deactivate_your_own: p(
            "You cannot deactivate your own account. Ask another staff member to do it.",
            "自分のアカウントは無効にできません。ほかのスタッフに依頼してください。",
        ),
        msg_the_last_active_staff_account: p(
            "The last active staff account cannot be deactivated.",
            "最後の1つの有効なスタッフアカウントは無効にできません。",
        ),
        msg_the_current_password_is_not: p(
            "The current password is not correct.",
            "現在のパスワードが正しくありません。",
        ),
        msg_the_new_password_and_its: p(
            "The new password and its confirmation do not match.",
            "新しいパスワードと確認用のパスワードが一致しません。",
        ),
        msg_the_new_password_must_differ: p(
            "The new password must differ from the current one.",
            "新しいパスワードは現在のものと別にしてください。",
        ),
        msg_a_stock_adjustment_needs_a: p(
            "A stock adjustment needs a reason.",
            "在庫の調整には理由が必要です。",
        ),
        msg_quantity_must_be_0_or: p("Quantity must be 0 or more.", "数量は0以上にしてください。"),
        msg_quantity_must_be_at_least: p(
            "Quantity must be at least 1.",
            "数量は1以上にしてください。",
        ),
        msg_this_item_is_not_tracked: p(
            "This item is not tracked yet — set its stock level first.",
            "この商品はまだ在庫を管理していません。先に在庫数を設定してください。",
        ),
        msg_only_in_stock_cannot_remove: p(
            "Only {1} in stock — cannot remove {2}.",
            "在庫は{1}しかないため、{2}を差し引けません。",
        ),
        msg_this_item_is_not_tracked_2: p(
            "This item is not tracked — there is no stock to remove.",
            "この商品は在庫を管理していないため、差し引く在庫がありません。",
        ),
        msg_label_is_required: p("Label is required.", "名前は必須です。"),
        msg_label_must_be_50_characters: p(
            "Label must be 50 characters or fewer.",
            "名前は50文字以内にしてください。",
        ),
        msg_seats_must_be_a_whole: p(
            "Seats must be a whole number from 1 to 99, or blank.",
            "席数は1〜99の整数で入力するか、空欄にしてください。",
        ),
        msg_a_table_with_this_label: p(
            "A table with this label already exists.",
            "同じ名前のテーブルがすでにあります。",
        ),
        ui_cash_intro: p(
            "Business day {}. Set the opening float, record cash in and out with a reason, and watch the expected drawer amount build up live. Movements are append-only: correct a mistake with an opposite movement and a reason saying so.",
            "営業日 {}。釣銭準備金を設定し、現金の入出金を理由とともに記録すると、ドロワーの想定金額がその場で積み上がります。記録は追記のみです。間違いは、逆の入出金とその理由で訂正してください。",
        ),
        ui_invoice_number_help: p(
            "The qualified-invoice registration number: T followed by 13 digits. Printed on receipts when set; leave blank if the shop is not a registered issuer.",
            "適格請求書の登録番号です（T と13桁の数字）。設定するとレシートに印刷します。登録事業者でない場合は空欄にしてください。",
        ),
        ui_changeover_help: p(
            "The time of day the business date rolls over: sales and register movements before this time count to the previous business day. 00:00 means the plain calendar date.",
            "営業日が切り替わる時刻です。この時刻より前の売上やレジの入出金は前の営業日に計上します。00:00 は暦どおりの日付です。",
        ),
        err_server_heading: p("Something went wrong", "問題が発生しました"),
        err_server_message: p(
            "The action could not be completed. Please try again; if it keeps happening, note the time and what you were doing.",
            "操作を完了できませんでした。もう一度お試しください。繰り返し起きる場合は、時刻と行っていた操作を控えてください。",
        ),
        err_not_found_heading: p("Page not found", "ページが見つかりません"),
        err_not_found_message: p(
            "That page or record does not exist — it may have been removed, or the address is mistyped.",
            "そのページまたはデータは存在しません。削除されたか、アドレスが間違っている可能性があります。",
        ),
        ui_audit_log: p("Audit Log", "監査ログ"),
        ui_person: p("Person", "担当者"),
        ui_kind_of_action: p("Kind of action", "操作の種類"),
        ui_date: p("Date", "日付"),
        ui_text: p("Text", "テキスト"),
        ui_action_or_target_kind: p("Action or target kind", "操作名または対象の種類"),
        ui_filter: p("Filter", "絞り込む"),
        ui_tel: p("TEL {}", "TEL {}"),
        ui_billing: p("Billing", "会計"),
        ui_one_row_per_live_table: p(
            "One row per live table session with something to settle. Open a session to freeze its bill, record a counter payment, or unlock it back to ordering.",
            "精算が必要なテーブルセッションを1行ずつ表示します。セッションを開くと伝票を確定し、カウンターでの支払いを記録するか、注文受付に戻すことができます。",
        ),
        ui_billing_2: p("Billing #{}", "会計 #{}"),
        ui_back_to_billing_list: p("← Back to billing list", "← 会計一覧に戻る"),
        ui_billing_table_session: p(
            "Billing — {1} (session #{2})",
            "会計 — {1}（セッション #{2}）",
        ),
        ui_branches: p("Branches", "店舗"),
        ui_new_branch: p("New Branch", "新しい店舗"),
        ui_a_branch_is_one_physical: p(
            "A branch is one physical location: its own tables, menu, register and reports. Staff work in one branch at a time and can switch from the sidebar when the shop has more than one active branch.",
            "店舗は1つの実店舗を表し、テーブル・メニュー・レジ・レポートをそれぞれ持ちます。スタッフは一度に1店舗で作業し、有効な店舗が複数あるときはサイドバーから切り替えられます。",
        ),
        ui_branch_saved: p("Branch saved.", "店舗を保存しました。"),
        ui_showing_every_branch_including_inactive: p(
            "Showing every branch, including inactive ones.",
            "無効な店舗を含め、すべての店舗を表示しています。",
        ),
        ui_show_active_branches_only: p("Show active branches only", "有効な店舗のみ表示"),
        ui_inactive_branches_are_hidden: p(
            "Inactive branches are hidden.",
            "無効な店舗は非表示です。",
        ),
        ui_show_all_branches: p("Show all branches", "すべての店舗を表示"),
        ui_name: p("Name", "名前"),
        ui_english_name: p("English name", "英語名"),
        ui_order: p("Order", "表示順"),
        ui_status: p("Status", "状態"),
        ui_updated_jst: p("Updated (JST)", "更新日時（JST）"),
        ui_current: p("Current", "選択中"),
        ui_edit: p("Edit", "編集"),
        ui_categories: p("Categories", "カテゴリー"),
        ui_new_category: p("New Category", "新しいカテゴリー"),
        ui_back_to_categories: p("← Back to categories", "← カテゴリー一覧に戻る"),
        ui_only_active_categories_appear_on: p(
            "Only active categories appear on the customer menu. The Japanese name is what customers see by default; the English name shows when a customer switches the menu to English.",
            "有効なカテゴリーだけがお客様のメニューに表示されます。お客様には日本語名が表示され、メニューを英語に切り替えると英語名が表示されます。",
        ),
        ui_back_to_content_pages: p("← Back to content pages", "← ページ一覧に戻る"),
        ui_only_published_pages_are_visible: p(
            "Only published pages are visible to customers, at /info/ followed by the slug. Bodies are plain text — a blank line starts a new paragraph; line breaks and tags are shown as typed, never interpreted.",
            "公開中のページだけがお客様に表示されます（/info/ の後にスラッグを付けたアドレス）。本文はプレーンテキストです。空行で段落が変わり、改行やタグは入力したとおりに表示され、解釈されません。",
        ),
        ui_content_pages: p("Content Pages", "ページ"),
        ui_new_page: p("New Page", "新しいページ"),
        ui_published_pages_appear_on_the: p(
            "Published pages appear on the customer surface at the address shown, linked from the footer of the customer pages. Bodies are plain text — a blank line starts a new paragraph, and anything typed is shown as-is, never interpreted as markup.",
            "公開中のページは、表示されているアドレスでお客様向け画面に表示され、お客様ページのフッターからリンクされます。本文はプレーンテキストです。空行で段落が変わり、入力した内容はマークアップとして解釈されず、そのまま表示されます。",
        ),
        ui_table: p("Table", "テーブル"),
        ui_type_to_search_or_open: p(
            "Type to search, or open the list",
            "入力して検索、または一覧を開く",
        ),
        ui_open_the_list: p("Open the list", "一覧を開く"),
        ui_choose_a_table: p("Choose a table…", "テーブルを選択…"),
        ui_open_register: p("Open register", "レジを開く"),
        ui_session: p("Session: {}", "セッション：{}"),
        ui_ordering_is_closed_while_the: p(
            "— ordering is closed while the bill is frozen, exactly as on the customer's phone. Unlock the bill on the Billing screen to enter more orders.",
            "— 伝票の確定中は、お客様のスマートフォンと同じく注文を受け付けません。追加の注文を入力するには、会計画面で伝票の確定を解除してください。",
        ),
        ui_admin_home: p("‹ Admin home", "‹ 管理ホーム"),
        ui_order_entry: p("Order entry", "注文入力"),
        ui_in_charge: p("In charge: {}", "担当：{}"),
        ui_receipts: p("Receipts ({})", "伝票（{}）"),
        ui_menu: p("Menu", "メニュー"),
        ui_menu_view: p("Menu view", "メニューの表示"),
        ui_tile: p("Tile", "タイル"),
        ui_list: p("List", "リスト"),
        ui_search: p("Search", "検索"),
        ui_custom_item: p("Custom item", "自由入力の商品"),
        ui_menu_settings: p("Menu settings", "メニューの設定"),
        ui_search_items: p("Search items…", "商品を検索…"),
        ui_search_items_2: p("Search items", "商品を検索"),
        ui_add: p("Add", "追加"),
        ui_counter_entry: p("{} — Counter Entry", "{} — 注文入力"),
        ui_back_to_the_register: p("← Back to the register", "← レジに戻る"),
        ui_this_item_is_sold_out: p(
            "This item is sold out and cannot be added — the same rule as the customer's menu.",
            "この商品は品切れのため追加できません（お客様のメニューと同じルールです）。",
        ),
        ui_this_item_is_outside_its: p(
            "This item is outside its availability window and cannot be added — the same rule as the customer's menu.",
            "この商品は提供時間外のため追加できません（お客様のメニューと同じルールです）。",
        ),
        ui_quantity: p("Quantity", "数量"),
        ui_note: p("Note", "メモ"),
        ui_allergies_or_requests_as_the: p(
            "Allergies or requests, as the customer states them.",
            "アレルギーやご要望を、お客様の言葉どおりに入力します。",
        ),
        ui_add_to_order: p("Add to order", "注文に追加"),
        ui_cancel: p("Cancel", "キャンセル"),
        ui_held_receipts: p("Held Receipts", "一時保存伝票"),
        ui_back_to_counter_entry: p("← Back to counter entry", "← 注文入力に戻る"),
        ui_receipts_held_at_the_register: p(
            "Receipts held at the register. Any staff member with counter entry can recall any held receipt — the creator is shown so a receipt is never anonymous. Placing or discarding a receipt removes it from this list.",
            "レジで一時保存した伝票です。注文入力の権限があるスタッフは誰でも呼び出せます。作成者が表示されるため、伝票が匿名になることはありません。注文を確定するか破棄すると、この一覧から消えます。",
        ),
        ui_held_receipts_2: p("Held receipts", "一時保存伝票"),
        ui_receipt: p("Receipt", "伝票"),
        ui_created_by: p("Created by", "作成者"),
        ui_lines: p("Lines", "明細数"),
        ui_total: p("Total", "合計"),
        ui_age: p("Age", "経過時間"),
        ui_recall: p("Recall", "呼び出す"),
        ui_back_to_the_admin_home: p("Back to the admin home", "管理ホームに戻る"),
        ui_who_can_do_this: p("Who can do this", "この操作ができるアカウント"),
        ui_this_screen_needs_the: p("This screen needs the", "この画面には"),
        ui_permission: p("permission.", "の権限が必要です。"),
        ui_no_active_account_currently_holds: p(
            "No active account currently holds this permission. An account holding the settings permission can grant it under Staff Accounts → Edit → Permissions.",
            "現在、この権限を持つ有効なアカウントはありません。設定の権限を持つアカウントが、スタッフアカウント → 編集 → 権限 で付与できます。",
        ),
        ui_ask_one_of_these_accounts: p(
            "Ask one of these accounts — they hold it:",
            "次のアカウントが権限を持っています。依頼してください：",
        ),
        ui_back_to_items: p("← Back to items", "← 商品一覧に戻る"),
        ui_prices_are_tax_included_yen: p(
            "Prices are tax-included yen, exactly as the customer pays. The printer target decides which printer the order ticket goes to when this item is ordered.",
            "価格は税込の円で、お客様のお支払い額そのものです。プリンターの送り先は、この商品が注文されたときに注文伝票を印刷するプリンターを決めます。",
        ),
        ui_item_options: p("Item Options", "商品のオプション"),
        ui_back_to_the_item: p("← Back to the item", "← 商品に戻る"),
        ui_options: p("Options — {}", "オプション — {}"),
        ui_this_item_offers_the_option: p(
            "This item offers the option groups attached below, in order. Groups and their values are registered once in the",
            "この商品は、下に設定したオプショングループを順に表示します。グループとその選択肢は",
        ),
        ui_options_registry: p("Options registry", "オプション一覧"),
        ui_and_shared_by_every_item: p(
            "and shared by every item that attaches them — edit them there, not here.",
            "で一度だけ登録し、設定したすべての商品で共有します。編集はここではなく、そちらで行ってください。",
        ),
        ui_back_to_bulk_operations: p("← Back to bulk operations", "← 一括操作に戻る"),
        ui_upload_a_csv_file_in: p(
            "Upload a CSV file in the export format (UTF-8 or Shift_JIS). The file is validated first and nothing is written until you confirm on the preview page; a file with any error applies nothing.",
            "エクスポートと同じ形式の CSV ファイル（UTF-8 または Shift_JIS）をアップロードします。まずファイルを検証し、プレビュー画面で確定するまで何も書き込みません。エラーが1つでもあるファイルは何も反映しません。",
        ),
        ui_back_to_import: p("← Back to import", "← 取り込みに戻る"),
        ui_back_to_notices: p("← Back to notices", "← お知らせ一覧に戻る"),
        ui_only_published_notices_appear_on: p(
            "Only published notices appear on the customer menus. Turn publishing off to hide a notice without deleting it. Bodies are plain text — line breaks and tags are shown as typed, never interpreted.",
            "公開中のお知らせだけがお客様のメニューに表示されます。削除せずに隠すには、公開をオフにしてください。本文はプレーンテキストです。改行やタグは入力したとおりに表示され、解釈されません。",
        ),
        ui_notices: p("Notices", "お知らせ"),
        ui_new_notice: p("New Notice", "新しいお知らせ"),
        ui_published_notices_appear_in_the: p(
            "Published notices appear in the band at the top of the customer menu (dine-in and takeout), in display order. While at least one notice is published, it replaces the announcement text from the server configuration. English text shows when a customer switches the menu to English; a notice without English text falls back to its Japanese text.",
            "公開中のお知らせは、お客様のメニュー（店内・テイクアウト）上部の帯に表示順で表示されます。公開中のお知らせが1件以上あると、サーバー設定のお知らせ文の代わりに表示されます。メニューを英語に切り替えると英語の文が表示され、英語の文がないお知らせは日本語の文が表示されます。",
        ),
        ui_back_to_options: p("← Back to options", "← オプション一覧に戻る"),
        ui_a_group_is_a_single: p(
            "A group is a single-choice question on the item page (size, spiciness, toppings). Its values are shared by every item the group is attached to — changing a value's name or price changes it on all of them for new orders; placed orders keep their snapshots.",
            "グループは商品ページで1つを選ぶ質問です（サイズ、辛さ、トッピングなど）。選択肢は、そのグループを設定したすべての商品で共有されます。選択肢の名前や価格を変えると、今後の注文ではすべての商品で変わります。確定済みの注文は当時の内容のままです。",
        ),
        ui_delete_this_group: p("Delete this group", "このグループを削除"),
        ui_options_2: p("Options", "オプション"),
        ui_new_option_group: p("New Option Group", "新しいオプショングループ"),
        ui_option_groups_are_registered_once: p(
            "Option groups are registered once here, then attached to menu items from each item's Options page. A group attached to an item offers its values on the item's customer page; the customer picks exactly one value per group. Renaming a group is safe — carts and orders keep the name they were placed with.",
            "オプショングループはここで一度だけ登録し、各商品のオプションページから商品に設定します。商品に設定したグループは、その商品のお客様ページで選択肢を表示し、お客様はグループごとに1つだけ選びます。グループ名を変えても安全です。カートや注文は確定時の名前を保ちます。",
        ),
        ui_group_name: p("Group name", "グループ名"),
        ui_filter_by_name: p("Filter by name", "名前で絞り込む"),
        ui_orders: p("Orders", "注文"),
        ui_today_s_orders: p("Today's Orders", "本日の注文"),
        ui_the_floor_board_for_today: p(
            "The floor board for today: advance each order as the kitchen works it, and answer table calls from here. Cancelled orders stay on the board, marked.",
            "本日の注文ボードです。キッチンの進み具合に合わせて注文を進め、テーブルからの呼び出しにもここで対応します。キャンセルした注文も印を付けてボードに残ります。",
        ),
        ui_kind: p("Kind", "種類"),
        ui_pickup_no_phone_order: p("Pickup no., phone, order #", "受取番号・電話番号・注文番号"),
        ui_change_password: p("Change password", "パスワードの変更"),
        ui_your_password: p("Your password", "あなたのパスワード"),
        ui_current_password: p("Current password", "現在のパスワード"),
        ui_required: p("Required", "必須"),
        ui_new_password: p("New password", "新しいパスワード"),
        ui_at_least_12_characters_and: p(
            "At least 12 characters, and different from the current one.",
            "12文字以上で、現在のパスワードとは異なるものにしてください。",
        ),
        ui_new_password_again: p("New password (again)", "新しいパスワード（確認）"),
        ui_printer_setup: p("Printer Setup", "プリンター設定"),
        ui_printer_settings_take_effect_on: p(
            "Printer settings take effect on the next job or poll — no restart. Values saved here win over the server config file; anything never saved here keeps using the config file, exactly as before this page existed. Each value shows where it currently comes from.",
            "プリンター設定は、次の印刷または問い合わせから反映されます（再起動は不要です）。ここで保存した値はサーバー設定ファイルより優先されます。ここで一度も保存していない項目は、このページができる前と同じく設定ファイルの値を使います。各項目には、現在の値の出どころを表示しています。",
        ),
        ui_register_cash: p("Register Cash", "レジ現金"),
        ui_this_business_day_is_already: p(
            "This business day is already closed — no further cash movements can be recorded for it.",
            "この営業日はすでに精算済みのため、現金の入出金を記録できません。",
        ),
        ui_float: p("Float", "釣銭準備金"),
        ui_opening_float: p("Opening float", "釣銭準備金"),
        ui_no_float_has_been_set: p(
            "No float has been set for today yet — the expected amount above starts from zero until one is.",
            "本日の釣銭準備金はまだ設定されていません。設定するまで、上の想定金額は0円から始まります。",
        ),
        ui_float_amount_yen: p("Float amount (yen)", "釣銭準備金（円）"),
        ui_set_float: p("Set float", "釣銭準備金を設定"),
        ui_open_drawer: p("Open drawer", "ドロワーを開く"),
        ui_cash_movement_type: p("Cash movement type", "入出金の種類"),
        ui_cash_in: p("Cash in", "入金"),
        ui_cash_out: p("Cash out", "出金"),
        ui_amount_yen: p("Amount (yen)", "金額（円）"),
        ui_reason: p("Reason", "理由"),
        ui_record_cash_in: p("Record cash in", "入金を記録"),
        ui_record_cash_out: p("Record cash out", "出金を記録"),
        ui_go_to_day_closing: p("Go to day closing →", "点検・精算へ →"),
        ui_day_closing: p("Day Closing", "点検・精算"),
        ui_business_date: p("Business date", "営業日"),
        ui_view_date: p("View date", "表示する日付"),
        ui_this_is_a_past_business: p(
            "This is a past business date — shown read-only. Checks and closes apply to the current business day only.",
            "過去の営業日のため、閲覧のみです。点検と精算は当日の営業日にだけ行えます。",
        ),
        ui_this_business_day_is_already_2: p(
            "This business day is already closed.",
            "この営業日はすでに精算済みです。",
        ),
        ui_count_and_close: p("Count and close", "数えて精算"),
        ui_count_the_drawer: p("Count the drawer", "ドロワーの現金を数える"),
        ui_count_by_denomination_or_enter: p(
            "Count by denomination, or enter a single total instead — denominations win when both are filled. Expected {}; the difference is counted minus expected.",
            "金種ごとに数えるか、合計額を1つ入力します。両方入力した場合は金種の入力が優先されます。想定金額は {} で、差額は「実際の金額 − 想定金額」です。",
        ),
        ui_count: p("{} count", "{} の枚数"),
        ui_counted_total_single_total_alternative: p(
            "Counted total (single-total alternative)",
            "実際の合計額（合計で入力する場合）",
        ),
        ui_optional: p("Optional", "任意"),
        ui_carry_the_counted_amount_forward: p(
            "Carry the counted amount forward as the next business day's float (close only)",
            "数えた金額を翌営業日の釣銭準備金として引き継ぐ（精算時のみ）",
        ),
        ui_counted: p("Counted:", "実際の金額："),
        ui_difference: p("· Difference:", "・差額："),
        ui_record_check_x: p("Record check (X)", "点検を記録（X）"),
        ui_close_the_day_z: p("Close the day (Z)", "本日を精算（Z）"),
        ui_back_to_register_cash: p("← Back to register cash", "← レジ現金に戻る"),
        ui_sales_report_categories: p("Sales Report — Categories", "売上レポート — カテゴリー"),
        ui_sales_by_category: p("Sales by Category", "カテゴリー別の売上"),
        ui_sales_report_day: p("Sales Report — Day", "売上レポート — 日次"),
        ui_sales_report: p("Sales Report", "売上レポート"),
        ui_sales_report_items: p("Sales Report — Items", "売上レポート — 商品"),
        ui_sales_by_item: p("Sales by Item", "商品別の売上"),
        ui_sales_report_daily_list: p("Sales Report — Daily List", "売上レポート — 日別一覧"),
        ui_daily_sales: p("Daily Sales", "日別の売上"),
        ui_shop_profile: p("Shop Profile", "店舗情報"),
        ui_the_shop_s_name_and: p(
            "The shop's name and contact details as customers see them, in the footer of every customer page. Saving takes effect the next time a page is displayed. The address and phone also print on receipts, under the shop name. Everything is shown exactly as typed (HTML tags are not interpreted).",
            "お客様に表示される店名と連絡先で、すべてのお客様ページのフッターに表示されます。保存すると、次にページを表示したときから反映されます。住所と電話番号はレシートの店名の下にも印刷されます。すべて入力したとおりに表示されます（HTML タグは解釈されません）。",
        ),
        ui_back_to_staff_accounts: p("← Back to staff accounts", "← スタッフアカウント一覧に戻る"),
        ui_staff_accounts: p("Staff Accounts", "スタッフアカウント"),
        ui_register_staff: p("Register Staff", "スタッフを登録"),
        ui_everyone_who_can_sign_in: p(
            "Everyone who can sign in to this admin. Deactivating an account ends its access on its next request — there is no delete, so an account (including the first one created at setup) can always be brought back by reactivating it.",
            "この管理画面にログインできる全員です。アカウントを無効にすると、次の操作からアクセスできなくなります。削除はないため、どのアカウント（初期設定で作成した最初のアカウントを含む）も、有効に戻せば再び使えます。",
        ),
        ui_active_sessions: p("Active Sessions", "ログインセッション"),
        ui_see_who_is_signed_in: p(
            "— see who is signed in and revoke a session.",
            "— ログイン中のスタッフを確認し、セッションを取り消せます。",
        ),
        ui_name_or_email: p("Name or email", "名前またはメールアドレス"),
        ui_search_staff: p("Search staff", "スタッフを検索"),
        ui_every_staff_sign_in_that: p(
            "Every staff sign-in that is still live. Revoking a session signs that browser out on its next request — use it for a lost device or a member who has left. Customer sessions are not shown here.",
            "現在有効なスタッフのログインです。セッションを取り消すと、そのブラウザは次の操作でログアウトされます。端末をなくしたときや、退職したスタッフがいるときに使います。お客様のセッションはここには表示されません。",
        ),
        ui_tables: p("Tables", "テーブル"),
        ui_dining_tables: p("Dining Tables", "テーブル"),
        ui_each_table_has_one_ordering: p(
            "Each table has one ordering URL, printed as the QR code on the table. The URL is shown once when a table is created or a new QR is printed — on this page until you open its printable QR sheet — and the server keeps only a hash of it.",
            "テーブルごとに注文用の URL が1つあり、テーブルの QR コードとして印刷します。URL はテーブルを作成したときや新しいQRを印刷したときに一度だけ表示され（印刷用の QR シートを開くまでこのページに表示されます）、サーバーにはそのハッシュだけが保存されます。",
        ),
        ui_time_jst: p("Time (JST)", "日時（JST）"),
        ui_staff: p("Staff", "スタッフ"),
        ui_action: p("Action", "操作"),
        ui_previous: p("← Previous", "← 前へ"),
        ui_next: p("Next →", "次へ →"),
        ui_summary: p("Summary", "概要"),
        ui_remaining: p("Remaining", "残額"),
        ui_paid: p("Paid", "支払済み"),
        ui_go_to_payment: p("Go to payment ↓", "支払いへ ↓"),
        ui_state: p("State", "状態"),
        ui_bill_discount: p("Bill discount", "伝票の割引"),
        ui_items: p("{} items", "商品 {}点"),
        ui_tax_included: p("{1} (tax included: {2})", "{1}（うち税 {2}）"),
        ui_tendered: p("Tendered", "お預かり"),
        ui_close_session: p("Close session", "セッションを終了"),
        ui_nothing_is_due_on_this: p(
            "Nothing is due on this bill. Close the session explicitly — no payment is recorded.",
            "この伝票には支払う金額がありません。セッションを明示的に終了してください。支払いは記録されません。",
        ),
        ui_close_session_nothing_to_pay: p(
            "Close session (nothing to pay)",
            "セッションを終了（支払いなし）",
        ),
        ui_counter_payment: p("Counter payment", "カウンターでの支払い"),
        ui_the_rest_of_this_bill: p(
            "The rest of this bill is being paid by phone; there is nothing for the counter to collect right now.",
            "この伝票の残りはスマートフォンで支払い中のため、今カウンターで受け取る金額はありません。",
        ),
        ui_unlock_back_to_ordering: p("Unlock (back to ordering)", "確定を解除（注文受付に戻す）"),
        ui_items_2: p("Items", "商品"),
        ui_item: p("Item", "商品"),
        ui_payments: p("Payments", "支払い"),
        ui_method: p("Method", "支払方法"),
        ui_amount: p("Amount", "金額"),
        ui_refunds: p("Refunds", "返金"),
        ui_payment: p("Payment", "支払い"),
        ui_refundable: p("Refundable", "返金可能額"),
        ui_item_return: p("Item return", "商品の返品"),
        ui_refund_through_payment: p("Refund through payment", "返金する支払い"),
        ui_refundable_2: p("#{1} {2} — refundable {3}", "#{1} {2} — 返金可能額 {3}"),
        ui_up_to: p("{1} (up to {2})", "{1}（最大 {2}）"),
        ui_record_return_print_refund_slip: p(
            "Record return & print refund slip",
            "返品を記録して返金票を印刷",
        ),
        ui_void_this_bill: p("Void this bill", "この伝票を取り消す"),
        ui_voiding_refunds_every_refundable_payment: p(
            "Voiding refunds every refundable payment in full and marks the bill voided.",
            "取り消すと、返金可能な支払いをすべて全額返金し、伝票を取消済みにします。",
        ),
        ui_void_bill: p("Void bill", "伝票を取り消す"),
        ui_refunds_and_voids_need_the: p(
            "Refunds and voids need the register admin permission.",
            "返金と取消には、レジ管理の権限が必要です。",
        ),
        ui_actions: p("Actions", "操作"),
        ui_start_billing_freeze_ordering: p(
            "Start billing (freeze ordering)",
            "会計を開始（注文受付を停止）",
        ),
        ui_session_closed: p("Session closed.", "セッションを終了しました。"),
        ui_reprint_receipt: p("Reprint receipt", "レシートを再印刷"),
        ui_print_bill_slip: p("Print bill slip", "伝票印刷"),
        ui_qr_print_on_printer: p("Print on printer", "プリンターで印刷"),
        ui_qr_print_this_table: p("Print {} only", "{}だけ印刷"),
        ui_qr_print_all_tables: p(
            "Print all tables on printer",
            "全テーブルをプリンターで印刷",
        ),
        ui_qr_print_station: p("Printer", "プリンター"),
        ui_qr_station_counter: p("Receipt printer", "レシートプリンター"),
        ui_qr_station_kitchen: p("Kitchen printer", "キッチンプリンター"),
        ui_formal_receipt: p("Formal receipt", "正式な領収書"),
        ui_formal_recipient: p("Made out to", "宛名"),
        ui_formal_description: p("Description", "但し書き"),
        ui_formal_issue: p("Issue formal receipt", "領収書を発行する"),
        ui_formal_reissue_note: p(
            "Already issued — the next copy prints marked as a reissue.",
            "発行済みです。次の発行分には「再発行」と印刷されます。",
        ),
        ui_hide_settled_sessions: p("Hide settled sessions", "精算済みのセッションを隠す"),
        ui_show_settled_closed_today: p(
            "Show settled (closed today)",
            "精算済み（本日終了分）を表示",
        ),
        ui_session_2: p("Session", "セッション"),
        ui_open: p("Open", "開く"),
        ui_branch_details: p("Branch details", "店舗の詳細"),
        ui_branch_name: p("Branch name", "店舗名"),
        ui_address: p("Address", "住所"),
        ui_phone: p("Phone", "電話番号"),
        ui_display_order: p("Display order", "表示順"),
        ui_branches_are_listed_in_this: p(
            "Branches are listed in this order in the switcher.",
            "店舗の切り替えには、この順で表示されます。",
        ),
        ui_save: p("Save", "保存"),
        ui_back_to_branches: p("Back to branches", "店舗一覧に戻る"),
        ui_branch_status: p("Branch status", "店舗の状態"),
        ui_this_branch_is_active_deactivating: p(
            "This branch is active. Deactivating it hides its tables from customers and removes it from the branch switcher; its data stays.",
            "この店舗は有効です。無効にすると、お客様にはテーブルが表示されなくなり、店舗の切り替えからも外れます。データは残ります。",
        ),
        ui_deactivate_branch: p("Deactivate branch", "店舗を無効にする"),
        ui_this_branch_is_inactive_its: p(
            "This branch is inactive: its tables refuse new customer sessions and it does not appear in the branch switcher.",
            "この店舗は無効です。テーブルでは新しいお客様のセッションを受け付けず、店舗の切り替えにも表示されません。",
        ),
        ui_activate_branch: p("Activate branch", "店舗を有効にする"),
        ui_now: p("Now", "現在"),
        ui_after: p("After", "変更後"),
        ui_resulting_prices: p("Resulting prices: {1} – {2}", "変更後の価格：{1} – {2}"),
        ui_item_s_would_drop_below: p(
            "{} item(s) would drop below ¥0. Lower the adjustment or narrow the scope.",
            "{}件の商品が¥0未満になります。調整額を下げるか、対象を絞ってください。",
        ),
        ui_for_price_adjustments_a_signed: p(
            "For price adjustments: a signed amount, e.g. 100 or -10. Percent rounds half-up to whole yen.",
            "価格の調整：符号付きの金額で入力します（例：100、-10）。パーセントは円未満を四捨五入します。",
        ),
        ui_expected_drawer: p("Expected drawer", "ドロワーの想定金額"),
        ui_expected_in_drawer: p("Expected in drawer", "ドロワーの想定金額"),
        ui_cash_sales: p("Cash sales", "現金売上"),
        ui_cash_refunds: p("Cash refunds", "現金での返金"),
        ui_today_s_movements: p("Today's movements", "本日の入出金"),
        ui_time: p("Time", "時刻"),
        ui_move_up: p("Move up", "上へ"),
        ui_move_down: p("Move down", "下へ"),
        ui_basics: p("Basics", "基本情報"),
        ui_japanese_name: p("Japanese name", "日本語名"),
        ui_the_category_heading_on_the: p(
            "The category heading on the menu board.",
            "メニューに表示するカテゴリーの見出しです。",
        ),
        ui_shown_on_the_english_menu: p(
            "Shown on the English menu; the Japanese name is used when this is blank.",
            "英語メニューに表示します。空欄のときは日本語名を使います。",
        ),
        ui_display: p("Display", "表示"),
        ui_categories_appear_in_ascending_order: p(
            "Categories appear in ascending order on the menu.",
            "カテゴリーはメニューに表示順の小さい順で表示されます。",
        ),
        ui_this_category_has_subcategories_so: p(
            "{}: this category has subcategories, so it stays top-level.",
            "{}：このカテゴリーにはサブカテゴリーがあるため、最上位のままです。",
        ),
        ui_active_shown_on_the_menu: p("Active (shown on the menu)", "有効（メニューに表示）"),
        ui_unsaved_changes: p("Unsaved changes", "未保存の変更があります"),
        ui_checks_and_closes: p("Checks and closes", "点検と精算"),
        ui_checks_and_closes_for_this: p("Checks and closes for this date", "この日の点検と精算"),
        ui_expected: p("Expected", "想定"),
        ui_counted_2: p("Counted", "実際"),
        ui_difference_2: p("Difference", "差額"),
        ui_denominations: p("Denominations", "金種"),
        ui_print_report: p("Print report", "レポートを印刷"),
        ui_day_summary: p("Day summary", "本日の概要"),
        ui_no_opening_float_was_set: p(
            "No opening float was set for this date — the expected amount counts it as zero.",
            "この日の釣銭準備金は設定されていません。想定金額では0円として計算します。",
        ),
        ui_card_sales_not_drawer_money: p(
            "Card sales (not drawer money)",
            "カード売上（ドロワー外）",
        ),
        ui_online_payment_sales_not_drawer: p(
            "Online payment sales (not drawer money)",
            "オンライン決済の売上（ドロワー外）",
        ),
        ui_gross_sales: p("Gross sales", "総売上"),
        ui_refunds_all_methods: p("Refunds (all methods)", "返金（すべての支払方法）"),
        ui_net_sales: p("Net sales", "純売上"),
        ui_tax_rate: p("Tax rate", "税率"),
        ui_post_discount_base: p("Post-discount base", "割引後の対象額"),
        ui_tax_included_2: p("Tax included", "うち税"),
        ui_by: p("By", "作成者"),
        ui_all_held_receipts: p("All held receipts", "一時保存伝票をすべて表示"),
        ui_line: p("Line", "行"),
        ui_error: p("Error", "エラー"),
        ui_category: p("Category", "カテゴリー"),
        ui_the_dish_name_on_the: p(
            "The dish name on the menu card, tickets and receipts.",
            "メニューカード・注文伝票・レシートに表示する料理名です。",
        ),
        ui_japanese_description: p("Japanese description", "日本語の説明"),
        ui_english_description: p("English description", "英語の説明"),
        ui_price_and_printing: p("Price and printing", "価格と印刷"),
        ui_price_yen_tax_included: p("Price (yen, tax included)", "価格（円・税込）"),
        ui_printer_target: p("Printer target", "プリンターの送り先"),
        ui_kitchen_for_food_counter_for: p(
            "Kitchen for food, counter for drinks and counter-served items.",
            "料理はキッチン、ドリンクやカウンターで出す商品はカウンターを選びます。",
        ),
        ui_highlight_menu_card_badge: p(
            "Highlight (menu card badge)",
            "おすすめ表示（メニューカードのバッジ）",
        ),
        ui_badges_ride_on_the_card: p(
            "Badges ride on the card photo on the customer menu.",
            "バッジはお客様メニューのカード写真の上に表示されます。",
        ),
        ui_items_appear_in_ascending_order: p(
            "Items appear in ascending order inside their category.",
            "商品はカテゴリー内で表示順の小さい順に表示されます。",
        ),
        ui_stock: p("Stock", "在庫"),
        ui_stock_counting_is_optional_leave: p(
            "Stock counting is optional: leave the count untracked and the item sells until you mark it sold out. A tracked item sells out automatically at zero, and every order takes its quantity off the count.",
            "在庫の管理は任意です。数を管理しない場合は、品切れにするまで販売を続けます。数を管理する商品は0になると自動で品切れになり、注文ごとに数量が差し引かれます。",
        ),
        ui_low_stock_threshold: p("Low-stock threshold", "在庫少の基準"),
        ui_staff_see_a_low_badge: p(
            "Staff see a Low badge at or below this count. Blank = no warning.",
            "この数以下になると、スタッフ画面に「残りわずか」のバッジが出ます。空欄は警告なしです。",
        ),
        ui_initial_stock: p("Initial stock", "初期在庫"),
        ui_start_counting_from_this_many: p(
            "Start counting from this many. Blank = not tracked.",
            "この数から数え始めます。空欄は在庫を管理しません。",
        ),
        ui_item_image: p("Item image", "商品の画像"),
        ui_remove_image: p("Remove image", "画像を削除"),
        ui_upload_a_new_image_png: p(
            "Upload a new image (PNG, JPEG or WebP, up to 20 MB)",
            "新しい画像をアップロード（PNG・JPEG・WebP、20 MB まで）",
        ),
        ui_upload_image: p("Upload image", "画像をアップロード"),
        ui_group: p("Group", "グループ"),
        ui_values: p("Values", "選択肢"),
        ui_display_order_for: p("Display order for {}", "{} の表示順"),
        ui_save_order: p("Save order", "順番を保存"),
        ui_detach: p("Detach", "外す"),
        ui_attach_a_registered_group: p("Attach a registered group", "登録済みのグループを設定"),
        ui_every_registered_group_is_already: p(
            "Every registered group is already attached to this item. Register more groups in the",
            "登録済みのグループはすべてこの商品に設定済みです。新しいグループは次の場所で登録してください：",
        ),
        ui_option_group: p("Option group", "オプショングループ"),
        ui_open_the_group_list: p("Open the group list", "グループの一覧を開く"),
        ui_select_a_group: p("Select a group", "グループを選択"),
        ui_where_the_group_appears_among: p(
            "Where the group appears among this item's groups; lower comes first.",
            "この商品のグループの中での表示位置です。小さいほど先に表示されます。",
        ),
        ui_attach: p("Attach", "設定"),
        ui_close: p("Close", "閉じる"),
        ui_stock_adjustment: p("Stock adjustment", "在庫の調整"),
        ui_current_stock: p("Current stock:", "現在の在庫："),
        ui_set: p("Set", "数を設定"),
        ui_subtract: p("Subtract", "差し引く"),
        ui_waste: p("Waste", "廃棄"),
        ui_stop_tracking: p("Stop tracking", "在庫管理をやめる"),
        ui_adjust_stock: p("Adjust stock", "在庫を調整"),
        ui_adjustments_apply_at_once_and: p(
            "Adjustments apply at once and are recorded in the stock history and the audit log. Saving the form above never changes the count.",
            "調整はすぐに反映され、在庫履歴と監査ログに記録されます。上のフォームを保存しても在庫数は変わりません。",
        ),
        ui_japanese: p("Japanese", "日本語"),
        ui_title: p("Title", "タイトル"),
        ui_body: p("Body", "本文"),
        ui_english_optional: p("English (optional)", "英語（任意）"),
        ui_english_title: p("English title", "英語のタイトル"),
        ui_english_body: p("English body", "英語の本文"),
        ui_shown_on_the_english_menu_2: p(
            "Shown on the English menu; the Japanese body is used when this is blank.",
            "英語メニューに表示します。空欄のときは日本語の本文を使います。",
        ),
        ui_notices_appear_in_ascending_order: p(
            "Notices appear in ascending order in the band.",
            "お知らせは帯の中に表示順の小さい順で表示されます。",
        ),
        ui_published_shown_on_the_menus: p(
            "Published (shown on the menus)",
            "公開（メニューに表示）",
        ),
        ui_delete_this_notice: p("Delete this notice", "このお知らせを削除"),
        ui_delete: p("Delete", "削除"),
        ui_shown_when_a_customer_switches: p(
            "Shown when a customer switches the menu to English; the Japanese name is used when blank.",
            "メニューを英語に切り替えたときに表示します。空欄のときは日本語名を使います。",
        ),
        ui_value: p("Value", "選択肢"),
        ui_price_change: p("Price change", "価格の変化"),
        ui_value_name_japanese: p("Value name (Japanese)", "選択肢の名前（日本語）"),
        ui_price_change_yen: p("Price change (yen)", "価格の変化（円）"),
        ui_added_to_the_item_price: p(
            "Added to the item price when this value is chosen. Blank means no change; negative values are allowed.",
            "この選択肢を選ぶと商品価格に加算されます。空欄は変化なしで、マイナスの値も入力できます。",
        ),
        ui_add_value: p("Add value", "選択肢を追加"),
        ui_selection: p("Selection", "選択方式"),
        ui_attached_to: p("Attached to", "設定先"),
        ui_item_s: p("{} item(s)", "商品 {}点"),
        ui_order_status_counts: p("Order status counts", "状態別の注文数"),
        ui_staff_calls: p("Staff calls", "スタッフ呼び出し"),
        ui_called_at: p("Called at", "呼び出し時刻"),
        ui_on_my_way: p("On my way", "対応中"),
        ui_place: p("Place", "場所"),
        ui_advance: p("Advance", "進める"),
        ui_print_failed: p("print failed", "印刷失敗"),
        ui_reprint: p("Reprint #{}", "#{} を再印刷"),
        ui_pickup_payment_method: p("Pickup payment method", "受け取り時の支払方法"),
        ui_cash: p("Cash", "現金"),
        ui_card_external_terminal: p("Card (external terminal)", "カード（外部端末）"),
        ui_tendered_cash: p("Tendered (cash)", "お預かり（現金）"),
        ui_change_to_return: p("Change to return:", "お返しするお釣り："),
        ui_clear_urgent: p("Clear urgent", "急ぎを解除"),
        ui_mark_urgent: p("Mark urgent", "急ぎにする"),
        ui_slug: p("Slug", "スラッグ"),
        ui_the_page_address_is_info: p(
            "The page address is /info/ plus this slug: lowercase letters, digits and hyphens, 3 to 60 characters. Changing the slug of a published page breaks links already shared.",
            "ページのアドレスは /info/ にこのスラッグを付けたものです。小文字の英字・数字・ハイフンで3〜60文字です。公開済みページのスラッグを変えると、共有済みのリンクが使えなくなります。",
        ),
        ui_shown_on_the_english_customer: p(
            "Shown on the English customer surface; the Japanese text is used when this is blank.",
            "英語のお客様画面に表示します。空欄のときは日本語の文を使います。",
        ),
        ui_published_visible_to_customers: p(
            "Published (visible to customers)",
            "公開（お客様に表示）",
        ),
        ui_delete_this_page: p("Delete this page", "このページを削除"),
        ui_customer_address: p("Customer address", "お客様向けアドレス"),
        ui_the_settings_were_not_saved: p(
            "The settings were not saved — fix the fields marked below. The previous values are unchanged.",
            "設定は保存されていません。下の印の付いた項目を直してください。以前の値は変わっていません。",
        ),
        ui_cloudprnt_connection: p("CloudPRNT connection", "CloudPRNT の接続"),
        ui_on_each_star_mc_print: p(
            "On each Star mC-Print printer's own web page, set the CloudPRNT server URL to:",
            "各 Star mC-Print プリンターの設定ページで、CloudPRNT のサーバー URL を次のように設定します：",
        ),
        ui_on_each_printer_enter_the: p(
            "On each printer, enter the user name and credential of that station's own login (in its section below) when one is set, and the shared login otherwise. The printers poll this URL over HTTPS; the public deployment address replaces this host when the app runs on the VPS.",
            "各プリンターには、その送り先専用のログイン（下の各欄）が設定されていればそのユーザー名と認証情報を、なければ共通のログインを入力します。プリンターは HTTPS でこの URL に問い合わせます。アプリを VPS で動かす場合は、このホストの代わりに公開アドレスを使います。",
        ),
        ui_channel: p("Channel", "接続方式"),
        ui_currently: p("Currently: {}", "現在の値：{}"),
        ui_host_tcp: p("Host (TCP)", "ホスト（TCP）"),
        ui_port_tcp: p("Port (TCP)", "ポート（TCP）"),
        ui_mac_address_cloudprnt: p("MAC address (CloudPRNT)", "MAC アドレス（CloudPRNT）"),
        ui_any_spelling_is_accepted_colons: p(
            "Any spelling is accepted (colons, dashes, dots, any case); it is stored in one canonical form.",
            "表記は問いません（コロン・ハイフン・ドット、大文字・小文字）。1つの形式に揃えて保存します。",
        ),
        ui_format: p("Format", "印字形式"),
        ui_cloudprnt_user_name_for_this: p(
            "CloudPRNT user name for this station (optional)",
            "この送り先の CloudPRNT ユーザー名（任意）",
        ),
        ui_give_this_station_its_own: p(
            "Give this station its own CloudPRNT login and its polls answer to it alone — the other station's credential, and the shared one below, stop working for this station's MAC. Clear the user name to go back to the shared login.",
            "この送り先に専用の CloudPRNT ログインを設定すると、問い合わせにはそのログインだけが使えます。もう一方の送り先の認証情報や下の共通のログインは、この送り先の MAC では使えなくなります。共通のログインに戻すには、ユーザー名を空にしてください。",
        ),
        ui_cloudprnt_credential_for_this_station: p(
            "CloudPRNT credential for this station",
            "この送り先の CloudPRNT 認証情報",
        ),
        ui_leave_blank_to_keep_the: p(
            "Leave blank to keep the current one",
            "空欄のままにすると現在の値を保ちます",
        ),
        ui_it_is_never_shown_back: p(
            "{}. It is never shown back.",
            "{}。保存後は表示されません。",
        ),
        ui_must_differ_from_the_kitchen: p(
            "Must differ from the kitchen printer's MAC — CloudPRNT routes by MAC.",
            "キッチンプリンターとは異なる MAC にしてください。CloudPRNT は MAC で送り先を決めます。",
        ),
        ui_shared_cloudprnt_credentials: p(
            "Shared CloudPRNT credentials",
            "共通の CloudPRNT 認証情報",
        ),
        ui_the_fallback_login_it_authenticates: p(
            "The fallback login: it authenticates any station that has no login of its own. Once both stations have their own, this shared pair authenticates nothing.",
            "専用のログインがない送り先を認証する予備のログインです。両方の送り先に専用のログインを設定すると、この共通のログインは使われなくなります。",
        ),
        ui_user_name: p("User name", "ユーザー名"),
        ui_credential: p("Credential", "認証情報"),
        ui_save_printer_settings: p("Save printer settings", "プリンター設定を保存"),
        ui_sales_reports: p("Sales reports", "売上レポート"),
        ui_day: p("Day", "日次"),
        ui_daily_list: p("Daily list", "日別一覧"),
        ui_the_item_sales_rolled_up: p(
            "The item sales rolled up by menu category.",
            "商品の売上をメニューのカテゴリー別に集計します。",
        ),
        ui_sort: p("Sort", "並べ替え"),
        ui_best_first: p("Best first", "売上の多い順"),
        ui_worst_first: p("Worst first", "売上の少ない順"),
        ui_from: p("From", "開始日"),
        ui_to: p("To", "終了日"),
        ui_show: p("Show", "表示"),
        ui_qty_sold: p("Qty sold", "販売数"),
        ui_returned: p("Returned", "返品数"),
        ui_gross: p("Gross", "総額"),
        ui_item_discounts: p("Item discounts", "商品割引"),
        ui_returns: p("Returns", "返品"),
        ui_net: p("Net", "純額"),
        ui_one_business_date_two_ledgers: p(
            "One business date, two ledgers: what was sold (orders, after discounts) and how it was paid (captured payments). The two totals differ while bills are still open.",
            "1つの営業日を2つの帳簿で表示します。売れたもの（注文・割引後）と、その支払い（受領済みの支払い）です。会計中の伝票がある間は、2つの合計が一致しません。",
        ),
        ui_prev: p("← Prev", "← 前日"),
        ui_closed_z: p("Closed (Z).", "精算済み（Z）。"),
        ui_the_headline_figures_below_are: p(
            "The headline figures below are the values frozen on the closing record; the detail tables are live.",
            "下の主要な数値は精算時に確定した値です。明細の表は現在の値です。",
        ),
        ui_headline_figures: p("Headline figures", "主要な数値"),
        ui_average_spend_order: p("Average spend / order", "注文あたりの平均単価"),
        ui_the_two_ledgers: p("The two ledgers", "2つの帳簿"),
        ui_orders_vs_payments: p("Orders vs payments", "注文と支払いの照合"),
        ui_sales_from_orders_after_discounts: p(
            "Sales from orders (after discounts)",
            "注文の売上（割引後）",
        ),
        ui_captured_payments: p("Captured payments", "受領済みの支払い"),
        ui_discounts_given_items_order_bills: p(
            "Discounts given (items + order bills)",
            "割引額（商品＋伝票）",
        ),
        ui_sales_by_payment_method: p("Sales by payment method", "支払方法別の売上"),
        ui_tax_by_rate: p("Tax by rate", "税率別の税額"),
        ui_post_discount_bases_bill_discounts: p(
            "Post-discount bases (bill discounts as saved on each bill); refunds subtracted per returned line's rate. Tax is the sum of the receipts: extracted once per bill and rate, then added up. A closed date shows the figures its close certified.",
            "割引後の対象額です（伝票の割引は各伝票に保存されたとおり）。返金は返品した明細の税率ごとに差し引きます。税額はレシートの合計で、伝票と税率ごとに一度ずつ計算してから合計します。精算済みの日は、精算で確定した数値を表示します。",
        ),
        ui_rate: p("Rate", "税率"),
        ui_base_tax_incl: p("Base (tax incl.)", "対象額（税込）"),
        ui_tax_sum_of_receipts: p("Tax (sum of receipts)", "税額（レシートの合計）"),
        ui_order_counts: p("Order counts", "注文数"),
        ui_orders_placed: p("Orders placed", "注文数"),
        ui_dine_in: p("Dine-in", "店内"),
        ui_takeout: p("Takeout", "テイクアウト"),
        ui_counter_entered: p("Counter-entered", "カウンター入力"),
        ui_refunds_recorded: p("Refunds recorded", "記録された返金"),
        ui_register_closing: p("Register closing", "レジの精算"),
        ui_per_menu_item_over_the: p(
            "Per menu item over the period: quantity sold, gross, item discounts, returns and net. Bill-level discounts are not attributed to items.",
            "期間内のメニュー商品ごとの販売数・総額・商品割引・返品・純額です。伝票全体の割引は商品に割り振りません。",
        ),
        ui_best_sellers_first: p("Best sellers first", "よく売れた順"),
        ui_worst_sellers_first: p("Worst sellers first", "売れなかった順"),
        ui_net_sales_per_business_date: p(
            "Net sales per business date. Open a date for its day view.",
            "営業日ごとの純売上です。日付を開くとその日の詳細を表示します。",
        ),
        ui_shop_information: p("Shop information", "店舗の基本情報"),
        ui_shop_name: p("Shop name", "店名"),
        ui_contact_and_hours: p("Contact and hours", "連絡先と営業時間"),
        ui_opening_hours: p("Opening hours", "営業時間"),
        ui_for_example_11_00_22: p(
            "For example: 11:00–22:00 (last order 21:30), closed Tuesdays.",
            "例：11:00–22:00（ラストオーダー 21:30）、火曜定休",
        ),
        ui_invoice_registration_number: p(
            "Invoice registration number",
            "適格請求書発行事業者の登録番号",
        ),
        ui_business_day_changeover_time: p("Business-day changeover time", "営業日の切り替え時刻"),
        ui_branches_this_profile_belongs_to: p(
            "Branches: this profile belongs to the branch you are working in. Manage the shop's branches on the",
            "店舗：この店舗情報は作業中の店舗のものです。店舗の管理は",
        ),
        ui_page: p("page.", "ページで行います。"),
        ui_receipt_info: p("Receipt info", "伝票情報"),
        ui_order_list: p("Order list", "注文一覧"),
        ui_new_receipt: p("New receipt", "新しい伝票"),
        ui_not_chosen: p("Not chosen", "未選択"),
        ui_opened: p("Opened", "開始"),
        ui_in_charge_2: p("In charge", "担当"),
        ui_separate_accounting: p("Separate accounting", "個別会計"),
        ui_custom: p("Custom", "自由入力"),
        ui_unavailable_now_sold_out_or: p(
            "Unavailable now (sold out or inactive)",
            "現在販売できません（品切れまたは無効）",
        ),
        ui_update: p("Update", "更新"),
        ui_remove: p("Remove", "削除"),
        ui_each: p("{} each", "単価 {}"),
        ui_discount: p("Discount", "割引"),
        ui_no_discount: p("No discount", "割引なし"),
        ui_off: p("¥ off", "円引き"),
        ui_off_2: p("% off", "％引き"),
        ui_set_discount: p("Set discount", "割引を設定"),
        ui_items_incl_tax: p(
            "{1} items: {2} (incl. tax {3})",
            "商品 {1}点：{2}（うち税 {3}）",
        ),
        ui_incl_tax: p("(incl. tax)", "（税込）"),
        ui_customer_name: p("Customer name", "お客様のお名前"),
        ui_ask_the_customer_and_type: p(
            "Ask the customer and type it as stated; it is printed on the ticket and shown on the orders board.",
            "お客様に伺い、おっしゃったとおりに入力します。注文伝票に印刷され、注文ボードに表示されます。",
        ),
        ui_bill_discount_kind: p("Bill discount kind", "伝票の割引の種類"),
        ui_no_bill_discount: p("No bill discount", "伝票の割引なし"),
        ui_off_the_bill: p("¥ off the bill", "伝票から円引き"),
        ui_off_the_bill_2: p("% off the bill", "伝票から％引き"),
        ui_bill_discount_value: p("Bill discount value", "伝票の割引の値"),
        ui_bill_discount_label: p("Bill discount label", "伝票の割引の名前"),
        ui_e_g_coupon_name: p("e.g. coupon name", "例：クーポン名"),
        ui_hold_label: p("Hold label", "一時保存の名前"),
        ui_e_g_customer_name: p("e.g. customer name", "例：お客様のお名前"),
        ui_account: p("Account", "アカウント"),
        ui_display_name: p("Display name", "表示名"),
        ui_email: p("Email", "メールアドレス"),
        ui_the_sign_in_address_changing: p(
            "The sign-in address. Changing it signs the account out everywhere.",
            "ログインに使うアドレスです。変更すると、すべての端末でログアウトします。",
        ),
        ui_password: p("Password", "パスワード"),
        ui_leave_blank_to_keep_the_2: p(
            "Leave blank to keep the current password. A new password signs the account out everywhere.",
            "空欄のままにすると現在のパスワードを保ちます。新しいパスワードにすると、すべての端末でログアウトします。",
        ),
        ui_at_least_12_characters_the: p(
            "At least 12 characters. The account is active as soon as it is registered.",
            "12文字以上。登録するとすぐにアカウントが有効になります。",
        ),
        ui_role: p("Role", "役割"),
        ui_choosing_a_role_applies_its: p(
            "Choosing a role applies its permission bundle when you save. Custom keeps the ticked permissions below.",
            "役割を選ぶと、保存時にその役割の権限一式を設定します。カスタムは下でチェックした権限を保ちます。",
        ),
        ui_permissions: p("Permissions", "権限"),
        ui_permissions_are_granted_per_account: p(
            "Permissions are granted per account and take effect on the account's next request — revoking one closes the screen immediately, with no need to sign out. An account with nothing ticked can still open the dashboard and the audit log.",
            "権限はアカウントごとに付与し、そのアカウントの次の操作から反映されます。権限を外すと、ログアウトしなくてもその画面はすぐに閉じます。何もチェックしていないアカウントでも、ダッシュボードと監査ログは開けます。",
        ),
        ui_access: p("Access", "利用できる店舗"),
        ui_home_branch: p("Home branch", "所属店舗"),
        ui_the_branch_this_account_starts: p(
            "The branch this account starts in when it signs in.",
            "ログインしたときに最初に開く店舗です。",
        ),
        ui_english: p("English", "英語"),
        ui_active_can_sign_in: p("Active (can sign in)", "有効（ログインできる）"),
        ui_you_cannot_deactivate_your_own: p(
            "You cannot deactivate your own account, and the last active account cannot be deactivated. At least one active account must keep the settings permission.",
            "自分のアカウントと、最後の1つの有効なアカウントは無効にできません。設定の権限を持つ有効なアカウントが、少なくとも1つ必要です。",
        ),
        ui_hide_inactive_accounts: p("Hide inactive accounts", "無効なアカウントを隠す"),
        ui_show_inactive_accounts: p("Show inactive accounts", "無効なアカウントを表示"),
        ui_last_login_jst: p("Last login (JST)", "最終ログイン（JST）"),
        ui_you: p("(you)", "（あなた）"),
        ui_staff_member: p("Staff member", "スタッフ"),
        ui_expires_jst: p("Expires (JST)", "有効期限（JST）"),
        ui_this_session: p("— this session", "— このセッション"),
        ui_current_session: p("Current session", "現在のセッション"),
        ui_revoke: p("Revoke", "取り消す"),
        ui_ordering_url_for_shown_once: p(
            "Ordering URL for {} (shown once — print it for the QR code now):",
            "{} の注文用 URL（一度だけ表示します。今すぐ QR コード用に印刷してください）：",
        ),
        ui_open_the_printable_qr_sheet: p(
            "Open the printable QR sheet",
            "印刷用の QR シートを開く",
        ),
        ui_opening_it_ends_this_one: p(
            "— opening it ends this one-time display. It works on this server's address. It will not be shown again after that; printing a new QR replaces it.",
            "— 開くと、この一度だけの表示は終わります。このサーバーのアドレスで使えます。その後は再表示されません。新しいQRを印刷すると置き換わります。",
        ),
        ui_table_label: p("Table label", "テーブル名"),
        ui_deactivate: p("Deactivate", "無効にする"),
        ui_activate: p("Activate", "有効にする"),
        ui_new_table: p("New table", "新しいテーブル"),
        ui_the_name_staff_and_customers: p(
            "The name staff and customers see for the table, for example T1 or Counter 2.",
            "スタッフとお客様に表示するテーブルの名前です（例：T1、カウンター2）。",
        ),
        ui_add_table: p("Add table", "テーブルを追加"),
        ui_label: p("Label", "名前"),
        ui_rename: p("Rename", "名前を変更"),
        ui_token: p("QR", "QR"),
        ui_activation: p("Activation", "有効・無効"),
        soldouts_title: p("Sold-outs", "品切れ"),
        soldouts_intro: p(
            "Tick what is sold out and save once. Every change is recorded, as with the single button.",
            "品切れの商品にチェックを入れて、まとめて保存します。変更はひとつずつ記録されます。",
        ),
        soldouts_filter: p("Filter by name", "名前で絞り込み"),
        soldouts_locked: p("Out of stock — adjust stock", "在庫切れ — 在庫を調整"),
        soldouts_save: p("Save (changes: {})", "保存（{}件）"),
        soldouts_save_plain: p("Save", "保存"),
        soldouts_cancel: p("Cancel", "キャンセル"),
        soldouts_updated: p("Changes saved: {}", "{}件を更新しました"),
        soldouts_stale: p(
            "Changed by someone else — reopen the list. Nothing was saved.",
            "ほかの端末で変更されました — 開き直してください。保存されていません。",
        ),
        home_badge_in_flight: p("{} in flight", "進行中 {}"),
        home_badge_new: p("{} new", "新規 {}"),
        home_badge_waiting: p("{} waiting", "待ち {}"),
        home_badge_problem: p("{} failed", "異常 {}"),
        home_badge_calls: p("{} calling", "呼出 {}"),
        home_badge_ready: p("{} ready", "提供待ち {}"),
        home_badge_join: p(" · ", "・"),
        board_preset_label: p("View", "表示"),
        board_preset_all: p("All", "すべて"),
        board_preset_kitchen: p("Kitchen", "キッチン"),
        board_preset_service: p("Service", "サービス"),
        board_preset_empty: p("Nothing for {} right now.", "{}の対象はありません。"),
        board_preset_show_all: p("Show all", "すべて表示"),
        pos_popular_today: p("Popular today", "本日の人気"),
        billing_take_payment: p("Take payment", "会計する"),
        pay_to_collect: p("To collect", "請求額"),
        pay_short: p("Short by {}", "{}不足"),
        pay_enter_tendered: p(
            "Enter the amount received",
            "お預かり金額を入力してください",
        ),
        pay_part_toggle: p("Pay part of the bill", "一部を支払う"),
        empty_notices: p("No notices yet.", "お知らせはまだありません。"),
        empty_notices_action: p("New notice", "お知らせを追加"),
        empty_pages: p("No content pages yet.", "ページはまだありません。"),
        empty_pages_action: p("New page", "ページを追加"),
        empty_staff: p("No staff accounts match.", "該当するスタッフはいません。"),
        empty_staff_sessions: p(
            "No active staff sessions.",
            "ログイン中のセッションはありません。",
        ),
        empty_audit: p("No audit entries match.", "該当する記録はありません。"),
        empty_tables: p("No tables yet.", "テーブルがまだありません。"),
        empty_tables_action: p("Add a table", "テーブルを追加"),
        empty_billing_rows: p("No sessions to bill.", "会計待ちのセッションはありません。"),
        empty_slip: p(
            "No items yet — tap a product to add it.",
            "まだ商品がありません — 商品をタップして追加してください。",
        ),
        empty_held: p("No held receipts.", "保留中の伝票はありません。"),
        empty_orders: p("No orders match.", "該当する注文はありません。"),
        empty_orders_clear: p("Clear the filters", "絞り込みを解除"),
        empty_bill_items: p("No items.", "商品はありません。"),
        empty_bill_payments: p("No payments yet.", "支払いはまだありません。"),
        empty_bill_refunds: p("No refunds recorded.", "返金の記録はありません。"),
        empty_options: p(
            "No option groups match.",
            "該当するオプションはありません。",
        ),
        empty_options_action: p("New option group", "オプションを追加"),
        empty_option_values: p(
            "No values yet. A group with no values is not offered to customers.",
            "値がまだありません。値のないグループはお客様に表示されません。",
        ),
        empty_item_options: p(
            "No option groups attached to this item yet.",
            "このアイテムにはオプションがまだありません。",
        ),
        empty_branches: p("No branches yet.", "店舗がまだありません。"),
        empty_cash_movements: p(
            "No cash movements recorded today.",
            "本日の入出金はありません。",
        ),
        empty_closing_history: p(
            "No check or close recorded for this date yet.",
            "この日の点検・精算の記録はまだありません。",
        ),
        empty_report_closing: p(
            "No check or close recorded for this date.",
            "この日の点検・精算の記録はありません。",
        ),
        empty_report_days: p("No days in this period.", "この期間のデータはありません。"),
        empty_report_items: p(
            "No item sales in this period.",
            "この期間の商品売上はありません。",
        ),
        empty_report_categories: p(
            "No category sales in this period.",
            "この期間のカテゴリー売上はありません。",
        ),
        empty_report_payments: p(
            "No captured payments on this date.",
            "この日の支払いはありません。",
        ),
        empty_report_tax: p(
            "No taxable sales on this date.",
            "この日の課税売上はありません。",
        ),
        toast_dismiss: p("Dismiss", "閉じる"),
        toast_region: p("Notifications", "お知らせ"),
        toast_conn_error: p(
            "Couldn't reach the server. Nothing was changed.",
            "サーバーに接続できませんでした。変更は行われていません。",
        ),
        toast_action_error: p(
            "That didn't work. Check the screen and try again.",
            "処理できませんでした。画面を確認して、もう一度お試しください。",
        ),
        confirm_delete: p("Delete", "削除する"),
        confirm_continue: p("Continue", "続ける"),
        confirm_logout: p("Log out?", "ログアウトしますか？"),
        confirm_branch_switch: p("Switch to {}?", "{}に切り替えますか？"),
        confirm_branch_switch_detail: p(
            "The slip you are entering stays in {}.",
            "入力中の伝票は{}に残ります。",
        ),
        confirm_branch_switch_action: p("Switch branch", "店舗を切り替える"),
        confirm_cancel_order_detail: p(
            "Stock is restored, and a cancellation ticket prints if a ticket was printed.",
            "在庫が戻り、伝票を印刷済みの場合はキャンセル伝票が印刷されます。",
        ),
        confirm_cancel_order_action: p("Cancel order", "注文を取消"),
        confirm_comp_detail: p(
            "The order is cancelled and the bill is recalculated.",
            "注文は取消となり、会計が再計算されます。",
        ),
        confirm_comp_action: p("Remove order", "注文を除外"),
        confirm_delete_slip: p("Delete this slip?", "この伝票を削除しますか？"),
        confirm_delete_slip_detail: p(
            "All its lines are discarded. Nothing is charged.",
            "すべての明細が破棄されます。会計は発生しません。",
        ),
        confirm_delete_selected: p("Delete the selected lines?", "選択した明細を削除しますか？"),
        pos_delete_selected: p("Delete selected", "選択を削除"),
        drafts_delete_confirm_detail: p(
            "Its items are discarded and nothing is charged.",
            "商品は破棄され、会計は発生しません。",
        ),
        confirm_pay_cash: p(
            "Record a cash payment of {}?",
            "現金 {} の支払いを記録しますか？",
        ),
        confirm_pay_card: p(
            "Record a card payment of {}?",
            "カード {} の支払いを記録しますか？",
        ),
        confirm_void_bill_detail: p(
            "Every payment is refunded in full and the bill's orders are voided.",
            "すべての支払いが全額返金され、この会計の注文は無効になります。",
        ),
        confirm_void_bill_action: p("Void bill", "会計を取り消す"),
        msg_reprint_needs_billing: p(
            "Reprinting a receipt, bill slip or refund slip needs the billing permission.",
            "領収書・お会計票・返金伝票の再印刷には、会計の権限が必要です。",
        ),
        msg_reprint_needs_register_admin: p(
            "Reprinting a closing report needs the register admin permission (Register closing, cash & refunds).",
            "精算レポートの再印刷には、レジ管理の権限（点検・精算、現金、返金）が必要です。",
        ),
        msg_a_drawer_opening_cannot_be_reprinted: p(
            "A drawer opening cannot be reprinted. Use Open drawer on the register screen.",
            "ドロワーの開放は再印刷できません。レジ画面の「ドロワーを開く」を使ってください。",
        ),
        board_takeout_return: p("Return items", "商品を返品"),
        board_takeout_void: p("Void order", "注文を取り消す"),
        confirm_void_takeout: p(
            "Void this takeout order?",
            "このテイクアウト注文を取り消しますか？",
        ),
        confirm_void_takeout_detail: p(
            "Every payment is refunded in full and the order is voided.",
            "すべての支払いが全額返金され、この注文は取り消されます。",
        ),
        msg_no_receipt_for_a_voided_bill: p(
            "This bill was voided, so no receipt can be issued or reprinted for it.",
            "この会計は取り消されているため、領収書の発行や再印刷はできません。",
        ),
        msg_no_receipt_everything_refunded: p(
            "Everything paid on this bill was refunded, so there is no amount left to receipt.",
            "この会計の支払いはすべて返金済みのため、領収書に記載する金額がありません。",
        ),
        msg_table_orders_void_with_the_bill: p(
            "A table order is voided with its bill. Settle the bill, then void it from the bill page.",
            "テーブルの注文は会計ごと取り消します。会計を精算してから、会計画面で取り消してください。",
        ),
        msg_void_only_settled_bills: p(
            "Only a settled bill can be voided. Correct an open bill with item cancel or Remove from bill.",
            "取消できるのは精算済みの会計だけです。未精算の会計は、品目の取消または「会計から除外」で訂正してください。",
        ),
        msg_unlock_needs_register_admin: p(
            "Unlocking a bill needs the register admin permission (Register closing, cash & refunds).",
            "会計のロック解除には、レジ管理の権限（点検・精算、現金、返金）が必要です。",
        ),
        msg_an_unlock_needs_a_reason: p(
            "An unlock needs a reason. Enter one and try again.",
            "ロック解除には理由が必要です。入力してからもう一度お試しください。",
        ),
        ui_unlock_reason: p("Reason for unlocking", "ロック解除の理由"),
        confirm_unlock_bill: p("Unlock this bill?", "この会計のロックを解除しますか？"),
        confirm_unlock_bill_detail: p(
            "The frozen total and the bill discount are cleared. The table can order again.",
            "確定した合計と会計割引は取り消され、テーブルは再び注文できるようになります。",
        ),
        confirm_unlock_bill_action: p("Unlock", "ロック解除"),
        closing_close_confirm_detail: p("This cannot be undone.", "元に戻せません。"),
        closing_close_action: p("Close the day", "精算する"),
        confirm_delete_category: p(
            "Delete the category \"{}\"?",
            "カテゴリー「{}」を削除しますか？",
        ),
        confirm_delete_category_detail: p(
            "Saving the sheet applies it.",
            "シートを保存すると反映されます。",
        ),
        confirm_price_change: p("Change the price to {}?", "価格を{}に変更しますか？"),
        confirm_price_change_detail: p(
            "Now {}. Orders already placed keep their price.",
            "現在は{}です。注文済みの分は変わりません。",
        ),
        confirm_price_change_action: p("Change price", "価格を変更"),
        confirm_detach_group_detail: p(
            "The group stays in the registry.",
            "グループ自体は残ります。",
        ),
        confirm_detach_action: p("Detach", "外す"),
        confirm_delete_option_group_detail: p(
            "All its values are deleted too.",
            "そのすべての選択肢も削除されます。",
        ),
        confirm_table_deactivate_detail: p(
            "Its QR code stops working and the table cannot take orders until it is reactivated.",
            "QRコードが使えなくなり、再び有効にするまで注文を受け付けません。",
        ),
        confirm_deactivate: p("Deactivate", "無効にする"),
        confirm_delete_notice_detail: p(
            "Guests will no longer see it.",
            "お客様に表示されなくなります。",
        ),
        confirm_delete_page_detail: p(
            "Its link stops working for guests.",
            "お客様向けのリンクが使えなくなります。",
        ),
        confirm_staff_deactivate: p(
            "Deactivate this staff account?",
            "このスタッフアカウントを無効にしますか？",
        ),
        confirm_staff_deactivate_detail: p(
            "They will no longer be able to sign in.",
            "このスタッフはサインインできなくなります。",
        ),
        change_card_label: p("Change", "お釣り"),
        change_card_tendered: p("Tendered {}", "お預かり {}"),
        change_card_paid: p("Paid {}", "お支払い {}"),
        change_card_close: p("Tap to close", "タップして閉じる"),
        change_card_sep: p(" · ", "・"),
        pos_hold_reason: p(
            "Add an item to hold this receipt.",
            "商品を追加すると保留できます。",
        ),
        print_banner_one: p("⚠ 1 print job failed today", "⚠ 本日の印刷失敗 1件"),
        print_banner_many: p("⚠ {} print jobs failed today", "⚠ 本日の印刷失敗 {}件"),
        print_heading: p("Printing problems", "印刷の問題"),
        print_reprint_all: p("Reprint all", "すべて再印刷"),
        print_earlier: p("Earlier ({})", "以前の分（{}件）"),
        print_reprint: p("Reprint", "再印刷"),
        print_reprint_pending: p("Reprint queued", "再印刷待ち"),
        print_reprints_queued: p("{} reprints queued", "{}件を再印刷に回しました"),
        print_reprints_queued_one: p("1 reprint queued", "1件を再印刷に回しました"),
        print_none_today: p(
            "No failed print jobs today.",
            "本日の印刷失敗はありません。",
        ),
        print_col_job: p("Job", "印刷番号"),
        print_col_station: p("Station", "ステーション"),
        print_col_kind: p("Kind", "種類"),
        print_col_order: p("Order", "注文"),
        print_col_attempts: p("Attempts", "試行回数"),
        print_col_last_error: p("Last error", "最後のエラー"),
        print_col_status: p("Status", "状態"),
        print_col_queued: p("Queued (JST)", "受付時刻"),
        print_inflight_heading: p("In-flight print jobs", "印刷待ちのジョブ"),
        print_inflight_note: p(
            "Paper queued or claimed but not yet confirmed printed. A job that stays here is stuck — check the printer for that station.",
            "送信待ち・送信中で、まだ印刷完了の確認がない伝票です。ここに残り続ける場合は、そのステーションのプリンターを確認してください。",
        ),
        print_status_waiting: p("Waiting", "送信待ち"),
        print_status_sending: p("Sending", "送信中"),
        kds_print_failed_one: p(
            "⚠ 1 kitchen slip did not print today",
            "⚠ 本日、キッチン伝票1件が印刷できていません",
        ),
        kds_print_failed_many: p(
            "⚠ {} kitchen slips did not print today",
            "⚠ 本日、キッチン伝票{}件が印刷できていません",
        ),
        kds_print_waiting_one: p(
            "⚠ 1 kitchen slip is waiting for the printer",
            "⚠ キッチン伝票1件がプリンターを待っています",
        ),
        kds_print_waiting_many: p(
            "⚠ {} kitchen slips are waiting for the printer",
            "⚠ キッチン伝票{}件がプリンターを待っています",
        ),
        kds_print_check: p(
            "Check the kitchen printer. This screen still shows every kitchen order.",
            "キッチンのプリンターを確認してください。キッチンの注文はこの画面ですべて確認できます。",
        ),
        kds_more: p("More actions", "その他の操作"),
        kds_new: p("New", "新規"),
        alert_sound_off: p("🔕 Sound off", "🔕 音オフ"),
        alert_sound_on: p("🔔 Sound on", "🔔 音オン"),
        alert_sound_blocked: p("Tap to allow sound", "タップして音を有効に"),
        kds_dark: p("◐ Dark", "◐ ダーク"),
        kds_columns_label: p("Kitchen columns", "キッチンの列"),
        kds_display_options: p("Display options", "表示の設定"),
        printers_test_button: p("Test print", "テスト印刷"),
        printers_test_hint: p(
            "The test uses the saved settings. Save first.",
            "テストは保存済みの設定で行います。先に保存してください。",
        ),
        printers_test_sending: p("Sending…", "送信中…"),
        printers_test_waiting: p(
            "Waiting for the printer to collect it…",
            "プリンターの受信を待っています…",
        ),
        printers_test_printed: p("✓ Printed at {}", "✓ {}に印刷しました"),
        printers_test_failed: p("Failed: {}", "失敗しました：{}"),
        printers_test_no_answer: p(
            "No answer from the printer in 60 s. Check the power, cable and address.",
            "60秒以内に応答がありません。電源・ケーブル・アドレスをご確認ください。",
        ),
    }
}

/// Today's date in JST, in the locale's long form. English
/// keeps the format the dashboard has always shown;
/// Japanese renders 年月日 with the weekday kanji (chrono's
/// `%a` is English-only, so the kanji come from a table).
/// The QR sheet's guest scan line in Japanese (PD-23). The
/// sheet is printed for guests, so it carries both lines.
pub const QR_SCAN_LINE_JA: &str =
    "スマートフォンで読み取ると、このテーブルの注文ページが開きます。";
/// The QR sheet's guest scan line in English (PD-23).
pub const QR_SCAN_LINE_EN: &str = "Scan with your phone to open this table's ordering page.";

impl StaffText {
    /// UX-M2: a setup checklist step's label (the key itself
    /// for an unknown step).
    pub fn setup_step_label(&self, key: &str) -> &'static str {
        match key {
            "shop" => self.setup_step_shop,
            "invoice" => self.setup_step_invoice,
            "day_start" => self.setup_step_day_start,
            "printers" => self.setup_step_printers,
            "menu" => self.setup_step_menu,
            "tables" => self.setup_step_tables,
            "staff" => self.setup_step_staff,
            _ => "",
        }
    }

    /// A confirm text with the subject filled in (DV-16):
    /// `template` holds one `{}`.
    pub fn fill(&self, template: &str, subject: &str) -> String {
        template.replacen("{}", subject, 1)
    }

    /// Fills the single `{}` slot of a catalogue string with
    /// any displayable value (UX-X1 template strings).
    /// A tag's label by code (UX-G2); an unknown code reads as itself.
    pub fn tag_label<'a>(&self, code: &'a str) -> &'a str
    where
        'static: 'a,
    {
        match code {
            "egg" => self.tag_egg,
            "milk" => self.tag_milk,
            "wheat" => self.tag_wheat,
            "buckwheat" => self.tag_buckwheat,
            "peanut" => self.tag_peanut,
            "shrimp" => self.tag_shrimp,
            "crab" => self.tag_crab,
            "walnut" => self.tag_walnut,
            "vegetarian" => self.tag_vegetarian,
            "spicy" => self.tag_spicy,
            other => other,
        }
    }

    /// A call reason's label by code (UX-G3); unknown → Other.
    pub fn call_reason_label(&self, code: &str) -> &'static str {
        match code {
            "water" => self.call_reason_water,
            "cutlery" => self.call_reason_cutlery,
            "question" => self.call_reason_question,
            _ => self.call_reason_other,
        }
    }

    /// A permission's display name, by key (UX-X1).
    pub fn permission_label(&self, key: &str) -> &'static str {
        use crate::models::staff as m;
        match key {
            m::PERMISSION_ORDER_UPDATE => self.perm_order_update,
            m::PERMISSION_BILLING => self.perm_billing,
            m::PERMISSION_ORDERS => self.perm_orders,
            m::PERMISSION_KITCHEN => self.perm_kitchen,
            m::PERMISSION_SERVICE => self.perm_service,
            m::PERMISSION_MENU => self.perm_menu,
            m::PERMISSION_TABLES => self.perm_tables,
            m::PERMISSION_CONTENT => self.perm_content,
            m::PERMISSION_REPORTS => self.perm_reports,
            m::PERMISSION_REGISTER_ADMIN => self.perm_register_admin,
            m::PERMISSION_SETTINGS => self.perm_settings,
            m::PERMISSION_QR_RESET => self.perm_qr_reset,
            _ => "",
        }
    }

    /// A role's display name, by key (UX-X1); None for an
    /// unknown key.
    pub fn role_label(&self, key: &str) -> Option<&'static str> {
        use crate::models::staff as m;
        Some(match key {
            m::ROLE_SUPER_ADMIN => self.role_super_admin,
            m::ROLE_OWNER => self.role_owner,
            m::ROLE_BRANCH_MANAGER => self.role_branch_manager,
            m::ROLE_ADMINISTRATOR => self.role_administrator,
            m::ROLE_CASHIER => self.role_cashier,
            m::ROLE_KITCHEN => self.role_kitchen,
            m::ROLE_SERVICE => self.role_service,
            _ => return None,
        })
    }

    /// A print station's name, by target key; the key itself
    /// for an unknown one.
    pub fn print_target_label<'a>(&self, target: &'a str) -> &'a str {
        match target {
            "kitchen" => self.print_target_kitchen,
            "counter" => self.print_target_counter,
            other => other,
        }
    }

    /// An unfinished print job's state in words; an unknown code
    /// reads as itself.
    pub fn print_status_label<'a>(&self, status: &'a str) -> &'a str {
        match status {
            "pending" => self.print_status_waiting,
            "claimed" => self.print_status_sending,
            other => other,
        }
    }

    /// A table's name with the "Table" word (BUG-6): the
    /// label as it is when it already starts with the word
    /// ("Table-2", 「テーブル3」), else "Table {label}".
    #[must_use]
    /// The staff sentence for a payment alert reason
    /// (phase 5, MONEY-9).
    pub fn pay_alert_text(&self, reason: &str) -> &'static str {
        match reason {
            "amount_mismatch" => self.pay_alert_amount_mismatch,
            "capture_after_cancel" => self.pay_alert_capture_after_cancel,
            "capture_on_failed_payment" => self.pay_alert_capture_on_failed,
            "capture_on_closed_bill" => self.pay_alert_capture_on_closed_bill,
            "capture_on_closed_day" => self.pay_alert_capture_on_closed_day,
            "refund_failed" => self.pay_alert_refund_failed,
            _ => self.pay_alert_other,
        }
    }

    /// Shop data in the reader's language: the English name for
    /// an English reader when one is registered, the registered
    /// (Japanese) name otherwise.
    #[must_use]
    pub fn own_name<'a>(&self, name: &'a str, name_en: Option<&'a str>) -> &'a str {
        match name_en.map(str::trim) {
            Some(name_en) if !self.ja && !name_en.is_empty() => name_en,
            _ => name,
        }
    }

    pub fn table_name(&self, label: &str) -> String {
        if label_has_table_word(label) {
            label.to_string()
        } else {
            self.fill1(self.msg_table, label)
        }
    }

    /// A failed print job's error in plain words, by error
    /// class (BUG-4); empty for no error. The raw text stays
    /// available behind a disclosure.
    #[must_use]
    pub fn print_error_text(&self, raw: &str) -> &'static str {
        match print_error_class(raw) {
            "" => "",
            "unreachable" => self.print_err_unreachable,
            "address" => self.print_err_address,
            "paper" => self.print_err_paper,
            "retired" => self.print_err_retired,
            _ => self.print_err_other,
        }
    }

    /// A print job kind's name, by kind key; the key itself
    /// for an unknown one.
    pub fn print_kind_label<'a>(&self, kind: &'a str) -> &'a str {
        match kind {
            "kitchen" => self.print_kind_kitchen,
            "receipt" => self.print_kind_receipt,
            "reprint" => self.print_kind_reprint,
            "refund" => self.print_kind_refund,
            "drawer" => self.print_kind_drawer,
            "report" => self.print_kind_report,
            "test" => self.print_kind_test,
            "bill" => self.print_kind_bill,
            "table_qr" => self.print_kind_table_qr,
            "staff_call" => self.print_kind_staff_call,
            other => other,
        }
    }

    /// The permission refusal for one permission key.
    pub fn no_permission(&self, key: &str) -> String {
        self.fill1(self.msg_no_permission, self.permission_label(key))
    }

    pub fn fill1(&self, template: &str, a: impl std::fmt::Display) -> String {
        template.replacen("{}", &a.to_string(), 1)
    }

    /// Fills the numbered slots `{1}` and `{2}` of a
    /// catalogue string. Numbered slots let the Japanese
    /// string put the values in its own order (UX-X1).
    pub fn fill2(
        &self,
        template: &str,
        a: impl std::fmt::Display,
        b: impl std::fmt::Display,
    ) -> String {
        template
            .replace("{1}", &a.to_string())
            .replace("{2}", &b.to_string())
    }

    /// [`Self::fill2`] as pieces for a template that keeps each
    /// figure whole: `(true, text)` is a filled slot, `(false,
    /// text)` the words around it, in the pattern's own order
    /// (the languages may order the slots differently).
    pub fn figure_parts2(
        &self,
        template: &str,
        a: impl std::fmt::Display,
        b: impl std::fmt::Display,
    ) -> Vec<(bool, String)> {
        let slots = [("{1}", a.to_string()), ("{2}", b.to_string())];
        let mut parts = Vec::new();
        let mut rest = template;
        loop {
            let next = slots
                .iter()
                .filter_map(|(slot, value)| rest.find(slot).map(|at| (at, *slot, value)))
                .min_by_key(|(at, _, _)| *at);
            let Some((at, slot, value)) = next else {
                break;
            };
            if at > 0 {
                parts.push((false, rest[..at].to_string()));
            }
            parts.push((true, value.clone()));
            rest = &rest[at + slot.len()..];
        }
        if !rest.is_empty() {
            parts.push((false, rest.to_string()));
        }
        parts
    }

    /// Fills the numbered slots `{1}`, `{2}` and `{3}` (UX-X1).
    pub fn fill3(
        &self,
        template: &str,
        a: impl std::fmt::Display,
        b: impl std::fmt::Display,
        c: impl std::fmt::Display,
    ) -> String {
        template
            .replace("{1}", &a.to_string())
            .replace("{2}", &b.to_string())
            .replace("{3}", &c.to_string())
    }

    /// The staff label for a payment method code (DV-16):
    /// never the raw code on screen.
    pub fn method_word(&self, method: &str) -> &'static str {
        match method {
            "cash" => self.pay_method_cash,
            "card_external" => self.pay_method_card,
            "square" => self.pay_method_square,
            "komoju" => self.dash_method_komoju,
            _ => "-",
        }
    }

    /// The staff word for a payment status code: never the
    /// raw code on screen.
    pub fn pay_status_word(&self, status: &str) -> &'static str {
        match status {
            "pending" => self.pay_status_pending,
            "captured" => self.pay_status_captured,
            "failed" => self.pay_status_failed,
            "cancelled" => self.pay_status_cancelled,
            _ => "-",
        }
    }

    /// The one staff word for an order status (DV-7, spec
    /// §6.2): the board, the dashboard and the KDS all read
    /// it from here.
    pub fn status_word(&self, status: &str) -> &'static str {
        match status {
            "placed" => self.dash_status_pending,
            "cooking" => self.dash_status_preparing,
            "ready" => self.dash_status_ready,
            "served" => self.dash_status_served,
            "picked_up" => self.dash_status_picked_up,
            "cancelled" => self.dash_status_cancelled,
            "voided" => self.dash_status_voided,
            "awaiting_payment" => self.dash_status_awaiting,
            _ => "—",
        }
    }
}

/// The colour class of a staff status chip (UX-K8, README
/// §1.4): one class per status, `status-{status}`, so the
/// board, the dashboard, the KDS and the service view colour
/// a status the same way. Unknown statuses get no class.
pub fn status_class(status: &str) -> &'static str {
    match status {
        "placed" => "status-placed",
        "cooking" => "status-cooking",
        "ready" => "status-ready",
        "served" => "status-served",
        "picked_up" => "status-picked_up",
        "cancelled" => "status-cancelled",
        "voided" => "status-voided",
        "awaiting_payment" => "status-awaiting_payment",
        _ => "",
    }
}

pub fn format_today(locale: Locale) -> String {
    format_date(locale, jst_today())
}

/// One date in the locale's long form — the same rendering
/// as `format_today`, for a date other than today (the
/// dashboard's business-date heading, W4).
pub fn format_date(locale: Locale, date: NaiveDate) -> String {
    match locale {
        Locale::En => date.format("%A, %B %-d, %Y").to_string(),
        Locale::Ja => {
            let weekday = match date.weekday() {
                chrono::Weekday::Mon => "月",
                chrono::Weekday::Tue => "火",
                chrono::Weekday::Wed => "水",
                chrono::Weekday::Thu => "木",
                chrono::Weekday::Fri => "金",
                chrono::Weekday::Sat => "土",
                chrono::Weekday::Sun => "日",
            };
            format!(
                "{}年{}月{}日（{}）",
                date.format("%Y"),
                date.format("%-m"),
                date.format("%-d"),
                weekday
            )
        }
    }
}

/// Whether a table label already carries the table word
/// (BUG-6), in English (any case) or Japanese.
#[must_use]
pub fn label_has_table_word(label: &str) -> bool {
    let t = label.trim_start();
    t.get(..5)
        .is_some_and(|head| head.eq_ignore_ascii_case("table"))
        || t.starts_with("テーブル")
}

/// The class of a stored print error (BUG-4): "unreachable",
/// "address", "paper", "retired", "other", or "" for none.
#[must_use]
pub fn print_error_class(raw: &str) -> &'static str {
    let e = raw.trim().to_ascii_lowercase();
    if e.is_empty() {
        ""
    } else if e.contains("lookup")
        || e.contains("not known")
        || e.contains("no route")
        || e.contains("invalid address")
    {
        "address"
    } else if e.contains("paper") || e.contains("cover") {
        "paper"
    } else if e.contains("retired") || e.contains("cancelled") || e.contains("dismissed") {
        "retired"
    } else if e.contains("refused")
        || e.contains("timed out")
        || e.contains("timeout")
        || e.contains("no answer")
        || e.contains("offline")
        || e.contains("reset")
        || e.contains("unreachable")
        || e.contains("write failed")
        || e.contains("connect failed")
    {
        "unreachable"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn figure_parts_follow_the_pattern_order() {
        let text = super::texts(super::Locale::En);
        assert_eq!(
            text.figure_parts2("{1} (tax included: {2})", "￥1,100", "￥100"),
            vec![
                (true, "￥1,100".to_string()),
                (false, " (tax included: ".to_string()),
                (true, "￥100".to_string()),
                (false, ")".to_string()),
            ]
        );
        assert_eq!(
            text.figure_parts2("x {2} y {1}", 1, 2),
            vec![
                (false, "x ".to_string()),
                (true, "2".to_string()),
                (false, " y ".to_string()),
                (true, "1".to_string()),
            ]
        );
    }

    use super::*;

    #[test]
    fn parse_known_values() {
        assert_eq!(Locale::parse(Some("ja")), Locale::Ja);
        assert_eq!(Locale::parse(Some("en")), Locale::En);
    }

    #[test]
    fn parse_unknown_values_fall_back_to_english() {
        assert_eq!(Locale::parse(None), Locale::En);
        assert_eq!(Locale::parse(Some("")), Locale::En);
        assert_eq!(Locale::parse(Some("fr")), Locale::En);
        assert_eq!(Locale::parse(Some("JA")), Locale::En);
        assert_eq!(Locale::parse(Some("japanese")), Locale::En);
    }

    #[test]
    fn pick_prefers_japanese_when_present() {
        assert_eq!(pick("Orders", "注文", Locale::Ja), "注文");
        assert_eq!(pick("Orders", "注文", Locale::En), "Orders");
    }

    #[test]
    fn pick_falls_back_when_japanese_entry_is_missing() {
        assert_eq!(pick("Orders", "", Locale::Ja), "Orders");
    }

    #[test]
    fn catalogue_resolves_both_locales() {
        let en = texts(Locale::En);
        assert!(!en.ja);
        assert_eq!(en.locale, "en");
        assert_eq!(en.nav_dashboard, "Dashboard");
        assert_eq!(en.nav_day_closing, "Day Closing");
        let ja = texts(Locale::Ja);
        assert!(ja.ja);
        assert_eq!(ja.locale, "ja");
        assert_eq!(ja.nav_dashboard, "ダッシュボード");
        assert_eq!(ja.nav_counter_entry, "注文入力");
        assert_eq!(ja.nav_day_closing, "点検・精算");
        assert_eq!(ja.home, "ホーム");
        assert_eq!(ja.login_title, "ログイン");
    }

    #[test]
    fn japanese_catalogue_has_no_empty_entries() {
        let ja = texts(Locale::Ja);
        let entries = [
            ja.shell_skip_link,
            ja.shell_brand_suffix,
            ja.shell_close_menu,
            ja.shell_open_menu,
            ja.shell_nav_search_placeholder,
            ja.shell_nav_search_label,
            ja.shell_nav_label,
            ja.shell_nav_no_match,
            ja.nav_dashboard,
            ja.nav_audit_log,
            ja.error_unreadable_heading,
            ja.error_unreadable_message,
            ja.bill_open_balance,
            ja.bill_open_balance_sub,
            ja.bill_unsettled,
            ja.bill_unsettled_sub,
            ja.bill_settled_today,
            ja.bill_settled_sub,
            ja.bill_settled_sub_one,
            ja.billing_waiting,
            ja.items_stat_active,
            ja.billing_no_change,
            ja.billing_change,
            ja.table_seats_label,
            ja.table_seats_hint,
            ja.table_seats_count,
            ja.table_seats_one,
            ja.table_seats_error,
            ja.table_save,
            ja.comp_cancel_refused_heading,
            ja.comp_cancel_refused,
            ja.comp_heading,
            ja.comp_note,
            ja.comp_order_label,
            ja.comp_reason_label,
            ja.comp_button,
            ja.comp_confirm,
            ja.comp_done,
            ja.comp_refused_no_reason,
            ja.comp_refused_status,
            ja.comp_refused_payment,
            ja.comp_refused_closed,
            ja.comp_refused_moved,
            ja.bill_unlock_has_payment,
            ja.comp_refused_permission,
            ja.pay_amount_label,
            ja.pay_amount_hint,
            ja.pay_method_label,
            ja.pay_method_cash,
            ja.pay_method_card,
            ja.pay_tendered_label,
            ja.pay_record_button,
            ja.pay_amount_invalid,
            ja.pay_part_recorded,
            ja.pos_pay_heading,
            ja.pos_pay_at_pickup,
            ja.pos_pay_now,
            ja.pos_pay_place_button,
            ja.pos_pay_tendered_missing,
            ja.pos_pay_short,
            ja.pos_pay_mismatch,
            ja.pos_pay_day_closed,
            ja.pos_pay_total_changed,
            ja.pos_pay_tendered_unreadable,
            ja.pos_quote_after,
            ja.pos_session_frozen,
            ja.pos_lines_at_rate,
            ja.pos_line_percent_off,
            ja.pos_add_full,
            ja.pos_add_partly,
            ja.branch_switch_refused_heading,
            ja.branch_switch_refused_body,
            ja.staff_extra_branches_label,
            ja.staff_extra_branches_hint,
            ja.branch_code_label,
            ja.branch_code_hint,
            ja.branch_code_link_label,
            ja.branch_code_required,
            ja.branch_code_invalid,
            ja.branch_code_taken,
            ja.closing_intro,
            ja.closing_open_heading,
            ja.closing_open_bills_note,
            ja.closing_open_col_table,
            ja.closing_open_col_opened,
            ja.closing_open_col_total,
            ja.closing_open_col_balance,
            ja.closing_open_empty_sessions,
            ja.closing_open_drafts,
            ja.closing_open_bills_check,
            ja.closing_open_bills_unconfirmed,
            ja.counter_hold_empty,
            ja.drafts_delete,
            ja.drafts_delete_confirm,
            ja.drafts_deleted,
            ja.closing_close_confirm,
            ja.closing_day_label,
            ja.closing_day_closed_label,
            ja.closing_day_past_label,
            ja.closing_after_midnight,
            ja.confirm_delete_option_group,
            ja.confirm_void_bill,
            ja.confirm_delete_notice,
            ja.confirm_delete_page,
            ja.pay_pad_exact,
            ja.pay_pad_clear,
            ja.print_dismiss,
            ja.print_dismiss_reason,
            ja.print_dismiss_reason_required,
            ja.home_no_areas,
            ja.billing_tile_paying_at_register,
            ja.qr_title,
            ja.qr_print,
            ja.qr_back,
            ja.qr_one_time_note,
            ja.shop_day_start_warning,
            ja.report_bill_discounts_label,
            ja.report_net_after_bill_discounts,
            ja.staff_lang_label,
            ja.staff_lang_help,
            ja.board_all_statuses,
            ja.board_all_kinds,
            ja.board_prep,
            ja.board_staff_entry,
            ja.confirm_delete_value,
            ja.confirm_cancel_order,
            ja.confirm_detach_group,
            ja.confirm_table_deactivate,
            ja.pay_pad_label,
            ja.ce_title,
            ja.ce_custom_item,
            ja.ce_custom_name,
            ja.ce_custom_price,
            ja.ce_custom_quantity,
            ja.ce_custom_add,
            ja.pos_delete_slip,
            ja.pos_hold,
            ja.pos_place_order,
            ja.pos_customer_step,
            ja.pos_choose_table,
            ja.pos_mode_label,
            ja.pos_tax_new_lines,
            ja.pos_eat_in,
            ja.pos_aria_current_order,
            ja.pos_aria_line_tax,
            ja.pos_aria_discount_kind,
            ja.pos_aria_discount_value,
            ja.pos_aria_select_line,
            ja.report_voids_label,
            ja.dash_status_voided,
            ja.billing_state_bill_started,
            ja.report_voids_count_label,
            ja.report_voids_note,
            ja.pos_paid_notice,
            ja.order_paid_badge,
            ja.board_tab_all,
            ja.board_tab_inflight,
            ja.board_tab_print,
            ja.board_tab_empty,
            ja.board_card_order_id,
            ja.board_card_print_failed,
            ja.all_day_label,
            ja.svc_tables,
            ja.svc_card_serve,
            ja.svc_ready_to_serve,
            ja.svc_card_call,
            ja.pos_undo_removed_one,
            ja.pos_undo_removed_many,
            ja.pos_undo_button,
            ja.pos_undo_too_late,
            ja.pos_scan_not_found,
            ja.pos_scan_sold_out,
            ja.item_form_advanced,
            ja.item_form_advanced_hint,
            ja.item_form_codes_printing,
            ja.item_preview_title,
            ja.item_preview_note,
            ja.item_preview_ja,
            ja.item_preview_en,
            ja.setup_title,
            ja.setup_tile_desc,
            ja.setup_progress,
            ja.setup_step_shop,
            ja.setup_step_invoice,
            ja.setup_step_day_start,
            ja.setup_step_printers,
            ja.setup_step_menu,
            ja.setup_step_tables,
            ja.setup_step_staff,
            ja.setup_state_done,
            ja.setup_state_na,
            ja.setup_state_open,
            ja.setup_mark_na,
            ja.setup_unmark_na,
            ja.setup_open_page,
            ja.setup_all_done,
            ja.audit_s_phones_reset,
            ja.audit_s_phone_remove,
            ja.blocked_kind_action,
            ja.blocked_kind_order,
            ja.blocked_kind_add,
            ja.blocked_kind_join,
            ja.board_blocked_heading,
            ja.msg_phones_reset,
            ja.msg_phone_removed,
            ja.confirm_phones_reset_detail,
            ja.confirm_phones_reset,
            ja.confirm_phone_remove_detail,
            ja.confirm_phone_remove,
            ja.shop_invoice_heading,
            ja.shop_invoice_help,
            ja.ui_invoice_issuer_name,
            ja.shop_invoice_issuer_help,
            ja.shop_invoice_number_warning,
            ja.msg_invoice_issuer_name,
            ja.shop_takeout_heading,
            ja.shop_takeout_label,
            ja.shop_takeout_help,
            ja.shop_takeout_legal_note,
            ja.audit_s_takeout_on,
            ja.audit_s_takeout_off,
            ja.blocked_count,
            ja.phones_reset,
            ja.phones_remove,
            ja.phones_state_reset,
            ja.phones_state_removed,
            ja.phones_joined,
            ja.phones_help,
            ja.phones_heading,
            ja.who_staff_entry,
            ja.who_phone,
            ja.tile_blocked,
            ja.tile_new_phone,
            ja.tile_phones_one,
            ja.tile_phones,
            ja.msg_close_part_paid,
            ja.msg_bill_date_closed,
            ja.audit_forbidden_title,
            ja.pay_alert_resolve,
            ja.refund_kind_void,
            ja.refund_square_failed_tag,
            ja.refund_square_confirming,
            ja.dash_alert_payments,
            ja.pay_alert_other,
            ja.pay_alert_refund_failed,
            ja.pay_alert_capture_on_closed_day,
            ja.pay_alert_capture_on_closed_bill,
            ja.pay_alert_capture_on_failed,
            ja.pay_alert_capture_after_cancel,
            ja.pay_alert_amount_mismatch,
            ja.pay_alerts_title,
            ja.ui_square_sales_not_drawer,
            ja.msg_close_square_refund_sending,
            ja.msg_close_square_pending,
            ja.msg_void_square_outstanding,
            ja.msg_square_refund_confirming,
            ja.hp_bad_item,
            ja.hp_bad_hero,
            ja.hp_hero_photo,
            ja.hp_hero_photo_auto,
            ja.hp_hero_photo_open,
            ja.hp_hero_photo_help,
            ja.hp_hero_photo_current,
            ja.hp_sections_title,
            ja.hp_sections_help,
            ja.hp_sections_empty,
            ja.hp_sections_story,
            ja.hp_sections_story_help,
            ja.hp_sections_order_help,
            ja.hp_sections_add_title,
            ja.hp_sections_category_open,
            ja.hp_sections_category_none,
            ja.hp_sections_no_choices,
            ja.hp_sections_add,
            ja.hp_sections_remove_confirm,
            ja.hp_sections_remove_detail,
            ja.hp_sections_bad_category,
            ja.hp_sections_taken,
            ja.hp_sections_bad_order,
            ja.shop_map_heading,
            ja.shop_map_help,
            ja.shop_map_image,
            ja.shop_map_current,
            ja.shop_map_link,
            ja.shop_map_link_help,
            ja.shop_map_link_placeholder,
            ja.shop_map_link_bad,
            ja.shop_map_save,
            ja.shop_map_too_large,
            ja.shop_map_unsupported,
            ja.shop_map_store_failed,
            ja.shop_map_remove,
            ja.hp_too_long,
            ja.hp_link,
            ja.hp_en,
            ja.hp_ja,
            ja.hp_story_photo_none,
            ja.hp_story_photo_open,
            ja.hp_story_photo,
            ja.hp_story_body,
            ja.hp_story_title,
            ja.hp_marquee_help,
            ja.hp_marquee,
            ja.hp_hero_help,
            ja.hp_hero,
            ja.hp_tagline_help,
            ja.hp_tagline,
            ja.hp_section_story,
            ja.hp_section_top,
            ja.hp_no_profile,
            ja.hp_back_to_shop,
            ja.hp_view,
            ja.hp_intro,
            ja.hp_title,
            ja.board_filters_toggle,
            ja.print_show_jobs,
            ja.print_err_details,
            ja.print_err_other,
            ja.print_err_retired,
            ja.print_err_paper,
            ja.print_err_address,
            ja.print_err_unreachable,
            ja.bill_more_returns,
            ja.page_help,
            ja.setup_page_help,
            ja.setup_no_fix,
            ja.audit_s_setup_na,
            ja.audit_s_setup_applicable,
            ja.conn_reconnecting,
            ja.conn_checking,
            ja.closing_steps_label,
            ja.closing_step_bills,
            ja.closing_step_bills_none,
            ja.closing_step_bills_count,
            ja.closing_step_check,
            ja.closing_step_count,
            ja.closing_step_close,
            ja.closing_step_done,
            ja.closing_step_todo,
            ja.closing_step_optional,
            ja.closing_no_count_summary,
            ja.closing_no_count_reason,
            ja.closing_no_count_help,
            ja.closing_count_or_reason,
            ja.closing_carry_needs_count,
            ja.closing_uncounted_note,
            ja.audit_s_close_uncounted,
            ja.board_card_reprint,
            ja.board_card_prep,
            ja.board_card_details,
            ja.board_card_more_lines,
            ja.board_card_print,
            ja.board_card_print_ok,
            ja.board_card_items,
            ja.board_tabs_label,
            ja.items_heading,
            ja.items_new_item,
            ja.items_intro,
            ja.items_combobox_placeholder,
            ja.items_combobox_open_label,
            ja.items_search_placeholder,
            ja.items_filter_name_label,
            ja.items_filter_button,
            ja.items_photos_button,
            ja.items_col_photo,
            ja.items_col_name,
            ja.items_col_category,
            ja.items_col_tax,
            ja.tax_class_label,
            ja.tax_class_standard,
            ja.tax_class_reduced,
            ja.tax_class_standard_short,
            ja.tax_class_reduced_short,
            ja.pos_tax_context_default,
            ja.items_col_printer,
            ja.items_col_status,
            ja.items_col_stock,
            ja.items_col_adjust_stock,
            ja.items_empty,
            ja.items_pager_prev,
            ja.items_pager_next,
            ja.items_page_text,
            ja.items_status_active,
            ja.items_status_inactive,
            ja.items_mark_sold_out,
            ja.items_back_on_sale,
            ja.items_stock_add,
            ja.items_stock_set,
            ja.items_stock_subtract,
            ja.items_stock_waste,
            ja.items_stock_stop_tracking,
            ja.items_stock_action_label,
            ja.items_stock_quantity_label,
            ja.register_qty_decrease_label,
            ja.register_qty_increase_label,
            ja.items_stock_reason_label,
            ja.items_stock_reason_placeholder,
            ja.items_stock_adjust_button,
            ja.items_filter_all_categories,
            ja.items_filter_all_stock,
            ja.items_filter_low_stock,
            ja.items_filter_out_of_stock,
            ja.items_filter_tracked,
            ja.items_filter_untracked,
            ja.items_stat_sold_out,
            ja.items_stat_categories,
            ja.items_stat_option_groups,
            ja.audit_export_csv,
            ja.receipt_link,
            ja.receipt_title,
            ja.receipt_print,
            ja.receipt_80mm,
            ja.receipt_a4,
            ja.receipt_back,
            ja.board_active,
            ja.dash_kitchen_queue,
            ja.dash_active_staff,
            ja.nav_orders,
            ja.nav_kitchen,
            ja.nav_service,
            ja.kds_title,
            ja.svc_title,
            ja.nav_billing,
            ja.nav_counter_entry,
            ja.nav_tables,
            ja.nav_register_cash,
            ja.nav_day_closing,
            ja.nav_reports,
            ja.nav_categories,
            ja.nav_items,
            ja.nav_options,
            ja.nav_shop_profile,
            ja.nav_notices,
            ja.nav_pages,
            ja.nav_staff_accounts,
            ja.nav_active_sessions,
            ja.nav_printers,
            ja.side_branch_label,
            ja.side_lang_label,
            ja.side_change_password,
            ja.side_log_out,
            ja.side_view_storefront,
            ja.home,
            ja.home_label,
            ja.tile_order_tables_label,
            ja.tile_order_tables_desc,
            ja.tile_order_counter_label,
            ja.tile_order_counter_desc,
            ja.tile_orders_label,
            ja.tile_orders_desc,
            ja.tile_held_label,
            ja.tile_held_desc,
            ja.tile_tables_label,
            ja.tile_tables_desc,
            ja.tile_billing_label,
            ja.tile_billing_desc,
            ja.tile_cash_label,
            ja.tile_cash_desc,
            ja.tile_closing_label,
            ja.tile_closing_desc,
            ja.tile_reports_label,
            ja.tile_reports_desc,
            ja.tile_products_label,
            ja.tile_products_desc,
            ja.tile_categories_label,
            ja.tile_categories_desc,
            ja.tile_staff_label,
            ja.tile_staff_desc,
            ja.tile_printers_label,
            ja.tile_printers_desc,
            ja.tile_shop_label,
            ja.tile_shop_desc,
            ja.login_title,
            ja.login_email,
            ja.login_password,
            ja.login_required,
            ja.confirm_go_back,
            ja.msg_counter_printer_not_set_up,
            ja.msg_station_printer_not_set_up,
            ja.audit_s_regen_all,
            ja.audit_s_print_qr,
            ja.audit_s_regen_all_refused,
            ja.qr_all_title,
            ja.qr_all_warning,
            ja.qr_all_counts,
            ja.qr_all_confirm,
            ja.qr_all_button,
            ja.qr_all_mismatch,
            ja.qr_all_not_permitted,
            ja.qr_all_sheet_head,
            ja.qr_all_stale,
            ja.perm_qr_reset,
            ja.perm_qr_reset_help,
            ja.audit_s_item_tags,
            ja.audit_tags_added,
            ja.audit_tags_removed,
            ja.audit_tags_checked,
            ja.audit_tags_unchecked,
            ja.csv_tags_unknown,
            ja.csv_tags_need_check,
            ja.tag_egg,
            ja.tag_milk,
            ja.tag_wheat,
            ja.tag_buckwheat,
            ja.tag_peanut,
            ja.tag_shrimp,
            ja.tag_crab,
            ja.tag_walnut,
            ja.tag_vegetarian,
            ja.tag_spicy,
            ja.item_tags_heading,
            ja.item_tags_allergens,
            ja.item_tags_dietary,
            ja.item_tags_checked,
            ja.item_tags_help,
            ja.item_tags_need_check,
            ja.kds_allergens,
            ja.call_reason_water,
            ja.call_reason_cutlery,
            ja.call_reason_question,
            ja.call_reason_other,
            ja.call_reason_none,
            ja.ui_call_reason,
            ja.split_evenly,
            ja.split_people,
            ja.split_fewer,
            ja.split_more,
            ja.split_part,
            ja.split_part_paid,
            ja.split_cancel,
            ja.split_hint,
            ja.print_target_kitchen,
            ja.print_target_counter,
            ja.print_kind_kitchen,
            ja.print_kind_receipt,
            ja.print_kind_reprint,
            ja.print_kind_refund,
            ja.print_kind_drawer,
            ja.print_kind_report,
            ja.print_kind_test,
            ja.print_kind_bill,
            ja.print_kind_table_qr,
            ja.print_kind_staff_call,
            ja.perm_order_update,
            ja.perm_billing,
            ja.perm_orders,
            ja.perm_kitchen,
            ja.perm_service,
            ja.perm_menu,
            ja.perm_tables,
            ja.perm_content,
            ja.perm_reports,
            ja.perm_register_admin,
            ja.perm_settings,
            ja.role_super_admin,
            ja.role_owner,
            ja.role_branch_manager,
            ja.role_administrator,
            ja.role_cashier,
            ja.role_kitchen,
            ja.role_service,
            ja.role_custom,
            ja.msg_no_permission,
            ja.msg_orders_board_forbidden,
            ja.register_orders_summary,
            ja.report_uncategorised,
            ja.msg_kitchen_forbidden,
            ja.msg_service_forbidden,
            ja.report_card_sales,
            ja.report_info_about,
            ja.report_note_gross,
            ja.report_note_refunds,
            ja.report_note_voids,
            ja.report_note_net,
            ja.report_note_average,
            ja.report_note_ledgers,
            ja.report_note_methods,
            ja.report_note_tax,
            ja.report_note_orders,
            ja.report_note_closing,
            ja.report_close_matches,
            ja.report_close_changed,
            ja.report_close_changed_note,
            ja.report_close_col_figure,
            ja.report_close_col_certified,
            ja.report_close_col_live,
            ja.report_close_audit_link,
            ja.audit_system,
            ja.audit_with_detail,
            ja.audit_quote,
            ja.audit_list_sep,
            ja.audit_t_item,
            ja.audit_t_item_id,
            ja.audit_t_category,
            ja.audit_t_category_id,
            ja.audit_t_table,
            ja.audit_t_table_id,
            ja.audit_t_bill,
            ja.audit_t_bill_id,
            ja.audit_t_staff,
            ja.audit_t_staff_id,
            ja.audit_t_branch,
            ja.audit_t_branch_id,
            ja.audit_t_group,
            ja.audit_t_group_id,
            ja.audit_t_notice,
            ja.audit_t_notice_id,
            ja.audit_t_page,
            ja.audit_t_page_id,
            ja.audit_t_held,
            ja.audit_t_held_id,
            ja.audit_t_order,
            ja.audit_t_print_job,
            ja.audit_t_call,
            ja.audit_t_call_table,
            ja.audit_pay_cash_detail,
            ja.audit_figures,
            ja.audit_percent_yen,
            ja.audit_stock_set,
            ja.audit_stock_added,
            ja.audit_stock_removed,
            ja.audit_stock_wasted,
            ja.audit_custom_item,
            ja.audit_tax_eat_in,
            ja.audit_tax_takeout,
            ja.audit_station_kitchen,
            ja.audit_station_counter,
            ja.audit_staff_profile,
            ja.audit_staff_permissions,
            ja.audit_staff_role,
            ja.audit_staff_branches,
            ja.audit_staff_language,
            ja.audit_staff_password,
            ja.audit_staff_activated,
            ja.audit_staff_deactivated,
            ja.audit_s_pay_cash,
            ja.audit_s_pay_card,
            ja.audit_s_bill_discount,
            ja.audit_s_bill_discount_cleared,
            ja.audit_s_line_discount,
            ja.audit_s_line_discount_cleared,
            ja.audit_s_billing_start,
            ja.audit_s_billing_unlock,
            ja.audit_s_billing_zero_close,
            ja.audit_s_added,
            ja.audit_s_updated,
            ja.audit_s_deleted,
            ja.audit_s_activated,
            ja.audit_s_deactivated,
            ja.audit_s_switch_refused,
            ja.audit_s_call_expire,
            ja.audit_s_custom_item,
            ja.audit_s_draft_delete,
            ja.audit_s_hold,
            ja.audit_s_place_takeout,
            ja.audit_s_place_takeout_paid,
            ja.audit_s_place_dine_in,
            ja.audit_s_place,
            ja.audit_s_day_rollover,
            ja.audit_s_csv_import_items,
            ja.audit_s_csv_import_categories,
            ja.audit_s_bulk_activate,
            ja.audit_s_bulk_deactivate,
            ja.audit_s_bulk_price,
            ja.audit_s_quick_register,
            ja.audit_s_image,
            ja.audit_s_image_remove,
            ja.audit_s_option_attach,
            ja.audit_s_option_detach,
            ja.audit_s_option_reorder,
            ja.audit_s_option_required,
            ja.audit_s_option_optional,
            ja.audit_s_sold_out,
            ja.audit_s_back_on_sale,
            ja.audit_s_stock_adjust,
            ja.audit_s_value_create,
            ja.audit_s_value_delete,
            ja.audit_s_order_advance,
            ja.audit_s_order_cancel,
            ja.cancel_dish,
            ja.cancel_dish_label,
            ja.confirm_cancel_dish,
            ja.confirm_cancel_dish_detail,
            ja.confirm_cancel_dish_action,
            ja.cancel_how_many,
            ja.cancel_reason_optional,
            ja.audit_s_order_line_cancel,
            ja.msg_order_changed_choose_again,
            ja.audit_s_order_comp,
            ja.audit_s_order_urgent,
            ja.audit_s_order_normal,
            ja.audit_s_tax_kind,
            ja.audit_s_print_dismiss,
            ja.audit_s_printers_save,
            ja.audit_s_print_reprint,
            ja.audit_s_print_test,
            ja.audit_s_refund_return,
            ja.audit_s_refund_void,
            ja.audit_s_cash_in,
            ja.audit_s_cash_out,
            ja.audit_s_register_check,
            ja.audit_s_register_close,
            ja.audit_s_drawer_open,
            ja.audit_s_float_set,
            ja.audit_s_report_print,
            ja.audit_s_shop_profile,
            ja.audit_s_staff_update,
            ja.audit_s_password_reset,
            ja.audit_s_call_resolve,
            ja.audit_s_staff_create,
            ja.audit_s_login,
            ja.audit_s_logout,
            ja.audit_s_login_failed,
            ja.audit_s_password_change,
            ja.audit_s_session_revoke,
            ja.audit_s_table_rename,
            ja.audit_s_token_regenerate,
            ja.js_no_matching_items,
            ja.js_filter_options,
            ja.ui_audit_intro,
            ja.msg_order_captured_no_cancel,
            ja.msg_discount_after_payment,
            ja.msg_day_closed_no_payment,
            ja.msg_bill_balance_changed,
            ja.msg_discount_not_saved,
            ja.msg_choose_discount_kind,
            ja.pay_tendered_invalid,
            ja.msg_return_quantity_unreadable,
            ja.msg_return_recorded,
            ja.confirm_return,
            ja.confirm_return_detail,
            ja.confirm_return_action,
            ja.ui_rate_items,
            ja.pay_status_pending,
            ja.pay_status_captured,
            ja.pay_status_failed,
            ja.pay_status_cancelled,
            ja.msg_edit_staff,
            ja.msg_custom_individual_permissions,
            ja.msg_staff_accounts_are_not_permitted,
            ja.msg_active,
            ja.msg_inactive,
            ja.msg_never,
            ja.msg_register_staff,
            ja.msg_staff,
            ja.msg_that_session_no_longer_exists,
            ja.msg_you_cannot_revoke_your_own,
            ja.msg_that_session_is_not_a,
            ja.msg_session_revoked,
            ja.msg_orders,
            ja.msg_billing,
            ja.msg_counter_entry,
            ja.msg_menu_items,
            ja.msg_categories,
            ja.msg_register,
            ja.msg_staff_accounts,
            ja.msg_branches,
            ja.msg_tables,
            ja.msg_content_pages,
            ja.msg_printing,
            ja.msg_anyone,
            ja.msg_all_actions,
            ja.msg_billing_is_not_permitted,
            ja.msg_paying_at_register_due_at,
            ja.msg_paying_at_register_chosen,
            ja.msg_only_captured_payments_can_be,
            ja.msg_fully_refunded,
            ja.msg_tendered,
            ja.msg_change,
            ja.msg_the_receipt_can_be_reprinted,
            ja.msg_no_receipt_was_printed_for,
            ja.msg_receipt_reprint_queued_at_the,
            ja.msg_bill_slip_queued,
            ja.msg_qr_print_queued,
            ja.msg_qr_link_not_held,
            ja.msg_formal_receipt_queued,
            ja.msg_formal_not_settled,
            ja.msg_cash_payment_recorded_change_to,
            ja.msg_payment_recorded,
            ja.msg_refunds_need_the_register_admin,
            ja.msg_discounts_need_the_counter_order,
            ja.msg_discount_saved,
            ja.msg_choose_the_payment_the_money,
            ja.msg_branches_are_not_permitted,
            ja.msg_edit_branch,
            ja.msg_new_branch,
            ja.msg_menu_management_is_not_permitted,
            ja.msg_edit_category,
            ja.msg_new_category,
            ja.msg_edit_notice,
            ja.msg_edit_page,
            ja.msg_published,
            ja.msg_hidden,
            ja.msg_draft,
            ja.msg_enter_the_business_day_changeover,
            ja.msg_shop_content_is_not_permitted,
            ja.msg_new_notice,
            ja.msg_new_page,
            ja.msg_counter_entry_is_not_permitted,
            ja.msg_that_item_is_not_available,
            ja.msg_choose_one_option_in_every,
            ja.msg_choose_at_least_options_in,
            ja.msg_choose_no_more_than_options,
            ja.msg_quantity_must_be_between_1,
            ja.msg_the_order_is_empty_add,
            ja.msg_that_table_is_not_in,
            ja.msg_that_table_no_longer_exists,
            ja.msg_table,
            ja.msg_takeout_order_placed_pickup_number,
            ja.msg_order_placed_it_is_on,
            ja.msg_open,
            ja.msg_bill_requested_frozen,
            ja.msg_discount,
            ja.msg_reduced_rate_8_applies,
            ja.msg_standard_rate_10,
            ja.msg_already_on_this_slip,
            ja.msg_enter_the_customer_s_name,
            ja.msg_enter_a_valid_phone_number,
            ja.msg_a_percent_discount_must_be,
            ja.msg_enter_a_discount_value_over,
            ja.msg_that_line_is_no_longer,
            ja.msg_enter_a_yen_discount_over,
            ja.msg_enter_a_percent_discount_between,
            ja.msg_unknown_discount_kind,
            ja.msg_unknown_tax_kind,
            ja.msg_enter_a_name_for_the,
            ja.msg_enter_a_price_between_1,
            ja.msg_choose_the_tax_class,
            ja.msg_kitchen,
            ja.msg_counter,
            ja.msg_none,
            ja.msg_popular,
            ja.msg_recommended,
            ja.msg_new_item,
            ja.msg_not_tracked,
            ja.msg_edit_item,
            ja.msg_choose_a_stock_action,
            ja.msg_quantity_must_be_a_whole,
            ja.msg_kitchen_display,
            ja.msg_applied_item_s_changed,
            ja.msg_activate_items,
            ja.msg_deactivate_items,
            ja.msg_adjust_prices_by,
            ja.msg_adjust_prices_by_yen,
            ja.msg_choose_a_csv_file,
            ja.msg_the_file_is_too_large,
            ja.msg_multi,
            ja.msg_single,
            ja.msg_edit_option_group,
            ja.msg_new_option_group,
            ja.msg_start_cooking,
            ja.msg_mark_served,
            ja.msg_mark_ready,
            ja.msg_mark_picked_up,
            ja.msg_advance,
            ja.msg_the_orders_board_is_not,
            ja.msg_all_tables,
            ja.msg_order_cannot_move_from_to,
            ja.msg_choose_how_the_customer_paid,
            ja.msg_enter_the_tendered_amount_for,
            ja.msg_tendered_is_short_of_the,
            ja.msg_tendered_not_an_amount,
            ja.msg_order_has_already_moved_from,
            ja.msg_order_just_moved,
            ja.msg_order_too_late_to_cancel,
            ja.msg_a_cancellation_needs_a_reason,
            ja.msg_order_in_status_cannot_be,
            ja.msg_order_is_on_a_frozen,
            ja.msg_order_is_on_a_closed,
            ja.msg_that_staff_call_is_not,
            ja.msg_unknown_priority,
            ja.msg_order_no_longer_exists,
            ja.msg_printer_setup_is_not_permitted,
            ja.msg_setup_page,
            ja.msg_config_file,
            ja.msg_tcp_the_app_pushes_jobs,
            ja.msg_cloudprnt_the_printer_polls_the,
            ja.msg_esc_pos_epson_tm_series,
            ja.msg_starprnt_star_mc_print_series,
            ja.msg_this_station_has_its_own,
            ja.msg_station_login_half_set_the,
            ja.msg_uses_the_shared_cloudprnt_login,
            ja.msg_set_for_this_station_hidden,
            ja.msg_not_set_for_this_station,
            ja.msg_set_on_this_page_hidden,
            ja.msg_set_in_the_server_environment,
            ja.msg_not_set_cloudprnt_stays_closed,
            ja.msg_kitchen_printer,
            ja.msg_counter_printer,
            ja.msg_register_administration_is_not_permitted,
            ja.msg_enter_the_amount_as_a,
            ja.msg_the_input_was_refused,
            ja.msg_not_set,
            ja.msg_float,
            ja.msg_carried_forward_from,
            ja.msg_cash_in,
            ja.msg_cash_out,
            ja.msg_float_saved,
            ja.msg_cash_in_recorded,
            ja.msg_cash_out_recorded,
            ja.msg_drawer_kick_queued,
            ja.msg_denomination_counts_must_be_whole,
            ja.msg_denomination_counts_cannot_be_negative,
            ja.msg_enter_the_counted_amount_by,
            ja.msg_the_business_date_is_invalid,
            ja.msg_close_z,
            ja.msg_check_x,
            ja.msg_check_recorded_expected_counted_difference,
            ja.msg_day_closed_expected_counted_difference,
            ja.msg_that_closing_record_is_not,
            ja.msg_report_print_queued,
            ja.msg_sales_reports_are_not_permitted,
            ja.msg_cash,
            ja.msg_card_external,
            ja.msg_online_payment,
            ja.msg_service,
            ja.msg_table_management_is_not_permitted,
            ja.msg_this_session_is_closed_its,
            ja.msg_enter_a_yen_amount_over,
            ja.msg_this_bill_changed_while_you,
            ja.msg_session_is_not_in_bill,
            ja.msg_session_is_already_closed,
            ja.msg_session_is_not_awaiting_payment,
            ja.msg_bill_already_started,
            ja.msg_nothing_to_bill,
            ja.msg_draft_age,
            ja.msg_unknown_counter_method,
            ja.msg_cash_needs_the_tendered_amount,
            ja.msg_branch_name,
            ja.msg_english_name,
            ja.msg_address,
            ja.msg_phone,
            ja.msg_display_order_must_be_a,
            ja.msg_the_last_active_branch_cannot,
            ja.msg_available_from,
            ja.msg_available_to,
            ja.msg_available_to_must_not_be,
            ja.msg_start_time,
            ja.msg_end_time,
            ja.msg_start_and_end_times_must,
            ja.msg_choose_a_colour_from_the,
            ja.msg_name,
            ja.msg_short_name,
            ja.msg_category_code,
            ja.msg_choose_an_existing_parent_category,
            ja.msg_a_category_cannot_be_its,
            ja.msg_subcategories_nest_one_level_only,
            ja.msg_this_category_has_subcategories_and,
            ja.msg_the_uncategorised_category_cannot_be,
            ja.msg_choose_an_existing_category,
            ja.msg_description,
            ja.msg_english_description,
            ja.msg_price_must_be_a_whole,
            ja.msg_choose_a_tax_class,
            ja.msg_choose_a_printer_target,
            ja.msg_choose_a_highlight,
            ja.msg_low_stock_threshold,
            ja.msg_initial_stock,
            ja.msg_product_code,
            ja.msg_barcode,
            ja.msg_cost_price,
            ja.msg_row,
            ja.msg_enter_at_least_one_item,
            ja.msg_shop_name,
            ja.msg_opening_hours,
            ja.msg_enter_the_registration_number_as,
            ja.msg_title,
            ja.msg_body,
            ja.msg_english_title,
            ja.msg_english_body,
            ja.msg_slug,
            ja.msg_slug_must_be_lowercase_letters,
            ja.msg_another_page_already_uses_this,
            ja.msg_choose_an_operation,
            ja.msg_choose_an_adjustment_mode,
            ja.msg_amount_must_be_a_whole,
            ja.msg_amount_must_not_be_zero,
            ja.msg_percent_must_be_between_99,
            ja.msg_amount_must_be_between_1,
            ja.msg_header_must_be_exactly,
            ja.msg_the_file_is_empty,
            ja.msg_unreadable_row,
            ja.msg_too_many_rows_at_most,
            ja.msg_item_id_appears_twice_in,
            ja.msg_item_id_does_not_exist,
            ja.msg_category_id_appears_twice_in,
            ja.msg_subcategories_nest_one_level_only_2,
            ja.err_required,
            ja.err_too_long,
            ja.err_bad_date,
            ja.err_bad_time,
            ja.err_count_or_blank,
            ja.err_whole_number,
            ja.stale_form,
            ja.stale_form_kept,
            ja.stale_blank,
            ja.stale_saved_now,
            ja.stale_box_on,
            ja.stale_box_off,
            ja.msg_image_file_required,
            ja.msg_image_too_many_pixels,
            ja.msg_no_title,
            ja.msg_password_failed,
            ja.staff_last_settings,
            ja.cat_sheet_twice,
            ja.cat_system_no_delete,
            ja.cat_sheet_changed,
            ja.cat_sheet_changed_to,
            ja.cat_sheet_gone,
            ja.cat_sheet_refused,
            ja.cat_delete_pending,
            ja.cat_delete_undo,
            ja.item_quick_refused,
            ja.bulk_prices_moved,
            ja.option_value_on_offer,
            ja.audit_s_value_update,
            ja.confirm_table_deactivate_visit,
            ja.confirm_table_delete,
            ja.confirm_table_delete_detail,
            ja.table_deleted,
            ja.table_delete_active,
            ja.table_qr_used,
            ja.table_qr_new,
            ja.table_delete_visit_open,
            ja.table_visit_changed,
            ja.table_qr_sent,
            ja.table_qr_not_sent,
            ja.table_qr_seated,
            ja.csv_not_text,
            ja.csv_bool,
            ja.csv_dates_order,
            ja.csv_times_differ,
            ja.csv_weekdays,
            ja.csv_item_id,
            ja.csv_category_ref,
            ja.csv_price,
            ja.csv_tax_class,
            ja.csv_printer_target,
            ja.csv_highlight,
            ja.csv_category_id,
            ja.csv_parent_id,
            ja.csv_parent_missing,
            ja.msg_name_is_required,
            ja.msg_name_must_be_100_characters,
            ja.msg_choose_a_selection_type,
            ja.msg_minimum_picks,
            ja.msg_maximum_picks,
            ja.msg_minimum_picks_cannot_be_negative,
            ja.msg_maximum_picks_must_be_at,
            ja.msg_minimum_picks_cannot_exceed_maximum,
            ja.msg_this_group_is_attached_to,
            ja.msg_price_change_must_be_a,
            ja.msg_this_value_is_in_a,
            ja.msg_choose_a_group_to_attach,
            ja.msg_that_group_is_already_attached,
            ja.msg_channel_must_be_tcp_or,
            ja.msg_host_is_required_for_tcp,
            ja.msg_port_must_be_a_number,
            ja.msg_mac_address_is_not_valid,
            ja.msg_mac_address_is_required_for,
            ja.msg_format_must_be_esc_pos,
            ja.msg_kitchen_and_counter_printers_must,
            ja.msg_paid_online_refunds_for_online,
            ja.msg_a_refund_needs_a_reason,
            ja.msg_choose_at_least_one_line,
            ja.msg_that_business_day_is_already,
            ja.msg_only_a_captured_cash_or,
            ja.msg_the_payment_has_no_bill,
            ja.msg_one_of_the_returned_lines,
            ja.msg_one_of_the_returned_lines_2,
            ja.msg_a_return_quantity_exceeds_what,
            ja.msg_the_return_totals_zero_yen,
            ja.msg_the_return_of_yen_exceeds,
            ja.msg_a_void_needs_a_reason,
            ja.msg_this_bill_has_already_been,
            ja.msg_that_business_day_is_already_2,
            ja.msg_a_reason_is_required_for,
            ja.msg_the_float_cannot_be_negative,
            ja.msg_the_amount_must_be_more,
            ja.msg_only_the_current_business_day,
            ja.msg_business_day_is_already_closed,
            ja.msg_choose_a_valid_role,
            ja.msg_display_name_is_required,
            ja.msg_display_name_must_be_100,
            ja.msg_email_is_required,
            ja.msg_enter_a_valid_email_address,
            ja.msg_another_staff_account_already_uses,
            ja.msg_choose_the_account_s_home,
            ja.msg_password_must_be_at_least,
            ja.msg_you_cannot_deactivate_your_own,
            ja.msg_the_last_active_staff_account,
            ja.msg_the_current_password_is_not,
            ja.msg_the_new_password_and_its,
            ja.msg_the_new_password_must_differ,
            ja.msg_a_stock_adjustment_needs_a,
            ja.msg_quantity_must_be_0_or,
            ja.msg_quantity_must_be_at_least,
            ja.msg_this_item_is_not_tracked,
            ja.msg_only_in_stock_cannot_remove,
            ja.msg_this_item_is_not_tracked_2,
            ja.msg_label_is_required,
            ja.msg_label_must_be_50_characters,
            ja.msg_seats_must_be_a_whole,
            ja.msg_a_table_with_this_label,
            ja.ui_cash_intro,
            ja.ui_invoice_number_help,
            ja.ui_changeover_help,
            ja.err_server_heading,
            ja.err_server_message,
            ja.err_not_found_heading,
            ja.err_not_found_message,
            ja.ui_audit_log,
            ja.ui_person,
            ja.ui_kind_of_action,
            ja.ui_date,
            ja.ui_text,
            ja.ui_action_or_target_kind,
            ja.ui_filter,
            ja.ui_tel,
            ja.ui_billing,
            ja.ui_one_row_per_live_table,
            ja.ui_billing_2,
            ja.ui_back_to_billing_list,
            ja.ui_billing_table_session,
            ja.ui_branches,
            ja.ui_new_branch,
            ja.ui_a_branch_is_one_physical,
            ja.ui_branch_saved,
            ja.ui_showing_every_branch_including_inactive,
            ja.ui_show_active_branches_only,
            ja.ui_inactive_branches_are_hidden,
            ja.ui_show_all_branches,
            ja.ui_name,
            ja.ui_english_name,
            ja.ui_order,
            ja.ui_status,
            ja.ui_updated_jst,
            ja.ui_current,
            ja.ui_edit,
            ja.ui_categories,
            ja.ui_new_category,
            ja.ui_back_to_categories,
            ja.ui_only_active_categories_appear_on,
            ja.ui_back_to_content_pages,
            ja.ui_only_published_pages_are_visible,
            ja.ui_content_pages,
            ja.ui_new_page,
            ja.ui_published_pages_appear_on_the,
            ja.ui_table,
            ja.ui_type_to_search_or_open,
            ja.ui_open_the_list,
            ja.ui_choose_a_table,
            ja.ui_open_register,
            ja.ui_session,
            ja.ui_ordering_is_closed_while_the,
            ja.ui_admin_home,
            ja.ui_order_entry,
            ja.ui_in_charge,
            ja.ui_receipts,
            ja.ui_menu,
            ja.ui_menu_view,
            ja.ui_tile,
            ja.ui_list,
            ja.ui_search,
            ja.ui_custom_item,
            ja.ui_menu_settings,
            ja.ui_search_items,
            ja.ui_search_items_2,
            ja.ui_add,
            ja.ui_counter_entry,
            ja.ui_back_to_the_register,
            ja.ui_this_item_is_sold_out,
            ja.ui_this_item_is_outside_its,
            ja.ui_quantity,
            ja.ui_note,
            ja.ui_allergies_or_requests_as_the,
            ja.ui_add_to_order,
            ja.ui_cancel,
            ja.ui_held_receipts,
            ja.ui_back_to_counter_entry,
            ja.ui_receipts_held_at_the_register,
            ja.ui_held_receipts_2,
            ja.ui_receipt,
            ja.ui_created_by,
            ja.ui_lines,
            ja.ui_total,
            ja.ui_age,
            ja.ui_recall,
            ja.ui_back_to_the_admin_home,
            ja.ui_who_can_do_this,
            ja.ui_this_screen_needs_the,
            ja.ui_permission,
            ja.ui_no_active_account_currently_holds,
            ja.ui_ask_one_of_these_accounts,
            ja.ui_back_to_items,
            ja.ui_prices_are_tax_included_yen,
            ja.ui_item_options,
            ja.ui_back_to_the_item,
            ja.ui_options,
            ja.ui_this_item_offers_the_option,
            ja.ui_options_registry,
            ja.ui_and_shared_by_every_item,
            ja.ui_back_to_bulk_operations,
            ja.ui_upload_a_csv_file_in,
            ja.ui_back_to_import,
            ja.ui_back_to_notices,
            ja.ui_only_published_notices_appear_on,
            ja.ui_notices,
            ja.ui_new_notice,
            ja.ui_published_notices_appear_in_the,
            ja.ui_back_to_options,
            ja.ui_a_group_is_a_single,
            ja.ui_delete_this_group,
            ja.ui_options_2,
            ja.ui_new_option_group,
            ja.ui_option_groups_are_registered_once,
            ja.ui_group_name,
            ja.ui_filter_by_name,
            ja.ui_orders,
            ja.ui_today_s_orders,
            ja.ui_the_floor_board_for_today,
            ja.ui_kind,
            ja.ui_pickup_no_phone_order,
            ja.ui_change_password,
            ja.ui_your_password,
            ja.ui_current_password,
            ja.ui_required,
            ja.ui_new_password,
            ja.ui_at_least_12_characters_and,
            ja.ui_new_password_again,
            ja.ui_printer_setup,
            ja.ui_printer_settings_take_effect_on,
            ja.ui_register_cash,
            ja.ui_this_business_day_is_already,
            ja.ui_float,
            ja.ui_opening_float,
            ja.ui_no_float_has_been_set,
            ja.ui_float_amount_yen,
            ja.ui_set_float,
            ja.ui_open_drawer,
            ja.ui_cash_movement_type,
            ja.ui_cash_in,
            ja.ui_cash_out,
            ja.ui_amount_yen,
            ja.ui_reason,
            ja.ui_record_cash_in,
            ja.ui_record_cash_out,
            ja.ui_go_to_day_closing,
            ja.ui_day_closing,
            ja.ui_business_date,
            ja.ui_view_date,
            ja.ui_this_is_a_past_business,
            ja.ui_this_business_day_is_already_2,
            ja.ui_count_and_close,
            ja.ui_count_the_drawer,
            ja.ui_count_by_denomination_or_enter,
            ja.ui_count,
            ja.ui_counted_total_single_total_alternative,
            ja.ui_optional,
            ja.ui_carry_the_counted_amount_forward,
            ja.ui_counted,
            ja.ui_difference,
            ja.ui_record_check_x,
            ja.ui_close_the_day_z,
            ja.ui_back_to_register_cash,
            ja.ui_sales_report_categories,
            ja.ui_sales_by_category,
            ja.ui_sales_report_day,
            ja.ui_sales_report,
            ja.ui_sales_report_items,
            ja.ui_sales_by_item,
            ja.ui_sales_report_daily_list,
            ja.ui_daily_sales,
            ja.ui_shop_profile,
            ja.ui_the_shop_s_name_and,
            ja.ui_back_to_staff_accounts,
            ja.ui_staff_accounts,
            ja.ui_register_staff,
            ja.ui_everyone_who_can_sign_in,
            ja.ui_active_sessions,
            ja.ui_see_who_is_signed_in,
            ja.ui_name_or_email,
            ja.ui_search_staff,
            ja.ui_every_staff_sign_in_that,
            ja.ui_tables,
            ja.ui_dining_tables,
            ja.ui_each_table_has_one_ordering,
            ja.ui_time_jst,
            ja.ui_staff,
            ja.ui_action,
            ja.ui_previous,
            ja.ui_next,
            ja.ui_summary,
            ja.ui_remaining,
            ja.ui_paid,
            ja.ui_go_to_payment,
            ja.ui_state,
            ja.ui_bill_discount,
            ja.ui_items,
            ja.ui_tax_included,
            ja.ui_tendered,
            ja.ui_close_session,
            ja.ui_nothing_is_due_on_this,
            ja.ui_close_session_nothing_to_pay,
            ja.ui_counter_payment,
            ja.ui_the_rest_of_this_bill,
            ja.ui_unlock_back_to_ordering,
            ja.ui_items_2,
            ja.ui_item,
            ja.ui_payments,
            ja.ui_method,
            ja.ui_amount,
            ja.ui_refunds,
            ja.ui_payment,
            ja.ui_refundable,
            ja.ui_item_return,
            ja.ui_refund_through_payment,
            ja.ui_refundable_2,
            ja.ui_up_to,
            ja.ui_record_return_print_refund_slip,
            ja.ui_void_this_bill,
            ja.ui_voiding_refunds_every_refundable_payment,
            ja.ui_void_bill,
            ja.ui_refunds_and_voids_need_the,
            ja.ui_actions,
            ja.ui_start_billing_freeze_ordering,
            ja.ui_session_closed,
            ja.ui_reprint_receipt,
            ja.ui_print_bill_slip,
            ja.ui_qr_print_on_printer,
            ja.ui_qr_print_this_table,
            ja.ui_qr_print_all_tables,
            ja.ui_qr_print_station,
            ja.ui_qr_station_counter,
            ja.ui_qr_station_kitchen,
            ja.ui_formal_receipt,
            ja.ui_formal_recipient,
            ja.ui_formal_description,
            ja.ui_formal_issue,
            ja.ui_formal_reissue_note,
            ja.ui_hide_settled_sessions,
            ja.ui_show_settled_closed_today,
            ja.ui_session_2,
            ja.ui_open,
            ja.ui_branch_details,
            ja.ui_branch_name,
            ja.ui_address,
            ja.ui_phone,
            ja.ui_display_order,
            ja.ui_branches_are_listed_in_this,
            ja.ui_save,
            ja.ui_back_to_branches,
            ja.ui_branch_status,
            ja.ui_this_branch_is_active_deactivating,
            ja.ui_deactivate_branch,
            ja.ui_this_branch_is_inactive_its,
            ja.ui_activate_branch,
            ja.ui_now,
            ja.ui_after,
            ja.ui_resulting_prices,
            ja.ui_item_s_would_drop_below,
            ja.ui_for_price_adjustments_a_signed,
            ja.ui_expected_drawer,
            ja.ui_expected_in_drawer,
            ja.ui_cash_sales,
            ja.ui_cash_refunds,
            ja.ui_today_s_movements,
            ja.ui_time,
            ja.ui_move_up,
            ja.ui_move_down,
            ja.ui_basics,
            ja.ui_japanese_name,
            ja.ui_the_category_heading_on_the,
            ja.ui_shown_on_the_english_menu,
            ja.ui_display,
            ja.ui_categories_appear_in_ascending_order,
            ja.ui_this_category_has_subcategories_so,
            ja.ui_active_shown_on_the_menu,
            ja.ui_unsaved_changes,
            ja.ui_checks_and_closes,
            ja.ui_checks_and_closes_for_this,
            ja.ui_expected,
            ja.ui_counted_2,
            ja.ui_difference_2,
            ja.ui_denominations,
            ja.ui_print_report,
            ja.ui_day_summary,
            ja.ui_no_opening_float_was_set,
            ja.ui_card_sales_not_drawer_money,
            ja.ui_online_payment_sales_not_drawer,
            ja.ui_gross_sales,
            ja.ui_refunds_all_methods,
            ja.ui_net_sales,
            ja.ui_tax_rate,
            ja.ui_post_discount_base,
            ja.ui_tax_included_2,
            ja.ui_by,
            ja.ui_all_held_receipts,
            ja.ui_line,
            ja.ui_error,
            ja.ui_category,
            ja.ui_the_dish_name_on_the,
            ja.ui_japanese_description,
            ja.ui_english_description,
            ja.ui_price_and_printing,
            ja.ui_price_yen_tax_included,
            ja.ui_printer_target,
            ja.ui_kitchen_for_food_counter_for,
            ja.ui_highlight_menu_card_badge,
            ja.ui_badges_ride_on_the_card,
            ja.ui_items_appear_in_ascending_order,
            ja.ui_stock,
            ja.ui_stock_counting_is_optional_leave,
            ja.ui_low_stock_threshold,
            ja.ui_staff_see_a_low_badge,
            ja.ui_initial_stock,
            ja.ui_start_counting_from_this_many,
            ja.ui_item_image,
            ja.ui_remove_image,
            ja.ui_upload_a_new_image_png,
            ja.ui_upload_image,
            ja.ui_group,
            ja.ui_values,
            ja.ui_display_order_for,
            ja.ui_save_order,
            ja.ui_detach,
            ja.ui_attach_a_registered_group,
            ja.ui_every_registered_group_is_already,
            ja.ui_option_group,
            ja.ui_open_the_group_list,
            ja.ui_select_a_group,
            ja.ui_where_the_group_appears_among,
            ja.ui_attach,
            ja.ui_close,
            ja.ui_stock_adjustment,
            ja.ui_current_stock,
            ja.ui_set,
            ja.ui_subtract,
            ja.ui_waste,
            ja.ui_stop_tracking,
            ja.ui_adjust_stock,
            ja.ui_adjustments_apply_at_once_and,
            ja.ui_japanese,
            ja.ui_title,
            ja.ui_body,
            ja.ui_english_optional,
            ja.ui_english_title,
            ja.ui_english_body,
            ja.ui_shown_on_the_english_menu_2,
            ja.ui_notices_appear_in_ascending_order,
            ja.ui_published_shown_on_the_menus,
            ja.ui_delete_this_notice,
            ja.ui_delete,
            ja.ui_shown_when_a_customer_switches,
            ja.ui_value,
            ja.ui_price_change,
            ja.ui_value_name_japanese,
            ja.ui_price_change_yen,
            ja.ui_added_to_the_item_price,
            ja.ui_add_value,
            ja.ui_selection,
            ja.ui_attached_to,
            ja.ui_item_s,
            ja.ui_order_status_counts,
            ja.ui_staff_calls,
            ja.ui_called_at,
            ja.ui_on_my_way,
            ja.ui_place,
            ja.ui_advance,
            ja.ui_print_failed,
            ja.ui_reprint,
            ja.ui_pickup_payment_method,
            ja.ui_cash,
            ja.ui_card_external_terminal,
            ja.ui_tendered_cash,
            ja.ui_change_to_return,
            ja.ui_clear_urgent,
            ja.ui_mark_urgent,
            ja.ui_slug,
            ja.ui_the_page_address_is_info,
            ja.ui_shown_on_the_english_customer,
            ja.ui_published_visible_to_customers,
            ja.ui_delete_this_page,
            ja.ui_customer_address,
            ja.ui_the_settings_were_not_saved,
            ja.ui_cloudprnt_connection,
            ja.ui_on_each_star_mc_print,
            ja.ui_on_each_printer_enter_the,
            ja.ui_channel,
            ja.ui_currently,
            ja.ui_host_tcp,
            ja.ui_port_tcp,
            ja.ui_mac_address_cloudprnt,
            ja.ui_any_spelling_is_accepted_colons,
            ja.ui_format,
            ja.ui_cloudprnt_user_name_for_this,
            ja.ui_give_this_station_its_own,
            ja.ui_cloudprnt_credential_for_this_station,
            ja.ui_leave_blank_to_keep_the,
            ja.ui_it_is_never_shown_back,
            ja.ui_must_differ_from_the_kitchen,
            ja.ui_shared_cloudprnt_credentials,
            ja.ui_the_fallback_login_it_authenticates,
            ja.ui_user_name,
            ja.ui_credential,
            ja.ui_save_printer_settings,
            ja.ui_sales_reports,
            ja.ui_day,
            ja.ui_daily_list,
            ja.ui_the_item_sales_rolled_up,
            ja.ui_sort,
            ja.ui_best_first,
            ja.ui_worst_first,
            ja.ui_from,
            ja.ui_to,
            ja.ui_show,
            ja.ui_qty_sold,
            ja.ui_returned,
            ja.ui_gross,
            ja.ui_item_discounts,
            ja.ui_returns,
            ja.ui_net,
            ja.ui_one_business_date_two_ledgers,
            ja.ui_prev,
            ja.ui_closed_z,
            ja.ui_the_headline_figures_below_are,
            ja.ui_headline_figures,
            ja.ui_average_spend_order,
            ja.ui_the_two_ledgers,
            ja.ui_orders_vs_payments,
            ja.ui_sales_from_orders_after_discounts,
            ja.ui_captured_payments,
            ja.ui_discounts_given_items_order_bills,
            ja.ui_sales_by_payment_method,
            ja.ui_tax_by_rate,
            ja.ui_post_discount_bases_bill_discounts,
            ja.ui_rate,
            ja.ui_base_tax_incl,
            ja.ui_tax_sum_of_receipts,
            ja.ui_order_counts,
            ja.ui_orders_placed,
            ja.ui_dine_in,
            ja.ui_takeout,
            ja.ui_counter_entered,
            ja.ui_refunds_recorded,
            ja.ui_register_closing,
            ja.ui_per_menu_item_over_the,
            ja.ui_best_sellers_first,
            ja.ui_worst_sellers_first,
            ja.ui_net_sales_per_business_date,
            ja.ui_shop_information,
            ja.ui_shop_name,
            ja.ui_contact_and_hours,
            ja.ui_opening_hours,
            ja.ui_for_example_11_00_22,
            ja.ui_invoice_registration_number,
            ja.ui_business_day_changeover_time,
            ja.ui_branches_this_profile_belongs_to,
            ja.ui_page,
            ja.ui_receipt_info,
            ja.ui_order_list,
            ja.ui_new_receipt,
            ja.ui_not_chosen,
            ja.ui_opened,
            ja.ui_in_charge_2,
            ja.ui_separate_accounting,
            ja.ui_custom,
            ja.ui_unavailable_now_sold_out_or,
            ja.ui_update,
            ja.ui_remove,
            ja.ui_each,
            ja.ui_discount,
            ja.ui_no_discount,
            ja.ui_off,
            ja.ui_off_2,
            ja.ui_set_discount,
            ja.ui_items_incl_tax,
            ja.ui_incl_tax,
            ja.ui_customer_name,
            ja.ui_ask_the_customer_and_type,
            ja.ui_bill_discount_kind,
            ja.ui_no_bill_discount,
            ja.ui_off_the_bill,
            ja.ui_off_the_bill_2,
            ja.ui_bill_discount_value,
            ja.ui_bill_discount_label,
            ja.ui_e_g_coupon_name,
            ja.ui_hold_label,
            ja.ui_e_g_customer_name,
            ja.ui_account,
            ja.ui_display_name,
            ja.ui_email,
            ja.ui_the_sign_in_address_changing,
            ja.ui_password,
            ja.ui_leave_blank_to_keep_the_2,
            ja.ui_at_least_12_characters_the,
            ja.ui_role,
            ja.ui_choosing_a_role_applies_its,
            ja.ui_permissions,
            ja.ui_permissions_are_granted_per_account,
            ja.ui_access,
            ja.ui_home_branch,
            ja.ui_the_branch_this_account_starts,
            ja.ui_english,
            ja.ui_active_can_sign_in,
            ja.ui_you_cannot_deactivate_your_own,
            ja.ui_hide_inactive_accounts,
            ja.ui_show_inactive_accounts,
            ja.ui_last_login_jst,
            ja.ui_you,
            ja.ui_staff_member,
            ja.ui_expires_jst,
            ja.ui_this_session,
            ja.ui_current_session,
            ja.ui_revoke,
            ja.ui_ordering_url_for_shown_once,
            ja.ui_open_the_printable_qr_sheet,
            ja.ui_opening_it_ends_this_one,
            ja.ui_table_label,
            ja.ui_deactivate,
            ja.ui_activate,
            ja.ui_new_table,
            ja.ui_the_name_staff_and_customers,
            ja.ui_add_table,
            ja.ui_label,
            ja.ui_rename,
            ja.ui_token,
            ja.ui_activation,
            ja.soldouts_title,
            ja.soldouts_intro,
            ja.soldouts_filter,
            ja.soldouts_locked,
            ja.soldouts_save,
            ja.soldouts_save_plain,
            ja.soldouts_cancel,
            ja.soldouts_updated,
            ja.soldouts_stale,
            ja.home_badge_in_flight,
            ja.home_badge_new,
            ja.home_badge_waiting,
            ja.home_badge_problem,
            ja.home_badge_calls,
            ja.home_badge_ready,
            ja.home_badge_join,
            ja.board_preset_label,
            ja.board_preset_all,
            ja.board_preset_kitchen,
            ja.board_preset_service,
            ja.board_preset_empty,
            ja.board_preset_show_all,
            ja.pos_popular_today,
            ja.billing_take_payment,
            ja.pay_to_collect,
            ja.pay_short,
            ja.pay_enter_tendered,
            ja.pay_part_toggle,
            ja.empty_notices,
            ja.empty_notices_action,
            ja.empty_pages,
            ja.empty_pages_action,
            ja.empty_staff,
            ja.empty_staff_sessions,
            ja.empty_audit,
            ja.empty_tables,
            ja.empty_tables_action,
            ja.empty_billing_rows,
            ja.empty_slip,
            ja.empty_held,
            ja.empty_orders,
            ja.empty_orders_clear,
            ja.empty_bill_items,
            ja.empty_bill_payments,
            ja.empty_bill_refunds,
            ja.empty_options,
            ja.empty_options_action,
            ja.empty_option_values,
            ja.empty_item_options,
            ja.empty_branches,
            ja.empty_cash_movements,
            ja.empty_closing_history,
            ja.empty_report_closing,
            ja.empty_report_days,
            ja.empty_report_items,
            ja.empty_report_categories,
            ja.empty_report_payments,
            ja.empty_report_tax,
            ja.toast_dismiss,
            ja.toast_region,
            ja.toast_conn_error,
            ja.toast_action_error,
            ja.confirm_delete,
            ja.confirm_continue,
            ja.confirm_logout,
            ja.confirm_branch_switch,
            ja.confirm_branch_switch_detail,
            ja.confirm_branch_switch_action,
            ja.confirm_cancel_order_detail,
            ja.confirm_cancel_order_action,
            ja.confirm_comp_detail,
            ja.confirm_comp_action,
            ja.confirm_delete_slip,
            ja.confirm_delete_slip_detail,
            ja.confirm_delete_selected,
            ja.pos_delete_selected,
            ja.drafts_delete_confirm_detail,
            ja.confirm_pay_cash,
            ja.confirm_pay_card,
            ja.confirm_void_bill_detail,
            ja.confirm_void_bill_action,
            ja.closing_close_confirm_detail,
            ja.closing_close_action,
            ja.confirm_delete_category,
            ja.confirm_delete_category_detail,
            ja.confirm_price_change,
            ja.confirm_price_change_detail,
            ja.confirm_price_change_action,
            ja.confirm_detach_group_detail,
            ja.confirm_detach_action,
            ja.confirm_delete_option_group_detail,
            ja.confirm_table_deactivate_detail,
            ja.confirm_deactivate,
            ja.confirm_delete_notice_detail,
            ja.confirm_delete_page_detail,
            ja.confirm_staff_deactivate,
            ja.confirm_staff_deactivate_detail,
            ja.change_card_label,
            ja.change_card_tendered,
            ja.change_card_paid,
            ja.change_card_close,
            ja.change_card_sep,
            ja.pos_hold_reason,
            ja.print_banner_one,
            ja.print_banner_many,
            ja.print_heading,
            ja.print_reprint_all,
            ja.print_earlier,
            ja.print_reprint,
            ja.print_reprint_pending,
            ja.print_reprints_queued,
            ja.print_reprints_queued_one,
            ja.print_none_today,
            ja.print_col_job,
            ja.print_col_station,
            ja.print_col_kind,
            ja.print_col_order,
            ja.print_col_attempts,
            ja.print_col_last_error,
            ja.print_col_status,
            ja.print_col_queued,
            ja.print_inflight_heading,
            ja.print_inflight_note,
            ja.svc_from_counter,
            ja.svc_served_at,
            ja.print_status_waiting,
            ja.print_status_sending,
            ja.kds_print_failed_one,
            ja.kds_print_failed_many,
            ja.kds_print_waiting_one,
            ja.kds_print_waiting_many,
            ja.kds_print_check,
        ];
        assert!(entries.iter().all(|entry| !entry.is_empty()));
    }

    #[test]
    fn every_status_has_its_own_chip_class() {
        for status in [
            "placed",
            "cooking",
            "ready",
            "served",
            "picked_up",
            "cancelled",
            "voided",
            "awaiting_payment",
        ] {
            assert_eq!(status_class(status), format!("status-{status}"));
        }
        assert_eq!(status_class("bogus"), "");
    }

    #[test]
    fn today_formats_by_locale() {
        let en = format_today(Locale::En);
        assert!(en.contains(','), "EN long date keeps its commas: {en}");
        let ja = format_today(Locale::Ja);
        assert!(ja.contains('年'), "JA date names the year: {ja}");
        assert!(ja.contains('月'), "JA date names the month: {ja}");
        assert!(ja.contains('日'), "JA date names the day: {ja}");
    }

    #[test]
    fn print_error_classes() {
        assert_eq!(super::print_error_class(""), "");
        assert_eq!(
            super::print_error_class("connect failed: Connection refused (os error 111)"),
            "unreachable"
        );
        assert_eq!(super::print_error_class("connect timed out"), "unreachable");
        assert_eq!(
            super::print_error_class("no answer from the printer"),
            "unreachable"
        );
        assert_eq!(
            super::print_error_class(
                "connect failed: failed to lookup address information: Name or service not known"
            ),
            "address"
        );
        assert_eq!(super::print_error_class("paper out"), "paper");
        assert_eq!(
            super::print_error_class("retired by cloudprnt_sim setup"),
            "retired"
        );
        assert_eq!(super::print_error_class("job has no order"), "other");
        let en = super::texts(Locale::En);
        assert!(
            en.print_error_text("connect refused")
                .contains("did not answer")
        );
        let ja = super::texts(Locale::Ja);
        assert!(ja.print_error_text("paper out").contains("用紙"));
    }

    #[test]
    fn table_names_are_not_doubled() {
        let en = super::texts(Locale::En);
        assert_eq!(en.table_name("Table-2"), "Table-2");
        assert_eq!(en.table_name("table 5"), "table 5");
        assert_eq!(en.table_name("テーブル3"), "テーブル3");
        assert_eq!(en.table_name("A1"), "Table A1");
        let ja = super::texts(Locale::Ja);
        assert_eq!(ja.table_name("A1"), "テーブル A1");
    }
}
