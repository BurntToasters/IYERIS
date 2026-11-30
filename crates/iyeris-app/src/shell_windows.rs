//! Native multi-window host support for the Rune browser shell.
//!
//! # Failure modes
//!
//! - Headless creation is a no-op: use native window runs as window evidence.
//! - Children need fresh keys and `BrowserState`; closing one must not quit the app or cancel sibling
//!   work. Watchers use unique window keys and operation IDs are process-wide.
//! - Shortcut/folder-icon maps and list-column widths must merge per key/field against each baseline;
//!   preserve local list order when siblings leave a field unchanged.
//! - Preference saves preserve newer navigation unless workspace changed; failed atomic saves cannot
//!   advance the shared profile.
//! - Fixture commands cannot touch live profiles, escape roots, or fabricate windows: enable them
//!   only after validated native launch and confine paths to fixture A/B/C.
//! - Fixture profile actions call product mutators and report both settings snapshots.
//! - Closing the root must preserve child control; live states poll commands and Rune supplies native
//!   creation records rather than synthetic trace IDs.
//! - Preflight rejects stale binaries before runtime, profile, or window setup.
//! - Directory-history growth and shrink both use checked subtraction.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use iyeris_core::CoreError;
use iyeris_core::seams::PathProvider;
use iyeris_core::settings_v4::{self, ActivePane, HomeSettings, ListColumnWidths, Settings};
use rune::{App, AppHandle, Key, KeyEvent, Mods, WindowHandle, WindowSpec};
use serde_json::json;

use crate::shell::BrowserState;

static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_OPERATION_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_window_key() -> String {
    format!(
        "iyeris-window-{}",
        NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed)
    )
}

pub(crate) fn next_operation_id(scope: &str) -> String {
    format!(
        "{scope}-{}",
        NEXT_OPERATION_ID.fetch_add(1, Ordering::Relaxed)
    )
}

pub(crate) fn open_window(
    key: String,
    app: App<BrowserState>,
    fixture: Option<Arc<NativeWindowFixture>>,
) -> WindowHandle {
    // Rune queues this on the current UI turn and keeps it in the same runtime/event loop.
    // Its documented headless behavior is a no-op; do not synthesize a fixture window here.
    let handle = rune::open_window(WindowSpec::from_app(key, app));
    if let Some(fixture) = fixture {
        fixture.register_window_handle(&handle);
    }
    handle.focus();
    handle
}

#[derive(Clone)]
struct FixtureWindow {
    app: Option<AppHandle<BrowserState>>,
    native: Option<WindowHandle>,
    native_number: Option<u32>,
    live: bool,
}

struct FixtureCommands {
    consumed: u64,
    command_ids: BTreeSet<String>,
    failed: bool,
}

/// Opt-in control surface for the real native-window fixture. The runner appends JSONL commands
/// to `<fixture-root>/control.jsonl`; requests are dispatched through each live Rune app handle.
pub(crate) struct NativeWindowFixture {
    root: PathBuf,
    control_path: PathBuf,
    commands: Mutex<FixtureCommands>,
    windows: Mutex<HashMap<String, FixtureWindow>>,
}

impl NativeWindowFixture {
    pub(crate) fn new(root: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            control_path: root.join("control.jsonl"),
            root,
            commands: Mutex::new(FixtureCommands {
                consumed: 0,
                command_ids: BTreeSet::new(),
                failed: false,
            }),
            windows: Mutex::new(HashMap::new()),
        })
    }

    pub(crate) fn register_app(&self, key: &str, app: AppHandle<BrowserState>) {
        self.lock_windows().insert(
            key.to_owned(),
            FixtureWindow {
                app: Some(app),
                native: None,
                native_number: None,
                live: true,
            },
        );
    }

    pub(crate) fn register_window_handle(&self, window: &WindowHandle) {
        let mut windows = self.lock_windows();
        let entry = windows
            .entry(window.key().to_owned())
            .or_insert(FixtureWindow {
                app: None,
                native: None,
                native_number: None,
                live: true,
            });
        entry.native_number = window.window_number().or(entry.native_number);
        entry.native = Some(window.clone());
        entry.live = true;
    }

    pub(crate) fn native_created(&self, window: &WindowHandle) {
        self.register_window_handle(window);
        eprintln!(
            "[Window] created key={} native={:?}",
            window.key(),
            window.window_number()
        );
        self.emit(json!({
            "event": "created",
            "window_key": window.key(),
            "native": window.window_number(),
            "live": true
        }));
    }

    pub(crate) fn poll_commands(self: &Arc<Self>) {
        if self.lock_commands().failed {
            return;
        }
        let commands = match self.read_commands() {
            Ok(commands) => commands,
            Err(error) => {
                self.lock_commands().failed = true;
                self.emit(json!({ "event": "protocol_error", "error": error }));
                return;
            }
        };
        for command in commands {
            self.dispatch(command);
        }
    }

    pub(crate) fn trace_state(&self, event: &str, state: &BrowserState) {
        let key = state.window_key();
        let native = self.native_number(key);
        self.emit(json!({
            "event": event,
            "window_key": key,
            "native": native,
            "path": state.current_path,
            "focused": state.fixture_focused,
            "live": true,
            "settings": serde_json::to_value(&state.settings).unwrap_or(serde_json::Value::Null),
            "home_settings": serde_json::to_value(&state.home_settings).unwrap_or(serde_json::Value::Null)
        }));
    }

    pub(crate) fn mark_closed(
        &self,
        key: &str,
        path: &str,
        focused: bool,
        settings: &Settings,
        home_settings: &HomeSettings,
    ) {
        let native = {
            let mut windows = self.lock_windows();
            let Some(window) = windows.get_mut(key) else {
                return;
            };
            if !window.live {
                return;
            }
            window.live = false;
            window.app = None;
            window.native_number = window
                .native
                .as_ref()
                .and_then(WindowHandle::window_number)
                .or(window.native_number);
            window.native_number
        };
        self.emit(json!({
            "event": "closed",
            "window_key": key,
            "native": native,
            "path": path,
            "focused": focused,
            "live": false,
            "settings": serde_json::to_value(settings).unwrap_or(serde_json::Value::Null),
            "home_settings": serde_json::to_value(home_settings).unwrap_or(serde_json::Value::Null)
        }));
    }

    fn read_commands(&self) -> Result<Vec<serde_json::Value>, String> {
        let metadata = match fs::symlink_metadata(&self.control_path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(format!("cannot inspect control.jsonl: {error}")),
        };
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err("control.jsonl must be a regular file".into());
        }
        if metadata.len() > 4 * 1024 * 1024 {
            return Err("control.jsonl exceeds the 4 MiB fixture limit".into());
        }

        let mut commands = self.lock_commands();
        if metadata.len() < commands.consumed {
            return Err("control.jsonl was truncated after commands were consumed".into());
        }
        let mut file = fs::File::open(&self.control_path)
            .map_err(|error| format!("cannot read control.jsonl: {error}"))?;
        file.seek(SeekFrom::Start(commands.consumed))
            .map_err(|error| format!("cannot seek control.jsonl: {error}"))?;
        let mut remaining = Vec::new();
        file.read_to_end(&mut remaining)
            .map_err(|error| format!("cannot read control.jsonl: {error}"))?;
        let Some(complete_len) = remaining.iter().rposition(|byte| *byte == b'\n') else {
            return Ok(Vec::new());
        };
        let complete_len = complete_len + 1;
        let complete = &remaining[..complete_len];
        commands.consumed += complete_len as u64;

        let mut parsed = Vec::new();
        let lines = std::str::from_utf8(complete)
            .map_err(|error| format!("control.jsonl is not UTF-8: {error}"))?;
        for line in lines.lines().filter(|line| !line.trim().is_empty()) {
            if line.len() > 16 * 1024 {
                return Err("fixture command exceeds the 16 KiB line limit".into());
            }
            let value: serde_json::Value = serde_json::from_str(line)
                .map_err(|error| format!("invalid fixture command JSON: {error}"))?;
            let Some(id) = value.get("id").and_then(serde_json::Value::as_str) else {
                return Err("fixture command has no string id".into());
            };
            if !commands.command_ids.insert(id.to_owned()) {
                self.emit(json!({
                    "event": "ack",
                    "id": id,
                    "status": "error",
                    "error": "command id was already used"
                }));
                continue;
            }
            parsed.push(value);
        }
        Ok(parsed)
    }

    fn dispatch(self: &Arc<Self>, command: serde_json::Value) {
        let id = command
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let op = command
            .get("op")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let key = command
            .get("window_key")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let target = self.lock_windows().get(&key).cloned();
        let Some(target) = target.filter(|target| target.live) else {
            self.emit(json!({
                "event": "ack",
                "id": id,
                "op": op,
                "window_key": key,
                "native": self.native_number(&key),
                "status": "error",
                "error": "target window is not live",
                "live": false
            }));
            return;
        };

        match op.as_str() {
            "focus" => {
                if let Some(native) = target.native.as_ref() {
                    native.focus();
                } else if let Some(app) = &target.app {
                    app.focus();
                }
                if let Some(app) = target.app {
                    let fixture = Arc::clone(self);
                    app.update(move |state, _tx| {
                        fixture.ack_for_state(&id, &op, state, "accepted", None);
                    });
                }
            }
            "close" => {
                if let Some(app) = target.app {
                    let fixture = Arc::clone(self);
                    app.update(move |state, tx| {
                        fixture.ack_for_state(&id, &op, state, "accepted", None);
                        tx.close_window();
                    });
                }
            }
            "key"
            | "text"
            | "navigate"
            | "bookmark_current"
            | "home_quick_access_visible"
            | "preview_panel_width"
            | "inspector_width"
            | "tabs_enabled"
            | "active_pane" => {
                let event = if op == "key" {
                    match parse_fixture_key(&command) {
                        Ok(event) => Some(event),
                        Err(error) => {
                            self.ack_error(&id, &op, &key, &error);
                            return;
                        }
                    }
                } else {
                    None
                };
                let input_text = command
                    .get("text")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                let item_id = command
                    .get("item_id")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                let visible = command.get("visible").and_then(serde_json::Value::as_bool);
                let enabled = command.get("enabled").and_then(serde_json::Value::as_bool);
                let pane = command
                    .get("pane")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                let field = command
                    .get("field")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                let path = command
                    .get("path")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                let width = command.get("width").and_then(serde_json::Value::as_f64);
                if op == "navigate"
                    && !path
                        .as_deref()
                        .is_some_and(|path| self.path_is_allowed(path))
                {
                    self.ack_error(&id, &op, &key, "path must resolve inside fixture A, B or C");
                    return;
                }
                let fixture = Arc::clone(self);
                let command_id = id.clone();
                let command_op = op.clone();
                let window_key = key.clone();
                if let Some(app) = target.app {
                    app.update(move |state, tx| {
                        if state.window_key() != window_key {
                            fixture.ack_for_state(
                                &command_id,
                                &command_op,
                                state,
                                "error",
                                Some("window key did not match target app"),
                            );
                            return;
                        }
                        let result = match command_op.as_str() {
                            "key" => event.as_ref().is_some_and(|event| {
                                crate::shell::dispatch_fixture_key(state, event, tx)
                            }),
                            "text" => field
                                .as_deref()
                                .zip(input_text.as_deref())
                                .is_some_and(|(field, text)| state.fixture_paste_text(field, text)),
                            "navigate" => {
                                if let Some(path) = path {
                                    state.navigate(path);
                                    true
                                } else {
                                    false
                                }
                            }
                            "bookmark_current" => {
                                let before = state.settings.bookmarks.clone();
                                state.toggle_current_bookmark();
                                state.settings.bookmarks != before
                            }
                            "home_quick_access_visible" => {
                                let Some((item_id, visible)) = item_id.as_deref().zip(visible)
                                else {
                                    fixture.ack_for_state(
                                        &command_id,
                                        &command_op,
                                        state,
                                        "error",
                                        Some("home quick access requires item_id and visible"),
                                    );
                                    return;
                                };
                                let before = state.home_settings.clone();
                                state.set_home_quick_access_visible(item_id, visible);
                                state.home_settings != before
                            }
                            "preview_panel_width" => width.is_some_and(|width| {
                                state.set_preview_panel_width(width as f32);
                                state.settings.preview_panel_width
                                    == Some(f64::from((width as f32).clamp(180.0, 520.0)))
                                    && state.settings_error.is_none()
                            }),
                            "inspector_width" => width.is_some_and(|width| {
                                state.set_inspector_width(width as f32);
                                state.settings.inspector_width
                                    == Some(f64::from((width as f32).clamp(220.0, 440.0)))
                                    && state.settings_error.is_none()
                            }),
                            "tabs_enabled" => enabled.is_some_and(|enabled| {
                                state.set_tabs_enabled(enabled);
                                state.settings.enable_tabs == enabled
                                    && state.settings_error.is_none()
                            }),
                            "active_pane" => pane.as_deref().is_some_and(|pane| {
                                let pane = match pane {
                                    "left" => ActivePane::Left,
                                    "right" => ActivePane::Right,
                                    _ => return false,
                                };
                                state.set_active_pane(pane);
                                state.settings.active_pane == pane && state.settings_error.is_none()
                            }),
                            _ => false,
                        };
                        fixture.ack_for_state(
                            &command_id,
                            &command_op,
                            state,
                            if result { "accepted" } else { "ignored" },
                            None,
                        );
                    });
                }
            }
            _ => self.ack_error(&id, &op, &key, "unsupported fixture operation"),
        }
    }

    fn path_is_allowed(&self, path: &str) -> bool {
        let Ok(path) = fs::canonicalize(path) else {
            return false;
        };
        ["A", "B", "C"].into_iter().any(|name| {
            fs::canonicalize(self.root.join("isolated-home").join(name))
                .is_ok_and(|allowed| path == allowed || path.starts_with(&allowed))
        })
    }

    fn ack_for_state(
        &self,
        id: &str,
        op: &str,
        state: &BrowserState,
        status: &str,
        error: Option<&str>,
    ) {
        let native = self.native_number(state.window_key());
        self.emit(json!({
            "event": "ack",
            "id": id,
            "op": op,
            "window_key": state.window_key(),
            "native": native,
            "path": state.current_path,
            "focused": state.fixture_focused,
            "live": true,
            "status": status,
            "handled": status == "accepted",
            "error": error,
            "settings": serde_json::to_value(&state.settings).unwrap_or(serde_json::Value::Null),
            "home_settings": serde_json::to_value(&state.home_settings).unwrap_or(serde_json::Value::Null)
        }));
    }

    fn ack_error(&self, id: &str, op: &str, key: &str, error: &str) {
        self.emit(json!({
            "event": "ack",
            "id": id,
            "op": op,
            "window_key": key,
            "native": self.native_number(key),
            "status": "error",
            "error": error,
            "live": true
        }));
    }

    fn native_number(&self, key: &str) -> Option<u32> {
        self.lock_windows().get(key).and_then(|window| {
            window
                .native
                .as_ref()
                .and_then(WindowHandle::window_number)
                .or(window.native_number)
        })
    }

    fn emit(&self, event: serde_json::Value) {
        eprintln!("[WindowFixture] {event}");
    }

    fn lock_windows(&self) -> MutexGuard<'_, HashMap<String, FixtureWindow>> {
        self.windows.lock().unwrap_or_else(|poisoned| {
            eprintln!("[WindowFixture] window registry lock was poisoned; recovering");
            poisoned.into_inner()
        })
    }

    fn lock_commands(&self) -> MutexGuard<'_, FixtureCommands> {
        self.commands.lock().unwrap_or_else(|poisoned| {
            eprintln!("[WindowFixture] command stream lock was poisoned; recovering");
            poisoned.into_inner()
        })
    }
}

fn parse_fixture_key(command: &serde_json::Value) -> Result<KeyEvent, String> {
    let key = command
        .get("key")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "key command requires a string key".to_owned())?;
    let mods_value = command.get("mods");
    let modifier = |name: &str| {
        mods_value
            .and_then(|mods| mods.get(name))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    };
    let mods = Mods {
        shift: modifier("shift"),
        cmd: modifier("cmd") || modifier("meta"),
        alt: modifier("alt"),
        ctrl: modifier("ctrl"),
        logo: modifier("logo"),
    };
    let normalized = key.to_ascii_lowercase();
    let logical = match normalized.as_str() {
        "enter" => Key::Enter,
        "escape" | "esc" => Key::Escape,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "left" | "arrowleft" => Key::Left,
        "right" | "arrowright" => Key::Right,
        "up" | "arrowup" => Key::Up,
        "down" | "arrowdown" => Key::Down,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        " " | "space" if mods.cmd => Key::Command(' '),
        _ if (mods.cmd || mods.ctrl || mods.logo) && normalized.chars().count() == 1 => {
            Key::Command(normalized.chars().next().expect("one character"))
        }
        _ if key.chars().count() == 1 => Key::Text(key.to_owned()),
        _ => return Err(format!("unsupported fixture key: {key}")),
    };
    Ok(KeyEvent { key: logical, mods })
}

struct SharedProfile {
    settings: Settings,
    home_settings: HomeSettings,
}

/// Serializes writes from all live windows and merges each window's edits into the shared profile.
pub(crate) struct ProfileWrites {
    paths: Arc<dyn PathProvider>,
    profile: Mutex<SharedProfile>,
}

impl ProfileWrites {
    pub(crate) fn new(
        paths: Arc<dyn PathProvider>,
        settings: Settings,
        home_settings: HomeSettings,
    ) -> Self {
        Self {
            paths,
            profile: Mutex::new(SharedProfile {
                settings,
                home_settings,
            }),
        }
    }

    pub(crate) fn persist_settings(
        &self,
        baseline: &Settings,
        current: &Settings,
    ) -> Result<Settings, CoreError> {
        let mut profile = self.lock();
        let mut merged = profile.settings.clone();
        merge_settings_changes(&mut merged, baseline, current);
        merge_workspace_changes(&mut merged, baseline, current);

        settings_v4::save_settings(self.paths.as_ref(), &merged)?;
        profile.settings = merged.clone();

        // Keep this window's in-memory navigation independent of the most recently saved
        // workspace snapshot from another window. The local Tabs mode must stay paired with
        // that local workspace so a second stale save cannot adopt the shared mode and publish
        // the old window's tab snapshot.
        let mut local = merged;
        local.enable_tabs = current.enable_tabs;
        copy_workspace(&mut local, current);
        Ok(local)
    }

    pub(crate) fn persist_home_settings(
        &self,
        baseline: &HomeSettings,
        current: &HomeSettings,
    ) -> Result<HomeSettings, CoreError> {
        let mut profile = self.lock();
        let mut merged = profile.home_settings.clone();
        merge_home_settings_changes(&mut merged, baseline, current);
        settings_v4::save_home_settings(self.paths.as_ref(), &merged)?;
        profile.home_settings = merged.clone();
        Ok(merged)
    }

    pub(crate) fn snapshot(&self) -> (Settings, HomeSettings) {
        let profile = self.lock();
        (profile.settings.clone(), profile.home_settings.clone())
    }

    fn lock(&self) -> MutexGuard<'_, SharedProfile> {
        self.profile.lock().unwrap_or_else(|poisoned| {
            eprintln!("[Shell] Shared profile lock was poisoned; recovering its latest state");
            poisoned.into_inner()
        })
    }
}

fn merge_workspace_changes(target: &mut Settings, baseline: &Settings, current: &Settings) {
    let workspace_changed = current.startup_path != baseline.startup_path
        || current.tab_state != baseline.tab_state
        || current.dual_pane_path != baseline.dual_pane_path
        || current.active_pane != baseline.active_pane;
    if !workspace_changed {
        return;
    }
    // A sibling may have toggled Tabs after this window took its baseline. Its workspace
    // belongs to the old mode and cannot safely replace the shared snapshot or live view.
    if target.enable_tabs != current.enable_tabs {
        return;
    }
    if current.enable_tabs {
        copy_workspace(target, current);
    } else {
        // Tabs-disabled navigation updates the live workspace while the saved tab snapshot stays shared.
        if current.startup_path != baseline.startup_path {
            target.startup_path = current.startup_path.clone();
        }
        if current.dual_pane_path != baseline.dual_pane_path {
            target.dual_pane_path = current.dual_pane_path.clone();
        }
        if current.active_pane != baseline.active_pane {
            target.active_pane = current.active_pane;
        }
        if baseline.enable_tabs
            && !current.enable_tabs
            && current.tab_state != baseline.tab_state
            && target.tab_state == baseline.tab_state
        {
            target.tab_state = current.tab_state.clone();
        }
    }
}

pub(crate) fn copy_workspace(target: &mut Settings, current: &Settings) {
    target.startup_path = current.startup_path.clone();
    target.tab_state = current.tab_state.clone();
    target.dual_pane_path = current.dual_pane_path.clone();
    target.active_pane = current.active_pane;
}

pub(crate) fn merge_settings_changes(
    target: &mut Settings,
    baseline: &Settings,
    current: &Settings,
) {
    macro_rules! copy_changed {
        ($($field:ident),+ $(,)?) => {
            $(
                if current.$field != baseline.$field {
                    target.$field = current.$field.clone();
                }
            )+
        };
    }

    copy_map_changes(
        &mut target.shortcuts,
        &baseline.shortcuts,
        &current.shortcuts,
    );
    copy_map_changes(
        &mut target.folder_icons,
        &baseline.folder_icons,
        &current.folder_icons,
    );
    copy_changed!(
        theme,
        use_system_theme,
        language,
        sort_by,
        sort_order,
        view_mode,
        show_dangerous_options,
        show_hidden_files,
        enable_search_history,
        enable_indexer,
        minimize_to_tray,
        start_on_login,
        auto_check_updates,
        custom_theme,
        launch_count,
        support_popup_dismissed,
        tour_prompt_dismissed,
        tour_completed,
        skip_full_disk_access_prompt,
        show_recent_files,
        show_folder_tree,
        use_legacy_tree_spacing,
        enable_tabs,
        global_content_search,
        global_clipboard,
        enable_syntax_highlighting,
        enable_git_status,
        git_include_untracked,
        show_file_hover_card,
        show_file_checkboxes,
        sidebar_width,
        preview_panel_width,
        inspector_width,
        show_utility_dashboard,
        dual_pane_enabled,
        native_menu_enabled,
        operation_panel_collapsed,
        utility_drawer_collapsed,
        enable_auto_checksum,
        default_checksum_algorithm,
        reduce_motion,
        high_contrast,
        large_text,
        bold_text,
        visible_focus,
        reduce_transparency,
        liquid_glass_mode,
        ui_density,
        update_channel,
        themed_icons,
        disable_hardware_acceleration,
        use_system_font_size,
        confirm_file_operations,
        file_conflict_behavior,
        max_thumbnail_size_mb,
        thumbnail_quality,
        auto_play_videos,
        preview_panel_position,
        max_preview_size_mb,
        grid_columns,
        icon_size,
        compact_file_info,
        show_file_extensions,
        max_search_history_items,
        max_directory_history_items,
        nav_transition_duration,
        operation_animation_duration,
        folder_icon_style,
        status_bar_items,
    );

    merge_list_column_widths(
        &mut target.list_column_widths,
        &baseline.list_column_widths,
        &current.list_column_widths,
    );

    merge_profile_list(
        &mut target.bookmarks,
        &baseline.bookmarks,
        &current.bookmarks,
        |target, baseline, current| {
            merge_ordered_string_list(target, baseline, current, 500, identity);
        },
    );
    target.bookmarks.truncate(500);
    let configured_search_history_limit = if current.max_search_history_items == 0 {
        5
    } else {
        current.max_search_history_items
    };
    let search_history_limit = configured_search_history_limit.clamp(1, 20) as usize;
    merge_profile_list(
        &mut target.search_history,
        &baseline.search_history,
        &current.search_history,
        |target, baseline, current| {
            merge_mru_string_list(target, baseline, current, search_history_limit, identity);
        },
    );
    target.search_history.truncate(search_history_limit);
    merge_profile_list(
        &mut target.saved_searches,
        &baseline.saved_searches,
        &current.saved_searches,
        |target, baseline, current| merge_saved_searches(target, baseline, current),
    );
    target.saved_searches.truncate(50);
    let directory_history_limit = target.max_directory_history_items.clamp(0, 100) as usize;
    merge_profile_list(
        &mut target.directory_history,
        &baseline.directory_history,
        &current.directory_history,
        |target, baseline, current| {
            merge_directory_history(target, baseline, current);
        },
    );
    trim_directory_history(&mut target.directory_history, directory_history_limit);
    merge_profile_list(
        &mut target.additional_index_locations,
        &baseline.additional_index_locations,
        &current.additional_index_locations,
        |target, baseline, current| {
            merge_membership_string_list(target, baseline, current, 64, identity);
        },
    );
    target.additional_index_locations.truncate(64);
    merge_profile_list(
        &mut target.recent_transfer_destinations,
        &baseline.recent_transfer_destinations,
        &current.recent_transfer_destinations,
        |target, baseline, current| {
            merge_mru_string_list(target, baseline, current, 8, identity_case_insensitive);
        },
    );
    target.recent_transfer_destinations =
        crate::shell_transfer::destination::normalize_recent_destinations(
            &target.recent_transfer_destinations,
        );
    merge_profile_list(
        &mut target.recent_files,
        &baseline.recent_files,
        &current.recent_files,
        |target, baseline, current| {
            merge_mru_string_list(target, baseline, current, 200, identity);
        },
    );
    target.recent_files.truncate(200);
    merge_profile_list(
        &mut target.dashboard_widgets,
        &baseline.dashboard_widgets,
        &current.dashboard_widgets,
        |target, baseline, current| {
            merge_ordered_string_list(target, baseline, current, 4, identity);
        },
    );
    target.dashboard_widgets.truncate(4);
}

fn merge_list_column_widths(
    target: &mut Option<ListColumnWidths>,
    baseline: &Option<ListColumnWidths>,
    current: &Option<ListColumnWidths>,
) {
    let mut merged = target.clone().unwrap_or_default();
    macro_rules! merge_width {
        ($field:ident) => {
            let baseline_width = baseline.as_ref().and_then(|widths| widths.$field);
            let current_width = current.as_ref().and_then(|widths| widths.$field);
            if current_width != baseline_width {
                merged.$field = current_width;
            }
        };
    }
    merge_width!(name);
    merge_width!(type_width);
    merge_width!(size);
    merge_width!(modified);

    let has_width = merged.name.is_some()
        || merged.type_width.is_some()
        || merged.size.is_some()
        || merged.modified.is_some();
    *target = has_width.then_some(merged);
}

fn merge_profile_list<T, F>(target: &mut T, baseline: &T, current: &T, merge: F)
where
    T: Clone + PartialEq,
    F: FnOnce(&mut T, &T, &T),
{
    if target == baseline {
        *target = current.clone();
    } else {
        merge(target, baseline, current);
    }
}

fn identity(value: &str) -> String {
    value.to_owned()
}

fn identity_case_insensitive(value: &str) -> String {
    value.trim().to_lowercase()
}

fn merge_membership_string_list<F>(
    target: &mut Vec<String>,
    baseline: &[String],
    current: &[String],
    limit: usize,
    key: F,
) where
    F: Fn(&str) -> String,
{
    let baseline_keys = baseline
        .iter()
        .map(|value| key(value))
        .collect::<HashSet<_>>();
    let current_keys = current
        .iter()
        .map(|value| key(value))
        .collect::<HashSet<_>>();
    let removed = baseline_keys
        .difference(&current_keys)
        .cloned()
        .collect::<HashSet<_>>();

    target.retain(|value| !removed.contains(&key(value)));
    for value in current {
        let value_key = key(value);
        if !baseline_keys.contains(&value_key)
            && !target.iter().any(|existing| key(existing) == value_key)
        {
            target.push(value.clone());
        }
    }
    target.truncate(limit);
}

fn merge_ordered_string_list<F>(
    target: &mut Vec<String>,
    baseline: &[String],
    current: &[String],
    limit: usize,
    key: F,
) where
    F: Fn(&str) -> String,
{
    let baseline_keys = baseline
        .iter()
        .map(|value| key(value))
        .collect::<HashSet<_>>();
    let current_keys = current
        .iter()
        .map(|value| key(value))
        .collect::<HashSet<_>>();
    let removed = baseline_keys
        .difference(&current_keys)
        .cloned()
        .collect::<HashSet<_>>();
    target.retain(|value| !removed.contains(&key(value)));

    let baseline_order = baseline
        .iter()
        .map(|value| key(value))
        .filter(|value_key| current_keys.contains(value_key))
        .collect::<Vec<_>>();
    let current_baseline_order = current
        .iter()
        .map(|value| key(value))
        .filter(|value_key| baseline_keys.contains(value_key))
        .collect::<Vec<_>>();
    let source_reordered = baseline_order != current_baseline_order;

    if source_reordered {
        let previous_target = target.clone();
        let target_keys = target
            .iter()
            .map(|value| key(value))
            .collect::<HashSet<_>>();
        let mut merged = current
            .iter()
            .filter(|value| {
                let value_key = key(value);
                !baseline_keys.contains(&value_key) || target_keys.contains(&value_key)
            })
            .cloned()
            .collect::<Vec<_>>();

        for (index, value) in previous_target.iter().enumerate() {
            let value_key = key(value);
            if baseline_keys.contains(&value_key)
                || merged.iter().any(|item| key(item) == value_key)
            {
                continue;
            }
            insert_by_target_neighbors(&mut merged, value.clone(), &previous_target, index, &key);
        }
        *target = merged;
    } else {
        for value in current {
            let value_key = key(value);
            if !baseline_keys.contains(&value_key)
                && !target.iter().any(|existing| key(existing) == value_key)
            {
                target.push(value.clone());
            }
        }
    }
    target.truncate(limit);
}

fn insert_by_target_neighbors<F>(
    list: &mut Vec<String>,
    value: String,
    source_order: &[String],
    source_index: usize,
    key: &F,
) where
    F: Fn(&str) -> String,
{
    if let Some(previous) = source_order[..source_index]
        .iter()
        .rev()
        .find_map(|neighbor| {
            let neighbor_key = key(neighbor);
            list.iter().rposition(|item| key(item) == neighbor_key)
        })
    {
        list.insert(previous.saturating_add(1), value);
    } else if let Some(next) = source_order[source_index.saturating_add(1)..]
        .iter()
        .find_map(|neighbor| {
            let neighbor_key = key(neighbor);
            list.iter().position(|item| key(item) == neighbor_key)
        })
    {
        list.insert(next, value);
    } else {
        list.push(value);
    }
}

fn merge_mru_string_list<F>(
    target: &mut Vec<String>,
    baseline: &[String],
    current: &[String],
    limit: usize,
    key: F,
) where
    F: Fn(&str) -> String,
{
    let baseline_positions = baseline
        .iter()
        .enumerate()
        .map(|(index, value)| (key(value), index))
        .collect::<HashMap<_, _>>();
    let current_keys = current
        .iter()
        .map(|value| key(value))
        .collect::<HashSet<_>>();
    let removed = baseline_positions
        .keys()
        .filter(|value_key| !current_keys.contains(*value_key))
        .cloned()
        .collect::<HashSet<_>>();
    target.retain(|value| !removed.contains(&key(value)));

    let mut seen_touched = HashSet::new();
    let mut touched_front = Vec::new();
    for (index, value) in current.iter().enumerate() {
        let value_key = key(value);
        let is_new = !baseline_positions.contains_key(&value_key);
        let moved_to_front = baseline_positions
            .get(&value_key)
            .is_some_and(|baseline_index| index < *baseline_index);
        if (is_new || moved_to_front) && seen_touched.insert(value_key) {
            touched_front.push(value.clone());
        }
    }

    if !touched_front.is_empty() {
        let touched_keys = touched_front
            .iter()
            .map(|value| key(value))
            .collect::<HashSet<_>>();
        target.retain(|value| !touched_keys.contains(&key(value)));
        touched_front.append(target);
        *target = touched_front;
    }
    target.truncate(limit);
}

fn merge_directory_history(target: &mut Vec<String>, baseline: &[String], current: &[String]) {
    let mut baseline_counts = HashMap::<String, usize>::new();
    let mut current_counts = HashMap::<String, usize>::new();
    for value in baseline {
        let count = baseline_counts.entry(value.clone()).or_default();
        *count = count.saturating_add(1);
    }
    for value in current {
        let count = current_counts.entry(value.clone()).or_default();
        *count = count.saturating_add(1);
    }

    if baseline_counts == current_counts && baseline != current {
        merge_ordered_string_list(target, baseline, current, usize::MAX, identity);
        return;
    }

    let mut removed_counts = baseline_counts
        .iter()
        .filter_map(|(value, count)| {
            let remaining = current_counts.get(value).copied().unwrap_or_default();
            (*count)
                .checked_sub(remaining)
                .filter(|removed| *removed > 0)
                .map(|removed| (value.clone(), removed))
        })
        .collect::<HashMap<_, _>>();
    target.retain(|value| {
        if let Some(remaining) = removed_counts.get_mut(value)
            && *remaining > 0
        {
            *remaining = remaining.saturating_sub(1);
            return false;
        }
        true
    });

    let mut occurrences = HashMap::<String, usize>::new();
    for value in current {
        let occurrence = occurrences.entry(value.clone()).or_default();
        *occurrence = occurrence.saturating_add(1);
        if *occurrence > baseline_counts.get(value).copied().unwrap_or_default() {
            target.push(value.clone());
        }
    }
}

fn trim_directory_history(target: &mut Vec<String>, limit: usize) {
    if target.len() > limit {
        target.drain(0..target.len().saturating_sub(limit));
    }
}

fn saved_search_key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn merge_saved_searches(
    target: &mut Vec<settings_v4::SavedSearch>,
    baseline: &[settings_v4::SavedSearch],
    current: &[settings_v4::SavedSearch],
) {
    let baseline_by_name = baseline
        .iter()
        .map(|item| (saved_search_key(&item.name), item))
        .collect::<HashMap<_, _>>();
    let current_by_name = current
        .iter()
        .map(|item| (saved_search_key(&item.name), item))
        .collect::<HashMap<_, _>>();
    target.retain(|item| {
        !baseline_by_name.contains_key(&saved_search_key(&item.name))
            || current_by_name.contains_key(&saved_search_key(&item.name))
    });

    for item in current {
        let key = saved_search_key(&item.name);
        let changed = baseline_by_name
            .get(&key)
            .is_none_or(|previous| *previous != item);
        if !changed {
            continue;
        }
        if let Some(existing) = target
            .iter_mut()
            .find(|existing| saved_search_key(&existing.name) == key)
        {
            *existing = item.clone();
        } else {
            target.push(item.clone());
        }
    }
    target.truncate(50);
}

fn copy_map_changes<V: Clone + PartialEq>(
    target: &mut std::collections::BTreeMap<String, V>,
    baseline: &std::collections::BTreeMap<String, V>,
    current: &std::collections::BTreeMap<String, V>,
) {
    let keys = baseline
        .keys()
        .chain(current.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    for key in keys {
        if baseline.get(&key) == current.get(&key) {
            continue;
        }
        if let Some(value) = current.get(&key) {
            target.insert(key, value.clone());
        } else {
            target.remove(&key);
        }
    }
}

pub(crate) fn merge_home_settings_changes(
    target: &mut HomeSettings,
    baseline: &HomeSettings,
    current: &HomeSettings,
) {
    macro_rules! copy_changed {
        ($($field:ident),+ $(,)?) => {
            $(
                if current.$field != baseline.$field {
                    target.$field = current.$field.clone();
                }
            )+
        };
    }

    copy_changed!(
        show_quick_access,
        show_recents,
        show_bookmarks,
        show_drives,
        show_disk_usage,
        compact_cards,
    );

    merge_profile_list(
        &mut target.hidden_quick_access_items,
        &baseline.hidden_quick_access_items,
        &current.hidden_quick_access_items,
        |target, baseline, current| {
            merge_membership_string_list(target, baseline, current, usize::MAX, identity);
        },
    );
    merge_profile_list(
        &mut target.quick_access_order,
        &baseline.quick_access_order,
        &current.quick_access_order,
        |target, baseline, current| {
            merge_ordered_string_list(target, baseline, current, usize::MAX, identity);
        },
    );
    merge_profile_list(
        &mut target.section_order,
        &baseline.section_order,
        &current.section_order,
        |target, baseline, current| {
            merge_ordered_string_list(target, baseline, current, usize::MAX, identity);
        },
    );
    merge_profile_list(
        &mut target.pinned_recents,
        &baseline.pinned_recents,
        &current.pinned_recents,
        |target, baseline, current| {
            merge_membership_string_list(target, baseline, current, 200, identity);
        },
    );
    target.pinned_recents.truncate(200);
    merge_profile_list(
        &mut target.sidebar_quick_access_order,
        &baseline.sidebar_quick_access_order,
        &current.sidebar_quick_access_order,
        |target, baseline, current| {
            merge_ordered_string_list(target, baseline, current, usize::MAX, identity);
        },
    );
    merge_profile_list(
        &mut target.hidden_sidebar_quick_access_items,
        &baseline.hidden_sidebar_quick_access_items,
        &current.hidden_sidebar_quick_access_items,
        |target, baseline, current| {
            merge_membership_string_list(target, baseline, current, usize::MAX, identity);
        },
    );
}
