//! Menu item image storage, ported from agentic-commerce's
//! product image upload (services/admin/product_service.rs)
//! and adapted to the menu item's single image.
//!
//! The type is read from the file's magic bytes, never from
//! the client-supplied name or content-type header: PNG,
//! JPEG, WebP and GIF rasters only - SVG is refused, because
//! it is active content that would be served from the app's
//! own origin. The stored name is a fresh UUID with the
//! canonical extension for the detected type, prefixed with
//! the first five kept characters of the client's file stem
//! so the operator can recognise the image in pickers.
//! Derivatives (thumbnail / medium, sized by config) are
//! generated best-effort beside the original; every surface
//! falls back to the original when a derivative is missing.

use uuid::Uuid;

use crate::config::CONFIG;
use crate::messages::{
    IMAGE_FILE_REQUIRED_MESSAGE, IMAGE_TOO_LARGE_MESSAGE, IMAGE_UNSUPPORTED_MESSAGE,
};

/// Upload size cap: 20 MB, the EC store's cap.
pub const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;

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
    if bytes.is_empty() {
        return Err(UploadError::Refused(
            IMAGE_FILE_REQUIRED_MESSAGE.to_string(),
        ));
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(UploadError::Refused(IMAGE_TOO_LARGE_MESSAGE.to_string()));
    }
    // Type comes from the magic bytes alone: a renamed file
    // keeps the type its bytes declare, and anything that is
    // not one of the four rasters is refused here.
    let Some(ext) = uploaded_image_extension(bytes) else {
        return Err(UploadError::Refused(IMAGE_UNSUPPORTED_MESSAGE.to_string()));
    };
    // Magic bytes alone are not proof: the bytes must also
    // decode as an image, so a corrupt file wearing a valid
    // header is refused here instead of stored and served.
    if !image_decodes(bytes) {
        return Err(UploadError::Refused(IMAGE_UNSUPPORTED_MESSAGE.to_string()));
    }
    let filename = stored_image_filename(original_name, ext);
    let uploads = crate::routes::uploads_dir();
    if let Err(e) = tokio::fs::create_dir_all(&uploads).await {
        tracing::error!("create uploads dir: {e}");
        return Err(UploadError::Internal);
    }
    let stored = uploads.join(&filename);
    if let Err(e) = tokio::fs::write(&stored, bytes).await {
        tracing::error!("write uploaded image: {e}");
        return Err(UploadError::Internal);
    }
    // Derivatives are best-effort: the resized copies the
    // customer front serves are generated off the async
    // workers, and a failure is only logged - the original
    // is stored, and every surface falls back to it when a
    // derivative is missing. GIFs are skipped: a still copy
    // would freeze the animation.
    if ext != "gif" {
        let stem = filename
            .rsplit_once('.')
            .map_or(filename.as_str(), |(stem, _)| stem)
            .to_string();
        let job = {
            let bytes = bytes.to_vec();
            let dir = uploads.clone();
            tokio::task::spawn_blocking(move || {
                generate_derivatives(&bytes, &dir, &stem, &DerivativeSpec::from_config())
            })
        };
        match job.await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::warn!("image derivatives for {filename}: {e}"),
            Err(e) => tracing::warn!("image derivative task for {filename}: {e}"),
        }
    }
    Ok(StoredImage {
        path: format!("/assets/images/uploads/{filename}"),
        filename,
    })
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

/// Writes the small card derivative for every stored upload
/// that lacks one (GUX-17), one file at a time; returns how
/// many it made. Idempotent: a second run makes none. Runs
/// at `server --provision` and at dev boot, never on a
/// request path. Failures are logged and skipped.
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
        let small = format!(
            "{stem}{}.{}",
            crate::image_paths::SMALL_SUFFIX,
            crate::image_paths::derivative_ext_for(&ext)
        );
        if uploads_dir.join(&small).is_file() {
            continue;
        }
        let Ok(bytes) = std::fs::read(entry.path()) else {
            continue;
        };
        match generate_small_derivative(&bytes, uploads_dir, stem, &spec) {
            Ok(()) => made += 1,
            Err(e) => tracing::warn!("small derivative for {name} skipped: {e}"),
        }
    }
    made
}

/// Writes only the small derivative of one upload (the
/// backfill's step; new uploads get it from
/// `generate_derivatives`).
fn generate_small_derivative(
    bytes: &[u8],
    uploads_dir: &std::path::Path,
    stem: &str,
    spec: &DerivativeSpec,
) -> Result<(), String> {
    let only_small = DerivativeSpec {
        thumb_max_px: 0,
        medium_max_px: 0,
        jpeg_quality: spec.jpeg_quality,
    };
    generate_derivatives(bytes, uploads_dir, stem, &only_small)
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
    let format = image::guess_format(bytes).map_err(|e| format!("sniff format failed: {e}"))?;
    let dext = crate::image_paths::derivative_ext_for(match format {
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::Png => "png",
        image::ImageFormat::WebP => "webp",
        _ => return Err(format!("unsupported source format: {format:?}")),
    });
    // App review L4: a small file can declare an enormous
    // canvas; decoding is capped well below what would
    // exhaust memory (a product photo never needs more).
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8000);
    limits.max_image_height = Some(8000);
    limits.max_alloc = Some(256 << 20);
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| format!("decode failed: {e}"))?;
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
/// Whether the bytes fully decode as an image, in any
/// format the image crate reads. The store-side gate behind
/// the magic-byte check: a corrupt file with a valid header
/// fails here.
fn image_decodes(bytes: &[u8]) -> bool {
    image::load_from_memory(bytes).is_ok()
}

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
    use super::{image_decodes, stored_image_filename, uploaded_image_extension};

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
        assert!(!image_decodes(&bytes));
    }

    #[test]
    fn encoded_png_decodes() {
        let img = image::RgbImage::new(2, 2);
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .expect("encode test png");
        assert!(image_decodes(&buf.into_inner()));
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
