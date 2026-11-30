//! Rune folder picker and v3-compatible recent destinations for explicit Move To / Copy To.
//!
//! # Failure modes
//!
//! - A stale listing replaces the current picker folder: apply results only when generation and
//!   requested path still match.
//! - A file or symlink is selected as a destination: expose only real directory entries and let
//!   the core mutation path revalidate the selected folder at submit time.
//! - Cancel, clear, or Escape starts work: keep picker state changes separate from transfer submit.
//! - A recent target is remembered after failure/cancellation: the shell records it only from a
//!   successful explicit destination action completion.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, mpsc};

use iyeris_core::CoreError;
use iyeris_core::directory::{self, FileItem};
use iyeris_core::seams::NullSink;
use iyeris_core::settings_v4::ActivePane;
use rune::Waker;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TransferMode {
    Move,
    Copy,
}

impl TransferMode {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Move => "Move",
            Self::Copy => "Copy",
        }
    }
}

struct DirectoryCompletion {
    generation: u64,
    path: String,
    result: Result<Vec<FileItem>, CoreError>,
}

pub(crate) struct DestinationPicker {
    pub(crate) open: bool,
    pub(crate) browse_only: bool,
    pub(crate) archive_parent: bool,
    pub(crate) mode: TransferMode,
    pub(crate) source_pane: ActivePane,
    pub(crate) sources: Vec<String>,
    pub(crate) current_path: String,
    pub(crate) destination: Option<String>,
    pub(crate) items: Vec<FileItem>,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
    generation: u64,
    operation_id: Option<String>,
    sender: mpsc::Sender<DirectoryCompletion>,
    receiver: mpsc::Receiver<DirectoryCompletion>,
}

impl DestinationPicker {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            open: false,
            browse_only: false,
            archive_parent: false,
            mode: TransferMode::Copy,
            source_pane: ActivePane::Left,
            sources: Vec::new(),
            current_path: String::new(),
            destination: None,
            items: Vec::new(),
            loading: false,
            error: None,
            generation: 0,
            operation_id: None,
            sender,
            receiver,
        }
    }

    pub(crate) fn open(
        &mut self,
        mode: TransferMode,
        source_pane: ActivePane,
        sources: Vec<String>,
        initial_path: String,
        initial_destination: Option<String>,
        waker: Option<Waker>,
    ) {
        self.invalidate_listing();
        self.open = true;
        self.browse_only = false;
        self.archive_parent = false;
        self.mode = mode;
        self.source_pane = source_pane;
        self.sources = sources;
        self.current_path = initial_path;
        self.destination = initial_destination;
        self.items.clear();
        self.loading = false;
        self.error = None;
        let path = self.current_path.clone();
        self.load_directory(path, waker);
    }

    pub(crate) fn open_for_browse(&mut self, initial_path: String, waker: Option<Waker>) {
        self.invalidate_listing();
        self.open = true;
        self.browse_only = true;
        self.archive_parent = false;
        self.mode = TransferMode::Copy;
        self.source_pane = ActivePane::Left;
        self.sources.clear();
        self.current_path = initial_path.clone();
        self.destination = Some(initial_path.clone());
        self.items.clear();
        self.loading = false;
        self.error = None;
        self.load_directory(initial_path, waker);
    }

    pub(crate) fn open_for_archive_parent(&mut self, initial_path: String, waker: Option<Waker>) {
        self.open_for_browse(initial_path, waker);
        self.archive_parent = true;
    }

    pub(crate) fn navigate(&mut self, path: String, waker: Option<Waker>) {
        if !self.open || path == self.current_path {
            return;
        }
        self.current_path = path.clone();
        self.items.clear();
        self.error = None;
        self.load_directory(path, waker);
    }

    pub(crate) fn navigate_up(&mut self, waker: Option<Waker>) {
        let Some(parent) = Path::new(&self.current_path).parent() else {
            return;
        };
        let parent = parent.to_string_lossy().into_owned();
        self.navigate(parent, waker);
    }

    pub(crate) fn select_current_folder(&mut self) {
        if self.open
            && if self.archive_parent {
                is_real_directory(&self.current_path)
            } else {
                Path::new(&self.current_path).is_dir()
            }
        {
            self.destination = Some(self.current_path.clone());
        }
    }

    pub(crate) fn select_folder(&mut self, path: &str) {
        if !self.open
            || !self
                .items
                .iter()
                .any(|item| item.path == path && item.is_directory && !item.is_symlink)
        {
            return;
        }
        self.destination = Some(path.to_owned());
    }

    pub(crate) fn clear_destination(&mut self) {
        if self.open {
            self.destination = None;
        }
    }

    pub(crate) fn can_confirm(&self) -> bool {
        self.open
            && !self.loading
            && self.error.is_none()
            && self.destination.as_deref().is_some_and(|destination| {
                (if self.archive_parent {
                    is_real_directory(destination)
                } else {
                    Path::new(destination).is_dir()
                }) && (self.browse_only
                    || (!self.sources.is_empty()
                        && !destination_is_invalid_for_sources(&self.sources, destination)))
            })
    }

    pub(crate) fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(completion) = self.receiver.try_recv() {
            if !self.open
                || completion.generation != self.generation
                || completion.path != self.current_path
            {
                continue;
            }
            self.operation_id = None;
            self.loading = false;
            match completion.result {
                Ok(mut items) => {
                    items.retain(|item| item.is_directory && !item.is_symlink);
                    items.sort_by(|left, right| {
                        left.name
                            .to_lowercase()
                            .cmp(&right.name.to_lowercase())
                            .then_with(|| left.name.cmp(&right.name))
                    });
                    self.items = items;
                    self.error = None;
                }
                Err(error) => {
                    self.items.clear();
                    self.error = Some(error.to_string());
                }
            }
            changed = true;
        }
        changed
    }

    pub(crate) fn close(&mut self) {
        self.invalidate_listing();
        self.open = false;
        self.browse_only = false;
        self.archive_parent = false;
        self.sources.clear();
        self.destination = None;
        self.items.clear();
        self.error = None;
        self.loading = false;
    }

    fn load_directory(&mut self, path: String, waker: Option<Waker>) {
        if path.trim().is_empty() || !Path::new(&path).is_absolute() {
            self.loading = false;
            self.error = Some("Choose an absolute folder path".into());
            return;
        }
        self.invalidate_listing();
        self.current_path = path.clone();
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let operation_id = crate::shell_windows::next_operation_id("destination-picker");
        self.operation_id = Some(operation_id.clone());
        self.loading = true;
        self.error = None;
        let sender = self.sender.clone();
        tokio::spawn(async move {
            let result = directory::get_directory_contents(
                path.clone(),
                Some(operation_id),
                Some(true),
                Some(false),
                Arc::new(NullSink),
            )
            .await;
            if let (Ok(()), Some(waker)) = (
                sender.send(DirectoryCompletion {
                    generation,
                    path,
                    result,
                }),
                waker,
            ) {
                waker();
            }
        });
    }

    fn invalidate_listing(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(operation_id) = self.operation_id.take() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(operation_id).await;
            });
        }
        self.loading = false;
    }
}

fn is_real_directory(path: &str) -> bool {
    std::fs::symlink_metadata(path)
        .is_ok_and(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
}

pub(crate) fn destination_is_invalid_for_sources(sources: &[String], destination: &str) -> bool {
    sources.iter().any(|source| {
        Path::new(source)
            .parent()
            .is_some_and(|parent| super::same_directory(&parent.to_string_lossy(), destination))
            || super::same_directory(source, destination)
    })
}

pub(crate) fn normalize_recent_destinations(destinations: &[String]) -> Vec<String> {
    let mut normalized = Vec::new();
    let mut seen = HashSet::new();
    for destination in destinations {
        let destination = destination.trim();
        if destination.is_empty() || !seen.insert(destination.to_lowercase()) {
            continue;
        }
        normalized.push(destination.to_owned());
        if normalized.len() == 8 {
            break;
        }
    }
    normalized
}
