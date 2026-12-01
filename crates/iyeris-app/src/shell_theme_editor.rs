//! Native custom-theme editor and its draft-only preview.
//!
//! # Failure inventory
//!
//! - Opening may seed stale defaults instead of the saved custom palette; verify saved fields.
//! - Presets may omit a field or bind to the wrong color; inspect all eight values and preview.
//! - Invalid hex may leak into the palette or valid shorthand may stay shorthand; inspect after Tab.
//! - Preview may mutate committed settings before Save; compare settings and restart state.
//! - Dirty close may discard without asking or discard on Keep Editing; exercise both actions.
//! - Save may fail after changing memory, overwrite another window, or lose the prior theme;
//!   make the profile unwritable and compare the retained v4 settings.
//! - Save may persist only the theme name or miss color surfaces; inspect restart colors.
//! - Narrow windows or keyboard traversal may hide controls or trap focus; exercise 520x650 + Tab.
//! - High contrast may be overridden by custom colors; verify black/white contrast precedence.
//! - System theme may be forced to Custom or draft colors may leak into system mode; switch modes.

use iyeris_core::settings_v4::{CustomTheme, Theme as AppearanceTheme};
use rune::tok::{self, Theme, type_};
use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text, text_input};

use crate::shell::BrowserState;
use crate::shell_chrome::{Glass, GlassExt};

const FIELDS: [(&str, &str); 8] = [
    ("accent", "Accent"),
    ("bg-primary", "Primary background"),
    ("bg-secondary", "Secondary background"),
    ("text-primary", "Primary text"),
    ("text-secondary", "Secondary text"),
    ("glass-bg", "Glass background"),
    ("glass-border", "Glass border"),
    ("icon-hue", "Icon hue"),
];

const SWATCHES: [&str; 12] = [
    "#0078D4", "#4A9EFF", "#2ECC71", "#FF7043", "#9C7CF4", "#F48FB1", "#26C6DA", "#FFFFFF",
    "#E0E1DD", "#A0A4A8", "#252525", "#0D1B2A",
];

pub(crate) struct ThemeEditorState {
    pub(crate) open: bool,
    draft: CustomTheme,
    name: rune::TextEdit,
    colors: [rune::TextEdit; 8],
    dirty: bool,
    confirm_discard: bool,
    focus_before_confirm: Option<String>,
    open_swatches_for: Option<usize>,
    last_focused_color: Option<usize>,
    save_error: Option<String>,
}

impl ThemeEditorState {
    pub(crate) fn new() -> Self {
        let draft = default_theme();
        Self {
            open: false,
            name: rune::TextEdit::new(draft.name.clone()),
            colors: std::array::from_fn(|index| {
                rune::TextEdit::new(field_value(&draft, index).to_owned())
            }),
            draft,
            dirty: false,
            confirm_discard: false,
            focus_before_confirm: None,
            open_swatches_for: None,
            last_focused_color: None,
            save_error: None,
        }
    }

    fn sync_inputs(&mut self) {
        self.name = rune::TextEdit::new(self.draft.name.clone());
        for (index, input) in self.colors.iter_mut().enumerate() {
            *input = rune::TextEdit::new(field_value(&self.draft, index).to_owned());
        }
    }

    fn set_color(&mut self, index: usize, value: &str) {
        if let Some(parsed) = parse_hex(value) {
            set_field_value(&mut self.draft, index, &parsed);
            self.dirty = true;
            self.save_error = None;
        }
    }

    fn normalize_color_input(&mut self, index: usize) {
        let Some(input) = self.colors.get_mut(index) else {
            return;
        };
        if let Some(parsed) = parse_hex(&input.text) {
            input.text = parsed.clone();
            self.set_color(index, &parsed);
        } else {
            input.text = field_value(&self.draft, index).to_owned();
        }
    }

    fn update_name(&mut self) {
        self.draft.name = self.name.text.clone();
        self.dirty = true;
        self.save_error = None;
    }

    pub(crate) fn poll_focus(&mut self, focused: Option<&str>) -> bool {
        let current = if self.open {
            focused.and_then(color_index_for_key)
        } else {
            None
        };
        let previous = std::mem::replace(&mut self.last_focused_color, current);
        if let Some(previous) = previous.filter(|previous| Some(*previous) != current) {
            self.normalize_color_input(previous);
            return true;
        }
        false
    }
}

impl Default for ThemeEditorState {
    fn default() -> Self {
        Self::new()
    }
}

fn default_theme() -> CustomTheme {
    CustomTheme {
        name: "My Custom Theme".to_owned(),
        accent_color: "#0078D4".to_owned(),
        bg_primary: "#1A1A1A".to_owned(),
        bg_secondary: "#252525".to_owned(),
        text_primary: "#FFFFFF".to_owned(),
        text_secondary: "#B0B0B0".to_owned(),
        glass_bg: "#FFFFFF".to_owned(),
        glass_border: "#FFFFFF".to_owned(),
        icon_hue: "#0078D4".to_owned(),
    }
}

fn preset(id: &str) -> Option<CustomTheme> {
    let theme = match id {
        "midnight" => CustomTheme {
            name: "Midnight Blue".to_owned(),
            accent_color: "#4A9EFF".to_owned(),
            bg_primary: "#0D1B2A".to_owned(),
            bg_secondary: "#1B263B".to_owned(),
            text_primary: "#E0E1DD".to_owned(),
            text_secondary: "#A0A4A8".to_owned(),
            glass_bg: "#FFFFFF".to_owned(),
            glass_border: "#4A9EFF".to_owned(),
            icon_hue: "#4A9EFF".to_owned(),
        },
        "forest" => CustomTheme {
            name: "Forest Green".to_owned(),
            accent_color: "#2ECC71".to_owned(),
            bg_primary: "#1A2F1A".to_owned(),
            bg_secondary: "#243524".to_owned(),
            text_primary: "#E8F5E9".to_owned(),
            text_secondary: "#A5D6A7".to_owned(),
            glass_bg: "#FFFFFF".to_owned(),
            glass_border: "#2ECC71".to_owned(),
            icon_hue: "#2ECC71".to_owned(),
        },
        "sunset" => CustomTheme {
            name: "Sunset Orange".to_owned(),
            accent_color: "#FF7043".to_owned(),
            bg_primary: "#1F1410".to_owned(),
            bg_secondary: "#2D1F1A".to_owned(),
            text_primary: "#FFF3E0".to_owned(),
            text_secondary: "#FFAB91".to_owned(),
            glass_bg: "#FFFFFF".to_owned(),
            glass_border: "#FF7043".to_owned(),
            icon_hue: "#FF7043".to_owned(),
        },
        "lavender" => CustomTheme {
            name: "Lavender Purple".to_owned(),
            accent_color: "#9C7CF4".to_owned(),
            bg_primary: "#1A1625".to_owned(),
            bg_secondary: "#251F33".to_owned(),
            text_primary: "#EDE7F6".to_owned(),
            text_secondary: "#B39DDB".to_owned(),
            glass_bg: "#FFFFFF".to_owned(),
            glass_border: "#9C7CF4".to_owned(),
            icon_hue: "#9C7CF4".to_owned(),
        },
        "rose" => CustomTheme {
            name: "Rose Pink".to_owned(),
            accent_color: "#F48FB1".to_owned(),
            bg_primary: "#1F1418".to_owned(),
            bg_secondary: "#2D1F24".to_owned(),
            text_primary: "#FCE4EC".to_owned(),
            text_secondary: "#F8BBD9".to_owned(),
            glass_bg: "#FFFFFF".to_owned(),
            glass_border: "#F48FB1".to_owned(),
            icon_hue: "#F48FB1".to_owned(),
        },
        "ocean" => CustomTheme {
            name: "Ocean Teal".to_owned(),
            accent_color: "#26C6DA".to_owned(),
            bg_primary: "#0D1F22".to_owned(),
            bg_secondary: "#1A2F33".to_owned(),
            text_primary: "#E0F7FA".to_owned(),
            text_secondary: "#80DEEA".to_owned(),
            glass_bg: "#FFFFFF".to_owned(),
            glass_border: "#26C6DA".to_owned(),
            icon_hue: "#26C6DA".to_owned(),
        },
        _ => return None,
    };
    Some(theme)
}

fn parse_hex(value: &str) -> Option<String> {
    let value = value.trim();
    let trimmed = value.strip_prefix('#').unwrap_or(value);
    match trimmed.len() {
        3 if trimmed.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            let mut expanded = String::with_capacity(7);
            expanded.push('#');
            for byte in trimmed.bytes() {
                let c = (byte as char).to_ascii_uppercase();
                expanded.push(c);
                expanded.push(c);
            }
            Some(expanded)
        }
        6 if trimmed.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            Some(format!("#{}", trimmed.to_ascii_uppercase()))
        }
        _ => None,
    }
}

fn field_value(theme: &CustomTheme, index: usize) -> &str {
    match index {
        0 => &theme.accent_color,
        1 => &theme.bg_primary,
        2 => &theme.bg_secondary,
        3 => &theme.text_primary,
        4 => &theme.text_secondary,
        5 => &theme.glass_bg,
        6 => &theme.glass_border,
        _ => &theme.icon_hue,
    }
}

pub(crate) fn desktop_menu_text_edit_mut<'a>(
    state: &'a mut BrowserState,
    key: &str,
) -> Option<&'a mut rune::TextEdit> {
    if key == "theme-editor-name" {
        return Some(&mut state.theme_editor.name);
    }
    let field = key.strip_prefix("theme-editor-hex-")?;
    let index = FIELDS.iter().position(|(id, _)| *id == field)?;
    state.theme_editor.colors.get_mut(index)
}

fn set_field_value(theme: &mut CustomTheme, index: usize, value: &str) {
    let destination = match index {
        0 => &mut theme.accent_color,
        1 => &mut theme.bg_primary,
        2 => &mut theme.bg_secondary,
        3 => &mut theme.text_primary,
        4 => &mut theme.text_secondary,
        5 => &mut theme.glass_bg,
        6 => &mut theme.glass_border,
        _ => &mut theme.icon_hue,
    };
    destination.clear();
    destination.push_str(value);
}

pub(crate) fn settings_entry(theme: &Theme) -> El {
    el().key("theme-editor-open")
        .role("button")
        .label("Customize theme")
        .focusable(true)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| open(state, tx))
        .child(text("Customize theme").font(type_::LABEL).color(theme.text))
}

pub(crate) fn open(state: &mut BrowserState, tx: &mut Tx) {
    let mut draft = state
        .settings
        .custom_theme
        .clone()
        .unwrap_or_else(default_theme);
    for index in 0..FIELDS.len() {
        if let Some(normalized) = parse_hex(field_value(&draft, index)) {
            set_field_value(&mut draft, index, &normalized);
        }
    }
    state.theme_editor.draft = draft;
    state.theme_editor.sync_inputs();
    state.theme_editor.dirty = false;
    state.theme_editor.confirm_discard = false;
    state.theme_editor.focus_before_confirm = None;
    state.theme_editor.open_swatches_for = None;
    state.theme_editor.last_focused_color = None;
    state.theme_editor.save_error = None;
    state.theme_editor.open = true;
    tx.focus_when_shown("theme-editor-name", true);
}

fn close(state: &mut BrowserState, tx: &mut Tx) {
    state.theme_editor.open = false;
    state.theme_editor.confirm_discard = false;
    state.theme_editor.open_swatches_for = None;
    tx.focus_when_shown("theme-editor-open", true);
}

fn request_close(state: &mut BrowserState, tx: &mut Tx) {
    if !state.theme_editor.confirm_discard {
        if state.theme_editor.dirty {
            state.theme_editor.focus_before_confirm = tx.focused().map(str::to_owned);
            state.theme_editor.confirm_discard = true;
            tx.focus_when_shown("theme-editor-keep-editing", true);
        } else {
            close(state, tx);
        }
    }
}

pub(crate) fn handle_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if !state.theme_editor.open {
        return false;
    }
    if event.key == Key::Escape {
        if state.theme_editor.confirm_discard {
            keep_editing(state, tx);
        } else {
            request_close(state, tx);
        }
        return true;
    }
    if event.key == Key::Tab {
        if state.theme_editor.confirm_discard {
            let keys = ["theme-editor-keep-editing", "theme-editor-discard"];
            let current = tx.focused().unwrap_or(keys[0]);
            let index = keys.iter().position(|key| *key == current).unwrap_or(0);
            let next = if event.mods.shift {
                (index + keys.len() - 1) % keys.len()
            } else {
                (index + 1) % keys.len()
            };
            focus_key(tx, keys[next]);
            return true;
        }
        if let Some(index) = tx.focused().and_then(color_index_for_key) {
            state.theme_editor.normalize_color_input(index);
        }
        let keys = focus_order(state);
        if keys.is_empty() {
            return true;
        }
        let focused = tx.focused().unwrap_or("theme-editor-name");
        let index = keys.iter().position(|key| key == focused).unwrap_or(0);
        let next = if event.mods.shift {
            (index + keys.len() - 1) % keys.len()
        } else {
            (index + 1) % keys.len()
        };
        focus_key(tx, &keys[next]);
        return true;
    }
    if event.key == Key::Enter {
        activate_focused(state, tx);
        return true;
    }
    if matches!(&event.key, Key::Text(space) if space == " ") {
        if tx.focused().is_some_and(is_text_input_key) {
            return false;
        }
        activate_focused(state, tx);
        return true;
    }
    true
}

fn handle_input_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    matches!(&event.key, Key::Tab | Key::Escape) && handle_key(state, event, tx)
}

fn is_text_input_key(key: &str) -> bool {
    key == "theme-editor-name" || color_index_for_key(key).is_some()
}

fn activate_focused(state: &mut BrowserState, tx: &mut Tx) {
    let Some(focused) = tx.focused() else {
        return;
    };
    match focused {
        "theme-editor-save" => save(state, tx),
        "theme-editor-cancel" | "theme-editor-close" => request_close(state, tx),
        "theme-editor-discard" => discard(state, tx),
        "theme-editor-keep-editing" => keep_editing(state, tx),
        _ if focused.starts_with("theme-editor-swatch-close-") => {
            state.theme_editor.open_swatches_for = None;
        }
        _ if focused.starts_with("theme-editor-preset-") => {
            if let Some(id) = focused.strip_prefix("theme-editor-preset-") {
                apply_preset(state, id);
            }
        }
        _ if focused.starts_with("theme-editor-color-") => {
            if let Some(index) = color_button_index(focused) {
                state.theme_editor.open_swatches_for = Some(index);
            }
        }
        _ if focused.starts_with("theme-editor-swatch-") => {
            if let Some((field, index)) = swatch_index(focused)
                && let Some(value) = SWATCHES.get(index)
            {
                state.theme_editor.set_color(field, value);
                state.theme_editor.colors[field] = rune::TextEdit::new((*value).to_owned());
            }
        }
        _ => {}
    }
}

fn color_index_for_key(key: &str) -> Option<usize> {
    FIELDS.iter().enumerate().find_map(|(index, (field, _))| {
        (key == format!("theme-editor-hex-{field}")).then_some(index)
    })
}

fn color_button_index(key: &str) -> Option<usize> {
    FIELDS.iter().enumerate().find_map(|(index, (field, _))| {
        (key == format!("theme-editor-color-{field}")).then_some(index)
    })
}

fn swatch_index(key: &str) -> Option<(usize, usize)> {
    FIELDS
        .iter()
        .enumerate()
        .find_map(|(field_index, (field, _))| {
            let suffix = key.strip_prefix(&format!("theme-editor-swatch-{field}-"))?;
            suffix
                .parse()
                .ok()
                .map(|swatch_index| (field_index, swatch_index))
        })
}

fn focus_order(state: &BrowserState) -> Vec<String> {
    let mut keys = vec![
        "theme-editor-close".to_owned(),
        "theme-editor-name".to_owned(),
    ];
    keys.extend(
        ["midnight", "forest", "sunset", "lavender", "rose", "ocean"]
            .into_iter()
            .map(|preset| format!("theme-editor-preset-{preset}")),
    );
    for (index, (field, _)) in FIELDS.iter().enumerate() {
        keys.push(format!("theme-editor-color-{field}"));
        keys.push(format!("theme-editor-hex-{field}"));
        if state.theme_editor.open_swatches_for == Some(index) {
            keys.extend(
                (0..SWATCHES.len()).map(|swatch| format!("theme-editor-swatch-{field}-{swatch}")),
            );
            keys.push(format!("theme-editor-swatch-close-{field}"));
        }
    }
    keys.push("theme-editor-save".to_owned());
    keys.push("theme-editor-cancel".to_owned());
    keys
}

fn focus_key(tx: &mut Tx, key: &str) {
    tx.focus(key, true);
    tx.scroll_into_view(key.to_owned());
}

fn discard(state: &mut BrowserState, tx: &mut Tx) {
    state.theme_editor.dirty = false;
    close(state, tx);
}

fn keep_editing(state: &mut BrowserState, tx: &mut Tx) {
    state.theme_editor.confirm_discard = false;
    if let Some(key) = state.theme_editor.focus_before_confirm.take() {
        focus_key(tx, &key);
    } else {
        focus_key(tx, "theme-editor-name");
    }
}

fn save(state: &mut BrowserState, tx: &mut Tx) {
    for index in 0..FIELDS.len() {
        state.theme_editor.normalize_color_input(index);
    }
    let mut draft = state.theme_editor.draft.clone();
    let name = state.theme_editor.name.text.trim();
    draft.name = if name.is_empty() {
        "My Custom Theme".to_owned()
    } else {
        let mut limited = String::new();
        let mut units = 0;
        for character in name.chars() {
            let next_units = character.len_utf16();
            if units + next_units > 100 {
                break;
            }
            units += next_units;
            limited.push(character);
        }
        limited
    };

    let previous_settings = state.settings.clone();
    state.settings.theme = AppearanceTheme::Custom;
    state.settings.use_system_theme = false;
    state.settings.custom_theme = Some(draft.clone());
    state.settings_error = None;
    state.persist_settings();

    let saved = state.settings_error.is_none()
        && state.settings_baseline.theme == AppearanceTheme::Custom
        && !state.settings_baseline.use_system_theme
        && state.settings_baseline.custom_theme.as_ref() == Some(&draft);
    if saved {
        state.theme_editor.draft = state.settings.custom_theme.clone().unwrap_or(draft);
        state.theme_editor.sync_inputs();
        state.theme_editor.dirty = false;
        close(state, tx);
    } else {
        state.settings = previous_settings;
        state.theme_editor.save_error = Some(
            state
                .settings_error
                .clone()
                .unwrap_or_else(|| "The theme could not be saved.".to_owned()),
        );
        focus_key(tx, "theme-editor-save");
    }
}

pub(crate) fn overlay(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.theme_editor.open {
        return None;
    }
    let dialog = col()
        .key("theme-editor-dialog")
        .role("dialog")
        .label("Custom theme editor")
        .focus_group()
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .max_w(1120.0)
        .max_h(720.0)
        .px(14.0)
        .py(12.0)
        .gap(10.0)
        .glass(state, theme.card, Glass::Modal)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
            request_close(state, tx);
        })
        .on_key(|state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
            if handle_key(state, event, tx) {
                true
            } else {
                state.theme_editor.open
            }
        })
        .child(header(theme))
        .child(if state.theme_editor.confirm_discard {
            discard_confirmation(theme)
        } else {
            editor_content(state, theme)
        });
    Some(
        row()
            .key("theme-editor-overlay")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .px(12.0)
            .py(12.0)
            .center()
            .fill(theme.bg.alpha(0.72))
            .child(dialog),
    )
}

fn header(theme: &Theme) -> El {
    row()
        .key("theme-editor-header")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            col().grow(1.0).min_w(0.0).gap(2.0).child(
                text("Custom theme")
                    .key("theme-editor-heading")
                    .role("heading")
                    .label("Custom theme")
                    .font(type_::TITLE)
                    .color(theme.text),
            ),
        )
        .child(small_button(
            "Close theme editor",
            "theme-editor-close",
            theme,
            |state, tx| {
                request_close(state, tx);
            },
        ))
}

fn editor_content(state: &BrowserState, theme: &Theme) -> El {
    let name_input = text_input(&state.theme_editor.name, type_::BODY)
        .key("theme-editor-name")
        .label("Theme name")
        .single_line()
        .w_full()
        .h(36.0)
        .px(9.0)
        .radius(tok::radius::SM)
        .fill(theme.bg)
        .border(1.0, theme.card_border)
        .on_edit(|state: &mut BrowserState| &mut state.theme_editor.name)
        .on_input_change(|state: &mut BrowserState, _tx| state.theme_editor.update_name())
        .on_input_key(|state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
            handle_input_key(state, event, tx)
        });

    let mut presets = row()
        .key("theme-editor-presets")
        .role("group")
        .label("Theme presets")
        .w_full()
        .h(34.0)
        .gap(6.0)
        .scroll_x();
    for (id, label) in [
        ("midnight", "Midnight"),
        ("forest", "Forest"),
        ("sunset", "Sunset"),
        ("lavender", "Lavender"),
        ("rose", "Rose"),
        ("ocean", "Ocean"),
    ] {
        presets = presets.child(small_button(
            label,
            &format!("theme-editor-preset-{id}"),
            theme,
            move |state, _tx| apply_preset(state, id),
        ));
    }

    let mut fields = col()
        .key("theme-editor-color-fields")
        .role("group")
        .label("Theme colors")
        .w_full()
        .gap(5.0);
    for (index, (id, label)) in FIELDS.iter().enumerate() {
        fields = fields.child(color_field(state, theme, index, id, label));
        if state.theme_editor.open_swatches_for == Some(index) {
            fields = fields.child(swatch_row(theme, index, id, label));
        }
    }

    let preview = preview(state, theme);
    let actions = row()
        .key("theme-editor-actions")
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .child(small_button(
            "Save custom theme",
            "theme-editor-save",
            theme,
            save,
        ))
        .child(small_button(
            "Cancel theme editing",
            "theme-editor-cancel",
            theme,
            request_close,
        ));
    let error_status: Option<El> = state.theme_editor.save_error.as_ref().map(|error| {
        text(error.clone())
            .key("theme-editor-save-error")
            .role("alert")
            .label(error.clone())
            .font(type_::LABEL)
            .color(theme.text_secondary)
            .wrap()
    });
    let controls = col()
        .key("theme-editor-controls")
        .w(540.0)
        .min_w(320.0)
        .gap(8.0)
        .child(text("Name").font(type_::LABEL).color(theme.text_secondary))
        .child(name_input)
        .child(
            text("Presets")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(presets)
        .child(fields);
    let body_content = row()
        .key("theme-editor-content")
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(20.0)
        .child(controls)
        .child(preview);

    let scroll = col()
        .key("theme-editor-scroll")
        .role("region")
        .label("Custom theme settings")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(8.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body_content);
    let mut footer = col().key("theme-editor-footer").w_full().gap(6.0);
    if let Some(error_status) = error_status {
        footer = footer.child(error_status);
    }
    footer = footer.child(actions);
    col()
        .key("theme-editor-content-root")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .child(scroll)
        .child(footer)
}

fn apply_preset(state: &mut BrowserState, id: &str) {
    if let Some(preset) = preset(id) {
        state.theme_editor.draft = preset;
        state.theme_editor.sync_inputs();
        state.theme_editor.dirty = true;
        state.theme_editor.save_error = None;
    }
}

fn color_field(state: &BrowserState, theme: &Theme, index: usize, id: &str, label: &str) -> El {
    let color = field_value(&state.theme_editor.draft, index).to_owned();
    let label_owned = label.to_owned();
    let picker_key = format!("theme-editor-color-{id}");
    let picker_label = format!("Choose {label} color, currently {color}");
    let palette_key = format!("theme-editor-hex-{id}");
    let input = text_input(&state.theme_editor.colors[index], type_::BODY)
        .key(palette_key)
        .label(format!("{label} hex color"))
        .single_line()
        .w(124.0)
        .h(32.0)
        .px(8.0)
        .radius(tok::radius::SM)
        .fill(theme.bg)
        .border(1.0, theme.card_border)
        .on_edit(move |state: &mut BrowserState| &mut state.theme_editor.colors[index])
        .on_input_change(move |state: &mut BrowserState, _tx| {
            let value = state.theme_editor.colors[index].text.clone();
            state.theme_editor.set_color(index, &value);
        })
        .on_input_key(
            move |state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                handle_input_key(state, event, tx)
            },
        );
    row()
        .key(format!("theme-editor-field-{id}"))
        .role("group")
        .label(format!("{label_owned} color"))
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(6.0)
        .center_y()
        .child(
            text(label_owned)
                .w(140.0)
                .font(type_::LABEL)
                .color(theme.text),
        )
        .child(
            el().key(picker_key)
                .role("button")
                .label(picker_label)
                .focusable(true)
                .w(30.0)
                .h(30.0)
                .radius(tok::radius::SM)
                .fill(parse_color(&color, theme.indicator))
                .border(1.0, theme.card_border)
                .on_press(move |state: &mut BrowserState| {
                    state.theme_editor.open_swatches_for = Some(index);
                }),
        )
        .child(input)
}

fn swatch_row(theme: &Theme, index: usize, id: &'static str, label: &str) -> El {
    let mut row = row()
        .key(format!("theme-editor-swatches-{id}"))
        .role("group")
        .label(format!("{label} color choices"))
        .w_full()
        .h(32.0)
        .gap(4.0)
        .scroll_x();
    for (swatch_index, value) in SWATCHES.into_iter().enumerate() {
        let color = parse_color(value, theme.indicator);
        let key = format!("theme-editor-swatch-{id}-{swatch_index}");
        let accessible = format!("Set {label} to {value}");
        let swatch_value = value.to_owned();
        row = row.child(
            el().key(key)
                .role("button")
                .label(accessible)
                .focusable(true)
                .w(24.0)
                .h(24.0)
                .radius(tok::radius::SM)
                .fill(color)
                .border(1.0, theme.card_border)
                .on_press(move |state: &mut BrowserState| {
                    state.theme_editor.set_color(index, &swatch_value);
                    state.theme_editor.colors[index] = rune::TextEdit::new(swatch_value.clone());
                }),
        );
    }
    row.child(small_button(
        "Close color choices",
        &format!("theme-editor-swatch-close-{id}"),
        theme,
        |state, _tx| state.theme_editor.open_swatches_for = None,
    ))
}

fn preview(state: &BrowserState, theme: &Theme) -> El {
    let draft = &state.theme_editor.draft;
    let name = if draft.name.trim().is_empty() {
        "My Custom Theme"
    } else {
        draft.name.trim()
    };
    let status = format!("Draft preview · {name} · Not saved");
    let bg = parse_color(&draft.bg_primary, theme.bg);
    let card = parse_color(&draft.bg_secondary, theme.card);
    let accent = parse_color(&draft.accent_color, theme.indicator);
    let text_color = parse_color(&draft.text_primary, theme.text);
    let secondary = parse_color(&draft.text_secondary, theme.text_secondary);
    let glass_border = parse_color(&draft.glass_border, theme.card_border);
    let accent_ink = contrast_ink(accent);
    let status = text(status.clone())
        .key("theme-editor-preview-status")
        .role("status")
        .label(status)
        .font(type_::LABEL)
        .color(theme.text_secondary);
    let selected_badge = row()
        .key("theme-editor-preview-selected-badge")
        .role("group")
        .label("Selected file indicator")
        .w(82.0)
        .h(23.0)
        .px(7.0)
        .gap(5.0)
        .center_y()
        .radius(tok::radius::SM)
        .fill(accent)
        .child(text("Selected").font(type_::LABEL).color(accent_ink));
    let selected_row = row()
        .key("theme-editor-preview-file-row")
        .role("group")
        .label("Selected file row")
        .w_full()
        .h(60.0)
        .gap(9.0)
        .center_y()
        .px(8.0)
        .radius(tok::radius::SM)
        .fill(card)
        .border(1.0, glass_border)
        .child(
            el().key("theme-editor-preview-selection-accent")
                .w(4.0)
                .h(40.0)
                .radius(tok::radius::SM)
                .fill(accent),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text("Quarterly report.pdf")
                        .key("theme-editor-preview-file-name")
                        .font(type_::LABEL)
                        .color(text_color),
                )
                .child(
                    text("PDF document · 2.4 MB")
                        .font(type_::LABEL)
                        .color(secondary),
                ),
        )
        .child(selected_badge);
    let preview_surface = col()
        .key("theme-editor-preview-surface")
        .role("group")
        .label(format!("Primary background {}", draft.bg_primary))
        .w_full()
        .h(172.0)
        .gap(12.0)
        .px(12.0)
        .py(12.0)
        .radius(tok::radius::MD)
        .fill(bg)
        .border(1.0, glass_border)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().w(9.0).h(9.0).radius(tok::radius::SM).fill(accent))
                .child(text("Recent files").font(type_::LABEL).color(text_color))
                .child(
                    text("2 items")
                        .grow(1.0)
                        .font(type_::LABEL)
                        .color(secondary),
                ),
        )
        .child(selected_row)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    el().w(9.0)
                        .h(9.0)
                        .radius(tok::radius::SM)
                        .fill(glass_border),
                )
                .child(text("Notes.txt").font(type_::LABEL).color(text_color))
                .child(
                    text("Text file · 14 KB")
                        .grow(1.0)
                        .font(type_::LABEL)
                        .color(secondary),
                ),
        );
    let palette = row()
        .key("theme-editor-preview-swatches")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(preview_token(
            "theme-editor-preview-background",
            "Background",
            &draft.bg_primary,
            bg,
            theme,
        ))
        .child(preview_token(
            "theme-editor-preview-card",
            "Card",
            &draft.bg_secondary,
            card,
            theme,
        ))
        .child(preview_token(
            "theme-editor-preview-accent",
            "Accent",
            &draft.accent_color,
            accent,
            theme,
        ))
        .child(preview_token(
            "theme-editor-preview-text",
            "Text",
            &draft.text_primary,
            text_color,
            theme,
        ));

    col()
        .key("theme-editor-preview")
        .role("region")
        .label("Live custom theme preview")
        .w(360.0)
        .min_w(280.0)
        .gap(8.0)
        .child(status)
        .child(preview_surface)
        .child(palette)
}

fn preview_token(key: &str, label: &str, hex: &str, color: rune::Color, theme: &Theme) -> El {
    row()
        .key(format!("{key}-sample"))
        .min_w(0.0)
        .grow(1.0)
        .gap(4.0)
        .center_y()
        .child(
            el().key(key.to_owned())
                .role("group")
                .label(format!("{label} {hex}"))
                .w(14.0)
                .h(14.0)
                .fill(color),
        )
        .child(
            text(label.to_owned())
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
}

fn contrast_ink(background: rune::Color) -> rune::Color {
    let luminance = background.luminance();
    let white = 1.05 / (luminance + 0.05);
    let black = (luminance + 0.05) / 0.05;
    if white >= black {
        rune::Color::WHITE
    } else {
        rune::Color::BLACK
    }
}

fn discard_confirmation(theme: &Theme) -> El {
    col()
        .key("theme-editor-discard-confirm")
        .role("alertdialog")
        .label("Discard unsaved theme changes?")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .gap(12.0)
        .center()
        .child(
            text("Discard unsaved changes?")
                .role("heading")
                .label("Discard unsaved changes?")
                .font(type_::TITLE)
                .color(theme.text),
        )
        .child(
            text("Your edited colors and name have not been saved.")
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .wrap(),
        )
        .child(
            row()
                .gap(8.0)
                .flex_wrap()
                .child(small_button(
                    "Keep editing",
                    "theme-editor-keep-editing",
                    theme,
                    keep_editing,
                ))
                .child(small_button(
                    "Discard changes",
                    "theme-editor-discard",
                    theme,
                    discard,
                )),
        )
}

fn small_button(
    label: &'static str,
    key: &str,
    theme: &Theme,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    let accessible_label = label.to_owned();
    let visible_label = label.to_owned();
    el().key(key.to_owned())
        .role("button")
        .label(accessible_label)
        .focusable(true)
        .h(30.0)
        .px(9.0)
        .radius(tok::radius::MD)
        .center()
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(visible_label).font(type_::LABEL).color(theme.text))
}

fn parse_color(value: &str, fallback: rune::Color) -> rune::Color {
    rune::color::hex(value).unwrap_or(fallback)
}
