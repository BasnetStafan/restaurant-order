//! Template structs for the bulk menu operations and CSV
//! transfer pages (W5).

use askama::Template;

use crate::services::menu_bulk::ImportLineError;
use crate::validation::FieldError;
use crate::views::staff::items::SelectOption;

/// One price change row of the bulk preview.
#[derive(Debug, Clone)]
pub struct PriceChangeView {
    /// Item name.
    pub name: String,
    /// Current price, formatted.
    pub old_price: String,
    /// Adjusted price, formatted.
    pub new_price: String,
}

/// The bulk preview block: what the apply would do.
#[derive(Debug, Clone)]
pub struct BulkPreviewView {
    /// Scope echo for the apply form ("" = whole branch).
    pub scope: String,
    /// Operation echo: activate / deactivate / price.
    pub op: String,
    /// Price mode echo.
    pub mode: String,
    /// Amount echo, as typed.
    pub amount: String,
    /// The prices this preview was computed from, for the
    /// apply form (price operation only).
    pub seen: String,
    /// Whether an apply was just refused because prices moved
    /// after the preview; this one shows the current prices.
    pub moved: bool,
    /// Operation summary line.
    pub summary: String,
    /// How many items the scope holds.
    pub count: usize,
    /// The first item names of the scope.
    pub names: Vec<String>,
    /// The first price changes (price operation only).
    pub price_changes: Vec<PriceChangeView>,
    /// Items the price math would take below zero.
    pub negative_count: usize,
    /// Lowest resulting price (price operation only),
    /// formatted; empty otherwise.
    pub lowest_price: String,
    /// Highest resulting price (price operation only),
    /// formatted; empty otherwise.
    pub highest_price: String,
    /// Whether the apply button is offered.
    pub can_apply: bool,
}

/// The bulk operations page: the form plus, after a
/// preview post, the preview block.
#[derive(Template)]
#[template(path = "staff/pages/menu_bulk.html")]
pub struct BulkTemplate {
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
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1).
    pub branch_id: i64,
    /// The active branches (W1).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// Scope options: the whole-menu blank plus categories.
    pub scope_options: Vec<SelectOption>,
    /// Scope echo ("" = whole branch).
    pub scope_value: String,
    /// Operation echo.
    pub op_value: String,
    /// Price mode echo.
    pub mode_value: String,
    /// Amount echo, as typed.
    pub amount_value: String,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// A completion notice (after an apply redirect).
    pub message: Option<String>,
    /// The preview block, after a preview post.
    pub preview: Option<BulkPreviewView>,
}

/// The CSV import upload page.
#[derive(Template)]
#[template(path = "staff/pages/menu_import.html")]
pub struct ImportTemplate {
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
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1).
    pub branch_id: i64,
    /// The active branches (W1).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// An upload refusal to show, when any.
    pub message: Option<String>,
}

/// The CSV import preview page: the stored report plus
/// the apply form.
#[derive(Template)]
#[template(path = "staff/pages/menu_import_preview.html")]
pub struct ImportPreviewTemplate {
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
    /// Sidebar section key for the layout's active nav state.
    pub nav: &'static str,
    /// The working branch (W1).
    pub branch_id: i64,
    /// The active branches (W1).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// The batch ID (the apply form's target).
    pub batch_id: i64,
    /// "Items" or "Categories", localized.
    pub kind_label: String,
    /// Rows that would create a record.
    pub new_count: usize,
    /// Rows that would update a record.
    pub update_count: usize,
    /// Every row error found.
    pub errors: Vec<ImportLineError>,
    /// Whether the batch was already applied.
    pub applied: bool,
    /// Whether the apply button is offered.
    pub can_apply: bool,
}

/// The bulk workspace as a fragment (the postback
/// build): the preview and apply posts answer this
/// region (the form plus the preview block).
#[derive(Template)]
#[template(path = "staff/parts/bulk_workspace.html")]
pub struct BulkWorkspaceTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// Scope options.
    pub scope_options: Vec<SelectOption>,
    /// Scope echo.
    pub scope_value: String,
    /// Operation echo.
    pub op_value: String,
    /// Price mode echo.
    pub mode_value: String,
    /// Amount echo, as typed.
    pub amount_value: String,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// A completion notice, when any.
    pub message: Option<String>,
    /// The preview block, after a preview post.
    pub preview: Option<BulkPreviewView>,
}

impl BulkWorkspaceTemplate {
    /// Builds the fragment from a built bulk page.
    pub fn from_page(page: &BulkTemplate) -> Self {
        Self {
            text: page.text.clone(),
            scope_options: page.scope_options.clone(),
            scope_value: page.scope_value.clone(),
            op_value: page.op_value.clone(),
            mode_value: page.mode_value.clone(),
            amount_value: page.amount_value.clone(),
            errors: page.errors.clone(),
            message: page.message.clone(),
            preview: page.preview.clone(),
        }
    }
}

/// The import preview body as a fragment (the postback
/// build): the apply post answers this region with the
/// batch's new state.
#[derive(Template)]
#[template(path = "staff/parts/import_preview_body.html")]
pub struct ImportPreviewBodyTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The batch ID (the apply form's target).
    pub batch_id: i64,
    /// Rows that would create a record.
    pub new_count: usize,
    /// Rows that would update a record.
    pub update_count: usize,
    /// Every row error found.
    pub errors: Vec<ImportLineError>,
    /// Whether the batch was already applied.
    pub applied: bool,
    /// Whether the apply button is offered.
    pub can_apply: bool,
}

impl ImportPreviewBodyTemplate {
    /// Builds the fragment from a built preview page.
    pub fn from_page(page: &ImportPreviewTemplate) -> Self {
        Self {
            text: page.text.clone(),
            batch_id: page.batch_id,
            new_count: page.new_count,
            update_count: page.update_count,
            errors: page.errors.clone(),
            applied: page.applied,
            can_apply: page.can_apply,
        }
    }
}
