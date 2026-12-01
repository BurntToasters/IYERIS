//! Desktop menu and tray ownership. `desktop-menu-tray-failure-modes.md` records the host cases.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use rune::tok::{Theme, type_};
use rune::{App, AppHandle, El, Key, KeyEvent, MenuItem, Shortcut, Tx, col, el, row, text};

use crate::shell::BrowserState;
use iyeris_core::settings_v4::ViewMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DesktopMenu {
    File,
    Edit,
    View,
    Go,
    Tools,
    Window,
    Help,
}

impl DesktopMenu {
    const ALL: [Self; 7] = [
        Self::File,
        Self::Edit,
        Self::View,
        Self::Go,
        Self::Tools,
        Self::Window,
        Self::Help,
    ];

    const fn id(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Edit => "edit",
            Self::View => "view",
            Self::Go => "go",
            Self::Tools => "tools",
            Self::Window => "window",
            Self::Help => "help",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Go => "Go",
            Self::Tools => "Tools",
            Self::Window => "Window",
            Self::Help => "Help",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|menu| {
            key == format!("desktop-menu-{}", menu.id())
                || key.starts_with(&format!("desktop-menu-item-{}-", menu.id()))
        })
    }

    fn next(self, offset: isize) -> Self {
        let index = self as usize;
        Self::ALL[(index as isize + offset).rem_euclid(Self::ALL.len() as isize) as usize]
    }
}

#[derive(Clone, Copy)]
enum Action {
    NewWindow,
    NewTab,
    NewFile,
    NewFolder,
    Quit,
    Copy,
    Cut,
    Paste,
    SelectAll,
    Rename,
    Delete,
    Grid,
    List,
    Column,
    DualPane,
    Refresh,
    Back,
    Forward,
    Up,
    Home,
    CommandPalette,
    FindDuplicates,
    Settings,
    Minimize,
    Close,
    Shortcuts,
}

#[derive(Clone, Copy)]
struct MenuAction {
    id: &'static str,
    menu: DesktopMenu,
    label: &'static str,
    shortcut: Option<&'static str>,
    action: Action,
    native: fn(&mut BrowserState, &mut Tx),
}

macro_rules! native_action {
    ($name:ident, $action:ident) => {
        fn $name(state: &mut BrowserState, tx: &mut Tx) {
            run_action(state, tx, Action::$action);
        }
    };
}

native_action!(new_window, NewWindow);
native_action!(new_tab, NewTab);
native_action!(new_file, NewFile);
native_action!(new_folder, NewFolder);
native_action!(quit, Quit);
native_action!(copy, Copy);
native_action!(cut, Cut);
native_action!(paste, Paste);
native_action!(select_all, SelectAll);
native_action!(rename, Rename);
native_action!(delete, Delete);
native_action!(grid, Grid);
native_action!(list, List);
native_action!(column, Column);
native_action!(dual_pane, DualPane);
native_action!(refresh, Refresh);
native_action!(back, Back);
native_action!(forward, Forward);
native_action!(up, Up);
native_action!(home, Home);
native_action!(command_palette, CommandPalette);
native_action!(find_duplicates, FindDuplicates);
native_action!(settings, Settings);
native_action!(minimize, Minimize);
native_action!(close, Close);
native_action!(shortcuts, Shortcuts);

const ACTIONS: &[MenuAction] = &[
    MenuAction {
        id: "new-window",
        menu: DesktopMenu::File,
        label: "New Window",
        shortcut: Some("mod+n"),
        action: Action::NewWindow,
        native: new_window,
    },
    MenuAction {
        id: "new-tab",
        menu: DesktopMenu::File,
        label: "New Tab",
        shortcut: Some("mod+t"),
        action: Action::NewTab,
        native: new_tab,
    },
    MenuAction {
        id: "new-file",
        menu: DesktopMenu::File,
        label: "New File",
        shortcut: None,
        action: Action::NewFile,
        native: new_file,
    },
    MenuAction {
        id: "new-folder",
        menu: DesktopMenu::File,
        label: "New Folder",
        shortcut: Some("mod+shift+n"),
        action: Action::NewFolder,
        native: new_folder,
    },
    MenuAction {
        id: "quit",
        menu: DesktopMenu::File,
        label: "Quit",
        shortcut: Some("mod+q"),
        action: Action::Quit,
        native: quit,
    },
    MenuAction {
        id: "copy",
        menu: DesktopMenu::Edit,
        label: "Copy",
        shortcut: Some("mod+c"),
        action: Action::Copy,
        native: copy,
    },
    MenuAction {
        id: "cut",
        menu: DesktopMenu::Edit,
        label: "Cut",
        shortcut: Some("mod+x"),
        action: Action::Cut,
        native: cut,
    },
    MenuAction {
        id: "paste",
        menu: DesktopMenu::Edit,
        label: "Paste",
        shortcut: Some("mod+v"),
        action: Action::Paste,
        native: paste,
    },
    MenuAction {
        id: "select-all",
        menu: DesktopMenu::Edit,
        label: "Select All",
        shortcut: Some("mod+a"),
        action: Action::SelectAll,
        native: select_all,
    },
    MenuAction {
        id: "rename",
        menu: DesktopMenu::Edit,
        label: "Rename",
        shortcut: Some("f2"),
        action: Action::Rename,
        native: rename,
    },
    MenuAction {
        id: "delete",
        menu: DesktopMenu::Edit,
        label: "Delete",
        shortcut: Some("delete"),
        action: Action::Delete,
        native: delete,
    },
    MenuAction {
        id: "grid",
        menu: DesktopMenu::View,
        label: "Grid",
        shortcut: Some("mod+1"),
        action: Action::Grid,
        native: grid,
    },
    MenuAction {
        id: "list",
        menu: DesktopMenu::View,
        label: "List",
        shortcut: Some("mod+2"),
        action: Action::List,
        native: list,
    },
    MenuAction {
        id: "column",
        menu: DesktopMenu::View,
        label: "Column",
        shortcut: Some("mod+3"),
        action: Action::Column,
        native: column,
    },
    MenuAction {
        id: "dual-pane",
        menu: DesktopMenu::View,
        label: "Dual Pane",
        shortcut: Some("mod+shift+d"),
        action: Action::DualPane,
        native: dual_pane,
    },
    MenuAction {
        id: "refresh",
        menu: DesktopMenu::View,
        label: "Refresh",
        shortcut: Some("f5"),
        action: Action::Refresh,
        native: refresh,
    },
    MenuAction {
        id: "back",
        menu: DesktopMenu::Go,
        label: "Back",
        shortcut: Some("alt+left"),
        action: Action::Back,
        native: back,
    },
    MenuAction {
        id: "forward",
        menu: DesktopMenu::Go,
        label: "Forward",
        shortcut: Some("alt+right"),
        action: Action::Forward,
        native: forward,
    },
    MenuAction {
        id: "up",
        menu: DesktopMenu::Go,
        label: "Up",
        shortcut: Some("alt+up"),
        action: Action::Up,
        native: up,
    },
    MenuAction {
        id: "home",
        menu: DesktopMenu::Go,
        label: "Home",
        shortcut: Some("mod+h"),
        action: Action::Home,
        native: home,
    },
    MenuAction {
        id: "command-palette",
        menu: DesktopMenu::Tools,
        label: "Command Palette",
        shortcut: Some("mod+shift+p"),
        action: Action::CommandPalette,
        native: command_palette,
    },
    MenuAction {
        id: "find-duplicates",
        menu: DesktopMenu::Tools,
        label: "Find Duplicates",
        shortcut: None,
        action: Action::FindDuplicates,
        native: find_duplicates,
    },
    MenuAction {
        id: "settings",
        menu: DesktopMenu::Tools,
        label: "Settings",
        shortcut: Some("mod+,"),
        action: Action::Settings,
        native: settings,
    },
    MenuAction {
        id: "minimize",
        menu: DesktopMenu::Window,
        label: "Minimize",
        shortcut: Some("mod+m"),
        action: Action::Minimize,
        native: minimize,
    },
    MenuAction {
        id: "close-window",
        menu: DesktopMenu::Window,
        label: "Close",
        shortcut: Some("mod+w"),
        action: Action::Close,
        native: close,
    },
    MenuAction {
        id: "shortcuts",
        menu: DesktopMenu::Help,
        label: "Keyboard Shortcuts",
        shortcut: Some("mod+/"),
        action: Action::Shortcuts,
        native: shortcuts,
    },
];

pub(crate) fn add_native_menu(mut app: App<BrowserState>, enabled: bool) -> App<BrowserState> {
    if !enabled || (!cfg!(target_os = "macos") && !rune::is_headless()) {
        return app;
    }
    for action in ACTIONS {
        let mut item = MenuItem::new(action.label, action.native)
            .id(format!("desktop-{}-{}", action.menu.id(), action.id))
            .menu(action.menu.label());
        if let Some(shortcut) = action
            .shortcut
            .and_then(|value| value.parse::<Shortcut>().ok())
        {
            item = item.key_equivalent(shortcut).keys_first();
        }
        app = app.menu_item(item);
    }
    app
}

pub(crate) fn window_menu_visible(state: &BrowserState) -> bool {
    state.native_menu_enabled_at_start && !cfg!(target_os = "macos")
}

pub(crate) fn menu_bar(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !window_menu_visible(state) {
        return None;
    }
    let mut controls = row()
        .key("desktop-menu-bar")
        .role("menubar")
        .label("Application menu")
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(4.0)
        .center_y()
        .fill(theme.card);
    for menu in DesktopMenu::ALL {
        let open = state.desktop_menu_open == Some(menu);
        controls = controls.child(
            el().key(format!("desktop-menu-{}", menu.id()))
                .role("button")
                .label(menu.label())
                .focusable(true)
                .h(26.0)
                .px(9.0)
                .center_y()
                .radius(5.0)
                .fill(if open {
                    theme.indicator
                } else {
                    theme.control_off
                })
                .border(1.0, theme.card_border)
                .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
                    toggle_menu(state, menu, tx);
                })
                .child(text(menu.label()).font(type_::LABEL).color(theme.text)),
        );
    }
    let mut bar = col().w_full().gap(0.0).child(controls);
    if let Some(menu) = state.desktop_menu_open {
        bar = bar.child(menu_panel(menu, theme));
    }
    Some(bar)
}

fn menu_panel(menu: DesktopMenu, theme: &Theme) -> El {
    let mut panel = col()
        .key(format!("desktop-menu-panel-{}", menu.id()))
        .role("menu")
        .label(format!("{} menu", menu.label()))
        .w(280.0)
        .gap(2.0)
        .px(5.0)
        .py(5.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .radius(7.0);
    for entry in ACTIONS.iter().filter(|entry| entry.menu == menu) {
        let action = entry.action;
        panel = panel.child(
            el().key(format!("desktop-menu-item-{}-{}", menu.id(), entry.id))
                .role("menuitem")
                .label(entry.label)
                .focusable(true)
                .w_full()
                .h(32.0)
                .px(8.0)
                .center_y()
                .radius(4.0)
                .fill(theme.control_off)
                .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
                    state.desktop_menu_open = None;
                    run_action(state, tx, action);
                })
                .child(text(entry.label).font(type_::LABEL).color(theme.text)),
        );
    }
    panel
}

fn toggle_menu(state: &mut BrowserState, menu: DesktopMenu, tx: &mut Tx) {
    if state.desktop_menu_open == Some(menu) {
        state.desktop_menu_open = None;
        tx.focus(format!("desktop-menu-{}", menu.id()), true);
    } else {
        state.desktop_menu_open = Some(menu);
        if let Some(entry) = ACTIONS.iter().find(|entry| entry.menu == menu) {
            tx.focus_when_shown(
                format!("desktop-menu-item-{}-{}", menu.id(), entry.id),
                true,
            );
        }
    }
}

pub(crate) fn handle_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(current) = state.desktop_menu_open else {
        return false;
    };
    if event.key == Key::Escape {
        state.desktop_menu_open = None;
        tx.focus(format!("desktop-menu-{}", current.id()), true);
        return true;
    }
    if event.key == Key::Left || event.key == Key::Right {
        let next = current.next(if event.key == Key::Left { -1 } else { 1 });
        toggle_menu(state, next, tx);
        return true;
    }
    if event.key == Key::Up || event.key == Key::Down {
        let entries = ACTIONS
            .iter()
            .filter(|entry| entry.menu == current)
            .collect::<Vec<_>>();
        if entries.is_empty() {
            return true;
        }
        let focused = tx.focused().map(str::to_owned);
        let focused_index = entries.iter().position(|entry| {
            focused.as_deref()
                == Some(format!("desktop-menu-item-{}-{}", current.id(), entry.id).as_str())
        });
        let next_index = if event.key == Key::Down {
            focused_index.map_or(0, |index| (index + 1) % entries.len())
        } else {
            focused_index.map_or(entries.len() - 1, |index| {
                (index + entries.len() - 1) % entries.len()
            })
        };
        let entry = entries[next_index];
        tx.focus(
            format!("desktop-menu-item-{}-{}", current.id(), entry.id),
            true,
        );
        return true;
    }
    if let Some(focused) = tx.focused()
        && let Some(menu) = DesktopMenu::from_key(focused)
        && menu != current
    {
        toggle_menu(state, menu, tx);
        return true;
    }
    false
}

fn run_action(state: &mut BrowserState, tx: &mut Tx, action: Action) {
    if matches!(
        action,
        Action::Copy | Action::Cut | Action::Paste | Action::SelectAll
    ) && route_text_action(state, tx, action)
    {
        return;
    }
    match action {
        Action::NewWindow => state.open_new_window(),
        Action::NewTab => state.new_tab(),
        Action::NewFile => {
            state.begin_create_file();
            tx.focus_when_shown("file-action-name", true);
        }
        Action::NewFolder => {
            state.begin_create_folder();
            tx.focus_when_shown("file-action-name", true);
        }
        Action::Quit => tx.quit(),
        Action::Copy => state.copy_selected(),
        Action::Cut => state.cut_selected(),
        Action::Paste => {
            if state.can_paste() {
                state.paste();
            }
        }
        Action::SelectAll => {
            if state.context_menu_path.is_none()
                && !state.search.open
                && state.name_action.is_none()
                && state.batch_rename.is_none()
                && !state.archive.open
                && !state.duplicates.open
                && !state.properties.open
                && !state.recovery_open
                && !state.theme_picker_open
                && !state.settings_panel_open
            {
                if state.settings.dual_pane_enabled
                    && state.settings.active_pane == iyeris_core::settings_v4::ActivePane::Right
                {
                    state.select_all_dual_items();
                } else {
                    state.select_all();
                }
            }
        }
        Action::Rename => {
            state.begin_rename();
            if state.name_action.is_some() {
                tx.focus_when_shown("file-action-name", true);
            }
        }
        Action::Delete => {
            state.begin_delete(false);
            if state.delete.prompt.is_some() {
                tx.focus_when_shown("delete-cancel", true);
            }
        }
        Action::Grid => state.set_view_mode(ViewMode::Grid),
        Action::List => state.set_view_mode(ViewMode::List),
        Action::Column => state.set_view_mode(ViewMode::Column),
        Action::DualPane => state.set_dual_pane_enabled(!state.settings.dual_pane_enabled),
        Action::Refresh => state.refresh_current_folder(),
        Action::Back => state.back(),
        Action::Forward => state.forward(),
        Action::Up => state.up(),
        Action::Home => state.navigate_home(),
        Action::CommandPalette => state.open_command_palette(tx),
        Action::FindDuplicates => {
            state.open_duplicate_finder();
            if state.duplicates.open {
                tx.focus_when_shown("duplicate-close", true);
            }
        }
        Action::Settings => state.toggle_settings_panel(),
        Action::Minimize => tx.minimize(),
        Action::Close => tx.close_window(),
        Action::Shortcuts => {
            crate::shell_shortcuts::editor::open(state, false);
            tx.focus_when_shown("shortcuts-editor-close", true);
        }
    }
}

fn route_text_action(state: &mut BrowserState, tx: &mut Tx, action: Action) -> bool {
    let Some(focused) = tx.focused().map(str::to_owned) else {
        return false;
    };
    let Some(edit) = state.desktop_menu_text_edit_mut(&focused) else {
        return false;
    };
    match action {
        Action::Copy | Action::Cut => {
            let sensitive = matches!(
                focused.as_str(),
                "archive-password" | "archive-password-confirm" | "archive-extract-password"
            );
            if !sensitive {
                let selected = edit.selected().to_owned();
                if !selected.is_empty() {
                    tx.copy(selected);
                    if matches!(action, Action::Cut) {
                        edit.insert("");
                    }
                }
            }
        }
        Action::Paste => tx.request_paste(),
        Action::SelectAll => edit.set_selection(0, edit.text.len()),
        _ => return false,
    }
    true
}

struct WindowEntry {
    handle: AppHandle<BrowserState>,
    focused: bool,
    last_focus: Option<Instant>,
    last_blur: Option<Instant>,
}

struct WindowSnapshot {
    key: String,
    handle: AppHandle<BrowserState>,
    focused: bool,
    last_focus: Option<Instant>,
    last_blur: Option<Instant>,
}

#[derive(Default)]
struct DesktopHost {
    windows: Mutex<HashMap<String, WindowEntry>>,
}

static HOST: OnceLock<Arc<DesktopHost>> = OnceLock::new();

pub(crate) fn initialize() {
    HOST.get_or_init(|| Arc::new(DesktopHost::default()));
}

pub(crate) fn is_initialized() -> bool {
    HOST.get().is_some()
}

fn host() -> Option<&'static Arc<DesktopHost>> {
    HOST.get()
}

pub(crate) fn register_window(key: &str, handle: AppHandle<BrowserState>) {
    if let Some(host) = host() {
        host.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                key.to_owned(),
                WindowEntry {
                    handle,
                    focused: false,
                    last_focus: None,
                    last_blur: None,
                },
            );
    }
}

pub(crate) fn focus_changed(key: &str, focused: bool) {
    if let Some(host) = host()
        && let Some(window) = host
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_mut(key)
    {
        window.focused = focused;
        if focused {
            window.last_focus = Some(Instant::now());
        } else {
            window.last_blur = Some(Instant::now());
        }
    }
}

pub(crate) fn unregister_window(key: &str) {
    if let Some(host) = host() {
        host.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(key);
    }
}

impl DesktopHost {
    fn entries(&self) -> Vec<WindowSnapshot> {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|(key, entry)| WindowSnapshot {
                key: key.clone(),
                handle: entry.handle.clone(),
                focused: entry.focused,
                last_focus: entry.last_focus,
                last_blur: entry.last_blur,
            })
            .collect()
    }

    fn show(&self, token: Option<String>) {
        let mut entries = self.entries();
        entries.sort_by_key(|window| (window.key != "main", std::cmp::Reverse(window.last_focus)));
        let Some(window) = entries.into_iter().next() else {
            return;
        };
        #[cfg(target_os = "macos")]
        window.handle.set_dock_icon(true);
        if let Some(token) = token {
            window.handle.activate(token);
        } else {
            window.handle.show();
            window.handle.focus();
        }
    }

    fn quit(&self) {
        for window in self.entries() {
            window.handle.quit();
        }
    }

    fn primary_click(&self, token: Option<String>) {
        let now = Instant::now();
        let entries = self.entries();
        let visible: Vec<_> = entries
            .iter()
            .filter(|window| window.handle.is_visible())
            .collect();
        if visible.is_empty() {
            self.show(token);
            return;
        }
        let recently_blurred = visible.iter().any(|window| {
            window
                .last_blur
                .and_then(|time| now.checked_duration_since(time))
                .is_some_and(|elapsed| elapsed < Duration::from_millis(500))
        });
        if visible.iter().any(|window| window.focused) || recently_blurred {
            #[cfg(target_os = "macos")]
            if let Some(window) = visible.first() {
                window.handle.set_dock_icon(false);
            }
            for window in visible {
                window.handle.hide();
            }
            return;
        }
        if let Some(window) = visible.into_iter().max_by_key(|window| window.last_focus) {
            if let Some(token) = token {
                window.handle.activate(token);
            } else {
                window.handle.focus();
            }
        }
    }
}

#[cfg(target_os = "macos")]
thread_local! {
    static TRAY_ICON: std::cell::RefCell<Option<tray_icon::TrayIcon>> = const { std::cell::RefCell::new(None) };
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
thread_local! {
    static TRAY_ICON: std::cell::RefCell<Option<rune::Tray>> = const { std::cell::RefCell::new(None) };
}

/// Whether this process shows its tray icon, so a closed window can live on behind it.
pub(crate) fn tray_installed() -> bool {
    TRAY_ICON.with(|tray| tray.borrow().is_some())
}

/// How many windows are registered with the desktop host.
pub(crate) fn window_count() -> usize {
    host().map_or(0, |host| host.entries().len())
}

pub(crate) fn install_tray() -> Result<(), String> {
    let host = host()
        .cloned()
        .ok_or_else(|| "desktop host was not initialized".to_owned())?;
    let already_installed = TRAY_ICON.with(|tray| tray.borrow().is_some());
    if already_installed {
        return Ok(());
    }
    let pixels = tray_pixels()?;
    #[cfg(target_os = "macos")]
    let tray = install_macos_tray(host, pixels)?;
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    let tray = {
        let icon = rune::TrayIcon::rgba(32, 32, pixels);
        let spec = rune::TraySpec::new("com.iyeris.browser", "IYERIS", icon)
            .tooltip("IYERIS")
            .menu(vec![
                rune::TrayItem::action("show", "Show IYERIS"),
                rune::TrayItem::Separator,
                rune::TrayItem::action("quit", "Quit"),
            ]);
        rune::Tray::new(spec, move |event| match event {
            rune::TrayEvent::Activate { token } => host.primary_click(token),
            rune::TrayEvent::Menu(id) if id == "show" => host.show(None),
            rune::TrayEvent::Menu(id) if id == "quit" => host.quit(),
            rune::TrayEvent::Menu(_) => {}
            _ => {}
        })
        .map_err(|error| error.to_string())?
    };
    TRAY_ICON.with(|slot| *slot.borrow_mut() = Some(tray));
    Ok(())
}

#[cfg(target_os = "macos")]
fn install_macos_tray(
    host: Arc<DesktopHost>,
    pixels: Vec<u8>,
) -> Result<tray_icon::TrayIcon, String> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let icon = tray_icon::Icon::from_rgba(pixels, 32, 32).map_err(|error| error.to_string())?;
    let menu = Menu::new();
    let show = MenuItem::with_id("show", "Show IYERIS", true, None);
    let separator = PredefinedMenuItem::separator();
    let quit = MenuItem::with_id("quit", "Quit", true, None);
    menu.append_items(&[&show, &separator, &quit])
        .map_err(|error| error.to_string())?;

    let click_host = Arc::clone(&host);
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            click_host.primary_click(None);
        }
    }));
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| match event.id().as_ref() {
        "show" => host.show(None),
        "quit" => host.quit(),
        _ => {}
    }));

    TrayIconBuilder::new()
        .with_tooltip("IYERIS")
        .with_icon(icon)
        .with_icon_as_template(true)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|error| error.to_string())
}

fn tray_pixels() -> Result<Vec<u8>, String> {
    #[cfg(target_os = "macos")]
    let source = include_bytes!("../../../src-tauri/icons/icon-tray-Template.png").as_slice();
    #[cfg(not(target_os = "macos"))]
    let source = include_bytes!("../../../dist/icon.png").as_slice();
    let icon = image::load_from_memory(source).map_err(|error| error.to_string())?;
    Ok(icon
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8()
        .into_raw())
}
