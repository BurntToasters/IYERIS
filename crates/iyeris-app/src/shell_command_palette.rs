//! Accessible command palette backed by the shell's connected shortcut actions.

use rune::tok::{self, Theme, type_};
use rune::{El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};

use crate::shell::{BrowserState, CommandPaletteState};
use crate::shell_chrome::{Glass, GlassExt};
use crate::shell_shortcuts::{self, PaletteCommand};

pub(crate) fn open(state: &mut BrowserState, tx: &mut Tx) {
    state.command_palette.open();
    state.dismiss_context_menu();
    state.settings_panel_open = false;
    state.theme_picker_open = false;
    tx.focus_when_shown("command-palette-search", true);
}

pub(crate) fn close(state: &mut BrowserState, tx: &mut Tx) {
    state.command_palette.close();
    tx.focus("command-palette-open", true);
}

pub(crate) fn activate_selected(state: &mut BrowserState, tx: &mut Tx) -> bool {
    let commands = filtered_commands(state, state.command_palette.query.text.as_str());
    let Some(command) = commands
        .get(
            state
                .command_palette
                .selected_index
                .min(commands.len().saturating_sub(1)),
        )
        .copied()
    else {
        return false;
    };
    activate(command, state, tx)
}

pub(crate) fn activate_focused(state: &mut BrowserState, tx: &mut Tx) -> bool {
    match tx.focused() {
        Some("command-palette-close") => {
            close(state, tx);
            true
        }
        Some(focused) => {
            let Some(id) = focused.strip_prefix("command-result-") else {
                return activate_selected(state, tx);
            };
            let command = filtered_commands(state, state.command_palette.query.text.as_str())
                .into_iter()
                .find(|command| command.id == id);
            command.is_some_and(|command| activate(command, state, tx))
        }
        None => activate_selected(state, tx),
    }
}

pub(crate) fn move_selection(state: &mut BrowserState, offset: isize, tx: &mut Tx) -> bool {
    let commands = filtered_commands(state, state.command_palette.query.text.as_str());
    if commands.is_empty() {
        state.command_palette.selected_index = 0;
        return true;
    }
    let last = commands.len().saturating_sub(1) as isize;
    let next = state.command_palette.selected_index as isize + offset;
    state.command_palette.selected_index = next.clamp(0, last) as usize;
    let command = commands[state.command_palette.selected_index];
    let key = format!("command-result-{}", command.id);
    if tx.focused() != Some("command-palette-search") {
        tx.focus(key.clone(), true);
    }
    tx.scroll_into_view(key);
    true
}

pub(crate) fn move_focus(state: &mut BrowserState, backwards: bool, tx: &mut Tx) -> bool {
    let commands = filtered_commands(state, state.command_palette.query.text.as_str());
    let selected_index = state
        .command_palette
        .selected_index
        .min(commands.len().saturating_sub(1));
    let selected = commands.get(selected_index);
    let mut order = vec!["command-palette-search".to_owned()];
    if let Some(command) = selected {
        order.push(format!("command-result-{}", command.id));
    }
    order.push("command-palette-close".to_owned());

    let focused_index = tx
        .focused()
        .and_then(|focused| order.iter().position(|key| key == focused));
    let next = match focused_index {
        Some(index) if backwards => (index + order.len() - 1) % order.len(),
        Some(index) => (index + 1) % order.len(),
        None if backwards => order.len() - 1,
        None => 0,
    };
    let key = order[next].clone();
    if let Some(id) = key.strip_prefix("command-result-")
        && let Some(index) = commands.iter().position(|command| command.id == id)
    {
        state.command_palette.selected_index = index;
        tx.scroll_into_view(key.clone());
    }
    tx.focus(key, true);
    true
}

fn activate(command: PaletteCommand, state: &mut BrowserState, tx: &mut Tx) -> bool {
    state.command_palette.close();
    tx.focus("command-palette-open", true);
    command.run(state, tx)
}

fn filtered_commands(state: &BrowserState, query: &str) -> Vec<PaletteCommand> {
    let query = query.trim().to_lowercase();
    let commands = if crate::shell_home::is_home_path(state.active_pane_path()) {
        shell_shortcuts::palette_commands(state)
            .into_iter()
            .filter(|command| {
                matches!(
                    command.id,
                    "settings"
                        | "global-search"
                        | "go-back"
                        | "go-forward"
                        | "go-home"
                        | "new-tab"
                        | "new-window"
                        | "close-tab"
                        | "next-tab"
                        | "prev-tab"
                        | "restore-closed-tab"
                        | "focus-address-bar"
                        | "toggle-hidden-files"
                        | "toggle-sidebar"
                        | "zoom-in"
                        | "zoom-out"
                        | "zoom-reset"
                        | "shortcuts"
                        | "delete"
                        | "delete-permanently"
                )
            })
            .collect()
    } else {
        shell_shortcuts::palette_commands(state)
    };
    let commands = if state.settings.enable_tabs {
        commands
    } else {
        commands
            .into_iter()
            .filter(|command| {
                !matches!(
                    command.id,
                    "new-tab" | "close-tab" | "next-tab" | "prev-tab" | "restore-closed-tab"
                )
            })
            .collect()
    };
    if query.is_empty() {
        return commands;
    }

    let mut matches = commands
        .into_iter()
        .enumerate()
        .filter_map(|(index, command)| {
            command_match_score(command, &query).map(|score| (index, score, command))
        })
        .collect::<Vec<_>>();
    matches.sort_by(
        |(left_index, left_score, _), (right_index, right_score, _)| {
            right_score
                .cmp(left_score)
                .then_with(|| left_index.cmp(right_index))
        },
    );
    matches.into_iter().map(|(_, _, command)| command).collect()
}

fn command_match_score(command: PaletteCommand, query: &str) -> Option<usize> {
    let title = command.label.to_lowercase();
    let description = command.description.to_lowercase();
    let id = command.id.to_lowercase();
    let keywords = command
        .keywords
        .iter()
        .map(|keyword| keyword.to_lowercase())
        .collect::<Vec<_>>();
    let tokens = query.split_whitespace().collect::<Vec<_>>();
    if tokens.is_empty() {
        return Some(0);
    }

    let mut score = 0;
    for token in tokens.iter().copied() {
        let token_score = if title.as_str() == token
            || id.as_str() == token
            || keywords.iter().any(|word| word.as_str() == token)
        {
            120
        } else if title.starts_with(token)
            || id.starts_with(token)
            || keywords.iter().any(|word| word.starts_with(token))
        {
            90
        } else if title.contains(token) {
            70
        } else if id.contains(token) || keywords.iter().any(|word| word.contains(token)) {
            56
        } else if description.contains(token) {
            44
        } else if has_subsequence_match(&title, token) || has_subsequence_match(&id, token) {
            28
        } else {
            return None;
        };
        score += token_score;
    }

    if tokens.len() > 1 && (title.contains(query) || description.contains(query)) {
        score += 24;
    }
    Some(score)
}

fn has_subsequence_match(haystack: &str, needle: &str) -> bool {
    let mut needle = needle.chars();
    let Some(mut next) = needle.next() else {
        return true;
    };
    for character in haystack.chars() {
        if character == next {
            let Some(after) = needle.next() else {
                return true;
            };
            next = after;
        }
    }
    false
}

pub(crate) fn panel(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.command_palette.open {
        return None;
    }

    let commands = filtered_commands(state, state.command_palette.query.text.as_str());
    let selected_index = state
        .command_palette
        .selected_index
        .min(commands.len().saturating_sub(1));
    let mut input = text_input(&state.command_palette.query, type_::BODY)
        .key("command-palette-search")
        .label("Filter commands by name")
        .single_line()
        .w_full()
        .h(32.0)
        .min_w(0.0)
        .color(theme.text)
        .placeholder("Type a command name", theme.text_secondary)
        .on_edit(|state: &mut BrowserState| &mut state.command_palette.query)
        .on_input_change(|state: &mut BrowserState, _| {
            state.command_palette.selected_index = 0;
        })
        .on_submit(|state: &mut BrowserState, tx| {
            activate_selected(state, tx);
        })
        .on_input_key(|state: &mut BrowserState, event: &KeyEvent, tx| {
            let offset = match &event.key {
                Key::Up => -1,
                Key::Down => 1,
                _ => return false,
            };
            move_selection(state, offset, tx)
        });
    if let Some(command) = commands.get(selected_index) {
        input = input.active_descendant(format!("command-result-{}", command.id));
    }

    let mut results = col()
        .key("command-results")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(2.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if commands.is_empty() {
        results = results.child(
            text("No commands match.")
                .key("command-empty")
                .role("status")
                .label("No commands match")
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .w_full(),
        );
    } else {
        results = results.role("listbox").label("Available commands");
        for (index, command) in commands.into_iter().enumerate() {
            let id = command.id;
            let label = command.label;
            results = results.child(
                el().key(format!("command-result-{id}"))
                    .role("option")
                    .label(label)
                    .focusable(index == selected_index)
                    .focus_selected(index == selected_index)
                    .h(32.0)
                    .px(10.0)
                    .radius(tok::radius::SM)
                    .center_y()
                    .fill(if index == selected_index {
                        theme.control_track
                    } else {
                        theme.bg
                    })
                    .on_press_tx(move |state: &mut BrowserState, tx| {
                        activate(command, state, tx);
                    })
                    .child(text(label).font(type_::LABEL).color(theme.text)),
            );
        }
    }

    Some(
        col()
            .key("command-palette")
            .role("dialog")
            .label("Command palette")
            .w_full()
            .h(250.0)
            .px(12.0)
            .py(8.0)
            .gap(6.0)
            .glass(state, theme.card, Glass::Modal)
            .modal_tx(false, |state: &mut BrowserState, tx| close(state, tx))
            .on_key(|state: &mut BrowserState, event: &KeyEvent, tx| {
                if event.key == Key::Tab
                    && !event.mods.cmd
                    && !event.mods.ctrl
                    && !event.mods.alt
                    && !event.mods.logo
                {
                    move_focus(state, event.mods.shift, tx)
                } else {
                    false
                }
            })
            .child(
                row()
                    .key("command-palette-header")
                    .w_full()
                    .h(32.0)
                    .center_y()
                    .child(
                        text("Commands")
                            .font(type_::LABEL)
                            .color(theme.text_secondary)
                            .grow(1.0),
                    )
                    .child(
                        el().key("command-palette-close")
                            .role("button")
                            .label("Close command palette")
                            .focusable(true)
                            .w(28.0)
                            .h(28.0)
                            .center()
                            .fill(theme.control_off)
                            .on_press_tx(|state: &mut BrowserState, tx| close(state, tx))
                            .child(text("×").font(type_::LABEL).color(theme.text)),
                    ),
            )
            .child(input)
            .child(results),
    )
}

impl CommandPaletteState {
    pub(crate) fn new() -> Self {
        Self {
            open: false,
            query: TextEdit::new(""),
            selected_index: 0,
        }
    }

    pub(crate) fn open(&mut self) {
        self.query = TextEdit::new("");
        self.selected_index = 0;
        self.open = true;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.query = TextEdit::new("");
        self.selected_index = 0;
    }
}
