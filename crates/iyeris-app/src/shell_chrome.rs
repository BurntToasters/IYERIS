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
//!
//! # Git decoration failure modes
//!
//! - A status from a prior path or disabled setting remains visible after navigation or refresh.
//! - A status is represented only by color, or its badge replaces the existing file label.
//! - A duplicate path in the dual panes causes Rune key collisions.
//! - A badge squeezes the filename or overflows in large-text mode.

use std::path::{Component, Path, PathBuf};

use rune::tok::{self, TextStyle, Theme, type_};
use rune::{Cx, Drag, El, Key, KeyEvent, Phase, ScrollSpec, Tx, col, el, row, text};

use crate::shell::BrowserState;

const SIDEBAR_MIN_WIDTH: f32 = 180.0;
const SIDEBAR_MAX_WIDTH: f32 = 360.0;
const INSPECTOR_MIN_WIDTH: f32 = 220.0;
const INSPECTOR_MAX_WIDTH: f32 = 440.0;
const RESIZE_GRIP_WIDTH: f32 = 8.0;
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

pub(crate) fn grid_metrics(state: &BrowserState) -> (f32, f32, f32) {
    if state.settings.large_text {
        (152.0, 178.0, 10.0)
    } else {
        match state.settings.ui_density {
            iyeris_core::settings_v4::UiDensity::Compact => (112.0, 128.0, 8.0),
            iyeris_core::settings_v4::UiDensity::Default => (132.0, 148.0, 10.0),
            iyeris_core::settings_v4::UiDensity::Larger => (148.0, 168.0, 12.0),
        }
    }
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
    let content = if let Some(visible_label) = visible_label {
        row()
            .gap(5.0)
            .center()
            .child(text(glyph).font(small_style(state)).color(foreground))
            .child(
                text(visible_label)
                    .font(small_style(state))
                    .color(foreground),
            )
    } else {
        el().center()
            .child(text(glyph).font(small_style(state)).color(foreground))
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
            |_| {},
        ));
        return breadcrumb_group(bar, breadcrumb_value);
    }

    let mut active_path = home_path.clone().map(PathBuf::from);
    let home_target = home_path.unwrap_or_else(|| state.current_path.clone());
    bar = bar.child(crumb_button(
        state,
        theme,
        "breadcrumb-home",
        "Home Folder",
        false,
        move |state: &mut BrowserState| state.navigate(home_target.clone()),
    ));

    if let Some(root) = active_path.as_ref()
        && let Ok(relative) = Path::new(&state.current_path).strip_prefix(root)
    {
        for (index, component) in relative.components().enumerate() {
            let Component::Normal(name) = component else {
                continue;
            };
            let name = name.to_string_lossy().into_owned();
            let target = active_path
                .as_mut()
                .expect("breadcrumb path exists")
                .join(&name)
                .to_string_lossy()
                .into_owned();
            let key = if index == 0 {
                format!("breadcrumb-{name}")
            } else {
                format!("breadcrumb-{name}-{index}")
            };
            let is_current = target == state.current_path;
            bar = bar
                .child(
                    text("›")
                        .font(small_style(state))
                        .color(theme.text_secondary)
                        .a11y_hidden(),
                )
                .child(crumb_button(
                    state,
                    theme,
                    &key,
                    &name,
                    is_current,
                    move |state: &mut BrowserState| state.navigate(target.clone()),
                ));
        }
    } else {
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
    }
    breadcrumb_group(bar, breadcrumb_value)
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
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    let label = label.to_owned();
    let visible = label.clone();
    el().key(key.to_owned())
        .role("button")
        .label(if current {
            format!("Current folder: {label}")
        } else {
            format!("Open folder: {label}")
        })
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

pub(crate) fn sidebar_resize_grip(state: &BrowserState, theme: &Theme) -> El {
    let initial = sidebar_width(state);
    el().key("sidebar-resize-grip")
        .role("separator")
        .label("Resize sidebar")
        .focusable(true)
        .w(RESIZE_GRIP_WIDTH)
        .h_full()
        .fill(theme.separator.alpha(0.35))
        .on_drag(|state: &mut BrowserState, drag: &mut Drag, _tx: &mut Tx| {
            resize_sidebar(state, drag);
        })
        .on_key(
            move |state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                let delta = match event.key {
                    Key::Left => -12.0,
                    Key::Right => 12.0,
                    _ => return false,
                };
                let width =
                    (sidebar_width(state) + delta).clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
                state.set_sidebar_width(width);
                tx.focus("sidebar-resize-grip", true);
                true
            },
        )
        .a11y_value(format!("{initial:.0} points"))
}

fn resize_sidebar(state: &mut BrowserState, drag: &mut Drag) {
    match drag.phase {
        Phase::Down => drag.data = sidebar_width(state),
        Phase::Move => {
            let width = (drag.data + drag.dx).clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
            state.settings.sidebar_width = Some(f64::from(width));
        }
        Phase::Up => {
            let width = if drag.cancelled() {
                drag.data
            } else {
                (drag.data + drag.dx).clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
            };
            state.set_sidebar_width(width);
        }
    }
}

fn sidebar_width(state: &BrowserState) -> f32 {
    state
        .settings
        .sidebar_width
        .map(|width| width as f32)
        .unwrap_or(208.0)
        .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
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
        Phase::Down => drag.data = inspector_width(state),
        Phase::Move => {
            let width = (drag.data - drag.dx).clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH);
            state.settings.preview_panel_width = Some(f64::from(width));
        }
        Phase::Up => {
            let width = if drag.cancelled() {
                drag.data
            } else {
                (drag.data - drag.dx).clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
            };
            state.set_inspector_width(width);
        }
    }
}

fn inspector_width(state: &BrowserState) -> f32 {
    state
        .settings
        .preview_panel_width
        .map(|width| width as f32)
        .unwrap_or(280.0)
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
