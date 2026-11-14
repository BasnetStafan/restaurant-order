//! ESC/POS rendering for the Epson TM series (TM-m30III-H).
//!
//! Japanese text is encoded in Shift_JIS and kanji mode is
//! switched on (FS &) — the encoding path Epson's Japanese
//! models expect; ASCII passes through unchanged. The builder
//! keeps the layout intentionally plain: this paper is read at
//! a glance in a kitchen, not designed.

use crate::models::ordering::OrderWithItems;
use crate::pricing::display_price;

/// A ticket under construction: bytes accumulate, the caller
/// finishes with the cut.
pub struct Ticket {
    bytes: Vec<u8>,
}

impl Ticket {
    /// Initialises the printer and enables kanji mode.
    pub fn new() -> Self {
        let mut ticket = Ticket { bytes: Vec::new() };
        ticket.bytes.extend_from_slice(&[0x1B, 0x40]); // ESC @
        ticket.bytes.extend_from_slice(&[0x1C, 0x26]); // FS & (kanji on)
        ticket
    }

    /// One line of text (Shift_JIS), terminated by LF.
    pub fn line(&mut self, text: &str) -> &mut Self {
        let (encoded, _, _) = encoding_rs::SHIFT_JIS.encode(text);
        self.bytes.extend_from_slice(&encoded);
        self.bytes.push(0x0A);
        self
    }

    /// A blank line.
    pub fn blank(&mut self) -> &mut Self {
        self.bytes.push(0x0A);
        self
    }

    /// A rule across the paper (42 columns at font A on 80mm).
    pub fn rule(&mut self) -> &mut Self {
        self.line("------------------------------------------")
    }

    /// Bold on/off (ESC E).
    pub fn bold(&mut self, on: bool) -> &mut Self {
        self.bytes.extend_from_slice(&[0x1B, 0x45, u8::from(on)]);
        self
    }

    /// Double width+height on/off (GS !).
    pub fn double(&mut self, on: bool) -> &mut Self {
        self.bytes
            .extend_from_slice(&[0x1D, 0x21, if on { 0x11 } else { 0x00 }]);
        self
    }

    /// Alignment: 0 left, 1 centre, 2 right (ESC a).
    pub fn align(&mut self, mode: u8) -> &mut Self {
        self.bytes.extend_from_slice(&[0x1B, 0x61, mode]);
        self
    }

    /// The cash-drawer kick (ESC p): pin 2, a standard pulse.
    /// Rides a counter receipt when cash changed hands.
    pub fn drawer_kick(&mut self) -> &mut Self {
        self.bytes
            .extend_from_slice(&[0x1B, 0x70, 0x00, 0x3C, 0x78]);
        self
    }

    /// Feeds a few lines and partial-cuts (GS V).
    pub fn cut(mut self) -> Vec<u8> {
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
pub fn render_kitchen_ticket(
    shop_name: &str,
    place_label: &str,
    time_text: &str,
    order: &OrderWithItems,
    job_kind: &str,
    target: &str,
) -> Vec<u8> {
    let mut ticket = Ticket::new();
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
pub fn render_receipt(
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
    let mut ticket = Ticket::new();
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
