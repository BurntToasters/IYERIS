//! Shared native index controls and bounded status polling.
//!
//! # Failure modes
//!
//! - A settings write fails but the live process still enables or disables the indexer. Persist
//!   first, then apply the process-wide transition; retain the error in the shared status.
//! - Two windows toggle in opposite order and the later disk preference disagrees with live state.
//!   Serialize each persist-and-transition pair process-wide.
//! - A cache deletion or rebuild blocks Rune's event loop. Run profile writes, cache cleanup and
//!   rebuild requests on worker threads; only query the in-memory status snapshot on the UI thread.
//! - A result from a prior UI action clears a newer action's pending state. Each window tags
//!   completions with a generation and discards superseded messages.
//! - Every animation frame performs a status read, or status never updates from a sibling window.
//!   Refresh at a bounded interval while settings are visible or work is active.
//! - A detached index-control thread outlives the last native window and writes the profile after
//!   the single-instance guard is released. Schedule control work on the host Tokio runtime and
//!   drain the index coordinator after runtime shutdown while the guard is still held.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use iyeris_core::PathProvider;
use iyeris_core::indexer::{self, IndexStatusSnapshot};
use iyeris_core::settings_v4::Settings;
use rune::{Tx, Waker};

use crate::shell_windows::ProfileWrites;

const STATUS_REFRESH_INTERVAL: Duration = Duration::from_millis(500);
const ACTIVE_REFRESH_INTERVAL: Duration = Duration::from_millis(350);

static INDEXER_SETTINGS_TRANSITION: Mutex<()> = Mutex::new(());
#[derive(Clone, Copy)]
enum ActionKind {
    Toggle(bool),
    Rebuild,
}

struct ActionCompletion {
    generation: u64,
    kind: ActionKind,
    result: Result<(), String>,
}

pub(crate) struct IndexerState {
    pub(crate) status: IndexStatusSnapshot,
    pub(crate) toggle_pending: bool,
    pub(crate) rebuild_pending: bool,
    next_status_refresh: Instant,
    generation: u64,
    toggle_generation: Option<u64>,
    rebuild_generation: Option<u64>,
    sender: mpsc::Sender<ActionCompletion>,
    receiver: mpsc::Receiver<ActionCompletion>,
}

impl IndexerState {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            status: indexer::status_snapshot(),
            toggle_pending: false,
            rebuild_pending: false,
            next_status_refresh: Instant::now(),
            generation: 0,
            toggle_generation: None,
            rebuild_generation: None,
            sender,
            receiver,
        }
    }

    pub(crate) fn toggle(
        &mut self,
        enabled: bool,
        paths: Arc<dyn PathProvider>,
        profile_writes: Arc<ProfileWrites>,
        baseline: Settings,
        current: Settings,
        waker: Option<Waker>,
    ) {
        if self.toggle_pending || self.status.enabled == enabled {
            return;
        }

        self.generation = self.generation.wrapping_add(1).max(1);
        let generation = self.generation;
        self.toggle_generation = Some(generation);
        self.toggle_pending = true;

        let sender = self.sender.clone();
        let mut requested = current;
        requested.enable_indexer = enabled;
        let wake = waker;
        let spawn = spawn_indexer_blocking(move || {
            let result: Result<(), String> = (|| {
                let _transition = INDEXER_SETTINGS_TRANSITION
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                profile_writes
                    .persist_settings(&baseline, &requested)
                    .map_err(|error| error.to_string())?;
                indexer::set_enabled_checked(enabled, Some(paths.as_ref()))?;
                if enabled {
                    indexer::initialize_index(paths.as_ref());
                }
                Ok(())
            })();
            if let Err(error) = &result {
                indexer::report_control_error(Some(error.clone()));
            }
            if sender
                .send(ActionCompletion {
                    generation,
                    kind: ActionKind::Toggle(enabled),
                    result,
                })
                .is_ok()
                && let Some(waker) = wake
            {
                waker();
            }
        });
        if let Err(error) = spawn {
            let message = format!("Could not start indexer settings update: {error}");
            indexer::report_control_error(Some(message.clone()));
            self.toggle_pending = false;
            self.toggle_generation = None;
            self.status.last_error = Some(message);
        }
    }

    pub(crate) fn rebuild(&mut self, paths: Arc<dyn PathProvider>, waker: Option<Waker>) {
        if self.toggle_pending
            || self.rebuild_pending
            || self.status.is_building
            || !self.status.enabled
        {
            return;
        }
        self.generation = self.generation.wrapping_add(1).max(1);
        let generation = self.generation;
        self.rebuild_generation = Some(generation);
        self.rebuild_pending = true;

        let sender = self.sender.clone();
        let spawn = spawn_indexer_blocking(move || {
            let result = indexer::trigger_rebuild(paths);
            if let Err(error) = &result {
                indexer::report_control_error(Some(error.clone()));
            }
            if sender
                .send(ActionCompletion {
                    generation,
                    kind: ActionKind::Rebuild,
                    result,
                })
                .is_ok()
                && let Some(waker) = waker
            {
                waker();
            }
        });
        if let Err(error) = spawn {
            let message = format!("Could not start index rebuild request: {error}");
            indexer::report_control_error(Some(message.clone()));
            self.rebuild_pending = false;
            self.rebuild_generation = None;
            self.status.last_error = Some(message);
        }
    }

    pub(crate) fn poll(&mut self, settings_visible: bool, tx: &mut Tx) -> bool {
        let mut changed = false;
        let mut refresh_after_completion = false;
        while let Ok(completion) = self.receiver.try_recv() {
            match completion.kind {
                ActionKind::Toggle(enabled)
                    if self.toggle_generation == Some(completion.generation) =>
                {
                    self.toggle_pending = false;
                    self.toggle_generation = None;
                    if let Err(error) = completion.result {
                        self.status.last_error = Some(error);
                    } else {
                        self.status.enabled = enabled;
                        self.status.last_error = None;
                    }
                    changed = true;
                    refresh_after_completion = true;
                }
                ActionKind::Rebuild if self.rebuild_generation == Some(completion.generation) => {
                    self.rebuild_pending = false;
                    self.rebuild_generation = None;
                    if let Err(error) = completion.result {
                        self.status.last_error = Some(error);
                    }
                    changed = true;
                    refresh_after_completion = true;
                }
                _ => {}
            }
        }

        let now = Instant::now();
        let should_refresh = refresh_after_completion
            || ((settings_visible || self.status.is_building) && now >= self.next_status_refresh);
        if should_refresh {
            let next_status = indexer::status_snapshot();
            if self.status != next_status {
                self.status = next_status;
                changed = true;
            }
            self.next_status_refresh = now
                + if self.status.is_building {
                    ACTIVE_REFRESH_INTERVAL
                } else {
                    STATUS_REFRESH_INTERVAL
                };
        }

        if self.status.is_building || self.toggle_pending || self.rebuild_pending {
            tx.wake_after(ACTIVE_REFRESH_INTERVAL);
        } else if settings_visible {
            tx.wake_after(STATUS_REFRESH_INTERVAL);
        }
        changed
    }
}

fn spawn_indexer_blocking(work: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let runtime = tokio::runtime::Handle::try_current()
        .map_err(|error| format!("Tokio runtime is unavailable: {error}"))?;
    drop(runtime.spawn_blocking(work));
    Ok(())
}
