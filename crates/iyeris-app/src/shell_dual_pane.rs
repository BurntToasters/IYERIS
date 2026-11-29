//! Independent state for the native shell's right file pane.
//!
//! # Failure modes
//!
//! - A saved right path, enablement, or active pane is lost between runs; `Settings` owns the
//!   persisted values while this state owns the live history and selection.
//! - An old directory load replaces a newer path or another tab's listing; the shell guards each
//!   completion by generation, tab ID, and path.
//! - A failed load leaves rows from the previous folder visible as though they belong to the new
//!   folder; a failed request clears rows and exposes the pane-local error.
//! - Right-pane selection leaks into the left pane; this state never aliases the left selection.
//! - History navigation updates the left pane or its startup path; only explicit Open Here changes
//!   the left folder.

use std::sync::mpsc;

use iyeris_core::CoreError;
use iyeris_core::directory::FileItem;
use rune::TextEdit;

pub(crate) struct ListingCompletion {
    pub(crate) generation: u64,
    pub(crate) tab_id: String,
    pub(crate) path: String,
    pub(crate) result: Result<Vec<FileItem>, CoreError>,
}

pub(crate) struct DualPaneState {
    pub(crate) path: String,
    pub(crate) path_edit: TextEdit,
    pub(crate) history: Vec<String>,
    pub(crate) history_index: usize,
    pub(crate) items: Vec<FileItem>,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
    /// The item under the keyboard cursor, which may move while the selection range grows.
    pub(crate) selected_path: Option<String>,
    /// The fixed endpoint that Shift+Arrow extends or contracts the selected range from.
    pub(crate) selection_anchor: Option<String>,
    pub(crate) selected_paths: Vec<String>,
    pub(crate) reveal: Option<usize>,
    pub(crate) list_version: u64,
    pub(crate) generation: u64,
    pub(crate) operation_id: Option<String>,
    pub(crate) tab_id: String,
    pub(crate) sender: mpsc::Sender<ListingCompletion>,
    pub(crate) receiver: mpsc::Receiver<ListingCompletion>,
}

impl DualPaneState {
    pub(crate) fn new(path: String, tab_id: String) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            path: path.clone(),
            path_edit: TextEdit::new(path.clone()),
            history: vec![path],
            history_index: 0,
            items: Vec::new(),
            loading: false,
            error: None,
            selected_path: None,
            selection_anchor: None,
            selected_paths: Vec::new(),
            reveal: None,
            list_version: 0,
            generation: 0,
            operation_id: None,
            tab_id,
            sender,
            receiver,
        }
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selected_path = None;
        self.selection_anchor = None;
        self.selected_paths.clear();
    }

    pub(crate) fn prune_selection(&mut self) {
        self.selected_paths
            .retain(|path| self.items.iter().any(|item| item.path == *path));
        if self
            .selected_path
            .as_ref()
            .is_none_or(|path| !self.selected_paths.contains(path))
        {
            self.selected_path = self.selected_paths.first().cloned();
        }
        if self
            .selection_anchor
            .as_ref()
            .is_none_or(|path| !self.selected_paths.contains(path))
        {
            self.selection_anchor = self.selected_path.clone();
        }
    }

    pub(crate) fn set_path(&mut self, path: String, record_history: bool) {
        if record_history && self.path != path {
            self.history.truncate(self.history_index.saturating_add(1));
            self.history.push(path.clone());
            if self.history.len() > 500 {
                self.history.remove(0);
            }
            self.history_index = self.history.len().saturating_sub(1);
        }
        self.path = path.clone();
        self.path_edit.text = path;
        self.clear_selection();
        self.reveal = None;
        self.items.clear();
        self.error = None;
        self.list_version = self.list_version.wrapping_add(1);
    }
}
