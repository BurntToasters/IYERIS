//! Typed dispatch for the connected actions in v4 `Settings.shortcuts`.
//!
//! # Failure modes
//!
//! - Imported, malformed or duplicate chords misroute, panic or depend on map order: malformed
//!   bindings are skipped, declaration order owns collisions, and fixtures cover saved overrides.
//! - Legacy Alt navigation overrides a user binding: compatibility applies only at platform defaults.
//! - A browser shortcut steals text editing: edit/caret chords yield to focused Rune text fields.
//! - Settings expose unfinished actions: the dispatch table lists only connected operations.
//! - Delete uses stale pane selection or skips confirmation: resolve the active pane at invocation
//!   and delegate both delete modes to the snapshot-owning state machine.
//! - Delete steals Backspace navigation or text editing: preserve Backspace; yield except Shift+Delete.
//! - Saved sidebar/zoom bindings are inert or ignored: read `Settings.shortcuts` and call live actions.
//! - Sidebar/zoom work only in one pane or outside Home: keep view actions independent of location.
//! - View shortcuts steal capture or modal/text input: preserve editor and modal precedence; text
//!   fields retain focus and contents.
//! - Toggle Sidebar is missing, duplicated or hidden on Home: keep one canonical id and palette entry.
//! - Zoom controls lack names or disagree with the renderer: use `zoom-*`, 10% steps, 50–200%, reset 100%.
//! - Global Search is missing from persisted dispatch or palette commands, or opens local-only
//!   search: keep its canonical id in settings, the ordered action table and Home/folder dispatch.
//! - New Window is defined in settings but inert or absent from Home commands: keep its canonical
//!   id in the ordered dispatch, allow its v3-safe binding in text fields, and delegate creation to
//!   the host-owned window session.

use rune::{Chord, ChordMod, Key, KeyEvent, KeyPlatform, Tx};

use iyeris_core::settings_v4::{Settings, ViewMode};

use crate::shell::BrowserState;

pub(crate) mod editor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShortcutAction {
    CommandPalette,
    Settings,
    Shortcuts,
    Search,
    ToggleSidebar,
    GoBack,
    GoForward,
    GoUp,
    GoHome,
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    NewFolder,
    NewFile,
    RestoreClosedTab,
    Copy,
    Cut,
    Paste,
    SelectAll,
    Undo,
    Redo,
    ToggleHidden,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Properties,
    FocusAddress,
    TogglePreview,
    GlobalSearch,
    NewWindow,
}

impl ShortcutAction {
    const ORDERED: [Self; 31] = [
        Self::Settings,
        Self::Search,
        Self::GoBack,
        Self::GoForward,
        Self::GoUp,
        Self::GoHome,
        Self::NewTab,
        Self::CloseTab,
        Self::NextTab,
        Self::PreviousTab,
        Self::NewFolder,
        Self::Cut,
        Self::Copy,
        Self::Paste,
        Self::SelectAll,
        Self::Undo,
        Self::Redo,
        Self::ToggleHidden,
        Self::Properties,
        Self::FocusAddress,
        Self::TogglePreview,
        Self::CommandPalette,
        Self::NewFile,
        Self::RestoreClosedTab,
        Self::Shortcuts,
        Self::ToggleSidebar,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ZoomReset,
        Self::GlobalSearch,
        Self::NewWindow,
    ];

    fn setting_id(self) -> &'static str {
        match self {
            Self::CommandPalette => "command-palette",
            Self::Settings => "settings",
            Self::Shortcuts => "shortcuts",
            Self::Search => "search",
            Self::ToggleSidebar => "toggle-sidebar",
            Self::GoBack => "go-back",
            Self::GoForward => "go-forward",
            Self::GoUp => "go-up",
            Self::GoHome => "go-home",
            Self::NewTab => "new-tab",
            Self::CloseTab => "close-tab",
            Self::NextTab => "next-tab",
            Self::PreviousTab => "prev-tab",
            Self::NewFolder => "new-folder",
            Self::NewFile => "new-file",
            Self::RestoreClosedTab => "restore-closed-tab",
            Self::Cut => "cut",
            Self::Copy => "copy",
            Self::Paste => "paste",
            Self::SelectAll => "select-all",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::ToggleHidden => "toggle-hidden-files",
            Self::ZoomIn => "zoom-in",
            Self::ZoomOut => "zoom-out",
            Self::ZoomReset => "zoom-reset",
            Self::Properties => "properties",
            Self::FocusAddress => "focus-address-bar",
            Self::TogglePreview => "toggle-preview-panel",
            Self::GlobalSearch => "global-search",
            Self::NewWindow => "new-window",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::CommandPalette => "Command Palette",
            Self::Settings => "Settings",
            Self::Shortcuts => "Show Shortcuts",
            Self::Search => "Search",
            Self::ToggleSidebar => "Toggle Sidebar",
            Self::GoBack => "Go Back",
            Self::GoForward => "Go Forward",
            Self::GoUp => "Go Up",
            Self::GoHome => "Go Home",
            Self::NewTab => "New Tab",
            Self::CloseTab => "Close Tab",
            Self::NextTab => "Next Tab",
            Self::PreviousTab => "Previous Tab",
            Self::NewFolder => "New Folder",
            Self::NewFile => "New File",
            Self::RestoreClosedTab => "Restore Closed Tab",
            Self::Copy => "Copy",
            Self::Cut => "Cut",
            Self::Paste => "Paste",
            Self::SelectAll => "Select All",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::ToggleHidden => "Toggle Hidden Files",
            Self::ZoomIn => "Zoom In",
            Self::ZoomOut => "Zoom Out",
            Self::ZoomReset => "Reset Zoom",
            Self::Properties => "Properties",
            Self::FocusAddress => "Focus Address Bar",
            Self::TogglePreview => "Toggle Preview",
            Self::GlobalSearch => "Global Search",
            Self::NewWindow => "New Window",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Settings => "Open settings",
            Self::Shortcuts => "Open keyboard shortcuts",
            Self::Search => "Search files in current folder",
            Self::GlobalSearch => "Search names across indexed locations",
            Self::ToggleSidebar => "Show or hide the sidebar",
            Self::GoBack => "Navigate to previous folder",
            Self::GoForward => "Navigate to next folder",
            Self::GoUp => "Navigate to parent folder",
            Self::GoHome => "Navigate to home view",
            Self::NewTab => "Open new tab",
            Self::CloseTab => "Close the active tab",
            Self::NewFolder => "Create a new folder",
            Self::NewFile => "Create a new file",
            Self::RestoreClosedTab => "Restore recently closed tab",
            Self::Copy => "Copy selected items",
            Self::Cut => "Cut selected items",
            Self::Paste => "Paste items",
            Self::SelectAll => "Select all items",
            Self::TogglePreview => "Show or hide preview panel",
            Self::ZoomIn => "Increase window content size",
            Self::ZoomOut => "Decrease window content size",
            Self::ZoomReset => "Reset window content size to 100%",
            Self::NewWindow => "Open a new window",
            _ => self.label(),
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::Settings => &["preferences"],
            Self::Shortcuts => &["keyboard", "shortcut", "keybindings"],
            Self::GoBack => &["back"],
            Self::GoForward => &["forward"],
            Self::GoUp => &["parent"],
            Self::GoHome => &["start"],
            Self::NewTab => &["tab"],
            Self::NewFolder => &["mkdir"],
            Self::NewFile => &["touch"],
            Self::Search => &["find", "lookup"],
            Self::GlobalSearch => &["all files", "everywhere", "find"],
            Self::ToggleSidebar => &["sidebar", "navigation"],
            Self::Copy => &["duplicate"],
            Self::Cut => &["move"],
            Self::Paste => &["insert"],
            Self::SelectAll => &["highlight"],
            Self::TogglePreview => &["preview", "inspector"],
            Self::ZoomIn => &["larger", "increase", "scale"],
            Self::ZoomOut => &["smaller", "decrease", "scale"],
            Self::ZoomReset => &["100%", "default", "scale"],
            Self::NewWindow => &["window", "open", "separate"],
            _ => &[],
        }
    }

    fn run(self, state: &mut BrowserState, tx: &mut Tx) -> bool {
        if state.settings.dual_pane_enabled
            && state.settings.active_pane == iyeris_core::settings_v4::ActivePane::Right
            && matches!(
                self,
                Self::Search
                    | Self::NewFolder
                    | Self::NewFile
                    | Self::Copy
                    | Self::Cut
                    | Self::Properties
                    | Self::TogglePreview
            )
        {
            return true;
        }
        match self {
            Self::CommandPalette => state.open_command_palette(tx),
            Self::Settings => state.toggle_settings_panel(),
            Self::Shortcuts => {
                editor::open(state, false);
                tx.focus_when_shown("shortcuts-editor-close", true);
            }
            Self::Search => {
                state.open_search();
                tx.focus_when_shown("file-search-field", true);
            }
            Self::GlobalSearch => {
                state.open_global_search();
                tx.focus_when_shown("file-search-field", true);
            }
            Self::ToggleSidebar => state.toggle_sidebar(),
            Self::GoBack => state.back(),
            Self::GoForward => state.forward(),
            Self::GoUp => state.up(),
            Self::GoHome => state.navigate_home(),
            Self::NewTab => state.new_tab(),
            Self::CloseTab => {
                let active = state.active_tab_id.clone();
                state.close_tab(&active);
            }
            Self::NextTab => state.switch_tab_by(1),
            Self::PreviousTab => state.switch_tab_by(-1),
            Self::NewFolder => state.begin_create_folder(),
            Self::NewFile => {
                state.begin_create_file();
                tx.focus_when_shown("file-action-name", true);
            }
            Self::RestoreClosedTab => state.restore_closed_tab(),
            Self::Copy => state.copy_selected(),
            Self::Cut => state.cut_selected(),
            Self::Paste => {
                if state.can_paste() {
                    state.paste();
                }
            }
            Self::SelectAll => {
                if state.context_menu_path.is_some()
                    || state.search.open
                    || state.name_action.is_some()
                    || state.batch_rename.is_some()
                    || state.archive.open
                    || state.duplicates.open
                    || state.preview.open
                    || state.properties.open
                    || state.recovery_open
                    || state.theme_picker_open
                    || state.settings_panel_open
                {
                    return false;
                }
                if state.settings.dual_pane_enabled
                    && state.settings.active_pane == iyeris_core::settings_v4::ActivePane::Right
                {
                    state.select_all_dual_items();
                } else {
                    state.select_all();
                }
            }
            Self::Undo => state.undo(),
            Self::Redo => state.redo(),
            Self::ToggleHidden => state.set_hidden(!state.settings.show_hidden_files),
            Self::ZoomIn => state.zoom_in(tx),
            Self::ZoomOut => state.zoom_out(tx),
            Self::ZoomReset => state.zoom_reset(tx),
            Self::Properties => {
                if let Some(path) = state.selected_path.clone() {
                    state.open_properties(path);
                }
            }
            Self::FocusAddress => {
                state.address.focused = true;
                tx.focus_when_shown("browser-address", true);
            }
            Self::TogglePreview => {
                if state.preview.open {
                    state.close_preview_panel();
                } else if let Some(path) = state.selected_path.clone() {
                    state.open_preview_for(path);
                    if state.preview.kind == Some(crate::shell_preview::PreviewKind::Markdown) {
                        tx.focus_when_shown("preview-source-toggle", true);
                    }
                }
            }
            Self::NewWindow => {
                state.open_new_window();
            }
        }
        true
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PaletteCommand {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) description: &'static str,
    pub(crate) keywords: &'static [&'static str],
    action: PaletteCommandAction,
}

#[derive(Clone, Copy)]
enum PaletteCommandAction {
    Shortcut(ShortcutAction),
    TrashSelection,
    PermanentDelete,
    Rename,
    GridView,
    ListView,
    ColumnView,
    FindDuplicates,
    Refresh,
}

impl PaletteCommand {
    pub(crate) fn run(self, state: &mut BrowserState, tx: &mut Tx) -> bool {
        match self.action {
            PaletteCommandAction::Shortcut(action) => return action.run(state, tx),
            PaletteCommandAction::TrashSelection => {
                state.begin_delete(false);
                if state.delete.prompt.is_some() {
                    tx.focus_when_shown("delete-cancel", true);
                }
            }
            PaletteCommandAction::PermanentDelete => {
                state.begin_delete(true);
                if state.delete.prompt.is_some() {
                    tx.focus_when_shown("delete-cancel", true);
                }
            }
            PaletteCommandAction::Rename => {
                state.begin_rename();
                if state.name_action.is_some() {
                    tx.focus_when_shown("file-action-name", true);
                }
            }
            PaletteCommandAction::GridView => state.set_view_mode(ViewMode::Grid),
            PaletteCommandAction::ListView => state.set_view_mode(ViewMode::List),
            PaletteCommandAction::ColumnView => state.set_view_mode(ViewMode::Column),
            PaletteCommandAction::FindDuplicates => {
                state.open_duplicate_finder();
                if state.duplicates.open {
                    tx.focus_when_shown("duplicate-close", true);
                }
            }
            PaletteCommandAction::Refresh => state.refresh_current_folder(),
        }
        true
    }
}

pub(crate) fn palette_commands(state: &BrowserState) -> Vec<PaletteCommand> {
    let mut commands = ShortcutAction::ORDERED
        .into_iter()
        .filter(|action| *action != ShortcutAction::CommandPalette)
        .map(|action| PaletteCommand {
            id: action.setting_id(),
            label: action.label(),
            description: action.description(),
            keywords: action.keywords(),
            action: PaletteCommandAction::Shortcut(action),
        })
        .collect::<Vec<_>>();
    commands.extend([
        PaletteCommand {
            id: "refresh",
            label: "Refresh",
            description: "Reload current folder",
            keywords: &["reload", "rescan"],
            action: PaletteCommandAction::Refresh,
        },
        PaletteCommand {
            id: "find-duplicates",
            label: "Find Duplicates",
            description: "Scan current folder for duplicate files",
            keywords: &["dupes", "dedupe", "integrity"],
            action: PaletteCommandAction::FindDuplicates,
        },
        PaletteCommand {
            id: "rename",
            label: "Rename",
            description: "Rename selected item",
            keywords: &["edit name"],
            action: PaletteCommandAction::Rename,
        },
        PaletteCommand {
            id: "grid-view",
            label: "Grid View",
            description: "Switch to grid view",
            keywords: &["tiles"],
            action: PaletteCommandAction::GridView,
        },
        PaletteCommand {
            id: "list-view",
            label: "List View",
            description: "Switch to list view",
            keywords: &["rows", "details"],
            action: PaletteCommandAction::ListView,
        },
        PaletteCommand {
            id: "column-view",
            label: "Column View",
            description: "Browse folders in columns",
            keywords: &["columns", "finder"],
            action: PaletteCommandAction::ColumnView,
        },
    ]);
    if !state.active_pane_selection().is_empty() {
        commands.extend([
            PaletteCommand {
                id: "delete",
                label: trash_action_label(),
                description: "Move selected items to the system trash",
                keywords: &["delete", "trash", "remove"],
                action: PaletteCommandAction::TrashSelection,
            },
            PaletteCommand {
                id: "delete-permanently",
                label: "Delete Permanently",
                description: "Permanently delete selected items",
                keywords: &["delete", "permanent", "remove forever"],
                action: PaletteCommandAction::PermanentDelete,
            },
        ]);
    }
    commands
}

pub(crate) const fn trash_action_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "Move to Recycle Bin"
    } else {
        "Move to Trash"
    }
}

/// Dispatches the fixed file deletion keys. Unlike configurable shortcuts, Delete is a
/// selection command with a platform-independent meaning in the file browser.
pub(crate) fn dispatch_delete(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if state.shortcuts_editor.open
        || tx.focused().is_some_and(is_text_field)
        || event.key != Key::Delete
        || event.mods.ctrl
        || event.mods.cmd
        || event.mods.alt
        || event.mods.logo
    {
        return false;
    }
    if state.active_pane_selection().is_empty() {
        return false;
    }
    state.begin_delete(event.mods.shift);
    if state.delete.prompt.is_some() {
        tx.focus_when_shown("delete-cancel", true);
    }
    true
}

struct ResolvedBinding {
    action: ShortcutAction,
    chord: Chord,
    binding: Vec<String>,
}

pub(crate) fn dispatch(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if state.shortcuts_editor.open {
        return false;
    }
    if !(event.mods.cmd || event.mods.ctrl || event.mods.alt || event.mods.shift || event.mods.logo)
    {
        return false;
    }
    let text_field_focused = tx.focused().is_some_and(is_text_field);
    for binding in resolve_bindings(&state.settings) {
        if binding.chord.matches_tx(event, tx) || editor::matches_event(&binding.binding, event) {
            if text_field_focused
                && matches!(
                    binding.action,
                    ShortcutAction::ToggleSidebar
                        | ShortcutAction::ZoomIn
                        | ShortcutAction::ZoomOut
                        | ShortcutAction::ZoomReset
                )
            {
                return false;
            }
            if text_field_focused
                && binding.action != ShortcutAction::NewWindow
                && (binding.action == ShortcutAction::CommandPalette
                    || should_yield_to_text_field(event))
            {
                return false;
            }
            return binding.action.run(state, tx);
        }
    }

    if text_field_focused && should_yield_to_text_field(event) {
        return false;
    }

    let legacy_action = legacy_alt_navigation(&state.settings, event)
        .or_else(|| legacy_tab_switch(&state.settings, event));
    if let Some(action) = legacy_action {
        return action.run(state, tx);
    }
    false
}

fn resolve_bindings(settings: &Settings) -> Vec<ResolvedBinding> {
    let mut resolved = Vec::with_capacity(ShortcutAction::ORDERED.len());
    for action in ShortcutAction::ORDERED {
        let Some(binding) = settings.shortcuts.get(action.setting_id()) else {
            continue;
        };
        let Some(chord) = parse_binding(binding) else {
            continue;
        };
        if resolved.iter().any(|existing: &ResolvedBinding| {
            existing.chord.same_keys(&chord, KeyPlatform::current())
        }) {
            continue;
        }
        resolved.push(ResolvedBinding {
            action,
            chord,
            binding: binding.clone(),
        });
    }

    resolved
}

fn parse_binding(binding: &[String]) -> Option<Chord> {
    if binding.is_empty() {
        return None;
    }
    let parts = binding
        .iter()
        .map(|part| canonical_key_name(part.trim()))
        .collect::<Vec<_>>();
    let chord = Chord::parse(&parts.join("+")).ok()?;
    if ![
        ChordMod::Primary,
        ChordMod::Ctrl,
        ChordMod::Alt,
        ChordMod::Super,
    ]
    .into_iter()
    .any(|modifier| chord.has(modifier))
    {
        return None;
    }
    Some(chord)
}

fn canonical_key_name(part: &str) -> String {
    match part {
        "," => "comma",
        "." => "period",
        "/" => "slash",
        ";" => "semicolon",
        "'" => "quote",
        "[" => "bracketleft",
        "]" => "bracketright",
        "\\" => "backslash",
        "`" => "backquote",
        "-" => "minus",
        "=" => "equal",
        "+" => "plus",
        _ => part,
    }
    .to_owned()
}

fn is_text_field(key: &str) -> bool {
    matches!(
        key,
        "browser-address"
            | "command-palette-search"
            | "file-search-field"
            | "file-action-name"
            | "archive-name"
            | "archive-destination"
    ) || key.starts_with("batch-rename-name-")
}

fn should_yield_to_text_field(event: &KeyEvent) -> bool {
    event.edit_command().is_some()
        || event.is_command('v')
        || event.control_binding().is_some()
        || ((event.mods.ctrl || event.mods.cmd)
            && typed_character(event).is_some_and(|character| {
                matches!(
                    character.to_ascii_lowercase(),
                    'a' | 'c' | 'x' | 'v' | 'z' | 'y'
                )
            }))
        || ((event.mods.alt || event.mods.ctrl || event.mods.cmd)
            && matches!(
                &event.key,
                Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End
            ))
}

fn typed_character(event: &KeyEvent) -> Option<char> {
    match &event.key {
        Key::Text(text) => {
            let mut characters = text.chars();
            characters.next().filter(|_| characters.next().is_none())
        }
        Key::Command(character) => Some(*character),
        _ => None,
    }
}

fn legacy_alt_navigation(settings: &Settings, event: &KeyEvent) -> Option<ShortcutAction> {
    let action = match &event.key {
        Key::Left if event.mods.alt => ShortcutAction::GoBack,
        Key::Right if event.mods.alt => ShortcutAction::GoForward,
        Key::Up if event.mods.alt => ShortcutAction::GoUp,
        _ => return None,
    };
    let defaults = Settings::default();
    (settings.shortcuts.get(action.setting_id()) == defaults.shortcuts.get(action.setting_id()))
        .then_some(action)
}

fn legacy_tab_switch(settings: &Settings, event: &KeyEvent) -> Option<ShortcutAction> {
    if event.key != Key::Tab || !(event.mods.ctrl || event.mods.cmd) {
        return None;
    }
    let action = if event.mods.shift {
        ShortcutAction::PreviousTab
    } else {
        ShortcutAction::NextTab
    };
    let defaults = Settings::default();
    (settings.shortcuts.get(action.setting_id()) == defaults.shortcuts.get(action.setting_id()))
        .then_some(action)
}
