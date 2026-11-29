//! Host seams: where core code asks the embedding app for directories and
//! where it sends events to the UI.
//!
//! # Failure modes
//!
//! Path resolution and event delivery are documented on [`PathProvider`] and
//! [`EventSink`]: paths may fail to resolve or not exist yet, and dropped
//! events are never reported to the caller.

use std::path::PathBuf;
use std::sync::Mutex;

use crate::error::CoreError;

/// Bundle identifier used under the platform data and cache directories.
/// Matches the identifier IYERIS 3 used through Tauri 2.
pub const APP_IDENTIFIER: &str = "run.rosie.iyeris";

/// Supplies the application data, cache and log directories.
///
/// Failure modes for these paths:
/// - `StdPathProvider` returns `CoreError::Message` when `directories::BaseDirs`
///   cannot resolve a home directory (for example HOME is unset). It computes
///   paths only and never checks them, so a returned path may not exist yet.
/// - Log locations match Tauri 2 `app_log_dir`: `<home>/Library/Logs/<id>` on
///   macOS, `<data_local_dir>/<id>/logs` on Windows and Linux.
/// - `FixedPathProvider` never fails; it returns the paths it was built with,
///   defaulting its log directory to `<data>/logs`.
/// - Paths are returned as `PathBuf` and may contain non-UTF-8 bytes on Unix.
///   Callers that need `&str` must handle that themselves.
pub trait PathProvider: Send + Sync {
    /// Directory for persistent application state.
    fn app_data_dir(&self) -> Result<PathBuf, CoreError>;
    /// Directory for disposable cache files.
    fn app_cache_dir(&self) -> Result<PathBuf, CoreError>;
    /// Directory for log files.
    fn app_log_dir(&self) -> Result<PathBuf, CoreError>;
}

/// Platform-default provider. Returns the same paths IYERIS 3 got from Tauri 2:
/// `BaseDirs::data_dir()`, `BaseDirs::cache_dir()` and `app_log_dir`, each
/// joined with [`APP_IDENTIFIER`].
#[derive(Debug, Default, Clone, Copy)]
pub struct StdPathProvider;

fn base_dirs() -> Result<directories::BaseDirs, CoreError> {
    directories::BaseDirs::new()
        .ok_or_else(|| CoreError::Message("Could not determine the home directory".to_string()))
}

impl PathProvider for StdPathProvider {
    fn app_data_dir(&self) -> Result<PathBuf, CoreError> {
        Ok(base_dirs()?.data_dir().join(APP_IDENTIFIER))
    }

    fn app_cache_dir(&self) -> Result<PathBuf, CoreError> {
        Ok(base_dirs()?.cache_dir().join(APP_IDENTIFIER))
    }

    fn app_log_dir(&self) -> Result<PathBuf, CoreError> {
        #[cfg(target_os = "macos")]
        {
            Ok(base_dirs()?
                .home_dir()
                .join("Library")
                .join("Logs")
                .join(APP_IDENTIFIER))
        }
        #[cfg(not(target_os = "macos"))]
        {
            Ok(base_dirs()?
                .data_local_dir()
                .join(APP_IDENTIFIER)
                .join("logs"))
        }
    }
}

/// Provider with fixed paths, for tests and the E2E harness.
#[derive(Debug, Clone)]
pub struct FixedPathProvider {
    data: PathBuf,
    cache: PathBuf,
    log: PathBuf,
}

impl FixedPathProvider {
    /// Builds a provider whose log directory defaults to `<data>/logs`.
    pub fn new(data: PathBuf, cache: PathBuf) -> Self {
        let log = data.join("logs");
        Self { data, cache, log }
    }

    /// Overrides the default log directory.
    pub fn with_log_dir(mut self, log: PathBuf) -> Self {
        self.log = log;
        self
    }
}

impl PathProvider for FixedPathProvider {
    fn app_data_dir(&self) -> Result<PathBuf, CoreError> {
        Ok(self.data.clone())
    }

    fn app_cache_dir(&self) -> Result<PathBuf, CoreError> {
        Ok(self.cache.clone())
    }

    fn app_log_dir(&self) -> Result<PathBuf, CoreError> {
        Ok(self.log.clone())
    }
}

/// Receives events that core code wants the UI to see.
pub trait EventSink: Send + Sync {
    /// Deliver one event. Best effort and returns nothing: a host sink may drop
    /// it (for example when its window is closed), and the caller is not told.
    ///
    /// Failure modes:
    /// - `NullSink` drops every event by design.
    /// - `RecordingSink` stores events in memory until `take`; a caller that
    ///   never drains it grows memory without bound.
    /// - `RecordingSink` ignores a poisoned lock and still returns stored events.
    /// - The payload is already a `serde_json::Value`, so serialization cannot
    ///   fail here. Callers holding a struct convert it before calling `emit`.
    fn emit(&self, event: &str, payload: serde_json::Value);
}

/// Sink that drops every event.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullSink;

impl EventSink for NullSink {
    fn emit(&self, _event: &str, _payload: serde_json::Value) {}
}

/// Sink that records events in order so a caller can inspect them.
#[derive(Debug, Default)]
pub struct RecordingSink {
    events: Mutex<Vec<(String, serde_json::Value)>>,
}

impl RecordingSink {
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes and returns every event recorded so far, oldest first.
    pub fn take(&self) -> Vec<(String, serde_json::Value)> {
        let mut guard = self
            .events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *guard)
    }
}

impl EventSink for RecordingSink {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        let mut guard = self
            .events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.push((event.to_string(), payload));
    }
}
