//! Host lifecycle: framework-free setup and shutdown hooks from Tauri v3.
//!
//! # Failure modes
//!
//! - v3 import I/O errors retry; malformed, oversized, or nonregular content writes defaults and
//!   reports `V3Unreadable` in [`StartupReport::import`].
//! - Invalid v4 files default with indexing disabled and preserve settings/cache; missing v4 files
//!   use normal defaults and may load the cache. Invalid fields use local defaults.
//! - `app_data_dir` failure records an initialization error; recovery initialization failure logs;
//!   both leave transfers failing closed.
//! - Invalid index locations warn and use an empty list; disabling indexing removes the disk
//!   index, ignoring removal failures.
//! - `acquire_instance` creates a persistent lock in the provider's v4 app-data profile. It never
//!   truncates or removes the file; stale files are reusable and profile paths lock independently.
//! - Symlink, reparse, or nonregular lock paths fail closed; contention displays the fixed
//!   `Another IYERIS v4 instance is already running`. The v4 lock does not protect v3 processes.
//!
//! Shutdown failure modes are documented on `shutdown_requested` and `exit`.
//!
//! # Not ported
//!
//! Tauri-only setup remains in the window shell (menus, decorations, minimized start, tray,
//! autostart, and `native-open-path`).

use std::sync::Arc;

use crate::indexer;
use crate::recovery;
use crate::seams::PathProvider;
use crate::settings_v4::{self, ImportReport, Settings};
use crate::undo;
use crate::watcher::WatcherState;

mod instance;

pub use instance::{acquire_instance, InstanceGuard};

/// What [`startup`] did with the v3 settings files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupReport {
    /// The import outcomes, or `None` when the import failed; the failure is
    /// logged and the next launch retries it.
    pub import: Option<ImportReport>,
    /// Whether the current v4 settings file was unreadable. Hosts must avoid
    /// persisting launch acknowledgements against fallback settings.
    pub settings_load_failed: bool,
}

/// Runs startup and returns the settings import report.
///
/// Hosts that also need the effective settings returned after fallback should
/// call [`startup_with_settings`].
pub fn startup(paths: Arc<dyn PathProvider>) -> StartupReport {
    startup_with_settings(paths).0
}

/// Runs the setup steps in order: settings import and load, transfer recovery,
/// additional index locations, then the indexer toggle. The returned settings
/// are usable by the host even when a stored v4 file cannot be loaded.
pub fn startup_with_settings(paths: Arc<dyn PathProvider>) -> (StartupReport, Settings) {
    let import = match settings_v4::import_v3(paths.as_ref()) {
        Ok(report) => Some(report),
        Err(error) => {
            log::warn!(
                "[Setup] Settings import failed; the next launch retries: {}",
                error
            );
            None
        }
    };
    let (settings, settings_load_failed) = match settings_v4::load_settings(paths.as_ref()) {
        Ok(settings) => (settings, false),
        Err(error) => {
            log::warn!(
                "[Setup] Failed to read settings: {}; falling back to defaults with indexing disabled for this launch",
                error
            );
            let settings = Settings {
                enable_indexer: false,
                ..Settings::default()
            };
            (settings, true)
        }
    };
    log::debug!("[Setup] Settings loaded");

    match paths.app_data_dir() {
        Ok(app_data_dir) => {
            if let Err(error) = recovery::initialize_app_data(&app_data_dir) {
                log::error!(
                    "[Setup] Transfer recovery is unavailable; transfers will fail closed: {}",
                    error
                );
            }
        }
        Err(error) => {
            let message = format!("Cannot resolve application data directory: {}", error);
            recovery::set_initialization_error(message.clone());
            log::error!(
                "[Setup] Transfer recovery is unavailable; transfers will fail closed: {}",
                message
            );
        }
    }

    if let Err(error) =
        indexer::set_additional_index_locations(settings.additional_index_locations.clone())
    {
        log::warn!(
            "[Setup] Additional index locations were rejected; using defaults: {}",
            error
        );
        let _ = indexer::set_additional_index_locations(Vec::new());
    }

    if settings_load_failed {
        indexer::set_enabled(false, None);
        log::debug!("[Setup] File indexer disabled because settings could not be loaded");
    } else if settings.enable_indexer {
        indexer::set_enabled(true, None);
        indexer::initialize_index(paths.as_ref());
        log::debug!("[Setup] File indexer initialized");
    } else {
        indexer::set_enabled(false, Some(paths.as_ref()));
        log::debug!("[Setup] File indexer disabled by settings");
    }
    log::info!("[Setup] App setup complete");
    (
        StartupReport {
            import,
            settings_load_failed,
        },
        settings,
    )
}

/// Mirrors v3 `RunEvent::ExitRequested`: stop any index build and drop every
/// watcher so their notify handles close before the process exits.
///
/// Failure modes: a poisoned watcher mutex is recovered with a warning and the
/// map is still cleared.
pub fn shutdown_requested(watchers: &WatcherState) {
    log::info!("[App] Exit requested — cleaning up");
    indexer::cancel_build();
    let mut watchers = watchers.watchers.lock().unwrap_or_else(|poisoned| {
        log::warn!("[App] watcher map mutex poisoned during shutdown; recovering");
        poisoned.into_inner()
    });
    watchers.clear();
}

/// Mirrors v3 `RunEvent::Exit`: stop and drain index workers, then discard
/// undo/redo history and its recovery workspaces. The host must call this only
/// after its Tokio runtime has drained blocking app jobs and before releasing
/// the profile instance guard.
///
/// Failure modes: a nested index coordinator publishes after the host runtime
/// has stopped, or the next process enters while a prior profile write remains
/// active. `indexer::shutdown_and_wait` disables only process-local indexing,
/// cancels and drains coordinator workers, and leaves persisted settings/cache
/// untouched. Undo stacks locked by another thread are left untouched.
pub fn exit() {
    indexer::shutdown_and_wait();
    undo::discard_history_on_exit();
}
