//! Template structs for the staff option screens
//! (Phase D): the registry list, the registry group
//! editor, and an item's attachment page.

use askama::Template;

use crate::validation::FieldError;

/// One row of the registry list.
pub struct RegistryRow {
    /// Group ID (edit link target).
    pub id: i64,
    /// Registered name.
    pub name: String,
    /// English name, or "-" when unset.
    pub name_en: String,
    /// Its values, summarised ("普通 ±0 · 大盛り +￥100").
    pub values_summary: String,
    /// How many items the group is attached to.
    pub attachment_count: i64,
    /// The selection-rules summary (W5): "Single" or
    /// "Multi" with its limits when set.
    pub rules_label: String,
    /// Last update, as JST wall-clock text.
    pub updated_text: String,
}

/// The option registry list (/admin/options).
#[derive(Template)]
#[template(path = "staff/pages/options.html")]
pub struct OptionRegistryTemplate {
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
    /// All registered groups, in name order.
    pub rows: Vec<RegistryRow>,
    /// A refusal message (deleting an attached group).
    pub message: Option<String>,
    /// The registry name filter text (HTMX build).
    pub search_value: String,
}

/// The registry table fragment (HTMX build): swapped
/// into the list page on filter changes.
#[derive(Template)]
#[template(path = "staff/parts/options_rows.html")]
pub struct OptionsRowsTemplate {
    /// The staff text catalogue (UX-X7 empty states).
    pub text: crate::staff_text::StaffText,
    /// The filtered registry rows.
    pub rows: Vec<RegistryRow>,
}

/// One value row on the group editor: an edit form in place.
#[derive(Debug, Clone)]
pub struct ValueView {
    /// Value ID (form targets).
    pub id: i64,
    /// Registered name, or as typed on a refused save.
    pub name: String,
    /// English name; empty when unset.
    pub name_en: String,
    /// Price change in whole yen, as typed text.
    pub price_delta: String,
    /// Display order, as typed text.
    pub display_order: String,
    /// Whether guests can choose it.
    pub is_active: bool,
    /// The record's stamp when this row was built.
    pub stamp: i64,
    /// Why the last save of this row was refused.
    pub errors: Vec<String>,
}

/// The registry group create/edit form. On the edit page
/// it also carries the group's values and the add-value
/// form (group_id set); on the new page it is the bare
/// form (group_id None).
#[derive(Template)]
#[template(path = "staff/pages/option_edit.html")]
pub struct OptionGroupEditTemplate {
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
    /// Page heading: "New Option Group" or "Edit Option Group".
    pub heading: String,
    /// Form POST target.
    pub action: String,
    /// Whether to show the "saved" notice.
    pub saved: bool,
    /// Name field value.
    pub name: String,
    /// English name field value.
    pub name_en: String,
    /// The group being edited; None when creating.
    pub group_id: Option<i64>,
    /// The group's values (edit page only).
    pub values: Vec<ValueView>,
    /// A refusal message (guard outcomes), when any.
    pub message: Option<String>,
    /// The delete form target on the edit page; None when
    /// creating.
    pub delete_action: Option<String>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// Add-value form echo: the name as typed (U8 — a
    /// refused add re-renders with the typing intact).
    pub value_name: String,
    /// Add-value form echo: the English name as typed.
    pub value_name_en: String,
    /// Add-value form echo: the price delta as typed.
    pub value_price_delta: String,
    /// Add-value form echo: the display order as typed.
    pub value_display_order: String,
    /// The one-time form ticket the group edit form
    /// carries (empty on the create form).
    pub form_ticket: String,
    /// Selection rules (W5): the single-choice radio
    /// starts selected.
    pub kind_single: bool,
    /// Selection rules (W5): the multi-choice radio
    /// starts selected.
    pub kind_multi: bool,
    /// Minimum picks field value (W5), as typed.
    pub min_select: String,
    /// Maximum picks field value (W5), as typed.
    pub max_select: String,
}

/// One attached group on an item's options page.
#[derive(Debug, Clone)]
pub struct AttachedView {
    /// Group ID (form targets).
    pub group_id: i64,
    /// Registered name.
    pub name: String,
    /// English name, or "-" when unset.
    pub name_en: String,
    /// The group's values, summarised for the row.
    pub values_summary: String,
    /// Display order on this item.
    pub display_order: i32,
    /// Whether a pick in this group is required on the
    /// item (W5): the row's toggle reflects it.
    pub is_required: bool,
    /// The group's selection-kind label (W5), localized.
    pub kind_label: String,
    /// The required/optional label (W5), localized.
    pub required_label: String,
}

/// One unattached group in the attach picker.
#[derive(Debug, Clone)]
pub struct PickerView {
    /// Group ID (submitted value).
    pub id: i64,
    /// Picker label: name plus a value hint.
    pub label: String,
}

/// An item's options page (Phase D): the attached groups
/// with their order, plus the attach picker. Groups and
/// values themselves are edited in the registry.
#[derive(Template)]
#[template(path = "staff/pages/item_options.html")]
pub struct ItemOptionsTemplate {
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
    /// The item being edited.
    pub item_id: i64,
    /// The item's registered name (page heading context).
    pub item_name: String,
    /// The attached groups, in display order.
    pub attached: Vec<AttachedView>,
    /// The registry groups not yet attached (the picker).
    pub available: Vec<PickerView>,
    /// A refusal message (guard outcomes), when any.
    pub message: Option<String>,
    /// Validation errors from the last attempt.
    pub errors: Vec<FieldError>,
}

/// The item options page's body region (postback
/// conversion): the attached-groups table and the attach
/// form, swapped in place after an attach, detach,
/// reorder or required-toggle. The picker is part of the
/// region so it always reflects the current attachments.
#[derive(Template)]
#[template(path = "staff/parts/item_options_body.html")]
pub struct ItemOptionsBodyTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The item being edited.
    pub item_id: i64,
    /// The attached groups, in display order.
    pub attached: Vec<AttachedView>,
    /// The registry groups not yet attached (the picker).
    pub available: Vec<PickerView>,
    /// A refusal message (guard outcomes), when any.
    pub message: Option<String>,
    /// Validation errors from the last attempt.
    pub errors: Vec<FieldError>,
}

impl ItemOptionsBodyTemplate {
    /// Builds the body fragment's view from a built
    /// item options page.
    pub fn from_page(t: &ItemOptionsTemplate) -> Self {
        Self {
            text: t.text.clone(),
            item_id: t.item_id,
            attached: t.attached.clone(),
            available: t.available.clone(),
            message: t.message.clone(),
            errors: t.errors.clone(),
        }
    }
}

/// The group editor's values region (postback
/// conversion): the values table and the add-value form,
/// swapped in place after a value is added or deleted.
#[derive(Template)]
#[template(path = "staff/parts/option_values.html")]
pub struct OptionValuesTemplate {
    /// The group being edited (form targets).
    pub gid: i64,
    /// The group's values.
    pub values: Vec<ValueView>,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// Add-value form echo: the name as typed.
    pub value_name: String,
    /// Add-value form echo: the English name as typed.
    pub value_name_en: String,
    /// Add-value form echo: the price delta as typed.
    pub value_price_delta: String,
    /// Add-value form echo: the display order as typed.
    pub value_display_order: String,
    /// The resolved staff strings (DV-16).
    pub text: crate::staff_text::StaffText,
}

impl OptionValuesTemplate {
    /// Builds the values fragment's view from a built
    /// group editor page.
    pub fn from_edit(t: &OptionGroupEditTemplate) -> Self {
        Self {
            text: t.text.clone(),
            gid: t.group_id.unwrap_or_default(),
            values: t.values.clone(),
            errors: t.errors.clone(),
            value_name: t.value_name.clone(),
            value_name_en: t.value_name_en.clone(),
            value_price_delta: t.value_price_delta.clone(),
            value_display_order: t.value_display_order.clone(),
        }
    }
}

/// The group editor's form region (postback conversion):
/// the group form alone, swapped in place after a save
/// so the fresh form ticket lands without a reload.
#[derive(Template)]
#[template(path = "staff/parts/option_form.html")]
pub struct OptionFormTemplate {
    /// The resolved staff strings.
    pub text: crate::staff_text::StaffText,
    /// The group being edited; None on the create form,
    /// whose post stays a plain navigation to the new
    /// group's editor (the fragment's hx attributes
    /// render only when this is set).
    pub group_id: Option<i64>,
    /// Form POST target.
    pub action: String,
    /// Name field value.
    pub name: String,
    /// English name field value.
    pub name_en: String,
    /// Per-field validation errors.
    pub errors: Vec<FieldError>,
    /// A refusal message (guard outcomes), when any.
    pub message: Option<String>,
    /// The one-time form ticket the group edit form
    /// carries (empty on the create form).
    pub form_ticket: String,
    /// Selection rules: the single-choice radio
    /// starts selected.
    pub kind_single: bool,
    /// Selection rules: the multi-choice radio
    /// starts selected.
    pub kind_multi: bool,
    /// Minimum picks field value, as typed.
    pub min_select: String,
    /// Maximum picks field value, as typed.
    pub max_select: String,
}

impl OptionFormTemplate {
    /// Builds the form fragment's view from a built
    /// group editor page.
    pub fn from_edit(t: &OptionGroupEditTemplate) -> Self {
        Self {
            text: t.text.clone(),
            group_id: t.group_id,
            action: t.action.clone(),
            name: t.name.clone(),
            name_en: t.name_en.clone(),
            errors: t.errors.clone(),
            message: t.message.clone(),
            form_ticket: t.form_ticket.clone(),
            kind_single: t.kind_single,
            kind_multi: t.kind_multi,
            min_select: t.min_select.clone(),
            max_select: t.max_select.clone(),
        }
    }
}
