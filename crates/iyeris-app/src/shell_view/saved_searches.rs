//! Native search history, saved-search, and confirmation views.
//!
//! # Failure modes
//!
//! - A saved or recent option launches a different query after sorting, deletion, or MRU reorder:
//!   visible indices are used only for element keys, while actions capture the saved name/query.
//! - Disabled history continues recording or exposes saved/recent options: the panel and actions
//!   are gated by `enable_search_history`, while the profile values remain intact.
//! - Arrow navigation escapes the option list, Enter runs a query instead of the active option, or
//!   Escape strands focus in a hidden panel: the input and every option share one roving cursor.
//! - A saved-search removal acts on the surrounding row or loses the search input: remove is a
//!   distinct listbox option with its own accessible label and action.
//! - Saving accepts an empty name, fails to replace a case-insensitive duplicate, or leaves the
//!   name prompt open: the native dialog starts with the query and delegates validation/upsert to
//!   the store before restoring focus.
//! - Clearing history mutates data before confirmation or clears saved searches: the settings and
//!   popover actions open a separate modal whose cancel path is side-effect free.
//! - The popover, prompt, or confirmation exceeds a narrow window or cannot be reached by keyboard:
//!   the history surface caps at 640 px, dialogs wrap content, and all actions have stable keys.

use iyeris_core::settings_v4::SavedSearch;
use rune::tok::{self, Theme, type_};
use rune::{Align, El, Key, KeyEvent, ScrollSpec, Side, Tx, col, el, row, text, text_input};

use crate::shell::BrowserState;
use crate::shell_chrome;
use crate::shell_chrome::{Glass, GlassExt};

const QUERY_INPUT_KEY: &str = "file-search-field";

pub(super) fn history_button(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.settings.enable_search_history {
        return None;
    }
    let open = state.search.history_open;
    Some(
        el().key("search-history-toggle")
            .role("button")
            .label(if open {
                "Hide search history and saved searches"
            } else {
                "Show search history and saved searches"
            })
            .focusable(true)
            .checked(open)
            .expanded(open)
            .h(30.0)
            .px(9.0)
            .radius(tok::radius::MD)
            .center()
            .fill(if open {
                theme.indicator
            } else {
                theme.control_off
            })
            .border(1.0, theme.card_border)
            .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
                if !state.search.history_open {
                    state.search.filters.expanded = false;
                }
                state.toggle_search_history();
                tx.focus(QUERY_INPUT_KEY, true);
            })
            .child(
                text("History")
                    .font(shell_chrome::small_style(state))
                    .color(if open { theme.knob } else { theme.text }),
            ),
    )
}

pub(super) fn save_button(state: &BrowserState, theme: &Theme) -> El {
    let enabled =
        state.settings.enable_search_history && !state.search.input.text.trim().is_empty();
    el().key("search-save")
        .role("button")
        .label("Save Search")
        .focusable(true)
        .disabled(!enabled)
        .h(30.0)
        .px(9.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if enabled {
            theme.control_off
        } else {
            super::wash(
                theme.text_secondary,
                0.12,
                theme.card,
                state.settings.reduce_transparency,
            )
        })
        .border(1.0, theme.card_border)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            state.begin_save_search();
            state.close_search_history();
            tx.focus_when_shown("saved-search-name", true);
        })
        .child(
            text("Save Search")
                .font(shell_chrome::small_style(state))
                .color(if enabled {
                    theme.text
                } else {
                    theme.text_secondary
                }),
        )
}

pub(super) fn history_panel(state: &BrowserState, theme: &Theme, body_width: f32) -> Option<El> {
    if !state.search.open || !state.search.history_open || !state.settings.enable_search_history {
        return None;
    }

    let saved = state.saved_search_entries();
    let recent = state.settings.search_history.clone();
    let keys = option_keys(state);
    let mut content = col()
        .key("search-history-options")
        .role("listbox")
        .label("Saved searches and recent searches")
        .w_full()
        .gap(3.0);

    if !saved.is_empty() {
        content = content.child(section_heading("Saved Searches", theme));
        for entry in &saved {
            let identity = saved_search_identity(&entry.name);
            let key = format!("saved-search-{identity}");
            let remove_key = format!("saved-search-remove-{identity}");
            let name = entry.name.clone();
            let remove_name = name.clone();
            let selected = selected_for_key(state, &keys, &key);
            let saved_option = saved_option(state, theme, entry, &key, selected, name);
            let remove_option = remove_option(
                state,
                theme,
                &remove_key,
                selected_for_key(state, &keys, &remove_key),
                remove_name,
            );
            content = content.child(
                row()
                    .key(format!("saved-search-row-{identity}"))
                    .role("group")
                    .label(format!("Saved search {}", entry.name))
                    .w_full()
                    .min_w(0.0)
                    .gap(4.0)
                    .child(saved_option)
                    .child(remove_option),
            );
        }
    }

    if !recent.is_empty() {
        content = content.child(section_heading("Recent Searches", theme));
        for query in &recent {
            let key = format!("search-history-recent-{}", history_query_identity(query));
            let selected = selected_for_key(state, &keys, &key);
            let label = format!("Recent search: {query}");
            let query = query.clone();
            content = content.child(
                option_row(state, theme, &key, &label, &query, selected)
                    .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
                        activate_recent(state, query.clone(), tx);
                    })
                    .on_key(move |state: &mut BrowserState, event, tx| {
                        handle_option_key(state, event, tx, key.clone())
                    }),
            );
        }
        let clear_key = "search-history-clear";
        let selected = selected_for_key(state, &keys, clear_key);
        content = content.child(
            option_row(
                state,
                theme,
                clear_key,
                "Clear Search History",
                "Clear recent searches",
                selected,
            )
            .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
                request_clear(state, tx);
            })
            .on_key(|state: &mut BrowserState, event, tx| {
                handle_option_key(state, event, tx, "search-history-clear".to_owned())
            }),
        );
    }

    if saved.is_empty() && recent.is_empty() {
        content = content.child(
            text("No recent searches or saved searches")
                .key("search-history-empty")
                .role("status")
                .label("No recent searches or saved searches")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .w_full()
                .px(10.0)
                .py(8.0),
        );
    }

    Some(
        col()
            .key("search-history-panel")
            .role("region")
            .label("Search history and saved searches")
            .anchored("file-search-panel", Side::Bottom, Align::Start, 2.0)
            .w(body_width.clamp(0.0, 640.0))
            .max_h(330.0)
            .px(8.0)
            .py(6.0)
            .glass(state, theme.card, Glass::Menu)
            .border(1.0, theme.card_border)
            .radius(tok::radius::MD)
            .child(content.max_h(318.0).scroll(ScrollSpec {
                stick_bottom: false,
            })),
    )
}

pub(super) fn custom_extension_hint(state: &BrowserState, theme: &Theme) -> Option<El> {
    let file_type = state.search.filters.applied().file_type.as_deref()?;
    let normalized = file_type.trim().to_ascii_lowercase();
    if normalized.is_empty()
        || normalized.trim_start_matches('.').is_empty()
        || matches!(
            normalized.as_str(),
            "all"
                | "any"
                | "folder"
                | "folders"
                | "image"
                | "images"
                | "video"
                | "videos"
                | "audio"
                | "document"
                | "documents"
                | "archive"
                | "archives"
        )
    {
        return None;
    }
    let extension = normalized.trim_start_matches('.');
    let label = format!("Active extension filter: .{extension}");
    Some(
        row()
            .key("search-filter-custom-extension-hint")
            .role("status")
            .label(label.clone())
            .w_full()
            .h(30.0)
            .px(16.0)
            .center_y()
            .fill(theme.card)
            .child(
                text(label)
                    .font(shell_chrome::small_style(state))
                    .color(theme.text_secondary)
                    .single_line()
                    .w_full()
                    .truncate(),
            ),
    )
}

fn section_heading(label: &'static str, theme: &Theme) -> El {
    text(label)
        .key(match label {
            "Saved Searches" => "saved-search-heading",
            _ => "search-history-heading",
        })
        .role("heading")
        .label(label)
        .font(type_::LABEL)
        .color(theme.text_secondary)
        .w_full()
        .px(8.0)
        .py(3.0)
}

fn saved_option(
    state: &BrowserState,
    theme: &Theme,
    saved: &SavedSearch,
    key: &str,
    selected: bool,
    name: String,
) -> El {
    let mut description = Vec::new();
    description.push(if saved.is_global {
        "Global".to_owned()
    } else {
        "Folder".to_owned()
    });
    if saved.is_regex {
        description.push("Regex".to_owned());
    }
    if saved.filters.as_ref().is_some_and(|filters| {
        filters.file_type.is_some()
            || filters.min_size.is_some()
            || filters.max_size.is_some()
            || filters.date_from.is_some()
            || filters.date_to.is_some()
    }) {
        description.push("Filtered".to_owned());
    }
    if let Some(scope) = saved.scope_path.as_deref() {
        description.push(scope.to_owned());
    }
    let description = description.join(" · ");
    let label = format!("Saved search {name}: {}, {description}", saved.query);
    let activate_name = name.clone();
    row()
        .key(key.to_owned())
        .role("option")
        .label(label)
        .focusable(selected)
        .focus_selected(selected)
        .w_full()
        .min_w(0.0)
        .h(42.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(tok::radius::SM)
        .fill(if selected {
            theme.control_track
        } else {
            theme.card
        })
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            activate_saved(state, activate_name.clone(), tx);
        })
        .on_key({
            let key = key.to_owned();
            move |state: &mut BrowserState, event, tx| {
                handle_option_key(state, event, tx, key.clone())
            }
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
                        .single_line()
                        .w_full()
                        .truncate(),
                )
                .child(
                    text(format!("{} · {description}", saved.query))
                        .font(shell_chrome::small_style(state))
                        .color(theme.text_secondary)
                        .single_line()
                        .w_full()
                        .truncate(),
                ),
        )
}

fn remove_option(
    state: &BrowserState,
    theme: &Theme,
    key: &str,
    selected: bool,
    name: String,
) -> El {
    let label = format!("Remove saved search {name}");
    let remove_name = name.clone();
    el().key(key.to_owned())
        .role("option")
        .label(label)
        .focusable(selected)
        .focus_selected(selected)
        .h(36.0)
        .w(36.0)
        .center()
        .radius(tok::radius::SM)
        .fill(if selected {
            theme.control_track
        } else {
            theme.control_off
        })
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.delete_saved_search(&remove_name);
            state.search.history_cursor = None;
            tx.focus_when_shown(QUERY_INPUT_KEY, true);
        })
        .on_key({
            let key = key.to_owned();
            move |state: &mut BrowserState, event, tx| {
                if event.key == Key::Enter {
                    activate_option(state, &key, tx);
                    true
                } else {
                    handle_option_key(state, event, tx, key.clone())
                }
            }
        })
        .child(
            text("×")
                .font(shell_chrome::small_style(state))
                .color(if selected {
                    theme.text
                } else {
                    theme.text_secondary
                }),
        )
}

fn option_row(
    state: &BrowserState,
    theme: &Theme,
    key: &str,
    label: &str,
    visible: &str,
    selected: bool,
) -> El {
    let key_owned = key.to_owned();
    row()
        .key(key.to_owned())
        .role("option")
        .label(label)
        .focusable(selected)
        .focus_selected(selected)
        .w_full()
        .min_w(0.0)
        .h(34.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(tok::radius::SM)
        .fill(if selected {
            theme.control_track
        } else {
            theme.card
        })
        .child(
            text("⌕")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(
            text(visible.to_owned())
                .font(shell_chrome::small_style(state))
                .color(theme.text)
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .on_key(move |state: &mut BrowserState, event, tx| {
            handle_option_key(state, event, tx, key_owned.clone())
        })
}

fn selected_for_key(state: &BrowserState, keys: &[String], key: &str) -> bool {
    keys.iter().any(|option| option == key) && state.search.history_cursor.as_deref() == Some(key)
}

fn saved_search_identity(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn history_query_identity(query: &str) -> String {
    query
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn saved_name_for_identity(state: &BrowserState, identity: &str) -> Option<String> {
    state
        .saved_search_entries()
        .into_iter()
        .find(|saved| saved_search_identity(&saved.name) == identity)
        .map(|saved| saved.name)
}

fn option_keys(state: &BrowserState) -> Vec<String> {
    let mut keys = Vec::new();
    for saved in state.saved_search_entries() {
        let identity = saved_search_identity(&saved.name);
        keys.push(format!("saved-search-{identity}"));
        keys.push(format!("saved-search-remove-{identity}"));
    }
    for query in &state.settings.search_history {
        keys.push(format!(
            "search-history-recent-{}",
            history_query_identity(query)
        ));
    }
    if !state.settings.search_history.is_empty() {
        keys.push("search-history-clear".to_owned());
    }
    keys
}

fn move_cursor(state: &mut BrowserState, current_key: Option<&str>, delta: isize, tx: &mut Tx) {
    let keys = option_keys(state);
    if keys.is_empty() {
        state.search.history_cursor = None;
        return;
    }
    let current = current_key
        .and_then(|key| keys.iter().position(|option| option == key))
        .or_else(|| {
            state
                .search
                .history_cursor
                .as_deref()
                .and_then(|key| keys.iter().position(|option| option == key))
        });
    let index = match (current, delta) {
        (Some(current), -1) => (current + keys.len() - 1) % keys.len(),
        (Some(current), 1) => (current + 1) % keys.len(),
        (None, -1) => keys.len() - 1,
        _ => 0,
    };
    state.search.history_cursor = Some(keys[index].clone());
    tx.focus(keys[index].clone(), true);
}

fn move_to_boundary(state: &mut BrowserState, end: bool, tx: &mut Tx) {
    let keys = option_keys(state);
    if keys.is_empty() {
        state.search.history_cursor = None;
        return;
    }
    let index = if end { keys.len() - 1 } else { 0 };
    state.search.history_cursor = Some(keys[index].clone());
    tx.focus(keys[index].clone(), true);
}

pub(super) fn handle_input_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if !state.settings.enable_search_history {
        return false;
    }
    match event.key {
        Key::Up | Key::Down | Key::Home | Key::End => {
            if !state.search.history_open {
                state.toggle_search_history();
            }
            match event.key {
                Key::Up => move_cursor(state, None, -1, tx),
                Key::Down => move_cursor(state, None, 1, tx),
                Key::Home => move_to_boundary(state, false, tx),
                Key::End => move_to_boundary(state, true, tx),
                _ => {}
            }
            true
        }
        Key::Enter if state.search.history_open => {
            if let Some(key) = state.search.history_cursor.clone() {
                activate_option(state, &key, tx);
                true
            } else {
                state.close_search_history();
                false
            }
        }
        Key::Escape if state.search.history_open => {
            state.close_search_history();
            tx.focus(QUERY_INPUT_KEY, true);
            true
        }
        _ => false,
    }
}

fn handle_option_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx, key: String) -> bool {
    match event.key {
        Key::Up => move_cursor(state, Some(&key), -1, tx),
        Key::Down => move_cursor(state, Some(&key), 1, tx),
        Key::Home => move_to_boundary(state, false, tx),
        Key::End => move_to_boundary(state, true, tx),
        Key::Enter => activate_option(state, &key, tx),
        Key::Escape => {
            state.close_search_history();
            tx.focus(QUERY_INPUT_KEY, true);
        }
        _ => return false,
    }
    true
}

fn activate_option(state: &mut BrowserState, key: &str, tx: &mut Tx) {
    if key == "search-history-clear" {
        request_clear(state, tx);
    } else if let Some(identity) = key.strip_prefix("search-history-recent-") {
        if let Some(query) = state
            .settings
            .search_history
            .iter()
            .find(|query| history_query_identity(query) == identity)
            .cloned()
        {
            activate_recent(state, query, tx);
        }
    } else if let Some(identity) = key.strip_prefix("saved-search-remove-") {
        if let Some(name) = saved_name_for_identity(state, identity) {
            state.delete_saved_search(&name);
            state.search.history_cursor = None;
            tx.focus_when_shown(QUERY_INPUT_KEY, true);
        }
    } else if let Some(identity) = key.strip_prefix("saved-search-")
        && let Some(name) = saved_name_for_identity(state, identity)
    {
        activate_saved(state, name, tx);
    }
}

fn activate_recent(state: &mut BrowserState, query: String, tx: &mut Tx) {
    state.close_search_history();
    state.search.input.text = query;
    state.search.input_changed();
    state.submit_search();
    tx.focus_when_shown(QUERY_INPUT_KEY, true);
}

fn activate_saved(state: &mut BrowserState, name: String, tx: &mut Tx) {
    state.close_search_history();
    state.load_saved_search(&name);
    tx.focus_when_shown(QUERY_INPUT_KEY, true);
}

fn request_clear(state: &mut BrowserState, tx: &mut Tx) {
    state.close_search_history();
    state.request_clear_search_history();
    tx.focus_when_shown("search-history-clear-cancel", true);
}

pub(super) fn save_prompt(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.search.save_prompt_open {
        return None;
    }
    let input = text_input(&state.search.save_name, type_::BODY)
        .key("saved-search-name")
        .label("Saved search name")
        .single_line()
        .w_full()
        .min_w(0.0)
        .color(theme.text)
        .placeholder("Enter a name for this search", theme.text_secondary)
        .on_edit(|state: &mut BrowserState| &mut state.search.save_name)
        .on_input_change(|state: &mut BrowserState, _| state.search.save_error = None)
        .on_submit(|state: &mut BrowserState, tx: &mut Tx| {
            state.save_search();
            let target = if state.search.save_prompt_open {
                "saved-search-name"
            } else {
                QUERY_INPUT_KEY
            };
            tx.focus_when_shown(target, true);
        })
        .on_input_key(|state: &mut BrowserState, event, tx| {
            if event.key == Key::Escape {
                state.cancel_save_search();
                tx.focus_when_shown(QUERY_INPUT_KEY, true);
                true
            } else {
                false
            }
        });
    let help = state
        .search
        .save_error
        .as_deref()
        .unwrap_or("Choose a name for this search. Saving an existing name updates it.");
    let help_role = if state.search.save_error.is_some() {
        "alert"
    } else {
        "label"
    };
    let save_prompt_help = text(help.to_owned())
        .key("saved-search-name-help")
        .role(help_role)
        .label(help.to_owned())
        .font(shell_chrome::small_style(state))
        .color(theme.text_secondary)
        .wrap();
    Some(
        row()
            .key("saved-search-name-overlay")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .glass(
                state,
                super::wash(theme.bg, 0.72, theme.bg, state.settings.reduce_transparency),
                Glass::Scrim,
            )
            .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
                state.cancel_save_search();
                tx.focus(QUERY_INPUT_KEY, true);
            })
            .child(
                col()
                    .key("saved-search-name-dialog")
                    .role("dialog")
                    .label("Save Search")
                    .w_full()
                    .max_w(480.0)
                    .px(16.0)
                    .py(14.0)
                    .gap(12.0)
                    .glass(state, theme.card, Glass::Modal)
                    .border(1.0, theme.card_border)
                    .radius(tok::radius::MD)
                    .child(
                        text("Save Search")
                            .key("saved-search-name-title")
                            .role("heading")
                            .label("Save Search")
                            .font(type_::TITLE)
                            .color(theme.text),
                    )
                    .child(save_prompt_help)
                    .child(input)
                    .child(
                        row()
                            .key("saved-search-name-actions")
                            .w_full()
                            .gap(8.0)
                            .child(dialog_button(
                                "Cancel",
                                "saved-search-name-cancel",
                                true,
                                false,
                                false,
                                theme,
                                state.settings.reduce_transparency,
                                |state, tx| {
                                    state.cancel_save_search();
                                    tx.focus(QUERY_INPUT_KEY, true);
                                },
                            ))
                            .child(dialog_button(
                                "Save",
                                "saved-search-name-save",
                                false,
                                false,
                                state.search.save_name.text.trim().is_empty(),
                                theme,
                                state.settings.reduce_transparency,
                                |state, tx| {
                                    state.save_search();
                                    let target = if state.search.save_prompt_open {
                                        "saved-search-name"
                                    } else {
                                        QUERY_INPUT_KEY
                                    };
                                    tx.focus_when_shown(target, true);
                                },
                            )),
                    ),
            ),
    )
}

pub(super) fn clear_confirmation(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.search.clear_history_confirmation {
        return None;
    }
    let focus_target = if state.search.open {
        QUERY_INPUT_KEY
    } else {
        "settings-search-history-clear"
    };
    Some(
        row()
            .key("search-history-clear-overlay")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .glass(
                state,
                super::wash(theme.bg, 0.72, theme.bg, state.settings.reduce_transparency),
                Glass::Scrim,
            )
            .modal_tx(true, move |state: &mut BrowserState, tx: &mut Tx| {
                state.cancel_clear_search_history();
                tx.focus(focus_target, true);
            })
            .child(
                col()
                    .key("search-history-clear-confirm")
                    .role("dialog")
                    .label("Clear Search History?")
                    .w_full()
                    .max_w(480.0)
                    .px(16.0)
                    .py(14.0)
                    .gap(12.0)
                    .glass(state, theme.card, Glass::Modal)
                    .border(1.0, theme.card_border)
                    .radius(tok::radius::MD)
                    .child(
                        text("Clear Search History?")
                            .key("search-history-clear-title")
                            .role("heading")
                            .label("Clear Search History?")
                            .font(type_::TITLE)
                            .color(theme.text),
                    )
                    .child(
                        text("This removes recent queries. Saved searches will remain.")
                            .key("search-history-clear-message")
                            .role("status")
                            .label("This removes recent queries. Saved searches will remain.")
                            .font(shell_chrome::small_style(state))
                            .color(theme.text_secondary)
                            .wrap(),
                    )
                    .child(
                        row()
                            .key("search-history-clear-actions")
                            .w_full()
                            .gap(8.0)
                            .child(dialog_button(
                                "Cancel",
                                "search-history-clear-cancel",
                                true,
                                false,
                                false,
                                theme,
                                state.settings.reduce_transparency,
                                move |state, tx| {
                                    state.cancel_clear_search_history();
                                    tx.focus(focus_target, true);
                                },
                            ))
                            .child(dialog_button(
                                "Clear History",
                                "search-history-clear-accept",
                                false,
                                true,
                                false,
                                theme,
                                state.settings.reduce_transparency,
                                move |state, tx| {
                                    state.clear_search_history();
                                    tx.focus_when_shown(focus_target, true);
                                },
                            )),
                    ),
            ),
    )
}

#[allow(clippy::too_many_arguments)]
fn dialog_button(
    label: &'static str,
    key: &'static str,
    autofocus: bool,
    destructive: bool,
    disabled: bool,
    theme: &Theme,
    reduce_transparency: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    let mut button = el()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .h(36.0)
        .grow(1.0)
        .px(12.0)
        .center()
        .radius(tok::radius::MD)
        .fill(if disabled {
            super::wash(theme.text_secondary, 0.12, theme.card, reduce_transparency)
        } else if destructive {
            theme.control_off
        } else {
            theme.indicator
        })
        .on_press_tx(action)
        .child(text(label).font(type_::LABEL).color(if disabled {
            theme.text_secondary
        } else if destructive {
            theme.text
        } else {
            theme.knob
        }));
    if autofocus {
        button = button.autofocus();
    }
    button
}
