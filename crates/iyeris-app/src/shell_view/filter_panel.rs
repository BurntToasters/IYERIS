//! Accessible Rune controls for native search filters.
//!
//! # Failure modes
//!
//! - The panel cannot open, cannot be reached by keyboard, or reports the wrong expanded state.
//! - Category and unit radio groups allow multiple selections or ignore Left/Right navigation.
//! - Min and max units share a value, the panel exceeds its 640 px cap, or settings text scaling
//!   makes labels and controls clip.
//! - Invalid draft values are applied without a visible alert and focus on the invalid field.
//! - Clear leaves an applied filter or regex/content mode active, or changes query/scope.

use rune::tok::{self, Theme};
use rune::{El, Key, Tx, col, el, row, text, text_input};

use crate::shell::BrowserState;
use crate::shell_chrome;
use crate::shell_search_filters::{SearchFileType, SearchSizeUnit};

const TYPE_CHOICES: [(SearchFileType, &str); 7] = [
    (SearchFileType::Any, "search-filter-type-any"),
    (SearchFileType::Folders, "search-filter-type-folders"),
    (SearchFileType::Images, "search-filter-type-images"),
    (SearchFileType::Videos, "search-filter-type-videos"),
    (SearchFileType::Audio, "search-filter-type-audio"),
    (SearchFileType::Documents, "search-filter-type-documents"),
    (SearchFileType::Archives, "search-filter-type-archives"),
];

#[derive(Clone, Copy)]
enum SizeEndpoint {
    Minimum,
    Maximum,
}

pub(super) fn toggle_button(state: &BrowserState, theme: &Theme) -> El {
    let count = state
        .search
        .filters
        .active_count(state.search.regex, state.search.in_contents);
    let expanded = state.search.filters.expanded;
    let button_label = if count == 0 {
        "Filters".to_owned()
    } else {
        format!("Filters {count}")
    };
    let accessible_label = if count == 0 {
        "Search filters".to_owned()
    } else {
        format!("Search filters, {count} active")
    };

    el().key("search-filter-open")
        .role("button")
        .label(accessible_label)
        .focusable(true)
        .checked(expanded || count > 0)
        .expanded(expanded)
        .h(30.0)
        .px(9.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if expanded || count > 0 {
            theme.indicator
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            state.search.filters.expanded = !state.search.filters.expanded;
            state.search.filters.clear_validation();
            if state.search.filters.expanded {
                state.close_search_history();
                tx.focus("search-filter-type-any", true);
            } else {
                tx.focus("search-filter-open", true);
            }
        })
        .child(
            text(button_label)
                .font(shell_chrome::small_style(state))
                .color(if expanded || count > 0 {
                    theme.knob
                } else {
                    theme.text
                }),
        )
}

pub(super) fn panel(state: &BrowserState, theme: &Theme, body_width: f32) -> El {
    let count = state
        .search
        .filters
        .active_count(state.search.regex, state.search.in_contents);
    let count_label = active_count_label(count);
    let mut type_choices = row()
        .key("search-filter-type-group")
        .role("radiogroup")
        .label("File type")
        .focus_group()
        .w_full()
        .h(30.0)
        .gap(4.0)
        .center_y();
    for (file_type, key) in TYPE_CHOICES {
        type_choices = type_choices.child(type_choice(state, theme, file_type, key));
    }

    let header = row()
        .key("search-filter-header")
        .w_full()
        .h(28.0)
        .gap(8.0)
        .center_y()
        .child(
            text("Search Filters")
                .font(shell_chrome::body_style(state))
                .color(theme.text),
        )
        .child(el().grow(1.0).min_w(0.0))
        .child(
            text(count_label.clone())
                .key("search-filter-count")
                .role("status")
                .label(count_label)
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        );

    let sizes = row()
        .key("search-filter-sizes")
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(size_endpoint(state, theme, SizeEndpoint::Minimum))
        .child(size_endpoint(state, theme, SizeEndpoint::Maximum));

    let dates = row()
        .key("search-filter-dates")
        .w_full()
        .min_w(0.0)
        .h(34.0)
        .gap(8.0)
        .center_y()
        .child(
            text("Modified from")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(date_input(state, theme, true).grow(1.0).min_w(80.0))
        .child(
            text("to")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(date_input(state, theme, false).grow(1.0).min_w(80.0));

    let mut panel = col()
        .key("search-filter-panel")
        .role("region")
        .label("Search filters")
        .w(body_width.clamp(0.0, 640.0))
        .max_w(640.0)
        .min_w(0.0)
        .px(12.0)
        .py(10.0)
        .gap(8.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .radius(tok::radius::LG)
        .child(header)
        .child(
            row()
                .key("search-filter-type-row")
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    text("Type")
                        .font(shell_chrome::small_style(state))
                        .color(theme.text_secondary),
                )
                .child(type_choices),
        )
        .child(sizes)
        .child(dates);

    if let Some(message) = state.search.filters.validation_error.as_deref() {
        panel = panel.child(
            text(message.to_owned())
                .key("search-filter-error")
                .role("alert")
                .label(message.to_owned())
                .font(shell_chrome::small_style(state))
                .color(theme.text)
                .w_full()
                .px(8.0)
                .py(5.0)
                .radius(tok::radius::SM)
                .fill(theme.control_off),
        );
    }

    panel.child(
        row()
            .key("search-filter-actions")
            .w_full()
            .h(32.0)
            .gap(8.0)
            .center_y()
            .child(el().grow(1.0).min_w(0.0))
            .child(action_button(
                state,
                theme,
                "search-filter-clear",
                "Clear Filters",
                false,
            ))
            .child(action_button(
                state,
                theme,
                "search-filter-apply",
                "Apply",
                true,
            )),
    )
}

fn active_count_label(count: usize) -> String {
    match count {
        0 => "No active filters".to_owned(),
        1 => "1 active filter".to_owned(),
        _ => format!("{count} active filters"),
    }
}

fn type_choice(
    state: &BrowserState,
    theme: &Theme,
    file_type: SearchFileType,
    key: &'static str,
) -> El {
    let selected = state.search.filters.draft.file_type == file_type;
    let label = file_type.label();
    el().key(key)
        .role("radio")
        .label(label)
        .focusable(true)
        .checked(selected)
        .h(28.0)
        .px(8.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if selected {
            theme.indicator
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.search.filters.draft.file_type = file_type;
            state.search_filter_draft_changed();
            tx.focus(key, true);
        })
        .on_key(
            move |state: &mut BrowserState, event: &rune::KeyEvent, tx: &mut Tx| {
                let current = state.search.filters.draft.file_type;
                let next = match event.key {
                    Key::Left => current.previous(),
                    Key::Right => current.next(),
                    Key::Home => SearchFileType::Any,
                    Key::End => SearchFileType::Archives,
                    _ => return false,
                };
                state.search.filters.draft.file_type = next;
                state.search_filter_draft_changed();
                tx.focus(type_key(next), true);
                true
            },
        )
        .child(
            text(label)
                .font(shell_chrome::small_style(state))
                .color(if selected { theme.knob } else { theme.text }),
        )
}

fn type_key(file_type: SearchFileType) -> &'static str {
    TYPE_CHOICES
        .iter()
        .find_map(|(candidate, key)| (*candidate == file_type).then_some(*key))
        .unwrap_or("search-filter-type-any")
}

fn size_endpoint(state: &BrowserState, theme: &Theme, endpoint: SizeEndpoint) -> El {
    let (value, unit, label, field_key, group_key) = match endpoint {
        SizeEndpoint::Minimum => (
            &state.search.filters.draft.min_size_value,
            state.search.filters.draft.min_size_unit,
            "Min size",
            "search-filter-size-min",
            "search-filter-size-min-unit",
        ),
        SizeEndpoint::Maximum => (
            &state.search.filters.draft.max_size_value,
            state.search.filters.draft.max_size_unit,
            "Max size",
            "search-filter-size-max",
            "search-filter-size-max-unit",
        ),
    };
    let group = unit_group(state, theme, endpoint, unit, group_key);
    let input = match endpoint {
        SizeEndpoint::Minimum => text_input(value, shell_chrome::body_style(state))
            .key(field_key)
            .label("Minimum file size")
            .single_line()
            .w(76.0)
            .h(30.0)
            .color(theme.text)
            .placeholder("0", theme.text_secondary)
            .on_edit(|state: &mut BrowserState| &mut state.search.filters.draft.min_size_value)
            .on_input_change(|state: &mut BrowserState, _| state.search_filter_draft_changed())
            .on_submit(|state: &mut BrowserState, tx: &mut Tx| apply_and_focus(state, tx)),
        SizeEndpoint::Maximum => text_input(value, shell_chrome::body_style(state))
            .key(field_key)
            .label("Maximum file size")
            .single_line()
            .w(76.0)
            .h(30.0)
            .color(theme.text)
            .placeholder("0", theme.text_secondary)
            .on_edit(|state: &mut BrowserState| &mut state.search.filters.draft.max_size_value)
            .on_input_change(|state: &mut BrowserState, _| state.search_filter_draft_changed())
            .on_submit(|state: &mut BrowserState, tx: &mut Tx| apply_and_focus(state, tx)),
    };
    row()
        .key(match endpoint {
            SizeEndpoint::Minimum => "search-filter-size-min-row",
            SizeEndpoint::Maximum => "search-filter-size-max-row",
        })
        .role("group")
        .label(label)
        .grow(1.0)
        .min_w(0.0)
        .h(34.0)
        .gap(5.0)
        .center_y()
        .child(
            text(label)
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(input)
        .child(group)
}

fn unit_group(
    state: &BrowserState,
    theme: &Theme,
    endpoint: SizeEndpoint,
    selected_unit: SearchSizeUnit,
    group_key: &'static str,
) -> El {
    let label = match endpoint {
        SizeEndpoint::Minimum => "Minimum size unit",
        SizeEndpoint::Maximum => "Maximum size unit",
    };
    let mut group = row()
        .key(group_key)
        .role("radiogroup")
        .label(label)
        .focus_group()
        .gap(2.0)
        .center_y();
    for unit in SearchSizeUnit::ALL {
        group = group.child(unit_choice(state, theme, endpoint, selected_unit, unit));
    }
    group
}

fn unit_choice(
    state: &BrowserState,
    theme: &Theme,
    endpoint: SizeEndpoint,
    selected_unit: SearchSizeUnit,
    unit: SearchSizeUnit,
) -> El {
    let key = unit_key(endpoint, unit);
    let selected = selected_unit == unit;
    el().key(key)
        .role("radio")
        .label(unit.label())
        .focusable(true)
        .checked(selected)
        .w(32.0)
        .h(28.0)
        .radius(tok::radius::SM)
        .center()
        .fill(if selected {
            theme.indicator
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            set_unit(state, endpoint, unit);
            state.search_filter_draft_changed();
            tx.focus(key, true);
        })
        .on_key(
            move |state: &mut BrowserState, event: &rune::KeyEvent, tx: &mut Tx| {
                let current = match endpoint {
                    SizeEndpoint::Minimum => state.search.filters.draft.min_size_unit,
                    SizeEndpoint::Maximum => state.search.filters.draft.max_size_unit,
                };
                let next = match event.key {
                    Key::Left => current.previous(),
                    Key::Right => current.next(),
                    Key::Home => SearchSizeUnit::Bytes,
                    Key::End => SearchSizeUnit::Gigabytes,
                    _ => return false,
                };
                set_unit(state, endpoint, next);
                state.search_filter_draft_changed();
                tx.focus(unit_key(endpoint, next), true);
                true
            },
        )
        .child(
            text(unit.label())
                .font(shell_chrome::small_style(state))
                .color(if selected { theme.knob } else { theme.text }),
        )
}

fn set_unit(state: &mut BrowserState, endpoint: SizeEndpoint, unit: SearchSizeUnit) {
    match endpoint {
        SizeEndpoint::Minimum => state.search.filters.draft.min_size_unit = unit,
        SizeEndpoint::Maximum => state.search.filters.draft.max_size_unit = unit,
    }
}

fn unit_key(endpoint: SizeEndpoint, unit: SearchSizeUnit) -> &'static str {
    match endpoint {
        SizeEndpoint::Minimum => match unit {
            SearchSizeUnit::Bytes => "search-filter-size-min-unit-b",
            SearchSizeUnit::Kilobytes => "search-filter-size-min-unit-kb",
            SearchSizeUnit::Megabytes => "search-filter-size-min-unit-mb",
            SearchSizeUnit::Gigabytes => "search-filter-size-min-unit-gb",
        },
        SizeEndpoint::Maximum => match unit {
            SearchSizeUnit::Bytes => "search-filter-size-max-unit-b",
            SearchSizeUnit::Kilobytes => "search-filter-size-max-unit-kb",
            SearchSizeUnit::Megabytes => "search-filter-size-max-unit-mb",
            SearchSizeUnit::Gigabytes => "search-filter-size-max-unit-gb",
        },
    }
}

fn date_input(state: &BrowserState, theme: &Theme, from: bool) -> El {
    if from {
        text_input(
            &state.search.filters.draft.date_from,
            shell_chrome::body_style(state),
        )
        .key("search-filter-date-from")
        .label("Modified date from")
        .single_line()
        .h(30.0)
        .color(theme.text)
        .placeholder("YYYY-MM-DD", theme.text_secondary)
        .on_edit(|state: &mut BrowserState| &mut state.search.filters.draft.date_from)
        .on_input_change(|state: &mut BrowserState, _| state.search_filter_draft_changed())
        .on_submit(|state: &mut BrowserState, tx: &mut Tx| apply_and_focus(state, tx))
    } else {
        text_input(
            &state.search.filters.draft.date_to,
            shell_chrome::body_style(state),
        )
        .key("search-filter-date-to")
        .label("Modified date to")
        .single_line()
        .h(30.0)
        .color(theme.text)
        .placeholder("YYYY-MM-DD", theme.text_secondary)
        .on_edit(|state: &mut BrowserState| &mut state.search.filters.draft.date_to)
        .on_input_change(|state: &mut BrowserState, _| state.search_filter_draft_changed())
        .on_submit(|state: &mut BrowserState, tx: &mut Tx| apply_and_focus(state, tx))
    }
}

fn action_button(
    state: &BrowserState,
    theme: &Theme,
    key: &'static str,
    label: &'static str,
    primary: bool,
) -> El {
    let background = if primary {
        theme.indicator
    } else {
        theme.control_off
    };
    let foreground = if primary { theme.knob } else { theme.text };
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(30.0)
        .px(12.0)
        .radius(tok::radius::MD)
        .center()
        .fill(background)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            if primary {
                apply_and_focus(state, tx);
            } else {
                state.clear_search_filters();
                tx.focus("search-filter-open", true);
            }
        })
        .child(
            text(label)
                .font(shell_chrome::small_style(state))
                .color(foreground),
        )
}

fn apply_and_focus(state: &mut BrowserState, tx: &mut Tx) {
    if state.apply_search_filters() {
        tx.focus("search-filter-open", true);
    } else {
        tx.focus(
            state
                .search
                .filters
                .validation_focus
                .unwrap_or("search-filter-size-min"),
            true,
        );
    }
}
