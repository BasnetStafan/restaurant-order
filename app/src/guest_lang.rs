//! Guest language (UX-G10, spec L4): which language a guest
//! page is shown in.
//!
//! Order of precedence, worked out once per request by
//! [`scope`]:
//!
//! 0. On the homepage only, an explicit `?lang=en|ja`: each
//!    language's own address for search engines. It decides
//!    that one request and is never stored.
//! 1. The remembered toggle choice: the `guest_lang`
//!    preference cookie (`en` or `ja` only, kept one year,
//!    UQ5-3).
//! 2. A toggle choice made before the cookie existed, still
//!    held in the phone session (`SESSION_LANG`).
//! 3. The browser's first preferred language
//!    (`Accept-Language`): `ja` → Japanese, anything else →
//!    English.
//! 4. Japanese, when the browser sends nothing readable.
//!
//! The detected language (3, 4) is never stored, so a phone
//! that changes its language before toggling follows it
//! (README §1.7 G-L3). Staff pages never pass through here.

use axum::extract::Request;
use axum::http::header::{ACCEPT_LANGUAGE, COOKIE, SET_COOKIE, VARY};
use axum::http::{HeaderMap, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;

use crate::config::CONFIG;
use crate::session::SESSION_LANG;

/// The preference cookie's name.
pub const COOKIE_NAME: &str = "guest_lang";

/// How long the toggle choice is remembered: one year.
const COOKIE_MAX_AGE_SECS: i64 = 365 * 24 * 60 * 60;

tokio::task_local! {
    /// Whether the current guest request is in English.
    static GUEST_EN: bool;
}

/// The language resolved for the current guest request, when
/// the request runs inside [`scope`].
pub fn current() -> Option<bool> {
    GUEST_EN.try_with(|en| *en).ok()
}

/// The language an explicit homepage address asks for
/// (`/?lang=en`); any other page or value asks for nothing.
pub fn address_choice(uri: &axum::http::Uri) -> Option<bool> {
    if uri.path() != "/" {
        return None;
    }
    uri.query()?
        .split('&')
        .find_map(|pair| match pair.strip_prefix("lang=")? {
            "en" => Some(true),
            "ja" => Some(false),
            _ => None,
        })
}

/// The remembered choice from the `guest_lang` cookie: `Some(true)`
/// for `en`, `Some(false)` for `ja`, `None` when absent or holding
/// anything else (a crafted value is treated as absent).
pub fn cookie_choice(headers: &HeaderMap) -> Option<bool> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE_NAME)
        .and_then(|(_, value)| match value.trim() {
            "en" => Some(true),
            "ja" => Some(false),
            _ => None,
        })
}

/// Whether an `Accept-Language` header asks for English: the
/// first preferred language (highest q, then header order)
/// decides; primary subtag `ja` → Japanese, any other language
/// → English. No header, or nothing readable in it → Japanese.
pub fn accept_language_is_en(header: Option<&str>) -> bool {
    let Some(header) = header else {
        return false;
    };
    let mut best: Option<(f32, bool)> = None;
    for item in header.split(',') {
        let mut parts = item.split(';');
        let tag = parts.next().unwrap_or("").trim();
        let primary = tag.split('-').next().unwrap_or("");
        let readable = !primary.is_empty()
            && primary.len() <= 8
            && primary.chars().all(|c| c.is_ascii_alphabetic());
        if !readable {
            continue;
        }
        let mut q = 1.0_f32;
        let mut q_ok = true;
        for param in parts {
            if let Some((name, value)) = param.trim().split_once('=')
                && name.trim().eq_ignore_ascii_case("q")
            {
                match value.trim().parse::<f32>() {
                    Ok(v) if (0.0..=1.0).contains(&v) => q = v,
                    _ => q_ok = false,
                }
            }
        }
        if !q_ok || q <= 0.0 {
            continue;
        }
        let is_en = !primary.eq_ignore_ascii_case("ja");
        if best.is_none_or(|(best_q, _)| q > best_q) {
            best = Some((q, is_en));
        }
    }
    best.is_some_and(|(_, is_en)| is_en)
}

/// The `Set-Cookie` value remembering a toggle choice for a year.
pub fn remember_cookie(en: bool) -> HeaderValue {
    let secure = if CONFIG.cookie_secure { "; Secure" } else { "" };
    let value = format!(
        "{COOKIE_NAME}={}; Max-Age={COOKIE_MAX_AGE_SECS}; Path=/; HttpOnly; SameSite=Lax{secure}",
        if en { "en" } else { "ja" }
    );
    HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static(""))
}

/// Adds the remembering cookie to a toggle's response.
pub fn remember(response: &mut Response, en: bool) {
    response
        .headers_mut()
        .append(SET_COOKIE, remember_cookie(en));
}

/// Middleware on the guest surface: resolves the language once,
/// runs the request with it in scope (read by
/// `controllers::customer::is_en`), and marks the response as
/// varying by `Accept-Language`.
pub async fn scope(req: Request, next: Next) -> Response {
    let mut en = address_choice(req.uri()).or_else(|| cookie_choice(req.headers()));
    if en.is_none()
        && let Some(session) = req.extensions().get::<tower_sessions::Session>()
    {
        en = session
            .get::<String>(SESSION_LANG)
            .await
            .ok()
            .flatten()
            .map(|lang| lang == "en");
    }
    let en = en.unwrap_or_else(|| {
        accept_language_is_en(
            req.headers()
                .get(ACCEPT_LANGUAGE)
                .and_then(|value| value.to_str().ok()),
        )
    });
    let mut response = GUEST_EN.scope(en, next.run(req)).await;
    response
        .headers_mut()
        .append(VARY, HeaderValue::from_static("Accept-Language"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_preference_decides() {
        assert!(accept_language_is_en(Some("en-US,en;q=0.9")));
        assert!(!accept_language_is_en(Some("ja-JP,ja;q=0.9,en;q=0.8")));
        assert!(accept_language_is_en(Some("zh-CN,ja;q=0.8")));
        assert!(!accept_language_is_en(Some("en;q=0.5, ja;q=0.9")));
        assert!(!accept_language_is_en(Some("JA")));
    }

    #[test]
    fn missing_or_unreadable_is_japanese() {
        assert!(!accept_language_is_en(None));
        assert!(!accept_language_is_en(Some("")));
        assert!(!accept_language_is_en(Some("!!!, ;;")));
        assert!(!accept_language_is_en(Some("*")));
        assert!(!accept_language_is_en(Some("en;q=abc")));
        assert!(!accept_language_is_en(Some("en;q=0")));
    }

    #[test]
    fn address_language_is_homepage_only() {
        let ask = |uri: &str| address_choice(&uri.parse().unwrap());
        assert_eq!(ask("/?lang=en"), Some(true));
        assert_eq!(ask("/?utm_source=x&lang=ja"), Some(false));
        assert_eq!(ask("/?lang=fr"), None);
        assert_eq!(ask("/"), None);
        assert_eq!(ask("/menu?lang=en"), None);
    }

    #[test]
    fn cookie_holds_only_en_or_ja() {
        let mut headers = HeaderMap::new();
        headers.insert(COOKIE, HeaderValue::from_static("a=1; guest_lang=en"));
        assert_eq!(cookie_choice(&headers), Some(true));
        headers.insert(COOKIE, HeaderValue::from_static("guest_lang=ja"));
        assert_eq!(cookie_choice(&headers), Some(false));
        headers.insert(COOKIE, HeaderValue::from_static("guest_lang=fr"));
        assert_eq!(cookie_choice(&headers), None);
        headers.insert(COOKIE, HeaderValue::from_static("other=en"));
        assert_eq!(cookie_choice(&headers), None);
    }
}
