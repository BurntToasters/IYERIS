//! Exact-operation progress forwarding and a fixture-only cancellation gate.
//!
//! A delayed event from another transfer is ignored. The gate lets the headless fixture pause
//! after the first real source event so the UI can cancel before core starts the next source.

pub(crate) mod destination;

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::Duration;

use iyeris_core::seams::EventSink;
use rune::Waker;

use crate::shell_actions::FileAction;

#[derive(Clone, Debug)]
pub(crate) struct TransferProgress {
    pub(crate) action_id: u64,
    pub(crate) operation_id: String,
    pub(crate) operation: String,
    pub(crate) current: u64,
    pub(crate) total: u64,
    pub(crate) name: String,
}

impl TransferProgress {
    pub(crate) fn label(&self) -> String {
        format!(
            "{} {} of {} items · {}",
            transfer_label(&self.operation),
            self.current,
            self.total,
            self.name
        )
    }
}

pub(crate) struct TransferProgressGate {
    released: Mutex<bool>,
    changed: Condvar,
}

impl TransferProgressGate {
    pub(crate) fn new() -> Self {
        Self {
            released: Mutex::new(false),
            changed: Condvar::new(),
        }
    }

    pub(crate) fn release(&self) {
        let mut released = self
            .released
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *released = true;
        self.changed.notify_all();
    }

    fn wait_for_release(&self) {
        let mut released = self
            .released
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while !*released {
            let (next, timeout) = self
                .changed
                .wait_timeout(released, Duration::from_secs(10))
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            released = next;
            if timeout.timed_out() {
                *released = true;
            }
        }
    }
}

pub(crate) struct TransferProgressSink {
    action_id: u64,
    operation_id: String,
    sender: mpsc::Sender<TransferProgress>,
    waker: Option<Waker>,
    gate: Option<Arc<TransferProgressGate>>,
    gate_used: AtomicBool,
}

impl TransferProgressSink {
    pub(crate) fn new(
        action_id: u64,
        operation_id: String,
        sender: mpsc::Sender<TransferProgress>,
        waker: Option<Waker>,
        gate: Option<Arc<TransferProgressGate>>,
    ) -> Self {
        Self {
            action_id,
            operation_id,
            sender,
            waker,
            gate,
            gate_used: AtomicBool::new(false),
        }
    }
}

impl EventSink for TransferProgressSink {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        if event != "file-operation-progress"
            || payload
                .get("operationId")
                .and_then(serde_json::Value::as_str)
                != Some(self.operation_id.as_str())
        {
            return;
        }
        let (Some(current), Some(total)) = (
            payload.get("current").and_then(serde_json::Value::as_u64),
            payload.get("total").and_then(serde_json::Value::as_u64),
        ) else {
            return;
        };
        let progress = TransferProgress {
            action_id: self.action_id,
            operation_id: self.operation_id.clone(),
            operation: payload
                .get("operation")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("transfer")
                .to_owned(),
            current,
            total,
            name: payload
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        };
        if self.sender.send(progress).is_ok()
            && let Some(waker) = &self.waker
        {
            waker();
        }
        if current < total
            && !self.gate_used.swap(true, Ordering::AcqRel)
            && let Some(gate) = &self.gate
        {
            gate.wait_for_release();
        }
    }
}

pub(crate) fn transfer_label(operation: &str) -> &'static str {
    match operation {
        "move" => "Move",
        _ => "Copy",
    }
}

pub(crate) fn action_refresh_paths(action: &FileAction, current_path: &str) -> Vec<String> {
    let mut paths = Vec::new();
    match action {
        FileAction::Copy {
            sources,
            destination,
            ..
        }
        | FileAction::Move {
            sources,
            destination,
            ..
        } => {
            for source in sources {
                if let Some(parent) = Path::new(source).parent() {
                    paths.push(parent.to_string_lossy().into_owned());
                }
            }
            paths.push(destination.clone());
        }
        _ => paths.extend(action.refresh_path(current_path)),
    }

    let mut seen = HashSet::new();
    paths.retain(|path| seen.insert(path.clone()));
    paths
}

pub(crate) fn same_directory(left: &str, right: &str) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => Path::new(left) == Path::new(right),
    }
}
