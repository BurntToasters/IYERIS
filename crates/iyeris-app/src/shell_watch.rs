//! Routes core directory watcher events to the active Rune window.
//!
//! Failure modes:
//! - A replaced watcher publishes an event for an old tab, path, or generation; the shell checks
//!   every captured value before refreshing.
//! - A watcher event wakes no frame or a removed directory looks like a successful refresh; the
//!   sink wakes the window and distinguishes changes from watched-directory removal.

use std::path::PathBuf;
use std::sync::mpsc;

use iyeris_core::seams::EventSink;
use rune::Waker;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WatchKey {
    pub path: String,
    pub tab_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WatchEventKind {
    Changed,
    Removed,
}

#[derive(Clone, Debug)]
pub(crate) struct WatchEvent {
    pub key: WatchKey,
    pub generation: u64,
    pub kind: WatchEventKind,
}

pub(crate) struct WindowEventSink {
    key: WatchKey,
    directory_path: String,
    generation: u64,
    sender: mpsc::Sender<WatchEvent>,
    waker: Option<Waker>,
}

impl WindowEventSink {
    pub(crate) fn new(
        key: WatchKey,
        generation: u64,
        sender: mpsc::Sender<WatchEvent>,
        waker: Option<Waker>,
    ) -> Self {
        let directory_path = PathBuf::from(&key.path).to_string_lossy().into_owned();
        Self {
            key,
            directory_path,
            generation,
            sender,
            waker,
        }
    }
}

impl EventSink for WindowEventSink {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        let Some(path) = payload.get("dirPath").and_then(serde_json::Value::as_str) else {
            return;
        };
        if path != self.directory_path {
            return;
        }
        let kind = match event {
            "directory-changed" => WatchEventKind::Changed,
            "watched-dir-removed" => WatchEventKind::Removed,
            _ => return,
        };
        if self
            .sender
            .send(WatchEvent {
                key: self.key.clone(),
                generation: self.generation,
                kind,
            })
            .is_ok()
            && let Some(waker) = &self.waker
        {
            waker();
        }
    }
}
