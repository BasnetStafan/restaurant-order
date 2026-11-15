//! The staff surface's styled error page (U12): a
//! standalone template — an error can occur before (or
//! without) a signed-in layout context.

use askama::Template;

/// A styled staff error page (404 / 500).
#[derive(Template)]
#[template(path = "staff/pages/error.html")]
pub struct StaffErrorTemplate {
    /// Fingerprint query value for first-party CSS/JS URLs.
    pub asset_version: String,
    /// Page heading ("Page not found" / "Something went wrong").
    pub heading: String,
    /// The explanation line.
    pub message: String,
}
