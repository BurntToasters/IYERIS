//! Guided Tour state and native overlays.
//!
//! # Failure modes
//!
//! See `scripts/tour-settings-failure-modes.md`. The first-launch claim is shared by windows;
//! prompts and completion are persisted only after the settings profile loads successfully.

use std::time::Duration;

use rune::tok::{self, Theme, type_};
use rune::{Align, El, Key, KeyEvent, Side, Tx, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_chrome::{Glass, GlassExt};
use crate::{shell_command_palette, shell_home};

const PROMPT_DELAY_SECONDS: f64 = 1.5;
const STEP_COUNT: usize = 12;

#[derive(Default)]
pub(crate) struct TourState {
    eligible_for_prompt: bool,
    prompt_due_at: Option<f64>,
    pub(crate) prompt_open: bool,
    pub(crate) active_step: Option<usize>,
    origin_settings_open: bool,
    owns_search: bool,
    owns_command_palette: bool,
    owns_action_overflow: bool,
}

impl TourState {
    pub(crate) fn new(eligible_for_prompt: bool) -> Self {
        Self {
            eligible_for_prompt,
            ..Self::default()
        }
    }
}

struct TourStep {
    target: &'static str,
    target_name: &'static str,
    title: &'static str,
    description: &'static str,
    side: Side,
    align: Align,
}

const STEPS: [TourStep; STEP_COUNT] = [
    TourStep {
        target: "home-dashboard",
        target_name: "Home dashboard",
        title: "Welcome to Home",
        description: "Home brings Quick Access, Recent Files, Bookmarks, and Drives together.",
        side: Side::Top,
        align: Align::Start,
    },
    TourStep {
        target: "sidebar-content",
        target_name: "Sidebar",
        title: "Sidebar Navigation",
        description: "Jump between Home, Bookmarks, Recent Files, locations, and drives.",
        side: Side::Right,
        align: Align::Start,
    },
    TourStep {
        target: "path-control",
        target_name: "Address bar",
        title: "Smart Address Bar",
        description: "Use breadcrumbs or enter a full path to move between folders.",
        side: Side::Bottom,
        align: Align::Start,
    },
    TourStep {
        target: "search-open",
        target_name: "Search",
        title: "Find Files",
        description: "Search this folder, or search all locations for matching files and folders.",
        side: Side::Bottom,
        align: Align::Start,
    },
    TourStep {
        target: "search-scope-toggle",
        target_name: "Search scope",
        title: "Search Scope",
        description: "Switch between this folder and all locations, then refine matches with filters.",
        side: Side::Bottom,
        align: Align::Start,
    },
    TourStep {
        target: "command-palette",
        target_name: "Command Palette",
        title: "Command Palette",
        description: "Search commands, navigate, or change settings from one place.",
        side: Side::Bottom,
        align: Align::End,
    },
    TourStep {
        target: "file-more-actions",
        target_name: "More actions",
        title: "Views and compact actions",
        description: "Choose a view and find frequently used actions when toolbar space is tight.",
        side: Side::Bottom,
        align: Align::End,
    },
    TourStep {
        target: "file-more-actions",
        target_name: "More actions",
        title: "File Workflows",
        description: "More keeps file actions reachable without crowding the navigation bar.",
        side: Side::Bottom,
        align: Align::End,
    },
    TourStep {
        target: "preview-toggle-btn",
        target_name: "Preview",
        title: "Preview and Quick Look",
        description: "Preview files alongside the browser, or press Space on a selected file for Quick Look.",
        side: Side::Bottom,
        align: Align::End,
    },
    TourStep {
        target: "status-bar",
        target_name: "Status bar",
        title: "Operation Queue",
        description: "Long-running file operations report progress and offer cancel or retry actions.",
        side: Side::Top,
        align: Align::End,
    },
    TourStep {
        target: "settings-open",
        target_name: "Settings",
        title: "Dual Pane and Updates",
        description: "Settings includes two-panel transfers, indexing, and update options.",
        side: Side::Left,
        align: Align::End,
    },
    TourStep {
        target: "settings-open",
        target_name: "Settings",
        title: "Customize Everything",
        description: "Change the appearance, accessibility options, keyboard shortcuts, and more.",
        side: Side::Left,
        align: Align::End,
    },
];

pub(crate) fn poll(state: &mut BrowserState, now: f64, tx: &mut Tx) -> bool {
    if !state.tour.eligible_for_prompt
        || state.tour.prompt_open
        || state.tour.active_step.is_some()
        || state.settings.tour_prompt_dismissed
        || state.settings.tour_completed
    {
        return false;
    }
    if !state.window_is_focused() {
        state.tour.prompt_due_at = None;
        return false;
    }
    let due_at = *state
        .tour
        .prompt_due_at
        .get_or_insert(now + PROMPT_DELAY_SECONDS);
    if now >= due_at {
        state.tour.prompt_open = true;
        state.tour.eligible_for_prompt = false;
        tx.focus_when_shown("tour-prompt-start", true);
        state.trace_fixture_state("tour-prompt");
        return true;
    }
    tx.wake_after(Duration::from_millis(50));
    false
}

pub(crate) fn prompt(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.tour.prompt_open {
        return None;
    }
    let dialog = col()
        .key("tour-prompt")
        .role("dialog")
        .label("Take a quick tour of IYERIS")
        .focus_group()
        .w_full()
        .max_w(440.0)
        .px(20.0)
        .py(18.0)
        .gap(12.0)
        .glass(state, theme.card, Glass::Modal)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
            skip_prompt(state, tx);
        })
        .child(
            text("Take a quick tour?")
                .key("tour-prompt-title")
                .role("heading")
                .label("Take a quick tour?")
                .font(type_::TITLE)
                .color(theme.text),
        )
        .child(
            text("See the main navigation, search, file actions, Preview, and Settings.")
                .key("tour-prompt-description")
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(button(
                    "tour-prompt-start",
                    "Start Tour",
                    theme,
                    |state, tx| {
                        start_from_prompt(state, tx);
                    },
                ))
                .child(button("tour-prompt-skip", "Skip", theme, |state, tx| {
                    skip_prompt(state, tx);
                })),
        );
    Some(
        row()
            .key("tour-prompt-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .px(16.0)
            .center()
            .fill(theme.bg.alpha(0.58))
            .child(dialog),
    )
}

pub(crate) fn overlay(
    state: &BrowserState,
    theme: &Theme,
    cx: &rune::Cx<BrowserState>,
) -> Option<El> {
    let step_index = state.tour.active_step?;
    let step = STEPS.get(step_index)?;
    let title = text(step.title)
        .key("tour-title")
        .role("heading")
        .label(step.title)
        .font(type_::LABEL)
        .color(theme.text);
    let description = text(step.description)
        .key("tour-description")
        .font(type_::LABEL)
        .color(theme.text_secondary)
        .wrap();
    let count = text(format!("Step {} of {STEP_COUNT}", step_index + 1))
        .key("tour-step-count")
        .role("status")
        .label(format!("Step {} of {STEP_COUNT}", step_index + 1))
        .font(type_::LABEL)
        .color(theme.text_secondary);
    let close = button("tour-close", "End tour", theme, |state, tx| {
        end_tour(state, false, tx);
    });
    let header = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(count.grow(1.0))
        .child(close);
    let mut actions = row().w_full().gap(6.0).center_y();
    actions = actions.child(
        button("tour-back", "Back", theme, |state, tx| {
            move_step(state, -1, tx);
        })
        .disabled(step_index == 0),
    );
    actions = actions
        .child(button(
            "tour-next",
            if step_index + 1 == STEP_COUNT {
                "Finish"
            } else {
                "Next"
            },
            theme,
            |state, tx| move_step(state, 1, tx),
        ))
        .child(button("tour-skip", "Skip", theme, |state, tx| {
            end_tour(state, false, tx);
        }));

    let shell_bounds = cx.window_layout("browser-shell");
    let target_bounds = cx.window_layout(step.target).filter(|rect| {
        let [x, y, width, height] = *rect;
        let Some([shell_x, shell_y, shell_width, shell_height]) = shell_bounds else {
            return false;
        };
        width > 0.0
            && height > 0.0
            && x + width > shell_x
            && y + height > shell_y
            && x < shell_x + shell_width
            && y < shell_y + shell_height
    });
    let card = col()
        .key("tour-tooltip")
        .w(320.0)
        .max_w(380.0)
        .min_w(180.0)
        .max_h(260.0)
        .px(14.0)
        .py(12.0)
        .gap(8.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .raise()
        .child(header)
        .child(title)
        .child(
            text(step.target_name)
                .key("tour-current-target")
                .role("label")
                .label(step.target_name)
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(description)
        .child(actions);
    let mut overlay = row()
        .key("tour-overlay")
        .role("dialog")
        .label(format!(
            "{}: step {} of {STEP_COUNT}",
            step.title,
            step_index + 1
        ))
        .on_key(|state: &mut BrowserState, event, tx| handle_key(state, event, tx))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .raise()
        .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
            end_tour(state, false, tx);
        });

    if let Some(rect) = target_bounds {
        let zoom = state.zoom.factor().max(0.01);
        overlay = overlay.child(
            el().key("tour-target-highlight")
                .role("img")
                .label(format!("Highlighted {} target", step.target_name))
                .pin(Some(rect[0] / zoom), Some(rect[1] / zoom), None, None)
                .size(rect[2] / zoom, rect[3] / zoom)
                .fill(theme.indicator.alpha(0.08))
                .border(2.0, theme.indicator)
                .radius(tok::radius::SM)
                .inert(),
        );
        overlay = overlay.child(card.anchored_fit(step.target, step.side, step.align, 12.0));
    } else {
        overlay = overlay.child(card.key("tour-tooltip"));
    }
    Some(overlay)
}

pub(crate) fn start_from_settings(state: &mut BrowserState, tx: &mut Tx) {
    start_tour(state, tx, true);
}

pub(crate) fn handle_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if state.tour.prompt_open {
        match &event.key {
            Key::Escape => skip_prompt(state, tx),
            Key::Tab => focus_cycle(
                tx,
                &["tour-prompt-start", "tour-prompt-skip"],
                event.mods.shift,
            ),
            Key::Enter => match tx.focused() {
                Some("tour-prompt-skip") => skip_prompt(state, tx),
                _ => start_from_prompt(state, tx),
            },
            Key::Text(text) if text == " " => return false,
            _ => return true,
        }
        return true;
    }
    if state.tour.active_step.is_none() {
        return false;
    }
    match &event.key {
        Key::Escape => end_tour(state, false, tx),
        Key::Tab => {
            let keys = if state.tour.active_step == Some(0) {
                &["tour-next", "tour-close", "tour-skip"][..]
            } else {
                &["tour-back", "tour-next", "tour-close", "tour-skip"][..]
            };
            focus_cycle(tx, keys, event.mods.shift);
        }
        Key::Left => move_step(state, -1, tx),
        Key::Right => move_step(state, 1, tx),
        Key::Enter => match tx.focused() {
            Some("tour-back") => move_step(state, -1, tx),
            Some("tour-close") | Some("tour-skip") => end_tour(state, false, tx),
            _ => move_step(state, 1, tx),
        },
        Key::Text(text) if text == " " => return false,
        _ => return true,
    }
    true
}

fn start_from_prompt(state: &mut BrowserState, tx: &mut Tx) {
    state.tour.prompt_open = false;
    state.settings.tour_prompt_dismissed = true;
    state.persist_settings();
    start_tour(state, tx, false);
}

fn skip_prompt(state: &mut BrowserState, tx: &mut Tx) {
    state.tour.prompt_open = false;
    state.tour.eligible_for_prompt = false;
    state.settings.tour_prompt_dismissed = true;
    state.persist_settings();
    tx.focus_when_shown("nav-home", true);
}

fn start_tour(state: &mut BrowserState, tx: &mut Tx, acknowledge: bool) {
    state.tour.prompt_open = false;
    state.tour.origin_settings_open = state.settings_panel_open;
    if acknowledge && !state.settings.tour_prompt_dismissed {
        state.settings.tour_prompt_dismissed = true;
        state.persist_settings();
    }
    state.tour.active_step = Some(0);
    enter_step(state, 0, tx);
    tx.focus_when_shown("tour-next", true);
}

fn move_step(state: &mut BrowserState, delta: isize, tx: &mut Tx) {
    let Some(current) = state.tour.active_step else {
        return;
    };
    if delta > 0 && current + 1 == STEP_COUNT {
        end_tour(state, true, tx);
        return;
    }
    let next = current.saturating_add_signed(delta).min(STEP_COUNT - 1);
    state.tour.active_step = Some(next);
    enter_step(state, next, tx);
    tx.focus_when_shown("tour-next", true);
}

fn enter_step(state: &mut BrowserState, index: usize, tx: &mut Tx) {
    if index == 4 && !state.search.open {
        if shell_home::is_home_path(state.active_pane_path()) {
            state.open_global_search();
        } else {
            state.open_search();
        }
        state.tour.owns_search = state.search.open;
    } else if index != 4 && state.tour.owns_search {
        state.close_search();
        state.tour.owns_search = false;
    }

    if index == 5 && !state.command_palette.open {
        state.open_command_palette(tx);
        state.tour.owns_command_palette = state.command_palette.open;
    } else if index != 5 && state.tour.owns_command_palette {
        shell_command_palette::close(state, tx);
        state.tour.owns_command_palette = false;
    }

    if (6..=8).contains(&index) && !state.action_overflow_open {
        state.action_overflow_open = true;
        state.tour.owns_action_overflow = true;
    } else if !(6..=8).contains(&index) && state.tour.owns_action_overflow {
        state.action_overflow_open = false;
        state.tour.owns_action_overflow = false;
    }
}

fn end_tour(state: &mut BrowserState, completed: bool, tx: &mut Tx) {
    state.tour.active_step = None;
    state.tour.prompt_open = false;
    state.settings.tour_prompt_dismissed = true;
    state.settings.tour_completed = completed;
    state.persist_settings();
    if state.tour.owns_search {
        state.close_search();
        state.tour.owns_search = false;
    }
    if state.tour.owns_command_palette {
        shell_command_palette::close(state, tx);
        state.tour.owns_command_palette = false;
    }
    if state.tour.owns_action_overflow {
        state.action_overflow_open = false;
        state.tour.owns_action_overflow = false;
    }
    if state.tour.origin_settings_open {
        state.settings_panel_open = true;
    }
    tx.focus_when_shown(
        if state.tour.origin_settings_open {
            "settings-about-replay"
        } else {
            "nav-home"
        },
        true,
    );
}

fn focus_cycle(tx: &mut Tx, keys: &[&str], backwards: bool) {
    let current = tx
        .focused()
        .and_then(|focused| keys.iter().position(|key| *key == focused))
        .unwrap_or(if backwards { 0 } else { keys.len() - 1 });
    let next = if backwards {
        (current + keys.len() - 1) % keys.len()
    } else {
        (current + 1) % keys.len()
    };
    tx.focus(keys[next], true);
}

fn button(
    key: &'static str,
    label: &'static str,
    theme: &Theme,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(32.0)
        .px(10.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| action(state, tx))
        .child(text(label).font(type_::LABEL).color(theme.text))
}
