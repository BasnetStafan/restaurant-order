//! Writes a bill slip's bytes for one paper, to look at the
//! layout without a printer: `receipt_sample star|escpos 80|58
//! OUT.bin [qr]`, with `qr` a table's QR slip instead. The lines
//! are real menu names, short and long.
//! Not part of the server.

use app::escpos::{
    ReceiptLine, ReceiptShop, Ticket, paper_columns, render_bill_slip, render_table_qr,
    starprnt_columns,
};
use app::starprnt::StarTicket;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (family, paper, out, qr) = match args.as_slice() {
        [family, paper, out] => (family, paper, out, false),
        [family, paper, out, kind] if kind == "qr" => (family, paper, out, true),
        _ => panic!("usage: receipt_sample star|escpos 80|58 OUT.bin [qr]"),
    };
    let paper: u16 = paper.parse().expect("the paper width in mm");
    let shop = ReceiptShop {
        name: "Timmur".to_string(),
        address: String::new(),
        phone: String::new(),
        invoice_number: String::new(),
        issuer_name: String::new(),
        reprint: false,
    };
    let lines: Vec<ReceiptLine> = [
        ("スチームモモ（ベジタブル）", 1, 550),
        ("スチームモモ（チキン）", 1, 600),
        ("ムラコアチャール", 1, 350),
        ("パニプリ", 1, 500),
        ("バトマスサデコ", 1, 500),
        ("ティムル・モモサデコ（ベジタブル）", 1, 800),
        ("チリモモ（ベジタブル）", 1, 700),
        ("ドライ／ギロ・チャットパット（ティムル入り）", 1, 600),
        ("スチームモモ（ベジタブル）", 20, 100_000),
        (
            "ドライ／ギロ・チャットパット（ティムル入り）",
            99,
            1_000_000,
        ),
    ]
    .into_iter()
    .map(|(name, quantity, line_total_yen)| ReceiptLine {
        name: name.to_string(),
        quantity,
        line_total_yen,
        options: Vec::new(),
        tax_rate: 10,
        discount_text: None,
    })
    .collect();
    let total: i64 = lines.iter().map(|line| line.line_total_yen).sum();
    let (place, time) = ("テーブル 5", "2026-12-28 21:46");
    let tax = [(10, total, total * 10 / 110)];
    let bytes = if qr {
        let url = "https://shop.example/t/0123456789abcdef";
        let (ja, en) = (
            app::staff_text::QR_SCAN_LINE_JA,
            app::staff_text::QR_SCAN_LINE_EN,
        );
        if family == "star" {
            let columns = starprnt_columns(paper);
            render_table_qr::<StarTicket>(&shop.name, "5", "", url, ja, en, columns)
        } else {
            render_table_qr::<Ticket>(&shop.name, "5", "", url, ja, en, paper_columns(paper))
        }
    } else if family == "star" {
        let columns = starprnt_columns(paper);
        render_bill_slip::<StarTicket>(&shop, place, time, &lines, &tax, total, None, None, columns)
    } else {
        let columns = paper_columns(paper);
        render_bill_slip::<Ticket>(&shop, place, time, &lines, &tax, total, None, None, columns)
    };
    std::fs::write(out, bytes).expect("the output file is writable");
}
