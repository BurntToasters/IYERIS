//! Bounded, read-only previews for regular text, code, Markdown, images, and archives.
//!
//! Failure modes, recorded before implementation:
//! - Stale completion reaches another file/tab/folder; gate results by request and owner/tab identity.
//! - Source reads exceed 64 KiB or binary bytes become text; use the core bound and NUL check.
//! - Markdown fetches images or opens links silently; render native structure and activate only validated links.
//! - Unsupported/protected input appears successful; keep unsupported/loading/error/truncation/success separate.
//! - Image input exceeds 50 MiB, 4096 px per side, or 64 MiB decoder allocation; reject before retaining pixels.
//! - Malformed or mislabeled images appear successful; show decoder failure separately from rendered pixels.
//! - Symlink, FIFO, device, or replacement is followed or blocks; use the core bounded regular-file read.
//! - A late read/decode displays after selection, tab, folder, or close changes; gate before Rune receives bytes.
//! - Watcher refresh reuses stale pixels; key Rune images by bytes and clear old pixels/dimensions before reload.
//! - Aspect fit stretches/crops or mislabels an image; fit the natural ratio and report decoded dimensions.
//! - SVG fetches external references; use Rune's resolver that rejects URL/file references.
//! - SVGZ expands without a bound; reject gzip-starting content before Rune's decoder sees it.
//! - Animation exceeds memory; preflight 4096 px/64 MiB before Rune's 256 MiB frame budget.

use std::sync::mpsc;

use iyeris_core::CoreError;
use iyeris_core::file_operations;
use rune::Waker;

pub(crate) mod archive;
#[path = "shell_preview/image.rs"]
pub(crate) mod image_preview;
pub(crate) mod markdown;

pub(crate) const PREVIEW_READ_LIMIT_BYTES: u64 = 64 * 1024;
pub(crate) const PREVIEW_MARKDOWN_READ_LIMIT_BYTES: u64 = 100 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreviewKind {
    Text,
    Code,
    Markdown,
    Image,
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
    if matches!(extension.as_str(), "md" | "markdown" | "mdown" | "mkd") {
        return Some(PreviewKind::Markdown);
    }
    if matches!(
        extension.as_str(),
        "png" | "apng" | "jpg" | "jpeg" | "jfif" | "gif" | "webp" | "bmp" | "ico" | "svg" | "icns"
    ) {
        return Some(PreviewKind::Image);
    }
    if matches!(
        extension.as_str(),
        "txt" | "text" | "log" | "csv" | "tsv" | "ini" | "cfg" | "conf" | "properties"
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
            | "pyw"
            | "rb"
            | "go"
            | "java"
            | "kt"
            | "kts"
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
            | "graphql"
            | "proto"
    ) {
        return Some(PreviewKind::Code);
    }
    if extension.is_empty()
        && matches!(
            name.to_ascii_lowercase().as_str(),
            "readme" | "license" | "makefile" | "dockerfile" | "justfile" | "procfile"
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
    pub(crate) markdown_source_view: bool,
    pub(crate) markdown_first_link_focus_key: Option<String>,
    pub(crate) image_preview: image_preview::ImagePreview,
    pub(crate) archive: archive::ArchivePreviewState,
    #[cfg(target_os = "macos")]
    refreshing: bool,
    #[cfg(target_os = "macos")]
    watchable: bool,
    request_id: u64,
    owner_path: String,
    tab_id: String,
    sender: mpsc::Sender<PreviewCompletion>,
    receiver: mpsc::Receiver<PreviewCompletion>,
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
            markdown_source_view: false,
            markdown_first_link_focus_key: None,
            image_preview: image_preview::ImagePreview::default(),
            archive: archive::ArchivePreviewState::new(),
            #[cfg(target_os = "macos")]
            refreshing: false,
            #[cfg(target_os = "macos")]
            watchable: false,
            request_id: 0,
            owner_path: String::new(),
            tab_id: String::new(),
            sender,
            receiver,
        }
    }

    pub(crate) fn open(
        &mut self,
        file_path: String,
        owner_path: String,
        tab_id: String,
        kind: Option<PreviewKind>,
        waker: Option<Waker>,
    ) {
        self.archive.close();
        self.request_id = self.request_id.wrapping_add(1);
        self.open = true;
        self.loading = false;
        self.kind = kind;
        self.file_path = file_path.clone();
        self.owner_path = owner_path.clone();
        self.tab_id = tab_id.clone();
        self.status.clear();
        self.content.clear();
        self.error = None;
        self.unsupported = kind.is_none();
        self.truncated = false;
        self.markdown_source_view = false;
        self.markdown_first_link_focus_key = None;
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

    pub(crate) fn refresh(&mut self, kind: PreviewKind, waker: Option<Waker>) {
        if !self.open {
            return;
        }
        self.request_id = self.request_id.wrapping_add(1);
        self.kind = Some(kind);
        self.unsupported = false;

        if matches!(kind, PreviewKind::Archive | PreviewKind::UnsupportedArchive) {
            self.loading = false;
            self.content.clear();
            self.error = None;
            self.truncated = false;
            self.markdown_source_view = false;
            self.markdown_first_link_focus_key = None;
            self.image_preview.clear();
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
        #[cfg(target_os = "macos")]
        {
            self.refreshing = true;
        }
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

    fn start_read(&self, waker: Option<Waker>) {
        let request_id = self.request_id;
        let owner_path = self.owner_path.clone();
        let tab_id = self.tab_id.clone();
        let file_path = self.file_path.clone();
        let kind = self.kind;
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
                    let payload = read_preview_payload(file_path.clone(), kind).await;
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
        self.request_id = self.request_id.wrapping_add(1);
        self.open = false;
        self.loading = false;
        self.kind = None;
        self.file_path.clear();
        self.owner_path.clear();
        self.tab_id.clear();
        self.status.clear();
        self.content.clear();
        self.error = None;
        self.unsupported = false;
        self.truncated = false;
        self.markdown_source_view = false;
        self.markdown_first_link_focus_key = None;
        self.image_preview.clear();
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
        selected_path: Option<&str>,
    ) -> bool {
        if self.open
            && (self.owner_path != current_path
                || self.tab_id != current_tab_id
                || selected_path != Some(self.file_path.as_str()))
        {
            self.close();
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
                    }
                    changed = true;
                }
                PreviewCompletionResult::Read {
                    result: Err(error),
                    regular_target,
                } => {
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
                    self.status = if self.kind == Some(PreviewKind::Image) {
                        "Image preview failed.".into()
                    } else {
                        "Preview failed.".into()
                    };
                    self.error = Some(error.to_string());
                    changed = true;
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
) -> Result<PreviewPayload, CoreError> {
    if kind == Some(PreviewKind::Image) {
        return image_preview::read_image_bytes(file_path)
            .await
            .map(PreviewPayload::Image);
    }
    let read_limit_bytes = if kind == Some(PreviewKind::Markdown) {
        PREVIEW_MARKDOWN_READ_LIMIT_BYTES
    } else {
        PREVIEW_READ_LIMIT_BYTES
    };
    read_preview_content(file_path, read_limit_bytes)
        .await
        .map(PreviewPayload::Text)
}

fn limit_display_characters(content: &str, max_characters: usize) -> (String, bool) {
    let mut chars = content.chars();
    let text = chars.by_ref().take(max_characters).collect::<String>();
    (text, chars.next().is_some())
}
