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
    pub paths: Vec<String>,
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
        let paths = payload
            .get("eventPaths")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str)
            .map(str::to_owned)
            .collect();
        if self
            .sender
            .send(WatchEvent {
                key: self.key.clone(),
                generation: self.generation,
                kind,
                paths,
            })
            .is_ok()
            && let Some(waker) = &self.waker
        {
            waker();
        }
    }
}

pub(crate) struct PreviewFileEventSink {
    key: WatchKey,
    target_path: String,
    generation: u64,
    sender: mpsc::Sender<WatchEvent>,
    waker: Option<Waker>,
}

impl PreviewFileEventSink {
    pub(crate) fn new(
        key: WatchKey,
        target_path: String,
        generation: u64,
        sender: mpsc::Sender<WatchEvent>,
        waker: Option<Waker>,
    ) -> Self {
        Self {
            key,
            target_path: PathBuf::from(target_path).to_string_lossy().into_owned(),
            generation,
            sender,
            waker,
        }
    }
}

impl EventSink for PreviewFileEventSink {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        let Some(path) = payload.get("dirPath").and_then(serde_json::Value::as_str) else {
            return;
        };
        if PathBuf::from(path).to_string_lossy() != self.key.path {
            return;
        }
        let (kind, paths) = match event {
            "directory-changed" => {
                let paths = payload
                    .get("eventPaths")
                    .and_then(serde_json::Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(serde_json::Value::as_str)
                    .map(|path| PathBuf::from(path).to_string_lossy().into_owned())
                    .collect::<Vec<_>>();
                if !paths.iter().any(|path| path == &self.target_path) {
                    return;
                }
                (WatchEventKind::Changed, paths)
            }
            "watched-dir-removed" => (WatchEventKind::Removed, Vec::new()),
            _ => return,
        };
        if self
            .sender
            .send(WatchEvent {
                key: self.key.clone(),
                generation: self.generation,
                kind,
                paths,
            })
            .is_ok()
            && let Some(waker) = &self.waker
        {
            waker();
        }
    }
}
