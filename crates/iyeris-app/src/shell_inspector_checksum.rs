//! Inspector checksum selection, automatic scheduling, cancellation, and clipboard state.
//!
//! # Failure modes
//!
//! - A checksum is started for the inactive pane, a stale item, or a multiple selection.
//! - Automatic work starts while Inspector is closed, the window is unfocused, the setting is off,
//!   or the file is 10 MiB or larger.
//! - Manual work inherits the automatic size or preference gate.
//! - A directory, symlink, or file changed during the read is hashed or published as current.
//! - A poll/render loop starts the same automatic checksum more than once.
//! - A late checksum or clipboard completion replaces state for a newer selection or algorithm.
//! - A copied digest is stale, or a fixture writes to the host clipboard.
//! - Closing the Inspector or shutting down leaves its active checksum running.

use std::fs;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iyeris_core::CoreError;
use iyeris_core::file_operations;
use iyeris_core::seams::NullSink;
use iyeris_core::settings_v4::{ActivePane, ChecksumAlgorithm};
use rune::Waker;
use serde_json::json;

use crate::shell_properties::{ChecksumOutcome, controls};

const AUTOMATIC_CHECKSUM_MAX_BYTES: u64 = 10 * 1024 * 1024;
const FIXTURE_CHECKSUM_DELAY_ENV: &str = "IYERIS_FIXTURE_CHECKSUM_DELAY_MS";
const MAX_FIXTURE_CHECKSUM_DELAY_MS: u64 = 30_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InspectorChecksumScope {
    pub(crate) tab_id: String,
    pub(crate) pane: ActivePane,
    pub(crate) pane_path: String,
    pub(crate) item_path: String,
    pub(crate) listing_size: u64,
    pub(crate) listing_modified_bits: u64,
    pub(crate) listing_revision: u64,
}

impl InspectorChecksumScope {
    pub(crate) fn new(
        tab_id: String,
        pane: ActivePane,
        pane_path: String,
        item_path: String,
        listing_size: u64,
        listing_modified: f64,
        listing_revision: u64,
    ) -> Self {
        Self {
            tab_id,
            pane,
            pane_path,
            item_path,
            listing_size,
            listing_modified_bits: listing_modified.to_bits(),
            listing_revision,
        }
    }

    fn same_target(&self, other: &Self) -> bool {
        self.tab_id == other.tab_id
            && self.pane == other.pane
            && self.pane_path == other.pane_path
            && self.item_path == other.item_path
    }

    fn same_file_snapshot(&self, other: &Self) -> bool {
        self.same_target(other)
            && self.listing_size == other.listing_size
            && self.listing_modified_bits == other.listing_modified_bits
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct FileFingerprint {
    size: u64,
    modified_ns: Option<u128>,
    created_ns: Option<u128>,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(unix)]
    changed_seconds: i64,
    #[cfg(unix)]
    changed_nanoseconds: i64,
    #[cfg(windows)]
    identity: file_operations::MutationIdentity,
}

impl FileFingerprint {
    fn read(path: &str) -> Result<Self, String> {
        let path = Path::new(path);
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| format!("Could not inspect selected file: {error}"))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err("The selected item is no longer a regular file".into());
        }

        #[cfg(unix)]
        let (device, inode, changed_seconds, changed_nanoseconds) = {
            use std::os::unix::fs::MetadataExt;
            (
                metadata.dev(),
                metadata.ino(),
                metadata.ctime(),
                metadata.ctime_nsec(),
            )
        };

        #[cfg(windows)]
        let identity = iyeris_core::native_windows::capture_mutation_identity(path, &metadata)?;

        Ok(Self {
            size: metadata.len(),
            modified_ns: time_nanoseconds(metadata.modified().ok()),
            created_ns: time_nanoseconds(metadata.created().ok()),
            #[cfg(unix)]
            device,
            #[cfg(unix)]
            inode,
            #[cfg(unix)]
            changed_seconds,
            #[cfg(unix)]
            changed_nanoseconds,
            #[cfg(windows)]
            identity,
        })
    }
}

fn time_nanoseconds(value: Option<SystemTime>) -> Option<u128> {
    value?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_nanos())
}

async fn read_fingerprint_async(path: String) -> Result<FileFingerprint, String> {
    tokio::task::spawn_blocking(move || FileFingerprint::read(&path))
        .await
        .map_err(|error| format!("Checksum metadata worker failed: {error}"))?
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct AutomaticKey {
    scope: ChecksumTarget,
    file_version: u64,
    algorithm: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ChecksumTarget {
    tab_id: String,
    pane: ActivePane,
    pane_path: String,
    item_path: String,
}

impl From<&InspectorChecksumScope> for ChecksumTarget {
    fn from(scope: &InspectorChecksumScope) -> Self {
        Self {
            tab_id: scope.tab_id.clone(),
            pane: scope.pane,
            pane_path: scope.pane_path.clone(),
            item_path: scope.item_path.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RequestSource {
    Automatic,
    Manual,
}

struct ChecksumCompletion {
    generation: u64,
    scope: InspectorChecksumScope,
    before: Result<FileFingerprint, String>,
    after: Result<FileFingerprint, String>,
    operation_id: String,
    algorithm: String,
    source: RequestSource,
    result: Result<String, CoreError>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct FingerprintCheckKey {
    generation: u64,
    target: ChecksumTarget,
    listing_revision: u64,
}

struct FingerprintCompletion {
    key: FingerprintCheckKey,
    result: Result<FileFingerprint, String>,
}

struct CopyCompletion {
    generation: u64,
    scope: InspectorChecksumScope,
    operation_id: String,
    algorithm: String,
    checksum: String,
    result: Result<(), CoreError>,
}

enum Completion {
    Checksum(Box<ChecksumCompletion>),
    Copy(CopyCompletion),
    Fingerprint(FingerprintCompletion),
}

pub(crate) struct InspectorChecksumState {
    pub(crate) algorithm: String,
    pub(crate) result: Option<String>,
    pub(crate) status: String,
    pub(crate) loading: bool,
    pub(crate) outcome: Option<ChecksumOutcome>,
    pub(crate) cancel_requested: bool,
    pub(crate) copy_loading: bool,
    pub(crate) copy_status: String,
    pub(crate) fixture_clipboard: Option<String>,
    generation: u64,
    current_scope: Option<InspectorChecksumScope>,
    current_fingerprint: Option<FileFingerprint>,
    file_version: u64,
    fingerprint_check: Option<FingerprintCheckKey>,
    last_fingerprint_check_at: Option<Instant>,
    operation_id: Option<String>,
    operation_source: Option<RequestSource>,
    copy_operation_id: Option<String>,
    attempted_automatic: Option<AutomaticKey>,
    fixture_clipboard_only: bool,
    fixture_delay: Duration,
    automatic_requests: u64,
    manual_requests: u64,
    cancelled_requests: u64,
    stale_completions: u64,
    changed_file_invalidations: u64,
    audit_emitted: bool,
    last_window_focused: bool,
    sender: mpsc::Sender<Completion>,
    receiver: mpsc::Receiver<Completion>,
    waker: Option<Waker>,
}

impl InspectorChecksumState {
    pub(crate) fn new(default_algorithm: ChecksumAlgorithm, fixture_clipboard_only: bool) -> Self {
        let (sender, receiver) = mpsc::channel();
        let fixture_delay = fixture_checksum_delay(fixture_clipboard_only);
        Self {
            algorithm: controls::algorithm_id(default_algorithm).into(),
            result: None,
            status: String::new(),
            loading: false,
            outcome: None,
            cancel_requested: false,
            copy_loading: false,
            copy_status: String::new(),
            fixture_clipboard: None,
            generation: 0,
            current_scope: None,
            current_fingerprint: None,
            file_version: 0,
            fingerprint_check: None,
            last_fingerprint_check_at: None,
            operation_id: None,
            operation_source: None,
            copy_operation_id: None,
            attempted_automatic: None,
            fixture_clipboard_only,
            fixture_delay,
            automatic_requests: 0,
            manual_requests: 0,
            cancelled_requests: 0,
            stale_completions: 0,
            changed_file_invalidations: 0,
            audit_emitted: false,
            last_window_focused: false,
            sender,
            receiver,
            waker: None,
        }
    }

    pub(crate) fn operation_id(&self) -> Option<&str> {
        self.operation_id.as_deref()
    }

    pub(crate) fn sync(
        &mut self,
        scope: Option<InspectorChecksumScope>,
        auto_enabled: bool,
        window_focused: bool,
        waker: Option<Waker>,
    ) -> bool {
        self.waker = waker;
        self.last_window_focused = window_focused;
        let mut changed = self.sync_target(scope);
        if !auto_enabled {
            if self.operation_source == Some(RequestSource::Automatic) {
                self.invalidate_active_request();
                self.status = "Automatic checksum is disabled in Settings.".into();
                changed = true;
            }
            self.attempted_automatic = None;
            return changed;
        }

        if !window_focused {
            return changed;
        }

        let Some(scope) = self.current_scope.clone() else {
            return changed;
        };
        if scope.listing_size >= AUTOMATIC_CHECKSUM_MAX_BYTES {
            return changed;
        }

        let key = AutomaticKey {
            scope: ChecksumTarget::from(&scope),
            file_version: self.file_version,
            algorithm: self.algorithm.clone(),
        };
        if self.attempted_automatic.as_ref() != Some(&key) && !self.loading {
            self.attempted_automatic = Some(key);
            self.start_checksum(RequestSource::Automatic);
            changed = true;
        }
        changed
    }

    pub(crate) fn sync_target(&mut self, scope: Option<InspectorChecksumScope>) -> bool {
        if let (Some(current), Some(next)) = (&self.current_scope, &scope)
            && current.same_target(next)
        {
            let file_snapshot_changed = !current.same_file_snapshot(next);
            let listing_changed = current.listing_revision != next.listing_revision;
            self.current_scope = Some(next.clone());
            if file_snapshot_changed {
                self.mark_file_changed(
                    None,
                    None,
                    format!(
                        "{} has not been calculated.",
                        controls::algorithm_label(&self.algorithm)
                    ),
                );
                return true;
            }
            if listing_changed && self.current_fingerprint.is_some() {
                self.start_fingerprint_check(next.clone());
            }
            return false;
        }

        if self.current_scope == scope {
            return false;
        }

        self.invalidate_active_request();
        self.current_scope = scope;
        self.current_fingerprint = None;
        self.file_version = 0;
        self.fingerprint_check = None;
        self.last_fingerprint_check_at = None;
        self.attempted_automatic = None;
        self.clear_displayed_result();
        self.cancel_requested = false;
        self.status = self.current_scope.as_ref().map_or_else(String::new, |_| {
            format!(
                "{} has not been calculated.",
                controls::algorithm_label(&self.algorithm)
            )
        });
        true
    }

    pub(crate) fn set_waker(&mut self, waker: Option<Waker>) {
        self.waker = waker;
    }

    fn start_fingerprint_check(&mut self, scope: InspectorChecksumScope) {
        let key = FingerprintCheckKey {
            generation: self.generation,
            target: ChecksumTarget::from(&scope),
            listing_revision: scope.listing_revision,
        };
        if self.fingerprint_check.as_ref() == Some(&key) {
            return;
        }
        self.fingerprint_check = Some(key.clone());
        self.last_fingerprint_check_at = Some(Instant::now());
        let sender = self.sender.clone();
        let waker = self.waker.clone();
        tokio::spawn(async move {
            let result = read_fingerprint_async(scope.item_path.clone()).await;
            if let (Ok(()), Some(waker)) = (
                sender.send(Completion::Fingerprint(FingerprintCompletion {
                    key,
                    result,
                })),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn refresh_fingerprint_if_due(&mut self) -> bool {
        if self.result.is_none()
            || self.current_scope.is_none()
            || self.fingerprint_check.is_some()
            || self
                .last_fingerprint_check_at
                .is_some_and(|checked| checked.elapsed() < Duration::from_secs(2))
        {
            return false;
        }
        let Some(scope) = self.current_scope.clone() else {
            return false;
        };
        self.start_fingerprint_check(scope);
        true
    }

    fn clear_displayed_result(&mut self) {
        self.result = None;
        self.copy_status.clear();
        self.fixture_clipboard = None;
    }

    fn mark_file_changed(
        &mut self,
        fingerprint: Option<FileFingerprint>,
        error: Option<String>,
        status: String,
    ) {
        self.invalidate_active_request();
        self.file_version = self.file_version.wrapping_add(1);
        self.fingerprint_check = None;
        self.current_fingerprint = fingerprint;
        self.attempted_automatic = None;
        self.clear_displayed_result();
        self.cancel_requested = false;
        self.changed_file_invalidations = self.changed_file_invalidations.saturating_add(1);
        self.status = match error {
            Some(error) => format!("{status}: {error}"),
            None => status,
        };
    }

    pub(crate) fn select_algorithm(&mut self, algorithm: &str) -> bool {
        if !controls::is_supported_algorithm(algorithm) || self.algorithm == algorithm {
            return false;
        }
        self.invalidate_active_request();
        self.algorithm = algorithm.to_owned();
        self.result = None;
        self.copy_status.clear();
        self.fixture_clipboard = None;
        self.cancel_requested = false;
        self.attempted_automatic = None;
        self.status = if self.current_scope.is_some() {
            format!(
                "{} has not been calculated.",
                controls::algorithm_label(&self.algorithm)
            )
        } else {
            String::new()
        };
        true
    }

    pub(crate) fn calculate_manual(&mut self) -> bool {
        if self.loading {
            return false;
        }
        if self.current_scope.is_none() {
            return false;
        }
        self.start_checksum(RequestSource::Manual);
        true
    }

    fn start_checksum(&mut self, source: RequestSource) {
        if self.loading {
            return;
        }
        let Some(scope) = self.current_scope.clone() else {
            return;
        };

        let operation_id = crate::shell_windows::next_operation_id("inspector-checksum");
        let generation = self.generation;
        let algorithm = self.algorithm.clone();
        let label = controls::algorithm_label(&algorithm);
        self.operation_id = Some(operation_id.clone());
        self.operation_source = Some(source);
        self.loading = true;
        self.cancel_requested = false;
        self.result = None;
        self.copy_operation_id = None;
        self.copy_loading = false;
        self.copy_status.clear();
        self.fixture_clipboard = None;
        self.status = format!("Calculating {label}…");
        match source {
            RequestSource::Automatic => {
                self.automatic_requests = self.automatic_requests.saturating_add(1)
            }
            RequestSource::Manual => self.manual_requests = self.manual_requests.saturating_add(1),
        }
        if source == RequestSource::Manual && scope.listing_size < AUTOMATIC_CHECKSUM_MAX_BYTES {
            self.attempted_automatic = Some(AutomaticKey {
                scope: ChecksumTarget::from(&scope),
                file_version: self.file_version,
                algorithm: algorithm.clone(),
            });
        }

        let sender = self.sender.clone();
        let waker = self.waker.clone();
        let fixture_delay = self.fixture_delay;
        let fixture_clipboard_only = self.fixture_clipboard_only;
        tokio::spawn(async move {
            let before = read_fingerprint_async(scope.item_path.clone()).await;
            let (result, after) = match before.as_ref() {
                Ok(before)
                    if source == RequestSource::Automatic
                        && before.size >= AUTOMATIC_CHECKSUM_MAX_BYTES =>
                {
                    (
                        Err(CoreError::Message(
                            "Automatic checksums are limited to files smaller than 10 MiB".into(),
                        )),
                        Ok((*before).clone()),
                    )
                }
                Ok(_) => {
                    let result = file_operations::calculate_checksum(
                        scope.item_path.clone(),
                        operation_id.clone(),
                        vec![algorithm.clone()],
                        Arc::new(NullSink),
                    )
                    .await
                    .and_then(|value| {
                        value
                            .get(&algorithm)
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned)
                            .ok_or_else(|| {
                                CoreError::Message(format!("{label} result was missing"))
                            })
                    });

                    if fixture_clipboard_only && !fixture_delay.is_zero() {
                        let marker = json!({
                            "operation_id": operation_id,
                            "source": match source {
                                RequestSource::Automatic => "automatic",
                                RequestSource::Manual => "manual",
                            },
                            "algorithm": algorithm,
                            "path": scope.item_path,
                        });
                        eprintln!("[IYERIS_CHECKSUM_READ] {marker}");
                    }

                    if !fixture_delay.is_zero() {
                        tokio::time::sleep(fixture_delay).await;
                    }

                    let after = read_fingerprint_async(scope.item_path.clone()).await;
                    let result = match (&before, &after) {
                        (Ok(before), Ok(after)) if before != after => Err(CoreError::Message(
                            "The selected file changed while its checksum was calculated".into(),
                        )),
                        (_, Err(error)) => Err(CoreError::Message(error.clone())),
                        _ => result,
                    };
                    (result, after)
                }
                Err(error) => (
                    Err(CoreError::Message(error.to_string())),
                    Err(error.to_string()),
                ),
            };
            if let (Ok(()), Some(waker)) = (
                sender.send(Completion::Checksum(Box::new(ChecksumCompletion {
                    generation,
                    scope,
                    before,
                    after,
                    operation_id,
                    algorithm,
                    source,
                    result,
                }))),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn cancel(&mut self) -> bool {
        if !self.loading || self.cancel_requested {
            return false;
        }
        let operation_id = self.operation_id.clone();
        self.invalidate_active_request();
        self.cancel_requested = true;
        self.result = None;
        self.fixture_clipboard = None;
        self.copy_status.clear();
        self.status = format!(
            "Cancellation requested for {}.",
            controls::algorithm_label(&self.algorithm)
        );
        if let Some(operation_id) = operation_id {
            tokio::spawn(async move {
                let _ = file_operations::cancel_checksum_calculation(operation_id).await;
            });
        }
        true
    }

    pub(crate) fn copy_result(&mut self) -> bool {
        if self.loading || self.copy_loading {
            return false;
        }
        let (Some(scope), Some(checksum)) = (self.current_scope.clone(), self.result.clone())
        else {
            return false;
        };
        let algorithm = self.algorithm.clone();
        let label = controls::algorithm_label(&algorithm);

        if self.fixture_clipboard_only {
            self.fixture_clipboard = Some(checksum.clone());
            self.copy_status = format!("{label} copied to fixture clipboard: {checksum}");
            return true;
        }

        let operation_id = crate::shell_windows::next_operation_id("inspector-checksum-copy");
        let generation = self.generation;
        self.copy_operation_id = Some(operation_id.clone());
        self.copy_loading = true;
        self.copy_status = format!("Copying {label}…");
        let sender = self.sender.clone();
        let waker = self.waker.clone();
        tokio::spawn(async move {
            let result = file_operations::write_to_system_clipboard(checksum.clone()).await;
            if let (Ok(()), Some(waker)) = (
                sender.send(Completion::Copy(CopyCompletion {
                    generation,
                    scope,
                    operation_id,
                    algorithm,
                    checksum,
                    result,
                })),
                waker,
            ) {
                waker();
            }
        });
        true
    }

    pub(crate) fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(completion) = self.receiver.try_recv() {
            match completion {
                Completion::Checksum(completion)
                    if self.generation == completion.generation
                        && self
                            .current_scope
                            .as_ref()
                            .is_some_and(|scope| scope.same_file_snapshot(&completion.scope))
                        && self.operation_id.as_deref()
                            == Some(completion.operation_id.as_str())
                        && self.algorithm == completion.algorithm
                        && self.operation_source == Some(completion.source) =>
                {
                    self.loading = false;
                    self.cancel_requested = false;
                    self.operation_id = None;
                    self.operation_source = None;
                    let label = controls::algorithm_label(&completion.algorithm);
                    let result = match (&completion.before, &completion.after) {
                        (Ok(before), Ok(after)) => {
                            if before != after {
                                self.mark_file_changed(
                                    Some(after.clone()),
                                    None,
                                    "The selected file changed while its checksum was calculated."
                                        .into(),
                                );
                                self.outcome = Some(ChecksumOutcome {
                                    operation_id: completion.operation_id,
                                    result: Err(CoreError::Message(self.status.clone())),
                                });
                                changed = true;
                                continue;
                            }
                            if self
                                .current_fingerprint
                                .as_ref()
                                .is_some_and(|current| current != before)
                            {
                                self.file_version = self.file_version.wrapping_add(1);
                                self.changed_file_invalidations =
                                    self.changed_file_invalidations.saturating_add(1);
                                self.fingerprint_check = None;
                                self.clear_displayed_result();
                                self.attempted_automatic = None;
                            }
                            self.current_fingerprint = Some(after.clone());
                            match completion.result {
                                Ok(checksum) => {
                                    self.result = Some(checksum);
                                    self.status = format!("{label} calculated.");
                                    self.last_fingerprint_check_at = Some(Instant::now());
                                    if (completion.source == RequestSource::Automatic
                                        || self.current_scope.as_ref().is_some_and(|scope| {
                                            scope.listing_size < AUTOMATIC_CHECKSUM_MAX_BYTES
                                        }))
                                        && let Some(scope) = self.current_scope.as_ref()
                                    {
                                        self.attempted_automatic = Some(AutomaticKey {
                                            scope: ChecksumTarget::from(scope),
                                            file_version: self.file_version,
                                            algorithm: self.algorithm.clone(),
                                        });
                                    }
                                    Ok(())
                                }
                                Err(CoreError::Cancelled) => {
                                    self.status = format!("{label} calculation cancelled.");
                                    Err(CoreError::Cancelled)
                                }
                                Err(error) => {
                                    self.status = format!("{label} failed: {error}");
                                    Err(error)
                                }
                            }
                        }
                        (Err(error), _) | (_, Err(error)) => {
                            self.current_fingerprint = None;
                            match completion.result {
                                Err(CoreError::Cancelled) => {
                                    self.status = format!("{label} calculation cancelled.");
                                    Err(CoreError::Cancelled)
                                }
                                Err(error) => {
                                    self.status = format!("{label} failed: {error}");
                                    Err(error)
                                }
                                Ok(_) => {
                                    self.status = format!("{label} failed: {error}");
                                    Err(CoreError::Message(error.clone()))
                                }
                            }
                        }
                    };
                    self.outcome = Some(ChecksumOutcome {
                        operation_id: completion.operation_id,
                        result,
                    });
                    changed = true;
                }
                Completion::Copy(completion)
                    if self.generation == completion.generation
                        && self
                            .current_scope
                            .as_ref()
                            .is_some_and(|scope| scope.same_file_snapshot(&completion.scope))
                        && self.copy_operation_id.as_deref()
                            == Some(completion.operation_id.as_str())
                        && self.algorithm == completion.algorithm
                        && self.result.as_deref() == Some(completion.checksum.as_str()) =>
                {
                    self.copy_loading = false;
                    self.copy_operation_id = None;
                    let label = controls::algorithm_label(&completion.algorithm);
                    self.copy_status = match completion.result {
                        Ok(()) => format!("{label} copied to system clipboard."),
                        Err(error) => format!("Copying {label} failed: {error}"),
                    };
                    changed = true;
                }
                Completion::Fingerprint(completion)
                    if self.fingerprint_check.as_ref() == Some(&completion.key)
                        && self.generation == completion.key.generation
                        && self.current_scope.as_ref().is_some_and(|scope| {
                            ChecksumTarget::from(scope) == completion.key.target
                                && scope.listing_revision == completion.key.listing_revision
                        }) =>
                {
                    self.fingerprint_check = None;
                    self.last_fingerprint_check_at = Some(Instant::now());
                    match completion.result {
                        Ok(fingerprint)
                            if self
                                .current_fingerprint
                                .as_ref()
                                .is_some_and(|current| current != &fingerprint) =>
                        {
                            self.mark_file_changed(
                                Some(fingerprint),
                                None,
                                format!(
                                    "{} has not been calculated.",
                                    controls::algorithm_label(&self.algorithm)
                                ),
                            );
                        }
                        Ok(fingerprint) => {
                            self.current_fingerprint = Some(fingerprint);
                        }
                        Err(error) => {
                            self.mark_file_changed(
                                None,
                                Some(error.clone()),
                                "Selected file unavailable".into(),
                            );
                        }
                    }
                    changed = true;
                }
                Completion::Checksum(_) | Completion::Copy(_) | Completion::Fingerprint(_) => {
                    self.stale_completions = self.stale_completions.saturating_add(1);
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn close(&mut self) {
        self.sync_target(None);
        self.cancel_requested = false;
        self.status.clear();
        self.copy_status.clear();
        self.fixture_clipboard = None;
    }

    fn invalidate_active_request(&mut self) {
        if let Some(operation_id) = self.operation_id.take() {
            self.cancelled_requests = self.cancelled_requests.saturating_add(1);
            tokio::spawn(async move {
                let _ = file_operations::cancel_checksum_calculation(operation_id).await;
            });
        }
        self.generation = self.generation.wrapping_add(1);
        self.loading = false;
        self.operation_source = None;
        self.copy_operation_id = None;
        self.copy_loading = false;
        self.fingerprint_check = None;
    }

    pub(crate) fn audit_summary(&self, window_focused: bool) -> serde_json::Value {
        json!({
            "automatic_requests": self.automatic_requests,
            "manual_requests": self.manual_requests,
            "cancelled_requests": self.cancelled_requests,
            "stale_completions": self.stale_completions,
            "changed_file_invalidations": self.changed_file_invalidations,
            "algorithm": self.algorithm,
            "status": self.status,
            "has_result": self.result.is_some(),
            "result": self.result,
            "copy_status": self.copy_status,
            "fixture_clipboard": self.fixture_clipboard,
            "fixture_delay_ms": self.fixture_delay.as_millis(),
            "window_focused": window_focused,
            "scope_active": self.current_scope.is_some(),
            "scope_path": self.current_scope.as_ref().map(|scope| scope.item_path.as_str()),
        })
    }

    pub(crate) fn take_audit_summary(&mut self, window_focused: bool) -> Option<serde_json::Value> {
        if self.audit_emitted {
            return None;
        }
        self.audit_emitted = true;
        Some(self.audit_summary(window_focused))
    }
}

impl Drop for InspectorChecksumState {
    fn drop(&mut self) {
        if self.fixture_clipboard_only
            && let Some(summary) = self.take_audit_summary(self.last_window_focused)
        {
            eprintln!("[IYERIS_CHECKSUM_AUDIT] {summary}");
        }
    }
}

pub(crate) fn fixture_checksum_delay(fixture_clipboard_only: bool) -> Duration {
    if !fixture_clipboard_only {
        return Duration::ZERO;
    }
    std::env::var(FIXTURE_CHECKSUM_DELAY_ENV)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .map(|milliseconds| milliseconds.min(MAX_FIXTURE_CHECKSUM_DELAY_MS))
        .map(Duration::from_millis)
        .unwrap_or(Duration::ZERO)
}
