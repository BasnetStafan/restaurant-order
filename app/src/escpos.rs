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
use crate::slip_text::{SlipFace, item_name_lines, item_raster, slip_raster};

/// Encodes one ticket line to Shift_JIS bytes.
///
/// A character Shift_JIS cannot represent is replaced
/// with `・` before encoding: encoding_rs's own fallback
/// for an unmappable character is the ASCII numeric
/// character reference (`&#1234;`), which a printer
/// prints as that literal text — a name carrying an
/// emoji or a non-Japanese character used to reach the
/// paper as `&#…;` (Batch 3b, platform P3). Characters
/// Shift_JIS can represent encode exactly as before, so
/// existing tickets stay byte-identical.
pub(crate) fn encode_ticket_text(text: &str) -> Vec<u8> {
    let (encoded, _, had_errors) = encoding_rs::SHIFT_JIS.encode(text);
    if !had_errors {
        return encoded.into_owned();
    }
    let mut out = Vec::with_capacity(encoded.len());
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        let piece = ch.encode_utf8(&mut buf);
        let (piece_bytes, _, piece_errors) = encoding_rs::SHIFT_JIS.encode(piece);
        if piece_errors {
            out.extend_from_slice(&[0x81, 0x45]); // ・ in Shift_JIS
        } else {
            out.extend_from_slice(&piece_bytes);
        }
    }
    out
}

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

    /// A 42-column rule: the receipt layout's width (the
    /// order slip draws its own rule at the station's
    /// paper width, see `paper_columns`).
    fn rule(&mut self) -> &mut Self {
        self.line("------------------------------------------")
    }

    /// Bold on/off.
    fn bold(&mut self, on: bool) -> &mut Self;

    /// Double width+height on/off.
    fn double(&mut self, on: bool) -> &mut Self;

    /// Triple width+height on/off.
    fn triple(&mut self, on: bool) -> &mut Self;

    /// The columns a triple-size line holds on paper of this
    /// many text columns.
    fn triple_columns(columns: usize) -> usize {
        columns / 3
    }

    /// Alignment: 0 left, 1 centre, 2 right.
    fn align(&mut self, mode: u8) -> &mut Self;

    /// A packed 1-bit raster in the printer's native
    /// raster command, at the current alignment. Prints
    /// nothing for an empty raster.
    fn raster(&mut self, raster: &crate::logo_raster::LogoRaster) -> &mut Self;

    /// The small (receipt) shop emblem, at the current
    /// alignment. Prints nothing when the emblem asset failed
    /// to decode.
    fn small_logo(&mut self) -> &mut Self {
        self.raster(crate::logo_raster::small_logo_raster())
    }

    /// The header of a receipt or a table QR slip, left-aligned:
    /// the emblem (small on a receipt, large on the slip) with
    /// the shop name beside it in the brand serif. A name the
    /// embedded font cannot draw (a Japanese name, for one)
    /// prints as the emblem and then the name in bold
    /// double-size printer text.
    fn header(&mut self, name: &str, large: bool, columns: usize) -> &mut Self {
        use crate::logo_raster as art;
        self.align(0);
        let (dots, emblem) = if large {
            (art::LOGO_WIDTH_DOTS, art::logo_raster())
        } else {
            (art::SMALL_LOGO_DOTS, art::small_logo_raster())
        };
        match art::header_raster(name, dots, art::columns_to_dots(columns)) {
            Some(raster) => self.raster(&raster),
            None => self
                .raster(emblem)
                .bold(true)
                .double(true)
                .line(name.trim())
                .double(false)
                .bold(false),
        }
    }

    /// A QR code (model 2, error correction M) of `data`
    /// in the printer's native QR command, at the current
    /// alignment, followed by a line feed.
    fn qr(&mut self, data: &str) -> &mut Self;

    /// The cash-drawer kick. Rides a counter receipt
    /// when cash changed hands.
    fn drawer_kick(&mut self) -> &mut Self;

    /// Feeds a few lines, cuts the paper, and returns
    /// the finished ticket bytes.
    fn cut(self) -> Vec<u8>;

    /// [`cut`](Self::cut) with half the feed: the kitchen
    /// slip's bottom margin.
    fn cut_close(self) -> Vec<u8>;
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
        self.bytes.extend_from_slice(&encode_ticket_text(text));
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

    /// Triple width+height on/off (GS !).
    fn triple(&mut self, on: bool) -> &mut Self {
        self.bytes
            .extend_from_slice(&[0x1D, 0x21, if on { 0x22 } else { 0x00 }]);
        self
    }

    /// Alignment: 0 left, 1 centre, 2 right (ESC a).
    fn align(&mut self, mode: u8) -> &mut Self {
        self.bytes.extend_from_slice(&[0x1B, 0x61, mode]);
        self
    }

    /// A raster (GS v 0: raster bit image at normal
    /// density; x = bytes per row, y = dots, the packed
    /// rows follow).
    fn raster(&mut self, raster: &crate::logo_raster::LogoRaster) -> &mut Self {
        if raster.height_dots == 0 {
            return self;
        }
        self.bytes.extend_from_slice(&[0x1D, 0x76, 0x30, 0x00]);
        self.bytes
            .extend_from_slice(&raster.bytes_per_row.to_le_bytes());
        self.bytes
            .extend_from_slice(&raster.height_dots.to_le_bytes());
        self.bytes.extend_from_slice(&raster.data);
        self
    }

    /// The cash-drawer kick (ESC p): pin 2, a standard
    /// pulse of 120 ms on / 240 ms off.
    /// GS ( k (function 165/167/169/180/181): model 2,
    /// cell size 8, error correction M, store, print.
    fn qr(&mut self, data: &str) -> &mut Self {
        let len = data.len() + 3;
        self.bytes
            .extend_from_slice(&[0x1D, 0x28, 0x6B, 0x04, 0x00, 0x31, 0x41, 0x32, 0x00]);
        self.bytes
            .extend_from_slice(&[0x1D, 0x28, 0x6B, 0x03, 0x00, 0x31, 0x43, QR_CELL_DOTS]);
        self.bytes
            .extend_from_slice(&[0x1D, 0x28, 0x6B, 0x03, 0x00, 0x31, 0x45, 0x31]);
        self.bytes.extend_from_slice(&[
            0x1D,
            0x28,
            0x6B,
            (len % 256) as u8,
            (len / 256) as u8,
            0x31,
            0x50,
            0x30,
        ]);
        self.bytes.extend_from_slice(data.as_bytes());
        self.bytes
            .extend_from_slice(&[0x1D, 0x28, 0x6B, 0x03, 0x00, 0x31, 0x51, 0x30]);
        self.bytes.push(0x0A);
        self
    }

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

    /// Half of the three 3.75 mm lines `cut` feeds: GS P sets
    /// the vertical unit to 1/203 inch, ESC J feeds 45 of them
    /// (5.6 mm), then the same cut. ESC @ at the start of the
    /// next ticket restores the unit.
    fn cut_close(mut self) -> Vec<u8> {
        self.bytes.extend_from_slice(&[0x1D, 0x50, 0x00, 0xCB]);
        self.bytes.extend_from_slice(&[0x1B, 0x4A, 0x2D]);
        self.bytes.extend_from_slice(&[0x1D, 0x56, 0x42, 0x00]);
        self.bytes
    }
}

impl Default for Ticket {
    fn default() -> Self {
        Self::new()
    }
}

/// The QR code's cell size in dots, on both command sets:
/// a table link (about 80 characters, version 5, 37
/// modules) prints about 37 mm wide on the 80 mm roll.
pub const QR_CELL_DOTS: u8 = 8;

/// The text columns of one paper width at font A (12-dot
/// glyphs): 576 printable dots on 80mm paper, 384 on 58mm.
/// Any width other than 58 is the 80mm roll.
pub fn paper_columns(paper_mm: u16) -> usize {
    if paper_mm == 58 { 32 } else { 48 }
}

/// The StarPRNT layout width for a paper size: two columns
/// narrower than the ESC/POS width. A column is 12 dots because
/// every StarPRNT slip sets its own character spacing (see
/// `StarTicket::new`); without that the counter printer adds two
/// dots to each full-width character, and the two columns only
/// hid the first 12 of them.
pub fn starprnt_columns(paper_mm: u16) -> usize {
    paper_columns(paper_mm).saturating_sub(2)
}

/// The order slip's place line, in English (owner decision
/// 2026-12-12): the table for dine-in; for takeout, the
/// marker plus the pickup number (NEW-1 — the kitchen hands
/// the bag over by that number).
pub fn slip_place_label(
    kind: &str,
    pickup_number: Option<&str>,
    table_label: Option<&str>,
) -> String {
    if kind == "takeout" {
        return match pickup_number {
            Some(number) if !number.is_empty() => format!("TAKEOUT  Pickup {number}"),
            _ => "TAKEOUT".to_string(),
        };
    }
    match table_label {
        Some(label) => format!("Table {label}"),
        None => "Dine-in".to_string(),
    }
}

/// Prints the slip's drawn lines. Should the font not load, they
/// print as bold printer text: the kitchen always gets the dish.
fn drawn_lines<T: TicketBuilder>(ticket: &mut T, face: SlipFace, lines: &[String]) {
    match slip_raster(face, lines) {
        Some(raster) => {
            ticket.raster(&raster);
        }
        None => {
            ticket.bold(true);
            for line in lines {
                ticket.line(line);
            }
            ticket.bold(false);
        }
    }
}

/// The large lines of one dish on the kitchen slip, none wider
/// than `width` columns: "name xN" when it fits, otherwise the
/// wrapped name with the quantity after its last word. A
/// quantity never stands alone: when it does not fit beside the
/// end of the name, the last word moves down with it.
fn dish_lines(name: &str, quantity: i32, width: usize) -> Vec<String> {
    let whole = format!("{name} x{quantity}");
    if text_width(&whole) <= width {
        return vec![whole];
    }
    let count = format!("x{quantity}");
    let room = width.saturating_sub(text_width(&count) + 1);
    let mut lines = wrap_words(name, width);
    let last = lines.pop().unwrap_or_default();
    let (head, tail) = if text_width(&last) <= room {
        ("", last.as_str())
    } else {
        last.split_at(last_word_start(&last, room))
    };
    if !head.is_empty() {
        lines.push(head.trim_end().to_string());
    }
    lines.push(format!("{tail} {count}"));
    lines
}

/// Where the part of a line that moves down with the quantity
/// starts: its last word (after a space, `・` or `／`, or from a
/// bracket) when that fits `room` columns, otherwise its last
/// two characters.
fn last_word_start(line: &str, room: usize) -> usize {
    let mut word = None;
    let mut previous = None;
    for (at, c) in line.char_indices() {
        if previous.is_some_and(|p| matches!(p, ' ' | '・' | '／' | '/'))
            || (previous.is_some() && matches!(c, '（' | '('))
        {
            word = Some(at);
        }
        previous = Some(c);
    }
    word.filter(|at| text_width(&line[*at..]) <= room)
        .or_else(|| line.char_indices().rev().nth(1).map(|(at, _)| at))
        .unwrap_or(0)
}

/// The lines of a guest's note on the kitchen slip: "Note: …"
/// wrapped to `width` columns, each line two columns in, the
/// guest's own line breaks kept.
fn note_lines(note: &str, width: usize) -> Vec<String> {
    format!("Note: {note}")
        .lines()
        .flat_map(|line| wrap_words(line, width.saturating_sub(2)))
        .map(|line| format!("  {line}"))
        .collect()
}

/// Text as lines none wider than `width` columns, wrapped
/// between words, and inside one only when the word alone is
/// wider than the line.
pub(crate) fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() {
            if text_width(&current) + 1 + text_width(word) <= width {
                current.push(' ');
                current.push_str(word);
                continue;
            }
            lines.push(std::mem::take(&mut current));
        }
        for ch in word.chars() {
            let mut buf = [0u8; 4];
            let wide = text_width(ch.encode_utf8(&mut buf));
            if !current.is_empty() && text_width(&current) + wide > width {
                lines.push(std::mem::take(&mut current));
            }
            current.push(ch);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Renders the kitchen ticket (the order slip) for one order
/// and one target: only the items routed to that target
/// appear. A cancelled order renders as a cancellation
/// ticket (the same job kind, decided by the order's status
/// — see print_service); a reprint is stamped.
///
/// The slip prints in English (owner decision 2026-12-12;
/// the customer receipt stays Japanese): each item by its
/// English name, falling back to the Japanese name when none
/// is set, with its quantity. The dish lines and the customer's
/// note are drawn at sizes printer text does not have (see
/// [`crate::slip_text`]). Option names and the note are printed
/// as stored. `columns` is the station's paper width in
/// text columns (see [`paper_columns`]); the rules run the
/// full width. There is no shop-name header: the kitchen
/// knows where it works, and the line only ate paper
/// (owner call 2026-12-19).
pub fn render_kitchen_ticket<T: TicketBuilder>(
    place_label: &str,
    time_text: &str,
    order: &OrderWithItems,
    job_kind: &str,
    target: &str,
    columns: usize,
) -> Vec<u8> {
    let rule = "-".repeat(columns);
    let mut ticket = T::new();
    ticket.line(&rule);
    ticket.bold(true).line(place_label).bold(false);
    // A cancelled dish goes by the number on the first slip.
    let number = order.order.split_from.unwrap_or(order.order.id);
    ticket.line(&format!("Order #{number}  {time_text}"));
    if order.order.status == "cancelled" {
        // A served order's cancellation is a bookkeeping
        // correction, not a stop order (design section
        // 2.2): its stored reason carries the served
        // marker, and the ticket says so.
        let served = order
            .order
            .cancel_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("提供済"));
        ticket
            .double(true)
            .bold(true)
            .line(if served { "VOID (SERVED)" } else { "CANCELLED" })
            .bold(false)
            .double(false);
    }
    if job_kind == "reprint" {
        ticket.bold(true).line("** REPRINT **").bold(false);
    }
    ticket.line(&rule);
    for line in &order.items {
        if line.item.printer_target != target {
            continue;
        }
        let name = line
            .item
            .name_en
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&line.item.name);
        let width = SlipFace::Dish.columns(columns);
        drawn_lines(
            &mut ticket,
            SlipFace::Dish,
            &dish_lines(name, line.item.quantity, width),
        );
        // UX-G2 / UQ5-2: the allergens snapshotted at placement,
        // boxed between rules of `*` with the commands both
        // printer channels already use.
        if !line.item.allergen_tags.is_empty() {
            let stars = "*".repeat(columns);
            ticket.line(&stars);
            ticket
                .bold(true)
                .line(&allergen_row(&line.item.allergen_tags))
                .bold(false);
            ticket.line(&stars);
        }
        for option in &line.options {
            ticket.line(&format!("  {}", option.english_text()));
        }
        if let Some(note) = &line.item.note
            && !note.is_empty()
        {
            let width = SlipFace::Note.columns(columns);
            drawn_lines(&mut ticket, SlipFace::Note, &note_lines(note, width));
        }
    }
    ticket.line(&rule);
    ticket.cut_close()
}

/// The slip's allergen row (UX-G2): `ALLERGENS: EGG, WHEAT`.
pub fn allergen_row(tags: &[String]) -> String {
    let names: Vec<String> = tags.iter().map(|tag| tag.to_uppercase()).collect();
    format!("ALLERGENS: {}", names.join(", "))
}

/// A line's printed width in half-width columns: each
/// full-width glyph counts as 2.
pub(crate) fn text_width(text: &str) -> usize {
    text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

/// One receipt row: label left, amount right-aligned in the
/// station's text width (counting each full-width glyph as 2).
/// The amount never splits: when it does not fit beside the
/// label it takes its own line whole.
fn receipt_row(label: &str, amount_yen: i64, columns: usize) -> Vec<String> {
    let amount = display_price(amount_yen);
    let taken = text_width(label) + text_width(&amount);
    if label.is_empty() || taken < columns {
        let pad = " ".repeat(columns.saturating_sub(taken));
        return vec![format!("{label}{pad}{amount}")];
    }
    let mut lines = wrap_words(label, columns);
    lines.extend(receipt_row("", amount_yen, columns));
    lines
}

/// Prints one [`receipt_row`].
fn amount_row<T: TicketBuilder>(ticket: &mut T, label: &str, amount_yen: i64, columns: usize) {
    for line in receipt_row(label, amount_yen, columns) {
        ticket.line(&line);
    }
}

/// Prints one item: name, quantity and amount as one picture
/// (see [`item_raster`]). Should the font not load, the name
/// prints as printer text and the amount under it.
fn item_row<T: TicketBuilder>(ticket: &mut T, line: &ReceiptLine, columns: usize) {
    let marker = if line.tax_rate == REDUCED_TAX_RATE {
        " ※"
    } else {
        ""
    };
    let quantity = format!("×{}{}", line.quantity, marker);
    let amount = display_price(line.line_total_yen);
    match item_raster(&line.name, &quantity, &amount, columns) {
        Some(raster) => {
            ticket.raster(&raster);
        }
        None => {
            for text in item_name_lines(&line.name, &quantity, &amount, columns) {
                ticket.line(&text);
            }
            amount_row(ticket, &quantity, line.line_total_yen, columns);
        }
    }
}

/// The shop block at the head of a receipt (RP-14):
/// the name always prints; the address, phone and
/// invoice registration number print only when the
/// shop profile carries them, so an unconfigured
/// shop's receipt is byte-identical to the layout
/// before they were added.
pub struct ReceiptShop {
    /// Display name of the shop.
    pub name: String,
    /// Street address, as displayed; empty prints
    /// nothing. May span lines (the profile field is a
    /// textarea); each non-blank line prints.
    pub address: String,
    /// Contact phone, as displayed; empty prints
    /// nothing.
    pub phone: String,
    /// Invoice registration number (T + 13 digits);
    /// empty prints nothing.
    pub invoice_number: String,
    /// The invoice issuer's registered name (RS-12); empty
    /// prints nothing. Printed on the formal receipt and the
    /// refund slip, under the shop name, when it differs
    /// from it.
    pub issuer_name: String,
    /// The paper is a reprint: it is stamped 【再印刷】
    /// under its heading (spec O3).
    pub reprint: bool,
}

/// The stamp every reprinted paper carries under its
/// heading (spec O3).
pub const REPRINT_STAMP: &str = "【再印刷】";

/// The reduced (8%) tax rate: its lines carry the
/// conventional ※ marker (RP-14).
pub const REDUCED_TAX_RATE: i32 = 8;

/// Renders a customer receipt (Session 5): itemised lines
/// with prices, the per-rate tax breakdown, the payment
/// lines, and change. `tax_rows` carries (rate, class
/// subtotal, tax included) computed by the billing service
/// with the configured rounding, applied once per class.
#[allow(clippy::too_many_arguments)]
pub fn render_receipt<T: TicketBuilder>(
    shop: &ReceiptShop,
    place_label: &str,
    time_text: &str,
    lines: &[ReceiptLine],
    tax_rows: &[(i32, i64, i64)],
    total_yen: i64,
    payment_rows: &[(String, i64)],
    tendered_yen: i64,
    change_yen: i64,
    kick_drawer: bool,
) -> Vec<u8> {
    render_receipt_ext::<T>(
        shop,
        place_label,
        time_text,
        lines,
        tax_rows,
        total_yen,
        payment_rows,
        tendered_yen,
        change_yen,
        kick_drawer,
        None,
        None,
        42,
    )
}

/// [`render_receipt`] with the discount presentation of
/// design section 3.6: when `subtotal_gross` is set, the
/// gross subtotal and the bill discount line print ahead
/// of the per-rate block (whose rows the caller already
/// computed on post-discount bases), and each line's own
/// discount prints under its amount. With no discounts
/// the output is byte-identical to [`render_receipt`].
#[allow(clippy::too_many_arguments)]
pub fn render_receipt_ext<T: TicketBuilder>(
    shop: &ReceiptShop,
    place_label: &str,
    time_text: &str,
    lines: &[ReceiptLine],
    tax_rows: &[(i32, i64, i64)],
    total_yen: i64,
    payment_rows: &[(String, i64)],
    tendered_yen: i64,
    change_yen: i64,
    kick_drawer: bool,
    subtotal_gross: Option<i64>,
    bill_discount: Option<(&str, i64)>,
    columns: usize,
) -> Vec<u8> {
    render_bill_layout::<T>(
        "領収書",
        shop,
        place_label,
        time_text,
        lines,
        tax_rows,
        total_yen,
        payment_rows,
        tendered_yen,
        change_yen,
        kick_drawer,
        subtotal_gross,
        bill_discount,
        columns,
    )
}

/// Renders the pre-payment bill slip (お会計票): the
/// receipt's layout from the shop header through the
/// total, headed お会計票 instead of 領収書. No payment has
/// happened yet, so it carries no payment rows, no
/// tendered or change lines, and never kicks the drawer.
/// Every figure is the caller's frozen bill.
#[allow(clippy::too_many_arguments)]
pub fn render_bill_slip<T: TicketBuilder>(
    shop: &ReceiptShop,
    place_label: &str,
    time_text: &str,
    lines: &[ReceiptLine],
    tax_rows: &[(i32, i64, i64)],
    total_yen: i64,
    subtotal_gross: Option<i64>,
    bill_discount: Option<(&str, i64)>,
    columns: usize,
) -> Vec<u8> {
    render_bill_layout::<T>(
        "お会計票",
        shop,
        place_label,
        time_text,
        lines,
        tax_rows,
        total_yen,
        &[],
        0,
        0,
        false,
        subtotal_gross,
        bill_discount,
        columns,
    )
}

/// Renders the formal receipt (正式な領収書): the paper a
/// business guest asks for, with the recipient name (宛名)
/// and the description (但し書き) written on it. The
/// classic layout: emblem and title, the date, the
/// recipient, the amount large with the anti-tamper dash,
/// the description, the tax breakdown (内訳), and the
/// issuer block. No item lines (the description replaces
/// them), and never a drawer kick: no cash moves when a
/// formal receipt is issued. A reissue says so on its
/// face (再発行), so the same expense cannot be claimed
/// twice on two originals.
#[allow(clippy::too_many_arguments)]
pub fn render_formal_receipt<T: TicketBuilder>(
    shop: &ReceiptShop,
    date_text: &str,
    recipient_name: &str,
    description: &str,
    amount_yen: i64,
    tax_rows: &[(i32, i64, i64)],
    reissue: bool,
    columns: usize,
) -> Vec<u8> {
    let rule = "-".repeat(columns);
    let mut ticket = T::new();
    ticket.align(0).small_logo();
    ticket.align(1).double(true).line("領収書").double(false);
    if shop.reprint {
        ticket.bold(true).line(REPRINT_STAMP).bold(false);
    }
    // A copy is never a second original: it says 再発行
    // like a reissue (FN-5).
    if reissue || shop.reprint {
        ticket.line("（再発行）");
    }
    ticket.align(2).line(date_text).align(0);
    let recipient = recipient_name.trim();
    if recipient.is_empty() {
        ticket.line("上様");
    } else {
        ticket.line(&format!("{recipient} 様"));
    }
    ticket.line(&rule);
    ticket
        .align(1)
        .double(true)
        .line(&format!("金 {} ―", display_price(amount_yen)))
        .double(false)
        .align(0);
    ticket.line(&format!("但し {} として", description.trim()));
    ticket.line("上記正に領収いたしました");
    ticket.line(&rule);
    for (rate, subtotal, tax) in tax_rows {
        amount_row(&mut ticket, &format!("{rate}%対象"), *subtotal, columns);
        ticket.line(&format!("  (内消費税 {})", display_price(*tax)));
    }
    ticket.line(&rule);
    ticket.align(1).line(&shop.name);
    issuer_block(&mut ticket, shop);
    ticket.cut()
}

/// The issuer details under the shop name on the formal
/// receipt and the refund slip (RS-12, RS-13): the issuer's
/// registered name (when set and not the shop name itself),
/// the address lines, the phone and the registration number.
/// Each prints only when the shop settings carry it; nothing
/// is ever filled in.
fn issuer_block<T: TicketBuilder>(ticket: &mut T, shop: &ReceiptShop) {
    let issuer = shop.issuer_name.trim();
    if !issuer.is_empty() && issuer != shop.name.trim() {
        ticket.line(issuer);
    }
    for part in shop.address.lines() {
        let part = part.trim();
        if !part.is_empty() {
            ticket.line(part);
        }
    }
    if !shop.phone.is_empty() {
        ticket.line(&shop.phone);
    }
    if !shop.invoice_number.is_empty() {
        ticket.line(&format!("登録番号 {}", shop.invoice_number));
    }
}

/// The one layout behind the receipt and the bill slip:
/// `heading` names the paper (領収書 / お会計票); the
/// payment rows, tendered, change and drawer kick print
/// only when the caller passes them.
#[allow(clippy::too_many_arguments)]
fn render_bill_layout<T: TicketBuilder>(
    heading: &str,
    shop: &ReceiptShop,
    place_label: &str,
    time_text: &str,
    lines: &[ReceiptLine],
    tax_rows: &[(i32, i64, i64)],
    total_yen: i64,
    payment_rows: &[(String, i64)],
    tendered_yen: i64,
    change_yen: i64,
    kick_drawer: bool,
    subtotal_gross: Option<i64>,
    bill_discount: Option<(&str, i64)>,
    columns: usize,
) -> Vec<u8> {
    let rule = "-".repeat(columns);
    let mut ticket = T::new();
    // The shop block, left-aligned as Japanese shop receipts
    // open: the small emblem with the name beside it, then
    // the address, TEL and registration number.
    ticket.header(&shop.name, false, columns);
    for part in shop.address.lines() {
        let part = part.trim();
        if !part.is_empty() {
            ticket.line(part);
        }
    }
    if !shop.phone.is_empty() {
        ticket.line(&format!("TEL {}", shop.phone));
    }
    if !shop.invoice_number.is_empty() {
        ticket.line(&format!("登録番号 {}", shop.invoice_number));
    }
    ticket.blank();
    ticket.align(1).double(true).line(heading).double(false);
    if shop.reprint {
        ticket.bold(true).line(REPRINT_STAMP).bold(false);
    }
    ticket.align(0);
    ticket.line(time_text);
    ticket.line(place_label);
    ticket.line(&rule);
    for line in lines {
        item_row(&mut ticket, line, columns);
        for option in &line.options {
            ticket.line(&format!("  {}: {}", option.0, option.1));
        }
        if let Some(discount_text) = &line.discount_text {
            ticket.line(discount_text);
        }
    }
    ticket.line(&rule);
    let pieces: i64 = lines.iter().map(|line| i64::from(line.quantity)).sum();
    amount_row(
        &mut ticket,
        &format!("小計 ({pieces}点)"),
        subtotal_gross.unwrap_or(total_yen),
        columns,
    );
    if let Some((label, yen)) = bill_discount {
        let name = if label.is_empty() {
            "お会計値引き".to_string()
        } else {
            format!("お会計値引き {label}")
        };
        amount_row(&mut ticket, &name, -yen, columns);
    }
    // The total in double size: half the columns.
    ticket.bold(true).double(true);
    amount_row(&mut ticket, "合計", total_yen, columns / 2);
    ticket.double(false).bold(false);
    for (rate, subtotal, tax) in tax_rows {
        amount_row(&mut ticket, &format!("{rate}%対象"), *subtotal, columns);
        ticket.line(&format!("  (内消費税 {})", display_price(*tax)));
    }
    for (label, amount) in payment_rows {
        amount_row(&mut ticket, label, *amount, columns);
    }
    if tendered_yen > 0 {
        amount_row(&mut ticket, "お預かり", tendered_yen, columns);
    }
    if change_yen > 0 {
        amount_row(&mut ticket, "お釣り", change_yen, columns);
    }
    ticket.line(&rule);
    if lines.iter().any(|line| line.tax_rate == REDUCED_TAX_RATE) {
        ticket.line("※は軽減税率対象です");
    }
    ticket
        .align(1)
        .line("ありがとうございました")
        .line("またのご来店をお待ちしております")
        .align(0);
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
    /// The line's tax class (percent): an 8% line
    /// carries the ※ reduced-rate marker (RP-14).
    pub tax_rate: i32,
    /// The item discount line printed under the amount
    /// (値引き / 割引(p%)), preformatted by the caller;
    /// None when the line carries no discount. The
    /// line_total_yen above is then the GROSS total.
    pub discount_text: Option<String>,
}

/// Renders a table's QR slip, headed like a receipt: the shop
/// emblem with the name beside it and the branch (in a
/// multi-branch shop) at the left, then the table label large
/// in the centre. Below it the ordering link as the printer's native QR
/// code, and the guest scan lines in Japanese and English.
/// No URL text and no drawer kick. `url` is the one-time
/// ordering link, held in memory only (see
/// services::table_qr_print); it is never stored.
pub fn render_table_qr<T: TicketBuilder>(
    shop_name: &str,
    label: &str,
    branch_name: &str,
    url: &str,
    scan_ja: &str,
    scan_en: &str,
    columns: usize,
) -> Vec<u8> {
    let rule = "-".repeat(columns);
    let mut ticket = T::new();
    ticket.header(shop_name, true, columns);
    if !branch_name.is_empty() {
        ticket.line(branch_name);
    }
    ticket.blank();
    ticket
        .align(1)
        .double(true)
        .line(&format!("テーブル {label}"))
        .double(false);
    ticket.line(&rule);
    ticket.qr(url);
    ticket.blank();
    ticket.line(scan_ja);
    ticket.line(scan_en);
    ticket.align(0).line(&rule);
    ticket.cut()
}

/// A bare drawer kick (design section 4.2): the bytes of
/// a 'drawer' print job — the printer initialises, the
/// drawer fires, the paper cuts (there is no paper).
pub fn render_drawer_kick<T: TicketBuilder>() -> Vec<u8> {
    let mut ticket = T::new();
    ticket.drawer_kick();
    ticket.cut()
}

/// Renders a test slip (UX-M3, S-40): 「テスト印刷」 large,
/// the station, the branch, the JST time and the channel the
/// slip came through, then a line saying the setup works. No
/// order data and no drawer kick.
pub fn render_test_slip<T: TicketBuilder>(
    station_label: &str,
    branch_name: &str,
    time_text: &str,
    channel_text: &str,
) -> Vec<u8> {
    let mut ticket = T::new();
    ticket
        .align(1)
        .double(true)
        .bold(true)
        .line("テスト印刷")
        .bold(false)
        .double(false)
        .align(0);
    ticket.rule();
    ticket.line(&format!("ステーション: {station_label}"));
    ticket.line(&format!("店舗: {branch_name}"));
    ticket.line(&format!("日時: {time_text}"));
    ticket.line(&format!("接続: {channel_text}"));
    ticket.rule();
    ticket.line("この用紙が出れば設定は正常です");
    ticket.blank();
    ticket.cut()
}

/// One line of a refund slip: name, quantity, net amount.
pub struct RefundSlipLine {
    /// Item name snapshot.
    pub name: String,
    /// Returned quantity.
    pub quantity: i32,
    /// Net amount refunded for these units.
    pub amount_yen: i64,
}

/// Renders a refund slip (返金伝票, design section 2.3):
/// the shop block (the name, then the issuer details from
/// the shop settings when set, RS-13), the returned lines,
/// the per-rate refund tax rows, the refund total, the
/// reason and the staff name. The drawer kicks when the
/// refund is cash.
#[allow(clippy::too_many_arguments)]
pub fn render_refund_slip<T: TicketBuilder>(
    shop: &ReceiptShop,
    time_text: &str,
    refund_id: i64,
    lines: &[RefundSlipLine],
    tax_rows: &[(i32, i64, i64)],
    total_yen: i64,
    reason: &str,
    staff_name: &str,
    method_label: &str,
    kick_drawer: bool,
    reprint: bool,
    columns: usize,
) -> Vec<u8> {
    let rule = "-".repeat(columns);
    let mut ticket = T::new();
    ticket.align(1).line(&shop.name);
    issuer_block(&mut ticket, shop);
    ticket.line("返金伝票");
    if reprint {
        ticket.bold(true).line(REPRINT_STAMP).bold(false);
    }
    ticket.align(0);
    ticket.line(&rule);
    ticket.line(&format!("返金 #{}  {}", refund_id, time_text));
    ticket.line(&format!("お支払い方法: {method_label}"));
    ticket.line(&rule);
    for line in lines {
        ticket.line(&format!("{} ×{}", line.name, line.quantity));
        amount_row(&mut ticket, "", line.amount_yen, columns);
    }
    ticket.line(&rule);
    for (rate, base, tax) in tax_rows {
        amount_row(&mut ticket, &format!("{rate}%対象"), *base, columns);
        ticket.line(&format!("  (内消費税 {})", display_price(*tax)));
    }
    ticket.bold(true);
    amount_row(&mut ticket, "返金合計", total_yen, columns);
    ticket.bold(false);
    ticket.line(&format!("理由: {reason}"));
    ticket.line(&format!("担当: {staff_name}"));
    ticket.line(&rule);
    if kick_drawer {
        ticket.drawer_kick();
    }
    ticket.cut()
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

    /// The raster command of each family, up to the raster's
    /// size, and the byte between size and rows (StarPRNT only).
    pub(crate) const ESCPOS: (&[u8], &[u8]) = (&[0x1D, 0x76, 0x30, 0x00], &[]);
    pub(crate) const STARPRNT: (&[u8], &[u8]) = (&[0x1B, 0x1D, 0x53, 0x01], &[0x00]);

    /// Appends the expected bytes of drawn slip lines.
    pub(crate) fn push_drawn(
        bytes: &mut Vec<u8>,
        family: (&[u8], &[u8]),
        face: crate::slip_text::SlipFace,
        lines: &[&str],
    ) {
        let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        let raster = crate::slip_text::slip_raster(face, &lines).expect("the slip font loads");
        push_raster(bytes, family, &raster);
    }

    fn push_raster(
        bytes: &mut Vec<u8>,
        family: (&[u8], &[u8]),
        raster: &crate::logo_raster::LogoRaster,
    ) {
        bytes.extend(family.0);
        bytes.extend(raster.bytes_per_row.to_le_bytes());
        bytes.extend(raster.height_dots.to_le_bytes());
        bytes.extend(family.1);
        bytes.extend(&raster.data);
    }

    /// Appends the expected bytes of one item row on the
    /// 42-column layout.
    pub(crate) fn push_item(
        bytes: &mut Vec<u8>,
        family: (&[u8], &[u8]),
        name: &str,
        quantity: &str,
        amount: &str,
    ) {
        let raster = crate::slip_text::item_raster(name, quantity, amount, 42).unwrap();
        push_raster(bytes, family, &raster);
    }

    /// The receipt's shop block for a name the header
    /// font cannot draw (the samples use レストラン): left
    /// alignment, the small emblem, the name in bold double
    /// size.
    pub(crate) fn push_text_header_escpos(bytes: &mut Vec<u8>, name: &str) {
        bytes.extend([0x1B, 0x61, 0x00]);
        let raster = crate::logo_raster::small_logo_raster();
        bytes.extend([0x1D, 0x76, 0x30, 0x00]);
        bytes.extend(raster.bytes_per_row.to_le_bytes());
        bytes.extend(raster.height_dots.to_le_bytes());
        bytes.extend(&raster.data);
        bytes.extend([0x1B, 0x45, 0x01, 0x1D, 0x21, 0x11]);
        push_line(bytes, name);
        bytes.extend([0x1D, 0x21, 0x00, 0x1B, 0x45, 0x00]);
    }

    /// The StarPRNT form of `push_text_header_escpos`.
    pub(crate) fn push_text_header_starprnt(bytes: &mut Vec<u8>, name: &str) {
        bytes.extend([0x1B, 0x1D, 0x61, 0x00]);
        let raster = crate::logo_raster::small_logo_raster();
        bytes.extend([0x1B, 0x1D, 0x53, 0x01]);
        bytes.extend(raster.bytes_per_row.to_le_bytes());
        bytes.extend(raster.height_dots.to_le_bytes());
        bytes.push(0x00);
        bytes.extend(&raster.data);
        bytes.extend([0x1B, 0x45, 0x1B, 0x69, 0x01, 0x01]);
        push_line(bytes, name);
        bytes.extend([0x1B, 0x69, 0x00, 0x00, 0x1B, 0x46]);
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
                bill_discount_kind: None,
                bill_discount_value: None,
                bill_discount_yen: 0,
                bill_discount_label: None,
                voided_at: None,
                voided_by: None,
                cancel_reason: None,
                split_from: None,
                branch_id: 1,
                priority: "normal".to_string(),
            },
            items: vec![
                OrderItemWithOptions {
                    item: OrderItem {
                        allergen_tags: Vec::new(),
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
                        discount_kind: None,
                        discount_value: None,
                        discount_yen: 0,
                    },
                    options: vec![LineOption {
                        option_value_id: 5,
                        option_name: "サイズ".to_string(),
                        value_name: "大盛り".to_string(),
                        price_delta_yen: 0,
                        option_name_en: Some("Size".to_string()),
                        value_name_en: Some("Large".to_string()),
                    }],
                },
                OrderItemWithOptions {
                    item: OrderItem {
                        allergen_tags: Vec::new(),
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
                        discount_kind: None,
                        discount_value: None,
                        discount_yen: 0,
                    },
                    options: Vec::new(),
                },
            ],
        }
    }

    /// The receipt lines matching `sample_order`'s items.
    /// The bare shop block: a name and nothing else —
    /// the pre-RP-14 profile shape, whose receipts must
    /// stay byte-identical.
    pub(crate) fn sample_receipt_shop() -> super::ReceiptShop {
        super::ReceiptShop {
            name: "レストラン".to_string(),
            address: String::new(),
            phone: String::new(),
            invoice_number: String::new(),
            issuer_name: String::new(),
            reprint: false,
        }
    }

    pub(crate) fn sample_receipt_lines() -> Vec<ReceiptLine> {
        vec![
            ReceiptLine {
                name: "唐揚げ定食".to_string(),
                quantity: 1,
                line_total_yen: 600,
                options: Vec::new(),
                tax_rate: 10,
                discount_text: None,
            },
            ReceiptLine {
                name: "ウーロン茶".to_string(),
                quantity: 2,
                line_total_yen: 500,
                options: vec![("サイズ".to_string(), "大盛り".to_string())],
                tax_rate: 10,
                discount_text: None,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{
        ESCPOS, contains, padded_row, push_drawn, push_item, push_line, push_text_header_escpos,
        sample_order, sample_receipt_lines, sample_receipt_shop, sjis,
    };
    use super::{
        Ticket, encode_ticket_text, render_formal_receipt, render_kitchen_ticket, render_receipt,
    };
    use crate::slip_text::SlipFace;

    /// Byte-stability pin: the trait refactor must not
    /// change one byte of what Epson stations receive.
    /// The expected stream is written out from the
    /// ESC/POS command set and the shared layout, not
    /// captured from the program's own output.
    #[test]
    fn unmappable_characters_become_a_placeholder_not_an_entity() {
        // Mappable text encodes exactly as the raw
        // encoder does (the byte pins above keep passing).
        assert_eq!(
            encode_ticket_text("カレー定食"),
            encoding_rs::SHIFT_JIS.encode("カレー定食").0.into_owned()
        );
        // An unmappable character (an emoji, a Devanagari
        // letter) becomes ・ (0x81 0x45) — never the
        // literal &#…; text encoding_rs would emit.
        let out = encode_ticket_text("カレー🍜");
        assert!(!out.windows(2).any(|w| w == b"&#"));
        assert!(out.windows(2).any(|w| w == [0x81, 0x45]));
        let out = encode_ticket_text("क");
        assert_eq!(out, vec![0x81, 0x45]);
    }

    #[test]
    fn escpos_kitchen_ticket_bytes_are_pinned() {
        let order = sample_order();
        let bytes = render_kitchen_ticket::<Ticket>(
            "T-3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "kitchen",
            48,
        );
        let mut expected: Vec<u8> = vec![0x1B, 0x40, 0x1C, 0x26];
        push_line(&mut expected, &"-".repeat(48));
        expected.extend([0x1B, 0x45, 0x01]);
        push_line(&mut expected, "T-3");
        expected.extend([0x1B, 0x45, 0x00]);
        push_line(&mut expected, "Order #42  2026/11/20 21:00");
        push_line(&mut expected, &"-".repeat(48));
        push_drawn(
            &mut expected,
            ESCPOS,
            SlipFace::Dish,
            &["Fried chicken set x1"],
        );
        push_line(&mut expected, "  Size: Large");
        push_drawn(
            &mut expected,
            ESCPOS,
            SlipFace::Note,
            &["  Note: アレルギー: 卵"],
        );
        push_line(&mut expected, &"-".repeat(48));
        expected.extend([0x1D, 0x50, 0x00, 0xCB, 0x1B, 0x4A, 0x2D]);
        expected.extend([0x1D, 0x56, 0x42, 0x00]);
        assert_eq!(bytes, expected);
        // The counter-routed item never reaches the
        // kitchen ticket.
        assert!(!contains(&bytes, &sjis("ウーロン茶")));
    }

    /// The slip follows the station's paper: 48 columns on
    /// 80mm, 32 on 58mm; an item without an English name
    /// prints its Japanese name; the place line is English.
    #[test]
    fn slip_width_follows_paper_and_falls_back_to_the_stored_name() {
        assert_eq!(super::paper_columns(80), 48);
        assert_eq!(super::paper_columns(58), 32);
        assert_eq!(super::starprnt_columns(80), 46);
        assert_eq!(super::starprnt_columns(58), 30);
        let order = sample_order();
        let narrow = render_kitchen_ticket::<Ticket>(
            "Table 3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "kitchen",
            32,
        );
        let mut rule = "-".repeat(32).into_bytes();
        rule.push(0x0A);
        assert!(contains(&narrow, &rule));
        assert!(!contains(&narrow, &"-".repeat(33).into_bytes()));
        let counter = render_kitchen_ticket::<Ticket>(
            "Table 3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "counter",
            48,
        );
        let mut oolong = Vec::new();
        push_drawn(&mut oolong, ESCPOS, SlipFace::Dish, &["ウーロン茶 x1"]);
        assert!(contains(&counter, &oolong));
        assert_eq!(
            super::slip_place_label("dine_in", None, Some("5")),
            "Table 5"
        );
        assert_eq!(
            super::slip_place_label("takeout", Some("T-012"), None),
            "TAKEOUT  Pickup T-012"
        );
        assert_eq!(super::slip_place_label("dine_in", None, None), "Dine-in");
    }

    /// KS-11..KS-14: dish and note lines wrap at their own
    /// widths; the quantity stays with the name's last word.
    #[test]
    fn dish_and_note_lines_wrap() {
        use super::{dish_lines, note_lines, text_width};
        let long = "Timmur Momo Sadheko (Veg)";
        assert_eq!(dish_lines(long, 1, 26), ["Timmur Momo Sadheko", "(Veg) x1"]);
        assert_eq!(dish_lines("Samosa", 2, 26), ["Samosa x2"]);
        assert_eq!(dish_lines(long, 1, 17), ["Timmur Momo", "Sadheko (Veg) x1"]);
        // Exactly full, and one column over.
        assert_eq!(
            dish_lines("Momo Sadheko Veg.", 1, 20),
            ["Momo Sadheko Veg. x1"]
        );
        assert_eq!(
            dish_lines("Momo Sadheko Veg.", 12, 20),
            ["Momo Sadheko", "Veg. x12"]
        );
        // No spaces: broken between characters.
        assert_eq!(
            dish_lines("ティムルモモサデコ野菜", 1, 17),
            ["ティムルモモサデ", "コ野菜 x1"]
        );
        // The end of the line is full: the last word, or two
        // characters of a name without breaks, moves down.
        assert_eq!(
            dish_lines("スチームモモ（野）", 1, 18),
            ["スチームモモ", "（野） x1"]
        );
        assert_eq!(
            dish_lines("ティムルモモサデ", 1, 17),
            ["ティムルモモ", "サデ x1"]
        );
        assert_eq!(
            dish_lines("Butterchickenmasala", 1, 19),
            ["Butterchickenmasa", "la x1"]
        );
        assert_eq!(note_lines("no onion", 36), ["  Note: no onion"]);
        assert_eq!(
            note_lines(
                "no onion, no garlic and please cut it in half\n\nno egg",
                36
            ),
            [
                "  Note: no onion, no garlic and",
                "  please cut it in half",
                "  no egg"
            ]
        );
        let bare = |s: &str| s.split_whitespace().collect::<String>();
        for text in [long, "ティムルモモ Sadheko 盛り合わせ特大サイズ", "W"] {
            for width in [17, 24, 26, 36] {
                let dish = dish_lines(text, 99, width);
                let note = note_lines(text, width);
                assert!(
                    dish.iter()
                        .chain(&note)
                        .all(|line| text_width(line) <= width)
                );
                assert_eq!(bare(&dish.concat()), bare(&format!("{text}x99")));
                assert_ne!(dish.last().map(String::as_str), Some("x99"));
                assert_eq!(bare(&note.concat()), bare(&format!("Note:{text}")));
            }
        }
    }

    /// The receipt follows the station's paper too (print
    /// cluster B): 48-column rules and right-aligned amounts
    /// on 80mm, still in Japanese.
    #[test]
    fn receipt_width_follows_paper() {
        let shop = sample_receipt_shop();
        let lines = sample_receipt_lines();
        let wide = super::render_receipt_ext::<Ticket>(
            &shop,
            "テーブル 3",
            "2026/11/20 21:00",
            &lines,
            &[(10, 1100, 100)],
            1100,
            &[],
            0,
            0,
            false,
            None,
            None,
            48,
        );
        let mut rule = "-".repeat(48).into_bytes();
        rule.push(0x0A);
        assert!(contains(&wide, &rule));
        assert!(!contains(&wide, &"-".repeat(49).into_bytes()));
        // The double-size total spans 24 columns: 合計 is 4,
        // ￥1,100 is 7, so 13 spaces between.
        assert!(contains(&wide, &sjis(&padded_row("合計", 13, "￥1,100"))));
        // 小計 (3点) is 10 columns: 31 spaces at 48.
        assert!(contains(
            &wide,
            &sjis(&padded_row("小計 (3点)", 31, "￥1,100"))
        ));
        assert!(contains(&wide, &sjis("領収書")));
    }

    /// The bill slip is the receipt's layout up to the total,
    /// headed お会計票: no 領収書, no payment, tendered or
    /// change rows, and no drawer kick on either command set.
    #[test]
    fn bill_slip_is_the_receipt_without_payment() {
        let shop = sample_receipt_shop();
        let lines = sample_receipt_lines();
        let tax = [(10, 1100, 100)];
        let slip = super::render_bill_slip::<Ticket>(
            &shop,
            "テーブル 3",
            "2026/11/20 21:00",
            &lines,
            &tax,
            1100,
            Some(1200),
            Some(("", 100)),
            48,
        );
        let receipt = super::render_receipt_ext::<Ticket>(
            &shop,
            "テーブル 3",
            "2026/11/20 21:00",
            &lines,
            &tax,
            1100,
            &[],
            0,
            0,
            false,
            Some(1200),
            Some(("", 100)),
            48,
        );
        assert!(contains(&slip, &sjis("お会計票")));
        assert!(!contains(&slip, &sjis("領収書")));
        assert!(!contains(&slip, &sjis("お預かり")));
        assert!(!contains(&slip, &sjis("お釣り")));
        // The full kick sequence: emblem raster bytes may
        // carry any shorter pattern by chance.
        assert!(!contains(&slip, &[0x1B, 0x70, 0x00, 0x3C, 0x78]));
        assert!(contains(&slip, &sjis(&padded_row("合計", 13, "￥1,100"))));
        assert!(contains(
            &slip,
            &sjis(&padded_row("小計 (3点)", 31, "￥1,200"))
        ));
        // Only the heading differs from a payment-less receipt.
        let swap = |bytes: &[u8], from: &str, to: &str| {
            let (from, to) = (sjis(from), sjis(to));
            let at = bytes
                .windows(from.len())
                .position(|w| w == from.as_slice())
                .expect("heading present");
            let mut out = bytes[..at].to_vec();
            out.extend(to);
            out.extend(&bytes[at + from.len()..]);
            out
        };
        assert_eq!(swap(&receipt, "領収書", "お会計票"), slip);
        let star = super::render_bill_slip::<crate::starprnt::StarTicket>(
            &shop,
            "テーブル 3",
            "2026/11/20 21:00",
            &lines,
            &tax,
            1100,
            None,
            None,
            super::starprnt_columns(80),
        );
        assert!(contains(&star, &sjis("お会計票")));
        assert!(!contains(&star, &[0x1B, 0x07, 0x0C, 0x18, 0x07]));
    }

    /// An option prints its English names, each half falling
    /// back to the stored (Japanese) name when none is set.
    #[test]
    fn option_text_falls_back_per_half() {
        let mut option = crate::models::ordering::LineOption {
            option_value_id: 1,
            option_name: "辛さ".to_string(),
            value_name: "3 中辛".to_string(),
            price_delta_yen: 0,
            option_name_en: Some("Spice Level".to_string()),
            value_name_en: Some("  ".to_string()),
        };
        assert_eq!(option.english_text(), "Spice Level: 3 中辛");
        option.value_name_en = Some("3 Medium".to_string());
        assert_eq!(option.english_text(), "Spice Level: 3 Medium");
        option.option_name_en = None;
        assert_eq!(option.english_text(), "辛さ: 3 Medium");
    }

    /// UX-G2 / UQ5-2: a kitchen line with allergens at placement
    /// prints the boxed row right under the line, between `*`
    /// rules as wide as the paper, in bold; a line without
    /// allergens prints none.
    #[test]
    fn allergen_row_is_boxed_under_the_line() {
        let mut order = sample_order();
        order.items[0].item.allergen_tags = vec!["egg".to_string(), "wheat".to_string()];
        for columns in [48usize, 32] {
            let bytes = render_kitchen_ticket::<Ticket>(
                "Table 3",
                "2026/11/20 21:00",
                &order,
                "kitchen",
                "kitchen",
                columns,
            );
            let mut box_bytes = Vec::new();
            let dish: &[&str] = if columns == 48 {
                &["Fried chicken set x1"]
            } else {
                &["Fried chicken", "set x1"]
            };
            push_drawn(&mut box_bytes, ESCPOS, SlipFace::Dish, dish);
            push_line(&mut box_bytes, &"*".repeat(columns));
            box_bytes.extend([0x1B, 0x45, 0x01]);
            push_line(&mut box_bytes, "ALLERGENS: EGG, WHEAT");
            box_bytes.extend([0x1B, 0x45, 0x00]);
            push_line(&mut box_bytes, &"*".repeat(columns));
            push_line(&mut box_bytes, "  Size: Large");
            assert!(contains(&bytes, &box_bytes), "box at {columns} columns");
        }
        let plain = render_kitchen_ticket::<Ticket>(
            "Table 3",
            "2026/11/20 21:00",
            &sample_order(),
            "kitchen",
            "kitchen",
            48,
        );
        assert!(!contains(&plain, b"ALLERGENS"));
        assert_eq!(
            super::allergen_row(&["buckwheat".to_string()]),
            "ALLERGENS: BUCKWHEAT"
        );
    }

    /// Customer paper copies say 【再印刷】 (spec O3); the
    /// original does not.
    #[test]
    fn receipt_copy_is_stamped() {
        let mut shop = sample_receipt_shop();
        let lines = sample_receipt_lines();
        let original =
            render_receipt::<Ticket>(&shop, "T3", "t", &lines, &[], 100, &[], 0, 0, false);
        shop.reprint = true;
        let copy = render_receipt::<Ticket>(&shop, "T3", "t", &lines, &[], 100, &[], 0, 0, false);
        assert!(!contains(&original, &sjis("【再印刷】")));
        assert!(contains(&copy, &sjis("【再印刷】")));
    }

    /// A kitchen reprint is stamped in English.
    #[test]
    fn reprint_stamp_is_english() {
        let order = sample_order();
        let bytes = render_kitchen_ticket::<Ticket>(
            "Table 3",
            "2026/11/20 21:00",
            &order,
            "reprint",
            "kitchen",
            48,
        );
        assert!(contains(&bytes, b"** REPRINT **"));
        assert!(!contains(&bytes, &sjis("再印刷")));
    }

    /// The cancellation stamp: double size and bold
    /// together (GS ! + ESC E), pinned for ESC/POS.
    #[test]
    fn escpos_cancelled_ticket_marks_double_and_bold() {
        let mut order = sample_order();
        order.order.status = "cancelled".to_string();
        let bytes = render_kitchen_ticket::<Ticket>(
            "T-3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "kitchen",
            48,
        );
        let mut segment = vec![0x1D, 0x21, 0x11, 0x1B, 0x45, 0x01];
        segment.extend(sjis("CANCELLED"));
        segment.push(0x0A);
        segment.extend([0x1B, 0x45, 0x00, 0x1D, 0x21, 0x00]);
        assert!(contains(&bytes, &segment));
    }

    /// Byte-stability pin for the receipt, including the
    /// 42-column rows: the tax and total rows pad to 28 and
    /// 31 spaces (labels 7 and 4 columns, ￥1,100 is 7). The
    /// yen symbol is the configured ￥.
    /// The formal receipt: recipient, large amount with
    /// the anti-tamper dash, description, the received
    /// line, the tax breakdown and the issuer block — and
    /// never a drawer kick (no cash moves at issuance).
    #[test]
    fn formal_receipt_layout_and_no_kick() {
        let bytes = render_formal_receipt::<Ticket>(
            &sample_receipt_shop(),
            "2026年12月19日",
            "株式会社テスト",
            "お食事代",
            5670,
            &[(10, 5670, 515)],
            false,
            48,
        );
        assert!(contains(&bytes, &sjis("領収書")));
        assert!(contains(&bytes, &sjis("株式会社テスト 様")));
        assert!(contains(&bytes, &sjis("金 ￥5,670 ―")));
        assert!(contains(&bytes, &sjis("但し お食事代 として")));
        assert!(contains(&bytes, &sjis("上記正に領収いたしました")));
        assert!(contains(&bytes, &sjis("2026年12月19日")));
        assert!(contains(&bytes, &sjis("10%対象")));
        // The emblem rides as GS v 0 raster graphics.
        assert!(contains(&bytes, &[0x1D, 0x76, 0x30, 0x00]));
        // No drawer kick: the full ESC p pulse sequence
        // is absent (a 2-byte probe could collide with
        // the raster data by chance; the pulse cannot).
        assert!(!contains(&bytes, &[0x1B, 0x70, 0x00, 0x3C, 0x78]));
        // A first issuance is not marked as a reissue.
        assert!(!contains(&bytes, &sjis("（再発行）")));
    }

    /// A blank recipient prints 上様 (the paper form's
    /// convention), and a reissue says so on its face.
    #[test]
    fn formal_receipt_blank_recipient_and_reissue() {
        let bytes = render_formal_receipt::<Ticket>(
            &sample_receipt_shop(),
            "2026年12月19日",
            "",
            "お食事代",
            1080,
            &[(8, 1080, 80)],
            true,
            48,
        );
        assert!(contains(&bytes, &sjis("上様")));
        assert!(contains(&bytes, &sjis("（再発行）")));
    }

    /// Writes a sample Timmur receipt (ESC/POS bytes) when
    /// `RECEIPT_SAMPLE_BIN` names a file: a look at the paper
    /// without a printer. A no-op otherwise.
    #[test]
    fn receipt_sample_on_request() {
        let Ok(path) = std::env::var("RECEIPT_SAMPLE_BIN") else {
            return;
        };
        let shop = super::ReceiptShop {
            name: "Timmur".to_string(),
            address: "〒184-0004\n東京都小金井市本町1-2-3".to_string(),
            phone: "042-000-0000".to_string(),
            invoice_number: "T1234567890123".to_string(),
            issuer_name: String::new(),
            reprint: false,
        };
        let line = |name: &str, quantity: i32, total: i64, rate: i32| super::ReceiptLine {
            name: name.to_string(),
            quantity,
            line_total_yen: total,
            options: Vec::new(),
            tax_rate: rate,
            discount_text: None,
        };
        let lines = vec![
            line("チキンモモ(スチーム)", 2, 1200, 10),
            line("チキンセクワ", 1, 700, 10),
            line("マンゴーラッシー", 1, 450, 10),
        ];
        let bytes = render_receipt::<Ticket>(
            &shop,
            "テーブル 5",
            "2026年12月26日(土) 19:45",
            &lines,
            &[(10, 2350, 213)],
            2350,
            &[("現金".to_string(), 2350)],
            3000,
            650,
            false,
        );
        std::fs::write(path, bytes).unwrap();
    }

    /// A Latin shop name prints as the header raster (small
    /// emblem with the name beside it), left-aligned, and the
    /// name is never also printed as text; the raster comes
    /// from the profile's name, so another name draws another
    /// header.
    #[test]
    fn latin_shop_names_print_in_the_header_raster() {
        let render = |name: &str| {
            let mut shop = sample_receipt_shop();
            shop.name = name.to_string();
            render_receipt::<Ticket>(
                &shop,
                "T-3",
                "2026/11/20 21:00",
                &sample_receipt_lines(),
                &[(10, 1100, 100)],
                1100,
                &[],
                0,
                0,
                false,
            )
        };
        let timmur = render("Timmur");
        let raster = crate::logo_raster::header_raster(
            "Timmur",
            64,
            crate::logo_raster::columns_to_dots(42),
        )
        .unwrap();
        let mut head = vec![
            0x1B, 0x40, 0x1C, 0x26, 0x1B, 0x61, 0x00, 0x1D, 0x76, 0x30, 0x00,
        ];
        head.extend(raster.bytes_per_row.to_le_bytes());
        head.extend(raster.height_dots.to_le_bytes());
        head.extend(&raster.data);
        assert!(
            timmur.starts_with(&head),
            "receipt opens with the left-aligned header raster"
        );
        assert!(
            !contains(&timmur, b"Timmur"),
            "the name is drawn, not repeated as text"
        );
        assert_ne!(render("Momo House"), timmur);
    }

    #[test]
    fn escpos_receipt_bytes_are_pinned() {
        let bytes = render_receipt::<Ticket>(
            &sample_receipt_shop(),
            "T-3",
            "2026/11/20 21:00",
            &sample_receipt_lines(),
            &[(10, 1100, 100)],
            1100,
            &[("現金".to_string(), 1100)],
            0,
            0,
            true,
        );
        let mut expected: Vec<u8> = vec![0x1B, 0x40, 0x1C, 0x26];
        push_text_header_escpos(&mut expected, "レストラン");
        expected.push(0x0A);
        expected.extend([0x1B, 0x61, 0x01, 0x1D, 0x21, 0x11]);
        push_line(&mut expected, "領収書");
        expected.extend([0x1D, 0x21, 0x00]);
        expected.extend([0x1B, 0x61, 0x00]);
        push_line(&mut expected, "2026/11/20 21:00");
        push_line(&mut expected, "T-3");
        push_line(&mut expected, &"-".repeat(42));
        push_item(&mut expected, ESCPOS, "唐揚げ定食", "×1", "￥600");
        push_item(&mut expected, ESCPOS, "ウーロン茶", "×2", "￥500");
        push_line(&mut expected, "  サイズ: 大盛り");
        push_line(&mut expected, &"-".repeat(42));
        push_line(&mut expected, &padded_row("小計 (3点)", 25, "￥1,100"));
        expected.extend([0x1B, 0x45, 0x01, 0x1D, 0x21, 0x11]);
        push_line(&mut expected, &padded_row("合計", 10, "￥1,100"));
        expected.extend([0x1D, 0x21, 0x00, 0x1B, 0x45, 0x00]);
        push_line(&mut expected, &padded_row("10%対象", 28, "￥1,100"));
        push_line(&mut expected, "  (内消費税 ￥100)");
        push_line(&mut expected, &padded_row("現金", 31, "￥1,100"));
        push_line(&mut expected, &"-".repeat(42));
        expected.extend([0x1B, 0x61, 0x01]);
        push_line(&mut expected, "ありがとうございました");
        push_line(&mut expected, "またのご来店をお待ちしております");
        expected.extend([0x1B, 0x61, 0x00]);
        expected.extend([0x1B, 0x70, 0x00, 0x3C, 0x78]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1D, 0x56, 0x42, 0x00]);
        assert_eq!(bytes, expected);
    }

    /// The amounts of the text rows (RW-06): beside the label
    /// when they fit, whole on their own line when they do not.
    #[test]
    fn text_row_amounts_never_split() {
        use super::{receipt_row, text_width};
        assert_eq!(receipt_row("合計", 800, 12), ["合計   ￥800"]);
        assert_eq!(receipt_row("合計", 800, 10), ["合計 ￥800"]);
        assert_eq!(receipt_row("合計", 800, 9), ["合計", "    ￥800"]);
        let long = "お会計値引き 常連のお客様への感謝をこめた特別割引クーポン";
        for columns in [48, 46, 32, 30, 24, 23, 16, 15] {
            for label in ["", "小計 (999点)", "合計", "10%対象", long] {
                for yen in [1, 550, 99_999, 100_000, 1_000_000, -1_000_000] {
                    let rows = receipt_row(label, yen, columns);
                    let amount = super::display_price(yen);
                    assert!(rows.last().unwrap().ends_with(&amount));
                    assert!(rows.iter().all(|row| text_width(row) <= columns));
                }
            }
        }
    }

    /// The complete receipt (RP-14), pinned byte for
    /// byte from the layout rules: the profile's address,
    /// phone and registration number in the header; the
    /// 8% line's ※ marker with its footnote; お預かり
    /// ahead of お釣り. Padding is hand-computed for the
    /// 42-column rows (label width + spaces + amount
    /// width = 42): ￥108/￥600/￥708/￥292 are 5 wide,
    /// ￥1,000 is 7; 8%対象 is 6, 10%対象 7, 合計/現金 4,
    /// お預かり 8, お釣り 6.
    #[test]
    fn escpos_receipt_full_profile_bytes_are_pinned() {
        let shop = super::ReceiptShop {
            name: "レストラン".to_string(),
            address: "東京都小金井市1-2-3".to_string(),
            phone: "042-000-0000".to_string(),
            invoice_number: "T1234567890123".to_string(),
            issuer_name: String::new(),
            reprint: false,
        };
        let lines = vec![
            super::ReceiptLine {
                name: "パン".to_string(),
                quantity: 1,
                line_total_yen: 108,
                options: Vec::new(),
                tax_rate: 8,
                discount_text: None,
            },
            super::ReceiptLine {
                name: "唐揚げ定食".to_string(),
                quantity: 1,
                line_total_yen: 600,
                options: Vec::new(),
                tax_rate: 10,
                discount_text: None,
            },
        ];
        let bytes = render_receipt::<Ticket>(
            &shop,
            "T-3",
            "2026/11/20 21:00",
            &lines,
            &[(8, 108, 8), (10, 600, 54)],
            708,
            &[("現金".to_string(), 708)],
            1000,
            292,
            true,
        );
        let mut expected: Vec<u8> = vec![0x1B, 0x40, 0x1C, 0x26];
        push_text_header_escpos(&mut expected, "レストラン");
        push_line(&mut expected, "東京都小金井市1-2-3");
        push_line(&mut expected, "TEL 042-000-0000");
        push_line(&mut expected, "登録番号 T1234567890123");
        expected.push(0x0A);
        expected.extend([0x1B, 0x61, 0x01, 0x1D, 0x21, 0x11]);
        push_line(&mut expected, "領収書");
        expected.extend([0x1D, 0x21, 0x00]);
        expected.extend([0x1B, 0x61, 0x00]);
        push_line(&mut expected, "2026/11/20 21:00");
        push_line(&mut expected, "T-3");
        push_line(&mut expected, &"-".repeat(42));
        push_item(&mut expected, ESCPOS, "パン", "×1 ※", "￥108");
        push_item(&mut expected, ESCPOS, "唐揚げ定食", "×1", "￥600");
        push_line(&mut expected, &"-".repeat(42));
        push_line(&mut expected, &padded_row("小計 (2点)", 27, "￥708"));
        expected.extend([0x1B, 0x45, 0x01, 0x1D, 0x21, 0x11]);
        push_line(&mut expected, &padded_row("合計", 12, "￥708"));
        expected.extend([0x1D, 0x21, 0x00, 0x1B, 0x45, 0x00]);
        push_line(&mut expected, &padded_row("8%対象", 31, "￥108"));
        push_line(&mut expected, "  (内消費税 ￥8)");
        push_line(&mut expected, &padded_row("10%対象", 30, "￥600"));
        push_line(&mut expected, "  (内消費税 ￥54)");
        push_line(&mut expected, &padded_row("現金", 33, "￥708"));
        push_line(&mut expected, &padded_row("お預かり", 27, "￥1,000"));
        push_line(&mut expected, &padded_row("お釣り", 31, "￥292"));
        push_line(&mut expected, &"-".repeat(42));
        push_line(&mut expected, "※は軽減税率対象です");
        expected.extend([0x1B, 0x61, 0x01]);
        push_line(&mut expected, "ありがとうございました");
        push_line(&mut expected, "またのご来店をお待ちしております");
        expected.extend([0x1B, 0x61, 0x00]);
        expected.extend([0x1B, 0x70, 0x00, 0x3C, 0x78]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1D, 0x56, 0x42, 0x00]);
        assert_eq!(bytes, expected);
    }
}
