//! Per-window operation rows and FIFO transfer dispatch metadata.
//!
//! The queue owns presentation state and queued transfer snapshots. BrowserState remains the
//! owner of execution, conflict resolution, recovery, and filesystem refresh.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::shell_actions::FileAction;

pub(crate) const SHOW_GRACE: Duration = Duration::from_millis(600);
pub(crate) const COMPLETED_ROW_LIFETIME: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OperationKind {
    Copy,
    Move,
    Duplicate,
    Delete,
    Compress,
    Extract,
    Checksum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OperationStatus {
    Queued,
    Active,
    Cancelling,
    NeedsChoice,
    Failed,
    Done,
    Cancelled,
}

#[derive(Clone, Debug)]
pub(crate) struct OperationQueueRow {
    pub(crate) id: String,
    pub(crate) kind: OperationKind,
    pub(crate) name: String,
    pub(crate) status: OperationStatus,
    pub(crate) current: u64,
    pub(crate) total: u64,
    pub(crate) current_file: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) cancellable: bool,
    pub(crate) retryable: bool,
    pub(crate) dismissible: bool,
    pub(crate) created_at: Instant,
    pub(crate) started_at: Option<Instant>,
    pub(crate) updated_at: Instant,
    pub(crate) completed_at: Option<Instant>,
    retry: Option<TransferRequest>,
}

#[derive(Clone, Debug)]
pub(crate) struct TransferRequest {
    pub(crate) queue_id: String,
    pub(crate) action: FileAction,
    pub(crate) clear_clipboard_on_success: bool,
    pub(crate) remember_destination_on_success: bool,
    pub(crate) focus_after_transfer: Option<String>,
    pub(crate) clipboard_revision: u64,
}

#[derive(Default)]
pub(crate) struct OperationQueueState {
    rows: VecDeque<OperationQueueRow>,
    pending: VecDeque<TransferRequest>,
    panel_revealed: bool,
}

impl OperationQueueState {
    pub(crate) fn rows(&self) -> impl Iterator<Item = &OperationQueueRow> {
        self.rows.iter()
    }

    pub(crate) fn row(&self, id: &str) -> Option<&OperationQueueRow> {
        self.rows.iter().find(|row| row.id == id)
    }

    pub(crate) fn panel_visible(&self) -> bool {
        self.panel_revealed && !self.rows.is_empty()
    }

    pub(crate) fn enqueue_transfer(&mut self, request: TransferRequest) {
        let id = request.queue_id.clone();
        let now = Instant::now();
        let (kind, total) = action_kind_and_total(&request.action);
        let name = transfer_name(kind, &request.action);
        self.rows.push_back(OperationQueueRow {
            id,
            kind,
            name,
            status: OperationStatus::Queued,
            current: 0,
            total,
            current_file: Some("Waiting".into()),
            error: None,
            cancellable: true,
            retryable: false,
            dismissible: false,
            created_at: now,
            started_at: None,
            updated_at: now,
            completed_at: None,
            retry: Some(request.clone()),
        });
        self.pending.push_back(request);
    }

    pub(crate) fn take_next(&mut self) -> Option<TransferRequest> {
        self.pending.pop_front()
    }

    pub(crate) fn start_owner(
        &mut self,
        id: String,
        kind: OperationKind,
        name: String,
        total: u64,
        cancellable: bool,
    ) {
        let now = Instant::now();
        if let Some(row) = self.row_mut(&id) {
            row.kind = kind;
            row.name = name;
            row.status = OperationStatus::Active;
            row.current = 0;
            row.total = total;
            row.current_file = None;
            row.error = None;
            row.cancellable = cancellable;
            row.retryable = false;
            row.dismissible = false;
            row.started_at = Some(now);
            row.updated_at = now;
            row.completed_at = None;
            return;
        }
        self.rows.push_back(OperationQueueRow {
            id,
            kind,
            name,
            status: OperationStatus::Active,
            current: 0,
            total,
            current_file: None,
            error: None,
            cancellable,
            retryable: false,
            dismissible: false,
            created_at: now,
            started_at: Some(now),
            updated_at: now,
            completed_at: None,
            retry: None,
        });
    }

    pub(crate) fn mark_active(&mut self, id: &str, action: &FileAction) {
        let now = Instant::now();
        if let Some(row) = self.row_mut(id) {
            let (kind, total) = action_kind_and_total(action);
            row.kind = kind;
            row.name = transfer_name(kind, action);
            row.status = OperationStatus::Active;
            row.current = 0;
            row.total = total;
            row.current_file = Some("Preparing".into());
            row.error = None;
            row.cancellable = true;
            row.retryable = false;
            row.dismissible = false;
            row.started_at = Some(now);
            row.updated_at = now;
            row.completed_at = None;
            row.retry = None;
        }
    }

    pub(crate) fn mark_progress(
        &mut self,
        id: &str,
        current: u64,
        total: u64,
        current_file: String,
    ) -> bool {
        let Some(row) = self.row_mut(id) else {
            return false;
        };
        if row.status != OperationStatus::Active {
            return false;
        }
        row.current = current;
        row.total = total;
        row.current_file = Some(current_file);
        row.updated_at = Instant::now();
        true
    }

    pub(crate) fn mark_cancelling(&mut self, id: &str) -> bool {
        let Some(row) = self.row_mut(id) else {
            return false;
        };
        if row.status != OperationStatus::Active || !row.cancellable {
            return false;
        }
        row.status = OperationStatus::Cancelling;
        row.cancellable = false;
        row.updated_at = Instant::now();
        true
    }

    pub(crate) fn mark_needs_choice(&mut self, id: &str, error: String) {
        let now = Instant::now();
        if let Some(row) = self.row_mut(id) {
            row.status = OperationStatus::NeedsChoice;
            row.current_file = None;
            row.error = Some(error);
            row.cancellable = false;
            row.retryable = false;
            row.dismissible = false;
            row.updated_at = now;
            row.completed_at = None;
            self.panel_revealed = true;
        }
    }

    pub(crate) fn mark_done(&mut self, id: &str) {
        let now = Instant::now();
        if let Some(row) = self.row_mut(id) {
            row.status = OperationStatus::Done;
            if row.total > 0 {
                row.current = row.total;
            }
            row.current_file = None;
            row.error = None;
            row.cancellable = false;
            row.retryable = false;
            row.dismissible = true;
            row.updated_at = now;
            row.completed_at = Some(now);
            row.retry = None;
        }
    }

    pub(crate) fn mark_cancelled(&mut self, id: &str) {
        let now = Instant::now();
        if let Some(row) = self.row_mut(id) {
            row.status = OperationStatus::Cancelled;
            row.current_file = None;
            row.error = None;
            row.cancellable = false;
            row.retryable = false;
            row.dismissible = true;
            row.updated_at = now;
            row.completed_at = Some(now);
            row.retry = None;
        }
    }

    pub(crate) fn mark_failed(
        &mut self,
        id: &str,
        error: String,
        retryable: bool,
        retry: TransferRequest,
    ) {
        let now = Instant::now();
        if let Some(row) = self.row_mut(id) {
            row.status = OperationStatus::Failed;
            row.current_file = None;
            row.error = Some(error);
            row.cancellable = false;
            row.retryable = retryable;
            row.dismissible = true;
            row.updated_at = now;
            row.completed_at = Some(now);
            row.retry = Some(retry);
            self.panel_revealed = true;
        }
    }

    pub(crate) fn mark_owner_failed(&mut self, id: &str, error: String, retryable: bool) {
        let now = Instant::now();
        if let Some(row) = self.row_mut(id) {
            row.status = OperationStatus::Failed;
            row.current_file = None;
            row.error = Some(error);
            row.cancellable = false;
            row.retryable = retryable;
            row.dismissible = true;
            row.updated_at = now;
            row.completed_at = Some(now);
            row.retry = None;
            self.panel_revealed = true;
        }
    }

    pub(crate) fn queue_retry(&mut self, id: &str) -> bool {
        let Some(row) = self.row_mut(id) else {
            return false;
        };
        if row.status != OperationStatus::Failed || !row.retryable {
            return false;
        }
        let Some(request) = row.retry.clone() else {
            return false;
        };
        row.status = OperationStatus::Queued;
        row.current = 0;
        row.current_file = Some("Waiting to retry".into());
        row.error = None;
        row.cancellable = true;
        row.retryable = false;
        row.dismissible = false;
        row.started_at = None;
        row.updated_at = Instant::now();
        row.completed_at = None;
        self.pending.push_back(request);
        true
    }

    pub(crate) fn disable_retry(&mut self, id: &str) {
        if let Some(row) = self.row_mut(id) {
            row.retryable = false;
        }
    }

    pub(crate) fn cancel_queued(&mut self, id: &str) -> bool {
        let Some(index) = self.rows.iter().position(|row| row.id == id) else {
            return false;
        };
        if self.rows[index].status != OperationStatus::Queued {
            return false;
        }
        self.pending.retain(|request| request.queue_id != id);
        self.mark_cancelled(id);
        true
    }

    pub(crate) fn dismiss(&mut self, id: &str) -> bool {
        let Some(index) = self.rows.iter().position(|row| row.id == id) else {
            return false;
        };
        if !self.rows[index].dismissible {
            return false;
        }
        self.rows.remove(index);
        if self.rows.is_empty() {
            self.panel_revealed = false;
        }
        true
    }

    pub(crate) fn poll(&mut self, now: Instant) -> bool {
        let before = self.rows.len();
        self.rows.retain(|row| {
            !matches!(
                row.status,
                OperationStatus::Done | OperationStatus::Cancelled
            ) || row
                .completed_at
                .is_none_or(|completed| now.duration_since(completed) < COMPLETED_ROW_LIFETIME)
        });
        let mut changed = self.rows.len() != before;
        if self.rows.iter().any(|row| {
            row.status == OperationStatus::Active
                && now.duration_since(row.created_at) >= SHOW_GRACE
        }) && !self.panel_revealed
        {
            self.panel_revealed = true;
            changed = true;
        }
        if self.rows.is_empty() && self.panel_revealed {
            self.panel_revealed = false;
            changed = true;
        }
        changed
    }

    pub(crate) fn next_wake_delay(&self, now: Instant) -> Option<Duration> {
        self.rows
            .iter()
            .filter_map(|row| match row.status {
                OperationStatus::Active if !self.panel_revealed => {
                    Some(SHOW_GRACE.saturating_sub(now.saturating_duration_since(row.created_at)))
                }
                OperationStatus::Done | OperationStatus::Cancelled => {
                    row.completed_at.map(|completed| {
                        COMPLETED_ROW_LIFETIME
                            .saturating_sub(now.saturating_duration_since(completed))
                    })
                }
                _ => None,
            })
            .min()
    }

    fn row_mut(&mut self, id: &str) -> Option<&mut OperationQueueRow> {
        self.rows.iter_mut().find(|row| row.id == id)
    }
}

fn action_kind_and_total(action: &FileAction) -> (OperationKind, u64) {
    match action {
        FileAction::Copy { sources, .. } => (OperationKind::Copy, sources.len() as u64),
        FileAction::Move { sources, .. } => (OperationKind::Move, sources.len() as u64),
        FileAction::Duplicate { sources, .. } => (OperationKind::Duplicate, sources.len() as u64),
        _ => unreachable!("only transfer actions belong in the transfer operation queue"),
    }
}

fn transfer_name(kind: OperationKind, action: &FileAction) -> String {
    let (count, destination) = match action {
        FileAction::Copy {
            sources,
            destination,
            ..
        }
        | FileAction::Move {
            sources,
            destination,
            ..
        }
        | FileAction::Duplicate {
            sources,
            destination,
            ..
        } => (sources.len(), destination.as_str()),
        _ => unreachable!("only transfer actions belong in the transfer operation queue"),
    };
    let label = match kind {
        OperationKind::Copy => "Copy",
        OperationKind::Move => "Move",
        OperationKind::Duplicate => "Duplicate",
        _ => unreachable!("only transfer kinds belong in the transfer operation queue"),
    };
    let noun = if count == 1 { "item" } else { "items" };
    format!("{label} {count} {noun} to {destination}")
}
