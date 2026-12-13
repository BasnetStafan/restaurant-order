//! Spreadsheet-safe CSV cells (app review M5).
//!
//! A cell that starts with `=`, `+`, `-`, `@`, a tab or a
//! carriage return is read as a formula by spreadsheet apps.
//! Exported text can be attacker-typed (the audit log stores
//! the email typed on the login form), so every exported
//! cell that starts that way is prefixed with `'`, which
//! spreadsheets show as plain text. The menu import strips
//! the same prefix again, so an export → import round trip
//! leaves every value unchanged.

use std::borrow::Cow;

/// Whether a cell would start a spreadsheet formula.
fn starts_formula(value: &str) -> bool {
    value.starts_with(['=', '+', '-', '@', '\t', '\r'])
}

/// Whether a cell needs the guard: it starts a formula, or
/// it already starts with `'` before a guarded value (so the
/// import's strip can never eat a quote the value owns).
fn guarded(value: &str) -> bool {
    starts_formula(value) || value.strip_prefix('\'').is_some_and(guarded)
}

/// The exported form of one cell.
pub fn safe_cell(value: &str) -> Cow<'_, str> {
    if guarded(value) {
        Cow::Owned(format!("'{value}"))
    } else {
        Cow::Borrowed(value)
    }
}

/// The imported form of one cell: the inverse of
/// [`safe_cell`]. Only a `'` that guards a formula character
/// is removed; any other leading `'` is the value's own.
pub fn unescape_cell(value: &str) -> &str {
    match value.strip_prefix('\'') {
        Some(rest) if guarded(rest) => rest,
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::{safe_cell, unescape_cell};

    #[test]
    fn formulas_are_guarded() {
        assert_eq!(safe_cell("=HYPERLINK(\"x\")"), "'=HYPERLINK(\"x\")");
        assert_eq!(safe_cell("+81"), "'+81");
        assert_eq!(safe_cell("-1"), "'-1");
        assert_eq!(safe_cell("@SUM(A1)"), "'@SUM(A1)");
        assert_eq!(safe_cell("\tx"), "'\tx");
        assert_eq!(safe_cell("plain"), "plain");
        assert_eq!(safe_cell("1200"), "1200");
        assert_eq!(safe_cell(""), "");
    }

    #[test]
    fn round_trip_is_stable() {
        for value in ["=1+1", "-", "+x", "@a", "plain", "'quoted", "'=already", ""] {
            assert_eq!(unescape_cell(&safe_cell(value)), value);
        }
    }
}
