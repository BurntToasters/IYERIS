//! Read-only archive previews backed by the core's bounded listing operation.
//!
//! Failure inventory written before implementation:
//! - A supported suffix is classified as unsupported, or a recognized unsupported format is sent
//!   to the parser; centralize capability routing and mirror the core extractable suffixes.
//! - A listing completion for a previous selection, tab, folder, refresh, or closed panel replaces
//!   current content; capture request, path, owner, and tab identity and reject stale completions.
//! - Parser, password, I/O, malformed input, or disappearing-file errors look like success; expose
//!   a separate error state and leave the read-only file preview metadata available.
//! - An empty archive looks like a failed listing; represent successful zero-entry results clearly.
//! - Counts and uncompressed size reflect only the first 100 rendered rows; aggregate across every
//!   entry returned by core before limiting the display slice.
//! - A core result cap is mistaken for the archive's true total; label totals as listed-entry
//!   totals and identify the bounded-list ceiling when the returned vector reaches it.
//! - A huge archive creates a huge native UI tree; retain at most 100 display entries and report
//!   the exact remainder from the bounded core response.
//! - Preview accidentally enters create/extract flows or mutates archive/filesystem state; this
//!   module only calls the core listing API and has no create, extract, or cancellation action.
//! - Watch refresh shows stale results or fails to refresh changed contents; every refresh starts a
//!   new generation and uses the same identity checks as initial listing.
//! - A normal text/image preview is broken by archive routing; keep archive state isolated and
//!   ensure unsupported non-archive files retain their existing preview behavior.
//! - Archive names/counts/sizes are confused or misleading in the view; expose structured entry
//!   data, retain duplicate names as distinct indexed rows, and keep folder sizes out of row labels.

use std::sync::mpsc;

use iyeris_core::CoreError;
use iyeris_core::archive::{self, ArchiveEntry};
use rune::Waker;

use super::{PreviewTarget, non_regular_preview_error, preview_target};

pub(crate) const MAX_VISIBLE_ENTRIES: usize = 100;

const LOADING_STATUS: &str = "Loading archive contents…";
const EMPTY_STATUS: &str = "Archive is empty.";
const READY_STATUS: &str = "Archive contents listed.";
const ERROR_STATUS: &str = "Failed to list archive contents.";
const UNSUPPORTED_STATUS: &str =
    "This archive format is recognized, but preview and extract are not supported in IYERIS.";

/// Returns whether a recognized archive suffix can be listed by the core.
pub(crate) fn classify_archive(file_name: &str, extension: &str) -> Option<bool> {
    if crate::shell_archive::ArchiveFormat::is_extractable_archive_path(file_name) {
        return Some(true);
    }
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "zip"
            | "7z"
            | "rar"
            | "tar"
            | "gz"
            | "bz2"
            | "xz"
            | "iso"
            | "cab"
            | "arj"
            | "lzh"
            | "wim"
            | "tgz"
    )
    .then_some(false)
}

struct ArchivePreviewListing {
    entries: Vec<ArchiveEntry>,
    file_count: usize,
    folder_count: usize,
    total_size: u64,
    returned_count: usize,
    listing_limit_reached: bool,
}

struct ArchivePreviewCompletion {
    request_id: u64,
    owner_path: String,
    tab_id: String,
    file_path: String,
    result: Result<ArchivePreviewListing, CoreError>,
    regular_target: bool,
}

pub(crate) struct ArchivePreviewState {
    pub(crate) open: bool,
    pub(crate) loading: bool,
    pub(crate) unsupported: bool,
    pub(crate) entries: Vec<ArchiveEntry>,
    pub(crate) file_count: usize,
    pub(crate) folder_count: usize,
    pub(crate) total_size: u64,
    pub(crate) returned_count: usize,
    pub(crate) listing_limit_reached: bool,
    pub(crate) status: String,
    pub(crate) error: Option<String>,
    pub(crate) regular_target: bool,
    request_id: u64,
    owner_path: String,
    tab_id: String,
    file_path: String,
    initial_marker_pending: bool,
    sender: mpsc::Sender<ArchivePreviewCompletion>,
    receiver: mpsc::Receiver<ArchivePreviewCompletion>,
}

impl ArchivePreviewState {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            open: false,
            loading: false,
            unsupported: false,
            entries: Vec::new(),
            file_count: 0,
            folder_count: 0,
            total_size: 0,
            returned_count: 0,
            listing_limit_reached: false,
            status: String::new(),
            error: None,
            regular_target: false,
            request_id: 0,
            owner_path: String::new(),
            tab_id: String::new(),
            file_path: String::new(),
            initial_marker_pending: false,
            sender,
            receiver,
        }
    }

    pub(crate) fn open(
        &mut self,
        file_path: String,
        owner_path: String,
        tab_id: String,
        supported: bool,
        waker: Option<Waker>,
    ) {
        self.reset_for_request(file_path, owner_path, tab_id);
        if supported {
            self.initial_marker_pending = true;
            self.start_listing(waker);
        } else {
            self.unsupported = true;
            self.status = UNSUPPORTED_STATUS.into();
            // The shell only passes a selected regular file to preview.
            self.regular_target = true;
        }
    }

    pub(crate) fn refresh(
        &mut self,
        file_path: String,
        owner_path: String,
        tab_id: String,
        supported: bool,
        waker: Option<Waker>,
    ) {
        self.reset_for_request(file_path, owner_path, tab_id);
        if supported {
            self.start_listing(waker);
        } else {
            self.unsupported = true;
            self.status = UNSUPPORTED_STATUS.into();
            self.regular_target = true;
        }
    }

    fn reset_for_request(&mut self, file_path: String, owner_path: String, tab_id: String) {
        self.request_id = self.request_id.wrapping_add(1);
        self.open = true;
        self.loading = false;
        self.unsupported = false;
        self.entries.clear();
        self.file_count = 0;
        self.folder_count = 0;
        self.total_size = 0;
        self.returned_count = 0;
        self.listing_limit_reached = false;
        self.status.clear();
        self.error = None;
        self.regular_target = false;
        self.owner_path = owner_path;
        self.tab_id = tab_id;
        self.file_path = file_path;
        self.initial_marker_pending = false;
    }

    fn start_listing(&mut self, waker: Option<Waker>) {
        self.loading = true;
        self.status = LOADING_STATUS.into();
        let request_id = self.request_id;
        let owner_path = self.owner_path.clone();
        let tab_id = self.tab_id.clone();
        let file_path = self.file_path.clone();
        let sender = self.sender.clone();
        tokio::spawn(async move {
            let (result, regular_target) = match preview_target(file_path.clone()).await {
                Ok(PreviewTarget::Regular) => {
                    let result = archive::list_archive_contents(file_path.clone())
                        .await
                        .map(summarize_listing);
                    match preview_target(file_path.clone()).await {
                        Ok(PreviewTarget::Regular) => (result, true),
                        Ok(_) => (Err(non_regular_preview_error()), false),
                        Err(_) => (result, false),
                    }
                }
                Ok(_) => (Err(non_regular_preview_error()), false),
                Err(error) => (Err(error), false),
            };
            if let (Ok(()), Some(waker)) = (
                sender.send(ArchivePreviewCompletion {
                    request_id,
                    owner_path,
                    tab_id,
                    file_path,
                    result,
                    regular_target,
                }),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn close(&mut self) {
        self.request_id = self.request_id.wrapping_add(1);
        self.open = false;
        self.loading = false;
        self.unsupported = false;
        self.entries.clear();
        self.file_count = 0;
        self.folder_count = 0;
        self.total_size = 0;
        self.returned_count = 0;
        self.listing_limit_reached = false;
        self.status.clear();
        self.error = None;
        self.regular_target = false;
        self.owner_path.clear();
        self.tab_id.clear();
        self.file_path.clear();
        self.initial_marker_pending = false;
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

            if self.initial_marker_pending {
                emit_fixture_open_marker(&completion.file_path);
                self.initial_marker_pending = false;
            }

            self.loading = false;
            self.regular_target = completion.regular_target;
            match completion.result {
                Ok(listing) => {
                    self.entries = listing.entries;
                    self.file_count = listing.file_count;
                    self.folder_count = listing.folder_count;
                    self.total_size = listing.total_size;
                    self.returned_count = listing.returned_count;
                    self.listing_limit_reached = listing.listing_limit_reached;
                    self.status = if self.listing_limit_reached {
                        format!(
                            "The core returned its limit of {} entries; the archive may contain more, so counts and total size cover only listed entries.",
                            archive::MAX_LIST_ENTRIES
                        )
                    } else if self.returned_count == 0 {
                        EMPTY_STATUS.into()
                    } else {
                        READY_STATUS.into()
                    };
                    self.error = None;
                    self.unsupported = false;
                }
                Err(error) => {
                    self.entries.clear();
                    self.file_count = 0;
                    self.folder_count = 0;
                    self.total_size = 0;
                    self.returned_count = 0;
                    self.listing_limit_reached = false;
                    self.status = ERROR_STATUS.into();
                    self.error = Some(error.to_string());
                    self.unsupported = false;
                }
            }
            changed = true;
        }
        changed
    }
}

fn summarize_listing(entries: Vec<ArchiveEntry>) -> ArchivePreviewListing {
    let returned_count = entries.len();
    let mut file_count = 0;
    let mut folder_count = 0;
    let mut total_size = 0u64;
    for entry in &entries {
        if entry.is_directory {
            folder_count += 1;
        } else {
            file_count += 1;
        }
        total_size = total_size.saturating_add(entry.size);
    }
    let listing_limit_reached = returned_count >= archive::MAX_LIST_ENTRIES;
    ArchivePreviewListing {
        entries: entries.into_iter().take(MAX_VISIBLE_ENTRIES).collect(),
        file_count,
        folder_count,
        total_size,
        returned_count,
        listing_limit_reached,
    }
}

fn emit_fixture_open_marker(file_path: &str) {
    if std::env::var_os("IYERIS_FIXTURE_ARCHIVE_PREVIEW_MARKER").is_some() {
        println!("rune-mark archive-preview-open {file_path}");
    }
}
