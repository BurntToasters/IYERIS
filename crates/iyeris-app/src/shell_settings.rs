//! Settings controls for fields already persisted by the v4 settings model.
//!
//! # Failure modes
//!
//! - Sort controls may not reorder/persist; `settings-panel-controls` checks visible order and saved v4 settings.
//! - Hidden/recent controls may change only the panel; check listing, sidebar, and persistence after each action.
//! - Writes may lose unrelated v4 values or edit v3; sentinel bookmark/recent/theme/indexer/startup values detect this.
//! - Descending sort may put folders after files; check the folder-first order.
//! - Checksum defaults may be unclear, fail to persist, or be ignored by Properties after restart;
//!   verify each algorithm and known digest before and after restart.
//! - Per-file overrides may replace the default, or default changes may drop auto-checksum;
//!   compare saved values for both preferences.
//! - Short windows/large text may clip Close/settings; check 640x550, bounded body, and keyboard indexing access.
//! - Refresh/keyboard input may reset settings scroll or focus; check `settings-panel-scroll` and the focused target.
//! - Auto-checksum may not be opt-in, its `<10 MiB` limit may be misstated, or its toggle may change the default algorithm.
//! - Git badges/errors may survive disable/navigation or overwrite action status;
//!   include-untracked and branch preferences may fail to persist or refresh.
//! - Local file clipboard must work with fallback off and win over OS payloads.
//! - OS reads must not happen during render or when disabled; empty, text, and failed data must not paste.
//! - Toolbar, context, and keyboard Paste share eligibility and keep destination/action guards.
//! - The accessible `globalClipboard` preference must persist without replacing unrelated settings.
//! - Clipboard placement may shift indexer/checksum targets offscreen; preserve their geometry and keyboard-scroll access.

mod indexing;

use iyeris_core::settings_v4::{ChecksumAlgorithm, SortBy, SortOrder, ViewMode};
use rune::tok::{self, Theme, type_};
use rune::{El, ScrollSpec, Tx, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_shortcuts::editor;

const CHECKSUM_ALGORITHMS: [(ChecksumAlgorithm, &str, &str); 5] = [
    (
        ChecksumAlgorithm::Sha256,
        "SHA-256",
        "settings-checksum-algo-sha256",
    ),
    (ChecksumAlgorithm::Md5, "MD5", "settings-checksum-algo-md5"),
    (
        ChecksumAlgorithm::Blake3,
        "BLAKE3",
        "settings-checksum-algo-blake3",
    ),
    (
        ChecksumAlgorithm::Sha512,
        "SHA-512",
        "settings-checksum-algo-sha512",
    ),
    (
        ChecksumAlgorithm::Crc32,
        "CRC32",
        "settings-checksum-algo-crc32",
    ),
];

const SETTINGS_PANEL_HEADING_SPACE: f32 = 56.0;

pub(crate) fn panel(
    state: &BrowserState,
    theme: &Theme,
    dark: bool,
    available_height: f32,
) -> Option<El> {
    if state.shortcuts_editor.open {
        return editor::panel(state, theme);
    }
    if !state.settings_panel_open {
        return None;
    }

    let mut sort_by = row()
        .key("settings-sort-controls")
        .w_full()
        .gap(6.0)
        .scroll_x();
    for (sort, label, key) in [
        (SortBy::Name, "Name", "settings-sort-name"),
        (SortBy::Type, "Type", "settings-sort-type"),
        (SortBy::Size, "Size", "settings-sort-size"),
        (SortBy::Date, "Date", "settings-sort-date"),
    ] {
        sort_by = sort_by.child(control(
            label,
            key,
            state.settings.sort_by == sort,
            move |state| state.set_sort_by(sort),
            theme,
            dark,
        ));
    }

    let mut sort_order = row().key("settings-order-controls").w_full().gap(6.0);
    for (order, label, key) in [
        (SortOrder::Asc, "Ascending", "settings-order-asc"),
        (SortOrder::Desc, "Descending", "settings-order-desc"),
    ] {
        sort_order = sort_order.child(control(
            label,
            key,
            state.settings.sort_order == order,
            move |state| state.set_sort_order(order),
            theme,
            dark,
        ));
    }

    let mut display = row()
        .key("settings-display-controls")
        .w_full()
        .gap(6.0)
        .scroll_x();
    display = display
        .child(control(
            "Show hidden files",
            "settings-hidden-toggle",
            state.settings.show_hidden_files,
            |state| state.set_hidden(!state.settings.show_hidden_files),
            theme,
            dark,
        ))
        .child(control(
            "Show recent files",
            "settings-recent-toggle",
            state.settings.show_recent_files,
            |state| state.set_recent_files_visible(!state.settings.show_recent_files),
            theme,
            dark,
        ))
        .child(control(
            "Confirm file operations",
            "settings-confirm-file-operations",
            state.settings.confirm_file_operations,
            |state| {
                state.settings.confirm_file_operations = !state.settings.confirm_file_operations;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "List",
            "settings-view-list",
            state.view_mode() == ViewMode::List,
            |state| state.set_view_mode(ViewMode::List),
            theme,
            dark,
        ))
        .child(control(
            "Grid",
            "settings-view-grid",
            state.view_mode() == ViewMode::Grid,
            |state| state.set_view_mode(ViewMode::Grid),
            theme,
            dark,
        ))
        .child(control(
            "Dual pane",
            "dual-pane-toggle",
            state.settings.dual_pane_enabled,
            |state| state.set_dual_pane_enabled(!state.settings.dual_pane_enabled),
            theme,
            dark,
        ))
        .child(control(
            "Show Utility Dashboard",
            "settings-utility-dashboard-toggle",
            state.settings.show_utility_dashboard,
            |state| {
                state.set_utility_dashboard_enabled(!state.settings.show_utility_dashboard);
            },
            theme,
            dark,
        ));
    display = display.child(shortcut_control(theme));

    let clipboard = row()
        .key("settings-clipboard-controls")
        .role("group")
        .label("Clipboard settings")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Enable global clipboard",
            "settings-global-clipboard-toggle",
            state.settings.global_clipboard,
            |state| {
                state.settings.global_clipboard = !state.settings.global_clipboard;
                state.persist_settings();
            },
            theme,
            dark,
        ));

    let git_status = row()
        .key("settings-git-status-controls")
        .role("group")
        .label("Git status settings")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Enable Git status",
            "settings-git-status-toggle",
            state.settings.enable_git_status,
            |state| {
                state.settings.enable_git_status = !state.settings.enable_git_status;
                state.persist_settings();
                state.refresh_git_status(true);
            },
            theme,
            dark,
        ))
        .child(control(
            "Include untracked files",
            "settings-git-untracked-toggle",
            state.settings.git_include_untracked,
            |state| {
                state.settings.git_include_untracked = !state.settings.git_include_untracked;
                state.persist_settings();
                state.refresh_git_status(true);
            },
            theme,
            dark,
        ))
        .child(control(
            "Show Git branch",
            "settings-git-branch-toggle",
            state.settings.status_bar_items.git_branch,
            |state| {
                state.settings.status_bar_items.git_branch =
                    !state.settings.status_bar_items.git_branch;
                state.persist_settings();
                state.refresh_git_status(true);
            },
            theme,
            dark,
        ));

    let search = row()
        .key("settings-search-controls")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Enable Home folder content search",
            "settings-global-content-search",
            state.settings.global_content_search,
            |state| state.set_global_content_search(!state.settings.global_content_search),
            theme,
            dark,
        ));

    let history_max = search_history_max(state.settings.max_search_history_items);
    let search_history = row()
        .key("settings-search-history-controls")
        .role("group")
        .label("Search history settings")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Enable search history",
            "settings-search-history-toggle",
            state.settings.enable_search_history,
            |state| {
                state.settings.enable_search_history = !state.settings.enable_search_history;
                if !state.settings.enable_search_history {
                    state.close_search_history();
                }
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(history_step_control(
            "Decrease maximum recent searches",
            "settings-search-history-max-decrease",
            history_max <= 1,
            false,
            theme,
            |state| {
                state.settings.max_search_history_items =
                    (search_history_max(state.settings.max_search_history_items) - 1).max(1);
                state
                    .settings
                    .search_history
                    .truncate(state.settings.max_search_history_items as usize);
                state.persist_settings();
            },
        ))
        .child(
            text(format!("Maximum recent searches: {history_max}"))
                .key("settings-search-history-max-value")
                .role("status")
                .label(format!("Maximum recent searches: {history_max}"))
                .font(type_::LABEL)
                .color(theme.text)
                .center(),
        )
        .child(history_step_control(
            "Increase maximum recent searches",
            "settings-search-history-max-increase",
            history_max >= 20,
            false,
            theme,
            |state| {
                state.settings.max_search_history_items =
                    (search_history_max(state.settings.max_search_history_items) + 1).min(20);
                state.persist_settings();
            },
        ))
        .child(history_clear_control(
            !state.settings.enable_search_history || state.settings.search_history.is_empty(),
            theme,
        ));

    let mut checksum_algorithms = row()
        .key("settings-checksum-controls")
        .role("group")
        .label("Default checksum algorithm")
        .w_full()
        .gap(6.0)
        .scroll_x();
    for (algorithm, label, key) in CHECKSUM_ALGORITHMS {
        checksum_algorithms = checksum_algorithms.child(control(
            label,
            key,
            state.settings.default_checksum_algorithm == algorithm,
            move |state| {
                if state.settings.default_checksum_algorithm == algorithm {
                    return;
                }
                state.settings.default_checksum_algorithm = algorithm;
                state.persist_settings();
            },
            theme,
            dark,
        ));
    }
    let auto_checksum = control(
        "Automatically calculate checksums",
        "settings-auto-checksum-toggle",
        state.settings.enable_auto_checksum,
        |state| {
            state.settings.enable_auto_checksum = !state.settings.enable_auto_checksum;
            state.persist_settings();
        },
        theme,
        dark,
    );

    let close = control(
        "Close",
        "settings-close",
        false,
        |state| state.close_settings_panel(),
        theme,
        dark,
    );
    let title = row()
        .key("settings-panel-heading")
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text("Browser settings")
                .font(type_::LABEL)
                .color(theme.text),
        )
        .child(el().grow(1.0))
        .child(close);

    let body_height = (available_height - SETTINGS_PANEL_HEADING_SPACE).max(0.0);
    let settings_body = col()
        .key("settings-panel-scroll")
        .role("region")
        .label("Settings options")
        .w_full()
        .gap(6.0)
        .child(
            text("Sort by")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(sort_by)
        .child(sort_order)
        .child(display)
        .child(
            text("Git status")
                .key("settings-git-status-heading")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(git_status)
        .child(
            text("Checksums")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(checksum_algorithms)
        .child(
            text("Default for new checksum calculations. Change the algorithm in Inspector or Properties.")
                .key("settings-checksum-help")
                .role("label")
                .label("Default for new checksum calculations. Change the algorithm in Inspector or Properties.")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(auto_checksum)
        .child(
            text("Auto-checksum runs only when this window is focused and Inspector is open, for selected regular files smaller than 10 MiB.")
                .key("settings-auto-checksum-help")
                .role("label")
                .label("Auto-checksum runs only when this window is focused and Inspector is open, for selected regular files smaller than 10 MiB.")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(
            text("Search")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(search)
        .child(search_history)
        .child(
            text("Folders are always listed before files.")
                .key("settings-folders-first")
                .role("label")
                .label("Folders are always listed before files.")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(indexing::controls(state, theme, dark))
        .child(clipboard)
        .max_h(body_height)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false });

    Some(
        col()
            .key("settings-panel")
            .role("region")
            .label("Browser settings")
            .w_full()
            .max_h(available_height)
            .min_h(0.0)
            .px(12.0)
            .py(8.0)
            .gap(6.0)
            .fill(theme.card)
            .child(title)
            .child(settings_body),
    )
}

fn search_history_max(value: i64) -> i64 {
    if value == 0 { 5 } else { value.clamp(1, 20) }
}

fn history_step_control(
    label: &'static str,
    key: &'static str,
    disabled: bool,
    checked: bool,
    theme: &Theme,
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .checked(checked)
        .h(30.0)
        .px(9.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if disabled {
            theme.text_secondary.alpha(0.12)
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(match key {
                "settings-search-history-max-decrease" => "−",
                "settings-search-history-max-increase" => "+",
                _ => label,
            })
            .font(type_::LABEL)
            .color(if disabled {
                theme.text_secondary
            } else {
                theme.text
            }),
        )
}

fn history_clear_control(disabled: bool, theme: &Theme) -> El {
    el().key("settings-search-history-clear")
        .role("button")
        .label("Clear Search History")
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if disabled {
            theme.text_secondary.alpha(0.12)
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            state.request_clear_search_history();
            tx.focus_when_shown("search-history-clear-cancel", true);
        })
        .child(text("Clear History").font(type_::LABEL).color(if disabled {
            theme.text_secondary
        } else {
            theme.text
        }))
}

fn control(
    label: &'static str,
    key: &'static str,
    checked: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
    _dark: bool,
) -> El {
    let fill = if checked {
        theme.indicator
    } else {
        theme.control_off
    };
    let foreground = if checked { theme.knob } else { theme.text };
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .checked(checked)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(fill)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(text(label).font(type_::LABEL).color(foreground))
}

fn shortcut_control(theme: &Theme) -> El {
    el().key("settings-shortcuts-open")
        .role("button")
        .label("Keyboard Shortcuts")
        .focusable(true)
        .checked(false)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(theme.control_off)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            editor::open_from_settings(state);
            tx.focus_when_shown("shortcuts-editor-close", true);
        })
        .child(
            text("Keyboard Shortcuts")
                .font(type_::LABEL)
                .color(theme.text),
        )
}
