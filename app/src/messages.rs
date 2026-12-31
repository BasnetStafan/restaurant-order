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

/// Customer surface (Japanese): the QR's bill has been paid; the
/// next party gets a new QR.
pub const CUSTOMER_TABLE_QR_PAID_MESSAGE: &str = "このQRコードはお会計が済んだため、ご利用いただけません。新しいQRコードをスタッフにお申し付けください。";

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

/// Order placement: a price moved after the guest saw the
/// total, so nothing was sent; the guest confirms the new one.
pub const CUSTOMER_TOTAL_CHANGED_MESSAGE: &str = "合計金額が変わったため、ご注文はまだ送信していません。新しい合計金額をご確認のうえ、もう一度送信してください。";

/// Order placement: the post did not say which total the guest
/// confirmed (a page from before the rule), so nothing was sent.
pub const CUSTOMER_CONFIRM_TOTAL_MESSAGE: &str =
    "ご注文はまだ送信していません。内容と合計金額をご確認のうえ、もう一度送信してください。";

/// Order placement: the reviewed cart is gone because its order
/// already went in (two phones, or the same page sent twice).
pub const CUSTOMER_ORDER_ALREADY_SENT_MESSAGE: &str = "このご注文は、すでに送信済みです。";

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
    "電話番号は、0から始まる10桁または11桁の数字で入力してください（例: 090-1234-5678）。";
/// Takeout checkout: the phone or address placed too many
/// orders in the last half hour (phase 6, SEC-7).
pub const CUSTOMER_TAKEOUT_RATE_LIMITED_MESSAGE: &str = "短時間に多くのご注文をいただいています。しばらくしてから再度お試しいただくか、お店にお問い合わせください。";
/// Takeout status lookup found nothing for the pair today.
pub const CUSTOMER_STATUS_NOT_FOUND_MESSAGE: &str =
    "該当するご注文が見つかりませんでした。受付番号と電話番号をご確認ください。";

/// Staff item image upload: the file exceeds the size cap
/// (the cap itself lives with the upload service).
pub const IMAGE_TOO_LARGE_MESSAGE: &str = "The image must be 20 MB or smaller.";

/// Staff item image upload: the bytes are not one of the
/// accepted raster types.
pub const IMAGE_UNSUPPORTED_MESSAGE: &str = "Unsupported image format. Use PNG, JPEG or WebP.";

/// Staff item image upload: storing the file failed on the
/// server side.
pub const IMAGE_STORE_FAILED_MESSAGE: &str = "The image could not be stored. Please try again.";

/// Separates the registered and the English name inside a
/// composed refusal, so each surface shows the reader's own.
/// A control character: no name a person types can hold it.
const NAME_SEPARATOR: char = '\u{1f}';

/// Both names of a dish or option group, as one string for a
/// composed refusal; [`pick_name`] takes the right one out.
fn both_names(name: &str, name_en: Option<&str>) -> String {
    match name_en.map(str::trim).filter(|text| !text.is_empty()) {
        Some(name_en) => format!("{name}{NAME_SEPARATOR}{name_en}"),
        None => name.to_string(),
    }
}

/// The name to show out of a composed refusal's names: the
/// English one for an English reader when there is one.
pub fn pick_name(names: &str, en: bool) -> &str {
    match names.split_once(NAME_SEPARATOR) {
        Some((_, name_en)) if en => name_en,
        Some((name, _)) => name,
        None => names,
    }
}

/// Splits a composed refusal, `「names」tail`, into its names and
/// its tail. The last closing bracket counts: a name may hold one.
fn split_named(message: &str) -> Option<(&str, &str)> {
    message.strip_prefix('「')?.rsplit_once('」')
}

/// The refusal that names the dish that cannot be ordered.
pub fn customer_item_unavailable_message(name: &str, name_en: Option<&str>) -> String {
    format!(
        "「{}」{CUSTOMER_ITEM_UNAVAILABLE_MESSAGE}",
        both_names(name, name_en)
    )
}

/// The names in a [`customer_item_unavailable_message`]
/// ([`pick_name`] chooses one); None for any other message.
pub fn parse_item_unavailable_message(message: &str) -> Option<&str> {
    split_named(message)
        .filter(|(_, tail)| *tail == CUSTOMER_ITEM_UNAVAILABLE_MESSAGE)
        .map(|(names, _)| names)
}

/// The end of the refusal that names an unchosen option group.
const OPTION_MISSING_TAIL: &str = "を選択してください。";

/// The refusal that names the required option group left
/// unchosen.
pub fn customer_option_missing_message(group_name: &str, group_name_en: Option<&str>) -> String {
    format!(
        "「{}」{OPTION_MISSING_TAIL}",
        both_names(group_name, group_name_en)
    )
}

/// The names in a [`customer_option_missing_message`]
/// ([`pick_name`] chooses one); None for any other message.
pub fn parse_option_missing_message(message: &str) -> Option<&str> {
    split_named(message)
        .filter(|(_, tail)| *tail == OPTION_MISSING_TAIL)
        .map(|(names, _)| names)
}

/// Customer surface (Japanese): too few picks in a
/// multi-select option group (W5). Composed with the group
/// name and the minimum, the same composition pattern as
/// the placement refusal (item name + constant); each
/// surface's localizer parses it back with
/// [`parse_option_limit_message`] and renders its own
/// wording.
pub fn customer_option_min_message(
    group_name: &str,
    group_name_en: Option<&str>,
    min: usize,
) -> String {
    let group_name = both_names(group_name, group_name_en);
    format!("「{group_name}」は{min}つ以上選択してください。")
}

/// Customer surface (Japanese): too many picks in a
/// multi-select option group (W5). See
/// [`customer_option_min_message`].
pub fn customer_option_max_message(
    group_name: &str,
    group_name_en: Option<&str>,
    max: usize,
) -> String {
    let group_name = both_names(group_name, group_name_en);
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
/// (group names, bound, kind) so the customer localizer and
/// the register's staff wording can each render their own
/// version ([`pick_name`] chooses the name). Returns None for
/// any other message.
pub fn parse_option_limit_message(message: &str) -> Option<(&str, usize, OptionLimitKind)> {
    let (names, tail) = split_named(message)?;
    let tail = tail.strip_prefix('は')?;
    for (suffix, kind) in [
        ("つ以上選択してください。", OptionLimitKind::Min),
        ("つまで選択できます。", OptionLimitKind::Max),
    ] {
        if let Some(num) = tail.strip_suffix(suffix)
            && let Ok(n) = num.parse::<usize>()
        {
            return Some((names, n, kind));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_refusals_carry_both_names() {
        let dish = customer_item_unavailable_message("クルフィ", Some("Kulfi"));
        let names = parse_item_unavailable_message(&dish).unwrap();
        assert_eq!(pick_name(names, true), "Kulfi");
        assert_eq!(pick_name(names, false), "クルフィ");
        assert_eq!(parse_option_missing_message(&dish), None);

        let no_english = customer_item_unavailable_message("季節の「特選」", Some("  "));
        let names = parse_item_unavailable_message(&no_english).unwrap();
        assert_eq!(pick_name(names, true), "季節の「特選」");

        let group = customer_option_missing_message("辛さ", Some("Spice level"));
        let names = parse_option_missing_message(&group).unwrap();
        assert_eq!(pick_name(names, true), "Spice level");
        assert_eq!(parse_option_limit_message(&group), None);

        let limit = customer_option_max_message("トッピング", Some("Toppings"), 2);
        let (names, bound, kind) = parse_option_limit_message(&limit).unwrap();
        assert_eq!((pick_name(names, true), bound), ("Toppings", 2));
        assert_eq!(kind, OptionLimitKind::Max);
        assert_eq!(
            parse_item_unavailable_message(CUSTOMER_ITEM_UNAVAILABLE_MESSAGE),
            None
        );
    }
}
