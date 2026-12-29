//! Template structs for the staff category pages.

use askama::Template;

use crate::validation::FieldError;

/// One colour of the fixed palette (reskin build), for
/// the registration screen's picker and swatches.
#[derive(Debug, Clone)]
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
#[derive(Debug, Clone)]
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
    /// Display order, as stored or as typed.
    pub display_order: String,
    /// Active (visible) checkbox state.
    pub is_active: bool,
    /// The version of the row this sheet shows, sent back
    /// with the save so a colleague's change in between is
    /// noticed; "" for an added row.
    pub was: String,
    /// Marked for deletion on the next save.
    pub delete_marked: bool,
    /// Why this row stopped the last save, when it did.
    pub error: Option<String>,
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
    /// Whether this sheet shows a refused save (the save is
    /// all-or-nothing; nothing was written). Each failing row
    /// carries its own message.
    pub refused: bool,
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

/// The category bulk sheet as a fragment (the postback
/// build): the one-save form answers this region, so the
/// operator's scroll position in a long sheet survives.
#[derive(Template)]
#[template(path = "staff/parts/categories_bulk.html")]
pub struct CategoryBulkTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// All categories, in hierarchy sequence.
    pub rows: Vec<CategoryBulkRow>,
    /// The palette, for the colour pickers.
    pub palette: Vec<PaletteColor>,
    /// Whether the "saved" notice shows.
    pub saved: bool,
    /// Whether this sheet shows a refused save.
    pub refused: bool,
}

impl CategoryBulkTemplate {
    /// Builds the fragment from a built list page.
    pub fn from_page(page: &CategoryListTemplate) -> Self {
        Self {
            text: page.text.clone(),
            rows: page.rows.clone(),
            palette: page.palette.clone(),
            saved: page.saved,
            refused: page.refused,
        }
    }
}

/// The category form as a fragment (the postback
/// build): the edit save answers this region.
#[derive(Template)]
#[template(path = "staff/parts/category_form.html")]
pub struct CategoryFormTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Name field value.
    pub name: String,
    /// English name field value.
    pub name_en: String,
    /// Short name field value.
    pub short_name: String,
    /// Category code field value.
    pub code: String,
    /// Colour select value.
    pub color_index: String,
    /// The palette, for the colour picker.
    pub palette: Vec<PaletteColor>,
    /// Display order field value, as typed.
    pub display_order: String,
    /// Active checkbox state.
    pub is_active: bool,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// The one-time form ticket.
    pub form_ticket: String,
    /// The stale-save explanation, when any.
    pub stale_message: Option<String>,
    /// Parent select options.
    pub parent_options: Vec<super::items::SelectOption>,
    /// Whether the category has subcategories.
    pub has_children: bool,
    /// The availability window section.
    pub window: super::WindowFormView,
}

impl CategoryFormTemplate {
    /// Builds the fragment from a built edit page.
    pub fn from_edit(page: &CategoryEditTemplate) -> Self {
        Self {
            text: page.text.clone(),
            action: page.action.clone(),
            saved: page.saved,
            name: page.name.clone(),
            name_en: page.name_en.clone(),
            short_name: page.short_name.clone(),
            code: page.code.clone(),
            color_index: page.color_index.clone(),
            palette: page.palette.clone(),
            display_order: page.display_order.clone(),
            is_active: page.is_active,
            errors: page.errors.clone(),
            form_ticket: page.form_ticket.clone(),
            stale_message: page.stale_message.clone(),
            parent_options: page.parent_options.clone(),
            has_children: page.has_children,
            window: page.window.clone(),
        }
    }
}
