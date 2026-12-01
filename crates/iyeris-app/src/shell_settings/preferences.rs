//! Settings controls for v4 preferences that already exist in the settings model.
//!
//! These controls read and write `state.settings` and persist it. Consumers of these values
//! (file view and chrome) are wired in a later piece; this module only exposes the choice.

use iyeris_core::settings_v4::{
    FolderIconStyle, GridColumns, Settings, Theme as SettingsTheme, ThumbnailQuality, UiDensity,
};
use rune::tok::{self, Theme, type_};
use rune::{El, Key, Tx, col, el, row, text};

use super::{SettingsConfirm, control};
use crate::shell::BrowserState;

const THEME_CHOICES: &[(SettingsTheme, &str, &str)] = &[
    (SettingsTheme::Dark, "Cobalt", "settings-theme-dark"),
    (SettingsTheme::Default, "Charcoal", "settings-theme-default"),
    (SettingsTheme::Light, "Light", "settings-theme-light"),
    (SettingsTheme::Nord, "Nord", "settings-theme-nord"),
    (
        SettingsTheme::Catppuccin,
        "Catppuccin",
        "settings-theme-catppuccin",
    ),
    (SettingsTheme::Dracula, "Dracula", "settings-theme-dracula"),
    (
        SettingsTheme::Solarized,
        "Solarized",
        "settings-theme-solarized",
    ),
    (
        SettingsTheme::Github,
        "GitHub Dark",
        "settings-theme-github",
    ),
    (SettingsTheme::Custom, "Custom", "settings-theme-custom"),
];

const FOLDER_ICON_CHOICES: &[(FolderIconStyle, &str, &str)] = &[
    (
        FolderIconStyle::Outline,
        "Outline",
        "settings-folder-icon-style-outline",
    ),
    (
        FolderIconStyle::Filled,
        "Filled",
        "settings-folder-icon-style-filled",
    ),
    (
        FolderIconStyle::Colored,
        "Colored",
        "settings-folder-icon-style-colored",
    ),
    (
        FolderIconStyle::Monochrome,
        "Monochrome",
        "settings-folder-icon-style-monochrome",
    ),
];

const GRID_COLUMN_CHOICES: &[(GridColumns, &str, &str)] = &[
    (GridColumns::Auto, "Auto", "settings-grid-columns-auto"),
    (GridColumns::Two, "2 columns", "settings-grid-columns-2"),
    (GridColumns::Three, "3 columns", "settings-grid-columns-3"),
    (GridColumns::Four, "4 columns", "settings-grid-columns-4"),
    (GridColumns::Five, "5 columns", "settings-grid-columns-5"),
    (GridColumns::Six, "6 columns", "settings-grid-columns-6"),
];

const THUMBNAIL_QUALITY_CHOICES: &[(ThumbnailQuality, &str, &str)] = &[
    (
        ThumbnailQuality::Low,
        "Low (faster, smaller)",
        "settings-thumbnail-quality-low",
    ),
    (
        ThumbnailQuality::Medium,
        "Medium",
        "settings-thumbnail-quality-medium",
    ),
    (
        ThumbnailQuality::High,
        "High (slower, larger)",
        "settings-thumbnail-quality-high",
    ),
];

const UI_DENSITY_CHOICES: &[(UiDensity, &str, &str)] = &[
    (UiDensity::Compact, "Compact", "settings-ui-density-compact"),
    (UiDensity::Default, "Default", "settings-ui-density-default"),
    (UiDensity::Larger, "Larger", "settings-ui-density-larger"),
];

/// A −/+ stepper row. `value` is the key of the visible value text.
#[derive(Clone, Copy)]
struct Stepper {
    key: &'static str,
    title: &'static str,
    decrease: (&'static str, &'static str),
    increase: (&'static str, &'static str),
    value: &'static str,
}

const ICON_SIZE_STEPPER: Stepper = Stepper {
    key: "settings-icon-size-controls",
    title: "Icon size",
    decrease: ("settings-icon-size-decrease", "Decrease icon size"),
    increase: ("settings-icon-size-increase", "Increase icon size"),
    value: "settings-icon-size-value",
};

const NAV_TRANSITION_STEPPER: Stepper = Stepper {
    key: "settings-nav-transition-duration-controls",
    title: "Navigation transition speed",
    decrease: (
        "settings-nav-transition-duration-decrease",
        "Decrease navigation transition duration",
    ),
    increase: (
        "settings-nav-transition-duration-increase",
        "Increase navigation transition duration",
    ),
    value: "settings-nav-transition-duration-value",
};

const OPERATION_ANIMATION_STEPPER: Stepper = Stepper {
    key: "settings-operation-animation-duration-controls",
    title: "File operation animation speed",
    decrease: (
        "settings-operation-animation-duration-decrease",
        "Decrease operation animation duration",
    ),
    increase: (
        "settings-operation-animation-duration-increase",
        "Increase operation animation duration",
    ),
    value: "settings-operation-animation-duration-value",
};

const MAX_DIRECTORY_HISTORY_STEPPER: Stepper = Stepper {
    key: "settings-max-directory-history-controls",
    title: "Max directory history items",
    decrease: (
        "settings-max-directory-history-decrease",
        "Decrease maximum directory history",
    ),
    increase: (
        "settings-max-directory-history-increase",
        "Increase maximum directory history",
    ),
    value: "settings-max-directory-history-value",
};

const MAX_THUMBNAIL_SIZE_STEPPER: Stepper = Stepper {
    key: "settings-max-thumbnail-size-controls",
    title: "Max thumbnail size",
    decrease: (
        "settings-max-thumbnail-size-decrease",
        "Decrease max thumbnail size",
    ),
    increase: (
        "settings-max-thumbnail-size-increase",
        "Increase max thumbnail size",
    ),
    value: "settings-max-thumbnail-size-value",
};

const MAX_PREVIEW_SIZE_STEPPER: Stepper = Stepper {
    key: "settings-max-preview-size-controls",
    title: "Max preview file size",
    decrease: (
        "settings-max-preview-size-decrease",
        "Decrease max preview file size",
    ),
    increase: (
        "settings-max-preview-size-increase",
        "Increase max preview file size",
    ),
    value: "settings-max-preview-size-value",
};

pub(super) fn appearance_controls(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let settings = &state.settings;
    let theme_row = choice_row(
        "settings-theme-controls",
        "Color theme",
        THEME_CHOICES,
        (!settings.use_system_theme).then_some(settings.theme),
        |state: &mut BrowserState, value: SettingsTheme| state.set_theme(value),
        theme,
        dark,
    );
    let folder_icons = choice_row(
        "settings-folder-icon-style-controls",
        "Folder icon style",
        FOLDER_ICON_CHOICES,
        Some(settings.folder_icon_style),
        |state: &mut BrowserState, value: FolderIconStyle| {
            state.settings.folder_icon_style = value;
            state.persist_settings();
        },
        theme,
        dark,
    );
    let toggles = row()
        .key("settings-appearance-toggles")
        .role("group")
        .label("Appearance toggles")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Match System Theme",
            "settings-use-system-theme-toggle",
            settings.use_system_theme,
            toggle_system_theme,
            theme,
            dark,
        ))
        .child(control(
            "Liquid Glass Mode",
            "settings-liquid-glass-toggle",
            settings.liquid_glass_mode,
            |state| {
                state.settings.liquid_glass_mode = !state.settings.liquid_glass_mode;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "Icons follow theme",
            "settings-themed-icons-toggle",
            settings.themed_icons,
            |state| {
                state.settings.themed_icons = !state.settings.themed_icons;
                state.persist_settings();
            },
            theme,
            dark,
        ));
    col()
        .key("settings-appearance-preferences")
        .w_full()
        .gap(6.0)
        .child(heading(
            "Color theme",
            "settings-appearance-theme-heading",
            theme,
        ))
        .child(theme_row)
        .child(toggles)
        .child(heading(
            "Folder icon style",
            "settings-appearance-folder-icon-heading",
            theme,
        ))
        .child(folder_icons)
}

pub(super) fn accessibility_controls(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let settings = &state.settings;
    let density = choice_row(
        "settings-ui-density-controls",
        "UI density",
        UI_DENSITY_CHOICES,
        Some(settings.ui_density),
        |state: &mut BrowserState, value: UiDensity| {
            state.settings.ui_density = value;
            state.persist_settings();
        },
        theme,
        dark,
    );
    let font_size = row()
        .key("settings-font-size-controls")
        .role("group")
        .label("Font size")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Use System Font Size",
            "settings-use-system-font-size-toggle",
            settings.use_system_font_size,
            |state| {
                state.settings.use_system_font_size = !state.settings.use_system_font_size;
                state.persist_settings();
            },
            theme,
            dark,
        ));
    col()
        .key("settings-accessibility-preferences")
        .w_full()
        .gap(6.0)
        .child(heading("UI density", "settings-ui-density-heading", theme))
        .child(density)
        .child(font_size)
}

/// File display, thumbnail, and motion preferences that sit under the View category.
pub(super) fn view_controls(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let settings = &state.settings;
    let file_display = col()
        .key("settings-file-display-controls")
        .w_full()
        .gap(6.0)
        .child(heading(
            "File display",
            "settings-file-display-heading",
            theme,
        ))
        .child(choice_row(
            "settings-grid-columns-controls",
            "Grid columns",
            GRID_COLUMN_CHOICES,
            Some(settings.grid_columns),
            |state: &mut BrowserState, value: GridColumns| {
                state.settings.grid_columns = value;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(stepper_row(
            ICON_SIZE_STEPPER,
            format!("{} px", settings.icon_size),
            settings.icon_size > 32,
            settings.icon_size < 128,
            |state: &mut BrowserState, _tx: &mut Tx| nudge_icon_size(state, -1),
            |state: &mut BrowserState, _tx: &mut Tx| nudge_icon_size(state, 1),
            theme,
        ))
        .child(
            row()
                .key("settings-file-info-controls")
                .role("group")
                .label("File info")
                .w_full()
                .gap(6.0)
                .scroll_x()
                .child(control(
                    "Compact File Info",
                    "settings-compact-file-info-toggle",
                    settings.compact_file_info,
                    |state| {
                        state.settings.compact_file_info = !state.settings.compact_file_info;
                        state.persist_settings();
                    },
                    theme,
                    dark,
                ))
                .child(control(
                    "Legacy Tree Spacing",
                    "settings-use-legacy-tree-spacing-toggle",
                    settings.use_legacy_tree_spacing,
                    |state| {
                        state.settings.use_legacy_tree_spacing =
                            !state.settings.use_legacy_tree_spacing;
                        state.persist_settings();
                    },
                    theme,
                    dark,
                )),
        );
    let thumbnails = col()
        .key("settings-thumbnail-controls")
        .w_full()
        .gap(6.0)
        .child(heading("Thumbnails", "settings-thumbnail-heading", theme))
        .child(choice_row(
            "settings-thumbnail-quality-controls",
            "Thumbnail quality",
            THUMBNAIL_QUALITY_CHOICES,
            Some(settings.thumbnail_quality),
            |state: &mut BrowserState, value: ThumbnailQuality| {
                state.settings.thumbnail_quality = value;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(stepper_row(
            MAX_THUMBNAIL_SIZE_STEPPER,
            megabytes_label(settings.max_thumbnail_size_mb),
            settings.max_thumbnail_size_mb > MIN_MAX_SIZE_MB,
            settings.max_thumbnail_size_mb < MAX_THUMBNAIL_SIZE_LIMIT_MB,
            |state: &mut BrowserState, _tx: &mut Tx| nudge_max_thumbnail_size(state, -1),
            |state: &mut BrowserState, _tx: &mut Tx| nudge_max_thumbnail_size(state, 1),
            theme,
        ))
        .child(stepper_row(
            MAX_PREVIEW_SIZE_STEPPER,
            megabytes_label(settings.max_preview_size_mb),
            settings.max_preview_size_mb > MIN_MAX_SIZE_MB,
            settings.max_preview_size_mb < MAX_PREVIEW_SIZE_LIMIT_MB,
            |state: &mut BrowserState, _tx: &mut Tx| nudge_max_preview_size(state, -1),
            |state: &mut BrowserState, _tx: &mut Tx| nudge_max_preview_size(state, 1),
            theme,
        ));
    let motion = col()
        .key("settings-motion-controls")
        .w_full()
        .gap(6.0)
        .child(heading(
            "Motion and history",
            "settings-motion-heading",
            theme,
        ))
        .child(stepper_row(
            NAV_TRANSITION_STEPPER,
            format!("{} ms", settings.nav_transition_duration),
            settings.nav_transition_duration > 0,
            settings.nav_transition_duration < 400,
            |state: &mut BrowserState, _tx: &mut Tx| nudge_nav_transition(state, -1),
            |state: &mut BrowserState, _tx: &mut Tx| nudge_nav_transition(state, 1),
            theme,
        ))
        .child(stepper_row(
            OPERATION_ANIMATION_STEPPER,
            format!("{} ms", settings.operation_animation_duration),
            settings.operation_animation_duration > 0,
            settings.operation_animation_duration < 200,
            |state: &mut BrowserState, _tx: &mut Tx| nudge_operation_animation(state, -1),
            |state: &mut BrowserState, _tx: &mut Tx| nudge_operation_animation(state, 1),
            theme,
        ))
        .child(
            row()
                .key("settings-operation-panel-controls")
                .role("group")
                .label("Operation queue")
                .w_full()
                .gap(6.0)
                .scroll_x()
                .child(control(
                    "Collapse Operation Queue",
                    "settings-operation-panel-collapsed-toggle",
                    settings.operation_panel_collapsed,
                    |state| {
                        state.settings.operation_panel_collapsed =
                            !state.settings.operation_panel_collapsed;
                        state.persist_settings();
                    },
                    theme,
                    dark,
                )),
        )
        .child(stepper_row(
            MAX_DIRECTORY_HISTORY_STEPPER,
            items_label(settings.max_directory_history_items),
            settings.max_directory_history_items > 1,
            settings.max_directory_history_items < 20,
            |state: &mut BrowserState, _tx: &mut Tx| nudge_directory_history(state, -1),
            |state: &mut BrowserState, _tx: &mut Tx| nudge_directory_history(state, 1),
            theme,
        ));
    col()
        .key("settings-view-preferences")
        .w_full()
        .gap(10.0)
        .child(file_display)
        .child(thumbnails)
        .child(motion)
}

pub(super) fn startup_controls(state: &BrowserState, theme: &Theme) -> El {
    // IYERIS reopens the folder that was open when it last saved settings; `persist_settings`
    // records it. There is no separate user-chosen startup folder.
    let startup = state.settings.startup_path.trim();
    let summary = format!(
        "Startup folder: reopens the last folder ({})",
        if startup.is_empty() { "Home" } else { startup }
    );
    col()
        .key("settings-startup-path-controls")
        .role("group")
        .label("Startup folder")
        .w_full()
        .gap(6.0)
        .child(
            text(summary.clone())
                .key("settings-startup-path-value")
                .role("status")
                .label(summary)
                .focusable(true)
                .font(type_::LABEL)
                .color(theme.text)
                .w_full()
                .wrap(),
        )
}

pub(super) fn clear_bookmarks_controls(state: &BrowserState, theme: &Theme) -> El {
    let count = state.settings.bookmarks.len();
    let pending = state.settings_ui.pending_confirm == Some(SettingsConfirm::ClearBookmarks);
    let mut section = col()
        .key("settings-clear-bookmarks-controls")
        .role("group")
        .label("Bookmarks")
        .w_full()
        .gap(6.0)
        .child(button(
            "settings-clear-bookmarks",
            "Clear Bookmarks",
            "Clear Bookmarks",
            count > 0,
            |state: &mut BrowserState, tx: &mut Tx| {
                state.settings_ui.pending_confirm = Some(SettingsConfirm::ClearBookmarks);
                tx.focus_when_shown("settings-clear-bookmarks-cancel", true);
            },
            theme,
        ));
    if pending {
        let plural = if count == 1 { "" } else { "s" };
        section = section.child(confirm_row(
            "settings-clear-bookmarks-confirm-row",
            format!("Remove {count} bookmark{plural}?"),
            (
                "settings-clear-bookmarks-confirm",
                "Confirm clear bookmarks",
            ),
            confirm_clear_bookmarks,
            "settings-clear-bookmarks-cancel",
            theme,
        ));
    }
    section
}

pub(super) fn reset_controls(state: &BrowserState, theme: &Theme) -> El {
    let pending = state.settings_ui.pending_confirm == Some(SettingsConfirm::ResetSettings);
    let help = "Restores every preference to its default. Bookmarks, search history, saved searches, and recent files are kept.";
    let mut section = col()
        .key("settings-reset-controls")
        .role("group")
        .label("Reset settings")
        .w_full()
        .gap(6.0)
        .child(button(
            "settings-reset-settings",
            "Reset Settings",
            "Reset Settings",
            true,
            |state: &mut BrowserState, tx: &mut Tx| {
                state.settings_ui.pending_confirm = Some(SettingsConfirm::ResetSettings);
                tx.focus_when_shown("settings-reset-settings-cancel", true);
            },
            theme,
        ))
        .child(
            text(help)
                .key("settings-reset-help")
                .role("label")
                .label(help)
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    if pending {
        section = section.child(confirm_row(
            "settings-reset-settings-confirm-row",
            "Reset all preferences to defaults?".to_owned(),
            ("settings-reset-settings-confirm", "Confirm reset settings"),
            confirm_reset_settings,
            "settings-reset-settings-cancel",
            theme,
        ));
    }
    section
}

/// Quick toggles in the Settings header. They mirror existing controls and reuse the same state.
/// They sit beside the title so they add no height to the scrolling body.
pub(super) fn quick_toggles(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    row()
        .key("settings-quick-toggles")
        .role("group")
        .label("Quick toggles")
        .grow(1.0)
        .min_w(0.0)
        .gap(6.0)
        .center_y()
        .scroll_x()
        .child(control(
            "Match System Theme",
            "settings-quick-system-theme-toggle",
            state.settings.use_system_theme,
            toggle_system_theme,
            theme,
            dark,
        ))
        .child(control(
            "Show Hidden Files",
            "settings-quick-hidden-toggle",
            state.settings.show_hidden_files,
            |state| state.set_hidden(!state.settings.show_hidden_files),
            theme,
            dark,
        ))
        .child(control(
            "Enable Indexer",
            "settings-quick-indexer-toggle",
            state.indexer.status.enabled,
            |state| {
                let enabled = state.indexer.status.enabled;
                state.toggle_indexer(!enabled);
            },
            theme,
            dark,
        ))
}

fn toggle_system_theme(state: &mut BrowserState) {
    if state.settings.use_system_theme {
        let theme = state.settings.theme;
        state.set_theme(theme);
    } else {
        state.use_system_theme();
    }
}

pub(super) fn choice_row<T: Copy + PartialEq + 'static>(
    key: &'static str,
    group: &'static str,
    choices: &[(T, &'static str, &'static str)],
    selected: Option<T>,
    apply: fn(&mut BrowserState, T),
    theme: &Theme,
    dark: bool,
) -> El {
    let mut choice_row = row()
        .key(key)
        .role("group")
        .label(group)
        .w_full()
        .gap(6.0)
        .scroll_x();
    for &(value, label, control_key) in choices {
        choice_row = choice_row.child(control(
            label,
            control_key,
            selected == Some(value),
            move |state: &mut BrowserState| apply(state, value),
            theme,
            dark,
        ));
    }
    choice_row
}

fn stepper_row(
    spec: Stepper,
    value: String,
    can_decrease: bool,
    can_increase: bool,
    decrease: fn(&mut BrowserState, &mut Tx),
    increase: fn(&mut BrowserState, &mut Tx),
    theme: &Theme,
) -> El {
    row()
        .key(spec.key)
        .role("group")
        .label(spec.title)
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            text(spec.title)
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(button(
            spec.decrease.0,
            spec.decrease.1,
            "−",
            can_decrease,
            decrease,
            theme,
        ))
        .child(
            text(value.clone())
                .key(spec.value)
                .role("status")
                .label(value)
                .font(type_::LABEL)
                .color(theme.text)
                .center(),
        )
        .child(button(
            spec.increase.0,
            spec.increase.1,
            "+",
            can_increase,
            increase,
            theme,
        ))
}

pub(super) fn button(
    key: &'static str,
    label: &'static str,
    visible: &'static str,
    enabled: bool,
    action: fn(&mut BrowserState, &mut Tx),
    theme: &Theme,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(!enabled)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if enabled {
            theme.control_off
        } else {
            theme.text_secondary.alpha(0.12)
        })
        .border(1.0, theme.card_border)
        .on_key(move |state: &mut BrowserState, event, tx| {
            if event.key == Key::Enter && enabled {
                action(state, tx);
                true
            } else {
                false
            }
        })
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(visible).font(type_::LABEL).color(if enabled {
            theme.text
        } else {
            theme.text_secondary
        }))
}

pub(super) fn confirm_row(
    key: &'static str,
    message: String,
    confirm: (&'static str, &'static str),
    confirm_action: fn(&mut BrowserState, &mut Tx),
    cancel_key: &'static str,
    theme: &Theme,
) -> El {
    row()
        .key(key)
        .role("group")
        .label(message.clone())
        .w_full()
        .gap(6.0)
        .center_y()
        .child(text(message).font(type_::LABEL).color(theme.text))
        .child(button(
            confirm.0,
            confirm.1,
            "Confirm",
            true,
            confirm_action,
            theme,
        ))
        .child(button(
            cancel_key,
            "Cancel",
            "Cancel",
            true,
            cancel_settings_confirm,
            theme,
        ))
}

pub(super) fn heading(label: &'static str, key: &'static str, theme: &Theme) -> El {
    text(label)
        .key(key)
        .role("heading")
        .label(label)
        .font(type_::LABEL)
        .color(theme.text_secondary)
}

fn items_label(count: i64) -> String {
    if count == 1 {
        "1 item".to_owned()
    } else {
        format!("{count} items")
    }
}

fn nudge_i64(value: i64, steps: i64, step: i64, min: i64, max: i64) -> i64 {
    (value + steps * step).clamp(min, max)
}

/// v3 `max-thumbnail-size-input` and `max-preview-size-input` use whole-MB steps with a minimum of 1.
const MIN_MAX_SIZE_MB: f64 = 1.0;
const MAX_THUMBNAIL_SIZE_LIMIT_MB: f64 = 100.0;
const MAX_PREVIEW_SIZE_LIMIT_MB: f64 = 50.0;

fn megabytes_label(megabytes: f64) -> String {
    format!("{megabytes} MB")
}

fn nudge_megabytes(value: f64, steps: i64, max: f64) -> f64 {
    (value + steps as f64).clamp(MIN_MAX_SIZE_MB, max)
}

fn nudge_max_thumbnail_size(state: &mut BrowserState, steps: i64) {
    state.settings.max_thumbnail_size_mb = nudge_megabytes(
        state.settings.max_thumbnail_size_mb,
        steps,
        MAX_THUMBNAIL_SIZE_LIMIT_MB,
    );
    state.persist_settings();
}

fn nudge_max_preview_size(state: &mut BrowserState, steps: i64) {
    state.settings.max_preview_size_mb = nudge_megabytes(
        state.settings.max_preview_size_mb,
        steps,
        MAX_PREVIEW_SIZE_LIMIT_MB,
    );
    state.persist_settings();
}

fn nudge_icon_size(state: &mut BrowserState, steps: i64) {
    state.settings.icon_size = nudge_i64(state.settings.icon_size, steps, 8, 32, 128);
    state.persist_settings();
}

fn nudge_nav_transition(state: &mut BrowserState, steps: i64) {
    state.settings.nav_transition_duration =
        nudge_i64(state.settings.nav_transition_duration, steps, 50, 0, 400);
    state.persist_settings();
}

fn nudge_operation_animation(state: &mut BrowserState, steps: i64) {
    state.settings.operation_animation_duration = nudge_i64(
        state.settings.operation_animation_duration,
        steps,
        20,
        0,
        200,
    );
    state.persist_settings();
}

fn nudge_directory_history(state: &mut BrowserState, steps: i64) {
    state.settings.max_directory_history_items =
        nudge_i64(state.settings.max_directory_history_items, steps, 1, 1, 20);
    state.persist_settings();
}

fn confirm_clear_bookmarks(state: &mut BrowserState, _tx: &mut Tx) {
    state.settings_ui.pending_confirm = None;
    state.settings.bookmarks.clear();
    state.persist_settings();
}

fn confirm_reset_settings(state: &mut BrowserState, _tx: &mut Tx) {
    state.settings_ui.pending_confirm = None;
    reset_preferences(state);
}

fn cancel_settings_confirm(state: &mut BrowserState, tx: &mut Tx) {
    let restore = match state.settings_ui.pending_confirm.take() {
        Some(SettingsConfirm::ClearBookmarks) => "settings-clear-bookmarks",
        Some(SettingsConfirm::ResetSettings) => "settings-reset-settings",
        Some(SettingsConfirm::RestartAsAdmin) => "settings-restart-admin",
        None => return,
    };
    tx.focus(restore, true);
}

/// Restores preference fields to their defaults. Bookmarks, search history, saved searches,
/// recent files, directory history, folder icons, tabs, and launch/tour state are kept.
fn reset_preferences(state: &mut BrowserState) {
    let defaults = Settings::default();
    let kept = state.settings.clone();
    state.set_hidden(defaults.show_hidden_files);
    state.set_sort_by(defaults.sort_by);
    state.set_sort_order(defaults.sort_order);
    state.set_view_mode(defaults.view_mode);
    state.settings = Settings {
        revision: kept.revision,
        timestamp: kept.timestamp,
        bookmarks: kept.bookmarks,
        search_history: kept.search_history,
        saved_searches: kept.saved_searches,
        directory_history: kept.directory_history,
        additional_index_locations: kept.additional_index_locations,
        recent_transfer_destinations: kept.recent_transfer_destinations,
        recent_files: kept.recent_files,
        folder_icons: kept.folder_icons,
        tab_state: kept.tab_state,
        custom_theme: kept.custom_theme,
        enable_indexer: kept.enable_indexer,
        launch_count: kept.launch_count,
        support_popup_dismissed: kept.support_popup_dismissed,
        tour_prompt_dismissed: kept.tour_prompt_dismissed,
        tour_completed: kept.tour_completed,
        skip_full_disk_access_prompt: kept.skip_full_disk_access_prompt,
        ..defaults
    };
    state.persist_settings();
}
