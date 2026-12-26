//! Staff account administration (Phase E): register,
//! edit, reset passwords, activate/deactivate — the EC
//! admin-account pattern at restaurant scope: an active
//! flag, a stored grant set, named role presets over
//! that set (W2), and lockout guards so the shop can
//! never sign itself out of its own admin.

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::staff::RoleDef;
use crate::repositories::staff_repository;
use crate::services::password::hash_password_async;
use crate::validation::FieldError;

/// The shortest password a staff account may carry — the
/// same floor the bootstrap owner was created under.
const MIN_PASSWORD_CHARS: usize = 12;

/// The register form.
#[derive(Debug, Deserialize)]
pub struct StaffCreateForm {
    /// Display name.
    pub display_name: String,
    /// Login email.
    pub email: String,
    /// Initial password (12+ characters).
    pub password: String,
    /// The named role the save applies (W2): a catalogue
    /// role key, or empty/absent for Custom. When a role
    /// is chosen its bundle replaces the ticked
    /// checkboxes wholesale (see `effective_permissions`).
    pub role: Option<String>,
    /// The counter-entry checkbox (`perm_<key>` per
    /// permission, the EC account form's shape: one
    /// field per grant, since serde_urlencoded cannot
    /// collect repeated keys into a Vec).
    pub perm_order_update: Option<String>,
    /// The settings-pages checkbox.
    pub perm_settings: Option<String>,
    /// The register-admin checkbox (register programme
    /// section 4.3).
    pub perm_register_admin: Option<String>,
    /// The billing checkbox (W2).
    pub perm_billing: Option<String>,
    /// The orders-board checkbox (W2).
    pub perm_orders: Option<String>,
    /// The kitchen checkbox (W2).
    pub perm_kitchen: Option<String>,
    /// The service checkbox (W2).
    pub perm_service: Option<String>,
    /// The menu-management checkbox (W2).
    pub perm_menu: Option<String>,
    /// The tables checkbox (W2).
    pub perm_tables: Option<String>,
    /// The shop-content checkbox (W2).
    pub perm_content: Option<String>,
    /// The sales-reports checkbox (W2).
    pub perm_reports: Option<String>,
    /// The home-branch select (W1): the branch a fresh
    /// sign-in starts in. A select on BOTH account forms
    /// (CR-20 discipline), since the edit save writes it
    /// with the rest of the account.
    pub home_branch_id: Option<String>,
    /// Every other field, among them the additional-branch
    /// checkboxes `extra_branch_<id>` (DV-4): one field per
    /// branch, since serde_urlencoded cannot collect repeated
    /// keys into a Vec.
    #[serde(flatten)]
    pub extra: std::collections::HashMap<String, String>,
}

/// Collects the ticked permission keys from the
/// checkbox fields, in catalogue order. One body for
/// the two account forms (CR-21): a new permission is
/// a catalogue row, a checkbox field on both forms, and
/// a line in each form's field list — never in one form
/// only, because the edit save replaces the stored set
/// wholesale from what its form carries (see
/// `update_staff`).
fn ticked_permissions(fields: [(&Option<String>, &str); 11]) -> Vec<String> {
    fields
        .into_iter()
        .filter(|(field, _)| field.is_some())
        .map(|(_, key)| key.to_string())
        .collect()
}

/// The permission set a save stores: a chosen role's
/// bundle when the role field names a catalogue role,
/// otherwise the ticked checkboxes. The role is a
/// preset applied at save time — the stored set stays
/// the only input to the request-time checks, so what
/// the form shows (the edit page re-renders from this
/// same value) is exactly what gets enforced.
fn effective_permissions(role: &Option<String>, ticked: Vec<String>) -> Vec<String> {
    match role.as_deref().map(str::trim) {
        Some(key) if !key.is_empty() => match crate::models::staff::role_def(key) {
            Some(def) => def.permissions.iter().map(|k| (*k).to_string()).collect(),
            None => ticked,
        },
        _ => ticked,
    }
}

/// Validates the submitted role field: a catalogue role
/// key, or None for Custom (empty/absent). An unknown
/// key is a field error — a crafted post cannot store a
/// role the form never offered.
fn chosen_role(raw: &Option<String>) -> Result<Option<&'static RoleDef>, AppError> {
    match raw.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(key) => crate::models::staff::role_def(key)
            .map(Some)
            .ok_or_else(|| {
                AppError::Validation(vec![FieldError::new(
                    "role",
                    crate::staff_text::current().msg_choose_a_valid_role,
                )])
            }),
    }
}

impl StaffCreateForm {
    /// The permission set a save with this form stores
    /// (the role bundle when a role is chosen).
    pub fn permissions(&self) -> Vec<String> {
        effective_permissions(
            &self.role,
            ticked_permissions([
                (
                    &self.perm_order_update,
                    crate::models::staff::PERMISSION_ORDER_UPDATE,
                ),
                (
                    &self.perm_settings,
                    crate::models::staff::PERMISSION_SETTINGS,
                ),
                (
                    &self.perm_register_admin,
                    crate::models::staff::PERMISSION_REGISTER_ADMIN,
                ),
                (&self.perm_billing, crate::models::staff::PERMISSION_BILLING),
                (&self.perm_orders, crate::models::staff::PERMISSION_ORDERS),
                (&self.perm_kitchen, crate::models::staff::PERMISSION_KITCHEN),
                (&self.perm_service, crate::models::staff::PERMISSION_SERVICE),
                (&self.perm_menu, crate::models::staff::PERMISSION_MENU),
                (&self.perm_tables, crate::models::staff::PERMISSION_TABLES),
                (&self.perm_content, crate::models::staff::PERMISSION_CONTENT),
                (&self.perm_reports, crate::models::staff::PERMISSION_REPORTS),
            ]),
        )
    }
}

/// The edit form: profile fields, an optional new
/// password (blank keeps the current one) and the active
/// flag.
#[derive(Debug, Deserialize)]
pub struct StaffEditForm {
    /// The one-time form ticket
    /// (docs/LOCKING_INVENTORY.md).
    #[serde(default)]
    pub form_ticket: String,
    /// Display name.
    pub display_name: String,
    /// Login email.
    pub email: String,
    /// New password; blank keeps the current one.
    pub password: String,
    /// Active checkbox ("1" when ticked).
    pub is_active: Option<String>,
    /// The named role the save applies (W2; see the
    /// create form).
    pub role: Option<String>,
    /// The counter-entry checkbox (see the create form).
    pub perm_order_update: Option<String>,
    /// The settings-pages checkbox.
    pub perm_settings: Option<String>,
    /// The register-admin checkbox (see the create form).
    /// This field is load-bearing (CR-20): without it the
    /// edit save would wipe a register_admin grant on any
    /// account edit.
    pub perm_register_admin: Option<String>,
    /// The billing checkbox (W2; CR-20 like the rest).
    pub perm_billing: Option<String>,
    /// The orders-board checkbox (W2).
    pub perm_orders: Option<String>,
    /// The kitchen checkbox (W2).
    pub perm_kitchen: Option<String>,
    /// The service checkbox (W2).
    pub perm_service: Option<String>,
    /// The menu-management checkbox (W2).
    pub perm_menu: Option<String>,
    /// The tables checkbox (W2).
    pub perm_tables: Option<String>,
    /// The shop-content checkbox (W2).
    pub perm_content: Option<String>,
    /// The sales-reports checkbox (W2).
    pub perm_reports: Option<String>,
    /// The account's language (PD-33): 'en' / 'ja'; absent
    /// or any other value keeps the stored preference.
    #[serde(default)]
    pub lang: Option<String>,
    /// The home-branch select (W1; see the create form).
    pub home_branch_id: Option<String>,
    /// Every other field, among them the additional-branch
    /// checkboxes `extra_branch_<id>` (DV-4): one field per
    /// branch, since serde_urlencoded cannot collect repeated
    /// keys into a Vec.
    #[serde(flatten)]
    pub extra: std::collections::HashMap<String, String>,
}

impl StaffEditForm {
    /// The permission set a save with this form stores
    /// (the role bundle when a role is chosen).
    pub fn permissions(&self) -> Vec<String> {
        effective_permissions(
            &self.role,
            ticked_permissions([
                (
                    &self.perm_order_update,
                    crate::models::staff::PERMISSION_ORDER_UPDATE,
                ),
                (
                    &self.perm_settings,
                    crate::models::staff::PERMISSION_SETTINGS,
                ),
                (
                    &self.perm_register_admin,
                    crate::models::staff::PERMISSION_REGISTER_ADMIN,
                ),
                (&self.perm_billing, crate::models::staff::PERMISSION_BILLING),
                (&self.perm_orders, crate::models::staff::PERMISSION_ORDERS),
                (&self.perm_kitchen, crate::models::staff::PERMISSION_KITCHEN),
                (&self.perm_service, crate::models::staff::PERMISSION_SERVICE),
                (&self.perm_menu, crate::models::staff::PERMISSION_MENU),
                (&self.perm_tables, crate::models::staff::PERMISSION_TABLES),
                (&self.perm_content, crate::models::staff::PERMISSION_CONTENT),
                (&self.perm_reports, crate::models::staff::PERMISSION_REPORTS),
            ]),
        )
    }
}

/// The additional branches a save stores (DV-4): the ticked
/// `extra_branch_<id>` boxes when the role is Administrator,
/// none for any other role. The home branch is never stored
/// as an extra; unknown branch IDs are dropped by the insert.
fn extra_branches(
    role: Option<&'static RoleDef>,
    extra: &std::collections::HashMap<String, String>,
    home_branch_id: i64,
) -> Vec<i64> {
    if role.map(|def| def.key) != Some(crate::models::staff::ROLE_ADMINISTRATOR) {
        return Vec::new();
    }
    let mut ids: Vec<i64> = submitted_extra_branches(extra)
        .into_iter()
        .filter(|id| *id != home_branch_id)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// The ticked `extra_branch_<id>` boxes of a submitted form,
/// whatever the role: a refused save re-renders them as the
/// admin left them (DV-4).
pub fn submitted_extra_branches(extra: &std::collections::HashMap<String, String>) -> Vec<i64> {
    extra
        .keys()
        .filter_map(|key| key.strip_prefix("extra_branch_"))
        .filter_map(|id| id.parse().ok())
        .collect()
}

/// Keeps only the catalogue's known permission keys:
/// a crafted form post cannot invent a grant the
/// account form never offered. A preset-only key
/// (`qr_reset`, UQ5-9) is kept only when the chosen
/// role's bundle carries it, so neither Custom nor a
/// crafted tick can hold it.
fn sanitise_permissions(submitted: &[String], role: Option<&RoleDef>) -> Vec<String> {
    let preset_only = crate::models::staff::PRESET_ONLY_PERMISSIONS
        .iter()
        .copied()
        .filter(|key| role.is_some_and(|def| def.permissions.contains(key)));
    crate::models::staff::ALL_PERMISSIONS
        .iter()
        .map(|(key, _)| *key)
        .chain(preset_only)
        .filter(|key| submitted.iter().any(|p| p == key))
        .map(str::to_string)
        .collect()
}

/// The validated, storable account values.
struct AccountValues {
    /// Display name, trimmed.
    display_name: String,
    /// Email, trimmed and lowercased (the stored form).
    email: String,
}

/// Validates the shared profile fields, including email
/// uniqueness against every OTHER account.
async fn account_values(
    pool: &PgPool,
    display_name: &str,
    email: &str,
    editing_id: Option<i64>,
) -> Result<AccountValues, AppError> {
    let mut errors = Vec::new();
    let display_name = display_name.trim().to_string();
    if display_name.is_empty() {
        errors.push(FieldError::new(
            "display_name",
            crate::staff_text::current().msg_display_name_is_required,
        ));
    } else if display_name.chars().count() > 100 {
        errors.push(FieldError::new(
            "display_name",
            crate::staff_text::current().msg_display_name_must_be_100,
        ));
    }
    let email = email.trim().to_lowercase();
    if email.is_empty() {
        errors.push(FieldError::new(
            "email",
            crate::staff_text::current().msg_email_is_required,
        ));
    } else if email.chars().count() > 200 || !email.contains('@') || !email.contains('.') {
        errors.push(FieldError::new(
            "email",
            crate::staff_text::current().msg_enter_a_valid_email_address,
        ));
    }
    if errors.is_empty() && staff_repository::email_taken(pool, &email, editing_id).await? {
        errors.push(FieldError::new(
            "email",
            crate::staff_text::current().msg_another_staff_account_already_uses,
        ));
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    Ok(AccountValues {
        display_name,
        email,
    })
}

/// Parses and validates a submitted home-branch value:
/// it must name an existing ACTIVE branch (W1). An
/// absent field falls back to the shop's default branch;
/// only a new account takes that fallback (the create
/// form has no home select), an edit keeps the current
/// home instead.
async fn home_branch_value(pool: &PgPool, raw: Option<&str>) -> Result<i64, AppError> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return crate::repositories::branch_repository::default_branch_id(pool).await;
    };
    let parsed: i64 = raw.parse().map_err(|_| {
        AppError::Validation(vec![FieldError::new(
            "home_branch_id",
            crate::staff_text::current().msg_choose_the_account_s_home,
        )])
    })?;
    if crate::repositories::branch_repository::is_active(pool, parsed).await? {
        Ok(parsed)
    } else {
        Err(AppError::Validation(vec![FieldError::new(
            "home_branch_id",
            crate::staff_text::current().msg_choose_the_account_s_home,
        )]))
    }
}

/// Validates a password field into a fresh hash.
async fn password_hash(raw: &str) -> Result<String, AppError> {
    if raw.chars().count() < MIN_PASSWORD_CHARS {
        return Err(AppError::Validation(vec![FieldError::new(
            "password",
            crate::staff_text::current().msg_password_must_be_at_least,
        )]));
    }
    hash_password_async(raw.to_string()).await
}

/// Registers one staff account (active by default);
/// returns its new ID.
pub async fn create_staff(
    pool: &PgPool,
    form: &StaffCreateForm,
    acting_staff_id: i64,
) -> Result<i64, AppError> {
    let values = account_values(pool, &form.display_name, &form.email, None).await?;
    let role = chosen_role(&form.role)?;
    let hash = password_hash(&form.password).await?;
    let home_branch_id = home_branch_value(pool, form.home_branch_id.as_deref()).await?;
    let branches = extra_branches(role, &form.extra, home_branch_id);
    // The account and its branch assignments land in one
    // transaction (DV-4).
    let mut tx = pool.begin().await?;
    let id = staff_repository::insert_staff(
        &mut *tx,
        &values.email,
        &hash,
        &values.display_name,
        Some(acting_staff_id),
        &sanitise_permissions(&form.permissions(), role),
        home_branch_id,
        role.map(|def| def.key),
    )
    .await?;
    staff_repository::replace_assigned_branches_in_tx(&mut tx, id, &branches).await?;
    tx.commit().await?;
    Ok(id)
}

/// What an edit did, for the audit trail.
pub struct EditOutcome {
    /// The password was reset.
    pub password_reset: bool,
    /// The active flag flipped on.
    pub activated: bool,
    /// The active flag flipped off.
    pub deactivated: bool,
    /// The granted permission set changed.
    pub permissions_changed: bool,
    /// The stored role changed (W2).
    pub role_changed: bool,
    /// The assigned additional branches changed (DV-4).
    pub branches_changed: bool,
    /// The account's language changed (PD-33).
    pub lang_changed: bool,
}

/// Applies one edit form to an account, enforcing the
/// lockout guards: nobody deactivates their OWN account,
/// the LAST active account cannot be deactivated, and
/// the last active settings holder cannot lose the
/// settings permission (W2 — by unticking it, by a role
/// whose bundle lacks it, or by deactivation). There is
/// deliberately no delete path — accounts are retired
/// by deactivation, so the bootstrap owner can never be
/// removed outright either.
pub async fn update_staff(
    pool: &PgPool,
    target_id: i64,
    form: &StaffEditForm,
    acting_staff_id: i64,
    expected: Option<i64>,
) -> Result<EditOutcome, AppError> {
    let target = staff_repository::find_identity_by_id(pool, target_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let values = account_values(pool, &form.display_name, &form.email, Some(target_id)).await?;
    let role = chosen_role(&form.role)?;
    let want_active = form.is_active.is_some();
    let mut outcome = EditOutcome {
        password_reset: false,
        activated: want_active && !target.is_active,
        deactivated: !want_active && target.is_active,
        permissions_changed: false,
        role_changed: false,
        branches_changed: false,
        lang_changed: false,
    };
    if outcome.deactivated {
        if target_id == acting_staff_id {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_you_cannot_deactivate_your_own
                    .to_string(),
            ));
        }
        if staff_repository::count_active_staff(pool).await? <= 1 {
            return Err(AppError::Conflict(
                crate::staff_text::current()
                    .msg_the_last_active_staff_account
                    .to_string(),
            ));
        }
    }
    // The stored permission set is REPLACED wholesale
    // from this form (CR-20): the ticked checkboxes, or
    // the chosen role's bundle when a role is selected.
    // A catalogue key with no checkbox on BOTH account
    // forms would be wiped by any account edit, so the
    // catalogue, the two forms and this replacement must
    // grow together (see ALL_PERMISSIONS).
    let permissions = sanitise_permissions(&form.permissions(), role);
    let permissions_changed =
        permissions != staff_repository::find_permissions(pool, target_id).await?;
    outcome.permissions_changed = permissions_changed;
    outcome.role_changed = role.map(|def| def.key) != target.role.as_deref();
    // The last-settings guard (W2): account management
    // is itself settings-gated, so a save that strips
    // the final active holder — unticking the key,
    // applying a role without it, or deactivating the
    // holder — would lock the shop out of its own staff
    // administration. Refused before any hashing or
    // writing, like the deactivation guards above.
    let settings = crate::models::staff::PERMISSION_SETTINGS;
    let target_holds_settings = target.permissions.iter().any(|p| p == settings);
    let keeps_settings = permissions.iter().any(|p| p == settings);
    if target.is_active
        && target_holds_settings
        && (!want_active || !keeps_settings)
        && staff_repository::count_active_settings_holders_except(pool, target_id).await? == 0
    {
        return Err(AppError::Conflict(
            "At least one active account must keep the settings permission. \
             Grant it to another account first."
                .to_string(),
        ));
    }
    // The password is hashed BEFORE the gate (CR-03):
    // the Argon2 cost is never paid while the write
    // transaction is open, and a form that turns out
    // stale has caused no writes at all.
    let new_hash = if form.password.is_empty() {
        None
    } else {
        Some(password_hash(&form.password).await?)
    };
    // An edit that carries no home branch keeps the account's
    // current home: only a chosen branch moves it (never a silent
    // fall back to the default branch).
    let home_branch_id = match form
        .home_branch_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => home_branch_value(pool, Some(raw)).await?,
        None => target.home_branch_id,
    };

    // The whole write set lands in ONE transaction
    // (CR-03). The profile update is the form-ticket
    // gate: it runs first, inside the transaction, and
    // a stale stamp rolls everything back — the
    // password, the active flag and the permissions can
    // no longer be overwritten by a form whose profile
    // write was refused.
    let stamp = crate::services::form_ticket_service::expected_stamp(expected)?;
    let mut tx = pool.begin().await?;
    let rows = staff_repository::update_profile(
        &mut tx,
        target_id,
        &values.email,
        &values.display_name,
        acting_staff_id,
        stamp,
    )
    .await?;
    if rows == 0 && expected.is_some() {
        // Dropping the transaction rolls it back.
        return Err(crate::services::form_ticket_service::stale_conflict());
    }
    if let Some(hash) = &new_hash {
        staff_repository::update_password_hash(&mut tx, target_id, hash, acting_staff_id).await?;
        outcome.password_reset = true;
    }
    if want_active != target.is_active {
        staff_repository::set_active(&mut tx, target_id, want_active, acting_staff_id).await?;
    }
    if permissions_changed {
        staff_repository::update_permissions(&mut tx, target_id, &permissions, acting_staff_id)
            .await?;
    }
    if outcome.role_changed {
        staff_repository::update_role(&mut tx, target_id, role.map(|def| def.key), acting_staff_id)
            .await?;
    }
    if home_branch_id != target.home_branch_id {
        staff_repository::update_home_branch(&mut tx, target_id, home_branch_id, acting_staff_id)
            .await?;
    }
    // DV-4: the assignments are replaced wholesale from this
    // form (cleared for any role but Administrator).
    let branches = extra_branches(role, &form.extra, home_branch_id);
    outcome.branches_changed =
        staff_repository::replace_assigned_branches_in_tx(&mut tx, target_id, &branches).await?;
    // PD-33: the account's language, read at its next
    // sign-in. Only the two known values are stored.
    if let Some(lang) = form
        .lang
        .as_deref()
        .filter(|lang| matches!(*lang, "en" | "ja"))
        && target.lang.as_deref() != Some(lang)
    {
        staff_repository::set_lang_in_tx(&mut tx, target_id, lang).await?;
        outcome.lang_changed = true;
    }
    tx.commit().await?;
    Ok(outcome)
}

/// Changes the signed-in member's OWN password (W2):
/// the self-service counterpart of the admin reset on
/// the account form. The CURRENT password is the
/// credential — knowing it is what authorises the
/// change, so no permission gate applies; the new
/// password must clear the same 12-character floor,
/// match its confirmation, and differ from the current
/// one. The hash update runs through the same
/// repository write the admin reset uses.
pub async fn change_own_password(
    pool: &PgPool,
    staff_id: i64,
    current_password: &str,
    new_password: &str,
    confirmation: &str,
) -> Result<(), AppError> {
    let account = staff_repository::find_staff_auth_by_id(pool, staff_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let current_ok = crate::services::password::verify_password_async(
        current_password.to_string(),
        account.password_hash,
    )
    .await;
    if !current_ok {
        return Err(AppError::Validation(vec![FieldError::new(
            "current_password",
            crate::staff_text::current().msg_the_current_password_is_not,
        )]));
    }
    if new_password != confirmation {
        return Err(AppError::Validation(vec![FieldError::new(
            "password_confirm",
            crate::staff_text::current().msg_the_new_password_and_its,
        )]));
    }
    if new_password == current_password {
        return Err(AppError::Validation(vec![FieldError::new(
            "password",
            crate::staff_text::current().msg_the_new_password_must_differ,
        )]));
    }
    let hash = password_hash(new_password).await?;
    let mut tx = pool.begin().await?;
    staff_repository::update_password_hash(&mut tx, staff_id, &hash, staff_id).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod extra_branch_tests {
    use super::*;

    /// DV-4: the edit form's flattened extra fields parse,
    /// and only an Administrator keeps assignments.
    #[test]
    fn extra_branches_from_the_form() {
        let form: StaffEditForm = serde_urlencoded::from_str(
            "form_ticket=t&display_name=A&email=a%40example.com&password=&is_active=1\
             &role=administrator&home_branch_id=2&extra_branch_5=1&extra_branch_2=1\
             &extra_branch_x=1&extra_branch_9=1",
        )
        .expect("form parses");
        assert_eq!(form.home_branch_id.as_deref(), Some("2"));
        let admin = crate::models::staff::role_def("administrator");
        assert_eq!(extra_branches(admin, &form.extra, 2), vec![5, 9]);
        let cashier = crate::models::staff::role_def("cashier");
        assert!(extra_branches(cashier, &form.extra, 2).is_empty());
        assert!(extra_branches(None, &form.extra, 2).is_empty());
    }
}
