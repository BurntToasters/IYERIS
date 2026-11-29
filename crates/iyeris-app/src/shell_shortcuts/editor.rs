//! Native shortcut editor for the bindings stored in v4 Settings.

use rune::tok::{self, Theme, type_};
use rune::{Chord, El, Key, KeyEvent, KeyPlatform, ScrollSpec, Tx, col, el, row, text};

use iyeris_core::settings_v4::Settings;

use crate::shell::BrowserState;

#[derive(Default)]
pub(crate) struct EditorState {
    pub(crate) open: bool,
    capture_id: Option<String>,
    status: Option<String>,
    return_to_settings: bool,
}

#[derive(Clone, Copy)]
struct ShortcutDefinition {
    id: &'static str,
    label: &'static str,
    category: &'static str,
}

const DEFINITIONS: [ShortcutDefinition; 31] = [
    ShortcutDefinition {
        id: "command-palette",
        label: "Command Palette",
        category: "General",
    },
    ShortcutDefinition {
        id: "settings",
        label: "Open Settings",
        category: "General",
    },
    ShortcutDefinition {
        id: "shortcuts",
        label: "Show Shortcuts",
        category: "General",
    },
    ShortcutDefinition {
        id: "search",
        label: "Search",
        category: "General",
    },
    ShortcutDefinition {
        id: "global-search",
        label: "Global Search",
        category: "General",
    },
    ShortcutDefinition {
        id: "toggle-sidebar",
        label: "Toggle Sidebar",
        category: "General",
    },
    ShortcutDefinition {
        id: "go-back",
        label: "Go Back",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "go-forward",
        label: "Go Forward",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "go-up",
        label: "Go to Parent",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "go-home",
        label: "Go Home",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "new-tab",
        label: "New Tab",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "close-tab",
        label: "Close Current Tab",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "next-tab",
        label: "Next Tab",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "prev-tab",
        label: "Previous Tab",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "new-window",
        label: "New Window",
        category: "File Operations",
    },
    ShortcutDefinition {
        id: "new-folder",
        label: "New Folder",
        category: "File Operations",
    },
    ShortcutDefinition {
        id: "new-file",
        label: "New File",
        category: "File Operations",
    },
    ShortcutDefinition {
        id: "copy",
        label: "Copy",
        category: "File Operations",
    },
    ShortcutDefinition {
        id: "cut",
        label: "Cut",
        category: "File Operations",
    },
    ShortcutDefinition {
        id: "paste",
        label: "Paste",
        category: "File Operations",
    },
    ShortcutDefinition {
        id: "select-all",
        label: "Select All",
        category: "Selection",
    },
    ShortcutDefinition {
        id: "undo",
        label: "Undo",
        category: "Undo/Redo",
    },
    ShortcutDefinition {
        id: "redo",
        label: "Redo",
        category: "Undo/Redo",
    },
    ShortcutDefinition {
        id: "zoom-in",
        label: "Zoom In",
        category: "View",
    },
    ShortcutDefinition {
        id: "zoom-out",
        label: "Zoom Out",
        category: "View",
    },
    ShortcutDefinition {
        id: "zoom-reset",
        label: "Reset Zoom",
        category: "View",
    },
    ShortcutDefinition {
        id: "toggle-hidden-files",
        label: "Toggle Hidden Files",
        category: "View",
    },
    ShortcutDefinition {
        id: "properties",
        label: "Properties",
        category: "File Operations",
    },
    ShortcutDefinition {
        id: "restore-closed-tab",
        label: "Restore Closed Tab",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "focus-address-bar",
        label: "Focus Address Bar",
        category: "Navigation",
    },
    ShortcutDefinition {
        id: "toggle-preview-panel",
        label: "Toggle Preview Panel",
        category: "View",
    },
];

const CATEGORIES: [&str; 6] = [
    "General",
    "Navigation",
    "File Operations",
    "Selection",
    "Undo/Redo",
    "View",
];

pub(crate) fn open_from_settings(state: &mut BrowserState) {
    open(state, true);
}

pub(crate) fn open(state: &mut BrowserState, return_to_settings: bool) {
    state.settings_panel_open = false;
    state.theme_picker_open = false;
    state.action_overflow_open = false;
    state.close_search();
    state.dismiss_context_menu();
    state.command_palette.close();
    state.shortcuts_editor.open = true;
    state.shortcuts_editor.capture_id = None;
    state.shortcuts_editor.status = None;
    state.shortcuts_editor.return_to_settings = return_to_settings;
}

pub(crate) fn close(state: &mut BrowserState) {
    let return_to_settings = state.shortcuts_editor.return_to_settings;
    state.shortcuts_editor.open = false;
    state.shortcuts_editor.capture_id = None;
    state.shortcuts_editor.status = None;
    state.shortcuts_editor.return_to_settings = false;
    if return_to_settings {
        state.settings_panel_open = true;
    }
}

/// Captures keys before shell shortcuts or text-field navigation can consume them.
pub(crate) fn capture_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(id) = state.shortcuts_editor.capture_id.clone() else {
        return false;
    };

    if event.key == Key::Escape {
        state.shortcuts_editor.capture_id = None;
        state.shortcuts_editor.status = Some("Shortcut capture cancelled.".into());
        return true;
    }

    let Some(binding) = binding_from_event(event) else {
        state.shortcuts_editor.status =
            Some("Press a non-modifier key to finish this shortcut.".into());
        return true;
    };
    let Some(chord) = super::parse_binding(&binding) else {
        state.shortcuts_editor.status = Some("Shortcuts must include a modifier key.".into());
        return true;
    };

    match reserved_binding(&binding) {
        Some((label, action_id)) if action_id != Some(id.as_str()) => {
            state.shortcuts_editor.status = Some(format!("Shortcut is reserved for {label}."));
            return true;
        }
        _ => {}
    }

    for definition in DEFINITIONS {
        if definition.id == id {
            continue;
        }
        let Some(existing) = state.settings.shortcuts.get(definition.id) else {
            continue;
        };
        if super::parse_binding(existing)
            .is_some_and(|existing| existing.same_keys(&chord, KeyPlatform::current()))
        {
            state.shortcuts_editor.status =
                Some(format!("Shortcut is already used by {}.", definition.label));
            return true;
        }
    }

    set_binding(state, &id, binding, "Shortcut saved.");
    tx.focus(format!("shortcuts-change-{id}"), true);
    true
}

pub(crate) fn panel(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.shortcuts_editor.open {
        return None;
    }

    let defaults = Settings::default();
    let mut sections = col()
        .key("shortcuts-editor-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    for category in CATEGORIES {
        let mut section = col()
            .key(format!("shortcuts-section-{}", category_slug(category)))
            .w_full()
            .gap(4.0)
            .child(
                text(category)
                    .key(format!("shortcuts-category-{}", category_slug(category)))
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            );
        for definition in DEFINITIONS
            .into_iter()
            .filter(|definition| definition.category == category)
        {
            let binding = state
                .settings
                .shortcuts
                .get(definition.id)
                .map(Vec::as_slice)
                .unwrap_or_else(|| {
                    defaults
                        .shortcuts
                        .get(definition.id)
                        .map(Vec::as_slice)
                        .unwrap_or_default()
                });
            let default_binding = defaults
                .shortcuts
                .get(definition.id)
                .map(Vec::as_slice)
                .unwrap_or_default();
            section = section.child(shortcut_row(
                definition,
                binding,
                binding == default_binding,
                state.shortcuts_editor.capture_id.as_deref() == Some(definition.id),
                theme,
            ));
        }
        for (index, (title, binding)) in fixed_shortcuts(category).into_iter().enumerate() {
            let stable = format!("{}-{index}", category_slug(category));
            section = section.child(fixed_row(&stable, title, &binding, theme));
        }
        sections = sections.child(section);
    }

    let status = state
        .shortcuts_editor
        .status
        .clone()
        .or_else(|| {
            state
                .settings_error
                .as_ref()
                .map(|error| format!("Settings could not be saved: {error}"))
        })
        .unwrap_or_else(|| "Choose Change to record a shortcut. Escape cancels capture.".into());
    let close_button = editor_button(
        "Close",
        "shortcuts-editor-close",
        false,
        theme,
        |state, tx| {
            close(state);
            tx.focus(
                if state.settings_panel_open {
                    "settings-open"
                } else {
                    "command-palette-open"
                },
                true,
            );
        },
    );
    let header = row()
        .key("shortcuts-editor-heading")
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text("Keyboard Shortcuts")
                .key("shortcuts-editor-title")
                .font(type_::LABEL)
                .color(theme.text),
        )
        .child(el().grow(1.0))
        .child(close_button);

    Some(
        col()
            .key("shortcuts-editor")
            .role("dialog")
            .label("Keyboard Shortcuts")
            .w_full()
            .h(560.0)
            .max_h(560.0)
            .px(12.0)
            .py(8.0)
            .gap(8.0)
            .fill(theme.card)
            .border(1.0, theme.card_border)
            .child(header)
            .child(
                text(status.clone())
                    .key("shortcuts-editor-status")
                    .role("status")
                    .label(status)
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .single_line()
                    .truncate(),
            )
            .child(sections),
    )
}

fn shortcut_row(
    definition: ShortcutDefinition,
    binding: &[String],
    is_default: bool,
    is_capturing: bool,
    theme: &Theme,
) -> El {
    let binding_label = format_binding(binding);
    let row_label = if binding_label == "Unassigned" {
        format!("{}, Unassigned", definition.label)
    } else {
        format!("{}, {}", definition.label, binding_label)
    };
    let mut controls = row()
        .key(format!("shortcuts-controls-{}", definition.id))
        .gap(6.0)
        .center_y()
        .child(
            text(binding_label.clone())
                .key(format!("shortcut-binding-{}", definition.id))
                .role("label")
                .label(binding_label)
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );

    let id = definition.id.to_owned();
    controls = controls.child(editor_button(
        if is_capturing {
            "Press keys…"
        } else {
            "Change"
        },
        &format!("shortcuts-change-{}", definition.id),
        false,
        theme,
        move |state, tx| {
            state.shortcuts_editor.capture_id = Some(id.clone());
            state.shortcuts_editor.status = Some(format!(
                "Press a shortcut for {}. Escape cancels.",
                definition.label
            ));
            tx.focus(format!("shortcuts-change-{}", definition.id), true);
        },
    ));

    let id = definition.id.to_owned();
    controls = controls.child(editor_button(
        "Reset",
        &format!("shortcuts-reset-{}", definition.id),
        is_default,
        theme,
        move |state, _tx| reset_binding(state, &id),
    ));

    row()
        .key(format!("shortcut-row-{}", definition.id))
        .role("group")
        .label(row_label)
        .w_full()
        .h(38.0)
        .px(6.0)
        .gap(8.0)
        .center_y()
        .fill(theme.control_off)
        .child(
            text(definition.label)
                .key(format!("shortcut-title-{}", definition.id))
                .font(type_::LABEL)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .truncate(),
        )
        .child(controls)
}

fn fixed_row(key: &str, title: &str, binding: &str, theme: &Theme) -> El {
    row()
        .key(format!("shortcuts-fixed-{key}"))
        .role("group")
        .label(format!("{title}, {binding}"))
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(8.0)
        .center_y()
        .child(
            text(title)
                .key(format!("shortcuts-fixed-title-{key}"))
                .font(type_::LABEL)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .truncate(),
        )
        .child(
            text(binding)
                .key(format!("shortcuts-fixed-binding-{key}"))
                .role("label")
                .label(binding)
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
}

fn editor_button(
    label: &'static str,
    key: &str,
    disabled: bool,
    theme: &Theme,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    let button_key = key.to_owned();
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .px(8.0)
        .radius(tok::radius::MD)
        .center()
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            if !disabled {
                tx.focus(&button_key, true);
                action(state, tx);
            }
        })
        .child(text(label).font(type_::LABEL).color(theme.text))
}

fn set_binding(state: &mut BrowserState, id: &str, binding: Vec<String>, success: &str) {
    let old_binding = state.settings.shortcuts.get(id).cloned();
    state.settings.shortcuts.insert(id.to_owned(), binding);
    state.persist_settings();
    if let Some(error) = state.settings_error.as_ref() {
        if let Some(old_binding) = old_binding {
            state.settings.shortcuts.insert(id.to_owned(), old_binding);
        }
        state.shortcuts_editor.status = Some(format!("Could not save shortcut: {error}"));
    } else {
        state.shortcuts_editor.status = Some(success.to_owned());
    }
    state.shortcuts_editor.capture_id = None;
}

fn reset_binding(state: &mut BrowserState, id: &str) {
    let default = Settings::default();
    let binding = default.shortcuts.get(id).cloned().unwrap_or_default();
    set_binding(state, id, binding, "Shortcut reset to its default.");
}

fn binding_from_event(event: &KeyEvent) -> Option<Vec<String>> {
    let (mut key, ignore_shift) = match &event.key {
        Key::Text(value) => single_key(value)?,
        Key::Command(character) => single_key(&character.to_string())?,
        Key::Enter => ("Enter".to_owned(), false),
        Key::Backspace => ("Backspace".to_owned(), false),
        Key::Delete => ("Delete".to_owned(), false),
        Key::Left => ("ArrowLeft".to_owned(), false),
        Key::Right => ("ArrowRight".to_owned(), false),
        Key::Up => ("ArrowUp".to_owned(), false),
        Key::Down => ("ArrowDown".to_owned(), false),
        Key::Home => ("Home".to_owned(), false),
        Key::End => ("End".to_owned(), false),
        Key::PageUp => ("PageUp".to_owned(), false),
        Key::PageDown => ("PageDown".to_owned(), false),
        Key::Insert => ("Insert".to_owned(), false),
        Key::PrintScreen => ("PrintScreen".to_owned(), false),
        Key::ScrollLock => ("ScrollLock".to_owned(), false),
        Key::Pause => ("Pause".to_owned(), false),
        Key::Escape => ("Escape".to_owned(), false),
        Key::Tab => ("Tab".to_owned(), false),
        Key::Function(number) => (format!("F{number}"), false),
        Key::ContextMenu => ("ContextMenu".to_owned(), false),
        Key::Modifier { .. } => return None,
        _ => return None,
    };

    let mut binding = Vec::with_capacity(5);
    if event.mods.ctrl {
        binding.push("Ctrl".to_owned());
    }
    if event.mods.shift && !ignore_shift {
        binding.push("Shift".to_owned());
    }
    if event.mods.alt {
        binding.push("Alt".to_owned());
    }
    if event.mods.cmd || event.mods.logo {
        binding.push("Meta".to_owned());
    }
    if key.len() == 1 {
        key.make_ascii_uppercase();
    }
    binding.push(key);
    Some(binding)
}

pub(crate) fn matches_event(binding: &[String], event: &KeyEvent) -> bool {
    let Some(expected) = super::parse_binding(binding) else {
        return false;
    };
    let Some(event_binding) = binding_from_event(event) else {
        return false;
    };
    super::parse_binding(&event_binding)
        .is_some_and(|event_chord| expected.same_keys(&event_chord, KeyPlatform::current()))
}

fn single_key(value: &str) -> Option<(String, bool)> {
    if value == " " {
        return Some(("Space".to_owned(), false));
    }
    let mut characters = value.chars();
    let character = characters.next()?;
    if characters.next().is_some() || character.is_control() {
        return None;
    }
    let mapped = match character {
        '?' => ('/', true),
        '+' => ('=', true),
        '_' => ('-', true),
        _ => (character, false),
    };
    Some((mapped.0.to_string(), mapped.1))
}

fn reserved_binding(binding: &[String]) -> Option<(&'static str, Option<&'static str>)> {
    let chord = super::parse_binding(binding)?;
    let key_platform = KeyPlatform::current();
    let mac = key_platform == KeyPlatform::Mac;
    let reservations: [(&str, Option<&str>); 12] = [
        ("F5", Some("refresh")),
        ("Ctrl+R", Some("refresh")),
        ("Meta+R", Some("refresh")),
        ("Shift+Delete", None),
        ("Shift+ArrowUp", None),
        ("Shift+ArrowDown", None),
        ("Shift+ArrowLeft", None),
        ("Shift+ArrowRight", None),
        ("Ctrl+L", Some("focus-address-bar")),
        ("Ctrl+Shift+Z", Some("redo")),
        ("Meta+Z", Some("undo")),
        ("Meta+Shift+Z", Some("redo")),
    ];
    reservations.into_iter().find_map(|(text, action_id)| {
        if (text == "Ctrl+L" || text == "Ctrl+Shift+Z") && mac {
            return None;
        }
        if (text == "Meta+Z" || text == "Meta+Shift+Z") && !mac {
            return None;
        }
        let reserved = Chord::parse(text).ok()?;
        reserved
            .same_keys(&chord, key_platform)
            .then_some((reserved_label(text), action_id))
    })
}

fn reserved_label(binding: &str) -> &'static str {
    match binding {
        "F5" | "Ctrl+R" | "Meta+R" => "Refresh",
        "Ctrl+L" => "Focus Address Bar",
        "Ctrl+Shift+Z" | "Meta+Shift+Z" => "Redo",
        "Meta+Z" => "Undo",
        _ => "another keyboard action",
    }
}

fn format_binding(binding: &[String]) -> String {
    if binding.is_empty() {
        return "Unassigned".into();
    }
    binding
        .iter()
        .map(|key| format_key_label(key))
        .collect::<Vec<_>>()
        .join(" + ")
}

fn format_key_label(key: &str) -> String {
    match key {
        "Meta" if KeyPlatform::current() == KeyPlatform::Mac => "⌘ Cmd".into(),
        "Ctrl" if KeyPlatform::current() == KeyPlatform::Mac => "⌃ Ctrl".into(),
        "Alt" if KeyPlatform::current() == KeyPlatform::Mac => "⌥ Option".into(),
        "Shift" if KeyPlatform::current() == KeyPlatform::Mac => "⇧ Shift".into(),
        "ArrowLeft" => "←".into(),
        "ArrowRight" => "→".into(),
        "ArrowUp" => "↑".into(),
        "ArrowDown" => "↓".into(),
        "Escape" => "Esc".into(),
        "PageUp" => "Page Up".into(),
        "PageDown" => "Page Down".into(),
        "/" => "?".into(),
        key if key.len() == 1 => key.to_ascii_uppercase(),
        _ => key.into(),
    }
}

fn fixed_shortcuts(category: &str) -> Vec<(&'static str, String)> {
    let refresh_modifier = if KeyPlatform::current() == KeyPlatform::Mac {
        "⌘ Cmd"
    } else {
        "Ctrl"
    };
    match category {
        "General" => vec![
            ("Refresh", format!("F5 or {refresh_modifier} + R")),
            ("Close Search", "Escape".to_owned()),
        ],
        "Navigation" => vec![
            ("Navigate Files", "↑  ↓  ←  →".to_owned()),
            ("Open Selected", "Enter".to_owned()),
            ("First / Last File", "Home / End".to_owned()),
            ("Page Up / Page Down", "Page Up / Page Down".to_owned()),
            ("Go to Parent (Backspace)", "Backspace".to_owned()),
            ("Cycle Pane Focus", "F6".to_owned()),
            ("Context Menu", "Shift + F10".to_owned()),
        ],
        "File Operations" => vec![
            ("Rename", "F2".to_owned()),
            ("Delete (Trash)", "Delete".to_owned()),
            ("Permanent Delete", "Shift + Delete".to_owned()),
        ],
        "Selection" => vec![
            ("Multi-select", format!("{refresh_modifier} + Click")),
            ("Extend Selection", "Shift + ↑  ↓  ←  →".to_owned()),
            (
                "Move Focus (No Select)",
                format!("{refresh_modifier} + ↑  ↓  ←  →"),
            ),
            (
                "Toggle Selection at Cursor",
                format!("{refresh_modifier} + Space"),
            ),
        ],
        "Undo/Redo" if KeyPlatform::current() != KeyPlatform::Mac => {
            vec![("Redo (Alternate)", "Ctrl + Shift + Z".to_owned())]
        }
        "View" => vec![("Quick Look", "Space".to_owned())],
        _ => Vec::new(),
    }
}

fn category_slug(category: &str) -> String {
    category
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
