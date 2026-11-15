//! Money constants and price display for the app.
//!
//! The display formatter lives here with the other money rules.
//! It is pure — the caller supplies the currency symbol — and
//! [`display_price`] binds the configured symbol in one place.
//! Money is integer yen everywhere: floats cannot represent
//! prices exactly, and the rounding errors would be visible
//! to customers.

use crate::config::CONFIG;

/// Formats an integer yen amount with the configured yen symbol
/// (for example `¥1,000`).
pub fn display_price(price_yen: i64) -> String {
    format_with_symbol(price_yen, &CONFIG.yen_symbol)
}

/// Formats an integer yen amount with an explicit symbol.
///
/// Digits are grouped in thousands. The symbol `円` follows the
/// amount, as Japanese prices write it; any other symbol precedes it.
fn format_with_symbol(price_yen: i64, symbol: &str) -> String {
    let grouped = group_thousands(price_yen);

    if symbol == "円" {
        format!("{grouped}{symbol}")
    } else {
        format!("{symbol}{grouped}")
    }
}

/// Groups an integer into thousands with commas, keeping a leading minus sign.
fn group_thousands(value: i64) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let digits = value.abs().to_string();
    let mut grouped = String::new();

    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }

    format!("{sign}{grouped}")
}

#[cfg(test)]
mod tests {
    use super::format_with_symbol;

    #[test]
    fn groups_thousands() {
        assert_eq!(format_with_symbol(2_980, "¥"), "¥2,980");
        assert_eq!(format_with_symbol(1_234_567, "¥"), "¥1,234,567");
        assert_eq!(format_with_symbol(500, "¥"), "¥500");
        assert_eq!(format_with_symbol(0, "¥"), "¥0");
    }

    #[test]
    fn keeps_the_minus_sign() {
        assert_eq!(format_with_symbol(-1_500, "¥"), "¥-1,500");
    }

    #[test]
    fn yen_word_symbol_follows_the_amount() {
        assert_eq!(format_with_symbol(500, "円"), "500円");
    }
}
