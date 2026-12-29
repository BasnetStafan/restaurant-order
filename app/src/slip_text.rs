//! The kitchen slip's dish and note lines, and the receipt's
//! item rows, as printer rasters.
//!
//! Printer text comes in whole sizes only (1x, 2x, 3x). These
//! lines print at sizes in between, so they are drawn here and
//! sent as pictures, the same on both printer families. The
//! embedded font is monospaced on the printer's own grid: a
//! Latin character is one column, a full-width character two.

use std::sync::OnceLock;

use crate::escpos::text_width;
use crate::logo_raster::{Bits, LogoRaster, columns_to_dots};

/// The slip's font, Latin and Japanese (the characters of
/// Shift_JIS, plus accented Latin); licence in
/// slip-mono-OFL.txt.
const BOLD: &[u8] = include_bytes!("../../views/assets/fonts/slip-mono-bold.otf");
const REGULAR: &[u8] = include_bytes!("../../views/assets/fonts/slip-mono-regular.otf");

/// Printed in place of a character the font cannot draw, as
/// `encode_ticket_text` does on printer text.
const PLACEHOLDER: char = '・';

/// The height of printer text at 1x, in dots; a character is
/// half as wide.
const TEXT_DOTS: f32 = 24.0;

/// Per em: the distance between two lines, and the room above
/// the first baseline (accented capitals) and below the last
/// (descenders). Nothing the font draws is cut off.
const LINE_EM: f32 = 1.15;
const TOP_EM: f32 = 1.03;
const BOTTOM_EM: f32 = 0.30;

/// The dish name on a receipt row: its size in dots per em
/// (printer text is 24), the half-width columns of one name line
/// (10 full-width characters; owner decision 2026-12-28), and
/// the least space between name, quantity and amount.
const ITEM_NAME_DOTS: f32 = 20.0;
const ITEM_NAME_COLUMNS: usize = 20;
const ITEM_GAP_DOTS: u32 = 12;

/// The ink threshold on a glyph's coverage (0–255).
const INK: u8 = 110;

/// The two drawn line styles of the kitchen slip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlipFace {
    /// The dish and its quantity: bold, 1.8x printer text (60%
    /// of 3x; owner decision 2026-12-28).
    Dish,
    /// The guest's note: 1.3x printer text.
    Note,
}

impl SlipFace {
    /// The size in dots per em.
    fn px(self) -> f32 {
        match self {
            Self::Dish => TEXT_DOTS * 1.8,
            Self::Note => TEXT_DOTS * 1.3,
        }
    }

    /// The columns of this style on paper `paper_columns` text
    /// columns wide.
    pub fn columns(self, paper_columns: usize) -> usize {
        (columns_to_dots(paper_columns) as f32 / (self.px() / 2.0)) as usize
    }

    fn font(self) -> Option<&'static fontdue::Font> {
        match self {
            Self::Dish => bold_font(),
            Self::Note => regular_font(),
        }
    }
}

fn load(bytes: &[u8]) -> Option<fontdue::Font> {
    fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
        .inspect_err(|e| tracing::error!("slip font failed to load: {e}"))
        .ok()
}

fn bold_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| load(BOLD)).as_ref()
}

fn regular_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| load(REGULAR)).as_ref()
}

/// The character itself, or the placeholder when the font has
/// no glyph for it.
fn drawable(font: &fontdue::Font, c: char) -> char {
    if c.is_whitespace() || font.lookup_glyph_index(c) != 0 {
        c
    } else {
        PLACEHOLDER
    }
}

/// The width of a line drawn at `px`, in dots.
fn line_dots(font: &fontdue::Font, px: f32, line: &str) -> f32 {
    line.chars()
        .map(|c| font.metrics(drawable(font, c), px).advance_width)
        .sum()
}

/// Draws one line at `px`, its left edge at `x`.
fn draw_line(canvas: &mut Bits, font: &fontdue::Font, px: f32, x: u32, baseline: i64, line: &str) {
    let mut pen = x as f32;
    for c in line.chars() {
        let (metrics, coverage) = font.rasterize(drawable(font, c), px);
        let left = pen.round() as i64 + i64::from(metrics.xmin);
        let glyph_top = baseline - metrics.height as i64 - i64::from(metrics.ymin);
        for y in 0..metrics.height {
            for x in 0..metrics.width {
                if coverage[y * metrics.width + x] >= INK {
                    canvas.set(left + x as i64, glyph_top + y as i64);
                }
            }
        }
        pen += metrics.advance_width;
    }
}

/// Draws the lines, one under the other and left-aligned, as
/// one raster as wide as the longest. Lines are expected to fit
/// [`SlipFace::columns`]; the raster never exceeds the 80 mm
/// roll. `None` when the font does not load; the caller then
/// prints the lines as printer text.
pub fn slip_raster(face: SlipFace, lines: &[String]) -> Option<LogoRaster> {
    let font = face.font()?;
    let px = face.px();
    let line_height = (px * LINE_EM).ceil() as u32;
    let top = (px * TOP_EM).ceil() as u32;
    let below_first = line_height * (lines.len() as u32).saturating_sub(1);
    let height = top + below_first + (px * BOTTOM_EM).ceil() as u32;
    let width = lines
        .iter()
        .map(|line| line_dots(font, px, line))
        .fold(0.0, f32::max)
        .ceil() as u32;
    let width = width.min(columns_to_dots(usize::MAX)).next_multiple_of(8);
    let mut canvas = Bits::blank(width, height);
    for (n, line) in lines.iter().enumerate() {
        let baseline = i64::from(top + n as u32 * line_height);
        draw_line(&mut canvas, font, px, 0, baseline, line);
    }
    Some(canvas.pack())
}

/// The dots of a text at printer text size.
fn text_dots(text: &str) -> u32 {
    columns_to_dots(text_width(text))
}

/// The half-width columns one line of the dish name may take
/// beside this quantity and amount: 20, fewer only when a large
/// amount leaves less room (58 mm paper).
fn item_name_columns(quantity: &str, amount: &str, paper_columns: usize) -> usize {
    let taken = text_dots(quantity) + text_dots(amount) + 2 * ITEM_GAP_DOTS;
    let room = columns_to_dots(paper_columns).saturating_sub(taken);
    ((room as f32 / (ITEM_NAME_DOTS / 2.0)) as usize).clamp(2, ITEM_NAME_COLUMNS)
}

/// The lines of the dish name on a receipt row.
pub fn item_name_lines(
    name: &str,
    quantity: &str,
    amount: &str,
    paper_columns: usize,
) -> Vec<String> {
    wrap_name(name, item_name_columns(quantity, amount, paper_columns))
}

/// A name as lines none wider than `width` half-width columns,
/// broken at a space, after `・` or `／`, or before a bracket;
/// inside a piece only when it is wider than a line.
fn wrap_name(name: &str, width: usize) -> Vec<String> {
    let mut pieces = vec![String::new()];
    let mut previous = ' ';
    for c in name.trim().chars() {
        if matches!(previous, ' ' | '\u{3000}' | '・' | '／' | '/') || matches!(c, '（' | '(') {
            pieces.push(String::new());
        }
        if let Some(piece) = pieces.last_mut() {
            piece.push(c);
        }
        previous = c;
    }
    let mut lines = vec![String::new()];
    for piece in pieces {
        let fits = |line: &str, more: &str| text_width(format!("{line}{more}").trim_end()) <= width;
        if !lines.last().is_some_and(|line| fits(line, &piece)) {
            lines.push(String::new());
        }
        for c in piece.chars() {
            if !lines.last().is_some_and(|line| fits(line, &c.to_string())) {
                lines.push(String::new());
            }
            if let Some(line) = lines.last_mut() {
                line.push(c);
            }
        }
    }
    lines.retain_mut(|line| {
        *line = line.trim().to_string();
        !line.is_empty()
    });
    lines
}

/// One item row of a receipt as a raster: the name, small, at
/// most 10 full-width characters to a line; on its first line
/// the quantity, and the amount against the right edge, both at
/// printer text size. A picture has no line breaks, so the
/// amount cannot split. `None` when the font does not load.
pub fn item_raster(
    name: &str,
    quantity: &str,
    amount: &str,
    paper_columns: usize,
) -> Option<LogoRaster> {
    let font = regular_font()?;
    let lines = item_name_lines(name, quantity, amount, paper_columns);
    let line_height = (ITEM_NAME_DOTS * LINE_EM).ceil() as u32;
    let top = (TEXT_DOTS * TOP_EM).ceil() as u32;
    let below_first = line_height * (lines.len() as u32).saturating_sub(1);
    let height = top + below_first + (TEXT_DOTS * BOTTOM_EM).ceil() as u32;
    let width = columns_to_dots(paper_columns);
    let mut canvas = Bits::blank(width, height);
    for (n, line) in lines.iter().enumerate() {
        let baseline = i64::from(top + n as u32 * line_height);
        draw_line(&mut canvas, font, ITEM_NAME_DOTS, 0, baseline, line);
    }
    let name_dots =
        item_name_columns(quantity, amount, paper_columns) as u32 * (ITEM_NAME_DOTS / 2.0) as u32;
    let baseline = i64::from(top);
    let quantity_x = name_dots + ITEM_GAP_DOTS;
    draw_line(&mut canvas, font, TEXT_DOTS, quantity_x, baseline, quantity);
    let amount_x = width.saturating_sub(text_dots(amount));
    draw_line(&mut canvas, font, TEXT_DOTS, amount_x, baseline, amount);
    Some(canvas.pack())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(face: SlipFace, lines: &[&str]) -> LogoRaster {
        let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        slip_raster(face, &lines).expect("the embedded font loads")
    }

    /// The first inked dot column.
    fn ink_start(raster: &LogoRaster) -> usize {
        let bpr = raster.bytes_per_row as usize;
        (0..bpr * 8)
            .find(|x| {
                (0..raster.height_dots as usize)
                    .any(|y| raster.data[y * bpr + x / 8] & (0x80 >> (x % 8)) != 0)
            })
            .expect("some ink")
    }

    /// KS-16: columns per paper, and the letter pitch: 60% of a
    /// 3x column (36 dots) and 130% of a plain one (12).
    #[test]
    fn sizes_and_columns() {
        assert_eq!(SlipFace::Dish.columns(48), 26);
        assert_eq!(SlipFace::Dish.columns(32), 17);
        assert_eq!(SlipFace::Note.columns(48), 36);
        assert_eq!(SlipFace::Note.columns(32), 24);
        for (face, pitch) in [(SlipFace::Dish, 21.6), (SlipFace::Note, 15.6)] {
            let font = face.font().unwrap();
            let advance = |c: char| font.metrics(c, face.px()).advance_width;
            assert!("Mig8()x".chars().all(|c| (advance(c) - pitch).abs() < 0.01));
            assert!(
                "餃子ティ："
                    .chars()
                    .all(|c| (advance(c) - 2.0 * pitch).abs() < 0.01)
            );
        }
    }

    /// A full line stays on the paper, and nothing touches the
    /// raster's top or bottom row (accents, brackets, descenders).
    #[test]
    fn full_lines_fit_the_paper() {
        for paper in [48usize, 32] {
            for face in [SlipFace::Dish, SlipFace::Note] {
                let text: String = "Éjgqyç(W)|"
                    .chars()
                    .cycle()
                    .take(face.columns(paper))
                    .collect();
                let raster = draw(face, &[&text]);
                assert!(u32::from(raster.bytes_per_row) * 8 <= columns_to_dots(paper));
                let bpr = raster.bytes_per_row as usize;
                let last = raster.data.len() - bpr;
                assert!(raster.data[..bpr].iter().all(|byte| *byte == 0));
                assert!(raster.data[last..].iter().all(|byte| *byte == 0));
            }
        }
    }

    #[test]
    fn lines_stack_and_leading_spaces_indent() {
        let one = draw(SlipFace::Dish, &["Samosa x2"]);
        let two = draw(SlipFace::Dish, &["Samosa x2", "x1"]);
        assert_eq!(two.height_dots - one.height_dots, 50);
        // The second line leaves the first as it was.
        let first = one.data.len() * 2 / 3;
        assert_eq!(&two.data[..first], &one.data[..first]);
        let flush = ink_start(&draw(SlipFace::Note, &["Note"]));
        assert!(ink_start(&draw(SlipFace::Note, &["  Note"])) >= flush + 30);
    }

    /// KS-14, KS-15: Japanese is drawn; what the font lacks is
    /// `・`, never a gap.
    #[test]
    fn japanese_is_drawn_and_unknown_characters_are_marked() {
        let font = SlipFace::Dish.font().unwrap();
        for c in "鶏の唐揚げ定食ティムルモモ玉ねぎ抜き①髙é・".chars() {
            assert_ne!(font.lookup_glyph_index(c), 0, "{c}");
        }
        let dots = |text: &str| draw(SlipFace::Dish, &[text]).data;
        assert_eq!(dots("🍜"), dots("・"));
        assert_ne!(dots("餃子"), dots("・・"));
    }

    /// RW-01..RW-04: names wrap at 10 full-width characters, at a
    /// natural break where there is one.
    #[test]
    fn item_names_wrap_at_ten_characters() {
        let wrap = |name: &str| wrap_name(name, ITEM_NAME_COLUMNS);
        assert_eq!(wrap("パニプリ"), ["パニプリ"]);
        assert_eq!(
            wrap("スチームモモ（ベジタブル）"),
            ["スチームモモ", "（ベジタブル）"]
        );
        assert_eq!(
            wrap("ティムル・モモサデコ（ベジタブル）"),
            ["ティムル・モモサデコ", "（ベジタブル）"]
        );
        assert_eq!(
            wrap("ドライ／ギロ・チャットパット（ティムル入り）"),
            ["ドライ／ギロ・", "チャットパット", "（ティムル入り）"]
        );
        assert_eq!(
            wrap("タンドリーミックスグリル"),
            ["タンドリーミックスグ", "リル"]
        );
        assert_eq!(
            wrap("Timmur Momo Sadheko (Veg)"),
            ["Timmur Momo Sadheko", "(Veg)"]
        );
        assert!(wrap("  ").is_empty());
    }

    /// RW-05: every name of the printed menu, any amount to
    /// ￥1,000,000, both papers and command sets: nothing of the
    /// name is lost, no name line is over 10 characters, and
    /// name, quantity and amount keep their distance inside the
    /// paper. The amount is drawn whole, against the right edge
    /// of the first line.
    #[test]
    fn item_rows_keep_the_amount_whole() {
        fn names(value: &serde_json::Value, out: &mut Vec<String>) {
            match value {
                serde_json::Value::Object(map) => {
                    out.extend(map.get("name").and_then(|v| v.as_str()).map(String::from));
                    map.values().for_each(|v| names(v, out));
                }
                serde_json::Value::Array(all) => all.iter().for_each(|v| names(v, out)),
                _ => {}
            }
        }
        let menu = serde_json::from_str(include_str!("../../seed/menu/menu.json")).unwrap();
        let mut all = vec!["W".repeat(100), "漢".repeat(100)];
        names(&menu, &mut all);
        assert!(all.len() > 80, "the menu has its names");
        let font = regular_font().unwrap();
        let bare = |s: &str| s.split_whitespace().collect::<String>();
        for paper in [48usize, 46, 42, 32, 30] {
            let dots = columns_to_dots(paper);
            for amount in ["￥1", "￥550", "￥100,000", "￥1,000,000", "1,000,000円"] {
                for quantity in ["×1", "×99 ※"] {
                    let columns = item_name_columns(quantity, amount, paper);
                    let quantity_end = columns as u32 * 10 + ITEM_GAP_DOTS + text_dots(quantity);
                    assert!(quantity_end + ITEM_GAP_DOTS + text_dots(amount) <= dots);
                    assert!(line_dots(font, TEXT_DOTS, amount) <= text_dots(amount) as f32);
                    if paper >= 42 {
                        assert_eq!(columns, ITEM_NAME_COLUMNS);
                    }
                    for name in &all {
                        let lines = item_name_lines(name, quantity, amount, paper);
                        assert_eq!(bare(&lines.concat()), bare(name));
                        assert!(lines.iter().all(|line| {
                            text_width(line) <= columns
                                && line_dots(font, ITEM_NAME_DOTS, line) <= columns as f32 * 10.0
                        }));
                    }
                }
            }
        }
        // The dots at the right end of the first line are the
        // amount's own, all of them.
        for (paper, amount) in [(46, "￥550"), (30, "￥100,000"), (48, "￥1,000,000")] {
            let row = item_raster("スチームモモ（ベジタブル）", "×1", amount, paper).unwrap();
            let mut alone = Bits::blank(columns_to_dots(paper), u32::from(row.height_dots));
            let x = columns_to_dots(paper) - text_dots(amount);
            draw_line(&mut alone, font, TEXT_DOTS, x, 25, amount);
            let alone = alone.pack();
            let bpr = usize::from(row.bytes_per_row);
            assert_eq!(bpr * 8, columns_to_dots(paper) as usize);
            let from = (x as usize).div_ceil(8);
            for y in 0..usize::from(row.height_dots) {
                let range = y * bpr + from..(y + 1) * bpr;
                assert_eq!(
                    row.data[range.clone()],
                    alone.data[range],
                    "{amount} row {y}"
                );
            }
            assert!(alone.data.iter().any(|byte| *byte != 0));
        }
    }
}
