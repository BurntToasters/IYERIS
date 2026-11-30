//! Quick Look modal state kept separate from the ordinary Preview panel.
//!
//! Failure modes this state owns:
//! - Space opens for zero, multiple, directory, symlink, or wrong-pane selection: the shell only
//!   opens the active pane's single regular file and context actions carry their own target.
//! - A late read or image decode reaches a different selection, folder, pane, tab, or closed
//!   modal: invalidate the request before polling its completion and check the captured scope.
//! - Right-pane type-to-select consumes Space before the Quick Look shortcut: let unmodified
//!   Space pass through the pane key router so remapped shortcuts dispatch before Quick Look.
//! - Opening or closing Quick Look changes the sidebar Preview panel: keep an independent
//!   `PreviewState` instance and never route its lifecycle through the panel state.
//! - Open causes an implicit host launch, especially in fixtures: only the explicit Open control
//!   reaches the common file-open action, whose fixture mode records a receipt without launching.
//! - Large image data bypasses the user's configured preview bound: pass the clamped byte limit to
//!   the existing bounded preview reader.
//! - A modal steals focus permanently or returns focus into another pane/tab: retain the origin and
//!   restore only while that exact pane and tab remain active.

use rune::Waker;
use std::ops::{Deref, DerefMut};

use iyeris_core::settings_v4::ActivePane;

use crate::shell_preview::{PreviewKind, PreviewState};

#[derive(Clone, Debug)]
pub(crate) struct QuickLookOrigin {
    pub(crate) pane: ActivePane,
    pub(crate) tab_id: String,
    pub(crate) file_path: String,
}

pub(crate) struct QuickLookContext {
    pub(crate) origin: QuickLookOrigin,
    pub(crate) owner_path: String,
    pub(crate) selection_snapshot: Vec<String>,
}

pub(crate) struct QuickLookFileMetadata {
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) modified: f64,
    pub(crate) kind: Option<PreviewKind>,
}

pub(crate) struct QuickLookState {
    pub(crate) preview: PreviewState,
    pub(crate) image_zoomed: bool,
    pub(crate) file_name: String,
    pub(crate) file_size: u64,
    pub(crate) file_modified: f64,
    origin: Option<QuickLookOrigin>,
    owner_path: String,
    selection_snapshot: Vec<String>,
}

impl QuickLookState {
    pub(crate) fn new() -> Self {
        Self {
            preview: PreviewState::new(),
            image_zoomed: false,
            file_name: String::new(),
            file_size: 0,
            file_modified: 0.0,
            origin: None,
            owner_path: String::new(),
            selection_snapshot: Vec::new(),
        }
    }

    pub(crate) fn open(
        &mut self,
        context: QuickLookContext,
        file: QuickLookFileMetadata,
        max_image_bytes: u64,
        media_autoplay: bool,
        waker: Option<Waker>,
    ) {
        let QuickLookContext {
            origin,
            owner_path,
            mut selection_snapshot,
        } = context;
        selection_snapshot.sort();
        self.owner_path.clone_from(&owner_path);
        self.selection_snapshot = selection_snapshot;
        self.file_name = file.name;
        self.file_size = file.size;
        self.file_modified = file.modified;
        self.image_zoomed = false;
        self.preview.open(
            crate::shell_preview::PreviewRequest {
                file_path: origin.file_path.clone(),
                owner_path,
                tab_id: origin.tab_id.clone(),
                owner_pane: origin.pane,
                kind: file.kind,
                text_read_limit_bytes: crate::shell_preview::QUICKLOOK_TEXT_READ_LIMIT_BYTES,
                max_image_bytes,
                media_autoplay,
            },
            waker,
        );
        self.origin = Some(origin);
    }

    pub(crate) fn origin(&self) -> Option<&QuickLookOrigin> {
        self.origin.as_ref()
    }

    pub(crate) fn toggle_image_zoom(&mut self) {
        if self.preview.open
            && !self.preview.loading
            && self.preview.kind == Some(PreviewKind::Image)
        {
            self.image_zoomed = !self.image_zoomed;
        }
    }

    pub(crate) fn toggle_quicklook_image_zoom(&mut self) {
        self.toggle_image_zoom();
    }

    pub(crate) fn toggle_markdown_source_view(&mut self) {
        self.preview.toggle_markdown_source_view();
    }

    pub(crate) fn close(&mut self) -> Option<QuickLookOrigin> {
        let origin = self.origin.take();
        self.preview.close();
        self.image_zoomed = false;
        self.file_name.clear();
        self.file_size = 0;
        self.file_modified = 0.0;
        self.owner_path.clear();
        self.selection_snapshot.clear();
        origin
    }

    pub(crate) fn poll(
        &mut self,
        current_path: &str,
        current_tab_id: &str,
        current_pane: ActivePane,
        current_selection: &[String],
    ) -> bool {
        if !self.preview.open {
            return false;
        }

        let mut selection = current_selection.to_vec();
        selection.sort();
        if self.owner_path != current_path
            || self.origin.as_ref().is_none_or(|origin| {
                origin.tab_id != current_tab_id
                    || origin.pane != current_pane
                    || selection != self.selection_snapshot
            })
        {
            self.close();
            return true;
        }

        let file_path = self.preview.file_path.clone();
        self.preview.poll(
            current_path,
            current_tab_id,
            current_pane,
            Some(file_path.as_str()),
        )
    }
}

impl Deref for QuickLookState {
    type Target = PreviewState;

    fn deref(&self) -> &Self::Target {
        &self.preview
    }
}

impl DerefMut for QuickLookState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.preview
    }
}
