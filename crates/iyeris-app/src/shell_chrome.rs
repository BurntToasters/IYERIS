//! Shared native shell chrome: compact controls, path breadcrumbs, and resizable side panels.
//!
//! # Inspector checksum failure modes
//!
//! - A checksum action targets an item outside the active pane's current selection.
//! - Directories or symbolic links are offered as checksum targets.
//! - An algorithm change leaves an old digest visible under the new algorithm.
//! - A cancelled or superseded calculation replaces the newer selection's result.
//! - Copy reports success for a missing or stale digest.
//! - Manual hashing incorrectly rejects regular files at or above 10 MiB; that limit applies only
//!   to automatic hashing.
//! - Algorithm controls or the result/copy action become unreachable in a narrow Inspector.

//! # Toolbar icon failure modes
//!
//! - Font-dependent symbols draw tiny, dotted, or platform-specific shapes: use fixed Rune vector
//!   icons with a consistent view box and size.
//! - The icon child loses the button's accessible label, focus, shortcut behavior, stable key, or
//!   disabled/checked state: keep the existing button element and interaction wrapper.
//! - An icon swap changes disabled, active, selected, compact, or wide-button contrast and spacing:
//!   use the existing foreground, visible-label, and checked styles.
//! - A toolbar control becomes blank because an icon body or rendering path is unsupported: keep
//!   icons on Rune's public `Icon` and `icon()` API and assert that enabled, disabled, and selected
//!   states remain visibly distinct at the compact Home width.
//!
//! # Git decoration failure modes
//!
//! - A status from a prior path or disabled setting remains visible after navigation or refresh.
//! - A status is represented only by color, or its badge replaces the existing file label.
//! - A duplicate path in the dual panes causes Rune key collisions.
//! - A badge squeezes the filename or overflows in large-text mode.

use std::path::{Component, Path, PathBuf};

use rune::tok::{self, TextStyle, Theme, type_};
use rune::{Cursor, Cx, Drag, El, Key, KeyEvent, Phase, ScrollSpec, Tx, col, el, row, text};

use crate::shell::BrowserState;

pub(crate) mod icons;

pub(crate) const SIDEBAR_MIN_WIDTH: f32 = 140.0;
pub(crate) const SIDEBAR_MAX_WIDTH: f32 = 360.0;
const INSPECTOR_MIN_WIDTH: f32 = 220.0;
const INSPECTOR_MAX_WIDTH: f32 = 440.0;
pub(crate) const RESIZE_GRIP_WIDTH: f32 = 8.0;
const PREVIEW_MIN_WIDTH: f32 = 180.0;
const PREVIEW_MAX_WIDTH: f32 = 520.0;
const PREVIEW_DEFAULT_WIDTH: f32 = 260.0;
const INSPECTOR_CHECKSUM_ALGORITHMS: [(&str, &str, &str); 5] = [
    ("sha256", "SHA-256", "inspector-checksum-algo-sha256"),
    ("md5", "MD5", "inspector-checksum-algo-md5"),
    ("blake3", "BLAKE3", "inspector-checksum-algo-blake3"),
    ("sha512", "SHA-512", "inspector-checksum-algo-sha512"),
    ("crc32", "CRC32", "inspector-checksum-algo-crc32"),
];

pub(crate) struct IconButtonSpec {
    key: &'static str,
    label: &'static str,
    glyph: &'static str,
    vector_icon: Option<&'static rune::Icon>,
    visible_label: Option<&'static str>,
    disabled: bool,
    checked: bool,
}

impl IconButtonSpec {
    pub(crate) fn new(key: &'static str, label: &'static str, glyph: &'static str) -> Self {
        Self {
            key,
            label,
            glyph,
            vector_icon: None,
            visible_label: None,
            disabled: false,
            checked: false,
        }
    }

    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub(crate) fn visible_label(mut self, visible_label: Option<&'static str>) -> Self {
        self.visible_label = visible_label;
        self
    }

    pub(crate) fn vector_icon(mut self, icon: &'static rune::Icon) -> Self {
        self.vector_icon = Some(icon);
        self
    }
}

pub(crate) fn label_style(state: &BrowserState, base: TextStyle) -> TextStyle {
    let scale = if state.settings.large_text {
        1.25
    } else if matches!(
        state.settings.ui_density,
        iyeris_core::settings_v4::UiDensity::Larger
    ) {
        1.12
    } else {
        1.0
    };
    // v3 multiplies the root font size by the OS text scale (`--system-font-scale`).
    let scale = if state.settings.use_system_font_size {
        scale * state.system_text_scale
    } else {
        scale
    };
    TextStyle::new(
        base.size * scale,
        if state.settings.bold_text {
            base.weight.max(600.0)
        } else {
            base.weight
        },
    )
    .family(base.family)
}

pub(crate) fn body_style(state: &BrowserState) -> TextStyle {
    label_style(state, type_::BODY)
}

/// Which v3 liquid-glass surface an overlay is (`src/css/liquid-glass.css`).
#[derive(Clone, Copy)]
pub(crate) enum Glass {
    /// Context menus, dropdowns and popovers: 90 % fill, 12 pt blur.
    Menu,
    /// Dialogs and large panels: 94 % fill, 12 pt blur.
    Modal,
    /// The dimming layer under a dialog: keeps its fill, blurs what it covers by 12 pt.
    Scrim,
}

/// Liquid Glass applies only when no accessibility setting asks for solid surfaces.
pub(crate) fn liquid_glass_active(state: &BrowserState) -> bool {
    state.settings.liquid_glass_mode
        && !state.settings.reduce_transparency
        && !state.settings.high_contrast
}

pub(crate) trait GlassExt {
    /// Fills an overlay surface. With Liquid Glass on, the fill turns translucent and Rune blurs
    /// the window content behind it, like v3's `backdrop-filter`; otherwise it is a plain fill.
    fn glass(self, state: &BrowserState, fill: rune::Color, kind: Glass) -> Self;
}

impl GlassExt for El {
    fn glass(self, state: &BrowserState, fill: rune::Color, kind: Glass) -> Self {
        if !liquid_glass_active(state) {
            return self.fill(fill);
        }
        let (alpha, sigma) = match kind {
            Glass::Menu => (0.90, 12.0),
            Glass::Modal => (0.94, 12.0),
            Glass::Scrim => (1.0, 12.0),
        };
        self.fill(fill.alpha(fill.a * alpha)).backdrop_blur(sigma)
    }
}

/// Enter and exit motion lasting `ms` milliseconds (v3 `navTransitionDuration` and
/// `operationAnimationDuration`). Zero, or Reduce Motion, mounts and removes at once.
pub(crate) fn timed_transition(state: &BrowserState, ms: i64) -> rune::Transition {
    if ms <= 0 || state.settings.reduce_motion {
        return rune::Transition::none();
    }
    let enter = rune::Spring::new(ms as f32 / 1000.0, 0.0);
    rune::Transition::opacity().springs(rune::SpringPair::with_exit_ratio(enter, 0.8))
}

pub(crate) fn small_style(state: &BrowserState) -> TextStyle {
    label_style(state, type_::LABEL)
}

pub(crate) fn git_status_badge(
    state: &BrowserState,
    key: String,
    path: &str,
    selected: bool,
    theme: &Theme,
) -> Option<El> {
    let (marker, label) = match state.git_status_for_path(path)? {
        "modified" => ("M", "Modified"),
        "added" => ("A", "Added"),
        "deleted" => ("D", "Deleted"),
        "untracked" => ("U", "Untracked"),
        _ => return None,
    };
    Some(
        el().key(key)
            .role("status")
            .label(label)
            .h(22.0)
            .min_w(22.0)
            .px(5.0)
            .center()
            .radius(tok::radius::SM)
            .fill(theme.control_off)
            .border(1.0, theme.card_border)
            .child(
                text(marker)
                    .font(small_style(state))
                    .color(if selected {
                        theme.text
                    } else {
                        theme.text_secondary
                    })
                    .a11y_hidden(),
            ),
    )
}

pub(crate) fn row_height(state: &BrowserState) -> f32 {
    if state.settings.large_text {
        42.0
    } else {
        match state.settings.ui_density {
            iyeris_core::settings_v4::UiDensity::Compact => 28.0,
            iyeris_core::settings_v4::UiDensity::Default => 32.0,
            iyeris_core::settings_v4::UiDensity::Larger => 38.0,
        }
    }
}

/// One density's file-grid metrics, taken from v3's `body.compact-ui`, default and `body.large-ui`
/// rules (`src/css/variables.css`).
#[derive(Clone, Copy)]
pub(crate) struct GridMetrics {
    /// `--grid-min-column`: the narrowest a tile may be. Auto columns stretch tiles from here.
    pub(crate) minimum_width: f32,
    /// `--file-grid-gap-row`, the vertical space between rows.
    pub(crate) row_gap: f32,
    /// `--file-grid-gap-col`, the horizontal space between tiles.
    pub(crate) column_gap: f32,
    /// One row's height, including the row gap. Holds the icon and a two-line name.
    pub(crate) tile_pitch: f32,
    /// `--file-item-padding-v` and `--file-item-padding-h`.
    pub(crate) item_padding_v: f32,
    pub(crate) item_padding_h: f32,
}

pub(crate) fn grid_metrics(state: &BrowserState) -> GridMetrics {
    let mut metrics = match state.settings.ui_density {
        iyeris_core::settings_v4::UiDensity::Compact => GridMetrics {
            minimum_width: 70.0,
            row_gap: 6.0,
            column_gap: 8.0,
            tile_pitch: 120.0,
            item_padding_v: 4.0,
            item_padding_h: 3.0,
        },
        iyeris_core::settings_v4::UiDensity::Default => GridMetrics {
            minimum_width: 92.0,
            row_gap: 10.0,
            column_gap: 12.0,
            tile_pitch: 128.0,
            item_padding_v: 6.0,
            item_padding_h: 6.0,
        },
        iyeris_core::settings_v4::UiDensity::Larger => GridMetrics {
            minimum_width: 98.0,
            row_gap: 8.0,
            column_gap: 10.0,
            tile_pitch: 140.0,
            item_padding_v: 10.0,
            item_padding_h: 8.0,
        },
    };
    // Large text scales the label by 1.25, so the minimum and the row grow with it.
    if state.settings.large_text {
        metrics.minimum_width *= 1.25;
        metrics.tile_pitch *= 1.25;
    }
    metrics
}

pub(crate) fn icon_button(
    state: &BrowserState,
    theme: &Theme,
    spec: IconButtonSpec,
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    icon_button_tx(state, theme, spec, move |state, _tx| action(state))
}

pub(crate) fn icon_button_tx(
    state: &BrowserState,
    theme: &Theme,
    spec: IconButtonSpec,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    let IconButtonSpec {
        key,
        label,
        glyph,
        vector_icon,
        visible_label,
        disabled,
        checked,
    } = spec;
    let fill = if disabled {
        theme.text_secondary.alpha(0.10)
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
    let width = visible_label.map_or(32.0, |label| 38.0 + label.chars().count() as f32 * 7.0);
    let icon = vector_icon.map(|icon| {
        rune::icon(icon, 18.0)
            .color(foreground)
            .a11y_hidden()
            .key(format!("{key}-icon"))
    });
    let content = if let Some(visible_label) = visible_label {
        let content = row().gap(5.0).center();
        let content = if let Some(icon) = icon {
            content.child(icon)
        } else {
            content.child(text(glyph).font(small_style(state)).color(foreground))
        };
        content.child(
            text(visible_label)
                .font(small_style(state))
                .color(foreground),
        )
    } else {
        let content = el().center();
        if let Some(icon) = icon {
            content.child(icon)
        } else {
            content.child(text(glyph).font(small_style(state)).color(foreground))
        }
    };
    let key_for_focus = key.to_owned();
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .checked(checked)
        .w(width)
        .h(32.0)
        .center()
        .radius(tok::radius::MD)
        .fill(fill)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            tx.focus(&key_for_focus, true);
            action(state, tx);
        })
        .child(content)
}

pub(crate) fn breadcrumbs(state: &BrowserState, theme: &Theme) -> El {
    let home_path = state
        .sidebar_tree
        .get("location-userhome")
        .map(|node| node.path.clone())
        .or_else(|| {
            state
                .sidebar_tree
                .get("location-home")
                .filter(|node| !node.path.starts_with("iyeris://"))
                .map(|node| node.path.clone())
        });

    let breadcrumb_value = if state.is_home() {
        "Home".to_owned()
    } else {
        state.current_path.clone()
    };
    let mut bar = row()
        .key("breadcrumb-scroll")
        .w_full()
        .min_w(0.0)
        .h(28.0)
        .px(10.0)
        .gap(3.0)
        .center_y()
        .scroll_x();

    if state.is_home() {
        bar = bar.child(crumb_button(
            state,
            theme,
            "breadcrumb-home",
            "Home",
            true,
            "Current folder: Home",
            |_| {},
        ));
        return breadcrumb_group(bar, breadcrumb_value);
    }

    let components = breadcrumb_path_entries(state, home_path.as_deref());
    let home_target = home_path.unwrap_or_else(|| state.current_path.clone());
    bar = bar.child(breadcrumb_crumb(
        state,
        theme,
        "breadcrumb-home",
        "Home Folder",
        false,
        home_target,
    ));

    if components.is_empty() {
        bar = bar.child(
            text("›")
                .font(small_style(state))
                .color(theme.text_secondary)
                .a11y_hidden(),
        );
        bar = bar.child(
            text(state.current_path.clone())
                .key("breadcrumb-current")
                .font(small_style(state))
                .color(theme.text_secondary)
                .truncate(),
        );
    } else if components.len() > 2 {
        let (first_name, first_path) = &components[0];
        let (last_name, last_path) = components.last().expect("non-empty path components");
        bar = append_crumb_separator(bar, state, theme)
            .child(breadcrumb_crumb(
                state,
                theme,
                &breadcrumb_component_key(first_name, 0),
                first_name,
                first_path == &state.current_path,
                first_path.clone(),
            ))
            .child(
                text("›")
                    .font(small_style(state))
                    .color(theme.text_secondary)
                    .a11y_hidden(),
            )
            .child(breadcrumb_overflow_button(state, theme).key("breadcrumb-collapsed-menu-button"))
            .child(
                text("›")
                    .font(small_style(state))
                    .color(theme.text_secondary)
                    .a11y_hidden(),
            )
            .child(breadcrumb_crumb(
                state,
                theme,
                &breadcrumb_component_key(last_name, components.len() - 1),
                last_name,
                true,
                last_path.clone(),
            ));
    } else {
        for (index, (name, target)) in components.iter().enumerate() {
            bar = append_crumb_separator(bar, state, theme).child(breadcrumb_crumb(
                state,
                theme,
                &breadcrumb_component_key(name, index),
                name,
                target == &state.current_path,
                target.clone(),
            ));
        }
    }
    breadcrumb_group(bar, breadcrumb_value)
}

fn append_crumb_separator(bar: El, state: &BrowserState, theme: &Theme) -> El {
    bar.child(
        text("›")
            .font(small_style(state))
            .color(theme.text_secondary)
            .a11y_hidden(),
    )
}

fn breadcrumb_path_entries(state: &BrowserState, home_path: Option<&str>) -> Vec<(String, String)> {
    let current = Path::new(&state.current_path);
    if let Some(home_path) = home_path
        && let Ok(relative) = current.strip_prefix(home_path)
    {
        let mut active_path = PathBuf::from(home_path);
        return relative
            .components()
            .filter_map(|component| {
                let Component::Normal(name) = component else {
                    return None;
                };
                let name = name.to_string_lossy().into_owned();
                active_path.push(&name);
                Some((name, active_path.to_string_lossy().into_owned()))
            })
            .collect();
    }

    let mut active_path = current
        .components()
        .take_while(|component| matches!(component, Component::Prefix(_) | Component::RootDir))
        .collect::<PathBuf>();
    current
        .components()
        .filter_map(|component| match component {
            Component::Normal(name) => {
                let name = name.to_string_lossy().into_owned();
                active_path.push(&name);
                Some((name, active_path.to_string_lossy().into_owned()))
            }
            Component::ParentDir => {
                active_path.push("..");
                Some(("..".to_owned(), active_path.to_string_lossy().into_owned()))
            }
            Component::Prefix(_) | Component::RootDir | Component::CurDir => None,
        })
        .collect()
}

fn breadcrumb_component_key(name: &str, index: usize) -> String {
    if index == 0 {
        format!("breadcrumb-{name}")
    } else {
        format!("breadcrumb-{name}-{index}")
    }
}

fn breadcrumb_crumb(
    state: &BrowserState,
    theme: &Theme,
    key: &str,
    label: &str,
    current: bool,
    path: String,
) -> El {
    let identity = key.strip_prefix("breadcrumb-").unwrap_or(key);
    let children_key = format!("breadcrumb-subfolders-{identity}");
    let accessible_label = if current {
        format!("Current folder: {label} at {path}")
    } else {
        format!("Open folder: {label} at {path}")
    };
    row()
        .key(format!("breadcrumb-crumb-slot-{identity}"))
        .gap(1.0)
        .center_y()
        .child(crumb_button(
            state,
            theme,
            key,
            label,
            current,
            &accessible_label,
            {
                let target = path.clone();
                move |state: &mut BrowserState| state.navigate(target.clone())
            },
        ))
        .child(breadcrumb_children_button(
            state,
            theme,
            &children_key,
            label,
            path,
        ))
}

fn breadcrumb_children_button(
    state: &BrowserState,
    theme: &Theme,
    key: &str,
    label: &str,
    path: String,
) -> El {
    let open = state.breadcrumb_menu.kind == Some(crate::shell::BreadcrumbMenuKind::Children)
        && state.breadcrumb_menu.anchor_path.as_deref() == Some(path.as_str());
    let menu_key = key.to_owned();
    el().key(key.to_owned())
        .role("button")
        .label(format!("Show subfolders in {label} at {path}"))
        .focusable(true)
        .expanded(open)
        .size(18.0, 22.0)
        .center()
        .radius(tok::radius::SM)
        .fill(if open {
            theme.control_track
        } else {
            theme.control_off
        })
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.toggle_breadcrumb_child_menu(path.clone(), menu_key.clone(), tx)
        })
        .child(
            text("⌄")
                .font(small_style(state))
                .color(theme.text_secondary),
        )
}

fn breadcrumb_overflow_button(state: &BrowserState, theme: &Theme) -> El {
    let open = state.breadcrumb_menu.kind == Some(crate::shell::BreadcrumbMenuKind::Ancestors);
    el().role("button")
        .label("Show collapsed ancestor folders")
        .focusable(true)
        .expanded(open)
        .h(24.0)
        .px(7.0)
        .center()
        .radius(tok::radius::SM)
        .fill(if open {
            theme.control_track
        } else {
            theme.control_off
        })
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            if state.breadcrumb_menu.kind == Some(crate::shell::BreadcrumbMenuKind::Ancestors) {
                state.close_breadcrumb_menu(tx);
            } else {
                state.open_breadcrumb_ancestor_menu(tx);
            }
        })
        .child(
            text("…")
                .font(small_style(state))
                .color(theme.text_secondary),
        )
}

pub(crate) fn collapsed_ancestor_entries(state: &BrowserState) -> Vec<(String, String)> {
    let Some(home_path) = breadcrumb_home_path(state) else {
        return Vec::new();
    };
    let entries = breadcrumb_path_entries(state, Some(&home_path));
    entries
        .iter()
        .skip(1)
        .take(entries.len().saturating_sub(2))
        .cloned()
        .collect()
}

fn breadcrumb_home_path(state: &BrowserState) -> Option<String> {
    state
        .sidebar_tree
        .get("location-userhome")
        .map(|node| node.path.clone())
        .or_else(|| {
            state
                .sidebar_tree
                .get("location-home")
                .filter(|node| !node.path.starts_with("iyeris://"))
                .map(|node| node.path.clone())
        })
}

pub(crate) fn breadcrumb_ancestor_item_key(index: usize, name: &str) -> String {
    format!("breadcrumb-ancestor-item-{index}-{name}")
}

pub(crate) fn breadcrumb_ancestor_glyph_key(index: usize, name: &str) -> String {
    format!("breadcrumb-ancestor-menu-glyph-{index}-{name}")
}

pub(crate) fn breadcrumb_child_item_key(name: &str) -> String {
    format!("breadcrumb-child-folder-{name}")
}

pub(crate) fn breadcrumb_menu_overlay(state: &BrowserState, theme: &Theme) -> Option<El> {
    let kind = state.breadcrumb_menu.kind?;
    let anchor_key = state.breadcrumb_menu.anchor_key.as_deref()?;
    let (menu_key, menu_label) = match kind {
        crate::shell::BreadcrumbMenuKind::Ancestors => {
            ("breadcrumb-ancestor-menu", "Collapsed ancestor folders")
        }
        crate::shell::BreadcrumbMenuKind::Children => {
            ("breadcrumb-child-folder-menu", "Subfolders")
        }
    };
    let mut menu = col()
        .key(menu_key)
        .role("menu")
        .label(menu_label)
        .focus_group()
        .focus_return(anchor_key)
        .anchored(anchor_key, rune::Side::Bottom, rune::Align::Start, 4.0)
        .w(256.0)
        .max_h(340.0)
        .px(6.0)
        .py(6.0)
        .gap(2.0)
        .glass(state, theme.card, Glass::Menu)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
            state.close_breadcrumb_menu(tx);
        })
        .on_key(|state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
            if event.key == Key::Escape {
                state.close_breadcrumb_menu(tx);
                true
            } else {
                false
            }
        })
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    match kind {
        crate::shell::BreadcrumbMenuKind::Ancestors => {
            let entries = collapsed_ancestor_entries(state);
            if entries.is_empty() {
                menu = menu.child(breadcrumb_menu_status(
                    "breadcrumb-ancestor-menu-empty",
                    "No ancestor folders",
                    theme,
                ));
            }
            for (index, (name, path)) in entries.into_iter().enumerate() {
                menu = menu.child(breadcrumb_menu_folder_item(
                    breadcrumb_ancestor_item_key(index, &name),
                    &format!("Open ancestor folder {name} at {path}"),
                    &name,
                    &path,
                    crate::shell_folder_icon_picker::folder_icon(
                        &state.settings,
                        &path,
                        !path_is_bundle(&path),
                    ),
                    theme,
                    Some(breadcrumb_ancestor_glyph_key(index, &name)),
                ));
            }
        }
        crate::shell::BreadcrumbMenuKind::Children => {
            if state.breadcrumb_menu.loading {
                menu = menu.child(breadcrumb_menu_status(
                    "breadcrumb-child-menu-loading",
                    "Loading subfolders…",
                    theme,
                ));
            } else if let Some(error) = &state.breadcrumb_menu.error {
                menu = menu.child(breadcrumb_menu_status(
                    "breadcrumb-child-menu-error",
                    &format!("Could not load subfolders: {error}"),
                    theme,
                ));
            } else if state.breadcrumb_menu.items.is_empty() {
                menu = menu.child(breadcrumb_menu_status(
                    "breadcrumb-child-menu-empty",
                    "No subfolders",
                    theme,
                ));
            }
            for item in &state.breadcrumb_menu.items {
                menu = menu.child(breadcrumb_menu_folder_item(
                    breadcrumb_child_item_key(&item.name),
                    &format!("Open folder {}", item.name),
                    &item.name,
                    &item.path,
                    crate::shell_folder_icon_picker::folder_icon(
                        &state.settings,
                        &item.path,
                        !item.is_broken_symlink && !item.is_app_bundle,
                    ),
                    theme,
                    Some(format!("breadcrumb-child-folder-glyph-{}", item.name)),
                ));
            }
        }
    }
    Some(menu)
}

fn breadcrumb_menu_status(key: &'static str, label: &str, theme: &Theme) -> El {
    text(label.to_owned())
        .key(key)
        .role("status")
        .font(type_::LABEL)
        .color(theme.text_secondary)
        .wrap()
        .padding(8.0)
}

fn breadcrumb_menu_folder_item(
    key: String,
    label: &str,
    name: &str,
    path: &str,
    icon: &'static rune::Icon,
    theme: &Theme,
    glyph_key: Option<String>,
) -> El {
    let target = path.to_owned();
    let visible_name = name.to_owned();
    let mut glyph = rune::icon(icon, 16.0)
        .color(theme.text_secondary)
        .a11y_hidden();
    if let Some(key) = glyph_key {
        glyph = glyph.key(key);
    }
    el().key(key)
        .role("menuitem")
        .label(label.to_owned())
        .focusable(true)
        .h(32.0)
        .w_full()
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.close_breadcrumb_menu(tx);
            state.navigate(target.clone());
        })
        .child(glyph)
        .child(
            text(visible_name)
                .font(type_::LABEL)
                .color(theme.text)
                .truncate(),
        )
}

fn path_is_bundle(path: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        Path::new(path)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

fn breadcrumb_group(content: El, value: String) -> El {
    el().key("breadcrumb-bar")
        .role("group")
        .label("Current folder breadcrumbs")
        .a11y_value(value)
        .w_full()
        .h(28.0)
        .child(content)
}

fn crumb_button(
    state: &BrowserState,
    theme: &Theme,
    key: &str,
    label: &str,
    current: bool,
    accessible_label: &str,
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    let label = label.to_owned();
    let accessible_label = accessible_label.to_owned();
    let visible = label.clone();
    el().key(key.to_owned())
        .role("button")
        .label(accessible_label)
        .focusable(!current)
        .disabled(current)
        .h(24.0)
        .px(7.0)
        .center_y()
        .radius(tok::radius::SM)
        .fill(if current {
            theme.control_track
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(visible)
                .font(small_style(state))
                .color(theme.text)
                .truncate(),
        )
}

pub(crate) fn sidebar_resize_grip(theme: &Theme, displayed_width: f32, maximum_width: f32) -> El {
    let displayed_width = displayed_width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
    let maximum_width = maximum_width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
    el().key("sidebar-resize-grip")
        .role("separator")
        .label("Resize sidebar")
        .focusable(true)
        .w(RESIZE_GRIP_WIDTH)
        .h_full()
        .fill(theme.separator.alpha(0.35))
        .on_drag(
            move |state: &mut BrowserState, drag: &mut Drag, tx: &mut Tx| {
                tx.instant();
                match drag.phase {
                    Phase::Down => {
                        drag.data = displayed_width;
                        state.sidebar_width_draft = Some(displayed_width);
                    }
                    Phase::Move => {
                        let width = (drag.data + drag.dx).clamp(SIDEBAR_MIN_WIDTH, maximum_width);
                        state.sidebar_width_draft = Some(width);
                    }
                    Phase::Up if drag.cancelled() => {
                        state.sidebar_width_draft = None;
                    }
                    Phase::Up => {
                        let width = (drag.data + drag.dx).clamp(SIDEBAR_MIN_WIDTH, maximum_width);
                        state.sidebar_width_draft = None;
                        if (width - drag.data).abs() > 0.5 {
                            state.set_sidebar_width(width);
                        }
                    }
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
                let width = (displayed_width + delta).clamp(SIDEBAR_MIN_WIDTH, maximum_width);
                state.set_sidebar_width(width);
                tx.focus("sidebar-resize-grip", true);
                true
            },
        )
        .a11y_value(format!("{displayed_width:.0} points"))
}

pub(crate) fn preview_resize_grip(theme: &Theme, displayed_width: f32, maximum_width: f32) -> El {
    let displayed_width = displayed_width.clamp(PREVIEW_MIN_WIDTH, PREVIEW_MAX_WIDTH);
    let maximum_width = maximum_width.clamp(PREVIEW_MIN_WIDTH, PREVIEW_MAX_WIDTH);
    el().key("preview-resize-grip")
        .role("separator")
        .label("Resize Preview")
        .help("Drag to resize; double-click to reset to 260 points; use Left and Right arrows")
        .focusable(true)
        .cursor(Cursor::ResizeColumn)
        .w(RESIZE_GRIP_WIDTH)
        .h_full()
        .fill(theme.separator.alpha(0.5))
        .on_drag(
            move |state: &mut BrowserState, drag: &mut Drag, tx: &mut Tx| {
                tx.instant();
                match drag.phase {
                    Phase::Down => {
                        drag.data = displayed_width;
                        state.preview_panel_width_draft = Some(displayed_width);
                    }
                    Phase::Move => {
                        let width = (drag.data - drag.dx).clamp(PREVIEW_MIN_WIDTH, maximum_width);
                        state.preview_panel_width_draft = Some(width);
                    }
                    Phase::Up if drag.cancelled() => {
                        state.preview_panel_width_draft = None;
                    }
                    Phase::Up => {
                        let width = (drag.data - drag.dx).clamp(PREVIEW_MIN_WIDTH, maximum_width);
                        state.preview_panel_width_draft = None;
                        if (width - drag.data).abs() > 0.5 {
                            state.set_preview_panel_width(width);
                        }
                    }
                }
            },
        )
        .on_double_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            state.preview_panel_width_draft = None;
            state.set_preview_panel_width(PREVIEW_DEFAULT_WIDTH);
            tx.focus("preview-resize-grip", true);
        })
        .on_key(
            move |state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                let delta = match event.key {
                    Key::Left => 12.0,
                    Key::Right => -12.0,
                    _ => return false,
                };
                let width = (displayed_width + delta).clamp(PREVIEW_MIN_WIDTH, maximum_width);
                state.set_preview_panel_width(width);
                tx.focus("preview-resize-grip", true);
                true
            },
        )
        .a11y_value(format!("{displayed_width:.0} points"))
}

pub(crate) fn inspector_resize_grip(state: &BrowserState, theme: &Theme) -> El {
    let initial = inspector_width(state);
    el().key("inspector-resize-grip")
        .role("separator")
        .label("Resize inspector")
        .focusable(true)
        .w(RESIZE_GRIP_WIDTH)
        .h_full()
        .fill(theme.separator.alpha(0.35))
        .on_drag(|state: &mut BrowserState, drag: &mut Drag, _tx: &mut Tx| {
            resize_inspector(state, drag);
        })
        .on_key(
            move |state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                let delta = match event.key {
                    Key::Left => 12.0,
                    Key::Right => -12.0,
                    _ => return false,
                };
                let width = (inspector_width(state) + delta)
                    .clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH);
                state.set_inspector_width(width);
                tx.focus("inspector-resize-grip", true);
                true
            },
        )
        .a11y_value(format!("{initial:.0} points"))
}

fn resize_inspector(state: &mut BrowserState, drag: &mut Drag) {
    match drag.phase {
        Phase::Down => {
            drag.data = inspector_width(state);
            state.inspector_width_draft = Some(drag.data);
        }
        Phase::Move => {
            let width = (drag.data - drag.dx).clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH);
            state.inspector_width_draft = Some(width);
        }
        Phase::Up if drag.cancelled() => {
            state.inspector_width_draft = None;
        }
        Phase::Up => {
            let width = (drag.data - drag.dx).clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH);
            state.inspector_width_draft = None;
            if (width - drag.data).abs() > 0.5 {
                state.set_inspector_width(width);
            }
        }
    }
}

pub(crate) fn inspector_width(state: &BrowserState) -> f32 {
    state
        .inspector_width_draft
        .unwrap_or_else(|| {
            state
                .settings
                .inspector_width
                .map(|width| width as f32)
                .unwrap_or(280.0)
        })
        .clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
}

pub(crate) fn inspector(state: &BrowserState, theme: &Theme) -> El {
    let active_selection = state.active_pane_selection();
    let active_items = state.active_pane_items();
    let primary_path = if state.settings.dual_pane_enabled
        && state.settings.active_pane == iyeris_core::settings_v4::ActivePane::Right
    {
        state.dual_pane.selected_path.as_deref()
    } else {
        state.selected_path.as_deref()
    };
    let is_valid_selection = |path: &str| {
        active_selection.iter().any(|selected| selected == path)
            && active_items.iter().any(|item| item.path == path)
    };
    let selected_path = primary_path
        .filter(|path| is_valid_selection(path))
        .or_else(|| {
            active_selection
                .iter()
                .find(|path| is_valid_selection(path))
                .map(String::as_str)
        })
        .map(str::to_owned);
    let item = selected_path
        .as_deref()
        .and_then(|path| active_items.iter().find(|item| item.path == path));
    let name = selected_path
        .as_deref()
        .and_then(|path| Path::new(path).file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "No item selected".into());
    let kind = item.map_or("Item details appear here", |item| {
        if item.is_directory { "Folder" } else { "File" }
    });
    let has_single_selection = active_selection.len() == 1 && selected_path.is_some();
    let path = selected_path.unwrap_or_else(|| "Select an item to inspect its details".into());
    let property_path = item.map(|item| item.path.clone());

    let header = row()
        .w_full()
        .h(32.0)
        .center_y()
        .child(
            text("Inspector")
                .font(label_style(state, type_::TITLE))
                .color(theme.text),
        )
        .child(el().grow(1.0))
        .child(
            el().key("inspector-close")
                .role("button")
                .label("Close inspector")
                .focusable(true)
                .w(28.0)
                .h(28.0)
                .center()
                .on_press(|state: &mut BrowserState| state.toggle_inspector())
                .child(
                    text("×")
                        .font(small_style(state))
                        .color(theme.text_secondary),
                ),
        );
    let mut content = col()
        .key("inspector-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(detail("Name", &name, "inspector-name", state, theme))
        .child(detail("Kind", kind, "inspector-kind", state, theme))
        .child(detail("Path", &path, "inspector-path", state, theme))
        .child(
            col()
                .key("inspector-copy-controls")
                .role("group")
                .label("Copy selected item details")
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .key("inspector-copy-row-primary")
                        .w_full()
                        .h(32.0)
                        .gap(6.0)
                        .child(inspector_copy_button(
                            state,
                            theme,
                            "inspector-copy-path",
                            "Copy selected path",
                            "Copy Path",
                            !has_single_selection,
                            |state| state.copy_inspector_path(),
                        ))
                        .child(inspector_copy_button(
                            state,
                            theme,
                            "inspector-copy-name",
                            "Copy selected name",
                            "Copy Name",
                            !has_single_selection,
                            |state| state.copy_inspector_name(),
                        )),
                )
                .child(
                    row()
                        .key("inspector-copy-row-uri")
                        .w_full()
                        .h(32.0)
                        .gap(6.0)
                        .child(inspector_copy_button(
                            state,
                            theme,
                            "inspector-copy-uri",
                            "Copy selected File URI",
                            "Copy URI",
                            !has_single_selection,
                            |state| state.copy_inspector_file_uri(),
                        )),
                ),
        );
    if let Some(path) = property_path {
        content = content.child(
            el().key("inspector-properties")
                .role("button")
                .label("Open full properties")
                .focusable(true)
                .h(32.0)
                .px(10.0)
                .center_y()
                .fill(theme.control_off)
                .on_press(move |state: &mut BrowserState| state.open_properties(path.clone()))
                .child(
                    text("Full Properties…")
                        .font(small_style(state))
                        .color(theme.text),
                ),
        );
    }
    if has_single_selection && let Some(item) = item {
        content = content.child(inspector_checksum_controls(state, theme, item, "inspector"));
    }
    if has_single_selection
        && state.permission_editor.surface
            == Some(crate::shell_permissions::PermissionSurface::Inspector)
    {
        let expanded = state.permission_editor.permissions_expanded;
        content = content.child(
            el().key("inspector-permissions-open")
                .role("button")
                .label(if expanded {
                    "Hide permission editor"
                } else {
                    "Open permission editor"
                })
                .focusable(true)
                .checked(expanded)
                .h(32.0)
                .px(10.0)
                .center_y()
                .fill(if expanded {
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
                    text("Permissions")
                        .font(small_style(state))
                        .color(if expanded { theme.knob } else { theme.text }),
                ),
        );
        if expanded {
            content = content.child(crate::shell_permissions_view::controls(
                state,
                theme,
                crate::shell_permissions::PermissionSurface::Inspector,
            ));
        }
    }

    col()
        .key("inspector-panel")
        .role("region")
        .label("Inspector")
        .w(inspector_width(state))
        .h_full()
        .px(14.0)
        .py(12.0)
        .gap(10.0)
        .fill(theme.card)
        .border_sides([0.0, 0.0, 0.0, 1.0], theme.separator)
        .child(header)
        .child(content)
}

pub(crate) fn inspector_checksum_controls(
    state: &BrowserState,
    theme: &Theme,
    item: &iyeris_core::directory::FileItem,
    key_prefix: &str,
) -> El {
    if item.is_directory || item.is_symlink {
        return text("Checksums are available for regular files only.")
            .key(format!("{key_prefix}-checksum-value"))
            .role("status")
            .label("Checksums are available for regular files only.")
            .font(small_style(state))
            .color(theme.text_secondary)
            .single_line()
            .truncate()
            .w_full();
    }

    let checksum = &state.inspector_checksum;
    let controls_disabled = checksum.loading || checksum.copy_loading;
    let mut algorithms = row()
        .key(format!("{key_prefix}-checksum-algorithms"))
        .role("group")
        .label("Checksum algorithm")
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .scroll_x();
    for (algorithm, label, key) in INSPECTOR_CHECKSUM_ALGORITHMS {
        let selected = checksum.algorithm == algorithm;
        let algorithm_id = algorithm.to_owned();
        let algorithm_key = format!(
            "{key_prefix}-{}",
            key.strip_prefix("inspector-").unwrap_or(key)
        );
        let foreground = if controls_disabled {
            theme.text_secondary
        } else if selected {
            theme.knob
        } else {
            theme.text
        };
        algorithms = algorithms.child(
            el().key(algorithm_key)
                .role("button")
                .label(label)
                .focusable(true)
                .disabled(controls_disabled)
                .checked(selected)
                .h(28.0)
                .px(7.0)
                .radius(tok::radius::MD)
                .center()
                .fill(if controls_disabled {
                    theme.text_secondary.alpha(0.10)
                } else if selected {
                    theme.indicator
                } else {
                    theme.control_off
                })
                .border(1.0, theme.card_border)
                .on_press(move |state: &mut BrowserState| {
                    state.select_inspector_checksum_algorithm(&algorithm_id);
                })
                .child(text(label).font(small_style(state)).color(foreground)),
        );
    }

    let checksum_label = checksum.result.as_ref().map_or_else(
        || {
            if checksum.status.is_empty() {
                format!(
                    "{} has not been calculated.",
                    crate::shell_properties::controls::algorithm_label(&checksum.algorithm)
                )
            } else {
                checksum.status.clone()
            }
        },
        |result| {
            format!(
                "{}: {result}",
                crate::shell_properties::controls::algorithm_label(&checksum.algorithm)
            )
        },
    );
    let mut actions = row()
        .key(format!("{key_prefix}-checksum-controls"))
        .w_full()
        .gap(6.0);
    if checksum.loading {
        actions = actions.child(inspector_checksum_button(
            state,
            theme,
            if checksum.cancel_requested {
                "Cancellation requested"
            } else {
                "Cancel checksum"
            },
            if checksum.cancel_requested {
                "Cancelling…"
            } else {
                "Cancel"
            },
            format!("{key_prefix}-checksum-cancel"),
            checksum.cancel_requested,
            |state| state.cancel_inspector_checksum(),
        ));
    } else {
        actions = actions.child(inspector_checksum_button(
            state,
            theme,
            "Calculate checksum",
            "Calculate",
            format!("{key_prefix}-checksum"),
            checksum.copy_loading,
            |state| state.calculate_inspector_checksum(),
        ));
    }
    if checksum.result.is_some() {
        actions = actions.child(inspector_checksum_button(
            state,
            theme,
            if checksum.copy_loading {
                "Copying checksum result"
            } else {
                "Copy checksum result"
            },
            if checksum.copy_loading {
                "Copying…"
            } else {
                "Copy"
            },
            format!("{key_prefix}-checksum-copy"),
            checksum.copy_loading,
            |state| state.copy_inspector_checksum(),
        ));
    }

    let mut panel = col()
        .key(format!("{key_prefix}-checksum-section"))
        .role("group")
        .label("Checksum")
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .child(
            text("Checksum")
                .font(small_style(state))
                .color(theme.text_secondary),
        )
        .child(algorithms)
        .child(
            text(checksum_label.clone())
                .key(format!("{key_prefix}-checksum-value"))
                .role("status")
                .label(checksum_label)
                .font(small_style(state))
                .color(theme.text_secondary)
                .single_line()
                .truncate()
                .w_full(),
        )
        .child(actions);
    if !checksum.copy_status.is_empty() {
        panel = panel.child(
            text(checksum.copy_status.clone())
                .key(format!("{key_prefix}-checksum-status"))
                .role("status")
                .label(checksum.copy_status.clone())
                .font(small_style(state))
                .color(theme.text_secondary)
                .single_line()
                .truncate()
                .w_full(),
        );
    }
    panel
}

fn inspector_checksum_button(
    state: &BrowserState,
    theme: &Theme,
    accessible_label: &'static str,
    visible_label: &'static str,
    key: impl Into<String>,
    disabled: bool,
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    let foreground = if disabled {
        theme.text_secondary
    } else {
        theme.text
    };
    el().key(key.into())
        .role("button")
        .label(accessible_label)
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .center()
        .radius(tok::radius::MD)
        .fill(if disabled {
            theme.text_secondary.alpha(0.10)
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(visible_label)
                .font(small_style(state))
                .color(foreground),
        )
}

fn inspector_copy_button(
    state: &BrowserState,
    theme: &Theme,
    key: &'static str,
    label: &'static str,
    visible_label: &'static str,
    disabled: bool,
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    let foreground = if disabled {
        theme.text_secondary
    } else {
        theme.text
    };
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .h(32.0)
        .grow(1.0)
        .min_w(0.0)
        .px(6.0)
        .center()
        .radius(tok::radius::MD)
        .fill(if disabled {
            theme.text_secondary.alpha(0.10)
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(visible_label)
                .font(small_style(state))
                .color(foreground),
        )
}

fn detail(
    title: &'static str,
    value: &str,
    key: &'static str,
    state: &BrowserState,
    theme: &Theme,
) -> El {
    col()
        .key(format!("{key}-row"))
        .w_full()
        .gap(3.0)
        .child(
            text(title)
                .font(small_style(state))
                .color(theme.text_secondary),
        )
        .child(
            text(value.to_owned())
                .key(key)
                .role("label")
                .label(value.to_owned())
                .font(body_style(state))
                .color(theme.text)
                .w_full()
                .wrap(),
        )
}

pub(crate) fn accessibility_summary(state: &BrowserState) -> Option<String> {
    let mut enabled = Vec::new();
    if state.settings.large_text {
        enabled.push("Large text");
    }
    if state.settings.high_contrast {
        enabled.push("High contrast");
    }
    if state.settings.reduce_motion {
        enabled.push("Reduced motion");
    }
    if state.settings.visible_focus {
        enabled.push("Visible focus");
    }
    (!enabled.is_empty()).then(|| format!("Accessibility: {}", enabled.join(" · ")))
}

pub(crate) fn body_area(cx: &Cx<BrowserState>, fallback: [f32; 2]) -> [f32; 2] {
    cx.layout_size("browser-body").unwrap_or(fallback)
}
