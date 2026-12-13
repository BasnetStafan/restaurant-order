//! Template structs for the staff dashboard (the admin
//! home): the register-style tile menu, plus the shared
//! recent-activity row.

use askama::Template;

/// One recent-activity row on the dashboard.
impl AuditRow {
    /// Builds the row from a stored entry (shared by the
    /// dashboard's latest-10 and the audit log page, F-8).
    pub fn from_entry(entry: crate::models::audit::AuditEntry) -> Self {
        Self {
            sentence: None,
            code_text: crate::services::audit_text::code_line(&entry),
            time_text: crate::views::staff::jst_text(entry.created_at),
            staff_name: entry.staff_name.unwrap_or_else(|| "-".to_string()),
            action: entry.action,
            target_text: match (entry.target_type, entry.target_id) {
                (Some(kind), Some(id)) => format!("{kind} #{id}"),
                (Some(kind), None) => kind,
                _ => String::new(),
            },
            detail: entry.detail.unwrap_or_default(),
        }
    }

    /// Builds the row with its readable sentence (UX-M8);
    /// an action with no template keeps the stored columns.
    pub fn readable(
        text: &crate::staff_text::StaffText,
        targets: &crate::services::audit_text::Targets,
        entry: crate::models::audit::AuditEntry,
    ) -> Self {
        let sentence = crate::services::audit_text::sentence(text, targets, &entry);
        let mut row = Self::from_entry(entry);
        if row.staff_name == "-" {
            row.staff_name = text.audit_system.to_string();
        }
        row.sentence = sentence;
        row
    }
}

pub struct AuditRow {
    /// The entry as one sentence in the member's language
    /// (UX-M8); `None` falls back to the stored columns.
    pub sentence: Option<String>,
    /// The stored action code and target, for the small
    /// second line (UX-M8).
    pub code_text: String,
    /// When it happened, as JST wall-clock text.
    pub time_text: String,
    /// Who did it (display name, or "-" when unknown).
    pub staff_name: String,
    /// The dotted action name.
    pub action: String,
    /// What it acted on, for example "menu_item #3".
    pub target_text: String,
    /// Optional human-readable context.
    pub detail: String,
}

/// One tile on the admin home menu: a working link into
/// a section the signed-in staff member may open (the
/// controller only builds tiles whose section gate the
/// member passes, mirroring the sidebar's visibility
/// and each page's own gate).
pub struct HomeTile {
    /// The section the tile opens.
    pub href: &'static str,
    /// The tile's bold label (resolved from the staff
    /// catalogue in the session's language, W3).
    pub label: String,
    /// The one-line description under the label.
    pub description: String,
    /// The icon key the template matches to its inline
    /// SVG (first-party shapes only, no external assets).
    pub icon: &'static str,
    /// The live count badge (UX-M1), when the count is above
    /// zero: "9 in flight".
    pub badge: Option<String>,
    /// The badge reads as a problem (danger colours).
    pub badge_alert: bool,
}

/// One Home group (UX-M1): a sidebar heading and its tiles.
pub struct HomeGroup {
    /// The sidebar heading (Register, Sales, Products, Settings).
    pub heading: &'static str,
    /// The group's tiles, in the sidebar's order.
    pub tiles: Vec<HomeTile>,
}

/// The Home groups as a fragment: the 30 s badge refresh
/// (UX-M1).
#[derive(Template)]
#[template(path = "staff/parts/home_groups.html")]
pub struct HomeGroupsTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The groups, in sidebar order.
    pub groups: Vec<HomeGroup>,
}

/// The staff dashboard: the admin home menu.
#[derive(Template)]
#[template(path = "staff/pages/dashboard.html")]
pub struct DashboardTemplate {
    /// The account holds no permission (PD-5): Home says so.
    pub no_areas: bool,
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3): the shared layout
    /// renders its chrome from the catalogue.
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link (the signed-in member holds the order_update permission).
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link (the signed-in member holds the settings permission).
    pub can_settings: bool,
    /// Which gated sections the layout shows this member (W2; see NavAccess).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1): the layout switcher's
    /// current value.
    pub branch_id: i64,
    /// The active branches (W1): the layout switcher
    /// renders only when this holds more than one.
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// The home menu's groups (UX-M1), in sidebar order.
    pub groups: Vec<HomeGroup>,
    /// Today's date in JST, long form in the session's
    /// language (W3).
    pub today_text: String,
    /// UX-M2: the setup checklist card, while a step the
    /// viewer can fix is open.
    pub setup: Option<crate::views::staff::setup::SetupCardView>,
}

/// One search-result row of the home menu.
pub struct HomeMenuItem {
    /// Item ID (edit link target).
    pub id: i64,
    /// Registered name.
    pub name: String,
    /// Price, formatted with the yen symbol.
    pub price_text: String,
    /// State badge text (sold out / hidden / out of
    /// window); empty when the item is orderable.
    pub badge: String,
    /// Badge modifier class (is-out | is-off | is-window).
    pub badge_class: &'static str,
    /// Stock line ("Stock: 12") when tracked; empty
    /// when untracked.
    pub stock_text: String,
    /// At or below the low-stock threshold.
    pub low_stock: bool,
    /// Item or category inactive (the card dims).
    pub is_inactive: bool,
}

// ---- W4: the analytics dashboard (/admin/dashboard) ----
//
// Figure sources are WORKBOOK_DASHBOARD D2: every yen value
// arrives here already computed by the reports / register
// layers; this module only shapes rows and the chart.

use crate::pricing::display_price;
use crate::repositories::report_repository as repo;
use crate::staff_text::Locale;

/// One payment-method row on the dashboard.
pub struct DashMethodRow {
    /// Display label (catalogue-resolved).
    pub label: String,
    /// Captured amount, formatted.
    pub amount_text: String,
    /// Captured payment rows.
    pub count: i64,
}

/// One ranked sales row (popular items / categories).
pub struct PopularRow {
    /// Item or category name.
    pub name: String,
    /// Units sold in the period.
    pub units: i64,
    /// Net revenue, formatted.
    pub revenue_text: String,
}

impl PopularRow {
    /// Builds the row from an item-sales record.
    pub fn from_item(row: &repo::ItemSalesRow) -> Self {
        Self {
            name: row.name.clone(),
            units: row.qty_sold,
            revenue_text: display_price(row.net_yen),
        }
    }

    /// Builds the row from a category-sales record.
    pub fn from_category(row: &repo::CategorySalesRow) -> Self {
        Self {
            name: if row.category_name == repo::UNCATEGORISED {
                crate::staff_text::current()
                    .report_uncategorised
                    .to_string()
            } else {
                row.category_name.clone()
            },
            units: row.qty_sold,
            revenue_text: display_price(row.net_yen),
        }
    }
}

/// One bar of the 14-day net-sales chart.
pub struct ChartBar {
    /// Left edge in viewBox units.
    pub x: i64,
    /// Top edge in viewBox units.
    pub y: i64,
    /// Bar width.
    pub width: i64,
    /// Bar height (always >= 0; direction is `negative`).
    pub height: i64,
    /// Label centre in viewBox units.
    pub label_x: i64,
    /// True when the day's net is negative (refunds above
    /// sales): the bar hangs below the zero line.
    pub negative: bool,
    /// Tooltip: "2026-12-03: ¥8,000".
    pub title: String,
    /// Axis label: "12/3".
    pub label: String,
}

/// The chart's geometry: a fixed viewBox, bars scaled to
/// the largest absolute daily net (WORKBOOK_DASHBOARD D4).
pub struct ChartView {
    /// viewBox width.
    pub width: i64,
    /// viewBox height.
    pub height: i64,
    /// The zero line's y.
    pub zero_y: i64,
    /// The axis labels' y.
    pub label_y: i64,
    /// One bar per day, oldest first.
    pub bars: Vec<ChartBar>,
}

/// Builds the chart geometry for the given day rows (the
/// last 14 of a `range_days` result). Pure arithmetic, unit
/// tested below.
pub fn build_chart(days: &[repo::RangeDayRow]) -> ChartView {
    const WIDTH: i64 = 672;
    const HEIGHT: i64 = 208;
    const TOP: i64 = 10;
    const LABEL_H: i64 = 18;
    let plot_h = HEIGHT - TOP - LABEL_H;
    let max_pos = days.iter().map(|d| d.net_yen.max(0)).max().unwrap_or(0);
    let max_neg = days.iter().map(|d| (-d.net_yen).max(0)).max().unwrap_or(0);
    let span = (max_pos + max_neg).max(1);
    let zero_y = TOP + plot_h * max_pos / span;
    let count = (days.len() as i64).max(1);
    let slot = WIDTH / count;
    let bar_width = (slot - 18).max(4);
    let bars = days
        .iter()
        .enumerate()
        .map(|(i, day)| {
            let x = i as i64 * slot + (slot - bar_width) / 2;
            let (y, height, negative) = if day.net_yen >= 0 {
                let h = plot_h * day.net_yen / span;
                (zero_y - h, h, false)
            } else {
                let h = plot_h * (-day.net_yen) / span;
                (zero_y, h, true)
            };
            ChartBar {
                x,
                y,
                width: bar_width,
                height,
                label_x: x + bar_width / 2,
                negative,
                title: format!(
                    "{}: {}",
                    day.business_date.format("%Y-%m-%d"),
                    display_price(day.net_yen)
                ),
                label: day.business_date.format("%-m/%-d").to_string(),
            }
        })
        .collect();
    ChartView {
        width: WIDTH,
        height: HEIGHT,
        zero_y,
        label_y: HEIGHT - 4,
        bars,
    }
}

/// One recent-orders row.
pub struct RecentRow {
    /// Order ID (the row links to the orders board).
    pub id: i64,
    /// JST wall-clock time the order was placed.
    pub time_text: String,
    /// 'Dine-in' / 'Takeout', catalogue-resolved.
    pub kind_label: String,
    /// Table label or pickup number ('-' when neither).
    pub place_text: String,
    /// Status label, catalogue-resolved.
    pub status_label: String,
    /// The orders board's status CSS class ('' when none).
    pub status_class: String,
    /// Snapshot total, formatted.
    pub total_text: String,
}

/// One operational alert row (WORKBOOK_DASHBOARD D7).
pub struct AlertRow {
    /// The count badge ('2', '1', '').
    pub count_text: String,
    /// What needs attention, catalogue-resolved.
    pub label: String,
    /// Age / oldest detail ('' when none).
    pub meta: String,
    /// The page that resolves it.
    pub href: &'static str,
}

/// A whole number of minutes as a locale-aware duration
/// ("2 h 5 min" / "2時間5分"; "45 min" / "45分").
pub fn duration_text(locale: Locale, minutes: i64) -> String {
    let minutes = minutes.max(0);
    let (h, m) = (minutes / 60, minutes % 60);
    match locale {
        Locale::Ja => {
            if h > 0 {
                format!("{h}時間{m}分")
            } else {
                format!("{m}分")
            }
        }
        Locale::En => {
            if h > 0 {
                format!("{h} h {m} min")
            } else {
                format!("{m} min")
            }
        }
    }
}

/// The analytics dashboard: today's figures, the 14-day
/// chart, popular sales, occupancy, alerts and the recent
/// orders (WORKBOOK_DASHBOARD).
#[derive(Template)]
#[template(path = "staff/pages/analytics.html")]
pub struct AnalyticsTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// The resolved staff strings (W3).
    pub text: crate::staff_text::StaffText,
    /// The signed-in staff member's display name (layout).
    pub staff_name: String,
    /// Whether the sidebar shows the Counter Entry link.
    pub can_counter_entry: bool,
    /// Whether the sidebar shows the Printers link.
    pub can_settings: bool,
    /// Which gated sections the layout shows this member.
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the active nav state.
    pub nav: &'static str,
    /// The working branch (W1).
    pub branch_id: i64,
    /// The active branches (W1).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// The business date, long form in the locale.
    pub date_text: String,
    /// The working branch's display name.
    pub branch_name: String,
    /// Gross sales today, formatted (daily_summary).
    pub gross_text: String,
    /// Net sales today, formatted (daily_summary).
    pub net_text: String,
    /// Refunds today, formatted (daily_summary).
    pub refunds_text: String,
    /// Refund rows today.
    pub refund_count: i64,
    /// Orders today (the reports definition).
    pub order_count: i64,
    /// Average order value, formatted.
    pub aov_text: String,
    /// Captured payments today, all methods, formatted.
    pub payments_text: String,
    /// Orders waiting on the kitchen right now
    /// (placed + cooking, today's counts).
    pub kitchen_queue: i64,
    /// Active staff accounts.
    pub active_staff: i64,
    /// Status chips (D3).
    pub pending: i64,
    /// Status chips (D3).
    pub preparing: i64,
    /// Status chips (D3).
    pub ready: i64,
    /// Status chips (D3).
    pub completed: i64,
    /// Status chips (D3).
    pub cancelled: i64,
    /// Payment-method rows (amounts from daily_summary,
    /// counts from the reports repository).
    pub method_rows: Vec<DashMethodRow>,
    /// The 14-day net-sales chart.
    pub chart: ChartView,
    /// Last-14-days net total, formatted.
    pub chart_last14_text: String,
    /// Previous-14-days net total, formatted.
    pub chart_prev14_text: String,
    /// Signed % change ("+450.0%" / "—").
    pub chart_change_text: String,
    /// Today's net, formatted (same-weekday note).
    pub chart_today_text: String,
    /// Same weekday last week's net, formatted.
    pub chart_last_week_text: String,
    /// Popular items today (top 10).
    pub items_today: Vec<PopularRow>,
    /// Popular items, last 7 days (top 10).
    pub items_week: Vec<PopularRow>,
    /// Popular categories today (top 10).
    pub cats_today: Vec<PopularRow>,
    /// Popular categories, last 7 days (top 10).
    pub cats_week: Vec<PopularRow>,
    /// Occupied tables (D5).
    pub occupied_tables: i64,
    /// Active tables (D5).
    pub total_tables: i64,
    /// Occupancy percent, floor.
    pub occupancy_percent: i64,
    /// Live sessions (D5).
    pub active_sessions: i64,
    /// The latest 10 orders of the branch.
    pub recent_rows: Vec<RecentRow>,
    /// Operational alerts (empty = the section hides).
    pub alerts: Vec<AlertRow>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn day(net: i64) -> repo::RangeDayRow {
        repo::RangeDayRow {
            business_date: NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
            order_count: 0,
            gross_yen: net,
            refunds_yen: 0,
            net_yen: net,
        }
    }

    #[test]
    fn chart_all_zero_days_have_no_height() {
        let chart = build_chart(&[day(0), day(0)]);
        assert!(chart.bars.iter().all(|b| b.height == 0 && !b.negative));
        assert_eq!(chart.zero_y, 10);
    }

    #[test]
    fn chart_negative_day_hangs_below_the_zero_line() {
        let chart = build_chart(&[day(1000), day(-500)]);
        let (pos, neg) = (&chart.bars[0], &chart.bars[1]);
        assert!(!pos.negative);
        assert_eq!(pos.y + pos.height, chart.zero_y);
        assert!(neg.negative);
        assert_eq!(neg.y, chart.zero_y);
        assert_eq!(neg.height * 2, pos.height);
    }

    #[test]
    fn duration_text_both_locales() {
        assert_eq!(duration_text(Locale::En, 45), "45 min");
        assert_eq!(duration_text(Locale::En, 125), "2 h 5 min");
        assert_eq!(duration_text(Locale::Ja, 45), "45分");
        assert_eq!(duration_text(Locale::Ja, 125), "2時間5分");
    }
}
