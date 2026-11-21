//! Ticket layout, plus the ESC/POS rendering for the
//! Epson TM series (TM-m30III-H).
//!
//! What prints, in which order, is defined in this module
//! exactly once: [`render_kitchen_ticket`] and
//! [`render_receipt`] are generic over [`TicketBuilder`],
//! and each printer family supplies only its command
//! bytes — ESC/POS here, StarPRNT in `crate::starprnt` —
//! so a ticket reads the same on either printer.
//!
//! Japanese text is encoded in Shift_JIS and kanji mode
//! is switched on — the encoding path the Japanese
//! models expect; ASCII passes through unchanged. The
//! builder keeps the layout intentionally plain: this
//! paper is read at a glance in a kitchen, not designed.

use crate::models::ordering::OrderWithItems;
use crate::pricing::display_price;

/// The primitive operations one ticket is built from.
/// Each printer family implements this trait with its
/// own command set; the layout functions below use only
/// these primitives, so the layout exists exactly once.
pub trait TicketBuilder {
    /// Starts a ticket: initialises the printer and
    /// enables kanji mode.
    fn new() -> Self;

    /// One line of text (Shift_JIS), terminated by LF.
    fn line(&mut self, text: &str) -> &mut Self;

    /// A blank line.
    fn blank(&mut self) -> &mut Self;

    /// A rule across the paper (42 columns at font A
    /// on 80mm).
    fn rule(&mut self) -> &mut Self {
        self.line("------------------------------------------")
    }

    /// Bold on/off.
    fn bold(&mut self, on: bool) -> &mut Self;

    /// Double width+height on/off.
    fn double(&mut self, on: bool) -> &mut Self;

    /// Alignment: 0 left, 1 centre, 2 right.
    fn align(&mut self, mode: u8) -> &mut Self;

    /// The cash-drawer kick. Rides a counter receipt
    /// when cash changed hands.
    fn drawer_kick(&mut self) -> &mut Self;

    /// Feeds a few lines, cuts the paper, and returns
    /// the finished ticket bytes.
    fn cut(self) -> Vec<u8>;
}

/// A ticket under construction on an ESC/POS printer:
/// bytes accumulate, the caller finishes with the cut.
pub struct Ticket {
    bytes: Vec<u8>,
}

impl TicketBuilder for Ticket {
    fn new() -> Self {
        let mut ticket = Ticket { bytes: Vec::new() };
        ticket.bytes.extend_from_slice(&[0x1B, 0x40]); // ESC @
        ticket.bytes.extend_from_slice(&[0x1C, 0x26]); // FS & (kanji on)
        ticket
    }

    fn line(&mut self, text: &str) -> &mut Self {
        let (encoded, _, _) = encoding_rs::SHIFT_JIS.encode(text);
        self.bytes.extend_from_slice(&encoded);
        self.bytes.push(0x0A);
        self
    }

    fn blank(&mut self) -> &mut Self {
        self.bytes.push(0x0A);
        self
    }

    /// Bold on/off (ESC E).
    fn bold(&mut self, on: bool) -> &mut Self {
        self.bytes.extend_from_slice(&[0x1B, 0x45, u8::from(on)]);
        self
    }

    /// Double width+height on/off (GS !).
    fn double(&mut self, on: bool) -> &mut Self {
        self.bytes
            .extend_from_slice(&[0x1D, 0x21, if on { 0x11 } else { 0x00 }]);
        self
    }

    /// Alignment: 0 left, 1 centre, 2 right (ESC a).
    fn align(&mut self, mode: u8) -> &mut Self {
        self.bytes.extend_from_slice(&[0x1B, 0x61, mode]);
        self
    }

    /// The cash-drawer kick (ESC p): pin 2, a standard
    /// pulse of 120 ms on / 240 ms off.
    fn drawer_kick(&mut self) -> &mut Self {
        self.bytes
            .extend_from_slice(&[0x1B, 0x70, 0x00, 0x3C, 0x78]);
        self
    }

    /// Feeds a few lines and partial-cuts (GS V).
    fn cut(mut self) -> Vec<u8> {
        self.bytes.extend_from_slice(&[0x0A, 0x0A, 0x0A]);
        self.bytes.extend_from_slice(&[0x1D, 0x56, 0x42, 0x00]);
        self.bytes
    }
}

impl Default for Ticket {
    fn default() -> Self {
        Self::new()
    }
}

/// Renders the kitchen ticket for one order and one target:
/// only the items routed to that target appear. A cancelled
/// order renders as a cancellation ticket (the same job kind,
/// decided by the order's status — see print_service); a
/// reprint is stamped.
pub fn render_kitchen_ticket<T: TicketBuilder>(
    shop_name: &str,
    place_label: &str,
    time_text: &str,
    order: &OrderWithItems,
    job_kind: &str,
    target: &str,
) -> Vec<u8> {
    let mut ticket = T::new();
    ticket.align(1).line(shop_name).align(0);
    ticket.rule();
    ticket.bold(true).line(place_label).bold(false);
    ticket.line(&format!("注文 #{}  {}", order.order.id, time_text));
    if order.order.status == "cancelled" {
        ticket
            .double(true)
            .bold(true)
            .line("キャンセル")
            .bold(false)
            .double(false);
    }
    if job_kind == "reprint" {
        ticket.bold(true).line("【再印刷】").bold(false);
    }
    ticket.rule();
    for line in &order.items {
        if line.item.printer_target != target {
            continue;
        }
        ticket
            .bold(true)
            .line(&format!("{} ×{}", line.item.name, line.item.quantity))
            .bold(false);
        for option in &line.options {
            ticket.line(&format!("  {}: {}", option.option_name, option.value_name));
        }
        if let Some(note) = &line.item.note
            && !note.is_empty()
        {
            ticket.line(&format!("  備考: {note}"));
        }
    }
    ticket.rule();
    ticket.cut()
}

/// One receipt line: label left, amount right-aligned in the
/// 42-column width (counting each full-width glyph as 2).
fn receipt_row(label: &str, amount_yen: i64) -> String {
    let amount = display_price(amount_yen);
    let width = |text: &str| {
        text.chars()
            .map(|c| if c.is_ascii() { 1 } else { 2 })
            .sum::<usize>()
    };
    let pad = 42usize
        .saturating_sub(width(label))
        .saturating_sub(width(&amount));
    format!("{}{}{}", label, " ".repeat(pad.max(1)), amount)
}

/// Renders a customer receipt (Session 5): itemised lines
/// with prices, the per-rate tax breakdown, the payment
/// lines, and change. `tax_rows` carries (rate, class
/// subtotal, tax included) computed by the billing service
/// with the configured rounding, applied once per class.
#[allow(clippy::too_many_arguments)]
pub fn render_receipt<T: TicketBuilder>(
    shop_name: &str,
    place_label: &str,
    time_text: &str,
    lines: &[ReceiptLine],
    tax_rows: &[(i32, i64, i64)],
    total_yen: i64,
    payment_rows: &[(String, i64)],
    change_yen: i64,
    kick_drawer: bool,
) -> Vec<u8> {
    let mut ticket = T::new();
    ticket.align(1).line(shop_name).line("領収書").align(0);
    ticket.rule();
    ticket.line(place_label);
    ticket.line(time_text);
    ticket.rule();
    for line in lines {
        ticket.line(&format!("{} ×{}", line.name, line.quantity));
        for option in &line.options {
            ticket.line(&format!("  {}: {}", option.0, option.1));
        }
        ticket.line(&receipt_row("", line.line_total_yen));
    }
    ticket.rule();
    for (rate, subtotal, tax) in tax_rows {
        ticket.line(&receipt_row(&format!("{rate}%対象"), *subtotal));
        ticket.line(&format!("  (内消費税 {})", display_price(*tax)));
    }
    ticket
        .bold(true)
        .line(&receipt_row("合計", total_yen))
        .bold(false);
    for (label, amount) in payment_rows {
        ticket.line(&receipt_row(label, *amount));
    }
    if change_yen > 0 {
        ticket.line(&receipt_row("お釣り", change_yen));
    }
    ticket.rule();
    ticket.align(1).line("ありがとうございました").align(0);
    if kick_drawer {
        ticket.drawer_kick();
    }
    ticket.cut()
}

/// One itemised line of a receipt.
pub struct ReceiptLine {
    /// Item name as registered (snapshot).
    pub name: String,
    /// Quantity.
    pub quantity: i32,
    /// Line total in yen.
    pub line_total_yen: i64,
    /// (Group, value) option pairs.
    pub options: Vec<(String, String)>,
}

#[cfg(test)]
pub(crate) mod test_support {
    use crate::models::ordering::{LineOption, Order, OrderItem, OrderItemWithOptions};
    use chrono::{TimeZone, Utc};

    use super::{OrderWithItems, ReceiptLine};

    /// Shift_JIS bytes for a text fragment, the encoding
    /// both builders emit.
    pub(crate) fn sjis(text: &str) -> Vec<u8> {
        encoding_rs::SHIFT_JIS.encode(text).0.into_owned()
    }

    /// Whether `needle` appears anywhere in `haystack`.
    pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    /// Appends one expected text line (Shift_JIS + LF).
    pub(crate) fn push_line(bytes: &mut Vec<u8>, text: &str) {
        bytes.extend(sjis(text));
        bytes.push(0x0A);
    }

    /// An expected receipt row: label, the hand-computed
    /// padding for the 42-column layout, amount.
    pub(crate) fn padded_row(label: &str, spaces: usize, amount: &str) -> String {
        format!("{label}{}{amount}", " ".repeat(spaces))
    }

    /// A placed dine-in order with one kitchen item (with
    /// an option and a note) and one counter item.
    pub(crate) fn sample_order() -> OrderWithItems {
        let at = Utc.with_ymd_and_hms(2026, 11, 20, 12, 0, 0).unwrap();
        OrderWithItems {
            order: Order {
                id: 42,
                kind: "dine_in".to_string(),
                table_session_id: Some(7),
                status: "placed".to_string(),
                total_yen: 850,
                pickup_number: None,
                customer_name: None,
                customer_phone: None,
                payment_method: None,
                created_at: at,
                updated_at: at,
                entered_by_staff_id: None,
            },
            items: vec![
                OrderItemWithOptions {
                    item: OrderItem {
                        id: 1,
                        item_id: Some(11),
                        name: "唐揚げ定食".to_string(),
                        name_en: Some("Fried chicken set".to_string()),
                        unit_price_yen: 600,
                        quantity: 1,
                        tax_rate: 10,
                        printer_target: "kitchen".to_string(),
                        line_total_yen: 600,
                        note: Some("アレルギー: 卵".to_string()),
                    },
                    options: vec![LineOption {
                        option_value_id: 5,
                        option_name: "サイズ".to_string(),
                        value_name: "大盛り".to_string(),
                        price_delta_yen: 0,
                    }],
                },
                OrderItemWithOptions {
                    item: OrderItem {
                        id: 2,
                        item_id: Some(12),
                        name: "ウーロン茶".to_string(),
                        name_en: None,
                        unit_price_yen: 250,
                        quantity: 1,
                        tax_rate: 10,
                        printer_target: "counter".to_string(),
                        line_total_yen: 250,
                        note: None,
                    },
                    options: Vec::new(),
                },
            ],
        }
    }

    /// The receipt lines matching `sample_order`'s items.
    pub(crate) fn sample_receipt_lines() -> Vec<ReceiptLine> {
        vec![
            ReceiptLine {
                name: "唐揚げ定食".to_string(),
                quantity: 1,
                line_total_yen: 600,
                options: Vec::new(),
            },
            ReceiptLine {
                name: "ウーロン茶".to_string(),
                quantity: 2,
                line_total_yen: 500,
                options: vec![("サイズ".to_string(), "大盛り".to_string())],
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{
        contains, padded_row, push_line, sample_order, sample_receipt_lines, sjis,
    };
    use super::{Ticket, render_kitchen_ticket, render_receipt};

    /// Byte-stability pin: the trait refactor must not
    /// change one byte of what Epson stations receive.
    /// The expected stream is written out from the
    /// ESC/POS command set and the shared layout, not
    /// captured from the program's own output.
    #[test]
    fn escpos_kitchen_ticket_bytes_are_pinned() {
        let order = sample_order();
        let bytes = render_kitchen_ticket::<Ticket>(
            "レストラン",
            "T-3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "kitchen",
        );
        let mut expected: Vec<u8> = vec![0x1B, 0x40, 0x1C, 0x26];
        expected.extend([0x1B, 0x61, 0x01]);
        push_line(&mut expected, "レストラン");
        expected.extend([0x1B, 0x61, 0x00]);
        push_line(&mut expected, &"-".repeat(42));
        expected.extend([0x1B, 0x45, 0x01]);
        push_line(&mut expected, "T-3");
        expected.extend([0x1B, 0x45, 0x00]);
        push_line(&mut expected, "注文 #42  2026/11/20 21:00");
        push_line(&mut expected, &"-".repeat(42));
        expected.extend([0x1B, 0x45, 0x01]);
        push_line(&mut expected, "唐揚げ定食 ×1");
        expected.extend([0x1B, 0x45, 0x00]);
        push_line(&mut expected, "  サイズ: 大盛り");
        push_line(&mut expected, "  備考: アレルギー: 卵");
        push_line(&mut expected, &"-".repeat(42));
        expected.extend([0x0A, 0x0A, 0x0A, 0x1D, 0x56, 0x42, 0x00]);
        assert_eq!(bytes, expected);
        // The counter-routed item never reaches the
        // kitchen ticket.
        assert!(!contains(&bytes, &sjis("ウーロン茶")));
    }

    /// The cancellation stamp: double size and bold
    /// together (GS ! + ESC E), pinned for ESC/POS.
    #[test]
    fn escpos_cancelled_ticket_marks_double_and_bold() {
        let mut order = sample_order();
        order.order.status = "cancelled".to_string();
        let bytes = render_kitchen_ticket::<Ticket>(
            "レストラン",
            "T-3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "kitchen",
        );
        let mut segment = vec![0x1D, 0x21, 0x11, 0x1B, 0x45, 0x01];
        segment.extend(sjis("キャンセル"));
        segment.push(0x0A);
        segment.extend([0x1B, 0x45, 0x00, 0x1D, 0x21, 0x00]);
        assert!(contains(&bytes, &segment));
    }

    /// Byte-stability pin for the receipt, including the
    /// 42-column rows: an amount row pads to 37 spaces
    /// (￥600 is 5 columns wide), the tax and total rows
    /// to 28 and 31 (labels 7 and 4 columns, ￥1,100 is
    /// 7). The yen symbol is the configured ￥.
    #[test]
    fn escpos_receipt_bytes_are_pinned() {
        let bytes = render_receipt::<Ticket>(
            "レストラン",
            "T-3",
            "2026/11/20 21:00",
            &sample_receipt_lines(),
            &[(10, 1100, 100)],
            1100,
            &[("現金".to_string(), 1100)],
            0,
            true,
        );
        let mut expected: Vec<u8> = vec![0x1B, 0x40, 0x1C, 0x26];
        expected.extend([0x1B, 0x61, 0x01]);
        push_line(&mut expected, "レストラン");
        push_line(&mut expected, "領収書");
        expected.extend([0x1B, 0x61, 0x00]);
        push_line(&mut expected, &"-".repeat(42));
        push_line(&mut expected, "T-3");
        push_line(&mut expected, "2026/11/20 21:00");
        push_line(&mut expected, &"-".repeat(42));
        push_line(&mut expected, "唐揚げ定食 ×1");
        push_line(&mut expected, &padded_row("", 37, "￥600"));
        push_line(&mut expected, "ウーロン茶 ×2");
        push_line(&mut expected, "  サイズ: 大盛り");
        push_line(&mut expected, &padded_row("", 37, "￥500"));
        push_line(&mut expected, &"-".repeat(42));
        push_line(&mut expected, &padded_row("10%対象", 28, "￥1,100"));
        push_line(&mut expected, "  (内消費税 ￥100)");
        expected.extend([0x1B, 0x45, 0x01]);
        push_line(&mut expected, &padded_row("合計", 31, "￥1,100"));
        expected.extend([0x1B, 0x45, 0x00]);
        push_line(&mut expected, &padded_row("現金", 31, "￥1,100"));
        push_line(&mut expected, &"-".repeat(42));
        expected.extend([0x1B, 0x61, 0x01]);
        push_line(&mut expected, "ありがとうございました");
        expected.extend([0x1B, 0x61, 0x00]);
        expected.extend([0x1B, 0x70, 0x00, 0x3C, 0x78]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1D, 0x56, 0x42, 0x00]);
        assert_eq!(bytes, expected);
    }
}
