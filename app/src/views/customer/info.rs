//! Template struct for one published content page,
//! served at /info/{slug} (Phase B CMS).

use askama::Template;

use super::CustomerChrome;

/// A published information page: plain-text body, split
/// into paragraphs on blank lines by the controller;
/// everything is escaped on render.
#[derive(Template)]
#[template(path = "customer/pages/info.html")]
pub struct InfoPageTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Whether English is the active language.
    pub en: bool,
    /// The guest strings for the active language (UX-X1).
    pub t: crate::customer_text::UiText,
    /// Page title (language-resolved, JA fallback).
    pub title: String,
    /// Body paragraphs (language-resolved, JA fallback).
    pub paragraphs: Vec<String>,
    /// The back link's target (C-08): the dine-in menu
    /// when the phone holds a table binding, the takeout
    /// menu otherwise - the front the visitor is using.
    pub back_href: String,
    /// The back link's label, matching back_href's front.
    pub back_label: String,
    /// Footer data (shop profile + published page links).
    pub chrome: CustomerChrome,
}
