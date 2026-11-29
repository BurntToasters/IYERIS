//! Directory watching for the core event seam.
//!
//! # Failure modes
//!
//! Public functions return `Result<_, CoreError>` and report failures as
//! `CoreError::Message`, keeping `Display` byte-identical to the v3 strings.
//!
//! - `watch_directory`: path validation text from `validate_existing_path`
//!   ("Directory path is required", "Directory path must be absolute: ...",
//!   "Directory path does not exist: ...", "Failed to access Directory path
//!   ..."), "Cannot inspect watched path: {io}", "Watched path must be a real
//!   directory", and the notify backend's own error text when the watcher
//!   cannot be created or started.
//! - `unwatch_directory`: never fails; removing an unknown window label is
//!   `Ok(())`. A poisoned watcher mutex is recovered with a warning.
//! - Event delivery is best-effort: `emit` returns nothing, so a dropped event
//!   cannot fail the call. No `Cancelled`, `NotFound`, `InvalidPath`, or
//!   `PermissionDenied` variant is constructed here.

use crate::error::CoreError;
use crate::seams::EventSink;
use notify::event::{EventKind, ModifyKind};
use notify::{Event, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub struct DirectoryWatcher {
    _watcher: notify::RecommendedWatcher,
    _path: PathBuf,
    #[cfg(target_os = "macos")]
    _preview_watch: Option<PreviewFileWatch>,
    watcher_id: u64,
}

#[cfg(target_os = "macos")]
struct PreviewFileWatch {
    logical_path: PathBuf,
    descriptor_path: PathBuf,
    _file: std::fs::File,
}

/// Active directory watchers, keyed by window label. Replaces the `watchers`
/// field of the v3 `AppState`.
///
/// The map sits behind an `Arc` so the thread that serves a watch can keep
/// checking and cleaning up its own entry after the call returns.
#[derive(Default)]
pub struct WatcherState {
    pub watchers: Arc<Mutex<HashMap<String, DirectoryWatcher>>>,
}

static WATCH_EVENT_COUNTER: AtomicU64 = AtomicU64::new(1);
static WATCHER_COUNTER: AtomicU64 = AtomicU64::new(1);
const WATCH_OVERFLOW_LOG_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Default)]
struct WatchOverflowReporter {
    dropped_since_report: u64,
    last_report: Option<Instant>,
}

impl WatchOverflowReporter {
    fn record_drop(&mut self, now: Instant) -> Option<u64> {
        self.dropped_since_report = self.dropped_since_report.saturating_add(1);
        let report_due = self
            .last_report
            .is_none_or(|last| now.duration_since(last) >= WATCH_OVERFLOW_LOG_INTERVAL);
        if !report_due {
            return None;
        }
        self.last_report = Some(now);
        Some(std::mem::take(&mut self.dropped_since_report))
    }
}

fn is_noise_change_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| {
            let lower = name.to_ascii_lowercase();
            lower == ".ds_store" || lower == "thumbs.db" || lower == "desktop.ini"
        })
        .unwrap_or(false)
}

fn classify_directory_change_event(
    event: &Event,
    watch_path: &Path,
) -> (&'static str, Vec<String>) {
    let is_meaningful_kind = matches!(
        event.kind,
        EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Data(_))
            | EventKind::Modify(ModifyKind::Name(_))
    );
    if !is_meaningful_kind {
        return ("ignored-kind", Vec::new());
    }

    if event.paths.is_empty() {
        return ("no-paths", Vec::new());
    }

    if matches!(event.kind, EventKind::Remove(_)) && event.paths.iter().any(|p| p == watch_path) {
        return ("watched-dir-removed", Vec::new());
    }

    let relevant_paths = event
        .paths
        .iter()
        .filter(|event_path| *event_path != watch_path && !is_noise_change_path(event_path))
        .map(|event_path| event_path.to_string_lossy().to_string())
        .collect::<Vec<_>>();

    if relevant_paths.is_empty() {
        return ("noise-or-root-path", Vec::new());
    }

    ("emit", relevant_paths)
}

fn watcher_id_matches(existing_id: Option<u64>, watcher_id: u64) -> bool {
    existing_id == Some(watcher_id)
}

fn watcher_is_current(
    watchers: &Mutex<HashMap<String, DirectoryWatcher>>,
    window_label: &str,
    watcher_id: u64,
) -> bool {
    match watchers.lock() {
        Ok(watchers) => watchers
            .get(window_label)
            .is_some_and(|existing| watcher_id_matches(Some(existing.watcher_id), watcher_id)),
        Err(poisoned) => {
            log::warn!("[Watcher] watcher map mutex poisoned while checking identity");
            poisoned
                .into_inner()
                .get(window_label)
                .is_some_and(|existing| watcher_id_matches(Some(existing.watcher_id), watcher_id))
        }
    }
}

fn emit_pending_if_current(
    sink: &dyn EventSink,
    watchers: &Mutex<HashMap<String, DirectoryWatcher>>,
    window_label: &str,
    watcher_id: u64,
    watch_path: &Path,
    pending: &mut Option<(u64, String, Vec<String>)>,
) {
    let Some((event_id, event_kind, event_paths)) = pending.take() else {
        return;
    };
    // Keep the identity guard locked through the emit. A replacement can
    // otherwise land between the check and the event dispatch.
    let watchers = match watchers.lock() {
        Ok(watchers) => watchers,
        Err(poisoned) => {
            log::warn!("[Watcher] watcher map mutex poisoned while emitting");
            poisoned.into_inner()
        }
    };
    if !watchers
        .get(window_label)
        .is_some_and(|existing| watcher_id_matches(Some(existing.watcher_id), watcher_id))
    {
        log::debug!(
            "[Watcher] [{}] Dropping pending event from replaced watcher",
            event_id
        );
        return;
    }
    log::debug!(
        "[Watcher] [{}] Emitting directory-changed kind={} paths={:?}",
        event_id,
        event_kind,
        event_paths
    );
    sink.emit(
        "directory-changed",
        serde_json::json!({
            "dirPath": watch_path.to_string_lossy(),
            "eventId": event_id,
            "eventKind": event_kind,
            "eventPaths": event_paths,
        }),
    );
}

fn emit_watched_dir_removed_if_current(
    sink: &dyn EventSink,
    watchers: &Mutex<HashMap<String, DirectoryWatcher>>,
    window_label: &str,
    watcher_id: u64,
    watch_path: &Path,
) -> bool {
    let mut watchers = match watchers.lock() {
        Ok(watchers) => watchers,
        Err(poisoned) => {
            log::warn!("[Watcher] watcher map mutex poisoned while handling removal");
            poisoned.into_inner()
        }
    };
    if !watchers
        .get(window_label)
        .is_some_and(|existing| watcher_id_matches(Some(existing.watcher_id), watcher_id))
    {
        return false;
    }
    sink.emit(
        "watched-dir-removed",
        serde_json::json!({
            "dirPath": watch_path.to_string_lossy(),
        }),
    );
    watchers.remove(window_label);
    true
}

pub fn watch_directory(
    dir_path: String,
    window_label: String,
    state: &WatcherState,
    sink: Arc<dyn EventSink>,
) -> Result<(), CoreError> {
    log::debug!(
        "[Watcher] watch_directory request: {} (window={})",
        dir_path,
        window_label
    );
    let path = crate::validate_existing_path(&dir_path, "Directory")?;
    let metadata = std::fs::symlink_metadata(&path)
        .map_err(|error| format!("Cannot inspect watched path: {}", error))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(CoreError::Message(
            "Watched path must be a real directory".to_string(),
        ));
    }
    let path_display = path.to_string_lossy().to_string();

    // Build and start the new watcher BEFORE dropping the old one.
    // If watcher creation fails the existing watcher remains active.
    //
    // M5: previously this was an unbounded `mpsc::channel`. A noisy directory
    // (e.g. a tight touch loop, an unzip into the watched dir, build-system
    // churn) could fill the channel faster than the debouncer drains it,
    // growing heap until the consumer caught up. Now we use a bounded
    // sync_channel and drop overflow events. The debouncer's job is to coalesce
    // anyway, so dropping individual events is harmless — the next emit will
    // still trigger a refresh.
    const WATCH_CHANNEL_CAPACITY: usize = 1024;
    let (tx, rx) = mpsc::sync_channel::<notify::Result<Event>>(WATCH_CHANNEL_CAPACITY);
    let mut overflow_reporter = WatchOverflowReporter::default();
    let mut new_watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Err(e) = tx.try_send(res) {
            match e {
                mpsc::TrySendError::Full(_) => {
                    if let Some(dropped) = overflow_reporter.record_drop(Instant::now()) {
                        log::warn!(
                            "[Watcher] channel full ({} queued); dropped {} event(s) since last warning",
                            WATCH_CHANNEL_CAPACITY,
                            dropped
                        );
                    }
                }
                mpsc::TrySendError::Disconnected(_) => {
                    log::debug!("[Watcher] channel disconnected; watcher thread exiting");
                }
            }
        }
    })
    .map_err(|e| e.to_string())?;
    new_watcher
        .watch(&path, RecursiveMode::NonRecursive)
        .map_err(|e| e.to_string())?;

    let watch_path = path.clone();
    let thread_window_label = window_label.clone();
    let watcher_id = WATCHER_COUNTER.fetch_add(1, Ordering::Relaxed);
    log::debug!("[Watcher] Started watcher thread for {}", path_display);

    // Acquire the watcher map lock BEFORE spawning the thread so that
    // a concurrent unwatch_directory call cannot slip in between the
    // thread start and the map insertion.
    let mut w = state.watchers.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Watcher] watcher map mutex poisoned while replacing; recovering");
        poisoned.into_inner()
    });
    if let Some(existing) = w.get(&window_label) {
        log::debug!(
            "[Watcher] Replacing existing watcher for window {}: {}",
            window_label,
            existing._path.display()
        );
    }

    let thread_watchers = Arc::clone(&state.watchers);
    std::thread::spawn(move || {
        let debounce_duration = Duration::from_millis(500);
        let mut pending: Option<(u64, String, Vec<String>)> = None;
        let mut last_relevant_event = Instant::now();
        let mut consecutive_errors: u32 = 0;
        const MAX_CONSECUTIVE_ERRORS: u32 = 5;

        let emit_pending = |pending: &mut Option<(u64, String, Vec<String>)>| {
            emit_pending_if_current(
                sink.as_ref(),
                &thread_watchers,
                &thread_window_label,
                watcher_id,
                &watch_path,
                pending,
            );
        };

        loop {
            let wait = pending
                .as_ref()
                .map(|_| debounce_duration.saturating_sub(last_relevant_event.elapsed()))
                .unwrap_or(Duration::from_secs(1));
            let event = match rx.recv_timeout(wait) {
                Ok(event) => event,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    emit_pending(&mut pending);
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };

            // Flush the previous burst before handling an event that arrived
            // after the quiet period. This gives every burst a trailing emit,
            // instead of dropping the final change as the old leading-edge
            // debounce did.
            if pending.is_some() && last_relevant_event.elapsed() >= debounce_duration {
                emit_pending(&mut pending);
            }

            match event {
                Ok(event) => {
                    consecutive_errors = 0;
                    let event_id = WATCH_EVENT_COUNTER.fetch_add(1, Ordering::Relaxed);
                    let event_kind = format!("{:?}", event.kind);
                    let event_paths = event
                        .paths
                        .iter()
                        .map(|path| {
                            logical_event_path(
                                &thread_watchers,
                                &thread_window_label,
                                watcher_id,
                                path,
                            )
                            .to_string_lossy()
                            .to_string()
                        })
                        .collect::<Vec<_>>();

                    let (decision, relevant_paths) =
                        classify_directory_change_event(&event, &watch_path);
                    if decision == "watched-dir-removed" {
                        // A removal notification supersedes any earlier
                        // debounced change. Do not emit a stale refresh after
                        // the UI has been told that the watched directory is
                        // gone.
                        pending = None;
                        log::debug!(
                            "[Watcher] [{}] Watched directory removed, emitting watched-dir-removed",
                            event_id
                        );
                        // Emit and remove only while holding the identity
                        // guard, so a replacement watcher cannot be told that
                        // its directory was removed by an older watcher.
                        let _ = emit_watched_dir_removed_if_current(
                            sink.as_ref(),
                            &thread_watchers,
                            &thread_window_label,
                            watcher_id,
                            &watch_path,
                        );
                        break;
                    }
                    if decision != "emit" {
                        log::debug!(
                            "[Watcher] [{}] Ignored event decision={} kind={} paths={:?}",
                            event_id,
                            decision,
                            event_kind,
                            event_paths
                        );
                        continue;
                    }
                    let relevant_paths = relevant_paths
                        .iter()
                        .map(|path| {
                            logical_event_path(
                                &thread_watchers,
                                &thread_window_label,
                                watcher_id,
                                Path::new(path),
                            )
                            .to_string_lossy()
                            .to_string()
                        })
                        .collect();
                    last_relevant_event = Instant::now();
                    pending = Some((event_id, event_kind, relevant_paths));
                }
                Err(error) => {
                    log::warn!("[Watcher] notify error: {}", error);
                    consecutive_errors += 1;
                    if consecutive_errors >= MAX_CONSECUTIVE_ERRORS {
                        log::warn!(
                            "[Watcher] Aborting after {} consecutive errors for {}",
                            consecutive_errors,
                            watch_path.to_string_lossy()
                        );
                        break;
                    }
                }
            }
        }
        // A replaced watcher may disconnect after its successor is installed.
        // Do not flush that old watcher's pending event into the new stream.
        let is_current = watcher_is_current(&thread_watchers, &thread_window_label, watcher_id);
        if is_current {
            emit_pending(&mut pending);
        }
        {
            // Cleanup must still happen after a prior watcher operation
            // poisoned the map mutex; otherwise stale watcher entries leak
            // and future watches can be rejected or misidentified.
            let mut watchers = thread_watchers.lock().unwrap_or_else(|poisoned| {
                log::warn!("[Watcher] watcher map mutex poisoned during cleanup; recovering");
                poisoned.into_inner()
            });
            if watchers
                .get(&thread_window_label)
                .map(|existing| existing.watcher_id == watcher_id)
                .unwrap_or(false)
            {
                watchers.remove(&thread_window_label);
            }
        }
        log::debug!(
            "[Watcher] Watch channel closed for {}",
            watch_path.to_string_lossy()
        );
    });

    w.insert(
        window_label,
        DirectoryWatcher {
            _watcher: new_watcher,
            _path: path,
            #[cfg(target_os = "macos")]
            _preview_watch: None,
            watcher_id,
        },
    );

    Ok(())
}

#[cfg(target_os = "macos")]
pub fn watch_preview_file(
    dir_path: String,
    file_path: String,
    window_label: String,
    state: &WatcherState,
) -> Result<(), CoreError> {
    let dir_path = PathBuf::from(dir_path);
    let file_path = PathBuf::from(file_path);
    if file_path.parent() != Some(dir_path.as_path()) {
        return Err(CoreError::Message(
            "Preview file must be a direct child of the watched directory".into(),
        ));
    }

    // Kqueue's notify backend opens the path passed to `watch` synchronously.
    // Pin a verified regular file first, then give it a /dev/fd alias so a
    // mutable FIFO path cannot make the UI thread block in the backend.
    use std::os::fd::AsRawFd;
    let file = crate::file_operations::open_regular_read(&file_path).map_err(CoreError::Message)?;
    let descriptor_path = PathBuf::from(format!("/dev/fd/{}", file.as_raw_fd()));
    let new_watch = PreviewFileWatch {
        logical_path: file_path,
        descriptor_path,
        _file: file,
    };

    let mut watchers = state.watchers.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Watcher] watcher map mutex poisoned while watching preview file; recovering");
        poisoned.into_inner()
    });
    let Some(watcher) = watchers.get_mut(&window_label) else {
        return Err(CoreError::Message(
            "Directory watcher is unavailable for preview file".into(),
        ));
    };
    if watcher._path != dir_path {
        return Err(CoreError::Message(
            "Directory watcher is unavailable for preview file".into(),
        ));
    }

    if let Some(previous) = watcher._preview_watch.take() {
        if let Err(error) = watcher._watcher.unwatch(&previous.descriptor_path) {
            if !is_missing_watch(&error) {
                watcher._preview_watch = Some(previous);
                return Err(CoreError::Message(error.to_string()));
            }
        }
    }
    if let Err(error) = watcher
        ._watcher
        .watch(&new_watch.descriptor_path, RecursiveMode::NonRecursive)
    {
        let cleanup = watcher._watcher.unwatch(&new_watch.descriptor_path);
        if let Err(cleanup_error) = cleanup {
            if !is_missing_watch(&cleanup_error) {
                log::warn!(
                    "[Watcher] failed preview watch cleanup after registration error: {cleanup_error}"
                );
                watcher._preview_watch = Some(new_watch);
            }
        }
        return Err(CoreError::Message(error.to_string()));
    }
    watcher._preview_watch = Some(new_watch);
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn unwatch_preview_file(window_label: String, state: &WatcherState) -> Result<(), CoreError> {
    let mut watchers = state.watchers.lock().unwrap_or_else(|poisoned| {
        log::warn!(
            "[Watcher] watcher map mutex poisoned while unwatching preview file; recovering"
        );
        poisoned.into_inner()
    });
    let Some(watcher) = watchers.get_mut(&window_label) else {
        return Ok(());
    };
    let Some(preview_watch) = watcher._preview_watch.take() else {
        return Ok(());
    };
    if let Err(error) = watcher._watcher.unwatch(&preview_watch.descriptor_path) {
        if is_missing_watch(&error) {
            return Ok(());
        }
        watcher._preview_watch = Some(preview_watch);
        return Err(CoreError::Message(error.to_string()));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn is_missing_watch(error: &notify::Error) -> bool {
    matches!(
        &error.kind,
        notify::ErrorKind::WatchNotFound | notify::ErrorKind::PathNotFound
    )
}

fn logical_event_path(
    watchers: &Mutex<HashMap<String, DirectoryWatcher>>,
    window_label: &str,
    watcher_id: u64,
    event_path: &Path,
) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        let watchers = watchers.lock().unwrap_or_else(|poisoned| {
            log::warn!(
                "[Watcher] watcher map mutex poisoned while routing preview event; recovering"
            );
            poisoned.into_inner()
        });
        if let Some(preview_watch) = watchers
            .get(window_label)
            .filter(|watcher| watcher.watcher_id == watcher_id)
            .and_then(|watcher| watcher._preview_watch.as_ref())
            .filter(|preview_watch| preview_watch.descriptor_path == event_path)
        {
            return preview_watch.logical_path.clone();
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (watchers, window_label, watcher_id);
    event_path.to_path_buf()
}

pub fn unwatch_directory(window_label: String, state: &WatcherState) -> Result<(), CoreError> {
    log::debug!(
        "[Watcher] unwatch_directory request (window={})",
        window_label
    );
    let mut w = state.watchers.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Watcher] watcher map mutex poisoned while unwatching; recovering");
        poisoned.into_inner()
    });
    w.remove(&window_label);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn detects_os_noise_files() {
        assert!(is_noise_change_path(Path::new("/x/.DS_Store")));
        assert!(is_noise_change_path(Path::new("/x/Thumbs.db")));
        assert!(is_noise_change_path(Path::new("/x/desktop.ini")));
    }

    #[test]
    fn real_files_are_not_noise() {
        assert!(!is_noise_change_path(Path::new("/x/report.txt")));
        assert!(!is_noise_change_path(Path::new("/x/.ds_store_notes.md")));
    }

    #[test]
    fn watcher_identity_guard_rejects_replacements_and_missing_entries() {
        assert!(watcher_id_matches(Some(7), 7));
        assert!(!watcher_id_matches(Some(8), 7));
        assert!(!watcher_id_matches(None, 7));
    }

    #[test]
    fn overflow_warnings_are_rate_limited_and_aggregated() {
        let start = Instant::now();
        let mut reporter = WatchOverflowReporter::default();

        assert_eq!(reporter.record_drop(start), Some(1));
        assert_eq!(reporter.record_drop(start + Duration::from_secs(1)), None);
        assert_eq!(reporter.record_drop(start + Duration::from_secs(2)), None);
        assert_eq!(
            reporter.record_drop(start + WATCH_OVERFLOW_LOG_INTERVAL),
            Some(3)
        );
    }
}
