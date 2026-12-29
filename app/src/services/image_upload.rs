//! Menu item image storage, ported from agentic-commerce's
//! product image upload (services/admin/product_service.rs)
//! and adapted to the menu item's single image.
//!
//! The type is read from the file's magic bytes, never from
//! the client-supplied name or content-type header: PNG,
//! JPEG and WebP rasters only - SVG is refused, because
//! it is active content that would be served from the app's
//! own origin. The stored name is a fresh UUID with the
//! canonical extension for the detected type, prefixed with
//! the first five kept characters of the client's file stem
//! so the operator can recognise the image in pickers.
//! Derivatives (thumbnail / medium / small, sized by config)
//! are written before the original: the pages ask for the
//! smaller copies, so a picture whose copies cannot be made
//! is refused instead of stored and never shown.

use image::ImageDecoder;
use uuid::Uuid;

use crate::config::CONFIG;

/// Upload size cap: 20 MB, the EC store's cap.
pub const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;

/// The largest picture accepted, in pixels (8000 x 8000): it
/// covers a 48-megapixel phone photo in either orientation. The
/// area decides, not one side, because the area is what the
/// decoded picture costs in memory.
const MAX_IMAGE_PIXELS: u64 = 64_000_000;

/// The most memory one decoded picture may take (64 megapixels
/// with transparency fit).
const MAX_DECODED_BYTES: u64 = 256 << 20;

/// One picture is worked on at a time: a decoded photo takes up
/// to [`MAX_DECODED_BYTES`], and several at once could exhaust a
/// small server.
static IMAGE_WORK: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

/// Why storing an uploaded image failed: a refusal whose
/// message the operator can act on, or an internal failure
/// whose detail was logged where it happened.
pub enum UploadError {
    /// The upload itself was refused (size or type); the
    /// message is shown to the operator as-is.
    Refused(String),
    /// A storage failure; details are in the log.
    Internal,
}

/// One stored upload: the path the app serves and the bare
/// filename inside the uploads directory.
pub struct StoredImage {
    /// Served path, e.g. `/assets/images/uploads/ramen-<uuid>.jpg`.
    pub path: String,
    /// Bare stored filename.
    pub filename: String,
}

/// Stores one uploaded image and returns its served path.
///
/// The UUID in the name is fresh, so no reader can know the
/// full path before this function returns it: a direct write
/// cannot be observed half-finished. Attaching the path to
/// the item (and the audit row) is the caller's step; if
/// that fails, the caller removes the file again through
/// [`delete_stored_image`].
pub async fn store_image(
    original_name: Option<&str>,
    bytes: &[u8],
) -> Result<StoredImage, UploadError> {
    let refused = |message: &'static str| Err(UploadError::Refused(message.to_string()));
    if bytes.is_empty() {
        return refused(crate::staff_text::current().msg_image_file_required);
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return refused(crate::staff_text::current().shop_map_too_large);
    }
    // Type comes from the magic bytes alone: a renamed file
    // keeps the type its bytes declare, and anything that is
    // not one of the accepted rasters is refused here.
    let Some(ext) = uploaded_image_extension(bytes) else {
        return refused(crate::staff_text::current().shop_map_unsupported);
    };
    let filename = stored_image_filename(original_name, ext);
    let uploads = crate::routes::uploads_dir();
    if let Err(e) = tokio::fs::create_dir_all(&uploads).await {
        tracing::error!("create uploads dir: {e}");
        return Err(UploadError::Internal);
    }
    let path = format!("/assets/images/uploads/{filename}");
    // Magic bytes alone are not proof: the bytes must also
    // decode as an image, so a corrupt file wearing a valid
    // header is refused here instead of stored and served. The
    // one decode also feeds the smaller copies.
    let Ok(permit) = IMAGE_WORK.acquire().await else {
        return Err(UploadError::Internal);
    };
    let job = {
        let bytes = bytes.to_vec();
        let dir = uploads.clone();
        let filename = filename.clone();
        tokio::task::spawn_blocking(move || {
            // Held by the work itself: a visitor who leaves does
            // not free the turn while the picture is in memory.
            let _permit = permit;
            let (img, format) = decode_image(&bytes)?;
            let stem = filename
                .rsplit_once('.')
                .map_or(filename.as_str(), |(stem, _)| stem);
            write_derivatives(img, format, &dir, stem, &DerivativeSpec::from_config())
                .and_then(|()| {
                    std::fs::write(dir.join(&filename), &bytes)
                        .map_err(|e| format!("write {filename} failed: {e}"))
                })
                .map_err(ImageProblem::Failed)
        })
    };
    match job.await {
        Ok(Ok(())) => Ok(StoredImage { path, filename }),
        Ok(Err(ImageProblem::TooLarge)) => {
            let text = crate::staff_text::current();
            Err(UploadError::Refused(text.fill1(
                text.msg_image_too_many_pixels,
                MAX_IMAGE_PIXELS / 1_000_000,
            )))
        }
        Ok(Err(ImageProblem::Unreadable(e))) => {
            tracing::warn!("uploaded image refused: {e}");
            refused(crate::staff_text::current().shop_map_unsupported)
        }
        Ok(Err(ImageProblem::Failed(e))) => {
            tracing::error!("store uploaded image {filename}: {e}");
            delete_stored_image(&path);
            Err(UploadError::Internal)
        }
        Err(e) => {
            tracing::error!("image task for {filename}: {e}");
            delete_stored_image(&path);
            Err(UploadError::Internal)
        }
    }
}

/// Removes a stored upload and its derivatives, best-effort:
/// used when an item's image is replaced or removed, and to
/// roll back a store whose attach step failed. Only paths
/// under the uploads prefix are touched.
pub fn delete_stored_image(served_path: &str) {
    if !is_upload_path(served_path) {
        return;
    }
    let uploads = crate::routes::uploads_dir();
    for candidate in [
        served_path.to_string(),
        crate::image_paths::thumb_path(served_path),
        crate::image_paths::medium_path(served_path),
        crate::image_paths::small_path(served_path),
    ] {
        if let Some(name) = candidate.strip_prefix("/assets/images/uploads/") {
            let _ = std::fs::remove_file(uploads.join(name));
        }
    }
}

/// The `srcset` for a menu card photo (GUX-17): the small
/// 320 px derivative and the thumbnail, when the small one
/// exists on disk; empty otherwise (the card then keeps the
/// thumbnail alone, as before).
pub fn card_srcset(served_path: &str) -> String {
    if !is_upload_path(served_path) {
        return String::new();
    }
    let small = crate::image_paths::small_path(served_path);
    let Some(name) = small.strip_prefix("/assets/images/uploads/") else {
        return String::new();
    };
    if small == served_path || !crate::routes::uploads_dir().join(name).is_file() {
        return String::new();
    }
    format!(
        "{small} {}w, {} {}w",
        crate::image_paths::SMALL_MAX_PX,
        crate::image_paths::thumb_path(served_path),
        CONFIG.image_thumb_max_px
    )
}

/// Writes the resized copies for every stored upload that
/// lacks one (the small card copy, GUX-17; or any copy of a
/// photo stored before large pictures were scaled), one file
/// at a time; returns how many uploads it completed.
/// Idempotent: a second run makes none. Runs at `server
/// --provision` and at dev boot, never on a request path.
/// Failures are logged and skipped.
pub fn backfill_small_derivatives(uploads_dir: &std::path::Path) -> usize {
    let Ok(entries) = std::fs::read_dir(uploads_dir) else {
        return 0;
    };
    let spec = DerivativeSpec::from_config();
    let mut made = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some((stem, ext)) = name.rsplit_once('.') else {
            continue;
        };
        let ext = ext.to_ascii_lowercase();
        if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp")
            || crate::image_paths::is_derivative_name(&name)
        {
            continue;
        }
        let dext = crate::image_paths::derivative_ext_for(&ext);
        let complete = [
            (crate::image_paths::THUMB_SUFFIX, spec.thumb_max_px),
            (crate::image_paths::MEDIUM_SUFFIX, spec.medium_max_px),
            (
                crate::image_paths::SMALL_SUFFIX,
                crate::image_paths::SMALL_MAX_PX,
            ),
        ]
        .iter()
        .all(|(suffix, max_px)| {
            *max_px == 0 || uploads_dir.join(format!("{stem}{suffix}.{dext}")).is_file()
        });
        if complete {
            continue;
        }
        let Ok(bytes) = std::fs::read(entry.path()) else {
            continue;
        };
        match generate_derivatives(&bytes, uploads_dir, stem, &spec) {
            Ok(()) => made += 1,
            Err(e) => tracing::warn!("smaller copies for {name} skipped: {e}"),
        }
    }
    made
}

/// Whether a served upload path names a file that is on disk
/// now (a homepage picture chosen in admin may have been
/// deleted since with its item's photo).
pub fn upload_exists(served_path: &str) -> bool {
    is_upload_path(served_path)
        && served_path
            .strip_prefix("/assets/images/uploads/")
            .is_some_and(|name| crate::routes::uploads_dir().join(name).is_file())
}

/// Whether a path names a file in the uploads store: it
/// must sit under the uploads prefix as one bare raster
/// filename - a crafted value can neither invent a path nor
/// escape the uploads directory.
pub fn is_upload_path(path: &str) -> bool {
    let Some(name) = path.strip_prefix("/assets/images/uploads/") else {
        return false;
    };
    if name.is_empty() || name.contains('/') || name.contains('\\') {
        return false;
    }
    std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["png", "jpg", "webp", "gif"].contains(&e))
}

/// How the derivatives for one upload are generated: the
/// two longest-edge caps and the JPEG quality, from config.
pub struct DerivativeSpec {
    /// Longest edge of the thumbnail derivative, in pixels;
    /// zero skips the derivative.
    pub thumb_max_px: u32,
    /// Longest edge of the medium derivative, in pixels;
    /// zero skips the derivative.
    pub medium_max_px: u32,
    /// JPEG quality (1-100) for derivatives of JPEG uploads.
    pub jpeg_quality: u8,
}

impl DerivativeSpec {
    /// The spec from the app configuration.
    pub fn from_config() -> Self {
        Self {
            thumb_max_px: CONFIG.image_thumb_max_px,
            medium_max_px: CONFIG.image_medium_max_px,
            jpeg_quality: CONFIG.image_jpeg_quality,
        }
    }
}

/// Generates the thumbnail and medium derivatives of one
/// upload beside the original. JPEG sources keep JPEG
/// derivatives at the configured quality; other sources get
/// lossless WebP derivatives so transparency survives.
pub fn generate_derivatives(
    bytes: &[u8],
    uploads_dir: &std::path::Path,
    stem: &str,
    spec: &DerivativeSpec,
) -> Result<(), String> {
    let (img, format) = decode_image(bytes).map_err(|problem| match problem {
        ImageProblem::TooLarge => "the picture has too many pixels".to_string(),
        ImageProblem::Unreadable(e) | ImageProblem::Failed(e) => e,
    })?;
    write_derivatives(img, format, uploads_dir, stem, spec)
}

/// Why a picture could not be turned into its stored copies.
enum ImageProblem {
    /// More pixels than the limits allow.
    TooLarge,
    /// The bytes do not decode as an accepted picture.
    Unreadable(String),
    /// Encoding or writing a copy failed.
    Failed(String),
}

/// Decodes one picture, upright: a phone writes the turn into
/// the file's metadata, which the re-encoded copies lose. The
/// size is read from the header first, because a small file can
/// declare an enormous canvas (App review L4).
fn decode_image(bytes: &[u8]) -> Result<(image::DynamicImage, image::ImageFormat), ImageProblem> {
    let unreadable = |e: image::ImageError| match e {
        image::ImageError::Limits(_) => ImageProblem::TooLarge,
        other => ImageProblem::Unreadable(format!("decode failed: {other}")),
    };
    let format = image::guess_format(bytes).map_err(unreadable)?;
    if !matches!(
        format,
        image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP
    ) {
        return Err(ImageProblem::Unreadable(format!(
            "unsupported source format: {format:?}"
        )));
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(unreadable)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS
        || decoder.total_bytes() > MAX_DECODED_BYTES
    {
        return Err(ImageProblem::TooLarge);
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    // A photo far larger than any copy is brought down first by
    // the cheap whole-pixel average, so the fine resize never
    // needs its working memory on top of the full picture.
    let working_edge = CONFIG
        .image_medium_max_px
        .max(CONFIG.image_thumb_max_px)
        .max(crate::image_paths::SMALL_MAX_PX)
        .saturating_mul(2);
    if img.width().max(img.height()) > working_edge.saturating_mul(2) {
        img = img.thumbnail(working_edge, working_edge);
    }
    img.apply_orientation(orientation);
    Ok((img, format))
}

/// Writes the resized copies of one decoded picture.
fn write_derivatives(
    img: image::DynamicImage,
    format: image::ImageFormat,
    uploads_dir: &std::path::Path,
    stem: &str,
    spec: &DerivativeSpec,
) -> Result<(), String> {
    let dext = crate::image_paths::derivative_ext_for(if format == image::ImageFormat::Jpeg {
        "jpg"
    } else {
        "png"
    });
    for (suffix, max_px) in [
        (crate::image_paths::THUMB_SUFFIX, spec.thumb_max_px),
        (crate::image_paths::MEDIUM_SUFFIX, spec.medium_max_px),
        (
            crate::image_paths::SMALL_SUFFIX,
            crate::image_paths::SMALL_MAX_PX,
        ),
    ] {
        if max_px == 0 {
            continue;
        }
        let resized = resize_to_cap(&img, max_px);
        let mut buf = Vec::new();
        if format == image::ImageFormat::Jpeg {
            let encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, spec.jpeg_quality);
            resized
                .write_with_encoder(encoder)
                .map_err(|e| format!("encode {suffix} failed: {e}"))?;
        } else {
            resized
                .write_to(
                    &mut std::io::Cursor::new(&mut buf),
                    image::ImageFormat::WebP,
                )
                .map_err(|e| format!("encode {suffix} failed: {e}"))?;
        }
        let name = format!("{stem}{suffix}.{dext}");
        std::fs::write(uploads_dir.join(&name), &buf)
            .map_err(|e| format!("write {name} failed: {e}"))?;
    }
    Ok(())
}

/// The image scaled so its longest edge is at most
/// `max_px`, or the image itself when it already fits:
/// derivatives never upscale.
fn resize_to_cap(img: &image::DynamicImage, max_px: u32) -> image::DynamicImage {
    if img.width() <= max_px && img.height() <= max_px {
        return img.clone();
    }
    img.resize(max_px, max_px, image::imageops::FilterType::Lanczos3)
}

/// Builds the stored filename for an uploaded image: the
/// recognisable prefix from the client's original
/// filename, a fresh UUID, and the canonical extension
/// for the detected type.
///
/// The prefix is the first five kept characters of the
/// original file stem, where kept means alphanumeric or
/// `-`/`_` (a leading `-`/`_` run is dropped, so the name
/// never starts with one). Separators, dots, spaces and
/// every other character are dropped, so the prefix is
/// always one safe path component and can never smuggle
/// in an extension of its own. A name with no kept
/// characters (or no name at all) yields the bare UUID
/// form.
fn stored_image_filename(original_name: Option<&str>, ext: &str) -> String {
    let kept: String = original_name
        .and_then(|name| std::path::Path::new(name).file_stem())
        .and_then(|stem| stem.to_str())
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .take(5)
        .collect();
    let prefix = kept.trim_start_matches(['-', '_']);
    let uuid = Uuid::new_v4();
    if prefix.is_empty() {
        format!("{uuid}.{ext}")
    } else {
        format!("{prefix}-{uuid}.{ext}")
    }
}

/// Returns the canonical extension for an uploaded image's
/// detected type, read from its magic bytes: PNG, JPEG, WebP
/// or GIF. `None` for anything else - including SVG, which is
/// markup, not a raster, and is never accepted as an upload.
fn uploaded_image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes[8..12].starts_with(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_image, stored_image_filename, uploaded_image_extension};

    #[test]
    fn filename_keeps_first_five_safe_characters() {
        let name = stored_image_filename(Some("ramen-photo 2026.png"), "png");
        assert!(name.starts_with("ramen-"), "{name}");
        assert!(name.ends_with(".png"), "{name}");
    }

    #[test]
    fn filename_without_kept_characters_is_bare_uuid() {
        let name = stored_image_filename(Some("!!!.png"), "png");
        assert!(!name.starts_with('-'), "{name}");
        assert!(name.ends_with(".png"), "{name}");
    }

    #[test]
    fn corrupt_image_with_valid_magic_does_not_decode() {
        // PNG signature followed by garbage: passes the magic
        // check, must fail the decode gate.
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        bytes.extend_from_slice(b"not-a-real-png-body-at-all");
        assert!(uploaded_image_extension(&bytes).is_some());
        assert!(decode_image(&bytes).is_err());
    }

    #[test]
    fn encoded_png_decodes() {
        let img = image::RgbImage::new(2, 2);
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .expect("encode test png");
        assert!(decode_image(&buf.into_inner()).is_ok());
    }

    #[test]
    fn a_picture_over_the_pixel_limit_is_refused_before_decoding() {
        // A valid header declaring 12000 x 9000 on a tiny body:
        // the refusal must come from the declared size.
        let img = image::RgbImage::new(2, 2);
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut buf, image::ImageFormat::Jpeg)
            .expect("encode test jpeg");
        let mut bytes = buf.into_inner();
        let frame = bytes
            .windows(2)
            .position(|pair| pair == [0xFF, 0xC0])
            .expect("baseline frame header");
        bytes[frame + 5..frame + 7].copy_from_slice(&9000_u16.to_be_bytes());
        bytes[frame + 7..frame + 9].copy_from_slice(&12000_u16.to_be_bytes());
        assert!(matches!(
            decode_image(&bytes),
            Err(super::ImageProblem::TooLarge)
        ));
    }

    #[test]
    fn extension_comes_from_magic_bytes() {
        assert_eq!(
            uploaded_image_extension(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("jpg")
        );
        assert_eq!(uploaded_image_extension(b"<svg></svg>"), None);
        assert_eq!(uploaded_image_extension(b""), None);
    }
}
