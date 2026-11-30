//! Isolated native PDF page rendering and the app-owned image state used by Preview and Quick Look.
//!
//! The core renderer is synchronous and accepts untrusted bytes. This module runs each page in a
//! child copy of the application executable, streams a bounded response from its pipe, and kills
//! the child on cancellation or after the v3 30-second deadline.

use std::collections::HashMap;
use std::io::{self, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use iyeris_core::CoreError;
use iyeris_core::pdf_preview::{
    MAX_PDF_PAGE_PIXELS, MAX_PDF_PREVIEW_BYTES, MAX_PDF_TEXT_BYTES, MAX_PDF_TEXT_SPANS,
    MAX_PDF_ZOOM_PERCENT, MIN_PDF_ZOOM_PERCENT, PdfPageRender, PdfTextSpan,
};
use rune::Pixels;
use tokio::io::AsyncReadExt;
use tokio::process::{ChildStdout, Command};
use tokio::sync::{Notify, Semaphore, watch};
use tokio::time::{Instant, timeout, timeout_at};

pub(crate) const WORKER_MODE_ARGUMENT: &str = "--iyeris-pdf-preview-worker";
const WORKER_PROTOCOL_MAGIC: &[u8; 8] = b"IYERPDF1";
const WORKER_TIMEOUT: Duration = Duration::from_secs(30);
const WORKER_REAP_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_WORKER_ERROR_BYTES: usize = 4096;
const MAX_PARALLEL_PDF_WORKERS: usize = 1;

static NEXT_WORKER_ID: AtomicU64 = AtomicU64::new(1);
static ACTIVE_WORKERS: OnceLock<Mutex<HashMap<u64, watch::Sender<bool>>>> = OnceLock::new();
static WORKER_FINISHED: OnceLock<Notify> = OnceLock::new();
static PDF_RENDER_SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();

/// Per-request cancellation shared by Preview state and the application shutdown registry.
#[derive(Clone)]
pub(crate) struct PdfWorkerCancellation {
    inner: Arc<PdfWorkerCancellationInner>,
}

struct PdfWorkerCancellationInner {
    id: u64,
    sender: watch::Sender<bool>,
}

impl Drop for PdfWorkerCancellationInner {
    fn drop(&mut self) {
        active_workers()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.id);
        worker_finished().notify_one();
    }
}

impl PdfWorkerCancellation {
    pub(crate) fn cancel(&self) {
        self.inner.sender.send_replace(true);
    }

    fn is_cancelled(&self) -> bool {
        *self.inner.sender.borrow()
    }
}

pub(crate) fn worker_cancellation() -> (PdfWorkerCancellation, watch::Receiver<bool>) {
    let (sender, receiver) = watch::channel(false);
    let id = NEXT_WORKER_ID.fetch_add(1, Ordering::Relaxed);
    active_workers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(id, sender.clone());
    (
        PdfWorkerCancellation {
            inner: Arc::new(PdfWorkerCancellationInner { id, sender }),
        },
        receiver,
    )
}

fn active_workers() -> &'static Mutex<HashMap<u64, watch::Sender<bool>>> {
    ACTIVE_WORKERS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn worker_finished() -> &'static Notify {
    WORKER_FINISHED.get_or_init(Notify::new)
}

fn render_slots() -> &'static Arc<Semaphore> {
    PDF_RENDER_SLOTS.get_or_init(|| Arc::new(Semaphore::new(MAX_PARALLEL_PDF_WORKERS)))
}

/// Cancel and reap every active PDF worker before the application runtime shuts down.
pub(crate) async fn shutdown_running_workers() {
    let workers = active_workers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .values()
        .cloned()
        .collect::<Vec<_>>();
    for worker in workers {
        worker.send_replace(true);
    }
    let drain_workers = async {
        loop {
            if active_workers()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_empty()
            {
                return;
            }
            worker_finished().notified().await;
        }
    };
    let _ = timeout(WORKER_REAP_TIMEOUT.saturating_mul(2), drain_workers).await;
}

/// App-side image and text state for one rendered PDF page.
#[derive(Default)]
pub(crate) struct PdfPreviewState {
    /// Rune pixels for the latest completed page.
    pub(crate) pixels: Option<Pixels>,
    /// Zero-based page index currently requested.
    pub(crate) page_index: usize,
    /// Page count known from the most recently completed render.
    pub(crate) page_count: usize,
    /// Render zoom percentage, limited to 50–300.
    pub(crate) zoom_percent: u16,
    /// Keep the page fully visible by scaling its presentation to the viewport.
    pub(crate) fit_to_view: bool,
    /// Crop- and rotation-aware page dimensions in points.
    pub(crate) page_size_points: [f32; 2],
    /// PDF page rotation in clockwise degrees.
    pub(crate) rotation_degrees: u16,
    /// Rendered pixel dimensions.
    pub(crate) dimensions: [u32; 2],
    /// Selectable/searchable text runs and page-pixel bounds.
    pub(crate) text_spans: Vec<PdfTextSpan>,
    /// True when the text layer was cut at its bounded output limit.
    pub(crate) text_truncated: bool,
    /// Last accepted wheel navigation event for this surface and document.
    last_wheel_navigation: Option<Instant>,
    /// Last accepted wheel zoom event for this surface and document.
    last_wheel_zoom: Option<Instant>,
}

impl PdfPreviewState {
    pub(crate) fn clear(&mut self) {
        self.pixels = None;
        self.page_index = 0;
        self.page_count = 0;
        self.zoom_percent = 100;
        self.fit_to_view = true;
        self.page_size_points = [0.0, 0.0];
        self.rotation_degrees = 0;
        self.dimensions = [0, 0];
        self.text_spans.clear();
        self.text_truncated = false;
        self.reset_wheel_cooldowns();
    }

    pub(crate) fn navigation_wheel_within_cooldown(&mut self, cooldown: Duration) -> bool {
        cooldown_active(&mut self.last_wheel_navigation, cooldown)
    }

    pub(crate) fn zoom_wheel_within_cooldown(&mut self, cooldown: Duration) -> bool {
        cooldown_active(&mut self.last_wheel_zoom, cooldown)
    }

    pub(crate) fn reset_wheel_cooldowns(&mut self) {
        self.last_wheel_navigation = None;
        self.last_wheel_zoom = None;
    }

    pub(crate) fn clear_pixels(&mut self) {
        self.pixels = None;
        self.dimensions = [0, 0];
        self.text_spans.clear();
        self.text_truncated = false;
    }

    pub(crate) fn apply(&mut self, page: PdfPageRender, zoom_percent: u16) {
        let pixels = self.pixels.get_or_insert_with(Pixels::new);
        pixels.set(page.width, page.height, page.rgba);
        self.page_index = page.page_index;
        self.page_count = page.page_count;
        self.zoom_percent = zoom_percent;
        self.page_size_points = page.page_size_points;
        self.rotation_degrees = page.rotation_degrees;
        self.dimensions = [page.width, page.height];
        self.text_spans = page.text_spans;
        self.text_truncated = page.text_truncated;
    }
}

fn cooldown_active(last: &mut Option<Instant>, cooldown: Duration) -> bool {
    let now = Instant::now();
    if last.is_some_and(|at| now.duration_since(at) < cooldown) {
        return true;
    }
    *last = Some(now);
    false
}

/// Spawn the isolated renderer for one file/page request.
pub(crate) async fn render_file_page(
    file_path: String,
    max_bytes: u64,
    page_index: usize,
    zoom_percent: u16,
    cancellation: PdfWorkerCancellation,
    mut cancellation_rx: watch::Receiver<bool>,
) -> Result<PdfPageRender, CoreError> {
    if !(MIN_PDF_ZOOM_PERCENT..=MAX_PDF_ZOOM_PERCENT).contains(&zoom_percent) {
        return Err(CoreError::Message(
            "PDF zoom must be between 50% and 300%".into(),
        ));
    }
    if page_index > u32::MAX as usize {
        return Err(CoreError::Message("PDF page index is too large".into()));
    }
    let max_bytes = max_bytes.min(MAX_PDF_PREVIEW_BYTES);
    if cancellation.is_cancelled() {
        return Err(CoreError::Message("PDF preview cancelled".into()));
    }
    let deadline = Instant::now() + WORKER_TIMEOUT;
    let _render_slot = match timeout_at(deadline, async {
        tokio::select! {
            _ = cancellation_rx.changed() => Err(CoreError::Message("PDF preview cancelled".into())),
            permit = render_slots().clone().acquire_owned() => permit
                .map_err(|error| CoreError::Message(format!("PDF renderer queue failed: {error}"))),
        }
    })
    .await
    {
        Err(_) => {
            return Err(CoreError::Message(
                "PDF preview timed out waiting for rendering capacity".into(),
            ));
        }
        Ok(Err(error)) => return Err(error),
        Ok(Ok(permit)) => permit,
    };
    let executable = std::env::current_exe()
        .map_err(|error| CoreError::Message(format!("Cannot locate PDF renderer: {error}")))?;
    let mut child = Command::new(executable)
        .arg(WORKER_MODE_ARGUMENT)
        .arg(file_path)
        .arg(max_bytes.to_string())
        .arg(page_index.to_string())
        .arg(zoom_percent.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| CoreError::Message(format!("Cannot start PDF renderer: {error}")))?;
    let mut stdout = child.stdout.take().ok_or_else(|| {
        CoreError::Message("PDF renderer did not provide its bounded output pipe".into())
    })?;
    let mut stop_worker = false;
    let result = tokio::select! {
        _ = cancellation_rx.changed() => {
            stop_worker = true;
            Err(CoreError::Message("PDF preview cancelled".into()))
        }
        result = timeout_at(deadline, async {
            let page = read_worker_response(&mut stdout).await?;
            let exit_status = child.wait().await
                .map_err(|error| CoreError::Message(format!("PDF renderer process failed: {error}")))?;
            if exit_status.success() {
                Ok(page)
            } else {
                Err(CoreError::Message("PDF renderer process exited unexpectedly".into()))
            }
        }) => match result {
            Err(_) => {
                stop_worker = true;
                Err(CoreError::Message("PDF preview rendering timed out after 30 seconds".into()))
            }
            Ok(Err(error)) => {
                stop_worker = true;
                Err(error)
            }
            Ok(Ok(page)) => Ok(page),
        }
    };

    if stop_worker {
        let _ = child.start_kill();
        let _ = timeout(WORKER_REAP_TIMEOUT, child.wait()).await;
    }
    result
}

async fn read_worker_response(stdout: &mut ChildStdout) -> Result<PdfPageRender, CoreError> {
    let mut magic = [0; WORKER_PROTOCOL_MAGIC.len()];
    stdout.read_exact(&mut magic).await.map_err(|error| {
        worker_protocol_error(format!("could not read response header: {error}"))
    })?;
    if &magic != WORKER_PROTOCOL_MAGIC {
        return Err(worker_protocol_error("invalid response signature"));
    }
    let status = read_u8(stdout).await?;
    if status == 1 {
        let error_len = read_u32(stdout).await? as usize;
        if error_len > MAX_WORKER_ERROR_BYTES {
            return Err(worker_protocol_error(
                "error response exceeded its byte limit",
            ));
        }
        let mut error = vec![0; error_len];
        stdout.read_exact(&mut error).await.map_err(|read_error| {
            worker_protocol_error(format!("could not read error response: {read_error}"))
        })?;
        let error = String::from_utf8(error)
            .map_err(|_| worker_protocol_error("error response was not UTF-8"))?;
        ensure_worker_eof(stdout).await?;
        return Err(CoreError::Message(error));
    }
    if status != 0 {
        return Err(worker_protocol_error("unknown response status"));
    }

    let page_index = read_u32(stdout).await? as usize;
    let page_count = read_u32(stdout).await? as usize;
    let width = read_u32(stdout).await?;
    let height = read_u32(stdout).await?;
    let page_width_points = read_f32(stdout).await?;
    let page_height_points = read_f32(stdout).await?;
    let rotation_degrees = read_u32(stdout).await?;
    let flags = read_u32(stdout).await?;
    let text_count = read_u32(stdout).await? as usize;
    if page_count == 0
        || page_index >= page_count
        || width == 0
        || height == 0
        || width > u32::from(u16::MAX)
        || height > u32::from(u16::MAX)
        || !page_width_points.is_finite()
        || !page_height_points.is_finite()
        || page_width_points <= 0.0
        || page_height_points <= 0.0
        || !matches!(rotation_degrees, 0 | 90 | 180 | 270)
        || flags & !1 != 0
        || text_count > MAX_PDF_TEXT_SPANS
    {
        return Err(worker_protocol_error("response metadata failed validation"));
    }

    let pixel_count = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| worker_protocol_error("pixel dimensions overflow"))?;
    if pixel_count > MAX_PDF_PAGE_PIXELS {
        return Err(worker_protocol_error("pixel response exceeded its limit"));
    }
    let pixel_bytes = usize::try_from(pixel_count)
        .ok()
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| worker_protocol_error("pixel byte count overflow"))?;

    let mut text_spans = Vec::new();
    text_spans
        .try_reserve_exact(text_count)
        .map_err(|_| worker_protocol_error("text response allocation failed"))?;
    let mut total_text_bytes = 0usize;
    for _ in 0..text_count {
        let text_len = read_u32(stdout).await? as usize;
        total_text_bytes = total_text_bytes
            .checked_add(text_len)
            .ok_or_else(|| worker_protocol_error("text byte count overflow"))?;
        if text_len > MAX_PDF_TEXT_BYTES || total_text_bytes > MAX_PDF_TEXT_BYTES {
            return Err(worker_protocol_error(
                "text response exceeded its byte limit",
            ));
        }
        let bounds = [
            read_f32(stdout).await?,
            read_f32(stdout).await?,
            read_f32(stdout).await?,
            read_f32(stdout).await?,
        ];
        if !bounds.iter().all(|value| value.is_finite()) || bounds[2] < 0.0 || bounds[3] < 0.0 {
            return Err(worker_protocol_error("text geometry failed validation"));
        }
        let mut text = vec![0; text_len];
        stdout.read_exact(&mut text).await.map_err(|error| {
            worker_protocol_error(format!("could not read text response: {error}"))
        })?;
        text_spans.push(PdfTextSpan {
            text: String::from_utf8(text)
                .map_err(|_| worker_protocol_error("text response was not UTF-8"))?,
            bounds,
        });
    }

    let mut rgba = Vec::new();
    rgba.try_reserve_exact(pixel_bytes)
        .map_err(|_| worker_protocol_error("pixel response allocation failed"))?;
    rgba.resize(pixel_bytes, 0);
    stdout.read_exact(&mut rgba).await.map_err(|error| {
        worker_protocol_error(format!("could not read pixel response: {error}"))
    })?;
    ensure_worker_eof(stdout).await?;

    Ok(PdfPageRender {
        page_index,
        page_count,
        page_size_points: [page_width_points, page_height_points],
        rotation_degrees: rotation_degrees as u16,
        width,
        height,
        rgba,
        text_spans,
        text_truncated: flags & 1 != 0,
    })
}

async fn read_u8(stdout: &mut ChildStdout) -> Result<u8, CoreError> {
    let mut bytes = [0; 1];
    stdout
        .read_exact(&mut bytes)
        .await
        .map_err(|error| worker_protocol_error(format!("could not read status: {error}")))?;
    Ok(bytes[0])
}

async fn read_u32(stdout: &mut ChildStdout) -> Result<u32, CoreError> {
    let mut bytes = [0; 4];
    stdout
        .read_exact(&mut bytes)
        .await
        .map_err(|error| worker_protocol_error(format!("could not read integer: {error}")))?;
    Ok(u32::from_le_bytes(bytes))
}

async fn read_f32(stdout: &mut ChildStdout) -> Result<f32, CoreError> {
    let mut bytes = [0; 4];
    stdout
        .read_exact(&mut bytes)
        .await
        .map_err(|error| worker_protocol_error(format!("could not read float: {error}")))?;
    Ok(f32::from_le_bytes(bytes))
}

async fn ensure_worker_eof(stdout: &mut ChildStdout) -> Result<(), CoreError> {
    let mut extra = [0; 1];
    let read = stdout
        .read(&mut extra)
        .await
        .map_err(|error| worker_protocol_error(format!("could not close response: {error}")))?;
    if read == 0 {
        Ok(())
    } else {
        Err(worker_protocol_error("response included trailing bytes"))
    }
}

fn worker_protocol_error(description: impl AsRef<str>) -> CoreError {
    CoreError::Message(format!(
        "PDF renderer returned invalid output: {}",
        description.as_ref()
    ))
}

/// Run the private child-process entry point. `args` excludes the mode flag.
pub(crate) fn run_worker_mode(args: &[std::ffi::OsString]) -> i32 {
    let result = run_worker_mode_inner(args);
    let mut stdout = io::stdout().lock();
    let write_result = match result {
        Ok(page) => write_page_response(&mut stdout, page),
        Err(error) => write_error_response(&mut stdout, &error),
    };
    if write_result.is_err() {
        return 2;
    }
    0
}

fn run_worker_mode_inner(args: &[std::ffi::OsString]) -> Result<PdfPageRender, CoreError> {
    if args.len() != 4 {
        return Err(CoreError::Message("Invalid PDF renderer arguments".into()));
    }
    let path = args[0].to_string_lossy().into_owned();
    let max_bytes = args[1]
        .to_str()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| CoreError::Message("Invalid PDF preview byte limit".into()))?;
    let page_index = args[2]
        .to_str()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or_else(|| CoreError::Message("Invalid PDF page number".into()))?;
    let zoom_percent = args[3]
        .to_str()
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| CoreError::Message("Invalid PDF zoom".into()))?;
    if max_bytes > MAX_PDF_PREVIEW_BYTES
        || page_index > u32::MAX as usize
        || !(MIN_PDF_ZOOM_PERCENT..=MAX_PDF_ZOOM_PERCENT).contains(&zoom_percent)
    {
        return Err(CoreError::Message(
            "PDF renderer request exceeded its limits".into(),
        ));
    }
    let bytes = iyeris_core::pdf_preview::read_pdf_bytes_sync(path, max_bytes)?;
    iyeris_core::pdf_preview::render_page(bytes, page_index, zoom_percent)
        .map_err(|error| CoreError::Message(error.to_string()))
}

fn write_page_response(writer: &mut impl Write, page: PdfPageRender) -> io::Result<()> {
    writer.write_all(WORKER_PROTOCOL_MAGIC)?;
    writer.write_all(&[0])?;
    write_u32(writer, page.page_index as u32)?;
    write_u32(writer, page.page_count as u32)?;
    write_u32(writer, page.width)?;
    write_u32(writer, page.height)?;
    write_f32(writer, page.page_size_points[0])?;
    write_f32(writer, page.page_size_points[1])?;
    write_u32(writer, u32::from(page.rotation_degrees))?;
    write_u32(writer, u32::from(page.text_truncated))?;
    write_u32(writer, page.text_spans.len() as u32)?;
    for span in page.text_spans {
        write_u32(writer, span.text.len() as u32)?;
        for value in span.bounds {
            write_f32(writer, value)?;
        }
        writer.write_all(span.text.as_bytes())?;
    }
    writer.write_all(&page.rgba)?;
    writer.flush()
}

fn write_error_response(writer: &mut impl Write, error: &CoreError) -> io::Result<()> {
    let description = error.to_string();
    let mut end = description.len().min(MAX_WORKER_ERROR_BYTES);
    while !description.is_char_boundary(end) {
        end -= 1;
    }
    writer.write_all(WORKER_PROTOCOL_MAGIC)?;
    writer.write_all(&[1])?;
    write_u32(writer, end as u32)?;
    writer.write_all(&description.as_bytes()[..end])?;
    writer.flush()
}

fn write_u32(writer: &mut impl Write, value: u32) -> io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

fn write_f32(writer: &mut impl Write, value: f32) -> io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}
