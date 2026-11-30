//! Bounded, read-only preview state and workers for text, Markdown, images, archives, and media.
//!
//! Reads and decoder allocations are bounded; asynchronous results are gated by target identity.
//! Unsupported, loading, error, truncation, and success states remain distinct.
//! The full failure inventory is maintained in scripts/media-preview-failure-modes.md.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use iyeris_core::CoreError;
use iyeris_core::file_operations;
use iyeris_core::settings_v4::ActivePane;
use rune::Waker;

pub(crate) mod archive;
#[path = "shell_preview/image.rs"]
pub(crate) mod image_preview;
pub(crate) mod markdown;
pub(crate) mod media;
pub(crate) mod pdf;
pub(crate) mod syntax;

pub(crate) const PREVIEW_MARKDOWN_READ_LIMIT_BYTES: u64 = 100 * 1024;
pub(crate) const PREVIEW_TEXT_READ_LIMIT_BYTES: u64 = 50 * 1024;
pub(crate) const QUICKLOOK_TEXT_READ_LIMIT_BYTES: u64 = 100 * 1024;
pub(crate) const PREVIEW_PANEL_MINIMUM_VIEWPORT_WIDTH: f32 = 900.0;

pub(crate) fn preview_limit_bytes(size_mb: f64) -> u64 {
    let size_mb = if size_mb.is_finite() {
        size_mb.clamp(1.0, 50.0)
    } else {
        50.0
    };
    (size_mb * 1024.0 * 1024.0) as u64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreviewKind {
    Text,
    Code,
    Markdown,
    Image,
    Pdf,
    Audio,
    Video,
    Archive,
    UnsupportedArchive,
}

impl PreviewKind {
    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Code => "code source",
            Self::Markdown => "Markdown",
            Self::Image => "image",
            Self::Pdf => "PDF",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Archive => "archive contents",
            Self::UnsupportedArchive => "archive",
        }
    }
}

pub(crate) fn classify_file(name: &str, extension: &str) -> Option<PreviewKind> {
    if let Some(supported) = archive::classify_archive(name, extension) {
        return Some(if supported {
            PreviewKind::Archive
        } else {
            PreviewKind::UnsupportedArchive
        });
    }

    let extension = extension.to_ascii_lowercase();
    if extension == "pdf" {
        return Some(PreviewKind::Pdf);
    }
    if matches!(
        extension.as_str(),
        "md" | "markdown" | "mdown" | "mkd" | "mkdn"
    ) {
        return Some(PreviewKind::Markdown);
    }
    if matches!(
        extension.as_str(),
        "png" | "apng" | "jpg" | "jpeg" | "jfif" | "gif" | "webp" | "bmp" | "ico" | "svg" | "icns"
    ) {
        return Some(PreviewKind::Image);
    }
    let lower_name = name.to_ascii_lowercase();
    if matches!(
        lower_name.as_str(),
        "makefile" | "dockerfile" | "cmakelists.txt"
    ) {
        return Some(PreviewKind::Code);
    }
    if matches!(
        lower_name.as_str(),
        ".gitignore" | ".gitattributes" | ".editorconfig" | ".dockerignore" | ".env"
    ) {
        return Some(PreviewKind::Text);
    }
    if matches!(
        extension.as_str(),
        "txt"
            | "text"
            | "log"
            | "csv"
            | "tsv"
            | "ini"
            | "cfg"
            | "conf"
            | "config"
            | "env"
            | "properties"
            | "readme"
            | "gitignore"
            | "gitattributes"
            | "editorconfig"
            | "dockerignore"
            | "rst"
            | "tex"
            | "adoc"
            | "asciidoc"
            | "maven"
    ) {
        return Some(PreviewKind::Text);
    }
    if matches!(
        extension.as_str(),
        "rs" | "toml"
            | "json"
            | "jsonc"
            | "yaml"
            | "yml"
            | "xml"
            | "html"
            | "htm"
            | "css"
            | "scss"
            | "sass"
            | "less"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "vue"
            | "svelte"
            | "py"
            | "pyc"
            | "pyw"
            | "rb"
            | "go"
            | "java"
            | "kt"
            | "kts"
            | "scala"
            | "c"
            | "h"
            | "cc"
            | "cpp"
            | "cxx"
            | "hpp"
            | "cs"
            | "fs"
            | "sql"
            | "sh"
            | "bash"
            | "zsh"
            | "fish"
            | "ps1"
            | "bat"
            | "cmd"
            | "swift"
            | "php"
            | "perl"
            | "pl"
            | "lua"
            | "r"
            | "dart"
            | "ex"
            | "exs"
            | "elm"
            | "gradle"
            | "diff"
            | "patch"
            | "lock"
            | "dockerfile"
            | "makefile"
            | "cmake"
            | "graphql"
            | "proto"
    ) {
        return Some(PreviewKind::Code);
    }
    // Match v3's dispatch order: image and text/source formats win where an extension overlaps
    // media aliases; the remaining formats are local video and audio files.
    if matches!(
        extension.as_str(),
        "mp4"
            | "m4v"
            | "mov"
            | "webm"
            | "mkv"
            | "avi"
            | "ogv"
            | "ogm"
            | "mpg"
            | "mpeg"
            | "mpe"
            | "m1v"
            | "m2v"
            | "3gp"
            | "3g2"
            | "m2ts"
            | "mts"
            | "flv"
            | "f4v"
            | "wmv"
            | "asf"
            | "vob"
    ) {
        return Some(PreviewKind::Video);
    }
    if matches!(
        extension.as_str(),
        "mp3"
            | "mp2"
            | "mpa"
            | "wav"
            | "flac"
            | "ogg"
            | "oga"
            | "opus"
            | "m4a"
            | "m4b"
            | "m4r"
            | "alac"
            | "aac"
            | "wma"
            | "aiff"
            | "aif"
            | "aifc"
            | "mka"
            | "amr"
            | "ac3"
            | "eac3"
            | "mid"
            | "midi"
            | "caf"
    ) {
        return Some(PreviewKind::Audio);
    }
    if extension.is_empty()
        && matches!(
            lower_name.as_str(),
            "readme" | "license" | "justfile" | "procfile"
        )
    {
        return Some(PreviewKind::Text);
    }
    None
}

struct PreviewContent {
    text: String,
    is_truncated: bool,
}

enum PreviewPayload {
    Text(PreviewContent),
    Image(Vec<u8>),
    Media,
    Pdf {
        page: iyeris_core::pdf_preview::PdfPageRender,
        zoom_percent: u16,
    },
}

#[derive(Clone, Copy)]
struct PreviewReadLimits {
    text_bytes: u64,
    image_bytes: u64,
    media_bytes: u64,
}

struct PreviewCompletion {
    request_id: u64,
    owner_path: String,
    tab_id: String,
    file_path: String,
    result: PreviewCompletionResult,
}

enum PreviewCompletionResult {
    Read {
        result: Result<PreviewPayload, CoreError>,
        regular_target: bool,
    },
    TargetValid,
    InvalidTarget,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewTarget {
    Regular,
    Fifo,
    Other,
}

pub(crate) struct PreviewState {
    pub(crate) open: bool,
    pub(crate) loading: bool,
    pub(crate) kind: Option<PreviewKind>,
    pub(crate) file_path: String,
    pub(crate) status: String,
    pub(crate) content: String,
    pub(crate) error: Option<String>,
    pub(crate) unsupported: bool,
    pub(crate) truncated: bool,
    pub(crate) empty_selection: bool,
    pub(crate) markdown_source_view: bool,
    pub(crate) markdown_first_link_focus_key: Option<String>,
    pub(crate) image_preview: image_preview::ImagePreview,
    pub(crate) pdf_preview: pdf::PdfPreviewState,
    pub(crate) archive: archive::ArchivePreviewState,
    pub(crate) media_player: Option<media::LocalMediaPlayer>,
    #[cfg(target_os = "macos")]
    refreshing: bool,
    #[cfg(target_os = "macos")]
    watchable: bool,
    request_id: u64,
    pdf_worker_cancel: Option<pdf::PdfWorkerCancellation>,
    text_read_limit_bytes: u64,
    max_image_bytes: u64,
    max_media_bytes: u64,
    media_autoplay: bool,
    media_waker: Option<Waker>,
    viewport_width_bits: AtomicU32,
    owner_path: String,
    tab_id: String,
    owner_pane: ActivePane,
    sender: mpsc::Sender<PreviewCompletion>,
    receiver: mpsc::Receiver<PreviewCompletion>,
}

pub(crate) struct PreviewRequest {
    pub(crate) file_path: String,
    pub(crate) owner_path: String,
    pub(crate) tab_id: String,
    pub(crate) owner_pane: ActivePane,
    pub(crate) kind: Option<PreviewKind>,
    pub(crate) text_read_limit_bytes: u64,
    pub(crate) max_image_bytes: u64,
    pub(crate) media_autoplay: bool,
}

impl PreviewState {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            open: false,
            loading: false,
            kind: None,
            file_path: String::new(),
            status: String::new(),
            content: String::new(),
            error: None,
            unsupported: false,
            truncated: false,
            empty_selection: false,
            markdown_source_view: false,
            markdown_first_link_focus_key: None,
            image_preview: image_preview::ImagePreview::default(),
            pdf_preview: pdf::PdfPreviewState::default(),
            archive: archive::ArchivePreviewState::new(),
            media_player: None,
            #[cfg(target_os = "macos")]
            refreshing: false,
            #[cfg(target_os = "macos")]
            watchable: false,
            request_id: 0,
            pdf_worker_cancel: None,
            text_read_limit_bytes: PREVIEW_TEXT_READ_LIMIT_BYTES,
            max_image_bytes: image_preview::MAX_IMAGE_PREVIEW_BYTES,
            max_media_bytes: preview_limit_bytes(50.0),
            media_autoplay: false,
            media_waker: None,
            viewport_width_bits: AtomicU32::new(1120.0_f32.to_bits()),
            owner_path: String::new(),
            tab_id: String::new(),
            owner_pane: ActivePane::Left,
            sender,
            receiver,
        }
    }

    pub(crate) fn update_viewport_width(&self, width: f32) {
        if width.is_finite() && width >= 0.0 {
            self.viewport_width_bits
                .store(width.to_bits(), Ordering::Relaxed);
        }
    }

    pub(crate) fn panel_supported_at_current_width(&self) -> bool {
        f32::from_bits(self.viewport_width_bits.load(Ordering::Relaxed))
            > PREVIEW_PANEL_MINIMUM_VIEWPORT_WIDTH
    }

    pub(crate) fn open(&mut self, request: PreviewRequest, waker: Option<Waker>) {
        let PreviewRequest {
            file_path,
            owner_path,
            tab_id,
            owner_pane,
            kind,
            text_read_limit_bytes,
            max_image_bytes,
            media_autoplay,
        } = request;
        self.archive.close();
        self.cancel_pdf_worker();
        self.stop_media_player();
        self.request_id = self.request_id.wrapping_add(1);
        self.open = true;
        self.loading = false;
        self.kind = kind;
        self.text_read_limit_bytes = text_read_limit_bytes;
        self.file_path = file_path.clone();
        self.max_image_bytes = max_image_bytes.min(image_preview::MAX_IMAGE_PREVIEW_BYTES);
        self.max_media_bytes = max_image_bytes;
        self.media_autoplay = media_autoplay;
        self.media_waker = waker.clone();
        self.owner_path = owner_path.clone();
        self.tab_id = tab_id.clone();
        self.owner_pane = owner_pane;
        self.status.clear();
        self.content.clear();
        self.error = None;
        self.unsupported = kind.is_none();
        self.truncated = false;
        self.empty_selection = false;
        self.markdown_source_view = false;
        self.markdown_first_link_focus_key = None;
        self.pdf_preview.clear();
        if kind == Some(PreviewKind::Image) {
            self.image_preview.begin(waker.clone());
        } else {
            self.image_preview.clear();
        }
        #[cfg(target_os = "macos")]
        {
            self.refreshing = false;
            self.watchable = false;
        }

        if matches!(
            kind,
            Some(PreviewKind::Archive | PreviewKind::UnsupportedArchive)
        ) {
            self.archive.open(
                file_path,
                owner_path,
                tab_id,
                kind == Some(PreviewKind::Archive),
                waker,
            );
            #[cfg(target_os = "macos")]
            {
                self.watchable = self.archive.regular_target;
            }
            return;
        }

        let Some(kind) = kind else {
            let extension = std::path::Path::new(&file_path)
                .extension()
                .and_then(|value| value.to_str())
                .map(|value| format!(".{value}"))
                .unwrap_or_else(|| "this file type".into());
            self.status = format!("Preview is not available for {extension} files.");
            return;
        };

        self.loading = true;
        self.status = format!("Loading {} preview…", kind.description());
        self.start_read(waker);
    }

    pub(crate) fn show_empty_selection(
        &mut self,
        owner_path: String,
        tab_id: String,
        owner_pane: ActivePane,
    ) -> bool {
        if self.open
            && self.file_path.is_empty()
            && self.owner_path == owner_path
            && self.tab_id == tab_id
            && self.owner_pane == owner_pane
            && self.empty_selection
        {
            return false;
        }
        self.archive.close();
        self.cancel_pdf_worker();
        self.stop_media_player();
        self.pdf_preview.clear();
        self.request_id = self.request_id.wrapping_add(1);
        self.open = true;
        self.loading = false;
        self.kind = None;
        self.file_path.clear();
        self.owner_path = owner_path;
        self.tab_id = tab_id;
        self.owner_pane = owner_pane;
        self.media_autoplay = false;
        self.media_waker = None;
        self.status = "Select a file to preview.".into();
        self.content.clear();
        self.error = None;
        self.unsupported = false;
        self.truncated = false;
        self.empty_selection = true;
        self.markdown_source_view = false;
        self.markdown_first_link_focus_key = None;
        self.image_preview.clear();
        #[cfg(target_os = "macos")]
        {
            self.refreshing = false;
            self.watchable = false;
        }
        true
    }

    pub(crate) fn matches_target(
        &self,
        file_path: &str,
        owner_path: &str,
        tab_id: &str,
        kind: Option<PreviewKind>,
    ) -> bool {
        self.open
            && !self.empty_selection
            && self.file_path == file_path
            && self.owner_path == owner_path
            && self.tab_id == tab_id
            && self.kind == kind
    }

    pub(crate) fn set_owner_pane(&mut self, owner_pane: ActivePane) {
        self.owner_pane = owner_pane;
    }

    pub(crate) fn owner_path(&self) -> &str {
        &self.owner_path
    }

    pub(crate) fn owner_pane(&self) -> ActivePane {
        self.owner_pane
    }

    pub(crate) fn refresh(&mut self, kind: PreviewKind, waker: Option<Waker>) {
        if !self.open {
            return;
        }
        self.media_waker = waker.clone();
        self.cancel_pdf_worker();
        self.request_id = self.request_id.wrapping_add(1);
        self.kind = Some(kind);
        self.unsupported = false;
        self.stop_media_player();

        if matches!(kind, PreviewKind::Archive | PreviewKind::UnsupportedArchive) {
            self.loading = false;
            self.content.clear();
            self.error = None;
            self.truncated = false;
            self.markdown_source_view = false;
            self.markdown_first_link_focus_key = None;
            self.image_preview.clear();
            self.pdf_preview.clear();
            #[cfg(target_os = "macos")]
            {
                self.refreshing = kind == PreviewKind::Archive;
                self.watchable = kind == PreviewKind::UnsupportedArchive;
            }
            self.archive.refresh(
                self.file_path.clone(),
                self.owner_path.clone(),
                self.tab_id.clone(),
                kind == PreviewKind::Archive,
                waker,
            );
            return;
        }
        self.archive.close();

        if kind == PreviewKind::Image {
            self.image_preview.begin(waker.clone());
            self.loading = true;
            self.content.clear();
            self.error = None;
            self.truncated = false;
            self.status = "Loading image preview…".into();
        } else {
            self.image_preview.clear();
        }
        if kind == PreviewKind::Pdf {
            self.loading = true;
            self.content.clear();
            self.error = None;
            self.truncated = false;
            self.pdf_preview.reset_wheel_cooldowns();
            self.pdf_preview.clear_pixels();
            self.status = format!("Loading PDF page {}…", self.pdf_preview.page_index + 1);
        } else {
            self.pdf_preview.clear();
        }
        if matches!(kind, PreviewKind::Audio | PreviewKind::Video) {
            self.loading = true;
            self.content.clear();
            self.error = None;
            self.truncated = false;
            self.status = format!("Loading {} preview…", kind.description());
        }
        #[cfg(target_os = "macos")]
        {
            self.refreshing = true;
        }
        self.start_read(waker);
    }

    pub(crate) fn request_pdf_page(&mut self, page_index: usize, waker: Option<Waker>) {
        if !self.open
            || self.kind != Some(PreviewKind::Pdf)
            || page_index >= self.pdf_preview.page_count
        {
            return;
        }
        let zoom_percent = self.pdf_preview.zoom_percent;
        let fit_to_view = self.pdf_preview.fit_to_view;
        self.request_pdf_render(page_index, zoom_percent, fit_to_view, waker);
    }

    pub(crate) fn request_pdf_zoom(&mut self, zoom_percent: u16, waker: Option<Waker>) {
        if !self.open
            || self.kind != Some(PreviewKind::Pdf)
            || !(iyeris_core::pdf_preview::MIN_PDF_ZOOM_PERCENT
                ..=iyeris_core::pdf_preview::MAX_PDF_ZOOM_PERCENT)
                .contains(&zoom_percent)
        {
            return;
        }
        self.request_pdf_render(self.pdf_preview.page_index, zoom_percent, false, waker);
    }

    pub(crate) fn request_pdf_fit(&mut self, zoom_percent: u16, waker: Option<Waker>) {
        if !self.open
            || self.kind != Some(PreviewKind::Pdf)
            || !(iyeris_core::pdf_preview::MIN_PDF_ZOOM_PERCENT
                ..=iyeris_core::pdf_preview::MAX_PDF_ZOOM_PERCENT)
                .contains(&zoom_percent)
        {
            return;
        }
        self.request_pdf_render(self.pdf_preview.page_index, zoom_percent, true, waker);
    }

    fn request_pdf_render(
        &mut self,
        page_index: usize,
        zoom_percent: u16,
        fit_to_view: bool,
        waker: Option<Waker>,
    ) {
        self.cancel_pdf_worker();
        self.request_id = self.request_id.wrapping_add(1);
        self.pdf_preview.page_index = page_index;
        self.pdf_preview.zoom_percent = zoom_percent;
        self.pdf_preview.fit_to_view = fit_to_view;
        self.pdf_preview.clear_pixels();
        self.loading = true;
        self.content.clear();
        self.error = None;
        self.status = format!("Loading PDF page {}…", page_index + 1);
        self.start_read(waker);
    }

    pub(crate) fn toggle_markdown_source_view(&mut self) {
        if self.open && self.kind == Some(PreviewKind::Markdown) {
            self.markdown_source_view = !self.markdown_source_view;
        }
    }

    pub(crate) fn validate_regular_target(&mut self, waker: Option<Waker>) {
        if !self.open {
            return;
        }
        self.cancel_pdf_worker();
        self.request_id = self.request_id.wrapping_add(1);
        #[cfg(target_os = "macos")]
        {
            self.refreshing = true;
            self.watchable = false;
        }
        let request_id = self.request_id;
        let owner_path = self.owner_path.clone();
        let tab_id = self.tab_id.clone();
        let file_path = self.file_path.clone();
        let sender = self.sender.clone();
        tokio::spawn(async move {
            let result = match preview_target(file_path.clone()).await {
                Ok(PreviewTarget::Regular) => PreviewCompletionResult::TargetValid,
                Ok(_) => PreviewCompletionResult::InvalidTarget,
                Err(error) => PreviewCompletionResult::Read {
                    result: Err(error),
                    regular_target: false,
                },
            };
            if let (Ok(()), Some(waker)) = (
                sender.send(PreviewCompletion {
                    request_id,
                    owner_path,
                    tab_id,
                    file_path,
                    result,
                }),
                waker,
            ) {
                waker();
            }
        });
    }

    fn start_read(&mut self, waker: Option<Waker>) {
        let request_id = self.request_id;
        let owner_path = self.owner_path.clone();
        let tab_id = self.tab_id.clone();
        let file_path = self.file_path.clone();
        let kind = self.kind;
        let read_limits = PreviewReadLimits {
            text_bytes: self.text_read_limit_bytes,
            image_bytes: self.max_image_bytes,
            media_bytes: self.max_media_bytes,
        };
        let page_index = self.pdf_preview.page_index;
        let zoom_percent = self.pdf_preview.zoom_percent;
        let cancellation = if kind == Some(PreviewKind::Pdf) {
            let (cancellation, receiver) = pdf::worker_cancellation();
            self.pdf_worker_cancel = Some(cancellation.clone());
            Some((cancellation, receiver))
        } else {
            None
        };
        let sender = self.sender.clone();
        tokio::spawn(async move {
            let result = match preview_target(file_path.clone()).await {
                Ok(PreviewTarget::Fifo) => PreviewCompletionResult::Read {
                    result: Err(non_regular_preview_error()),
                    regular_target: false,
                },
                Ok(PreviewTarget::Other) => PreviewCompletionResult::InvalidTarget,
                Err(error) => PreviewCompletionResult::Read {
                    result: Err(error),
                    regular_target: false,
                },
                Ok(PreviewTarget::Regular) => {
                    let payload = read_preview_payload(
                        file_path.clone(),
                        kind,
                        read_limits,
                        page_index,
                        zoom_percent,
                        cancellation,
                    )
                    .await;
                    match preview_target(file_path.clone()).await {
                        Ok(PreviewTarget::Regular) => PreviewCompletionResult::Read {
                            result: payload,
                            regular_target: true,
                        },
                        Ok(PreviewTarget::Fifo) if payload.is_err() => {
                            PreviewCompletionResult::Read {
                                result: Err(non_regular_preview_error()),
                                regular_target: false,
                            }
                        }
                        Ok(_) => PreviewCompletionResult::InvalidTarget,
                        Err(_) => PreviewCompletionResult::Read {
                            result: payload,
                            regular_target: false,
                        },
                    }
                }
            };
            if let (Ok(()), Some(waker)) = (
                sender.send(PreviewCompletion {
                    request_id,
                    owner_path,
                    tab_id,
                    file_path,
                    result,
                }),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn close(&mut self) {
        self.archive.close();
        self.cancel_pdf_worker();
        self.stop_media_player();
        self.request_id = self.request_id.wrapping_add(1);
        self.open = false;
        self.loading = false;
        self.kind = None;
        self.file_path.clear();
        self.owner_path.clear();
        self.tab_id.clear();
        self.owner_pane = ActivePane::Left;
        self.status.clear();
        self.media_waker = None;
        self.content.clear();
        self.error = None;
        self.unsupported = false;
        self.truncated = false;
        self.empty_selection = false;
        self.markdown_source_view = false;
        self.markdown_first_link_focus_key = None;
        self.image_preview.clear();
        self.pdf_preview.clear();
        #[cfg(target_os = "macos")]
        {
            self.refreshing = false;
            self.watchable = false;
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn file_watch_ready(&self) -> bool {
        self.file_watch_available() && !self.refreshing
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn file_watch_available(&self) -> bool {
        self.open && self.kind.is_some() && self.watchable
    }

    pub(crate) fn poll(
        &mut self,
        current_path: &str,
        current_tab_id: &str,
        current_pane: ActivePane,
        selected_path: Option<&str>,
    ) -> bool {
        if self.open
            && (self.owner_path != current_path
                || self.tab_id != current_tab_id
                || self.owner_pane != current_pane
                || (!self.empty_selection && selected_path != Some(self.file_path.as_str())))
        {
            self.show_empty_selection(
                current_path.to_owned(),
                current_tab_id.to_owned(),
                current_pane,
            );
            return true;
        }

        if self.archive.open {
            let changed = self
                .archive
                .poll(current_path, current_tab_id, selected_path);
            #[cfg(target_os = "macos")]
            if changed {
                self.refreshing = false;
                self.watchable = self.archive.regular_target;
            }
            return changed;
        }

        let mut changed = false;
        while let Ok(completion) = self.receiver.try_recv() {
            if !self.open
                || completion.request_id != self.request_id
                || completion.owner_path != self.owner_path
                || completion.tab_id != self.tab_id
                || completion.file_path != self.file_path
            {
                continue;
            }
            match completion.result {
                PreviewCompletionResult::InvalidTarget => {
                    self.close();
                    changed = true;
                }
                PreviewCompletionResult::TargetValid => {
                    #[cfg(target_os = "macos")]
                    {
                        self.refreshing = false;
                        self.watchable = false;
                    }
                }
                PreviewCompletionResult::Read {
                    result: Ok(payload),
                    regular_target,
                } => {
                    self.pdf_worker_cancel = None;
                    #[cfg(target_os = "macos")]
                    {
                        self.refreshing = false;
                        self.watchable = regular_target;
                    }
                    #[cfg(not(target_os = "macos"))]
                    let _ = regular_target;
                    match payload {
                        PreviewPayload::Text(content) => {
                            self.loading = false;
                            self.markdown_first_link_focus_key =
                                if self.kind == Some(PreviewKind::Markdown) {
                                    markdown::first_safe_link_focus_key(&content.text)
                                } else {
                                    None
                                };
                            self.content = content.text;
                            self.truncated = content.is_truncated;
                            self.status = match self.kind {
                                Some(PreviewKind::Markdown) => {
                                    "Markdown preview; links open only when activated, and images are not loaded.".into()
                                }
                                Some(PreviewKind::Code) => "Read-only code source preview.".into(),
                                Some(PreviewKind::Text) => "Read-only text preview.".into(),
                                Some(PreviewKind::Image)
                                | Some(PreviewKind::Pdf)
                                | Some(PreviewKind::Audio)
                                | Some(PreviewKind::Video)
                                | Some(PreviewKind::Archive)
                                | Some(PreviewKind::UnsupportedArchive)
                                | None => "Read-only text preview.".into(),
                            };
                            self.error = None;
                        }
                        PreviewPayload::Image(bytes) => {
                            self.content.clear();
                            self.markdown_first_link_focus_key = None;
                            self.truncated = false;
                            self.status = "Decoding image preview…".into();
                            self.error = None;
                            if let Err(error) = self.image_preview.load(bytes) {
                                self.loading = false;
                                self.status = "Image preview failed.".into();
                                self.error = Some(error);
                            }
                        }
                        PreviewPayload::Media => {
                            self.loading = false;
                            self.content.clear();
                            self.markdown_first_link_focus_key = None;
                            self.truncated = false;
                            self.error = None;
                            let player_kind = match self.kind {
                                Some(PreviewKind::Audio) => Some(media::MediaKind::Audio),
                                Some(PreviewKind::Video) => Some(media::MediaKind::Video),
                                _ => None,
                            };
                            if let Some(player_kind) = player_kind {
                                match media::LocalMediaPlayer::open_file(
                                    std::path::Path::new(&self.file_path),
                                    player_kind,
                                    self.media_autoplay,
                                    self.media_waker.clone(),
                                ) {
                                    Ok(player) => {
                                        self.media_player = Some(player);
                                        self.status =
                                            format!("Loading {}…", player_kind.description());
                                    }
                                    Err(error) => {
                                        self.status = format!(
                                            "{} playback failed.",
                                            player_kind.description()
                                        );
                                        self.error = Some(error);
                                    }
                                }
                            }
                        }
                        PreviewPayload::Pdf { page, zoom_percent } => {
                            self.loading = false;
                            self.content.clear();
                            self.markdown_first_link_focus_key = None;
                            self.truncated = page.text_truncated;
                            self.pdf_preview.apply(page, zoom_percent);
                            self.status = format!(
                                "Read-only PDF preview · page {} of {} · {}% zoom.",
                                self.pdf_preview.page_index + 1,
                                self.pdf_preview.page_count,
                                self.pdf_preview.zoom_percent
                            );
                            self.error = None;
                        }
                    }
                    changed = true;
                }
                PreviewCompletionResult::Read {
                    result: Err(error),
                    regular_target,
                } => {
                    self.pdf_worker_cancel = None;
                    self.loading = false;
                    #[cfg(target_os = "macos")]
                    {
                        self.refreshing = false;
                        self.watchable = regular_target;
                    }
                    #[cfg(not(target_os = "macos"))]
                    let _ = regular_target;
                    self.unsupported = false;
                    self.content.clear();
                    self.markdown_first_link_focus_key = None;
                    self.truncated = false;
                    self.status = match self.kind {
                        Some(PreviewKind::Image) => "Image preview failed.".into(),
                        Some(PreviewKind::Pdf) => "PDF preview failed.".into(),
                        Some(PreviewKind::Audio) => "Audio preview failed.".into(),
                        Some(PreviewKind::Video) => "Video preview failed.".into(),
                        _ => "Preview failed.".into(),
                    };
                    self.error = Some(error.to_string());
                    changed = true;
                }
            }
        }
        if let Some(player) = &mut self.media_player {
            changed |= player.poll();
            let snapshot = player.snapshot();
            self.loading = matches!(snapshot.state, media::PlaybackState::Loading);
            match &snapshot.state {
                media::PlaybackState::Loading => {
                    self.status = format!("Loading {}…", player.kind().description());
                    self.error = None;
                }
                media::PlaybackState::Ready => {
                    self.status = format!(
                        "{} ready · {}",
                        player.kind().description(),
                        media::format_time(snapshot.duration_seconds.unwrap_or(0.0))
                    );
                    self.error = None;
                }
                media::PlaybackState::Playing => {
                    self.status = format!(
                        "Playing {} · {} / {}",
                        player.kind().description(),
                        media::format_time(snapshot.position_seconds),
                        media::format_time(snapshot.duration_seconds.unwrap_or(0.0))
                    );
                    self.error = None;
                }
                media::PlaybackState::Ended => {
                    self.status = format!(
                        "Finished {} · {}",
                        player.kind().description(),
                        media::format_time(
                            snapshot
                                .duration_seconds
                                .unwrap_or(snapshot.position_seconds)
                        )
                    );
                    self.error = None;
                }
                media::PlaybackState::Failed(error) => {
                    self.status = format!("{} playback failed.", player.kind().description());
                    self.error = Some(error.clone());
                    self.loading = false;
                }
            }
        }
        if self.loading
            && self.kind == Some(PreviewKind::Image)
            && let Some(result) = self.image_preview.poll()
        {
            self.loading = false;
            match result {
                Ok(_) => {
                    self.status = "Read-only image preview.".into();
                    self.error = None;
                }
                Err(error) => {
                    self.status = "Image preview failed.".into();
                    self.error = Some(error);
                }
            }
            changed = true;
        }
        changed
    }
}

impl PreviewState {
    fn cancel_pdf_worker(&mut self) {
        if let Some(cancellation) = self.pdf_worker_cancel.take() {
            cancellation.cancel();
        }
    }

    fn stop_media_player(&mut self) {
        if let Some(mut player) = self.media_player.take() {
            player.stop();
        }
    }
}

impl Drop for PreviewState {
    fn drop(&mut self) {
        self.cancel_pdf_worker();
        self.stop_media_player();
    }
}

async fn preview_target(file_path: String) -> Result<PreviewTarget, CoreError> {
    let metadata = tokio::task::spawn_blocking(move || std::fs::symlink_metadata(file_path))
        .await
        .map_err(|error| CoreError::Message(error.to_string()))?;
    match metadata {
        Ok(metadata) if metadata.file_type().is_symlink() => Ok(PreviewTarget::Other),
        Ok(metadata) if metadata.is_file() => Ok(PreviewTarget::Regular),
        Ok(metadata) => Ok(if is_fifo(&metadata) {
            PreviewTarget::Fifo
        } else {
            PreviewTarget::Other
        }),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(PreviewTarget::Other)
        }
        Err(error) => Err(CoreError::Message(error.to_string())),
    }
}

fn non_regular_preview_error() -> CoreError {
    CoreError::Message("Refusing to read a non-regular file".into())
}

#[cfg(unix)]
fn is_fifo(metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::FileTypeExt;
    metadata.file_type().is_fifo()
}

#[cfg(not(unix))]
fn is_fifo(_: &std::fs::Metadata) -> bool {
    false
}

async fn read_preview_content(
    file_path: String,
    read_limit_bytes: u64,
) -> Result<PreviewContent, CoreError> {
    file_operations::read_file_content(file_path, Some(read_limit_bytes))
        .await
        .and_then(|value| {
            let content = value
                .get("content")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| {
                    CoreError::Message("Preview response did not contain file text".into())
                })?;
            let is_truncated = value
                .get("isTruncated")
                .and_then(serde_json::Value::as_bool)
                .ok_or_else(|| {
                    CoreError::Message("Preview response did not contain truncation status".into())
                })?;
            if content.contains('\0') {
                return Err(CoreError::Message(
                    "File contains binary data and cannot be previewed as text".into(),
                ));
            }
            let (text, clipped) = limit_display_characters(content, read_limit_bytes as usize);
            Ok(PreviewContent {
                text,
                is_truncated: is_truncated || clipped,
            })
        })
}

async fn read_preview_payload(
    file_path: String,
    kind: Option<PreviewKind>,
    read_limits: PreviewReadLimits,
    page_index: usize,
    zoom_percent: u16,
    cancellation: Option<(
        pdf::PdfWorkerCancellation,
        tokio::sync::watch::Receiver<bool>,
    )>,
) -> Result<PreviewPayload, CoreError> {
    let PreviewReadLimits {
        text_bytes,
        image_bytes,
        media_bytes,
    } = read_limits;
    if matches!(kind, Some(PreviewKind::Audio | PreviewKind::Video)) {
        return validate_media_file(file_path, media_bytes)
            .await
            .map(|()| PreviewPayload::Media);
    }
    if kind == Some(PreviewKind::Pdf) {
        let cancellation = cancellation.ok_or_else(|| {
            CoreError::Message("PDF preview cancellation was not initialized".into())
        })?;
        let (cancellation, receiver) = cancellation;
        return pdf::render_file_page(
            file_path,
            image_bytes,
            page_index,
            zoom_percent,
            cancellation,
            receiver,
        )
        .await
        .map(|page| PreviewPayload::Pdf { page, zoom_percent });
    }
    if kind == Some(PreviewKind::Image) {
        return image_preview::read_image_bytes(file_path, image_bytes)
            .await
            .map(PreviewPayload::Image);
    }
    let read_limit_bytes = if kind == Some(PreviewKind::Markdown) {
        PREVIEW_MARKDOWN_READ_LIMIT_BYTES
    } else {
        text_bytes
    };
    read_preview_content(file_path, read_limit_bytes)
        .await
        .map(PreviewPayload::Text)
}

async fn validate_media_file(file_path: String, max_bytes: u64) -> Result<(), CoreError> {
    let metadata = tokio::task::spawn_blocking(move || std::fs::symlink_metadata(file_path))
        .await
        .map_err(|error| CoreError::Message(error.to_string()))?
        .map_err(|error| CoreError::Message(error.to_string()))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(non_regular_preview_error());
    }
    if metadata.len() > max_bytes {
        return Err(CoreError::Message(format!(
            "Media file is larger than the configured {} MiB preview limit",
            max_bytes / (1024 * 1024)
        )));
    }
    Ok(())
}

fn limit_display_characters(content: &str, max_characters: usize) -> (String, bool) {
    let mut chars = content.chars();
    let text = chars.by_ref().take(max_characters).collect::<String>();
    (text, chars.next().is_some())
}
