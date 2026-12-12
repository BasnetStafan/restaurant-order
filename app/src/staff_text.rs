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
    /// Sidebar heading: Operations.
    pub nav_heading_operations: &'static str,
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
    /// Sidebar heading: Menu.
    pub nav_heading_menu: &'static str,
    /// Sidebar: Categories link.
    pub nav_categories: &'static str,
    /// Sidebar: Items link.
    pub nav_items: &'static str,
    /// Sidebar: Options link.
    pub nav_options: &'static str,
    /// Sidebar heading: Content.
    pub nav_heading_content: &'static str,
    /// Sidebar: Shop Profile link.
    pub nav_shop_profile: &'static str,
    /// Sidebar: Notices link.
    pub nav_notices: &'static str,
    /// Sidebar: Pages link.
    pub nav_pages: &'static str,
    /// Sidebar heading: Staff.
    pub nav_heading_staff: &'static str,
    /// Sidebar: Staff Accounts link.
    pub nav_staff_accounts: &'static str,
    /// Sidebar: Active Sessions link.
    pub nav_active_sessions: &'static str,
    /// Sidebar heading: System.
    pub nav_heading_system: &'static str,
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
    /// Home menu: search box placeholder (reskin build).
    pub home_search_placeholder: &'static str,
    /// Home menu: Add item button (reskin build).
    pub home_add_item: &'static str,
    /// Home menu: Add category button (reskin build).
    pub home_add_category: &'static str,
    /// Home menu: per-row Edit link (reskin build).
    pub home_edit: &'static str,
    /// Home menu: search matched nothing (reskin build).
    pub home_no_results: &'static str,
    /// Home menu: stock label (reskin build).
    pub home_stock_label: &'static str,
    /// Home menu: sold-out badge (reskin build).
    pub home_sold_out: &'static str,
    /// Home menu: inactive badge (reskin build).
    pub home_inactive: &'static str,
    /// Home menu: out-of-window badge (reskin build).
    pub home_unavailable: &'static str,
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
    /// Service view: mark-served button (W7).
    pub svc_mark_served: &'static str,
    /// Service view: mark-picked-up button (W7).
    pub svc_mark_picked_up: &'static str,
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
    /// Service view: minutes suffix (W7).
    pub svc_min: &'static str,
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
    /// Confirm: regenerate a table token; {} is the table (DV-16).
    pub confirm_table_regenerate: &'static str,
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
    /// Confirm: regenerate token consequence (UX-X2).
    pub confirm_table_regenerate_detail: &'static str,
    /// Confirm: the Regenerate action (UX-X2).
    pub confirm_regenerate: &'static str,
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
        nav_heading_operations: p("Operations", "業務"),
        nav_orders: p("Orders", "注文ボード"),
        nav_billing: p("Billing", "会計"),
        nav_counter_entry: p("Counter Entry", "注文入力"),
        nav_tables: p("Tables", "テーブル"),
        nav_register_cash: p("Register Cash", "レジ現金"),
        nav_day_closing: p("Day Closing", "点検・精算"),
        nav_reports: p("Sales Reports", "売上レポート"),
        nav_heading_menu: p("Menu", "メニュー"),
        nav_categories: p("Categories", "カテゴリー"),
        nav_items: p("Items", "商品"),
        nav_options: p("Options", "オプション"),
        nav_heading_content: p("Content", "コンテンツ"),
        nav_shop_profile: p("Shop Profile", "店舗情報"),
        nav_notices: p("Notices", "お知らせ"),
        nav_pages: p("Pages", "ページ"),
        nav_heading_staff: p("Staff", "スタッフ"),
        nav_staff_accounts: p("Staff Accounts", "スタッフアカウント"),
        nav_active_sessions: p("Active Sessions", "ログインセッション"),
        nav_heading_system: p("System", "システム"),
        nav_printers: p("Printers", "プリンター"),
        nav_heading_register: p("Register", "レジ"),
        nav_heading_sales: p("Sales", "売上"),
        nav_heading_products: p("Products", "商品"),
        nav_heading_settings: p("Settings", "設定"),
        nav_menu_home: p("Menu", "メニュー"),
        nav_held: p("Held Receipts", "一時保存伝票"),
        nav_branches: p("Branches", "店舗"),
        home_search_placeholder: p(
            "Search by name, code or barcode",
            "商品名・コード・バーコードで検索",
        ),
        home_add_item: p("Add item", "商品を追加"),
        home_add_category: p("Categories", "カテゴリー設定"),
        home_edit: p("Edit", "編集"),
        home_no_results: p("No items match your search.", "該当する商品がありません。"),
        home_stock_label: p("Stock", "在庫"),
        home_sold_out: p("Sold out", "売り切れ"),
        home_inactive: p("Inactive", "非表示"),
        home_unavailable: p("Not available now", "時間外"),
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
            "つり銭準備金、入出金、ドロアの操作を行います。",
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
        dash_status_pending: p("Placed", "注文済"),
        dash_status_preparing: p("Cooking", "調理中"),
        dash_status_ready: p("Ready", "受取可"),
        dash_status_completed: p("Completed", "提供済み"),
        dash_status_cancelled: p("Cancelled", "取消"),
        dash_status_awaiting: p("Awaiting payment", "支払待ち"),
        dash_status_served: p("Served", "提供済"),
        dash_status_voided: p("Voided", "無効"),
        dash_status_picked_up: p("Picked up", "受取済"),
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
        menu_parent_category: p("Parent category", "親カテゴリ"),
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
        menu_export_categories: p("Export categories (CSV)", "カテゴリCSVをダウンロード"),
        menu_import_kind: p("File type", "ファイル種別"),
        menu_import_kind_items: p("Items", "商品"),
        menu_import_kind_categories: p("Categories", "カテゴリ"),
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
        kds_placed: p("Placed", "注文済"),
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
        svc_mark_served: p("Mark served", "提供済みにする"),
        svc_mark_picked_up: p("Mark picked up", "受け渡し完了"),
        svc_open_calls: p("Open calls", "呼び出し"),
        svc_resolve: p("Resolve", "対応済みにする"),
        svc_empty: p("Nothing waiting", "待ち注文はありません"),
        svc_pay_at_pickup: p("Pay at pickup", "受け渡し時払い"),
        svc_method_cash: p("Cash", "現金"),
        svc_method_card: p("Card", "カード"),
        svc_tendered: p("Tendered", "お預かり"),
        svc_prep: p("Prep", "調理時間"),
        svc_min: p("min", "分"),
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
            "本日のレジは締め済みのため、今は会計できません。何も記録していません。「受け取り時に支払い」を選んでください。",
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
        closing_close_confirm: p("Close this business day?", "この営業日を精算しますか？"),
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
            "Opening this sheet consumed the URL's one-time display — it is not shown again. Regenerating the table's token replaces the URL, and every printed copy of this sheet stops working.",
            "このシートを開いたため、URLの一度限りの表示は終了しました。再表示はされません。テーブルのトークンを再発行するとURLが変わり、印刷済みのシートはすべて使えなくなります。",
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
        confirm_table_regenerate: p(
            "Regenerate the token for {}?",
            "{}のトークンを再発行しますか？",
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
        board_tab_print: p("Printing problems", "印刷の問題"),
        board_tab_empty: p(
            "No orders in this view.",
            "この表示に該当する注文はありません",
        ),
        board_tabs_label: p("Order views", "注文の表示"),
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
        closing_close_confirm_detail: p("This cannot be undone.", "元に戻せません。"),
        closing_close_action: p("Close the day", "精算する"),
        confirm_delete_category: p(
            "Delete the category \"{}\"?",
            "カテゴリ「{}」を削除しますか？",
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
        confirm_table_regenerate_detail: p(
            "Every printed QR for this table stops working.",
            "このテーブルの印刷済みQRはすべて使えなくなります。",
        ),
        confirm_regenerate: p("Regenerate", "再発行する"),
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
    /// A confirm text with the subject filled in (DV-16):
    /// `template` holds one `{}`.
    pub fn fill(&self, template: &str, subject: &str) -> String {
        template.replacen("{}", subject, 1)
    }

    /// The staff label for a payment method code (DV-16):
    /// never the raw code on screen.
    pub fn method_word(&self, method: &str) -> &'static str {
        match method {
            "cash" => self.pay_method_cash,
            "card_external" => self.pay_method_card,
            "komoju" => self.dash_method_komoju,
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

#[cfg(test)]
mod tests {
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
            ja.confirm_table_regenerate,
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
            ja.nav_heading_operations,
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
            ja.nav_heading_menu,
            ja.nav_categories,
            ja.nav_items,
            ja.nav_options,
            ja.nav_heading_content,
            ja.nav_shop_profile,
            ja.nav_notices,
            ja.nav_pages,
            ja.nav_heading_staff,
            ja.nav_staff_accounts,
            ja.nav_active_sessions,
            ja.nav_heading_system,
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
            ja.confirm_table_regenerate_detail,
            ja.confirm_regenerate,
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
}
