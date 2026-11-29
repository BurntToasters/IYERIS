//! Duplicate scans and actions belong to the active browser tab and folder.
//!
//! Failure modes and guards:
//! - Invalid/negative sizes overwrite results, empty is rejected, or fractions round up: validate
//!   before mutation, treat empty as zero, and floor MiB to bytes; fixtures check exact cutoffs.
//! - Reopen inherits browser hidden settings or loses scope: keep per-window options, reset drafts
//!   from applied values, and default to 1 MiB with hidden files off; fixtures cover reopen.
//! - Stale path/tab/options completions publish results, or reports misstate scope: capture exact
//!   options and generation in requests; use window-scoped cancellation and check reports.
//! - Equal-size, different-content files group together or scans mutate files: compare full hashes
//!   and have fixtures snapshot the scanned tree.
//! - Selection leaks, reports include unselected groups, or fixture export writes host clipboard:
//!   reset selection with results, snapshot reports, and store fixture output.
//! - Cancel moves files or the keeper becomes a candidate: require confirmation and move only paths
//!   after index zero.
//! - Keeper/candidate removal, replacement, symlink, or root escape passes validation: snapshot
//!   identities, preflight all paths, and recheck before every Trash call.
//! - Later candidates proceed after keeper changes, or partial outcomes are hidden: gate every
//!   candidate, remove only successful paths, and report counts and failures.
//! - Fixture Trash escapes its root or reaches the host: restrict moves to checked fixture Trash;
//!   never permanently delete.
//! - Navigation/rescan applies stale action results to a new selection: tag actions with the scan
//!   generation and refresh affected folders.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
#[cfg(not(any(unix, windows)))]
use std::time::SystemTime;

use iyeris_core::CoreError;
use iyeris_core::file_operations::{self, DuplicateGroup};
use iyeris_core::seams::{EventSink, NullSink};
use rune::{TextEdit, Waker};

static FIXTURE_DUPLICATE_TRASH_SEQUENCE: AtomicU64 = AtomicU64::new(0);
static DUPLICATE_CHECKSUM_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy)]
pub(crate) enum DuplicateRow {
    Group(usize),
    Item(usize, usize),
}

#[derive(Clone)]
struct ScanRequest {
    generation: u64,
    path: String,
    tab_id: String,
    minimum_size_bytes: u64,
    include_hidden: bool,
    root_identity: Option<DirectoryIdentity>,
}

struct ScanCompletion {
    request: ScanRequest,
    result: DuplicateScanResult,
}

struct PreparedDuplicateResult {
    groups: Vec<DuplicateGroup>,
    group_identities: Vec<HashMap<String, FileIdentity>>,
    partial: bool,
    root_identity: DirectoryIdentity,
}

enum DuplicateScanResult {
    Ready(PreparedDuplicateResult),
    Stale,
    Error(CoreError),
}

#[derive(Clone)]
struct DuplicateTrashGroup {
    size: u64,
    hash: String,
    paths: Vec<String>,
    identities: HashMap<String, FileIdentity>,
}

#[derive(Clone)]
pub(crate) enum DuplicateTrashBackend {
    System,
    Fixture { root: PathBuf },
}

#[derive(Clone)]
struct DuplicateTrashRequest {
    generation: u64,
    root_path: String,
    root_identity: DirectoryIdentity,
    groups: Vec<DuplicateTrashGroup>,
    backend: DuplicateTrashBackend,
}

struct DuplicateTrashCompletion {
    generation: u64,
    fixture_trash: bool,
    trashed: Vec<String>,
    failed: Vec<(String, String)>,
    aborted: Option<String>,
}

enum DuplicateActionCompletion {
    Clipboard {
        generation: u64,
        report: String,
        result: Result<(), String>,
    },
    Trash(DuplicateTrashCompletion),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileIdentity {
    size: u64,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(unix)]
    mode: u32,
    #[cfg(unix)]
    changed_seconds: i64,
    #[cfg(unix)]
    changed_nanoseconds: i64,
    #[cfg(windows)]
    created: u64,
    #[cfg(windows)]
    modified: u64,
    #[cfg(windows)]
    attributes: u32,
    #[cfg(not(any(unix, windows)))]
    created: Option<SystemTime>,
    #[cfg(not(any(unix, windows)))]
    modified: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DirectoryIdentity {
    canonical_path: PathBuf,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(windows)]
    created: u64,
    #[cfg(not(any(unix, windows)))]
    created: Option<SystemTime>,
}

pub(crate) struct DuplicateFinderState {
    pub(crate) open: bool,
    pub(crate) loading: bool,
    pub(crate) groups: Vec<DuplicateGroup>,
    pub(crate) selected_group_indices: HashSet<usize>,
    pub(crate) rows: Vec<DuplicateRow>,
    pub(crate) status: String,
    pub(crate) error: Option<String>,
    pub(crate) partial: bool,
    pub(crate) cancel_requested: bool,
    pub(crate) trash_confirmation_open: bool,
    pub(crate) trash_busy: bool,
    pub(crate) clipboard_busy: bool,
    pub(crate) last_report: Option<String>,
    pub(crate) minimum_size_mb_input: TextEdit,
    pub(crate) include_hidden_input: bool,
    pub(crate) applied_minimum_size_mb: String,
    pub(crate) applied_minimum_size_bytes: u64,
    pub(crate) applied_include_hidden: bool,
    generation: u64,
    owner_path: String,
    owner_tab_id: String,
    window_label: String,
    root_identity: Option<DirectoryIdentity>,
    group_identities: Vec<HashMap<String, FileIdentity>>,
    pending_trash: Option<DuplicateTrashRequest>,
    refresh_paths: Vec<String>,
    active: Option<ScanRequest>,
    pending: Option<ScanRequest>,
    sender: mpsc::Sender<ScanCompletion>,
    receiver: mpsc::Receiver<ScanCompletion>,
    action_sender: mpsc::Sender<DuplicateActionCompletion>,
    action_receiver: mpsc::Receiver<DuplicateActionCompletion>,
    waker: Option<Waker>,
}

impl DuplicateFinderState {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        let (action_sender, action_receiver) = mpsc::channel();
        Self {
            open: false,
            loading: false,
            groups: Vec::new(),
            selected_group_indices: HashSet::new(),
            rows: Vec::new(),
            status: String::new(),
            error: None,
            partial: false,
            cancel_requested: false,
            trash_confirmation_open: false,
            trash_busy: false,
            last_report: None,
            minimum_size_mb_input: TextEdit::new("1"),
            include_hidden_input: false,
            applied_minimum_size_mb: "1".into(),
            applied_minimum_size_bytes: 1024 * 1024,
            applied_include_hidden: false,
            generation: 0,
            owner_path: String::new(),
            owner_tab_id: String::new(),
            window_label: String::new(),
            root_identity: None,
            group_identities: Vec::new(),
            pending_trash: None,
            clipboard_busy: false,
            refresh_paths: Vec::new(),
            active: None,
            pending: None,
            sender,
            receiver,
            action_sender,
            action_receiver,
            waker: None,
        }
    }

    pub(crate) fn open_for(
        &mut self,
        path: String,
        tab_id: String,
        window_label: String,
        waker: Option<Waker>,
    ) {
        self.open = true;
        self.window_label = window_label;
        self.waker = waker;
        self.reset_drafts_to_applied_scope();
        self.request_scan(
            path,
            tab_id,
            self.applied_minimum_size_mb.clone(),
            self.applied_minimum_size_bytes,
            self.applied_include_hidden,
        );
    }

    pub(crate) fn rescan(&mut self, path: String, tab_id: String, waker: Option<Waker>) {
        self.waker = waker;
        if !self.open || self.action_busy() {
            return;
        }
        let input = self.minimum_size_mb_input.text.trim();
        let minimum_size_mb = if input.is_empty() {
            "0".to_owned()
        } else {
            input.to_owned()
        };
        let minimum_size_bytes = match parse_minimum_size_bytes(&minimum_size_mb) {
            Ok(bytes) => bytes,
            Err(()) => {
                self.error = Some(
                    "Enter a valid nonnegative minimum size in MiB, or leave it empty for no minimum."
                        .into(),
                );
                self.status = "Duplicate scan was not started.".into();
                return;
            }
        };
        self.request_scan(
            path,
            tab_id,
            minimum_size_mb,
            minimum_size_bytes,
            self.include_hidden_input,
        );
    }

    pub(crate) fn toggle_include_hidden_draft(&mut self) {
        if self.open && !self.action_busy() {
            self.include_hidden_input = !self.include_hidden_input;
        }
    }

    pub(crate) fn cancel(&mut self) {
        self.pending = None;
        if self.active.is_some() {
            self.request_cancel();
        }
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.reset_drafts_to_applied_scope();
        self.generation = self.generation.wrapping_add(1);
        self.groups.clear();
        self.selected_group_indices.clear();
        self.group_identities.clear();
        self.rows.clear();
        self.error = None;
        self.partial = false;
        self.status.clear();
        self.last_report = None;
        self.trash_confirmation_open = false;
        self.pending_trash = None;
        self.pending = None;
        if self.active.is_some() {
            self.request_cancel();
        } else {
            self.loading = false;
            self.cancel_requested = false;
        }
    }

    pub(crate) fn poll(&mut self, current_path: &str, current_tab_id: &str) -> bool {
        if self.open && (self.owner_path != current_path || self.owner_tab_id != current_tab_id) {
            self.close();
            return true;
        }

        let mut changed = false;
        while let Ok(completion) = self.receiver.try_recv() {
            let matches_active = self.active.as_ref().is_some_and(|active| {
                active.generation == completion.request.generation
                    && active.path == completion.request.path
                    && active.tab_id == completion.request.tab_id
                    && active.minimum_size_bytes == completion.request.minimum_size_bytes
                    && active.include_hidden == completion.request.include_hidden
            });
            if !matches_active {
                continue;
            }

            self.active = None;
            self.loading = false;
            self.cancel_requested = false;
            let is_current = self.open
                && self.pending.is_none()
                && completion.request.generation == self.generation
                && completion.request.path == current_path
                && completion.request.tab_id == current_tab_id
                && completion.request.minimum_size_bytes == self.applied_minimum_size_bytes
                && completion.request.include_hidden == self.applied_include_hidden;
            if is_current {
                self.apply_result(completion.result);
                changed = true;
            }

            if let Some(request) = self.pending.take()
                && self.open
                && request.generation == self.generation
            {
                self.start_scan(request);
                changed = true;
            }
        }
        while let Ok(completion) = self.action_receiver.try_recv() {
            match completion {
                DuplicateActionCompletion::Clipboard {
                    generation,
                    report,
                    result,
                } => {
                    if generation != self.generation {
                        self.clipboard_busy = false;
                        changed = true;
                        continue;
                    }
                    self.clipboard_busy = false;
                    match result {
                        Ok(()) => {
                            self.last_report = Some(report);
                            self.error = None;
                            self.status = "Duplicate report copied to clipboard.".into();
                        }
                        Err(error) => {
                            self.error = Some(error.clone());
                            self.status = "Could not copy duplicate report to clipboard.".into();
                        }
                    }
                    changed = true;
                }
                DuplicateActionCompletion::Trash(completion) => {
                    self.refresh_paths
                        .extend(completion.trashed.iter().filter_map(|path| {
                            Path::new(path)
                                .parent()
                                .map(|parent| parent.to_string_lossy().into_owned())
                        }));
                    self.refresh_paths.sort();
                    self.refresh_paths.dedup();

                    self.trash_busy = false;
                    if completion.generation != self.generation {
                        changed = true;
                        continue;
                    }
                    self.pending_trash = None;
                    self.trash_confirmation_open = false;
                    let had_selection = !self.selected_group_indices.is_empty();
                    self.selected_group_indices.clear();
                    if !completion.trashed.is_empty() {
                        self.remove_trashed_paths(&completion.trashed);
                    } else if had_selection {
                        self.generation = self.generation.wrapping_add(1);
                    }
                    self.error = completion.aborted.clone().or_else(|| {
                        (!completion.failed.is_empty()).then(|| {
                            completion
                                .failed
                                .iter()
                                .map(|(path, error)| format!("{path}: {error}"))
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                    });
                    if let Some(error) = completion.aborted {
                        self.status =
                            if error == "Item changed since scan; run the duplicate scan again" {
                                "No files moved to Trash; run the duplicate scan again.".into()
                            } else {
                                "No files moved to Trash.".into()
                            };
                    } else if completion.failed.is_empty() {
                        let destination = if completion.fixture_trash {
                            "fixture Trash"
                        } else {
                            "Trash"
                        };
                        self.status = format!(
                            "{} duplicate file(s) moved to {destination}.",
                            completion.trashed.len()
                        );
                    } else {
                        let destination = if completion.fixture_trash {
                            "fixture Trash"
                        } else {
                            "Trash"
                        };
                        self.status = format!(
                            "Moved {} duplicate file(s) to {destination}; {} failed.",
                            completion.trashed.len(),
                            completion.failed.len()
                        );
                    }
                    self.rebuild_rows();
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn take_refresh_paths(&mut self) -> Vec<String> {
        std::mem::take(&mut self.refresh_paths)
    }

    pub(crate) fn selected_duplicate_file_count(&self) -> usize {
        self.selected_groups()
            .iter()
            .map(|(_, group)| group.paths.len().saturating_sub(1))
            .sum()
    }

    pub(crate) fn selected_reclaimable_bytes(&self) -> u64 {
        self.selected_groups()
            .iter()
            .map(|(_, group)| {
                group
                    .size
                    .saturating_mul(group.paths.len().saturating_sub(1) as u64)
            })
            .fold(0, u64::saturating_add)
    }

    pub(crate) fn trash_confirmation_message(&self) -> Option<String> {
        let request = self.pending_trash.as_ref()?;
        let count = request
            .groups
            .iter()
            .map(|group| group.paths.len().saturating_sub(1))
            .sum::<usize>();
        let bytes = request
            .groups
            .iter()
            .map(|group| {
                group
                    .size
                    .saturating_mul(group.paths.len().saturating_sub(1) as u64)
            })
            .fold(0, u64::saturating_add);
        let destination = if matches!(&request.backend, DuplicateTrashBackend::Fixture { .. }) {
            "fixture Trash"
        } else if cfg!(target_os = "windows") {
            "Recycle Bin"
        } else {
            "Trash"
        };
        Some(format!(
            "Move {count} duplicate file(s) to {destination}? Potential reclaim: {}",
            crate::model::human_size(bytes)
        ))
    }

    pub(crate) fn action_busy(&self) -> bool {
        self.loading || self.trash_busy || self.trash_confirmation_open || self.clipboard_busy
    }

    pub(crate) fn toggle_group_selection(&mut self, index: usize) {
        if self.action_busy() || index >= self.groups.len() {
            return;
        }
        if !self.selected_group_indices.remove(&index) {
            self.selected_group_indices.insert(index);
        }
        self.generation = self.generation.wrapping_add(1);
        self.error = None;
    }

    pub(crate) fn select_all_groups(&mut self) {
        if self.action_busy() {
            return;
        }
        let selected = (0..self.groups.len()).collect();
        if self.selected_group_indices != selected {
            self.selected_group_indices = selected;
            self.generation = self.generation.wrapping_add(1);
        }
        self.error = None;
    }

    pub(crate) fn clear_group_selection(&mut self) {
        if self.action_busy() {
            return;
        }
        if !self.selected_group_indices.is_empty() {
            self.selected_group_indices.clear();
            self.generation = self.generation.wrapping_add(1);
        }
        self.error = None;
    }

    pub(crate) fn copy_duplicate_report(&mut self, fixture_clipboard_only: bool) {
        if self.action_busy() {
            return;
        }
        let selected = self.selected_groups();
        if selected.is_empty() {
            self.error = None;
            self.status = "Select at least one duplicate group to copy a report.".into();
            return;
        }

        let report = self.build_report(&selected);
        self.last_report = None;
        self.error = None;
        if fixture_clipboard_only {
            self.last_report = Some(report);
            self.status = "Duplicate report copied to fixture clipboard.".into();
            return;
        }

        self.clipboard_busy = true;
        self.status = "Copying duplicate report to clipboard…".into();
        let generation = self.generation;
        let sender = self.action_sender.clone();
        let waker = self.waker.clone();
        tokio::spawn(async move {
            let result = file_operations::write_to_system_clipboard(report.clone())
                .await
                .map_err(|error| error.to_string());
            if let (Ok(()), Some(waker)) = (
                sender.send(DuplicateActionCompletion::Clipboard {
                    generation,
                    report,
                    result,
                }),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn begin_trash_selected_duplicates(&mut self, backend: DuplicateTrashBackend) {
        if self.action_busy() {
            return;
        }
        let selected = self.selected_groups();
        let candidate_count = selected
            .iter()
            .map(|(_, group)| group.paths.len().saturating_sub(1))
            .sum::<usize>();
        if candidate_count == 0 {
            self.error = None;
            self.status = "Select duplicate groups with candidates to move to Trash.".into();
            return;
        }
        let Some(root_identity) = self.root_identity.clone() else {
            self.error = Some("The scanned folder changed; run the duplicate scan again".into());
            self.status = "Cannot confirm Trash for a stale scan.".into();
            return;
        };

        let mut groups = Vec::with_capacity(selected.len());
        for (index, group) in selected {
            let Some(identities) = self.group_identities.get(index) else {
                self.error = Some("Item changed since scan; run the duplicate scan again".into());
                self.status = "Cannot confirm Trash for a stale scan.".into();
                return;
            };
            let paths = group.paths.clone();
            let Some(captured_identities) = paths
                .iter()
                .map(|path| {
                    identities
                        .get(path)
                        .cloned()
                        .map(|identity| (path.clone(), identity))
                })
                .collect::<Option<HashMap<_, _>>>()
            else {
                self.error = Some("Item changed since scan; run the duplicate scan again".into());
                self.status = "Cannot confirm Trash for a stale scan.".into();
                return;
            };
            groups.push(DuplicateTrashGroup {
                size: group.size,
                hash: group.hash.clone(),
                paths,
                identities: captured_identities,
            });
        }

        self.pending_trash = Some(DuplicateTrashRequest {
            generation: self.generation,
            root_path: self.owner_path.clone(),
            root_identity,
            groups,
            backend,
        });
        self.trash_confirmation_open = true;
        self.error = None;
        self.status = format!(
            "Review {candidate_count} selected duplicate file(s) before moving them to Trash."
        );
    }

    pub(crate) fn confirm_trash_selected_duplicates(&mut self) {
        if !self.trash_confirmation_open || self.trash_busy {
            return;
        }
        let Some(request) = self.pending_trash.take() else {
            self.trash_confirmation_open = false;
            self.error = Some("The duplicate Trash request is no longer available".into());
            self.status = "Duplicate Trash was not started.".into();
            return;
        };
        self.trash_confirmation_open = false;
        if request.generation != self.generation
            || request.root_path != self.owner_path
            || self
                .root_identity
                .as_ref()
                .is_none_or(|identity| *identity != request.root_identity)
        {
            self.error = Some("Item changed since scan; run the duplicate scan again".into());
            self.status = "No files moved to Trash; run the duplicate scan again.".into();
            return;
        }

        self.trash_busy = true;
        self.error = None;
        self.status = "Checking selected duplicate files before moving them to Trash…".into();
        let sender = self.action_sender.clone();
        let waker = self.waker.clone();
        tokio::spawn(async move {
            let completion = execute_trash_request(request).await;
            if let (Ok(()), Some(waker)) = (
                sender.send(DuplicateActionCompletion::Trash(completion)),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn cancel_trash_selected_duplicates(&mut self) {
        if !self.trash_confirmation_open {
            return;
        }
        self.pending_trash = None;
        self.trash_confirmation_open = false;
        self.error = None;
        self.status = "Duplicate Trash cancelled; no files moved.".into();
    }

    pub(crate) fn file_count(&self) -> usize {
        self.groups
            .iter()
            .map(|group| group.paths.len())
            .fold(0usize, usize::saturating_add)
    }

    pub(crate) fn version(&self) -> u64 {
        self.generation
    }

    fn selected_groups(&self) -> Vec<(usize, &DuplicateGroup)> {
        self.groups
            .iter()
            .enumerate()
            .filter(|(index, _)| self.selected_group_indices.contains(index))
            .collect()
    }

    fn build_report(&self, selected_groups: &[(usize, &DuplicateGroup)]) -> String {
        let duplicate_file_count = selected_groups
            .iter()
            .map(|(_, group)| group.paths.len().saturating_sub(1))
            .sum::<usize>();
        let reclaimable_bytes = selected_groups
            .iter()
            .map(|(_, group)| {
                group
                    .size
                    .saturating_mul(group.paths.len().saturating_sub(1) as u64)
            })
            .fold(0, u64::saturating_add);
        let mut lines = vec![
            format!("Duplicate scan root: {}", self.owner_path),
            format!(
                "Minimum file size: {} MiB ({} bytes)",
                self.applied_minimum_size_mb, self.applied_minimum_size_bytes
            ),
            format!(
                "Include hidden files: {}",
                if self.applied_include_hidden {
                    "yes"
                } else {
                    "no"
                }
            ),
            format!("Selected groups: {}", selected_groups.len()),
            format!("Selected duplicate files: {duplicate_file_count}"),
            format!(
                "Potential space savings: {}",
                crate::model::human_size(reclaimable_bytes)
            ),
            String::new(),
        ];

        for (selected_index, (_, group)) in selected_groups.iter().enumerate() {
            let reclaimable = group
                .size
                .saturating_mul(group.paths.len().saturating_sub(1) as u64);
            lines.push(format!(
                "Group {}: {} files × {} each (reclaim {})",
                selected_index + 1,
                group.paths.len(),
                crate::model::human_size(group.size),
                crate::model::human_size(reclaimable)
            ));
            for (path_index, path) in group.paths.iter().enumerate() {
                lines.push(format!(
                    "  {}{}",
                    if path_index == 0 {
                        "[keep] "
                    } else {
                        "[dup]  "
                    },
                    path
                ));
            }
            lines.push(String::new());
        }
        lines.join("\n")
    }

    fn remove_trashed_paths(&mut self, trashed: &[String]) {
        let removed = trashed.iter().collect::<HashSet<_>>();
        let old_groups = std::mem::take(&mut self.groups);
        let old_identities = std::mem::take(&mut self.group_identities);
        for (mut group, mut identities) in old_groups.into_iter().zip(old_identities) {
            let retained = group
                .paths
                .iter()
                .enumerate()
                .filter(|(index, path)| *index == 0 || !removed.contains(path))
                .map(|(_, path)| path.clone())
                .collect::<Vec<_>>();
            group.paths = retained;
            identities.retain(|path, _| group.paths.contains(path));
            if group.paths.len() > 1 {
                self.groups.push(group);
                self.group_identities.push(identities);
            }
        }
        self.selected_group_indices.clear();
        self.generation = self.generation.wrapping_add(1);
    }

    fn rebuild_rows(&mut self) {
        self.rows.clear();
        for (group_index, group) in self.groups.iter().enumerate() {
            self.rows.push(DuplicateRow::Group(group_index));
            self.rows.extend(
                (0..group.paths.len())
                    .map(|path_index| DuplicateRow::Item(group_index, path_index)),
            );
        }
    }

    fn set_stale_scan_error(&mut self) {
        self.groups.clear();
        self.selected_group_indices.clear();
        self.group_identities.clear();
        self.rows.clear();
        self.error = Some("The scanned folder changed; run the duplicate scan again".into());
        self.status = "Duplicate scan results are stale.".into();
    }

    fn reset_drafts_to_applied_scope(&mut self) {
        self.minimum_size_mb_input = TextEdit::new(self.applied_minimum_size_mb.clone());
        self.include_hidden_input = self.applied_include_hidden;
    }

    fn request_scan(
        &mut self,
        path: String,
        tab_id: String,
        minimum_size_mb: String,
        minimum_size_bytes: u64,
        include_hidden: bool,
    ) {
        self.generation = self.generation.wrapping_add(1);
        self.owner_path = path.clone();
        self.owner_tab_id = tab_id.clone();
        self.applied_minimum_size_mb = minimum_size_mb;
        self.applied_minimum_size_bytes = minimum_size_bytes;
        self.applied_include_hidden = include_hidden;
        self.reset_drafts_to_applied_scope();
        self.root_identity = capture_directory_identity(&path).ok();
        self.groups.clear();
        self.selected_group_indices.clear();
        self.group_identities.clear();
        self.rows.clear();
        self.error = None;
        self.partial = false;
        self.last_report = None;
        self.pending_trash = None;
        self.trash_confirmation_open = false;
        self.status = "Preparing duplicate scan…".into();
        let request = ScanRequest {
            generation: self.generation,
            path,
            tab_id,
            minimum_size_bytes,
            include_hidden,
            root_identity: self.root_identity.clone(),
        };
        if self.active.is_some() {
            self.pending = Some(request);
            self.loading = true;
            self.status = "Stopping the previous scan before rescanning…".into();
            self.request_cancel();
        } else {
            self.start_scan(request);
        }
    }

    fn start_scan(&mut self, request: ScanRequest) {
        self.loading = true;
        self.cancel_requested = false;
        self.status = format!(
            "Scanning {} with a {} MiB minimum ({} bytes); hidden files {}…",
            request.path,
            self.applied_minimum_size_mb,
            request.minimum_size_bytes,
            if request.include_hidden {
                "included"
            } else {
                "excluded"
            }
        );
        self.error = None;
        self.active = Some(request.clone());
        let sender = self.sender.clone();
        let waker = self.waker.clone();
        let window_label = self.window_label.clone();
        tokio::spawn(async move {
            let result = file_operations::find_duplicate_files(
                window_label,
                request.path.clone(),
                Some(request.minimum_size_bytes),
                Some(request.include_hidden),
            )
            .await;
            let result = match result {
                Ok(result) => {
                    let root_path = request.path.clone();
                    let expected_root = request.root_identity.clone();
                    match tokio::task::spawn_blocking(move || {
                        prepare_duplicate_result(&root_path, expected_root, result)
                    })
                    .await
                    {
                        Ok(result) => result,
                        Err(error) => DuplicateScanResult::Error(CoreError::Message(format!(
                            "Duplicate scan result preparation failed: {error}"
                        ))),
                    }
                }
                Err(error) => DuplicateScanResult::Error(error),
            };
            if let (Ok(()), Some(waker)) = (sender.send(ScanCompletion { request, result }), waker)
            {
                waker();
            }
        });
    }

    fn request_cancel(&mut self) {
        if self.active.is_none() || self.cancel_requested {
            return;
        }
        self.cancel_requested = true;
        if self.open {
            self.status = "Cancellation requested…".into();
        }
        let window_label = self.window_label.clone();
        tokio::spawn(async move {
            let _ =
                file_operations::cancel_file_operation("duplicate-scan".into(), window_label).await;
        });
    }

    fn apply_result(&mut self, result: DuplicateScanResult) {
        match result {
            DuplicateScanResult::Ready(result) => {
                self.groups = result.groups;
                self.group_identities = result.group_identities;
                self.root_identity = Some(result.root_identity);
                self.selected_group_indices = (0..self.groups.len()).collect();
                self.rebuild_rows();
                self.partial = result.partial;
                let file_count = self.file_count();
                let group_count = self.groups.len();
                let group_label = if group_count == 1 { "group" } else { "groups" };
                self.status = if self.groups.is_empty() {
                    if self.partial {
                        self.scan_complete_status(
                            "No duplicates found in the scanned portion of this folder.",
                        )
                    } else {
                        self.scan_complete_status("No duplicate files found in this folder.")
                    }
                } else if self.partial {
                    self.scan_complete_status(&format!(
                        "Partial scan: {group_count} {group_label}, {file_count} files."
                    ))
                } else {
                    self.scan_complete_status(&format!(
                        "Scan complete: {group_count} {group_label}, {file_count} files."
                    ))
                };
                self.error = None;
            }
            DuplicateScanResult::Stale => self.set_stale_scan_error(),
            DuplicateScanResult::Error(CoreError::Message(message))
                if message == "Duplicate scan cancelled" =>
            {
                self.groups.clear();
                self.selected_group_indices.clear();
                self.group_identities.clear();
                self.rows.clear();
                self.status = "Duplicate scan cancelled.".into();
                self.error = None;
            }
            DuplicateScanResult::Error(error) => {
                self.groups.clear();
                self.selected_group_indices.clear();
                self.group_identities.clear();
                self.rows.clear();
                self.status = "Duplicate scan failed.".into();
                self.error = Some(error.to_string());
            }
        }
    }

    fn scan_complete_status(&self, result: &str) -> String {
        format!(
            "{result} Scope: minimum {} MiB ({} bytes); hidden files {}.",
            self.applied_minimum_size_mb,
            self.applied_minimum_size_bytes,
            if self.applied_include_hidden {
                "included"
            } else {
                "excluded"
            }
        )
    }
}

fn parse_minimum_size_bytes(input: &str) -> Result<u64, ()> {
    if input.trim().is_empty() {
        return Ok(0);
    }
    let minimum_size_mb = input.trim().parse::<f64>().map_err(|_| ())?;
    if !minimum_size_mb.is_finite() || minimum_size_mb < 0.0 {
        return Err(());
    }
    let minimum_size_bytes = (minimum_size_mb * (1024 * 1024) as f64).floor();
    if !minimum_size_bytes.is_finite() || minimum_size_bytes >= u64::MAX as f64 {
        return Ok(u64::MAX);
    }
    Ok(minimum_size_bytes as u64)
}

const STALE_DUPLICATE_ERROR: &str = "Item changed since scan; run the duplicate scan again";

fn prepare_duplicate_result(
    root_path: &str,
    expected_root: Option<DirectoryIdentity>,
    result: file_operations::DuplicateFindResult,
) -> DuplicateScanResult {
    let Some(root_identity) = expected_root else {
        return DuplicateScanResult::Stale;
    };
    if !directory_identity_matches(root_path, &root_identity) {
        return DuplicateScanResult::Stale;
    }

    let mut groups = Vec::with_capacity(result.groups.len());
    let mut group_identities = Vec::with_capacity(result.groups.len());
    for group in result.groups {
        let mut identities = HashMap::with_capacity(group.paths.len());
        let all_paths_are_current = group.paths.iter().all(|path| {
            let Ok(identity) = capture_file_identity(path) else {
                return false;
            };
            if identity.size != group.size || !path_is_within_root(root_path, path) {
                return false;
            }
            identities.insert(path.clone(), identity);
            true
        });
        if all_paths_are_current && group.paths.len() > 1 {
            groups.push(group);
            group_identities.push(identities);
        }
    }
    DuplicateScanResult::Ready(PreparedDuplicateResult {
        groups,
        group_identities,
        partial: result.partial,
        root_identity,
    })
}

async fn execute_trash_request(request: DuplicateTrashRequest) -> DuplicateTrashCompletion {
    let fixture_trash = matches!(&request.backend, DuplicateTrashBackend::Fixture { .. });
    let mut completion = DuplicateTrashCompletion {
        generation: request.generation,
        fixture_trash,
        trashed: Vec::new(),
        failed: Vec::new(),
        aborted: None,
    };

    if !directory_identity_matches(&request.root_path, &request.root_identity) {
        completion.aborted = Some(STALE_DUPLICATE_ERROR.into());
        return completion;
    }
    for group in &request.groups {
        for path in &group.paths {
            let Some(identity) = group.identities.get(path) else {
                completion.aborted = Some(STALE_DUPLICATE_ERROR.into());
                return completion;
            };
            if validate_duplicate_file(
                &request.root_path,
                &request.root_identity,
                path,
                identity,
                group.size,
                &group.hash,
            )
            .await
            .is_err()
            {
                completion.aborted = Some(STALE_DUPLICATE_ERROR.into());
                return completion;
            }
        }
    }

    for group in &request.groups {
        let Some(keeper) = group.paths.first() else {
            continue;
        };
        let Some(keeper_identity) = group.identities.get(keeper) else {
            continue;
        };
        let candidates = &group.paths[1..];
        for (candidate_index, candidate) in candidates.iter().enumerate() {
            let Some(candidate_identity) = group.identities.get(candidate) else {
                completion
                    .failed
                    .push((candidate.clone(), STALE_DUPLICATE_ERROR.into()));
                for path in &candidates[candidate_index + 1..] {
                    completion
                        .failed
                        .push((path.clone(), STALE_DUPLICATE_ERROR.into()));
                }
                break;
            };
            if !directory_identity_matches(&request.root_path, &request.root_identity)
                || !path_is_within_root(&request.root_path, keeper)
                || !path_is_within_root(&request.root_path, candidate)
                || !file_identity_matches(keeper, keeper_identity)
                || !file_identity_matches(candidate, candidate_identity)
            {
                completion
                    .failed
                    .push((candidate.clone(), STALE_DUPLICATE_ERROR.into()));
                for path in &candidates[candidate_index + 1..] {
                    completion
                        .failed
                        .push((path.clone(), STALE_DUPLICATE_ERROR.into()));
                }
                break;
            }
            match trash_duplicate_path(&request.backend, candidate.clone()).await {
                Ok(()) => completion.trashed.push(candidate.clone()),
                Err(error) => completion.failed.push((candidate.clone(), error)),
            }
        }
    }

    completion
}

async fn validate_duplicate_file(
    root_path: &str,
    root_identity: &DirectoryIdentity,
    path: &str,
    expected_identity: &FileIdentity,
    expected_size: u64,
    expected_hash: &str,
) -> Result<(), String> {
    if !directory_identity_matches(root_path, root_identity)
        || !path_is_within_root(root_path, path)
    {
        return Err(STALE_DUPLICATE_ERROR.into());
    }
    let before = capture_file_identity(path).map_err(|_| STALE_DUPLICATE_ERROR.to_owned())?;
    if before != *expected_identity || before.size != expected_size {
        return Err(STALE_DUPLICATE_ERROR.into());
    }

    let operation_id = format!(
        "duplicate-validation-{}",
        DUPLICATE_CHECKSUM_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    );
    let events: Arc<dyn EventSink> = Arc::new(NullSink);
    let result = file_operations::calculate_checksum(
        path.to_owned(),
        operation_id,
        vec!["blake3".into()],
        events,
    )
    .await
    .map_err(|_| STALE_DUPLICATE_ERROR.to_owned())?;
    let hash = result
        .get("blake3")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| STALE_DUPLICATE_ERROR.to_owned())?;
    let after = capture_file_identity(path).map_err(|_| STALE_DUPLICATE_ERROR.to_owned())?;
    if before != after || hash != expected_hash {
        return Err(STALE_DUPLICATE_ERROR.into());
    }
    Ok(())
}

async fn trash_duplicate_path(backend: &DuplicateTrashBackend, path: String) -> Result<(), String> {
    match backend {
        DuplicateTrashBackend::System => file_operations::trash_item(path)
            .await
            .map_err(|error| error.to_string()),
        DuplicateTrashBackend::Fixture { root } => {
            let root = root.clone();
            tokio::task::spawn_blocking(move || fixture_trash_duplicate(&root, &path))
                .await
                .map_err(|error| format!("Fixture Trash worker failed: {error}"))?
        }
    }
}

fn fixture_trash_duplicate(root: &Path, path: &str) -> Result<(), String> {
    let root_meta = fs::symlink_metadata(root)
        .map_err(|error| format!("Cannot inspect fixture root: {error}"))?;
    if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
        return Err("Fixture root must be a real directory".into());
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("Cannot resolve fixture root: {error}"))?;
    let source_meta = fs::symlink_metadata(path)
        .map_err(|error| format!("Cannot inspect duplicate candidate: {error}"))?;
    if source_meta.file_type().is_symlink() || !source_meta.is_file() {
        return Err(STALE_DUPLICATE_ERROR.into());
    }
    let canonical_source = Path::new(path)
        .canonicalize()
        .map_err(|error| format!("Cannot resolve duplicate candidate: {error}"))?;
    if !canonical_source.starts_with(&canonical_root) {
        return Err("Fixture Trash refused a path outside its root".into());
    }

    let trash_path = canonical_root.join(".iyeris-fixture-trash");
    match fs::symlink_metadata(&trash_path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Err("Fixture Trash path must be a real directory".into());
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&trash_path)
                .map_err(|error| format!("Cannot create private fixture Trash: {error}"))?;
        }
        Err(error) => return Err(format!("Cannot inspect private fixture Trash: {error}")),
    }

    let name = canonical_source
        .file_name()
        .ok_or_else(|| "Duplicate candidate has no file name".to_owned())?;
    for attempt in 0..100 {
        let mut target_name = name.to_os_string();
        if attempt > 0 {
            let sequence = FIXTURE_DUPLICATE_TRASH_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            target_name.push(format!("-{sequence}"));
        }
        let destination = trash_path.join(target_name);
        if fs::symlink_metadata(&destination).is_ok() {
            continue;
        }
        match fs::rename(&canonical_source, &destination) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "Failed to move duplicate to fixture Trash: {error}"
                ));
            }
        }
    }
    Err("Could not allocate a unique fixture Trash entry".into())
}

fn capture_file_identity(path: &str) -> Result<FileIdentity, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Cannot inspect duplicate file: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("Duplicate path is no longer a regular file".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(FileIdentity {
            size: metadata.len(),
            device: metadata.dev(),
            inode: metadata.ino(),
            mode: metadata.mode(),
            changed_seconds: metadata.ctime(),
            changed_nanoseconds: metadata.ctime_nsec(),
        })
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        Ok(FileIdentity {
            size: metadata.file_size(),
            created: metadata.creation_time(),
            modified: metadata.last_write_time(),
            attributes: metadata.file_attributes(),
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(FileIdentity {
            size: metadata.len(),
            created: metadata.created().ok(),
            modified: metadata.modified().ok(),
        })
    }
}

fn capture_directory_identity(path: &str) -> Result<DirectoryIdentity, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Cannot inspect duplicate scan root: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("Duplicate scan root is no longer a real directory".into());
    }
    let canonical_path = Path::new(path)
        .canonicalize()
        .map_err(|error| format!("Cannot resolve duplicate scan root: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(DirectoryIdentity {
            canonical_path,
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        Ok(DirectoryIdentity {
            canonical_path,
            created: metadata.creation_time(),
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(DirectoryIdentity {
            canonical_path,
            created: metadata.created().ok(),
        })
    }
}

fn file_identity_matches(path: &str, expected: &FileIdentity) -> bool {
    capture_file_identity(path).is_ok_and(|actual| actual == *expected)
}

fn directory_identity_matches(path: &str, expected: &DirectoryIdentity) -> bool {
    capture_directory_identity(path).is_ok_and(|actual| actual == *expected)
}

fn path_is_within_root(root: &str, path: &str) -> bool {
    let Ok(canonical_root) = Path::new(root).canonicalize() else {
        return false;
    };
    let Ok(canonical_path) = Path::new(path).canonicalize() else {
        return false;
    };
    canonical_path.starts_with(canonical_root)
}
