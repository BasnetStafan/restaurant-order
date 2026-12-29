//! Shared form validation: one home for the field rules every
//! form must agree on.
//!
//! Before this module the app had two email validators with
//! different answers and digit rules with three behaviours. The
//! rules here are the strict variants; the Japanese messages stay
//! with each caller, because the same failure reads differently
//! on different forms.

/// One field's validation failure.
///
/// Services return a list of these so a form can show every
/// problem at once, each under its own field.
#[derive(Debug, Clone)]
pub struct FieldError {
    /// The form field name the error belongs to.
    pub field: &'static str,
    /// The message to show under that field.
    pub message: String,
}

impl FieldError {
    /// Creates one field error for `field` with the given message:
    /// the way every service builds the errors its form returns.
    pub fn new(field: &'static str, message: &str) -> Self {
        FieldError {
            field,
            message: message.to_string(),
        }
    }
}

/// Records the outcome of a uniqueness check in a form's error
/// list: a taken value adds the "already used" message, a failed
/// check adds the "could not confirm" message, and a free value
/// adds nothing.
///
/// A failed check must never read as "the value is free": the
/// form could not look, so the operator retries instead of the
/// app registering a duplicate it never verified. The check
/// itself is the caller's (a repository `*_taken` call); only
/// its outcome is interpreted here.
pub fn push_uniqueness_check<E>(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    result: Result<bool, E>,
    taken_message: &str,
    failed_message: &str,
) {
    match result {
        Ok(true) => errors.push(FieldError::new(field, taken_message)),
        Ok(false) => {}
        Err(_) => errors.push(FieldError::new(field, failed_message)),
    }
}

/// The one email shape check: exactly one `@`, a non-empty local
/// part, a dot inside the domain (never first or last), and no
/// whitespace anywhere.
///
/// Full RFC validation is not attempted: sign-up proves the
/// address receives mail by sending it a verification code.
pub fn is_valid_email(email: &str) -> bool {
    let mut parts = email.split('@');
    let (Some(local), Some(domain)) = (parts.next(), parts.next()) else {
        return false;
    };
    parts.next().is_none()
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !email.contains(char::is_whitespace)
}

/// A typed number with its full-width forms (the Japanese
/// keyboard's `１，０００`, `－５`, `１０％`) as their ASCII
/// equivalents, trimmed on both sides (the ideographic space
/// included). Nothing is removed from the middle, so what the
/// person typed is still what gets judged.
pub fn half_width(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| match c {
            // The full-width ASCII block sits at a fixed offset.
            '\u{FF01}'..='\u{FF5E}' => {
                char::from_u32(c as u32 - 0xFEE0).expect("full-width ASCII maps to ASCII")
            }
            '\u{2212}' => '-',
            '\u{FFE5}' => '\u{A5}',
            '\u{3000}' => ' ',
            other => other,
        })
        .collect()
}

/// The one reading of a typed whole number (yen, quantity,
/// count) on every form: full-width digits, thousands commas in
/// their proper places (`1,000`), a leading yen sign and a
/// trailing 円 are accepted. Anything else — a decimal, a
/// misplaced comma, a word, nothing at all — is `None`, and the
/// caller must refuse it with a message: an unreadable number is
/// never skipped and never read as another number. The sign is
/// kept, so range checks stay with the caller.
pub fn whole_number(raw: &str) -> Option<i64> {
    let text = half_width(raw);
    let text = text.strip_prefix('\u{A5}').unwrap_or(&text);
    let text = text.strip_suffix('円').unwrap_or(text).trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut groups = digits.split(',');
    let first = groups.next().unwrap_or("");
    let rest: Vec<&str> = groups.collect();
    let all_digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(first)
        || (!rest.is_empty() && first.len() > 3)
        || rest.iter().any(|part| part.len() != 3 || !all_digits(part))
    {
        return None;
    }
    let value = digits.replace(',', "").parse::<i64>().ok()?;
    Some(if negative { -value } else { value })
}

/// A typed percentage: a [`whole_number`] that may carry a
/// trailing percent sign (`10`, `10%`, `１０％`).
pub fn percent_number(raw: &str) -> Option<i64> {
    let text = half_width(raw);
    whole_number(text.strip_suffix('%').unwrap_or(&text))
}

/// Returns the digits of a postal code when the input is exactly
/// seven digits once hyphens are removed.
///
/// Only `-` is stripped; letters or spaces make the input invalid
/// instead of being silently removed.
pub fn postal_code_digits(text: &str) -> Option<String> {
    digits_after_hyphen_strip(text).filter(|digits| digits.len() == 7)
}

/// Returns the digits of a phone number when the input is 10 or
/// 11 digits once hyphens are removed (landline or mobile length).
/// Full-width digits and hyphens read as their ASCII forms.
/// The same strip rule as [`postal_code_digits`].
pub fn phone_digits(text: &str) -> Option<String> {
    digits_after_hyphen_strip(&half_width(text)).filter(|digits| (10..=11).contains(&digits.len()))
}

/// Removes hyphens and returns the rest when it is all ASCII
/// digits, or `None` when anything else is present.
fn digits_after_hyphen_strip(text: &str) -> Option<String> {
    let digits: String = text.chars().filter(|c| *c != '-').collect();
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        Some(digits)
    } else {
        None
    }
}

/// Whether a string is a valid slug: 3-60 characters of ASCII
/// lowercase letters, digits and hyphens, never starting or
/// ending with a hyphen. Slugs are the URL part of the info
/// pages (`/info/{slug}`), so the shape is deliberately the
/// URL-safe subset; callers lowercase the input before checking,
/// making this the canonical form. The page form's message
/// states the same range (PD-27).
pub fn is_valid_slug(text: &str) -> bool {
    let len = text.chars().count();
    (3..=60).contains(&len)
        && !text.starts_with('-')
        && !text.ends_with('-')
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether an operator-entered link target is allowed
/// (CMS spec §7): an internal path (`/…`, never
/// protocol-relative `//…`), an `https:` URL, or a
/// same-page fragment (`#…`). Script schemes, `data:`,
/// plain `http:` and bare domains are refused, and any
/// whitespace or control character refuses the URL — a
/// browser would strip those out of a scheme and could be
/// left holding `javascript:`.
///
/// This is the strict rule for link *fields* (the home
/// slots here, menus next); Markdown body links follow the
/// wider allowlist in `crate::markdown`, which also permits
/// `http:` and `mailto:`.
pub fn link_url_allowed(url: &str) -> bool {
    let url = url.trim();
    if url.is_empty() {
        return false;
    }
    if url.chars().any(|c| c <= ' ') {
        return false;
    }
    if url.starts_with('#') {
        return true;
    }
    if url.starts_with('/') {
        return !url.starts_with("//");
    }
    url.to_ascii_lowercase().starts_with("https://")
}

/// Whether a string is full-width katakana (plus the long vowel
/// mark and the middle dot used in names).
pub fn is_katakana(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| ('\u{30A1}'..='\u{30F6}').contains(&c) || c == 'ー' || c == '・')
}

#[cfg(test)]
mod tests {
    use super::{
        is_katakana, is_valid_email, is_valid_slug, link_url_allowed, percent_number, phone_digits,
        postal_code_digits, whole_number,
    };

    #[test]
    fn whole_numbers_read_the_way_people_type_them() {
        for (typed, value) in [
            ("1000", 1000),
            (" 1000 ", 1000),
            ("1,000", 1000),
            ("1,234,567", 1_234_567),
            ("１０００", 1000),
            ("１，０００", 1000),
            ("\u{3000}５\u{3000}", 5),
            ("￥1,000", 1000),
            ("1000円", 1000),
            ("-500", -500),
            ("０", 0),
        ] {
            assert_eq!(whole_number(typed), Some(value), "{typed}");
        }
        for typed in [
            "",
            " ",
            "1.5",
            "800.00",
            "1,00",
            "1000,000",
            ",100",
            "10%",
            "1 000",
            "--5",
            "-",
            "abc",
            "99999999999999999999",
        ] {
            assert_eq!(whole_number(typed), None, "{typed}");
        }
    }

    #[test]
    fn percentages_may_carry_the_sign() {
        assert_eq!(percent_number("10"), Some(10));
        assert_eq!(percent_number("10%"), Some(10));
        assert_eq!(percent_number("１０％"), Some(10));
        assert_eq!(percent_number("10%%"), None);
        assert_eq!(percent_number("%"), None);
    }

    #[test]
    fn email_shape_is_the_strict_rule_everywhere() {
        assert!(is_valid_email("a@b.co"));
        assert!(is_valid_email("member+tag@example.co.jp"));
        assert!(!is_valid_email("a@b"));
        assert!(!is_valid_email("@b.co"));
        assert!(!is_valid_email("a@.co"));
        assert!(!is_valid_email("a@b."));
        // Shapes the old sign-up validator accepted are refused now.
        assert!(!is_valid_email("a b@c.co"));
        assert!(!is_valid_email("a@@b.co"));
        assert!(!is_valid_email("a@b@c.d"));
    }

    #[test]
    fn postal_code_accepts_hyphens_only_as_separators() {
        assert_eq!(postal_code_digits("1500001").as_deref(), Some("1500001"));
        assert_eq!(postal_code_digits("150-0001").as_deref(), Some("1500001"));
        // Letters are not stripped away and forgiven.
        assert_eq!(postal_code_digits("150-00a1"), None);
        assert_eq!(postal_code_digits("150 0001"), None);
        assert_eq!(postal_code_digits("123"), None);
        assert_eq!(postal_code_digits(""), None);
    }

    #[test]
    fn phone_accepts_ten_or_eleven_digits() {
        assert_eq!(
            phone_digits("090-1234-5678").as_deref(),
            Some("09012345678")
        );
        assert_eq!(phone_digits("0312345678").as_deref(), Some("0312345678"));
        assert_eq!(
            phone_digits("０９０－１２３４－５６７８").as_deref(),
            Some("09012345678")
        );
        // Letters are refused even when the digit count would fit.
        assert_eq!(phone_digits("090-abcd-5678"), None);
        assert_eq!(phone_digits("123"), None);
    }

    #[test]
    fn slug_shape_is_the_url_safe_subset() {
        assert!(is_valid_slug("apparel"));
        assert!(is_valid_slug("large-capacity"));
        assert!(is_valid_slug("a1-2b"));
        assert!(!is_valid_slug(""));
        assert!(!is_valid_slug("Apparel"));
        assert!(!is_valid_slug("-apparel"));
        assert!(!is_valid_slug("apparel-"));
        assert!(!is_valid_slug("アパレル"));
        assert!(!is_valid_slug("a b"));
        assert!(!is_valid_slug("ab"));
        assert!(is_valid_slug("abc"));
        assert!(is_valid_slug(&"a".repeat(60)));
        assert!(!is_valid_slug(&"a".repeat(61)));
    }

    #[test]
    fn katakana_names() {
        assert!(is_katakana("ヤマダ"));
        assert!(is_katakana("メアリー"));
        assert!(!is_katakana("やまだ"));
        assert!(!is_katakana(""));
    }

    #[test]
    fn link_url_rule_is_the_strict_section_7_shape() {
        assert!(link_url_allowed("/guide"));
        assert!(link_url_allowed("/search?category=apparel"));
        assert!(link_url_allowed("https://example.com/page"));
        assert!(link_url_allowed("#new"));
        // The shapes the rule exists to refuse.
        assert!(!link_url_allowed(""));
        assert!(!link_url_allowed("http://example.com"));
        assert!(!link_url_allowed("//evil.example"));
        assert!(!link_url_allowed("javascript:alert(1)"));
        assert!(!link_url_allowed("data:text/html;base64,x"));
        assert!(!link_url_allowed("example.com"));
        assert!(!link_url_allowed("/guide us"));
        assert!(!link_url_allowed("java\tscript:alert(1)"));
    }
}
