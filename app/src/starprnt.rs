//! StarPRNT rendering for the Star mC-Print series
//! (mC-Print3).
//!
//! The mC-Print line speaks StarPRNT only — it has no
//! ESC/POS mode — so this builder supplies the StarPRNT
//! command bytes for the shared ticket layout in
//! `crate::escpos`. Text is Shift_JIS with kanji mode
//! on (ESC $ 1), the same encoder the ESC/POS builder
//! uses. Command references are to the StarPRNT
//! Command Specifications, Rev. 2.13.

use crate::escpos::TicketBuilder;

/// A ticket under construction on a StarPRNT printer:
/// bytes accumulate, the caller finishes with the cut.
pub struct StarTicket {
    bytes: Vec<u8>,
}

impl TicketBuilder for StarTicket {
    fn new() -> Self {
        let mut ticket = StarTicket { bytes: Vec::new() };
        ticket.bytes.extend_from_slice(&[0x1B, 0x40]); // ESC @
        ticket.bytes.extend_from_slice(&[0x1B, 0x24, 0x01]); // ESC $ 1 (kanji on)
        // The space added around each character starts from the
        // printer's memory switches (2 dots per full-width
        // character on the MCP31LB, which pushed amounts off the
        // line). Set to none, a column is 12 dots on any printer:
        // ESC s 0 0 (full-width), ESC SP 0 (half-width).
        ticket.bytes.extend_from_slice(&[0x1B, 0x73, 0x00, 0x00]);
        ticket.bytes.extend_from_slice(&[0x1B, 0x20, 0x00]);
        ticket
    }

    fn line(&mut self, text: &str) -> &mut Self {
        self.bytes
            .extend_from_slice(&crate::escpos::encode_ticket_text(text));
        self.bytes.push(0x0A);
        self
    }

    fn blank(&mut self) -> &mut Self {
        self.bytes.push(0x0A);
        self
    }

    /// Bold on (ESC E) / off (ESC F): unlike ESC/POS,
    /// StarPRNT splits these into two commands with no
    /// parameter byte.
    fn bold(&mut self, on: bool) -> &mut Self {
        self.bytes
            .extend_from_slice(if on { &[0x1B, 0x45] } else { &[0x1B, 0x46] });
        self
    }

    /// Double width+height on/off (ESC i n1 n2: n1 the
    /// height magnification, n2 the width; 1 = ×2,
    /// 0 = ×1).
    fn double(&mut self, on: bool) -> &mut Self {
        let n = u8::from(on);
        self.bytes.extend_from_slice(&[0x1B, 0x69, n, n]);
        self
    }

    /// Triple width+height on/off (ESC i n1 n2, 2 = ×3).
    fn triple(&mut self, on: bool) -> &mut Self {
        let n = if on { 2 } else { 0 };
        self.bytes.extend_from_slice(&[0x1B, 0x69, n, n]);
        self
    }

    /// The large lines are measured two columns inside the
    /// slip's text width.
    fn triple_columns(columns: usize) -> usize {
        columns.saturating_sub(2) / 3
    }

    /// Alignment: 0 left, 1 centre, 2 right (ESC GS a).
    fn align(&mut self, mode: u8) -> &mut Self {
        self.bytes.extend_from_slice(&[0x1B, 0x1D, 0x61, mode]);
        self
    }

    /// A raster (ESC GS S: raster graphics, m=1
    /// monochrome; x = bytes per row, y = dots, n=0
    /// black; the packed rows follow).
    fn raster(&mut self, raster: &crate::logo_raster::LogoRaster) -> &mut Self {
        if raster.height_dots == 0 {
            return self;
        }
        self.bytes.extend_from_slice(&[0x1B, 0x1D, 0x53, 0x01]);
        self.bytes
            .extend_from_slice(&raster.bytes_per_row.to_le_bytes());
        self.bytes
            .extend_from_slice(&raster.height_dots.to_le_bytes());
        self.bytes.push(0x00);
        self.bytes.extend_from_slice(&raster.data);
        self
    }

    /// ESC GS y: model 2, error correction M, cell size,
    /// store the data (m = 0), print.
    fn qr(&mut self, data: &str) -> &mut Self {
        let len = data.len();
        self.bytes
            .extend_from_slice(&[0x1B, 0x1D, 0x79, 0x53, 0x30, 0x02]);
        self.bytes
            .extend_from_slice(&[0x1B, 0x1D, 0x79, 0x53, 0x31, 0x01]);
        self.bytes
            .extend_from_slice(&[0x1B, 0x1D, 0x79, 0x53, 0x32, crate::escpos::QR_CELL_DOTS]);
        self.bytes.extend_from_slice(&[
            0x1B,
            0x1D,
            0x79,
            0x44,
            0x31,
            0x00,
            (len % 256) as u8,
            (len / 256) as u8,
        ]);
        self.bytes.extend_from_slice(data.as_bytes());
        self.bytes.extend_from_slice(&[0x1B, 0x1D, 0x79, 0x50]);
        self.bytes.push(0x0A);
        self
    }

    /// The cash-drawer kick for external device 1
    /// (§2.3.26, External Device Drive): ESC BEL sets
    /// the pulse width in 10 ms units — 12 on (120 ms)
    /// and 24 off (240 ms), the same pulse the ESC/POS
    /// kick gives — then BEL fires the device in stream
    /// order. The width is set on every kick because
    /// ESC @ does not reset the drive condition, so no
    /// earlier state can change the pulse.
    fn drawer_kick(&mut self) -> &mut Self {
        self.bytes
            .extend_from_slice(&[0x1B, 0x07, 0x0C, 0x18, 0x07]);
        self
    }

    /// Feeds to the cutting position and partial-cuts
    /// (ESC d 3).
    fn cut(mut self) -> Vec<u8> {
        self.bytes.extend_from_slice(&[0x0A, 0x0A, 0x0A]);
        self.bytes.extend_from_slice(&[0x1B, 0x64, 0x03]);
        self.bytes
    }

    /// About half of the three lines `cut` feeds (3 or 4 mm
    /// each, a setting of the printer): ESC J in quarter
    /// millimetres, 5 mm, then the same cut.
    fn cut_close(mut self) -> Vec<u8> {
        self.bytes.extend_from_slice(&[0x1B, 0x4A, 0x14]);
        self.bytes.extend_from_slice(&[0x1B, 0x64, 0x03]);
        self.bytes
    }
}

impl Default for StarTicket {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::StarTicket;
    use crate::escpos::test_support::{
        STARPRNT, contains, padded_row, push_drawn, push_item, push_line,
        push_text_header_starprnt, sample_order, sample_receipt_lines, sample_receipt_shop, sjis,
    };
    use crate::escpos::{
        TicketBuilder, render_formal_receipt, render_kitchen_ticket, render_receipt,
    };
    use crate::slip_text::SlipFace;

    /// The StarPRNT initialisation prefix: ESC @, then
    /// ESC $ 1 switching Shift_JIS kanji mode on, then no space
    /// around full-width (ESC s) or half-width (ESC SP) glyphs.
    const INIT: [u8; 12] = [
        0x1B, 0x40, 0x1B, 0x24, 0x01, 0x1B, 0x73, 0x00, 0x00, 0x1B, 0x20, 0x00,
    ];

    #[test]
    fn star_init_and_cut_bytes() {
        let mut ticket = StarTicket::new();
        ticket.line("A");
        let bytes = ticket.cut();
        let mut expected = INIT.to_vec();
        expected.extend([b'A', 0x0A]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1B, 0x64, 0x03]);
        assert_eq!(bytes, expected);
        assert!(bytes.starts_with(&INIT));
    }

    /// Bold is two separate commands with NO parameter
    /// byte (ESC E on, ESC F off) — the sharpest
    /// difference from ESC/POS's ESC E n.
    #[test]
    fn star_bold_on_off_have_no_parameter_byte() {
        let mut ticket = StarTicket::new();
        ticket.bold(true).line("太字").bold(false);
        let bytes = ticket.cut();
        let mut expected = INIT.to_vec();
        expected.extend([0x1B, 0x45]);
        push_line(&mut expected, "太字");
        expected.extend([0x1B, 0x46]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1B, 0x64, 0x03]);
        assert_eq!(bytes, expected);
    }

    #[test]
    fn star_align_uses_esc_gs_a() {
        let mut ticket = StarTicket::new();
        ticket.align(0).align(1).align(2);
        let bytes = ticket.cut();
        let mut expected = INIT.to_vec();
        expected.extend([0x1B, 0x1D, 0x61, 0x00]);
        expected.extend([0x1B, 0x1D, 0x61, 0x01]);
        expected.extend([0x1B, 0x1D, 0x61, 0x02]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1B, 0x64, 0x03]);
        assert_eq!(bytes, expected);
    }

    #[test]
    fn star_double_uses_esc_i() {
        let mut ticket = StarTicket::new();
        ticket.double(true).double(false);
        let bytes = ticket.cut();
        let mut expected = INIT.to_vec();
        expected.extend([0x1B, 0x69, 0x01, 0x01]);
        expected.extend([0x1B, 0x69, 0x00, 0x00]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1B, 0x64, 0x03]);
        assert_eq!(bytes, expected);
    }

    /// The drawer kick (§2.3.26): ESC BEL 12 24 sets a
    /// 120 ms on / 240 ms off pulse (10 ms units), BEL
    /// fires external device 1.
    #[test]
    fn star_drawer_kick_sets_pulse_width_then_fires_bel() {
        let mut ticket = StarTicket::new();
        ticket.drawer_kick();
        let bytes = ticket.cut();
        assert!(contains(&bytes, &[0x1B, 0x07, 0x0C, 0x18, 0x07]));
        let mut expected = INIT.to_vec();
        expected.extend([0x1B, 0x07, 0x0C, 0x18, 0x07]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1B, 0x64, 0x03]);
        assert_eq!(bytes, expected);
    }

    /// The full kitchen ticket in StarPRNT: the shared
    /// layout, Star's command bytes, Shift_JIS text.
    #[test]
    fn star_kitchen_ticket_bytes() {
        let order = sample_order();
        let bytes = render_kitchen_ticket::<StarTicket>(
            "T-3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "kitchen",
            48,
        );
        let mut expected = INIT.to_vec();
        push_line(&mut expected, &"-".repeat(48));
        expected.extend([0x1B, 0x45]);
        push_line(&mut expected, "T-3");
        expected.extend([0x1B, 0x46]);
        push_line(&mut expected, "Order #42  2026/11/20 21:00");
        push_line(&mut expected, &"-".repeat(48));
        push_drawn(
            &mut expected,
            STARPRNT,
            SlipFace::Dish,
            &["Fried chicken set x1"],
        );
        push_line(&mut expected, "  Size: Large");
        push_drawn(
            &mut expected,
            STARPRNT,
            SlipFace::Note,
            &["  Note: アレルギー: 卵"],
        );
        push_line(&mut expected, &"-".repeat(48));
        expected.extend([0x1B, 0x4A, 0x14, 0x1B, 0x64, 0x03]);
        assert_eq!(bytes, expected);
        assert!(!contains(&bytes, &sjis("ウーロン茶")));
    }

    /// The cancellation stamp in StarPRNT: ESC i double
    /// size around ESC E / ESC F bold.
    #[test]
    fn star_cancelled_ticket_marks_double_and_bold() {
        let mut order = sample_order();
        order.order.status = "cancelled".to_string();
        let bytes = render_kitchen_ticket::<StarTicket>(
            "T-3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "kitchen",
            48,
        );
        let mut segment = vec![0x1B, 0x69, 0x01, 0x01, 0x1B, 0x45];
        segment.extend(sjis("CANCELLED"));
        segment.push(0x0A);
        segment.extend([0x1B, 0x46, 0x1B, 0x69, 0x00, 0x00]);
        assert!(contains(&bytes, &segment));
    }

    /// The full receipt in StarPRNT, same layout and
    /// 42-column rows as the ESC/POS pin (padding counts
    /// 37 / 28 / 31 — see the escpos tests).
    /// The formal receipt in StarPRNT: the emblem rides
    /// as ESC GS S raster graphics (never the ESC/POS
    /// GS v 0), the layout lines match the ESC/POS
    /// rendering, and there is no drawer kick.
    #[test]
    fn star_formal_receipt_layout_and_no_kick() {
        let bytes = render_formal_receipt::<StarTicket>(
            &sample_receipt_shop(),
            "2026年12月19日",
            "株式会社テスト",
            "お食事代",
            5670,
            &[(10, 5670, 515)],
            false,
            46,
        );
        assert!(contains(&bytes, &[0x1B, 0x1D, 0x53, 0x01]));
        assert!(!contains(&bytes, &[0x1D, 0x76, 0x30]));
        assert!(contains(&bytes, &sjis("領収書")));
        assert!(contains(&bytes, &sjis("株式会社テスト 様")));
        assert!(contains(&bytes, &sjis("金 ￥5,670 ―")));
        assert!(contains(&bytes, &sjis("但し お食事代 として")));
        // StarPRNT kicks with an ESC BEL pulse train;
        // the full sequence is absent here.
        assert!(!contains(&bytes, &[0x1B, 0x07, 0x0C, 0x18, 0x07]));
    }

    #[test]
    fn star_receipt_bytes() {
        let bytes = render_receipt::<StarTicket>(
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
        let mut expected = INIT.to_vec();
        push_text_header_starprnt(&mut expected, "レストラン");
        expected.push(0x0A);
        expected.extend([0x1B, 0x1D, 0x61, 0x01, 0x1B, 0x69, 0x01, 0x01]);
        push_line(&mut expected, "領収書");
        expected.extend([0x1B, 0x69, 0x00, 0x00]);
        expected.extend([0x1B, 0x1D, 0x61, 0x00]);
        push_line(&mut expected, "2026/11/20 21:00");
        push_line(&mut expected, "T-3");
        push_line(&mut expected, &"-".repeat(42));
        push_item(&mut expected, STARPRNT, "唐揚げ定食", "×1", "￥600");
        push_item(&mut expected, STARPRNT, "ウーロン茶", "×2", "￥500");
        push_line(&mut expected, "  サイズ: 大盛り");
        push_line(&mut expected, &"-".repeat(42));
        push_line(&mut expected, &padded_row("小計 (3点)", 25, "￥1,100"));
        expected.extend([0x1B, 0x45, 0x1B, 0x69, 0x01, 0x01]);
        push_line(&mut expected, &padded_row("合計", 10, "￥1,100"));
        expected.extend([0x1B, 0x69, 0x00, 0x00, 0x1B, 0x46]);
        push_line(&mut expected, &padded_row("10%対象", 28, "￥1,100"));
        push_line(&mut expected, "  (内消費税 ￥100)");
        push_line(&mut expected, &padded_row("現金", 31, "￥1,100"));
        push_line(&mut expected, &"-".repeat(42));
        expected.extend([0x1B, 0x1D, 0x61, 0x01]);
        push_line(&mut expected, "ありがとうございました");
        push_line(&mut expected, "またのご来店をお待ちしております");
        expected.extend([0x1B, 0x1D, 0x61, 0x00]);
        expected.extend([0x1B, 0x07, 0x0C, 0x18, 0x07]);
        expected.extend([0x0A, 0x0A, 0x0A, 0x1B, 0x64, 0x03]);
        assert_eq!(bytes, expected);
    }

    /// No ESC/POS-only sequence may leak into StarPRNT
    /// output: GS V cut (1D 56), ESC p kick (1B 70) and
    /// GS ! double (1D 21) belong to the other family.
    /// The Shift_JIS text of the items, the tax rows
    /// and the total must all be present.
    #[test]
    fn star_output_has_no_escpos_only_sequences() {
        let mut order = sample_order();
        order.order.status = "cancelled".to_string();
        let kitchen = render_kitchen_ticket::<StarTicket>(
            "T-3",
            "2026/11/20 21:00",
            &order,
            "kitchen",
            "kitchen",
            48,
        );
        let receipt = render_receipt::<StarTicket>(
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
        for bytes in [&kitchen, &receipt] {
            assert!(!contains(bytes, &[0x1D, 0x56]), "GS V cut leaked");
            assert!(!contains(bytes, &[0x1B, 0x70]), "ESC p kick leaked");
            assert!(!contains(bytes, &[0x1D, 0x21]), "GS ! double leaked");
        }
        let mut dish = Vec::new();
        push_drawn(
            &mut dish,
            STARPRNT,
            SlipFace::Dish,
            &["Fried chicken set x1"],
        );
        assert!(contains(&kitchen, &dish));
        let mut item = Vec::new();
        push_item(&mut item, STARPRNT, "唐揚げ定食", "×1", "￥600");
        assert!(contains(&receipt, &item));
        assert!(contains(&receipt, &sjis("10%対象")));
        assert!(contains(&receipt, &sjis("合計")));
    }

    /// The complete receipt in StarPRNT (RP-14): the
    /// shared layout carries the profile header lines,
    /// the ※ marker and footnote, and お預かり — the
    /// byte-exact pin for this content lives with the
    /// ESC/POS tests (one layout, two command sets).
    #[test]
    fn star_receipt_full_profile_content() {
        let shop = crate::escpos::ReceiptShop {
            name: "レストラン".to_string(),
            address: "東京都小金井市1-2-3".to_string(),
            phone: "042-000-0000".to_string(),
            invoice_number: "T1234567890123".to_string(),
            issuer_name: String::new(),
            reprint: false,
        };
        let lines = vec![crate::escpos::ReceiptLine {
            name: "パン".to_string(),
            quantity: 1,
            line_total_yen: 108,
            options: Vec::new(),
            tax_rate: 8,
            discount_text: None,
        }];
        let bytes = render_receipt::<StarTicket>(
            &shop,
            "T-3",
            "2026/11/20 21:00",
            &lines,
            &[(8, 108, 8)],
            108,
            &[("現金".to_string(), 108)],
            200,
            92,
            false,
        );
        for text in [
            "東京都小金井市1-2-3",
            "TEL 042-000-0000",
            "登録番号 T1234567890123",
            "※は軽減税率対象です",
            "お預かり",
            "お釣り",
        ] {
            assert!(contains(&bytes, &sjis(text)), "missing {text}");
        }
        let mut item = Vec::new();
        push_item(&mut item, STARPRNT, "パン", "×1 ※", "￥108");
        assert!(contains(&bytes, &item));
        assert!(
            !contains(&bytes, &[0x1B, 0x70, 0x00, 0x3C, 0x78]),
            "ESC p kick leaked"
        );
    }

    /// Printer text as it breaks on 576-dot paper when each
    /// full-width character advances `wide` dots.
    fn on_paper(text: &str, wide: usize) -> Vec<String> {
        let (mut lines, mut x) = (vec![String::new()], 0);
        for c in text.chars() {
            let dots = if c.is_ascii() { 12 } else { wide };
            if x + dots > 576 {
                lines.push(String::new());
                x = 0;
            }
            lines.last_mut().unwrap().push(c);
            x += dots;
        }
        lines
    }

    /// RW-07: the item lines of the 2026-12-28 papers, as sent
    /// then (46 columns), break where the paper did when a
    /// full-width character advances 26 dots (24 plus the
    /// printer's own spacing) and at no other width; at the 24
    /// dots every slip now sets, the amounts stay whole.
    #[test]
    fn the_photographed_splits_are_two_dots_of_spacing() {
        let long = "ドライ／ギロ・チャットパット（ティムル入り） ×1";
        let row = |label: &str, spaces, amount| padded_row(label, spaces, amount);
        let printed = [
            (row("スチームモモ（ベジタブル） ×1", 11, "￥550"), "0"),
            (row("スチームモモ（チキン） ×1", 15, "￥600"), "0"),
            (row("ムラコアチャール ×1", 21, "￥350"), ""),
            (row("パニプリ ×1", 29, "￥500"), ""),
            (row("バトマスサデコ ×1", 23, "￥500"), ""),
            (
                row("ティムル・モモサデコ（ベジタブル） ×1", 3, "￥800"),
                "00",
            ),
            (row("チリモモ（ベジタブル） ×1", 15, "￥700"), "0"),
            (long.to_string(), " ×1"),
        ];
        let matches = |wide| {
            printed
                .iter()
                .filter(|(text, rest)| on_paper(text, wide)[1..].concat() == *rest)
                .count()
        };
        assert_eq!(matches(26), printed.len());
        assert!((20..=32).all(|wide| wide == 26 || matches(wide) < printed.len()));
        for (text, _) in &printed[..7] {
            assert_eq!(on_paper(text, 24).len(), 1);
        }
    }
}
