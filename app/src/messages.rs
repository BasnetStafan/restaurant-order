//! Shared user-facing messages for restaurant-order.
//!
//! One definition per repeated message (the agentic-commerce rule):
//! plain texts are constants, texts with values are builder
//! functions. Feature messages are added here as features land.

/// The stale-form refusal every form-ticket guard
/// (docs/LOCKING_INVENTORY.md) shows: the record was
/// changed after the form was opened, so the save was
/// refused rather than overwriting the newer values.
/// One wording for every guarded surface.
pub const STALE_FORM_MESSAGE: &str = "This record was changed after you opened this form, so your save was refused and nothing was overwritten. The page now shows the current values — check them, then save again if you still want your change.";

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

/// Japanese counterpart of [`STAFF_LOGIN_FAILED_MESSAGE`]
/// (W3): the login controller picks the pair member by the
/// staff session's locale.
pub const STAFF_LOGIN_FAILED_MESSAGE_JA: &str =
    "メールアドレスまたはパスワードが正しくありません。";

/// Japanese counterpart of [`STAFF_LOGIN_THROTTLED_MESSAGE`].
pub const STAFF_LOGIN_THROTTLED_MESSAGE_JA: &str =
    "ログインの試行が続いています。しばらくしてから再度お試しください。";

/// The bootstrap password is under the length floor; names the
/// environment variable so the boot log is actionable.
pub const STAFF_PASSWORD_TOO_SHORT_MESSAGE: &str = "STAFF_PASSWORD must be at least 12 characters.";

/// Customer surface (Japanese): the scanned QR token matches
/// no table.
pub const CUSTOMER_TABLE_NOT_FOUND_MESSAGE: &str =
    "このQRコードは無効です。お手数ですが、スタッフにお声がけください。";

/// Customer surface (Japanese): the requested page does
/// not exist (U12 — styled, localized 404s).
pub const CUSTOMER_PAGE_NOT_FOUND_MESSAGE: &str = "ページが見つかりませんでした。";
/// A request the framework could not read (empty or
/// malformed fields): the error backstop's customer face.
pub const CUSTOMER_REQUEST_UNREADABLE_MESSAGE: &str =
    "リクエストを読み取れませんでした。入力内容を確認して、もう一度お試しください。";

/// Customer surface (Japanese): a server error (U12 —
/// one styled, localized error page per surface).
pub const CUSTOMER_SERVER_ERROR_MESSAGE: &str =
    "エラーが発生しました。しばらくしてからお試しください。";

/// Customer surface (Japanese): the scanned table is inactive.
pub const CUSTOMER_TABLE_INACTIVE_MESSAGE: &str =
    "このテーブルは現在ご利用いただけません。スタッフにお声がけください。";

/// Customer surface (Japanese): the phone session carries no
/// table binding (cookie lost, or the link was opened directly).
pub const CUSTOMER_NO_TABLE_SESSION_MESSAGE: &str =
    "テーブル情報が確認できません。もう一度、テーブルのQRコードを読み取ってください。";

/// Customer surface (Japanese): the bill has been requested,
/// so the table session is frozen for new orders.
pub const CUSTOMER_SESSION_FROZEN_MESSAGE: &str =
    "お会計の手続き中のため、新しいご注文はできません。";

/// Customer surface (Japanese): this phone's right to the
/// table's visit has ended (KR-1: the visit closed, or staff
/// removed the phone). The dine-in fronts answer it with the
/// C-04c page.
pub const CUSTOMER_VISIT_ENDED_MESSAGE: &str =
    "このテーブルでのご利用は終了しました。ありがとうございました。";

/// The review sheet's placement refusal (UX-G4, UQ-3 (a)):
/// another phone at the table changed the cart after the
/// sheet was shown, so nothing was placed.
pub const CUSTOMER_CART_CHANGED_MESSAGE: &str =
    "同じテーブルの方がカートを変更しました。内容をご確認のうえ、もう一度送信してください。";

/// Customer surface (Japanese): a takeout code that names
/// no active branch (DV-5).
pub const CUSTOMER_BRANCH_UNAVAILABLE_MESSAGE: &str =
    "申し訳ありません。この店舗では現在テイクアウトのご注文を受け付けていません。";

/// Customer surface (Japanese): the item just became
/// unavailable (sold out, hidden, or removed).
pub const CUSTOMER_ITEM_UNAVAILABLE_MESSAGE: &str =
    "申し訳ありません。この商品は現在ご注文いただけません。";

/// Customer surface (Japanese): ordering with an empty cart.
pub const CUSTOMER_CART_EMPTY_MESSAGE: &str = "カートに商品がありません。";

/// Customer surface (Japanese): an option group was left
/// unchosen.
pub const CUSTOMER_OPTION_REQUIRED_MESSAGE: &str = "オプションを選択してください。";

/// Customer surface (Japanese): quantity outside 1..=20.
pub const CUSTOMER_QUANTITY_RANGE_MESSAGE: &str = "数量は1〜20で指定してください。";

/// Order-note limit, enforced server-side (the form's
/// maxlength attribute is only a hint to honest browsers).
pub const CUSTOMER_NOTE_TOO_LONG_MESSAGE: &str = "備考は200文字以内で入力してください。";

/// Takeout status lookup temporarily refused after repeated
/// failures for the same phone number.
pub const CUSTOMER_STATUS_THROTTLED_MESSAGE: &str =
    "確認の試行が続いています。しばらくしてから再度お試しください。";

/// Takeout checkout: the name is missing.
pub const CUSTOMER_NAME_REQUIRED_MESSAGE: &str = "お名前を入力してください。";
/// Takeout checkout: the phone number does not parse.
pub const CUSTOMER_PHONE_INVALID_MESSAGE: &str =
    "電話番号を正しく入力してください（例: 090-1234-5678）。";
/// Takeout checkout: the phone or address placed too many
/// orders in the last half hour (phase 6, SEC-7).
pub const CUSTOMER_TAKEOUT_RATE_LIMITED_MESSAGE: &str = "短時間に多くのご注文をいただいています。しばらくしてから再度お試しいただくか、お店にお問い合わせください。";
/// Takeout status lookup found nothing for the pair today.
pub const CUSTOMER_STATUS_NOT_FOUND_MESSAGE: &str =
    "該当するご注文が見つかりませんでした。受付番号と電話番号をご確認ください。";

/// Staff item image upload: no file was submitted.
pub const IMAGE_FILE_REQUIRED_MESSAGE: &str = "Choose an image file to upload.";

/// Staff item image upload: the file exceeds the size cap
/// (the cap itself lives with the upload service).
pub const IMAGE_TOO_LARGE_MESSAGE: &str = "The image must be 20 MB or smaller.";

/// Staff item image upload: the bytes are not one of the
/// accepted raster types.
pub const IMAGE_UNSUPPORTED_MESSAGE: &str = "Unsupported image format. Use PNG, JPEG, WebP or GIF.";

/// Staff item image upload: storing the file failed on the
/// server side.
pub const IMAGE_STORE_FAILED_MESSAGE: &str = "The image could not be stored. Please try again.";

/// Customer surface (Japanese): too few picks in a
/// multi-select option group (W5). Composed with the group
/// name and the minimum, the same composition pattern as
/// the placement refusal (item name + constant); each
/// surface's localizer parses it back with
/// [`parse_option_limit_message`] and renders its own
/// wording.
pub fn customer_option_min_message(group_name: &str, min: usize) -> String {
    format!("「{group_name}」は{min}つ以上選択してください。")
}

/// Customer surface (Japanese): too many picks in a
/// multi-select option group (W5). See
/// [`customer_option_min_message`].
pub fn customer_option_max_message(group_name: &str, max: usize) -> String {
    format!("「{group_name}」は{max}つまで選択できます。")
}

/// Which bound an option-limit message states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionLimitKind {
    /// Too few picks: the message states a minimum.
    Min,
    /// Too many picks: the message states a maximum.
    Max,
}

/// Parses a composed option-limit message back into
/// (group name, bound, kind) so the customer localizer and
/// the register's staff wording can each render their own
/// version. Returns None for any other message.
pub fn parse_option_limit_message(message: &str) -> Option<(String, usize, OptionLimitKind)> {
    let rest = message.strip_prefix('「')?;
    let (name, tail) = rest.split_once('」')?;
    let tail = tail.strip_prefix('は')?;
    for (suffix, kind) in [
        ("つ以上選択してください。", OptionLimitKind::Min),
        ("つまで選択できます。", OptionLimitKind::Max),
    ] {
        if let Some(num) = tail.strip_suffix(suffix)
            && let Ok(n) = num.parse::<usize>()
        {
            return Some((name.to_string(), n, kind));
        }
    }
    None
}
