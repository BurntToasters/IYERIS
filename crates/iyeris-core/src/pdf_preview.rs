//! Bounded, read-only PDF rendering shared by Preview and Quick Look.
//!
//! # Failure inventory and containment
//!
//! - Unsafe paths, replacement races, or file growth: apply path policy, open one regular-file
//!   handle, and enforce the configured byte limit while reading.
//! - Invalid/encrypted documents or bad page indices: return typed errors before rendering.
//! - Huge, non-finite, rotated dimensions or unsupported zoom: validate checked crop/rotation
//!   geometry, 50–300% zoom, and the 16-million-pixel cap before allocation.
//! - Excess memory or text: return one RGBA page, bound pixels/spans/UTF-8/protocol, and report
//!   text truncation.
//! - Renderer panic, hang, or duplicate work: isolate the worker, catch panics, cancel stale work,
//!   cap concurrency, and kill/reap at the 30-second deadline.
//! - Raster/text drift or unusable glyphs: derive bounded Unicode spans and pixels from the same
//!   crop/rotation transform and output scale.
//! - Stale results or Preview/Quick Look cross-talk: gate by request/path/owner/tab/page/zoom and
//!   keep both surfaces' state independent.
//! - Unsafe worker invocation or malformed replies: dispatch before GUI startup, validate arguments,
//!   magic/counts/bounds/payload length, and surface an error if self-relaunch fails.
//! - Embedded font/CMap redistribution: preserve resolved-crate license and asset notices.

use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};

use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::TransformExt;
use hayro::hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image,
    ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask,
};
use hayro::hayro_syntax::page::{Page, Rotation};
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::kurbo::{Affine, Rect, Shape};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

/// The maximum number of source bytes the native PDF preview backend accepts.
pub const MAX_PDF_PREVIEW_BYTES: u64 = 50 * 1024 * 1024;
/// The maximum rendered pixels returned for one PDF page.
pub const MAX_PDF_PAGE_PIXELS: u64 = 16_000_000;
/// The lower supported preview zoom percentage.
pub const MIN_PDF_ZOOM_PERCENT: u16 = 50;
/// The upper supported preview zoom percentage.
pub const MAX_PDF_ZOOM_PERCENT: u16 = 300;
/// The maximum number of selectable text spans returned for one page.
pub const MAX_PDF_TEXT_SPANS: usize = 100_000;
/// The maximum UTF-8 text bytes returned for one page.
pub const MAX_PDF_TEXT_BYTES: usize = 8 * 1024 * 1024;

/// A page rendered to straight-alpha RGBA pixels and bounded selectable text geometry.
#[derive(Clone, Debug)]
pub struct PdfPageRender {
    /// Zero-based page index rendered by this result.
    pub page_index: usize,
    /// Number of pages in the source document.
    pub page_count: usize,
    /// Page dimensions in points after the PDF crop box and page rotation are applied.
    pub page_size_points: [f32; 2],
    /// Normalized clockwise PDF page rotation in degrees.
    pub rotation_degrees: u16,
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Opaque, top-first, straight-alpha sRGB RGBA8 pixels on a neutral white page.
    pub rgba: Vec<u8>,
    /// Searchable text spans and their output-pixel bounds.
    pub text_spans: Vec<PdfTextSpan>,
    /// True when text extraction reached the configured span or byte cap.
    pub text_truncated: bool,
}

/// A Unicode text run with an axis-aligned output-pixel bounding box.
#[derive(Clone, Debug, PartialEq)]
pub struct PdfTextSpan {
    /// Unicode text for this interpreted glyph run.
    pub text: String,
    /// Axis-aligned `[x, y, width, height]` bounds in rendered output pixels.
    pub bounds: [f32; 4],
}

/// A bounded PDF preview failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PdfPreviewError {
    /// The file was not a valid readable PDF document.
    InvalidDocument,
    /// The PDF is encrypted or password protected; password entry is not supported.
    EncryptedDocument,
    /// The requested page is outside the document's page range.
    PageOutOfRange,
    /// The PDF byte vector exceeds the 50 MiB hard input ceiling.
    SourceExceedsByteLimit,
    /// Zoom is outside the supported 50–300% range.
    InvalidZoom,
    /// The page dimensions cannot be represented safely by the renderer.
    InvalidPageDimensions,
    /// The rendered page exceeds the 16-million-pixel output cap.
    PageExceedsPixelLimit,
    /// The renderer failed or panicked while processing the page.
    RenderFailed,
}

impl std::fmt::Display for PdfPreviewError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidDocument => "The PDF is invalid or could not be read.",
            Self::EncryptedDocument => "Password-protected PDF previews are not supported.",
            Self::PageOutOfRange => "The requested PDF page does not exist.",
            Self::SourceExceedsByteLimit => "The PDF source exceeds the 50 MiB preview limit.",
            Self::InvalidZoom => "PDF zoom must be between 50% and 300%.",
            Self::InvalidPageDimensions => "The PDF page dimensions cannot be previewed safely.",
            Self::PageExceedsPixelLimit => "PDF page dimensions exceed the preview limit.",
            Self::RenderFailed => "The PDF page could not be rendered.",
        })
    }
}

impl std::error::Error for PdfPreviewError {}

/// Read one regular PDF file through the established sensitive-path and symlink policy.
///
/// The byte limit is capped at [`MAX_PDF_PREVIEW_BYTES`]. Metadata and bytes are read from the
/// same open file handle, with one extra byte used to detect growth beyond the configured limit.
pub async fn read_pdf_bytes(
    file_path: String,
    max_bytes: u64,
) -> Result<Vec<u8>, crate::CoreError> {
    let max_bytes = max_bytes.min(MAX_PDF_PREVIEW_BYTES);
    tokio::task::spawn_blocking(move || read_pdf_bytes_sync(file_path, max_bytes))
        .await
        .map_err(|error| crate::CoreError::Message(error.to_string()))?
}

/// Synchronously read a bounded PDF for a worker process.
///
/// The path policy and regular-file checks match [`read_pdf_bytes`]. This entry point is intended
/// for an isolated renderer process, never for a UI-thread call.
pub fn read_pdf_bytes_sync(file_path: String, max_bytes: u64) -> Result<Vec<u8>, crate::CoreError> {
    read_pdf_bytes_blocking(file_path, max_bytes.min(MAX_PDF_PREVIEW_BYTES))
        .map_err(crate::CoreError::Message)
}

fn read_pdf_bytes_blocking(file_path: String, max_bytes: u64) -> Result<Vec<u8>, String> {
    let path = crate::validate_existing_path(&file_path, "File")?;
    crate::file_operations::ensure_safe_preview_read_path(&path)?;
    let path = path
        .canonicalize()
        .map_err(|error| format!("Failed to resolve PDF preview path: {error}"))?;
    let mut file = crate::file_operations::open_regular_read(&path)?;
    let file_len = file
        .metadata()
        .map_err(|error| format!("Failed to inspect PDF preview: {error}"))?
        .len();
    if file_len > max_bytes {
        return Err(format!(
            "PDF file exceeds the {:.1} MiB preview limit",
            max_bytes as f64 / (1024.0 * 1024.0)
        ));
    }
    let capacity = usize::try_from(file_len).map_err(|_| "PDF file is too large".to_owned())?;
    let mut bytes = Vec::with_capacity(capacity);
    file.by_ref()
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Failed to read PDF preview: {error}"))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "PDF file exceeds the {:.1} MiB preview limit",
            max_bytes as f64 / (1024.0 * 1024.0)
        ));
    }
    Ok(bytes)
}

/// Render one page from an owned, already-bounded PDF byte vector.
///
/// Rendering is synchronous and CPU-only. Callers that use this API in a desktop process should
/// isolate it from the UI thread and enforce a hard deadline because PDF content streams are
/// untrusted input.
pub fn render_page(
    bytes: Vec<u8>,
    page_index: usize,
    zoom_percent: u16,
) -> Result<PdfPageRender, PdfPreviewError> {
    if bytes.len() as u64 > MAX_PDF_PREVIEW_BYTES {
        return Err(PdfPreviewError::SourceExceedsByteLimit);
    }
    if !(MIN_PDF_ZOOM_PERCENT..=MAX_PDF_ZOOM_PERCENT).contains(&zoom_percent) {
        return Err(PdfPreviewError::InvalidZoom);
    }
    catch_unwind(AssertUnwindSafe(|| {
        render_page_inner(bytes, page_index, zoom_percent)
    }))
    .unwrap_or(Err(PdfPreviewError::RenderFailed))
}

fn render_page_inner(
    bytes: Vec<u8>,
    page_index: usize,
    zoom_percent: u16,
) -> Result<PdfPageRender, PdfPreviewError> {
    let pdf = Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(_) => PdfPreviewError::EncryptedDocument,
        LoadPdfError::Invalid => PdfPreviewError::InvalidDocument,
    })?;
    let pages = pdf.pages();
    let page_count = pages.len();
    let page = pages
        .get(page_index)
        .ok_or(PdfPreviewError::PageOutOfRange)?;
    let (page_width, page_height) = page.render_dimensions();
    if !page_width.is_finite()
        || !page_height.is_finite()
        || page_width <= 0.0
        || page_height <= 0.0
    {
        return Err(PdfPreviewError::InvalidPageDimensions);
    }

    let scale = f32::from(zoom_percent) / 100.0;
    let scaled_width = (page_width * scale).floor();
    let scaled_height = (page_height * scale).floor();
    if !scaled_width.is_finite()
        || !scaled_height.is_finite()
        || scaled_width < 1.0
        || scaled_height < 1.0
        || scaled_width > f32::from(u16::MAX)
        || scaled_height > f32::from(u16::MAX)
    {
        return Err(PdfPreviewError::InvalidPageDimensions);
    }
    let width = scaled_width as u32;
    let height = scaled_height as u32;
    let pixel_count = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(PdfPreviewError::PageExceedsPixelLimit)?;
    if pixel_count > MAX_PDF_PAGE_PIXELS {
        return Err(PdfPreviewError::PageExceedsPixelLimit);
    }
    let rgba_len = usize::try_from(pixel_count)
        .ok()
        .and_then(|count| count.checked_mul(4))
        .ok_or(PdfPreviewError::PageExceedsPixelLimit)?;

    let rotation_degrees = page_rotation_degrees(page.rotation());
    let page_size_points = [page_width, page_height];
    let transform = Affine::scale(scale as f64) * page.initial_transform(true).to_kurbo();

    let cache = RenderCache::new();
    let pixmap = render(
        page,
        &cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    if u32::from(pixmap.width()) != width
        || u32::from(pixmap.height()) != height
        || pixmap.data_as_u8_slice().len() != rgba_len
    {
        return Err(PdfPreviewError::RenderFailed);
    }

    let text_capture = capture_text(page, transform, width, height)?;
    let rgba = pixmap.data_as_u8_slice().to_vec();

    Ok(PdfPageRender {
        page_index,
        page_count,
        page_size_points,
        rotation_degrees,
        width,
        height,
        rgba,
        text_spans: text_capture.spans,
        text_truncated: text_capture.truncated,
    })
}

struct TextCapture {
    spans: Vec<PdfTextSpan>,
    text_bytes: usize,
    truncated: bool,
    width: u32,
    height: u32,
}

fn capture_text(
    page: &Page<'_>,
    transform: Affine,
    width: u32,
    height: u32,
) -> Result<TextCapture, PdfPreviewError> {
    let mut context = Context::new(
        transform,
        Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
        &InterpreterCache::new(),
        page.xref(),
        InterpreterSettings::default(),
    );
    let mut capture = TextCapture {
        spans: Vec::new(),
        text_bytes: 0,
        truncated: false,
        width,
        height,
    };
    interpret_page(page, &mut context, &mut capture);
    Ok(capture)
}

impl<'a> Device<'a> for TextCapture {
    fn draw_path(&mut self, _: &hayro::kurbo::BezPath, _: DrawProps<'a>, _: &DrawMode) {}

    fn push_clip_path(&mut self, _: &ClipPath) {}

    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}

    fn draw_glyph_run(&mut self, glyph_run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        if self.truncated || self.spans.len() >= MAX_PDF_TEXT_SPANS {
            self.truncated = true;
            return;
        }

        let mut text = String::new();
        let mut bounds: Option<Rect> = None;
        for glyph in glyph_run.glyphs() {
            let Some(unicode) = glyph.as_unicode() else {
                continue;
            };
            let glyph_text = match unicode {
                hayro::hayro_interpret::hayro_cmap::BfString::Char(value) => value.to_string(),
                hayro::hayro_interpret::hayro_cmap::BfString::String(value) => value,
            };
            let remaining = MAX_PDF_TEXT_BYTES.saturating_sub(self.text_bytes + text.len());
            if glyph_text.len() > remaining {
                let mut end = remaining;
                while end > 0 && !glyph_text.is_char_boundary(end) {
                    end -= 1;
                }
                text.push_str(&glyph_text[..end]);
                self.truncated = true;
                break;
            }
            text.push_str(&glyph_text);

            let local_bounds = glyph_bounds(glyph);
            let Some(local_bounds) = local_bounds else {
                continue;
            };
            let glyph_bounds =
                (props.transform * glyph.transform()).transform_rect_bbox(local_bounds);
            if !rect_is_finite(glyph_bounds) {
                continue;
            }
            bounds = Some(bounds.map_or(glyph_bounds, |current| current.union(glyph_bounds)));
        }

        let Some(bounds) = bounds else {
            return;
        };
        if text.is_empty() {
            return;
        }
        let page_bounds = Rect::new(0.0, 0.0, f64::from(self.width), f64::from(self.height));
        let clipped = bounds.intersect(page_bounds);
        if clipped.width() <= 0.0 || clipped.height() <= 0.0 {
            return;
        }
        let text_bytes = text.len();
        self.text_bytes = self.text_bytes.saturating_add(text_bytes);
        self.spans.push(PdfTextSpan {
            text,
            bounds: [
                clipped.x0 as f32,
                clipped.y0 as f32,
                clipped.width() as f32,
                clipped.height() as f32,
            ],
        });
    }

    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}

fn glyph_bounds(glyph: &hayro::hayro_interpret::font::PositionedGlyph<'_>) -> Option<Rect> {
    match &**glyph {
        Glyph::Outline(outline) => {
            let bbox = outline.outline().bounding_box();
            (bbox.width() > 0.0 && bbox.height() > 0.0).then_some(bbox)
        }
        Glyph::Type3(glyph) => {
            let advance = f64::from(glyph.advance_width().unwrap_or(500.0).abs().max(1.0));
            Some(Rect::new(0.0, -200.0, advance, 800.0))
        }
    }
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.x0.is_finite() && rect.y0.is_finite() && rect.x1.is_finite() && rect.y1.is_finite()
}

/// Return the page rotation as a stable clockwise degree value.
fn page_rotation_degrees(rotation: Rotation) -> u16 {
    match rotation {
        Rotation::None => 0,
        Rotation::Horizontal => 90,
        Rotation::Flipped => 180,
        Rotation::FlippedHorizontal => 270,
    }
}
