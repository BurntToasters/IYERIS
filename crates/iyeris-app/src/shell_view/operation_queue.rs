//! Accessible native progress panel for retained file-operation rows.
//!
//! The queue data and timing live in `shell_operation_queue`; this module only
//! presents rows and sends eligible actions back to `BrowserState`.

use std::time::Instant;

use rune::tok::{Theme, type_};
use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_operation_queue::{OperationQueueRow, OperationStatus};

const OPERATION_QUEUE_LIST: &str = "operation-queue-list";

pub(super) fn panel(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.operation_queue_visible() {
        return None;
    }

    let rows = state.operation_queue_rows().collect::<Vec<_>>();
    if rows.is_empty() {
        return None;
    }

    let collapsed = state.settings.operation_panel_collapsed;
    let count_label = format!(
        "{} operation{}",
        rows.len(),
        if rows.len() == 1 { "" } else { "s" }
    );
    let mut panel = col()
        .key("operation-queue-panel")
        .role("region")
        .label("Operation queue")
        .w_full()
        .max_h(360.0)
        .px(12.0)
        .py(8.0)
        .gap(6.0)
        .fill(theme.card)
        .border_sides([0.0, 1.0, 0.0, 1.0], theme.card_border)
        .child(
            row()
                .key("operation-queue-header")
                .w_full()
                .h(34.0)
                .gap(8.0)
                .center_y()
                .child(
                    text("File operations")
                        .key("operation-queue-title")
                        .role("heading")
                        .label("File operations")
                        .font(type_::LABEL)
                        .color(theme.text)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(count_label.clone())
                        .key("operation-queue-count")
                        .role("status")
                        .label(count_label)
                        .font(type_::LABEL)
                        .color(theme.text_secondary),
                )
                .child(collapse_button(theme, collapsed)),
        );

    // Preserve the pre-queue transfer status and cancellation selectors for
    // existing automation while keeping quick operations out of view. This
    // compact status is nested in the queue panel once the runtime reveals it.
    if let Some(progress) = legacy_transfer_status(state, theme) {
        panel = panel.child(progress);
    }

    if !collapsed {
        let item_count = rows.len();
        let items = rows.iter().enumerate().fold(
            col()
                .key(OPERATION_QUEUE_LIST)
                .role("list")
                .label("File operation rows")
                .w_full()
                .max_h(270.0)
                .min_h(0.0)
                .gap(6.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .focusable(true)
                .on_key(|_: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                    handle_scroll_key(event, tx)
                }),
            |items, (index, operation)| {
                items.child(operation_row(
                    state,
                    operation,
                    index + 1,
                    item_count,
                    theme,
                ))
            },
        );
        panel = panel.child(items);
    }

    Some(panel)
}

fn collapse_button(theme: &Theme, collapsed: bool) -> El {
    let label = if collapsed {
        "Expand file operations"
    } else {
        "Collapse file operations"
    };
    el().key("operation-queue-collapse")
        .role("button")
        .label(label)
        .focusable(true)
        .checked(!collapsed)
        .expanded(!collapsed)
        .h(30.0)
        .px(10.0)
        .radius(rune::tok::radius::SM)
        .center()
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            state.set_operation_panel_collapsed(!collapsed);
            tx.focus("operation-queue-collapse", true);
        })
        .child(
            text(if collapsed { "Show" } else { "Hide" })
                .font(type_::LABEL)
                .color(theme.text),
        )
}

fn operation_row(
    state: &BrowserState,
    operation: &OperationQueueRow,
    position: usize,
    set_size: usize,
    theme: &Theme,
) -> El {
    let kind = kind_label(operation.kind);
    let status = status_label(operation.status);
    let name = safe_text(&operation.name, 1024);
    let current_file = operation
        .current_file
        .as_deref()
        .map(|value| safe_text(value, 1024))
        .filter(|value| !value.is_empty());
    let error = operation
        .error
        .as_deref()
        .map(|value| safe_text(value, 1024))
        .filter(|value| !value.is_empty());
    let progress = progress_summary(operation);
    let eta = estimate_eta(operation, Instant::now());
    let mut summary = format!("{kind}: {name}. {status}.");
    if !progress.is_empty() {
        summary.push(' ');
        summary.push_str(&progress);
        summary.push('.');
    }
    if let Some(file) = error.as_ref().or(current_file.as_ref()) {
        summary.push(' ');
        summary.push_str(file);
        summary.push('.');
    }
    if let Some(eta) = eta.as_deref() {
        summary.push(' ');
        summary.push_str(eta);
        summary.push('.');
    }

    let mut card = col()
        .key(format!("operation-queue-item-{}", operation.id))
        .transition(crate::shell_chrome::timed_transition(
            state,
            state.settings.operation_animation_duration,
        ))
        .role("listitem")
        .label(summary)
        .position_in_set(position, set_size)
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(5.0)
        .fill(theme.bg)
        .border(1.0, theme.card_border)
        .radius(rune::tok::radius::SM)
        .child(
            col()
                .w_full()
                .gap(3.0)
                .child(
                    text(name.clone())
                        .key(format!("operation-queue-name-{}", operation.id))
                        .label(format!("{kind}: {name}"))
                        .font(type_::LABEL)
                        .color(theme.text)
                        .single_line()
                        .truncate()
                        .w_full(),
                )
                .child(
                    text(status)
                        .key(format!("operation-queue-status-{}", operation.id))
                        .role("status")
                        .label(status)
                        .font(type_::LABEL)
                        .color(theme.text_secondary),
                ),
        );

    if operation.total > 0 {
        card = card.child(progress_bar(operation, theme));
    }

    if let Some(file) = error.as_ref().or(current_file.as_ref()) {
        card = card.child(
            text(file.clone())
                .key(format!("operation-queue-file-{}", operation.id))
                .role(if error.is_some() { "alert" } else { "text" })
                .label(file.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .single_line()
                .truncate()
                .w_full(),
        );
    }

    if !progress.is_empty() || eta.is_some() {
        let detail = match eta {
            Some(eta) if !progress.is_empty() => format!("{progress} · {eta}"),
            Some(eta) => eta,
            None => progress,
        };
        card = card.child(
            text(detail.clone())
                .key(format!("operation-queue-progress-{}", operation.id))
                .role("text")
                .label(detail)
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }

    let mut actions = row()
        .key(format!("operation-queue-actions-{}", operation.id))
        .gap(6.0);
    if operation.cancellable {
        let legacy_active_cancel =
            operation.status == OperationStatus::Active && state.transfer_cancelable();
        let key = if legacy_active_cancel {
            "file-cancel".to_owned()
        } else {
            format!("operation-queue-cancel-{}", operation.id)
        };
        let queue_id = operation.id.clone();
        let accessible_label = if legacy_active_cancel {
            "Cancel transfer".to_owned()
        } else {
            format!("Cancel {name}")
        };
        actions = actions.child(action_button(
            "Cancel",
            key,
            accessible_label,
            queue_id,
            QueueAction::Cancel,
            theme,
        ));
    }
    if operation.retryable {
        actions = actions.child(action_button(
            "Retry",
            format!("operation-queue-retry-{}", operation.id),
            format!("Retry {name}"),
            operation.id.clone(),
            QueueAction::Retry,
            theme,
        ));
    }
    if operation.dismissible {
        actions = actions.child(action_button(
            "Remove",
            format!("operation-queue-remove-{}", operation.id),
            format!("Remove {name}"),
            operation.id.clone(),
            QueueAction::Remove,
            theme,
        ));
    }
    if operation.cancellable || operation.retryable || operation.dismissible {
        card = card.child(actions);
    }

    card
}

fn progress_bar(operation: &OperationQueueRow, theme: &Theme) -> El {
    let completed = operation.current.min(operation.total);
    let fraction = if operation.total == 0 {
        0.0
    } else {
        completed as f32 / operation.total as f32
    };
    el().key(format!("operation-queue-progressbar-{}", operation.id))
        .role("progressbar")
        .label(format!("{} progress", operation.name))
        .a11y_value(format!("{completed} of {} items", operation.total))
        .range_value(completed as f64, 0.0, operation.total as f64)
        .h(7.0)
        .w_full()
        .radius(rune::tok::radius::SM)
        .fill(theme.control_off)
        .child(
            row()
                .w_full()
                .h_full()
                .child(el().h_full().grow(fraction).fill(theme.indicator))
                .child(
                    el().h_full()
                        .grow((1.0 - fraction).max(0.0))
                        .fill(theme.control_off),
                ),
        )
}

fn action_button(
    visible_label: &'static str,
    key: String,
    label: String,
    queue_id: String,
    action: QueueAction,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(30.0)
        .px(10.0)
        .radius(rune::tok::radius::SM)
        .center()
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
            match action {
                QueueAction::Cancel => state.cancel_queued_operation(&queue_id),
                QueueAction::Retry => state.retry_queued_operation(&queue_id),
                QueueAction::Remove => state.dismiss_queued_operation(&queue_id),
            }
            let return_focus = if state.operation_queue_visible() {
                "operation-queue-collapse"
            } else {
                "nav-home"
            };
            tx.focus(return_focus, true);
        })
        .child(text(visible_label).font(type_::LABEL).color(theme.text))
}

#[derive(Clone, Copy)]
enum QueueAction {
    Cancel,
    Retry,
    Remove,
}

fn legacy_transfer_status(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.transfer_busy() {
        return None;
    }
    let label = state.transfer_progress_label()?;
    let status = row()
        .key("transfer-progress-panel")
        .role("region")
        .label(label.clone())
        .w_full()
        .h(36.0)
        .gap(8.0)
        .center_y()
        .child(
            text(label.clone())
                .key("transfer-progress")
                .role("status")
                .label(label)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .single_line()
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    Some(status)
}

fn kind_label(kind: crate::shell_operation_queue::OperationKind) -> &'static str {
    use crate::shell_operation_queue::OperationKind;

    match kind {
        OperationKind::Copy => "Copy",
        OperationKind::Move => "Move",
        OperationKind::Duplicate => "Duplicate",
        OperationKind::Delete => "Delete",
        OperationKind::Compress => "Compress",
        OperationKind::Extract => "Extract",
        OperationKind::Checksum => "Checksum",
    }
}

fn status_label(status: OperationStatus) -> &'static str {
    match status {
        OperationStatus::Queued => "Queued",
        OperationStatus::Active => "In progress",
        OperationStatus::Cancelling => "Cancelling",
        OperationStatus::NeedsChoice => "Needs a choice",
        OperationStatus::Failed => "Failed",
        OperationStatus::Done => "Done",
        OperationStatus::Cancelled => "Cancelled",
    }
}

fn progress_summary(operation: &OperationQueueRow) -> String {
    if operation.total > 0 {
        format!("{} of {} items", operation.current, operation.total)
    } else if operation.status == OperationStatus::Active {
        "Working".to_owned()
    } else {
        String::new()
    }
}

fn estimate_eta(operation: &OperationQueueRow, now: Instant) -> Option<String> {
    if operation.status != OperationStatus::Active
        || operation.current == 0
        || operation.total <= operation.current
    {
        return None;
    }
    let started_at = operation.started_at?;
    let elapsed = now.saturating_duration_since(started_at);
    if elapsed.as_secs() < 1 {
        return None;
    }
    let remaining = operation.total - operation.current;
    let estimate = elapsed.as_secs_f64() * remaining as f64 / operation.current as f64;
    if !estimate.is_finite() {
        return None;
    }
    let seconds = estimate.round().clamp(1.0, u64::MAX as f64) as u64;
    Some(if seconds < 60 {
        format!("ETA {seconds}s")
    } else {
        format!("ETA {}m {}s", seconds / 60, seconds % 60)
    })
}

fn safe_text(value: &str, limit: usize) -> String {
    value
        .chars()
        .filter(|character| !character.is_control())
        .take(limit)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn handle_scroll_key(event: &KeyEvent, tx: &mut Tx) -> bool {
    match event.key {
        Key::PageDown => tx.scroll_page(OPERATION_QUEUE_LIST, 1),
        Key::PageUp => tx.scroll_page(OPERATION_QUEUE_LIST, -1),
        Key::Home => tx.scroll_to_y(OPERATION_QUEUE_LIST, 0.0),
        Key::End => tx.scroll_to_bottom_instant(OPERATION_QUEUE_LIST),
        _ => return false,
    }
    true
}
