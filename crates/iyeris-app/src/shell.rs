//! The v4 browser shell owns launch, settings-backed navigation, directory jobs, and native
//! lifecycle hooks; benchmark scenes remain in `model` and `view`.
//!
//! # Failure modes
//!
//! - Headless benchmarks touch host paths or fixtures share data: skip synthetic startup and use
//!   `FixedPathProvider` in shell fixtures.
//! - Late directory jobs replace newer navigation or hide errors: guard generation/path and retain
//!   errors in `listing-error` and the status bar.
//! - Path, history, sidebar, item, view, or hidden-file actions fail or follow invalid entries:
//!   fixtures cover navigation and missing-path removal.
//! - Stale sidebar listings/watchers replace newer contents or hide removals: guard tab/path/generation
//!   and verify external refresh with selection retained.
//! - Pointer/keyboard menus use stale selection: bind actions to the selected target path.
//! - Duplicate scans group unequal files, mutate files, publish stale scope, inherit browser filters,
//!   or accept invalid drafts: use per-window options and validate first.
//! - Multi-selection loses order, grows quadratically/settings, or leaves rename stale: verify bounds,
//!   exact bytes, collisions, and undo.
//! - Column widths exceed bounds, cancelled previews persist, or rows keep stale geometry: clamp v3
//!   bounds, keep previews transient, and redraw mounted rows without changing key versions.
//! - Concurrent windows overwrite another column's width: merge each width against its baseline.
//! - Exit duplicates shutdown or drops history before work drains: deduplicate close/quit and defer
//!   cleanup until blocking work finishes.

mod file_scroll;
mod localization;
pub(crate) mod system_actions;

use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use iyeris_core::CoreError;
use iyeris_core::directory::{self, FileItem};
use iyeris_core::file_operations;
use iyeris_core::recovery::RecoveryRecord;
use iyeris_core::seams::{EventSink, FixedPathProvider, NullSink, PathProvider, StdPathProvider};
use iyeris_core::settings_v4::{
    self, ActivePane, FileConflictBehavior, HomeSettings, ListColumnWidths, SavedSearch, Settings,
    SortBy, SortOrder, Tab, TabState, Theme, UiDensity, ViewMode,
};
use iyeris_core::undo::UndoRedoState;
use iyeris_core::watcher::WatcherState;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use rune::Titlebar;
use rune::{
    App, AppHandle, AppSpec, Drag, Key, KeyEvent, Mods, Phase, PointerPress, TextEdit, Tx, Waker,
};

use crate::shell_actions::{CopyTextStatusContext, FileAction, TextCopyKind};
use crate::shell_archive::{ArchiveJobKind, ArchiveUiState};
use crate::shell_batch_rename::{BatchRenameState, MAX_BATCH_RENAME_ITEMS};
use crate::shell_columns::{self, RightAction};
use crate::shell_command_palette;
use crate::shell_delete::{self, DeleteBackend, DeleteState, FixtureDeleteConfig};
use crate::shell_desktop;
use crate::shell_dual_pane::{self, DualPaneState};
use crate::shell_duplicates::{DuplicateFinderState, DuplicateTrashBackend};
use crate::shell_file_drop::{self, FileDropMode, FileDropRequest, FileDropState, FileDropTarget};
use crate::shell_git_status::{GitStatusSettings, GitStatusState};
use crate::shell_home;
use crate::shell_hover_card::HoverCardState;
pub(crate) use crate::shell_hover_card::{HoverCardImageRequest, HoverCardScope, HoverCardTarget};
use crate::shell_inbound_clipboard;
use crate::shell_indexer;
use crate::shell_inspector_checksum::{InspectorChecksumScope, InspectorChecksumState};
use crate::shell_open_with::{
    self, FixtureOpenWithMode, OpenWithState, OpenWithTarget, SystemOpenWithBackend,
};
use crate::shell_operation_queue::{
    OperationKind, OperationQueueRow, OperationQueueState, TransferRequest,
};
use crate::shell_permissions::{
    PermissionAttribute, PermissionEditorState, PermissionSurface, PermissionTarget,
};
use crate::shell_preview::{self, PreviewState};
use crate::shell_properties::{PropertiesOwner, PropertiesState};
use crate::shell_quicklook::{
    QuickLookContext, QuickLookFileMetadata, QuickLookOrigin, QuickLookState,
};
use crate::shell_recovery::{self, RecoveryCommand, RecoveryResponse};
use crate::shell_search::{self, SearchContext, SearchState};
use crate::shell_settings;
use crate::shell_shortcuts;
use crate::shell_tour;
use crate::shell_transfer::destination::{DestinationPicker, TransferMode};
use crate::shell_transfer::{TransferProgress, TransferProgressGate, TransferProgressSink};
use crate::shell_utility::{self, UtilityDashboardState};
use crate::shell_view;
use crate::shell_watch::{
    PreviewFileEventSink, WatchEvent, WatchEventKind, WatchKey, WindowEventSink,
};
use crate::shell_windows::{self, NativeWindowFixture, ProfileWrites};
use crate::shell_zoom;

const WINDOW_SIZE: (f32, f32) = (1120.0, 760.0);
const MAX_SAVED_SELECTIONS_PER_TAB: usize = 1000;
const MAX_SAVED_SELECTION_ITEM_UTF16: usize = 4096;
const MAX_SAVED_SELECTION_UTF16_PER_TAB: usize = 512 * 1024;
const MAX_SAVED_SELECTION_UTF16_TOTAL: usize = 128 * 1024;
const MAX_CLOSED_TABS: usize = 10;
const MAX_CLOSED_TAB_HISTORY: usize = 50;
const MAX_BOOKMARKS: usize = 500;
pub(crate) const MAX_RECENT_FILES: usize = 200;
const WATCH_REFRESH_SETTLE: Duration = Duration::from_millis(180);
#[cfg(any(target_os = "macos", target_os = "windows"))]
const TITLEBAR_HEIGHT: f32 = 34.0;

pub(crate) fn display_file_name(name: &str, is_directory: bool, show_extensions: bool) -> String {
    if show_extensions || is_directory {
        return name.to_owned();
    }
    match name.rfind('.') {
        Some(index) if index > 0 => name[..index].to_owned(),
        _ => name.to_owned(),
    }
}

pub(crate) fn format_local_short_date(milliseconds: f64) -> String {
    localization::format_short_date(milliseconds)
}

pub(crate) fn format_local_detailed_date(milliseconds: f64) -> String {
    localization::format_default_datetime(milliseconds)
}

pub(crate) fn format_local_properties_date(milliseconds: f64) -> String {
    localization::format_properties_datetime(milliseconds)
}

pub(crate) fn format_local_date_only(milliseconds: f64) -> String {
    localization::format_date_only(milliseconds)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ListColumn {
    Name,
    Kind,
    Size,
    Modified,
}

impl ListColumn {
    fn bounds(self) -> (f32, f32) {
        match self {
            Self::Name => (180.0, 640.0),
            Self::Kind => (120.0, 320.0),
            Self::Size => (80.0, 200.0),
            Self::Modified => (140.0, 320.0),
        }
    }

    fn default_width(self, density: UiDensity) -> f32 {
        if density == UiDensity::Larger {
            match self {
                Self::Name => 260.0,
                Self::Kind => 170.0,
                Self::Size => 110.0,
                Self::Modified => 190.0,
            }
        } else {
            match self {
                Self::Name => 220.0,
                Self::Kind => 140.0,
                Self::Size => 90.0,
                Self::Modified => 160.0,
            }
        }
    }

    fn stored_width(self, widths: &ListColumnWidths) -> Option<f64> {
        match self {
            Self::Name => widths.name,
            Self::Kind => widths.type_width,
            Self::Size => widths.size,
            Self::Modified => widths.modified,
        }
    }

    fn set_stored_width(self, widths: &mut ListColumnWidths, width: f64) {
        match self {
            Self::Name => widths.name = Some(width),
            Self::Kind => widths.type_width = Some(width),
            Self::Size => widths.size = Some(width),
            Self::Modified => widths.modified = Some(width),
        }
    }

    fn sort_by(self) -> SortBy {
        match self {
            Self::Name => SortBy::Name,
            Self::Kind => SortBy::Type,
            Self::Size => SortBy::Size,
            Self::Modified => SortBy::Date,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SidebarLocation {
    pub key: String,
    pub label: String,
    pub path: String,
}

#[derive(Clone)]
pub struct ShellConfig {
    paths: Arc<dyn PathProvider>,
    window_key: String,
    profile_writes: Arc<ProfileWrites>,
    trace_native_windows: bool,
    native_window_fixture: Option<Arc<NativeWindowFixture>>,
    column_root: Option<String>,
    settings: Settings,
    home_settings: HomeSettings,
    startup_path: String,
    home_folder: String,
    locations: Vec<SidebarLocation>,
    lifecycle: Option<Arc<LifecycleHooks>>,
    fixture_copy_sources: Vec<String>,
    transfer_progress_gate: Option<Arc<TransferProgressGate>>,
    fixture_clipboard_only: bool,
    fixture_inbound_clipboard: Result<Option<ClipboardContent>, String>,
    fixture_inbound_clipboard_delay_ms: u64,
    tour_prompt_eligible: Arc<AtomicBool>,
    fixture_copy_delay: bool,
    fixture_git_delay_ms: u64,
    fixture_git_root: Option<PathBuf>,
    fixture_native_action_error: Option<String>,
    tour_fixture: bool,
    fixture_home_drives: bool,
    fixture_home_delay: bool,
    fixture_dual_delay: bool,
    fixture_listing_delay: bool,
    delete_backend: DeleteBackend,
    fixture_delete_root: Option<PathBuf>,
    open_with_backend: Arc<dyn shell_open_with::OpenWithBackend>,
}

struct LifecycleHooks {
    watchers: WatcherState,
    shutdown_started: AtomicBool,
    exit_finished: AtomicBool,
}

impl LifecycleHooks {
    fn new() -> Self {
        Self {
            watchers: WatcherState::default(),
            shutdown_started: AtomicBool::new(false),
            exit_finished: AtomicBool::new(false),
        }
    }

    fn request_shutdown(&self, cancel_active_jobs: impl FnOnce()) {
        if !self.shutdown_started.swap(true, AtomicOrdering::AcqRel) {
            iyeris_core::lifecycle::shutdown_requested(&self.watchers);
            cancel_active_jobs();
        }
    }

    fn finish_after_runtime(&self) {
        if !self.exit_finished.swap(true, AtomicOrdering::AcqRel) {
            iyeris_core::lifecycle::exit();
        }
    }
}

pub(crate) struct LiveRun {
    result: Result<(), String>,
    lifecycle: Option<Arc<LifecycleHooks>>,
}

impl LiveRun {
    /// Called only after the host runtime has drained all blocking work while
    /// the caller still owns the v4 profile instance guard.
    pub(crate) fn finish_after_runtime(self) -> Result<(), String> {
        if let Some(lifecycle) = self.lifecycle {
            lifecycle.finish_after_runtime();
        }
        self.result
    }
}

struct ListingCompletion {
    generation: u64,
    tab_id: String,
    path: String,
    result: Result<Vec<FileItem>, CoreError>,
    /// Entries left out because hidden files are off (the status bar "+N hidden" segment).
    hidden_count: usize,
}

struct ColumnListingCompletion {
    generation: u64,
    tab_id: String,
    path: String,
    operation_id: String,
    result: Result<Vec<FileItem>, CoreError>,
}

struct HomeDashboardCompletion {
    generation: u64,
    tab_id: String,
    result: shell_home::HomeDashboard,
}

struct SidebarDrivesCompletion {
    generation: u64,
    result: Result<Vec<shell_home::HomeDriveItem>, String>,
}

struct SidebarListingCompletion {
    request_id: u64,
    node_key: String,
    path: String,
    result: Result<Vec<FileItem>, CoreError>,
}

struct BreadcrumbListingCompletion {
    request_id: u64,
    path: String,
    result: Result<Vec<FileItem>, CoreError>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BreadcrumbMenuKind {
    Ancestors,
    Children,
}

#[derive(Default)]
pub(crate) struct BreadcrumbMenuState {
    pub(crate) kind: Option<BreadcrumbMenuKind>,
    pub(crate) anchor_path: Option<String>,
    pub(crate) anchor_key: Option<String>,
    pub(crate) items: Vec<FileItem>,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
    request_id: u64,
    operation_id: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct SidebarTreeNode {
    pub(crate) key: String,
    pub(crate) path: String,
    pub(crate) label: String,
    pub(crate) depth: usize,
    pub(crate) is_broken_symlink: bool,
    pub(crate) is_app_bundle: bool,
    pub(crate) expanded: bool,
    pub(crate) loading: bool,
    pub(crate) loaded: bool,
    pub(crate) error: Option<String>,
    pub(crate) children: Vec<String>,
    request_id: u64,
    operation_id: Option<String>,
}

struct ActionCompletion {
    id: u64,
    queue_id: Option<String>,
    clipboard_revision: u64,
    action: FileAction,
    refresh_path: Option<String>,
    refresh_paths: Vec<String>,
    refresh_visible_panes: bool,
    clear_clipboard_on_success: bool,
    remember_destination_on_success: bool,
    focus_after_transfer: Option<String>,
    result: Result<(), CoreError>,
    undo_state: Option<UndoRedoState>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct InboundClipboardScope {
    request_id: u64,
    tab_id: String,
    current_path: String,
    active_pane: ActivePane,
    active_pane_path: String,
    destination: String,
    listing_generation: u64,
    dual_listing_generation: u64,
    action_generation: u64,
    clipboard_revision: u64,
}

struct InboundClipboardCompletion {
    scope: InboundClipboardScope,
    result: Result<Option<ClipboardContent>, String>,
}

struct RecoveryCompletion {
    id: u64,
    response: RecoveryResponse,
}

#[derive(Clone, Debug)]
pub(crate) enum NameAction {
    CreateFolder { parent: String },
    CreateFile { parent: String },
    Rename { path: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DefaultCreateKind {
    File,
    Folder,
}

#[derive(Clone, Debug)]
struct PendingDefaultCreate {
    parent: String,
    pane: ActivePane,
    tab_id: String,
    kind: DefaultCreateKind,
    candidate: u32,
}

impl PendingDefaultCreate {
    fn name(&self) -> String {
        match (self.kind, self.candidate) {
            (DefaultCreateKind::File, 1) => "File.txt".into(),
            (DefaultCreateKind::File, candidate) => format!("File ({candidate}).txt"),
            (DefaultCreateKind::Folder, 1) => "New Folder".into(),
            (DefaultCreateKind::Folder, candidate) => format!("New Folder ({candidate})"),
        }
    }

    fn action(&self) -> FileAction {
        let name = self.name();
        match self.kind {
            DefaultCreateKind::File => FileAction::CreateFile {
                parent: self.parent.clone(),
                name,
            },
            DefaultCreateKind::Folder => FileAction::CreateFolder {
                parent: self.parent.clone(),
                name,
            },
        }
    }

    fn matches_action(&self, action: &FileAction) -> bool {
        match (self.kind, action) {
            (DefaultCreateKind::File, FileAction::CreateFile { parent, name })
            | (DefaultCreateKind::Folder, FileAction::CreateFolder { parent, name }) => {
                parent == &self.parent && name == &self.name()
            }
            _ => false,
        }
    }
}

pub(crate) struct CommandPaletteState {
    pub(crate) open: bool,
    pub(crate) query: TextEdit,
    pub(crate) selected_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClipboardMode {
    Copy,
    Cut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabContextAction {
    Close,
    CloseOthers,
    CloseToRight,
    Duplicate,
}

/// One `settings.status_bar_items` flag, as listed in the status bar context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatusBarItem {
    Items,
    Selected,
    Hidden,
    Search,
    Pane,
    ViewMode,
    GitBranch,
    Clipboard,
}

#[derive(Clone, Debug)]
pub(crate) struct ClipboardContent {
    pub mode: ClipboardMode,
    pub paths: Vec<String>,
}

#[derive(Clone)]
pub(crate) struct ConflictPrompt {
    pub action: FileAction,
    pub item_name: String,
    clear_clipboard_on_success: bool,
    remember_destination_on_success: bool,
    queue_id: Option<String>,
    focus_after_transfer: Option<String>,
    clipboard_revision: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct BrowserTab {
    pub id: String,
    pub path: String,
    pub history: Vec<String>,
    pub history_index: usize,
    pub selected_path: Option<String>,
    pub selected_paths: Vec<String>,
    pub scroll_position: f64,
}

impl BrowserTab {
    fn new(id: String, path: String) -> Self {
        Self {
            id,
            history: vec![path.clone()],
            history_index: 0,
            path,
            selected_path: None,
            selected_paths: Vec::new(),
            scroll_position: 0.0,
        }
    }

    fn from_saved(tab: &Tab) -> Self {
        let mut history = tab.history.clone();
        if history.is_empty() {
            history.push(tab.path.clone());
        }
        let mut history_index = usize::try_from(tab.history_index)
            .unwrap_or(history.len().saturating_sub(1))
            .min(history.len().saturating_sub(1));
        if history[history_index] != tab.path {
            history.truncate(history_index + 1);
            history.push(tab.path.clone());
            history_index = history.len() - 1;
        }
        let mut seen = HashSet::new();
        let selected_paths = tab
            .selected_items
            .iter()
            .filter(|path| seen.insert((*path).clone()))
            .cloned()
            .collect::<Vec<_>>();
        Self {
            id: tab.id.clone(),
            path: tab.path.clone(),
            history,
            history_index,
            selected_path: selected_paths.first().cloned(),
            selected_paths,
            scroll_position: valid_scroll_position(tab.scroll_position),
        }
    }

    fn saved(&self, remaining_selection_units: &mut usize) -> Tab {
        let mut tab_selection_units = MAX_SAVED_SELECTION_UTF16_PER_TAB;
        let mut selected_items = Vec::new();
        for path in &self.selected_paths {
            if selected_items.len() >= MAX_SAVED_SELECTIONS_PER_TAB {
                break;
            }
            let path_units = path.encode_utf16().count();
            if path_units > MAX_SAVED_SELECTION_ITEM_UTF16 {
                continue;
            }
            if path_units > tab_selection_units || path_units > *remaining_selection_units {
                break;
            }
            tab_selection_units -= path_units;
            *remaining_selection_units -= path_units;
            selected_items.push(path.clone());
        }
        Tab {
            id: self.id.clone(),
            path: self.path.clone(),
            history: self.history.clone(),
            history_index: self.history_index as i64,
            selected_items,
            scroll_position: valid_scroll_position(self.scroll_position),
        }
    }

    fn closed_snapshot(&self) -> Self {
        let history_start = self
            .history_index
            .saturating_sub(MAX_CLOSED_TAB_HISTORY / 2)
            .min(self.history.len().saturating_sub(MAX_CLOSED_TAB_HISTORY));
        let history_end = history_start
            .saturating_add(MAX_CLOSED_TAB_HISTORY)
            .min(self.history.len());
        let history = if self.history.is_empty() {
            vec![self.path.clone()]
        } else {
            self.history[history_start..history_end].to_vec()
        };
        let history_index = if self.history.is_empty() {
            0
        } else {
            self.history_index.saturating_sub(history_start)
        };
        let mut remaining_units = MAX_SAVED_SELECTION_UTF16_PER_TAB;
        let mut selected_paths = Vec::new();
        for path in &self.selected_paths {
            if selected_paths.len() >= MAX_SAVED_SELECTIONS_PER_TAB {
                break;
            }
            let units = path.encode_utf16().count();
            if units > MAX_SAVED_SELECTION_ITEM_UTF16 || units > remaining_units {
                continue;
            }
            remaining_units -= units;
            selected_paths.push(path.clone());
        }
        let selected_path = self
            .selected_path
            .as_ref()
            .filter(|path| selected_paths.contains(path))
            .cloned()
            .or_else(|| selected_paths.first().cloned());
        Self {
            id: self.id.clone(),
            path: self.path.clone(),
            history,
            history_index,
            selected_path,
            selected_paths,
            // v3 restores a closed tab at the top, even though this shell retains its metadata.
            scroll_position: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrollListing {
    Directory(u64),
    Home(u64),
    Layout,
}

#[derive(Clone, Debug)]
struct PendingScrollRestore {
    context: u64,
    tab_id: String,
    path: String,
    target: f64,
    listing: ScrollListing,
    ready: bool,
}

fn valid_scroll_position(position: f64) -> f64 {
    if position.is_finite() {
        position.max(0.0)
    } else {
        0.0
    }
}

fn validate_saved_search_scope(path: &str) -> Result<(), String> {
    if !Path::new(path).is_absolute() {
        return Err(format!("Saved search folder path is not absolute: {path}"));
    }
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(format!("Saved search folder is not a directory: {path}")),
        Err(error) => Err(format!(
            "Saved search folder is unavailable at {path}: {error}"
        )),
    }
}

pub struct BrowserState {
    paths: Arc<dyn PathProvider>,
    pub(crate) window_key: String,
    window_config: ShellConfig,
    native_window_fixture: Option<Arc<NativeWindowFixture>>,
    pub(crate) fixture_focused: bool,
    window_focused: bool,
    pub(crate) settings_baseline: Settings,
    pub(crate) home_settings_baseline: HomeSettings,
    pub(crate) native_menu_enabled_at_start: bool,
    pub(crate) desktop_menu_open: Option<crate::shell_desktop::DesktopMenu>,
    pub(crate) profile_writes: Arc<ProfileWrites>,
    column_root: Option<String>,
    pub(crate) settings: Settings,
    pub(crate) home_settings: HomeSettings,
    pub(crate) settings_ui: shell_settings::SettingsUiState,
    pub(crate) zoom: shell_zoom::ZoomState,
    pub(crate) home_dashboard: shell_home::HomeDashboard,
    pub(crate) tour: shell_tour::TourState,
    pub(crate) home_settings_draft: HomeSettings,
    pub(crate) home_customize_open: bool,
    pub(crate) home_customize_discard_open: bool,
    pub(crate) home_customize_error: Option<String>,
    home_folder: String,
    home_locations: Vec<SidebarLocation>,
    pub(crate) fixture_clipboard_only: bool,
    fixture_inbound_clipboard: Result<Option<ClipboardContent>, String>,
    fixture_inbound_clipboard_delay_ms: u64,
    pub(crate) fixture_copy_delay: bool,
    fixture_git_delay_ms: u64,
    fixture_git_root: Option<PathBuf>,
    pub(crate) fixture_native_action_error: Option<String>,
    fixture_home_drives: bool,
    fixture_home_delay: bool,
    fixture_dual_delay: bool,
    fixture_listing_delay: bool,
    pub(crate) delete_backend: DeleteBackend,
    fixture_delete_root: Option<PathBuf>,
    pub(crate) theme_picker_open: bool,
    pub(crate) theme_editor: crate::shell_theme_editor::ThemeEditorState,
    pub(crate) folder_icon_picker: crate::shell_folder_icon_picker::FolderIconPickerState,
    pub(crate) breadcrumb_menu: BreadcrumbMenuState,
    pub(crate) action_overflow_open: bool,
    pub(crate) settings_panel_open: bool,
    pub(crate) shortcuts_editor: shell_shortcuts::editor::EditorState,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) inspector_open: bool,
    pub(crate) sidebar_width_draft: Option<f32>,
    pub(crate) preview_panel_width_draft: Option<f32>,
    pub(crate) inspector_width_draft: Option<f32>,
    pub(crate) command_palette: CommandPaletteState,
    pub(crate) search: SearchState,
    pub(crate) indexer: shell_indexer::IndexerState,
    pub(crate) git_status: GitStatusState,
    pub(crate) archive: ArchiveUiState,
    pub(crate) destination_picker: DestinationPicker,
    pub(crate) duplicates: DuplicateFinderState,
    pub(crate) inspector_checksum: InspectorChecksumState,
    pub(crate) utility_dashboard: UtilityDashboardState,
    pub(crate) permission_editor: PermissionEditorState,
    pub(crate) properties: PropertiesState,
    pub(crate) preview: PreviewState,
    pub(crate) quicklook: QuickLookState,
    pub(crate) hover_card: HoverCardState,
    file_drop: FileDropState,
    pub(crate) address: TextEdit,
    pub current_path: String,
    pub(crate) sidebar_roots: Vec<String>,
    pub(crate) sidebar_tree: HashMap<String, SidebarTreeNode>,
    sidebar_collapsed_sections: HashSet<String>,
    pub(crate) sidebar_drives: Vec<shell_home::HomeDriveItem>,
    pub(crate) sidebar_drives_error: Option<String>,
    sidebar_drives_loaded: bool,
    pub(crate) sidebar_drives_loading: bool,
    sidebar_drives_generation: u64,
    sidebar_drives_sender: mpsc::Sender<SidebarDrivesCompletion>,
    sidebar_drives_receiver: mpsc::Receiver<SidebarDrivesCompletion>,
    sidebar_generation: u64,
    sidebar_sender: mpsc::Sender<SidebarListingCompletion>,
    sidebar_receiver: mpsc::Receiver<SidebarListingCompletion>,
    breadcrumb_generation: u64,
    breadcrumb_sender: mpsc::Sender<BreadcrumbListingCompletion>,
    breadcrumb_receiver: mpsc::Receiver<BreadcrumbListingCompletion>,
    pub items: Vec<FileItem>,
    pub loading: bool,
    pub listing_error: Option<String>,
    pub(crate) dual_pane: DualPaneState,
    pub settings_error: Option<String>,
    pub selected_path: Option<String>,
    pub(crate) selected_paths: Vec<String>,
    pub history: Vec<String>,
    pub history_index: usize,
    pub(crate) tabs: Vec<BrowserTab>,
    closed_tabs: Vec<BrowserTab>,
    pub(crate) tab_context_menu_target: Option<String>,
    pub(crate) tab_context_menu_point: Option<(f32, f32)>,
    pub(crate) status_bar_menu_open: bool,
    /// The OS text scale, read once at startup for `use_system_font_size`.
    pub(crate) system_text_scale: f32,
    /// Hidden entries left out of the current left-pane listing.
    pub(crate) hidden_count: usize,
    pub(crate) active_tab_id: String,
    next_tab_id: u64,
    generation: u64,
    home_generation: u64,
    file_scroll: file_scroll::Observer,
    pending_scroll_restore: Option<PendingScrollRestore>,
    scroll_save_due: Option<f64>,
    operation_id: Option<String>,
    sender: mpsc::Sender<ListingCompletion>,
    receiver: mpsc::Receiver<ListingCompletion>,
    home_sender: mpsc::Sender<HomeDashboardCompletion>,
    home_receiver: mpsc::Receiver<HomeDashboardCompletion>,
    pub(crate) waker: Option<Waker>,
    pub(crate) skip_link_keyboard_focused: bool,
    pub(crate) list_version: u64,
    list_column_preview: Option<(ListColumn, f32)>,
    pub(crate) grid_columns: Cell<usize>,
    pub(crate) column_view: shell_columns::ColumnViewState,
    column_sender: mpsc::Sender<ColumnListingCompletion>,
    column_receiver: mpsc::Receiver<ColumnListingCompletion>,
    column_operations: HashSet<String>,
    pub(crate) name_input: TextEdit,
    pub(crate) name_action: Option<NameAction>,
    pending_default_create: Option<PendingDefaultCreate>,
    pub(crate) batch_rename: Option<BatchRenameState>,
    pub(crate) clipboard: Option<ClipboardContent>,
    inbound_clipboard_sender: mpsc::Sender<InboundClipboardCompletion>,
    inbound_clipboard_receiver: mpsc::Receiver<InboundClipboardCompletion>,
    inbound_clipboard_pending: Option<InboundClipboardScope>,
    inbound_clipboard_request_id: u64,
    clipboard_revision: u64,
    pub(crate) action_status: Option<String>,
    pub(crate) system: system_actions::SystemActions,
    pub(crate) operation_queue: OperationQueueState,
    archive_queue_id: Option<String>,
    archive_queue_operation_id: Option<String>,
    duplicate_trash_queue_id: Option<String>,
    properties_checksum_queue_id: Option<String>,
    properties_checksum_operation_id: Option<String>,
    inspector_checksum_queue_id: Option<String>,
    inspector_checksum_operation_id: Option<String>,
    pub(crate) delete: DeleteState,
    pub(crate) conflict_prompt: Option<ConflictPrompt>,
    pub(crate) context_menu_path: Option<String>,
    pub(crate) context_menu_pane: Option<ActivePane>,
    pub(crate) background_context_menu: Option<(ActivePane, String)>,
    pub(crate) open_with: OpenWithState,
    pub(crate) can_undo: bool,
    pub(crate) can_redo: bool,
    active_action_id: Option<u64>,
    active_queue_id: Option<String>,
    action_generation: u64,
    action_sender: mpsc::Sender<ActionCompletion>,
    action_receiver: mpsc::Receiver<ActionCompletion>,
    transfer_progress_sender: mpsc::Sender<TransferProgress>,
    transfer_progress_receiver: mpsc::Receiver<TransferProgress>,
    active_action_operation_id: Option<String>,
    transfer_progress: Option<TransferProgress>,
    transfer_cancel_requested: bool,
    fixture_copy_sources: Vec<String>,
    transfer_progress_gate: Option<Arc<TransferProgressGate>>,
    pub(crate) recovery_open: bool,
    pub(crate) recovery_records: Vec<RecoveryRecord>,
    pub(crate) recovery_status: String,
    pub(crate) recovery_busy_record: Option<String>,
    recovery_active_id: Option<u64>,
    recovery_generation: u64,
    recovery_sender: mpsc::Sender<RecoveryCompletion>,
    recovery_receiver: mpsc::Receiver<RecoveryCompletion>,
    reveal: Option<usize>,
    tab_scroll_reveal: Option<String>,
    selection_anchor: Option<String>,
    selection_focus_path: Option<String>,
    selection_persist_at: Option<Instant>,
    typeahead: String,
    typeahead_at: Option<Instant>,
    lifecycle: Option<Arc<LifecycleHooks>>,
    watch_sender: mpsc::Sender<WatchEvent>,
    watch_receiver: mpsc::Receiver<WatchEvent>,
    watch_key: Option<WatchKey>,
    watch_generation: u64,
    watch_registered: bool,
    watch_refresh_due: Option<Instant>,
    watch_error: Option<String>,
    right_preview_watch_sender: mpsc::Sender<WatchEvent>,
    right_preview_watch_receiver: mpsc::Receiver<WatchEvent>,
    right_preview_watch_key: Option<WatchKey>,
    right_preview_watch_target: Option<String>,
    right_preview_watch_generation: u64,
    right_preview_watcher_registered: bool,
    right_preview_refresh_due: Option<Instant>,
    #[cfg(target_os = "macos")]
    right_preview_watch_path: Option<String>,
    #[cfg(target_os = "macos")]
    right_preview_watch_needs_rearm: bool,
    #[cfg(target_os = "macos")]
    preview_watch_path: Option<String>,
    #[cfg(target_os = "macos")]
    preview_watch_needs_rearm: bool,
}

impl BrowserState {
    fn scroll_offset_handler(
        &self,
        viewport: file_scroll::Viewport,
    ) -> impl Fn(rune::ScrollPos) + 'static {
        self.file_scroll.on_scroll_offset(
            viewport,
            self.generation,
            self.home_generation,
            self.list_version,
        )
    }

    pub(crate) fn list_scroll_offset_handler(&self) -> impl Fn(rune::ScrollPos) + 'static {
        self.scroll_offset_handler(file_scroll::Viewport::List)
    }

    pub(crate) fn grid_scroll_offset_handler(&self) -> impl Fn(rune::ScrollPos) + 'static {
        self.scroll_offset_handler(file_scroll::Viewport::Grid)
    }

    pub(crate) fn home_scroll_offset_handler(&self) -> impl Fn(rune::ScrollPos) + 'static {
        self.scroll_offset_handler(file_scroll::Viewport::Home)
    }

    fn new(config: ShellConfig) -> Self {
        let window_config = config.clone();
        let window_key = config.window_key.clone();
        let native_window_fixture = config.native_window_fixture.clone();
        let settings_baseline = config.settings.clone();
        let home_settings_baseline = config.home_settings.clone();
        let home_settings_draft = config.home_settings.clone();
        let profile_writes = config.profile_writes.clone();
        let fixture_clipboard_only = config.fixture_clipboard_only;
        let fixture_inbound_clipboard = config.fixture_inbound_clipboard.clone();
        let fixture_inbound_clipboard_delay_ms = config.fixture_inbound_clipboard_delay_ms;
        let tour_prompt_eligible = config
            .tour_prompt_eligible
            .swap(false, AtomicOrdering::AcqRel)
            && config.tour_fixture;
        let fixture_copy_delay = config.fixture_copy_delay;
        let fixture_git_delay_ms = config.fixture_git_delay_ms;
        let fixture_git_root = config.fixture_git_root.clone();
        let fixture_native_action_error = config.fixture_native_action_error.clone();
        let fixture_home_drives = config.fixture_home_drives;
        let fixture_home_delay = config.fixture_home_delay;
        let fixture_dual_delay = config.fixture_dual_delay;
        let fixture_listing_delay = config.fixture_listing_delay;
        let delete_backend = config.delete_backend.clone();
        let fixture_delete_root = config.fixture_delete_root.clone();
        let open_with = OpenWithState::new(config.open_with_backend.clone());
        let home_locations = config.locations.clone();
        let mut settings = config.settings.clone();
        let native_menu_enabled_at_start = settings.native_menu_enabled;
        let default_checksum_algorithm = settings.default_checksum_algorithm;
        let fallback_path = if settings.startup_path.trim().is_empty() {
            config.startup_path
        } else {
            settings.startup_path.clone()
        };
        let tabs_enabled = settings.enable_tabs;
        let (tabs, active_tab_id, next_tab_id) = initial_tabs(&settings, fallback_path.clone());
        let active = tabs
            .iter()
            .find(|tab| tab.id == active_tab_id)
            .expect("initial tab state always includes an active tab");
        let startup_path = if tabs_enabled {
            active.path.clone()
        } else {
            fallback_path
        };
        let history = if tabs_enabled {
            active.history.clone()
        } else {
            vec![startup_path.clone()]
        };
        let history_index = if tabs_enabled {
            active.history_index
        } else {
            0
        };
        let initial_tab_scroll_reveal = tabs_enabled.then(|| active_tab_id.clone());
        let selected_paths = if tabs_enabled {
            active.selected_paths.clone()
        } else {
            Vec::new()
        };
        let selected_path = if tabs_enabled {
            active.selected_path.clone()
        } else {
            None
        };
        let selection_anchor = selected_path.clone();
        let selection_focus_path = selected_path.clone();
        let dual_pane_fallback = if shell_home::is_home_path(&startup_path) {
            config.home_folder.clone()
        } else {
            startup_path.clone()
        };
        let dual_pane_path = settings
            .dual_pane_path
            .clone()
            .unwrap_or(dual_pane_fallback);
        let dual_pane_path = resolve_user_path(&dual_pane_path, &config.home_folder)
            .to_string_lossy()
            .into_owned();
        if settings.dual_pane_enabled && settings.dual_pane_path.is_none() {
            settings.dual_pane_path = Some(dual_pane_path.clone());
        }
        let dual_pane = DualPaneState::new(dual_pane_path, active_tab_id.clone());
        let (sender, receiver) = mpsc::channel();
        let (home_sender, home_receiver) = mpsc::channel();
        let (sidebar_drives_sender, sidebar_drives_receiver) = mpsc::channel();
        let (sidebar_sender, sidebar_receiver) = mpsc::channel();
        let (breadcrumb_sender, breadcrumb_receiver) = mpsc::channel();
        let (action_sender, action_receiver) = mpsc::channel();
        let (inbound_clipboard_sender, inbound_clipboard_receiver) = mpsc::channel();
        let (recovery_sender, recovery_receiver) = mpsc::channel();
        let (transfer_progress_sender, transfer_progress_receiver) = mpsc::channel();
        let (column_sender, column_receiver) = mpsc::channel();
        let (watch_sender, watch_receiver) = mpsc::channel();
        let (right_preview_watch_sender, right_preview_watch_receiver) = mpsc::channel();
        let mut sidebar_roots = Vec::with_capacity(config.locations.len());
        let mut sidebar_tree = HashMap::with_capacity(config.locations.len());
        for location in &config.locations {
            sidebar_roots.push(location.key.clone());
            sidebar_tree.insert(
                location.key.clone(),
                SidebarTreeNode {
                    key: location.key.clone(),
                    path: location.path.clone(),
                    label: location.label.clone(),
                    depth: 0,
                    is_broken_symlink: false,
                    is_app_bundle: false,
                    expanded: false,
                    loading: false,
                    loaded: shell_home::is_home_path(&location.path),
                    error: None,
                    children: Vec::new(),
                    request_id: 0,
                    operation_id: None,
                },
            );
        }
        Self {
            paths: config.paths,
            window_key,
            window_config,
            native_window_fixture,
            fixture_focused: false,
            window_focused: false,
            settings_baseline,
            home_settings_baseline,
            native_menu_enabled_at_start,
            desktop_menu_open: None,
            profile_writes,
            column_root: config.column_root,
            settings,
            home_settings: config.home_settings,
            settings_ui: shell_settings::SettingsUiState::default(),
            zoom: shell_zoom::ZoomState::default(),
            home_dashboard: shell_home::HomeDashboard::default(),
            tour: shell_tour::TourState::new(tour_prompt_eligible),
            home_settings_draft,
            home_customize_open: false,
            home_customize_discard_open: false,
            home_customize_error: None,
            home_folder: config.home_folder,
            home_locations,
            fixture_clipboard_only,
            fixture_inbound_clipboard,
            fixture_inbound_clipboard_delay_ms,
            fixture_copy_delay,
            fixture_git_delay_ms,
            fixture_git_root,
            fixture_native_action_error,
            fixture_home_drives,
            fixture_home_delay,
            fixture_dual_delay,
            fixture_listing_delay,
            delete_backend,
            fixture_delete_root,
            theme_picker_open: false,
            theme_editor: crate::shell_theme_editor::ThemeEditorState::new(),
            folder_icon_picker: crate::shell_folder_icon_picker::FolderIconPickerState::default(),
            breadcrumb_menu: BreadcrumbMenuState::default(),
            action_overflow_open: false,
            settings_panel_open: false,
            shortcuts_editor: shell_shortcuts::editor::EditorState::default(),
            sidebar_collapsed: false,
            inspector_open: false,
            sidebar_width_draft: None,
            preview_panel_width_draft: None,
            inspector_width_draft: None,
            command_palette: CommandPaletteState::new(),
            search: SearchState::new(),
            indexer: shell_indexer::IndexerState::new(),
            git_status: GitStatusState::default(),
            archive: ArchiveUiState::new(),
            destination_picker: DestinationPicker::new(),
            duplicates: DuplicateFinderState::new(),
            inspector_checksum: InspectorChecksumState::new(
                default_checksum_algorithm,
                fixture_clipboard_only,
            ),
            utility_dashboard: UtilityDashboardState::default(),
            permission_editor: PermissionEditorState::default(),
            properties: PropertiesState::new(fixture_clipboard_only),
            preview: PreviewState::new(),
            quicklook: QuickLookState::new(),
            hover_card: HoverCardState::default(),
            file_drop: FileDropState::new(),
            address: TextEdit::new(startup_path.clone()),
            current_path: startup_path,
            sidebar_roots,
            sidebar_tree,
            sidebar_collapsed_sections: HashSet::from(["recents".to_owned(), "drives".to_owned()]),
            sidebar_drives: Vec::new(),
            sidebar_drives_error: None,
            sidebar_drives_loaded: false,
            sidebar_drives_loading: false,
            sidebar_drives_generation: 0,
            sidebar_drives_sender,
            sidebar_drives_receiver,
            sidebar_generation: 0,
            sidebar_sender,
            sidebar_receiver,
            breadcrumb_generation: 0,
            breadcrumb_sender,
            breadcrumb_receiver,
            items: Vec::new(),
            loading: false,
            listing_error: None,
            dual_pane,
            settings_error: None,
            selected_path,
            selected_paths,
            history,
            history_index,
            tabs,
            closed_tabs: Vec::new(),
            tab_context_menu_target: None,
            tab_context_menu_point: None,
            status_bar_menu_open: false,
            system_text_scale: system_text_scale(),
            hidden_count: 0,
            active_tab_id,
            next_tab_id,
            generation: 0,
            home_generation: 0,
            file_scroll: file_scroll::Observer::default(),
            pending_scroll_restore: None,
            scroll_save_due: None,
            operation_id: None,
            sender,
            receiver,
            home_sender,
            home_receiver,
            waker: None,
            skip_link_keyboard_focused: false,
            list_version: 0,
            list_column_preview: None,
            grid_columns: Cell::new(0),
            column_view: shell_columns::ColumnViewState::default(),
            column_sender,
            column_receiver,
            column_operations: HashSet::new(),
            name_input: TextEdit::new(""),
            name_action: None,
            pending_default_create: None,
            batch_rename: None,
            clipboard: None,
            inbound_clipboard_sender,
            inbound_clipboard_receiver,
            inbound_clipboard_pending: None,
            inbound_clipboard_request_id: 0,
            clipboard_revision: 0,
            action_status: None,
            system: Default::default(),
            operation_queue: OperationQueueState::default(),
            archive_queue_id: None,
            archive_queue_operation_id: None,
            duplicate_trash_queue_id: None,
            properties_checksum_queue_id: None,
            properties_checksum_operation_id: None,
            inspector_checksum_queue_id: None,
            inspector_checksum_operation_id: None,
            delete: DeleteState::new(),
            conflict_prompt: None,
            context_menu_path: None,
            context_menu_pane: None,
            background_context_menu: None,
            open_with,
            can_undo: false,
            can_redo: false,
            active_action_id: None,
            active_queue_id: None,
            action_generation: 0,
            action_sender,
            action_receiver,
            transfer_progress_sender,
            transfer_progress_receiver,
            active_action_operation_id: None,
            transfer_progress: None,
            transfer_cancel_requested: false,
            fixture_copy_sources: config.fixture_copy_sources,
            transfer_progress_gate: config.transfer_progress_gate,
            watch_sender,
            watch_receiver,
            watch_key: None,
            watch_generation: 0,
            watch_registered: false,
            watch_refresh_due: None,
            watch_error: None,
            right_preview_watch_sender,
            right_preview_watch_receiver,
            right_preview_watch_key: None,
            right_preview_watch_target: None,
            right_preview_watch_generation: 0,
            right_preview_watcher_registered: false,
            right_preview_refresh_due: None,
            #[cfg(target_os = "macos")]
            right_preview_watch_path: None,
            #[cfg(target_os = "macos")]
            right_preview_watch_needs_rearm: false,
            #[cfg(target_os = "macos")]
            preview_watch_path: None,
            #[cfg(target_os = "macos")]
            preview_watch_needs_rearm: false,
            recovery_open: false,
            recovery_records: Vec::new(),
            recovery_status: "Recovery records have not been loaded".into(),
            recovery_busy_record: None,
            recovery_active_id: None,
            recovery_generation: 0,
            recovery_sender,
            recovery_receiver,
            reveal: None,
            tab_scroll_reveal: initial_tab_scroll_reveal,
            selection_anchor,
            selection_focus_path,
            selection_persist_at: None,
            typeahead: String::new(),
            typeahead_at: None,
            lifecycle: config.lifecycle,
        }
    }

    fn active_file_viewport(&self) -> Option<file_scroll::Viewport> {
        if self.search.open {
            return None;
        }
        if self.is_home() {
            return Some(file_scroll::Viewport::Home);
        }
        match self.view_mode() {
            ViewMode::List => Some(file_scroll::Viewport::List),
            ViewMode::Grid => Some(file_scroll::Viewport::Grid),
            ViewMode::Column => None,
        }
    }

    fn scroll_observation_is_current(&self, observation: file_scroll::Observation) -> bool {
        Some(observation.viewport) == self.active_file_viewport()
            && observation.context == self.file_scroll.context()
            && observation.generation == self.generation
            && observation.home_generation == self.home_generation
            && observation.list_version == self.list_version
    }

    fn active_tab_scroll_position(&self) -> f64 {
        if !self.settings.enable_tabs {
            return 0.0;
        }
        self.tabs
            .iter()
            .find(|tab| tab.id == self.active_tab_id)
            .map_or(0.0, |tab| valid_scroll_position(tab.scroll_position))
    }

    fn set_active_tab_scroll_position(&mut self, position: f64) {
        if !self.settings.enable_tabs {
            return;
        }
        let position = valid_scroll_position(position);
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == self.active_tab_id)
        {
            tab.scroll_position = position;
        }
    }

    fn capture_active_scroll_position(&mut self) {
        if self.pending_scroll_restore.as_ref().is_some_and(|pending| {
            pending.context == self.file_scroll.context() && pending.tab_id == self.active_tab_id
        }) {
            return;
        }
        let Some(observation) = self.file_scroll.latest() else {
            return;
        };
        if !self.scroll_observation_is_current(observation) {
            return;
        }
        self.set_active_tab_scroll_position(f64::from(observation.position.offset[1]));
    }

    fn queue_active_scroll_restore(&mut self) {
        let position = self.active_tab_scroll_position();
        let listing = if self.is_home() {
            ScrollListing::Home(self.home_generation)
        } else if self.loading {
            ScrollListing::Directory(self.generation)
        } else {
            ScrollListing::Layout
        };
        let ready = match listing {
            ScrollListing::Directory(_) => !self.loading && self.listing_error.is_none(),
            ScrollListing::Home(_) => {
                !self.home_dashboard.loading && self.home_dashboard.error.is_none()
            }
            ScrollListing::Layout => !self.loading && self.listing_error.is_none(),
        };
        self.pending_scroll_restore = Some(PendingScrollRestore {
            context: self.file_scroll.context(),
            tab_id: self.active_tab_id.clone(),
            path: self.current_path.clone(),
            target: position,
            listing,
            ready,
        });
        self.scroll_save_due = None;
    }

    fn update_pending_scroll_listing(&mut self, listing: ScrollListing) {
        let context = self.file_scroll.context();
        let active_tab_id = self.active_tab_id.clone();
        let current_path = self.current_path.clone();
        if let Some(pending) = self.pending_scroll_restore.as_mut()
            && pending.context == context
            && pending.tab_id == active_tab_id
            && pending.path == current_path
        {
            pending.listing = listing;
            pending.ready = false;
        }
    }

    fn mark_pending_scroll_listing_ready(&mut self, listing: ScrollListing) {
        let context = self.file_scroll.context();
        let active_tab_id = self.active_tab_id.clone();
        let current_path = self.current_path.clone();
        if let Some(pending) = self.pending_scroll_restore.as_mut()
            && pending.context == context
            && pending.tab_id == active_tab_id
            && pending.path == current_path
            && pending.listing == listing
        {
            pending.ready = true;
        }
    }

    fn apply_pending_scroll_restore(&mut self, tx: &mut Tx) -> bool {
        let Some(pending) = self.pending_scroll_restore.clone() else {
            return false;
        };
        if pending.context != self.file_scroll.context()
            || pending.tab_id != self.active_tab_id
            || pending.path != self.current_path
        {
            self.pending_scroll_restore = None;
            return true;
        }
        if !pending.ready || self.search.open {
            return false;
        }
        if self.reveal.is_some() {
            // An explicit keyboard selection reveal takes precedence over a tab restore.
            self.pending_scroll_restore = None;
            return true;
        }
        let Some(viewport) = self.active_file_viewport() else {
            return false;
        };
        let listing_is_current = match pending.listing {
            ScrollListing::Directory(generation) => {
                generation == self.generation && !self.loading && self.listing_error.is_none()
            }
            ScrollListing::Home(generation) => {
                generation == self.home_generation
                    && !self.home_dashboard.loading
                    && self.home_dashboard.error.is_none()
            }
            ScrollListing::Layout => !self.loading && self.listing_error.is_none(),
        };
        if !listing_is_current {
            return false;
        }
        let Some(observation) = self.file_scroll.latest() else {
            return false;
        };
        if !self.scroll_observation_is_current(observation) {
            return false;
        }
        let position = observation.position;
        let geometry_settled = position.viewport[0] > 0.0
            && position.viewport[1] > 0.0
            && (position.drawn[0] - position.viewport[0]).abs() <= 0.5
            && (position.drawn[1] - position.viewport[1]).abs() <= 0.5;
        if !geometry_settled
            || (viewport == file_scroll::Viewport::Grid && self.grid_columns.get() == 0)
        {
            tx.wake_after(Duration::from_millis(50));
            return false;
        }
        let key = match viewport {
            file_scroll::Viewport::List => "file-list-viewport",
            file_scroll::Viewport::Grid => "file-grid-viewport",
            file_scroll::Viewport::Home => "home-sections",
        };
        let target = valid_scroll_position(pending.target).min(f64::from(f32::MAX)) as f32;
        tx.scroll_to_instant(key, 0.0, target);
        self.pending_scroll_restore = None;
        self.scroll_save_due = None;
        true
    }

    fn poll_file_scroll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        let editing_home_customization = self.home_customize_open && self.is_home();
        if !editing_home_customization
            && let Some(observation) = self.file_scroll.latest()
            && self.scroll_observation_is_current(observation)
        {
            let pending_for_active_tab =
                self.pending_scroll_restore.as_ref().is_some_and(|pending| {
                    pending.context == self.file_scroll.context()
                        && pending.tab_id == self.active_tab_id
                });
            if pending_for_active_tab {
                if observation.hand_scrolled {
                    let position = valid_scroll_position(f64::from(observation.position.offset[1]));
                    if (position - self.active_tab_scroll_position()).abs() > 0.5 {
                        self.set_active_tab_scroll_position(position);
                        self.scroll_save_due = Some(now + 0.5);
                    }
                    self.pending_scroll_restore = None;
                    changed = true;
                }
            } else if observation.hand_scrolled {
                let position = valid_scroll_position(f64::from(observation.position.offset[1]));
                let old_position = self.active_tab_scroll_position();
                if (position - old_position).abs() > 0.5 {
                    self.set_active_tab_scroll_position(position);
                    self.scroll_save_due = Some(now + 0.5);
                }
            }
        }

        if let Some(due) = self.scroll_save_due {
            if now >= due {
                self.scroll_save_due = None;
                if !editing_home_customization {
                    self.persist_settings();
                }
                changed = true;
            } else {
                tx.wake_at(due);
            }
        }
        changed |= self.apply_pending_scroll_restore(tx);
        changed
    }

    fn sync_directory_watcher(&mut self) {
        if self.is_home() {
            self.release_right_preview_watcher();
            if self.watch_key.is_some() || self.watch_registered {
                self.watch_generation = self.watch_generation.wrapping_add(1);
                if self.watch_registered
                    && let Some(lifecycle) = self.lifecycle.as_ref()
                {
                    let _ = iyeris_core::watcher::unwatch_directory(
                        self.window_key.clone(),
                        &lifecycle.watchers,
                    );
                }
                self.watch_key = None;
                self.watch_registered = false;
                self.watch_refresh_due = None;
                self.watch_error = None;
                #[cfg(target_os = "macos")]
                {
                    self.preview_watch_path = None;
                    self.preview_watch_needs_rearm = false;
                }
            }
            return;
        }
        let Some(lifecycle) = self.lifecycle.clone() else {
            return;
        };
        let key = WatchKey {
            path: self.current_path.clone(),
            tab_id: self.active_tab_id.clone(),
        };
        if self.watch_key.as_ref() != Some(&key) {
            self.watch_generation = self.watch_generation.wrapping_add(1);
            self.watch_key = Some(key.clone());
            self.watch_registered = false;
            self.watch_refresh_due = None;
            self.watch_error = None;
            #[cfg(target_os = "macos")]
            {
                self.preview_watch_path = None;
                self.preview_watch_needs_rearm = false;
            }
        }
        if self.watch_registered {
            return;
        }

        let sink: Arc<dyn EventSink> = Arc::new(WindowEventSink::new(
            key.clone(),
            self.watch_generation,
            self.watch_sender.clone(),
            self.waker.clone(),
        ));
        match iyeris_core::watcher::watch_directory(
            key.path,
            self.window_key.clone(),
            &lifecycle.watchers,
            sink,
        ) {
            Ok(()) => {
                self.watch_registered = true;
                self.watch_error = None;
            }
            Err(error) => {
                let _ = iyeris_core::watcher::unwatch_directory(
                    self.window_key.clone(),
                    &lifecycle.watchers,
                );
                self.watch_registered = false;
                self.watch_error = Some(format!("Folder changes are unavailable: {error}"));
                #[cfg(target_os = "macos")]
                {
                    self.preview_watch_path = None;
                    self.preview_watch_needs_rearm = false;
                }
            }
        }
    }

    fn right_preview_watcher_registry_key(&self) -> String {
        format!("{}::right-preview", self.window_key)
    }

    fn right_preview_watch_target(&self) -> Option<(WatchKey, String)> {
        let right_selection = self.pane_selection(ActivePane::Right);
        if !self.preview.open
            || self.preview.empty_selection
            || self.preview.kind.is_none()
            || !self.settings.dual_pane_enabled
            || self.settings.active_pane != ActivePane::Right
            || self.preview.owner_pane() != ActivePane::Right
            || self.preview.owner_path() == self.current_path
            || self.preview.owner_path() != self.dual_pane.path
            || self.preview.file_path.is_empty()
            || right_selection.len() != 1
            || right_selection.first().map(String::as_str) != Some(self.preview.file_path.as_str())
            || Path::new(&self.preview.file_path).parent()
                != Some(Path::new(self.preview.owner_path()))
        {
            return None;
        }
        Some((
            WatchKey {
                path: self.preview.owner_path().to_owned(),
                tab_id: self.active_tab_id.clone(),
            },
            self.preview.file_path.clone(),
        ))
    }

    fn sync_right_preview_watcher(&mut self) -> bool {
        let desired = self.right_preview_watch_target();
        let desired_key = desired.as_ref().map(|(key, _)| key.clone());
        let desired_target = desired.as_ref().map(|(_, path)| path.clone());
        if desired_key != self.right_preview_watch_key
            || desired_target != self.right_preview_watch_target
        {
            self.release_right_preview_watcher();
            let Some((key, target_path)) = desired else {
                return true;
            };
            self.right_preview_watch_generation =
                self.right_preview_watch_generation.wrapping_add(1);
            self.right_preview_watch_key = Some(key.clone());
            self.right_preview_watch_target = Some(target_path.clone());
            let Some(lifecycle) = self.lifecycle.clone() else {
                return true;
            };
            let sink: Arc<dyn EventSink> = Arc::new(PreviewFileEventSink::new(
                key.clone(),
                target_path,
                self.right_preview_watch_generation,
                self.right_preview_watch_sender.clone(),
                self.waker.clone(),
            ));
            match iyeris_core::watcher::watch_directory(
                key.path.clone(),
                self.right_preview_watcher_registry_key(),
                &lifecycle.watchers,
                sink,
            ) {
                Ok(()) => self.right_preview_watcher_registered = true,
                Err(error) => {
                    let _ = iyeris_core::watcher::unwatch_directory(
                        self.right_preview_watcher_registry_key(),
                        &lifecycle.watchers,
                    );
                    eprintln!("[Watcher] right-pane Preview watch unavailable: {error}");
                    return true;
                }
            }
            #[cfg(target_os = "macos")]
            {
                self.right_preview_watch_path = None;
                self.right_preview_watch_needs_rearm = false;
                if self.preview.file_watch_ready() {
                    let target_path = self.preview.file_path.clone();
                    self.attach_right_preview_file_watch(&key, &target_path);
                }
            }
            return true;
        }

        if !self.right_preview_watcher_registered {
            return false;
        }
        #[cfg(target_os = "macos")]
        {
            let Some(key) = self.right_preview_watch_key.clone() else {
                return false;
            };
            let target_path = self.preview.file_path.clone();
            if self.preview.file_watch_ready()
                && (self.right_preview_watch_needs_rearm
                    || self.right_preview_watch_path.as_deref() != Some(target_path.as_str()))
            {
                self.attach_right_preview_file_watch(&key, &target_path);
                self.right_preview_watch_needs_rearm = false;
                return true;
            }
        }
        false
    }

    #[cfg(target_os = "macos")]
    fn attach_right_preview_file_watch(&mut self, key: &WatchKey, target_path: &str) {
        let Some(lifecycle) = self.lifecycle.clone() else {
            return;
        };
        if let Err(error) = iyeris_core::watcher::watch_preview_file(
            key.path.clone(),
            target_path.to_owned(),
            self.right_preview_watcher_registry_key(),
            &lifecycle.watchers,
        ) {
            eprintln!("[Watcher] right-pane Preview file watch unavailable: {error}");
        }
        self.right_preview_watch_path = Some(target_path.to_owned());
    }

    fn release_right_preview_watcher(&mut self) -> bool {
        let had_state = self.right_preview_watch_key.is_some()
            || self.right_preview_watch_target.is_some()
            || self.right_preview_watcher_registered
            || self.right_preview_refresh_due.is_some();
        self.right_preview_watch_generation = self.right_preview_watch_generation.wrapping_add(1);
        self.right_preview_refresh_due = None;
        if let Some(lifecycle) = self.lifecycle.clone() {
            #[cfg(target_os = "macos")]
            if self.right_preview_watcher_registered
                && let Err(error) = iyeris_core::watcher::unwatch_preview_file(
                    self.right_preview_watcher_registry_key(),
                    &lifecycle.watchers,
                )
            {
                eprintln!("[Watcher] right-pane Preview file watch cleanup failed: {error}");
            }
            if self.right_preview_watcher_registered {
                let _ = iyeris_core::watcher::unwatch_directory(
                    self.right_preview_watcher_registry_key(),
                    &lifecycle.watchers,
                );
            }
        }
        self.right_preview_watch_key = None;
        self.right_preview_watch_target = None;
        self.right_preview_watcher_registered = false;
        #[cfg(target_os = "macos")]
        {
            self.right_preview_watch_path = None;
            self.right_preview_watch_needs_rearm = false;
        }
        had_state
    }

    fn poll_right_preview_watcher(&mut self, tx: &mut Tx) -> bool {
        let mut changed = false;
        while let Ok(event) = self.right_preview_watch_receiver.try_recv() {
            let current_target = self.right_preview_watch_target.as_deref();
            let current = self.right_preview_watch_key.as_ref() == Some(&event.key)
                && self.right_preview_watch_generation == event.generation
                && self.active_tab_id == event.key.tab_id
                && self.right_preview_watcher_registered
                && self.preview.open
                && !self.preview.empty_selection
                && self.preview.kind.is_some()
                && self.settings.dual_pane_enabled
                && self.settings.active_pane == ActivePane::Right
                && self.preview.owner_pane() == ActivePane::Right
                && self.preview.owner_path() == event.key.path
                && self.pane_selection(ActivePane::Right).len() == 1
                && self
                    .pane_selection(ActivePane::Right)
                    .first()
                    .map(String::as_str)
                    == Some(self.preview.file_path.as_str())
                && self.preview.file_path == current_target.unwrap_or_default();
            if !current {
                continue;
            }
            match event.kind {
                WatchEventKind::Changed => {
                    if event
                        .paths
                        .iter()
                        .any(|path| Some(path.as_str()) == current_target)
                    {
                        self.right_preview_refresh_due =
                            Some(Instant::now() + WATCH_REFRESH_SETTLE);
                    }
                }
                WatchEventKind::Removed => {
                    self.right_preview_watcher_registered = false;
                    self.right_preview_refresh_due = None;
                    #[cfg(target_os = "macos")]
                    {
                        self.right_preview_watch_path = None;
                        self.right_preview_watch_needs_rearm = false;
                    }
                }
            }
        }

        if let Some(due) = self.right_preview_refresh_due {
            if due <= Instant::now() {
                self.right_preview_refresh_due = None;
                let still_current = self
                    .right_preview_watch_target()
                    .is_some_and(|(key, path)| {
                        self.right_preview_watch_key.as_ref() == Some(&key)
                            && self.right_preview_watch_target.as_deref() == Some(path.as_str())
                            && self.right_preview_watcher_registered
                    });
                if still_current && let Some(kind) = self.preview.kind {
                    self.preview.refresh(kind, self.waker.clone());
                    #[cfg(target_os = "macos")]
                    if self.right_preview_watch_path.as_deref()
                        == Some(self.preview.file_path.as_str())
                    {
                        self.right_preview_watch_needs_rearm = true;
                    }
                    changed = true;
                }
            } else {
                tx.wake_after(Duration::from_millis(50));
            }
        }
        changed
    }

    #[cfg(target_os = "macos")]
    fn sync_preview_file_watcher(&mut self) -> bool {
        let desired_path = self
            .preview
            .open
            .then(|| self.preview.file_path.clone())
            .filter(|_| {
                self.preview.kind.is_some() && self.preview.owner_path() == self.current_path
            });
        // Initial registration waits for off-thread preview validation. Keep an existing watch
        // during refreshes; core pins regular descriptors to close the registration race.
        let desired_path = desired_path.filter(|path| {
            self.preview.file_watch_ready()
                || self.preview_watch_path.as_deref() == Some(path.as_str())
        });

        if !self.watch_registered {
            self.preview_watch_path = None;
            self.preview_watch_needs_rearm = false;
            return false;
        }
        let Some(lifecycle) = self.lifecycle.clone() else {
            return false;
        };

        if desired_path != self.preview_watch_path {
            if let Some(path) = desired_path {
                match iyeris_core::watcher::watch_preview_file(
                    self.preview.owner_path().to_owned(),
                    path.clone(),
                    self.window_key.clone(),
                    &lifecycle.watchers,
                ) {
                    Ok(()) => self.preview_watch_path = Some(path),
                    Err(error) => {
                        eprintln!("[Watcher] preview file watch unavailable: {error}");
                        self.preview_watch_path = Some(path);
                    }
                }
            } else {
                self.unwatch_preview_file(&lifecycle);
            }
            self.preview_watch_needs_rearm = false;
            return true;
        }

        if self.preview_watch_needs_rearm
            && self.preview.file_watch_ready()
            && let Some(path) = desired_path
        {
            if let Err(error) = iyeris_core::watcher::watch_preview_file(
                self.preview.owner_path().to_owned(),
                path,
                self.window_key.clone(),
                &lifecycle.watchers,
            ) {
                eprintln!("[Watcher] preview file watch could not be rearmed: {error}");
            }
            self.preview_watch_needs_rearm = false;
            return true;
        }
        false
    }

    #[cfg(target_os = "macos")]
    fn unwatch_preview_file(&mut self, lifecycle: &LifecycleHooks) {
        self.preview_watch_path = None;
        self.preview_watch_needs_rearm = false;
        if let Err(error) =
            iyeris_core::watcher::unwatch_preview_file(self.window_key.clone(), &lifecycle.watchers)
        {
            eprintln!("[Watcher] preview file watch cleanup failed: {error}");
        }
    }

    fn poll_directory_watcher(&mut self, tx: &mut Tx) -> bool {
        let mut changed = false;
        while let Ok(event) = self.watch_receiver.try_recv() {
            let current = self.watch_key.as_ref() == Some(&event.key)
                && self.watch_generation == event.generation
                && self.active_tab_id == event.key.tab_id
                && self.current_path == event.key.path;
            if !current {
                continue;
            }
            match event.kind {
                WatchEventKind::Changed => {
                    self.watch_refresh_due = Some(Instant::now() + WATCH_REFRESH_SETTLE);
                }
                WatchEventKind::Removed => {
                    self.watch_generation = self.watch_generation.wrapping_add(1);
                    self.watch_registered = false;
                    self.watch_refresh_due = None;
                    self.watch_error = Some("Folder change tracking stopped after removal".into());
                    self.action_status = None;
                    self.listing_error =
                        Some("The current folder was removed while it was open".into());
                    self.loading = false;
                    self.items.clear();
                    self.selected_path = None;
                    self.selected_paths.clear();
                    self.selection_anchor = None;
                    self.selection_focus_path = None;
                    self.store_active_selection();
                    self.generation = self.generation.wrapping_add(1);
                    if let Some(operation_id) = self.operation_id.take() {
                        tokio::spawn(async move {
                            let _ = directory::cancel_directory_contents(operation_id).await;
                        });
                    }
                    self.list_version = self.list_version.wrapping_add(1);
                    changed = true;
                }
            }
        }

        if let Some(due) = self.watch_refresh_due {
            if due <= Instant::now() && self.operation_id.is_none() {
                self.watch_refresh_due = None;
                self.start_watcher_listing();
                changed = true;
            } else {
                tx.wake_after(Duration::from_millis(50));
            }
        }
        changed
    }

    pub(crate) fn toggle_sidebar_folder(&mut self, node_key: String) {
        let Some(node) = self.sidebar_tree.get_mut(&node_key) else {
            return;
        };
        if node.expanded {
            node.expanded = false;
            node.request_id = node.request_id.wrapping_add(1);
            node.loading = false;
            let operation_id = node.operation_id.take();
            if let Some(operation_id) = operation_id {
                tokio::spawn(async move {
                    let _ = directory::cancel_directory_contents(operation_id).await;
                });
            }
            return;
        }

        node.expanded = true;
        if node.loaded || node.loading {
            return;
        }
        self.sidebar_generation = self.sidebar_generation.wrapping_add(1);
        let request_id = self.sidebar_generation;
        let operation_id = shell_windows::next_operation_id("sidebar-folder");
        node.request_id = request_id;
        node.operation_id = Some(operation_id.clone());
        node.loading = true;
        node.error = None;

        let path = node.path.clone();
        let include_hidden = self.settings.show_hidden_files;
        let sender = self.sidebar_sender.clone();
        let wake = self.waker.clone();
        tokio::spawn(async move {
            let result = directory::get_directory_contents(
                path.clone(),
                Some(operation_id),
                Some(include_hidden),
                Some(false),
                Arc::new(NullSink),
            )
            .await;
            if let (Ok(()), Some(wake)) = (
                sender.send(SidebarListingCompletion {
                    request_id,
                    node_key,
                    path,
                    result,
                }),
                wake,
            ) {
                wake();
            }
        });
    }

    pub(crate) fn open_breadcrumb_ancestor_menu(&mut self, tx: &mut Tx) {
        let entries = crate::shell_chrome::collapsed_ancestor_entries(self);
        let Some((_, first_path)) = entries.first() else {
            return;
        };
        let first_name = Path::new(first_path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.cancel_breadcrumb_listing();
        self.breadcrumb_generation = self.breadcrumb_generation.wrapping_add(1);
        self.breadcrumb_menu = BreadcrumbMenuState {
            kind: Some(BreadcrumbMenuKind::Ancestors),
            anchor_path: Some(self.current_path.clone()),
            anchor_key: Some("breadcrumb-collapsed-menu-button".to_owned()),
            items: Vec::new(),
            loading: false,
            error: None,
            request_id: self.breadcrumb_generation,
            operation_id: None,
        };
        tx.focus_when_shown(
            crate::shell_chrome::breadcrumb_ancestor_item_key(0, &first_name),
            true,
        );
    }

    pub(crate) fn skip_to_active_listing(&self, tx: &mut Tx) {
        let (reveal_target, focus_target) = if self.search.open {
            if self.search.results.is_empty() {
                let target = "search-results-panel".to_owned();
                (target.clone(), target)
            } else {
                let target = "search-results".to_owned();
                (target.clone(), target)
            }
        } else if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right
        {
            let target = self
                .dual_pane
                .selected_path
                .as_deref()
                .and_then(|path| self.dual_pane.items.iter().find(|item| item.path == path))
                .or_else(|| self.dual_pane.items.first())
                .map(|item| format!("dual-pane-right-{}", item_key(item)))
                .unwrap_or_else(|| "dual-pane-right-list".to_owned());
            (target.clone(), target)
        } else if self.is_home() {
            let target = "home-dashboard".to_owned();
            (target.clone(), target)
        } else if self.view_mode() == ViewMode::Column {
            let pane_index = self.column_view.active_pane_index();
            let target = self
                .column_view
                .panes
                .get(pane_index)
                .and_then(|pane| {
                    pane.selected_path
                        .as_deref()
                        .and_then(|path| pane.entries.iter().position(|entry| entry.path == path))
                        .or_else(|| (!pane.entries.is_empty()).then_some(0))
                })
                .map(|entry_index| self.column_view.entry_key(pane_index, entry_index))
                .unwrap_or_else(|| "column-view".to_owned());
            (target.clone(), target)
        } else {
            let index = self
                .selected_path
                .as_deref()
                .and_then(|path| self.items.iter().position(|item| item.path == path))
                .or_else(|| (!self.items.is_empty()).then_some(0));
            if let Some(index) = index {
                let focus_target = item_key(&self.items[index]);
                let reveal_target = primary_listing_reveal_key(self, index).unwrap_or_else(|| {
                    match self.view_mode() {
                        ViewMode::Grid => "file-grid-viewport".to_owned(),
                        ViewMode::List => "file-list-viewport".to_owned(),
                        ViewMode::Column => focus_target.clone(),
                    }
                });
                (reveal_target, focus_target)
            } else {
                let target = match self.view_mode() {
                    ViewMode::Grid => "file-grid-viewport".to_owned(),
                    ViewMode::List => "file-list-viewport".to_owned(),
                    ViewMode::Column => unreachable!(),
                };
                (target.clone(), target)
            }
        };
        tx.scroll_into_view(reveal_target);
        tx.focus_when_shown(focus_target, true);
    }

    pub(crate) fn toggle_breadcrumb_child_menu(
        &mut self,
        path: String,
        anchor_key: String,
        tx: &mut Tx,
    ) {
        if self.breadcrumb_menu.kind == Some(BreadcrumbMenuKind::Children)
            && self.breadcrumb_menu.anchor_path.as_deref() == Some(path.as_str())
        {
            self.close_breadcrumb_menu(tx);
            return;
        }
        self.cancel_breadcrumb_listing();
        self.breadcrumb_generation = self.breadcrumb_generation.wrapping_add(1);
        let request_id = self.breadcrumb_generation;
        let operation_id = shell_windows::next_operation_id("breadcrumb");
        let include_hidden = self.settings.show_hidden_files;
        let sender = self.breadcrumb_sender.clone();
        let wake = self.waker.clone();
        self.breadcrumb_menu = BreadcrumbMenuState {
            kind: Some(BreadcrumbMenuKind::Children),
            anchor_path: Some(path.clone()),
            anchor_key: Some(anchor_key),
            items: Vec::new(),
            loading: true,
            error: None,
            request_id,
            operation_id: Some(operation_id.clone()),
        };
        tokio::spawn(async move {
            let result = directory::get_directory_contents(
                path.clone(),
                Some(operation_id),
                Some(include_hidden),
                Some(false),
                Arc::new(NullSink),
            )
            .await;
            if let (Ok(()), Some(wake)) = (
                sender.send(BreadcrumbListingCompletion {
                    request_id,
                    path,
                    result,
                }),
                wake,
            ) {
                wake();
            }
        });
    }

    pub(crate) fn close_breadcrumb_menu(&mut self, tx: &mut Tx) {
        let anchor_key = self.breadcrumb_menu.anchor_key.clone();
        self.cancel_breadcrumb_listing();
        self.breadcrumb_generation = self.breadcrumb_generation.wrapping_add(1);
        self.breadcrumb_menu = BreadcrumbMenuState::default();
        if let Some(anchor_key) = anchor_key {
            tx.return_focus(anchor_key, true);
        }
    }

    fn cancel_breadcrumb_listing(&mut self) {
        if let Some(operation_id) = self.breadcrumb_menu.operation_id.take() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(operation_id).await;
            });
        }
    }

    fn poll_breadcrumb_menu(&mut self, tx: &mut Tx) -> bool {
        let mut changed = false;
        while let Ok(completion) = self.breadcrumb_receiver.try_recv() {
            let current = self.breadcrumb_menu.kind == Some(BreadcrumbMenuKind::Children)
                && self.breadcrumb_menu.request_id == completion.request_id
                && self.breadcrumb_menu.anchor_path.as_deref() == Some(completion.path.as_str())
                && Path::new(&self.current_path).starts_with(Path::new(&completion.path));
            if !current {
                continue;
            }
            self.breadcrumb_menu.loading = false;
            self.breadcrumb_menu.operation_id = None;
            match completion.result {
                Ok(mut items) => {
                    items.retain(|item| item.is_directory && !item.is_broken_symlink);
                    items.sort_by(|left, right| {
                        left.name.to_lowercase().cmp(&right.name.to_lowercase())
                    });
                    self.breadcrumb_menu.items = items;
                    self.breadcrumb_menu.error = None;
                    if let Some(first) = self.breadcrumb_menu.items.first() {
                        tx.focus_when_shown(
                            crate::shell_chrome::breadcrumb_child_item_key(&first.name),
                            true,
                        );
                    }
                }
                Err(error) => {
                    self.breadcrumb_menu.items.clear();
                    self.breadcrumb_menu.error = Some(error.to_string());
                }
            }
            changed = true;
        }

        let stale = match self.breadcrumb_menu.kind {
            Some(BreadcrumbMenuKind::Ancestors) => {
                self.breadcrumb_menu.anchor_path.as_deref() != Some(self.current_path.as_str())
            }
            Some(BreadcrumbMenuKind::Children) => self
                .breadcrumb_menu
                .anchor_path
                .as_deref()
                .is_none_or(|path| !Path::new(&self.current_path).starts_with(Path::new(path))),
            None => false,
        };
        if stale {
            let anchor_key = self.breadcrumb_menu.anchor_key.clone();
            self.cancel_breadcrumb_listing();
            self.breadcrumb_generation = self.breadcrumb_generation.wrapping_add(1);
            self.breadcrumb_menu = BreadcrumbMenuState::default();
            if let Some(anchor_key) = anchor_key {
                tx.return_focus(anchor_key, true);
            }
            changed = true;
        }
        changed
    }

    pub(crate) fn show_context_menu_for_item(&mut self, path: String) {
        self.show_context_menu_for_item_in_pane(path, ActivePane::Left);
    }

    pub(crate) fn show_context_menu_for_item_in_pane(&mut self, path: String, pane: ActivePane) {
        let transfer_only = self.action_busy() && self.can_enqueue_transfer();
        if (self.action_busy() && !transfer_only)
            || self.name_action.is_some()
            || self.conflict_prompt.is_some()
        {
            return;
        }
        if self.pane_items(pane).iter().any(|item| item.path == path)
            && (pane == ActivePane::Left || self.settings.dual_pane_enabled)
        {
            self.dismiss_background_context_menu();
            self.open_with.dismiss();
            self.properties.close();
            match pane {
                ActivePane::Left => {
                    self.set_active_pane(ActivePane::Left);
                    self.select_context_item(path.clone());
                }
                ActivePane::Right => self.select_dual_context_item(path.clone()),
            }
            self.context_menu_path = Some(path);
            self.context_menu_pane = Some(pane);
        }
    }

    pub(crate) fn open_context_item_in_new_tab(&mut self) {
        if !self.settings.enable_tabs {
            return;
        }
        let Some(path) = self.context_menu_path.clone() else {
            return;
        };
        let pane = self.context_menu_pane.unwrap_or(ActivePane::Left);
        let can_open = self
            .pane_items(pane)
            .iter()
            .find(|item| item.path == path)
            .is_some_and(|item| item.is_directory && !item.is_app_bundle);
        if can_open {
            self.dismiss_context_menu();
            self.new_tab_at(path);
        }
    }

    pub(crate) fn open_context_terminal(&mut self) {
        let action = crate::shell_item_actions::open_terminal_action(self);
        self.submit_context_item_action(action);
    }

    pub(crate) fn share_context_item(&mut self) {
        let action = crate::shell_item_actions::share_action(self);
        self.submit_context_item_action(action);
    }

    pub(crate) fn show_context_package_contents(&mut self) {
        let target = crate::shell_item_actions::package_contents_target(self);
        self.dismiss_context_menu();
        match target {
            Ok((path, ActivePane::Left)) => {
                self.set_active_pane(ActivePane::Left);
                self.navigate(path.clone());
                self.action_status = Some(format!("Showing package contents: {path}"));
            }
            Ok((path, ActivePane::Right)) => {
                self.navigate_dual_pane(path.clone(), true);
                self.action_status = Some(format!("Showing package contents: {path}"));
            }
            Err(error) => self.action_status = Some(error),
        }
    }

    pub(crate) fn show_background_context_menu(&mut self, pane: ActivePane) {
        if self.action_busy()
            || self.duplicates.trash_busy
            || self.duplicates.trash_confirmation_open
            || self.duplicates.clipboard_busy
            || self.name_action.is_some()
            || self.conflict_prompt.is_some()
            || (pane == ActivePane::Right && !self.settings.dual_pane_enabled)
        {
            return;
        }
        let path = self.pane_path(pane).to_owned();
        if path.trim().is_empty() || shell_home::is_home_path(&path) {
            return;
        }
        self.dismiss_context_menu();
        self.dismiss_background_context_menu();
        self.open_with.dismiss();
        self.set_active_pane(pane);
        self.background_context_menu = Some((pane, path));
    }

    pub(crate) fn dismiss_background_context_menu(&mut self) {
        self.background_context_menu = None;
    }

    pub(crate) fn open_background_terminal(&mut self) {
        let Some((pane, path)) = self.background_context_menu.take() else {
            return;
        };
        if (pane == ActivePane::Right && !self.settings.dual_pane_enabled)
            || self.pane_path(pane) != path
        {
            self.action_status = Some(
                "The folder changed; open its background menu again before opening Terminal".into(),
            );
            return;
        }
        self.set_active_pane(pane);
        let action = crate::shell_item_actions::terminal_action(self, path);
        self.submit_action(action);
    }

    pub(crate) fn show_context_menu_for_selected(&mut self) -> bool {
        let pane = if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        };
        let Some(path) = self.active_primary_path(pane) else {
            return false;
        };
        self.show_context_menu_for_item_in_pane(path.clone(), pane);
        self.context_menu_path.as_deref() == Some(path.as_str())
    }

    pub(crate) fn dismiss_context_menu(&mut self) {
        self.open_with.dismiss();
        self.context_menu_path = None;
        self.context_menu_pane = None;
    }

    pub(crate) fn current_open_with_target(&self) -> Option<OpenWithTarget> {
        if self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.delete.busy
            || self.delete.prompt.is_some()
        {
            return None;
        }
        let file_path = self.context_menu_path.as_deref()?;
        let pane = self.context_menu_pane.unwrap_or({
            if self.settings.dual_pane_enabled {
                self.settings.active_pane
            } else {
                ActivePane::Left
            }
        });
        let item = self
            .pane_items(pane)
            .iter()
            .find(|item| item.path == file_path)?;
        if item.is_directory {
            return None;
        }
        Some(OpenWithTarget {
            file_path: file_path.to_owned(),
            pane,
            tab_id: self.active_tab_id.clone(),
            pane_path: self.pane_path(pane).to_owned(),
        })
    }

    pub(crate) fn toggle_open_with(&mut self) {
        let Some(target) = self.current_open_with_target() else {
            return;
        };
        self.open_with.toggle(target, self.waker.clone());
    }

    pub(crate) fn launch_context_open_with_app(&mut self, index: usize) {
        let Some((target, app_id)) = self.open_with.selected_app(index) else {
            return;
        };
        self.dismiss_context_menu();
        self.open_with.launch(target, app_id, self.waker.clone());
    }

    pub(crate) fn open_destination_picker(&mut self, mode: TransferMode) {
        if !self.can_enqueue_transfer()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.destination_picker.open
        {
            return;
        }
        let pane = self.context_menu_pane.unwrap_or({
            if self.settings.dual_pane_enabled {
                self.settings.active_pane
            } else {
                ActivePane::Left
            }
        });
        let fallback_path = self.context_menu_path.clone();
        let sources = self.destination_transfer_sources(pane, fallback_path.as_deref());
        if sources.is_empty() {
            self.action_status = Some("Select at least one item to move or copy".into());
            self.dismiss_context_menu();
            return;
        }

        let recent = crate::shell_transfer::destination::normalize_recent_destinations(
            &self.settings.recent_transfer_destinations,
        );
        let initial_path = recent
            .iter()
            .find(|path| Path::new(path).is_dir())
            .cloned()
            .or_else(|| {
                self.settings
                    .dual_pane_enabled
                    .then(|| self.other_pane_path().to_owned())
                    .filter(|path| Path::new(path).is_dir())
            })
            .or_else(|| {
                let path = self.pane_path(pane).to_owned();
                Path::new(&path).is_dir().then_some(path)
            })
            .or_else(|| {
                sources
                    .first()
                    .and_then(|path| Path::new(path).parent())
                    .map(|path| path.to_string_lossy().into_owned())
            });
        let Some(initial_path) = initial_path else {
            self.action_status = Some("Could not find a folder to browse for a destination".into());
            self.dismiss_context_menu();
            return;
        };

        self.dismiss_context_menu();
        self.destination_picker.open(
            mode,
            pane,
            sources,
            initial_path.clone(),
            Some(initial_path),
            self.waker.clone(),
        );
    }

    pub(crate) fn transfer_context_selection_to(
        &mut self,
        mode: TransferMode,
        destination: String,
    ) {
        if !self.can_enqueue_transfer() || self.name_action.is_some() || self.batch_rename.is_some()
        {
            return;
        }
        let pane = self.context_menu_pane.unwrap_or({
            if self.settings.dual_pane_enabled {
                self.settings.active_pane
            } else {
                ActivePane::Left
            }
        });
        let fallback_path = self.context_menu_path.clone();
        let sources = self.destination_transfer_sources(pane, fallback_path.as_deref());
        self.dismiss_context_menu();
        self.submit_destination_transfer(mode, sources, destination);
    }

    pub(crate) fn select_destination_folder(&mut self, path: String) {
        self.destination_picker.select_folder(&path);
    }

    pub(crate) fn navigate_destination_folder(&mut self, path: String) {
        self.destination_picker.navigate(path, self.waker.clone());
    }

    pub(crate) fn navigate_destination_parent(&mut self) {
        self.destination_picker.navigate_up(self.waker.clone());
    }

    pub(crate) fn select_current_destination_folder(&mut self) {
        self.destination_picker.select_current_folder();
    }

    pub(crate) fn clear_destination_folder(&mut self) {
        self.destination_picker.clear_destination();
    }

    pub(crate) fn cancel_destination_picker(&mut self, tx: &mut Tx) {
        let browse_only = self.destination_picker.browse_only;
        let archive_parent = self.destination_picker.archive_parent;
        let pane = self.destination_picker.source_pane;
        let source = self.destination_picker.sources.first().cloned();
        self.destination_picker.close();
        if archive_parent {
            tx.focus("archive-extract-parent", true);
            return;
        }
        if browse_only {
            tx.focus("sidebar-quick-access-browse", true);
            return;
        }
        if let Some(source) = source
            && let Some(item) = self
                .pane_items(pane)
                .iter()
                .find(|item| item.path == source)
        {
            let focus = match pane {
                ActivePane::Left => item_key(item),
                ActivePane::Right => format!("dual-pane-right-{}", item_key(item)),
            };
            tx.focus(&focus, true);
        }
    }

    pub(crate) fn confirm_destination_picker(&mut self, tx: &mut Tx) {
        if !self.destination_picker.can_confirm() {
            return;
        }
        if self.destination_picker.archive_parent {
            let Some(path) = self.destination_picker.destination.clone() else {
                return;
            };
            self.destination_picker.close();
            self.archive.set_destination_parent(path);
            tx.focus("archive-extract-parent", true);
            return;
        }
        if self.destination_picker.browse_only {
            let Some(path) = self.destination_picker.destination.clone() else {
                return;
            };
            self.destination_picker.close();
            if Path::new(&path).is_dir() {
                self.navigate(path);
            } else {
                self.action_status = Some("The selected folder is no longer available".into());
            }
            return;
        }
        let mode = self.destination_picker.mode;
        let sources = self.destination_picker.sources.clone();
        let Some(destination) = self.destination_picker.destination.clone() else {
            return;
        };
        self.destination_picker.close();
        self.submit_destination_transfer(mode, sources, destination);
    }

    pub(crate) fn destination_transfer_sources(
        &self,
        pane: ActivePane,
        fallback_path: Option<&str>,
    ) -> Vec<String> {
        let items = self.pane_items(pane);
        let available = items
            .iter()
            .map(|item| item.path.as_str())
            .collect::<HashSet<_>>();
        let selected = self
            .pane_selection(pane)
            .iter()
            .map(String::as_str)
            .collect::<HashSet<_>>();
        let mut sources = items
            .iter()
            .filter(|item| selected.contains(item.path.as_str()))
            .map(|item| item.path.clone())
            .collect::<Vec<_>>();
        if sources.is_empty()
            && let Some(path) = fallback_path.filter(|path| available.contains(path))
        {
            sources.push(path.to_owned());
        }
        sources
    }

    fn submit_destination_transfer(
        &mut self,
        mode: TransferMode,
        sources: Vec<String>,
        destination: String,
    ) {
        if sources.is_empty() {
            self.action_status = Some("Select at least one item to move or copy".into());
            return;
        }
        if crate::shell_transfer::destination::destination_is_invalid_for_sources(
            &sources,
            &destination,
        ) {
            self.action_status = Some("Items are already in this folder".into());
            return;
        }
        let resolutions = HashMap::new();
        let action = match mode {
            TransferMode::Move => FileAction::Move {
                sources,
                destination,
                conflict_behavior: self.settings.file_conflict_behavior,
                resolutions,
                operation_id: String::new(),
            },
            TransferMode::Copy => FileAction::Copy {
                sources,
                destination,
                conflict_behavior: self.settings.file_conflict_behavior,
                resolutions,
                operation_id: String::new(),
            },
        };
        self.submit_destination_action(action);
    }

    fn submit_destination_action(&mut self, action: FileAction) {
        self.submit_action_with_options(action, false, true);
    }

    fn remember_recent_destination(&mut self, destination: String) {
        let mut destinations = vec![destination];
        destinations.extend(self.settings.recent_transfer_destinations.iter().cloned());
        let destinations =
            crate::shell_transfer::destination::normalize_recent_destinations(&destinations);
        if destinations != self.settings.recent_transfer_destinations {
            self.settings.recent_transfer_destinations = destinations;
            self.persist_settings();
        }
    }

    pub(crate) fn duplicate_context_item(&mut self) {
        let action = crate::shell_item_actions::duplicate_action(self);
        self.submit_context_item_action(action);
    }

    pub(crate) fn copy_context_item_path(&mut self) {
        let action = crate::shell_item_actions::copy_path_action(self);
        self.submit_context_item_action(action);
    }

    pub(crate) fn copy_inspector_path(&mut self) {
        self.submit_inspector_copy(TextCopyKind::Path);
    }

    pub(crate) fn copy_inspector_name(&mut self) {
        self.submit_inspector_copy(TextCopyKind::FileName);
    }

    pub(crate) fn copy_inspector_file_uri(&mut self) {
        self.submit_inspector_copy(TextCopyKind::FileUri);
    }

    fn submit_inspector_copy(&mut self, kind: TextCopyKind) {
        let action = crate::shell_item_actions::copy_inspector_value_action(self, kind);
        self.submit_text_copy_action(action);
    }

    pub(crate) fn copy_property_full_path(&mut self) {
        let (tab_id, owner_path, item_path) = match self.properties.displayed_item_context() {
            Ok(context) => context,
            Err(error) => {
                self.action_status = Some(error);
                return;
            }
        };
        let status_context = CopyTextStatusContext::Properties {
            tab_id,
            owner_path,
            item_path: item_path.clone(),
        };
        let action = crate::shell_item_actions::copy_properties_full_path_action(
            self,
            item_path,
            status_context,
        );
        self.submit_action(action);
    }

    fn submit_text_copy_action(&mut self, action: Result<FileAction, String>) {
        match action {
            Ok(action) => self.submit_action(action),
            Err(error) => self.action_status = Some(error),
        }
    }

    pub(crate) fn create_context_item_symlink(&mut self) {
        let action = crate::shell_item_actions::create_symbolic_link_action(self);
        self.submit_context_item_action(action);
    }

    fn submit_context_item_action(&mut self, action: Result<FileAction, String>) {
        self.dismiss_context_menu();
        match action {
            Ok(action) => self.submit_action(action),
            Err(error) => self.action_status = Some(error),
        }
    }

    fn active_primary_path(&self, pane: ActivePane) -> Option<String> {
        match pane {
            ActivePane::Left => self.selected_path.clone(),
            ActivePane::Right => self.dual_pane.selected_path.clone(),
        }
    }

    fn select_dual_context_item(&mut self, path: String) {
        self.clear_hover_card();
        self.set_active_pane(ActivePane::Right);
        if !self.dual_pane.selected_paths.contains(&path) {
            self.dual_pane.selected_paths.clear();
            self.dual_pane.selected_paths.push(path.clone());
        }
        self.dual_pane.selected_path = Some(path.clone());
        self.dual_pane.selection_anchor = Some(path);
        self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
    }

    pub(crate) fn begin_delete(&mut self, permanent: bool) {
        shell_delete::begin(self, permanent);
    }

    pub(crate) fn confirm_delete(&mut self) {
        shell_delete::confirm(self);
    }

    pub(crate) fn cancel_delete(&mut self) {
        shell_delete::cancel(self);
    }

    pub(crate) fn retry_failed_delete(&mut self) {
        shell_delete::retry_failed(self);
    }

    pub(crate) fn new_tab(&mut self) {
        if !self.settings.enable_tabs {
            return;
        }
        if self.tabs.len() >= 100 {
            self.action_status = Some("The tab limit is 100".into());
            return;
        }
        self.new_tab_at(self.current_path.clone());
    }

    fn new_tab_at(&mut self, path: String) {
        if !self.settings.enable_tabs || self.tabs.len() >= 100 {
            return;
        }
        self.store_active_tab();
        let id = self.allocate_tab_id();
        self.tabs.push(BrowserTab::new(id.clone(), path));
        self.activate_tab(&id);
        self.action_status = Some("Opened a new tab".into());
    }

    pub(crate) fn select_tab(&mut self, id: &str) {
        if !self.settings.enable_tabs {
            return;
        }
        self.activate_tab(id);
    }

    pub(crate) fn close_tab(&mut self, id: &str) {
        if !self.settings.enable_tabs || self.tabs.len() <= 1 {
            self.action_status = Some("Keep at least one tab open".into());
            return;
        }
        self.store_active_tab();
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if let Some(closed_tab) = self.tabs.get(index).map(BrowserTab::closed_snapshot) {
            self.remember_closed_tab(&closed_tab);
        }
        let was_active = self.active_tab_id == id;
        self.tabs.remove(index);
        if was_active {
            let next_index = index.saturating_sub(1).min(self.tabs.len() - 1);
            let next_id = self.tabs[next_index].id.clone();
            self.activate_tab(&next_id);
        } else {
            self.persist_settings();
        }
    }

    fn activate_tab(&mut self, id: &str) {
        if !self.settings.enable_tabs || self.active_tab_id == id {
            return;
        }
        self.clear_tab_switch_surfaces();
        self.store_active_tab();
        self.file_scroll.invalidate();
        self.pending_scroll_restore = None;
        self.scroll_save_due = None;
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id).cloned() else {
            return;
        };
        self.active_tab_id = tab.id;
        self.tab_scroll_reveal = Some(self.active_tab_id.clone());
        self.current_path = tab.path;
        self.address.text = self.current_path.clone();
        self.history = tab.history;
        self.history_index = tab.history_index;
        self.selected_path = tab.selected_path;
        self.selected_paths = tab.selected_paths;
        self.selection_anchor = self.selected_path.clone();
        self.selection_focus_path = self.selected_path.clone();
        self.selection_persist_at = None;
        self.items.clear();
        self.loading = false;
        self.listing_error = None;
        self.action_status = None;
        self.context_menu_path = None;
        self.context_menu_pane = None;
        self.background_context_menu = None;
        self.tab_context_menu_target = None;
        self.tab_context_menu_point = None;
        self.reveal = None;
        self.sync_directory_watcher();
        if self.view_mode() == ViewMode::Column {
            self.rebuild_column_view(false);
        } else {
            self.cancel_column_listings();
        }
        self.start_listing();
        self.queue_active_scroll_restore();
        if self.settings.dual_pane_enabled {
            self.start_dual_listing();
        }
        self.persist_settings();
    }

    fn clear_tab_switch_surfaces(&mut self) {
        self.clear_hover_card();
        self.hover_card.clear_pointer_suppression();
        self.command_palette.close();
        self.close_search();
        self.archive.close();
        self.close_duplicate_finder();
        self.close_preview_panel();
        self.quicklook.close();
        self.close_properties();
        self.batch_rename = None;
    }

    fn store_active_tab(&mut self) {
        if !self.settings.enable_tabs {
            return;
        }
        self.capture_active_scroll_position();
        let scroll_position = self.active_tab_scroll_position();
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == self.active_tab_id)
        {
            tab.path = self.current_path.clone();
            tab.history = self.history.clone();
            tab.history_index = self.history_index;
            tab.selected_path = self.selected_path.clone();
            tab.selected_paths = self.selected_paths.clone();
            tab.scroll_position = scroll_position;
        }
    }

    fn allocate_tab_id(&mut self) -> String {
        let mut occupied = self
            .tabs
            .iter()
            .map(|tab| tab.id.clone())
            .collect::<HashSet<_>>();
        occupied.extend(self.closed_tabs.iter().map(|tab| tab.id.clone()));
        allocate_unique_tab_id(&mut occupied, &mut self.next_tab_id)
    }

    fn remember_closed_tab(&mut self, tab: &BrowserTab) {
        self.closed_tabs.push(tab.closed_snapshot());
        if self.closed_tabs.len() > MAX_CLOSED_TABS {
            self.closed_tabs.remove(0);
        }
    }

    pub(crate) fn close_other_tabs(&mut self, id: &str) {
        if !self.settings.enable_tabs
            || self.tabs.len() <= 1
            || !self.tabs.iter().any(|tab| tab.id == id)
        {
            return;
        }
        self.store_active_tab();
        let closed = self
            .tabs
            .iter()
            .filter(|tab| tab.id != id)
            .map(BrowserTab::closed_snapshot)
            .collect::<Vec<_>>();
        for tab in &closed {
            self.remember_closed_tab(tab);
        }
        self.tabs.retain(|tab| tab.id == id);
        if self.active_tab_id != id {
            self.activate_tab(id);
        } else {
            self.persist_settings();
        }
        self.action_status = Some("Closed other tabs".into());
    }

    pub(crate) fn close_tabs_to_right(&mut self, id: &str) {
        if !self.settings.enable_tabs {
            return;
        }
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if index + 1 >= self.tabs.len() {
            return;
        }
        self.store_active_tab();
        let closed = self.tabs[index + 1..]
            .iter()
            .map(BrowserTab::closed_snapshot)
            .collect::<Vec<_>>();
        for tab in &closed {
            self.remember_closed_tab(tab);
        }
        self.tabs.truncate(index + 1);
        if !self.tabs.iter().any(|tab| tab.id == self.active_tab_id) {
            self.activate_tab(id);
        } else {
            self.persist_settings();
        }
        self.action_status = Some("Closed tabs to the right".into());
    }

    pub(crate) fn duplicate_tab(&mut self, id: &str) {
        if !self.settings.enable_tabs {
            return;
        }
        if self.tabs.len() >= 100 {
            self.action_status = Some("The tab limit is 100".into());
            return;
        }
        let Some(path) = self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| tab.path.clone())
        else {
            return;
        };
        self.store_active_tab();
        let duplicate_id = self.allocate_tab_id();
        self.tabs.push(BrowserTab::new(duplicate_id.clone(), path));
        self.activate_tab(&duplicate_id);
        self.action_status = Some("Duplicated tab".into());
    }

    pub(crate) fn show_status_bar_menu(&mut self, tx: &mut Tx) {
        self.context_menu_path = None;
        self.context_menu_pane = None;
        self.dismiss_background_context_menu();
        self.tab_context_menu_target = None;
        self.tab_context_menu_point = None;
        self.status_bar_menu_open = true;
        tx.focus("status-bar-menu-items", true);
    }

    pub(crate) fn dismiss_status_bar_menu(&mut self, tx: &mut Tx) {
        self.status_bar_menu_open = false;
        tx.return_focus("status-bar", true);
    }

    /// Flips one status bar flag, saves it, and closes the menu like the v3 status bar menu.
    pub(crate) fn toggle_status_bar_item(&mut self, item: StatusBarItem, tx: &mut Tx) {
        let flags = &mut self.settings.status_bar_items;
        let flag = match item {
            StatusBarItem::Items => &mut flags.items,
            StatusBarItem::Selected => &mut flags.selected,
            StatusBarItem::Hidden => &mut flags.hidden,
            StatusBarItem::Search => &mut flags.search,
            StatusBarItem::Pane => &mut flags.pane,
            StatusBarItem::ViewMode => &mut flags.view_mode,
            StatusBarItem::GitBranch => &mut flags.git_branch,
            StatusBarItem::Clipboard => &mut flags.clipboard,
        };
        *flag = !*flag;
        self.persist_settings();
        self.dismiss_status_bar_menu(tx);
    }

    pub(crate) fn show_tab_context_menu(&mut self, id: String, point: PointerPress, tx: &mut Tx) {
        if !self.settings.enable_tabs || !self.tabs.iter().any(|tab| tab.id == id) {
            return;
        }
        self.context_menu_path = None;
        self.context_menu_pane = None;
        self.dismiss_background_context_menu();
        self.tab_context_menu_target = Some(id);
        self.tab_context_menu_point = Some((point.x, point.y));
        let focus_key = if self.tabs.len() > 1 {
            "tab-menu-close"
        } else {
            "tab-menu-duplicate"
        };
        tx.focus(focus_key, true);
    }

    fn take_tab_context_menu_target(&mut self) -> Option<String> {
        self.tab_context_menu_point = None;
        self.tab_context_menu_target.take()
    }

    pub(crate) fn dismiss_tab_context_menu(&mut self, tx: &mut Tx) {
        let target = self.take_tab_context_menu_target();
        let focus_id = target
            .filter(|id| self.tabs.iter().any(|tab| tab.id == *id))
            .unwrap_or_else(|| self.active_tab_id.clone());
        tx.return_focus(focus_id, true);
    }

    pub(crate) fn run_tab_context_action(&mut self, action: TabContextAction, tx: &mut Tx) {
        if !self.settings.enable_tabs {
            return;
        }
        let Some(target) = self.take_tab_context_menu_target() else {
            return;
        };
        match action {
            TabContextAction::Close => self.close_tab(&target),
            TabContextAction::CloseOthers => self.close_other_tabs(&target),
            TabContextAction::CloseToRight => self.close_tabs_to_right(&target),
            TabContextAction::Duplicate => self.duplicate_tab(&target),
        }
        let focus_id = if self.tabs.iter().any(|tab| tab.id == target) {
            target
        } else {
            self.active_tab_id.clone()
        };
        tx.return_focus(focus_id, true);
    }

    pub(crate) fn restore_closed_tab(&mut self) {
        if !self.settings.enable_tabs {
            return;
        }
        if self.tabs.len() >= 100 {
            self.action_status = Some("The tab limit is 100".into());
            return;
        }
        let Some(tab) = self.closed_tabs.last().cloned() else {
            self.action_status = Some("No recently closed tab to restore".into());
            return;
        };
        if self.tabs.iter().any(|active| active.id == tab.id) {
            self.action_status = Some("The closed tab ID is already in use".into());
            return;
        }
        self.closed_tabs.pop();
        let id = tab.id.clone();
        self.tabs.push(tab);
        self.activate_tab(&id);
        self.action_status = Some("Restored closed tab".into());
    }

    pub(crate) fn switch_tab_by(&mut self, offset: isize) {
        if !self.settings.enable_tabs || self.tabs.len() < 2 {
            return;
        }
        let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.id == self.active_tab_id)
        else {
            return;
        };
        let next = (index as isize + offset).rem_euclid(self.tabs.len() as isize) as usize;
        let id = self.tabs[next].id.clone();
        self.activate_tab(&id);
    }

    pub(crate) fn set_view_mode(&mut self, mode: ViewMode) {
        if self.settings.view_mode == mode {
            return;
        }
        self.clear_hover_card();
        self.hover_card.clear_pointer_suppression();
        self.capture_active_scroll_position();
        self.settings.view_mode = mode;
        self.file_scroll.invalidate();
        if let Some(pending) = self.pending_scroll_restore.as_mut() {
            pending.context = self.file_scroll.context();
        } else if self.is_home() || mode != ViewMode::Column {
            self.queue_active_scroll_restore();
        }
        self.persist_settings();
        if mode == ViewMode::Column {
            self.rebuild_column_view(true);
        } else {
            self.cancel_column_listings();
        }
    }

    fn rebuild_column_view(&mut self, seed_current_listing: bool) {
        if self.is_home() {
            self.cancel_column_listings();
            self.column_view.clear();
            return;
        }
        self.cancel_column_listings();
        let current_items = if seed_current_listing {
            self.items.as_slice()
        } else {
            &[]
        };
        let selected_path = seed_current_listing
            .then_some(self.selected_path.as_deref())
            .flatten();
        let ancestor_paths = self.column_view.reset(
            &self.current_path,
            current_items,
            selected_path,
            self.column_root.as_deref(),
        );
        if let Some(current) = self.column_view.panes.last_mut() {
            current.loading = self.loading || !seed_current_listing;
        }
        self.start_column_listings(ancestor_paths);
    }

    fn cancel_column_listings(&mut self) {
        for operation_id in self.column_operations.drain() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(operation_id).await;
            });
        }
    }

    fn start_column_listings(&mut self, paths: Vec<String>) {
        if self.view_mode() != ViewMode::Column || self.is_home() {
            return;
        }
        let generation = self.column_view.generation();
        let tab_id = self.active_tab_id.clone();
        let include_hidden = self.settings.show_hidden_files;
        let sender = self.column_sender.clone();
        let wake = self.waker.clone();
        let limiter = Arc::new(tokio::sync::Semaphore::new(3));
        for path in paths {
            let operation_id = shell_windows::next_operation_id("browser-column");
            self.column_operations.insert(operation_id.clone());
            let sender = sender.clone();
            let tab_id = tab_id.clone();
            let operation_id_for_job = operation_id.clone();
            let wake = wake.clone();
            let limiter = limiter.clone();
            tokio::spawn(async move {
                let Ok(_permit) = limiter.acquire_owned().await else {
                    return;
                };
                let result = directory::get_directory_contents(
                    path.clone(),
                    Some(operation_id_for_job.clone()),
                    Some(include_hidden),
                    Some(false),
                    Arc::new(NullSink),
                )
                .await;
                if let (Ok(()), Some(wake)) = (
                    sender.send(ColumnListingCompletion {
                        generation,
                        tab_id,
                        path,
                        operation_id: operation_id_for_job,
                        result,
                    }),
                    wake,
                ) {
                    wake();
                }
            });
        }
    }

    pub(crate) fn select_column_entry(
        &mut self,
        pane_index: usize,
        path: String,
        is_directory: bool,
    ) {
        if self.view_mode() != ViewMode::Column {
            return;
        }
        self.clear_hover_card();
        if is_directory {
            if path == self.current_path && self.column_view.contains_path(&path) {
                self.column_view.activate_path(&path);
                return;
            }
            if self.column_view.enter_child(pane_index, &path) {
                self.navigate_to_inner(path, true, true);
            }
            return;
        }
        let Some(parent_path) = self.column_view.select_entry(pane_index, &path) else {
            return;
        };
        if parent_path == self.current_path {
            self.select_context_item(path);
        } else {
            self.column_view
                .set_pending_selection(parent_path.clone(), path);
            self.navigate_to_inner(parent_path, true, true);
        }
    }

    fn move_column_selection(&mut self, delta: isize, tx: &mut Tx) -> bool {
        if self.view_mode() != ViewMode::Column {
            return false;
        }
        let Some(entry) = self.column_view.move_vertical(delta) else {
            return true;
        };
        if self.column_view.active_path() == Some(self.current_path.as_str())
            && self.items.iter().any(|item| item.path == entry.path)
        {
            self.set_single_selection(entry.path);
        }
        shell_columns::scroll_reveal(self, tx);
        true
    }

    fn select_column_boundary(&mut self, last: bool, tx: &mut Tx) -> bool {
        if self.view_mode() != ViewMode::Column {
            return false;
        }
        if let Some(entry) = self.column_view.select_boundary(last)
            && self.column_view.active_path() == Some(self.current_path.as_str())
            && self.items.iter().any(|item| item.path == entry.path)
        {
            self.set_single_selection(entry.path);
        }
        shell_columns::scroll_reveal(self, tx);
        true
    }

    fn move_column_left(&mut self, tx: &mut Tx) -> bool {
        if self.view_mode() != ViewMode::Column {
            return false;
        }
        self.column_view.move_left();
        shell_columns::scroll_reveal(self, tx);
        true
    }

    fn move_column_right(&mut self, tx: &mut Tx) -> bool {
        if self.view_mode() != ViewMode::Column {
            return false;
        }
        match self.column_view.move_right() {
            RightAction::Enter { pane_index, path } => {
                if self.column_view.enter_child(pane_index, &path) {
                    self.navigate_to_inner(path, true, true);
                }
            }
            RightAction::FocusChild | RightAction::None => {}
        }
        shell_columns::scroll_reveal(self, tx);
        true
    }

    fn activate_column_selection(&mut self, tx: &mut Tx) -> bool {
        if self.view_mode() != ViewMode::Column {
            return false;
        }
        let index = self.column_view.active_pane_index();
        let Some(path) = self.column_view.active_path().map(str::to_owned) else {
            return true;
        };
        let Some(selected_path) = self
            .column_view
            .panes
            .get(index)
            .and_then(|pane| pane.selected_path.clone())
        else {
            return true;
        };
        let Some(entry) = self.column_view.panes[index]
            .entries
            .iter()
            .find(|entry| entry.path == selected_path)
            .cloned()
        else {
            return true;
        };
        if entry.is_directory {
            self.move_column_right(tx);
        } else {
            if path != self.current_path {
                self.select_column_entry(index, entry.path.clone(), false);
            } else if self.items.iter().any(|item| item.path == entry.path) {
                self.set_single_selection(entry.path.clone());
            }
            self.open_item(entry.path, false, entry.is_symlink);
        }
        true
    }

    fn saved_list_column_width(&self, column: ListColumn) -> f32 {
        let (min, max) = column.bounds();
        self.settings
            .list_column_widths
            .as_ref()
            .and_then(|widths| column.stored_width(widths))
            .filter(|width| width.is_finite() && *width > 0.0)
            .map(|width| width.round().clamp(f64::from(min), f64::from(max)) as f32)
            .unwrap_or_else(|| column.default_width(self.settings.ui_density))
    }

    fn list_column_width_with_preview(
        &self,
        column: ListColumn,
        preview: Option<(ListColumn, f32)>,
    ) -> f32 {
        preview
            .filter(|(preview_column, _)| *preview_column == column)
            .map(|(_, width)| width)
            .unwrap_or_else(|| self.saved_list_column_width(column))
    }

    fn normalized_list_column_width(&self, column: ListColumn, width: f32) -> f32 {
        let (min, max) = column.bounds();
        if width.is_finite() {
            width.round().clamp(min, max)
        } else {
            self.saved_list_column_width(column)
        }
    }

    pub(crate) fn list_column_width(&self, column: ListColumn) -> f32 {
        self.list_column_width_with_preview(column, self.list_column_preview)
    }

    fn set_list_column_preview(&mut self, column: ListColumn, width: f32) {
        let width = self.normalized_list_column_width(column, width);
        let next_preview = Some((column, width));
        if self.list_column_preview != next_preview {
            self.list_column_preview = next_preview;
        }
    }

    fn clear_list_column_preview(&mut self) {
        if self.list_column_preview.is_some() {
            self.list_column_preview = None;
        }
    }

    /// Set and persist one list width. Values match v3's rounded pixel behavior and bounds.
    pub(crate) fn set_list_column_width(&mut self, column: ListColumn, width: f32) {
        self.list_column_preview = None;
        let width = self.normalized_list_column_width(column, width);
        let stored_width = f64::from(width);
        let mut widths = self.settings.list_column_widths.clone().unwrap_or_default();
        let changed = column.stored_width(&widths) != Some(stored_width);
        if changed {
            column.set_stored_width(&mut widths, stored_width);
            self.settings.list_column_widths = Some(widths);
        }
        if changed {
            self.persist_settings();
        }
    }

    /// Apply a pointer drag without writing profile settings until a successful release.
    /// Width changes rebuild mounted rows through the normal state render; `list_version` only
    /// describes row keys and must not force an O(n) key scan for every drag frame.
    pub(crate) fn resize_list_column(&mut self, column: ListColumn, drag: &mut Drag) {
        self.resize_list_column_inner(column, drag, None);
    }

    /// Variant for flex-sized columns whose displayed width can exceed their saved minimum.
    pub(crate) fn resize_list_column_from(
        &mut self,
        column: ListColumn,
        drag: &mut Drag,
        displayed_start_width: f32,
    ) {
        self.resize_list_column_inner(column, drag, Some(displayed_start_width));
    }

    fn resize_list_column_inner(
        &mut self,
        column: ListColumn,
        drag: &mut Drag,
        displayed_start_width: Option<f32>,
    ) {
        match drag.phase {
            Phase::Down => {
                self.clear_list_column_preview();
                let width = displayed_start_width
                    .filter(|width| width.is_finite())
                    .unwrap_or_else(|| self.list_column_width(column));
                drag.data = width.round();
            }
            Phase::Move => {
                self.set_list_column_preview(column, drag.data + drag.dx);
            }
            Phase::Up if drag.cancelled() => self.clear_list_column_preview(),
            Phase::Up => self.set_list_column_width(column, drag.data + drag.dx),
        }
    }

    /// Match v3 header sorting: a new column starts ascending; repeated clicks toggle direction.
    pub(crate) fn sort_list_column(&mut self, column: ListColumn) {
        let sort_by = column.sort_by();
        let sort_order = if self.settings.sort_by == sort_by {
            match self.settings.sort_order {
                SortOrder::Asc => SortOrder::Desc,
                SortOrder::Desc => SortOrder::Asc,
            }
        } else {
            SortOrder::Asc
        };
        self.settings.sort_by = sort_by;
        self.settings.sort_order = sort_order;
        sort_items(&mut self.items, &self.settings);
        self.list_version = self.list_version.wrapping_add(1);
        sort_items(&mut self.dual_pane.items, &self.settings);
        self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
        self.persist_settings();
        if self.view_mode() == ViewMode::Column {
            self.rebuild_column_view(true);
        }
    }

    pub(crate) fn set_sort_by(&mut self, sort_by: SortBy) {
        if self.settings.sort_by == sort_by {
            return;
        }
        self.settings.sort_by = sort_by;
        sort_items(&mut self.items, &self.settings);
        self.list_version = self.list_version.wrapping_add(1);
        sort_items(&mut self.dual_pane.items, &self.settings);
        self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
        self.persist_settings();
        if self.view_mode() == ViewMode::Column {
            self.rebuild_column_view(true);
        }
    }

    pub(crate) fn set_sort_order(&mut self, sort_order: SortOrder) {
        if self.settings.sort_order == sort_order {
            return;
        }
        self.settings.sort_order = sort_order;
        sort_items(&mut self.items, &self.settings);
        self.list_version = self.list_version.wrapping_add(1);
        sort_items(&mut self.dual_pane.items, &self.settings);
        self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
        self.persist_settings();
        if self.view_mode() == ViewMode::Column {
            self.rebuild_column_view(true);
        }
    }

    pub(crate) fn set_recent_files_visible(&mut self, show: bool) {
        if self.settings.show_recent_files == show {
            return;
        }
        self.settings.show_recent_files = show;
        self.persist_settings();
    }

    pub(crate) fn is_home(&self) -> bool {
        shell_home::is_home_path(&self.current_path)
    }

    pub(crate) fn navigate_home(&mut self) {
        self.navigate(shell_home::HOME_URI.to_owned());
    }

    pub(crate) fn activate_sidebar_quick_access(&mut self, id: &str) {
        if id != "home" && !shell_home::SIDEBAR_QUICK_ACCESS_SETTING_IDS.contains(&id) {
            return;
        }
        match id {
            "home" => self.navigate_home(),
            "browse" => {
                if self.destination_picker.open {
                    return;
                }
                self.cancel_home_customize();
                self.destination_picker
                    .open_for_browse(self.home_folder.clone(), self.waker.clone());
            }
            "trash" => self.submit_action(FileAction::OpenTrash {
                fixture_only: self.fixture_clipboard_only,
                fixture_failure: self.fixture_native_failure("trash-open"),
            }),
            _ => {
                if let Some(path) = self
                    .sidebar_tree
                    .get(&format!("location-{id}"))
                    .map(|location| location.path.clone())
                    .filter(|path| Path::new(path).is_absolute())
                {
                    self.navigate(path);
                }
            }
        }
    }

    pub(crate) fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }

    pub(crate) fn zoom_in(&mut self, tx: &mut Tx) {
        self.zoom.zoom_in(tx);
    }

    pub(crate) fn zoom_out(&mut self, tx: &mut Tx) {
        self.zoom.zoom_out(tx);
    }

    pub(crate) fn zoom_reset(&mut self, tx: &mut Tx) {
        self.zoom.reset(tx);
    }

    pub(crate) fn toggle_inspector(&mut self) {
        self.inspector_open = !self.inspector_open;
        if !self.inspector_open {
            self.inspector_checksum.close();
        }
    }

    pub(crate) fn toggle_utility_dashboard(&mut self) {
        self.settings.utility_drawer_collapsed = !self.settings.utility_drawer_collapsed;
        self.persist_settings();
    }

    pub(crate) fn set_utility_dashboard_enabled(&mut self, enabled: bool) {
        if self.settings.show_utility_dashboard == enabled {
            return;
        }
        self.settings.show_utility_dashboard = enabled;
        self.persist_settings();
    }

    pub(crate) fn toggle_utility_dashboard_edit_mode(&mut self) {
        self.utility_dashboard.edit_mode = !self.utility_dashboard.edit_mode;
    }

    pub(crate) fn utility_dashboard_widgets(&self) -> Vec<String> {
        shell_utility::active_widgets(&self.settings)
    }

    pub(crate) fn utility_dashboard_shows_quick_info(&self) -> bool {
        self.settings.show_utility_dashboard
            && !self.settings.utility_drawer_collapsed
            && self
                .utility_dashboard_widgets()
                .iter()
                .any(|widget| widget == "quick-info")
    }

    pub(crate) fn move_utility_dashboard_widget(&mut self, key: &str, direction: isize) {
        let mut widgets = self.utility_dashboard_widgets();
        let Some(index) = widgets.iter().position(|widget| widget == key) else {
            return;
        };
        let Some(target) = index.checked_add_signed(direction) else {
            return;
        };
        if target >= widgets.len() {
            return;
        }
        widgets.swap(index, target);
        self.settings.dashboard_widgets = widgets;
        self.persist_settings();
    }

    pub(crate) fn remove_utility_dashboard_widget(&mut self, key: &str) {
        if !shell_utility::WIDGET_KEYS.contains(&key) {
            return;
        }
        self.settings.dashboard_widgets = self
            .utility_dashboard_widgets()
            .into_iter()
            .filter(|widget| widget != key)
            .collect();
        self.persist_settings();
    }

    pub(crate) fn add_utility_dashboard_widget(&mut self, key: &str) {
        if !shell_utility::WIDGET_KEYS.contains(&key) {
            return;
        }
        let mut widgets = self.utility_dashboard_widgets();
        if !widgets.iter().any(|widget| widget == key) {
            widgets.push(key.to_owned());
            self.settings.dashboard_widgets = widgets;
            self.persist_settings();
        }
    }

    fn utility_storage_scope(&self) -> Option<shell_utility::StorageScope> {
        let pane = if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        };
        let selection = self.active_pane_selection();
        let selected_path = if let [path] = selection {
            self.active_pane_items()
                .iter()
                .any(|item| item.path == *path)
                .then_some(path.as_str())
        } else {
            None
        };
        let path = selected_path.unwrap_or_else(|| self.active_pane_path());
        if shell_home::is_home_path(path) {
            return None;
        }
        shell_utility::storage_scope(
            self.settings.show_utility_dashboard,
            self.settings.utility_drawer_collapsed,
            &self.settings,
            &self.active_tab_id,
            pane,
            Some(path),
        )
    }

    fn poll_utility_dashboard(&mut self) -> bool {
        let scope = self.utility_storage_scope();
        let mut changed = self
            .utility_dashboard
            .sync_storage(scope.clone(), self.waker.clone());
        changed |= self.utility_dashboard.poll_storage(scope.as_ref());
        changed
    }

    fn poll_sidebar_drives(&mut self) -> bool {
        let mut changed = false;
        if !self.sidebar_drives_loaded {
            if !self.home_dashboard.drives.is_empty()
                || self.is_home() && !self.home_dashboard.loading && self.home_generation > 0
            {
                self.sidebar_drives = self.home_dashboard.drives.clone();
                self.sidebar_drives_error = self.home_dashboard.error.clone();
                self.sidebar_drives_loaded = true;
                changed = true;
            } else if !self.sidebar_drives_loading
                && !(self.is_home() && (self.home_dashboard.loading || self.home_generation == 0))
            {
                self.sidebar_drives_loading = true;
                self.sidebar_drives_generation = self.sidebar_drives_generation.wrapping_add(1);
                let generation = self.sidebar_drives_generation;
                let fixture_drives = self.fixture_home_drives;
                let fixture_mount_point = self.home_folder.clone();
                let sender = self.sidebar_drives_sender.clone();
                let wake = self.waker.clone();
                tokio::spawn(async move {
                    let result =
                        shell_home::load_sidebar_drives(fixture_drives, fixture_mount_point).await;
                    if let (Ok(()), Some(wake)) = (
                        sender.send(SidebarDrivesCompletion { generation, result }),
                        wake,
                    ) {
                        wake();
                    }
                });
                changed = true;
            }
        }
        while let Ok(completion) = self.sidebar_drives_receiver.try_recv() {
            if completion.generation != self.sidebar_drives_generation {
                continue;
            }
            self.sidebar_drives_loading = false;
            self.sidebar_drives_loaded = true;
            match completion.result {
                Ok(drives) => {
                    self.sidebar_drives = drives;
                    self.sidebar_drives_error = None;
                }
                Err(error) => {
                    self.sidebar_drives.clear();
                    self.sidebar_drives_error = Some(error);
                }
            }
            changed = true;
        }
        changed
    }

    pub(crate) fn set_sidebar_width(&mut self, width: f32) {
        let width = f64::from(width.clamp(140.0, 360.0));
        self.settings.sidebar_width = Some(width);
        self.persist_settings();
    }

    pub(crate) fn set_inspector_width(&mut self, width: f32) {
        let width = f64::from(width.clamp(220.0, 440.0));
        self.settings.inspector_width = Some(width);
        self.persist_settings();
    }

    pub(crate) fn set_preview_panel_width(&mut self, width: f32) {
        let width = f64::from(width.clamp(180.0, 520.0));
        self.settings.preview_panel_width = Some(width);
        self.persist_settings();
    }

    pub(crate) fn toggle_home_customize(&mut self, tx: &mut Tx) {
        if self.home_customize_open {
            self.request_home_customize_close(tx);
        } else {
            self.begin_home_customize_scroll_context();
            self.home_settings_draft = self.home_settings.clone();
            self.home_customize_open = true;
            self.home_customize_discard_open = false;
            self.home_customize_error = None;
            tx.focus("home-customize-reset", true);
        }
    }

    fn begin_home_customize_scroll_context(&mut self) {
        if !self.is_home() {
            return;
        }

        let previous_position = self.active_tab_scroll_position();
        let pending_position = self.pending_scroll_restore.as_ref().and_then(|pending| {
            (pending.context == self.file_scroll.context()
                && pending.tab_id == self.active_tab_id
                && pending.path == self.current_path)
                .then_some(pending.target)
        });
        if let Some(position) = pending_position {
            self.set_active_tab_scroll_position(position);
        } else {
            self.capture_active_scroll_position();
        }

        let position_changed = (self.active_tab_scroll_position() - previous_position).abs() > 0.5;
        let pending_save = self.scroll_save_due.take().is_some();
        self.pending_scroll_restore = None;
        self.file_scroll.invalidate();
        if pending_save || position_changed {
            self.persist_settings();
        }
    }

    fn end_home_customize_scroll_context(&mut self) {
        if !self.is_home() {
            return;
        }

        self.file_scroll.invalidate();
        self.pending_scroll_restore = None;
        self.scroll_save_due = None;
        self.queue_active_scroll_restore();
    }

    pub(crate) fn request_home_customize_close(&mut self, tx: &mut Tx) {
        if !self.home_customize_open {
            return;
        }
        if self.home_settings_draft != self.home_settings {
            self.home_customize_discard_open = true;
            tx.focus("home-customize-discard-keep", true);
        } else {
            self.cancel_home_customize();
            tx.focus("home-customize-open", true);
        }
    }

    pub(crate) fn keep_home_customize_editing(&mut self, tx: &mut Tx) {
        self.home_customize_discard_open = false;
        tx.focus("home-customize-save", true);
    }

    pub(crate) fn discard_home_customize_changes(&mut self, tx: &mut Tx) {
        self.cancel_home_customize();
        tx.focus("home-customize-open", true);
    }

    pub(crate) fn cancel_home_customize(&mut self) {
        if self.home_customize_open {
            self.end_home_customize_scroll_context();
        }
        self.home_settings_draft = self.home_settings.clone();
        self.home_customize_open = false;
        self.home_customize_discard_open = false;
        self.home_customize_error = None;
    }

    pub(crate) fn reset_home_customize_draft(&mut self) {
        if self.home_customize_open {
            self.home_settings_draft = shell_home::customization_defaults();
            self.home_customize_error = None;
        }
    }

    pub(crate) fn save_home_customize(&mut self) {
        if !self.home_customize_open {
            return;
        }
        let draft = self.home_settings_draft.clone();
        if draft == self.home_settings {
            self.end_home_customize_scroll_context();
            self.home_customize_open = false;
            self.home_customize_discard_open = false;
            self.home_customize_error = None;
            return;
        }
        match self
            .profile_writes
            .persist_home_settings(&self.home_settings_baseline, &draft)
        {
            Ok(settings) => {
                self.home_settings = settings.clone();
                self.home_settings_baseline = settings.clone();
                self.home_settings_draft = settings;
                self.home_customize_discard_open = false;
                self.home_customize_error = None;
                self.settings_error = None;
                self.sync_home_dashboard_settings();
                self.end_home_customize_scroll_context();
                self.home_customize_open = false;
            }
            Err(error) => {
                self.home_customize_error =
                    Some(format!("Could not save Home customization: {error}"));
            }
        }
    }

    fn edit_home_settings(&mut self) -> &mut HomeSettings {
        if self.home_customize_open {
            &mut self.home_settings_draft
        } else {
            &mut self.home_settings
        }
    }

    fn finish_home_settings_edit(&mut self) {
        if self.home_customize_open {
            self.home_customize_error = None;
        } else {
            self.persist_home_settings();
            self.sync_home_dashboard_settings();
        }
    }

    fn sync_home_dashboard_settings(&mut self) {
        let hidden = self
            .home_settings
            .hidden_quick_access_items
            .iter()
            .map(String::as_str)
            .collect::<HashSet<_>>();
        for item in &mut self.home_dashboard.quick_access {
            item.visible = !hidden.contains(item.id.as_str());
        }
        let order = self.home_settings.quick_access_order.clone();
        self.home_dashboard.quick_access.sort_by_key(|item| {
            order
                .iter()
                .position(|id| id == &item.id)
                .unwrap_or(usize::MAX)
        });

        let pinned = self
            .home_settings
            .pinned_recents
            .iter()
            .map(String::as_str)
            .collect::<HashSet<_>>();
        for item in &mut self.home_dashboard.recent_items {
            item.is_pinned = pinned.contains(item.path.as_str());
        }
        let pinned_order = self.home_settings.pinned_recents.clone();
        self.home_dashboard.recent_items.sort_by_key(|item| {
            pinned_order
                .iter()
                .position(|path| path == &item.path)
                .map(|index| (0usize, index))
                .unwrap_or_else(|| {
                    (
                        1,
                        self.settings
                            .recent_files
                            .iter()
                            .position(|path| path == &item.path)
                            .unwrap_or(usize::MAX),
                    )
                })
        });
    }

    pub(crate) fn set_home_section_visible(&mut self, section: &str, visible: bool) {
        let settings = self.edit_home_settings();
        let field = match section {
            "quick-access" => &mut settings.show_quick_access,
            "recents" => &mut settings.show_recents,
            "bookmarks" => &mut settings.show_bookmarks,
            "drives" => &mut settings.show_drives,
            _ => return,
        };
        if *field == visible {
            return;
        }
        *field = visible;
        self.finish_home_settings_edit();
    }

    pub(crate) fn set_home_disk_usage_visible(&mut self, visible: bool) {
        let settings = self.edit_home_settings();
        if settings.show_disk_usage == visible {
            return;
        }
        settings.show_disk_usage = visible;
        self.finish_home_settings_edit();
    }

    pub(crate) fn set_home_compact_cards(&mut self, compact: bool) {
        let settings = self.edit_home_settings();
        if settings.compact_cards == compact {
            return;
        }
        settings.compact_cards = compact;
        self.finish_home_settings_edit();
    }

    pub(crate) fn set_home_quick_access_visible(&mut self, id: &str, visible: bool) {
        if !shell_home::QUICK_ACCESS_SETTING_IDS.contains(&id) {
            return;
        }
        let settings = self.edit_home_settings();
        if visible {
            settings
                .hidden_quick_access_items
                .retain(|hidden| hidden != id);
        } else if !settings
            .hidden_quick_access_items
            .iter()
            .any(|hidden| hidden == id)
        {
            settings.hidden_quick_access_items.push(id.to_owned());
        }
        self.finish_home_settings_edit();
    }

    pub(crate) fn move_home_quick_access(&mut self, id: &str, delta: isize) {
        let moved = shell_home::move_value(
            &mut self.edit_home_settings().quick_access_order,
            shell_home::QUICK_ACCESS_SETTING_IDS,
            id,
            delta,
        );
        if moved {
            self.finish_home_settings_edit();
        }
    }

    pub(crate) fn set_sidebar_quick_access_visible(&mut self, id: &str, visible: bool) {
        if !shell_home::SIDEBAR_QUICK_ACCESS_SETTING_IDS.contains(&id) {
            return;
        }
        let settings = self.edit_home_settings();
        if visible {
            settings
                .hidden_sidebar_quick_access_items
                .retain(|hidden| hidden != id);
        } else if !settings
            .hidden_sidebar_quick_access_items
            .iter()
            .any(|hidden| hidden == id)
        {
            settings
                .hidden_sidebar_quick_access_items
                .push(id.to_owned());
        }
        self.finish_home_settings_edit();
    }

    pub(crate) fn move_sidebar_quick_access(&mut self, id: &str, delta: isize) {
        let moved = shell_home::move_value(
            &mut self.edit_home_settings().sidebar_quick_access_order,
            shell_home::SIDEBAR_QUICK_ACCESS_SETTING_IDS,
            id,
            delta,
        );
        if moved {
            self.finish_home_settings_edit();
        }
    }

    pub(crate) fn move_home_section(&mut self, id: &str, delta: isize) {
        let moved = shell_home::move_value(
            &mut self.edit_home_settings().section_order,
            &["quick-access", "recents", "bookmarks", "drives"],
            id,
            delta,
        );
        if moved {
            self.finish_home_settings_edit();
        }
    }

    pub(crate) fn toggle_sidebar_section(&mut self, section: &str) {
        if !["bookmarks", "recents", "folder-tree", "drives"].contains(&section) {
            return;
        }
        if !self.sidebar_collapsed_sections.remove(section) {
            self.sidebar_collapsed_sections.insert(section.to_owned());
        }
    }

    pub(crate) fn sidebar_section_collapsed(&self, section: &str) -> bool {
        self.sidebar_collapsed_sections.contains(section)
    }

    pub(crate) fn set_folder_tree_visible(&mut self, visible: bool) {
        if self.settings.show_folder_tree == visible {
            return;
        }
        self.settings.show_folder_tree = visible;
        self.persist_settings();
    }

    pub(crate) fn toggle_home_recent_pin(&mut self, path: &str) {
        if !self
            .home_dashboard
            .recent_items
            .iter()
            .any(|item| item.path == path)
        {
            return;
        }
        if self
            .home_settings
            .pinned_recents
            .iter()
            .any(|item| item == path)
        {
            self.home_settings
                .pinned_recents
                .retain(|item| item != path);
        } else {
            self.home_settings.pinned_recents.push(path.to_owned());
            self.home_settings.pinned_recents.truncate(200);
        }
        self.persist_home_settings();
        if self.home_customize_open {
            self.home_settings_draft.pinned_recents = self.home_settings.pinned_recents.clone();
        }
        self.sync_home_dashboard_settings();
    }

    fn persist_home_settings(&mut self) {
        if self.home_settings == self.home_settings_baseline {
            return;
        }
        match self
            .profile_writes
            .persist_home_settings(&self.home_settings_baseline, &self.home_settings)
        {
            Ok(settings) => {
                self.home_settings = settings;
                self.home_settings_baseline = self.home_settings.clone();
                self.settings_error = None;
            }
            Err(error) => self.settings_error = Some(error.to_string()),
        }
    }

    pub(crate) fn toggle_settings_panel(&mut self) {
        self.settings_panel_open = !self.settings_panel_open;
        if self.settings_panel_open {
            self.theme_picker_open = false;
        }
    }

    pub(crate) fn close_settings_panel(&mut self) {
        self.settings_panel_open = false;
    }

    pub(crate) fn window_is_focused(&self) -> bool {
        self.window_focused
    }

    pub(crate) fn toggle_theme_picker(&mut self) {
        self.theme_picker_open = !self.theme_picker_open;
        if self.theme_picker_open {
            self.settings_panel_open = false;
            self.close_duplicate_finder();
            self.close_preview_panel();
        }
    }

    pub(crate) fn set_theme(&mut self, theme: Theme) {
        self.settings.theme = theme;
        self.settings.use_system_theme = false;
        self.persist_settings();
    }

    pub(crate) fn use_system_theme(&mut self) {
        self.settings.theme = Theme::Default;
        self.settings.use_system_theme = true;
        self.persist_settings();
    }

    pub(crate) fn view_mode(&self) -> ViewMode {
        match self.settings.view_mode {
            ViewMode::Grid => ViewMode::Grid,
            ViewMode::List => ViewMode::List,
            ViewMode::Column => ViewMode::Column,
        }
    }

    pub(crate) fn pane_path(&self, pane: ActivePane) -> &str {
        match pane {
            ActivePane::Left => &self.current_path,
            ActivePane::Right => &self.dual_pane.path,
        }
    }

    pub(crate) fn pane_items(&self, pane: ActivePane) -> &[FileItem] {
        match pane {
            ActivePane::Left => &self.items,
            ActivePane::Right => &self.dual_pane.items,
        }
    }

    pub(crate) fn pane_selection(&self, pane: ActivePane) -> &[String] {
        match pane {
            ActivePane::Left => &self.selected_paths,
            ActivePane::Right => &self.dual_pane.selected_paths,
        }
    }

    pub(crate) fn hover_card_enter(&mut self, target: HoverCardTarget) {
        if self.hover_card.is_drag_active() {
            return;
        }
        if self.hover_card.suppresses_pointer_target(&target) {
            return;
        }
        if !self.settings.show_file_hover_card
            || !self.window_focused
            || self.hover_card_blocked()
            || !self.hover_card_target_is_current(&target)
        {
            self.hover_card.clear();
            return;
        }
        self.hover_card.enter(target);
    }

    pub(crate) fn hover_card_leave(&mut self, target: &HoverCardTarget) {
        self.hover_card.leave(target);
    }

    pub(crate) fn hover_card_card_hovered(&mut self, inside: bool) {
        self.hover_card.card_hovered(inside);
    }

    pub(crate) fn hover_card_pointer_move(&mut self, x: f32, y: f32) {
        self.hover_card.pointer_move(x, y);
    }

    pub(crate) fn hover_card_pointer_anchor(&self) -> Option<(f32, f32)> {
        self.hover_card.pointer_anchor()
    }

    pub(crate) fn hover_card_drag_started(
        &mut self,
        pane: ActivePane,
        path: &str,
        anchor_key: &str,
    ) {
        self.hover_card.drag_started(
            pane,
            path,
            anchor_key,
            &self.window_key,
            &self.active_tab_id,
        );
    }

    pub(crate) fn hover_card_drag_ended(&mut self) {
        self.hover_card.drag_ended();
    }

    pub(crate) fn clear_hover_card(&mut self) {
        self.hover_card.clear();
    }

    pub(crate) fn hover_card_scroll_handler(&self) -> impl Fn(rune::ScrollPos) + 'static {
        let track_scroll = self.hover_card.scroll_handler();
        let waker = self.waker.clone();
        move |position| {
            let scrolled = rune::scroll_watch_state().0;
            track_scroll(position);
            if scrolled && let Some(waker) = &waker {
                waker();
            }
        }
    }

    fn hover_card_blocked(&self) -> bool {
        self.file_drop_blocked()
            || self.home_customize_open
            || self.shortcuts_editor.open
            || self.quicklook.preview.open
            || self.properties.open
            || self.permission_editor.surface.is_some()
            || self.duplicates.trash_confirmation_open
            || self.tab_context_menu_target.is_some()
    }

    fn hover_card_target_is_current(&self, target: &HoverCardTarget) -> bool {
        let scope = &target.scope;
        if scope.window_key != self.window_key || scope.tab_id != self.active_tab_id {
            return false;
        }

        let matches = |item: &FileItem| {
            item.path == target.path
                && item.name == target.name
                && item.size == target.size
                && item.modified == target.modified
                && item.is_directory == target.is_directory
                && item_kind(item) == target.kind
        };

        if scope.pane == ActivePane::Left && self.view_mode() == ViewMode::Column {
            return self
                .column_view
                .panes
                .iter()
                .enumerate()
                .any(|(pane_index, column)| {
                    column.path == scope.owner_path
                        && column
                            .entries
                            .iter()
                            .enumerate()
                            .any(|(entry_index, entry)| {
                                self.column_view.entry_key(pane_index, entry_index)
                                    == target.anchor_key
                                    && entry.path == target.path
                                    && entry.name == target.name
                                    && entry.size == target.size
                                    && entry.modified == target.modified
                                    && entry.is_directory == target.is_directory
                                    && entry.kind == target.kind
                            })
                });
        }

        match scope.pane {
            ActivePane::Left => {
                self.pane_path(scope.pane) == scope.owner_path
                    && self.pane_items(scope.pane).iter().any(matches)
            }
            ActivePane::Right => {
                self.settings.dual_pane_enabled
                    && self.dual_pane.tab_id == scope.tab_id
                    && self.pane_path(scope.pane) == scope.owner_path
                    && self.pane_items(scope.pane).iter().any(matches)
            }
        }
    }

    fn hover_card_target_for_focused_key(&self, key: &str) -> Option<HoverCardTarget> {
        let scope = |pane, owner_path: &str| HoverCardScope {
            window_key: self.window_key.clone(),
            tab_id: self.active_tab_id.clone(),
            pane,
            owner_path: owner_path.to_owned(),
        };

        if self.view_mode() == ViewMode::Column && !self.is_home() {
            for (pane_index, column) in self.column_view.panes.iter().enumerate() {
                for (entry_index, entry) in column.entries.iter().enumerate() {
                    if self.column_view.entry_key(pane_index, entry_index) == key {
                        return Some(HoverCardTarget {
                            anchor_key: key.to_owned(),
                            path: entry.path.clone(),
                            name: entry.name.clone(),
                            size: entry.size,
                            modified: entry.modified,
                            is_directory: entry.is_directory,
                            kind: entry.kind.clone(),
                            scope: scope(ActivePane::Left, &column.path),
                        });
                    }
                }
            }
            return None;
        }

        if let Some(row_key) = key.strip_prefix("dual-pane-right-") {
            if self.settings.dual_pane_enabled {
                return self
                    .dual_pane
                    .items
                    .iter()
                    .find(|item| item_key(item) == row_key)
                    .map(|item| HoverCardTarget {
                        anchor_key: key.to_owned(),
                        path: item.path.clone(),
                        name: item.name.clone(),
                        size: item.size,
                        modified: item.modified,
                        is_directory: item.is_directory,
                        kind: item_kind(item),
                        scope: scope(ActivePane::Right, &self.dual_pane.path),
                    });
            }
            return None;
        }

        self.items
            .iter()
            .find(|item| item_key(item) == key)
            .map(|item| HoverCardTarget {
                anchor_key: key.to_owned(),
                path: item.path.clone(),
                name: item.name.clone(),
                size: item.size,
                modified: item.modified,
                is_directory: item.is_directory,
                kind: item_kind(item),
                scope: scope(ActivePane::Left, &self.current_path),
            })
    }

    fn poll_hover_card(&mut self, tx: &mut Tx) -> bool {
        let before = self.hover_card.target.clone();
        if self.hover_card.is_drag_active() {
            let image_changed = self.hover_card.poll_image(None, self.waker.clone());
            return before.is_some() || image_changed;
        }
        if !self.settings.show_file_hover_card || !self.window_focused || self.hover_card_blocked()
        {
            let cleared = self.hover_card.clear();
            let image_changed = self.hover_card.poll_image(None, self.waker.clone());
            return cleared || before.is_some() || image_changed;
        }

        let scrolled = self.hover_card.poll_scroll();
        if scrolled {
            self.hover_card
                .suppress_focus_until_change(if tx.focus_visible() {
                    tx.focused()
                } else {
                    None
                });
        }
        if self
            .hover_card
            .target
            .as_ref()
            .is_some_and(|target| !self.hover_card_target_is_current(target))
        {
            self.hover_card.clear();
        }

        let keyboard_target = if tx.focus_visible() {
            tx.focused()
                .and_then(|key| self.hover_card_target_for_focused_key(key))
        } else {
            None
        };
        self.hover_card
            .observe_focus(keyboard_target, Instant::now());
        if let Some(delay) = self.hover_card.poll_focus(Instant::now()) {
            tx.wake_after(delay.max(Duration::from_millis(10)));
        }
        if self
            .hover_card
            .target
            .as_ref()
            .is_some_and(|target| !self.hover_card_target_is_current(target))
        {
            self.hover_card.clear();
        }
        let image_request = self.hover_card_image_request();
        let image_changed = self
            .hover_card
            .poll_image(image_request, self.waker.clone());
        scrolled || before != self.hover_card.target || image_changed
    }

    fn hover_card_image_request(&self) -> Option<HoverCardImageRequest> {
        let target = self.hover_card.target.as_ref()?;
        if target.is_directory || !hover_card_supports_image(target) {
            return None;
        }
        if self.preview.open
            && self.preview.kind == Some(shell_preview::PreviewKind::Image)
            && self.preview.file_path == target.path
        {
            return None;
        }

        let max_bytes = shell_preview::preview_limit_bytes(self.settings.max_thumbnail_size_mb);
        if target.size > max_bytes {
            return None;
        }
        self.hover_card.image_request(max_bytes)
    }

    fn file_drop_blocked(&self) -> bool {
        self.is_home()
            || self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.destination_picker.open
            || self.archive.open
            || self.archive.busy
            || self.search.open
            || self.command_palette.open
            || self.theme_picker_open
            || self.theme_editor.open
            || self.settings_panel_open
            || self.action_overflow_open
            || self.recovery_open
            || self.recovery_busy()
            || self.duplicates.open
            || self.duplicates.trash_confirmation_open
            || self.duplicates.trash_busy
            || self.permission_editor.surface.is_some()
            || self.permission_editor.applying
            || self.delete.busy
            || self.delete.prompt.is_some()
            || self
                .current_open_with_target()
                .is_some_and(|target| self.open_with.is_open_for(&target))
            || self.context_menu_path.is_some()
            || self.background_context_menu.is_some()
    }

    fn file_drop_column_snapshot(&self, pane: ActivePane, pane_path: &str) -> bool {
        pane == ActivePane::Left
            && !self.settings.dual_pane_enabled
            && self.view_mode() == ViewMode::Column
            && self.column_view.contains_path(pane_path)
    }

    fn file_drop_snapshot_is_current(
        &self,
        pane: ActivePane,
        tab_id: &str,
        pane_path_snapshot: &str,
    ) -> bool {
        if self.active_tab_id != tab_id || self.file_drop_blocked() {
            return false;
        }
        if pane == ActivePane::Right {
            return self.settings.dual_pane_enabled
                && self.dual_pane.tab_id == tab_id
                && self.dual_pane.path == pane_path_snapshot
                && !self.dual_pane.loading;
        }
        if self.file_drop_column_snapshot(pane, pane_path_snapshot) {
            return self
                .column_view
                .panes
                .iter()
                .find(|column| column.path == pane_path_snapshot)
                .is_some_and(|column| !column.loading && column.error.is_none());
        }
        self.current_path == pane_path_snapshot && !self.loading
    }

    fn file_drop_target_is_current(&self, target: &FileDropTarget) -> bool {
        if !self.file_drop_snapshot_is_current(target.pane, &target.tab_id, &target.pane_path)
            || !Path::new(&target.destination).is_absolute()
        {
            return false;
        }
        let destination = Path::new(&target.destination);
        if target.directory_target {
            let listed = if self.file_drop_column_snapshot(target.pane, &target.pane_path) {
                self.column_view
                    .panes
                    .iter()
                    .find(|column| column.path == target.pane_path)
                    .is_some_and(|column| {
                        column.entries.iter().any(|entry| {
                            entry.path == target.destination
                                && Path::new(&entry.path).parent()
                                    == Some(Path::new(&target.pane_path))
                                && entry.is_directory
                                && !entry.is_symlink
                        })
                    })
            } else {
                self.pane_items(target.pane).iter().any(|item| {
                    item.path == target.destination
                        && Path::new(&item.path).parent() == Some(Path::new(&target.pane_path))
                        && item.is_directory
                        && !item.is_symlink
                })
            };
            if !listed {
                return false;
            }
        } else if target.destination != target.pane_path {
            return false;
        }
        let Ok(metadata) = std::fs::symlink_metadata(destination) else {
            return false;
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return false;
        }
        if self.fixture_clipboard_only {
            let Some(root) = self.fixture_git_root.as_deref() else {
                return false;
            };
            let Ok(canonical_root) = std::fs::canonicalize(root) else {
                return false;
            };
            let Ok(canonical_destination) = std::fs::canonicalize(destination) else {
                return false;
            };
            return shell_file_drop::path_is_within(destination, root)
                && shell_file_drop::path_is_within(&canonical_destination, &canonical_root);
        }
        true
    }

    pub(crate) fn file_drop_target_eligible(&self, target: &FileDropTarget) -> bool {
        !self.file_drop.has_pending() && self.file_drop_target_is_current(target)
    }

    pub(crate) fn file_drop_drag_paths(&self, pane: ActivePane, item_path: &str) -> Vec<String> {
        let column_source = self.file_drop_column_snapshot(
            pane,
            Path::new(item_path)
                .parent()
                .and_then(Path::to_str)
                .unwrap_or_default(),
        );
        let source_is_listed = if column_source {
            self.column_view
                .panes
                .iter()
                .any(|column| column.entries.iter().any(|entry| entry.path == item_path))
        } else {
            self.pane_items(pane)
                .iter()
                .any(|item| item.path == item_path)
        };
        if !source_is_listed || !Path::new(item_path).is_absolute() || self.file_drop_blocked() {
            return Vec::new();
        }

        // Column panes own a single focused entry per column. The clicked entry is the source,
        // whether it is the focused row or a row that has not been selected yet.
        let candidates = if column_source
            || !self
                .pane_selection(pane)
                .iter()
                .any(|path| path == item_path)
        {
            vec![item_path.to_owned()]
        } else {
            self.pane_selection(pane).to_vec()
        };
        if candidates.len() > shell_file_drop::MAX_FILE_DROP_SOURCES {
            return Vec::new();
        }
        let mut result = Vec::with_capacity(candidates.len());
        let mut seen = HashSet::new();
        for candidate in candidates {
            if !Path::new(&candidate).is_absolute() || !seen.insert(candidate.clone()) {
                continue;
            }
            let listed = if column_source {
                self.column_view
                    .panes
                    .iter()
                    .any(|column| column.entries.iter().any(|entry| entry.path == candidate))
            } else {
                self.pane_items(pane)
                    .iter()
                    .any(|item| item.path == candidate)
            };
            if !listed || !self.file_drop_source_is_allowed(&candidate) {
                continue;
            }
            result.push(candidate);
        }
        if !result.iter().any(|path| path == item_path) {
            return Vec::new();
        }
        result
    }

    fn file_drop_source_is_allowed(&self, path: &str) -> bool {
        let source = Path::new(path);
        let Ok(metadata) = std::fs::symlink_metadata(source) else {
            return false;
        };
        let file_type = metadata.file_type();
        if !(file_type.is_file() || file_type.is_dir() || file_type.is_symlink()) {
            return false;
        }
        if !self.fixture_clipboard_only {
            return true;
        }
        let Some(root) = self.fixture_git_root.as_deref() else {
            return false;
        };
        let (Ok(canonical_root), Ok(canonical_source)) =
            (std::fs::canonicalize(root), std::fs::canonicalize(source))
        else {
            return false;
        };
        shell_file_drop::path_is_within(source, root)
            && shell_file_drop::path_is_within(&canonical_source, &canonical_root)
    }

    pub(crate) fn file_drop_drag_item(
        &self,
        pane: ActivePane,
        item_path: &str,
    ) -> Option<rune::DragItem> {
        let paths = self.file_drop_drag_paths(pane, item_path);
        if paths.is_empty() {
            return None;
        }
        let mut drag = rune::DragItem::new()
            .operation(rune::DragOperation::Move)
            .allow(rune::DragOperation::Copy)
            .within_app();
        for path in paths {
            drag = drag.file(path);
        }
        Some(drag)
    }

    pub(crate) fn file_drop_fixture_trace_enabled(&self) -> bool {
        self.fixture_clipboard_only
    }

    pub(crate) fn set_file_drop_hover(&mut self, target: FileDropTarget, over: bool, tx: &mut Tx) {
        let eligible = self.file_drop_target_is_current(&target) && !self.file_drop.has_pending();
        self.file_drop.set_hover(target, over && eligible, tx);
    }

    pub(crate) fn file_drop_target_hovered(&self, pane: ActivePane, destination: &str) -> bool {
        self.file_drop.hovered_target().is_some_and(|target| {
            target.pane == pane
                && target.destination == destination
                && self.file_drop_target_is_current(target)
        })
    }

    pub(crate) fn handle_file_drop(
        &mut self,
        target: FileDropTarget,
        paths: &[PathBuf],
        mods: Mods,
        _tx: &mut Tx,
    ) {
        if !self.file_drop_target_is_current(&target) || self.file_drop.has_pending() {
            return;
        }
        if paths.len() > shell_file_drop::MAX_FILE_DROP_SOURCES {
            self.action_status = Some(format!(
                "A drop can contain at most {} items",
                shell_file_drop::MAX_FILE_DROP_SOURCES
            ));
            return;
        }
        let sources = paths
            .iter()
            .map(|path| {
                path.to_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "A dropped path could not be represented as text".to_owned())
            })
            .collect::<Result<Vec<_>, _>>();
        let sources = match sources {
            Ok(sources) => sources,
            Err(error) => {
                self.action_status = Some(error);
                return;
            }
        };
        let request = FileDropRequest {
            target,
            mode: FileDropMode::from_modifiers(mods),
            sources,
        };
        match self.file_drop.begin_validation(
            request,
            self.fixture_clipboard_only,
            self.fixture_git_root.clone(),
            self.waker.clone(),
        ) {
            Ok(()) => {
                self.action_status = Some("Checking dropped files…".into());
            }
            Err(error) => self.action_status = Some(error),
        }
    }

    fn poll_file_drop(&mut self, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some(target) = self.file_drop.take_due_hover(Instant::now()) {
            changed |= self.spring_load_file_drop_target(target);
        }

        if let Some((mut request, result)) = self.file_drop.poll_validation() {
            changed = true;
            match result {
                Err(error) => {
                    if self.file_drop_target_is_current(&request.target) {
                        self.action_status = Some(error);
                    }
                }
                Ok(sources) => {
                    request.sources = sources;
                    if !self.file_drop_target_is_current(&request.target) {
                        return changed;
                    }
                    if self.fixture_clipboard_only && tx.tracing() {
                        let payload = serde_json::json!({
                            "destination": &request.target.destination,
                            "sources": &request.sources,
                        });
                        tx.trace_event(format!(
                            "iyeris-file-drop:{}:{}",
                            request.mode.trace_label(),
                            payload
                        ));
                    }
                    let action = match request.mode {
                        FileDropMode::Copy => FileAction::Copy {
                            sources: request.sources,
                            destination: request.target.destination,
                            conflict_behavior: self.settings.file_conflict_behavior,
                            resolutions: HashMap::new(),
                            operation_id: String::new(),
                        },
                        FileDropMode::Move => FileAction::Move {
                            sources: request.sources,
                            destination: request.target.destination,
                            conflict_behavior: self.settings.file_conflict_behavior,
                            resolutions: HashMap::new(),
                            operation_id: String::new(),
                        },
                    };
                    self.submit_action(action);
                }
            }
        }
        if self.file_drop.has_pending() {
            tx.wake_after(Duration::from_millis(50));
        }
        changed
    }

    fn spring_load_file_drop_target(&mut self, target: FileDropTarget) -> bool {
        if !target.directory_target || !self.file_drop_target_is_current(&target) {
            return false;
        }
        if target.pane == ActivePane::Right {
            self.navigate_dual_pane(target.destination, true);
            return true;
        }
        if self.file_drop_column_snapshot(target.pane, &target.pane_path) {
            if target.destination == self.current_path {
                return self.column_view.activate_path(&target.destination);
            }
            let Some(index) = self
                .column_view
                .panes
                .iter()
                .position(|column| column.path == target.pane_path)
            else {
                return false;
            };
            if !self.column_view.enter_child(index, &target.destination) {
                return false;
            }
            self.navigate_to_inner(target.destination, true, true);
            return true;
        }
        self.navigate_to(target.destination, true);
        true
    }

    pub(crate) fn active_pane_path(&self) -> &str {
        if self.settings.dual_pane_enabled {
            self.pane_path(self.settings.active_pane)
        } else {
            &self.current_path
        }
    }

    pub(crate) fn active_pane_items(&self) -> &[FileItem] {
        if self.settings.dual_pane_enabled {
            self.pane_items(self.settings.active_pane)
        } else {
            &self.items
        }
    }

    pub(crate) fn active_pane_selection(&self) -> &[String] {
        if self.settings.dual_pane_enabled {
            self.pane_selection(self.settings.active_pane)
        } else {
            &self.selected_paths
        }
    }

    pub(crate) fn active_pane_selected_path(&self) -> Option<&str> {
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            self.dual_pane.selected_path.as_deref()
        } else {
            self.selected_path.as_deref()
        }
    }

    pub(crate) fn desktop_menu_text_edit_mut(&mut self, key: &str) -> Option<&mut TextEdit> {
        if key.starts_with("theme-editor-") {
            return crate::shell_theme_editor::desktop_menu_text_edit_mut(self, key);
        }
        match key {
            "browser-address" => Some(&mut self.address),
            "dual-pane-right-path-input" => Some(&mut self.dual_pane.path_edit),
            "file-action-name" => Some(&mut self.name_input),
            "file-search-field" => Some(&mut self.search.input),
            "saved-search-name" => Some(&mut self.search.save_name),
            "settings-search-field" => Some(&mut self.settings_ui.query),
            "command-palette-search" => Some(&mut self.command_palette.query),
            "batch-rename-find" => self
                .batch_rename
                .as_mut()
                .map(|batch| &mut batch.find_pattern),
            "batch-rename-replace" => self
                .batch_rename
                .as_mut()
                .map(|batch| &mut batch.replacement),
            "batch-rename-pattern" => self
                .batch_rename
                .as_mut()
                .map(|batch| &mut batch.sequential_pattern),
            "batch-rename-start" => self
                .batch_rename
                .as_mut()
                .map(|batch| &mut batch.sequential_start),
            "batch-rename-extension" => self
                .batch_rename
                .as_mut()
                .map(|batch| &mut batch.new_extension),
            _ => {
                if let Some(index) = key
                    .strip_prefix("batch-rename-name-")
                    .and_then(|suffix| suffix.parse::<usize>().ok())
                {
                    return self
                        .batch_rename
                        .as_mut()
                        .and_then(|batch| batch.entries.get_mut(index))
                        .map(|entry| &mut entry.new_name);
                }
                match key {
                    "archive-name" => Some(&mut self.archive.name_input),
                    "archive-extract-parent" => Some(&mut self.archive.destination_parent),
                    "archive-destination" => Some(&mut self.archive.destination_input),
                    "archive-password" => Some(&mut self.archive.password),
                    "archive-password-confirm" => Some(&mut self.archive.password_confirm),
                    "archive-extract-password" => Some(&mut self.archive.extract_password),
                    _ if key.ends_with("-perm-octal") => {
                        Some(&mut self.permission_editor.octal_input)
                    }
                    _ => None,
                }
            }
        }
    }

    fn inspector_checksum_scope(&self) -> Option<InspectorChecksumScope> {
        if !self.inspector_open && !self.utility_dashboard_shows_quick_info() {
            return None;
        }
        let pane = if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        };
        let [selected_path] = self.active_pane_selection() else {
            return None;
        };
        let item = self
            .active_pane_items()
            .iter()
            .find(|item| item.path == *selected_path)?;
        if item.is_directory || item.is_symlink || item.is_broken_symlink {
            return None;
        }
        let listing_revision = match pane {
            ActivePane::Left => self.list_version,
            ActivePane::Right => self.dual_pane.list_version,
        };
        Some(InspectorChecksumScope::new(
            self.active_tab_id.clone(),
            pane,
            self.pane_path(pane).to_owned(),
            selected_path.clone(),
            item.size,
            item.modified,
            listing_revision,
        ))
    }

    fn permission_editor_context(
        &self,
    ) -> (
        Option<PermissionTarget>,
        Option<file_operations::ItemProperties>,
    ) {
        if self.properties.open {
            let Some((tab_id, pane_path, pane, item_path, listing_revision, surface_generation)) =
                self.properties.permission_context()
            else {
                return (None, None);
            };
            return (
                Some(PermissionTarget {
                    surface: PermissionSurface::Properties,
                    tab_id,
                    pane,
                    pane_path,
                    item_path,
                    listing_revision,
                    surface_generation,
                }),
                self.properties.item.clone(),
            );
        }
        let surface = if self.inspector_open {
            PermissionSurface::Inspector
        } else if self.utility_dashboard_shows_quick_info() {
            PermissionSurface::Utility
        } else {
            return (None, None);
        };

        let pane = if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        };
        let [item_path] = self.pane_selection(pane) else {
            return (None, None);
        };
        if !self
            .pane_items(pane)
            .iter()
            .any(|item| item.path == *item_path)
        {
            return (None, None);
        }
        let listing_revision = match pane {
            ActivePane::Left => self.list_version,
            ActivePane::Right => self.dual_pane.list_version,
        };
        (
            Some(PermissionTarget {
                surface,
                tab_id: self.active_tab_id.clone(),
                pane,
                pane_path: self.pane_path(pane).to_owned(),
                item_path: item_path.clone(),
                listing_revision,
                surface_generation: 0,
            }),
            None,
        )
    }

    fn sync_permission_editor_target(&mut self) -> bool {
        let (target, loaded_item) = self.permission_editor_context();
        self.permission_editor
            .sync_target(target, loaded_item, self.waker.clone())
    }

    fn sync_inspector_checksum(&mut self) -> bool {
        self.inspector_checksum.sync(
            self.inspector_checksum_scope(),
            self.settings.enable_auto_checksum,
            self.window_focused,
            self.waker.clone(),
        )
    }

    pub(crate) fn other_pane_path(&self) -> &str {
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            &self.current_path
        } else {
            &self.dual_pane.path
        }
    }

    pub(crate) fn set_dual_pane_enabled(&mut self, enabled: bool) {
        if self.settings.dual_pane_enabled == enabled {
            return;
        }
        if !enabled {
            self.release_right_preview_watcher();
        }
        self.clear_hover_card();
        self.hover_card.clear_pointer_suppression();
        self.dismiss_background_context_menu();
        if enabled {
            if self.dual_pane.path.trim().is_empty() {
                self.dual_pane.set_path(self.current_path.clone(), false);
            }
            self.settings.dual_pane_path = Some(self.dual_pane.path.clone());
            self.settings.dual_pane_enabled = true;
            self.start_dual_listing();
        } else {
            if let Some(operation_id) = self.dual_pane.operation_id.take() {
                tokio::spawn(async move {
                    let _ = directory::cancel_directory_contents(operation_id).await;
                });
            }
            self.dual_pane.generation = self.dual_pane.generation.wrapping_add(1);
            self.dual_pane.loading = false;
            self.settings.dual_pane_enabled = false;
            self.settings.active_pane = ActivePane::Left;
        }
        self.persist_settings();
    }

    pub(crate) fn set_active_pane(&mut self, pane: ActivePane) {
        if pane == ActivePane::Right && !self.settings.dual_pane_enabled {
            return;
        }
        if self.settings.active_pane == pane {
            return;
        }
        if pane != ActivePane::Right {
            self.release_right_preview_watcher();
        }
        self.clear_hover_card();
        self.hover_card.clear_pointer_suppression();
        if self
            .quicklook
            .origin()
            .is_some_and(|origin| origin.pane != pane)
        {
            self.quicklook.close();
        }
        self.dismiss_background_context_menu();
        self.settings.active_pane = pane;
        self.persist_settings();
    }

    pub(crate) fn navigate_dual_pane(&mut self, path: String, record_history: bool) {
        if path.trim().is_empty() || shell_home::is_home_path(&path) {
            self.action_status = Some("Choose a folder for the right pane".into());
            return;
        }
        let path = resolve_user_path(&path, &self.home_folder)
            .to_string_lossy()
            .into_owned();
        self.clear_hover_card();
        self.hover_card.clear_pointer_suppression();
        if !Path::new(&path).is_absolute() {
            self.action_status = Some("Right pane path must be absolute".into());
            return;
        }
        self.quicklook.close();
        self.release_right_preview_watcher();
        self.set_active_pane(ActivePane::Right);
        self.dual_pane.path_edit.focused = false;
        self.dual_pane.set_path(path.clone(), record_history);
        self.dual_pane.tab_id = self.active_tab_id.clone();
        self.settings.dual_pane_path = Some(path);
        self.persist_settings();
        if self.settings.dual_pane_enabled {
            self.start_dual_listing();
        }
    }

    pub(crate) fn navigate_dual_pane_address(&mut self) {
        let input = self.dual_pane.path_edit.text.trim();
        if input.is_empty() {
            return;
        }
        let requested = PathBuf::from(input);
        let path = if requested.is_absolute() {
            requested
        } else {
            Path::new(&self.dual_pane.path).join(requested)
        };
        self.navigate_dual_pane(path.to_string_lossy().into_owned(), true);
    }

    pub(crate) fn back_dual_pane(&mut self) {
        if self.dual_pane.history_index == 0 {
            return;
        }
        self.dual_pane.history_index -= 1;
        if let Some(path) = self
            .dual_pane
            .history
            .get(self.dual_pane.history_index)
            .cloned()
        {
            self.navigate_dual_pane(path, false);
        }
    }

    pub(crate) fn forward_dual_pane(&mut self) {
        if self.dual_pane.history_index + 1 >= self.dual_pane.history.len() {
            return;
        }
        self.dual_pane.history_index += 1;
        if let Some(path) = self
            .dual_pane
            .history
            .get(self.dual_pane.history_index)
            .cloned()
        {
            self.navigate_dual_pane(path, false);
        }
    }

    pub(crate) fn up_dual_pane(&mut self) {
        let Some(parent) = Path::new(&self.dual_pane.path).parent() else {
            return;
        };
        self.navigate_dual_pane(parent.to_string_lossy().into_owned(), true);
    }

    pub(crate) fn sync_dual_pane_to_left(&mut self) {
        self.navigate_dual_pane(self.current_path.clone(), true);
    }

    pub(crate) fn open_dual_pane_here(&mut self) {
        self.set_active_pane(ActivePane::Left);
        self.navigate(self.dual_pane.path.clone());
    }

    pub(crate) fn refresh_dual_pane(&mut self) {
        if self.settings.dual_pane_enabled {
            self.start_dual_listing();
        }
    }

    pub(crate) fn select_dual_item(&mut self, path: String, mods: Mods) {
        let Some(index) = self
            .dual_pane
            .items
            .iter()
            .position(|item| item.path == path)
        else {
            return;
        };
        self.clear_hover_card();
        self.set_active_pane(ActivePane::Right);
        self.dual_pane.reveal = Some(index);
        if mods.shift {
            self.extend_dual_selection_to(&path);
        } else if platform_primary_modifier(mods) && self.dual_pane.selected_paths.contains(&path) {
            self.dual_pane
                .selected_paths
                .retain(|selected| selected != &path);
            if self.dual_pane.selected_paths.is_empty() {
                self.dual_pane.selected_path = None;
                self.dual_pane.selection_anchor = None;
            } else {
                if self.dual_pane.selected_path.as_deref() == Some(path.as_str())
                    || self
                        .dual_pane
                        .selected_path
                        .as_ref()
                        .is_none_or(|selected| !self.dual_pane.selected_paths.contains(selected))
                {
                    self.dual_pane.selected_path = self.dual_pane.selected_paths.first().cloned();
                }
                if self.dual_pane.selection_anchor.as_deref() == Some(path.as_str())
                    || self
                        .dual_pane
                        .selection_anchor
                        .as_ref()
                        .is_none_or(|anchor| !self.dual_pane.selected_paths.contains(anchor))
                {
                    self.dual_pane.selection_anchor = self.dual_pane.selected_path.clone();
                }
            }
        } else if platform_primary_modifier(mods) {
            self.dual_pane.selected_paths.push(path.clone());
            self.dual_pane.selected_path = Some(path.clone());
            self.dual_pane.selection_anchor = Some(path);
        } else {
            self.dual_pane.selected_paths.clear();
            self.dual_pane.selected_paths.push(path.clone());
            self.dual_pane.selected_path = Some(path.clone());
            self.dual_pane.selection_anchor = Some(path);
        }
        self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
    }

    fn extend_dual_selection_to(&mut self, path: &str) {
        let anchor = self
            .dual_pane
            .selection_anchor
            .clone()
            .or_else(|| self.dual_pane.selected_path.clone())
            .unwrap_or_else(|| path.to_owned());
        let Some(anchor_index) = self
            .dual_pane
            .items
            .iter()
            .position(|item| item.path == anchor)
        else {
            return;
        };
        self.clear_hover_card();
        let Some(index) = self
            .dual_pane
            .items
            .iter()
            .position(|item| item.path == path)
        else {
            return;
        };
        let start = anchor_index.min(index);
        let end = anchor_index.max(index);
        self.dual_pane.selected_paths = self.dual_pane.items[start..=end]
            .iter()
            .map(|item| item.path.clone())
            .collect();
        self.dual_pane.selection_anchor = Some(anchor);
        self.dual_pane.selected_path = Some(path.to_owned());
    }

    pub(crate) fn move_dual_selection(&mut self, delta: isize, extend: bool) -> bool {
        if self.dual_pane.items.is_empty() {
            return false;
        }
        let current = self.dual_pane.selected_path.as_ref().and_then(|selected| {
            self.dual_pane
                .items
                .iter()
                .position(|item| &item.path == selected)
        });
        let next = match current {
            None if delta < 0 => self.dual_pane.items.len() - 1,
            None => 0,
            Some(index) => index
                .saturating_add_signed(delta)
                .min(self.dual_pane.items.len() - 1),
        };
        self.select_dual_index(next, extend)
    }

    fn select_dual_index(&mut self, index: usize, extend: bool) -> bool {
        let Some(path) = self
            .dual_pane
            .items
            .get(index)
            .map(|item| item.path.clone())
        else {
            return false;
        };
        self.clear_hover_card();
        self.dismiss_background_context_menu();
        self.set_active_pane(ActivePane::Right);
        if extend {
            self.extend_dual_selection_to(&path);
        } else {
            self.dual_pane.selected_path = Some(path.clone());
            self.dual_pane.selection_anchor = Some(path.clone());
            self.dual_pane.selected_paths.clear();
            self.dual_pane.selected_paths.push(path);
        }
        self.dual_pane.reveal = Some(index);
        self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
        true
    }

    pub(crate) fn type_to_select_dual(&mut self, typed: &str) -> bool {
        let now = Instant::now();
        if self
            .typeahead_at
            .is_some_and(|at| at.elapsed() > Duration::from_millis(700))
        {
            self.typeahead.clear();
        }
        self.typeahead_at = Some(now);
        self.typeahead.push_str(&typed.to_lowercase());
        if let Some(index) = self
            .dual_pane
            .items
            .iter()
            .position(|item| item.name.to_lowercase().starts_with(&self.typeahead))
        {
            self.select_dual_index(index, false)
        } else {
            false
        }
    }

    pub(crate) fn select_dual_boundary(&mut self, last: bool, extend: bool) -> bool {
        if self.dual_pane.items.is_empty() {
            return false;
        }
        let index = if last {
            self.dual_pane.items.len() - 1
        } else {
            0
        };
        self.select_dual_index(index, extend)
    }

    pub(crate) fn select_all_dual_items(&mut self) {
        self.clear_hover_card();
        self.set_active_pane(ActivePane::Right);
        self.dual_pane.selected_paths = self
            .dual_pane
            .items
            .iter()
            .map(|item| item.path.clone())
            .collect();
        self.dual_pane.selected_path = self.dual_pane.selected_paths.first().cloned();
        self.dual_pane.selection_anchor = self.dual_pane.selected_path.clone();
        self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
    }

    pub(crate) fn open_selected_dual_item(&mut self) -> bool {
        let Some(path) = self.dual_pane.selected_path.clone() else {
            return false;
        };
        let Some((is_directory, is_symlink)) = self
            .dual_pane
            .items
            .iter()
            .find(|item| item.path == path)
            .map(|item| (item.is_directory, item.is_symlink))
        else {
            return false;
        };
        self.open_dual_item(path, is_directory, is_symlink);
        true
    }

    pub(crate) fn open_dual_item(&mut self, path: String, is_directory: bool, is_symlink: bool) {
        self.set_active_pane(ActivePane::Right);
        let is_app_bundle = self
            .dual_pane
            .items
            .iter()
            .find(|item| item.path == path)
            .is_some_and(|item| item.is_app_bundle);
        if is_app_bundle {
            self.submit_action(FileAction::OpenAppBundle {
                path,
                fixture_only: self.fixture_clipboard_only,
                fixture_failure: self.fixture_native_failure("app-launch"),
            });
        } else if is_directory {
            self.navigate_dual_pane(path, true);
        } else if is_symlink {
            self.action_status = Some("Only regular files can be opened from the browser".into());
        } else {
            self.submit_action(FileAction::Open {
                path,
                fixture_only: self.fixture_clipboard_only,
                fixture_failure: self.fixture_native_failure("file-open"),
            });
        }
    }

    pub(crate) fn refresh_visible_panes_for_paths(&mut self, paths: &[String]) {
        if paths.iter().any(|path| path == &self.current_path) {
            self.start_listing();
        }
        if self.settings.dual_pane_enabled && paths.iter().any(|path| path == &self.dual_pane.path)
        {
            self.start_dual_listing();
        }
    }

    pub(crate) fn set_hidden(&mut self, show: bool) {
        if self.settings.show_hidden_files == show {
            return;
        }
        let home_route = self.is_home();
        self.batch_rename = None;
        self.close_search();
        self.settings.show_hidden_files = show;
        self.persist_settings();
        if !home_route {
            if self.view_mode() == ViewMode::Column {
                self.rebuild_column_view(false);
            }
            self.start_listing();
        }
        self.refresh_dual_pane();
    }

    pub(crate) fn toggle_current_bookmark(&mut self) {
        if self.loading
            || self.listing_error.is_some()
            || !Path::new(&self.current_path).is_absolute()
        {
            self.action_status = Some("The current folder cannot be bookmarked".into());
            return;
        }
        let current_path = self.current_path.clone();
        if self
            .settings
            .bookmarks
            .iter()
            .any(|path| path == &current_path)
        {
            self.settings.bookmarks.retain(|path| path != &current_path);
            self.action_status = Some("Bookmark removed".into());
        } else {
            if self.settings.bookmarks.len() >= MAX_BOOKMARKS {
                self.action_status = Some(format!(
                    "Bookmark limit reached ({MAX_BOOKMARKS}); remove one before adding another"
                ));
                return;
            }
            self.settings.bookmarks.push(current_path);
            self.action_status = Some("Bookmarked current folder".into());
        }
        self.persist_settings();
    }

    pub(crate) fn remove_bookmark(&mut self, path: &str) {
        let previous_len = self.settings.bookmarks.len();
        self.settings.bookmarks.retain(|bookmark| bookmark != path);
        if previous_len == self.settings.bookmarks.len() {
            self.action_status = Some("Bookmark was already removed".into());
            return;
        }
        self.action_status = Some("Bookmark removed".into());
        self.persist_settings();
    }

    pub(crate) fn navigate_bookmark(&mut self, path: String) {
        if !Path::new(&path).is_absolute() {
            self.action_status = Some("Bookmark path is invalid".into());
            return;
        }
        self.navigate(path);
    }

    pub(crate) fn navigate_recent_file(&mut self, path: String) {
        let Some(parent) = Path::new(&path).parent() else {
            self.action_status = Some("Recent file has no containing folder".into());
            return;
        };
        if !Path::new(&path).is_absolute() || !parent.is_absolute() {
            self.action_status = Some("Recent file path is invalid".into());
            return;
        }
        self.navigate(parent.to_string_lossy().into_owned());
    }

    fn record_recent_file(&mut self, path: &str) {
        if !Path::new(path).is_absolute() {
            return;
        }
        self.settings.recent_files.retain(|recent| recent != path);
        self.settings.recent_files.insert(0, path.to_owned());
        self.settings.recent_files.truncate(MAX_RECENT_FILES);
        self.persist_settings();
    }

    pub fn navigate(&mut self, path: String) {
        self.navigate_to(path, true);
    }

    pub(crate) fn navigate_address(&mut self) {
        let input = self.address.text.trim();
        if input.is_empty() {
            return;
        }
        if input == shell_home::HOME_URI {
            self.navigate_home();
            return;
        }
        let requested = PathBuf::from(input);
        let path = if requested.is_absolute() {
            requested
        } else if self.is_home() {
            Path::new(&self.home_folder).join(requested)
        } else {
            Path::new(&self.current_path).join(requested)
        };
        self.navigate(path.to_string_lossy().into_owned());
    }

    fn navigate_to(&mut self, path: String, record_history: bool) {
        self.navigate_to_inner(path, record_history, false);
    }

    fn navigate_to_inner(&mut self, path: String, record_history: bool, keep_columns: bool) {
        self.clear_hover_card();
        self.command_palette.close();
        self.close_search();
        self.archive.close();
        self.close_duplicate_finder();
        if shell_home::is_home_path(&path) {
            self.close_preview_panel();
        }
        self.quicklook.close();
        self.properties.close();
        self.cancel_home_customize();
        let path_changed = path != self.current_path;
        if path_changed {
            self.hover_card.clear_pointer_suppression();
            self.file_scroll.invalidate();
            self.pending_scroll_restore = None;
            self.scroll_save_due = None;
            self.set_active_tab_scroll_position(0.0);
            self.action_status = None;
        }
        self.batch_rename = None;
        if record_history && path_changed {
            self.history.truncate(self.history_index.saturating_add(1));
            self.history.push(path.clone());
            self.history_index = self.history.len() - 1;
        }
        self.current_path = path.clone();
        self.address.text = path.clone();
        self.selected_path = None;
        self.selected_paths.clear();
        self.selection_anchor = None;
        self.selection_focus_path = None;
        self.selection_persist_at = None;
        self.context_menu_path = None;
        self.context_menu_pane = None;
        self.background_context_menu = None;
        self.reveal = None;
        self.settings.startup_path = path.clone();
        if !self.is_home() {
            self.settings.directory_history.push(path);
            let max_history = self.settings.max_directory_history_items.clamp(0, 500) as usize;
            if self.settings.directory_history.len() > max_history {
                let remove = self.settings.directory_history.len() - max_history;
                self.settings.directory_history.drain(0..remove);
            }
        }
        self.persist_settings();
        self.sync_directory_watcher();
        if !keep_columns && self.view_mode() == ViewMode::Column {
            self.rebuild_column_view(false);
        } else if self.is_home() {
            self.cancel_column_listings();
            self.column_view.clear();
        }
        self.start_listing();
        if path_changed {
            self.queue_active_scroll_restore();
        }
        self.trace_fixture_state("state");
    }

    pub(crate) fn back(&mut self) {
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            self.back_dual_pane();
            return;
        }
        if self.history_index == 0 {
            return;
        }
        self.history_index -= 1;
        if let Some(path) = self.history.get(self.history_index).cloned() {
            self.navigate_to(path, false);
        }
    }

    pub(crate) fn forward(&mut self) {
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            self.forward_dual_pane();
            return;
        }
        if self.history_index + 1 >= self.history.len() {
            return;
        }
        self.history_index += 1;
        if let Some(path) = self.history.get(self.history_index).cloned() {
            self.navigate_to(path, false);
        }
    }

    pub(crate) fn up(&mut self) {
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            self.up_dual_pane();
            return;
        }
        if self.is_home() {
            return;
        }
        let Some(parent) = Path::new(&self.current_path).parent() else {
            return;
        };
        let parent = parent.to_string_lossy().into_owned();
        if parent != self.current_path {
            self.navigate(parent);
        }
    }

    fn select(&mut self, index: usize) {
        let Some(item) = self.items.get(index) else {
            return;
        };
        self.set_single_selection(item.path.clone());
        self.reveal = Some(index);
    }

    pub(crate) fn click_item(&mut self, path: String, mods: Mods) {
        self.dismiss_background_context_menu();
        self.set_active_pane(ActivePane::Left);
        if !self.items.iter().any(|item| item.path == path) {
            return;
        }
        if mods.shift {
            self.extend_selection_to(&path);
        } else if platform_primary_modifier(mods) {
            self.toggle_selection(&path);
        } else {
            self.set_single_selection(path);
        }
        self.dismiss_context_menu();
    }

    pub(crate) fn toggle_item_checkbox(&mut self, path: String, pane: ActivePane) {
        self.dismiss_background_context_menu();
        if pane == ActivePane::Right {
            if !self.settings.dual_pane_enabled
                || !self.dual_pane.items.iter().any(|item| item.path == path)
            {
                return;
            }
            self.set_active_pane(ActivePane::Right);
            self.clear_hover_card();
            if self
                .dual_pane
                .selected_paths
                .iter()
                .any(|selected| selected == &path)
            {
                self.dual_pane
                    .selected_paths
                    .retain(|selected| selected != &path);
                if self.dual_pane.selected_paths.is_empty() {
                    self.dual_pane.selected_path = None;
                    self.dual_pane.selection_anchor = None;
                } else {
                    if self.dual_pane.selected_path.as_deref() == Some(path.as_str()) {
                        self.dual_pane.selected_path =
                            self.dual_pane.selected_paths.first().cloned();
                    }
                    if self.dual_pane.selection_anchor.as_deref() == Some(path.as_str()) {
                        self.dual_pane.selection_anchor = self.dual_pane.selected_path.clone();
                    }
                }
            } else {
                self.dual_pane.selected_paths.push(path.clone());
                self.dual_pane.selected_paths = self
                    .dual_pane
                    .items
                    .iter()
                    .filter(|item| self.dual_pane.selected_paths.contains(&item.path))
                    .map(|item| item.path.clone())
                    .collect();
                self.dual_pane.selected_path = Some(path.clone());
                self.dual_pane.selection_anchor = Some(path);
            }
            self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
        } else {
            if !self.items.iter().any(|item| item.path == path) {
                return;
            }
            self.set_active_pane(ActivePane::Left);
            self.toggle_selection(&path);
        }
        self.dismiss_context_menu();
    }

    fn set_single_selection(&mut self, path: String) {
        self.clear_hover_card();
        self.selected_paths.clear();
        self.selected_paths.push(path.clone());
        self.selected_path = Some(path.clone());
        self.selection_anchor = Some(path.clone());
        self.selection_focus_path = Some(path);
        self.store_active_selection();
        self.schedule_selection_persist();
    }

    fn set_single_selection_for_pane(&mut self, pane: ActivePane, path: String) {
        match pane {
            ActivePane::Left => self.set_single_selection(path),
            ActivePane::Right => {
                self.clear_hover_card();
                self.dual_pane.selected_paths.clear();
                self.dual_pane.selected_paths.push(path.clone());
                self.dual_pane.selected_path = Some(path.clone());
                self.dual_pane.selection_anchor = Some(path);
                self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
            }
        }
    }

    fn finish_default_create(&mut self, pending: &PendingDefaultCreate, tx: &mut Tx) {
        self.pending_default_create = None;
        if self.active_tab_id != pending.tab_id || self.pane_path(pending.pane) != pending.parent {
            return;
        }
        let name = pending.name();
        let path = Path::new(&pending.parent)
            .join(&name)
            .to_string_lossy()
            .into_owned();
        self.set_single_selection_for_pane(pending.pane, path.clone());
        let active_pane = if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        };
        if active_pane != pending.pane || self.name_action.is_some() {
            return;
        }
        self.name_input = TextEdit::new(name.clone());
        let selection_end = match pending.kind {
            DefaultCreateKind::File => name.strip_suffix(".txt").map_or(name.len(), str::len),
            DefaultCreateKind::Folder => name.len(),
        };
        self.name_input.set_selection(0, selection_end);
        self.name_action = Some(NameAction::Rename { path });
        tx.focus_when_shown("file-action-name", true);
    }

    fn finish_rename_after_success(&mut self, path: &str, new_name: &str) {
        if matches!(
            self.name_action.as_ref(),
            Some(NameAction::Rename { path: editing }) if editing == path
        ) {
            self.name_action = None;
        }
        let Some(parent) = Path::new(path).parent() else {
            return;
        };
        let new_path = parent.join(new_name).to_string_lossy().into_owned();
        if self.selected_path.as_deref() == Some(path) {
            self.replace_selection_path(ActivePane::Left, path, new_path.clone());
        }
        if self.dual_pane.selected_path.as_deref() == Some(path) {
            self.replace_selection_path(ActivePane::Right, path, new_path);
        }
    }

    fn replace_selection_path(&mut self, pane: ActivePane, old_path: &str, new_path: String) {
        match pane {
            ActivePane::Left => {
                if self.selected_path.as_deref() != Some(old_path) {
                    return;
                }
                self.selected_path = Some(new_path.clone());
                for selected in &mut self.selected_paths {
                    if selected == old_path {
                        *selected = new_path.clone();
                    }
                }
                if self.selection_anchor.as_deref() == Some(old_path) {
                    self.selection_anchor = Some(new_path.clone());
                }
                if self.selection_focus_path.as_deref() == Some(old_path) {
                    self.selection_focus_path = Some(new_path);
                }
                self.store_active_selection();
                self.schedule_selection_persist();
            }
            ActivePane::Right => {
                if self.dual_pane.selected_path.as_deref() != Some(old_path) {
                    return;
                }
                self.dual_pane.selected_path = Some(new_path.clone());
                for selected in &mut self.dual_pane.selected_paths {
                    if selected == old_path {
                        *selected = new_path.clone();
                    }
                }
                if self.dual_pane.selection_anchor.as_deref() == Some(old_path) {
                    self.dual_pane.selection_anchor = Some(new_path);
                }
                self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);
            }
        }
    }

    pub(crate) fn select_context_item(&mut self, path: String) {
        if !self.selected_paths.contains(&path) {
            self.set_single_selection(path);
            return;
        }
        self.selected_path = Some(path.clone());
        self.selection_anchor = Some(path.clone());
        self.selection_focus_path = Some(path);
        self.order_selection_by_listing();
        self.store_active_selection();
        self.schedule_selection_persist();
    }

    fn toggle_selection(&mut self, path: &str) {
        self.clear_hover_card();
        if self.selected_paths.iter().any(|selected| selected == path) {
            self.selected_paths.retain(|selected| selected != path);
            if self.selected_paths.is_empty() {
                self.selected_path = None;
                self.selection_anchor = None;
                self.selection_focus_path = None;
            } else {
                if self.selected_path.as_deref() == Some(path) {
                    let replacement = self.selected_paths[0].clone();
                    self.selected_path = Some(replacement.clone());
                    self.selection_anchor = Some(replacement.clone());
                    self.selection_focus_path = Some(replacement);
                } else if self.selection_focus_path.as_deref() == Some(path) {
                    self.selection_focus_path = self.selected_path.clone();
                }
                if self
                    .selection_anchor
                    .as_ref()
                    .is_some_and(|anchor| !self.selected_paths.contains(anchor))
                {
                    self.selection_anchor = self.selected_path.clone();
                }
            }
        } else {
            self.selected_paths.push(path.to_owned());
            self.order_selection_by_listing();
            if self.selected_path.is_none() {
                self.selected_path = Some(path.to_owned());
                self.selection_anchor = Some(path.to_owned());
            }
            self.selection_focus_path = Some(path.to_owned());
        }
        self.store_active_selection();
        self.schedule_selection_persist();
    }

    fn extend_selection_to(&mut self, path: &str) {
        let Some(target_index) = self.items.iter().position(|item| item.path == path) else {
            return;
        };
        self.clear_hover_card();
        let anchor_path = self
            .selection_anchor
            .as_deref()
            .or(self.selected_path.as_deref())
            .unwrap_or(path);
        let anchor_index = self
            .items
            .iter()
            .position(|item| item.path == anchor_path)
            .unwrap_or(target_index);
        let (first, last) = (
            anchor_index.min(target_index),
            anchor_index.max(target_index),
        );
        let anchor = self.items[anchor_index].path.clone();
        self.selected_paths = self.items[first..=last]
            .iter()
            .map(|item| item.path.clone())
            .collect();
        self.selected_path = Some(anchor.clone());
        self.selection_anchor = Some(anchor);
        self.selection_focus_path = Some(path.to_owned());
        self.order_selection_by_listing();
        self.store_active_selection();
        self.schedule_selection_persist();
    }

    pub(crate) fn select_all(&mut self) {
        if self.items.is_empty() {
            return;
        }
        self.clear_hover_card();
        let primary = self
            .selected_path
            .as_ref()
            .filter(|path| self.items.iter().any(|item| &item.path == *path))
            .cloned()
            .unwrap_or_else(|| self.items[0].path.clone());
        self.selected_paths = self.items.iter().map(|item| item.path.clone()).collect();
        self.selected_path = Some(primary.clone());
        self.selection_anchor = Some(primary.clone());
        self.selection_focus_path = Some(primary);
        self.order_selection_by_listing();
        self.store_active_selection();
        self.schedule_selection_persist();
    }

    fn select_index(&mut self, index: usize, extend: bool) {
        let Some(path) = self.items.get(index).map(|item| item.path.clone()) else {
            return;
        };
        if extend {
            self.extend_selection_to(&path);
            self.reveal = Some(index);
        } else {
            self.set_single_selection(path);
            self.reveal = Some(index);
        }
    }

    fn order_selection_by_listing(&mut self) {
        let selected: HashSet<_> = self.selected_paths.drain(..).collect();
        let mut ordered: Vec<String> = self
            .items
            .iter()
            .filter(|item| selected.contains(&item.path))
            .map(|item| item.path.clone())
            .collect();
        if let Some(primary) = self.selected_path.as_ref()
            && let Some(index) = ordered.iter().position(|path| path == primary)
        {
            let primary = ordered.remove(index);
            ordered.insert(0, primary);
        }
        self.selected_paths = ordered;
    }

    fn store_active_selection(&mut self) {
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == self.active_tab_id)
        {
            tab.selected_path = self.selected_path.clone();
            tab.selected_paths = self.selected_paths.clone();
        }
    }

    fn schedule_selection_persist(&mut self) {
        self.selection_persist_at = Some(Instant::now());
    }

    pub(crate) fn open_selected(&mut self) -> bool {
        self.dismiss_context_menu();
        let Some(selected) = self.selected_path.as_deref() else {
            return false;
        };
        let Some(item) = self.items.iter().find(|item| item.path == selected) else {
            return false;
        };
        let path = item.path.clone();
        let is_directory = item.is_directory;
        let is_symlink = item.is_symlink;
        self.open_item(path, is_directory, is_symlink);
        true
    }

    pub(crate) fn open_item(&mut self, path: String, is_directory: bool, is_symlink: bool) {
        let is_app_bundle = self
            .items
            .iter()
            .find(|item| item.path == path)
            .is_some_and(|item| item.is_app_bundle);
        if is_app_bundle {
            self.submit_action(FileAction::OpenAppBundle {
                path,
                fixture_only: self.fixture_clipboard_only,
                fixture_failure: self.fixture_native_failure("app-launch"),
            });
        } else if is_directory {
            self.navigate(path);
        } else if is_symlink {
            self.action_status = Some("Only regular files can be opened from the browser".into());
        } else {
            self.submit_action(FileAction::Open {
                path,
                fixture_only: self.fixture_clipboard_only,
                fixture_failure: self.fixture_native_failure("file-open"),
            });
        }
    }

    fn fixture_native_failure(&self, action: &str) -> Option<String> {
        (self.fixture_clipboard_only && self.fixture_native_action_error.as_deref() == Some(action))
            .then(|| format!("injected {action} failure"))
    }

    pub(crate) fn open_search(&mut self) {
        if shell_home::is_home_path(self.active_pane_path()) {
            self.action_status = Some("Open a folder before searching".into());
            return;
        }
        self.open_search_for_scope(false);
    }

    pub(crate) fn open_global_search(&mut self) {
        self.open_search_for_scope(true);
    }

    fn open_search_for_scope(&mut self, is_global: bool) {
        self.batch_rename = None;
        self.close_duplicate_finder();
        self.close_preview_panel();
        self.properties.close();
        self.set_global_search(is_global);
        self.search.open();
    }

    pub(crate) fn open_command_palette(&mut self, tx: &mut Tx) {
        self.action_overflow_open = false;
        shell_command_palette::open(self, tx);
    }

    pub(crate) fn close_search(&mut self) {
        self.search.close();
    }

    pub(crate) fn open_preview_for(&mut self, file_path: String) {
        if !self.preview.panel_supported_at_current_width() {
            return;
        }
        let pane = self.preview_pane();
        if shell_home::is_home_path(self.pane_path(pane))
            || self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.archive.busy
            || self.recovery_busy()
        {
            return;
        }
        let [selected_path] = self.pane_selection(pane) else {
            return;
        };
        if selected_path != &file_path {
            return;
        }
        let Some((owner_path, kind)) = self
            .pane_items(pane)
            .iter()
            .find(|item| item.path == file_path)
            .filter(|item| !item.is_directory && !item.is_symlink && !item.is_broken_symlink)
            .map(|item| {
                (
                    self.pane_path(pane).to_owned(),
                    shell_preview::classify_file(&item.name, &item.extension),
                )
            })
        else {
            return;
        };
        self.dismiss_context_menu();
        self.close_search();
        self.close_duplicate_finder();
        self.archive.close();
        self.properties.close();
        self.recovery_open = false;
        self.theme_picker_open = false;
        self.load_preview_target(file_path, owner_path, pane, kind);
    }

    pub(crate) fn toggle_preview_panel(&mut self) {
        if self.preview.open {
            self.close_preview_panel();
            return;
        }
        if !self.preview.panel_supported_at_current_width() {
            return;
        }
        if shell_home::is_home_path(self.active_pane_path())
            || self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.archive.busy
            || self.recovery_busy()
        {
            return;
        }
        self.dismiss_context_menu();
        self.close_search();
        self.close_duplicate_finder();
        self.archive.close();
        self.properties.close();
        self.recovery_open = false;
        self.theme_picker_open = false;
        let pane = self.preview_pane();
        self.preview.show_empty_selection(
            self.pane_path(pane).to_owned(),
            self.active_tab_id.clone(),
            pane,
        );
        self.sync_preview_to_selection();
    }

    fn preview_pane(&self) -> ActivePane {
        if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        }
    }

    fn sync_preview_to_selection(&mut self) -> bool {
        if !self.preview.open {
            return false;
        }
        let pane = self.preview_pane();
        let owner_path = self.pane_path(pane).to_owned();
        let tab_id = self.active_tab_id.clone();
        let [file_path] = self.pane_selection(pane) else {
            let changed = self.preview.show_empty_selection(owner_path, tab_id, pane);
            #[cfg(target_os = "macos")]
            let watcher_changed = self.sync_preview_file_watcher();
            #[cfg(not(target_os = "macos"))]
            let watcher_changed = false;
            return changed || watcher_changed;
        };
        let target = self
            .pane_items(pane)
            .iter()
            .find(|item| item.path == *file_path)
            .filter(|item| !item.is_directory && !item.is_symlink && !item.is_broken_symlink)
            .map(|item| {
                (
                    item.path.clone(),
                    shell_preview::classify_file(&item.name, &item.extension),
                )
            });
        let Some((file_path, kind)) = target else {
            let changed = self.preview.show_empty_selection(owner_path, tab_id, pane);
            #[cfg(target_os = "macos")]
            let watcher_changed = self.sync_preview_file_watcher();
            #[cfg(not(target_os = "macos"))]
            let watcher_changed = false;
            return changed || watcher_changed;
        };
        if self
            .preview
            .matches_target(&file_path, &owner_path, &tab_id, kind)
        {
            self.preview.set_owner_pane(pane);
            return false;
        }
        self.load_preview_target(file_path, owner_path, pane, kind)
    }

    fn load_preview_target(
        &mut self,
        file_path: String,
        owner_path: String,
        pane: ActivePane,
        kind: Option<shell_preview::PreviewKind>,
    ) -> bool {
        let tab_id = self.active_tab_id.clone();
        if self
            .preview
            .matches_target(&file_path, &owner_path, &tab_id, kind)
        {
            self.preview.set_owner_pane(pane);
            return false;
        }
        self.preview.open(
            shell_preview::PreviewRequest {
                file_path,
                owner_path,
                tab_id,
                owner_pane: pane,
                kind,
                text_read_limit_bytes: shell_preview::PREVIEW_TEXT_READ_LIMIT_BYTES,
                max_image_bytes: shell_preview::preview_limit_bytes(
                    self.settings.max_preview_size_mb,
                ),
                media_autoplay: self.settings.auto_play_videos
                    && kind == Some(shell_preview::PreviewKind::Video),
            },
            self.waker.clone(),
        );
        #[cfg(target_os = "macos")]
        let _ = self.sync_preview_file_watcher();
        true
    }

    pub(crate) fn close_preview_panel(&mut self) {
        self.preview.close();
        self.release_right_preview_watcher();
        #[cfg(target_os = "macos")]
        {
            if let Some(lifecycle) = self.lifecycle.clone() {
                self.unwatch_preview_file(&lifecycle);
            } else {
                self.preview_watch_path = None;
                self.preview_watch_needs_rearm = false;
            }
        }
    }

    pub(crate) fn toggle_quicklook_for_selected(&mut self, tx: &mut Tx) {
        if self.quicklook.open {
            self.close_quicklook(tx);
            return;
        }
        self.open_quicklook_for_selected(tx);
    }

    pub(crate) fn open_quicklook_for_selected(&mut self, tx: &mut Tx) {
        let pane = if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        };
        let [file_path] = self.pane_selection(pane) else {
            return;
        };
        self.open_quicklook_for_path(file_path.clone(), pane, tx);
    }

    pub(crate) fn open_quicklook_for_context(&mut self, tx: &mut Tx) {
        let Some(file_path) = self.context_menu_path.clone() else {
            return;
        };
        let pane = self.context_menu_pane.unwrap_or({
            if self.settings.dual_pane_enabled {
                self.settings.active_pane
            } else {
                ActivePane::Left
            }
        });
        self.open_quicklook_for_path(file_path, pane, tx);
    }

    fn open_quicklook_for_path(&mut self, file_path: String, pane: ActivePane, tx: &mut Tx) {
        if (pane == ActivePane::Right && !self.settings.dual_pane_enabled)
            || shell_home::is_home_path(self.pane_path(pane))
            || self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.archive.busy
            || self.recovery_busy()
            || self.settings_panel_open
        {
            return;
        }
        let Some((origin, file)) = self
            .pane_items(pane)
            .iter()
            .find(|item| item.path == file_path)
            .filter(|item| !item.is_directory && !item.is_symlink && !item.is_broken_symlink)
            .map(|item| {
                (
                    QuickLookOrigin {
                        pane,
                        tab_id: self.active_tab_id.clone(),
                        file_path: item.path.clone(),
                    },
                    QuickLookFileMetadata {
                        name: item.name.clone(),
                        size: item.size,
                        modified: item.modified,
                        kind: shell_preview::classify_file(&item.name, &item.extension),
                    },
                )
            })
        else {
            return;
        };
        let context = QuickLookContext {
            origin,
            owner_path: self.pane_path(pane).to_owned(),
            selection_snapshot: self.pane_selection(pane).to_vec(),
        };
        let media_autoplay = self.settings.auto_play_videos
            && matches!(
                file.kind,
                Some(shell_preview::PreviewKind::Audio | shell_preview::PreviewKind::Video)
            );

        self.set_active_pane(pane);
        self.dismiss_context_menu();
        self.command_palette.close();
        self.close_search();
        self.close_duplicate_finder();
        self.archive.close();
        self.properties.close();
        self.recovery_open = false;
        self.theme_picker_open = false;
        self.quicklook.open(
            context,
            file,
            shell_preview::preview_limit_bytes(self.settings.max_preview_size_mb),
            media_autoplay,
            self.waker.clone(),
        );
        tx.focus_when_shown("quicklook-close", true);
    }

    pub(crate) fn close_quicklook(&mut self, tx: &mut Tx) {
        let Some(origin) = self.quicklook.close() else {
            return;
        };
        if origin.tab_id != self.active_tab_id
            || origin.pane
                != if self.settings.dual_pane_enabled {
                    self.settings.active_pane
                } else {
                    ActivePane::Left
                }
        {
            return;
        }
        let key = quicklook_origin_focus_key(self, &origin).unwrap_or_else(|| {
            if origin.pane == ActivePane::Right {
                "dual-pane-right-list".into()
            } else {
                "file-more-actions".into()
            }
        });
        tx.focus(&key, true);
    }

    pub(crate) fn open_preview_document(&mut self, displayed_path: &str) {
        let pane = self.preview.owner_pane();
        if !self.preview.open
            || self.preview.file_path != displayed_path
            || self.preview.owner_path() != self.pane_path(pane)
            || !self
                .pane_items(pane)
                .iter()
                .any(|item| item.path == displayed_path && !item.is_directory && !item.is_symlink)
        {
            return;
        }
        self.submit_action(FileAction::Open {
            path: displayed_path.to_owned(),
            fixture_only: self.fixture_clipboard_only,
            fixture_failure: self.fixture_native_failure("file-open"),
        });
    }

    pub(crate) fn open_quicklook_file(&mut self, tx: &mut Tx) {
        let Some(origin) = self.quicklook.origin().cloned() else {
            return;
        };
        let Some(item) = self
            .pane_items(origin.pane)
            .iter()
            .find(|item| item.path == origin.file_path)
            .filter(|item| !item.is_directory && !item.is_symlink && !item.is_broken_symlink)
        else {
            self.close_quicklook(tx);
            return;
        };
        let (path, is_directory, is_symlink) = (
            item.path.clone(),
            item.is_directory,
            item.is_symlink || item.is_broken_symlink,
        );
        let pane = origin.pane;
        self.close_quicklook(tx);
        match pane {
            ActivePane::Left => self.open_item(path, is_directory, is_symlink),
            ActivePane::Right => self.open_dual_item(path, is_directory, is_symlink),
        }
    }

    fn refresh_preview_after_listing(&mut self, listing_pane: ActivePane, listing_path: &str) {
        if !self.preview.open || self.preview.file_path.is_empty() {
            return;
        }
        if self.preview.owner_pane() != listing_pane {
            return;
        }
        let pane = listing_pane;
        if self.preview.owner_path() != self.pane_path(pane)
            || self.preview.owner_path() != listing_path
        {
            return;
        }
        let file_path = self.preview.file_path.clone();
        let pane_selection = self.pane_selection(pane);
        if pane_selection.len() != 1 || pane_selection[0] != file_path {
            self.sync_preview_to_selection();
            return;
        }
        let owner_path = self.preview.owner_path().to_owned();
        let Some((name, extension, is_directory, is_symlink, is_broken_symlink)) = self
            .pane_items(pane)
            .iter()
            .find(|item| item.path == file_path)
            .map(|item| {
                (
                    item.name.clone(),
                    item.extension.clone(),
                    item.is_directory,
                    item.is_symlink,
                    item.is_broken_symlink,
                )
            })
        else {
            self.sync_preview_to_selection();
            return;
        };
        if is_directory || is_symlink || is_broken_symlink {
            self.sync_preview_to_selection();
            return;
        }

        let kind = shell_preview::classify_file(&name, &extension);
        match (self.preview.kind, kind) {
            (Some(previous), Some(kind)) => {
                if previous != kind {
                    self.load_preview_target(file_path, owner_path, pane, Some(kind));
                    return;
                }
                #[cfg(target_os = "macos")]
                if self.preview_watch_path.as_deref() == Some(file_path.as_str()) {
                    self.preview_watch_needs_rearm = true;
                }
                self.preview.refresh(kind, self.waker.clone());
            }
            (None, None) => self.preview.validate_regular_target(self.waker.clone()),
            (_, kind) => {
                self.load_preview_target(file_path, owner_path, pane, kind);
            }
        }
    }

    pub(crate) fn open_duplicate_finder(&mut self) {
        if self.is_home() {
            self.action_status = Some("Open a folder before scanning for duplicates".into());
            return;
        }
        if self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.archive.busy
            || self.recovery_busy()
        {
            return;
        }
        self.dismiss_context_menu();
        self.close_search();
        self.archive.close();
        self.close_preview_panel();
        self.properties.close();
        self.recovery_open = false;
        self.theme_picker_open = false;
        self.duplicates.open_for(
            self.current_path.clone(),
            self.active_tab_id.clone(),
            self.window_key.clone(),
            self.waker.clone(),
        );
    }

    pub(crate) fn window_key(&self) -> &str {
        &self.window_key
    }

    pub(crate) fn fixture_paste_text(&mut self, field: &str, text: &str) -> bool {
        let edit = match field {
            "address" => &mut self.address,
            "command-palette-search" if self.command_palette.open => {
                &mut self.command_palette.query
            }
            _ => return false,
        };
        edit.replace_text("");
        let _ = edit.paste(text);
        true
    }

    pub(crate) fn window_focus_changed(&mut self, focused: bool) {
        self.window_focused = focused;
        if !focused {
            self.clear_hover_card();
            self.hover_card.clear_pointer_suppression();
        }
        if self.native_window_fixture.is_some() {
            self.fixture_focused = focused;
            self.trace_fixture_state("focus");
        }
        let _ = self.sync_inspector_checksum();
    }

    pub(crate) fn trace_fixture_state(&self, event: &str) {
        if let Some(fixture) = &self.native_window_fixture {
            fixture.trace_state(event, self);
        }
    }

    pub(crate) fn open_new_window(&mut self) {
        self.persist_settings();
        let mut config = self.window_config.clone();
        config.window_key = shell_windows::next_window_key();
        let (mut settings, mut home_settings) = self.profile_writes.snapshot();
        shell_windows::merge_settings_changes(
            &mut settings,
            &self.settings_baseline,
            &self.settings,
        );
        shell_windows::merge_home_settings_changes(
            &mut home_settings,
            &self.home_settings_baseline,
            &self.home_settings,
        );
        shell_windows::copy_workspace(&mut settings, &self.settings);
        settings.startup_path = self.current_path.clone();
        config.settings = settings;
        config.home_settings = home_settings;
        config.startup_path = self.current_path.clone();

        let key = config.window_key.clone();
        let fixture = config.native_window_fixture.clone();
        let app = make_app(config, false);
        shell_windows::open_window(key, app, fixture);
    }

    pub(crate) fn close_duplicate_finder(&mut self) {
        self.duplicates.close();
    }

    pub(crate) fn cancel_duplicate_scan(&mut self) {
        self.duplicates.cancel();
    }

    pub(crate) fn toggle_duplicate_include_hidden(&mut self) {
        self.duplicates.toggle_include_hidden_draft();
    }

    pub(crate) fn toggle_duplicate_group(&mut self, index: usize) {
        self.duplicates.toggle_group_selection(index);
    }

    pub(crate) fn select_all_duplicate_groups(&mut self) {
        self.duplicates.select_all_groups();
    }

    pub(crate) fn clear_duplicate_group_selection(&mut self) {
        self.duplicates.clear_group_selection();
    }

    pub(crate) fn copy_duplicate_report(&mut self) {
        self.duplicates
            .copy_duplicate_report(self.fixture_clipboard_only);
    }

    pub(crate) fn begin_trash_selected_duplicates(&mut self) {
        if self.action_busy()
            || self.delete.busy
            || self.delete.prompt.is_some()
            || self.conflict_prompt.is_some()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
        {
            return;
        }
        let backend = match &self.delete_backend {
            DeleteBackend::System => DuplicateTrashBackend::System,
            DeleteBackend::Fixture(_) => {
                let Some(root) = self.fixture_delete_root.clone() else {
                    self.duplicates.error =
                        Some("Isolated duplicate Trash is unavailable in this fixture".into());
                    self.duplicates.status = "Duplicate Trash is unavailable.".into();
                    return;
                };
                DuplicateTrashBackend::Fixture { root }
            }
            DeleteBackend::Disabled(reason) => {
                self.duplicates.error = Some(reason.clone());
                self.duplicates.status = "Duplicate Trash is unavailable.".into();
                return;
            }
        };
        self.duplicates.begin_trash_selected_duplicates(backend);
    }

    pub(crate) fn confirm_trash_selected_duplicates(&mut self) {
        let was_busy = self.duplicates.trash_busy;
        let count = self.duplicates.selected_duplicate_file_count();
        self.duplicates.confirm_trash_selected_duplicates();
        if !was_busy && self.duplicates.trash_busy {
            self.duplicate_trash_queue_id = Some(self.start_operation_queue_owner(
                OperationKind::Delete,
                format!(
                    "Move {count} duplicate file{} to Trash",
                    if count == 1 { "" } else { "s" }
                ),
                count as u64,
                false,
            ));
        }
    }

    pub(crate) fn cancel_trash_selected_duplicates(&mut self) {
        self.duplicates.cancel_trash_selected_duplicates();
    }

    pub(crate) fn rescan_duplicates(&mut self) {
        if self.is_home() || self.duplicates.action_busy() {
            return;
        }
        self.duplicates.rescan(
            self.current_path.clone(),
            self.active_tab_id.clone(),
            self.waker.clone(),
        );
    }

    pub(crate) fn navigate_duplicate_parent(&mut self, file_path: String) {
        let Some(parent) = Path::new(&file_path).parent() else {
            self.action_status = Some("Duplicate item has no containing folder".into());
            return;
        };
        if !Path::new(&file_path).is_absolute() || !parent.is_absolute() {
            self.action_status = Some("Duplicate item path is invalid".into());
            return;
        }
        self.close_duplicate_finder();
        self.navigate(parent.to_string_lossy().into_owned());
    }

    pub(crate) fn selected_archive_is_extractable(&self) -> bool {
        let [selected_path] = self.active_pane_selection() else {
            return false;
        };
        self.active_pane_items()
            .iter()
            .find(|item| item.path == *selected_path)
            .is_some_and(|item| {
                !item.is_directory
                    && !item.is_symlink
                    && !item.is_broken_symlink
                    && crate::shell_archive::ArchiveFormat::is_extractable_archive_path(&item.path)
            })
    }

    pub(crate) fn open_archive_for_selected(&mut self) {
        let owner_path = self.active_pane_path().to_owned();
        if shell_home::is_home_path(&owner_path)
            || self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.archive.busy
        {
            return;
        }
        let selection = self.active_pane_selection().to_vec();
        if selection.is_empty() {
            return;
        }
        let mut seen = HashSet::new();
        let mut sources = Vec::with_capacity(selection.len());
        let mut selected_archive = None;
        for path in selection {
            if !seen.insert(path.clone()) {
                continue;
            }
            let Some(item) = self
                .active_pane_items()
                .iter()
                .find(|item| item.path == path)
            else {
                self.action_status =
                    Some("Archive selection changed; select the items again".into());
                return;
            };
            if item.is_symlink || item.is_broken_symlink {
                self.action_status =
                    Some("Archive actions require regular files or folders".into());
                return;
            }
            sources.push(item.path.clone());
            if sources.len() == 1
                && !item.is_directory
                && crate::shell_archive::ArchiveFormat::is_extractable_archive_path(&item.path)
            {
                selected_archive = Some(item.path.clone());
            } else {
                selected_archive = None;
            }
        }
        if sources.is_empty() {
            return;
        }
        let archive_to_browse = (sources.len() == 1).then_some(selected_archive).flatten();
        self.dismiss_context_menu();
        self.close_search();
        self.close_duplicate_finder();
        self.close_preview_panel();
        self.properties.close();
        self.recovery_open = false;
        if let Some(path) = archive_to_browse {
            self.archive.open_existing(
                path,
                owner_path,
                self.active_tab_id.clone(),
                self.waker.clone(),
            );
        } else {
            self.archive
                .open_create(sources, owner_path, self.active_tab_id.clone());
        }
    }

    pub(crate) fn submit_archive_create(&mut self) {
        let was_busy = self.archive.busy;
        self.archive.submit_create(self.waker.clone());
        if !was_busy && self.archive.busy {
            let name = self.archive.name_input.text.trim().to_owned();
            self.archive_queue_id = Some(self.start_operation_queue_owner(
                OperationKind::Compress,
                if name.is_empty() {
                    "Create archive".into()
                } else {
                    format!("Create {name}")
                },
                0,
                true,
            ));
            self.archive_queue_operation_id = self.archive.operation_id().map(str::to_owned);
        }
    }

    pub(crate) fn submit_archive_extract(&mut self) {
        let was_busy = self.archive.busy;
        let mut fixture_timing = crate::shell_archive::ArchiveFixtureTiming::default();
        if self.fixture_clipboard_only {
            fixture_timing.completion_delay_ms =
                std::env::var("IYERIS_FIXTURE_ARCHIVE_COMPLETION_DELAY_MS")
                    .ok()
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or_default()
                    .min(5_000);
            let current = std::env::var("IYERIS_FIXTURE_ARCHIVE_PROGRESS_BARRIER_CURRENT")
                .ok()
                .and_then(|value| value.parse::<u64>().ok());
            let delay_ms = std::env::var("IYERIS_FIXTURE_ARCHIVE_PROGRESS_BARRIER_MS")
                .ok()
                .and_then(|value| value.parse::<u64>().ok());
            let early_member = std::env::var("IYERIS_FIXTURE_ARCHIVE_PROGRESS_EARLY_MEMBER").ok();
            let late_member = std::env::var("IYERIS_FIXTURE_ARCHIVE_PROGRESS_LATE_MEMBER").ok();
            let fixture_root = self.fixture_git_root.as_ref();
            let destination = self.archive.destination_path();
            if let (
                Some(current),
                Some(delay_ms),
                Some(early_member),
                Some(late_member),
                Some(fixture_root),
                Some(destination),
            ) = (
                current,
                delay_ms,
                early_member,
                late_member,
                fixture_root,
                destination,
            ) {
                let valid_member_name = |name: &str| {
                    !name.is_empty()
                        && name.len() <= 255
                        && !name.contains('/')
                        && !name.contains('\\')
                        && Path::new(name)
                            .file_name()
                            .is_some_and(|file_name| file_name.to_string_lossy() == name)
                };
                if (1..=10_000).contains(&current)
                    && (1..=5_000).contains(&delay_ms)
                    && valid_member_name(&early_member)
                    && valid_member_name(&late_member)
                {
                    fixture_timing.progress_barrier =
                        Some(crate::shell_archive::ArchiveProgressBarrier {
                            current,
                            delay_ms,
                            snapshot: Some(crate::shell_archive::ArchiveProgressBarrierSnapshot {
                                output_path: fixture_root.join("archive-progress-barrier.json"),
                                early_member_path: destination.join(early_member),
                                late_member_path: destination.join(late_member),
                            }),
                        });
                }
            }
        }
        self.archive
            .submit_extract(self.waker.clone(), fixture_timing);
        if !was_busy && self.archive.busy {
            let name = Path::new(self.archive.destination_input.text.trim())
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "archive contents".into());
            self.archive_queue_id = Some(self.start_operation_queue_owner(
                OperationKind::Extract,
                format!("Extract {name}"),
                0,
                true,
            ));
            self.archive_queue_operation_id = self.archive.operation_id().map(str::to_owned);
        }
    }

    pub(crate) fn open_archive_parent_picker(&mut self) {
        if !self.archive.open
            || self.archive.mode != crate::shell_archive::ArchiveMode::Browse
            || self.archive.busy
            || self.destination_picker.open
        {
            return;
        }
        let current_parent = self.archive.destination_parent.text.trim();
        let initial_path = if Path::new(current_parent).is_absolute() {
            current_parent.to_owned()
        } else {
            self.active_pane_path().to_owned()
        };
        self.destination_picker
            .open_for_archive_parent(initial_path, self.waker.clone());
    }

    pub(crate) fn submit_archive_list(&mut self) {
        self.archive.submit_list(self.waker.clone());
    }

    pub(crate) fn cancel_archive_operation(&mut self) {
        if let Some(queue_id) = self.archive_queue_id.as_deref() {
            self.operation_queue.mark_cancelling(queue_id);
        }
        self.archive.cancel();
    }

    pub(crate) fn close_archive_panel(&mut self) {
        self.archive.close();
    }

    pub(crate) fn open_properties(&mut self, item_path: String) {
        let pane = if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        };
        let [selected_path] = self.pane_selection(pane) else {
            return;
        };
        let listing_revision = match pane {
            ActivePane::Left => self.list_version,
            ActivePane::Right => self.dual_pane.list_version,
        };
        if shell_home::is_home_path(self.pane_path(pane))
            || self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || selected_path != &item_path
            || !self
                .pane_items(pane)
                .iter()
                .any(|item| item.path == item_path)
        {
            return;
        }
        self.dismiss_context_menu();
        self.archive.close();
        self.close_duplicate_finder();
        self.close_preview_panel();
        self.recovery_open = false;
        self.properties.open(
            item_path,
            self.pane_path(pane).to_owned(),
            self.active_tab_id.clone(),
            PropertiesOwner {
                pane,
                listing_revision,
            },
            self.settings.default_checksum_algorithm,
            self.waker.clone(),
        );
    }

    pub(crate) fn set_permission_octal(&mut self, value: String) {
        self.sync_permission_editor_target();
        self.permission_editor.set_octal(value);
    }

    pub(crate) fn set_permission_bit(&mut self, bit: u32, enabled: bool) {
        self.sync_permission_editor_target();
        self.permission_editor.set_bit(bit, enabled);
    }

    pub(crate) fn set_permission_attribute(
        &mut self,
        attribute: PermissionAttribute,
        enabled: bool,
    ) {
        self.sync_permission_editor_target();
        self.permission_editor.set_attribute(attribute, enabled);
    }

    pub(crate) fn apply_permission_changes(&mut self) {
        self.sync_permission_editor_target();
        self.permission_editor.apply();
    }

    pub(crate) fn cancel_permission_changes(&mut self) {
        self.sync_permission_editor_target();
        self.permission_editor.cancel_changes();
    }

    pub(crate) fn calculate_property_checksum(&mut self) {
        let was_loading = self.properties.checksum_loading;
        self.properties.calculate_checksum(self.waker.clone());
        if !was_loading
            && self.properties.checksum_loading
            && let Some(operation_id) = self.properties.checksum_operation_id().map(str::to_owned)
        {
            let name = checksum_operation_name(
                &self.properties.checksum_algorithm,
                &self.properties.item_path,
            );
            self.properties_checksum_operation_id = Some(operation_id);
            self.properties_checksum_queue_id =
                Some(self.start_operation_queue_owner(OperationKind::Checksum, name, 0, true));
        }
    }

    pub(crate) fn cancel_property_checksum(&mut self) {
        self.properties.cancel_checksum();
    }

    pub(crate) fn select_inspector_checksum_algorithm(&mut self, algorithm: &str) {
        self.inspector_checksum.set_waker(self.waker.clone());
        self.inspector_checksum
            .sync_target(self.inspector_checksum_scope());
        self.inspector_checksum.select_algorithm(algorithm);
    }

    pub(crate) fn calculate_inspector_checksum(&mut self) {
        self.inspector_checksum.set_waker(self.waker.clone());
        self.inspector_checksum
            .sync_target(self.inspector_checksum_scope());
        let scope = self.inspector_checksum_scope();
        if self.inspector_checksum.calculate_manual()
            && let Some(operation_id) = self.inspector_checksum.operation_id().map(str::to_owned)
        {
            let name = checksum_operation_name(
                &self.inspector_checksum.algorithm,
                scope
                    .as_ref()
                    .map_or("selected file", |scope| &scope.item_path),
            );
            self.inspector_checksum_operation_id = Some(operation_id);
            self.inspector_checksum_queue_id =
                Some(self.start_operation_queue_owner(OperationKind::Checksum, name, 0, true));
        }
    }

    pub(crate) fn cancel_inspector_checksum(&mut self) {
        self.inspector_checksum.set_waker(self.waker.clone());
        self.inspector_checksum
            .sync_target(self.inspector_checksum_scope());
        self.inspector_checksum.cancel();
    }

    pub(crate) fn copy_inspector_checksum(&mut self) {
        self.inspector_checksum.set_waker(self.waker.clone());
        self.inspector_checksum
            .sync_target(self.inspector_checksum_scope());
        self.inspector_checksum.copy_result();
    }

    fn cancel_active_jobs(&mut self) {
        self.cancel_transfer();
        self.close_search();
        self.archive.close();
        self.close_duplicate_finder();
        self.close_preview_panel();
        self.close_properties();
        self.inspector_checksum.close();
        self.destination_picker.close();
        self.open_with.dismiss();

        self.generation = self.generation.wrapping_add(1);
        self.loading = false;
        if let Some(operation_id) = self.operation_id.take() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(operation_id).await;
            });
        }

        self.sidebar_generation = self.sidebar_generation.wrapping_add(1);
        let sidebar_operations = self
            .sidebar_tree
            .values_mut()
            .filter_map(|node| {
                node.loading = false;
                node.operation_id.take()
            })
            .collect::<Vec<_>>();
        for operation_id in sidebar_operations {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(operation_id).await;
            });
        }

        for operation_id in self.column_operations.drain() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(operation_id).await;
            });
        }

        self.dual_pane.generation = self.dual_pane.generation.wrapping_add(1);
        self.dual_pane.loading = false;
        if let Some(operation_id) = self.dual_pane.operation_id.take() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(operation_id).await;
            });
        }

        self.action_generation = self.action_generation.wrapping_add(1);
        self.active_action_id = None;
        self.active_action_operation_id = None;
        self.transfer_progress = None;
        self.transfer_cancel_requested = false;
    }

    fn stop_directory_watcher(&mut self) {
        self.watch_generation = self.watch_generation.wrapping_add(1);
        self.release_right_preview_watcher();
        if let Some(lifecycle) = self.lifecycle.clone() {
            #[cfg(target_os = "macos")]
            self.unwatch_preview_file(&lifecycle);
            if self.watch_registered {
                let _ = iyeris_core::watcher::unwatch_directory(
                    self.window_key.clone(),
                    &lifecycle.watchers,
                );
            }
        }
        self.watch_key = None;
        self.watch_registered = false;
        self.watch_refresh_due = None;
        self.watch_error = None;
    }

    pub(crate) fn close_properties(&mut self) {
        self.properties.close();
    }

    pub(crate) fn clear_search(&mut self) {
        self.search.clear();
    }

    pub(crate) fn search_filter_draft_changed(&mut self) {
        self.search.filters.clear_validation();
    }

    pub(crate) fn apply_search_filters(&mut self) -> bool {
        if !self.search.filters.apply_draft() {
            return false;
        }
        self.search_options_changed();
        true
    }

    pub(crate) fn clear_search_filters(&mut self) {
        self.search.filters.clear_all();
        self.search.regex = false;
        self.search.in_contents = false;
        self.search_options_changed();
    }

    pub(crate) fn search_options_changed(&mut self) {
        if self.search.input.text.trim().is_empty() {
            self.search.clear();
        } else {
            self.submit_search();
        }
    }

    pub(crate) fn set_global_search(&mut self, is_global: bool) {
        if !is_global && shell_home::is_home_path(self.active_pane_path()) {
            self.action_status = Some("Open a folder or use global search".into());
            return;
        }
        if self.search.is_global == is_global {
            return;
        }
        self.search.is_global = is_global;
        if is_global && !self.settings.global_content_search {
            self.search.in_contents = false;
        }
        if self.search.input.text.trim().is_empty() {
            self.search.invalidate();
        } else {
            self.submit_search();
        }
    }

    pub(crate) fn set_global_content_search(&mut self, enabled: bool) {
        if self.settings.global_content_search == enabled {
            return;
        }
        self.settings.global_content_search = enabled;
        self.persist_settings();
        if !enabled && self.search.is_global && self.search.in_contents {
            self.search.in_contents = false;
            self.search_options_changed();
        }
    }

    pub(crate) fn toggle_indexer(&mut self, enabled: bool) {
        self.indexer.toggle(
            enabled,
            self.paths.clone(),
            self.profile_writes.clone(),
            self.settings_baseline.clone(),
            self.settings.clone(),
            self.waker.clone(),
        );
    }

    pub(crate) fn rebuild_index(&mut self) {
        self.indexer.rebuild(self.paths.clone(), self.waker.clone());
    }

    pub(crate) fn submit_search(&mut self) {
        if shell_home::is_home_path(self.active_pane_path()) && !self.search.is_global {
            self.search.invalidate();
            self.action_status = Some("Open a folder or use global search".into());
            return;
        }
        let query = self.search.input.text.trim().to_owned();
        if query.is_empty() {
            self.search
                .set_error("Search query cannot be empty".to_owned());
            return;
        }

        let filter_payload = match self.search.filters.checked_payload(self.search.regex) {
            Ok(payload) => payload,
            Err(error) => {
                self.search.set_error(error.to_owned());
                return;
            }
        };
        if let Err(error) =
            iyeris_core::search::validate_search_request(&query, filter_payload.as_ref())
        {
            self.search.set_error(error);
            return;
        }
        if shell_search::add_search_history(&mut self.settings, &query) {
            self.persist_settings();
        }

        let local_path = self.active_pane_path().to_owned();
        let (local_loading, local_error) =
            if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
                (self.dual_pane.loading, self.dual_pane.error.as_deref())
            } else {
                (self.loading, self.listing_error.as_deref())
            };
        if !self.search.is_global && local_loading {
            self.search
                .defer_until_listing(local_path.clone(), self.active_tab_id.clone());
            return;
        }
        if !self.search.is_global
            && let Some(error) = local_error
        {
            self.search
                .set_scope_error(format!("The current search folder is unavailable: {error}"));
            return;
        }
        self.search.submit(
            SearchContext {
                paths: self.paths.clone(),
                path: local_path,
                home_path: self.home_folder.clone(),
                tab_id: self.active_tab_id.clone(),
                include_hidden: self.settings.show_hidden_files,
                global_content_search: self.settings.global_content_search,
            },
            self.waker.clone(),
        );
    }

    pub(crate) fn saved_search_entries(&self) -> Vec<SavedSearch> {
        if !self.search_history_enabled() {
            return Vec::new();
        }
        shell_search::sorted_saved_searches(&self.settings.saved_searches)
    }

    pub(crate) fn search_history_enabled(&self) -> bool {
        self.settings.enable_search_history
    }

    pub(crate) fn toggle_search_history(&mut self) {
        if !self.settings.enable_search_history {
            self.search.history_open = false;
            self.search.history_cursor = None;
            self.action_status = Some("Search history and saved searches are disabled".into());
            return;
        }
        self.search.history_open = !self.search.history_open;
        self.search.history_cursor = None;
        self.search.clear_history_confirmation = false;
    }

    pub(crate) fn close_search_history(&mut self) {
        self.search.history_open = false;
        self.search.history_cursor = None;
        self.search.clear_history_confirmation = false;
    }

    pub(crate) fn begin_save_search(&mut self) {
        if !self.settings.enable_search_history {
            self.action_status = Some("Saved searches are disabled with search history".into());
            return;
        }
        let query = self.search.input.text.trim();
        if query.is_empty() {
            self.action_status = Some("Enter a search query before saving it".into());
            return;
        }
        self.search.save_name = TextEdit::new(query);
        self.search.save_prompt_open = true;
        self.search.save_error = None;
        self.search.history_open = false;
        self.search.history_cursor = None;
    }

    pub(crate) fn cancel_save_search(&mut self) {
        self.search.save_prompt_open = false;
        self.search.save_name.text.clear();
        self.search.save_error = None;
    }

    pub(crate) fn save_search(&mut self) {
        if !self.settings.enable_search_history {
            self.cancel_save_search();
            self.action_status = Some("Saved searches are disabled with search history".into());
            return;
        }
        self.search.save_error = None;
        let query = self.search.input.text.trim();
        if query.is_empty() {
            let error = "Enter a search query before saving it";
            self.search.save_error = Some(error.into());
            self.action_status = Some(error.into());
            return;
        }
        if shell_search::truncate_utf16(query, 500) != query {
            let error = "Saved search queries are limited to 500 characters";
            self.search.save_error = Some(error.into());
            self.action_status = Some(error.into());
            return;
        }
        let raw_name = self.search.save_name.text.trim();
        if shell_search::truncate_utf16(raw_name, 100) != raw_name {
            let error = "Saved search names are limited to 100 characters";
            self.search.save_error = Some(error.into());
            self.action_status = Some(error.into());
            return;
        }
        let name = raw_name.to_owned();
        if name.trim().is_empty() {
            let error = "Enter a name for this saved search";
            self.search.save_error = Some(error.into());
            self.action_status = Some(error.into());
            return;
        }

        let key = shell_search::saved_search_key(&name);
        let existing = shell_search::sorted_saved_searches(&self.settings.saved_searches)
            .into_iter()
            .find(|entry| shell_search::saved_search_key(&entry.name) == key);
        let existing_index = existing.as_ref().and_then(|existing| {
            self.settings
                .saved_searches
                .iter()
                .position(|entry| entry == existing)
        });
        if self.settings.saved_searches.len() >= 50 && existing_index.is_none() {
            let error = "Maximum of 50 saved searches reached";
            self.search.save_error = Some(error.into());
            self.action_status = Some(error.into());
            return;
        }
        let now = shell_search::timestamp_now();
        let entry = SavedSearch {
            name: name.clone(),
            query: query.to_owned(),
            is_global: self.search.is_global,
            is_regex: self.search.regex,
            created_at: Some(
                existing
                    .as_ref()
                    .and_then(|saved| saved.created_at.as_deref())
                    .filter(|created_at| !created_at.is_empty())
                    .unwrap_or(&now)
                    .to_owned(),
            ),
            last_used_at: Some(now),
            use_count: Some(
                existing
                    .as_ref()
                    .and_then(|saved| saved.use_count)
                    .unwrap_or(0),
            ),
            scope_path: (!self.search.is_global).then(|| self.active_pane_path().to_owned()),
            filters: self.search.filters.saved_filters(),
        };
        if let Some(index) = existing_index {
            self.settings.saved_searches[index] = entry;
            let mut duplicate_indices = self
                .settings
                .saved_searches
                .iter()
                .enumerate()
                .filter_map(|(candidate, saved)| {
                    (candidate != index && shell_search::saved_search_key(&saved.name) == key)
                        .then_some(candidate)
                })
                .collect::<Vec<_>>();
            duplicate_indices.sort_unstable_by(|left, right| right.cmp(left));
            for duplicate in duplicate_indices {
                self.settings.saved_searches.remove(duplicate);
            }
        } else {
            self.settings.saved_searches.push(entry);
        }
        self.search.save_prompt_open = false;
        self.search.save_name.text.clear();
        self.search.save_error = None;
        self.search.history_open = true;
        self.search.history_cursor = None;
        self.persist_settings();
        self.action_status = Some(self.settings_error.as_ref().map_or_else(
            || format!("Saved search \"{name}\""),
            |error| format!("Saved search could not be saved: {error}"),
        ));
    }

    pub(crate) fn delete_saved_search(&mut self, name: &str) {
        if !self.settings.enable_search_history {
            return;
        }
        let key = shell_search::saved_search_key(name);
        if key.is_empty() {
            return;
        }
        let before = self.settings.saved_searches.len();
        self.settings
            .saved_searches
            .retain(|entry| shell_search::saved_search_key(&entry.name) != key);
        if self.settings.saved_searches.len() == before {
            self.action_status = Some("That saved search is no longer available".into());
            return;
        }
        self.search.history_open = true;
        self.search.history_cursor = None;
        self.persist_settings();
        self.action_status = Some(self.settings_error.as_ref().map_or_else(
            || format!("Removed saved search \"{name}\""),
            |error| format!("Saved search removal could not be saved: {error}"),
        ));
    }

    pub(crate) fn load_saved_search(&mut self, name: &str) -> bool {
        if !self.settings.enable_search_history {
            return false;
        }
        let key = shell_search::saved_search_key(name);
        let Some(saved) = shell_search::sorted_saved_searches(&self.settings.saved_searches)
            .into_iter()
            .find(|entry| shell_search::saved_search_key(&entry.name) == key)
        else {
            self.action_status = Some("That saved search is no longer available".into());
            return false;
        };
        let Some(index) = self
            .settings
            .saved_searches
            .iter()
            .position(|entry| entry == &saved)
        else {
            self.action_status = Some("That saved search is no longer available".into());
            return false;
        };
        let now = shell_search::timestamp_now();
        let mut saved = saved;
        saved.last_used_at = Some(now.clone());
        saved.use_count = Some(saved.use_count.unwrap_or(0).saturating_add(1));
        if !saved.is_global && saved.scope_path.is_none() && !self.is_home() {
            saved.scope_path = Some(self.current_path.clone());
        }
        self.settings.saved_searches[index] = saved.clone();
        self.persist_settings();

        let current_path = self.current_path.clone();
        let saved_local_path = if saved.is_global {
            None
        } else if let Some(path) = saved.scope_path.as_deref() {
            Some(path.to_owned())
        } else if !self.is_home() {
            Some(current_path.clone())
        } else {
            None
        };

        if let Some(path) = saved_local_path.as_deref()
            && let Err(error) = validate_saved_search_scope(path)
        {
            let _ = self.restore_saved_search_controls(&saved);
            self.search.set_scope_error(error.clone());
            self.action_status = Some(error);
            self.search.history_open = false;
            return false;
        }

        if let Some(path) = saved_local_path.as_deref()
            && path != self.current_path
        {
            self.navigate_to(path.to_owned(), true);
        }

        let filters_valid = self.restore_saved_search_controls(&saved);
        self.search.history_open = false;
        if let Err(error) = filters_valid {
            self.search.set_scope_error(error.clone());
            self.action_status = Some(error);
            return false;
        }
        if !saved.is_global && saved_local_path.is_none() {
            let error = "This local saved search has no folder. Open a folder before loading it.";
            self.search.set_scope_error(error.into());
            self.action_status = Some(error.into());
            return false;
        }
        if !saved.is_global && self.loading {
            self.search
                .defer_until_listing(self.current_path.clone(), self.active_tab_id.clone());
        } else if !saved.is_global && self.listing_error.is_some() {
            let error = format!(
                "Saved search folder is unavailable: {}",
                self.listing_error.as_deref().unwrap_or_default()
            );
            self.search.set_scope_error(error.clone());
            self.action_status = Some(error);
            return false;
        } else {
            self.submit_search();
        }
        true
    }

    fn restore_saved_search_controls(&mut self, saved: &SavedSearch) -> Result<(), String> {
        self.search.invalidate();
        self.search.open = true;
        self.search.is_global = saved.is_global;
        self.search.in_contents = false;
        self.search.regex = saved.is_regex;
        self.search.input.text = saved.query.clone();
        self.search.history_cursor = None;
        self.search.save_prompt_open = false;
        self.search.save_error = None;
        self.search.clear_history_confirmation = false;
        self.search
            .filters
            .restore_saved(saved.filters.as_ref())
            .map_err(str::to_owned)
    }

    pub(crate) fn request_clear_search_history(&mut self) {
        if self.settings.enable_search_history && !self.settings.search_history.is_empty() {
            self.search.clear_history_confirmation = true;
            self.search.history_cursor = None;
        }
    }

    pub(crate) fn cancel_clear_search_history(&mut self) {
        self.search.clear_history_confirmation = false;
    }

    pub(crate) fn clear_search_history(&mut self) {
        if !self.settings.enable_search_history {
            self.cancel_clear_search_history();
            return;
        }
        self.settings.search_history.clear();
        self.search.clear_history_confirmation = false;
        self.search.history_open = true;
        self.search.history_cursor = None;
        self.persist_settings();
        self.action_status = Some(self.settings_error.as_ref().map_or_else(
            || "Search history cleared".into(),
            |error| format!("Search history could not be cleared: {error}"),
        ));
    }

    pub(crate) fn activate_search_result(&mut self, path: String, is_directory: bool) {
        self.close_search();
        self.open_item(path, is_directory, false);
    }

    pub(crate) fn begin_create_folder(&mut self) {
        self.begin_default_create(DefaultCreateKind::Folder);
    }

    pub(crate) fn begin_create_folder_in(&mut self, parent: String) {
        if shell_home::is_home_path(&parent)
            || self.action_busy()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
        {
            return;
        }
        self.dismiss_context_menu();
        self.name_input = TextEdit::new("");
        self.name_action = Some(NameAction::CreateFolder { parent });
    }

    pub(crate) fn begin_create_file(&mut self) {
        self.begin_default_create(DefaultCreateKind::File);
    }

    fn begin_default_create(&mut self, kind: DefaultCreateKind) {
        let pane = if self.settings.dual_pane_enabled {
            self.settings.active_pane
        } else {
            ActivePane::Left
        };
        let parent = self.pane_path(pane).to_owned();
        if shell_home::is_home_path(&parent)
            || self.action_busy()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.name_action.is_some()
            || self.pending_default_create.is_some()
        {
            return;
        }
        let mut pending = PendingDefaultCreate {
            parent,
            pane,
            tab_id: self.active_tab_id.clone(),
            kind,
            candidate: 1,
        };
        while pending.candidate < 10_000
            && std::fs::symlink_metadata(Path::new(&pending.parent).join(pending.name())).is_ok()
        {
            pending.candidate += 1;
        }
        if pending.candidate == 10_000
            && std::fs::symlink_metadata(Path::new(&pending.parent).join(pending.name())).is_ok()
        {
            self.action_status = Some("No available default name could be created".into());
            return;
        }
        self.dismiss_context_menu();
        self.name_input = TextEdit::new("");
        let action = pending.action();
        self.pending_default_create = Some(pending);
        self.submit_action(action);
    }

    pub(crate) fn begin_create_file_in(&mut self, parent: String) {
        if shell_home::is_home_path(&parent)
            || self.action_busy()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
        {
            return;
        }
        self.dismiss_context_menu();
        self.name_input = TextEdit::new("");
        self.name_action = Some(NameAction::CreateFile { parent });
    }

    pub(crate) fn begin_rename(&mut self) {
        if shell_home::is_home_path(self.active_pane_path())
            || self.action_busy()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.active_pane_selection().len() != 1
        {
            return;
        }
        let Some(selected) = self.active_pane_selected_path().map(str::to_owned) else {
            return;
        };
        let Some((name, is_directory)) = self
            .active_pane_items()
            .iter()
            .find(|item| item.path == selected)
            .map(|item| (item.name.clone(), item.is_directory))
        else {
            return;
        };
        self.name_input = TextEdit::new(name.clone());
        if is_directory {
            self.name_input.set_selection(0, name.len());
        } else if let Some(extension_start) = name.rfind('.').filter(|index| *index > 0) {
            self.name_input.set_selection(0, extension_start);
        } else {
            self.name_input.set_selection(0, name.len());
        }
        self.name_action = Some(NameAction::Rename { path: selected });
        self.dismiss_context_menu();
    }

    pub(crate) fn begin_batch_rename(&mut self) {
        if shell_home::is_home_path(self.active_pane_path())
            || self.action_busy()
            || self.batch_rename.is_some()
            || self.name_action.is_some()
            || self.conflict_prompt.is_some()
            || self.loading
        {
            return;
        }
        let selected_paths = self.active_pane_selection();
        if selected_paths.len() < 2 {
            self.action_status = Some("Select at least two sibling items to batch rename".into());
            return;
        }
        if selected_paths.len() > MAX_BATCH_RENAME_ITEMS {
            self.action_status = Some(format!(
                "Batch rename supports up to {MAX_BATCH_RENAME_ITEMS} items"
            ));
            return;
        }
        let selected: HashSet<&str> = selected_paths.iter().map(String::as_str).collect();
        let mut entries = self
            .active_pane_items()
            .iter()
            .filter(|item| selected.contains(item.path.as_str()))
            .map(|item| (item.path.clone(), item.name.clone()))
            .collect::<Vec<_>>();
        if entries.len() != selected.len() {
            self.action_status = Some("The selection changed; select the items again".into());
            return;
        }
        if let Some(primary) = self.active_pane_selected_path()
            && let Some(index) = entries.iter().position(|(path, _)| path == primary)
        {
            let primary = entries.remove(index);
            entries.insert(0, primary);
        }
        let parent_path = self.active_pane_path().to_owned();
        for (path, _) in &entries {
            if Path::new(path)
                .parent()
                .is_none_or(|parent| parent != Path::new(&parent_path))
            {
                self.action_status = Some("Batch rename only supports sibling items".into());
                return;
            }
        }
        match BatchRenameState::new(parent_path, entries, self.active_pane_items()) {
            Ok(batch) => {
                self.dismiss_context_menu();
                self.close_search();
                self.archive.close();
                self.properties.close();
                self.recovery_open = false;
                self.batch_rename = Some(batch);
            }
            Err(error) => self.action_status = Some(error),
        }
    }

    pub(crate) fn cancel_batch_rename(&mut self) {
        if self.action_busy() {
            return;
        }
        self.batch_rename = None;
        self.action_status = Some("Batch rename cancelled".into());
    }

    pub(crate) fn submit_batch_rename(&mut self) {
        if self.action_busy() {
            return;
        }
        let Some(batch) = self.batch_rename.as_mut() else {
            return;
        };
        if batch.validation_error().is_some() {
            return;
        }
        let parent = batch.parent_path.clone();
        let renames = batch.renames();
        self.submit_action(FileAction::BatchRename { parent, renames });
    }

    pub(crate) fn cancel_name_action(&mut self) {
        self.name_action = None;
    }

    pub(crate) fn submit_name_action(&mut self) {
        if self.action_busy() || self.batch_rename.is_some() {
            return;
        }
        let Some(name_action) = self.name_action.clone() else {
            return;
        };
        let name = self.name_input.text.trim().to_owned();
        let action = match name_action {
            NameAction::CreateFolder { parent } => {
                self.name_action = None;
                FileAction::CreateFolder { parent, name }
            }
            NameAction::CreateFile { parent } => {
                self.name_action = None;
                FileAction::CreateFile { parent, name }
            }
            NameAction::Rename { path } => FileAction::Rename {
                path,
                new_name: name,
            },
        };
        self.submit_action(action);
    }

    pub(crate) fn copy_selected(&mut self) {
        self.dismiss_context_menu();
        self.capture_clipboard(ClipboardMode::Copy);
    }

    pub(crate) fn cut_selected(&mut self) {
        self.dismiss_context_menu();
        self.capture_clipboard(ClipboardMode::Cut);
    }

    fn capture_clipboard(&mut self, mode: ClipboardMode) {
        if !self.can_enqueue_transfer() {
            return;
        }
        let available: HashSet<&str> = self
            .active_pane_items()
            .iter()
            .map(|item| item.path.as_str())
            .collect();
        let Some(primary) = self
            .active_pane_selected_path()
            .filter(|primary| available.contains(primary))
            .map(str::to_owned)
        else {
            return;
        };
        let mut paths = self
            .active_pane_selection()
            .iter()
            .filter(|path| available.contains(path.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        if !paths.contains(&primary) {
            paths.insert(0, primary);
        }
        if mode == ClipboardMode::Copy {
            for source in &self.fixture_copy_sources {
                if !paths.contains(source) {
                    paths.push(source.clone());
                }
            }
        }
        let count = paths.len();
        self.clipboard_revision = self.clipboard_revision.wrapping_add(1);
        self.clipboard = Some(ClipboardContent { mode, paths });
        let label = match mode {
            ClipboardMode::Copy => "copy",
            ClipboardMode::Cut => "move",
        };
        if self.active_action_id.is_none() {
            self.action_status = Some(if count == 1 {
                format!("1 item ready to {label}")
            } else {
                format!("{count} items ready to {label}")
            });
        }
    }

    pub(crate) fn paste(&mut self) {
        self.paste_to(self.active_pane_path().to_owned());
    }

    pub(crate) fn can_paste(&self) -> bool {
        if self
            .clipboard
            .as_ref()
            .is_some_and(|clipboard| !clipboard.paths.is_empty())
        {
            return true;
        }
        if !self.settings.global_clipboard {
            return false;
        }
        self.inbound_clipboard_pending.is_none()
    }

    pub(crate) fn paste_to(&mut self, destination: String) {
        if shell_home::is_home_path(&destination) || !self.can_enqueue_transfer() {
            return;
        }
        let Some(clipboard) = self.clipboard.clone() else {
            if !self.settings.global_clipboard || self.inbound_clipboard_pending.is_some() {
                return;
            }
            self.request_inbound_clipboard(destination);
            return;
        };
        let clear_clipboard_on_success = clipboard.mode == ClipboardMode::Cut;
        self.dismiss_context_menu();
        let action = Self::clipboard_transfer_action(
            clipboard,
            destination,
            self.settings.file_conflict_behavior,
        );
        self.submit_action_with_clipboard_cleanup(action, clear_clipboard_on_success);
    }

    fn request_inbound_clipboard(&mut self, destination: String) {
        self.inbound_clipboard_request_id = self.inbound_clipboard_request_id.wrapping_add(1);
        let scope = InboundClipboardScope {
            request_id: self.inbound_clipboard_request_id,
            tab_id: self.active_tab_id.clone(),
            current_path: self.current_path.clone(),
            active_pane: self.settings.active_pane,
            active_pane_path: self.active_pane_path().to_owned(),
            destination,
            listing_generation: self.generation,
            dual_listing_generation: self.dual_pane.generation,
            action_generation: self.action_generation,
            clipboard_revision: self.clipboard_revision,
        };
        self.inbound_clipboard_pending = Some(scope.clone());
        self.dismiss_context_menu();
        self.action_status = Some("Reading clipboard…".into());

        let fixture_only = self.fixture_clipboard_only;
        let fixture_payload = self.fixture_inbound_clipboard.clone();
        let fixture_delay_ms = self.fixture_inbound_clipboard_delay_ms;
        let sender = self.inbound_clipboard_sender.clone();
        let wake = self.waker.clone();
        tokio::spawn(async move {
            let result = shell_inbound_clipboard::read_inbound_clipboard(
                fixture_only,
                fixture_payload,
                fixture_delay_ms,
            )
            .await;
            if sender
                .send(InboundClipboardCompletion { scope, result })
                .is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
    }

    fn poll_inbound_clipboard(&mut self) -> bool {
        let mut changed = false;
        while let Ok(completion) = self.inbound_clipboard_receiver.try_recv() {
            if self
                .inbound_clipboard_pending
                .as_ref()
                .is_none_or(|pending| pending.request_id != completion.scope.request_id)
            {
                continue;
            }
            self.inbound_clipboard_pending = None;
            if !self.inbound_clipboard_scope_is_current(&completion.scope) {
                if self.action_status.as_deref() == Some("Reading clipboard…") {
                    self.action_status = None;
                    changed = true;
                }
                continue;
            }
            match completion.result {
                Ok(Some(clipboard)) => {
                    let action = Self::clipboard_transfer_action(
                        clipboard,
                        completion.scope.destination,
                        self.settings.file_conflict_behavior,
                    );
                    // The external operating system clipboard remains authoritative. In
                    // particular, never let an external Cut clear a newer local clipboard.
                    self.submit_action_with_clipboard_cleanup(action, false);
                }
                Ok(None) => {
                    self.action_status = Some("Clipboard has no files to paste".into());
                }
                Err(error) => {
                    self.action_status = Some(format!("Could not read clipboard: {error}"));
                }
            }
            changed = true;
        }
        changed
    }

    fn inbound_clipboard_scope_is_current(&self, scope: &InboundClipboardScope) -> bool {
        self.settings.global_clipboard
            && self.clipboard.is_none()
            && self.clipboard_revision == scope.clipboard_revision
            && self.active_tab_id == scope.tab_id
            && self.current_path == scope.current_path
            && self.settings.active_pane == scope.active_pane
            && self.active_pane_path() == scope.active_pane_path
            && self.generation == scope.listing_generation
            && self.dual_pane.generation == scope.dual_listing_generation
            && self.action_generation == scope.action_generation
            && self.can_enqueue_transfer()
            && self.batch_rename.is_none()
            && self.conflict_prompt.is_none()
    }

    fn clipboard_transfer_action(
        clipboard: ClipboardContent,
        destination: String,
        conflict_behavior: FileConflictBehavior,
    ) -> FileAction {
        let resolutions = HashMap::new();
        match clipboard.mode {
            ClipboardMode::Copy => FileAction::Copy {
                sources: clipboard.paths,
                destination,
                conflict_behavior,
                resolutions,
                operation_id: String::new(),
            },
            ClipboardMode::Cut => FileAction::Move {
                sources: clipboard.paths,
                destination,
                conflict_behavior,
                resolutions,
                operation_id: String::new(),
            },
        }
    }

    pub(crate) fn transfer_selection_to_other_pane(&mut self, mode: ClipboardMode) {
        if !self.settings.dual_pane_enabled
            || !self.can_enqueue_transfer()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
        {
            return;
        }
        let source_directory = self.active_pane_path().to_owned();
        let destination = self.other_pane_path().to_owned();
        if source_directory.is_empty()
            || destination.is_empty()
            || shell_home::is_home_path(&source_directory)
            || shell_home::is_home_path(&destination)
        {
            return;
        }
        if crate::shell_transfer::same_directory(&source_directory, &destination) {
            self.action_status = Some("Both panes show the same folder".into());
            return;
        }

        let available = self
            .active_pane_items()
            .iter()
            .map(|item| item.path.as_str())
            .collect::<HashSet<_>>();
        let mut seen = HashSet::new();
        let sources = self
            .active_pane_selection()
            .iter()
            .filter(|path| available.contains(path.as_str()) && seen.insert(path.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        if sources.is_empty() {
            return;
        }

        self.dismiss_context_menu();
        let resolutions = HashMap::new();
        let action = match mode {
            ClipboardMode::Copy => FileAction::Copy {
                sources,
                destination,
                conflict_behavior: self.settings.file_conflict_behavior,
                resolutions,
                operation_id: String::new(),
            },
            ClipboardMode::Cut => FileAction::Move {
                sources,
                destination,
                conflict_behavior: self.settings.file_conflict_behavior,
                resolutions,
                operation_id: String::new(),
            },
        };
        // Pane-to-pane actions reuse the ordinary operation queue and its typed
        // conflict, cancellation, recovery, and undo handling. They deliberately
        // do not consume or replace the user's clipboard.
        self.submit_action(action);
    }

    pub(crate) fn undo(&mut self) {
        if self.is_home() || self.batch_rename.is_some() {
            return;
        }
        self.submit_action(FileAction::Undo);
    }

    pub(crate) fn redo(&mut self) {
        if self.is_home() || self.batch_rename.is_some() {
            return;
        }
        self.submit_action(FileAction::Redo);
    }

    pub(crate) fn resolve_conflict(&mut self, resolution: &'static str) {
        if self.action_busy() {
            return;
        }
        let Some(mut prompt) = self.conflict_prompt.take() else {
            return;
        };
        if resolution == "cancel" {
            self.action_status = Some(format!(
                "{} cancelled; the existing item was kept",
                prompt.action.label()
            ));
            if let Some(queue_id) = prompt.queue_id {
                self.operation_queue.mark_cancelled(&queue_id);
                self.dispatch_next_transfer();
            }
            return;
        }
        let clear_clipboard_on_success = prompt.clear_clipboard_on_success;
        let remember_destination_on_success = prompt.remember_destination_on_success;
        let queue_id = prompt.queue_id.clone();
        let focus_after_transfer = prompt.focus_after_transfer.clone();
        let clipboard_revision = prompt.clipboard_revision;
        if prompt
            .action
            .resolve_conflict(prompt.item_name.clone(), resolution)
        {
            if let Some(queue_id) = queue_id {
                self.dispatch_transfer_request(TransferRequest {
                    queue_id,
                    action: prompt.action,
                    clear_clipboard_on_success,
                    remember_destination_on_success,
                    focus_after_transfer,
                    clipboard_revision,
                });
            } else {
                self.submit_action_with_options(
                    prompt.action,
                    clear_clipboard_on_success,
                    remember_destination_on_success,
                );
            }
        }
    }

    pub(crate) fn cancel_conflict(&mut self) {
        self.resolve_conflict("cancel");
    }

    pub(crate) fn action_busy(&self) -> bool {
        self.active_action_id.is_some() || self.delete.busy || self.delete.prompt.is_some()
    }

    pub(crate) fn transfer_busy(&self) -> bool {
        self.active_action_id.is_some() && self.active_action_operation_id.is_some()
    }

    pub(crate) fn transfer_cancelable(&self) -> bool {
        self.transfer_busy() && !self.transfer_cancel_requested
    }

    pub(crate) fn transfer_progress_label(&self) -> Option<String> {
        if !self.transfer_busy() {
            return None;
        }
        self.transfer_progress
            .as_ref()
            .filter(|progress| {
                Some(progress.operation_id.as_str()) == self.active_action_operation_id.as_deref()
            })
            .map(TransferProgress::label)
            .or_else(|| self.action_status.clone())
    }

    pub(crate) fn cancel_transfer(&mut self) {
        if !self.transfer_cancelable() {
            return;
        }
        let Some(operation_id) = self.active_action_operation_id.clone() else {
            return;
        };
        self.transfer_cancel_requested = true;
        if let Some(queue_id) = self.active_queue_id.as_deref() {
            self.operation_queue.mark_cancelling(queue_id);
        }
        self.action_status = Some("Cancellation requested…".into());
        let gate = self.transfer_progress_gate.clone();
        tokio::spawn(async move {
            let _ = file_operations::cancel_file_operation(operation_id, "IYERIS".into()).await;
            if let Some(gate) = gate {
                gate.release();
            }
        });
    }

    pub(crate) fn toggle_recovery_panel(&mut self) {
        self.recovery_open = !self.recovery_open;
        if self.recovery_open {
            self.close_duplicate_finder();
            self.close_preview_panel();
        }
        if self.recovery_open {
            self.properties.close();
            self.refresh_recovery();
        }
    }

    pub(crate) fn refresh_recovery(&mut self) {
        if self.recovery_busy() {
            return;
        }
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        let id = self.recovery_generation;
        self.recovery_active_id = Some(id);
        self.recovery_busy_record = None;
        self.recovery_status = "Refreshing recovery records…".into();
        self.spawn_recovery_command(id, RecoveryCommand::Refresh);
    }

    pub(crate) fn complete_recovery(&mut self, record_id: String) {
        if self.recovery_busy()
            || !self
                .recovery_records
                .iter()
                .any(|record| record.id == record_id)
        {
            return;
        }
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        let id = self.recovery_generation;
        self.recovery_active_id = Some(id);
        self.recovery_busy_record = Some(record_id.clone());
        self.recovery_status = format!("Reviewing recovery record {record_id}…");
        self.spawn_recovery_command(id, RecoveryCommand::Complete(record_id));
    }

    pub(crate) fn recovery_busy(&self) -> bool {
        self.recovery_active_id.is_some()
    }

    fn spawn_recovery_command(&self, id: u64, command: RecoveryCommand) {
        let sender = self.recovery_sender.clone();
        let wake = self.waker.clone();
        tokio::spawn(async move {
            let response = shell_recovery::execute(command).await;
            if let (Ok(()), Some(wake)) = (sender.send(RecoveryCompletion { id, response }), wake) {
                wake();
            }
        });
    }

    fn complete_recovery_command(&mut self, completion: RecoveryCompletion) -> bool {
        if self.recovery_active_id != Some(completion.id) {
            return false;
        }
        self.recovery_active_id = None;
        self.recovery_busy_record = None;
        match completion.response {
            RecoveryResponse::Refreshed(Ok(records)) => {
                self.recovery_records = records;
                self.recovery_status = format!(
                    "Loaded {} unfinished recovery record(s)",
                    self.recovery_records.len()
                );
            }
            RecoveryResponse::Refreshed(Err(error)) => {
                self.recovery_status = format!("Could not load recovery records: {error}");
            }
            RecoveryResponse::Completed { record_id, result } => match result {
                Ok(records) => {
                    self.recovery_records = records;
                    self.recovery_status = format!("Recovery record {record_id} marked complete");
                }
                Err(error) => {
                    self.recovery_status =
                        format!("Could not complete recovery record {record_id}: {error}");
                }
            },
            RecoveryResponse::Failed(error) => {
                self.recovery_status = error;
            }
        }
        true
    }

    fn submit_action(&mut self, action: FileAction) {
        self.submit_action_with_clipboard_cleanup(action, false);
    }

    fn submit_action_with_clipboard_cleanup(
        &mut self,
        action: FileAction,
        clear_clipboard_on_success: bool,
    ) {
        self.submit_action_with_options(action, clear_clipboard_on_success, false);
    }

    fn submit_action_with_options(
        &mut self,
        action: FileAction,
        clear_clipboard_on_success: bool,
        remember_destination_on_success: bool,
    ) {
        let focus_after_transfer = if remember_destination_on_success {
            if let FileAction::Copy { sources, .. } = &action {
                let pane = if self.settings.dual_pane_enabled {
                    self.settings.active_pane
                } else {
                    ActivePane::Left
                };
                sources.first().and_then(|source| {
                    self.pane_items(pane)
                        .iter()
                        .find(|item| item.path == *source)
                        .map(|item| match pane {
                            ActivePane::Left => item_key(item),
                            ActivePane::Right => {
                                format!("dual-pane-right-{}", item_key(item))
                            }
                        })
                })
            } else {
                None
            }
        } else {
            None
        };
        if Self::is_queued_transfer(&action) {
            if !self.can_enqueue_transfer() {
                return;
            }
            self.action_generation = self.action_generation.wrapping_add(1);
            let request = TransferRequest {
                queue_id: shell_windows::next_operation_id("iyeris-operation"),
                action,
                clear_clipboard_on_success,
                remember_destination_on_success,
                focus_after_transfer,
                clipboard_revision: self.clipboard_revision,
            };
            self.operation_queue.enqueue_transfer(request);
            self.dispatch_next_transfer();
            return;
        }
        if self.action_busy() || self.conflict_prompt.is_some() {
            return;
        }
        self.action_generation = self.action_generation.wrapping_add(1);
        self.dispatch_action(
            action,
            clear_clipboard_on_success,
            remember_destination_on_success,
            focus_after_transfer,
            None,
            self.clipboard_revision,
        );
    }

    fn is_queued_transfer(action: &FileAction) -> bool {
        matches!(
            action,
            FileAction::Copy { .. } | FileAction::Move { .. } | FileAction::Duplicate { .. }
        )
    }

    pub(crate) fn can_enqueue_transfer(&self) -> bool {
        !self.delete.busy
            && self.delete.prompt.is_none()
            && self.batch_rename.is_none()
            && self.conflict_prompt.is_none()
            && (self.active_action_id.is_none() || self.active_action_operation_id.is_some())
    }

    pub(crate) fn operation_queue_rows(&self) -> impl Iterator<Item = &OperationQueueRow> {
        self.operation_queue.rows()
    }

    pub(crate) fn operation_queue_visible(&self) -> bool {
        self.operation_queue.panel_visible()
    }

    pub(crate) fn set_operation_panel_collapsed(&mut self, collapsed: bool) {
        if self.settings.operation_panel_collapsed == collapsed {
            return;
        }
        self.settings.operation_panel_collapsed = collapsed;
        self.persist_settings();
    }

    pub(crate) fn start_operation_queue_owner(
        &mut self,
        kind: OperationKind,
        name: String,
        total: u64,
        cancellable: bool,
    ) -> String {
        let id = shell_windows::next_operation_id("iyeris-operation");
        self.operation_queue
            .start_owner(id.clone(), kind, name, total, cancellable);
        id
    }

    pub(crate) fn restart_operation_queue_owner(
        &mut self,
        id: &str,
        kind: OperationKind,
        name: String,
        total: u64,
        cancellable: bool,
    ) {
        self.operation_queue
            .start_owner(id.to_owned(), kind, name, total, cancellable);
    }

    pub(crate) fn finish_operation_queue_owner(&mut self, id: &str) {
        self.operation_queue.mark_done(id);
    }

    pub(crate) fn cancel_operation_queue_owner(&mut self, id: &str) {
        self.operation_queue.mark_cancelled(id);
    }

    pub(crate) fn fail_operation_queue_owner(&mut self, id: &str, error: String, retryable: bool) {
        self.operation_queue.mark_owner_failed(id, error, retryable);
        self.set_operation_panel_collapsed(false);
    }

    pub(crate) fn operation_queue_owner_needs_choice(&mut self, id: &str, message: String) {
        self.operation_queue.mark_needs_choice(id, message);
        self.set_operation_panel_collapsed(false);
    }

    fn reconcile_property_checksum_queue(&mut self) -> bool {
        let loading = self.properties.checksum_loading;
        let operation_id = self.properties.checksum_operation_id().map(str::to_owned);
        let mut changed = false;
        if let Some(queue_id) = self.properties_checksum_queue_id.clone() {
            if !loading {
                let outcome = self.properties.checksum_outcome.take().filter(|outcome| {
                    Some(outcome.operation_id.as_str())
                        == self.properties_checksum_operation_id.as_deref()
                });
                finish_checksum_queue_row(self, &queue_id, outcome);
                self.properties_checksum_queue_id = None;
                self.properties_checksum_operation_id = None;
                changed = true;
            } else if operation_id != self.properties_checksum_operation_id {
                self.cancel_operation_queue_owner(&queue_id);
                self.properties_checksum_queue_id = None;
                self.properties_checksum_operation_id = None;
                changed = true;
            }
        }
        if self.properties_checksum_queue_id.is_none() && loading {
            let path = self.properties.item_path.clone();
            let name = checksum_operation_name(&self.properties.checksum_algorithm, &path);
            self.properties_checksum_operation_id = operation_id;
            self.properties_checksum_queue_id =
                Some(self.start_operation_queue_owner(OperationKind::Checksum, name, 0, true));
            changed = true;
        }
        changed
    }

    fn reconcile_inspector_checksum_queue(&mut self) -> bool {
        let loading = self.inspector_checksum.loading;
        let operation_id = self.inspector_checksum.operation_id().map(str::to_owned);
        let mut changed = false;
        if let Some(queue_id) = self.inspector_checksum_queue_id.clone() {
            if !loading {
                let outcome = self.inspector_checksum.outcome.take().filter(|outcome| {
                    Some(outcome.operation_id.as_str())
                        == self.inspector_checksum_operation_id.as_deref()
                });
                finish_checksum_queue_row(self, &queue_id, outcome);
                self.inspector_checksum_queue_id = None;
                self.inspector_checksum_operation_id = None;
                changed = true;
            } else if operation_id != self.inspector_checksum_operation_id {
                self.cancel_operation_queue_owner(&queue_id);
                self.inspector_checksum_queue_id = None;
                self.inspector_checksum_operation_id = None;
                changed = true;
            }
        }
        if self.inspector_checksum_queue_id.is_none() && loading {
            let path = self
                .inspector_checksum_scope()
                .map_or_else(|| "selected file".to_owned(), |scope| scope.item_path);
            let name = checksum_operation_name(&self.inspector_checksum.algorithm, &path);
            self.inspector_checksum_operation_id = operation_id;
            self.inspector_checksum_queue_id =
                Some(self.start_operation_queue_owner(OperationKind::Checksum, name, 0, true));
            changed = true;
        }
        changed
    }

    pub(crate) fn cancel_queued_operation(&mut self, queue_id: &str) {
        if self.operation_queue.cancel_queued(queue_id) {
            return;
        }
        if self.active_queue_id.as_deref() == Some(queue_id) {
            self.cancel_transfer();
            return;
        }
        if self
            .conflict_prompt
            .as_ref()
            .and_then(|prompt| prompt.queue_id.as_deref())
            == Some(queue_id)
        {
            self.cancel_conflict();
            return;
        }
        if self.archive_queue_id.as_deref() == Some(queue_id) && self.archive.can_cancel() {
            self.archive.cancel();
            self.operation_queue.mark_cancelling(queue_id);
            return;
        }
        if self.properties_checksum_queue_id.as_deref() == Some(queue_id)
            && self.properties.checksum_loading
            && !self.properties.checksum_cancel_requested
        {
            self.cancel_property_checksum();
            self.operation_queue.mark_cancelling(queue_id);
            return;
        }
        if self.inspector_checksum_queue_id.as_deref() == Some(queue_id)
            && self.inspector_checksum.loading
            && !self.inspector_checksum.cancel_requested
        {
            self.cancel_inspector_checksum();
            self.operation_queue.mark_cancelling(queue_id);
        }
    }

    pub(crate) fn retry_queued_operation(&mut self, queue_id: &str) {
        if self
            .operation_queue
            .row(queue_id)
            .is_some_and(|row| row.kind == OperationKind::Delete && row.retryable)
        {
            shell_delete::retry_queue_row(self, queue_id);
            return;
        }
        if self.operation_queue.queue_retry(queue_id) {
            self.dispatch_next_transfer();
        }
    }

    pub(crate) fn dismiss_queued_operation(&mut self, queue_id: &str) {
        let _ = self.operation_queue.dismiss(queue_id);
    }

    fn dispatch_next_transfer(&mut self) {
        if self.active_action_id.is_some()
            || self.conflict_prompt.is_some()
            || self.delete.busy
            || self.delete.prompt.is_some()
        {
            return;
        }
        if let Some(request) = self.operation_queue.take_next() {
            self.dispatch_transfer_request(request);
        }
    }

    fn dispatch_transfer_request(&mut self, request: TransferRequest) {
        self.operation_queue
            .mark_active(&request.queue_id, &request.action);
        self.dispatch_action(
            request.action,
            request.clear_clipboard_on_success,
            request.remember_destination_on_success,
            request.focus_after_transfer,
            Some(request.queue_id),
            request.clipboard_revision,
        );
    }

    fn dispatch_action(
        &mut self,
        mut action: FileAction,
        clear_clipboard_on_success: bool,
        remember_destination_on_success: bool,
        focus_after_transfer: Option<String>,
        queue_id: Option<String>,
        clipboard_revision: u64,
    ) {
        self.action_generation = self.action_generation.wrapping_add(1);
        let id = self.action_generation;
        action.assign_operation_id(shell_windows::next_operation_id("iyeris-shell"));
        let operation_id = action.operation_id().map(str::to_owned);
        let label = action.label().to_owned();
        let refresh_path = action.refresh_path(&self.current_path);
        let refresh_visible_panes = matches!(
            &action,
            FileAction::Copy { .. }
                | FileAction::Duplicate { .. }
                | FileAction::Move { .. }
                | FileAction::CreateSymlink { .. }
        ) || (self.settings.dual_pane_enabled
            && matches!(&action, FileAction::Undo | FileAction::Redo));
        let refresh_paths = if self.settings.dual_pane_enabled
            && matches!(&action, FileAction::Undo | FileAction::Redo)
        {
            vec![self.current_path.clone(), self.dual_pane.path.clone()]
        } else {
            crate::shell_transfer::action_refresh_paths(&action, &self.current_path)
        };
        let sender = self.action_sender.clone();
        let wake = self.waker.clone();
        let action_for_task = action.clone();
        let action_for_completion = action;
        let event_sink: Arc<dyn EventSink> = operation_id.as_ref().map_or_else(
            || Arc::new(NullSink) as Arc<dyn EventSink>,
            |operation_id| {
                Arc::new(TransferProgressSink::new(
                    id,
                    operation_id.clone(),
                    self.transfer_progress_sender.clone(),
                    wake.clone(),
                    self.transfer_progress_gate.clone(),
                ))
            },
        );
        self.active_action_id = Some(id);
        self.active_queue_id = queue_id.clone();
        self.active_action_operation_id = operation_id;
        self.transfer_progress = None;
        self.transfer_cancel_requested = false;
        self.action_status = Some(format!("{label} in progress…"));
        tokio::spawn(async move {
            let result = action_for_task.clone().execute(event_sink).await;
            let undo_state = action_for_task
                .is_mutation()
                .then(iyeris_core::undo::get_undo_redo_state)
                .and_then(Result::ok);
            if let (Ok(()), Some(wake)) = (
                sender.send(ActionCompletion {
                    id,
                    queue_id,
                    clipboard_revision,
                    action: action_for_completion,
                    refresh_path,
                    refresh_paths,
                    refresh_visible_panes,
                    clear_clipboard_on_success,
                    remember_destination_on_success,
                    focus_after_transfer,
                    result,
                    undo_state,
                }),
                wake,
            ) {
                wake();
            }
        });
    }

    fn copy_text_status_context_is_current(&self, context: &CopyTextStatusContext) -> bool {
        match context {
            CopyTextStatusContext::Inspector {
                tab_id,
                pane,
                pane_path,
                selected_path,
            } => {
                let active_pane = if self.settings.dual_pane_enabled {
                    self.settings.active_pane
                } else {
                    ActivePane::Left
                };
                let selection = self.pane_selection(*pane);
                self.active_tab_id == *tab_id
                    && active_pane == *pane
                    && self.pane_path(*pane) == pane_path
                    && selection.len() == 1
                    && selection[0] == *selected_path
                    && self
                        .pane_items(*pane)
                        .iter()
                        .any(|item| item.path == *selected_path)
            }
            CopyTextStatusContext::Properties {
                tab_id,
                owner_path,
                item_path,
            } => {
                self.active_tab_id == *tab_id
                    && self.current_path == *owner_path
                    && self
                        .properties
                        .displays_item_context(tab_id, owner_path, item_path)
            }
        }
    }

    fn set_completion_status(
        &mut self,
        action: &FileAction,
        status_is_current: bool,
        status: String,
    ) {
        if status_is_current {
            self.action_status = Some(status);
        } else if matches!(action, FileAction::CopyText { .. }) {
            let in_progress = format!("{} in progress…", action.label());
            if self.action_status.as_deref() == Some(in_progress.as_str()) {
                self.action_status = None;
            }
        }
    }

    fn retry_default_create_if_collision(&mut self, completion: &ActionCompletion) -> bool {
        if completion.result.is_ok() {
            return false;
        }
        let Some(mut pending) = self.pending_default_create.clone() else {
            return false;
        };
        if !pending.matches_action(&completion.action)
            || std::fs::symlink_metadata(Path::new(&pending.parent).join(pending.name())).is_err()
        {
            return false;
        }
        if pending.candidate >= 9_999 {
            self.pending_default_create = None;
            return false;
        }
        pending.candidate += 1;
        let action = pending.action();
        self.pending_default_create = Some(pending);
        self.active_action_id = None;
        self.active_queue_id = None;
        self.active_action_operation_id = None;
        self.transfer_progress = None;
        self.transfer_cancel_requested = false;
        self.submit_action(action);
        true
    }

    fn complete_action(&mut self, completion: ActionCompletion, tx: &mut Tx) -> bool {
        if self.active_action_id != Some(completion.id) {
            return false;
        }
        if self.retry_default_create_if_collision(&completion) {
            return true;
        }
        let queue_retry = completion
            .queue_id
            .as_ref()
            .map(|queue_id| TransferRequest {
                queue_id: queue_id.clone(),
                action: completion.action.clone(),
                clear_clipboard_on_success: completion.clear_clipboard_on_success,
                remember_destination_on_success: completion.remember_destination_on_success,
                focus_after_transfer: completion.focus_after_transfer.clone(),
                clipboard_revision: completion.clipboard_revision,
            });
        let outcome_error = completion.result.as_ref().err().map(ToString::to_string);
        self.utility_dashboard.record_action(
            &self.window_key,
            completion.id,
            &completion.action,
            completion.result.is_ok(),
            outcome_error.as_deref(),
        );
        if completion.result.is_ok() && completion.action.is_mutation() {
            self.utility_dashboard.invalidate_storage();
        }
        let copy_status_is_current = match &completion.action {
            FileAction::CopyText { status_context, .. } => {
                let in_progress = format!("{} in progress…", completion.action.label());
                self.copy_text_status_context_is_current(status_context)
                    && self.action_status.as_deref() == Some(in_progress.as_str())
            }
            _ => true,
        };
        let operation_id = self.active_action_operation_id.take();
        self.active_queue_id = None;
        let progress = self.transfer_progress.take().filter(|progress| {
            progress.action_id == completion.id
                && Some(progress.operation_id.as_str()) == operation_id.as_deref()
        });
        self.active_action_id = None;
        self.transfer_cancel_requested = false;
        if let Some(undo_state) = completion.undo_state {
            self.can_undo = undo_state.can_undo;
            self.can_redo = undo_state.can_redo;
        }
        let default_create = self
            .pending_default_create
            .as_ref()
            .filter(|pending| pending.matches_action(&completion.action))
            .cloned();
        match completion.result {
            Ok(()) => {
                if let Some(queue_id) = completion.queue_id.as_deref() {
                    self.operation_queue.mark_done(queue_id);
                }
                if let Some(key) = completion.focus_after_transfer.as_deref() {
                    tx.focus_when_shown(key, true);
                }
                let status =
                    completion.action.success_status().unwrap_or_else(|| {
                        match &completion.action {
                            FileAction::CopyPath {
                                path,
                                fixture_clipboard_only,
                            } => {
                                let clipboard = if *fixture_clipboard_only {
                                    "fixture clipboard"
                                } else {
                                    "system clipboard"
                                };
                                format!("Copied path to {clipboard}: {path}")
                            }
                            FileAction::CreateSymlink { .. } => "Symbolic link created".into(),
                            _ => progress.as_ref().map_or_else(
                                || format!("{} completed", completion.action.label()),
                                |progress| {
                                    format!(
                                        "{} completed after {} of {} items",
                                        completion.action.label(),
                                        progress.current,
                                        progress.total
                                    )
                                },
                            ),
                        }
                    });
                self.set_completion_status(&completion.action, copy_status_is_current, status);
                if let Some(pending) = default_create.as_ref() {
                    self.finish_default_create(pending, tx);
                }
                self.conflict_prompt = None;
                if let FileAction::Open { path, .. } = &completion.action {
                    self.record_recent_file(path);
                }
                if let FileAction::Rename { path, new_name } = &completion.action {
                    self.finish_rename_after_success(path, new_name);
                }
                if matches!(&completion.action, FileAction::BatchRename { .. }) {
                    self.batch_rename = None;
                }
                if completion.clear_clipboard_on_success
                    && completion.action.is_cut_transfer()
                    && completion.clipboard_revision == self.clipboard_revision
                {
                    self.clipboard = None;
                    self.clipboard_revision = self.clipboard_revision.wrapping_add(1);
                }
                if completion.remember_destination_on_success {
                    let destination = match &completion.action {
                        FileAction::Copy { destination, .. }
                        | FileAction::Move { destination, .. } => Some(destination.clone()),
                        _ => None,
                    };
                    if let Some(destination) = destination {
                        self.remember_recent_destination(destination);
                    }
                }
                if completion.action.refresh_after_success() {
                    if completion.refresh_visible_panes {
                        self.refresh_visible_panes_for_paths(&completion.refresh_paths);
                    } else if let Some(refresh_path) = completion.refresh_path.as_ref() {
                        self.refresh_visible_panes_for_paths(std::slice::from_ref(refresh_path));
                    }
                }
            }
            Err(CoreError::DestinationConflict(item_name)) => {
                if default_create.is_some() {
                    self.pending_default_create = None;
                }
                if let FileAction::Rename { path, .. } = &completion.action
                    && matches!(
                        self.name_action.as_ref(),
                        Some(NameAction::Rename { path: editing }) if editing == path
                    )
                {
                    self.set_completion_status(
                        &completion.action,
                        copy_status_is_current,
                        format!("Rename failed: {item_name} already exists"),
                    );
                    tx.focus_when_shown("file-action-name", true);
                    if let Some(refresh_path) = completion.refresh_path.as_ref() {
                        self.refresh_visible_panes_for_paths(std::slice::from_ref(refresh_path));
                    }
                    self.dispatch_next_transfer();
                    return true;
                }
                if matches!(&completion.action, FileAction::BatchRename { .. }) {
                    self.batch_rename = None;
                    self.set_completion_status(
                        &completion.action,
                        copy_status_is_current,
                        format!("Batch rename failed: {item_name} already exists"),
                    );
                    if completion.refresh_path.as_deref() == Some(self.current_path.as_str()) {
                        self.start_listing();
                    }
                } else {
                    let queue_message = format!("Destination conflict: {item_name}");
                    self.set_completion_status(
                        &completion.action,
                        copy_status_is_current,
                        format!(
                            "{} needs a choice for {item_name}",
                            completion.action.label()
                        ),
                    );
                    self.conflict_prompt = Some(ConflictPrompt {
                        action: completion.action,
                        item_name,
                        clear_clipboard_on_success: completion.clear_clipboard_on_success,
                        remember_destination_on_success: completion.remember_destination_on_success,
                        queue_id: completion.queue_id.clone(),
                        focus_after_transfer: completion.focus_after_transfer.clone(),
                        clipboard_revision: completion.clipboard_revision,
                    });
                    if let Some(queue_id) = completion.queue_id.as_deref() {
                        self.operation_queue
                            .mark_needs_choice(queue_id, queue_message);
                        self.set_operation_panel_collapsed(false);
                    }
                }
            }
            Err(CoreError::Cancelled) => {
                if default_create.is_some() {
                    self.pending_default_create = None;
                }
                if let Some(queue_id) = completion.queue_id.as_deref() {
                    self.operation_queue.mark_cancelled(queue_id);
                }
                let is_batch_rename = matches!(&completion.action, FileAction::BatchRename { .. });
                if completion.refresh_visible_panes {
                    self.refresh_visible_panes_for_paths(&completion.refresh_paths);
                } else if is_batch_rename {
                    self.batch_rename = None;
                    if completion.refresh_path.as_deref() == Some(self.current_path.as_str()) {
                        self.start_listing();
                    }
                }
                let status = progress.as_ref().map_or_else(
                    || format!("{} cancelled", completion.action.label()),
                    |progress| {
                        format!(
                            "{} cancelled after {} of {} items",
                            completion.action.label(),
                            progress.current,
                            progress.total
                        )
                    },
                );
                self.set_completion_status(&completion.action, copy_status_is_current, status);
                self.conflict_prompt = None;
            }
            Err(error) => {
                if default_create.is_some() {
                    self.pending_default_create = None;
                }
                if let (Some(queue_id), Some(retry)) = (completion.queue_id.as_deref(), queue_retry)
                {
                    let message = error.to_string();
                    let retryable = !message.contains('\n');
                    self.operation_queue
                        .mark_failed(queue_id, message, retryable, retry);
                    self.set_operation_panel_collapsed(false);
                }
                if completion.refresh_visible_panes {
                    self.refresh_visible_panes_for_paths(&completion.refresh_paths);
                } else if matches!(&completion.action, FileAction::BatchRename { .. }) {
                    self.batch_rename = None;
                    if completion.refresh_path.as_deref() == Some(self.current_path.as_str()) {
                        self.start_listing();
                    }
                }
                let status = progress.as_ref().map_or_else(
                    || format!("{} failed: {error}", completion.action.label()),
                    |progress| {
                        format!(
                            "{} failed after {} of {} items: {error}",
                            completion.action.label(),
                            progress.current,
                            progress.total
                        )
                    },
                );
                self.set_completion_status(&completion.action, copy_status_is_current, status);
                self.conflict_prompt = None;
            }
        }
        self.dispatch_next_transfer();
        true
    }

    pub(crate) fn persist_settings(&mut self) {
        if self.settings.enable_tabs {
            self.update_saved_tab_state();
        }
        self.scroll_save_due = None;
        self.settings.startup_path = self.current_path.clone();
        if self.settings == self.settings_baseline {
            return;
        }
        match self
            .profile_writes
            .persist_settings(&self.settings_baseline, &self.settings)
        {
            Ok(settings) => {
                self.settings = settings;
                self.settings_baseline = self.settings.clone();
                self.settings_error = None;
            }
            Err(error) => self.settings_error = Some(error.to_string()),
        }
    }

    pub(crate) fn set_tabs_enabled(&mut self, enabled: bool) {
        if self.settings.enable_tabs == enabled {
            return;
        }
        if enabled {
            let (shared_settings, _) = self.profile_writes.snapshot();
            self.settings.tab_state = shared_settings
                .tab_state
                .or(self.settings.tab_state.clone());
            self.settings.enable_tabs = true;
            self.restore_tabs_after_enable();
        } else {
            self.update_saved_tab_state();
            self.settings.enable_tabs = false;
        }
        self.persist_settings();
    }

    fn update_saved_tab_state(&mut self) {
        self.store_active_tab();
        let mut remaining_selection_units = MAX_SAVED_SELECTION_UTF16_TOTAL;
        let active_tab_index = self
            .tabs
            .iter()
            .position(|tab| tab.id == self.active_tab_id);
        let mut saved_tabs = (0..self.tabs.len())
            .map(|_| None)
            .collect::<Vec<Option<Tab>>>();
        if let Some(index) = active_tab_index {
            saved_tabs[index] = Some(self.tabs[index].saved(&mut remaining_selection_units));
        }
        for (index, tab) in self.tabs.iter().enumerate() {
            if Some(index) != active_tab_index {
                saved_tabs[index] = Some(tab.saved(&mut remaining_selection_units));
            }
        }
        self.settings.tab_state = Some(TabState {
            tabs: saved_tabs.into_iter().flatten().collect(),
            active_tab_id: self.active_tab_id.clone(),
        });
        self.selection_persist_at = None;
    }

    fn restore_tabs_after_enable(&mut self) {
        self.clear_tab_switch_surfaces();
        let (tabs, active_tab_id, next_tab_id) =
            initial_tabs(&self.settings, self.current_path.clone());
        let Some(active) = tabs.iter().find(|tab| tab.id == active_tab_id).cloned() else {
            return;
        };
        self.tabs = tabs;
        self.active_tab_id = active_tab_id;
        self.next_tab_id = next_tab_id;
        self.current_path = active.path;
        self.address.text = self.current_path.clone();
        self.history = active.history;
        self.history_index = active.history_index;
        self.selected_path = active.selected_path;
        self.selected_paths = active.selected_paths;
        self.selection_anchor = self.selected_path.clone();
        self.selection_focus_path = self.selected_path.clone();
        self.selection_persist_at = None;
        self.settings.startup_path = self.current_path.clone();
        self.dual_pane.tab_id = self.active_tab_id.clone();
        self.tab_scroll_reveal = Some(self.active_tab_id.clone());
        self.file_scroll.invalidate();
        self.pending_scroll_restore = None;
        self.scroll_save_due = None;
        self.reveal = None;
        self.items.clear();
        self.loading = false;
        self.listing_error = None;
        self.action_status = None;
        self.context_menu_path = None;
        self.context_menu_pane = None;
        self.background_context_menu = None;
        self.tab_context_menu_target = None;
        self.tab_context_menu_point = None;
        self.sync_directory_watcher();
        if self.view_mode() == ViewMode::Column {
            self.rebuild_column_view(false);
        } else {
            self.cancel_column_listings();
        }
        self.start_listing();
        self.queue_active_scroll_restore();
        if self.settings.dual_pane_enabled {
            self.start_dual_listing();
        }
    }

    fn start_listing(&mut self) {
        self.begin_listing(false);
    }

    fn start_dual_listing(&mut self) {
        if !self.settings.dual_pane_enabled || self.dual_pane.path.trim().is_empty() {
            return;
        }
        if let Some(previous) = self.dual_pane.operation_id.take() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(previous).await;
            });
        }
        self.dual_pane.generation = self.dual_pane.generation.wrapping_add(1);
        let generation = self.dual_pane.generation;
        let path = self.dual_pane.path.clone();
        let tab_id = self.active_tab_id.clone();
        let operation_id = shell_windows::next_operation_id("browser-dual-directory");
        self.dual_pane.operation_id = Some(operation_id.clone());
        self.dual_pane.tab_id = tab_id.clone();
        self.dual_pane.loading = true;
        self.dual_pane.error = None;
        self.dual_pane.items.clear();
        self.dual_pane.reveal = None;
        self.dual_pane.list_version = self.dual_pane.list_version.wrapping_add(1);

        let include_hidden = self.settings.show_hidden_files;
        let sink: Arc<dyn EventSink> = Arc::new(NullSink);
        let sender = self.dual_pane.sender.clone();
        let wake = self.waker.clone();
        let delay_fixture_listing = self.fixture_dual_delay;
        self.fixture_dual_delay = false;
        tokio::spawn(async move {
            if delay_fixture_listing {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            let result = directory::get_directory_contents(
                path.clone(),
                Some(operation_id),
                Some(include_hidden),
                Some(false),
                sink,
            )
            .await;
            if let (Ok(()), Some(wake)) = (
                sender.send(shell_dual_pane::ListingCompletion {
                    generation,
                    tab_id,
                    path,
                    result,
                }),
                wake,
            ) {
                wake();
            }
        });
    }

    pub(crate) fn refresh_current_folder(&mut self) {
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            self.refresh_dual_pane();
            return;
        }
        if self.is_home()
            || self.current_path.is_empty()
            || self.loading
            || self.action_busy()
            || self.name_action.is_some()
            || self.batch_rename.is_some()
            || self.conflict_prompt.is_some()
            || self.archive.busy
            || self.search.open
            || self.duplicates.open
            || self.properties.open
            || self.recovery_open
            || self.context_menu_path.is_some()
            || self.tab_context_menu_target.is_some()
        {
            return;
        }
        self.refresh_git_status(true);
        self.start_listing();
    }

    pub(crate) fn refresh_git_status(&mut self, force: bool) {
        self.git_status.refresh(
            &self.current_path,
            &self.active_tab_id,
            self.git_status_settings(force),
            self.waker.clone(),
        );
    }

    fn git_status_settings(&self, force: bool) -> GitStatusSettings {
        GitStatusSettings {
            enabled: self.settings.enable_git_status,
            include_untracked: self.settings.git_include_untracked,
            show_branch: self.settings.status_bar_items.git_branch,
            force,
            fixture_delay_ms: self.fixture_git_delay_ms,
            fixture_root: self.fixture_git_root.clone(),
        }
    }

    fn poll_git_status_watcher(&mut self, tx: &mut Tx) {
        let settings = self.git_status_settings(false);
        if let Some(due) = self.git_status.poll_watcher_refresh(
            self.watch_registered,
            &settings,
            self.waker.clone(),
        ) {
            tx.wake_after(due.saturating_duration_since(Instant::now()));
        }
    }

    pub(crate) fn git_status_for_path(&self, path: &str) -> Option<&'static str> {
        self.git_status.status_for_path(path)
    }

    pub(crate) fn git_status_version(&self) -> u64 {
        self.git_status.version()
    }

    fn start_watcher_listing(&mut self) {
        self.begin_listing(true);
    }

    fn begin_listing(&mut self, watcher_refresh: bool) {
        self.refresh_git_status(watcher_refresh);
        if self.is_home() {
            self.begin_home_listing();
            return;
        }
        self.capture_active_scroll_position();
        self.watch_refresh_due = None;
        self.home_generation = self.home_generation.wrapping_add(1);
        self.home_dashboard.loading = false;
        if let Some(previous) = self.operation_id.take() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(previous).await;
            });
        }
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.update_pending_scroll_listing(ScrollListing::Directory(generation));
        let path = self.current_path.clone();
        if !watcher_refresh && self.view_mode() == ViewMode::Column {
            self.column_view.mark_loading(&path);
        }
        let operation_id = shell_windows::next_operation_id("browser-directory");
        self.operation_id = Some(operation_id.clone());
        self.loading = !watcher_refresh;
        self.listing_error = None;
        if !watcher_refresh {
            self.items.clear();
        }
        self.list_version = self.list_version.wrapping_add(1);

        let include_hidden = self.settings.show_hidden_files;
        let tab_id = self.active_tab_id.clone();
        let sink: Arc<dyn EventSink> = Arc::new(NullSink);
        let sender = self.sender.clone();
        let wake = self.waker.clone();
        let fixture_delay_listing = self.fixture_listing_delay && !watcher_refresh;
        if fixture_delay_listing {
            self.fixture_listing_delay = false;
        }
        tokio::spawn(async move {
            if fixture_delay_listing {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            let result = directory::get_directory_contents(
                path.clone(),
                Some(operation_id),
                Some(true),
                Some(false),
                sink,
            )
            .await;
            // List hidden entries too and drop them here, so the status bar can count them.
            let mut hidden_count = 0;
            let result = result.map(|mut items| {
                if !include_hidden {
                    let before = items.len();
                    items.retain(|item| !item.is_hidden);
                    hidden_count = before - items.len();
                }
                items
            });
            if let (Ok(()), Some(wake)) = (
                sender.send(ListingCompletion {
                    generation,
                    tab_id,
                    path,
                    result,
                    hidden_count,
                }),
                wake,
            ) {
                wake();
            }
        });
    }

    fn begin_home_listing(&mut self) {
        self.capture_active_scroll_position();
        self.close_preview_panel();
        self.watch_refresh_due = None;
        self.home_generation = self.home_generation.wrapping_add(1);
        let generation = self.home_generation;
        self.update_pending_scroll_listing(ScrollListing::Home(generation));
        if let Some(previous) = self.operation_id.take() {
            tokio::spawn(async move {
                let _ = directory::cancel_directory_contents(previous).await;
            });
        }
        self.generation = self.generation.wrapping_add(1);
        self.loading = true;
        self.listing_error = None;
        self.items.clear();
        self.selected_path = None;
        self.selected_paths.clear();
        self.selection_anchor = None;
        self.selection_focus_path = None;
        self.selection_persist_at = None;
        self.store_active_selection();
        self.list_version = self.list_version.wrapping_add(1);
        self.home_dashboard = shell_home::HomeDashboard::loading();

        let home_folder = self.home_folder.clone();
        let locations = self.home_locations.clone();
        let settings = self.settings.clone();
        let home_settings = self.home_settings.clone();
        let fixture_drives = self.fixture_home_drives;
        let fixture_delay = self.fixture_home_delay;
        let tab_id = self.active_tab_id.clone();
        let sender = self.home_sender.clone();
        let wake = self.waker.clone();
        tokio::spawn(async move {
            let result = shell_home::load_dashboard(
                home_folder,
                locations,
                settings,
                home_settings,
                fixture_drives,
                fixture_delay,
            )
            .await;
            if let (Ok(()), Some(wake)) = (
                sender.send(HomeDashboardCompletion {
                    generation,
                    tab_id,
                    result,
                }),
                wake,
            ) {
                wake();
            }
        });
    }

    pub(crate) fn visible_status(&self) -> String {
        if let Some(status) = &self.action_status {
            return self
                .watch_error
                .as_ref()
                .map_or_else(|| status.clone(), |error| format!("{status} · {error}"));
        }
        if let Some(error) = &self.listing_error {
            return format!("Could not open {}: {error}", self.current_path);
        }
        if let Some(error) = &self.settings_error {
            return format!("Settings could not be saved: {error}");
        }
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            if let Some(error) = &self.dual_pane.error {
                return format!("Could not open {}: {error}", self.dual_pane.path);
            }
            if self.dual_pane.loading {
                return format!("Loading {}…", self.dual_pane.path);
            }
            let selected = match self.dual_pane.selected_paths.len() {
                0 => String::new(),
                1 => self
                    .dual_pane
                    .selected_path
                    .as_deref()
                    .and_then(|path| self.dual_pane.items.iter().find(|item| item.path == path))
                    .map(|item| format!(" · Selected {}", item.name))
                    .unwrap_or_default(),
                count => format!(" · {count} selected"),
            };
            return format!(
                "{} items{} · {}",
                self.dual_pane.items.len(),
                selected,
                self.dual_pane.path
            );
        }
        if let Some(error) = &self.watch_error {
            return error.clone();
        }
        if self.search.open {
            if self.search.is_global {
                return if self.search.in_contents {
                    "Search in your Home folder".into()
                } else {
                    "Search indexed locations".into()
                };
            }
            return format!("Search in {}", self.current_path);
        }
        if self.loading {
            return if self.is_home() {
                "Loading Home…".into()
            } else {
                format!("Loading {}…", self.current_path)
            };
        }
        if self.is_home() {
            let count_label = |count: usize, singular: &str, plural: &str| {
                format!("{count} {}", if count == 1 { singular } else { plural })
            };
            return format!(
                "Home · {} quick access · {} · {} · {}",
                self.home_dashboard
                    .quick_access
                    .iter()
                    .filter(|item| item.visible)
                    .count(),
                count_label(
                    self.home_dashboard.recent_items.len(),
                    "recent item",
                    "recent items",
                ),
                count_label(self.home_dashboard.bookmarks.len(), "bookmark", "bookmarks"),
                count_label(self.home_dashboard.drives.len(), "drive", "drives"),
            );
        }
        let selected = match self.selected_paths.len() {
            0 => String::new(),
            1 => self
                .selected_path
                .as_deref()
                .and_then(|path| self.items.iter().find(|item| item.path == path))
                .map(|item| format!(" · Selected {}", item.name))
                .unwrap_or_default(),
            count => {
                let primary = self
                    .selected_path
                    .as_deref()
                    .and_then(|path| self.items.iter().find(|item| item.path == path))
                    .map_or_else(|| "unknown".to_owned(), |item| item.name.clone());
                format!(" · {count} selected · Primary {primary}")
            }
        };
        format!(
            "{} items{} · {}",
            self.items.len(),
            selected,
            self.current_path
        )
    }

    pub(crate) fn history_can_back(&self) -> bool {
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            return self.dual_pane.history_index > 0;
        }
        self.history_index > 0
    }

    pub(crate) fn history_can_forward(&self) -> bool {
        if self.settings.dual_pane_enabled && self.settings.active_pane == ActivePane::Right {
            return self.dual_pane.history_index + 1 < self.dual_pane.history.len();
        }
        self.history_index + 1 < self.history.len()
    }

    fn move_selection(&mut self, delta: isize, extend: bool) {
        if self.items.is_empty() {
            return;
        }
        let current = self
            .selection_focus_path
            .as_deref()
            .and_then(|path| self.items.iter().position(|item| item.path == path));
        let next = match current {
            None if delta < 0 => self.items.len() - 1,
            None => 0,
            Some(index) => index.saturating_add_signed(delta).min(self.items.len() - 1),
        };
        self.select_index(next, extend);
    }

    fn type_to_select(&mut self, typed: &str) -> bool {
        let now = Instant::now();
        if self
            .typeahead_at
            .is_none_or(|then| now.duration_since(then) > Duration::from_millis(700))
        {
            self.typeahead.clear();
        }
        self.typeahead.push_str(typed);
        self.typeahead_at = Some(now);
        let prefix = self.typeahead.to_lowercase();
        let start = self
            .selection_focus_path
            .as_deref()
            .and_then(|path| self.items.iter().position(|item| item.path == path))
            .map_or(0, |index| (index + 1) % self.items.len().max(1));
        for offset in 0..self.items.len() {
            let index = (start + offset) % self.items.len();
            if self.items[index].name.to_lowercase().starts_with(&prefix) {
                self.select(index);
                return true;
            }
        }
        false
    }

    fn prune_selection_to_listing(&mut self) {
        let previous = self.selected_paths.clone();
        let previous_primary = self.selected_path.clone();
        let previous_anchor = self.selection_anchor.clone();
        let previous_focus = self.selection_focus_path.clone();
        self.order_selection_by_listing();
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
        if self
            .selection_focus_path
            .as_ref()
            .is_none_or(|path| !self.selected_paths.contains(path))
        {
            self.selection_focus_path = self.selected_path.clone();
        }
        if previous != self.selected_paths
            || previous_primary != self.selected_path
            || previous_anchor != self.selection_anchor
            || previous_focus != self.selection_focus_path
        {
            self.store_active_selection();
            self.schedule_selection_persist();
        }
    }
}

fn platform_primary_modifier(mods: Mods) -> bool {
    if cfg!(target_os = "macos") {
        mods.cmd
    } else {
        mods.ctrl || mods.cmd
    }
}

fn allocate_unique_tab_id(occupied: &mut HashSet<String>, next_id: &mut u64) -> String {
    let attempts = occupied.len().saturating_add(1);
    for _ in 0..attempts {
        let id = format!("tab-{}", *next_id);
        *next_id = (*next_id).wrapping_add(1);
        if occupied.insert(id.clone()) {
            return id;
        }
    }
    unreachable!("a unique tab ID exists within the configured tab limit")
}

pub(crate) fn sidebar_tree_child_key(parent: &str, name: &str) -> String {
    format!("{parent}/{}:{name}", name.len())
}

fn initial_tabs(settings: &Settings, fallback_path: String) -> (Vec<BrowserTab>, String, u64) {
    let saved_state = settings.tab_state.as_ref();
    let mut tabs = Vec::new();
    let saved_tabs = saved_state.map_or(&[][..], |saved| saved.tabs.as_slice());
    let mut occupied_ids: HashSet<String> = saved_tabs.iter().map(|tab| tab.id.clone()).collect();
    let mut seen_ids = HashSet::new();
    let mut next_id = saved_tabs
        .iter()
        .filter_map(|tab| {
            tab.id
                .strip_prefix("tab-")
                .and_then(|id| id.parse::<u64>().ok())
        })
        .max()
        .map_or(1, |number| number.wrapping_add(1));
    if let Some(saved) = saved_state {
        for persisted in &saved.tabs {
            let mut tab = BrowserTab::from_saved(persisted);
            if !seen_ids.insert(tab.id.clone()) {
                tab.id = allocate_unique_tab_id(&mut occupied_ids, &mut next_id);
            }
            tabs.push(tab);
        }
    }
    if tabs.is_empty() {
        let id = allocate_unique_tab_id(&mut occupied_ids, &mut next_id);
        tabs.push(BrowserTab::new(id, fallback_path));
    }
    let active_tab_id = saved_state
        .map(|saved| saved.active_tab_id.as_str())
        .filter(|id| tabs.iter().any(|tab| tab.id == *id))
        .unwrap_or_else(|| tabs[0].id.as_str())
        .to_owned();
    (tabs, active_tab_id, next_id)
}

fn resolve_user_path(path: &str, home: &str) -> PathBuf {
    if path == "~" {
        return PathBuf::from(home);
    }
    if let Some(suffix) = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
        return Path::new(home).join(suffix);
    }
    PathBuf::from(path)
}

fn state_without_config() -> BrowserState {
    let current_path = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .to_string_lossy()
        .into_owned();
    let paths: Arc<dyn PathProvider> = Arc::new(StdPathProvider);
    let settings = Settings::default();
    let home_settings = HomeSettings::default();
    let config = ShellConfig {
        paths: paths.clone(),
        window_key: shell_windows::next_window_key(),
        profile_writes: Arc::new(ProfileWrites::new(
            paths,
            settings.clone(),
            home_settings.clone(),
        )),
        trace_native_windows: false,
        native_window_fixture: None,
        column_root: None,
        settings,
        home_settings,
        startup_path: current_path,
        home_folder: std::env::var("HOME").unwrap_or_else(|_| ".".into()),
        locations: Vec::new(),
        lifecycle: None,
        fixture_copy_sources: Vec::new(),
        transfer_progress_gate: None,
        fixture_clipboard_only: false,
        fixture_inbound_clipboard: Ok(None),
        fixture_inbound_clipboard_delay_ms: 0,
        tour_prompt_eligible: Arc::new(AtomicBool::new(false)),
        fixture_copy_delay: false,
        fixture_git_delay_ms: 0,
        fixture_git_root: None,
        fixture_native_action_error: None,
        tour_fixture: false,
        fixture_home_drives: false,
        fixture_home_delay: false,
        fixture_dual_delay: false,
        fixture_listing_delay: false,
        delete_backend: DeleteBackend::Disabled(
            "Delete is disabled outside a configured shell run".into(),
        ),
        fixture_delete_root: None,
        open_with_backend: Arc::new(SystemOpenWithBackend),
    };
    BrowserState::new(config)
}

fn fixture_scene(_state: &mut BrowserState) {}

fn app_spec() -> AppSpec<BrowserState> {
    AppSpec {
        scenes: &[("browser-fixture", fixture_scene)],
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new(
            "IYERIS",
            WINDOW_SIZE,
            state_without_config,
            shell_view::view,
        )
    }
}

pub(crate) fn make_app(config: ShellConfig, minimized: bool) -> App<BrowserState> {
    let trace_native_windows = config.trace_native_windows;
    let config_minimize_to_tray = config.settings.minimize_to_tray;
    let native_menu_enabled = config.settings.native_menu_enabled;
    let fixture = config.native_window_fixture.clone();
    let window_key = config.window_key.clone();
    let keep_running = config_minimize_to_tray && shell_desktop::is_initialized();
    let mut app = App::new(app_spec()).init(move || {
        let mut state = BrowserState::new(config);
        state.system.keep_running = keep_running;
        state
    });
    app = shell_desktop::add_native_menu(app, native_menu_enabled);
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        app = app.titlebar(Titlebar::new(TITLEBAR_HEIGHT));
    }
    // Minimize to tray (v3 `minimizeToTray`): with the tray up, closing hides the window and the
    // tray brings it back. Read when the window opens, as Rune fixes `keep_running` then.
    if keep_running {
        app = app.keep_running();
    }
    app = app
        .on_close(close_window)
        .on_quit(finish_window_lifecycle)
        .on_focus(window_focus_changed);
    shell_desktop::register_window(&window_key, app.handle());
    if let Some(fixture) = fixture.clone() {
        app = app.on_window(move |window| fixture.native_created(window));
    } else if trace_native_windows {
        app = app.on_window(|window| {
            eprintln!(
                "[Window] created key={} native={:?}",
                window.key(),
                window.window_number()
            );
        });
    }
    if shell_desktop::is_initialized() {
        let handle: AppHandle<BrowserState> = app.handle();
        let first_ready = Arc::new(AtomicBool::new(false));
        app = app.on_ready(move |_| {
            if !first_ready.swap(true, AtomicOrdering::AcqRel) {
                match shell_desktop::install_tray() {
                    Ok(()) if minimized => handle.minimize(),
                    Ok(()) => {}
                    Err(error) => {
                        eprintln!("[Desktop] tray setup failed: {error}");
                        if minimized {
                            handle.show();
                            handle.focus();
                        }
                    }
                }
            }
        });
    }
    if let Some(fixture) = fixture {
        fixture.register_app(&window_key, app.handle());
    }
    app
}

/// A close that the tray keeps alive only hides the window; every other close tears it down.
fn close_window(state: &mut BrowserState, tx: &mut Tx) {
    let hide_to_tray = state.system.keep_running
        && state.settings.minimize_to_tray
        && !rune::quitting()
        && shell_desktop::tray_installed()
        && state.native_window_fixture.is_none();
    if hide_to_tray {
        state.persist_settings();
        return;
    }
    finish_window_lifecycle(state, tx);
    // A window opened with `keep_running` would stay alive, unregistered, after its setting was
    // turned off; when it was the last one, end the app as an ordinary last close does.
    if shell_desktop::is_initialized() && shell_desktop::window_count() == 0 {
        tx.quit();
    }
}

fn finish_window_lifecycle(state: &mut BrowserState, _tx: &mut Tx) {
    shell_desktop::unregister_window(state.window_key());
    state.zoom.clear_popup();
    state.persist_settings();
    if state.fixture_clipboard_only
        && let Some(summary) = state
            .inspector_checksum
            .take_audit_summary(state.window_focused)
    {
        eprintln!("[IYERIS_CHECKSUM_AUDIT] {summary}");
    }
    state.cancel_active_jobs();
    state.stop_directory_watcher();
    if let Some(fixture) = &state.native_window_fixture {
        fixture.mark_closed(
            state.window_key(),
            &state.current_path,
            state.fixture_focused,
            &state.settings,
            &state.home_settings,
        );
    }
}

fn window_focus_changed(state: &mut BrowserState, focused: bool, _tx: &mut Tx) {
    state.window_focus_changed(focused);
    shell_desktop::focus_changed(state.window_key(), focused);
}

pub fn system_locations(runtime: &tokio::runtime::Runtime) -> (String, Vec<SidebarLocation>) {
    let home = runtime
        .block_on(directory::get_home_directory())
        .unwrap_or_else(|_| {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .to_string_lossy()
                .into_owned()
        });
    let mut locations = vec![
        SidebarLocation {
            key: "location-home".into(),
            label: "Home".into(),
            path: shell_home::HOME_URI.into(),
        },
        SidebarLocation {
            key: "location-userhome".into(),
            label: "Home Folder".into(),
            path: home.clone(),
        },
    ];
    for (id, label) in [
        ("desktop", "Desktop"),
        ("documents", "Documents"),
        ("downloads", "Downloads"),
        ("pictures", "Pictures"),
        ("music", "Music"),
        ("videos", "Videos"),
    ] {
        match runtime.block_on(directory::get_special_directory(id.to_owned())) {
            Ok(path)
                if Path::new(&path).is_dir()
                    && !locations.iter().any(|location| location.path == path) =>
            {
                locations.push(SidebarLocation {
                    key: format!("location-{id}"),
                    label: label.into(),
                    path,
                });
            }
            _ => {}
        }
    }
    (home, locations)
}

pub fn fixture_locations(root: &Path) -> (String, Vec<SidebarLocation>) {
    let home_path = root.join("isolated-home");
    let home = home_path.to_string_lossy().into_owned();
    let mut locations = vec![
        SidebarLocation {
            key: "location-home".into(),
            label: "Home".into(),
            path: shell_home::HOME_URI.into(),
        },
        SidebarLocation {
            key: "location-userhome".into(),
            label: "Home Folder".into(),
            path: home.clone(),
        },
    ];
    for (id, label) in [
        ("desktop", "Desktop"),
        ("documents", "Documents"),
        ("downloads", "Downloads"),
        ("pictures", "Pictures"),
        ("music", "Music"),
        ("videos", "Videos"),
    ] {
        let path = home_path.join(label).to_string_lossy().into_owned();
        if Path::new(&path).is_dir() {
            locations.push(SidebarLocation {
                key: format!("location-{id}"),
                label: label.into(),
                path,
            });
        }
    }
    (home, locations)
}

fn configured_state(mut config: ShellConfig) -> ShellConfig {
    config.startup_path = if config.settings.startup_path.trim().is_empty() {
        shell_home::HOME_URI.to_owned()
    } else {
        config.settings.startup_path.clone()
    };
    config
}

#[derive(Clone, Debug, Default)]
pub struct FixtureOptions {
    initialize_recovery: bool,
    transfer_two_sources: bool,
    watch_directory: bool,
    native_window_fixture: bool,
    home_delay: bool,
    dual_delay: bool,
    listing_delay: bool,
    copy_delay: bool,
    fixture_inbound_clipboard: bool,
    fixture_inbound_clipboard_delay_ms: u64,
    git_delay_ms: u64,
    index_pause_after: Option<usize>,
    delete: bool,
    delete_permission_path: Option<String>,
    open_with_mode: FixtureOpenWithMode,
    fixture_native_action_error: Option<String>,
    tour_fixture: bool,
}

impl FixtureOptions {
    pub fn from_args(args: &[String]) -> Self {
        let has_flag = |flag: &str| args.iter().any(|arg| arg == flag);
        Self {
            initialize_recovery: has_flag("--iyeris-fixture-recovery"),
            transfer_two_sources: has_flag("--iyeris-fixture-transfer-two-sources"),
            watch_directory: has_flag("--iyeris-fixture-watch"),
            native_window_fixture: false,
            home_delay: has_flag("--iyeris-fixture-home-delay"),
            dual_delay: has_flag("--iyeris-fixture-dual-delay"),
            listing_delay: has_flag("--iyeris-fixture-list-delay"),
            copy_delay: has_flag("--iyeris-fixture-copy-delay"),
            fixture_inbound_clipboard: has_flag("--iyeris-fixture-inbound-clipboard"),
            fixture_inbound_clipboard_delay_ms: args
                .iter()
                .find_map(|argument| {
                    argument
                        .strip_prefix("--iyeris-fixture-inbound-clipboard-delay-ms=")
                        .and_then(|value| value.parse::<u64>().ok())
                })
                .unwrap_or_default()
                .min(10_000),
            git_delay_ms: args
                .iter()
                .find_map(|argument| {
                    argument
                        .strip_prefix("--iyeris-fixture-git-delay-ms=")
                        .and_then(|value| value.parse::<u64>().ok())
                })
                .unwrap_or_default()
                .min(10_000),
            index_pause_after: args.iter().find_map(|argument| {
                argument
                    .strip_prefix("--iyeris-fixture-index-pause-after=")
                    .and_then(|value| value.parse::<usize>().ok())
                    .filter(|value| *value > 0)
            }),
            delete: has_flag("--iyeris-fixture-delete"),
            delete_permission_path: args.iter().find_map(|argument| {
                argument
                    .strip_prefix("--iyeris-fixture-delete-permission=")
                    .map(str::to_owned)
            }),
            open_with_mode: FixtureOpenWithMode::from_args(args),
            fixture_native_action_error: args.iter().find_map(|argument| {
                let action = argument.strip_prefix("--iyeris-fixture-native-action-error=")?;
                ["terminal", "share", "app-launch"]
                    .contains(&action)
                    .then(|| action.to_owned())
            }),
            tour_fixture: has_flag("--iyeris-fixture-tour"),
        }
    }
}

pub fn fixture_config(
    root: PathBuf,
    home: String,
    locations: Vec<SidebarLocation>,
    options: FixtureOptions,
) -> ShellConfig {
    iyeris_core::indexer::set_fixture_scan_pause_after(options.index_pause_after);
    let fixture_inbound_clipboard = if options.fixture_inbound_clipboard {
        shell_inbound_clipboard::load_fixture_payload(&root)
    } else {
        Ok(None)
    };
    let paths: Arc<dyn PathProvider> = Arc::new(
        FixedPathProvider::new(root.join("profile"), root.join("cache"))
            .with_log_dir(root.join("logs")),
    );
    if options.initialize_recovery {
        match paths.app_data_dir() {
            Ok(app_data_dir) => {
                if let Err(error) = iyeris_core::recovery::initialize_app_data(&app_data_dir) {
                    eprintln!("[Shell] Fixture recovery is unavailable: {error}");
                }
            }
            Err(error) => eprintln!("[Shell] Fixture recovery path is unavailable: {error}"),
        }
    }
    if let Err(error) = settings_v4::import_v3(paths.as_ref()) {
        eprintln!("[Shell] Fixture settings import failed; the next run retries: {error}");
    }
    let (settings, settings_load_failed) = match settings_v4::load_settings(paths.as_ref()) {
        Ok(settings) => (settings, false),
        Err(error) => {
            eprintln!("[Shell] Fixture settings could not be loaded: {error}");
            (
                Settings {
                    enable_indexer: false,
                    ..Settings::default()
                },
                true,
            )
        }
    };
    let (settings, tour_prompt_eligible) = if options.tour_fixture {
        record_launch_count(paths.as_ref(), settings, !settings_load_failed)
    } else {
        (settings, false)
    };
    let _ = iyeris_core::indexer::set_default_index_locations_override(Some(vec![PathBuf::from(
        &home,
    )]));
    let additional_index_locations = if options.native_window_fixture {
        Vec::new()
    } else {
        settings.additional_index_locations.clone()
    };
    if let Err(error) =
        iyeris_core::indexer::set_additional_index_locations(additional_index_locations)
    {
        eprintln!("[Shell] Fixture index locations were rejected; using Home only: {error}");
        let _ = iyeris_core::indexer::set_additional_index_locations(Vec::new());
    }
    if settings_load_failed {
        iyeris_core::indexer::set_enabled(false, None);
    } else if options.native_window_fixture {
        iyeris_core::indexer::set_enabled(false, Some(paths.as_ref()));
    } else if settings.enable_indexer {
        iyeris_core::indexer::set_enabled(true, None);
        iyeris_core::indexer::initialize_index(paths.as_ref());
    } else {
        iyeris_core::indexer::set_enabled(false, Some(paths.as_ref()));
    }
    let home_settings = settings_v4::load_home_settings(paths.as_ref()).unwrap_or_else(|error| {
        eprintln!("[Shell] Fixture Home settings could not be loaded: {error}");
        HomeSettings::default()
    });
    let profile_writes = Arc::new(ProfileWrites::new(
        paths.clone(),
        settings.clone(),
        home_settings.clone(),
    ));
    let fixture_copy_sources = if options.transfer_two_sources {
        vec![
            root.join("isolated-home/Documents/transfer-second.txt")
                .to_string_lossy()
                .into_owned(),
        ]
    } else {
        Vec::new()
    };
    let transfer_progress_gate = options
        .transfer_two_sources
        .then(|| Arc::new(TransferProgressGate::new()));
    let lifecycle = options
        .watch_directory
        .then(|| Arc::new(LifecycleHooks::new()));
    let mut config = configured_state(ShellConfig {
        paths,
        window_key: "main".into(),
        profile_writes,
        trace_native_windows: false,
        native_window_fixture: None,
        column_root: Some(root.join("isolated-home").to_string_lossy().into_owned()),
        settings,
        home_settings,
        startup_path: String::new(),
        home_folder: home,
        locations,
        lifecycle,
        fixture_copy_sources,
        transfer_progress_gate,
        fixture_clipboard_only: false,
        fixture_inbound_clipboard,
        fixture_inbound_clipboard_delay_ms: options.fixture_inbound_clipboard_delay_ms,
        tour_prompt_eligible: Arc::new(AtomicBool::new(tour_prompt_eligible)),
        tour_fixture: options.tour_fixture,
        fixture_copy_delay: options.copy_delay,
        fixture_git_delay_ms: options.git_delay_ms,
        fixture_git_root: Some(root.clone()),
        fixture_native_action_error: options.fixture_native_action_error,
        fixture_home_drives: false,
        fixture_home_delay: false,
        fixture_dual_delay: false,
        fixture_listing_delay: false,
        delete_backend: if options.delete {
            match FixtureDeleteConfig::new(&root, options.delete_permission_path.as_deref()) {
                Ok(config) => DeleteBackend::Fixture(config),
                Err(error) => DeleteBackend::Disabled(format!(
                    "Isolated delete fixture is unavailable: {error}"
                )),
            }
        } else {
            DeleteBackend::Disabled(
                "Delete is disabled in browser fixtures; enable the isolated delete fixture".into(),
            )
        },
        fixture_delete_root: options.delete.then(|| root.clone()),
        open_with_backend: shell_open_with::fixture_backend(root.clone(), options.open_with_mode),
    });
    config.fixture_clipboard_only = true;
    config.fixture_home_drives = true;
    config.fixture_home_delay = options.home_delay;
    config.fixture_dual_delay = options.dual_delay;
    config.fixture_listing_delay = options.listing_delay;
    config
}

pub fn native_window_fixture_config(
    root: PathBuf,
    home: String,
    locations: Vec<SidebarLocation>,
) -> ShellConfig {
    let options = FixtureOptions {
        watch_directory: true,
        native_window_fixture: true,
        ..FixtureOptions::default()
    };
    let mut config = fixture_config(root.clone(), home, locations, options);
    config.trace_native_windows = true;
    config.native_window_fixture = Some(NativeWindowFixture::new(root));
    config
}

pub fn live_config(home: String, locations: Vec<SidebarLocation>) -> ShellConfig {
    let paths: Arc<dyn PathProvider> = Arc::new(StdPathProvider);
    let _ = iyeris_core::indexer::set_default_index_locations_override(None);
    let (startup_report, settings) = iyeris_core::lifecycle::startup_with_settings(paths.clone());
    let profile_ready = startup_report.import.is_some() && !startup_report.settings_load_failed;
    let (settings, tour_prompt_eligible) =
        record_launch_count(paths.as_ref(), settings, profile_ready);
    let home_settings = settings_v4::load_home_settings(paths.as_ref()).unwrap_or_else(|error| {
        eprintln!("[Shell] Home settings could not be loaded: {error}");
        HomeSettings::default()
    });
    let profile_writes = Arc::new(ProfileWrites::new(
        paths.clone(),
        settings.clone(),
        home_settings.clone(),
    ));
    let lifecycle = Arc::new(LifecycleHooks::new());
    configured_state(ShellConfig {
        paths,
        window_key: "main".into(),
        profile_writes,
        trace_native_windows: false,
        native_window_fixture: None,
        column_root: None,
        settings,
        home_settings,
        startup_path: String::new(),
        home_folder: home,
        locations,
        lifecycle: Some(lifecycle),
        fixture_copy_sources: Vec::new(),
        transfer_progress_gate: None,
        fixture_clipboard_only: false,
        fixture_inbound_clipboard: Ok(None),
        fixture_inbound_clipboard_delay_ms: 0,
        tour_prompt_eligible: Arc::new(AtomicBool::new(tour_prompt_eligible)),
        fixture_copy_delay: false,
        fixture_git_delay_ms: 0,
        fixture_git_root: None,
        fixture_native_action_error: None,
        tour_fixture: true,
        fixture_home_drives: false,
        fixture_home_delay: false,
        fixture_dual_delay: false,
        fixture_listing_delay: false,
        delete_backend: DeleteBackend::System,
        fixture_delete_root: None,
        open_with_backend: Arc::new(SystemOpenWithBackend),
    })
}

fn record_launch_count(
    paths: &dyn PathProvider,
    mut settings: Settings,
    profile_ready: bool,
) -> (Settings, bool) {
    if !profile_ready {
        return (settings, false);
    }
    let show_first_launch_prompt =
        settings.launch_count == 0 && !settings.tour_prompt_dismissed && !settings.tour_completed;
    let previous = settings.clone();
    settings.launch_count = settings.launch_count.saturating_add(1);
    match settings_v4::save_settings(paths, &settings) {
        Ok(()) => (settings, show_first_launch_prompt),
        Err(error) => {
            eprintln!(
                "[Shell] Could not persist launch count; first-launch Tour suppressed: {error}"
            );
            (previous, false)
        }
    }
}

pub fn run_fixture(mut config: ShellConfig) -> Result<(), String> {
    config.window_key = "main".into();
    let lifecycle = config.lifecycle.clone();
    let result = make_app(config, false).try_run();
    if let Some(lifecycle) = lifecycle {
        lifecycle.request_shutdown(|| {});
    }
    // Fixture roots are isolated, but their real filesystem scans still use
    // core worker threads. Drain them before the fixture process returns so a
    // paused scan cannot outlive the captured Rune state or write afterward.
    iyeris_core::indexer::shutdown_and_wait();
    result
}

pub(crate) fn run_live(mut config: ShellConfig, minimized: bool) -> LiveRun {
    config.window_key = "main".into();
    shell_desktop::initialize();
    let lifecycle = config.lifecycle.clone();
    let result = make_app(config, minimized).try_run();
    if let Some(lifecycle) = &lifecycle {
        lifecycle.request_shutdown(|| {});
    }
    LiveRun { result, lifecycle }
}

pub fn fixture_root(extra_args: &[String]) -> Option<PathBuf> {
    let mut args = extra_args.iter();
    while let Some(arg) = args.next() {
        if arg == "--iyeris-fixture-root" {
            return args.next().map(PathBuf::from);
        }
        if let Some(value) = arg.strip_prefix("--iyeris-fixture-root=") {
            return Some(PathBuf::from(value));
        }
    }
    None
}

pub fn native_window_fixture_root(extra_args: &[String]) -> Result<Option<PathBuf>, String> {
    let mut root = None;
    let mut index = 0;
    while index < extra_args.len() {
        let argument = &extra_args[index];
        if argument == "--iyeris-native-window-fixture" {
            if root.is_some() {
                return Err("The native window fixture root was supplied more than once".into());
            }
            index += 1;
            let value = extra_args
                .get(index)
                .filter(|value| !value.is_empty() && !value.starts_with("--"))
                .ok_or_else(|| "--iyeris-native-window-fixture requires a root path".to_owned())?;
            root = Some(PathBuf::from(value));
        } else if let Some(value) = argument.strip_prefix("--iyeris-native-window-fixture=") {
            if root.is_some() {
                return Err("The native window fixture root was supplied more than once".into());
            }
            if value.is_empty() {
                return Err("--iyeris-native-window-fixture requires a root path".into());
            }
            root = Some(PathBuf::from(value));
        }
        index += 1;
    }

    let Some(root) = root else {
        return Ok(None);
    };
    if extra_args.iter().any(|argument| {
        argument == "--iyeris-fixture-root"
            || argument.starts_with("--iyeris-fixture-root=")
            || argument == "--iyeris-review-fixture"
            || argument == "--iyeris-review-root"
            || argument.starts_with("--iyeris-review-root=")
    }) {
        return Err(
            "The native window fixture cannot be combined with another fixture mode".into(),
        );
    }

    let metadata = std::fs::symlink_metadata(&root)
        .map_err(|error| format!("Cannot inspect native window fixture root: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("Native window fixture root must be a real directory".into());
    }
    let root = std::fs::canonicalize(&root)
        .map_err(|error| format!("Cannot resolve native window fixture root: {error}"))?;
    let temp_root = std::fs::canonicalize(std::env::temp_dir())
        .map_err(|error| format!("Cannot resolve the system temporary directory: {error}"))?;
    if root == temp_root || !root.starts_with(&temp_root) {
        return Err(
            "Native window fixture root must be a child of the system temporary directory".into(),
        );
    }

    for directory in [
        "isolated-home",
        "isolated-home/A",
        "isolated-home/B",
        "isolated-home/C",
        "profile",
    ] {
        let path = root.join(directory);
        let metadata = std::fs::symlink_metadata(&path)
            .map_err(|error| format!("Native window fixture is missing {directory}: {error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(format!(
                "Native window fixture {directory} must be a real directory"
            ));
        }
    }
    for file in ["profile/settings.v4.json", "profile/home-settings.v4.json"] {
        let path = root.join(file);
        let metadata = std::fs::symlink_metadata(&path)
            .map_err(|error| format!("Native window fixture is missing {file}: {error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(format!(
                "Native window fixture {file} must be a regular file"
            ));
        }
    }
    Ok(Some(root))
}

const REVIEW_FIXTURE_MARKER: &str = "IYERIS_HOME_REVIEW_FIXTURE_V1\n";

pub fn review_fixture_root(extra_args: &[String]) -> Result<Option<PathBuf>, String> {
    let mut marker_seen = false;
    let mut root = None;
    let mut index = 0;
    while index < extra_args.len() {
        let argument = &extra_args[index];
        if argument == "--iyeris-review-fixture" {
            if marker_seen {
                return Err("The IYERIS review fixture marker was supplied more than once".into());
            }
            marker_seen = true;
        } else if argument == "--iyeris-review-root" {
            if root.is_some() {
                return Err("The IYERIS review fixture root was supplied more than once".into());
            }
            index += 1;
            let value = extra_args
                .get(index)
                .filter(|value| !value.is_empty() && !value.starts_with("--"))
                .ok_or_else(|| "--iyeris-review-root requires a path".to_owned())?;
            root = Some(PathBuf::from(value));
        } else if let Some(value) = argument.strip_prefix("--iyeris-review-root=") {
            if root.is_some() {
                return Err("The IYERIS review fixture root was supplied more than once".into());
            }
            if value.is_empty() {
                return Err("--iyeris-review-root requires a path".into());
            }
            root = Some(PathBuf::from(value));
        } else if argument.starts_with("--iyeris-review") {
            return Err(format!("Unrecognized IYERIS review option: {argument}"));
        }
        index += 1;
    }

    match (marker_seen, root) {
        (false, None) => Ok(None),
        (false, Some(_)) => Err("--iyeris-review-root requires --iyeris-review-fixture".into()),
        (true, None) => Err("--iyeris-review-fixture requires --iyeris-review-root <path>".into()),
        (true, Some(_))
            if extra_args.iter().any(|argument| {
                argument == "--iyeris-fixture-root"
                    || argument.starts_with("--iyeris-fixture-root=")
            }) =>
        {
            Err("Review mode cannot be combined with --iyeris-fixture-root".into())
        }
        (true, Some(root)) => validate_review_fixture_root(&root).map(Some),
    }
}

fn validate_review_fixture_root(root: &Path) -> Result<PathBuf, String> {
    let root_metadata = std::fs::symlink_metadata(root).map_err(|error| {
        format!(
            "Cannot inspect review fixture root {}: {error}",
            root.display()
        )
    })?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err("Review fixture root must be a real directory, not a symlink".into());
    }
    let root = std::fs::canonicalize(root)
        .map_err(|error| format!("Cannot resolve review fixture root: {error}"))?;
    let temp_root = std::fs::canonicalize(std::env::temp_dir())
        .map_err(|error| format!("Cannot resolve the system temporary directory: {error}"))?;
    if root == temp_root || !root.starts_with(&temp_root) {
        return Err("Review fixture root must be a child of the system temporary directory".into());
    }

    let marker = root.join(".iyeris-review-fixture");
    let marker_metadata = std::fs::symlink_metadata(&marker)
        .map_err(|error| format!("Review fixture marker is missing: {error}"))?;
    if marker_metadata.file_type().is_symlink() || !marker_metadata.is_file() {
        return Err("Review fixture marker must be a regular file".into());
    }
    let marker_contents = std::fs::read_to_string(&marker)
        .map_err(|error| format!("Cannot read review fixture marker: {error}"))?;
    if marker_contents != REVIEW_FIXTURE_MARKER {
        return Err("Review fixture marker has an unsupported format".into());
    }

    for directory in ["isolated-home", "isolated-home/Documents", "profile"] {
        let path = root.join(directory);
        let metadata = std::fs::symlink_metadata(&path)
            .map_err(|error| format!("Review fixture is missing {directory}: {error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(format!(
                "Review fixture {directory} must be a real directory"
            ));
        }
    }
    for file in [
        "isolated-home/Documents/readme.txt",
        "profile/settings.v4.json",
        "profile/home-settings.v4.json",
    ] {
        let path = root.join(file);
        let metadata = std::fs::symlink_metadata(&path)
            .map_err(|error| format!("Review fixture is missing {file}: {error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(format!("Review fixture {file} must be a regular file"));
        }
    }
    Ok(root)
}

pub fn minimized_requested(extra_args: &[String]) -> bool {
    extra_args.iter().any(|arg| arg == "--minimized")
}

fn checksum_operation_name(algorithm: &str, path: &str) -> String {
    let label = crate::shell_properties::controls::algorithm_label(algorithm);
    let item = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned());
    format!("{label} checksum · {item}")
}

fn finish_checksum_queue_row(
    state: &mut BrowserState,
    queue_id: &str,
    outcome: Option<crate::shell_properties::ChecksumOutcome>,
) {
    match outcome.map(|outcome| outcome.result) {
        Some(Ok(())) => state.finish_operation_queue_owner(queue_id),
        None | Some(Err(iyeris_core::CoreError::Cancelled)) => {
            state.cancel_operation_queue_owner(queue_id)
        }
        Some(Err(error)) => state.fail_operation_queue_owner(queue_id, error.to_string(), false),
    }
}

fn setup(state: &mut BrowserState, waker: Waker) {
    state.file_scroll.set_waker(waker.clone());
    state.waker = Some(waker);
    state.trace_fixture_state("state");
    state.sync_directory_watcher();
    state.start_listing();
    state.queue_active_scroll_restore();
    if state.settings.dual_pane_enabled {
        state.start_dual_listing();
    }
    if state.view_mode() == ViewMode::Column {
        state.rebuild_column_view(false);
    }
}

fn poll(state: &mut BrowserState, now: f64, tx: &mut Tx) -> bool {
    if let Some(fixture) = &state.native_window_fixture {
        fixture.poll_commands();
        tx.wake_after(Duration::from_millis(50));
    }
    let mut changed = shell_tour::poll(state, now, tx);
    changed |= state.theme_editor.poll_focus(tx.focused());
    let skip_link_focused = tx.focus_visible() && tx.focused() == Some("skip-to-file-list");
    if state.skip_link_keyboard_focused != skip_link_focused {
        state.skip_link_keyboard_focused = skip_link_focused;
        changed = true;
    }
    changed |= state.poll_breadcrumb_menu(tx);
    let git_status_version = state.git_status.version();
    state.git_status.poll_completions();
    state.refresh_git_status(false);
    state.poll_git_status_watcher(tx);
    changed |= state.git_status.version() != git_status_version;
    changed |= state.operation_queue.poll(Instant::now());
    if let Some(delay) = state.operation_queue.next_wake_delay(Instant::now()) {
        tx.wake_after(delay.max(Duration::from_millis(20)));
    }
    changed |= state.poll_file_drop(tx);
    changed |= state.poll_utility_dashboard();
    changed |= state.poll_system_actions();
    changed |= state.poll_sidebar_drives();
    changed |= state.poll_inbound_clipboard();
    changed |= state.poll_directory_watcher(tx);
    changed |= state.poll_right_preview_watcher(tx);
    changed |= state.zoom.poll(now, tx);
    let current_open_with_target = state.current_open_with_target();
    let (open_with_changed, open_with_error, open_with_success) =
        state.open_with.poll(current_open_with_target.as_ref());
    changed |= open_with_changed;
    if state.open_with.take_focus_first_app()
        && tx
            .focused()
            .is_some_and(|focused| focused == "context-open-with")
    {
        tx.focus("open-with-app-0", true);
    }
    if let Some(error) = open_with_error {
        state.action_status = Some(error);
    } else if state.fixture_clipboard_only
        && let Some(target) = open_with_success
    {
        state.action_status = Some(format!(
            "Fixture recorded app launch: {target}; no system action was performed"
        ));
    }
    let delete_was_busy = state.delete.busy;
    let delete_changed = shell_delete::poll(state);
    changed |= delete_changed;
    if delete_was_busy && delete_changed && !state.delete.busy && state.delete.prompt.is_none() {
        let total = state.delete.outcomes.len();
        let successes = state
            .delete
            .outcomes
            .iter()
            .filter(|outcome| outcome.success)
            .count();
        if total > 0 {
            let error = state
                .delete
                .outcomes
                .iter()
                .find_map(|outcome| outcome.error.as_deref());
            state.utility_dashboard.record_summary(
                &state.window_key,
                "delete",
                format!("{total} item{}", if total == 1 { "" } else { "s" }),
                successes == total,
                error,
            );
            if successes > 0 {
                state.utility_dashboard.invalidate_storage();
            }
        }
    }
    changed |= state.sync_preview_to_selection();
    let preview_pane = state.preview_pane();
    let preview_path = state.pane_path(preview_pane).to_owned();
    let preview_selection = state.pane_selection(preview_pane);
    let selected_preview_path =
        (preview_selection.len() == 1).then(|| preview_selection[0].clone());
    changed |= state.preview.poll(
        &preview_path,
        &state.active_tab_id,
        preview_pane,
        selected_preview_path.as_deref(),
    );
    let quicklook_pane = if state.settings.dual_pane_enabled {
        state.settings.active_pane
    } else {
        ActivePane::Left
    };
    let quicklook_path = state.active_pane_path().to_owned();
    let quicklook_selection = state.active_pane_selection().to_vec();
    changed |= state.quicklook.poll(
        &quicklook_path,
        &state.active_tab_id,
        quicklook_pane,
        &quicklook_selection,
    );
    if state
        .preview
        .media_player
        .as_ref()
        .is_some_and(shell_preview::media::LocalMediaPlayer::is_active)
        || state
            .quicklook
            .preview
            .media_player
            .as_ref()
            .is_some_and(shell_preview::media::LocalMediaPlayer::is_active)
    {
        tx.wake_after(Duration::from_millis(33));
    }
    let duplicate_trash_was_busy = state.duplicates.trash_busy;
    let duplicate_file_count = state.duplicates.selected_duplicate_file_count();
    let duplicate_status_before = state.duplicates.status.clone();
    let duplicate_changed = state
        .duplicates
        .poll(&state.current_path, &state.active_tab_id);
    changed |= duplicate_changed;
    if duplicate_trash_was_busy
        && duplicate_changed
        && !state.duplicates.trash_busy
        && state.duplicates.status != duplicate_status_before
    {
        let status = state.duplicates.status.clone();
        let terminal = status.contains("duplicate file(s) moved to")
            || status.starts_with("No files moved to Trash");
        if terminal {
            let success =
                state.duplicates.error.is_none() && !status.starts_with("No files moved to Trash");
            state.utility_dashboard.record_summary(
                &state.window_key,
                "delete",
                format!("{duplicate_file_count} duplicate file(s)"),
                success,
                state.duplicates.error.as_deref(),
            );
            if success {
                state.utility_dashboard.invalidate_storage();
            }
            if let Some(queue_id) = state.duplicate_trash_queue_id.take() {
                if success {
                    state.finish_operation_queue_owner(&queue_id);
                } else {
                    state.fail_operation_queue_owner(
                        &queue_id,
                        state.duplicates.error.clone().unwrap_or(status),
                        false,
                    );
                }
            }
        }
    }
    let duplicate_refresh_paths = state.duplicates.take_refresh_paths();
    if !duplicate_refresh_paths.is_empty() {
        state.refresh_visible_panes_for_paths(&duplicate_refresh_paths);
        changed = true;
    }
    let properties_pane = state.properties.owner_pane();
    let properties_owner_path = state.pane_path(properties_pane).to_owned();
    changed |= state
        .properties
        .poll(&properties_owner_path, &state.active_tab_id);
    changed |= state.reconcile_property_checksum_queue();
    changed |= state.sync_permission_editor_target();
    changed |= state.permission_editor.poll();
    if state.permission_editor.surface == Some(PermissionSurface::Properties)
        && let Some(permission_item) = state.permission_editor.item_snapshot()
        && let Some(properties_item) = state.properties.item.as_ref()
        && properties_item.path == permission_item.path
        && (properties_item.permissions != permission_item.permissions
            || properties_item.readonly != permission_item.readonly
            || properties_item.is_hidden_attr != permission_item.is_hidden_attr
            || properties_item.is_system_attr != permission_item.is_system_attr)
    {
        state.properties.item = Some(permission_item);
        changed = true;
    }
    if state.permission_editor.loading || state.permission_editor.applying {
        tx.wake_after(Duration::from_millis(50));
    }
    changed |= state.indexer.poll(state.settings_panel_open, tx);
    if !state.indexer.toggle_pending
        && state.settings.enable_indexer != state.indexer.status.enabled
    {
        state.settings.enable_indexer = state.indexer.status.enabled;
        state.settings_baseline.enable_indexer = state.indexer.status.enabled;
        changed = true;
    }
    let search_owner_path = state.active_pane_path().to_owned();
    changed |= state.search.poll(
        &search_owner_path,
        &state.active_tab_id,
        state.settings.show_hidden_files,
    );
    let archive_owner_path = state.active_pane_path().to_owned();
    let archive_changed = state.archive.poll(
        &archive_owner_path,
        &state.active_tab_id,
        state.waker.clone(),
    );
    changed |= archive_changed;
    if let Some(progress) = state.archive.take_progress_update()
        && state.archive.is_current_progress(&progress)
        && state.archive_queue_operation_id.as_deref() == Some(progress.operation_id.as_str())
        && let Some(queue_id) = state.archive_queue_id.as_deref()
    {
        changed |= state.operation_queue.mark_progress(
            queue_id,
            progress.current,
            progress.total,
            progress.name,
        );
    }
    if let Some(completion) = state.archive.take_job_completion() {
        if completion.succeeded {
            state.utility_dashboard.invalidate_storage();
            state.refresh_visible_panes_for_paths(&completion.refresh_paths);
        }
        if state.archive_queue_operation_id.as_deref() == Some(completion.operation_id.as_str()) {
            state.archive_queue_operation_id = None;
            if let Some(queue_id) = state.archive_queue_id.take() {
                let kind = match completion.kind {
                    ArchiveJobKind::Create => "compress",
                    ArchiveJobKind::Extract => "extract",
                };
                state.utility_dashboard.record_summary(
                    &state.window_key,
                    kind,
                    completion.name,
                    completion.succeeded,
                    (!completion.succeeded).then_some(completion.status.as_str()),
                );
                if completion.succeeded {
                    state.finish_operation_queue_owner(&queue_id);
                } else if completion.cancelled {
                    state.cancel_operation_queue_owner(&queue_id);
                } else {
                    state.fail_operation_queue_owner(&queue_id, completion.status, false);
                }
            }
        }
        changed = true;
    }
    changed |= state.destination_picker.poll();
    if state.archive.busy {
        tx.wake_after(Duration::from_millis(50));
    }
    if state.destination_picker.loading {
        tx.wake_after(Duration::from_millis(50));
    }
    if state.search.loading {
        tx.wake_after(Duration::from_millis(50));
    }
    if state.duplicates.loading {
        tx.wake_after(Duration::from_millis(50));
    }
    if state.preview.loading || state.quicklook.loading {
        tx.wake_after(Duration::from_millis(50));
    }
    if state.properties.loading || state.properties.checksum_loading {
        tx.wake_after(Duration::from_millis(50));
    }
    if state.dual_pane.loading {
        tx.wake_after(Duration::from_millis(50));
    }
    if let Some(pending) = state.selection_persist_at {
        if pending.elapsed() >= Duration::from_millis(180) {
            state.persist_settings();
            changed = true;
        } else {
            tx.wake_after(Duration::from_millis(50));
        }
    }
    while let Ok(completion) = state.receiver.try_recv() {
        if completion.generation != state.generation
            || completion.tab_id != state.active_tab_id
            || completion.path != state.current_path
        {
            continue;
        }
        state.operation_id = None;
        state.loading = false;
        state.hidden_count = completion.hidden_count;
        let listing_succeeded = completion.result.is_ok();
        match completion.result {
            Ok(mut items) => {
                sort_items(&mut items, &state.settings);
                state.items = items;
                state.prune_selection_to_listing();
                if state.view_mode() == ViewMode::Column {
                    state
                        .column_view
                        .set_entries(&completion.path, &state.items);
                    if let Some(selected) =
                        state.column_view.pending_selection_for(&completion.path)
                        && state.items.iter().any(|item| item.path == selected)
                    {
                        state.set_single_selection(selected);
                    }
                }
                state.listing_error = None;
                state.refresh_preview_after_listing(ActivePane::Left, &completion.path);
            }
            Err(error) => {
                state.items.clear();
                state.selected_path = None;
                state.selected_paths.clear();
                state.selection_anchor = None;
                state.selection_focus_path = None;
                state.store_active_selection();
                state.listing_error = Some(error.to_string());
                if state.view_mode() == ViewMode::Column {
                    state.column_view.set_error(
                        &completion.path,
                        state.listing_error.clone().unwrap_or_default(),
                    );
                }
            }
        }
        state.list_version = state.list_version.wrapping_add(1);
        if listing_succeeded {
            state
                .mark_pending_scroll_listing_ready(ScrollListing::Directory(completion.generation));
        }
        if state
            .search
            .pending_scope_matches(&state.current_path, &state.active_tab_id)
        {
            let _ = state.search.take_pending_scope();
            if listing_succeeded {
                state.submit_search();
            } else {
                let error = format!(
                    "The intended search folder could not be opened: {}",
                    state.listing_error.as_deref().unwrap_or("unknown error")
                );
                state.search.set_scope_error(error.clone());
                state.action_status = Some(error);
            }
        }
        changed = true;
    }
    while let Ok(completion) = state.dual_pane.receiver.try_recv() {
        if completion.generation != state.dual_pane.generation
            || completion.tab_id != state.active_tab_id
            || completion.tab_id != state.dual_pane.tab_id
            || completion.path != state.dual_pane.path
        {
            continue;
        }
        state.dual_pane.operation_id = None;
        state.dual_pane.loading = false;
        match completion.result {
            Ok(mut items) => {
                sort_items(&mut items, &state.settings);
                state.dual_pane.items = items;
                state.dual_pane.prune_selection();
                state.dual_pane.error = None;
                state.refresh_preview_after_listing(ActivePane::Right, &completion.path);
            }
            Err(error) => {
                state.dual_pane.items.clear();
                state.dual_pane.clear_selection();
                state.dual_pane.error = Some(error.to_string());
            }
        }
        state.dual_pane.list_version = state.dual_pane.list_version.wrapping_add(1);
        if state.settings.active_pane == ActivePane::Right
            && state
                .search
                .pending_scope_matches(&completion.path, &state.active_tab_id)
        {
            let _ = state.search.take_pending_scope();
            state.submit_search();
        }
        changed = true;
    }
    while let Ok(completion) = state.column_receiver.try_recv() {
        state.column_operations.remove(&completion.operation_id);
        if completion.generation != state.column_view.generation()
            || completion.tab_id != state.active_tab_id
            || state.view_mode() != ViewMode::Column
            || !state.column_view.contains_path(&completion.path)
        {
            continue;
        }
        match completion.result {
            Ok(mut items) => {
                sort_items(&mut items, &state.settings);
                state.column_view.set_entries(&completion.path, &items);
            }
            Err(error) => {
                state
                    .column_view
                    .set_error(&completion.path, error.to_string());
            }
        }
        changed = true;
    }
    changed |= shell_columns::scroll_reveal(state, tx);
    while let Ok(completion) = state.home_receiver.try_recv() {
        if completion.generation != state.home_generation
            || completion.tab_id != state.active_tab_id
            || !state.is_home()
        {
            continue;
        }
        state.loading = false;
        state.listing_error = None;
        let home_loaded = completion.result.error.is_none();
        state.home_dashboard = completion.result;
        state.sync_home_dashboard_settings();
        state.list_version = state.list_version.wrapping_add(1);
        if home_loaded {
            state.mark_pending_scroll_listing_ready(ScrollListing::Home(completion.generation));
        }
        changed = true;
    }
    while let Ok(completion) = state.sidebar_receiver.try_recv() {
        let valid = state
            .sidebar_tree
            .get(&completion.node_key)
            .is_some_and(|node| {
                node.request_id == completion.request_id
                    && node.path == completion.path
                    && node.expanded
            });
        if !valid {
            continue;
        }

        match completion.result {
            Ok(mut items) => {
                items.retain(|item| {
                    item.is_directory && !item.is_symlink && !item.is_broken_symlink
                });
                items.sort_by(|left, right| {
                    left.name.to_lowercase().cmp(&right.name.to_lowercase())
                });
                let children: Vec<_> = items
                    .into_iter()
                    .map(|item| {
                        let key = sidebar_tree_child_key(&completion.node_key, &item.name);
                        let child = SidebarTreeNode {
                            key: key.clone(),
                            path: item.path,
                            label: item.name,
                            depth: state.sidebar_tree[&completion.node_key].depth + 1,
                            is_broken_symlink: item.is_broken_symlink,
                            is_app_bundle: item.is_app_bundle,
                            expanded: false,
                            loading: false,
                            loaded: false,
                            error: None,
                            children: Vec::new(),
                            request_id: 0,
                            operation_id: None,
                        };
                        (key, child)
                    })
                    .collect();
                let child_keys = children.iter().map(|(key, _)| key.clone()).collect();
                for (key, child) in children {
                    state.sidebar_tree.insert(key, child);
                }
                if let Some(node) = state.sidebar_tree.get_mut(&completion.node_key) {
                    node.loading = false;
                    node.loaded = true;
                    node.error = None;
                    node.operation_id = None;
                    node.children = child_keys;
                }
            }
            Err(error) => {
                if let Some(node) = state.sidebar_tree.get_mut(&completion.node_key) {
                    node.loading = false;
                    node.error = Some(error.to_string());
                    node.operation_id = None;
                }
            }
        }
        changed = true;
    }
    while let Ok(progress) = state.transfer_progress_receiver.try_recv() {
        if state.active_action_id != Some(progress.action_id)
            || Some(progress.operation_id.as_str()) != state.active_action_operation_id.as_deref()
        {
            continue;
        }
        state.action_status = Some(progress.label());
        if let Some(queue_id) = state.active_queue_id.as_deref() {
            let _ = state.operation_queue.mark_progress(
                queue_id,
                progress.current,
                progress.total,
                progress.name.clone(),
            );
        }
        state.transfer_progress = Some(progress);
        changed = true;
    }
    while let Ok(completion) = state.action_receiver.try_recv() {
        changed |= state.complete_action(completion, tx);
    }
    while let Ok(completion) = state.recovery_receiver.try_recv() {
        changed |= state.complete_recovery_command(completion);
    }
    #[cfg(target_os = "macos")]
    {
        changed |= state.sync_preview_file_watcher();
    }
    changed |= state.sync_right_preview_watcher();

    if state
        .typeahead_at
        .is_some_and(|at| at.elapsed() > Duration::from_millis(700))
    {
        state.typeahead.clear();
        state.typeahead_at = None;
    }

    changed |= state.poll_file_scroll(now, tx);
    changed |= state.poll_hover_card(tx);

    if let Some(tab_id) = state.tab_scroll_reveal.take() {
        // Keep the active tab visible without changing keyboard focus.
        tx.scroll_into_view(tab_id);
        changed = true;
    }

    if let Some(index) = state.reveal {
        if index >= state.items.len() {
            state.reveal = None;
        } else {
            let Some(key) = primary_listing_reveal_key(state, index) else {
                return changed;
            };
            tx.scroll_into_view(key);
            state.reveal = None;
            changed = true;
        }
    }
    let dual_reveal_key = state
        .dual_pane
        .reveal
        .take()
        .and_then(|index| state.dual_pane.items.get(index))
        .map(item_key);
    if let Some(key) = dual_reveal_key {
        tx.scroll_into_view(format!("dual-pane-right-{key}"));
        changed = true;
    }
    changed |= state.sync_inspector_checksum();
    changed |= state.reconcile_inspector_checksum_queue();
    changed |= state.inspector_checksum.poll();
    changed |= state.reconcile_inspector_checksum_queue();
    changed |= state.inspector_checksum.refresh_fingerprint_if_due();
    if state.inspector_checksum.loading || state.inspector_checksum.copy_loading {
        tx.wake_after(Duration::from_millis(50));
    } else if state.inspector_open && state.inspector_checksum.result.is_some() {
        // A displayed digest gets a low-rate background fingerprint check; no polling is needed
        // for an idle selection with no result.
        tx.wake_after(Duration::from_secs(2));
    }
    changed
}

fn on_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if shell_tour::handle_key(state, event, tx) {
        return true;
    }
    if shell_desktop::handle_key(state, event, tx) {
        return true;
    }
    if shell_settings::handle_key(state, event, tx) {
        return true;
    }
    if state.home_customize_discard_open {
        let focus_keys = [
            "home-customize-discard-keep",
            "home-customize-discard-confirm",
        ];
        if event.key == Key::Escape {
            state.keep_home_customize_editing(tx);
            return true;
        }
        if event.key == Key::Tab {
            let current = tx
                .focused()
                .and_then(|focused| focus_keys.iter().position(|key| *key == focused))
                .unwrap_or(if event.mods.shift {
                    0
                } else {
                    focus_keys.len() - 1
                });
            let next = if event.mods.shift {
                (current + focus_keys.len() - 1) % focus_keys.len()
            } else {
                (current + 1) % focus_keys.len()
            };
            tx.focus(focus_keys[next], true);
            return true;
        }
        if event.key == Key::Enter {
            match tx.focused() {
                Some("home-customize-discard-keep") => state.keep_home_customize_editing(tx),
                Some("home-customize-discard-confirm") => state.discard_home_customize_changes(tx),
                _ => {}
            }
            return true;
        }
        return true;
    }
    if state.folder_icon_picker.is_open()
        && crate::shell_folder_icon_picker::handle_key(state, event, tx)
    {
        return true;
    }
    if shell_shortcuts::editor::capture_key(state, event, tx) {
        return true;
    }
    if state.theme_editor.open && crate::shell_theme_editor::handle_key(state, event, tx) {
        return true;
    }
    if state.shortcuts_editor.open {
        if event.key == Key::Escape {
            shell_shortcuts::editor::close(state);
            tx.focus(
                if state.settings_panel_open {
                    "settings-open"
                } else {
                    "command-palette-open"
                },
                true,
            );
            return true;
        }
        return false;
    }
    if state.command_palette.open {
        if event.key == Key::Escape {
            shell_command_palette::close(state, tx);
            return true;
        }
        if event.key == Key::Enter {
            shell_command_palette::activate_focused(state, tx);
            return true;
        }
        if event.key == Key::Up {
            shell_command_palette::move_selection(state, -1, tx);
            return true;
        }
        if event.key == Key::Down {
            shell_command_palette::move_selection(state, 1, tx);
            return true;
        }
        return false;
    }
    if state.destination_picker.open {
        if event.key == Key::Escape {
            state.cancel_destination_picker(tx);
            return true;
        }
        if event.key == Key::Enter {
            state.confirm_destination_picker(tx);
            return true;
        }
        return false;
    }
    if state.quicklook.open {
        if event.key == Key::Escape || is_unmodified_space(event) {
            state.close_quicklook(tx);
            return true;
        }
        if event.key == Key::Tab {
            let mut focus_keys = Vec::new();
            if state.quicklook.kind == Some(shell_preview::PreviewKind::Markdown) {
                focus_keys.push("quicklook-markdown-source-toggle");
            } else if state.quicklook.kind == Some(shell_preview::PreviewKind::Pdf) {
                let pdf = &state.quicklook.preview.pdf_preview;
                if pdf.pixels.is_some() {
                    if pdf.page_index > 0 {
                        focus_keys.push("quicklook-pdf-previous");
                    }
                    if pdf.page_index.saturating_add(1) < pdf.page_count {
                        focus_keys.push("quicklook-pdf-next");
                    }
                    if pdf.zoom_percent > 50 {
                        focus_keys.push("quicklook-pdf-zoom-out");
                    }
                    focus_keys.push("quicklook-pdf-fit");
                    if pdf.zoom_percent < 300 {
                        focus_keys.push("quicklook-pdf-zoom-in");
                    }
                    focus_keys.push("quicklook-pdf-viewport");
                }
            }
            focus_keys.extend(["quicklook-open", "quicklook-close"]);
            let focused_index = tx
                .focused()
                .and_then(|focused| focus_keys.iter().position(|key| *key == focused));
            let current_index = focused_index.unwrap_or(if event.mods.shift {
                0
            } else {
                focus_keys.len() - 1
            });
            let next_index = if event.mods.shift {
                (current_index + focus_keys.len() - 1) % focus_keys.len()
            } else {
                (current_index + 1) % focus_keys.len()
            };
            tx.focus(focus_keys[next_index], true);
            return true;
        }
        if event.key == Key::Enter {
            match tx.focused() {
                Some("quicklook-open") => state.open_quicklook_file(tx),
                Some("quicklook-close") => state.close_quicklook(tx),
                _ => {}
            }
            return true;
        }
        if state.quicklook.kind == Some(shell_preview::PreviewKind::Pdf)
            && tx
                .focused()
                .is_some_and(|focused| focused.starts_with("quicklook-pdf-"))
            && is_pdf_viewer_keyboard_event(event)
        {
            return false;
        }
        return true;
    }
    if shell_shortcuts::dispatch_delete(state, event, tx) {
        return true;
    }
    if state.action_overflow_open && event.key == Key::Escape {
        state.action_overflow_open = false;
        tx.focus("file-more-actions", true);
        return true;
    }
    if event.key == Key::Escape && state.tab_context_menu_target.is_some() {
        state.dismiss_tab_context_menu(tx);
        return true;
    }
    if event.key == Key::Escape && state.status_bar_menu_open {
        state.dismiss_status_bar_menu(tx);
        return true;
    }
    if state.tab_context_menu_target.is_some() || state.status_bar_menu_open {
        return false;
    }
    if event.key == Key::Escape && state.context_menu_path.is_some() {
        state.dismiss_context_menu();
        return true;
    }
    if event.key == Key::Escape && state.background_context_menu.is_some() {
        state.dismiss_background_context_menu();
        return true;
    }
    if event.key == Key::Escape && state.settings_panel_open {
        state.close_settings_panel();
        return true;
    }
    if state.settings_panel_open
        && tx.focused() == Some("settings-enable-tabs-toggle")
        && (event.key == Key::Enter || is_unmodified_space(event))
    {
        state.set_tabs_enabled(!state.settings.enable_tabs);
        return true;
    }
    if event.key == Key::Escape && state.search.open {
        if state.search.filters.expanded {
            state.search.filters.expanded = false;
            tx.focus("search-filter-open", true);
            return true;
        }
        state.close_search();
        tx.focus("search-open", true);
        return true;
    }
    if event.key == Key::Escape && state.archive.open {
        state.close_archive_panel();
        return true;
    }
    if event.key == Key::Escape && state.duplicates.open {
        state.close_duplicate_finder();
        return true;
    }
    if event.key == Key::Escape && state.preview.open {
        state.close_preview_panel();
        return true;
    }
    if event.key == Key::Escape && state.properties.open {
        state.close_properties();
        return true;
    }
    if event.key == Key::Escape && state.home_customize_open {
        state.request_home_customize_close(tx);
        return true;
    }
    if event.key == Key::Escape && state.batch_rename.is_some() {
        state.cancel_batch_rename();
        return true;
    }
    if state.preview.open
        && state.preview.kind == Some(shell_preview::PreviewKind::Pdf)
        && tx
            .focused()
            .is_some_and(|focused| focused.starts_with("preview-pdf-"))
        && is_pdf_viewer_keyboard_event(event)
    {
        return false;
    }
    if handle_active_dual_pane_key(state, event, tx) {
        return true;
    }
    if shell_shortcuts::dispatch(state, event, tx) {
        return true;
    }
    if activate_sidebar_quick_access_by_key(state, event, tx) {
        return true;
    }
    if toggle_quicklook_on_space(state, event, tx) {
        return true;
    }
    if event.key == Key::ContextMenu || (matches!(event.key, Key::Function(10)) && event.mods.shift)
    {
        if tx.focused().is_some_and(|focused| focused == "status-bar") {
            state.show_status_bar_menu(tx);
            return true;
        }
        let focused_tab = tx.focused().is_some_and(|focused| {
            state
                .tabs
                .iter()
                .any(|tab| focused == tab.id || focused == format!("tab-close-{}", tab.id))
        });
        if focused_tab {
            return false;
        }
        return state.show_context_menu_for_selected();
    }
    if state.context_menu_path.is_some()
        && matches!(
            &event.key,
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End
        )
    {
        return false;
    }
    if state.view_mode() == ViewMode::Column {
        return match &event.key {
            Key::Up => state.move_column_selection(-1, tx),
            Key::Down => state.move_column_selection(1, tx),
            Key::Left => state.move_column_left(tx),
            Key::Right => state.move_column_right(tx),
            Key::PageUp => state.move_column_selection(-20, tx),
            Key::PageDown => state.move_column_selection(20, tx),
            Key::Home => state.select_column_boundary(false, tx),
            Key::End => state.select_column_boundary(true, tx),
            Key::Enter => state.activate_column_selection(tx),
            _ => false,
        };
    }
    if let Key::Command(digit @ '1'..='9') = &event.key {
        let index = *digit as usize - '1' as usize;
        if let Some(tab) = state.tabs.get(index) {
            let id = tab.id.clone();
            state.select_tab(&id);
        }
        return true;
    }
    match &event.key {
        Key::Up => {
            let step = if state.view_mode() == ViewMode::Grid {
                state.grid_columns.get().max(1)
            } else {
                1
            };
            state.move_selection(-(step as isize), event.mods.shift);
            true
        }
        Key::Down => {
            let step = if state.view_mode() == ViewMode::Grid {
                state.grid_columns.get().max(1)
            } else {
                1
            };
            state.move_selection(step as isize, event.mods.shift);
            true
        }
        Key::Left if state.view_mode() == ViewMode::Grid => {
            state.move_selection(-1, event.mods.shift);
            true
        }
        Key::Right if state.view_mode() == ViewMode::Grid => {
            state.move_selection(1, event.mods.shift);
            true
        }
        Key::PageUp => {
            state.move_selection(-20, event.mods.shift);
            true
        }
        Key::PageDown => {
            state.move_selection(20, event.mods.shift);
            true
        }
        Key::Home => {
            state.select_index(0, event.mods.shift);
            true
        }
        Key::End => {
            if !state.items.is_empty() {
                state.select_index(state.items.len() - 1, event.mods.shift);
            }
            true
        }
        Key::Enter => state.open_selected(),
        Key::Text(text) if !event.mods.cmd && !event.mods.ctrl && !event.mods.alt => {
            state.type_to_select(text)
        }
        _ => false,
    }
}

pub(crate) fn dispatch_fixture_key(
    state: &mut BrowserState,
    event: &KeyEvent,
    tx: &mut Tx,
) -> bool {
    on_key(state, event, tx)
}

fn quicklook_origin_focus_key(state: &BrowserState, origin: &QuickLookOrigin) -> Option<String> {
    let item = state
        .pane_items(origin.pane)
        .iter()
        .find(|item| item.path == origin.file_path)?;
    if origin.pane == ActivePane::Right {
        return Some(format!("dual-pane-right-{}", item_key(item)));
    }
    if state.view_mode() == ViewMode::Column {
        return state
            .column_view
            .panes
            .iter()
            .enumerate()
            .find_map(|(pane_index, pane)| {
                pane.entries
                    .iter()
                    .position(|entry| entry.path == origin.file_path)
                    .map(|entry_index| state.column_view.entry_key(pane_index, entry_index))
            });
    }
    Some(item_key(item))
}

fn is_pdf_viewer_keyboard_event(event: &KeyEvent) -> bool {
    match &event.key {
        Key::Left | Key::Right => !event.mods.cmd && !event.mods.ctrl && !event.mods.alt,
        Key::Text(value)
            if (event.mods.cmd || event.mods.ctrl)
                && !event.mods.alt
                && matches!(value.as_str(), "+" | "=" | "-" | "0") =>
        {
            true
        }
        Key::Command(value)
            if (event.mods.cmd || event.mods.ctrl)
                && !event.mods.alt
                && matches!(value, '+' | '=' | '-' | '0') =>
        {
            true
        }
        _ => false,
    }
}

fn is_unmodified_space(event: &KeyEvent) -> bool {
    matches!(&event.key, Key::Text(text) if text == " ")
        && !event.mods.shift
        && !event.mods.ctrl
        && !event.mods.cmd
        && !event.mods.alt
        && !event.mods.logo
}

fn activate_sidebar_quick_access_by_key(
    state: &mut BrowserState,
    event: &KeyEvent,
    tx: &Tx,
) -> bool {
    if event.key != Key::Enter && !is_unmodified_space(event) {
        return false;
    }
    let Some(id) = tx
        .focused()
        .and_then(|focused| focused.strip_prefix("sidebar-quick-access-"))
    else {
        return false;
    };
    if id != "home" && !shell_home::SIDEBAR_QUICK_ACCESS_SETTING_IDS.contains(&id) {
        return false;
    }
    state.activate_sidebar_quick_access(id);
    true
}

pub(crate) fn toggle_quicklook_on_space(
    state: &mut BrowserState,
    event: &KeyEvent,
    tx: &mut Tx,
) -> bool {
    if !is_unmodified_space(event)
        || tx.focused().is_some_and(shell_shortcuts::is_text_field)
        || state.address.focused
        || state.name_input.focused
        || state.dual_pane.path_edit.focused
    {
        return false;
    }
    state.toggle_quicklook_for_selected(tx);
    true
}

pub(crate) fn handle_file_entry_key(
    state: &mut BrowserState,
    event: &KeyEvent,
    tx: &mut Tx,
) -> bool {
    if !is_unmodified_space(event) {
        return false;
    }
    if shell_shortcuts::dispatch(state, event, tx) {
        return true;
    }
    toggle_quicklook_on_space(state, event, tx)
}

fn handle_active_dual_pane_key(state: &mut BrowserState, event: &KeyEvent, tx: &Tx) -> bool {
    if !state.settings.dual_pane_enabled || state.settings.active_pane != ActivePane::Right {
        return false;
    }
    if state.address.focused
        || state.dual_pane.path_edit.focused
        || tx.focused().is_some_and(|focused| {
            focused == "dual-pane-right-path-input" || focused == "browser-address"
        })
    {
        return false;
    }
    if tx.focused().is_some_and(|focused| {
        focused != "dual-pane-right-list" && !focused.starts_with("dual-pane-right-entry-")
    }) {
        return false;
    }
    if event.mods.alt {
        match &event.key {
            Key::Left => {
                state.back_dual_pane();
                return true;
            }
            Key::Right => {
                state.forward_dual_pane();
                return true;
            }
            Key::Up => {
                state.up_dual_pane();
                return true;
            }
            _ => {}
        }
    }
    if event.mods.ctrl || event.mods.cmd {
        if matches!(&event.key, Key::Text(text) if text.eq_ignore_ascii_case("a")) {
            state.select_all_dual_items();
            return true;
        }
        // The standard file commands still operate on the left pane. Consume them while the
        // right pane is active until a right-pane command is available for that operation.
        if matches!(&event.key, Key::Text(text) if ["c", "x", "v"].iter().any(|key| text.eq_ignore_ascii_case(key)))
        {
            return true;
        }
    }
    if is_unmodified_space(event) {
        return false;
    }
    match &event.key {
        Key::Up => state.move_dual_selection(-1, event.mods.shift),
        Key::Down => state.move_dual_selection(1, event.mods.shift),
        Key::PageUp => state.move_dual_selection(-20, event.mods.shift),
        Key::PageDown => state.move_dual_selection(20, event.mods.shift),
        Key::Home => state.select_dual_boundary(false, event.mods.shift),
        Key::End => state.select_dual_boundary(true, event.mods.shift),
        Key::Enter => state.open_selected_dual_item(),
        Key::Function(5) => {
            state.refresh_dual_pane();
            true
        }
        Key::Text(text) if !event.mods.ctrl && !event.mods.cmd && !event.mods.alt => {
            state.type_to_select_dual(text)
        }
        _ => false,
    }
}

fn sort_items(items: &mut [FileItem], settings: &Settings) {
    items.sort_by(|left, right| {
        let folders_first = right.is_directory.cmp(&left.is_directory);
        if folders_first != Ordering::Equal {
            return folders_first;
        }
        let order = match settings.sort_by {
            SortBy::Name => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
            SortBy::Type => left
                .extension
                .to_lowercase()
                .cmp(&right.extension.to_lowercase()),
            SortBy::Size => left.size.cmp(&right.size),
            SortBy::Date => left.modified.total_cmp(&right.modified),
        };
        match settings.sort_order {
            SortOrder::Asc => order,
            SortOrder::Desc => order.reverse(),
        }
    });
}

fn item_kind(item: &FileItem) -> String {
    if item.is_app_bundle || item.is_desktop_entry {
        "Application".to_owned()
    } else if item.is_shortcut {
        "Shortcut".to_owned()
    } else if item.is_directory {
        "Folder".to_owned()
    } else if item.extension.is_empty() {
        "File".to_owned()
    } else {
        format!("{} file", item.extension.to_ascii_uppercase())
    }
}

fn hover_card_supports_image(target: &HoverCardTarget) -> bool {
    let extension = target
        .name
        .rsplit_once('.')
        .map_or("", |(_, extension)| extension);
    shell_preview::classify_file(&target.name, extension) == Some(shell_preview::PreviewKind::Image)
}

pub fn item_key(item: &FileItem) -> String {
    format!("entry-{}", item.name)
}

fn primary_listing_reveal_key(state: &BrowserState, index: usize) -> Option<String> {
    let item = state.items.get(index)?;
    match state.view_mode() {
        ViewMode::List => Some(format!("file-list-row-{}", item_key(item))),
        ViewMode::Grid => {
            let columns = state.grid_columns.get();
            (columns > 0).then(|| grid_row_key(columns, index / columns))
        }
        ViewMode::Column => Some(item_key(item)),
    }
}

pub fn grid_row_key(columns: usize, row: usize) -> String {
    format!("browser-grid-{columns}-{row}")
}

/// The operating system text scale for `use_system_font_size`. Fixtures pin it with
/// `IYERIS_FIXTURE_SYSTEM_TEXT_SCALE`, because the headless host has no scale to read.
fn system_text_scale() -> f32 {
    let scale = std::env::var("IYERIS_FIXTURE_SYSTEM_TEXT_SCALE")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
        .map(iyeris_core::system::sanitize_system_text_scale)
        .unwrap_or_else(iyeris_core::system::get_system_text_scale_sync);
    scale as f32
}
