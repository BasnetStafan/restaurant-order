//! The kitchen slip's dish and note lines as printer rasters.
//!
//! Printer text comes in whole sizes only (1x, 2x, 3x). These
//! lines print at sizes in between, so they are drawn here and
//! sent as pictures, the same on both printer families. The
//! embedded font is monospaced on the printer's own grid: a
//! Latin character is one column, a full-width character two.

use std::sync::OnceLock;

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
        static BOLD_FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
        static REGULAR_FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
        let (cell, bytes) = match self {
            Self::Dish => (&BOLD_FONT, BOLD),
            Self::Note => (&REGULAR_FONT, REGULAR),
        };
        cell.get_or_init(|| {
            fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
                .inspect_err(|e| tracing::error!("kitchen slip font failed to load: {e}"))
                .ok()
        })
        .as_ref()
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
    let glyph = |c: char| {
        if c.is_whitespace() || font.lookup_glyph_index(c) != 0 {
            c
        } else {
            PLACEHOLDER
        }
    };
    let advance = |c: char| font.metrics(glyph(c), px).advance_width;
    let width = lines
        .iter()
        .map(|line| line.chars().map(advance).sum::<f32>())
        .fold(0.0, f32::max)
        .ceil() as u32;
    let width = width.min(columns_to_dots(usize::MAX)).next_multiple_of(8);
    let mut canvas = Bits::blank(width, height);
    for (n, line) in lines.iter().enumerate() {
        let baseline = i64::from(top + n as u32 * line_height);
        let mut pen = 0.0f32;
        for c in line.chars() {
            let (metrics, coverage) = font.rasterize(glyph(c), px);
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
}
