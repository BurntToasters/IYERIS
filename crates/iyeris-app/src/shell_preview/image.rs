//! Bounded native image-file loading through Rune's shared image decoder.

use std::io::Cursor;
use std::sync::Arc;

use base64::Engine as _;
use iyeris_core::CoreError;
use iyeris_core::file_operations;
use rune::{Image, ImageCache, Pixels, Waker};

/// Keep the source read within the v3 default image-preview bound.
pub(crate) const MAX_IMAGE_PREVIEW_BYTES: u64 = 50 * 1024 * 1024;

/// A smaller preflight bound than Rune's general image loader protects animation frame
/// allocation before Rune's cumulative frame budget is checked.
const MAX_IMAGE_DIMENSION: u32 = 4096;
const MAX_IMAGE_DECODER_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SVG_BYTES: usize = 32 * 1024 * 1024;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

#[derive(Default)]
pub(crate) struct ImagePreview {
    cache: Option<ImageCache>,
    image: Option<Image>,
    dimensions: Option<[u32; 2]>,
    settled: bool,
}

impl ImagePreview {
    pub(crate) fn begin(&mut self, waker: Option<Waker>) {
        self.clear();
        if self.cache.is_none() {
            let waker = waker.unwrap_or_else(|| Arc::new(|| {}));
            self.cache = Some(ImageCache::new(waker));
        }
    }

    pub(crate) fn clear(&mut self) {
        self.image = None;
        self.dimensions = None;
        self.settled = false;
    }

    pub(crate) fn load(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        let cache = self
            .cache
            .as_ref()
            .ok_or_else(|| "Image decoder was not initialized".to_owned())?;
        self.image = Some(cache.load(bytes));
        Ok(())
    }

    pub(crate) fn poll(&mut self) -> Option<Result<[u32; 2], String>> {
        if self.settled {
            return None;
        }
        let image = self.image.as_ref()?;
        if !image.is_ready() {
            return None;
        }
        self.settled = true;
        if let Some(error) = image.error() {
            return Some(Err(error.to_string()));
        }
        let Some(dimensions) = image.size() else {
            return Some(Err("Image decoder returned no dimensions".into()));
        };
        self.dimensions = Some(dimensions);
        Some(Ok(dimensions))
    }

    pub(crate) fn pixels(&self) -> Option<&Pixels> {
        self.image.as_ref().map(Image::pixels)
    }

    pub(crate) fn dimensions(&self) -> Option<[u32; 2]> {
        self.dimensions
    }
}

pub(crate) async fn read_image_bytes(
    file_path: String,
    max_preview_bytes: u64,
) -> Result<Vec<u8>, CoreError> {
    let max_preview_bytes = max_preview_bytes.min(MAX_IMAGE_PREVIEW_BYTES);
    let data_url = file_operations::get_file_data_url(file_path, Some(max_preview_bytes)).await?;
    let (header, encoded) = data_url
        .split_once(',')
        .ok_or_else(|| CoreError::Message("Image data URL is malformed".into()))?;
    if !header.starts_with("data:") || !header.ends_with(";base64") {
        return Err(CoreError::Message(
            "Image data URL did not contain base64 image bytes".into(),
        ));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|error| CoreError::Message(format!("Image data could not be decoded: {error}")))?;
    if bytes.len() as u64 > max_preview_bytes {
        return Err(CoreError::Message(format!(
            "Image file exceeds the {} MiB preview limit",
            max_preview_bytes / (1024 * 1024)
        )));
    }
    preflight_image(&bytes).map_err(CoreError::Message)?;
    Ok(bytes)
}

fn preflight_image(bytes: &[u8]) -> Result<(), String> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        // Rune's pinned SVGZ path inflates before applying its 32 MiB post-inflate check.
        // Reject compressed SVG data here rather than allowing an unbounded temporary Vec.
        return Err("Compressed SVG previews are not supported".into());
    }
    if is_svg(bytes) {
        return if bytes.len() > MAX_SVG_BYTES {
            Err("SVG exceeds the 32 MiB preview limit".into())
        } else {
            Ok(())
        };
    }
    if bytes.starts_with(b"icns") {
        return preflight_icns(bytes);
    }

    use image::ImageDecoder;
    let mut limits = image_limits();
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().map_err(image_error_description)?;
    limits
        .reserve(decoder.total_bytes())
        .map_err(image_error_description)?;
    decoder
        .set_limits(limits)
        .map_err(image_error_description)?;
    Ok(())
}

fn image_error_description(error: image::ImageError) -> String {
    if let image::ImageError::Limits(limit) = &error {
        match limit.kind() {
            image::error::LimitErrorKind::DimensionError => {
                format!("Image dimensions exceed the {MAX_IMAGE_DIMENSION} pixel preview limit")
            }
            image::error::LimitErrorKind::InsufficientMemory => format!(
                "Image decoding exceeds the {} MiB memory limit",
                MAX_IMAGE_DECODER_BYTES / (1024 * 1024)
            ),
            _ => error.to_string(),
        }
    } else {
        error.to_string()
    }
}

fn image_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_DECODER_BYTES);
    limits
}

fn is_svg(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes.iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'<')
}

fn preflight_icns(bytes: &[u8]) -> Result<(), String> {
    let invalid = || "ICNS has no supported PNG image".to_owned();
    let total = u32::from_be_bytes(
        bytes
            .get(4..8)
            .ok_or_else(invalid)?
            .try_into()
            .map_err(|_| invalid())?,
    ) as usize;
    if total != bytes.len() {
        return Err(invalid());
    }

    let mut position = 8usize;
    let mut largest: Option<(u64, u32, u32)> = None;
    while position < total {
        let header = bytes
            .get(position..position.saturating_add(8))
            .ok_or_else(invalid)?;
        let size = u32::from_be_bytes(header[4..8].try_into().map_err(|_| invalid())?) as usize;
        if size < 8 {
            return Err(invalid());
        }
        let end = position
            .checked_add(size)
            .filter(|end| *end <= total)
            .ok_or_else(invalid)?;
        let payload = &bytes[position + 8..end];
        if payload.starts_with(PNG_SIGNATURE) && payload.len() >= 24 {
            let width = u32::from_be_bytes(payload[16..20].try_into().map_err(|_| invalid())?);
            let height = u32::from_be_bytes(payload[20..24].try_into().map_err(|_| invalid())?);
            let area = u64::from(width) * u64::from(height);
            if width > 0
                && height > 0
                && width <= 8192
                && height <= 8192
                && largest.is_none_or(|(largest_area, _, _)| area > largest_area)
            {
                largest = Some((area, width, height));
            }
        }
        position = end;
    }

    let Some((_, width, height)) = largest else {
        return Err(invalid());
    };
    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(format!(
            "Image dimensions exceed the {MAX_IMAGE_DIMENSION} pixel preview limit"
        ));
    }
    Ok(())
}
