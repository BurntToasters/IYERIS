//! Native bottom drawer for the opt-in Utility Dashboard.
//!
//! The dashboard reuses the active pane's selection and existing action handlers. Its
//! accessibility keys stay under the `utility-*` namespace so it can coexist with Inspector.

use std::path::Path;

use iyeris_core::directory::FileItem;
use rune::tok::{self, Theme, type_};
use rune::{El, ScrollSpec, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_chrome;
use crate::shell_permissions::PermissionSurface;
use crate::shell_permissions_view;
use crate::shell_utility;

const HEADER_HEIGHT: f32 = 38.0;
const MAX_BODY_HEIGHT: f32 = 216.0;
const WIDGET_GAP: f32 = 8.0;
struct UtilityButtonSpec {
    key: String,
    label: String,
    visible_label: String,
    checked: bool,
    disabled: bool,
}

impl UtilityButtonSpec {
    fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        visible_label: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            visible_label: visible_label.into(),
            checked: false,
            disabled: false,
        }
    }

    fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub(crate) fn view(state: &BrowserState, theme: &Theme, available_height: f32) -> Option<El> {
    if !state.settings.show_utility_dashboard {
        return None;
    }

    let collapsed = state.settings.utility_drawer_collapsed;
    let header = header(state, theme, collapsed);
    let mut dashboard = col()
        .key("utility-dashboard")
        .role("region")
        .label("Utility Dashboard")
        .w_full()
        .min_h(0.0)
        .fill(theme.card)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.separator)
        .child(header);

    if !collapsed {
        let body_height = (available_height - HEADER_HEIGHT)
            .clamp(0.0, MAX_BODY_HEIGHT)
            .max(0.0);
        if body_height > 0.0 {
            dashboard = dashboard.child(body(state, theme, body_height));
        }
    }

    Some(dashboard)
}

fn header(state: &BrowserState, theme: &Theme, collapsed: bool) -> El {
    let expanded = !collapsed;
    let collapse_label = if collapsed {
        "Expand Utility Dashboard"
    } else {
        "Collapse Utility Dashboard"
    };
    let customize_label = if state.utility_dashboard.edit_mode {
        "Finish customizing Utility Dashboard"
    } else {
        "Customize Utility Dashboard"
    };
    row()
        .key("utility-dashboard-header")
        .role("group")
        .label("Utility Dashboard controls")
        .w_full()
        .h(HEADER_HEIGHT)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .child(
            text("Utility Dashboard")
                .font(shell_chrome::label_style(state, type_::TITLE))
                .color(theme.text),
        )
        .child(el().grow(1.0))
        .child(utility_button(
            state,
            theme,
            UtilityButtonSpec::new(
                "utility-dashboard-customize",
                customize_label,
                if state.utility_dashboard.edit_mode {
                    "Done"
                } else {
                    "Customize"
                },
            )
            .checked(state.utility_dashboard.edit_mode),
            |state| state.toggle_utility_dashboard_edit_mode(),
        ))
        .child(utility_button(
            state,
            theme,
            UtilityButtonSpec::new(
                "utility-dashboard-collapse",
                collapse_label,
                if collapsed { "Show" } else { "Hide" },
            )
            .checked(expanded),
            |state| state.toggle_utility_dashboard(),
        ))
}

fn body(state: &BrowserState, theme: &Theme, height: f32) -> El {
    let widgets = state.utility_dashboard_widgets();
    let edit_mode = state.utility_dashboard.edit_mode;
    let mut cards = row()
        .key("utility-dashboard-widgets")
        .role("group")
        .label("Utility Dashboard widgets")
        .w_full()
        .h((height - if edit_mode { 36.0 } else { 0.0 }).max(0.0))
        .px(12.0)
        .gap(WIDGET_GAP)
        .scroll_x();

    for (index, widget) in widgets.iter().enumerate() {
        cards = cards.child(widget_card(state, theme, widget, index, widgets.len()));
    }

    let mut panel = col()
        .key("utility-dashboard-body")
        .w_full()
        .h(height)
        .min_h(0.0)
        .gap(4.0)
        .child(cards);
    if edit_mode {
        panel = panel.child(add_widgets(state, theme, &widgets));
    }
    panel
}

fn widget_card(
    state: &BrowserState,
    theme: &Theme,
    widget: &str,
    index: usize,
    count: usize,
) -> El {
    let title = widget_title(widget);
    let mut heading = row()
        .key(format!("utility-widget-heading-{widget}"))
        .w_full()
        .h(32.0)
        .gap(4.0)
        .center_y()
        .child(
            text(title)
                .font(shell_chrome::label_style(state, type_::LABEL))
                .color(theme.text),
        );

    if state.utility_dashboard.edit_mode {
        heading = heading
            .child(el().grow(1.0))
            .child(widget_move_button(state, theme, widget, "left", index == 0))
            .child(widget_move_button(
                state,
                theme,
                widget,
                "right",
                index + 1 == count,
            ))
            .child(utility_button(
                state,
                theme,
                UtilityButtonSpec::new(
                    format!("utility-widget-remove-{widget}"),
                    format!("Remove {title} widget"),
                    "×",
                )
                .disabled(count <= 1),
                {
                    let widget = widget.to_owned();
                    move |state| state.remove_utility_dashboard_widget(&widget)
                },
            ));
    } else {
        heading = heading.child(el().grow(1.0));
    }

    let content = match widget {
        "quick-info" => quick_info(state, theme),
        "recent-operations" => recent_operations(state, theme),
        "storage-overview" => storage_overview(state, theme),
        "favorites" => favorites(state, theme),
        _ => text("Widget unavailable").font(shell_chrome::small_style(state)),
    };

    col()
        .key(format!("utility-widget-{widget}"))
        .role("region")
        .label(title)
        .w(widget_width(widget))
        .h_full()
        .min_w(widget_width(widget))
        .min_h(0.0)
        .px(10.0)
        .py(6.0)
        .gap(4.0)
        .radius(tok::radius::MD)
        .fill(theme.bg)
        .border(1.0, theme.card_border)
        .child(heading)
        .child(content)
}

fn quick_info(state: &BrowserState, theme: &Theme) -> El {
    let active_selection = state.active_pane_selection();
    let item = if active_selection.len() == 1 {
        state
            .active_pane_items()
            .iter()
            .find(|item| item.path == active_selection[0])
    } else {
        None
    };
    let has_single_selection = item.is_some();
    let name = item.map_or_else(|| "No item selected".to_owned(), |item| item.name.clone());
    let kind = item.map_or_else(|| "—".to_owned(), item_kind);
    let path = item.map_or_else(
        || "Select one item in the active pane to view its details.".to_owned(),
        |item| item.path.clone(),
    );

    let mut content = col()
        .key("utility-quick-info-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(6.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(detail(
            state,
            theme,
            "Name",
            &name,
            "utility-quick-info-name",
        ))
        .child(detail(
            state,
            theme,
            "Kind",
            &kind,
            "utility-quick-info-kind",
        ))
        .child(detail(
            state,
            theme,
            "Path",
            &path,
            "utility-quick-info-path",
        ));

    if has_single_selection {
        if state.inspector_open {
            content = content.child(
                text("Copy, permission, and checksum actions are available in Inspector.")
                    .key("utility-quick-info-inspector-actions")
                    .role("status")
                    .label("Copy, permission, and checksum actions are available in Inspector.")
                    .font(shell_chrome::small_style(state))
                    .color(theme.text_secondary)
                    .wrap(),
            );
        } else {
            content = content.child(
                row()
                    .key("utility-quick-info-copy-controls")
                    .role("group")
                    .label("Copy selected item details")
                    .w_full()
                    .gap(5.0)
                    .child(action_button(
                        state,
                        theme,
                        "utility-quick-info-copy-path",
                        "Copy selected path",
                        "Path",
                        false,
                        |state| state.copy_inspector_path(),
                    ))
                    .child(action_button(
                        state,
                        theme,
                        "utility-quick-info-copy-name",
                        "Copy selected name",
                        "Name",
                        false,
                        |state| state.copy_inspector_name(),
                    ))
                    .child(action_button(
                        state,
                        theme,
                        "utility-quick-info-copy-uri",
                        "Copy selected File URI",
                        "URI",
                        false,
                        |state| state.copy_inspector_file_uri(),
                    )),
            );
            if let Some(item) = item {
                content = content.child(shell_chrome::inspector_checksum_controls(
                    state,
                    theme,
                    item,
                    "utility-quick-info",
                ));
            }
            content = content.child(utility_permissions(state, theme));
        }
    }

    content
}

fn utility_permissions(state: &BrowserState, theme: &Theme) -> El {
    let expanded = state.permission_editor.permissions_expanded;
    let mut section = col()
        .key("utility-quick-info-permissions")
        .w_full()
        .min_h(0.0)
        .gap(5.0)
        .child(utility_button(
            state,
            theme,
            UtilityButtonSpec::new(
                "utility-quick-info-permissions-open",
                if expanded {
                    "Hide utility permission editor"
                } else {
                    "Open utility permission editor"
                },
                "Permissions",
            )
            .checked(expanded),
            |state| {
                state.permission_editor.permissions_expanded =
                    !state.permission_editor.permissions_expanded;
            },
        ));
    if expanded {
        section = section.child(shell_permissions_view::controls(
            state,
            theme,
            PermissionSurface::Utility,
        ));
    }
    section
}

fn recent_operations(state: &BrowserState, theme: &Theme) -> El {
    if state.utility_dashboard.recent_operations.is_empty() {
        return text("No recent operations")
            .key("utility-recent-operations-empty")
            .role("status")
            .label("No recent operations")
            .font(shell_chrome::small_style(state))
            .color(theme.text_secondary)
            .w_full();
    }

    let mut entries = col()
        .key("utility-recent-operations-list")
        .role("list")
        .label("Recent file operations")
        .w_full()
        .min_h(0.0)
        .gap(5.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    for (index, operation) in state
        .utility_dashboard
        .recent_operations
        .iter()
        .take(5)
        .enumerate()
    {
        let label = format!(
            "{} · {} · {}",
            operation.kind, operation.name, operation.status
        );
        let mut details = col()
            .key(format!("utility-operation-{}", operation.id))
            .role("listitem")
            .label(label.clone())
            .description(format!(
                "Operation {} recorded at {} milliseconds since the Unix epoch",
                operation.id, operation.timestamp_ms
            ))
            .w_full()
            .min_w(0.0)
            .gap(2.0)
            .child(
                text(label.clone())
                    .key(format!("utility-recent-operation-{index}"))
                    .role("label")
                    .label(label)
                    .font(shell_chrome::small_style(state))
                    .color(theme.text)
                    .truncate(),
            );
        if let Some(error) = operation.error.as_deref() {
            details = details.child(
                text(error.to_owned())
                    .role("status")
                    .label(error.to_owned())
                    .font(shell_chrome::small_style(state))
                    .color(theme.text_secondary)
                    .truncate(),
            );
        }
        entries = entries.child(details);
    }
    entries
}

fn storage_overview(state: &BrowserState, theme: &Theme) -> El {
    let storage = &state.utility_dashboard.storage;
    if storage.loading {
        return text("Checking storage…")
            .key("utility-storage-status")
            .role("status")
            .label("Checking storage")
            .font(shell_chrome::small_style(state))
            .color(theme.text_secondary)
            .w_full();
    }
    let (Some(path), Some(total), Some(free)) =
        (storage.path.as_deref(), storage.total, storage.free)
    else {
        let message = storage
            .error
            .as_deref()
            .unwrap_or("Storage information is unavailable.");
        return text(message.to_owned())
            .key("utility-storage-status")
            .role("status")
            .label(message.to_owned())
            .font(shell_chrome::small_style(state))
            .color(theme.text_secondary)
            .w_full()
            .wrap();
    };
    if total == 0 || free > total {
        return text("Storage information is unavailable.")
            .key("utility-storage-status")
            .role("status")
            .label("Storage information is unavailable")
            .font(shell_chrome::small_style(state))
            .color(theme.text_secondary)
            .w_full();
    }

    let used = total - free;
    let used_percent = (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0);
    col()
        .key("utility-storage-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(5.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            text(format!("Volume: {path}"))
                .key("utility-storage-status")
                .role("status")
                .label(format!("Volume: {path}"))
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .truncate(),
        )
        .child(detail(
            state,
            theme,
            "Mount path",
            path,
            "utility-storage-path",
        ))
        .child(
            text(format!(
                "{} free of {} · {used_percent:.1}% used",
                format_bytes(free),
                format_bytes(total)
            ))
            .key("utility-storage-usage")
            .role("status")
            .label(format!(
                "{} free of {} · {used_percent:.1}% used",
                format_bytes(free),
                format_bytes(total)
            ))
            .font(shell_chrome::small_style(state))
            .color(theme.text),
        )
        .child(
            text(format!("{used_percent:.1}% used · {}", format_bytes(used)))
                .key("utility-storage-used")
                .role("label")
                .label(format!("{used_percent:.1}% used, {}", format_bytes(used)))
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .wrap(),
        )
}

fn favorites(state: &BrowserState, theme: &Theme) -> El {
    if state.settings.bookmarks.is_empty() {
        return text("No favorites saved")
            .key("utility-favorites-empty")
            .role("status")
            .label("No favorites saved")
            .font(shell_chrome::small_style(state))
            .color(theme.text_secondary)
            .w_full();
    }

    let mut entries = col()
        .key("utility-favorites-list")
        .role("list")
        .label("Favorite folders")
        .w_full()
        .min_h(0.0)
        .gap(4.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    for (index, path) in state.settings.bookmarks.iter().take(40).enumerate() {
        let favorite_path = path.clone();
        let name = Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| path.clone());
        entries = entries.child(
            el().key(format!("utility-favorite-{index}"))
                .role("button")
                .label(format!("Open favorite {name}"))
                .focusable(true)
                .h(if state.settings.large_text {
                    38.0
                } else {
                    32.0
                })
                .w_full()
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(tok::radius::SM)
                .fill(theme.control_off)
                .on_press(move |state: &mut BrowserState| {
                    state.navigate_bookmark(favorite_path.clone());
                })
                .child(
                    text("★")
                        .font(shell_chrome::small_style(state))
                        .color(theme.indicator),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(name)
                                .font(shell_chrome::small_style(state))
                                .color(theme.text)
                                .truncate(),
                        )
                        .child(
                            text(path.clone())
                                .font(shell_chrome::small_style(state))
                                .color(theme.text_secondary)
                                .truncate(),
                        ),
                ),
        );
    }
    entries
}

fn add_widgets(state: &BrowserState, theme: &Theme, active: &[String]) -> El {
    let mut row = row()
        .key("utility-dashboard-add-widgets")
        .role("group")
        .label("Add Utility Dashboard widgets")
        .w_full()
        .h(32.0)
        .px(12.0)
        .gap(6.0)
        .center_y()
        .scroll_x();
    for widget in shell_utility::WIDGET_KEYS
        .iter()
        .copied()
        .filter(|widget| !active.iter().any(|active| active == widget))
    {
        let title = widget_title(widget);
        row = row.child(utility_button(
            state,
            theme,
            UtilityButtonSpec::new(
                format!("utility-widget-add-{widget}"),
                format!("Add {title} widget"),
                format!("+ {title}"),
            ),
            {
                let widget = widget.to_owned();
                move |state| state.add_utility_dashboard_widget(&widget)
            },
        ));
    }
    row
}

fn widget_move_button(
    state: &BrowserState,
    theme: &Theme,
    widget: &str,
    direction: &str,
    disabled: bool,
) -> El {
    let (verb, glyph, delta) = match direction {
        "left" => ("Move widget left", "←", -1),
        _ => ("Move widget right", "→", 1),
    };
    let key = format!("utility-widget-move-{direction}-{widget}");
    let accessible_label = format!("{verb} {}", widget_title(widget));
    let widget = widget.to_owned();
    utility_button(
        state,
        theme,
        UtilityButtonSpec::new(key, accessible_label, glyph).disabled(disabled),
        move |state| state.move_utility_dashboard_widget(&widget, delta),
    )
}

fn action_button(
    state: &BrowserState,
    theme: &Theme,
    key: &'static str,
    accessible_label: &'static str,
    visible_label: &'static str,
    disabled: bool,
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    utility_button(
        state,
        theme,
        UtilityButtonSpec::new(key, accessible_label, visible_label).disabled(disabled),
        action,
    )
}

fn utility_button(
    state: &BrowserState,
    theme: &Theme,
    spec: UtilityButtonSpec,
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    let foreground = if spec.disabled {
        theme.text_secondary
    } else if spec.checked {
        theme.knob
    } else {
        theme.text
    };
    el().key(spec.key)
        .role("button")
        .label(spec.label)
        .focusable(true)
        .disabled(spec.disabled)
        .checked(spec.checked)
        .h(if state.settings.large_text {
            34.0
        } else {
            28.0
        })
        .min_w(28.0)
        .px(7.0)
        .center()
        .radius(tok::radius::SM)
        .fill(if spec.disabled {
            theme.text_secondary.alpha(0.10)
        } else if spec.checked {
            theme.indicator
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(spec.visible_label)
                .font(shell_chrome::small_style(state))
                .color(foreground),
        )
}

fn detail(
    state: &BrowserState,
    theme: &Theme,
    title: &'static str,
    value: &str,
    key: &'static str,
) -> El {
    col()
        .key(format!("{key}-row"))
        .w_full()
        .gap(2.0)
        .child(
            text(title)
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(
            text(value.to_owned())
                .key(key)
                .role("label")
                .label(value.to_owned())
                .font(shell_chrome::small_style(state))
                .color(theme.text)
                .w_full()
                .truncate(),
        )
}

fn item_kind(item: &FileItem) -> String {
    if item.is_broken_symlink {
        "Broken symlink".into()
    } else if item.is_symlink {
        "Symlink".into()
    } else if item.is_directory {
        "Folder".into()
    } else {
        "File".into()
    }
}

fn widget_title(widget: &str) -> &'static str {
    match widget {
        "quick-info" => "Quick Info",
        "recent-operations" => "Recent Operations",
        "storage-overview" => "Storage Overview",
        "favorites" => "Favorites",
        _ => "Widget",
    }
}

fn widget_width(widget: &str) -> f32 {
    match widget {
        "quick-info" => 360.0,
        "recent-operations" => 270.0,
        "storage-overview" => 260.0,
        "favorites" => 270.0,
        _ => 240.0,
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut amount = bytes as f64;
    let mut unit = 0;
    while amount >= 1024.0 && unit + 1 < UNITS.len() {
        amount /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{amount:.1} {}", UNITS[unit])
    }
}
