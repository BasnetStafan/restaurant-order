//! Shared user-facing messages for restaurant-order.
//!
//! One definition per repeated message (the agentic-commerce rule):
//! plain texts are constants, texts with values are builder
//! functions. Feature messages are added here as features land.

/// Shown when an operation fails for a reason the user cannot fix.
pub const GENERIC_FAILURE_MESSAGE: &str =
    "処理に失敗しました。時間をおいてもう一度お試しください。";

/// Staff surface: password hashing itself failed (an internal
/// error, never a user mistake).
pub const PASSWORD_PROCESSING_FAILED_MESSAGE: &str =
    "Password processing failed. Please try again.";

/// Staff login failure. Deliberately generic: it never says
/// whether the email exists or the password was wrong.
pub const STAFF_LOGIN_FAILED_MESSAGE: &str = "Email or password is incorrect.";

/// Staff login refused by the throttle.
pub const STAFF_LOGIN_THROTTLED_MESSAGE: &str =
    "Too many failed attempts. Please wait a while and try again.";

/// The bootstrap password is under the length floor; names the
/// environment variable so the boot log is actionable.
pub const STAFF_PASSWORD_TOO_SHORT_MESSAGE: &str = "STAFF_PASSWORD must be at least 12 characters.";
