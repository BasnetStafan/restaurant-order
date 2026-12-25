//! The shop emblem as printer raster data.
//!
//! The customer-facing logo (`views/assets/images/logo.png`)
//! is embedded in the binary and converted once, lazily, to
//! the packed 1-bit raster both printer families consume:
//! rows top to bottom, each row `bytes_per_row` bytes,
//! MSB = leftmost dot, a set bit = a black dot. The artwork
//! is a dark emblem on transparency; pixels composite over
//! white (bare paper) before the threshold, so the disc
//! prints solid and the gold script knocks out of it.

use std::sync::OnceLock;

/// The embedded customer logo asset.
const LOGO_PNG: &[u8] = include_bytes!("../../views/assets/images/logo.png");

/// The printed emblem's width. 256 dots is about 32 mm on
/// the 80 mm roll (576 printable dots) and 256 of 384 dots
/// on the 58 mm roll: a clear mark that leaves the paper
/// room to breathe.
pub const LOGO_WIDTH_DOTS: u32 = 256;

/// One converted emblem, ready to embed in a ticket.
pub struct LogoRaster {
    /// Bytes in one raster row (`LOGO_WIDTH_DOTS / 8`).
    pub bytes_per_row: u16,
    /// Rows in the raster; 0 when the asset failed to
    /// decode, in which case tickets print no emblem.
    pub height_dots: u16,
    /// The packed rows, `bytes_per_row * height_dots` long.
    pub data: Vec<u8>,
}

/// The converted emblem, built on first use.
pub fn logo_raster() -> &'static LogoRaster {
    static RASTER: OnceLock<LogoRaster> = OnceLock::new();
    RASTER.get_or_init(build)
}

fn build() -> LogoRaster {
    let empty = LogoRaster {
        bytes_per_row: (LOGO_WIDTH_DOTS / 8) as u16,
        height_dots: 0,
        data: Vec::new(),
    };
    let Ok(img) = image::load_from_memory(LOGO_PNG) else {
        return empty;
    };
    let rgba = img.to_rgba8();
    let (src_w, src_h) = rgba.dimensions();
    if src_w == 0 || src_h == 0 {
        return empty;
    }
    let dst_h = ((u64::from(LOGO_WIDTH_DOTS) * u64::from(src_h)) / u64::from(src_w)).max(1) as u32;
    let small = image::imageops::resize(
        &rgba,
        LOGO_WIDTH_DOTS,
        dst_h,
        image::imageops::FilterType::Triangle,
    );
    let bytes_per_row = (LOGO_WIDTH_DOTS / 8) as usize;
    let mut data = vec![0u8; bytes_per_row * dst_h as usize];
    for y in 0..dst_h {
        for x in 0..LOGO_WIDTH_DOTS {
            let px = small.get_pixel(x, y);
            let alpha = u32::from(px[3]);
            // Luminance composited over white: a fully
            // transparent pixel is bare paper.
            let luma =
                (2126 * u32::from(px[0]) + 7152 * u32::from(px[1]) + 72 * u32::from(px[2])) / 10000;
            let over_white = (luma * alpha + 255 * (255 - alpha)) / 255;
            if over_white < 128 {
                data[y as usize * bytes_per_row + (x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
    }
    LogoRaster {
        bytes_per_row: bytes_per_row as u16,
        height_dots: dst_h as u16,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_shape_matches_the_artwork() {
        let raster = logo_raster();
        assert_eq!(raster.bytes_per_row, 32);
        // The emblem is square, so the raster is too.
        assert_eq!(raster.height_dots, 256);
        assert_eq!(raster.data.len(), 32 * 256);
    }

    #[test]
    fn corners_are_paper_and_the_disc_prints() {
        let raster = logo_raster();
        // Top-left corner: transparent in the artwork.
        assert_eq!(raster.data[0], 0);
        // Middle row: the dark disc fills most of the width.
        let mid = (128 * 32) as usize;
        let inked: u32 = raster.data[mid..mid + 32]
            .iter()
            .map(|b| b.count_ones())
            .sum();
        assert!(inked > 100, "centre row should be mostly ink, got {inked}");
    }
}
