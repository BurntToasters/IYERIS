//! Rune elements for the real file-browser shell.
//!
//! # Interaction failure modes
//! - Delete: resolve the active-pane selection first; require confirmation, focus Cancel, clear on
//!   Escape/outside dismissal, report each batch result, retry failures only, and preserve narrow
//!   access with overflow, horizontal context scrolling, and capped dialogs.
//! - Duplicate finder: derive counts/actions live; bind toggles by index and keep the first path;
//!   export checked groups and surface clipboard errors; require consent before trash; wrap actions,
//!   truncate paths, retain accessible names, and submit only on Confirm.
//! - File-list columns: isolate resize grips from sorting; share widths and accessible truncation
//!   between headers/cells; keep every column and header/rows in one horizontal viewport at narrow
//!   widths or large text; preserve item keys, selection, and scroll position during resize.
//! - Inspector copy: resolve the active pane's selection against its live items; enable copy only
//!   for exactly one valid selection; bind Path/Name/URI to that path and the system-copy API so
//!   stale values cannot be copied and the file-operation clipboard is not changed.
//! - Properties copy/actions: copy the loaded properties path, not a later selection; keep controls
//!   accessible and vertically scrollable at 800x500 so existing checksum actions remain reachable.
//! - Git query failures leak across paths, hide the real error behind color, or overwrite the
//!   independent file-operation status; expose only the current-scope error in a compact status row.
//! - Media decode/read failures bypass the media error surface; keep malformed and oversized
//!   Preview/Quick Look inputs under their native status and alert keys.
//! - Drag/drop: preserve selected-source identity and include an unselected dragged row; validate
//!   captured tab/pane/path identity; reject file rows so drops do not fall through to backgrounds;
//!   clear stale hover/spring-load state; keep default Move and modifier-selected Copy semantics.

mod archive_preview;
pub(crate) mod file_drop;
mod filter_panel;
pub(crate) mod hover_card;
mod media_player;
mod operation_queue;
mod pdf_viewer;
mod quicklook;
mod saved_searches;

use std::borrow::Cow;
use std::path::Path;

use iyeris_core::settings_v4::Theme as AppearanceTheme;
use iyeris_core::settings_v4::{
    ActivePane, GridColumns, PreviewPanelPosition, SortBy, SortOrder, ViewMode,
};
use rune::tok::{self, Theme, type_};
use rune::{
    Align, Cx, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Side, Tx, col, el, row, text, text_input,
};

use crate::shell::{
    self, BrowserState, BrowserTab, ClipboardMode, ListColumn, StatusBarItem, TabContextAction,
};
use crate::shell_chrome::{Glass, GlassExt};
use crate::shell_columns;
use crate::shell_command_palette;
use crate::shell_desktop;
use crate::shell_duplicates::DuplicateRow;
use crate::shell_folder_icon_picker;
use crate::shell_open_with::OpenWithView;
use crate::shell_permissions_view;
use crate::shell_preview::{self, PreviewKind};
use crate::shell_properties;
use crate::shell_settings;
use crate::shell_shortcuts;
use crate::shell_theme_editor;
use crate::shell_tour;
use crate::shell_transfer::destination::{
    TransferMode, destination_is_invalid_for_sources, normalize_recent_destinations,
};
use crate::shell_view_utility;
use crate::{shell_chrome, shell_home};

/// v3's `.file-grid { padding: var(--spacing-md) }` on every side.
const GRID_PADDING: f32 = 6.0;
/// v3's `@media (max-width: 768px)` breakpoint, which widens the minimum by 8 px.
const GRID_NARROW_SHELL_WIDTH: f32 = 768.0;
const GRID_NARROW_MINIMUM_GROWTH: f32 = 8.0;
const GRID_DEFAULT_ICON_SIZE: f32 = 64.0;
const GRID_DEFAULT_GLYPH_SIZE: f32 = 40.0;
const LEGACY_TREE_CHILD_MARGIN: f32 = 10.0;
const LEGACY_TREE_CHILD_PADDING: f32 = 6.0;
const LEGACY_TREE_RULE_WIDTH: f32 = 1.0;
const LIST_VIEWPORT: &str = "file-list-viewport";
const GRID_VIEWPORT: &str = "file-grid-viewport";
const NAV_COMPACT_MAX_WIDTH: f32 = 860.0;
const SETTINGS_MIN_BROWSER_BODY_HEIGHT: f32 = 72.0;
const SETTINGS_PANEL_MIN_HEIGHT: f32 = 64.0;
const UTILITY_DASHBOARD_HEADER_HEIGHT: f32 = 38.0;
const UTILITY_DASHBOARD_MAX_HEIGHT: f32 = 254.0;
const UTILITY_DASHBOARD_SETTINGS_RESERVE_HEIGHT: f32 = 160.0;

static FILE_MARK: rune::Icon = rune::Icon {
    name: "iyeris-file-mark",
    view: 24.0,
    body: r#"<path d="M6 3.5h7.5L18 8v12.5H6V3.5Z" fill="currentColor" fill-opacity=".08" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M13.5 3.5V8H18M9 12h6M9 15.5h6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static FOLDER_MARK: rune::Icon = rune::Icon {
    name: "iyeris-folder-mark",
    view: 24.0,
    body: r#"<path d="M3 6h6.2l2 2H21v11H3V6Z" fill="currentColor" fill-opacity=".13" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M3.5 9H20.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
};
static DRIVE_MARK: rune::Icon = rune::Icon {
    name: "iyeris-sidebar-drive-mark",
    view: 24.0,
    body: r#"<rect x="3.5" y="5" width="17" height="14" rx="2" fill="currentColor" fill-opacity=".08" stroke="currentColor" stroke-width="1.6"/><path d="M7 16h.01M11 16h.01M15 16h.01M4 10h16" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"#,
};

#[derive(Clone, Copy)]
struct AppearancePalette<'a> {
    name: &'a str,
    background: &'a str,
    card: &'a str,
    text: &'a str,
    text_secondary: &'a str,
    accent: &'a str,
    text_on_accent: &'a str,
    border: &'a str,
    separator: &'a str,
    dark: bool,
}

fn palette(state: &BrowserState, system_dark: bool) -> AppearancePalette<'_> {
    let selected = if state.settings.use_system_theme {
        if system_dark {
            AppearanceTheme::Default
        } else {
            AppearanceTheme::Light
        }
    } else {
        state.settings.theme
    };
    match selected {
        AppearanceTheme::Default => AppearancePalette {
            name: "default",
            background: "#181818",
            card: "#252525",
            text: "#f5f5f5",
            text_secondary: "#9e9e9e",
            accent: "#0a84ff",
            text_on_accent: "#101318",
            border: "#3a3a3a",
            separator: "#444444",
            dark: true,
        },
        AppearanceTheme::Dark => AppearancePalette {
            name: "dark",
            background: "#131b26",
            card: "#1b2432",
            text: "#f0f5fc",
            text_secondary: "#c9d7e9",
            accent: "#0a84ff",
            text_on_accent: "#101318",
            border: "#303b4a",
            separator: "#46515f",
            dark: true,
        },
        AppearanceTheme::Light => AppearancePalette {
            name: "light",
            background: "#f7f7f5",
            card: "#ffffff",
            text: "#202124",
            text_secondary: "#4f545b",
            accent: "#0066b8",
            text_on_accent: "#ffffff",
            border: "#d4d5d1",
            separator: "#bfc1bd",
            dark: false,
        },
        AppearanceTheme::Nord => AppearancePalette {
            name: "nord",
            background: "#2e3440",
            card: "#3b4252",
            text: "#eceff4",
            text_secondary: "#d8dee9",
            accent: "#88c0d0",
            text_on_accent: "#1d2733",
            border: "#434c5e",
            separator: "#4c566a",
            dark: true,
        },
        AppearanceTheme::Catppuccin => AppearancePalette {
            name: "catppuccin",
            background: "#1e1e2e",
            card: "#313244",
            text: "#cdd6f4",
            text_secondary: "#bac2de",
            accent: "#cba6f7",
            text_on_accent: "#1e1e2e",
            border: "#45475a",
            separator: "#585b70",
            dark: true,
        },
        AppearanceTheme::Dracula => AppearancePalette {
            name: "dracula",
            background: "#282a36",
            card: "#44475a",
            text: "#f8f8f2",
            text_secondary: "#d1d2e0",
            accent: "#bd93f9",
            text_on_accent: "#282a36",
            border: "#50536a",
            separator: "#6272a4",
            dark: true,
        },
        AppearanceTheme::Solarized => AppearancePalette {
            name: "solarized",
            background: "#002b36",
            card: "#073642",
            text: "#93a1a1",
            text_secondary: "#839496",
            accent: "#268bd2",
            text_on_accent: "#001f27",
            border: "#164954",
            separator: "#586e75",
            dark: true,
        },
        AppearanceTheme::Github => AppearancePalette {
            name: "github",
            background: "#0d1117",
            card: "#161b22",
            text: "#c9d1d9",
            text_secondary: "#8b949e",
            accent: "#58a6ff",
            text_on_accent: "#0d1117",
            border: "#30363d",
            separator: "#484f58",
            dark: true,
        },
        AppearanceTheme::Custom => state.settings.custom_theme.as_ref().map_or(
            AppearancePalette {
                name: "custom",
                background: "#181818",
                card: "#252525",
                text: "#f5f5f5",
                text_secondary: "#9e9e9e",
                accent: "#0a84ff",
                text_on_accent: "#101318",
                border: "#3a3a3a",
                separator: "#444444",
                dark: true,
            },
            |custom| AppearancePalette {
                name: if custom.name.trim().is_empty() {
                    "custom"
                } else {
                    custom.name.as_str()
                },
                background: &custom.bg_primary,
                card: &custom.bg_secondary,
                text: &custom.text_primary,
                text_secondary: &custom.text_secondary,
                accent: &custom.accent_color,
                text_on_accent: contrasting_text(&custom.accent_color),
                border: &custom.glass_border,
                separator: &custom.glass_border,
                dark: color_luminance(&custom.bg_primary).is_none_or(|value| value < 0.5),
            },
        ),
    }
}

fn hex_channel(bytes: &[u8]) -> Option<u8> {
    fn digit(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    Some(digit(*bytes.first()?)? * 16 + digit(*bytes.get(1)?)?)
}

fn color_luminance(value: &str) -> Option<f32> {
    let mut bytes = value.as_bytes();
    if bytes.first() == Some(&b'#') {
        bytes = bytes.get(1..)?;
    }
    if bytes.len() != 6 {
        return None;
    }
    let channel = |index| Some(f32::from(hex_channel(bytes.get(index..index + 2)?)?) / 255.0);
    let linear = |component: f32| {
        if component <= 0.04045 {
            component / 12.92
        } else {
            ((component + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * linear(channel(0)?) + 0.7152 * linear(channel(2)?) + 0.0722 * linear(channel(4)?))
}

fn contrasting_text(accent: &str) -> &'static str {
    let Some(luminance) = color_luminance(accent) else {
        return "#FFFFFF";
    };
    let white_contrast = 1.05 / (luminance + 0.05);
    let black_contrast = (luminance + 0.05) / 0.05;
    if white_contrast >= black_contrast {
        "#FFFFFF"
    } else {
        "#000000"
    }
}

fn parse_color(value: &str, fallback: rune::Color) -> rune::Color {
    rune::color::hex(value).unwrap_or(fallback)
}

fn app_theme(state: &BrowserState, system_dark: bool) -> Theme {
    let palette = palette(state, system_dark);
    let mut theme = tok::theme(palette.dark);
    theme.bg = parse_color(palette.background, theme.bg);
    theme.card = parse_color(palette.card, theme.card);
    theme.card_border = parse_color(palette.border, theme.card_border);
    theme.text = parse_color(palette.text, theme.text);
    theme.text_secondary = parse_color(palette.text_secondary, theme.text_secondary);
    theme.separator = parse_color(palette.separator, theme.separator);
    theme.indicator = parse_color(palette.accent, theme.indicator);
    theme.knob = parse_color(palette.text_on_accent, theme.knob);
    if !state.settings.use_system_theme
        && state.settings.theme == AppearanceTheme::Custom
        && let Some(custom) = state.settings.custom_theme.as_ref()
    {
        theme.control_off = parse_color(&custom.glass_bg, theme.control_off).alpha(0.08);
        theme.control_track = parse_color(&custom.glass_border, theme.control_track).alpha(0.18);
        theme.card_border = parse_color(&custom.glass_border, theme.card_border).alpha(0.28);
        theme.separator = parse_color(&custom.glass_border, theme.separator).alpha(0.34);
    }
    if state.settings.high_contrast {
        let colors = if palette.dark {
            (
                "#000000", "#000000", "#ffffff", "#ffffff", "#ffff00", "#000000",
            )
        } else {
            (
                "#ffffff", "#ffffff", "#000000", "#000000", "#0000cc", "#ffffff",
            )
        };
        theme.bg = parse_color(colors.0, theme.bg);
        theme.card = parse_color(colors.1, theme.card);
        theme.text = parse_color(colors.2, theme.text);
        theme.text_secondary = parse_color(colors.3, theme.text_secondary);
        theme.indicator = parse_color(colors.4, theme.indicator);
        theme.knob = parse_color(colors.5, theme.knob);
        theme.card_border = parse_color(
            if palette.dark { "#ffffff" } else { "#000000" },
            theme.card_border,
        );
        theme.separator = theme.card_border;
        theme.control_off = theme.card;
        theme.control_track = theme.card_border;
    }
    if state.settings.reduce_transparency {
        // Surfaces and hairlines become solid, as v3's `body.reduce-transparency` does. Elevation
        // shadows keep their alpha: an opaque shadow would paint a solid box around each card.
        let card = theme.card;
        theme.control_off = opaque_over(theme.control_off, card);
        theme.control_track = opaque_over(theme.control_track, card);
        theme.card_border = opaque_over(theme.card_border, card);
        theme.separator = opaque_over(theme.separator, card);
        theme.hover = opaque_over(theme.hover, card);
        theme.press = opaque_over(theme.press, card);
    }
    theme
}

/// Flatten a translucent `color` onto an opaque `base`, so the result reads the same over that
/// surface without letting what lies beneath show through.
fn opaque_over(color: rune::Color, base: rune::Color) -> rune::Color {
    rune::Color {
        a: 1.0,
        ..base.mix(color, color.a)
    }
}

/// A translucent wash of `color`, or its opaque equivalent over `base` when reduce transparency
/// is on.
fn wash(color: rune::Color, alpha: f32, base: rune::Color, reduce: bool) -> rune::Color {
    let washed = color.alpha(alpha);
    if reduce {
        opaque_over(washed, base)
    } else {
        washed
    }
}

fn entry_mark(
    state: &BrowserState,
    item: &iyeris_core::directory::FileItem,
    selected: bool,
    size: f32,
    entry_key: &str,
    theme: &Theme,
) -> El {
    let is_directory = item.is_directory;
    let mark = if item.is_directory {
        shell_folder_icon_picker::folder_icon(
            &state.settings,
            &item.path,
            !item.is_broken_symlink && !item.is_app_bundle,
        )
    } else {
        &FILE_MARK
    };
    let mut icon = rune::icon(mark, size)
        .color(if selected {
            theme.knob
        } else if state.settings.themed_icons
            && !state.settings.high_contrast
            && !state.settings.use_system_theme
            && state.settings.theme == AppearanceTheme::Custom
        {
            state
                .settings
                .custom_theme
                .as_ref()
                .map(|custom| parse_color(&custom.icon_hue, theme.text_secondary))
                .unwrap_or(theme.text_secondary)
        } else {
            if is_directory {
                shell_folder_icon_picker::folder_tint(&state.settings, theme, theme.text_secondary)
            } else {
                theme.text_secondary
            }
        })
        .a11y_hidden();
    if is_directory {
        icon = icon.key(format!("folder-icon-entry-glyph-{entry_key}"));
    }
    icon
}

pub(crate) fn selection_checkbox(
    state: &BrowserState,
    checked: bool,
    key: String,
    name: String,
    path: String,
    pane: ActivePane,
    theme: &Theme,
) -> El {
    if !state.settings.show_file_checkboxes {
        return el().size(0.0, 0.0).a11y_hidden();
    }
    let press_path = path.clone();
    let keyboard_path = path;
    let checkbox = el()
        .key(key)
        .role("checkbox")
        .label(format!("Select {name}"))
        .focusable(true)
        .checked(checked)
        .size(18.0, 18.0)
        .center()
        .radius(tok::radius::SM)
        .fill(if checked { theme.indicator } else { theme.card })
        .border(
            1.0,
            if checked {
                theme.indicator
            } else {
                theme.card_border
            },
        )
        .on_press(move |state: &mut BrowserState| {
            state.toggle_item_checkbox(press_path.clone(), pane);
        })
        .on_key(
            move |state: &mut BrowserState, event: &KeyEvent, _tx: &mut Tx| {
                if event.key == Key::Enter || event.key == Key::Text(" ".into()) {
                    state.toggle_item_checkbox(keyboard_path.clone(), pane);
                    true
                } else {
                    false
                }
            },
        );
    if checked {
        checkbox.child(text("✓").font(type_::LABEL).color(theme.text).a11y_hidden())
    } else {
        checkbox.child(el().size(6.0, 6.0).a11y_hidden())
    }
}

fn theme_status(state: &BrowserState, system_dark: bool) -> String {
    let palette = palette(state, system_dark);
    if state.settings.use_system_theme {
        format!(
            "system · {} · {}",
            if system_dark { "dark" } else { "light" },
            palette.background
        )
    } else {
        format!("{} · {}", palette.name, palette.background)
    }
}

pub fn view(state: &BrowserState, cx: &mut Cx<BrowserState>) -> El {
    cx.zoom(state.zoom.factor());
    let dark = cx.system_dark();
    let theme = app_theme(state, dark);
    let chrome = cx.chrome_insets();
    let shell_size = cx.layout_size("browser-shell").unwrap_or([1120.0, 760.0]);
    state.preview.update_viewport_width(shell_size[0]);
    let body_size = shell_chrome::body_area(cx, [1120.0, 760.0]);
    let body_width = body_size[0];
    let preview_position = state.settings.preview_panel_position;
    let preview_visible =
        state.preview.open && shell_size[0] > shell_preview::PREVIEW_PANEL_MINIMUM_VIEWPORT_WIDTH;
    let preview_height = if shell_size[1] <= 600.0 { 190.0 } else { 220.0 };
    let preview_bottom_reserve =
        if preview_visible && preview_position == PreviewPanelPosition::Bottom {
            preview_height + 6.0
        } else {
            0.0
        };
    let toolbar_height = cx
        .layout_size("browser-toolbar")
        .map(|size| size[1])
        .unwrap_or(if shell_size[0] <= NAV_COMPACT_MAX_WIDTH {
            80.0
        } else {
            42.0
        });
    let status_bar_height = if state.settings.large_text {
        38.0
    } else {
        30.0
    };
    let menu_bar_height = if shell_desktop::window_menu_visible(state) {
        30.0
    } else {
        0.0
    };
    let browser_content_space = (shell_size[1]
        - chrome.height
        - 40.0
        - menu_bar_height
        - toolbar_height
        - status_bar_height
        - SETTINGS_MIN_BROWSER_BODY_HEIGHT
        - preview_bottom_reserve)
        .max(0.0);
    let utility_dashboard_space = if state.settings_panel_open
        && state.settings.show_utility_dashboard
        && !state.settings.utility_drawer_collapsed
    {
        (browser_content_space - UTILITY_DASHBOARD_SETTINGS_RESERVE_HEIGHT)
            .max(UTILITY_DASHBOARD_HEADER_HEIGHT)
    } else {
        browser_content_space
    };
    let utility_dashboard_height = if state.settings.show_utility_dashboard {
        if state.settings.utility_drawer_collapsed {
            UTILITY_DASHBOARD_HEADER_HEIGHT
        } else {
            utility_dashboard_space.clamp(
                UTILITY_DASHBOARD_HEADER_HEIGHT,
                UTILITY_DASHBOARD_MAX_HEIGHT,
            )
        }
    } else {
        0.0
    };
    let settings_available_height = (shell_size[1]
        - chrome.height
        - 40.0
        - menu_bar_height
        - toolbar_height
        - status_bar_height
        - SETTINGS_MIN_BROWSER_BODY_HEIGHT
        - utility_dashboard_height
        - preview_bottom_reserve)
        .max(SETTINGS_PANEL_MIN_HEIGHT);
    let body = if state.search.open {
        search_results(state, &theme, dark, body_width)
    } else if state.is_home() {
        shell_home::view(state, &theme)
    } else {
        match state.view_mode() {
            ViewMode::Grid => grid(state, cx, &theme, dark),
            ViewMode::List => list(state, cx, &theme, dark, body_width),
            ViewMode::Column => shell_columns::view(state, &theme),
        }
    };
    let body = if state.settings.dual_pane_enabled && !state.search.open {
        dual_pane_layout(state, body, &theme, dark)
    } else {
        body
    };
    let sidebar_configured_width = state
        .settings
        .sidebar_width
        .map(|width| width as f32)
        .unwrap_or(if body_width <= 600.0 { 164.0 } else { 208.0 });
    let maximum_sidebar_width = (body_width * 0.38).clamp(
        shell_chrome::SIDEBAR_MIN_WIDTH,
        shell_chrome::SIDEBAR_MAX_WIDTH,
    );
    let sidebar_width = if state.sidebar_collapsed {
        0.0
    } else {
        state
            .sidebar_width_draft
            .unwrap_or(sidebar_configured_width)
            .clamp(
                shell_chrome::SIDEBAR_MIN_WIDTH,
                shell_chrome::SIDEBAR_MAX_WIDTH,
            )
            .min(maximum_sidebar_width)
    };
    let sidebar_grip_width = if state.sidebar_collapsed {
        0.0
    } else {
        shell_chrome::RESIZE_GRIP_WIDTH
    };
    let inspector_reserved_width = if state.inspector_open {
        shell_chrome::inspector_width(state) + shell_chrome::RESIZE_GRIP_WIDTH
    } else {
        0.0
    };
    let minimum_browser_width = if state.settings.dual_pane_enabled {
        if body_width <= 900.0 { 300.0 } else { 500.0 }
    } else if state.inspector_open {
        220.0
    } else if body_width <= 600.0 {
        120.0
    } else if body_width <= 900.0 {
        220.0
    } else {
        360.0
    };
    let maximum_preview_width = (body_width
        - sidebar_width
        - sidebar_grip_width
        - inspector_reserved_width
        - shell_chrome::RESIZE_GRIP_WIDTH
        - minimum_browser_width)
        .clamp(180.0, 520.0);
    let preview_width = state
        .preview_panel_width_draft
        .unwrap_or_else(|| {
            state
                .settings
                .preview_panel_width
                .map(|width| width as f32)
                .unwrap_or(260.0)
        })
        .clamp(180.0, 520.0)
        .min(maximum_preview_width);
    let body = if preview_visible {
        let browser_content = col()
            .key("browser-primary-content")
            .role("region")
            .label("File browser content")
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .fill(theme.bg)
            .child(body.grow(1.0).min_w(0.0).min_h(0.0));
        let preview = preview_panel(
            state,
            &theme,
            dark,
            cx,
            preview_position,
            preview_width,
            preview_height,
        );
        match preview_position {
            PreviewPanelPosition::Right => row()
                .key("browser-content-layout")
                .role("group")
                .label("Browser and Preview layout")
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .gap(0.0)
                .fill(theme.bg)
                .child(browser_content)
                .child(shell_chrome::preview_resize_grip(
                    &theme,
                    preview_width,
                    maximum_preview_width,
                ))
                .child(preview),
            PreviewPanelPosition::Bottom => col()
                .key("browser-content-layout")
                .role("group")
                .label("Browser and Preview layout")
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .gap(6.0)
                .fill(theme.bg)
                .child(browser_content)
                .child(preview),
        }
    } else {
        body
    };
    let mut main = row()
        .key("browser-body")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.bg);
    if !state.sidebar_collapsed {
        main = main.child(sidebar(state, &theme, sidebar_width)).child(
            shell_chrome::sidebar_resize_grip(&theme, sidebar_width, maximum_sidebar_width),
        );
    } else {
        main = main.child(el().key("sidebar-collapsed").size(0.0, 0.0));
    }
    main = main.child(body.grow(1.0).min_w(0.0).min_h(0.0));
    if state.inspector_open {
        main = main
            .child(shell_chrome::inspector_resize_grip(state, &theme))
            .child(shell_chrome::inspector(state, &theme));
    }

    let mut root = col().key("browser-shell").w_full().h_full().fill(theme.bg);
    root = root.child(skip_to_file_list_link(state, &theme, chrome.height + 88.0));
    if chrome.height > 0.0 {
        root = root.child(native_titlebar(
            state,
            &theme,
            chrome.leading,
            chrome.trailing,
            chrome.height,
        ));
    }
    if let Some(menu) = shell_desktop::menu_bar(state, &theme) {
        root = root.child(menu);
    }
    root = root.child(tab_strip(state, &theme, dark)).child(toolbar(
        state,
        &theme,
        dark,
        body_width,
        shell_size[0],
    ));
    if let Some(panel) = shell_command_palette::panel(state, &theme) {
        root = root.child(panel);
    }
    let search_history = saved_searches::history_panel(state, &theme, body_width);
    if state.search.open {
        root = root.child(search_bar(state, &theme, dark, body_width));
        if state.search.filters.expanded {
            root = root.child(filter_panel::panel(state, &theme, body_width));
            if let Some(hint) = saved_searches::custom_extension_hint(state, &theme) {
                root = root.child(hint);
            }
        }
    }
    if let Some(menu) = file_context_menu_panel(state, &theme) {
        root = root.child(menu);
    }
    if let Some(menu) = background_context_menu_panel(state, &theme) {
        root = root.child(menu);
    }
    if let Some(panel) = theme_picker_panel(state, &theme, dark) {
        root = root.child(panel);
    }
    if let Some(panel) = shell_settings::panel(state, &theme, dark, settings_available_height) {
        root = root.child(panel);
    }
    if let Some(panel) = file_action_panel(state, &theme, dark) {
        root = root.child(panel);
    }
    if let Some(panel) = operation_queue::panel(state, &theme) {
        root = root.child(panel);
    }
    if state.delete.prompt.is_none()
        && let Some(panel) = delete_panel(state, &theme)
    {
        root = root.child(panel);
    }
    root = root.child(main);
    // Painted after the body so pointer hits on the history popover reach its rows rather than
    // the search results panel underneath it.
    if let Some(panel) = search_history {
        root = root.child(panel);
    }
    if let Some(panel) = shell_view_utility::view(state, &theme, utility_dashboard_height) {
        root = root.child(panel);
    }
    root = root.child(status_bar(state, &theme));
    if state.zoom.popup_visible() {
        root = root.child(zoom_popup(state, &theme));
    }
    if state.delete.prompt.is_some()
        && let Some(panel) = delete_panel(state, &theme)
    {
        root = root.child(panel);
    }
    if let Some(menu) = tab_context_menu_panel(state, &theme, shell_size) {
        root = root.child(menu);
    }
    if let Some(menu) = status_bar_menu_panel(state, &theme) {
        root = root.child(menu);
    }
    if let Some(panel) = saved_searches::save_prompt(state, &theme) {
        root = root.child(panel);
    }
    if let Some(panel) = saved_searches::clear_confirmation(state, &theme) {
        root = root.child(panel);
    }
    if state.duplicates.trash_confirmation_open {
        root = root.child(duplicate_trash_confirmation_panel(state, &theme));
    }
    if let Some(anchor) = hover_card::pointer_anchor(state) {
        root = root.child(anchor);
    }
    if let Some(menu) = shell_chrome::breadcrumb_menu_overlay(state, &theme) {
        root = root.child(menu);
    }
    if let Some(card) = hover_card::overlay(state, &theme) {
        root = root.child(card);
    }
    if let Some(modal) = quicklook::overlay(state, &theme, cx) {
        root = root.child(modal);
    }
    if let Some(editor) = shell_theme_editor::overlay(state, &theme) {
        root = root.child(editor);
    }
    if let Some(picker) = shell_folder_icon_picker::overlay(state, &theme) {
        root = root.child(picker);
    }
    if let Some(prompt) = shell_home::discard_confirmation(state, &theme) {
        root = root.child(prompt);
    }
    if let Some(prompt) = shell_tour::prompt(state, &theme) {
        root = root.child(prompt);
    }
    if let Some(overlay) = shell_tour::overlay(state, &theme, cx) {
        root = root.child(overlay);
    }
    root.on_window_focus(|state: &mut BrowserState, focused, _tx| {
        state.window_focus_changed(focused);
    })
}

fn skip_to_file_list_link(state: &BrowserState, theme: &Theme, top: f32) -> El {
    let visible = state.skip_link_keyboard_focused;
    let foreground = if visible {
        theme.text
    } else {
        theme.text.alpha(0.0)
    };
    let fill = if visible {
        theme.indicator
    } else {
        theme.bg.alpha(0.0)
    };
    let left = if visible { 8.0 } else { 0.0 };
    let top = if visible { top } else { 0.0 };
    let width = if visible { 176.0 } else { 1.0 };
    let height = if visible { 28.0 } else { 1.0 };
    let mut link = el()
        .key("skip-to-file-list")
        .role("link")
        .label("Skip to file list")
        .focusable(true)
        .absolute(left, top)
        .w(width)
        .h(height)
        .px(if visible { 10.0 } else { 0.0 })
        .center_y()
        .radius(tok::radius::SM)
        .fill(fill)
        .border(if visible { 1.0 } else { 0.0 }, theme.card_border)
        .focus_visible_within_ring(2.0, 2.0, theme.indicator)
        .on_key(|state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
            if event.key == Key::Enter || event.key == Key::Text(" ".into()) {
                state.skip_to_active_listing(tx);
                true
            } else {
                false
            }
        });
    if visible {
        link = link.on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            state.skip_to_active_listing(tx);
        });
    }
    link.child(
        text("Skip to file list")
            .font(type_::LABEL)
            .color(foreground),
    )
}

fn zoom_popup(state: &BrowserState, theme: &Theme) -> El {
    let percent = state.zoom.percent();
    let display = format!("{percent}%");
    row()
        .key("zoom-popup")
        .role("group")
        .label("Zoom controls")
        .anchored("status-bar", Side::Top, Align::End, 8.0)
        .h(42.0)
        .px(6.0)
        .gap(4.0)
        .center_y()
        .glass(state, theme.card, Glass::Menu)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .child(shell_chrome::icon_button_tx(
            state,
            theme,
            shell_chrome::IconButtonSpec::new("zoom-out-btn", "Zoom out", "−")
                .disabled(percent <= 50),
            |state, tx| state.zoom_out(tx),
        ))
        .child(
            text(display.clone())
                .key("zoom-level-display")
                .role("status")
                .label(format!("Zoom {display}"))
                .font(shell_chrome::small_style(state))
                .color(theme.text)
                .center(),
        )
        .child(shell_chrome::icon_button_tx(
            state,
            theme,
            shell_chrome::IconButtonSpec::new("zoom-in-btn", "Zoom in", "+")
                .disabled(percent >= 200),
            |state, tx| state.zoom_in(tx),
        ))
        .child(shell_chrome::icon_button_tx(
            state,
            theme,
            shell_chrome::IconButtonSpec::new("zoom-reset-btn", "Reset zoom to 100%", "↻"),
            |state, tx| state.zoom_reset(tx),
        ))
}

fn native_titlebar(
    state: &BrowserState,
    theme: &Theme,
    leading: f32,
    trailing: f32,
    height: f32,
) -> El {
    let title = if state.is_home() {
        "Home".to_owned()
    } else {
        std::path::Path::new(&state.current_path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| state.current_path.clone())
    };
    row()
        .key("browser-native-titlebar")
        .w_full()
        .h(height)
        .px(8.0)
        .center_y()
        .fill(theme.card)
        .window_drag()
        .child(el().w(leading.max(8.0)))
        .child(
            text("IYERIS")
                .key("browser-app-title")
                .label(format!("IYERIS {}", state.window_key()))
                .font(type_::TITLE)
                .color(theme.text_secondary),
        )
        .child(el().grow(1.0))
        .child(
            text(title)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .truncate(),
        )
        .child(el().w(trailing.max(8.0)))
}

fn tab_strip(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let mut strip = row()
        .key("tab-strip")
        .w_full()
        .h(40.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .fill(theme.card);
    if state.settings.enable_tabs {
        let mut tabs = row()
            .key("browser-tabs")
            .role("tablist")
            .label("Open folders")
            .focus_group()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .gap(4.0)
            .scroll_x();
        for tab in &state.tabs {
            tabs = tabs.child(tab_item(tab, state, theme));
        }
        strip = strip.child(tabs).child(button(
            "New tab",
            "tab-new",
            state.tabs.len() >= 100,
            false,
            |state| state.new_tab(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ));
    } else {
        strip = strip.child(el().grow(1.0));
    }
    strip.child(button(
        "Settings",
        "settings-open",
        false,
        state.settings_panel_open,
        |state| state.toggle_settings_panel(),
        theme,
        state.settings.reduce_transparency,
        dark,
    ))
}

fn tab_item(tab: &BrowserTab, state: &BrowserState, theme: &Theme) -> El {
    let active = tab.id == state.active_tab_id;
    let home_tab = shell_home::is_home_path(&tab.path);
    let title = if home_tab {
        "Home".to_owned()
    } else {
        std::path::Path::new(&tab.path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| tab.path.clone())
    };
    let selected = tab
        .selected_path
        .as_deref()
        .and_then(|path| std::path::Path::new(path).file_name())
        .map(|name| format!(" · selected {}", name.to_string_lossy()))
        .unwrap_or_default();
    let name = if home_tab {
        format!("{title}{selected}")
    } else {
        format!("{title} · {}{selected}", tab.path)
    };
    let id = tab.id.clone();
    let close_id = format!("tab-close-{}", tab.id);
    let close_label = format!("Close {title} tab");
    let close_tab_id = tab.id.clone();
    let context_tab_id = tab.id.clone();
    let close_disabled = state.tabs.len() == 1;
    row()
        .key(format!("tab-group-{}", tab.id))
        .h(32.0)
        .min_w(150.0)
        .max_w(260.0)
        .gap(2.0)
        .center_y()
        .on_secondary_press(move |state: &mut BrowserState, point, tx: &mut Tx| {
            state.show_tab_context_menu(context_tab_id.clone(), point, tx)
        })
        .fill(if active {
            theme.bg
        } else {
            theme.control_track
        })
        .child(
            el().key(tab.id.clone())
                .role("tab")
                .label(name)
                .focusable(true)
                .focus_selected(active)
                .grow(1.0)
                .min_w(0.0)
                .h(30.0)
                .px(9.0)
                .center_y()
                .on_press(move |state: &mut BrowserState| state.select_tab(&id))
                .child(text(title).font(type_::LABEL).color(theme.text).truncate()),
        )
        .child(
            el().key(close_id)
                .role("button")
                .label(close_label)
                .focusable(true)
                .disabled(close_disabled)
                .w(24.0)
                .h(24.0)
                .center()
                .on_press(move |state: &mut BrowserState| state.close_tab(&close_tab_id))
                .child(text("×").font(type_::LABEL).color(if close_disabled {
                    wash(
                        theme.text_secondary,
                        0.55,
                        theme.card,
                        state.settings.reduce_transparency,
                    )
                } else {
                    theme.text_secondary
                })),
        )
}

fn toolbar(
    state: &BrowserState,
    theme: &Theme,
    _dark: bool,
    width: f32,
    viewport_width: f32,
) -> El {
    let compact = width <= NAV_COMPACT_MAX_WIDTH;
    let path_control = if state.address.focused {
        let address = text_input(&state.address, shell_chrome::body_style(state))
            .key("browser-address")
            .label("Editable folder path")
            .single_line()
            .grow(1.0)
            .min_w(if compact { 110.0 } else { 180.0 })
            .h(32.0)
            .color(theme.text)
            .placeholder("Enter a folder path", theme.text_secondary)
            .on_edit(|state: &mut BrowserState| &mut state.address)
            .on_submit(|state: &mut BrowserState, tx: &mut Tx| {
                state.address.focused = false;
                state.navigate_address();
                tx.focus_when_shown("address-edit", true);
            })
            .on_input_key(|state: &mut BrowserState, event, tx| {
                if event.key == rune::Key::Escape {
                    state.address.focused = false;
                    tx.focus_when_shown("address-edit", true);
                    true
                } else {
                    false
                }
            });
        let go = shell_chrome::icon_button_tx(
            state,
            theme,
            shell_chrome::IconButtonSpec::new("nav-go", "Open folder path", "↵")
                .vector_icon(&shell_chrome::icons::ARROW_RIGHT),
            |state, tx| {
                state.address.focused = false;
                state.navigate_address();
                tx.focus_when_shown("address-edit", true);
            },
        );
        row()
            .key("path-control")
            .grow(1.0)
            .min_w(0.0)
            .h(36.0)
            .gap(4.0)
            .center_y()
            .child(address)
            .child(go)
    } else {
        let edit_address = shell_chrome::icon_button_tx(
            state,
            theme,
            shell_chrome::IconButtonSpec::new("address-edit", "Edit current path", "✎")
                .vector_icon(&shell_chrome::icons::EDIT_ADDRESS),
            |state, tx| {
                state.address.focused = true;
                tx.focus_when_shown("browser-address", true);
            },
        );
        row()
            .key("path-control")
            .grow(1.0)
            .min_w(0.0)
            .h(36.0)
            .gap(4.0)
            .center_y()
            .child(shell_chrome::breadcrumbs(state, theme).grow(1.0).min_w(0.0))
            .child(edit_address)
    };
    let back = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("nav-back", "Back", "←")
            .vector_icon(&shell_chrome::icons::ARROW_LEFT)
            .disabled(!state.history_can_back()),
        |state| state.back(),
    );
    let forward = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("nav-forward", "Forward", "→")
            .vector_icon(&shell_chrome::icons::ARROW_RIGHT)
            .disabled(!state.history_can_forward()),
        |state| state.forward(),
    );
    let up = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("nav-up", "Up one folder", "↑")
            .disabled(
                (state.settings.dual_pane_enabled
                    && state.settings.active_pane == ActivePane::Right
                    && std::path::Path::new(&state.dual_pane.path)
                        .parent()
                        .is_none())
                    || (state.settings.active_pane == ActivePane::Left
                        && (state.is_home()
                            || std::path::Path::new(&state.current_path).parent().is_none())),
            )
            .vector_icon(&shell_chrome::icons::ARROW_UP),
        |state| state.up(),
    );
    let home = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("nav-home", "Go to Home", "⌂")
            .vector_icon(&shell_chrome::icons::HOME)
            .checked(state.is_home()),
        |state| state.navigate_home(),
    );
    let find = shell_chrome::icon_button_tx(
        state,
        theme,
        shell_chrome::IconButtonSpec::new(
            "search-open",
            if state.is_home() {
                "Global Search"
            } else {
                "Find files"
            },
            "⌕",
        )
        .disabled(
            !state.is_home()
                && state.settings.dual_pane_enabled
                && state.settings.active_pane == ActivePane::Right,
        )
        .vector_icon(&shell_chrome::icons::SEARCH)
        .checked(state.search.open),
        |state, tx| {
            if state.is_home() {
                state.open_global_search();
            } else {
                state.open_search();
            }
            if state.settings.enable_search_history && !state.search.history_open {
                state.toggle_search_history();
            }
            tx.focus_when_shown("file-search-field", true);
        },
    );
    let commands = shell_chrome::icon_button_tx(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("command-palette-open", "Open command palette", "⌘")
            .vector_icon(&shell_chrome::icons::COMMANDS)
            .visible_label((width >= 500.0).then_some("Commands"))
            .checked(state.command_palette.open),
        |state, tx| state.open_command_palette(tx),
    );
    let hidden = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("show-hidden", "Show hidden files", "◌")
            .vector_icon(&shell_chrome::icons::SHOW_HIDDEN)
            .disabled(state.is_home())
            .checked(state.settings.show_hidden_files),
        |state| state.set_hidden(!state.settings.show_hidden_files),
    );
    let list = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("view-list", "List view", "☷")
            .vector_icon(&shell_chrome::icons::LIST)
            .disabled(state.is_home())
            .checked(state.view_mode() == ViewMode::List),
        |state| state.set_view_mode(ViewMode::List),
    );
    let grid = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("view-grid", "Grid view", "▦")
            .vector_icon(&shell_chrome::icons::GRID)
            .disabled(state.is_home())
            .checked(state.view_mode() == ViewMode::Grid),
        |state| state.set_view_mode(ViewMode::Grid),
    );
    let column = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("view-column", "Column view", "▥")
            .vector_icon(&shell_chrome::icons::COLUMNS)
            .disabled(state.is_home())
            .checked(state.view_mode() == ViewMode::Column),
        |state| state.set_view_mode(ViewMode::Column),
    );
    let sidebar = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new(
            "sidebar-toggle",
            if state.sidebar_collapsed {
                "Show sidebar"
            } else {
                "Hide sidebar"
            },
            "◧",
        )
        .vector_icon(if state.sidebar_collapsed {
            &shell_chrome::icons::SIDEBAR_COLLAPSED
        } else {
            &shell_chrome::icons::SIDEBAR_EXPANDED
        })
        .checked(!state.sidebar_collapsed),
        |state| state.toggle_sidebar(),
    );
    let inspector = shell_chrome::icon_button(
        state,
        theme,
        shell_chrome::IconButtonSpec::new(
            "inspector-toggle",
            if state.inspector_open {
                "Hide inspector"
            } else {
                "Show inspector"
            },
            "ⓘ",
        )
        .vector_icon(&shell_chrome::icons::INSPECTOR)
        .checked(state.inspector_open),
        |state| state.toggle_inspector(),
    );
    let utility_dashboard = state.settings.show_utility_dashboard.then(|| {
        shell_chrome::icon_button(
            state,
            theme,
            shell_chrome::IconButtonSpec::new(
                "utility-dashboard-toggle",
                if state.settings.utility_drawer_collapsed {
                    "Expand Utility Dashboard"
                } else {
                    "Collapse Utility Dashboard"
                },
                "▤",
            )
            .vector_icon(&shell_chrome::icons::DASHBOARD)
            .visible_label((width >= 500.0).then_some("Dashboard"))
            .checked(!state.settings.utility_drawer_collapsed),
            |state| state.toggle_utility_dashboard(),
        )
    });
    let more_actions = shell_chrome::icon_button_tx(
        state,
        theme,
        shell_chrome::IconButtonSpec::new("file-more-actions", "More actions", "•••")
            .vector_icon(&shell_chrome::icons::MORE)
            .visible_label((width >= 500.0).then_some("More"))
            .checked(state.action_overflow_open),
        |state, _tx| state.action_overflow_open = !state.action_overflow_open,
    )
    .expanded(state.action_overflow_open);

    let mut navigation = row()
        .key("browser-toolbar-navigation")
        .w_full()
        .h(42.0)
        .px(12.0)
        .gap(6.0)
        .center_y()
        .child(back)
        .child(forward)
        .child(up)
        .child(path_control);
    let controls = if compact {
        let mut controls = row()
            .key("browser-toolbar-controls")
            .w_full()
            .h(38.0)
            .px(12.0)
            .gap(6.0)
            .center_y()
            .child(home)
            .child(find)
            .child(commands)
            .child(hidden)
            .child(list)
            .child(grid)
            .child(column)
            .child(sidebar)
            .child(inspector)
            .child(more_actions);
        if let Some(button) = utility_dashboard {
            controls = controls.child(button);
        }
        controls
    } else {
        navigation = navigation
            .child(home)
            .child(find)
            .child(commands)
            .child(hidden)
            .child(list)
            .child(grid)
            .child(column)
            .child(sidebar)
            .child(inspector)
            .child(more_actions);
        if let Some(button) = utility_dashboard {
            navigation = navigation.child(button);
        }
        el()
    };
    let mut toolbar = col()
        .key("browser-toolbar")
        .w_full()
        .fill(theme.card)
        .child(navigation);
    if compact {
        toolbar = toolbar.child(controls);
    }
    if state.action_overflow_open {
        toolbar = toolbar.child(action_toolbar(state, theme, viewport_width));
    }
    toolbar
}

fn action_toolbar(state: &BrowserState, theme: &Theme, viewport_width: f32) -> El {
    let home = shell_home::is_home_path(state.active_pane_path());
    let delete_busy = state.delete.busy || state.delete.prompt.is_some();
    let busy = state.action_busy()
        || state.conflict_prompt.is_some()
        || state.name_action.is_some()
        || state.batch_rename.is_some()
        || state.archive.busy
        || state.recovery_busy()
        || delete_busy;
    let transfer_busy = transfer_enqueue_blocked(state);
    let active_pane_loading =
        if state.settings.dual_pane_enabled && state.settings.active_pane == ActivePane::Right {
            state.dual_pane.loading
        } else {
            state.loading
        };
    let selected = !active_pane_loading && state.active_pane_selected_path().is_some();
    let active_selection = !state.active_pane_selection().is_empty();
    let delete_disabled = busy || active_pane_loading || !active_selection;
    let batch_rename = state.active_pane_selection().len() > 1;
    let rename_label = if batch_rename {
        "Batch Rename"
    } else {
        "Rename"
    };
    let rename_key = if batch_rename {
        "file-batch-rename"
    } else {
        "file-rename"
    };
    let archive_label = if state.selected_archive_is_extractable() {
        if state
            .active_pane_selection()
            .first()
            .is_some_and(|path| path.to_ascii_lowercase().ends_with(".zip"))
        {
            "Browse ZIP"
        } else {
            "Browse archive"
        }
    } else {
        "Create ZIP"
    };
    let archive_home = shell_home::is_home_path(state.active_pane_path());
    let open = shell_action_overflow_button(
        state,
        "Open",
        "file-open",
        home || busy || !selected,
        false,
        |state, _tx| {
            state.open_selected();
        },
        theme,
    );
    let new_folder = shell_action_overflow_button(
        state,
        "New Folder",
        "file-new-folder",
        home || busy,
        false,
        |state, _tx| state.begin_create_folder(),
        theme,
    );
    let rename = shell_action_overflow_button(
        state,
        rename_label,
        rename_key,
        home || busy || !selected,
        false,
        move |state, _tx| {
            if batch_rename {
                state.begin_batch_rename();
            } else {
                state.begin_rename();
            }
        },
        theme,
    );
    let trash = shell_action_overflow_button(
        state,
        shell_shortcuts::trash_action_label(),
        "file-trash-selection",
        delete_disabled,
        false,
        |state, tx| begin_delete_from_ui(state, false, tx),
        theme,
    );
    let permanent_delete = shell_action_overflow_button(
        state,
        "Delete Permanently",
        "file-delete-permanently-selection",
        delete_disabled,
        false,
        |state, tx| begin_delete_from_ui(state, true, tx),
        theme,
    );
    let cut = shell_action_overflow_button(
        state,
        "Cut",
        "file-cut",
        home || transfer_busy || !selected,
        false,
        |state, _tx| state.cut_selected(),
        theme,
    );
    let copy = shell_action_overflow_button(
        state,
        "Copy",
        "file-copy",
        home || transfer_busy || !selected,
        false,
        |state, _tx| state.copy_selected(),
        theme,
    );
    let paste = shell_action_overflow_button(
        state,
        "Paste",
        "file-paste",
        home || transfer_busy || !state.can_paste(),
        false,
        |state, _tx| state.paste(),
        theme,
    );
    let undo = shell_action_overflow_button(
        state,
        "Undo",
        "file-undo",
        home || busy || !state.can_undo,
        false,
        |state, _tx| state.undo(),
        theme,
    );
    let redo = shell_action_overflow_button(
        state,
        "Redo",
        "file-redo",
        home || busy || !state.can_redo,
        false,
        |state, _tx| state.redo(),
        theme,
    );
    let archive = shell_action_overflow_button(
        state,
        archive_label,
        "archive-open",
        archive_home || active_pane_loading || busy || !active_selection || state.archive.open,
        false,
        |state, _tx| state.open_archive_for_selected(),
        theme,
    );
    let recovery = shell_action_overflow_button(
        state,
        "Recovery",
        "recovery-open",
        busy,
        state.recovery_open,
        |state, _tx| state.toggle_recovery_panel(),
        theme,
    );
    let duplicates = shell_action_overflow_button(
        state,
        "Duplicates",
        "tools-duplicates",
        home || busy || state.duplicates.open,
        state.duplicates.open,
        |state, _tx| state.open_duplicate_finder(),
        theme,
    );
    let theme_picker = shell_action_overflow_button(
        state,
        "Theme",
        "theme-picker",
        false,
        state.theme_picker_open,
        |state, _tx| state.toggle_theme_picker(),
        theme,
    );
    let preview_toggle = shell_action_overflow_button(
        state,
        "Preview",
        "preview-toggle-btn",
        false,
        state.preview.open && viewport_width > shell_preview::PREVIEW_PANEL_MINIMUM_VIEWPORT_WIDTH,
        |state, _tx| state.toggle_preview_panel(),
        theme,
    );
    let primary = col()
        .key("file-action-primary")
        .role("group")
        .label("File actions")
        .grow(1.0)
        .min_w(0.0)
        .gap(6.0)
        .child(
            text("File actions")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(open)
        .child(new_folder)
        .child(rename)
        .child(trash)
        .child(permanent_delete)
        .child(cut)
        .child(copy)
        .child(paste);
    let tools = col()
        .key("file-action-tools")
        .role("group")
        .label("Folder tools and settings")
        .grow(1.0)
        .min_w(0.0)
        .gap(6.0)
        .child(
            text("Folder tools and settings")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(undo)
        .child(redo)
        .child(archive)
        .child(recovery)
        .child(duplicates)
        .child(preview_toggle)
        .child(theme_picker);
    col()
        .key("file-action-overflow")
        .role("region")
        .label("More actions")
        .focus_group()
        .raise()
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(8.0)
        .fill(theme.card)
        .border_sides([0.0, 1.0, 0.0, 1.0], theme.card_border)
        .child(
            row()
                .key("file-action-overflow-groups")
                .w_full()
                .gap(12.0)
                .child(primary)
                .child(tools),
        )
}

fn transfer_enqueue_blocked(state: &BrowserState) -> bool {
    !state.can_enqueue_transfer()
        || state.name_action.is_some()
        || state.batch_rename.is_some()
        || state.archive.busy
        || state.recovery_busy()
}

fn begin_delete_from_ui(state: &mut BrowserState, permanent: bool, tx: &mut Tx) {
    state.begin_delete(permanent);
    if state.delete.prompt.is_some() {
        tx.focus_when_shown("delete-cancel", true);
    }
}

fn restore_delete_selection_focus(state: &BrowserState, tx: &mut Tx) {
    let right = state.settings.dual_pane_enabled && state.settings.active_pane == ActivePane::Right;
    let primary = if right {
        state.dual_pane.selected_path.as_ref()
    } else {
        state.selected_path.as_ref()
    };
    let Some(path) = primary.or_else(|| state.active_pane_selection().first()) else {
        tx.focus("file-more-actions", true);
        return;
    };
    let key = if right {
        state
            .dual_pane
            .items
            .iter()
            .find(|item| &item.path == path)
            .map(|item| format!("dual-pane-right-{}", shell::item_key(item)))
    } else if state.view_mode() == ViewMode::Column {
        state
            .column_view
            .panes
            .iter()
            .enumerate()
            .find_map(|(pane_index, pane)| {
                pane.entries
                    .iter()
                    .position(|entry| &entry.path == path)
                    .map(|entry_index| state.column_view.entry_key(pane_index, entry_index))
            })
    } else {
        state
            .items
            .iter()
            .find(|item| &item.path == path)
            .map(shell::item_key)
    };
    tx.focus(
        key.unwrap_or_else(|| {
            if right {
                "dual-pane-right-list".to_owned()
            } else {
                "file-more-actions".to_owned()
            }
        }),
        true,
    );
}

fn shell_action_button(
    state: &BrowserState,
    label: &'static str,
    key: &'static str,
    disabled: bool,
    checked: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
    theme: &Theme,
) -> El {
    let right_pane_active =
        state.settings.dual_pane_enabled && state.settings.active_pane == ActivePane::Right;
    let left_pane_action = matches!(
        key,
        "file-open"
            | "file-new-folder"
            | "file-new-file"
            | "file-rename"
            | "file-rename-batch"
            | "file-cut"
            | "file-copy"
            | "file-paste"
            | "file-undo"
            | "file-redo"
            | "archive-open"
            | "tools-duplicates"
    );
    let disabled = disabled || (right_pane_active && left_pane_action);
    let fill = if disabled {
        wash(
            theme.text_secondary,
            0.12,
            theme.card,
            state.settings.reduce_transparency,
        )
    } else if checked {
        theme.indicator
    } else {
        theme.control_off
    };
    let foreground = if disabled {
        theme.text_secondary
    } else if checked {
        theme.knob
    } else {
        theme.text
    };
    let height = if state.settings.large_text {
        36.0
    } else {
        30.0
    };
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .checked(checked)
        .w_full()
        .h(height)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(fill)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(
            text(label)
                .font(shell_chrome::small_style(state))
                .color(foreground),
        )
}

fn shell_action_overflow_button(
    state: &BrowserState,
    label: &'static str,
    key: &'static str,
    disabled: bool,
    checked: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
    theme: &Theme,
) -> El {
    shell_action_button(
        state,
        label,
        key,
        disabled,
        checked,
        move |state, tx| {
            state.action_overflow_open = false;
            tx.focus("file-more-actions", true);
            action(state, tx);
            if state.name_action.is_some() {
                tx.focus_when_shown("file-action-name", true);
            } else if state.batch_rename.is_some() {
                tx.focus_when_shown("batch-rename-name-0", true);
            } else if state.archive.open {
                let archive_input = match state.archive.mode {
                    crate::shell_archive::ArchiveMode::Create => "archive-name",
                    crate::shell_archive::ArchiveMode::Browse => "archive-destination",
                };
                tx.focus_when_shown(archive_input, true);
            }
        },
        theme,
    )
}

fn search_bar(state: &BrowserState, theme: &Theme, dark: bool, body_width: f32) -> El {
    let (label, placeholder) = if state.search.in_contents {
        (
            if state.search.is_global {
                "Search file contents in your Home folder"
            } else {
                "Search file contents in the current folder"
            },
            if state.search.is_global {
                "Find text in your Home folder"
            } else {
                "Find text in files"
            },
        )
    } else {
        (
            if state.search.is_global {
                "Search file and folder names in all indexed locations"
            } else {
                "Search file and folder names in the current folder"
            },
            if state.search.is_global {
                "Search all indexed locations"
            } else {
                "Search names in this folder"
            },
        )
    };
    let scope_is_global = state.search.is_global;
    let scope_is_contents = state.search.in_contents;
    let scope_button = button_with_action(
        match (scope_is_global, scope_is_contents) {
            (true, true) => "Search your Home folder",
            (true, false) => "Search indexed locations",
            (false, _) => "Search current folder",
        },
        match (scope_is_global, scope_is_contents) {
            (true, true) => "Home folder",
            (true, false) => "Indexed locations",
            (false, _) => "Current folder",
        },
        "search-scope-toggle",
        shell_home::is_home_path(state.active_pane_path()),
        scope_is_global,
        |state, tx| {
            state.set_global_search(!state.search.is_global);
            tx.focus("file-search-field", true);
        },
        theme,
        state.settings.reduce_transparency,
    );
    let contents_disabled = state.search.is_global && !state.settings.global_content_search;
    let contents_label = if contents_disabled {
        "Search file contents in your Home folder (enable in settings)"
    } else if state.search.is_global {
        "Search file contents in your Home folder"
    } else {
        "Search file contents in the current folder"
    };
    let input = text_input(&state.search.input, type_::BODY)
        .key("file-search-field")
        .label(label)
        .single_line()
        .grow(1.0)
        .min_w(120.0)
        .color(theme.text)
        .placeholder(placeholder, theme.text_secondary)
        .on_edit(|state: &mut BrowserState| &mut state.search.input)
        .on_input_change(|state: &mut BrowserState, _tx| {
            state.search.input_changed();
            state.search.history_cursor = None;
        })
        .on_submit(|state: &mut BrowserState, _| state.submit_search())
        .on_input_key(|state: &mut BrowserState, event, tx| {
            if saved_searches::handle_input_key(state, event, tx) {
                return true;
            }
            if event.key == rune::Key::Escape {
                if state.search.filters.expanded {
                    state.search.filters.expanded = false;
                    tx.focus("search-filter-open", true);
                } else {
                    state.close_search();
                    tx.focus("search-open", true);
                }
                true
            } else {
                false
            }
        });
    let contents = button_with_action(
        contents_label,
        "Contents",
        "search-contents",
        contents_disabled,
        state.search.in_contents,
        |state, tx| {
            state.search.in_contents = !state.search.in_contents;
            state.search_options_changed();
            tx.focus("file-search-field", true);
        },
        theme,
        state.settings.reduce_transparency,
    );
    let regex = button_with_action(
        "Use regular expression",
        "Regex",
        "search-regex",
        false,
        state.search.regex,
        |state, tx| {
            state.search.regex = !state.search.regex;
            state.search_options_changed();
            tx.focus("file-search-field", true);
        },
        theme,
        state.settings.reduce_transparency,
    );
    let submit = button(
        "Search",
        "search-submit",
        false,
        false,
        |state| {
            state.close_search_history();
            state.submit_search();
        },
        theme,
        state.settings.reduce_transparency,
        dark,
    );
    let clear = button_with_action(
        "Clear",
        "Clear",
        "search-clear",
        false,
        false,
        |state, tx| {
            state.clear_search();
            tx.focus("file-search-field", true);
        },
        theme,
        state.settings.reduce_transparency,
    );
    let filters = filter_panel::toggle_button(state, theme);
    let close = search_close_button(theme);
    let history = saved_searches::history_button(state, theme);
    let save = saved_searches::save_button(state, theme);
    if body_width <= 760.0 {
        let mut options = row()
            .key("search-options-row")
            .w_full()
            .h(32.0)
            .gap(7.0)
            .center_y()
            .scroll_x()
            .child(contents)
            .child(regex)
            .child(filters);
        if let Some(history) = history {
            options = options.child(history);
        }
        options = options.child(save).child(clear).child(close);
        col()
            .key("file-search-panel")
            .role("region")
            .label(label)
            .w_full()
            .h(78.0)
            .px(12.0)
            .py(5.0)
            .gap(5.0)
            .fill(theme.card)
            .child(
                row()
                    .key("search-query-row")
                    .w_full()
                    .h(32.0)
                    .gap(7.0)
                    .center_y()
                    .child(input)
                    .child(scope_button)
                    .child(submit),
            )
            .child(options)
    } else {
        let mut panel = row()
            .key("file-search-panel")
            .role("region")
            .label(label)
            .w_full()
            .h(44.0)
            .px(12.0)
            .gap(7.0)
            .center_y()
            .fill(theme.card)
            .child(input)
            .child(scope_button)
            .child(contents)
            .child(regex)
            .child(filters);
        if let Some(history) = history {
            panel = panel.child(history);
        }
        panel.child(submit).child(save).child(clear).child(close)
    }
}

fn search_close_button(theme: &Theme) -> El {
    el().key("search-close")
        .role("button")
        .label("Close")
        .focusable(true)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(theme.control_off)
        .on_press_tx(|state: &mut BrowserState, tx| {
            state.close_search();
            tx.focus("search-open", true);
        })
        .child(text("Close").font(type_::LABEL).color(theme.text))
}

fn search_results(state: &BrowserState, theme: &Theme, dark: bool, body_width: f32) -> El {
    let mut panel = col()
        .key("search-results-panel")
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.bg);
    if state.search.loading {
        let scope = search_location_label(state);
        let status = format!("Searching {scope}…");
        return panel.child(
            text(status.clone())
                .key("search-loading")
                .role("status")
                .label(status)
                .font(type_::BODY)
                .color(theme.text_secondary)
                .px(16.0)
                .py(16.0),
        );
    }
    if let Some(error) = &state.search.error {
        return panel.child(
            text(error.clone())
                .key("search-error")
                .role("alert")
                .label(error.clone())
                .font(type_::BODY)
                .color(theme.text_secondary)
                .px(16.0)
                .py(16.0),
        );
    }
    let Some(query) = state.search.submitted_query.as_deref() else {
        let prompt = if state.search.in_contents && state.search.is_global {
            "Enter text to find in files in your Home folder"
        } else if state.search.in_contents {
            "Enter text to find in files in this folder"
        } else if state.search.is_global {
            "Enter a name to search all indexed locations"
        } else {
            "Enter a name to search recursively in this folder"
        };
        return panel.child(
            text(prompt)
                .key("search-idle")
                .role("status")
                .label(prompt)
                .font(type_::BODY)
                .color(theme.text_secondary)
                .px(16.0)
                .py(16.0),
        );
    };
    if state.search.results.is_empty() {
        let subject = if state.search.in_contents {
            "file contents"
        } else {
            "file or folder names"
        };
        let message = format!(
            "No {subject} match ‘{query}’ in {}",
            search_location_label(state)
        );
        return panel.child(
            text(message.clone())
                .key("search-empty")
                .role("status")
                .label(message)
                .font(type_::BODY)
                .color(theme.text_secondary)
                .px(16.0)
                .py(16.0),
        );
    }

    let count = state.search.results.len();
    let count_label = if count == 1 {
        "1 match".to_owned()
    } else {
        format!("{count} matches")
    };
    let compact = body_width <= 640.0;
    let mut heading = row()
        .key("search-results-heading")
        .w_full()
        .h(30.0)
        .px(14.0)
        .gap(12.0)
        .center_y()
        .fill(theme.card)
        .child(
            text(count_label)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .min_w(0.0)
                .grow(1.0),
        );
    if !compact {
        heading = heading
            .child(
                text("Kind")
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .w(76.0),
            )
            .child(
                text("Parent folder")
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .w(220.0),
            );
    }
    let rows = col()
        .key("search-results")
        .role("list")
        .label(format!(
            "Search results in {}",
            search_location_label(state)
        ))
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .key("search-result-rows")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_version(state.search.list_version)
                .virtual_rows(
                    state.search.results.len(),
                    if compact {
                        shell_chrome::row_height(state) * 2.5
                    } else if state.search.in_contents {
                        shell_chrome::row_height(state) * 1.7
                    } else {
                        shell_chrome::row_height(state)
                    },
                    search_result_key,
                    move |state: &BrowserState, index| {
                        search_result_row(state, index, dark, compact)
                    },
                ),
        );
    panel = panel.child(heading).child(rows);
    panel
}

fn search_location_label(state: &BrowserState) -> &'static str {
    if !state.search.is_global {
        "the current folder"
    } else if state.search.in_contents {
        "your Home folder"
    } else {
        "all indexed locations"
    }
}

fn search_result_key(state: &BrowserState, index: usize) -> Cow<'_, str> {
    if index < state.search.results.len() {
        Cow::Owned(format!("search-result-{index}"))
    } else {
        Cow::Borrowed("missing-search-result")
    }
}

fn search_result_row(state: &BrowserState, index: usize, dark: bool, compact: bool) -> El {
    let Some(result) = state.search.results.get(index) else {
        return el();
    };
    let kind = if result.is_directory {
        "Folder"
    } else {
        "File"
    };
    let parent = if state.search.is_global {
        Path::new(&result.path)
            .parent()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Unknown location".into())
    } else {
        search_result_parent(state.active_pane_path(), &result.path)
    };
    let mut label = format!("{}, {}, in {}", result.name, kind, parent);
    if let Some(context) = &result.match_context {
        label.push_str(". ");
        label.push_str(context);
    }
    let name = result.name.clone();
    let path = result.path.clone();
    let is_directory = result.is_directory;
    let theme = app_theme(state, dark);
    let mut result_button = col()
        .key(format!("search-result-{index}"))
        .role("button")
        .label(label)
        .focusable(true)
        .w_full()
        .h(if compact {
            shell_chrome::row_height(state) * 2.5
        } else if result.match_context.is_some() {
            shell_chrome::row_height(state) * 1.7
        } else {
            shell_chrome::row_height(state)
        })
        .px(14.0)
        .center_y()
        .fill(theme.bg)
        .on_press(move |state: &mut BrowserState| {
            state.activate_search_result(path.clone(), is_directory);
        });
    let mut details = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            text(name)
                .font(type_::BODY)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text(kind)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .w(if compact { 64.0 } else { 76.0 }),
        );
    if !compact {
        details = details.child(
            text(parent.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .w(220.0)
                .truncate(),
        );
    }
    if compact {
        let mut compact_details = col().w_full().min_w(0.0).gap(2.0).child(details).child(
            text(parent)
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .single_line()
                .w_full()
                .truncate(),
        );
        if let Some(context) = &result.match_context {
            compact_details = compact_details.child(
                text(context.clone())
                    .key(format!("search-context-{index}"))
                    .label(context.clone())
                    .font(shell_chrome::small_style(state))
                    .color(theme.text_secondary)
                    .single_line()
                    .w_full()
                    .truncate(),
            );
        }
        result_button = result_button.child(compact_details);
    } else {
        result_button = result_button.child(details);
    }
    if !compact && let Some(context) = &result.match_context {
        result_button = result_button.child(
            text(context.clone())
                .key(format!("search-context-{index}"))
                .label(context.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .single_line()
                .w_full()
                .truncate(),
        );
    }
    result_button
}

fn search_result_parent(current_path: &str, result_path: &str) -> String {
    let path = std::path::Path::new(result_path);
    let Ok(relative) = path.strip_prefix(current_path) else {
        return "Outside current folder".to_string();
    };
    let Some(parent) = relative.parent() else {
        return "Current folder".to_string();
    };
    if parent.as_os_str().is_empty() {
        return "Current folder".to_string();
    }
    parent
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn theme_picker_panel(state: &BrowserState, theme: &Theme, dark: bool) -> Option<El> {
    if !state.theme_picker_open {
        return None;
    }
    let mut choices = row()
        .key("theme-choices")
        .w_full()
        .h(34.0)
        .gap(6.0)
        .scroll_x();
    for (appearance, label, key) in [
        (AppearanceTheme::Default, "Default", "theme-default"),
        (AppearanceTheme::Dark, "Dark", "theme-dark"),
        (AppearanceTheme::Light, "Light", "theme-light"),
        (AppearanceTheme::Nord, "Nord", "theme-nord"),
        (
            AppearanceTheme::Catppuccin,
            "Catppuccin",
            "theme-catppuccin",
        ),
        (AppearanceTheme::Dracula, "Dracula", "theme-dracula"),
        (AppearanceTheme::Solarized, "Solarized", "theme-solarized"),
        (AppearanceTheme::Github, "GitHub", "theme-github"),
    ] {
        choices = choices.child(theme_choice(state, appearance, label, key, theme, dark));
    }
    choices = choices
        .child(theme_choice(
            state,
            AppearanceTheme::Custom,
            "Custom",
            "theme-custom",
            theme,
            dark,
        ))
        .child(button_with_action(
            "Customize theme",
            "Customize",
            "theme-editor-open",
            false,
            state.theme_editor.open,
            shell_theme_editor::open,
            theme,
            state.settings.reduce_transparency,
        ))
        .child(button(
            "System",
            "theme-system",
            false,
            state.settings.use_system_theme,
            |state| state.use_system_theme(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ));
    let status = theme_status(state, dark);
    Some(
        col()
            .key("theme-panel")
            .w_full()
            .px(12.0)
            .py(8.0)
            .gap(6.0)
            .fill(theme.card)
            .child(
                text("Appearance")
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            )
            .child(choices)
            .child(
                text(status.clone())
                    .key("theme-status")
                    .role("status")
                    .label(status)
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            ),
    )
}

fn theme_choice(
    state: &BrowserState,
    appearance: AppearanceTheme,
    label: &'static str,
    key: &'static str,
    theme: &Theme,
    dark: bool,
) -> El {
    button(
        label,
        key,
        false,
        !state.settings.use_system_theme && state.settings.theme == appearance,
        move |state| state.set_theme(appearance),
        theme,
        state.settings.reduce_transparency,
        dark,
    )
}

fn file_action_panel(state: &BrowserState, theme: &Theme, dark: bool) -> Option<El> {
    if state.destination_picker.open {
        return Some(destination_picker_panel(state, theme, dark));
    }
    if state.duplicates.open {
        return Some(duplicate_finder_panel(state, theme, dark));
    }
    if state.batch_rename.is_some() && !state.action_busy() {
        return batch_rename_panel(state, theme, dark);
    }
    if let Some(name_action) = state.name_action.as_ref() {
        let submit_label = match name_action {
            shell::NameAction::CreateFolder { .. } | shell::NameAction::CreateFile { .. } => {
                "Create"
            }
            shell::NameAction::Rename { .. } => "Rename",
        };
        let input_label = match name_action {
            shell::NameAction::CreateFolder { .. } => "New folder name",
            shell::NameAction::CreateFile { .. } => "New file name",
            shell::NameAction::Rename { .. } => "New item name",
        };
        let input = text_input(&state.name_input, type_::BODY)
            .key("file-action-name")
            .label(input_label)
            .single_line()
            .disabled(state.action_busy())
            .grow(1.0)
            .min_w(0.0)
            .color(theme.text)
            .on_edit(|state: &mut BrowserState| &mut state.name_input)
            .on_submit(|state: &mut BrowserState, _| state.submit_name_action())
            .on_input_key(|state: &mut BrowserState, event: &KeyEvent, _tx: &mut Tx| {
                // The field would otherwise treat Escape as a blur and leave the panel open.
                if event.key != Key::Escape {
                    return false;
                }
                state.cancel_name_action();
                true
            });
        return Some(
            row()
                .key("file-name-panel")
                .w_full()
                .h(46.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .fill(theme.card)
                .child(input)
                .child(button(
                    submit_label,
                    "file-action-submit",
                    state.action_busy(),
                    false,
                    |state| state.submit_name_action(),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                ))
                .child(button(
                    "Cancel",
                    "file-action-cancel",
                    state.action_busy(),
                    false,
                    |state| state.cancel_name_action(),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                )),
        );
    }
    if let Some(prompt) = state.conflict_prompt.as_ref() {
        let label = format!(
            "{} already exists. Replace it with undo support, keep both by renaming the incoming item, or cancel.",
            prompt.item_name
        );
        return Some(
            row()
                .key("file-conflict-panel")
                .role("alert")
                .label(label.clone())
                .w_full()
                .h(46.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .fill(theme.card)
                .child(
                    text(label)
                        .font(type_::LABEL)
                        .color(theme.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(button(
                    "Replace",
                    "conflict-overwrite",
                    state.action_busy(),
                    false,
                    |state| state.resolve_conflict("overwrite"),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                ))
                .child(button(
                    "Keep both",
                    "conflict-rename",
                    state.action_busy(),
                    false,
                    |state| state.resolve_conflict("rename"),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                ))
                .child(button(
                    "Cancel",
                    "conflict-cancel",
                    state.action_busy(),
                    false,
                    |state| state.cancel_conflict(),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                )),
        );
    }
    if state.recovery_open {
        return Some(recovery_panel(state, theme, dark));
    }
    if state.archive.open {
        return Some(archive_panel(state, theme, dark));
    }
    if state.properties.open {
        return Some(properties_panel(state, theme, dark));
    }
    None
}

fn destination_picker_panel(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let picker = &state.destination_picker;
    let browse_only = picker.browse_only;
    let archive_parent = picker.archive_parent;
    let verb = match picker.mode {
        TransferMode::Move => "Moving",
        TransferMode::Copy => "Copying",
    };
    let pane = match picker.source_pane {
        ActivePane::Left => "Left pane",
        ActivePane::Right => "Right pane",
    };
    let source_names = picker
        .sources
        .iter()
        .take(2)
        .map(|path| {
            Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone())
        })
        .collect::<Vec<_>>();
    let source_names = if picker.sources.len() > 2 {
        format!(
            "{}, and {} more",
            source_names.join(", "),
            picker.sources.len() - 2
        )
    } else {
        source_names.join(", ")
    };
    let count_label = if picker.sources.len() == 1 {
        "item"
    } else {
        "items"
    };
    let source_summary = format!(
        "{verb} {} {count_label} from {pane}: {source_names}",
        picker.sources.len()
    );
    let mut panel = col()
        .key("destination-picker")
        .role("dialog")
        .label(if archive_parent {
            "Choose extraction parent folder".to_owned()
        } else if browse_only {
            "Browse to a folder".to_owned()
        } else {
            format!("Choose a destination for {verb} items")
        })
        .focus_group()
        .w_full()
        .gap(5.0)
        .px(12.0)
        .py(8.0)
        .glass(state, theme.card, Glass::Modal);
    if !browse_only && !archive_parent {
        panel = panel.child(
            text(source_summary.clone())
                .key("destination-picker-source")
                .role("status")
                .label(source_summary)
                .font(type_::LABEL)
                .color(theme.text)
                .single_line()
                .truncate(),
        );
    }
    panel = panel.child(
        text(picker.current_path.clone())
            .key("destination-picker-path")
            .label(picker.current_path.clone())
            .font(type_::LABEL)
            .color(theme.text_secondary)
            .single_line()
            .truncate(),
    );

    if let Some(destination) = picker.destination.as_ref() {
        let label = if archive_parent {
            format!("Extraction parent: {destination}")
        } else if browse_only {
            format!("Folder: {destination}")
        } else {
            format!("Destination: {destination}")
        };
        panel = panel.child(
            text(label.clone())
                .key("destination-picker-selected")
                .role("status")
                .label(label)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .single_line()
                .truncate(),
        );
    }

    panel = panel.child(
        row()
            .key("destination-picker-navigation")
            .w_full()
            .h(32.0)
            .gap(6.0)
            .center_y()
            .child(button(
                "Up",
                "destination-picker-up",
                Path::new(&picker.current_path)
                    .parent()
                    .is_none_or(|parent| parent == Path::new(&picker.current_path)),
                false,
                |state| state.navigate_destination_parent(),
                theme,
                state.settings.reduce_transparency,
                dark,
            ))
            .child(button(
                if archive_parent {
                    "Select Parent Folder"
                } else {
                    "Use This Folder"
                },
                "destination-picker-use-current",
                picker.loading || picker.error.is_some(),
                false,
                |state| state.select_current_destination_folder(),
                theme,
                state.settings.reduce_transparency,
                dark,
            )),
    );

    let mut folders = col()
        .key("destination-picker-folders")
        .role("list")
        .label("Destination folders")
        .w_full()
        .h(112.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if picker.loading {
        folders = folders.child(
            text("Loading folders…")
                .key("destination-picker-loading")
                .role("status")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    } else if let Some(error) = picker.error.as_ref() {
        folders = folders.child(
            text(error.clone())
                .key("destination-picker-error")
                .role("alert")
                .label(error.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    } else if picker.items.is_empty() {
        folders = folders.child(
            text("No folders in this location")
                .key("destination-picker-empty")
                .role("status")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    } else {
        for (index, item) in picker.items.iter().enumerate() {
            let folder_path = item.path.clone();
            let selected = picker.destination.as_deref() == Some(folder_path.as_str());
            let fill = if selected { theme.indicator } else { theme.bg };
            let foreground = if selected { theme.knob } else { theme.text };
            let name = item.name.clone();
            let label = format!("{name}, Folder");
            folders = folders.child(
                row()
                    .key(format!("destination-picker-folder-{index}"))
                    .role("option")
                    .label(label)
                    .focusable(true)
                    .focus_selected(selected)
                    .w_full()
                    .h(28.0)
                    .px(10.0)
                    .center_y()
                    .fill(fill)
                    .on_press({
                        let folder_path = folder_path.clone();
                        move |state: &mut BrowserState| {
                            state.select_destination_folder(folder_path.clone())
                        }
                    })
                    .on_double_press_tx(move |state: &mut BrowserState, _| {
                        state.navigate_destination_folder(folder_path.clone())
                    })
                    .child(text(name).font(type_::LABEL).color(foreground)),
            );
        }
    }
    panel = panel.child(folders);

    if !browse_only
        && !archive_parent
        && picker.destination.as_deref().is_some_and(|destination| {
            destination_is_invalid_for_sources(&picker.sources, destination)
        })
    {
        panel = panel.child(
            text("Choose a different folder than the source folder.")
                .key("destination-picker-invalid")
                .role("alert")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }

    let mut footer = row()
        .key("destination-picker-controls")
        .w_full()
        .h(34.0)
        .gap(6.0)
        .center_y()
        .child(button(
            "Clear destination",
            "destination-picker-clear",
            picker.destination.is_none(),
            false,
            |state| state.clear_destination_folder(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ))
        .child(button_with_action(
            "Cancel",
            "Cancel",
            "destination-picker-cancel",
            false,
            false,
            |state, tx| state.cancel_destination_picker(tx),
            theme,
            state.settings.reduce_transparency,
        ))
        .child(button_with_action(
            if archive_parent {
                "Use Parent Folder"
            } else if browse_only {
                "Open Folder"
            } else {
                picker.mode.label()
            },
            if archive_parent {
                "Use Parent Folder"
            } else if browse_only {
                "Open Folder"
            } else {
                picker.mode.label()
            },
            "destination-picker-confirm",
            !picker.can_confirm()
                || (!browse_only && !archive_parent && transfer_enqueue_blocked(state)),
            false,
            |state, tx| state.confirm_destination_picker(tx),
            theme,
            state.settings.reduce_transparency,
        ));
    if picker.destination.is_none() {
        footer = footer.child(
            text(if archive_parent {
                "Choose an extraction parent folder"
            } else if browse_only {
                "Choose a folder"
            } else {
                "Choose a destination folder"
            })
            .key("destination-picker-no-selection")
            .font(type_::LABEL)
            .color(theme.text_secondary)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
        );
    }
    panel.child(footer)
}

fn duplicate_finder_panel(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let scope = if state.duplicates.applied_include_hidden {
        "hidden files included"
    } else {
        "hidden files excluded"
    };
    let title = format!(
        "Duplicate files · minimum {} MB · {scope} · {}",
        state.duplicates.applied_minimum_size_mb, state.current_path
    );
    let controls_busy = state.duplicates.action_busy();
    let mut controls = row()
        .key("duplicate-finder-controls")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .center_y();
    if state.duplicates.loading {
        controls = controls.child(button(
            "Cancel Scan",
            "duplicate-cancel",
            state.duplicates.cancel_requested,
            false,
            |state| state.cancel_duplicate_scan(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ));
    } else {
        controls = controls.child(button(
            "Rescan",
            "duplicate-rescan",
            controls_busy,
            false,
            |state| state.rescan_duplicates(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ));
    }
    controls = controls.child(button(
        "Close",
        "duplicate-close",
        controls_busy,
        false,
        |state| state.close_duplicate_finder(),
        theme,
        state.settings.reduce_transparency,
        dark,
    ));

    let include_hidden = state.duplicates.include_hidden_input;
    let include_hidden_control =
        el().key("duplicate-include-hidden")
            .role("checkbox")
            .label("Include hidden files")
            .description("Applied when you scan for duplicates.")
            .focusable(true)
            .disabled(controls_busy)
            .checked(include_hidden)
            .h(30.0)
            .px(8.0)
            .radius(tok::radius::MD)
            .center_y()
            .fill(if include_hidden {
                theme.indicator
            } else {
                theme.control_off
            })
            .border(1.0, theme.card_border)
            .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
                state.toggle_duplicate_include_hidden();
                tx.focus("duplicate-include-hidden", true);
            })
            .child(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text(if include_hidden { "✓" } else { " " })
                            .font(type_::LABEL)
                            .color(if include_hidden {
                                theme.knob
                            } else {
                                theme.text
                            }),
                    )
                    .child(text("Include hidden files").font(type_::LABEL).color(
                        if controls_busy {
                            theme.text_secondary
                        } else {
                            theme.text
                        },
                    )),
            );
    let scan_options = row()
        .key("duplicate-scan-options")
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            row()
                .key("duplicate-minimum-size-control")
                .gap(6.0)
                .center_y()
                .child(
                    text("Minimum size (MB)")
                        .font(type_::LABEL)
                        .color(theme.text),
                )
                .child(
                    text_input(&state.duplicates.minimum_size_mb_input, type_::BODY)
                        .key("duplicate-minimum-size-mb")
                        .label("Minimum size (MB)")
                        .description("Applied when you scan for duplicates.")
                        .single_line()
                        .w(96.0)
                        .h(30.0)
                        .min_w(0.0)
                        .color(theme.text)
                        .placeholder("1", theme.text_secondary)
                        .disabled(controls_busy)
                        .on_edit(|state: &mut BrowserState| {
                            &mut state.duplicates.minimum_size_mb_input
                        })
                        .on_submit(|state: &mut BrowserState, _| state.rescan_duplicates()),
                ),
        )
        .child(include_hidden_control);

    let groups = &state.duplicates.groups;
    let selected_group_count = state
        .duplicates
        .selected_group_indices
        .iter()
        .filter(|&&index| index < groups.len())
        .count();
    let total_duplicate_file_count = groups.iter().fold(0usize, |total, group| {
        total.saturating_add(group.paths.len().saturating_sub(1))
    });
    let selected_duplicate_file_count = state.duplicates.selected_duplicate_file_count();
    let total_reclaimable_bytes = groups.iter().fold(0u64, |total, group| {
        let duplicate_count = group.paths.len().saturating_sub(1) as u64;
        total.saturating_add(group.size.saturating_mul(duplicate_count))
    });
    let selected_reclaimable_bytes = state.duplicates.selected_reclaimable_bytes();
    let summary = if groups.is_empty() {
        "Run a scan to see duplicate groups.".to_owned()
    } else {
        format!(
            "{selected_group_count}/{} groups selected · {selected_duplicate_file_count}/{total_duplicate_file_count} duplicate files · {} selected reclaim ({} total)",
            groups.len(),
            format_duplicate_size(selected_reclaimable_bytes),
            format_duplicate_size(total_reclaimable_bytes),
        )
    };
    let selection_actions_disabled = controls_busy || groups.is_empty();
    let export_disabled = controls_busy || selected_group_count == 0;
    let trash_disabled = controls_busy || selected_duplicate_file_count == 0;
    let mut selection_controls = row()
        .key("duplicate-selection-controls")
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .center_y()
        .child(button(
            "Select All",
            "duplicate-select-all",
            selection_actions_disabled,
            false,
            |state| state.select_all_duplicate_groups(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ))
        .child(button(
            "Select None",
            "duplicate-select-none",
            selection_actions_disabled,
            false,
            |state| state.clear_duplicate_group_selection(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ))
        .child(button(
            "Export Report",
            "duplicate-export",
            export_disabled,
            false,
            |state| state.copy_duplicate_report(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ))
        .child(button(
            "Move to Trash",
            "duplicate-trash",
            trash_disabled,
            false,
            |state| state.begin_trash_selected_duplicates(),
            theme,
            state.settings.reduce_transparency,
            dark,
        ));
    if state.settings.large_text {
        selection_controls = selection_controls.gap(8.0);
    }

    let mut panel = col()
        .key("duplicate-finder-panel")
        .role("region")
        .label(title.clone())
        .w_full()
        .h(if state.settings.large_text {
            384.0
        } else {
            336.0
        })
        .px(12.0)
        .py(8.0)
        .gap(6.0)
        .fill(theme.card)
        .child(
            col()
                .key("duplicate-finder-header")
                .w_full()
                .gap(4.0)
                .child(
                    text(title)
                        .key("duplicate-finder-title")
                        .font(type_::LABEL)
                        .color(theme.text)
                        .single_line()
                        .truncate(),
                )
                .child(controls),
        )
        .child(scan_options)
        .child(
            text(state.duplicates.status.clone())
                .key("duplicate-status")
                .role("status")
                .label(state.duplicates.status.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .wrap(),
        )
        .child(
            text(summary.clone())
                .key("duplicate-summary")
                .role("status")
                .label(summary)
                .font(type_::LABEL)
                .color(theme.text)
                .wrap(),
        );

    if let Some(error) = state.duplicates.error.as_ref() {
        panel = panel.child(
            text(error.clone())
                .key("duplicate-error")
                .role("alert")
                .label(error.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .wrap(),
        );
    }
    panel = panel.child(selection_controls);
    if let Some(report) = state.duplicates.last_report.as_ref() {
        panel = panel.child(
            text("Duplicate report copied")
                .key("duplicate-report-preview")
                .role("text")
                .label(report.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    if state.duplicates.groups.is_empty() {
        if !state.duplicates.loading && state.duplicates.error.is_none() {
            let empty = if state.duplicates.partial {
                "No duplicates found in the scanned portion of this folder."
            } else {
                "No duplicate files found in this folder."
            };
            panel = panel.child(
                text(empty)
                    .key("duplicate-empty")
                    .role("status")
                    .label(empty)
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            );
        }
        return panel;
    }

    let rows = col()
        .key("duplicate-rows")
        .role("list")
        .label("Matching duplicate files")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .key("duplicate-row-content")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_version(state.duplicates.version())
                .virtual_rows(
                    state.duplicates.rows.len(),
                    if state.settings.large_text {
                        50.0
                    } else {
                        42.0
                    },
                    duplicate_row_key,
                    move |state: &BrowserState, index| duplicate_row(state, index, dark),
                ),
        );
    panel.child(rows)
}

fn duplicate_trash_confirmation_panel(state: &BrowserState, theme: &Theme) -> El {
    let message = state
        .duplicates
        .trash_confirmation_message()
        .unwrap_or_else(|| "Move the selected duplicate files to Trash/Recycle Bin?".to_owned());
    row()
        .key("duplicate-trash-confirm-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .glass(
            state,
            wash(theme.bg, 0.72, theme.bg, state.settings.reduce_transparency),
            Glass::Scrim,
        )
        .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
            state.cancel_trash_selected_duplicates();
            tx.focus("duplicate-trash", true);
        })
        .child(
            col()
                .key("duplicate-trash-confirm")
                .role("dialog")
                .label("Move duplicate files to Trash?")
                .w_full()
                .max_w(520.0)
                .px(16.0)
                .py(14.0)
                .gap(12.0)
                .glass(state, theme.card, Glass::Modal)
                .border(1.0, theme.card_border)
                .radius(tok::radius::MD)
                .child(
                    text("Move duplicate files to Trash?")
                        .key("duplicate-trash-confirm-title")
                        .role("heading")
                        .label("Move duplicate files to Trash?")
                        .font(type_::TITLE)
                        .color(theme.text),
                )
                .child(
                    text(message.clone())
                        .key("duplicate-trash-confirm-message")
                        .role("status")
                        .label(message)
                        .font(type_::BODY)
                        .color(theme.text_secondary)
                        .wrap(),
                )
                .child(
                    row()
                        .key("duplicate-trash-confirm-actions")
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .child(delete_dialog_button(
                            "Cancel",
                            "duplicate-trash-cancel",
                            true,
                            false,
                            theme,
                            |state, tx| {
                                state.cancel_trash_selected_duplicates();
                                tx.focus("duplicate-trash", true);
                            },
                        ))
                        .child(delete_dialog_button(
                            "Move to Trash",
                            "duplicate-trash-confirm-action",
                            false,
                            true,
                            theme,
                            |state, tx| {
                                state.confirm_trash_selected_duplicates();
                                tx.focus_when_shown("duplicate-summary", true);
                            },
                        )),
                ),
        )
}

fn format_duplicate_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".to_owned();
    }
    let mut amount = bytes as f64;
    let mut unit = 0;
    while amount >= 1024.0 && unit + 1 < UNITS.len() {
        amount /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        let amount = format!("{amount:.2}");
        let amount = amount.trim_end_matches('0').trim_end_matches('.');
        format!("{amount} {}", UNITS[unit])
    }
}

fn preview_file_info(state: &BrowserState, theme: &Theme) -> El {
    let mut details = col()
        .key("preview-file-info")
        .role("group")
        .label("File details")
        .w_full()
        .gap(4.0)
        .py(6.0);
    let Some(item) = state
        .pane_items(state.preview.owner_pane())
        .iter()
        .find(|item| item.path == state.preview.file_path)
    else {
        return details;
    };
    let mut fields = vec![
        ("preview-info-name", format!("Name: {}", item.name)),
        ("preview-info-type", "Type: File".to_owned()),
        (
            "preview-info-size",
            format!("Size: {}", crate::model::human_size(item.size)),
        ),
        ("preview-info-location", format!("Location: {}", item.path)),
    ];
    if item.created > 0.0 {
        fields.push((
            "preview-info-created",
            format!(
                "Created: {}",
                shell::format_local_detailed_date(item.created)
            ),
        ));
    }
    fields.push((
        "preview-info-modified",
        format!(
            "Modified: {}",
            shell::format_local_detailed_date(item.modified)
        ),
    ));
    if let Some(accessed) = item.accessed {
        fields.push((
            "preview-info-accessed",
            format!("Accessed: {}", shell::format_local_detailed_date(accessed)),
        ));
    }
    for (key, label) in fields {
        details = details.child(
            text(label.clone())
                .key(key)
                .role("text")
                .label(label)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .w_full()
                .wrap(),
        );
    }
    details
}

fn preview_panel(
    state: &BrowserState,
    theme: &Theme,
    dark: bool,
    cx: &mut Cx<BrowserState>,
    position: PreviewPanelPosition,
    preview_width: f32,
    preview_height: f32,
) -> El {
    let archive_preview = matches!(
        state.preview.kind,
        Some(PreviewKind::Archive | PreviewKind::UnsupportedArchive)
    );
    let file_name = std::path::Path::new(&state.preview.file_path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| state.preview.file_path.clone());
    let title = if state.preview.empty_selection {
        "Preview".to_owned()
    } else {
        format!("Preview · {file_name}")
    };
    let truncation_message = if state.preview.kind == Some(PreviewKind::Markdown) {
        "File exceeds the 100 KiB Markdown preview limit; showing only its beginning."
    } else {
        "File exceeds the 50 KiB preview limit; showing only its beginning."
    };
    let truncation_notice = || {
        text(truncation_message)
            .key("preview-truncated")
            .role("status")
            .label(truncation_message)
            .font(type_::LABEL)
            .color(theme.text_secondary)
    };
    let panel_key = if state.preview.kind == Some(PreviewKind::Image) {
        "image-preview-panel"
    } else {
        "preview-panel"
    };
    let mut header = row()
        .key("preview-header")
        .w_full()
        .h(30.0)
        .gap(8.0)
        .center_y()
        .child(
            text(title.clone())
                .key("preview-title")
                .font(type_::LABEL)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .truncate(),
        );
    if state.preview.kind == Some(PreviewKind::Markdown) {
        let source_view = state.preview.markdown_source_view;
        let first_link_focus_key = state.preview.markdown_first_link_focus_key.clone();
        header = header.child(
            button_with_action(
                if source_view {
                    "Show rendered Markdown"
                } else {
                    "Show Markdown source"
                },
                if source_view { "Rendered" } else { "Source" },
                "preview-source-toggle",
                false,
                source_view,
                |state, _tx| state.preview.toggle_markdown_source_view(),
                theme,
                state.settings.reduce_transparency,
            )
            .on_key(
                move |_: &mut BrowserState, event: &rune::KeyEvent, tx: &mut Tx| {
                    if !source_view
                        && event.key == rune::Key::Down
                        && let Some(key) = &first_link_focus_key
                    {
                        tx.focus(key.clone(), true);
                        return true;
                    }
                    false
                },
            ),
        );
    }
    header = header.child(button(
        "Close Preview",
        "preview-close",
        false,
        false,
        |state| state.close_preview_panel(),
        theme,
        state.settings.reduce_transparency,
        dark,
    ));
    let mut panel = col()
        .key(panel_key)
        .role("region")
        .label(title.clone())
        .px(12.0)
        .py(5.0)
        .gap(4.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(header);
    panel = match position {
        PreviewPanelPosition::Right => panel.w(preview_width).h_full().min_w(180.0).min_h(0.0),
        PreviewPanelPosition::Bottom => panel.w_full().h(preview_height).min_w(0.0).min_h(160.0),
    };

    if state.preview.loading
        && !archive_preview
        && state.preview.kind != Some(PreviewKind::Pdf)
        && !matches!(
            state.preview.kind,
            Some(PreviewKind::Audio | PreviewKind::Video)
        )
    {
        return panel.child(
            text(state.preview.status.clone())
                .key("preview-state")
                .role("status")
                .label(state.preview.status.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    if state.preview.unsupported && !archive_preview {
        return panel.child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    text(state.preview.status.clone())
                        .key("preview-unsupported")
                        .role("status")
                        .label(state.preview.status.clone())
                        .font(type_::BODY)
                        .color(theme.text),
                )
                .child(preview_file_info(state, theme)),
        );
    }
    if let Some(error) = state.preview.error.as_ref().filter(|_| {
        !archive_preview
            && state.preview.kind != Some(PreviewKind::Pdf)
            && !matches!(
                state.preview.kind,
                Some(PreviewKind::Audio | PreviewKind::Video)
            )
    }) {
        return panel
            .child(
                text(state.preview.status.clone())
                    .key("preview-state")
                    .role("status")
                    .label(state.preview.status.clone())
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            )
            .child(
                text(error.clone())
                    .key("preview-error")
                    .role("alert")
                    .label(error.clone())
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            );
    }

    if state.preview.empty_selection {
        return panel.child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .gap(6.0)
                .child(rune::icon(&FILE_MARK, 40.0).color(theme.text_secondary))
                .child(
                    text(state.preview.status.clone())
                        .key("preview-empty-selection")
                        .role("status")
                        .label(state.preview.status.clone())
                        .font(type_::BODY)
                        .color(theme.text),
                )
                .child(
                    text("Press Space for quick look")
                        .key("preview-empty-shortcut")
                        .role("text")
                        .label("Press Space for quick look")
                        .font(type_::LABEL)
                        .color(theme.text_secondary),
                ),
        );
    }

    if archive_preview {
        return panel.child(archive_preview::content(state, theme));
    }

    if matches!(
        state.preview.kind,
        Some(PreviewKind::Audio | PreviewKind::Video)
    ) {
        return panel.child(media_player::view(
            &state.preview,
            media_player::MediaSurface::Preview,
            "preview",
            154.0,
            theme,
        ));
    }

    if state.preview.kind == Some(PreviewKind::Pdf) {
        let shell_size = cx.layout_size("browser-shell").unwrap_or([1120.0, 760.0]);
        let fallback_viewport = match position {
            PreviewPanelPosition::Right => [
                (preview_width - 48.0).max(1.0),
                (shell_size[1] - 180.0).max(1.0),
            ],
            PreviewPanelPosition::Bottom => [
                (shell_size[0] - 48.0).max(1.0),
                (preview_height - 100.0).max(1.0),
            ],
        };
        let viewport_size = cx
            .layout_size("preview-pdf-viewport")
            .unwrap_or(fallback_viewport);
        let target = state.preview.file_path.clone();
        return panel
            .child(pdf_viewer::view(
                state,
                theme,
                pdf_viewer::Surface::Preview,
                viewport_size,
            ))
            .child(button(
                "Open in Default App",
                "preview-pdf-open-default",
                state.action_busy(),
                false,
                move |state| state.open_preview_document(&target),
                theme,
                state.settings.reduce_transparency,
                dark,
            ));
    }

    panel = panel.child(
        text(state.preview.status.clone())
            .key("preview-state")
            .role("status")
            .label(state.preview.status.clone())
            .font(type_::LABEL)
            .color(theme.text_secondary),
    );
    if state.preview.kind == Some(PreviewKind::Image) {
        let Some([width, height]) = state.preview.image_preview.dimensions() else {
            return panel;
        };
        let Some(pixels) = state.preview.image_preview.pixels() else {
            return panel;
        };
        let dimensions = format!("{width} × {height} px");
        return panel
            .child(
                text(dimensions.clone())
                    .key("image-preview-dimensions")
                    .role("text")
                    .label(dimensions)
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            )
            .child(
                col()
                    .key("image-preview-frame")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .center()
                    .child(
                        el().key("image-preview-canvas")
                            .role("img")
                            .label(file_name)
                            .aspect_fit(width as f32 / height as f32)
                            .pixels_fit(pixels, rune::SurfaceFit::Fit),
                    ),
            );
    }
    if state.preview.kind == Some(PreviewKind::Markdown) && !state.preview.markdown_source_view {
        let mut markdown_body = col().w_full().grow(1.0).min_h(0.0);
        if state.preview.truncated {
            markdown_body = markdown_body.child(truncation_notice());
        }
        markdown_body = markdown_body.child(
            col()
                .key("preview-rendered-content-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(crate::shell_preview::markdown::render_preview(
                    &state.preview.content,
                    crate::shell_preview::markdown::MarkdownColors {
                        text: theme.text,
                        secondary: theme.text_secondary,
                        accent: theme.indicator,
                        card: theme.card,
                        separator: theme.separator,
                    },
                ))
                .child(preview_file_info(state, theme)),
        );
        return panel.child(markdown_body);
    }
    if state.preview.truncated {
        panel = panel.child(truncation_notice());
    }
    panel.child(
        col()
            .key("preview-content-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(crate::shell_preview::syntax::source_text(
                &state.preview.content,
                &state.preview.file_path,
                state.settings.enable_syntax_highlighting,
                "preview-content",
                theme,
            ))
            .child(preview_file_info(state, theme)),
    )
}

fn duplicate_row_key(state: &BrowserState, index: usize) -> Cow<'_, str> {
    match state.duplicates.rows.get(index).copied() {
        Some(DuplicateRow::Group(group_index)) => {
            Cow::Owned(format!("duplicate-group-{group_index}"))
        }
        Some(DuplicateRow::Item(group_index, path_index)) => {
            Cow::Owned(format!("duplicate-item-{group_index}-{path_index}"))
        }
        None => Cow::Borrowed("missing-duplicate-row"),
    }
}

fn duplicate_row(state: &BrowserState, index: usize, dark: bool) -> El {
    let Some(duplicate_row) = state.duplicates.rows.get(index).copied() else {
        return el();
    };
    let theme = app_theme(state, dark);
    match duplicate_row {
        DuplicateRow::Group(group_index) => {
            let Some(group) = state.duplicates.groups.get(group_index) else {
                return el();
            };
            let selected = state
                .duplicates
                .selected_group_indices
                .contains(&group_index);
            let reclaimable = group
                .size
                .saturating_mul(group.paths.len().saturating_sub(1) as u64);
            let label = format!(
                "Group {} · {} files · {} each · Reclaim {}",
                group_index + 1,
                group.paths.len(),
                format_duplicate_size(group.size),
                format_duplicate_size(reclaimable),
            );
            let toggle_key = format!("duplicate-group-toggle-{group_index}");
            let toggle_focus_key = toggle_key.clone();
            let toggle = el()
                .key(toggle_key)
                .role("checkbox")
                .label(format!("Select {label}"))
                .focusable(true)
                .disabled(state.duplicates.action_busy())
                .checked(selected)
                .w(26.0)
                .h(26.0)
                .center()
                .radius(tok::radius::SM)
                .fill(if selected {
                    theme.indicator
                } else {
                    theme.control_off
                })
                .border(1.0, theme.card_border)
                .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
                    state.toggle_duplicate_group(group_index);
                    tx.focus(&toggle_focus_key, true);
                })
                .child(
                    text(if selected { "✓" } else { " " })
                        .font(type_::LABEL)
                        .color(if selected { theme.knob } else { theme.text }),
                );
            row()
                .key(format!("duplicate-group-{group_index}"))
                .role("group")
                .label(label.clone())
                .w_full()
                .h(if state.settings.large_text {
                    50.0
                } else {
                    42.0
                })
                .px(8.0)
                .gap(8.0)
                .center_y()
                .fill(theme.bg)
                .child(toggle)
                .child(
                    text(label.clone())
                        .key(format!("duplicate-group-summary-{group_index}"))
                        .role("text")
                        .label(label)
                        .font(type_::LABEL)
                        .color(theme.text)
                        .single_line()
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
        }
        DuplicateRow::Item(group_index, path_index) => {
            let Some(group) = state.duplicates.groups.get(group_index) else {
                return el();
            };
            let Some(path) = group.paths.get(path_index) else {
                return el();
            };
            let path = path.clone();
            let file_name = std::path::Path::new(&path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone());
            let role = if path_index == 0 { "Keep" } else { "Duplicate" };
            let role_key = format!("duplicate-role-{group_index}-{path_index}");
            let item_label = format!("{role} · {path} · {}", format_duplicate_size(group.size));
            let parent_label = format!("Open folder containing {file_name}");
            let parent_path = path.clone();
            row()
                .key(format!("duplicate-item-{group_index}-{path_index}"))
                .role("listitem")
                .label(item_label.clone())
                .w_full()
                .h(if state.settings.large_text {
                    50.0
                } else {
                    42.0
                })
                .px(8.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(role)
                        .key(role_key)
                        .role("text")
                        .label(role)
                        .font(type_::LABEL)
                        .color(if path_index == 0 {
                            theme.indicator
                        } else {
                            theme.text_secondary
                        })
                        .w(68.0),
                )
                .child(
                    text(path.clone())
                        .key(format!("duplicate-path-{group_index}-{path_index}"))
                        .role("text")
                        .label(item_label)
                        .font(type_::LABEL)
                        .color(theme.text_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                )
                .child(
                    el().key(format!("duplicate-parent-{group_index}-{path_index}"))
                        .role("button")
                        .label(parent_label.clone())
                        .focusable(true)
                        .disabled(state.duplicates.action_busy())
                        .h(if state.settings.large_text {
                            36.0
                        } else {
                            30.0
                        })
                        .w(88.0)
                        .px(8.0)
                        .radius(tok::radius::MD)
                        .center()
                        .fill(theme.control_off)
                        .on_press(move |state: &mut BrowserState| {
                            state.navigate_duplicate_parent(parent_path.clone());
                        })
                        .child(text("Open Folder").font(type_::LABEL).color(theme.text)),
                )
        }
    }
}

fn batch_rename_panel(state: &BrowserState, theme: &Theme, dark: bool) -> Option<El> {
    let batch = state.batch_rename.as_ref()?;
    let validation_error = batch.validation_error();
    let mut rows = col()
        .key("batch-rename-rows")
        .role("list")
        .label("Selected items to rename")
        .w_full()
        .h(202.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    for (index, entry) in batch.entries.iter().enumerate() {
        let input = text_input(&entry.new_name, type_::BODY)
            .key(format!("batch-rename-name-{index}"))
            .label(format!("New name for {}", entry.old_name))
            .single_line()
            .grow(1.0)
            .min_w(120.0)
            .color(theme.text)
            .on_edit(move |state: &mut BrowserState| {
                &mut state
                    .batch_rename
                    .as_mut()
                    .expect("batch rename panel owns its inputs")
                    .entries[index]
                    .new_name
            })
            .on_input_change(move |state: &mut BrowserState, _tx: &mut Tx| {
                if let Some(batch) = state.batch_rename.as_mut() {
                    batch.mark_entry_manually_edited(index);
                }
            });
        let preview = format!("{} → {}", entry.old_name, entry.new_name.text.trim());
        rows = rows.child(
            row()
                .key(format!("batch-rename-row-{index}"))
                .w_full()
                .h(34.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(entry.old_name.clone())
                        .key(format!("batch-rename-original-{index}"))
                        .label(format!("Original name: {}", entry.old_name))
                        .font(type_::LABEL)
                        .color(theme.text_secondary)
                        .w(170.0)
                        .single_line()
                        .truncate(),
                )
                .child(input)
                .child(
                    text(preview.clone())
                        .key(format!("batch-rename-preview-{index}"))
                        .label(preview)
                        .font(type_::LABEL)
                        .color(theme.text_secondary)
                        .w(250.0)
                        .single_line()
                        .truncate(),
                ),
        );
    }

    let mode_controls = row()
        .key("batch-rename-mode-controls")
        .w_full()
        .h(34.0)
        .gap(6.0)
        .center_y()
        .child(button(
            "Find and replace",
            "batch-rename-mode-literal",
            false,
            batch.mode == crate::shell_batch_rename::BatchRenameMode::FindReplace,
            |state| {
                if let Some(batch) = state.batch_rename.as_mut() {
                    batch.set_mode(crate::shell_batch_rename::BatchRenameMode::FindReplace);
                }
            },
            theme,
            state.settings.reduce_transparency,
            dark,
        ))
        .child(button(
            "Sequential",
            "batch-rename-mode-sequential",
            false,
            batch.mode == crate::shell_batch_rename::BatchRenameMode::Sequential,
            |state| {
                if let Some(batch) = state.batch_rename.as_mut() {
                    batch.set_mode(crate::shell_batch_rename::BatchRenameMode::Sequential);
                }
            },
            theme,
            state.settings.reduce_transparency,
            dark,
        ))
        .child(button(
            "Change extension",
            "batch-rename-mode-extension",
            false,
            batch.mode == crate::shell_batch_rename::BatchRenameMode::Extension,
            |state| {
                if let Some(batch) = state.batch_rename.as_mut() {
                    batch.set_mode(crate::shell_batch_rename::BatchRenameMode::Extension);
                }
            },
            theme,
            state.settings.reduce_transparency,
            dark,
        ));

    let mut mode_fields = row()
        .key("batch-rename-mode-fields")
        .w_full()
        .h(34.0)
        .gap(8.0)
        .center_y();
    match batch.mode {
        crate::shell_batch_rename::BatchRenameMode::FindReplace => {
            mode_fields = mode_fields
                .child(
                    text_input(&batch.find_pattern, type_::BODY)
                        .key("batch-rename-find")
                        .label("Find text or regular expression")
                        .single_line()
                        .grow(1.0)
                        .min_w(140.0)
                        .color(theme.text)
                        .on_edit(|state: &mut BrowserState| {
                            &mut state
                                .batch_rename
                                .as_mut()
                                .expect("batch rename panel owns its rule fields")
                                .find_pattern
                        }),
                )
                .child(
                    text_input(&batch.replacement, type_::BODY)
                        .key("batch-rename-replace")
                        .label("Replace with")
                        .single_line()
                        .grow(1.0)
                        .min_w(140.0)
                        .color(theme.text)
                        .on_edit(|state: &mut BrowserState| {
                            &mut state
                                .batch_rename
                                .as_mut()
                                .expect("batch rename panel owns its rule fields")
                                .replacement
                        }),
                )
                .child(button(
                    "Regex replacement",
                    "batch-rename-regex",
                    false,
                    batch.use_regex,
                    |state| {
                        if let Some(batch) = state.batch_rename.as_mut() {
                            batch.toggle_regex();
                        }
                    },
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                ));
        }
        crate::shell_batch_rename::BatchRenameMode::Sequential => {
            mode_fields = mode_fields
                .child(
                    text_input(&batch.sequential_pattern, type_::BODY)
                        .key("batch-rename-pattern")
                        .label("Sequential filename pattern; use {N} for the number")
                        .single_line()
                        .grow(1.0)
                        .min_w(200.0)
                        .color(theme.text)
                        .on_edit(|state: &mut BrowserState| {
                            &mut state
                                .batch_rename
                                .as_mut()
                                .expect("batch rename panel owns its rule fields")
                                .sequential_pattern
                        }),
                )
                .child(
                    text_input(&batch.sequential_start, type_::BODY)
                        .key("batch-rename-start")
                        .label("Starting number")
                        .single_line()
                        .w(110.0)
                        .color(theme.text)
                        .on_edit(|state: &mut BrowserState| {
                            &mut state
                                .batch_rename
                                .as_mut()
                                .expect("batch rename panel owns its rule fields")
                                .sequential_start
                        }),
                );
        }
        crate::shell_batch_rename::BatchRenameMode::Extension => {
            mode_fields = mode_fields.child(
                text_input(&batch.new_extension, type_::BODY)
                    .key("batch-rename-extension")
                    .label("New extension")
                    .single_line()
                    .grow(1.0)
                    .min_w(180.0)
                    .color(theme.text)
                    .on_edit(|state: &mut BrowserState| {
                        &mut state
                            .batch_rename
                            .as_mut()
                            .expect("batch rename panel owns its rule fields")
                            .new_extension
                    }),
            );
        }
    }
    mode_fields = mode_fields.child(button(
        "Preview names",
        "batch-rename-preview-rules",
        false,
        false,
        |state| {
            if let Some(batch) = state.batch_rename.as_mut() {
                batch.preview_rules();
            }
        },
        theme,
        state.settings.reduce_transparency,
        dark,
    ));

    let mut panel = col()
        .key("batch-rename-panel")
        .role("region")
        .label(format!(
            "Batch rename {} sibling items",
            batch.entries.len()
        ))
        .w_full()
        .h(370.0)
        .px(12.0)
        .py(6.0)
        .gap(5.0)
        .fill(theme.card)
        .child(
            text(format!(
                "Batch rename {} sibling items",
                batch.entries.len()
            ))
            .key("batch-rename-title")
            .font(type_::LABEL)
            .color(theme.text),
        )
        .child(mode_controls)
        .child(mode_fields)
        .child(rows);
    if let Some(error) = validation_error.as_ref() {
        panel = panel.child(
            text(error.clone())
                .key("batch-rename-error")
                .role("status")
                .label(error.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    Some(
        panel.child(
            row()
                .key("batch-rename-controls")
                .w_full()
                .h(34.0)
                .gap(8.0)
                .center_y()
                .child(button(
                    "Apply Renames",
                    "batch-rename-submit",
                    state.action_busy() || validation_error.is_some(),
                    false,
                    |state| state.submit_batch_rename(),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                ))
                .child(button(
                    "Cancel",
                    "batch-rename-cancel",
                    state.action_busy(),
                    false,
                    |state| state.cancel_batch_rename(),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                )),
        ),
    )
}

fn properties_panel(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let title = state
        .properties
        .item
        .as_ref()
        .map(|item| format!("Properties for {}", item.name))
        .unwrap_or_else(|| format!("Properties for {}", state.properties.item_path));
    let properties_surface = state.permission_editor.surface
        == Some(crate::shell_permissions::PermissionSurface::Properties);
    let security_open = properties_surface && state.permission_editor.permissions_expanded;
    let mut header = row()
        .key("properties-header")
        .w_full()
        .h(30.0)
        .center_y()
        .gap(8.0)
        .child(
            text(
                state
                    .properties
                    .item
                    .as_ref()
                    .map_or("Item properties".to_owned(), |item| item.name.clone()),
            )
            .key("property-name")
            .font(type_::LABEL)
            .color(theme.text)
            .grow(1.0)
            .min_w(0.0)
            .single_line()
            .truncate(),
        );
    if state.properties.item.is_some() && properties_surface {
        header = header.child(
            el().key("property-security-open")
                .role("button")
                .label(if security_open {
                    "Show general properties"
                } else {
                    "Show security properties"
                })
                .focusable(true)
                .checked(security_open)
                .h(28.0)
                .px(8.0)
                .center()
                .radius(tok::radius::MD)
                .fill(if security_open {
                    theme.indicator
                } else {
                    theme.control_off
                })
                .border(1.0, theme.card_border)
                .on_press(|state: &mut BrowserState| {
                    state.permission_editor.permissions_expanded =
                        !state.permission_editor.permissions_expanded;
                })
                .child(
                    text(if security_open { "General" } else { "Security" })
                        .font(type_::LABEL)
                        .color(if security_open {
                            theme.knob
                        } else {
                            theme.text
                        }),
                ),
        );
    }
    header = header.child(button(
        "Close",
        "property-close",
        false,
        false,
        |state| state.close_properties(),
        theme,
        state.settings.reduce_transparency,
        dark,
    ));
    let panel = col()
        .key("properties-panel")
        .role("region")
        .label(title)
        .w_full()
        .h(300.0)
        .px(12.0)
        .py(6.0)
        .gap(4.0)
        .fill(theme.card)
        .child(header);
    let mut content = col()
        .key("properties-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(4.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    if state.properties.loading {
        content = content.child(
            text("Loading item properties…")
                .key("properties-loading")
                .role("status")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    if let Some(error) = &state.properties.error {
        content = content.child(
            text(format!("Properties unavailable: {error}"))
                .key("properties-error")
                .role("alert")
                .label(error.clone())
                .font(type_::LABEL)
                .color(theme.text),
        );
    }
    if security_open {
        content = content.child(properties_security_content(state, theme));
    }
    if let Some(item) = state.properties.item.as_ref()
        && !security_open
    {
        let kind = if item.is_symlink {
            "Symbolic link"
        } else if item.is_directory {
            "Folder"
        } else if item.is_shortcut == Some(true) {
            "Shortcut"
        } else {
            "File"
        };
        let size_label = if item.size == 1 {
            "1 byte".to_owned()
        } else {
            format!("{} bytes", item.size)
        };
        let owner = item
            .owner_name
            .as_deref()
            .or(item.owner.as_deref())
            .unwrap_or("Unavailable");
        let group = item
            .group_name
            .as_deref()
            .or(item.group.as_deref())
            .unwrap_or("Unavailable");
        let permissions = item
            .permissions
            .map(|mode| format!("0o{:o}", mode & 0o7777))
            .unwrap_or_else(|| "Unavailable on this platform".into());
        let algorithm_label =
            shell_properties::controls::algorithm_label(&state.properties.checksum_algorithm);
        let checksum_action = if item.is_directory || item.is_symlink {
            None
        } else if state.properties.checksum_loading {
            Some(button(
                "Cancel checksum",
                "property-checksum-cancel",
                state.properties.checksum_cancel_requested,
                false,
                |state| state.cancel_property_checksum(),
                theme,
                state.settings.reduce_transparency,
                dark,
            ))
        } else {
            Some(button(
                "Calculate checksum",
                "property-checksum",
                state.properties.checksum_copy_loading,
                false,
                |state| state.calculate_property_checksum(),
                theme,
                state.settings.reduce_transparency,
                dark,
            ))
        };
        let checksum_copy_action = state.properties.checksum.as_ref().map(|_| {
            button(
                if state.properties.checksum_copy_loading {
                    "Copying result…"
                } else {
                    "Copy result"
                },
                "property-checksum-copy",
                state.properties.checksum_copy_loading,
                false,
                |state| state.properties.copy_checksum(),
                theme,
                state.settings.reduce_transparency,
                dark,
            )
        });
        let checksum_label = if item.is_directory || item.is_symlink {
            "Checksums are available for regular files only.".to_owned()
        } else {
            state.properties.checksum.as_ref().map_or_else(
                || state.properties.checksum_message.clone(),
                |checksum| format!("{algorithm_label}: {checksum}"),
            )
        };
        let mut signature_row = row().w_full().h(30.0).center_y().gap(8.0).child(
            text(state.properties.signature_status.clone())
                .key("property-signature")
                .label(state.properties.signature_status.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .truncate(),
        );
        if let Some(action) = checksum_action {
            signature_row = signature_row.child(action);
        }
        let mut checksum_result_row = row()
            .key("property-checksum-result-row")
            .w_full()
            .h(30.0)
            .center_y()
            .gap(8.0)
            .child(
                text(checksum_label.clone())
                    .key("property-checksum-value")
                    .label(checksum_label)
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .grow(1.0)
                    .min_w(0.0)
                    .single_line()
                    .truncate(),
            );
        if let Some(action) = checksum_copy_action {
            checksum_result_row = checksum_result_row.child(action);
        }
        content = content
            .child(property_value_row(
                "property-kind",
                format!("Kind: {kind}"),
                "property-size",
                format!("Size: {size_label}"),
                theme,
            ))
            .child(property_value_row(
                "property-created",
                format!(
                    "Created: {}",
                    shell::format_local_properties_date(item.created)
                ),
                "property-modified",
                format!(
                    "Modified: {}",
                    shell::format_local_properties_date(item.modified)
                ),
                theme,
            ))
            .child(
                row()
                    .key("property-full-path-row")
                    .role("group")
                    .label("Full path")
                    .w_full()
                    .h(30.0)
                    .center_y()
                    .gap(8.0)
                    .child(
                        text(format!("Full path: {}", item.path))
                            .key("property-path")
                            .label(format!("Full path: {}", item.path))
                            .font(type_::LABEL)
                            .color(theme.text_secondary)
                            .grow(1.0)
                            .min_w(0.0)
                            .single_line()
                            .truncate(),
                    )
                    .child(button_with_action(
                        "Copy full path",
                        "Copy full path",
                        "property-copy-path",
                        state.properties.loading || item.path.is_empty(),
                        false,
                        |state, _tx| state.copy_property_full_path(),
                        theme,
                        state.settings.reduce_transparency,
                    )),
            )
            .child(
                text(format!("Owner: {owner} · Group: {group}"))
                    .key("property-owner")
                    .label(format!("Owner: {owner} · Group: {group}"))
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .single_line()
                    .truncate()
                    .w_full(),
            )
            .child(
                text(format!("Permissions: {permissions}"))
                    .key("property-permissions")
                    .label(format!("Permissions: {permissions}"))
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .single_line()
                    .truncate()
                    .w_full(),
            );
        if !item.is_directory && !item.is_symlink {
            content = content.child(shell_properties::controls::algorithm_choices(state, theme));
        }
        content = content.child(signature_row).child(checksum_result_row);
        if !state.properties.checksum_copy_message.is_empty() {
            content = content.child(
                text(state.properties.checksum_copy_message.clone())
                    .key("property-checksum-copy-status")
                    .role("status")
                    .label(state.properties.checksum_copy_message.clone())
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .single_line()
                    .truncate()
                    .w_full(),
            );
        }
    }
    panel.child(content)
}

fn properties_security_content(state: &BrowserState, theme: &Theme) -> El {
    let Some(item) = state.properties.item.as_ref() else {
        return el();
    };
    let owner = item
        .owner_name
        .as_deref()
        .or(item.owner.as_deref())
        .unwrap_or("Unavailable");
    let group = item
        .group_name
        .as_deref()
        .or(item.group.as_deref())
        .unwrap_or("Unavailable");
    let permissions = item
        .permissions
        .map(|mode| format!("0o{:o}", mode & 0o7777))
        .unwrap_or_else(|| "Unavailable on this platform".into());
    col()
        .key("property-security-content")
        .role("group")
        .label("Security details")
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .child(
            text(format!("Owner: {owner} · Group: {group}"))
                .key("property-owner")
                .label(format!("Owner: {owner} · Group: {group}"))
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .single_line()
                .truncate()
                .w_full(),
        )
        .child(
            text(format!("Permissions: {permissions}"))
                .key("property-permissions")
                .label(format!("Permissions: {permissions}"))
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .single_line()
                .truncate()
                .w_full(),
        )
        .child(shell_permissions_view::controls(
            state,
            theme,
            crate::shell_permissions::PermissionSurface::Properties,
        ))
}

fn property_value_row(
    first_key: &'static str,
    first_value: String,
    second_key: &'static str,
    second_value: String,
    theme: &Theme,
) -> El {
    row()
        .w_full()
        .h(22.0)
        .center_y()
        .gap(8.0)
        .child(
            text(first_value.clone())
                .key(first_key)
                .label(first_value)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .truncate(),
        )
        .child(
            text(second_value.clone())
                .key(second_key)
                .label(second_value)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .truncate(),
        )
}

/// Create mode's panel height. Browse mode is taller so its controls viewport (about 132 pt, three
/// quarters of the space between the heading and footer) shows the extraction folder field's
/// centre without scrolling, and the entries list keeps about 44 pt beside the controls instead of
/// inside their scroll area.
const ARCHIVE_PANEL_HEIGHT: f32 = 198.0;
const ARCHIVE_BROWSE_PANEL_HEIGHT: f32 = 258.0;

fn archive_panel(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let archive = &state.archive;
    let title = match archive.mode {
        crate::shell_archive::ArchiveMode::Create => match archive.format {
            crate::shell_archive::ArchiveFormat::Zip => "Create ZIP archive",
            crate::shell_archive::ArchiveFormat::SevenZip => "Create 7z archive",
            crate::shell_archive::ArchiveFormat::TarGz => "Create tar.gz archive",
        },
        crate::shell_archive::ArchiveMode::Browse => "Archive contents",
    };
    let mut panel = col()
        .key("archive-panel")
        .role("region")
        .label(title)
        .w_full()
        .h(match archive.mode {
            crate::shell_archive::ArchiveMode::Create => ARCHIVE_PANEL_HEIGHT,
            crate::shell_archive::ArchiveMode::Browse => ARCHIVE_BROWSE_PANEL_HEIGHT,
        })
        .px(12.0)
        .py(6.0)
        .gap(6.0)
        .fill(theme.card)
        .child(
            row()
                .key("archive-heading")
                .w_full()
                .h(20.0)
                .center_y()
                .child(
                    text(title)
                        .key("archive-title")
                        .font(type_::LABEL)
                        .color(theme.text),
                ),
        );

    let content_key = match archive.mode {
        crate::shell_archive::ArchiveMode::Create => "archive-create-controls",
        crate::shell_archive::ArchiveMode::Browse => "archive-extract-controls",
    };
    let mut content = col()
        .key(content_key)
        .role("group")
        .label(
            if archive.mode == crate::shell_archive::ArchiveMode::Create {
                "Archive creation options"
            } else {
                "Archive extraction options and contents"
            },
        )
        .w_full()
        .grow(match archive.mode {
            crate::shell_archive::ArchiveMode::Create => 1.0,
            crate::shell_archive::ArchiveMode::Browse => 3.0,
        })
        .min_h(0.0)
        .gap(8.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    match archive.mode {
        crate::shell_archive::ArchiveMode::Create => {
            let input = text_input(&archive.name_input, type_::BODY)
                .key("archive-name")
                .label("Archive name")
                .single_line()
                .w_full()
                .h(34.0)
                .color(theme.text)
                .disabled(archive.busy)
                .placeholder("Archive name", theme.text_secondary)
                .on_edit(|state: &mut BrowserState| &mut state.archive.name_input)
                .on_submit(|state: &mut BrowserState, _| state.submit_archive_create());
            content = content.child(archive_field(
                "archive-name-field",
                "Archive name",
                input,
                theme,
            ));

            let format_group = row()
                .key("archive-format")
                .role("radiogroup")
                .label("Archive format")
                .focus_group()
                .w_full()
                .flex_wrap()
                .gap(5.0)
                .child(archive_radio(
                    "archive-format-zip",
                    "ZIP",
                    "ZIP",
                    archive.format == crate::shell_archive::ArchiveFormat::Zip,
                    archive.busy,
                    theme,
                    state.settings.reduce_transparency,
                    |state, _tx| {
                        state
                            .archive
                            .select_format(crate::shell_archive::ArchiveFormat::Zip)
                    },
                ))
                .child(archive_radio(
                    "archive-format-7z",
                    "7z",
                    "7z",
                    archive.format == crate::shell_archive::ArchiveFormat::SevenZip,
                    archive.busy,
                    theme,
                    state.settings.reduce_transparency,
                    |state, _tx| {
                        state
                            .archive
                            .select_format(crate::shell_archive::ArchiveFormat::SevenZip)
                    },
                ))
                .child(archive_radio(
                    "archive-format-tar-gz",
                    "tar.gz",
                    "tar.gz",
                    archive.format == crate::shell_archive::ArchiveFormat::TarGz,
                    archive.busy,
                    theme,
                    state.settings.reduce_transparency,
                    |state, _tx| {
                        state
                            .archive
                            .select_format(crate::shell_archive::ArchiveFormat::TarGz)
                    },
                ));
            content = content.child(archive_field(
                "archive-format-field",
                "Archive format",
                format_group,
                theme,
            ));

            let selected_format = archive.format;
            let selected_method = archive.method.as_str();
            let level_options: &[u32] = if selected_format
                == crate::shell_archive::ArchiveFormat::SevenZip
                || (selected_format == crate::shell_archive::ArchiveFormat::Zip
                    && selected_method == "Deflate")
            {
                &[0, 1, 3, 5, 7, 9]
            } else {
                &[1, 3, 5, 7, 9]
            };
            let mut levels = row()
                .key("archive-compression-level")
                .role("radiogroup")
                .label("Compression level")
                .focus_group()
                .w_full()
                .flex_wrap()
                .gap(4.0);
            for level in level_options {
                let level = *level;
                let (label, visible) = match level {
                    0 => ("Store, no compression".to_owned(), "Store".to_owned()),
                    1 => ("Compression level 1, fastest".to_owned(), "1".to_owned()),
                    3 => ("Compression level 3, fast".to_owned(), "3".to_owned()),
                    5 => ("Compression level 5, normal".to_owned(), "5".to_owned()),
                    7 => ("Compression level 7, maximum".to_owned(), "7".to_owned()),
                    _ => ("Compression level 9, ultra".to_owned(), "9".to_owned()),
                };
                levels = levels.child(archive_radio(
                    format!("archive-compression-level-{level}"),
                    label,
                    visible,
                    archive.compression_level == level,
                    archive.busy,
                    theme,
                    state.settings.reduce_transparency,
                    move |state, _tx| state.archive.set_compression_level(level),
                ));
            }
            content = content.child(archive_field(
                "archive-compression-level-field",
                "Compression level",
                levels,
                theme,
            ));

            match archive.format {
                crate::shell_archive::ArchiveFormat::Zip => {
                    let mut methods = row()
                        .key("archive-method")
                        .role("radiogroup")
                        .label("Compression method")
                        .focus_group()
                        .w_full()
                        .flex_wrap()
                        .gap(4.0);
                    for (key, method) in [
                        ("archive-method-deflate", "Deflate"),
                        ("archive-method-bzip2", "BZip2"),
                    ] {
                        methods = methods.child(archive_radio(
                            key,
                            method,
                            method,
                            archive.method == method,
                            archive.busy,
                            theme,
                            state.settings.reduce_transparency,
                            move |state, _tx| state.archive.set_method(method),
                        ));
                    }
                    content = content.child(archive_field(
                        "archive-method-field",
                        "Compression method",
                        methods,
                        theme,
                    ));
                }
                crate::shell_archive::ArchiveFormat::SevenZip if archive.compression_level > 0 => {
                    let dictionary_options = [
                        ("", "Default", "default"),
                        ("64k", "64 KB", "64k"),
                        ("256k", "256 KB", "256k"),
                        ("1m", "1 MB", "1m"),
                        ("4m", "4 MB", "4m"),
                        ("8m", "8 MB", "8m"),
                        ("16m", "16 MB", "16m"),
                        ("32m", "32 MB", "32m"),
                        ("64m", "64 MB", "64m"),
                        ("128m", "128 MB", "128m"),
                    ];
                    let mut dictionaries = row()
                        .key("archive-dictionary-size")
                        .role("radiogroup")
                        .label("Dictionary size")
                        .focus_group()
                        .w_full()
                        .flex_wrap()
                        .gap(4.0);
                    for (value, label, key_suffix) in dictionary_options {
                        let value = value.to_owned();
                        dictionaries = dictionaries.child(archive_radio(
                            format!("archive-dictionary-size-{key_suffix}"),
                            format!("Dictionary size {label}"),
                            label,
                            archive.dictionary_size == value,
                            archive.busy,
                            theme,
                            state.settings.reduce_transparency,
                            move |state, _tx| state.archive.set_dictionary_size(&value),
                        ));
                    }
                    content = content.child(archive_field(
                        "archive-dictionary-size-field",
                        "Dictionary size",
                        dictionaries,
                        theme,
                    ));
                }
                crate::shell_archive::ArchiveFormat::SevenZip => {}
                crate::shell_archive::ArchiveFormat::TarGz => {}
            }

            if archive.format != crate::shell_archive::ArchiveFormat::TarGz {
                let password = text_input(&archive.password, type_::BODY)
                    .key("archive-password")
                    .label("Archive password")
                    .secure()
                    .single_line()
                    .w_full()
                    .h(34.0)
                    .color(theme.text)
                    .disabled(archive.busy)
                    .placeholder("Leave blank for no encryption", theme.text_secondary)
                    .on_edit(|state: &mut BrowserState| &mut state.archive.password)
                    .on_input_change(|state: &mut BrowserState, _tx| {
                        if state.archive.password.text.is_empty() {
                            state.archive.encrypt_file_names = false;
                        }
                    });
                content = content.child(archive_field(
                    "archive-password-field",
                    "Password",
                    password,
                    theme,
                ));

                let confirm = text_input(&archive.password_confirm, type_::BODY)
                    .key("archive-password-confirm")
                    .label("Confirm archive password")
                    .secure()
                    .single_line()
                    .w_full()
                    .h(34.0)
                    .color(theme.text)
                    .disabled(archive.busy)
                    .placeholder("Confirm password", theme.text_secondary)
                    .on_edit(|state: &mut BrowserState| &mut state.archive.password_confirm);
                content = content.child(archive_field(
                    "archive-password-confirm-field",
                    "Confirm password",
                    confirm,
                    theme,
                ));
            }

            match archive.format {
                crate::shell_archive::ArchiveFormat::Zip => {
                    let mut encryption_methods = row()
                        .key("archive-encryption-method")
                        .role("radiogroup")
                        .label("ZIP encryption method")
                        .focus_group()
                        .w_full()
                        .flex_wrap()
                        .gap(4.0);
                    for (key, method, label) in [
                        ("archive-encryption-method-aes256", "AES256", "AES-256"),
                        (
                            "archive-encryption-method-zipcrypto",
                            "ZipCrypto",
                            "ZipCrypto",
                        ),
                    ] {
                        encryption_methods = encryption_methods.child(archive_radio(
                            key,
                            label,
                            label,
                            archive.encryption_method == method,
                            archive.busy,
                            theme,
                            state.settings.reduce_transparency,
                            move |state, _tx| state.archive.set_encryption_method(method),
                        ));
                    }
                    content = content.child(archive_field(
                        "archive-encryption-method-field",
                        "Encryption method",
                        encryption_methods,
                        theme,
                    ));
                }
                crate::shell_archive::ArchiveFormat::SevenZip => {
                    let checked = archive.encrypt_file_names && !archive.password.text.is_empty();
                    let disabled = archive.busy || archive.password.text.is_empty();
                    let toggle = el()
                        .key("archive-encrypt-file-names")
                        .role("checkbox")
                        .label("Encrypt file names")
                        .focusable(true)
                        .disabled(disabled)
                        .checked(checked)
                        .h(28.0)
                        .px(8.0)
                        .gap(7.0)
                        .center_y()
                        .radius(tok::radius::SM)
                        .fill(if disabled {
                            wash(
                                theme.text_secondary,
                                0.12,
                                theme.card,
                                state.settings.reduce_transparency,
                            )
                        } else if checked {
                            theme.indicator
                        } else {
                            theme.control_off
                        })
                        .border(1.0, theme.card_border)
                        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
                            state.archive.toggle_encrypt_file_names();
                            tx.focus("archive-encrypt-file-names", true);
                        })
                        .child(
                            text(if checked { "✓" } else { " " })
                                .font(type_::LABEL)
                                .color(if disabled {
                                    theme.text_secondary
                                } else if checked {
                                    theme.knob
                                } else {
                                    theme.text
                                }),
                        )
                        .child(
                            text("Encrypt file names")
                                .font(type_::LABEL)
                                .color(theme.text),
                        );
                    content = content.child(archive_field(
                        "archive-encrypt-file-names-field",
                        "7z encryption",
                        toggle,
                        theme,
                    ));
                }
                crate::shell_archive::ArchiveFormat::TarGz => {}
            }

            panel = panel.child(content);
        }
        crate::shell_archive::ArchiveMode::Browse => {
            let archive_path = archive.archive_path.as_deref().unwrap_or_default();
            let destination_preview = archive
                .destination_path()
                .map(|path| path.display().to_string());
            let lower_archive_path = archive_path.to_ascii_lowercase();
            let archive_kind = if lower_archive_path.ends_with(".7z") {
                "7z"
            } else if lower_archive_path.ends_with(".zip") {
                "ZIP"
            } else if lower_archive_path.ends_with(".tar.gz")
                || lower_archive_path.ends_with(".tgz")
            {
                "tar.gz"
            } else {
                "Archive"
            };
            content = content.child(
                text(format!("{archive_kind}: {archive_path}"))
                    .key("archive-path")
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .single_line()
                    .truncate(),
            );
            let parent_input = text_input(&archive.destination_parent, type_::BODY)
                .key("archive-extract-parent")
                .label("Extraction parent folder")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .h(34.0)
                .color(theme.text)
                .disabled(archive.busy)
                .placeholder("Absolute parent folder", theme.text_secondary)
                .on_edit(|state: &mut BrowserState| &mut state.archive.destination_parent)
                .on_input_change(|state: &mut BrowserState, _tx| {
                    state.archive.reuse_existing_destination = false;
                });
            let parent_browse = button_with_action(
                "Browse for extraction parent folder",
                "Browse…",
                "archive-extract-parent-browse",
                archive.busy || state.destination_picker.open,
                false,
                |state, tx| {
                    state.open_archive_parent_picker();
                    tx.focus_when_shown("destination-picker-use-current", true);
                },
                theme,
                state.settings.reduce_transparency,
            );
            content = content.child(archive_field(
                "archive-extract-parent-field",
                "Parent folder",
                row()
                    .key("archive-extract-parent-controls")
                    .w_full()
                    .h(34.0)
                    .gap(6.0)
                    .center_y()
                    .child(parent_input)
                    .child(parent_browse),
                theme,
            ));
            let input = text_input(&archive.destination_input, type_::BODY)
                .key("archive-destination")
                .label("Extraction folder name")
                .single_line()
                .w_full()
                .h(34.0)
                .color(theme.text)
                .disabled(archive.busy)
                .placeholder("Extraction folder name", theme.text_secondary)
                .on_edit(|state: &mut BrowserState| &mut state.archive.destination_input)
                .on_input_change(|state: &mut BrowserState, _tx| {
                    state.archive.reuse_existing_destination = false;
                })
                .on_submit(|state: &mut BrowserState, _| state.submit_archive_extract());
            content = content.child(archive_field(
                "archive-destination-field",
                "Extract into",
                input,
                theme,
            ));
            content = content.child(
                text(match destination_preview {
                    Some(path) => format!("Destination: {path}"),
                    None => "Enter a valid extraction folder name.".to_owned(),
                })
                .key("archive-destination-preview")
                .role("status")
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .single_line()
                .truncate(),
            );
            let reuse_available = archive.reuse_destination_is_available();
            let reuse_checked = archive.reuse_existing_destination;
            let reuse_disabled = archive.busy || !reuse_available;
            let reuse_control = el()
                .key("archive-reuse-existing")
                .role("checkbox")
                .label("Reuse existing extraction folder")
                .description("Reuse an existing real folder; files and symbolic links are rejected. New folders are created by default.")
                .focusable(true)
                .disabled(reuse_disabled)
                .checked(reuse_checked)
                .h(28.0)
                .px(8.0)
                .gap(7.0)
                .center_y()
                .radius(tok::radius::SM)
                .fill(if reuse_disabled {
                    wash(theme.text_secondary, 0.12, theme.card, state.settings.reduce_transparency)
                } else if reuse_checked {
                    theme.indicator
                } else {
                    theme.control_off
                })
                .border(1.0, theme.card_border)
                .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
                    state.archive.toggle_reuse_existing_destination();
                    tx.focus("archive-reuse-existing", true);
                })
                .on_key(|state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                    if event.key == Key::Enter || event.key == Key::Text(" ".into()) {
                        state.archive.toggle_reuse_existing_destination();
                        tx.focus("archive-reuse-existing", true);
                        true
                    } else {
                        false
                    }
                })
                .child(
                    text(if reuse_checked { "✓" } else { " " })
                        .font(type_::LABEL)
                        .color(if reuse_disabled {
                            theme.text_secondary
                        } else if reuse_checked {
                            theme.knob
                        } else {
                            theme.text
                        }),
                )
                .child(
                    text("Reuse existing extraction folder")
                        .font(type_::LABEL)
                        .color(theme.text),
                );
            content = content.child(reuse_control);

            let is_password_archive =
                crate::shell_archive::ArchiveFormat::supports_extract_password(archive_path);
            if is_password_archive {
                let password = text_input(&archive.extract_password, type_::BODY)
                    .key("archive-extract-password")
                    .label("Archive password")
                    .secure()
                    .single_line()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(34.0)
                    .color(theme.text)
                    .disabled(archive.busy)
                    .placeholder("Password, if required", theme.text_secondary)
                    .on_edit(|state: &mut BrowserState| &mut state.archive.extract_password);
                let revealed = archive.extract_password.is_revealed();
                let password_toggle = button_with_action(
                    if revealed {
                        "Hide password"
                    } else {
                        "Show password"
                    },
                    if revealed { "Hide" } else { "Show" },
                    "archive-extract-password-toggle",
                    archive.busy,
                    revealed,
                    |state, tx| {
                        state.archive.toggle_extract_password_visibility();
                        tx.focus("archive-extract-password-toggle", true);
                    },
                    theme,
                    state.settings.reduce_transparency,
                );
                content = content.child(archive_field(
                    "archive-extract-password-field",
                    "Password",
                    row()
                        .key("archive-extract-password-controls")
                        .w_full()
                        .h(34.0)
                        .gap(6.0)
                        .center_y()
                        .child(password)
                        .child(password_toggle),
                    theme,
                ));
                content = content.child(button(
                    "Read contents",
                    "archive-list-password-submit",
                    archive.busy,
                    false,
                    |state| state.submit_archive_list(),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                ));
            }

            let mut entries = col()
                .key("archive-entries")
                .role("list")
                .label(format!("{archive_kind} archive entries"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                });
            for (index, entry) in archive.visible_entries() {
                let kind = if entry.is_directory { "Folder" } else { "File" };
                let label = format!("{kind} · {}", entry.path);
                entries = entries.child(
                    text(label.clone())
                        .key(format!("archive-entry-{index}"))
                        .role("listitem")
                        .label(label)
                        .font(type_::LABEL)
                        .color(theme.text),
                );
            }
            if archive.entries.len() > 200 {
                entries = entries.child(
                    text(format!(
                        "Showing the first 200 of {} entries",
                        archive.entries.len()
                    ))
                    .key("archive-entry-overflow")
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
                );
            }
            // The entries list is a sibling of the controls scroll area, not a child of it, so it
            // takes the remaining panel height and never overlaps the footer.
            panel = panel.child(content).child(entries);
        }
    }

    let status = text(archive.status.clone())
        .key("archive-status")
        .role(if archive.status_is_error {
            "alert"
        } else {
            "status"
        })
        .label(archive.status.clone())
        .font(type_::LABEL)
        .color(if archive.status_is_error {
            theme.text
        } else {
            theme.text_secondary
        })
        .single_line()
        .truncate();
    let mut footer = row()
        .key("archive-footer")
        .w_full()
        .h(32.0)
        .gap(8.0)
        .center_y()
        .child(status.grow(1.0).min_w(0.0));
    if archive.can_cancel() {
        footer = footer.child(button_with_text(
            "Cancel operation",
            "Cancel",
            "archive-cancel",
            false,
            false,
            |state| state.cancel_archive_operation(),
            theme,
            state.settings.reduce_transparency,
        ));
    } else if archive.cancel_requested {
        footer = footer.child(
            text("Cancelling…")
                .key("archive-cancelling")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    let (submit_label, submit_key, submit_disabled, submit_action): (
        &'static str,
        &'static str,
        bool,
        fn(&mut BrowserState),
    ) = match archive.mode {
        crate::shell_archive::ArchiveMode::Create => (
            match archive.format {
                crate::shell_archive::ArchiveFormat::Zip => "Create ZIP",
                crate::shell_archive::ArchiveFormat::SevenZip => "Create 7z",
                crate::shell_archive::ArchiveFormat::TarGz => "Create tar.gz",
            },
            "archive-create-submit",
            archive.busy,
            BrowserState::submit_archive_create,
        ),
        crate::shell_archive::ArchiveMode::Browse => (
            "Extract",
            "archive-extract-submit",
            archive.busy,
            BrowserState::submit_archive_extract,
        ),
    };
    footer = footer.child(button(
        submit_label,
        submit_key,
        submit_disabled,
        false,
        submit_action,
        theme,
        state.settings.reduce_transparency,
        dark,
    ));
    panel.child(footer.child(button(
        if archive.busy { "Hide" } else { "Close" },
        "archive-close",
        false,
        false,
        |state| state.close_archive_panel(),
        theme,
        state.settings.reduce_transparency,
        dark,
    )))
}

fn archive_field(key: &'static str, label: &'static str, control: El, theme: &Theme) -> El {
    col()
        .key(key)
        .role("group")
        .label(label)
        .w_full()
        .gap(3.0)
        .child(
            text(label)
                .key(format!("{key}-label"))
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(control)
}

#[allow(clippy::too_many_arguments)]
fn archive_radio(
    key: impl Into<String>,
    label: impl Into<String>,
    visible_label: impl Into<String>,
    selected: bool,
    disabled: bool,
    theme: &Theme,
    reduce_transparency: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    let key = key.into();
    let label = label.into();
    let visible_label = visible_label.into();
    let focus_key = key.clone();
    let fill = if disabled {
        wash(theme.text_secondary, 0.12, theme.card, reduce_transparency)
    } else if selected {
        theme.indicator
    } else {
        theme.control_off
    };
    let foreground = if disabled {
        theme.text_secondary
    } else if selected {
        theme.knob
    } else {
        theme.text
    };
    el().key(key)
        .role("radio")
        .label(label)
        .focusable(true)
        .focus_selected(selected)
        .checked(selected)
        .disabled(disabled)
        .h(28.0)
        .px(9.0)
        .radius(tok::radius::SM)
        .center()
        .fill(fill)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            action(state, tx);
            tx.focus(&focus_key, true);
        })
        .child(text(visible_label).font(type_::LABEL).color(foreground))
}

fn delete_panel(state: &BrowserState, theme: &Theme) -> Option<El> {
    if let Some(prompt) = state.delete.prompt.as_ref() {
        let title = prompt.title().to_owned();
        let message = prompt.message();
        let confirm_label = match prompt.kind {
            crate::shell_delete::DeletePromptKind::Trash => shell_shortcuts::trash_action_label(),
            crate::shell_delete::DeletePromptKind::Permanent
            | crate::shell_delete::DeletePromptKind::PermanentPermissionFallback => {
                "Delete Permanently"
            }
            crate::shell_delete::DeletePromptKind::ElevatedPermissionFallback => {
                "Authorize and Delete"
            }
        };
        let prompt_title = title.clone();
        return Some(
            row()
                .key("delete-modal-overlay")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .glass(
                    state,
                    wash(theme.bg, 0.72, theme.bg, state.settings.reduce_transparency),
                    Glass::Scrim,
                )
                .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
                    state.cancel_delete();
                    restore_delete_selection_focus(state, tx);
                })
                .child(
                    col()
                        .key("delete-dialog")
                        .role("dialog")
                        .label(prompt_title.clone())
                        .w_full()
                        .max_w(520.0)
                        .px(16.0)
                        .py(14.0)
                        .gap(12.0)
                        .glass(state, theme.card, Glass::Modal)
                        .border(1.0, theme.card_border)
                        .radius(tok::radius::MD)
                        .child(
                            text(title.clone())
                                .key("delete-dialog-title")
                                .role("heading")
                                .label(title)
                                .font(type_::TITLE)
                                .color(theme.text),
                        )
                        .child(
                            text(message.clone())
                                .key("delete-dialog-message")
                                .role("status")
                                .label(message)
                                .font(type_::BODY)
                                .color(theme.text_secondary)
                                .wrap(),
                        )
                        .child(
                            row()
                                .key("delete-dialog-actions")
                                .w_full()
                                .gap(8.0)
                                .child(delete_dialog_button(
                                    "Cancel",
                                    "delete-cancel",
                                    true,
                                    false,
                                    theme,
                                    |state, tx| {
                                        state.cancel_delete();
                                        restore_delete_selection_focus(state, tx);
                                    },
                                ))
                                .child(delete_dialog_button(
                                    confirm_label,
                                    "delete-confirm",
                                    false,
                                    true,
                                    theme,
                                    |state, tx| {
                                        state.confirm_delete();
                                        restore_delete_selection_focus(state, tx);
                                    },
                                )),
                        ),
                ),
        );
    }

    if state.delete.busy {
        return Some(
            row()
                .key("delete-progress-panel")
                .role("region")
                .label("Delete operation in progress")
                .w_full()
                .h(38.0)
                .px(12.0)
                .center_y()
                .fill(theme.card)
                .child(
                    text("Deleting selected items…")
                        .key("delete-progress")
                        .role("status")
                        .label("Deleting selected items")
                        .font(type_::LABEL)
                        .color(theme.text_secondary),
                ),
        );
    }

    if state.delete.outcomes.is_empty() {
        return None;
    }

    let total = state.delete.outcomes.len();
    let succeeded = state
        .delete
        .outcomes
        .iter()
        .filter(|outcome| outcome.success)
        .count();
    let failed = total - succeeded;
    let summary = format!("Delete results: {succeeded} succeeded, {failed} failed");
    let mut entries = col()
        .key("delete-outcome-items")
        .role("list")
        .label("Delete operation results")
        .w_full()
        .max_h(180.0)
        .gap(4.0);
    entries = entries.scroll(ScrollSpec {
        stick_bottom: false,
    });
    for (index, outcome) in state.delete.outcomes.iter().enumerate() {
        let name = std::path::Path::new(&outcome.path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| outcome.path.clone());
        let result = if outcome.success {
            match &outcome.mode {
                crate::shell_delete::DeleteMode::Trash => {
                    format!(
                        "Moved to {}",
                        shell_shortcuts::trash_action_label().trim_start_matches("Move to ")
                    )
                }
                crate::shell_delete::DeleteMode::Permanent if outcome.elevated => {
                    "Permanently deleted with administrator approval".to_owned()
                }
                crate::shell_delete::DeleteMode::Permanent => "Permanently deleted".to_owned(),
            }
        } else {
            format!(
                "Failed{}",
                outcome
                    .error
                    .as_deref()
                    .map(|error| format!(": {error}"))
                    .unwrap_or_default()
            )
        };
        let label = format!("{name}: {result}");
        entries = entries.child(
            text(label.clone())
                .key(format!("delete-outcome-{index}"))
                .role("listitem")
                .label(label)
                .font(type_::LABEL)
                .color(if outcome.success {
                    theme.text
                } else {
                    theme.text_secondary
                })
                .wrap(),
        );
    }

    let summary_text = if failed > 0 {
        text(summary.clone())
            .key("delete-outcome-summary")
            .role("alert")
            .label(summary.clone())
            .font(type_::LABEL)
            .color(theme.text)
    } else {
        text(summary.clone())
            .key("delete-outcome-summary")
            .role("status")
            .label(summary.clone())
            .font(type_::LABEL)
            .color(theme.text)
    };
    let mut actions = row().key("delete-outcome-actions").w_full().gap(8.0);
    if !state.delete.retry_paths.is_empty() {
        actions = actions.child(delete_result_button(
            "Retry Failed",
            "delete-retry-failed",
            false,
            state.delete.busy,
            theme,
            state.settings.reduce_transparency,
            |state, tx| {
                state.retry_failed_delete();
                tx.focus("delete-outcomes", true);
            },
        ));
    }
    actions = actions.child(delete_result_button(
        "Close",
        "delete-results-close",
        true,
        false,
        theme,
        state.settings.reduce_transparency,
        |state, tx| {
            state.delete.outcomes.clear();
            state.delete.retry_paths.clear();
            restore_delete_selection_focus(state, tx);
        },
    ));

    Some(
        col()
            .key("delete-outcomes")
            .role("region")
            .label(summary)
            .focusable(true)
            .w_full()
            .max_h(260.0)
            .px(12.0)
            .py(8.0)
            .gap(8.0)
            .fill(theme.card)
            .child(summary_text)
            .child(entries)
            .child(actions),
    )
}

fn delete_dialog_button(
    label: &'static str,
    key: &'static str,
    autofocus: bool,
    destructive: bool,
    theme: &Theme,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    let fill = if destructive {
        theme.control_off
    } else {
        theme.indicator
    };
    let foreground = if destructive { theme.text } else { theme.knob };
    let mut button = el()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(36.0)
        .grow(1.0)
        .px(12.0)
        .center()
        .radius(tok::radius::MD)
        .fill(fill)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(label).font(type_::LABEL).color(foreground));
    if autofocus {
        button = button.autofocus();
    }
    button
}

fn delete_result_button(
    label: &'static str,
    key: &'static str,
    autofocus: bool,
    disabled: bool,
    theme: &Theme,
    reduce_transparency: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    let fill = if disabled {
        wash(theme.text_secondary, 0.12, theme.card, reduce_transparency)
    } else if autofocus {
        theme.indicator
    } else {
        theme.control_off
    };
    let foreground = if disabled {
        theme.text_secondary
    } else if autofocus {
        theme.knob
    } else {
        theme.text
    };
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .grow(1.0)
        .px(10.0)
        .center()
        .radius(tok::radius::MD)
        .fill(fill)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(label).font(type_::LABEL).color(foreground))
}

fn file_context_menu_panel(state: &BrowserState, theme: &Theme) -> Option<El> {
    let transfer_only = state.action_busy() && state.can_enqueue_transfer();
    if (state.action_busy() && !transfer_only)
        || state.name_action.is_some()
        || state.batch_rename.is_some()
        || state.conflict_prompt.is_some()
        || state.delete.busy
        || state.delete.prompt.is_some()
    {
        return None;
    }
    let path = state.context_menu_path.as_deref()?;
    let context_pane = state.context_menu_pane.unwrap_or({
        if state.settings.dual_pane_enabled {
            state.settings.active_pane
        } else {
            ActivePane::Left
        }
    });
    let right_pane = context_pane == ActivePane::Right;
    let item = state
        .pane_items(context_pane)
        .iter()
        .find(|item| item.path == path)?;
    let context_selection = state.pane_selection(context_pane);
    let menu_label = format!("Actions for {}", item.name);
    let focus_return = if right_pane {
        format!("dual-pane-right-{}", shell::item_key(item))
    } else {
        shell::item_key(item)
    };
    let mut menu = row()
        .key("file-context-menu-actions")
        .w_full()
        .flex_wrap()
        .px(12.0)
        .py(6.0)
        .gap(6.0)
        .fill(theme.card);

    if transfer_only {
        menu = menu
            .child(context_menu_item(
                "Move To...",
                "context-move-to",
                false,
                |state| state.open_destination_picker(TransferMode::Move),
                theme,
            ))
            .child(context_menu_item(
                "Copy To...",
                "context-copy-to",
                false,
                |state| state.open_destination_picker(TransferMode::Copy),
                theme,
            ))
            .child(context_menu_item(
                "Duplicate",
                "context-duplicate",
                false,
                |state| state.duplicate_context_item(),
                theme,
            ));

        if !right_pane {
            menu = menu
                .child(context_menu_item(
                    "Copy",
                    "context-copy",
                    false,
                    |state| state.copy_selected(),
                    theme,
                ))
                .child(context_menu_item(
                    "Cut",
                    "context-cut",
                    false,
                    |state| state.cut_selected(),
                    theme,
                ));
        }

        if item.is_directory && !item.is_symlink {
            let paste_unavailable = if state.can_paste() {
                None
            } else if state.settings.global_clipboard {
                Some("Checking the system clipboard")
            } else {
                Some("Enable global clipboard or copy files first")
            };
            let destination = item.path.clone();
            menu = menu.child(context_menu_item_with_availability(
                "Paste",
                "context-paste",
                paste_unavailable,
                move |state| state.paste_to(destination.clone()),
                theme,
                state.settings.reduce_transparency,
            ));
        }

        return Some(
            col()
                .key("file-context-menu")
                .role("menu")
                .label(menu_label)
                .focus_group()
                .focus_return(focus_return)
                .w_full()
                .max_h(180.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .modal_tx(true, |state: &mut BrowserState, _tx: &mut Tx| {
                    state.dismiss_context_menu();
                })
                .glass(state, theme.card, Glass::Menu)
                .child(menu),
        );
    }

    let open_path = item.path.clone();
    let open_directory = item.is_directory;
    let open_symlink = item.is_symlink;
    let open_in_right = right_pane;
    menu = menu.child(context_menu_item(
        "Open",
        "context-open",
        true,
        move |state| {
            state.dismiss_context_menu();
            if open_in_right {
                state.open_dual_item(open_path.clone(), open_directory, open_symlink);
            } else {
                state.open_item(open_path.clone(), open_directory, open_symlink);
            }
        },
        theme,
    ));

    if state.settings.enable_tabs && item.is_directory && !item.is_app_bundle {
        menu = menu.child(context_menu_item(
            "Open in New Tab",
            "context-open-in-new-tab",
            false,
            |state| state.open_context_item_in_new_tab(),
            theme,
        ));
    }

    if item.is_directory && !item.is_broken_symlink && !item.is_app_bundle {
        let picker_return = focus_return.clone();
        menu = menu.child(context_menu_item_with_tx(
            "Change Folder Icon",
            "context-change-folder-icon",
            false,
            move |state, tx| {
                shell_folder_icon_picker::open_from_context(state, picker_return.clone(), tx);
            },
            theme,
        ));
    }

    if !item.is_directory {
        let open_with_open = state.open_with.view() != &OpenWithView::Closed;
        menu = menu.child(context_menu_item(
            "Open With...",
            "context-open-with",
            open_with_open,
            |state| state.toggle_open_with(),
            theme,
        ));
        if open_with_open {
            let mut panel = col()
                .key("context-open-with-panel")
                .role("group")
                .label("Open with applications")
                .w_full()
                .gap(4.0)
                .px(10.0)
                .py(6.0)
                .fill(theme.control_off);
            match state.open_with.view() {
                OpenWithView::Closed => {}
                OpenWithView::Loading => {
                    panel = panel.child(
                        text("Loading apps...")
                            .key("open-with-loading")
                            .role("status")
                            .font(type_::LABEL)
                            .color(theme.text_secondary)
                            .w_full(),
                    );
                }
                OpenWithView::Error(error) => {
                    let error = error
                        .chars()
                        .filter(|character| !character.is_control())
                        .take(240)
                        .collect::<String>();
                    panel = panel.child(
                        text(format!("Failed to load apps: {error}"))
                            .key("open-with-error")
                            .role("status")
                            .font(type_::LABEL)
                            .color(theme.text_secondary)
                            .w_full(),
                    );
                }
                OpenWithView::Empty => {
                    panel = panel.child(
                        text("No apps found")
                            .key("open-with-empty")
                            .role("status")
                            .font(type_::LABEL)
                            .color(theme.text_secondary)
                            .w_full(),
                    );
                }
                OpenWithView::Apps(apps) => {
                    for (index, app) in apps.iter().enumerate() {
                        panel = panel.child(
                            el().key(format!("open-with-app-{index}"))
                                .role("menuitem")
                                .label(app.name.clone())
                                .focusable(true)
                                .h(30.0)
                                .px(10.0)
                                .radius(tok::radius::MD)
                                .center_y()
                                .fill(theme.control_off)
                                .on_press(move |state: &mut BrowserState| {
                                    state.launch_context_open_with_app(index)
                                })
                                .child(text(app.name.clone()).font(type_::LABEL).color(theme.text)),
                        );
                    }
                }
            }
            menu = menu.child(panel);
        }
    }

    let properties_path = item.path.clone();
    menu = menu.child(context_menu_item(
        "Properties",
        "context-properties",
        false,
        move |state| state.open_properties(properties_path.clone()),
        theme,
    ));

    menu = menu
        .child(context_menu_item(
            "Move To...",
            "context-move-to",
            false,
            |state| state.open_destination_picker(TransferMode::Move),
            theme,
        ))
        .child(context_menu_item(
            "Copy To...",
            "context-copy-to",
            false,
            |state| state.open_destination_picker(TransferMode::Copy),
            theme,
        ));

    menu = menu.child(context_menu_item(
        "Duplicate",
        "context-duplicate",
        false,
        |state| state.duplicate_context_item(),
        theme,
    ));

    menu = menu.child(context_menu_item(
        "Copy Path",
        "context-copy-path",
        false,
        |state| state.copy_context_item_path(),
        theme,
    ));

    menu = menu.child(context_menu_item(
        "Create Symbolic Link",
        "context-create-symbolic-link",
        false,
        |state| state.create_context_item_symlink(),
        theme,
    ));

    if item.is_directory && !item.is_app_bundle {
        menu = menu.child(context_menu_item_with_availability(
            "Open in Terminal",
            "context-open-terminal",
            (!system_action_supported()).then_some("not supported on this platform"),
            |state| state.open_context_terminal(),
            theme,
            state.settings.reduce_transparency,
        ));
    }

    if !item.is_directory || item.is_app_bundle {
        menu = menu.child(context_menu_item_with_availability(
            "Share",
            "context-share",
            (!system_action_supported()).then_some("not supported on this platform"),
            |state| state.share_context_item(),
            theme,
            state.settings.reduce_transparency,
        ));
    }

    if item.is_app_bundle {
        menu = menu.child(context_menu_item(
            "Show Package Contents",
            "context-show-package-contents",
            false,
            |state| state.show_context_package_contents(),
            theme,
        ));
    }

    if !right_pane {
        menu = menu.child(context_menu_item(
            "Copy",
            "context-copy",
            false,
            move |state| state.copy_selected(),
            theme,
        ));

        menu = menu.child(context_menu_item(
            "Cut",
            "context-cut",
            false,
            move |state| state.cut_selected(),
            theme,
        ));
    }

    if !item.is_directory && !item.is_symlink && !item.is_broken_symlink {
        menu = menu.child(context_menu_item_with_tx(
            "Quick Look",
            "context-quicklook",
            false,
            |state, tx| state.open_quicklook_for_context(tx),
            theme,
        ));
    }

    if !item.is_directory && !item.is_symlink && !item.is_broken_symlink {
        let preview_path = item.path.clone();
        menu = menu.child(context_menu_item_with_tx(
            "Preview Source",
            "context-preview",
            false,
            move |state, tx| {
                state.open_preview_for(preview_path.clone());
                if tx.by_keys() {
                    match state.preview.kind {
                        Some(PreviewKind::Markdown) => {
                            tx.focus_when_shown("preview-source-toggle", true);
                        }
                        Some(PreviewKind::Archive | PreviewKind::UnsupportedArchive) => {
                            tx.focus_when_shown("archive-preview-scroll", true);
                        }
                        _ => {}
                    }
                }
            },
            theme,
        ));
    }

    if !right_pane {
        menu = menu.child(context_menu_item(
            "Find Duplicates in Current Folder",
            "context-find-duplicates",
            false,
            |state| state.open_duplicate_finder(),
            theme,
        ));
    }

    if !right_pane {
        if context_selection.len() > 1 {
            menu = menu.child(context_menu_item(
                "Batch Rename",
                "context-batch-rename",
                false,
                |state| state.begin_batch_rename(),
                theme,
            ));
        } else {
            let rename_path = item.path.clone();
            menu = menu.child(context_menu_item(
                "Rename",
                "context-rename",
                false,
                move |state| {
                    state.select_context_item(rename_path.clone());
                    state.begin_rename();
                },
                theme,
            ));
        }
    }

    menu = menu
        .child(delete_context_menu_item(
            shell_shortcuts::trash_action_label(),
            "context-trash-selection",
            false,
            theme,
        ))
        .child(delete_context_menu_item(
            "Delete Permanently",
            "context-delete-permanently-selection",
            true,
            theme,
        ));

    if item.is_directory && !item.is_symlink && !item.is_broken_symlink {
        let folder_path = item.path.clone();
        menu = menu.child(context_menu_item(
            "New Folder",
            "context-new-folder",
            false,
            move |state| state.begin_create_folder_in(folder_path.clone()),
            theme,
        ));
        let folder_path = item.path.clone();
        menu = menu.child(context_menu_item(
            "New File",
            "context-new-file",
            false,
            move |state| state.begin_create_file_in(folder_path.clone()),
            theme,
        ));
        let paste_unavailable = if state.can_paste() {
            None
        } else if state.settings.global_clipboard {
            Some("Checking the system clipboard")
        } else {
            Some("Enable global clipboard or copy files first")
        };
        let destination = item.path.clone();
        menu = menu.child(context_menu_item_with_availability(
            "Paste",
            "context-paste",
            paste_unavailable,
            move |state| state.paste_to(destination.clone()),
            theme,
            state.settings.reduce_transparency,
        ));
    }

    let mut menu = col()
        .key("file-context-menu")
        .role("menu")
        .label(menu_label)
        .focus_group()
        .focus_return(focus_return)
        .w_full()
        .max_h(240.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .modal_tx(true, |state: &mut BrowserState, _tx: &mut Tx| {
            state.dismiss_context_menu();
        })
        .glass(state, theme.card, Glass::Menu)
        .child(menu);
    let recent_destinations =
        normalize_recent_destinations(&state.settings.recent_transfer_destinations);
    if !recent_destinations.is_empty() {
        let sources = state.destination_transfer_sources(context_pane, Some(path));
        let mut recent = row()
            .key("context-recent-destinations")
            .role("group")
            .label("Recent transfer destinations")
            .w_full()
            .px(12.0)
            .py(4.0)
            .gap(6.0)
            .flex_wrap()
            .fill(theme.card);
        for (index, destination) in recent_destinations.into_iter().enumerate() {
            let folder_name = Path::new(&destination)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| destination.clone());
            let invalid = destination_is_invalid_for_sources(&sources, &destination);
            let move_label = format!("Move to {folder_name}");
            recent = recent.child(destination_action_menu_item(
                move_label,
                format!("context-move-recent-{index}"),
                destination.clone(),
                TransferMode::Move,
                invalid,
                theme,
                state.settings.reduce_transparency,
            ));
            let copy_label = format!("Copy to {folder_name}");
            recent = recent.child(destination_action_menu_item(
                copy_label,
                format!("context-copy-recent-{index}"),
                destination,
                TransferMode::Copy,
                invalid,
                theme,
                state.settings.reduce_transparency,
            ));
        }
        menu = menu.child(recent);
    }
    Some(menu)
}

fn background_context_menu_panel(state: &BrowserState, theme: &Theme) -> Option<El> {
    let (pane, path) = state.background_context_menu.as_ref()?;
    if state.action_busy() || state.name_action.is_some() || state.conflict_prompt.is_some() {
        return None;
    }
    let folder_name = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.clone());
    let focus_return = if *pane == ActivePane::Right {
        "dual-pane-right-list"
    } else {
        "file-more-actions"
    };
    let action = context_menu_item_with_availability(
        "Open in Terminal",
        "background-open-terminal",
        (!system_action_supported()).then_some("not supported on this platform"),
        |state| state.open_background_terminal(),
        theme,
        state.settings.reduce_transparency,
    );
    Some(
        col()
            .key("background-context-menu")
            .role("menu")
            .label(format!("Actions for {folder_name}"))
            .focus_group()
            .focus_return(focus_return)
            .modal_tx(true, |state: &mut BrowserState, _tx: &mut Tx| {
                state.dismiss_background_context_menu();
            })
            .w_full()
            .glass(state, theme.card, Glass::Menu)
            .child(
                row()
                    .key("background-context-menu-actions")
                    .role("group")
                    .label(format!("Actions for {folder_name}"))
                    .w_full()
                    .flex_wrap()
                    .px(12.0)
                    .py(6.0)
                    .gap(6.0)
                    .fill(theme.card)
                    .child(action),
            ),
    )
}

fn system_action_supported() -> bool {
    cfg!(any(
        target_os = "macos",
        target_os = "windows",
        target_os = "linux"
    ))
}

fn destination_action_menu_item(
    label: String,
    key: String,
    destination: String,
    mode: TransferMode,
    disabled: bool,
    theme: &Theme,
    reduce_transparency: bool,
) -> El {
    let visible_label = label.clone();
    let accessible_label = format!("{label} ({destination})");
    el().key(key)
        .role("menuitem")
        .label(accessible_label)
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if disabled {
            wash(theme.text_secondary, 0.12, theme.card, reduce_transparency)
        } else {
            theme.control_off
        })
        .on_press(move |state: &mut BrowserState| {
            state.transfer_context_selection_to(mode, destination.clone())
        })
        .child(text(visible_label).font(type_::LABEL).color(if disabled {
            theme.text_secondary
        } else {
            theme.text
        }))
}

fn delete_context_menu_item(
    label: &'static str,
    key: &'static str,
    permanent: bool,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("menuitem")
        .label(label)
        .focusable(true)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(theme.control_off)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            if let Some(pane) = state.context_menu_pane {
                state.set_active_pane(pane);
            }
            state.dismiss_context_menu();
            begin_delete_from_ui(state, permanent, tx);
        })
        .child(text(label).font(type_::LABEL).color(theme.text))
}

fn tab_context_menu_panel(state: &BrowserState, theme: &Theme, size: [f32; 2]) -> Option<El> {
    if !state.settings.enable_tabs {
        return None;
    }
    let target = state.tab_context_menu_target.as_deref()?;
    let tab = state.tabs.iter().find(|tab| tab.id == target)?;
    let index = state.tabs.iter().position(|tab| tab.id == target)?;
    let (left, top) = state.tab_context_menu_point?;
    let left = left.min((size[0] - 256.0).max(8.0));
    let top = top.min((size[1] - 164.0).max(8.0));
    let title = if shell_home::is_home_path(&tab.path) {
        "Home".to_owned()
    } else {
        std::path::Path::new(&tab.path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| tab.path.clone())
    };
    let menu_label = format!("Actions for {title} tab");
    let close_disabled = state.tabs.len() <= 1;
    let close_right_disabled = index + 1 >= state.tabs.len();
    let duplicate_disabled = state.tabs.len() >= 100;
    Some(
        col()
            .key("tab-context-menu")
            .role("menu")
            .label(menu_label)
            .focus_group()
            .absolute(left, top)
            .w(248.0)
            .px(6.0)
            .py(6.0)
            .gap(2.0)
            .glass(state, theme.card, Glass::Menu)
            .border(1.0, theme.card_border)
            .radius(tok::radius::MD)
            .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
                state.dismiss_tab_context_menu(tx)
            })
            .child(tab_context_menu_item(
                "Close Tab",
                "tab-menu-close",
                close_disabled,
                TabContextAction::Close,
                theme,
                state.settings.reduce_transparency,
            ))
            .child(tab_context_menu_item(
                "Close Other Tabs",
                "tab-menu-close-others",
                close_disabled,
                TabContextAction::CloseOthers,
                theme,
                state.settings.reduce_transparency,
            ))
            .child(tab_context_menu_item(
                "Close Tabs to the Right",
                "tab-menu-close-right",
                close_right_disabled,
                TabContextAction::CloseToRight,
                theme,
                state.settings.reduce_transparency,
            ))
            .child(tab_context_menu_item(
                "Duplicate Tab",
                "tab-menu-duplicate",
                duplicate_disabled,
                TabContextAction::Duplicate,
                theme,
                state.settings.reduce_transparency,
            )),
    )
}

fn status_bar_menu_panel(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.status_bar_menu_open {
        return None;
    }
    let flags = state.settings.status_bar_items;
    let items = [
        (
            StatusBarItem::Items,
            "Item Count",
            "status-bar-menu-items",
            flags.items,
        ),
        (
            StatusBarItem::Selected,
            "Selection Info",
            "status-bar-menu-selected",
            flags.selected,
        ),
        (
            StatusBarItem::Hidden,
            "Hidden Files",
            "status-bar-menu-hidden",
            flags.hidden,
        ),
        (
            StatusBarItem::Search,
            "Search Status",
            "status-bar-menu-search",
            flags.search,
        ),
        (
            StatusBarItem::Pane,
            "Active Pane",
            "status-bar-menu-pane",
            flags.pane,
        ),
        (
            StatusBarItem::ViewMode,
            "View Mode & Sort",
            "status-bar-menu-view-mode",
            flags.view_mode,
        ),
        (
            StatusBarItem::GitBranch,
            "Git Branch",
            "status-bar-menu-git-branch",
            flags.git_branch,
        ),
        (
            StatusBarItem::Clipboard,
            "Clipboard",
            "status-bar-menu-clipboard",
            flags.clipboard,
        ),
    ];
    let mut menu = col()
        .key("status-bar-menu")
        .role("menu")
        .label("Status bar items")
        .focus_group()
        .anchored("status-bar", Side::Top, Align::End, 8.0)
        .w(232.0)
        .px(6.0)
        .py(6.0)
        .gap(2.0)
        .glass(state, theme.card, Glass::Menu)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
            state.dismiss_status_bar_menu(tx)
        });
    for (item, label, key, checked) in items {
        menu = menu.child(status_bar_menu_item(item, label, key, checked, theme));
    }
    Some(menu)
}

fn status_bar_menu_item(
    item: StatusBarItem,
    label: &'static str,
    key: &'static str,
    checked: bool,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("menuitemcheckbox")
        .label(label)
        .focusable(true)
        .checked(checked)
        .focus_fill(theme.control_off)
        .h(32.0)
        .w_full()
        .px(10.0)
        .center_y()
        .radius(tok::radius::SM)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.toggle_status_bar_item(item, tx)
        })
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(if checked { "✓" } else { "" })
                        .w(12.0)
                        .font(type_::LABEL)
                        .color(theme.text),
                )
                .child(text(label).font(type_::LABEL).color(theme.text)),
        )
}

fn tab_context_menu_item(
    label: &'static str,
    key: &'static str,
    disabled: bool,
    action: TabContextAction,
    theme: &Theme,
    reduce_transparency: bool,
) -> El {
    el().key(key)
        .role("menuitem")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .focus_fill(theme.control_off)
        .h(32.0)
        .w_full()
        .px(10.0)
        .center_y()
        .radius(tok::radius::SM)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.run_tab_context_action(action, tx)
        })
        .child(text(label).font(type_::LABEL).color(if disabled {
            wash(theme.text_secondary, 0.55, theme.card, reduce_transparency)
        } else {
            theme.text
        }))
}

fn context_menu_item(
    label: &'static str,
    key: &'static str,
    focused: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
) -> El {
    context_menu_item_with_tx(label, key, focused, move |state, _tx| action(state), theme)
}

fn context_menu_item_with_tx(
    label: &'static str,
    key: &'static str,
    focused: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("menuitem")
        .label(label)
        .focusable(true)
        .focus_selected(focused)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(theme.control_off)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(label).font(type_::LABEL).color(theme.text))
}

fn context_menu_item_with_availability(
    label: &'static str,
    key: &'static str,
    unavailable_reason: Option<&'static str>,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
    reduce_transparency: bool,
) -> El {
    let disabled = unavailable_reason.is_some();
    let accessible_label =
        unavailable_reason.map_or_else(|| label.to_owned(), |reason| format!("{label}; {reason}"));
    let foreground = if disabled {
        theme.text_secondary
    } else {
        theme.text
    };
    el().key(key)
        .role("menuitem")
        .label(accessible_label)
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if disabled {
            wash(theme.text_secondary, 0.12, theme.card, reduce_transparency)
        } else {
            theme.control_off
        })
        .on_press(move |state: &mut BrowserState| {
            if !disabled {
                action(state);
            }
        })
        .child(text(label).font(type_::LABEL).color(foreground))
}

fn recovery_panel(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let mut records = col().key("recovery-record-list").w_full().gap(6.0);
    if state.recovery_records.is_empty() {
        records = records.child(
            text("No unfinished recovery records.")
                .key("recovery-empty")
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .w_full(),
        );
    } else {
        for record in &state.recovery_records {
            let record_id = record.id.clone();
            let busy = state.recovery_busy();
            let busy_record = state.recovery_busy_record.as_deref() == Some(record.id.as_str());
            records = records.child(
                col()
                    .key(format!("recovery-item-{}", record.id))
                    .role("group")
                    .label(recovery_record_summary(record))
                    .w_full()
                    .gap(3.0)
                    .px(10.0)
                    .py(7.0)
                    .fill(theme.card)
                    .child(
                        text(format!("{} · {}", record.kind, record.status))
                            .key(format!("recovery-kind-status-{}", record.id))
                            .font(type_::LABEL)
                            .color(theme.text),
                    )
                    .child(recovery_paths_text("Sources", &record.source_paths, theme))
                    .child(recovery_paths_text(
                        "Destinations",
                        &record.destination_paths,
                        theme,
                    ))
                    .child(recovery_paths_text("Staging", &record.staging_paths, theme))
                    .child(recovery_paths_text("Backups", &record.backup_paths, theme))
                    .child(recovery_paths_text(
                        "Retained",
                        &record.retained_paths,
                        theme,
                    ))
                    .child(recovery_paths_text("Errors", &record.errors, theme))
                    .child(recovery_review_button(
                        record_id,
                        busy || busy_record,
                        theme,
                        state.settings.reduce_transparency,
                    )),
            );
        }
    }
    col()
        .key("recovery-panel")
        .role("region")
        .label("Transfer recovery review")
        .w_full()
        .h(310.0)
        .px(12.0)
        .py(6.0)
        .gap(6.0)
        .fill(theme.bg)
        .child(
            row()
                .key("recovery-header")
                .w_full()
                .h(36.0)
                .gap(8.0)
                .center_y()
                .child(
                    text("Transfer recovery")
                        .font(type_::LABEL)
                        .color(theme.text)
                        .grow(1.0),
                )
                .child(button(
                    "Refresh",
                    "recovery-refresh",
                    state.recovery_busy(),
                    false,
                    |state| state.refresh_recovery(),
                    theme,
                    state.settings.reduce_transparency,
                    dark,
                )),
        )
        .child(
            row()
                .key("recovery-status")
                .role("status")
                .label(state.recovery_status.clone())
                .w_full()
                .h(28.0)
                .center_y()
                .child(
                    text(state.recovery_status.clone())
                        .font(type_::LABEL)
                        .color(theme.text_secondary)
                        .w_full()
                        .truncate(),
                ),
        )
        .child(
            col()
                .key("recovery-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(records),
        )
}

fn recovery_paths_text(label: &str, paths: &[String], theme: &Theme) -> El {
    let value = if paths.is_empty() {
        "None".to_owned()
    } else {
        paths.join(", ")
    };
    text(format!("{label}: {value}"))
        .font(type_::LABEL)
        .color(theme.text_secondary)
        .w_full()
        .wrap()
}

fn recovery_record_summary(record: &iyeris_core::recovery::RecoveryRecord) -> String {
    format!(
        "{} · {} · sources [{}] · destinations [{}] · staging [{}] · backups [{}] · retained [{}] · errors [{}]",
        record.kind,
        record.status,
        record.source_paths.join(", "),
        record.destination_paths.join(", "),
        record.staging_paths.join(", "),
        record.backup_paths.join(", "),
        record.retained_paths.join(", "),
        record.errors.join("; "),
    )
}

fn recovery_review_button(
    record_id: String,
    disabled: bool,
    theme: &Theme,
    reduce_transparency: bool,
) -> El {
    let key = format!("recovery-complete-{record_id}");
    el().key(key)
        .role("button")
        .label("Mark reviewed complete")
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if disabled {
            wash(theme.text_secondary, 0.12, theme.card, reduce_transparency)
        } else {
            theme.control_off
        })
        .on_press(move |state: &mut BrowserState| state.complete_recovery(record_id.clone()))
        .child(
            text("Mark reviewed complete")
                .font(type_::LABEL)
                .color(if disabled {
                    theme.text_secondary
                } else {
                    theme.text
                }),
        )
}

#[allow(clippy::too_many_arguments)]
fn button(
    label: &'static str,
    key: &'static str,
    disabled: bool,
    checked: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
    reduce_transparency: bool,
    _dark: bool,
) -> El {
    button_with_action(
        label,
        label,
        key,
        disabled,
        checked,
        move |state, _| action(state),
        theme,
        reduce_transparency,
    )
}

#[allow(clippy::too_many_arguments)]
fn button_with_text(
    label: &'static str,
    visible_text: &'static str,
    key: &'static str,
    disabled: bool,
    checked: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
    reduce_transparency: bool,
) -> El {
    button_with_action(
        label,
        visible_text,
        key,
        disabled,
        checked,
        move |state, _| action(state),
        theme,
        reduce_transparency,
    )
}

#[allow(clippy::too_many_arguments)]
fn button_with_action(
    label: &'static str,
    visible_text: &'static str,
    key: &'static str,
    disabled: bool,
    checked: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
    theme: &Theme,
    reduce_transparency: bool,
) -> El {
    let fill = if disabled {
        wash(theme.text_secondary, 0.12, theme.card, reduce_transparency)
    } else if checked {
        theme.indicator
    } else {
        theme.control_off
    };
    let foreground = if disabled {
        theme.text_secondary
    } else if checked {
        theme.knob
    } else {
        theme.text
    };
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .checked(checked)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(fill)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(visible_text).font(type_::LABEL).color(foreground))
}

fn sidebar(state: &BrowserState, theme: &Theme, width: f32) -> El {
    let quick_access = sidebar_quick_access(state, theme);
    let mut locations = col()
        .key("sidebar-locations")
        .role("tree")
        .label("Folder locations")
        .focus_group()
        .w_full()
        .gap(3.0);
    for root in &state.sidebar_roots {
        locations = locations.child(sidebar_tree_node(root, state, theme));
    }
    let mut content = col()
        .key("sidebar-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(quick_access)
        .child(bookmark_section(state, theme));
    if state.settings.show_recent_files {
        content = content.child(recent_files_section(state, theme));
    }
    if state.settings.show_folder_tree {
        let collapsed = state.sidebar_section_collapsed("folder-tree");
        let mut folder_section = col()
            .key("sidebar-folder-tree-section")
            .role("group")
            .label("Folders")
            .w_full()
            .gap(3.0)
            .child(
                row()
                    .key("sidebar-folder-tree-header")
                    .w_full()
                    .h(32.0)
                    .center_y()
                    .child(sidebar_section_toggle(
                        state,
                        "folder-tree",
                        "Folders",
                        theme,
                    )),
            );
        if !collapsed {
            folder_section = folder_section.child(locations);
        }
        content = content.child(folder_section);
    }
    content = content.child(sidebar_drives_section(state, theme));
    col()
        .key("browser-sidebar")
        .role("region")
        .label("Sidebar")
        .w(width)
        .h_full()
        .px(10.0)
        .py(12.0)
        .gap(10.0)
        .fill(theme.card)
        .child(content)
}

fn sidebar_section_toggle(
    state: &BrowserState,
    id: &'static str,
    label: &'static str,
    theme: &Theme,
) -> El {
    let collapsed = state.sidebar_section_collapsed(id);
    let marker = if collapsed { "▸" } else { "▾" };
    el().key(format!("sidebar-section-toggle-{id}"))
        .role("button")
        .label(if collapsed {
            format!("Expand {label} section")
        } else {
            format!("Collapse {label} section")
        })
        .focusable(true)
        .expanded(!collapsed)
        .grow(1.0)
        .min_w(0.0)
        .h(32.0)
        .px(6.0)
        .center_y()
        .radius(tok::radius::SM)
        .fill(theme.card)
        .on_press(move |state: &mut BrowserState| state.toggle_sidebar_section(id))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(marker)
                        .font(shell_chrome::small_style(state))
                        .color(theme.text_secondary),
                )
                .child(text(label).font(type_::LABEL).color(theme.text_secondary)),
        )
}

fn sidebar_drives_section(state: &BrowserState, theme: &Theme) -> El {
    let collapsed = state.sidebar_section_collapsed("drives");
    let mut section = col()
        .key("sidebar-drives")
        .role("group")
        .label("Drives")
        .w_full()
        .gap(3.0)
        .child(
            row()
                .key("sidebar-drives-header")
                .w_full()
                .h(32.0)
                .center_y()
                .child(sidebar_section_toggle(state, "drives", "Drives", theme)),
        );
    if collapsed {
        return section;
    }
    if state.sidebar_drives_loading {
        return section.child(
            text("Loading drives…")
                .key("sidebar-drives-loading")
                .role("status")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    if let Some(error) = &state.sidebar_drives_error {
        return section.child(
            text(format!("Drives unavailable: {error}"))
                .key("sidebar-drives-error")
                .role("status")
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .wrap(),
        );
    }
    if state.sidebar_drives.is_empty() {
        return section.child(
            text("No drives available")
                .key("sidebar-drives-empty")
                .role("status")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    for drive in &state.sidebar_drives {
        let mount_point = drive.mount_point.clone();
        let label = drive.name.clone();
        section = section.child(
            el().key(format!("sidebar-drive-{}", drive.id))
                .role("button")
                .label(format!("Open drive {label}"))
                .focusable(true)
                .h(30.0)
                .px(6.0)
                .center_y()
                .radius(tok::radius::SM)
                .fill(if state.current_path == drive.mount_point {
                    theme.control_track
                } else {
                    theme.card
                })
                .on_press(move |state: &mut BrowserState| state.navigate(mount_point.clone()))
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(rune::icon(&DRIVE_MARK, 16.0))
                        .child(text(label).font(type_::BODY).color(theme.text).truncate()),
                ),
        );
    }
    section
}

fn sidebar_quick_access(state: &BrowserState, theme: &Theme) -> El {
    let mut items = col().key("sidebar-quick-access-items").w_full().gap(2.0);
    for item in shell_home::sidebar_quick_access_items(state) {
        let key = format!("sidebar-quick-access-{}", item.id);
        let current = if item.id == "home" {
            state.is_home()
        } else {
            state
                .sidebar_tree
                .get(&format!("location-{}", item.id))
                .is_some_and(|location| location.path == state.current_path)
        };
        let id = item.id.clone();
        let fill = if current {
            theme.control_track
        } else {
            theme.card
        };
        items = items.child(
            el().key(key)
                .role("button")
                .label(format!("Navigate to {}", item.label))
                .focusable(true)
                .focus_selected(current)
                .w_full()
                .h(30.0)
                .px(7.0)
                .radius(tok::radius::SM)
                .fill(fill)
                .on_press(move |state: &mut BrowserState| state.activate_sidebar_quick_access(&id))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(rune::icon(shell_home::quick_access_mark(&item.id), 16.0))
                        .child(
                            text(item.label)
                                .font(shell_chrome::body_style(state))
                                .color(theme.text)
                                .truncate(),
                        ),
                ),
        );
    }
    col()
        .key("sidebar-quick-access")
        .role("group")
        .label("Quick Access")
        .w_full()
        .gap(4.0)
        .child(
            text("Quick Access")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(items)
}

fn bookmark_section(state: &BrowserState, theme: &Theme) -> El {
    let collapsed = state.sidebar_section_collapsed("bookmarks");
    let is_bookmarked = state
        .settings
        .bookmarks
        .iter()
        .any(|path| path == &state.current_path);
    let mut section = col()
        .key("sidebar-bookmarks")
        .role("group")
        .label("Bookmarks")
        .w_full()
        .gap(3.0)
        .child(
            row()
                .key("sidebar-bookmarks-header")
                .w_full()
                .h(32.0)
                .center_y()
                .gap(4.0)
                .child(sidebar_section_toggle(
                    state,
                    "bookmarks",
                    "Bookmarks",
                    theme,
                ))
                .child(button_with_text(
                    if is_bookmarked {
                        "Remove Bookmark"
                    } else {
                        "Bookmark Folder"
                    },
                    if is_bookmarked { "×" } else { "+" },
                    "bookmark-current",
                    state.loading || state.listing_error.is_some(),
                    is_bookmarked,
                    |state| state.toggle_current_bookmark(),
                    theme,
                    state.settings.reduce_transparency,
                )),
        );
    if collapsed {
        return section;
    }
    if state.settings.bookmarks.is_empty() {
        section = section.child(
            text("No bookmarks")
                .key("bookmark-empty")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
        return section;
    }
    for (index, path) in state.settings.bookmarks.iter().take(500).enumerate() {
        let navigable = std::path::Path::new(path).is_absolute();
        let current = path == &state.current_path;
        let folder_name = std::path::Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| path.clone());
        let label = if navigable {
            folder_name.clone()
        } else {
            format!("Invalid bookmark · {path}")
        };
        let bookmark_path = path.clone();
        let remove_path = path.clone();
        section = section.child(
            row()
                .key(format!("sidebar-bookmark-row-{index}"))
                .role("listitem")
                .w_full()
                .h(30.0)
                .gap(3.0)
                .center_y()
                .child(
                    el().key(format!("sidebar-bookmark-{index}"))
                        .role("button")
                        .label(label.clone())
                        .focusable(true)
                        .disabled(!navigable)
                        .checked(current)
                        .grow(1.0)
                        .min_w(0.0)
                        .h(28.0)
                        .px(6.0)
                        .center_y()
                        .fill(if !navigable {
                            wash(
                                theme.text_secondary,
                                0.12,
                                theme.card,
                                state.settings.reduce_transparency,
                            )
                        } else if current {
                            theme.control_track
                        } else {
                            theme.card
                        })
                        .on_press(move |state: &mut BrowserState| {
                            state.navigate_bookmark(bookmark_path.clone());
                        })
                        .child(
                            text(label)
                                .font(type_::BODY)
                                .color(if navigable {
                                    theme.text
                                } else {
                                    theme.text_secondary
                                })
                                .truncate(),
                        ),
                )
                .child(
                    el().key(format!("sidebar-bookmark-remove-{index}"))
                        .role("button")
                        .label(format!("Remove bookmark for {folder_name}"))
                        .focusable(true)
                        .size(24.0, 28.0)
                        .center()
                        .on_press(move |state: &mut BrowserState| {
                            state.remove_bookmark(&remove_path);
                        })
                        .child(text("×").font(type_::LABEL).color(theme.text_secondary)),
                ),
        );
    }
    section
}

fn recent_files_section(state: &BrowserState, theme: &Theme) -> El {
    let collapsed = state.sidebar_section_collapsed("recents");
    let mut section = col()
        .key("sidebar-recents")
        .role("group")
        .label("Recent files")
        .w_full()
        .gap(3.0)
        .child(
            row()
                .key("sidebar-recents-header")
                .w_full()
                .h(32.0)
                .center_y()
                .child(sidebar_section_toggle(state, "recents", "Recent", theme)),
        );
    if collapsed {
        return section;
    }
    if state.settings.recent_files.is_empty() {
        return section.child(
            text("No recent files")
                .key("sidebar-recents-empty")
                .role("status")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    for (index, path) in state
        .settings
        .recent_files
        .iter()
        .take(crate::shell::MAX_RECENT_FILES)
        .enumerate()
    {
        let file_path = std::path::Path::new(path);
        let navigable =
            file_path.is_absolute() && file_path.parent().is_some_and(|p| p.is_absolute());
        let label = match (file_path.file_name(), file_path.parent()) {
            (Some(name), Some(parent)) if navigable => {
                let name = name.to_string_lossy();
                let parent = parent
                    .file_name()
                    .map(|value| value.to_string_lossy().into_owned())
                    .unwrap_or_else(|| parent.to_string_lossy().into_owned());
                format!("{name} · {parent}")
            }
            _ => format!("Invalid recent path · {path}"),
        };
        let recent_path = path.clone();
        section = section.child(
            el().key(format!("sidebar-recent-{index}"))
                .role("button")
                .label(format!("{label}; navigate to containing folder"))
                .focusable(true)
                .disabled(!navigable)
                .h(28.0)
                .px(6.0)
                .center_y()
                .fill(if navigable {
                    theme.card
                } else {
                    wash(
                        theme.text_secondary,
                        0.12,
                        theme.card,
                        state.settings.reduce_transparency,
                    )
                })
                .on_press(move |state: &mut BrowserState| {
                    state.navigate_recent_file(recent_path.clone());
                })
                .child(
                    text(label)
                        .font(type_::BODY)
                        .color(if navigable {
                            theme.text
                        } else {
                            theme.text_secondary
                        })
                        .truncate(),
                ),
        );
    }
    section
}

fn sidebar_tree_node(node_key: &str, state: &BrowserState, theme: &Theme) -> El {
    let Some(node) = state.sidebar_tree.get(node_key) else {
        return el();
    };
    let synthetic_home = node.path.starts_with("iyeris://");
    let toggle = if synthetic_home {
        el().size(24.0, 28.0).a11y_hidden()
    } else {
        let toggle_key = format!("sidebar-expand-{}", node.key);
        let toggle_label = if node.expanded {
            format!("Collapse {}", node.label)
        } else {
            format!("Expand {}", node.label)
        };
        let key = node.key.clone();
        let marker = if node.loading {
            "…"
        } else if node.expanded {
            "▾"
        } else {
            "▸"
        };
        el().key(toggle_key)
            .role("button")
            .label(toggle_label)
            .focusable(true)
            .expanded(node.expanded)
            .size(24.0, 28.0)
            .center()
            .on_press(move |state: &mut BrowserState| state.toggle_sidebar_folder(key.clone()))
            .child(
                text(marker)
                    .font(shell_chrome::small_style(state))
                    .color(theme.text_secondary),
            )
    };

    let navigation_key = if node.depth == 0 {
        node.key.clone()
    } else {
        format!("sidebar-tree-{}", node.key)
    };
    let navigation_path = node.path.clone();
    let current = if synthetic_home {
        state.is_home()
    } else {
        node.path == state.current_path
    };
    let tree_icon = rune::icon(
        shell_folder_icon_picker::folder_icon(
            &state.settings,
            &node.path,
            !synthetic_home && !node.is_broken_symlink && !node.is_app_bundle,
        ),
        16.0,
    )
    .key(format!("sidebar-tree-icon-{}", node.key))
    .color(if current {
        theme.knob
    } else {
        shell_folder_icon_picker::folder_tint(&state.settings, theme, theme.text_secondary)
    })
    .a11y_hidden();
    let navigation = el()
        .key(navigation_key)
        .role("treeitem")
        .label(node.label.clone())
        .focusable(true)
        .focus_selected(current)
        .expanded(node.expanded)
        .grow(1.0)
        .min_w(0.0)
        .h(28.0)
        .px(6.0)
        .radius(tok::radius::SM)
        .center_y()
        .fill(if current {
            theme.control_track
        } else {
            theme.card
        })
        .on_press(move |state: &mut BrowserState| {
            if synthetic_home {
                state.navigate_home();
            } else {
                state.navigate(navigation_path.clone());
            }
        })
        .child(
            row().w_full().gap(7.0).center_y().child(tree_icon).child(
                text(node.label.clone())
                    .font(shell_chrome::body_style(state))
                    .color(theme.text)
                    .truncate(),
            ),
        );
    let legacy_spacing = state.settings.use_legacy_tree_spacing;
    let indentation = tree_row_indentation(node.depth, legacy_spacing);
    let mut branch = col()
        .key(format!("sidebar-branch-{}", node.key))
        .w_full()
        .gap(2.0)
        .child(
            row()
                .key(format!("sidebar-row-{}", node.key))
                .w_full()
                .h(30.0)
                .pl(indentation)
                .gap(2.0)
                .center_y()
                .child(toggle)
                .child(navigation),
        );
    if node.loading {
        branch = branch.child(
            text("Loading folders…")
                .key(format!("sidebar-loading-{}", node.key))
                .role("status")
                .label(format!("Loading folders in {}", node.label))
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .pl(indentation + 28.0),
        );
    }
    if let Some(error) = &node.error {
        branch = branch.child(
            text(format!("Could not load folders: {error}"))
                .key(format!("sidebar-error-{}", node.key))
                .role("alert")
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .pl(indentation + 28.0)
                .wrap(),
        );
    }
    if node.expanded && !node.children.is_empty() {
        let mut children = col()
            .key(format!("sidebar-children-{}", node.key))
            .role("group")
            .label(format!("Folders in {}", node.label))
            .w_full()
            .gap(2.0);
        for child_key in &node.children {
            children = children.child(sidebar_tree_node(child_key, state, theme));
        }
        if legacy_spacing {
            // v3's `.tree-children` under legacy spacing: a 10 px margin, a 1 px left rule, and
            // 6 px of padding. The margin is padding on the outer column so the group stays
            // full width.
            children = children
                .border_sides([0.0, 0.0, 0.0, LEGACY_TREE_RULE_WIDTH], theme.separator)
                .border_layout()
                .pl(LEGACY_TREE_CHILD_PADDING);
            branch = branch.child(col().w_full().pl(LEGACY_TREE_CHILD_MARGIN).child(children));
        } else {
            branch = branch.child(children);
        }
    }
    branch
}

/// Left indent of a sidebar tree row. The default keeps the v4 spacing. Legacy spacing matches
/// v3's `--tree-item-depth` rule: `5px + min(depth * 11px, 110px)`.
fn tree_row_indentation(depth: usize, legacy_spacing: bool) -> f32 {
    if legacy_spacing {
        5.0 + (depth as f32 * 11.0).min(110.0)
    } else {
        depth as f32 * 12.0 + 2.0
    }
}

fn dual_pane_layout(state: &BrowserState, left_body: El, theme: &Theme, dark: bool) -> El {
    let left_active = state.settings.active_pane == ActivePane::Left;
    let left_header = row()
        .key("dual-pane-left-header")
        .role("group")
        .label("Left pane controls")
        .w_full()
        .h(34.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .fill(theme.card)
        .child(text("Left pane").font(type_::LABEL).color(theme.text))
        .child(
            text(state.current_path.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .grow(1.0)
                .truncate(),
        )
        .child(pane_button(
            "dual-pane-left-activate",
            "Activate left pane",
            left_active,
            |state| state.set_active_pane(ActivePane::Left),
            theme,
        ));
    let left = col()
        .key("dual-pane-left")
        .role("region")
        .label("Left file pane")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.bg)
        .child(left_header)
        .child(left_body.grow(1.0).min_w(0.0).min_h(0.0));
    row()
        .key("dual-pane-layout")
        .role("group")
        .label("Dual pane file browser")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.bg)
        .child(left)
        .child(el().key("dual-pane-divider").w(1.0).fill(theme.card_border))
        .child(dual_pane_right(state, theme, dark))
}

fn dual_pane_right(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let pane_path_snapshot = state.dual_pane.path.clone();
    let background_hovered =
        file_drop::target_hovered(state, ActivePane::Right, &pane_path_snapshot);
    let active = state.settings.active_pane == ActivePane::Right;
    let can_navigate_up = std::path::Path::new(&state.dual_pane.path)
        .parent()
        .is_some_and(|parent| parent != std::path::Path::new(&state.dual_pane.path));
    let source_loading = if active {
        state.dual_pane.loading
    } else {
        state.loading
    };
    let can_transfer = !source_loading
        && !transfer_enqueue_blocked(state)
        && !state.active_pane_selection().is_empty();
    let heading = row()
        .key("dual-pane-right-header")
        .role("group")
        .label("Right pane controls")
        .w_full()
        .h(34.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .fill(theme.card)
        .child(
            text("Right pane")
                .font(type_::LABEL)
                .color(theme.text)
                .grow(1.0),
        )
        .child(pane_button(
            "dual-pane-right-activate",
            "Activate right pane",
            active,
            |state| state.set_active_pane(ActivePane::Right),
            theme,
        ));
    let navigation = row()
        .key("dual-pane-right-navigation")
        .role("group")
        .label("Right pane navigation")
        .w_full()
        .h(34.0)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .fill(theme.bg)
        .child(pane_icon_button(
            "dual-pane-right-back",
            "Back in right pane",
            state.dual_pane.history_index == 0,
            "‹",
            |state| state.back_dual_pane(),
            theme,
        ))
        .child(pane_icon_button(
            "dual-pane-right-forward",
            "Forward in right pane",
            state.dual_pane.history_index + 1 >= state.dual_pane.history.len(),
            "›",
            |state| state.forward_dual_pane(),
            theme,
        ))
        .child(pane_icon_button(
            "dual-pane-right-up",
            "Go to parent folder in right pane",
            !can_navigate_up,
            "↑",
            |state| state.up_dual_pane(),
            theme,
        ))
        .child(pane_icon_button(
            "dual-pane-right-refresh",
            "Refresh right pane",
            state.dual_pane.loading,
            "↻",
            |state| state.refresh_dual_pane(),
            theme,
        ))
        .child(pane_icon_button(
            "dual-pane-right-sync",
            "Sync right pane to left folder",
            false,
            "⇄",
            |state| state.sync_dual_pane_to_left(),
            theme,
        ));
    let path_input = text_input(&state.dual_pane.path_edit, shell_chrome::body_style(state))
        .key("dual-pane-right-path-input")
        .label("Right pane folder path")
        .single_line()
        .grow(1.0)
        .min_w(40.0)
        .h(30.0)
        .color(theme.text)
        .placeholder("Enter a folder path", theme.text_secondary)
        .on_edit(|state: &mut BrowserState| &mut state.dual_pane.path_edit)
        .on_submit(|state: &mut BrowserState, tx: &mut Tx| {
            state.navigate_dual_pane_address();
            tx.focus("dual-pane-right-list", true);
        });
    let browse = el()
        .key("dual-pane-right-browse")
        .role("button")
        .label("Browse to a right pane folder path")
        .focusable(true)
        .checked(false)
        .w(34.0)
        .h(30.0)
        .center()
        .radius(tok::radius::MD)
        .fill(theme.control_off)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            state.dual_pane.path_edit.focused = true;
            tx.focus_when_shown("dual-pane-right-path-input", true);
        })
        .child(text("…").font(type_::LABEL).color(theme.text));
    let path_row = row()
        .key("dual-pane-right-path-row")
        .w_full()
        .h(38.0)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .fill(theme.bg)
        .child(path_input)
        .child(browse);
    let actions = row()
        .key("dual-pane-right-actions")
        .role("group")
        .label("Dual pane actions")
        .w_full()
        .h(36.0)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .fill(theme.bg)
        .child(pane_text_button(
            "dual-pane-right-open-here",
            "Open Here",
            "Open the right folder in the left pane",
            false,
            |state| state.open_dual_pane_here(),
            theme,
        ))
        .child(pane_text_button_tx(
            "dual-pane-copy-to-other",
            "Copy ↔",
            "Copy selected items to the other pane",
            !can_transfer,
            |state, _tx| {
                state.transfer_selection_to_other_pane(shell::ClipboardMode::Copy);
            },
            theme,
        ))
        .child(pane_text_button_tx(
            "dual-pane-move-to-other",
            "Move ↔",
            "Move selected items to the other pane",
            !can_transfer,
            |state, _tx| {
                state.transfer_selection_to_other_pane(shell::ClipboardMode::Cut);
            },
            theme,
        ));
    let rows = col()
        .key("dual-pane-right-list")
        .role("listbox")
        .label("Right pane files")
        .focusable(true)
        .on_key(shell::handle_file_entry_key)
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows_version((state.dual_pane.list_version, state.git_status_version()))
        .virtual_rows(
            state.dual_pane.items.len(),
            34.0,
            |state: &BrowserState, index| {
                state
                    .dual_pane
                    .items
                    .get(index)
                    .map(|item| Cow::Owned(format!("dual-pane-right-{}", shell::item_key(item))))
                    .unwrap_or_else(|| Cow::Borrowed("dual-pane-right-missing-entry"))
            },
            move |state: &BrowserState, index| dual_pane_right_row(state, index, dark),
        );
    let list_viewport = col()
        .key("dual-pane-right-scroll")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .on_secondary_press(|state: &mut BrowserState, _, _| {
            state.show_background_context_menu(ActivePane::Right);
        })
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_scroll_offset(state.hover_card_scroll_handler())
        .child(rows);
    let list_viewport = file_drop::background_target(
        list_viewport,
        state,
        ActivePane::Right,
        pane_path_snapshot.clone(),
        pane_path_snapshot.clone(),
    );
    let list = col()
        .key("dual-pane-right-content")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(if background_hovered {
            wash(
                theme.indicator,
                0.08,
                theme.bg,
                state.settings.reduce_transparency,
            )
        } else {
            theme.bg
        })
        .child(list_viewport)
        .child(dual_pane_status(state, theme));
    let list = file_drop::background_target(
        list,
        state,
        ActivePane::Right,
        pane_path_snapshot.clone(),
        pane_path_snapshot,
    );
    col()
        .key("dual-pane-right")
        .role("region")
        .label("Right file pane")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.bg)
        .border_sides([0.0, 0.0, 0.0, 1.0], theme.card_border)
        .child(heading)
        .child(navigation)
        .child(path_row)
        .child(actions)
        .child(list)
}

fn dual_pane_status(state: &BrowserState, theme: &Theme) -> El {
    if let Some(error) = &state.dual_pane.error {
        return el()
            .key("dual-pane-right-error")
            .role("alert")
            .label(error.clone())
            .w_full()
            .px(12.0)
            .py(10.0)
            .child(
                text(error.clone())
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            );
    }
    let message = if state.dual_pane.loading {
        "Loading folder…"
    } else if state.dual_pane.items.is_empty() {
        "This folder is empty"
    } else {
        return el().size(0.0, 0.0);
    };
    el().key("dual-pane-right-empty")
        .role("status")
        .label(message)
        .w_full()
        .px(12.0)
        .py(10.0)
        .child(text(message).font(type_::LABEL).color(theme.text_secondary))
}

fn dual_pane_right_row(state: &BrowserState, index: usize, dark: bool) -> El {
    let Some(item) = state.dual_pane.items.get(index) else {
        return el();
    };
    let selected = state
        .dual_pane
        .selected_paths
        .iter()
        .any(|path| path == &item.path);
    let theme = app_theme(state, dark);
    let path = item.path.clone();
    let drag_path = path.clone();
    let drop_path = path.clone();
    let context_path = path.clone();
    let double_path = path.clone();
    let entry_key = format!("dual-pane-right-{}", shell::item_key(item));
    let kind = list_item_kind(item);
    let modified = shell::format_local_short_date(item.modified);
    let label = format!("{}, {}, {modified}", item.name, kind);
    let name = item.name.clone();
    let display_name = shell::display_file_name(
        &item.name,
        item.is_directory,
        state.settings.show_file_extensions,
    );
    let is_directory = item.is_directory;
    let is_symlink = item.is_symlink;
    let hover_target = hover_card::target(
        state,
        hover_card::HoverCardEntry {
            anchor_key: entry_key.clone(),
            path: path.clone(),
            name: name.clone(),
            size: item.size,
            modified: item.modified,
            is_directory,
            kind: list_item_kind(item),
            pane: ActivePane::Right,
            owner_path: state.dual_pane.path.clone(),
        },
    );
    let drag_anchor_key = entry_key.clone();
    let drop_hovered = file_drop::target_hovered(state, ActivePane::Right, &item.path);
    let status_badge = shell_chrome::git_status_badge(
        state,
        format!("git-status-dual-right-{}", shell::item_key(item)),
        &item.path,
        selected,
        &theme,
    );
    let name_key = format!("dual-pane-right-name-{}", shell::item_key(item));
    let modified_key = format!("dual-pane-right-modified-{}", shell::item_key(item));
    let checkbox_path = path.clone();
    let row = row()
        .key(entry_key.clone())
        .role("option")
        .label(label)
        .focusable(true)
        .focus_selected(selected)
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .fill(if drop_hovered {
            wash(
                theme.indicator,
                0.42,
                theme.card,
                state.settings.reduce_transparency,
            )
        } else if selected {
            theme.indicator
        } else {
            theme.bg
        })
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.clear_hover_card();
            state.select_dual_item(path.clone(), tx.mods());
        })
        .on_key(shell::handle_file_entry_key)
        .on_secondary_press(move |state: &mut BrowserState, _, _| {
            state.clear_hover_card();
            state.show_context_menu_for_item_in_pane(context_path.clone(), ActivePane::Right);
        })
        .on_double_press_tx(move |state: &mut BrowserState, _| {
            state.open_dual_item(double_path.clone(), is_directory, is_symlink);
        })
        .child(selection_checkbox(
            state,
            selected,
            format!("file-checkbox-{entry_key}"),
            name.clone(),
            checkbox_path,
            ActivePane::Right,
            &theme,
        ))
        .child(entry_mark(state, item, selected, 16.0, &entry_key, &theme))
        .child(
            text(display_name.clone())
                .key(name_key)
                .label(display_name)
                .font(shell_chrome::body_style(state))
                .color(if selected { theme.knob } else { theme.text })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text(modified.clone())
                .key(modified_key)
                .label(modified)
                .font(shell_chrome::small_style(state))
                .color(if selected {
                    theme.knob
                } else {
                    theme.text_secondary
                })
                .w(96.0)
                .single_line()
                .truncate(),
        )
        .child(status_badge.unwrap_or_else(el));
    let row = hover_card::attach(row, hover_target);
    let row = file_drop::drag_source(row, ActivePane::Right, drag_path, drag_anchor_key);
    file_drop::entry_target(
        row,
        state,
        ActivePane::Right,
        state.dual_pane.path.clone(),
        drop_path,
        is_directory,
    )
}

fn pane_button(
    key: &'static str,
    label: &'static str,
    checked: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .checked(checked)
        .w(34.0)
        .h(28.0)
        .px(4.0)
        .center()
        .radius(tok::radius::MD)
        .fill(if checked {
            theme.indicator
        } else {
            theme.control_off
        })
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(if checked { "●" } else { "○" })
                .font(type_::LABEL)
                .color(if checked { theme.knob } else { theme.text }),
        )
}

fn pane_icon_button(
    key: &'static str,
    label: &'static str,
    disabled: bool,
    icon: &'static str,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .w(30.0)
        .h(28.0)
        .center()
        .radius(tok::radius::MD)
        .fill(theme.control_off)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(text(icon).font(type_::LABEL).color(theme.text))
}

fn pane_text_button(
    key: &'static str,
    label: &'static str,
    a11y_label: &'static str,
    disabled: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("button")
        .label(a11y_label)
        .focusable(true)
        .disabled(disabled)
        .h(28.0)
        .px(6.0)
        .center()
        .radius(tok::radius::MD)
        .fill(theme.control_off)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(text(label).font(type_::LABEL).color(theme.text))
}

fn pane_text_button_tx(
    key: &'static str,
    label: &'static str,
    a11y_label: &'static str,
    disabled: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("button")
        .label(a11y_label)
        .focusable(true)
        .disabled(disabled)
        .h(28.0)
        .px(6.0)
        .center()
        .radius(tok::radius::MD)
        .fill(theme.control_off)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(label).font(type_::LABEL).color(theme.text))
}

const LIST_COLUMN_RESIZE_GRIP_WIDTH: f32 = 12.0;

fn list(
    state: &BrowserState,
    cx: &Cx<BrowserState>,
    theme: &Theme,
    dark: bool,
    body_width: f32,
) -> El {
    let row_height = shell_chrome::row_height(state);
    let pane_path_snapshot = state.current_path.clone();
    let background_hovered =
        file_drop::target_hovered(state, ActivePane::Left, &pane_path_snapshot);
    let width = cx
        .layout_size(LIST_VIEWPORT)
        .map_or(body_width, |size| size[0]);
    let header_height = if state.settings.large_text {
        38.0
    } else {
        30.0
    };
    let mut widths = [
        state.list_column_width(ListColumn::Name),
        state.list_column_width(ListColumn::Kind),
        state.list_column_width(ListColumn::Size),
        state.list_column_width(ListColumn::Modified),
    ];
    // Match v3's minmax(name, 1fr) track during normal layout and live resize preview.
    let fixed_columns = widths[1] + widths[2] + widths[3];
    widths[0] = widths[0].max(width.max(0.0) - fixed_columns);
    let columns_width = widths.iter().sum::<f32>();
    let content_width = columns_width.max(width.max(0.0));
    let header = list_header(state, theme, widths, content_width, header_height);

    let viewport = col()
        .key(LIST_VIEWPORT)
        .role("table")
        .label("Files")
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(if background_hovered {
            wash(
                theme.indicator,
                0.08,
                theme.bg,
                state.settings.reduce_transparency,
            )
        } else {
            theme.bg
        })
        .on_secondary_press(|state: &mut BrowserState, _, _| {
            state.show_background_context_menu(ActivePane::Left);
        })
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_xy()
        .on_scroll_offset(state.list_scroll_offset_handler())
        .chain_scroll_offset(state.hover_card_scroll_handler())
        .child(
            col()
                .key("file-list-content")
                .w(content_width)
                .min_h(0.0)
                .child(header)
                .child(
                    col()
                        .key("browser-list-rows")
                        .role("rowgroup")
                        .w(content_width)
                        .growth(GrowthSpec::default())
                        .virtual_rows_version((state.list_version, state.git_status_version()))
                        .virtual_rows(
                            state.items.len(),
                            row_height,
                            list_key,
                            move |state: &BrowserState, index| {
                                list_row(state, index, dark, widths, content_width)
                            },
                        ),
                ),
        );
    let viewport = file_drop::background_target(
        viewport,
        state,
        ActivePane::Left,
        pane_path_snapshot.clone(),
        pane_path_snapshot.clone(),
    );
    let panel = col()
        .key("browser-list-panel")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(if background_hovered {
            wash(
                theme.indicator,
                0.08,
                theme.bg,
                state.settings.reduce_transparency,
            )
        } else {
            theme.bg
        })
        .child(viewport)
        .child(empty_or_error(state, theme));
    file_drop::background_target(
        panel,
        state,
        ActivePane::Left,
        pane_path_snapshot.clone(),
        pane_path_snapshot,
    )
}

fn list_header(
    state: &BrowserState,
    theme: &Theme,
    widths: [f32; 4],
    content_width: f32,
    header_height: f32,
) -> El {
    row()
        .key("file-list-header")
        .role("row")
        .w(content_width)
        .h(header_height)
        .center_y()
        .fill(theme.card)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.card_border)
        .sticky_top(0.0)
        .child(list_column_header(
            state,
            theme,
            ListColumn::Name,
            widths[0],
            header_height,
        ))
        .child(list_column_header(
            state,
            theme,
            ListColumn::Kind,
            widths[1],
            header_height,
        ))
        .child(list_column_header(
            state,
            theme,
            ListColumn::Size,
            widths[2],
            header_height,
        ))
        .child(list_column_header(
            state,
            theme,
            ListColumn::Modified,
            widths[3],
            header_height,
        ))
}

fn list_column_header(
    state: &BrowserState,
    theme: &Theme,
    column: ListColumn,
    column_width: f32,
    header_height: f32,
) -> El {
    let (header_key, resize_key, title) = match column {
        ListColumn::Name => ("list-header-name", "resize-name", "Name"),
        ListColumn::Kind => ("list-header-type", "resize-type", "Kind"),
        ListColumn::Size => ("list-header-size", "resize-size", "Size"),
        ListColumn::Modified => ("list-header-modified", "resize-modified", "Modified"),
    };
    let sorted = list_column_sort_direction(state, column);
    let sort_width = (column_width - LIST_COLUMN_RESIZE_GRIP_WIDTH).max(1.0);
    let mut header = row()
        .key(header_key)
        .role("columnheader")
        .label(title)
        .focusable(true)
        .sorted(sorted)
        .w(sort_width)
        .h(header_height)
        .px(10.0)
        .gap(if matches!(column, ListColumn::Name) {
            8.0
        } else {
            6.0
        })
        .center_y()
        .on_press(move |state: &mut BrowserState| state.sort_list_column(column))
        .on_key(
            move |state: &mut BrowserState, event: &KeyEvent, _tx: &mut Tx| {
                if event.key == Key::Enter || event.key == Key::Text(" ".into()) {
                    state.sort_list_column(column);
                    true
                } else {
                    false
                }
            },
        );
    if matches!(column, ListColumn::Name) {
        header = header.child(el().size(16.0, 16.0).a11y_hidden());
    }
    header = header.child(
        text(title)
            .font(shell_chrome::small_style(state))
            .color(theme.text_secondary)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
    );
    if let Some(ascending) = sorted {
        header = header.child(
            text(if ascending { "↑" } else { "↓" })
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .a11y_hidden(),
        );
    }

    let width = column_width;
    let resize_key_for_focus = resize_key;
    let grip = el()
        .key(resize_key)
        .role("separator")
        .label(format!("Resize {title} column"))
        .focusable(true)
        .w(LIST_COLUMN_RESIZE_GRIP_WIDTH)
        .h(header_height)
        .center()
        .fill(theme.card)
        .a11y_value(format!("{width:.0} points"))
        .on_drag(
            move |state: &mut BrowserState, drag: &mut rune::Drag, _tx: &mut Tx| {
                if matches!(column, ListColumn::Name) {
                    state.resize_list_column_from(column, drag, column_width);
                } else {
                    state.resize_list_column(column, drag);
                }
            },
        )
        .on_key(
            move |state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                let delta = match event.key {
                    Key::Left => -12.0,
                    Key::Right => 12.0,
                    _ => return false,
                };
                state.set_list_column_width(column, width + delta);
                tx.focus(resize_key_for_focus, true);
                true
            },
        )
        .child(
            el().w(1.0)
                .h((header_height * 0.64).max(16.0))
                .fill(theme.separator),
        );

    row()
        .key(format!("list-header-slot-{}", list_column_id(column)))
        .w(column_width)
        .h(header_height)
        .child(header)
        .child(grip)
}

fn list_column_sort_direction(state: &BrowserState, column: ListColumn) -> Option<bool> {
    let is_current = matches!(
        (column, state.settings.sort_by),
        (ListColumn::Name, SortBy::Name)
            | (ListColumn::Kind, SortBy::Type)
            | (ListColumn::Size, SortBy::Size)
            | (ListColumn::Modified, SortBy::Date)
    );
    is_current.then_some(state.settings.sort_order == SortOrder::Asc)
}

fn list_column_id(column: ListColumn) -> &'static str {
    match column {
        ListColumn::Name => "name",
        ListColumn::Kind => "type",
        ListColumn::Size => "size",
        ListColumn::Modified => "modified",
    }
}

fn list_key(state: &BrowserState, index: usize) -> Cow<'_, str> {
    state
        .items
        .get(index)
        .map(|item| Cow::Owned(format!("file-list-row-{}", shell::item_key(item))))
        .unwrap_or_else(|| Cow::Borrowed("file-list-row-missing-entry"))
}

fn list_row(
    state: &BrowserState,
    index: usize,
    dark: bool,
    widths: [f32; 4],
    content_width: f32,
) -> El {
    let Some(item) = state.items.get(index) else {
        return el();
    };
    let selected = state.selected_paths.iter().any(|path| path == &item.path);
    let theme = app_theme(state, dark);
    let size = if item.is_directory && !item.is_app_bundle {
        "--".to_owned()
    } else {
        crate::model::human_size(item.size)
    };
    let kind = list_item_kind(item);
    let modified = shell::format_local_short_date(item.modified);
    let label = format!("{}, {}, {}, {}", item.name, kind, size, modified);
    let path = item.path.clone();
    let drag_path = item.path.clone();
    let drop_path = item.path.clone();
    let context_path = item.path.clone();
    let double_path = item.path.clone();
    let name = item.name.clone();
    let display_name = shell::display_file_name(
        &item.name,
        item.is_directory,
        state.settings.show_file_extensions,
    );
    let is_directory = item.is_directory;
    let is_symlink = item.is_symlink;
    let drop_hovered = file_drop::target_hovered(state, ActivePane::Left, &item.path);
    let row_height = shell_chrome::row_height(state);
    let body_style = shell_chrome::body_style(state);
    let small_style = shell_chrome::small_style(state);
    let entry_key = shell::item_key(item);
    let hover_target = hover_card::target(
        state,
        hover_card::HoverCardEntry {
            anchor_key: entry_key.clone(),
            path: path.clone(),
            name: name.clone(),
            size: item.size,
            modified: item.modified,
            is_directory,
            kind: kind.clone(),
            pane: ActivePane::Left,
            owner_path: state.current_path.clone(),
        },
    );
    let drag_anchor_key = entry_key.clone();
    let name_cell_key = format!("file-list-cell-name-{entry_key}");
    let type_cell_key = format!("file-list-cell-type-{entry_key}");
    let size_cell_key = format!("file-list-cell-size-{entry_key}");
    let modified_cell_key = format!("file-list-cell-modified-{entry_key}");
    let selected_color = if selected {
        theme.knob
    } else {
        theme.text_secondary
    };
    let status_badge = shell_chrome::git_status_badge(
        state,
        format!("git-status-list-{entry_key}"),
        &item.path,
        selected,
        &theme,
    );

    let mut name_cell = row()
        .key(name_cell_key)
        .role("cell")
        .label(display_name.clone())
        .w(widths[0])
        .h(row_height)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .child(selection_checkbox(
            state,
            selected,
            format!("file-checkbox-{entry_key}"),
            name.clone(),
            path.clone(),
            ActivePane::Left,
            &theme,
        ))
        .child(entry_mark(state, item, selected, 16.0, &entry_key, &theme))
        .child(
            text(display_name.clone())
                .key(format!("file-list-name-{entry_key}"))
                .label(display_name)
                .font(body_style)
                .color(if selected { theme.knob } else { theme.text })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if let Some(badge) = status_badge {
        name_cell = name_cell.child(badge);
    }
    let kind_cell = row()
        .key(type_cell_key)
        .role("cell")
        .label(kind.clone())
        .w(widths[1])
        .h(row_height)
        .px(10.0)
        .center_y()
        .child(
            text(kind)
                .font(small_style)
                .color(selected_color)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    let size_cell = row()
        .key(size_cell_key)
        .role("cell")
        .label(size.clone())
        .w(widths[2])
        .h(row_height)
        .px(10.0)
        .center_y()
        .child(
            text(size)
                .font(small_style)
                .color(selected_color)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    let modified_cell = row()
        .key(modified_cell_key)
        .role("cell")
        .label(modified.clone())
        .w(widths[3])
        .h(row_height)
        .px(10.0)
        .center_y()
        .child(
            text(modified)
                .font(small_style)
                .color(selected_color)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );

    let row = row()
        .key(entry_key)
        .role("row")
        .transition(shell_chrome::timed_transition(
            state,
            state.settings.nav_transition_duration,
        ))
        .label(label)
        .focusable(true)
        .focus_selected(selected)
        .w(content_width)
        .h(row_height)
        .center_y()
        .fill(if drop_hovered {
            wash(
                theme.indicator,
                0.42,
                theme.card,
                state.settings.reduce_transparency,
            )
        } else if selected {
            theme.indicator
        } else {
            theme.bg
        })
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.clear_hover_card();
            state.click_item(path.clone(), tx.mods());
        })
        .on_key(shell::handle_file_entry_key)
        .on_secondary_press(move |state: &mut BrowserState, _, _| {
            state.clear_hover_card();
            state.show_context_menu_for_item_in_pane(context_path.clone(), ActivePane::Left);
        })
        .on_double_press_tx(move |state: &mut BrowserState, _| {
            state.open_item(double_path.clone(), is_directory, is_symlink);
        })
        .child(name_cell)
        .child(kind_cell)
        .child(size_cell)
        .child(modified_cell);
    let row = hover_card::attach(row, hover_target);
    let row = file_drop::drag_source(row, ActivePane::Left, drag_path, drag_anchor_key);
    let row = file_drop::entry_target(
        row,
        state,
        ActivePane::Left,
        state.current_path.clone(),
        drop_path,
        is_directory,
    );

    col()
        .key(format!("file-list-row-{}", shell::item_key(item)))
        .w(content_width)
        .h(row_height)
        .child(row)
}

fn list_item_kind(item: &iyeris_core::directory::FileItem) -> String {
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

fn grid(state: &BrowserState, cx: &mut Cx<BrowserState>, theme: &Theme, dark: bool) -> El {
    let width = cx.layout_size(GRID_VIEWPORT).map_or(0.0, |size| size[0]);
    let pane_path_snapshot = state.current_path.clone();
    let background_hovered =
        file_drop::target_hovered(state, ActivePane::Left, &pane_path_snapshot);
    let shell_width = cx
        .layout_size("browser-shell")
        .map_or(1120.0, |size| size[0]);
    let content_width = (width - GRID_PADDING * 2.0).max(0.0);
    let layout = grid_layout(state, content_width, shell_width);
    let columns = layout.columns;
    state.grid_columns.set(columns);
    let rows = if columns == 0 {
        0
    } else {
        state.items.len().div_ceil(columns)
    };
    let viewport = col()
        .key(GRID_VIEWPORT)
        .role("grid")
        .label("Files")
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(if background_hovered {
            wash(
                theme.indicator,
                0.08,
                theme.bg,
                state.settings.reduce_transparency,
            )
        } else {
            theme.bg
        })
        .on_secondary_press(|state: &mut BrowserState, _, _| {
            state.show_background_context_menu(ActivePane::Left);
        })
        .px(GRID_PADDING)
        .py(GRID_PADDING)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_scroll_offset(state.grid_scroll_offset_handler())
        .chain_scroll_offset(state.hover_card_scroll_handler())
        .child(
            col()
                .key("browser-grid-rows")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_version((
                    state.list_version,
                    columns,
                    layout.tile_width.to_bits(),
                    state.git_status_version(),
                ))
                .virtual_rows(
                    rows,
                    layout.tile_height,
                    move |_: &BrowserState, index| Cow::Owned(shell::grid_row_key(columns, index)),
                    move |state: &BrowserState, index| grid_row(state, index, layout, dark),
                ),
        );
    let viewport = file_drop::background_target(
        viewport,
        state,
        ActivePane::Left,
        pane_path_snapshot.clone(),
        pane_path_snapshot.clone(),
    );
    let panel = col()
        .key("browser-grid-panel")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(if background_hovered {
            wash(
                theme.indicator,
                0.08,
                theme.bg,
                state.settings.reduce_transparency,
            )
        } else {
            theme.bg
        })
        .child(viewport)
        .child(empty_or_error(state, theme));
    file_drop::background_target(
        panel,
        state,
        ActivePane::Left,
        pane_path_snapshot.clone(),
        pane_path_snapshot,
    )
}

/// v3's `repeat(auto-fill, minmax(min, 1fr))` column count: as many tracks of at least `minimum`
/// as fit between `gap`s. `width` is the content width, already less the grid padding.
fn columns_for(width: f32, minimum: f32, gap: f32) -> usize {
    if width <= 0.0 {
        return 0;
    }
    ((width + gap) / (minimum + gap)).floor().max(1.0) as usize
}

/// Width of one of `count` equal `1fr` tracks that share `width` with `gap`s between them.
fn stretched_tile_width(width: f32, count: usize, gap: f32) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let spacing = gap * (count - 1) as f32;
    ((width - spacing) / count as f32).max(0.0)
}

/// Geometry for one frame of the file grid. Auto fits as many tiles as the width allows, and the
/// tiles stretch to share the row. A fixed count shows exactly that many tiles, also stretched,
/// like v3's `repeat(n, 1fr)`.
#[derive(Clone, Copy)]
struct GridLayout {
    columns: usize,
    tile_width: f32,
    /// Row pitch, including `row_gap`. Each tile is this tall less the row gap.
    tile_height: f32,
    row_gap: f32,
    column_gap: f32,
    item_padding_v: f32,
    item_padding_h: f32,
    glyph_size: f32,
}

fn fixed_grid_columns(setting: GridColumns) -> Option<usize> {
    match setting {
        GridColumns::Auto => None,
        GridColumns::Two => Some(2),
        GridColumns::Three => Some(3),
        GridColumns::Four => Some(4),
        GridColumns::Five => Some(5),
        GridColumns::Six => Some(6),
    }
}

/// The tile glyph is 40 px at the default icon size of 64 and scales with it, as v3's
/// `--icon-size-grid` does. Tile width and height grow or shrink by the same amount.
fn grid_glyph_size(state: &BrowserState) -> f32 {
    let icon_size = state.settings.icon_size.clamp(32, 128) as f32;
    icon_size * GRID_DEFAULT_GLYPH_SIZE / GRID_DEFAULT_ICON_SIZE
}

/// `content_width` is the grid width less its padding. `shell_width` selects v3's narrow
/// breakpoint, which widens the minimum tile width.
fn grid_layout(state: &BrowserState, content_width: f32, shell_width: f32) -> GridLayout {
    let metrics = shell_chrome::grid_metrics(state);
    let glyph_size = grid_glyph_size(state);
    let growth = glyph_size - GRID_DEFAULT_GLYPH_SIZE;
    let narrow = if shell_width <= GRID_NARROW_SHELL_WIDTH {
        GRID_NARROW_MINIMUM_GROWTH
    } else {
        0.0
    };
    let minimum = metrics.minimum_width + narrow + growth;
    let column_gap = metrics.column_gap;
    let (columns, tile_width) = match fixed_grid_columns(state.settings.grid_columns) {
        Some(count) if content_width > 0.0 => (
            count,
            stretched_tile_width(content_width, count, column_gap),
        ),
        Some(_) => (0, minimum),
        None => {
            let columns = columns_for(content_width, minimum, column_gap);
            (
                columns,
                stretched_tile_width(content_width, columns, column_gap),
            )
        }
    };
    GridLayout {
        columns,
        tile_width,
        tile_height: metrics.tile_pitch + growth,
        row_gap: metrics.row_gap,
        column_gap,
        item_padding_v: metrics.item_padding_v,
        item_padding_h: metrics.item_padding_h,
        glyph_size,
    }
}

fn grid_row(state: &BrowserState, row_index: usize, layout: GridLayout, dark: bool) -> El {
    let mut line = row().w_full().h(layout.tile_height).gap(layout.column_gap);
    for column in 0..layout.columns {
        let index = row_index * layout.columns + column;
        if index >= state.items.len() {
            break;
        }
        line = line.child(tile(state, index, layout, dark));
    }
    line
}

fn tile(state: &BrowserState, index: usize, layout: GridLayout, dark: bool) -> El {
    let Some(item) = state.items.get(index) else {
        return el();
    };
    let theme = app_theme(state, dark);
    let GridLayout {
        tile_width,
        tile_height,
        row_gap,
        item_padding_v,
        item_padding_h,
        glyph_size,
        ..
    } = layout;
    let body_style = shell_chrome::body_style(state);
    let small_style = shell_chrome::small_style(state);
    let selected = state.selected_paths.iter().any(|path| path == &item.path);
    let drop_hovered = file_drop::target_hovered(state, ActivePane::Left, &item.path);
    let kind = if item.is_directory { "Folder" } else { "File" };
    let hover_kind = list_item_kind(item);
    let path = item.path.clone();
    let drag_path = item.path.clone();
    let drop_path = item.path.clone();
    let context_path = item.path.clone();
    let double_path = item.path.clone();
    let is_directory = item.is_directory;
    let is_symlink = item.is_symlink;
    let checkbox_path = path.clone();
    let display_name = shell::display_file_name(
        &item.name,
        item.is_directory,
        state.settings.show_file_extensions,
    );
    let label = format!("{}, {}", item.name, kind);
    let hover_target = hover_card::target(
        state,
        hover_card::HoverCardEntry {
            anchor_key: shell::item_key(item),
            path: path.clone(),
            name: item.name.clone(),
            size: item.size,
            modified: item.modified,
            is_directory,
            kind: hover_kind,
            pane: ActivePane::Left,
            owner_path: state.current_path.clone(),
        },
    );
    let drag_anchor_key = shell::item_key(item);
    let status_badge = shell_chrome::git_status_badge(
        state,
        format!("git-status-grid-{}", shell::item_key(item)),
        &item.path,
        selected,
        &theme,
    );
    // Compact file info: one name line and no kind line, leaving only status badges.
    let compact = state.settings.compact_file_info;
    let mut details = row().w_full().gap(6.0).center_y();
    if !compact {
        details = details.child(
            text(kind)
                .font(small_style)
                .color(if selected {
                    theme.knob
                } else {
                    theme.text_secondary
                })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    }
    if let Some(badge) = status_badge {
        details = details.child(badge);
    }
    let tile = col()
        .key(shell::item_key(item))
        .transition(shell_chrome::timed_transition(
            state,
            state.settings.nav_transition_duration,
        ))
        // Rune accepts the ARIA spelling `gridcell` (as used by the benchmark grid in view.rs).
        // Its accessibility tree serializes this role as `grid-cell`.
        .role("gridcell")
        .label(label)
        .focusable(true)
        .focus_selected(selected)
        .w(tile_width)
        .h(tile_height - row_gap)
        .px(item_padding_h)
        .py(item_padding_v)
        .gap(8.0)
        .center()
        .radius(tok::radius::MD)
        .fill(if drop_hovered {
            wash(
                theme.indicator,
                0.42,
                theme.card,
                state.settings.reduce_transparency,
            )
        } else if selected {
            theme.indicator
        } else {
            theme.card
        })
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.clear_hover_card();
            state.click_item(path.clone(), tx.mods());
        })
        .on_key(shell::handle_file_entry_key)
        .on_secondary_press(move |state: &mut BrowserState, _, _| {
            state.clear_hover_card();
            state.show_context_menu_for_item_in_pane(context_path.clone(), ActivePane::Left);
        })
        .on_double_press_tx(move |state: &mut BrowserState, _| {
            state.open_item(double_path.clone(), is_directory, is_symlink);
        })
        .child(selection_checkbox(
            state,
            selected,
            format!("file-checkbox-{}", shell::item_key(item)),
            item.name.clone(),
            checkbox_path,
            ActivePane::Left,
            &theme,
        ))
        .child(entry_mark(
            state,
            item,
            selected,
            glyph_size,
            &shell::item_key(item),
            &theme,
        ))
        .child(
            text(display_name.clone())
                .key(format!("grid-name-{}", shell::item_key(item)))
                .label(display_name)
                .font(body_style)
                .color(if selected { theme.knob } else { theme.text })
                .w_full()
                .wrap()
                .max_lines(if compact { 1 } else { 2 }),
        )
        .child(details)
        .border(if drop_hovered { 1.0 } else { 0.0 }, theme.indicator);
    let tile = hover_card::attach(tile, hover_target);
    let tile = file_drop::drag_source(tile, ActivePane::Left, drag_path, drag_anchor_key);
    file_drop::entry_target(
        tile,
        state,
        ActivePane::Left,
        state.current_path.clone(),
        drop_path,
        is_directory,
    )
}

fn empty_or_error(state: &BrowserState, theme: &Theme) -> El {
    if let Some(error) = &state.listing_error {
        return col()
            .key("listing-error")
            .role("alert")
            .label(error.clone())
            .w_full()
            .padding(20.0)
            .child(
                text(format!("Unable to open this folder: {error}"))
                    .font(type_::BODY)
                    .color(theme.text),
            );
    }
    if state.loading {
        return col().key("listing-loading").w_full().padding(20.0).child(
            text("Loading folder…")
                .font(type_::BODY)
                .color(theme.text_secondary),
        );
    }
    if state.items.is_empty() {
        return col().key("listing-empty").w_full().padding(20.0).child(
            text("This folder is empty.")
                .font(type_::BODY)
                .color(theme.text_secondary),
        );
    }
    el().key("listing-message-empty").size(0.0, 0.0)
}

fn status_segment(key: &'static str, label: String, state: &BrowserState, theme: &Theme) -> El {
    text(label.clone())
        .key(key)
        .role("status")
        .label(label)
        .font(shell_chrome::small_style(state))
        .color(theme.text_secondary)
        .single_line()
        .truncate()
}

/// The items and selection the status bar describes: the right pane while it is the active pane
/// in dual-pane mode, otherwise the left pane.
fn status_pane_items(state: &BrowserState) -> (&[iyeris_core::directory::FileItem], &[String]) {
    if state.settings.dual_pane_enabled && state.settings.active_pane == ActivePane::Right {
        (&state.dual_pane.items, &state.dual_pane.selected_paths)
    } else {
        (&state.items, &state.selected_paths)
    }
}

fn item_count_label(state: &BrowserState) -> String {
    match status_pane_items(state).0.len() {
        1 => "1 item".to_owned(),
        count => format!("{count} items"),
    }
}

fn selection_status_label(state: &BrowserState) -> Option<String> {
    let (items, selected) = status_pane_items(state);
    if selected.is_empty() {
        return None;
    }
    let selected_paths: std::collections::HashSet<&str> =
        selected.iter().map(String::as_str).collect();
    let bytes: u64 = items
        .iter()
        .filter(|item| selected_paths.contains(item.path.as_str()))
        .map(|item| item.size)
        .sum();
    Some(format!(
        "{} selected ({})",
        selected.len(),
        crate::model::human_size(bytes)
    ))
}

fn search_status_label(state: &BrowserState) -> Option<String> {
    if !state.search.open {
        return None;
    }
    if state.search.loading {
        return Some("Searching…".to_owned());
    }
    state.search.submitted_query.as_ref()?;
    Some(match state.search.results.len() {
        1 => "1 match".to_owned(),
        count => format!("{count} matches"),
    })
}

fn clipboard_status_label(state: &BrowserState) -> Option<String> {
    let clipboard = state.clipboard.as_ref()?;
    if clipboard.paths.is_empty() {
        return None;
    }
    let verb = match clipboard.mode {
        ClipboardMode::Copy => "copied",
        ClipboardMode::Cut => "cut",
    };
    Some(format!("{} {verb}", clipboard.paths.len()))
}

/// The v3 view and sort label, such as `Grid · name ASC`.
fn view_mode_status_label(state: &BrowserState) -> String {
    let view = match state.settings.view_mode {
        ViewMode::Grid => "Grid",
        ViewMode::List => "List",
        ViewMode::Column => "Columns",
    };
    let sort = match state.settings.sort_by {
        SortBy::Name => "name",
        SortBy::Date => "date",
        SortBy::Size => "size",
        SortBy::Type => "type",
    };
    let order = match state.settings.sort_order {
        SortOrder::Asc => "ASC",
        SortOrder::Desc => "DESC",
    };
    format!("{view} · {sort} {order}")
}

fn status_bar(state: &BrowserState, theme: &Theme) -> El {
    let mut bar = row()
        .key("status-bar")
        .role("status")
        .label(state.visible_status())
        .focusable(true)
        .on_secondary_press(|state: &mut BrowserState, _point, tx: &mut Tx| {
            state.show_status_bar_menu(tx)
        })
        .w_full()
        .h(if state.settings.large_text {
            38.0
        } else {
            30.0
        })
        .px(12.0)
        .center_y()
        .fill(theme.card)
        .child(
            text(state.visible_status())
                .key("action-status")
                .role("status")
                .label(state.visible_status())
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .single_line()
                .grow(1.0)
                .truncate(),
        );
    if state.settings.status_bar_items.items {
        bar = bar.child(status_segment(
            "status-items",
            item_count_label(state),
            state,
            theme,
        ));
    }
    // v3: "(+N hidden)" while hidden files are off; pressing it shows them.
    let left_pane_status =
        !(state.settings.dual_pane_enabled && state.settings.active_pane == ActivePane::Right);
    if state.settings.status_bar_items.hidden
        && !state.settings.show_hidden_files
        && left_pane_status
        && state.hidden_count > 0
    {
        let label = format!("(+{} hidden)", state.hidden_count);
        bar = bar.child(
            el().key("status-hidden")
                .role("button")
                .label(format!("{label}. Show hidden files"))
                .focusable(true)
                .on_press(|state: &mut BrowserState| state.set_hidden(true))
                .child(
                    text(label)
                        .font(shell_chrome::small_style(state))
                        .color(theme.text_secondary)
                        .single_line(),
                ),
        );
    }
    if state.settings.status_bar_items.selected
        && let Some(label) = selection_status_label(state)
    {
        bar = bar.child(status_segment("status-selected", label, state, theme));
    }
    if state.settings.status_bar_items.search
        && let Some(label) = search_status_label(state)
    {
        bar = bar.child(status_segment("status-search", label, state, theme));
    }
    if state.settings.status_bar_items.clipboard
        && let Some(label) = clipboard_status_label(state)
    {
        bar = bar.child(status_segment("status-clipboard", label, state, theme));
    }
    if let Some(summary) = shell_chrome::accessibility_summary(state) {
        bar = bar.child(
            text(summary.clone())
                .key("accessibility-mode-status")
                .role("status")
                .label(summary)
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .single_line()
                .truncate(),
        );
    }
    if let Some(error) = state.git_status.current_error() {
        let error_label = format!(
            "Git {} unavailable at {}: {}",
            error.kind, error.path, error.message
        );
        let visible_error = format!("Git {} unavailable: {}", error.kind, error.message);
        bar = bar.child(
            row()
                .key("git-status-error")
                .role("status")
                .label(error_label)
                .min_w(0.0)
                .max_w(340.0)
                .h(if state.settings.large_text {
                    30.0
                } else {
                    24.0
                })
                .px(8.0)
                .center_y()
                .fill(theme.bg)
                .border(1.0, theme.card_border)
                .radius(tok::radius::SM)
                .child(
                    text(visible_error)
                        .key("git-status-error-message")
                        .font(shell_chrome::small_style(state))
                        .color(theme.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                ),
        );
    }
    if state.settings.status_bar_items.pane && state.settings.dual_pane_enabled {
        let pane = if state.settings.active_pane == ActivePane::Right {
            "Right"
        } else {
            "Left"
        };
        bar = bar.child(status_segment(
            "status-pane",
            format!("Pane: {pane}"),
            state,
            theme,
        ));
    }
    if state.settings.status_bar_items.view_mode {
        bar = bar.child(status_segment(
            "status-view-mode",
            view_mode_status_label(state),
            state,
            theme,
        ));
    }
    if state.settings.enable_git_status
        && state.settings.status_bar_items.git_branch
        && let Some(branch) = state.git_status.git_branch.as_deref()
    {
        let branch_label = format!("Git branch: {branch}");
        bar = bar.child(
            row()
                .key("git-branch-status")
                .role("status")
                .label(branch_label)
                .min_w(0.0)
                .max_w(260.0)
                .h(if state.settings.large_text {
                    30.0
                } else {
                    24.0
                })
                .px(8.0)
                .gap(5.0)
                .center_y()
                .fill(theme.bg)
                .border(1.0, theme.card_border)
                .radius(tok::radius::SM)
                .child(
                    text("Branch:")
                        .font(shell_chrome::small_style(state))
                        .color(theme.text_secondary),
                )
                .child(
                    text(branch)
                        .key("git-branch-name")
                        .font(shell_chrome::small_style(state))
                        .color(theme.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                ),
        );
    }
    bar
}
