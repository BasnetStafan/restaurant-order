//! The shop emblem as printer raster data.
//!
//! The customer-facing logo (`views/assets/images/logo.png`)
//! is embedded in the binary and converted to the packed
//! 1-bit raster both printer families consume: rows top to
//! bottom, each row `bytes_per_row` bytes, MSB = leftmost
//! dot, a set bit = a black dot. The artwork is a dark
//! emblem on transparency; pixels composite over white (bare
//! paper) before the threshold, so the disc prints solid and
//! the gold script knocks out of it.
//!
//! Three shapes are built from it:
//! - the large emblem (`logo_raster`, 128 dots), used on the
//!   table QR slip;
//! - the small emblem (`small_logo_raster`, 64 dots,
//!   half of the large one), used on receipts;
//! - the header (`header_raster`): either emblem with the
//!   shop name set beside it in the brand serif,
//!   left-aligned, the way Japanese shop receipts open. A
//!   name the embedded Latin font cannot draw (a Japanese
//!   name, for one) yields `None`, and the caller prints the
//!   emblem and the name as printer text instead.

use std::sync::OnceLock;

/// The embedded customer logo asset.
const LOGO_PNG: &[u8] = include_bytes!("../../views/assets/images/logo.png");

/// The brand serif, bold, Latin only: the shop name in the
/// receipt header. Converted from the site's own display
/// font (same family and licence, see Fraunces-OFL.txt).
const RECEIPT_FONT: &[u8] = include_bytes!("../../views/assets/fonts/fraunces-receipt-bold.ttf");

/// The large emblem's width, about 16 mm: the mark of the
/// table QR slip.
pub const LOGO_WIDTH_DOTS: u32 = 128;

/// The receipt emblem's width, about 8 mm: half of the large
/// one, so the mark sits beside the shop name.
pub const SMALL_LOGO_DOTS: u32 = 64;

/// Space between the emblem and the shop name, in dots.
const HEADER_GAP_DOTS: u32 = 16;

/// The name's starting size in pixels (dots) per em beside the
/// small emblem (it grows with the emblem), and the smallest it may shrink to before a long name falls back
/// to printer text.
const HEADER_NAME_PX: f32 = 46.0;
const HEADER_NAME_MIN_PX: f32 = 28.0;

/// The widest printable line: the 80 mm roll's 576 dots.
const MAX_PRINT_DOTS: u32 = 576;

/// One converted raster, ready to embed in a ticket.
pub struct LogoRaster {
    /// Bytes in one raster row.
    pub bytes_per_row: u16,
    /// Rows in the raster; 0 when the asset failed to
    /// decode, in which case tickets print no emblem.
    pub height_dots: u16,
    /// The packed rows, `bytes_per_row * height_dots` long.
    pub data: Vec<u8>,
}

/// A 1-bit image before packing: `true` = a black dot.
pub(crate) struct Bits {
    width: u32,
    height: u32,
    dots: Vec<bool>,
}

impl Bits {
    pub(crate) fn blank(width: u32, height: u32) -> Self {
        Bits {
            width,
            height,
            dots: vec![false; (width * height) as usize],
        }
    }

    pub(crate) fn set(&mut self, x: i64, y: i64) {
        if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
            self.dots[(y as u32 * self.width + x as u32) as usize] = true;
        }
    }

    fn get(&self, x: u32, y: u32) -> bool {
        self.dots[(y * self.width + x) as usize]
    }

    /// Packs the dots into printer rows; the width rounds up
    /// to whole bytes with paper on the right.
    pub(crate) fn pack(&self) -> LogoRaster {
        let bytes_per_row = self.width.div_ceil(8) as usize;
        let mut data = vec![0u8; bytes_per_row * self.height as usize];
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y) {
                    data[y as usize * bytes_per_row + (x / 8) as usize] |= 0x80 >> (x % 8);
                }
            }
        }
        LogoRaster {
            bytes_per_row: bytes_per_row as u16,
            height_dots: self.height as u16,
            data,
        }
    }
}

/// The emblem scaled to `width` dots and thresholded, or
/// `None` when the asset does not decode.
fn emblem_bits(width: u32) -> Option<Bits> {
    let img = image::load_from_memory(LOGO_PNG).ok()?;
    let rgba = img.to_rgba8();
    let (src_w, src_h) = rgba.dimensions();
    if src_w == 0 || src_h == 0 {
        return None;
    }
    let height = ((u64::from(width) * u64::from(src_h)) / u64::from(src_w)).max(1) as u32;
    let small =
        image::imageops::resize(&rgba, width, height, image::imageops::FilterType::Triangle);
    let mut bits = Bits::blank(width, height);
    for y in 0..height {
        for x in 0..width {
            let px = small.get_pixel(x, y);
            let alpha = u32::from(px[3]);
            // Luminance composited over white: a fully
            // transparent pixel is bare paper.
            let luma =
                (2126 * u32::from(px[0]) + 7152 * u32::from(px[1]) + 72 * u32::from(px[2])) / 10000;
            let over_white = (luma * alpha + 255 * (255 - alpha)) / 255;
            if over_white < 128 {
                bits.set(i64::from(x), i64::from(y));
            }
        }
    }
    Some(bits)
}

fn packed_emblem(width: u32) -> LogoRaster {
    emblem_bits(width)
        .map(|bits| bits.pack())
        .unwrap_or(LogoRaster {
            bytes_per_row: width.div_ceil(8) as u16,
            height_dots: 0,
            data: Vec::new(),
        })
}

/// The large emblem, built on first use.
pub fn logo_raster() -> &'static LogoRaster {
    static RASTER: OnceLock<LogoRaster> = OnceLock::new();
    RASTER.get_or_init(|| packed_emblem(LOGO_WIDTH_DOTS))
}

/// The small receipt emblem, built on first use.
pub fn small_logo_raster() -> &'static LogoRaster {
    static RASTER: OnceLock<LogoRaster> = OnceLock::new();
    RASTER.get_or_init(|| packed_emblem(SMALL_LOGO_DOTS))
}

fn receipt_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        fontdue::Font::from_bytes(RECEIPT_FONT, fontdue::FontSettings::default()).ok()
    })
    .as_ref()
}

/// The printable width, in dots, of a ticket laid out in
/// `columns` text columns (12 dots per column, capped at
/// the 80 mm roll).
pub fn columns_to_dots(columns: usize) -> u32 {
    (u32::try_from(columns)
        .unwrap_or(u32::MAX)
        .saturating_mul(12))
    .min(MAX_PRINT_DOTS)
}

/// The name's advance width at `px`, kerning included.
fn name_width(font: &fontdue::Font, name: &str, px: f32) -> f32 {
    let mut width = 0.0;
    let mut previous: Option<char> = None;
    for c in name.chars() {
        if let Some(p) = previous {
            width += font.horizontal_kern(p, c, px).unwrap_or(0.0);
        }
        width += font.metrics(c, px).advance_width;
        previous = Some(c);
    }
    width
}

/// The header: the emblem `emblem_dots` wide, then the shop name
/// in the brand serif, vertically centred on the emblem,
/// within `max_width_dots`. `None` when the name is empty,
/// holds a character the font cannot draw, or cannot fit
/// even at the smallest size; the caller then prints the
/// emblem and the name as printer text.
pub fn header_raster(name: &str, emblem_dots: u32, max_width_dots: u32) -> Option<LogoRaster> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let font = receipt_font()?;
    if name
        .chars()
        .any(|c| !c.is_whitespace() && font.lookup_glyph_index(c) == 0)
    {
        return None;
    }
    let emblem = emblem_bits(emblem_dots)?;
    let text_x = emblem_dots + HEADER_GAP_DOTS;
    let mut px = HEADER_NAME_PX * emblem_dots as f32 / SMALL_LOGO_DOTS as f32;
    let mut text_w = name_width(font, name, px);
    while text_x as f32 + text_w + 4.0 > max_width_dots as f32 && px > HEADER_NAME_MIN_PX {
        px -= 2.0;
        text_w = name_width(font, name, px);
    }
    let total = text_x + text_w.ceil() as u32 + 4;
    if total > max_width_dots {
        return None;
    }
    let height = emblem.height;
    let mut canvas = Bits::blank(total.div_ceil(8) * 8, height);
    for y in 0..emblem.height {
        for x in 0..emblem.width {
            if emblem.get(x, y) {
                canvas.set(i64::from(x), i64::from(y));
            }
        }
    }
    // Centre the capital height on the emblem.
    let cap = font.metrics('H', px).height as i64;
    let baseline = (i64::from(height) + cap) / 2;
    let mut pen = text_x as f32;
    let mut previous: Option<char> = None;
    for c in name.chars() {
        if let Some(p) = previous {
            pen += font.horizontal_kern(p, c, px).unwrap_or(0.0);
        }
        let (metrics, coverage) = font.rasterize(c, px);
        let left = pen.round() as i64 + i64::from(metrics.xmin);
        let top = baseline - metrics.height as i64 - i64::from(metrics.ymin);
        for gy in 0..metrics.height {
            for gx in 0..metrics.width {
                if coverage[gy * metrics.width + gx] >= 110 {
                    canvas.set(left + gx as i64, top + gy as i64);
                }
            }
        }
        pen += metrics.advance_width;
        previous = Some(c);
    }
    Some(canvas.pack())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_shape_matches_the_artwork() {
        let raster = logo_raster();
        assert_eq!(raster.bytes_per_row, 16);
        // The emblem is square, so the raster is too.
        assert_eq!(raster.height_dots, 128);
        assert_eq!(raster.data.len(), 16 * 128);
    }

    #[test]
    fn corners_are_paper_and_the_disc_prints() {
        let raster = logo_raster();
        // Top-left corner: transparent in the artwork.
        assert_eq!(raster.data[0], 0);
        // Middle row: the dark disc fills most of the width.
        let mid = 64 * 16;
        let inked: u32 = raster.data[mid..mid + 16]
            .iter()
            .map(|b| b.count_ones())
            .sum();
        assert!(inked > 50, "centre row should be mostly ink, got {inked}");
    }

    #[test]
    fn the_receipt_emblem_is_half_the_large_one() {
        let small = small_logo_raster();
        assert_eq!(u32::from(small.bytes_per_row) * 8, LOGO_WIDTH_DOTS / 2);
        assert_eq!(u32::from(small.height_dots), LOGO_WIDTH_DOTS / 2);
        assert_eq!(small.data.len(), 8 * 64);
    }

    fn inked_columns(raster: &LogoRaster, from: usize) -> usize {
        let bpr = raster.bytes_per_row as usize;
        (from..bpr * 8)
            .filter(|x| {
                (0..raster.height_dots as usize)
                    .any(|y| raster.data[y * bpr + x / 8] & (0x80 >> (x % 8)) != 0)
            })
            .count()
    }

    #[test]
    fn the_header_sets_the_shop_name_beside_the_emblem() {
        let raster = header_raster("Timmur", SMALL_LOGO_DOTS, columns_to_dots(42))
            .expect("a Latin name renders");
        assert_eq!(raster.height_dots, 64);
        let width = raster.bytes_per_row as usize * 8;
        assert!(width > 200 && width <= 504, "header width {width}");
        // Ink right of the emblem and gap: the name.
        assert!(inked_columns(&raster, (SMALL_LOGO_DOTS + HEADER_GAP_DOTS) as usize) > 60);
    }

    /// The QR slip's header is the receipt's, twice the size.
    #[test]
    fn the_large_header_has_the_same_layout() {
        for columns in [32, 42, 48] {
            let raster = header_raster("Timmur", LOGO_WIDTH_DOTS, columns_to_dots(columns))
                .expect("a Latin name renders");
            assert_eq!(raster.height_dots, 128);
            assert!(u32::from(raster.bytes_per_row) * 8 <= columns_to_dots(columns));
            assert!(inked_columns(&raster, (LOGO_WIDTH_DOTS + HEADER_GAP_DOTS) as usize) > 120);
        }
    }

    #[test]
    fn the_header_follows_the_name() {
        let short = header_raster("Ab", SMALL_LOGO_DOTS, 504).unwrap();
        let long = header_raster("Timmur Kitchen", SMALL_LOGO_DOTS, 504).unwrap();
        assert!(long.bytes_per_row > short.bytes_per_row);
        assert_ne!(short.data, long.data);
    }

    #[test]
    fn names_the_font_cannot_draw_fall_back_to_text() {
        assert!(header_raster("レストラン", SMALL_LOGO_DOTS, 504).is_none());
        assert!(header_raster("Café ティムル", SMALL_LOGO_DOTS, 504).is_none());
        assert!(header_raster("   ", SMALL_LOGO_DOTS, 504).is_none());
    }

    /// Writes the header as a PBM picture when
    /// `RECEIPT_HEADER_PBM` names a file (a look at the paper
    /// without a printer); a no-op otherwise.
    #[test]
    fn header_picture_on_request() {
        let Ok(path) = std::env::var("RECEIPT_HEADER_PBM") else {
            return;
        };
        let name = std::env::var("RECEIPT_HEADER_NAME").unwrap_or_else(|_| "Timmur".into());
        let raster = header_raster(&name, SMALL_LOGO_DOTS, columns_to_dots(42))
            .unwrap_or_else(|| packed_emblem(SMALL_LOGO_DOTS));
        let mut out = format!(
            "P4\n{} {}\n",
            raster.bytes_per_row as usize * 8,
            raster.height_dots
        )
        .into_bytes();
        out.extend_from_slice(&raster.data);
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn a_long_name_shrinks_to_fit_or_falls_back() {
        let fits = header_raster("Timmur Kitchen", SMALL_LOGO_DOTS, columns_to_dots(32)).unwrap();
        assert!(u32::from(fits.bytes_per_row) * 8 <= columns_to_dots(32));
        // Wider than the 58 mm roll at the starting size, so it shrank.
        assert!(name_width(receipt_font().unwrap(), "Timmur Kitchen", HEADER_NAME_PX) > 304.0);
        let too_long = "Timmur Nepali Kitchen and Momo House of Kathmandu";
        assert!(header_raster(too_long, SMALL_LOGO_DOTS, columns_to_dots(32)).is_none());
    }
}
