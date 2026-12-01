//! Native folder icon selection, persistence, and compact Rune dialog.
//!
//! Failure modes: invalid targets, missing v3 names, non-vector fallback glyphs, wrong-path
//! saves, stale focus, inaccessible options, failed persistence replacing the existing icon, and
//! reset changing a different folder's setting.

use std::collections::BTreeMap;

use iyeris_core::settings_v4::{ActivePane, FolderIconStyle};
use rune::tok::{self, Theme, type_};
use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_chrome::{Glass, GlassExt};
use crate::{shell_chrome, shell_folder_icon_icons};

const DIALOG_KEY: &str = "folder-icon-picker-dialog";
const CLOSE_KEY: &str = "folder-icon-picker-close";
const RESET_KEY: &str = "folder-icon-picker-reset";
const CANCEL_KEY: &str = "folder-icon-picker-cancel";

#[derive(Clone, Debug, Default)]
pub(crate) struct FolderIconPickerState {
    pub(crate) target_path: Option<String>,
    pub(crate) origin_focus: Option<String>,
    pub(crate) focused_icon: Option<String>,
    pub(crate) focus_key: Option<String>,
    pub(crate) save_error: Option<String>,
}

impl FolderIconPickerState {
    pub(crate) fn is_open(&self) -> bool {
        self.target_path.is_some()
    }
}

pub(crate) fn icon_name(
    folder_icons: &BTreeMap<String, String>,
    path: &str,
) -> Option<&'static str> {
    folder_icons
        .get(path)
        .and_then(|value| normalize_icon_name(value))
}

/// The glyph for a folder: its custom icon, else the default folder drawn in the
/// `folder_icon_style` variant (v3 `body.folder-style-*` in `src/css/twemoji.css`).
pub(crate) fn folder_icon(
    settings: &iyeris_core::settings_v4::Settings,
    path: &str,
    eligible: bool,
) -> &'static rune::Icon {
    if eligible
        && let Some(icon) =
            icon_name(&settings.folder_icons, path).and_then(shell_folder_icon_icons::icon)
    {
        return icon;
    }
    match settings.folder_icon_style {
        FolderIconStyle::Outline => &shell_folder_icon_icons::DEFAULT_FOLDER,
        FolderIconStyle::Filled | FolderIconStyle::Colored => {
            &shell_folder_icon_icons::DEFAULT_FOLDER_FILLED
        }
        FolderIconStyle::Monochrome => &shell_folder_icon_icons::DEFAULT_FOLDER_STROKE,
    }
}

/// The tint for an unselected folder glyph: the accent for Colored, the secondary text color for
/// Monochrome, otherwise `normal`.
pub(crate) fn folder_tint(
    settings: &iyeris_core::settings_v4::Settings,
    theme: &Theme,
    normal: rune::Color,
) -> rune::Color {
    match settings.folder_icon_style {
        FolderIconStyle::Colored => theme.indicator,
        FolderIconStyle::Monochrome => theme.text_secondary,
        FolderIconStyle::Outline | FolderIconStyle::Filled => normal,
    }
}

fn normalize_icon_name(value: &str) -> Option<&'static str> {
    let normalized = value.trim().to_ascii_lowercase();
    if let Some(name) = shell_folder_icon_icons::NAMES
        .iter()
        .copied()
        .find(|name| *name == normalized)
    {
        return Some(name);
    }
    match normalized.as_str() {
        "1f31f" => Some("sparkles"),
        "1f332" | "1f333" => Some("trees"),
        "1f33f" => Some("leaf"),
        "1f352" | "1f34e" => Some("apple"),
        "1f3a8" => Some("palette"),
        "1f3ae" => Some("gamepad-2"),
        "1f3b5" => Some("music"),
        "1f3ac" => Some("clapperboard"),
        "1f4f7" => Some("camera"),
        "1f4f9" => Some("video"),
        "1f310" => Some("globe"),
        "1f499" | "1f49a" | "1f49b" | "1f49c" | "2764" => Some("heart"),
        "1f4c1" => Some("folder"),
        "1f4c2" => Some("folder-open"),
        "1f4c3" | "1f4dd" => Some("file-text"),
        "1f4da" => Some("library"),
        "1f4d6" => Some("book-open"),
        "1f4e4" => Some("upload"),
        "1f4e6" => Some("package"),
        "1f512" => Some("lock"),
        "1f513" => Some("unlock"),
        "1f5a5" => Some("monitor"),
        "1f5c2" => Some("contact"),
        "1f5c3" => Some("archive"),
        "1f5d1" => Some("trash-2"),
        "1f680" => Some("rocket"),
        "1f6e0" => Some("wrench"),
        "1f532" => Some("home"),
        "2699" => Some("settings"),
        "270f" => Some("pencil"),
        "2b50" => Some("star"),
        "2708" => Some("plane"),
        "1f697" => Some("car"),
        "1f6b2" => Some("bike"),
        "26bd" | "1f3c0" => Some("trophy"),
        "2601" => Some("cloud"),
        "2600" => Some("sun"),
        _ => None,
    }
}

pub(crate) fn open_from_context(state: &mut BrowserState, origin_focus: String, tx: &mut Tx) {
    let Some(path) = state.context_menu_path.clone() else {
        return;
    };
    let pane = state
        .context_menu_pane
        .unwrap_or(if state.settings.dual_pane_enabled {
            state.settings.active_pane
        } else {
            ActivePane::Left
        });
    let eligible = state.pane_items(pane).iter().any(|item| {
        item.path == path && item.is_directory && !item.is_broken_symlink && !item.is_app_bundle
    });
    if !eligible {
        state.dismiss_context_menu();
        return;
    }

    let selected = icon_name(&state.settings.folder_icons, &path).unwrap_or("folder");
    let focus_key = option_key(selected);
    state.folder_icon_picker = FolderIconPickerState {
        target_path: Some(path),
        origin_focus: Some(origin_focus),
        focused_icon: Some(selected.to_owned()),
        focus_key: Some(focus_key.clone()),
        save_error: None,
    };
    state.dismiss_context_menu();
    tx.focus(focus_key, true);
}

pub(crate) fn close(state: &mut BrowserState, tx: &mut Tx) {
    let origin_focus = state.folder_icon_picker.origin_focus.clone();
    state.folder_icon_picker = FolderIconPickerState::default();
    if let Some(key) = origin_focus {
        tx.focus(key, true);
    }
}

pub(crate) fn handle_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key == Key::Escape {
        close(state, tx);
        return true;
    }
    if event.key == Key::Tab {
        let option = state
            .folder_icon_picker
            .focused_icon
            .as_deref()
            .unwrap_or("folder");
        let focus_order = [
            CLOSE_KEY.to_owned(),
            option_key(option),
            RESET_KEY.to_owned(),
            CANCEL_KEY.to_owned(),
        ];
        let current = tx
            .focused()
            .or(state.folder_icon_picker.focus_key.as_deref())
            .unwrap_or(focus_order[1].as_str());
        let index = focus_order
            .iter()
            .position(|key| key == current)
            .unwrap_or(1);
        let next = if event.mods.shift {
            (index + focus_order.len() - 1) % focus_order.len()
        } else {
            (index + 1) % focus_order.len()
        };
        let next_key = focus_order[next].clone();
        state.folder_icon_picker.focus_key = Some(next_key.clone());
        tx.focus(next_key, true);
        return true;
    }
    let focused = tx
        .focused()
        .or(state.folder_icon_picker.focus_key.as_deref())
        .unwrap_or("");
    if event.key == Key::Enter || event.key == Key::Text(" ".into()) {
        if focused == CLOSE_KEY || focused == CANCEL_KEY {
            close(state, tx);
        } else if focused == RESET_KEY {
            reset(state, tx);
        } else if let Some(name) = focused.strip_prefix("folder-icon-picker-option-")
            && let Some(name) = normalize_icon_name(name)
        {
            choose(state, name, tx);
        }
        return true;
    }
    if let Some(name) = focused.strip_prefix("folder-icon-picker-option-")
        && let Some(name) = normalize_icon_name(name)
        && handle_option_key(state, event, tx, name)
    {
        return true;
    }
    true
}

fn handle_option_key(
    state: &mut BrowserState,
    event: &KeyEvent,
    tx: &mut Tx,
    icon_name: &'static str,
) -> bool {
    if event.key == Key::Enter || event.key == Key::Text(" ".into()) {
        choose(state, icon_name, tx);
        return true;
    }
    let index = shell_folder_icon_icons::NAMES
        .iter()
        .position(|name| *name == icon_name)
        .unwrap_or(0);
    let next_index = match event.key {
        Key::Home => Some(0),
        Key::End => Some(shell_folder_icon_icons::NAMES.len() - 1),
        Key::Left | Key::Up => Some(
            (index + shell_folder_icon_icons::NAMES.len() - 1)
                % shell_folder_icon_icons::NAMES.len(),
        ),
        Key::Right | Key::Down => Some((index + 1) % shell_folder_icon_icons::NAMES.len()),
        _ => None,
    };
    if let Some(next_index) = next_index {
        let next_name = shell_folder_icon_icons::NAMES[next_index];
        state.folder_icon_picker.focused_icon = Some(next_name.to_owned());
        let next_key = option_key(next_name);
        state.folder_icon_picker.focus_key = Some(next_key.clone());
        tx.focus(next_key, true);
        return true;
    }
    false
}

fn choose(state: &mut BrowserState, name: &'static str, tx: &mut Tx) {
    if shell_folder_icon_icons::icon(name).is_none() {
        return;
    }
    let Some(path) = state.folder_icon_picker.target_path.clone() else {
        return;
    };
    if state
        .settings
        .folder_icons
        .get(&path)
        .is_some_and(|current| current == name)
    {
        close(state, tx);
        return;
    }
    let previous = state.settings.folder_icons.get(&path).cloned();
    state
        .settings
        .folder_icons
        .insert(path.clone(), name.to_owned());
    state.folder_icon_picker.focused_icon = Some(name.to_owned());
    state.folder_icon_picker.focus_key = Some(option_key(name));
    state.folder_icon_picker.save_error = None;
    state.persist_settings();
    if let Some(error) = state.settings_error.clone() {
        restore_icon_value(state, &path, previous);
        state.folder_icon_picker.save_error = Some(readable_error(&error));
        tx.focus(option_key(name), true);
        return;
    }
    close(state, tx);
}

fn reset(state: &mut BrowserState, tx: &mut Tx) {
    let Some(path) = state.folder_icon_picker.target_path.clone() else {
        return;
    };
    let previous = state.settings.folder_icons.remove(&path);
    if previous.is_none() {
        close(state, tx);
        return;
    }
    state.folder_icon_picker.save_error = None;
    state.persist_settings();
    if let Some(error) = state.settings_error.clone() {
        restore_icon_value(state, &path, previous);
        state.folder_icon_picker.save_error = Some(readable_error(&error));
        tx.focus(RESET_KEY, true);
        return;
    }
    close(state, tx);
}

fn restore_icon_value(state: &mut BrowserState, path: &str, previous: Option<String>) {
    if let Some(icon) = previous {
        state.settings.folder_icons.insert(path.to_owned(), icon);
    } else {
        state.settings.folder_icons.remove(path);
    }
}

fn readable_error(error: &str) -> String {
    let sanitized = error
        .chars()
        .filter(|character| !character.is_control())
        .take(220)
        .collect::<String>();
    format!("Could not save folder icon. The existing icon was kept. {sanitized}")
}

fn option_key(name: &str) -> String {
    format!("folder-icon-picker-option-{name}")
}

pub(crate) fn overlay(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.folder_icon_picker.is_open() {
        return None;
    }
    let path = state.folder_icon_picker.target_path.as_deref()?;
    let folder_name = std::path::Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path);
    let selected_icon = icon_name(&state.settings.folder_icons, path);
    let focus_icon = state
        .folder_icon_picker
        .focused_icon
        .as_deref()
        .and_then(normalize_icon_name)
        .unwrap_or_else(|| selected_icon.unwrap_or("folder"));
    let mut grid = row()
        .key("folder-icon-picker-grid")
        .role("listbox")
        .label("Folder icon choices")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .focus_group();
    for name in shell_folder_icon_icons::NAMES {
        let selected = selected_icon == Some(name);
        let is_focused = focus_icon == name;
        let key = option_key(name);
        let mark =
            shell_folder_icon_icons::icon(name).unwrap_or(&shell_folder_icon_icons::DEFAULT_FOLDER);
        let accessible_name = format!("Folder icon: {name}");
        grid = grid.child(
            el().key(key)
                .role("option")
                .label(accessible_name)
                .focusable(true)
                .focus_selected(selected)
                .w(48.0)
                .h(48.0)
                .center()
                .radius(tok::radius::MD)
                .fill(if selected {
                    theme.indicator
                } else {
                    theme.control_off
                })
                .border(
                    if is_focused { 2.0 } else { 1.0 },
                    if is_focused {
                        theme.text
                    } else {
                        theme.card_border
                    },
                )
                .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| choose(state, name, tx))
                .on_key(
                    move |state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                        handle_option_key(state, event, tx, name)
                    },
                )
                .child(
                    rune::icon(mark, 25.0)
                        .key(format!("folder-icon-picker-glyph-{name}"))
                        .color(if selected {
                            theme.knob
                        } else {
                            theme.text_secondary
                        })
                        .a11y_hidden(),
                ),
        );
    }
    let mut body = col()
        .key("folder-icon-picker-content")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(8.0)
        .child(
            text(folder_name.to_owned())
                .key("folder-icon-picker-path")
                .role("text")
                .label(folder_name.to_owned())
                .font(shell_chrome::body_style(state))
                .color(theme.text_secondary)
                .truncate(),
        )
        .child(
            col()
                .key("folder-icon-picker-scroll")
                .role("region")
                .label("Folder icon choices")
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(grid),
        );
    if let Some(error) = &state.folder_icon_picker.save_error {
        body = body.child(
            text(error.clone())
                .key("folder-icon-picker-error")
                .role("alert")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .wrap(),
        );
    }
    let close_header = el()
        .key(CLOSE_KEY)
        .role("button")
        .label("Close")
        .focusable(true)
        .w(32.0)
        .h(32.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| close(state, tx))
        .child(text("×").font(type_::TITLE).color(theme.text));
    let header = row()
        .key("folder-icon-picker-header")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            col().grow(1.0).min_w(0.0).child(
                text("Change Folder Icon")
                    .key("folder-icon-picker-title")
                    .role("heading")
                    .label(format!("Change Folder Icon for {folder_name}"))
                    .font(type_::TITLE)
                    .color(theme.text)
                    .truncate(),
            ),
        )
        .child(close_header);
    let reset_button = picker_button(RESET_KEY, "Reset to Default", theme, |state, tx| {
        reset(state, tx)
    });
    let cancel_button = picker_button(CANCEL_KEY, "Cancel", theme, close);
    let footer = row()
        .key("folder-icon-picker-footer")
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .justify_end()
        .child(reset_button)
        .child(cancel_button);
    let dialog = col()
        .key(DIALOG_KEY)
        .role("dialog")
        .label(format!("Change Folder Icon for {folder_name}"))
        .focus_group()
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .max_w(760.0)
        .max_h(700.0)
        .px(14.0)
        .py(12.0)
        .gap(8.0)
        .glass(state, theme.card, Glass::Modal)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
            close(state, tx)
        })
        .on_key(|state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
            handle_key(state, event, tx)
        })
        .child(header)
        .child(body)
        .child(footer);
    Some(
        row()
            .key("folder-icon-picker-overlay")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .px(12.0)
            .py(12.0)
            .center()
            .fill(theme.bg.alpha(0.72))
            .child(dialog),
    )
}

fn picker_button(
    key: &'static str,
    label: &'static str,
    theme: &Theme,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(32.0)
        .px(10.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(label).font(type_::LABEL).color(theme.text))
}
