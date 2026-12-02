//! The staff dashboard: the admin home menu — an
//! AirREGI-style grid of tiles into every section the
//! signed-in staff member may open. The analytics home
//! is a later workstream (W4); this landing is the menu.

use axum::extract::State;
use axum::response::Response;
use sqlx::PgPool;

use crate::controllers::render;
use crate::models::staff::{
    PERMISSION_ORDER_UPDATE, PERMISSION_REGISTER_ADMIN, PERMISSION_SETTINGS,
};
use crate::session::CurrentStaff;
use crate::views::staff::dashboard::{DashboardTemplate, HomeTile};

/// One home tile (see `HomeTile`).
fn tile(
    href: &'static str,
    label: &'static str,
    description: &'static str,
    icon: &'static str,
    primary: bool,
) -> HomeTile {
    HomeTile {
        href,
        label,
        description,
        icon,
        primary,
    }
}

/// Renders the dashboard: the tiles follow the sections'
/// own gates — the two order entries and Held receipts
/// ride the register's order_update gate, Register cash
/// and Checks & closing ride the register pages'
/// register_admin gate (a tile never leads to a refusal
/// page), Staff and Printer settings ride settings, and
/// the rest open to any signed-in staff member, exactly
/// as the sidebar shows them.
pub async fn dashboard(State(_pool): State<PgPool>, CurrentStaff(staff): CurrentStaff) -> Response {
    let can_order = staff.has_permission(PERMISSION_ORDER_UPDATE);
    let can_settings = staff.has_permission(PERMISSION_SETTINGS);
    let can_register_admin = staff.has_permission(PERMISSION_REGISTER_ADMIN);
    let mut tiles: Vec<HomeTile> = Vec::new();
    if can_order {
        tiles.push(tile(
            "/admin/counter-entry?mode=dine_in",
            "Order entry (tables)",
            "Enter orders for a table — they join the table's session.",
            "tables",
            true,
        ));
        tiles.push(tile(
            "/admin/counter-entry?mode=takeout",
            "Order entry (counter)",
            "Enter takeout orders at the counter.",
            "counter",
            false,
        ));
    }
    tiles.push(tile(
        "/admin/orders",
        "Orders",
        "Work the orders board: advance, cancel and refund.",
        "orders",
        false,
    ));
    if can_order {
        tiles.push(tile(
            "/admin/counter-entry/drafts",
            "Held receipts",
            "Receipts parked at the register, ready to recall.",
            "held",
            false,
        ));
    }
    tiles.push(tile(
        "/admin/tables",
        "Tables & QR",
        "Dining tables, their QR codes and live sessions.",
        "tables_qr",
        false,
    ));
    tiles.push(tile(
        "/admin/billing",
        "Billing",
        "Freeze bills and take payment.",
        "billing",
        false,
    ));
    if can_register_admin {
        tiles.push(tile(
            "/admin/register/cash",
            "Register cash",
            "Float, cash in and out, and the drawer.",
            "cash",
            false,
        ));
        tiles.push(tile(
            "/admin/register/closing",
            "Checks & closing",
            "Run the register check and close the day.",
            "closing",
            false,
        ));
    }
    tiles.push(tile(
        "/admin/reports",
        "Sales reports",
        "Sales by day, item and category.",
        "reports",
        false,
    ));
    tiles.push(tile(
        "/admin/items",
        "Products",
        "Menu items, prices, options and sold-out.",
        "products",
        false,
    ));
    tiles.push(tile(
        "/admin/categories",
        "Categories",
        "Menu categories and their order.",
        "categories",
        false,
    ));
    if can_settings {
        tiles.push(tile(
            "/admin/staff",
            "Staff",
            "Staff accounts and their permissions.",
            "staff",
            false,
        ));
        tiles.push(tile(
            "/admin/printers",
            "Printer settings",
            "Kitchen and receipt printers.",
            "printer",
            false,
        ));
    }
    tiles.push(tile(
        "/admin/content/shop",
        "Shop settings",
        "Shop profile, hours and tax settings.",
        "shop",
        false,
    ));
    render(DashboardTemplate {
        asset_version: crate::asset_fingerprint().to_string(),
        can_counter_entry: can_order,
        can_settings,
        staff_name: staff.display_name,
        nav: "dashboard",
        tiles,
        today_text: crate::models::jst::jst_today()
            .format("%A, %B %-d, %Y")
            .to_string(),
    })
}
