//! Native file-indexing controls and live status.
//!
//! # Failure modes
//!
//! - The toggle changes only its visual state or fails to persist/apply: the indexing fixture
//!   checks the saved setting and the live engine state after toggling and restarting.
//! - Status reports a cached, estimated, or stale count instead of real build progress: the
//!   indexing fixture pauses a real traversal and checks the scanned and published entry counts.
//! - Rebuild remains available while indexing, disabled, or waiting for a setting write: the
//!   indexing fixture checks availability in each of those states and retries after completion.
//! - A successful rebuild time or retained failure is missing: the fixture forces a successful
//!   scan and a real scan/write error, then checks the persistent status labels.
//! - Compact width clips controls, focus skips them, or labels disappear from accessibility:
//!   the compact-width keyboard and accessibility fixture checks the visible and semantic tree.
//! - Adding the section changes existing Settings scroll/focus behavior: the Settings fixture
//!   checks existing controls before and after navigating the indexing controls.

use rune::tok::{self, Theme};
use rune::{El, Tx, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_chrome;

pub(super) fn controls(state: &BrowserState, theme: &Theme, _dark: bool) -> El {
    let status = &state.indexer.status;
    let toggle_pending = state.indexer.toggle_pending;
    let rebuild_pending = state.indexer.rebuild_pending;
    let enabled = status.enabled;
    let rebuilding = status.is_building || rebuild_pending;
    let control_height = shell_chrome::row_height(state).max(30.0);
    let label_style = shell_chrome::small_style(state);

    let enable = el()
        .key("settings-indexer-enable")
        .role("button")
        .label("Enable file indexing")
        .focusable(true)
        .checked(enabled)
        .h(control_height)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if toggle_pending {
            theme.text_secondary.alpha(0.12)
        } else if enabled {
            theme.indicator
        } else {
            theme.control_off
        })
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            tx.focus("settings-indexer-enable", true);
            if !toggle_pending {
                state.toggle_indexer(!enabled);
            }
        })
        .child(
            text(if toggle_pending {
                "Saving index setting…"
            } else if enabled {
                "Indexing On"
            } else {
                "Indexing Off"
            })
            .font(label_style)
            .color(if toggle_pending {
                theme.text_secondary
            } else if enabled {
                theme.knob
            } else {
                theme.text
            }),
        );

    let rebuild_disabled = !enabled || status.is_building || toggle_pending || rebuild_pending;
    let rebuild = el()
        .key("settings-indexer-rebuild")
        .role("button")
        .label(if rebuilding {
            "Rebuilding file index"
        } else {
            "Rebuild file index"
        })
        .focusable(true)
        .disabled(rebuild_disabled)
        .h(control_height)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if rebuild_disabled {
            theme.text_secondary.alpha(0.12)
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            if state.indexer.toggle_pending
                || state.indexer.rebuild_pending
                || !state.indexer.status.enabled
                || state.indexer.status.is_building
            {
                return;
            }
            tx.focus("settings-indexer-status", true);
            state.rebuild_index();
        })
        .child(
            text(if rebuilding {
                "Rebuilding…"
            } else {
                "Rebuild Index"
            })
            .font(label_style)
            .color(if rebuild_disabled {
                theme.text_secondary
            } else {
                theme.text
            }),
        );

    let mut control_row = row()
        .key("settings-indexer-controls")
        .role("group")
        .label("File indexing controls")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(enable)
        .child(rebuild);

    if state.indexer.toggle_pending {
        control_row = control_row.child(
            text("Applying setting…")
                .key("settings-indexer-toggle-pending")
                .role("status")
                .label("Applying file indexing setting")
                .font(label_style)
                .color(theme.text_secondary),
        );
    }

    let summary = status_summary(status, toggle_pending, rebuilding);
    let last_success = match status.last_built.as_deref() {
        Some(timestamp) if !timestamp.is_empty() => {
            format!("Last successful rebuild (UTC): {timestamp}")
        }
        _ => "Last successful rebuild: Never".to_string(),
    };
    let last_failure = status
        .last_error
        .as_deref()
        .filter(|error| !error.trim().is_empty())
        .map(|error| format!("Last failure: {error}"))
        .unwrap_or_else(|| "Last failure: None recorded".to_string());
    let last_failure_role = if status
        .last_error
        .as_deref()
        .is_some_and(|error| !error.trim().is_empty())
    {
        "alert"
    } else {
        "label"
    };

    col()
        .key("settings-indexer-section")
        .role("group")
        .label("File indexing")
        .w_full()
        .gap(4.0)
        .child(
            text("File indexing")
                .font(label_style)
                .color(theme.text_secondary),
        )
        .child(control_row)
        .child(
            text(summary.clone())
                .key("settings-indexer-status")
                .role("status")
                .label(summary)
                .focusable(true)
                .font(label_style)
                .color(theme.text)
                .w_full()
                .wrap(),
        )
        .child(
            text(last_success.clone())
                .key("settings-indexer-last-success")
                .role("label")
                .label(last_success)
                .font(label_style)
                .color(theme.text_secondary)
                .w_full()
                .wrap(),
        )
        .child(
            text(last_failure.clone())
                .key("settings-indexer-last-failure")
                .role(last_failure_role)
                .label(last_failure)
                .font(label_style)
                .color(theme.text_secondary)
                .w_full()
                .wrap(),
        )
}

fn status_summary(
    status: &iyeris_core::indexer::IndexStatusSnapshot,
    toggle_pending: bool,
    rebuilding: bool,
) -> String {
    if toggle_pending {
        return "Updating file-index setting".to_string();
    }

    if !status.enabled {
        return "File indexing is disabled".to_string();
    }

    if status.is_building {
        return format!(
            "Indexing: {} entries scanned, {} indexed; {} of {} roots processed",
            status.scanned_entries,
            status.indexed_entries,
            status.roots_processed,
            status.total_roots
        );
    }

    if rebuilding {
        return "Rebuild queued".to_string();
    }

    if status.last_built.is_none() {
        return if status.last_error.is_some() {
            "Error: indexing has not completed a successful build yet".to_string()
        } else if status.entry_count == 0 {
            "Not built yet".to_string()
        } else {
            format!("Index loaded: {} entries", status.entry_count)
        };
    }

    if status.last_error.is_some() {
        return format!(
            "Error: the latest indexing operation failed; the current index has {} entries",
            status.entry_count
        );
    }

    let truncation = if status.truncated {
        let reasons = status
            .truncation_reasons
            .iter()
            .map(|reason| match reason.as_str() {
                "entryLimit" => "entry limit reached",
                "depthLimit" => "maximum folder depth reached",
                "readErrors" => "some files or folders could not be read",
                other => other,
            })
            .collect::<Vec<_>>();
        if reasons.is_empty() {
            " (index may be incomplete)".to_string()
        } else {
            format!(" (incomplete: {})", reasons.join(", "))
        }
    } else {
        String::new()
    };
    format!(
        "Ready: current index has {} entries{truncation}",
        status.entry_count
    )
}
