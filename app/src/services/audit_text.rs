//! Readable audit entries (UX-M8, page spec S-35): each
//! stored entry becomes one sentence in the staff member's
//! language, built from a catalogue template per action.
//!
//! Stored entries are never changed. Targets are resolved to
//! what staff recognise (an item name, a table label, an
//! order number) with one query per target kind for the
//! whole page. Details with a fixed form (payments,
//! discounts, refunds, float, cash in and out, check, close,
//! stock) are read into the sentence; any other detail is
//! shown as stored after "—". An action with no template
//! returns `None`, and the page falls back to the stored
//! code, target and detail, so a new action never breaks
//! the log.

use std::collections::HashMap;

use sqlx::PgPool;

use crate::error::AppError;
use crate::models::audit::AuditEntry;
use crate::pricing::display_price;
use crate::staff_text::StaffText;

/// Names and amounts for one page of entries, looked up in
/// one batch per target kind.
#[derive(Default)]
pub struct Targets {
    /// (target kind, id) to the name staff recognise.
    names: HashMap<(&'static str, i64), String>,
    /// Refund id to its amount in yen.
    refunds: HashMap<i64, i64>,
}

/// The kinds whose names are looked up, with the query that
/// returns (id, name) for a list of ids.
const NAME_QUERIES: &[(&str, &str)] = &[
    (
        "menu_item",
        "SELECT id, name FROM menu_items WHERE id = ANY($1)",
    ),
    (
        "menu_category",
        "SELECT id, name FROM menu_categories WHERE id = ANY($1)",
    ),
    (
        "dining_table",
        "SELECT id, label FROM dining_tables WHERE id = ANY($1)",
    ),
    (
        "table_session",
        "SELECT s.id, t.label FROM table_sessions s \
         JOIN dining_tables t ON t.id = s.table_id WHERE s.id = ANY($1)",
    ),
    (
        "staff",
        "SELECT id, display_name FROM staff WHERE id = ANY($1)",
    ),
    ("branch", "SELECT id, name FROM branches WHERE id = ANY($1)"),
    (
        "option_group",
        "SELECT id, name FROM option_groups WHERE id = ANY($1)",
    ),
    ("notice", "SELECT id, title FROM notices WHERE id = ANY($1)"),
    (
        "content_page",
        "SELECT id, title FROM content_pages WHERE id = ANY($1)",
    ),
    (
        "register_draft",
        "SELECT id, label FROM register_drafts WHERE id = ANY($1)",
    ),
    (
        "staff_call",
        "SELECT c.id, t.label FROM staff_calls c \
         JOIN table_sessions s ON s.id = c.table_session_id \
         JOIN dining_tables t ON t.id = s.table_id WHERE c.id = ANY($1)",
    ),
];

/// The number after a fixed prefix, e.g. 600 in "group 600".
fn number_after(detail: &str, prefix: &str) -> Option<i64> {
    let rest = detail.strip_prefix(prefix)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Looks up the names and refund amounts one page needs.
pub async fn resolve(pool: &PgPool, entries: &[AuditEntry]) -> Result<Targets, AppError> {
    let mut wanted: HashMap<&'static str, Vec<i64>> = HashMap::new();
    let mut refund_ids = Vec::new();
    for entry in entries {
        if let (Some(kind), Some(id)) = (entry.target_type.as_deref(), entry.target_id)
            && let Some((known, _)) = NAME_QUERIES.iter().find(|(k, _)| *k == kind)
        {
            wanted.entry(known).or_default().push(id);
        }
        let detail = entry.detail.as_deref().unwrap_or("");
        if entry.action.starts_with("menu_item_option.")
            && let Some(group) = number_after(detail, "group ")
        {
            wanted.entry("option_group").or_default().push(group);
        }
        if entry.action == "refund.return"
            && let Some(refund) = number_after(detail, "refund #")
        {
            refund_ids.push(refund);
        }
    }
    let mut targets = Targets::default();
    for (kind, sql) in NAME_QUERIES {
        let Some(ids) = wanted.get_mut(kind) else {
            continue;
        };
        ids.sort_unstable();
        ids.dedup();
        let rows = sqlx::query_as::<_, (i64, String)>(sql)
            .bind(&ids[..])
            .fetch_all(pool)
            .await?;
        for (id, name) in rows {
            targets.names.insert((kind, id), name);
        }
    }
    if !refund_ids.is_empty() {
        let rows = sqlx::query_as::<_, (i64, i64)>(
            "SELECT id, amount_yen FROM refunds WHERE id = ANY($1)",
        )
        .bind(&refund_ids[..])
        .fetch_all(pool)
        .await?;
        targets.refunds.extend(rows);
    }
    Ok(targets)
}

/// The stored detail, trimmed; empty when none.
fn detail_of(entry: &AuditEntry) -> &str {
    entry.detail.as_deref().map(str::trim).unwrap_or("")
}

/// A yen amount written as plain digits in a detail
/// ("2754"), shown as money; anything else as stored.
fn yen(raw: &str) -> String {
    raw.parse::<i64>()
        .map(display_price)
        .unwrap_or_else(|_| raw.to_string())
}

/// The phrase for a target: its kind and recognisable name,
/// or its kind and number when the record is gone.
fn phrase(
    text: &StaffText,
    targets: &Targets,
    kind: &str,
    id: Option<i64>,
    name: Option<&str>,
) -> String {
    let (named, numbered): (&str, &str) = match kind {
        "menu_item" => (text.audit_t_item, text.audit_t_item_id),
        "menu_category" => (text.audit_t_category, text.audit_t_category_id),
        "dining_table" => (text.audit_t_table, text.audit_t_table_id),
        "table_session" => (text.audit_t_bill, text.audit_t_bill_id),
        "staff" => (text.audit_t_staff, text.audit_t_staff_id),
        "branch" => (text.audit_t_branch, text.audit_t_branch_id),
        "option_group" => (text.audit_t_group, text.audit_t_group_id),
        "notice" => (text.audit_t_notice, text.audit_t_notice_id),
        "content_page" => (text.audit_t_page, text.audit_t_page_id),
        "register_draft" => (text.audit_t_held, text.audit_t_held_id),
        "staff_call" => (text.audit_t_call_table, text.audit_t_call),
        "order" => (text.audit_t_order, text.audit_t_order),
        "print_job" => (text.audit_t_print_job, text.audit_t_print_job),
        _ => ("", ""),
    };
    if named.is_empty() {
        return id.map(|id| format!("#{id}")).unwrap_or_default();
    }
    let looked_up = id.and_then(|id| {
        NAME_QUERIES
            .iter()
            .find(|(k, _)| *k == kind)
            .and_then(|(k, _)| targets.names.get(&(*k, id)))
    });
    match name
        .filter(|name| !name.is_empty())
        .or(looked_up.map(String::as_str))
    {
        Some(name) if !matches!(kind, "order" | "print_job") => text.fill1(named, name),
        _ => match id {
            Some(id) => text.fill1(numbered, id),
            None => String::new(),
        },
    }
}

/// "x -> y" split into its two sides.
fn arrow(detail: &str) -> Option<(&str, &str)> {
    let (from, to) = detail.split_once(" -> ")?;
    Some((from.trim(), to.trim()))
}

/// A payment detail: "cash 2754 tendered 3000 change 246"
/// or "card_external 2754". Returns (is cash, extra text).
fn payment(text: &StaffText, detail: &str) -> Option<(bool, String)> {
    let parts: Vec<&str> = detail.split_whitespace().collect();
    match parts.as_slice() {
        ["cash", amount, "tendered", tendered, "change", change] => Some((
            true,
            text.fill3(
                text.audit_pay_cash_detail,
                yen(amount),
                yen(tendered),
                yen(change),
            ),
        )),
        ["cash", amount] => Some((true, yen(amount))),
        ["card_external", amount] => Some((false, yen(amount))),
        _ => None,
    }
}

/// A discount detail after its scope word: "percent 10 -> 130
/// yen" or "yen 100 -> 100 yen". `None` for any other form.
fn discount(text: &StaffText, rest: &str) -> Option<String> {
    let (spec, result) = arrow(rest)?;
    let amount = result.strip_suffix(" yen")?;
    match spec.split_once(' ')? {
        ("percent", value) => Some(text.fill2(text.audit_percent_yen, value, yen(amount))),
        ("yen", _) => Some(yen(amount)),
        _ => None,
    }
}

/// The register summary detail: "close 2026-12-12: expected
/// ￥23,700, counted ￥23,700, difference ￥0". Returns (date,
/// figures text).
fn closing(text: &StaffText, detail: &str, word: &str) -> Option<(String, String)> {
    let rest = detail.strip_prefix(word)?.trim_start();
    let (date, figures) = rest.split_once(": ")?;
    let mut values = figures
        .split(", ")
        .map(|part| part.split_once(' ').map(|(_, v)| v));
    let expected = values.next()??;
    let counted = values.next()??;
    let difference = values.next()??;
    Some((
        date.to_string(),
        text.fill3(text.audit_figures, expected, counted, difference),
    ))
}

/// A stock detail: "set stock to 5 — reason", "added 3 (stock
/// now 8) — reason", "removed …", "wasted …".
fn stock(text: &StaffText, detail: &str) -> Option<String> {
    let (head, reason) = match detail.split_once(" — ") {
        Some((head, reason)) => (head, Some(reason)),
        None => (detail, None),
    };
    let change = if let Some(value) = head.strip_prefix("set stock to ") {
        text.fill1(text.audit_stock_set, value)
    } else {
        let (verb, rest) = head.split_once(' ')?;
        let (count, now) = rest.split_once(" (stock now ")?;
        let now = now.strip_suffix(')')?;
        let template = match verb {
            "added" => text.audit_stock_added,
            "removed" => text.audit_stock_removed,
            "wasted" => text.audit_stock_wasted,
            _ => return None,
        };
        text.fill2(template, count, now)
    };
    Some(match reason {
        Some(reason) => text.fill2(text.audit_with_detail, change, reason),
        None => change,
    })
}

/// The staff-change words of "profile updated; role updated".
fn staff_changes(text: &StaffText, detail: &str) -> String {
    detail
        .split("; ")
        .map(|part| match part {
            "profile updated" => text.audit_staff_profile.to_string(),
            "permissions updated" => text.audit_staff_permissions.to_string(),
            "role updated" => text.audit_staff_role.to_string(),
            "branches updated" => text.audit_staff_branches.to_string(),
            "language updated" => text.audit_staff_language.to_string(),
            "password reset" => text.audit_staff_password.to_string(),
            "activated" => text.audit_staff_activated.to_string(),
            "deactivated" => text.audit_staff_deactivated.to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join(text.audit_list_sep)
}

/// The leading count of "3 item(s)" or "percent 10 — 3 item(s)".
fn item_count(detail: &str) -> Option<&str> {
    let tail = detail.rsplit(" — ").next()?;
    tail.strip_suffix(" item(s)")
}

/// The sentence for one entry, or `None` when the action has
/// no template (or its detail is not in the expected form):
/// the caller then shows the stored code, target and detail.
pub fn sentence(text: &StaffText, targets: &Targets, entry: &AuditEntry) -> Option<String> {
    let who = entry.staff_name.as_deref().unwrap_or(text.audit_system);
    let detail = detail_of(entry);
    let kind = entry.target_type.as_deref().unwrap_or("");
    let id = entry.target_id;
    let target = || phrase(text, targets, kind, id, None);
    // The target named by the stored detail (create, update,
    // delete and rename store the name at the time).
    let named = || phrase(text, targets, kind, id, Some(detail));
    let plain = |template: &str, target: String| text.fill3(template, who, target, "");
    let with_stored = |sentence: String| {
        if detail.is_empty() {
            sentence
        } else {
            text.fill2(text.audit_with_detail, sentence, detail)
        }
    };
    let with_reason = |sentence: String, reason: &str| {
        if reason.trim().is_empty() {
            sentence
        } else {
            text.fill2(text.audit_with_detail, sentence, reason.trim())
        }
    };
    let s = match entry.action.as_str() {
        "billing.counter_payment" | "order.pickup_payment" => {
            let (cash, extra) = payment(text, detail)?;
            let template = if cash {
                text.audit_s_pay_cash
            } else {
                text.audit_s_pay_card
            };
            text.fill3(template, who, target(), extra)
        }
        "billing.discount" | "order.discount" => {
            if detail == "discount cleared" {
                plain(text.audit_s_bill_discount_cleared, target())
            } else if detail == "line discount cleared" {
                plain(text.audit_s_line_discount_cleared, String::new())
            } else if let Some(rest) = detail.strip_prefix("line ") {
                text.fill3(text.audit_s_line_discount, who, "", discount(text, rest)?)
            } else {
                let rest = detail.strip_prefix("bill ").unwrap_or(detail);
                text.fill3(
                    text.audit_s_bill_discount,
                    who,
                    target(),
                    discount(text, rest)?,
                )
            }
        }
        "billing.start" => plain(text.audit_s_billing_start, target()),
        "billing.unlock" => plain(text.audit_s_billing_unlock, target()),
        "billing.zero_close" => plain(text.audit_s_billing_zero_close, target()),
        "branch.create"
        | "content_page.create"
        | "menu_category.create"
        | "menu_item.create"
        | "notice.create"
        | "option_group.create"
        | "table.create" => plain(text.audit_s_added, named()),
        "branch.update"
        | "content_page.update"
        | "menu_category.update"
        | "menu_item.update"
        | "notice.update"
        | "option_group.update" => plain(text.audit_s_updated, named()),
        "content_page.delete"
        | "menu_category.delete"
        | "notice.delete"
        | "option_group.delete"
        | "table.delete" => plain(text.audit_s_deleted, named()),
        "branch.activate" | "table.activate" | "staff.activate" => {
            plain(text.audit_s_activated, target())
        }
        "branch.deactivate" | "table.deactivate" | "staff.deactivate" => {
            plain(text.audit_s_deactivated, target())
        }
        "branch.switch_refused" => plain(text.audit_s_switch_refused, target()),
        "call.expire" => plain(text.audit_s_call_expire, target()),
        "menu_item.tags" => {
            // added egg,wheat removed - checked yes
            let rest = detail.strip_prefix("added ")?;
            let (added, rest) = rest.split_once(" removed ")?;
            let (removed, checked) = rest.split_once(" checked ")?;
            let labels = |codes: &str| {
                codes
                    .split(',')
                    .filter(|code| !code.is_empty() && *code != "-")
                    .map(|code| text.tag_label(code))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut parts = Vec::new();
            if added != "-" {
                parts.push(text.audit_tags_added.replacen("{}", &labels(added), 1));
            }
            if removed != "-" {
                parts.push(text.audit_tags_removed.replacen("{}", &labels(removed), 1));
            }
            parts.push(
                if checked == "yes" {
                    text.audit_tags_checked
                } else {
                    text.audit_tags_unchecked
                }
                .to_string(),
            );
            text.fill3(text.audit_s_item_tags, who, target(), parts.join(" / "))
        }
        "counter_entry.custom_item" => {
            // custom 'NAME' 550 yen class reduced x1
            let rest = detail.strip_prefix("custom '")?;
            let (name, tail) = rest.rsplit_once("' ")?;
            let (price, tail) = tail.split_once(" yen class ")?;
            let quantity = tail.rsplit_once(" x")?.1;
            let extra = text.fill3(text.audit_custom_item, name, yen(price), quantity);
            text.fill3(text.audit_s_custom_item, who, "", extra)
        }
        "counter_entry.draft_delete" => plain(text.audit_s_draft_delete, target()),
        "counter_entry.hold" => plain(text.audit_s_hold, named()),
        "counter_entry.place" => {
            let template = match detail {
                "takeout (counter entry)" => text.audit_s_place_takeout,
                "takeout (counter entry, paid now)" => text.audit_s_place_takeout_paid,
                "dine-in (counter entry)" => text.audit_s_place_dine_in,
                _ => text.audit_s_place,
            };
            plain(template, target())
        }
        "day.rollover" => {
            let count = |label: &str| {
                detail
                    .split(", ")
                    .find_map(|part| part.strip_prefix(label))
                    .map(str::trim)
                    .unwrap_or("0")
                    .to_string()
            };
            text.fill3(
                text.audit_s_day_rollover,
                count("sessions closed "),
                count("calls expired "),
                count("held drafts "),
            )
        }
        "menu_csv.import" => {
            let (what, counts) = detail.split_once(": ")?;
            let (new, updated) = counts.split_once(" new, ")?;
            let updated = updated.strip_suffix(" updated")?;
            let template = match what {
                "items" => text.audit_s_csv_import_items,
                "categories" => text.audit_s_csv_import_categories,
                _ => return None,
            };
            text.fill3(template, who, new, updated)
        }
        "menu_item.bulk_activate" => {
            text.fill3(text.audit_s_bulk_activate, who, "", item_count(detail)?)
        }
        "menu_item.bulk_deactivate" => {
            text.fill3(text.audit_s_bulk_deactivate, who, "", item_count(detail)?)
        }
        "menu_item.bulk_price" => {
            let (spec, _) = detail.split_once(" — ")?;
            let change = match spec.split_once(' ')? {
                ("percent", value) => format!("{value}%"),
                ("yen", value) => yen(value),
                _ => return None,
            };
            text.fill3(text.audit_s_bulk_price, who, change, item_count(detail)?)
        }
        "menu_item.quick_register" => plain(text.audit_s_quick_register, named()),
        "menu_item.image" => plain(text.audit_s_image, target()),
        "menu_item.image_remove" => plain(text.audit_s_image_remove, target()),
        "menu_item_option.attach" | "menu_item_option.detach" | "menu_item_option.required" => {
            let group_id = number_after(detail, "group ")?;
            let group = phrase(text, targets, "option_group", Some(group_id), None);
            let template = match entry.action.as_str() {
                "menu_item_option.attach" => text.audit_s_option_attach,
                "menu_item_option.detach" => text.audit_s_option_detach,
                _ if detail.ends_with("required=true") => text.audit_s_option_required,
                _ => text.audit_s_option_optional,
            };
            text.fill3(template, who, target(), group)
        }
        "menu_item_option.reorder" => plain(text.audit_s_option_reorder, target()),
        "menu_item.sold_out" => match detail {
            "sold out" => plain(text.audit_s_sold_out, target()),
            "back on sale" => plain(text.audit_s_back_on_sale, target()),
            _ => return None,
        },
        "menu_item.stock_adjust" => text.fill3(
            text.audit_s_stock_adjust,
            who,
            target(),
            stock(text, detail)?,
        ),
        "option_value.create" => text.fill3(
            text.audit_s_value_create,
            who,
            target(),
            text.fill1(text.audit_quote, detail),
        ),
        "option_value.update" => text.fill3(
            text.audit_s_value_update,
            who,
            target(),
            text.fill1(text.audit_quote, detail),
        ),
        "option_value.delete" => plain(text.audit_s_value_delete, target()),
        "order.advance" => {
            let (_, to) = arrow(detail)?;
            text.fill3(
                text.audit_s_order_advance,
                who,
                target(),
                text.status_word(to),
            )
        }
        "order.cancel" => with_stored(plain(text.audit_s_order_cancel, target())),
        "order.line_cancel" => with_stored(plain(text.audit_s_order_line_cancel, target())),
        "order.comp" => {
            let reason = detail
                .split_once("): ")
                .map(|(_, reason)| reason)
                .unwrap_or("");
            with_reason(plain(text.audit_s_order_comp, target()), reason)
        }
        "order.priority" => match arrow(detail)?.1 {
            "urgent" => plain(text.audit_s_order_urgent, target()),
            "normal" => plain(text.audit_s_order_normal, target()),
            _ => return None,
        },
        "order.tax_kind" => {
            let to = detail.strip_prefix("line tax kind -> ")?;
            let to = to.split_whitespace().next()?;
            let word = match to {
                "eat_in" => text.audit_tax_eat_in,
                "takeout" => text.audit_tax_takeout,
                _ => return None,
            };
            text.fill3(text.audit_s_tax_kind, who, "", word)
        }
        "print.dismiss" => with_stored(plain(text.audit_s_print_dismiss, target())),
        "printers.save" => plain(text.audit_s_printers_save, String::new()),
        "print.reprint" => {
            let original = number_after(detail, "reprint of job #")?;
            text.fill3(
                text.audit_s_print_reprint,
                who,
                "",
                text.fill1(text.audit_t_print_job, original),
            )
        }
        "setup.not_applicable" | "setup.applicable" => {
            let step = detail.strip_prefix("setup step ")?.split(' ').next()?;
            let label = text.setup_step_label(step);
            if label.is_empty() {
                return None;
            }
            let template = if entry.action == "setup.not_applicable" {
                text.audit_s_setup_na
            } else {
                text.audit_s_setup_applicable
            };
            text.fill3(template, who, "", label)
        }
        "print.test" => {
            let station = if detail.starts_with("test print to the kitchen") {
                text.audit_station_kitchen
            } else if detail.starts_with("test print to the counter") {
                text.audit_station_counter
            } else {
                return None;
            };
            text.fill3(text.audit_s_print_test, who, "", station)
        }
        "refund.return" => {
            let refund = number_after(detail, "refund #")?;
            let reason = detail
                .split_once(": ")
                .map(|(_, reason)| reason)
                .unwrap_or("");
            let amount = match targets.refunds.get(&refund) {
                Some(amount) => display_price(*amount),
                None => format!("#{refund}"),
            };
            with_reason(
                text.fill3(text.audit_s_refund_return, who, target(), amount),
                reason,
            )
        }
        "refund.void" => {
            let reason = match detail.rsplit_once(" (") {
                Some((reason, tail)) if tail.ends_with("refund(s))") => reason,
                _ => detail,
            };
            with_reason(plain(text.audit_s_refund_void, target()), reason)
        }
        "register.cash_in" | "register.cash_out" => {
            let (amount, reason) = detail.split_once(" — ").unwrap_or((detail, ""));
            let template = if entry.action == "register.cash_in" {
                text.audit_s_cash_in
            } else {
                text.audit_s_cash_out
            };
            with_reason(text.fill3(template, who, "", amount), reason)
        }
        "register.check" => {
            let (date, figures) = closing(text, detail, "check")?;
            text.fill3(text.audit_s_register_check, who, date, figures)
        }
        "register.close_uncounted" => {
            let rest = detail.split_once(" on ")?.1;
            let (date, reason) = rest.split_once(" closed without a count: ")?;
            text.fill3(text.audit_s_close_uncounted, who, date, reason)
        }
        "register.close" => {
            let (date, figures) = closing(text, detail, "close")?;
            text.fill3(text.audit_s_register_close, who, date, figures)
        }
        "register.drawer_open" => plain(text.audit_s_drawer_open, String::new()),
        "register.float_set" => {
            let rest = detail.strip_prefix("float ")?;
            let (amount, date) = rest.split_once(" for ")?;
            text.fill3(text.audit_s_float_set, who, date, amount)
        }
        "register.report_print" => plain(text.audit_s_report_print, String::new()),
        "shop_profile.update" => plain(text.audit_s_shop_profile, String::new()),
        "shop_profile.takeout_on" => plain(text.audit_s_takeout_on, String::new()),
        "shop_profile.takeout_off" => plain(text.audit_s_takeout_off, String::new()),
        "staff.update" => text.fill3(
            text.audit_s_staff_update,
            who,
            target(),
            staff_changes(text, detail),
        ),
        "staff.password_reset" => plain(text.audit_s_password_reset, target()),
        "staff.create" => plain(text.audit_s_staff_create, target()),
        "staff.login" => plain(text.audit_s_login, String::new()),
        "staff.logout" => plain(text.audit_s_logout, String::new()),
        "staff.login_failed" => text.fill3(text.audit_s_login_failed, who, "", detail),
        "staff.password_change" => plain(text.audit_s_password_change, String::new()),
        "staff.session_revoke" => plain(text.audit_s_session_revoke, target()),
        "staff_call.resolve" => plain(text.audit_s_call_resolve, target()),
        "table.rename" => text.fill3(
            text.audit_s_table_rename,
            who,
            "",
            text.fill1(text.audit_quote, detail),
        ),
        "table.phone_remove" => text.fill3(text.audit_s_phone_remove, who, target(), detail),
        "table.phone_reset" => plain(text.audit_s_phones_reset, target()),
        "table.token_regenerate" => plain(text.audit_s_token_regenerate, target()),
        "tables.regenerate_all" => text.fill3(text.audit_s_regen_all, who, "", detail),
        // The detail reads "2 to counter".
        "tables.print_qr" => text.fill3(
            text.audit_s_print_qr,
            who,
            "",
            detail.split(' ').next().unwrap_or_default(),
        ),
        "tables.regenerate_all_refused" => plain(text.audit_s_regen_all_refused, target()),
        _ => return None,
    };
    Some(s)
}

/// The small second line under a sentence: the stored action
/// code and target, for support.
pub fn code_line(entry: &AuditEntry) -> String {
    match (entry.target_type.as_deref(), entry.target_id) {
        (Some(kind), Some(id)) => format!("{} · {kind} #{id}", entry.action),
        (Some(kind), None) => format!("{} · {kind}", entry.action),
        _ => entry.action.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::staff_text::{Locale, texts};

    fn entry(action: &str, kind: Option<&str>, id: Option<i64>, detail: &str) -> AuditEntry {
        AuditEntry {
            id: 1,
            staff_id: Some(1),
            staff_name: Some("Sato".to_string()),
            action: action.to_string(),
            target_type: kind.map(str::to_string),
            target_id: id,
            detail: Some(detail.to_string()),
            created_at: chrono::Utc::now(),
        }
    }

    fn targets() -> Targets {
        let mut t = Targets::default();
        t.names.insert(("table_session", 812), "5".to_string());
        t.names.insert(("menu_item", 3), "Lassi".to_string());
        t.refunds.insert(287, 1100);
        t
    }

    #[test]
    fn cash_payment_reads_as_one_sentence() {
        let en = texts(Locale::En);
        let e = entry(
            "billing.counter_payment",
            Some("table_session"),
            Some(812),
            "cash 2754 tendered 3000 change 246",
        );
        let s = sentence(&en, &targets(), &e).unwrap();
        assert!(
            s.starts_with("Sato took a cash payment on the bill of Table 5 — "),
            "{s}"
        );
        assert!(
            s.contains("2,754") && s.contains("3,000") && s.contains("246"),
            "{s}"
        );
        let ja = texts(Locale::Ja);
        let s = sentence(&ja, &targets(), &e).unwrap();
        assert!(
            s.starts_with("Satoがテーブル 5 の伝票で現金の支払いを受けました"),
            "{s}"
        );
    }

    #[test]
    fn deleted_target_shows_kind_and_number() {
        let en = texts(Locale::En);
        let e = entry("menu_item.image", Some("menu_item"), Some(99), "x.jpg");
        assert_eq!(
            sentence(&en, &targets(), &e).unwrap(),
            "Sato uploaded a photo for item #99"
        );
        let e = entry("menu_item.image", Some("menu_item"), Some(3), "x.jpg");
        assert_eq!(
            sentence(&en, &targets(), &e).unwrap(),
            "Sato uploaded a photo for item “Lassi”"
        );
    }

    #[test]
    fn money_details_are_read() {
        let en = texts(Locale::En);
        let t = targets();
        let refund = entry(
            "refund.return",
            Some("table_session"),
            Some(812),
            "refund #287: wrong dish",
        );
        let s = sentence(&en, &t, &refund).unwrap();
        assert!(s.contains("1,100") && s.ends_with("— wrong dish"), "{s}");
        let close = entry(
            "register.close",
            Some("register"),
            None,
            "close 2026-12-12: expected ￥23,700, counted ￥23,700, difference ￥0",
        );
        let s = sentence(&en, &t, &close).unwrap();
        assert_eq!(
            s,
            "Sato closed the day (Z) for 2026-12-12 — expected ￥23,700, counted ￥23,700, difference ￥0"
        );
        let discount = entry(
            "billing.discount",
            Some("table_session"),
            Some(812),
            "percent 10 -> 130 yen",
        );
        assert!(
            sentence(&en, &t, &discount).unwrap().contains("10% ("),
            "discount"
        );
    }

    #[test]
    fn unknown_action_or_odd_detail_falls_back() {
        let en = texts(Locale::En);
        assert!(sentence(&en, &targets(), &entry("made.up", None, None, "")).is_none());
        let odd = entry(
            "billing.counter_payment",
            Some("table_session"),
            Some(812),
            "something else",
        );
        assert!(sentence(&en, &targets(), &odd).is_none());
    }

    #[test]
    fn no_actor_reads_as_system() {
        let ja = texts(Locale::Ja);
        let mut e = entry(
            "day.rollover",
            None,
            None,
            "sessions closed 2, session cart lines 0, calls expired 1, takeout cart lines 0, takeout carts 0, held drafts 3",
        );
        e.staff_name = None;
        let s = sentence(&ja, &targets(), &e).unwrap();
        assert!(
            s.contains("2件") && s.contains("1件") && s.contains("3件"),
            "{s}"
        );
    }
}
