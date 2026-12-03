//! Template structs for the staff category pages.

use askama::Template;

use crate::validation::FieldError;

/// One colour of the fixed palette (reskin build), for
/// the registration screen's picker and swatches.
pub struct PaletteColor {
    /// Palette index (the stored value).
    pub index: i32,
    /// CSS hex, for the swatch.
    pub hex: &'static str,
    /// The index as form text, for template comparisons
    /// (Askama compares strings cleanly).
    pub value: String,
}

/// The twelve picker colours, in palette order.
pub fn palette() -> Vec<PaletteColor> {
    crate::models::menu::CATEGORY_COLORS
        .iter()
        .enumerate()
        .map(|(index, hex)| PaletteColor {
            index: index as i32,
            hex,
            value: index.to_string(),
        })
        .collect()
}

/// One row of the category registration screen (reskin
/// build): every field the one-save form edits inline.
pub struct CategoryBulkRow {
    /// Row position in the submitted form (field names
    /// are indexed by it).
    pub index: usize,
    /// Category ID; 0 for the (JS-added) new-row template.
    pub id: i64,
    /// Registered name.
    pub name: String,
    /// English name, or "" when unset.
    pub name_en: String,
    /// Short name, or "" when unset.
    pub short_name: String,
    /// Category code, or "" when unset.
    pub code: String,
    /// Stored colour index; None = rotation (Auto).
    pub color_value: String,
    /// The colour this row renders with (stored or
    /// rotation), as a palette index.
    pub effective_color: usize,
    /// Display order.
    pub display_order: i32,
    /// Active (visible) checkbox state.
    pub is_active: bool,
    /// Hierarchy depth (W5): 0 top-level, 1 subcategory.
    pub depth: usize,
    /// Whether the category carries an availability
    /// window (W5): the row shows the Scheduled marker.
    pub scheduled: bool,
    /// The branch's system category: rendered read-only
    /// (no delete, no rename).
    pub is_system: bool,
}

/// The category registration screen (reskin build): all
/// of the branch's categories as editable rows under one
/// save, Airレジ-style.
#[derive(Template)]
#[template(path = "staff/pages/categories.html")]
pub struct CategoryListTemplate {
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
    /// Which gated sections the layout shows (W2).
    pub nav_access: super::NavAccess,
    /// Sidebar section key for the active nav state.
    pub nav: &'static str,
    /// The working branch (W1).
    pub branch_id: i64,
    /// The active branches (W1).
    pub branches: Vec<crate::models::branch::BranchOption>,
    /// All categories, in hierarchy sequence.
    pub rows: Vec<CategoryBulkRow>,
    /// The palette, for the colour pickers.
    pub palette: Vec<PaletteColor>,
    /// Whether the "saved" notice shows (after the PRG
    /// redirect back to this screen).
    pub saved: bool,
    /// Validation messages from a refused save (the save
    /// is all-or-nothing; nothing was written).
    pub errors: Vec<String>,
}

/// The category create/edit form. One struct for both: the
/// controller fills the values from the record (edit), from
/// the rejected submission (validation error) or blank (new),
/// so typed input is never lost.
#[derive(Template)]
#[template(path = "staff/pages/category_edit.html")]
pub struct CategoryEditTemplate {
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
    /// Page heading: "New Category" or "Edit Category".
    pub heading: String,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice (after the PRG
    /// redirect back to this page).
    pub saved: bool,
    /// Name field value.
    pub name: String,
    /// English name field value.
    pub name_en: String,
    /// Short name field value (reskin build).
    pub short_name: String,
    /// Category code field value (reskin build).
    pub code: String,
    /// Colour select value (reskin build): "" = Auto,
    /// else the palette index as text.
    pub color_index: String,
    /// The palette, for the colour picker (reskin build).
    pub palette: Vec<PaletteColor>,
    /// Display order field value, as typed.
    pub display_order: String,
    /// Active checkbox state.
    pub is_active: bool,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket the edit form carries
    /// (empty on the create form).
    pub form_ticket: String,
    /// The stale-save explanation, when the edit page
    /// was reached from a refused stale save.
    pub stale_message: Option<String>,
    /// Parent select options (W5): top-level categories
    /// only, the edited category itself excluded.
    pub parent_options: Vec<super::items::SelectOption>,
    /// Whether the category has subcategories (W5): the
    /// form then shows a note instead of the parent
    /// select — it cannot become a subcategory itself.
    pub has_children: bool,
    /// The availability window section (W5).
    pub window: super::WindowFormView,
}
