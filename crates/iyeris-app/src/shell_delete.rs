//! Selected-item trash and permanent-delete execution for the native browser shell.
//!
//! # Failure modes documented before implementation
//!
//! - A confirmation executes against a different pane, tab, folder, or selection than the user
//!   reviewed; capture and compare the complete source context before dispatch.
//! - A failed pathname is replaced by a different file while a permission-fallback prompt is
//!   open or before retry; retain lstat identity from the original selection and reject stale
//!   consent even if the user switches panes or tabs away and back.
//! - Turning off ordinary file-operation confirmation skips a permanent-delete or permission
//!   fallback warning; only trash confirmation may honor that preference.
//! - A declined or stale prompt mutates files, or a duplicate click starts a second batch; clear
//!   prompts without side effects and keep a single busy operation.
//! - Mixed success and failure results get collapsed into one batch status, or successful items
//!   are retried; retain an outcome for every submitted path and retry failures only.
//! - A non-permission error reaches the elevated helper, or elevation happens without consent;
//!   classify permission errors and require a second explicit confirmation first.
//! - A fixture operation opens host Trash, launches an administrator prompt, or escapes its
//!   fixture root; fixture mode must use a private trash directory, a bounded injected failure,
//!   and an in-root simulated elevated deletion.
//! - Deleting or trashing a symlink follows its target; inspect and operate on the link itself.
//! - A completed or partially completed operation leaves one of the affected visible pane
//!   listings stale; refresh each pane whose directory was mutated.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
#[cfg(not(any(unix, windows)))]
use std::time::SystemTime;

use iyeris_core::settings_v4::ActivePane;
use iyeris_core::undo::UndoRedoState;
use rune::Waker;

use crate::shell::BrowserState;
use crate::shell_operation_queue::OperationKind;

static FIXTURE_TRASH_SEQUENCE: AtomicU64 = AtomicU64::new(0);
const STALE_DELETE_ERROR: &str = "Item changed since the delete was requested; select it again";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeleteMode {
    Trash,
    Permanent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeletePromptKind {
    Trash,
    Permanent,
    PermanentPermissionFallback,
    ElevatedPermissionFallback,
}

pub(crate) struct DeletePrompt {
    pub(crate) kind: DeletePromptKind,
    pub(crate) mode: DeleteMode,
    pub(crate) paths: Vec<String>,
    context: DeleteContext,
}

impl DeletePrompt {
    pub(crate) fn title(&self) -> &'static str {
        match self.kind {
            DeletePromptKind::Trash if cfg!(target_os = "windows") => "Move to Recycle Bin",
            DeletePromptKind::Trash => "Move to Trash",
            DeletePromptKind::Permanent => "Permanent Delete",
            DeletePromptKind::PermanentPermissionFallback => "Permanent Delete Required",
            DeletePromptKind::ElevatedPermissionFallback => "Elevated Permissions Required",
        }
    }

    pub(crate) fn message(&self) -> String {
        let count = self.paths.len();
        let item_word = if count == 1 { "item" } else { "items" };
        match self.kind {
            DeletePromptKind::Trash => {
                let destination = if cfg!(target_os = "windows") {
                    "Recycle Bin"
                } else {
                    "Trash"
                };
                format!("Move {count} {item_word} to {destination}?")
            }
            DeletePromptKind::Permanent => {
                format!("Permanently delete {count} {item_word}? This cannot be undone.")
            }
            DeletePromptKind::PermanentPermissionFallback => {
                let destination = if cfg!(target_os = "windows") {
                    "Recycle Bin"
                } else {
                    "Trash"
                };
                format!(
                    "{count} {item_word} could not be moved to {destination} due to permissions. Permanently delete {} instead? This cannot be undone.",
                    if count == 1 { "it" } else { "them" }
                )
            }
            DeletePromptKind::ElevatedPermissionFallback => {
                let verb = if count == 1 { "requires" } else { "require" };
                format!(
                    "{count} {item_word} {verb} administrator privileges to delete. You will be prompted to authorize."
                )
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct DeleteItemOutcome {
    pub(crate) path: String,
    pub(crate) mode: DeleteMode,
    pub(crate) success: bool,
    pub(crate) error: Option<String>,
    pub(crate) elevated: bool,
    retryable: bool,
}

#[derive(Clone)]
pub(crate) enum DeleteBackend {
    System,
    Fixture(FixtureDeleteConfig),
    Disabled(String),
}

#[derive(Clone)]
pub(crate) struct FixtureDeleteConfig {
    root: PathBuf,
    trash_path: PathBuf,
    permission_paths: HashSet<String>,
}

impl FixtureDeleteConfig {
    pub(crate) fn new(root: &Path, permission_path: Option<&str>) -> Result<Self, String> {
        let metadata = fs::symlink_metadata(root).map_err(|error| {
            format!(
                "Cannot inspect isolated delete fixture root {}: {error}",
                root.display()
            )
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err("Isolated delete fixture root must be a real directory".into());
        }
        let root = root
            .canonicalize()
            .map_err(|error| format!("Cannot resolve isolated delete fixture root: {error}"))?;
        let permission_paths = match permission_path {
            Some(path) => {
                if !Path::new(path).is_absolute() {
                    return Err("Fixture permission path must be absolute".into());
                }
                let resolved = resolve_fixture_entry(&root, path)?;
                HashSet::from([resolved.to_string_lossy().into_owned()])
            }
            None => HashSet::new(),
        };
        Ok(Self {
            trash_path: root.join(".iyeris-fixture-trash"),
            root,
            permission_paths,
        })
    }
}

#[derive(Clone)]
struct DeleteContext {
    pane: ActivePane,
    tab_id: String,
    parent_path: String,
    list_version: u64,
    paths: Vec<String>,
    primary_path: Option<String>,
    parent_identity: FileIdentity,
    identities: HashMap<String, FileIdentity>,
    selection_guard: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileIdentity {
    kind: EntryKind,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryKind {
    File,
    Directory,
    Symlink,
    Other,
}

#[derive(Clone)]
struct DeleteRequest {
    context: DeleteContext,
    mode: DeleteMode,
    paths: Vec<String>,
    preserve_previous_outcomes: bool,
    queue_id: Option<String>,
}

#[derive(Clone, Copy)]
enum DeletePhase {
    Initial,
    Fallback,
}

struct DeleteCompletion {
    id: u64,
    request: DeleteRequest,
    paths: Vec<String>,
    phase: DeletePhase,
    outcomes: Vec<DeleteItemOutcome>,
    undo_state: Option<UndoRedoState>,
}

pub(crate) struct DeleteState {
    pub(crate) prompt: Option<DeletePrompt>,
    pub(crate) busy: bool,
    pub(crate) outcomes: Vec<DeleteItemOutcome>,
    pub(crate) retry_paths: Vec<String>,
    pending: Option<DeleteRequest>,
    last_request: Option<DeleteRequest>,
    active_id: Option<u64>,
    generation: u64,
    sender: mpsc::Sender<DeleteCompletion>,
    receiver: mpsc::Receiver<DeleteCompletion>,
}

impl DeleteState {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            prompt: None,
            busy: false,
            outcomes: Vec::new(),
            retry_paths: Vec::new(),
            pending: None,
            last_request: None,
            active_id: None,
            generation: 0,
            sender,
            receiver,
        }
    }
}

pub(crate) fn begin(state: &mut BrowserState, permanent: bool) {
    if state.action_busy()
        || state.delete.busy
        || state.delete.prompt.is_some()
        || state.name_action.is_some()
        || state.batch_rename.is_some()
        || state.conflict_prompt.is_some()
    {
        return;
    }
    let mode = if permanent {
        DeleteMode::Permanent
    } else {
        DeleteMode::Trash
    };
    let context = match capture_context(state) {
        Ok(context) => context,
        Err(error) => {
            state.action_status = Some(error);
            return;
        }
    };
    if let DeleteBackend::Disabled(reason) = &state.delete_backend {
        state.action_status = Some(reason.clone());
        return;
    }
    state.dismiss_context_menu();
    state.delete.outcomes.clear();
    state.delete.retry_paths.clear();
    if let Some(queue_id) = state
        .delete
        .last_request
        .as_ref()
        .and_then(|request| request.queue_id.as_deref())
    {
        state.operation_queue.disable_retry(queue_id);
    }
    state.delete.last_request = None;
    let request = DeleteRequest {
        paths: context.paths.clone(),
        context,
        mode,
        preserve_previous_outcomes: false,
        queue_id: None,
    };
    if needs_confirmation(state, mode) {
        state.delete.prompt = Some(DeletePrompt {
            kind: if mode == DeleteMode::Permanent {
                DeletePromptKind::Permanent
            } else {
                DeletePromptKind::Trash
            },
            mode,
            paths: request.paths.clone(),
            context: request.context.clone(),
        });
        state.delete.pending = Some(request);
        return;
    }
    start_work(
        state,
        request.clone(),
        request.paths.clone(),
        mode,
        false,
        DeletePhase::Initial,
    );
}

pub(crate) fn confirm(state: &mut BrowserState) {
    let Some(prompt) = state.delete.prompt.take() else {
        return;
    };
    if !context_is_current(state, &prompt.context, &prompt.paths) {
        stale_prompt(
            state,
            prompt.kind,
            &prompt.context,
            &prompt.paths,
            prompt.mode,
        );
        return;
    }
    match prompt.kind {
        DeletePromptKind::Trash | DeletePromptKind::Permanent => {
            let request = state.delete.pending.take().unwrap_or(DeleteRequest {
                context: prompt.context,
                mode: prompt.mode,
                paths: prompt.paths.clone(),
                preserve_previous_outcomes: false,
                queue_id: None,
            });
            start_work(
                state,
                request,
                prompt.paths,
                prompt.mode,
                false,
                DeletePhase::Initial,
            );
        }
        DeletePromptKind::PermanentPermissionFallback
        | DeletePromptKind::ElevatedPermissionFallback => {
            let Some(request) = state.delete.pending.clone() else {
                state.action_status = Some("The delete request is no longer available".into());
                return;
            };
            start_work(
                state,
                request,
                prompt.paths,
                prompt.mode,
                true,
                DeletePhase::Fallback,
            );
        }
    }
}

pub(crate) fn cancel(state: &mut BrowserState) {
    let Some(prompt) = state.delete.prompt.take() else {
        return;
    };
    match prompt.kind {
        DeletePromptKind::Trash | DeletePromptKind::Permanent => {
            state.delete.pending = None;
            state.action_status = Some("Delete cancelled".into());
        }
        DeletePromptKind::PermanentPermissionFallback
        | DeletePromptKind::ElevatedPermissionFallback => {
            if let Some(request) = state.delete.pending.take() {
                finish_request(state, request);
            }
            state.action_status = Some("Elevated delete declined".into());
        }
    }
}

pub(crate) fn retry_failed(state: &mut BrowserState) {
    if state.action_busy()
        || state.delete.busy
        || state.delete.prompt.is_some()
        || state.delete.retry_paths.is_empty()
    {
        return;
    }
    let Some(mut request) = state.delete.last_request.clone() else {
        state.action_status = Some("There are no failed delete items to retry".into());
        return;
    };
    if let DeleteBackend::Disabled(reason) = &state.delete_backend {
        state.action_status = Some(reason.clone());
        return;
    }
    request.paths = state.delete.retry_paths.clone();
    request.context.paths = request.paths.clone();
    request.context.primary_path = request.paths.first().cloned();
    request.context.selection_guard = false;
    let replaced_paths = changed_identity_paths(&request.context, &request.paths);
    if !replaced_paths.is_empty() {
        mark_stale_outcomes(state, &replaced_paths, request.mode);
        state.action_status = Some(STALE_DELETE_ERROR.into());
        return;
    }
    if !retry_context_is_current(state, &request.context, &request.paths) {
        state.action_status =
            Some("The folder or pane changed; retry from the original folder".into());
        return;
    }
    request.context.list_version = pane_list_version(state, request.context.pane);
    request.preserve_previous_outcomes = true;
    if needs_confirmation(state, request.mode) {
        state.delete.prompt = Some(DeletePrompt {
            kind: if request.mode == DeleteMode::Permanent {
                DeletePromptKind::Permanent
            } else {
                DeletePromptKind::Trash
            },
            mode: request.mode,
            paths: request.paths.clone(),
            context: request.context.clone(),
        });
        state.delete.pending = Some(request);
    } else {
        let paths = request.paths.clone();
        let mode = request.mode;
        start_work(state, request, paths, mode, false, DeletePhase::Initial);
    }
}

pub(crate) fn retry_queue_row(state: &mut BrowserState, queue_id: &str) {
    let Some(request) = state.delete.last_request.as_ref() else {
        return;
    };
    if request.queue_id.as_deref() == Some(queue_id) {
        retry_failed(state);
    }
}

pub(crate) fn poll(state: &mut BrowserState) -> bool {
    let mut changed = false;
    while let Ok(completion) = state.delete.receiver.try_recv() {
        if state.delete.active_id != Some(completion.id) {
            continue;
        }
        state.delete.active_id = None;
        state.delete.busy = false;
        if let Some(undo_state) = completion.undo_state {
            state.can_undo = undo_state.can_undo;
            state.can_redo = undo_state.can_redo;
        }
        match completion.phase {
            DeletePhase::Initial => {
                merge_outcomes(
                    &mut state.delete.outcomes,
                    completion.outcomes,
                    completion.request.preserve_previous_outcomes,
                );
                state.delete.pending = Some(completion.request.clone());
                state.delete.retry_paths = failed_paths(&state.delete.outcomes);
                let permission_paths = state
                    .delete
                    .outcomes
                    .iter()
                    .filter(|outcome| {
                        !outcome.success
                            && outcome.error.as_deref().is_some_and(is_permission_error)
                    })
                    .map(|outcome| outcome.path.clone())
                    .filter(|path| completion.paths.contains(path))
                    .collect::<Vec<_>>();
                if !permission_paths.is_empty() {
                    let fallback_mode = DeleteMode::Permanent;
                    let kind = if completion.request.mode == DeleteMode::Trash {
                        DeletePromptKind::PermanentPermissionFallback
                    } else {
                        DeletePromptKind::ElevatedPermissionFallback
                    };
                    let mut context = completion.request.context.clone();
                    context.selection_guard = false;
                    state.delete.prompt = Some(DeletePrompt {
                        kind,
                        mode: fallback_mode,
                        paths: permission_paths,
                        context,
                    });
                    state.action_status = Some("Permission confirmation required".into());
                    if let Some(queue_id) = completion.request.queue_id.as_deref() {
                        state.operation_queue_owner_needs_choice(
                            queue_id,
                            "Permission confirmation required".into(),
                        );
                    }
                } else {
                    finish_request(state, completion.request);
                }
            }
            DeletePhase::Fallback => {
                merge_outcomes(&mut state.delete.outcomes, completion.outcomes, true);
                state.delete.retry_paths = failed_paths(&state.delete.outcomes);
                finish_request(state, completion.request);
            }
        }
        changed = true;
    }
    changed
}

fn capture_context(state: &BrowserState) -> Result<DeleteContext, String> {
    let pane = if state.settings.dual_pane_enabled {
        state.settings.active_pane
    } else {
        ActivePane::Left
    };
    let parent_path = state.pane_path(pane).to_owned();
    if crate::shell_home::is_home_path(&parent_path) {
        return Err("Select items in a folder before deleting".into());
    }
    let loading = match pane {
        ActivePane::Left => state.loading,
        ActivePane::Right => state.dual_pane.loading,
    };
    if loading {
        return Err("Wait for the active folder to finish loading before deleting".into());
    }
    let paths = state.pane_selection(pane).to_vec();
    if paths.is_empty() {
        return Err("Select at least one item to delete".into());
    }
    let items = state.pane_items(pane);
    if paths.iter().any(|path| {
        !items.iter().any(|item| item.path == *path)
            || Path::new(path).parent() != Some(Path::new(&parent_path))
    }) {
        return Err("The selection changed; select the items again".into());
    }
    let primary_path = match pane {
        ActivePane::Left => state.selected_path.clone(),
        ActivePane::Right => state.dual_pane.selected_path.clone(),
    };
    if primary_path
        .as_ref()
        .is_none_or(|primary| !paths.contains(primary))
    {
        return Err("The active selection changed; select the items again".into());
    }
    let parent_identity = file_identity(&parent_path)
        .map_err(|_| "The active folder changed; select the items again".to_owned())?;
    let mut identities = HashMap::with_capacity(paths.len());
    for path in &paths {
        let identity = file_identity(path)
            .map_err(|_| "The selection changed; select the items again".to_owned())?;
        identities.insert(path.clone(), identity);
    }
    Ok(DeleteContext {
        pane,
        tab_id: state.active_tab_id.clone(),
        parent_path,
        list_version: pane_list_version(state, pane),
        paths,
        primary_path,
        parent_identity,
        identities,
        selection_guard: true,
    })
}

fn context_is_current(state: &BrowserState, context: &DeleteContext, paths: &[String]) -> bool {
    if !retry_context_is_current(state, context, paths)
        || (context.selection_guard
            && pane_list_version(state, context.pane) != context.list_version)
    {
        return false;
    }
    if context.selection_guard
        && (state.pane_selection(context.pane) != context.paths
            || active_primary_path(state, context.pane) != context.primary_path)
    {
        return false;
    }
    true
}

fn retry_context_is_current(
    state: &BrowserState,
    context: &DeleteContext,
    paths: &[String],
) -> bool {
    let pane_is_active = if state.settings.dual_pane_enabled {
        state.settings.active_pane == context.pane
    } else {
        context.pane == ActivePane::Left
    };
    if !pane_is_active
        || state.active_tab_id != context.tab_id
        || state.pane_path(context.pane) != context.parent_path
        || !parent_identity_matches(&context.parent_path, &context.parent_identity)
        || match context.pane {
            ActivePane::Left => state.loading,
            ActivePane::Right => state.dual_pane.loading,
        }
    {
        return false;
    }
    paths.iter().all(|path| {
        Path::new(path).parent() == Some(Path::new(&context.parent_path))
            && state
                .pane_items(context.pane)
                .iter()
                .any(|item| item.path == *path)
            && context
                .identities
                .get(path)
                .is_some_and(|identity| identity_matches(path, identity))
    })
}

fn active_primary_path(state: &BrowserState, pane: ActivePane) -> Option<String> {
    match pane {
        ActivePane::Left => state.selected_path.clone(),
        ActivePane::Right => state.dual_pane.selected_path.clone(),
    }
}

fn pane_list_version(state: &BrowserState, pane: ActivePane) -> u64 {
    match pane {
        ActivePane::Left => state.list_version,
        ActivePane::Right => state.dual_pane.list_version,
    }
}

fn needs_confirmation(state: &BrowserState, mode: DeleteMode) -> bool {
    mode == DeleteMode::Permanent || state.settings.confirm_file_operations
}

fn stale_prompt(
    state: &mut BrowserState,
    kind: DeletePromptKind,
    context: &DeleteContext,
    paths: &[String],
    mode: DeleteMode,
) {
    let replaced_paths = changed_identity_paths(context, paths);
    if !replaced_paths.is_empty() {
        mark_stale_outcomes(state, &replaced_paths, mode);
    }
    match kind {
        DeletePromptKind::Trash | DeletePromptKind::Permanent => {
            state.delete.pending = None;
            state.action_status = Some(if replaced_paths.is_empty() {
                "Selection changed; select the items again".into()
            } else {
                STALE_DELETE_ERROR.into()
            });
        }
        DeletePromptKind::PermanentPermissionFallback
        | DeletePromptKind::ElevatedPermissionFallback => {
            if let Some(request) = state.delete.pending.take() {
                finish_request(state, request);
            }
            state.action_status = Some(if replaced_paths.is_empty() {
                "The folder or pane changed; elevated delete was cancelled".into()
            } else {
                STALE_DELETE_ERROR.into()
            });
        }
    }
}

fn start_work(
    state: &mut BrowserState,
    mut request: DeleteRequest,
    paths: Vec<String>,
    mode: DeleteMode,
    elevated: bool,
    phase: DeletePhase,
) {
    if state.delete.busy || paths.is_empty() {
        return;
    }
    state.delete.generation = state.delete.generation.wrapping_add(1);
    let id = state.delete.generation;
    state.delete.active_id = Some(id);
    state.delete.busy = true;
    let queue_name = format!(
        "{} {} item{}",
        if mode == DeleteMode::Trash {
            "Move to Trash"
        } else {
            "Delete"
        },
        paths.len(),
        if paths.len() == 1 { "" } else { "s" }
    );
    if let Some(queue_id) = request.queue_id.clone() {
        state.restart_operation_queue_owner(
            &queue_id,
                OperationKind::Delete,
                queue_name,
                paths.len() as u64,
                false,
            );
    } else {
        request.queue_id = Some(state.start_operation_queue_owner(
            OperationKind::Delete,
            queue_name,
            paths.len() as u64,
            false,
        ));
    }
    state.delete.pending = Some(request.clone());
    state.action_status = Some(if elevated {
        "Waiting for elevated permissions…".into()
    } else if mode == DeleteMode::Trash {
        "Moving items to Trash…".into()
    } else {
        "Deleting items…".into()
    });
    let backend = state.delete_backend.clone();
    let sender = state.delete.sender.clone();
    let wake: Option<Waker> = state.waker.clone();
    let parent_path = request.context.parent_path.clone();
    let parent_identity = request.context.parent_identity.clone();
    let identities = request.context.identities.clone();
    tokio::spawn(async move {
        let query_undo_state = matches!(&backend, DeleteBackend::System);
        let outcomes = execute_paths(
            backend,
            &paths,
            mode,
            elevated,
            &parent_path,
            &parent_identity,
            &identities,
        )
        .await;
        let undo_state = query_undo_state
            .then(iyeris_core::undo::get_undo_redo_state)
            .and_then(Result::ok);
        if let (Ok(()), Some(wake)) = (
            sender.send(DeleteCompletion {
                id,
                request,
                paths,
                phase,
                outcomes,
                undo_state,
            }),
            wake,
        ) {
            wake();
        }
    });
}

async fn execute_paths(
    backend: DeleteBackend,
    paths: &[String],
    mode: DeleteMode,
    elevated: bool,
    parent_path: &str,
    parent_identity: &FileIdentity,
    identities: &HashMap<String, FileIdentity>,
) -> Vec<DeleteItemOutcome> {
    if elevated && matches!(&backend, DeleteBackend::System) {
        return execute_system_elevated_batch(
            paths,
            mode,
            parent_path,
            parent_identity,
            identities,
        )
        .await;
    }
    let mut outcomes = Vec::with_capacity(paths.len());
    for path in paths {
        let expected = identities.get(path);
        let identity_is_current = parent_identity_matches(parent_path, parent_identity)
            && expected.is_some_and(|identity| identity_matches(path, identity));
        let result = if !identity_is_current {
            Err(STALE_DELETE_ERROR.to_owned())
        } else {
            match (&backend, elevated, mode) {
                (DeleteBackend::System, true, _) => {
                    unreachable!("system elevated batches are handled before the per-path loop")
                }
                (DeleteBackend::System, false, DeleteMode::Trash) => {
                    iyeris_core::file_operations::trash_item(path.clone())
                        .await
                        .map_err(|error| error.to_string())
                }
                (DeleteBackend::System, false, DeleteMode::Permanent) => {
                    iyeris_core::file_operations::delete_item(path.clone())
                        .await
                        .map_err(|error| error.to_string())
                }
                (DeleteBackend::Fixture(config), is_elevated, mode) => {
                    let config = config.clone();
                    let path = path.clone();
                    match tokio::task::spawn_blocking(move || {
                        fixture_delete_one(&config, &path, mode, is_elevated)
                    })
                    .await
                    {
                        Ok(result) => result,
                        Err(error) => Err(format!("Fixture delete worker failed: {error}")),
                    }
                }
                (DeleteBackend::Disabled(reason), _, _) => Err(reason.clone()),
            }
        };
        let retryable = result
            .as_ref()
            .err()
            .is_some_and(|error| error != STALE_DELETE_ERROR);
        outcomes.push(match result {
            Ok(()) => DeleteItemOutcome {
                path: path.clone(),
                mode,
                success: true,
                error: None,
                elevated,
                retryable: false,
            },
            Err(error) => DeleteItemOutcome {
                path: path.clone(),
                mode,
                success: false,
                error: Some(error),
                elevated,
                retryable,
            },
        });
    }
    outcomes
}

async fn execute_system_elevated_batch(
    paths: &[String],
    mode: DeleteMode,
    parent_path: &str,
    parent_identity: &FileIdentity,
    identities: &HashMap<String, FileIdentity>,
) -> Vec<DeleteItemOutcome> {
    if !parent_identity_matches(parent_path, parent_identity) {
        return paths
            .iter()
            .map(|path| stale_outcome(path, mode, true))
            .collect();
    }
    let mut outcomes_by_path = HashMap::with_capacity(paths.len());
    let valid_paths = paths
        .iter()
        .filter(|path| {
            let current = identities
                .get(*path)
                .is_some_and(|identity| identity_matches(path, identity));
            if !current {
                outcomes_by_path.insert(path.to_string(), stale_outcome(path, mode, true));
            }
            current
        })
        .cloned()
        .collect::<Vec<_>>();
    if valid_paths.is_empty() {
        return paths
            .iter()
            .filter_map(|path| outcomes_by_path.remove(path))
            .collect();
    }
    let batch_error = iyeris_core::elevated::elevated_delete_batch(valid_paths.clone())
        .await
        .err()
        .map(|error| error.to_string());
    for path in &valid_paths {
        match tokio::fs::symlink_metadata(path).await {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                outcomes_by_path.insert(
                    path.clone(),
                    DeleteItemOutcome {
                        path: path.clone(),
                        mode,
                        success: true,
                        error: None,
                        elevated: true,
                        retryable: false,
                    },
                );
            }
            Ok(_) => {
                outcomes_by_path.insert(
                    path.clone(),
                    DeleteItemOutcome {
                        path: path.clone(),
                        mode,
                        success: false,
                        error: Some(batch_error.clone().unwrap_or_else(|| {
                            "Item still exists after elevated delete".to_owned()
                        })),
                        elevated: true,
                        retryable: true,
                    },
                );
            }
            Err(error) => {
                outcomes_by_path.insert(
                    path.clone(),
                    DeleteItemOutcome {
                        path: path.clone(),
                        mode,
                        success: false,
                        error: Some(batch_error.clone().map_or_else(
                            || format!("Could not verify elevated delete result: {error}"),
                            |batch_error| {
                                format!("{batch_error}; could not verify result: {error}")
                            },
                        )),
                        elevated: true,
                        retryable: true,
                    },
                );
            }
        }
    }
    paths
        .iter()
        .filter_map(|path| outcomes_by_path.remove(path))
        .collect()
}

fn merge_outcomes(
    current: &mut Vec<DeleteItemOutcome>,
    updates: Vec<DeleteItemOutcome>,
    preserve: bool,
) {
    if !preserve {
        *current = updates;
        return;
    }
    for update in updates {
        if let Some(existing) = current.iter_mut().find(|item| item.path == update.path) {
            *existing = update;
        } else {
            current.push(update);
        }
    }
}

fn failed_paths(outcomes: &[DeleteItemOutcome]) -> Vec<String> {
    outcomes
        .iter()
        .filter(|outcome| !outcome.success && outcome.retryable)
        .map(|outcome| outcome.path.clone())
        .collect()
}

fn changed_identity_paths(context: &DeleteContext, paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter(|path| {
            context
                .identities
                .get(*path)
                .is_none_or(|identity| !identity_matches(path, identity))
        })
        .cloned()
        .collect()
}

fn mark_stale_outcomes(state: &mut BrowserState, paths: &[String], mode: DeleteMode) {
    for path in paths {
        if let Some(outcome) = state
            .delete
            .outcomes
            .iter_mut()
            .find(|outcome| outcome.path == *path)
        {
            outcome.success = false;
            outcome.error = Some(STALE_DELETE_ERROR.into());
            outcome.retryable = false;
        } else {
            state.delete.outcomes.push(DeleteItemOutcome {
                path: path.clone(),
                mode,
                success: false,
                error: Some(STALE_DELETE_ERROR.into()),
                elevated: false,
                retryable: false,
            });
        }
    }
    state.delete.retry_paths = failed_paths(&state.delete.outcomes);
}

fn stale_outcome(path: &str, mode: DeleteMode, elevated: bool) -> DeleteItemOutcome {
    DeleteItemOutcome {
        path: path.to_owned(),
        mode,
        success: false,
        error: Some(STALE_DELETE_ERROR.into()),
        elevated,
        retryable: false,
    }
}

fn finish_request(state: &mut BrowserState, request: DeleteRequest) {
    state.delete.pending = None;
    state.delete.prompt = None;
    state.delete.retry_paths = failed_paths(&state.delete.outcomes);
    state.delete.last_request = Some(request.clone());
    let successes = state
        .delete
        .outcomes
        .iter()
        .filter(|outcome| outcome.success)
        .count();
    let failures = state.delete.outcomes.len().saturating_sub(successes);
    if let Some(queue_id) = request.queue_id.as_deref() {
        let current = successes as u64;
        let total = state.delete.outcomes.len() as u64;
        let _ = state.operation_queue.mark_progress(
            queue_id,
            current,
            total,
            if failures == 0 {
                "Complete".into()
            } else {
                format!("{failures} item(s) need attention")
            },
        );
        if failures > 0 {
            let error = state
                .delete
                .outcomes
                .iter()
                .find_map(|outcome| outcome.error.clone())
                .unwrap_or_else(|| format!("Delete failed for {failures} item(s)"));
            state.fail_operation_queue_owner(
                queue_id,
                error,
                !state.delete.retry_paths.is_empty(),
            );
        } else {
            state.finish_operation_queue_owner(queue_id);
        }
    }
    if successes > 0 {
        let permanent_count = state
            .delete
            .outcomes
            .iter()
            .filter(|outcome| outcome.success && outcome.mode == DeleteMode::Permanent)
            .count();
        let trash_count = successes.saturating_sub(permanent_count);
        let trash_destination = if cfg!(target_os = "windows") {
            "Recycle Bin"
        } else {
            "Trash"
        };
        state.action_status = Some(match (trash_count, permanent_count, failures) {
            (trash, permanent, 0) if trash > 0 && permanent == 0 => {
                format!("Moved {trash} item(s) to {trash_destination}")
            }
            (0, permanent, 0) => format!("Permanently deleted {permanent} item(s)"),
            (trash, permanent, failures) => format!(
                "Succeeded for {successes} item(s) ({trash} trashed, {permanent} permanently deleted); {failures} failed"
            ),
        });
    } else if failures > 0 {
        state.action_status = Some(format!("Delete failed for {failures} item(s)"));
    }
    state.refresh_visible_panes_for_paths(std::slice::from_ref(&request.context.parent_path));
}

fn is_permission_error(message: &str) -> bool {
    let value = message.to_ascii_lowercase();
    value.contains("eacces")
        || value.contains("eperm")
        || value.contains("permission denied")
        || value.contains("operation not permitted")
        || value.contains("access is denied")
        || value.contains("not authorized")
        || value.contains("unauthorized")
        || value.contains("access denied")
        || value.contains("privilege")
        || value.contains("errno: 13")
        || value.contains("err 13")
}

fn file_identity(path: &str) -> Result<FileIdentity, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Cannot inspect selected item {path}: {error}"))?;
    let kind = if metadata.file_type().is_symlink() {
        EntryKind::Symlink
    } else if metadata.is_dir() {
        EntryKind::Directory
    } else if metadata.is_file() {
        EntryKind::File
    } else {
        EntryKind::Other
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(FileIdentity {
            kind,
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
            kind,
            size: metadata.file_size(),
            created: metadata.creation_time(),
            modified: metadata.last_write_time(),
            attributes: metadata.file_attributes(),
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(FileIdentity {
            kind,
            size: metadata.len(),
            created: metadata.created().ok(),
            modified: metadata.modified().ok(),
        })
    }
}

fn identity_matches(path: &str, expected: &FileIdentity) -> bool {
    file_identity(path).is_ok_and(|actual| actual == *expected)
}

fn parent_identity_matches(path: &str, expected: &FileIdentity) -> bool {
    file_identity(path).is_ok_and(|actual| {
        if actual.kind != expected.kind {
            return false;
        }
        #[cfg(unix)]
        let same_entry = actual.device == expected.device && actual.inode == expected.inode;
        #[cfg(windows)]
        let same_entry = actual.created == expected.created;
        #[cfg(not(any(unix, windows)))]
        let same_entry = actual.created == expected.created;

        // A directory's size and change time vary when unrelated children change. Keep the
        // stronger change fingerprint only for a symlink parent, where the link itself is the
        // selected path component and its target text can redirect later path resolution.
        same_entry
            && (expected.kind != EntryKind::Symlink
                || (actual.size == expected.size && parent_link_change_matches(&actual, expected)))
    })
}

#[cfg(unix)]
fn parent_link_change_matches(actual: &FileIdentity, expected: &FileIdentity) -> bool {
    actual.changed_seconds == expected.changed_seconds
        && actual.changed_nanoseconds == expected.changed_nanoseconds
}

#[cfg(windows)]
fn parent_link_change_matches(actual: &FileIdentity, expected: &FileIdentity) -> bool {
    actual.modified == expected.modified && actual.attributes == expected.attributes
}

#[cfg(not(any(unix, windows)))]
fn parent_link_change_matches(actual: &FileIdentity, expected: &FileIdentity) -> bool {
    actual.modified == expected.modified
}

fn fixture_delete_one(
    config: &FixtureDeleteConfig,
    path: &str,
    mode: DeleteMode,
    elevated: bool,
) -> Result<(), String> {
    let source = resolve_fixture_entry(&config.root, path)?;
    if !elevated
        && config
            .permission_paths
            .contains(&source.to_string_lossy().into_owned())
    {
        return Err(format!(
            "Permission denied: fixture refused to delete {}",
            source.display()
        ));
    }
    if mode == DeleteMode::Trash && !elevated {
        ensure_fixture_trash(&config.root, &config.trash_path)?;
        let name = source
            .file_name()
            .ok_or_else(|| "Fixture delete path has no file name".to_owned())?;
        for attempt in 0..100 {
            let destination = if attempt == 0 {
                config.trash_path.join(name)
            } else {
                let sequence = FIXTURE_TRASH_SEQUENCE.fetch_add(1, Ordering::Relaxed);
                let mut name_with_suffix = name.to_os_string();
                name_with_suffix.push(format!("-{sequence}"));
                config.trash_path.join(name_with_suffix)
            };
            if fs::symlink_metadata(&destination).is_ok() {
                continue;
            }
            match fs::rename(&source, &destination) {
                Ok(()) => return Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(format!("Failed to move item to fixture Trash: {error}")),
            }
        }
        return Err("Could not allocate a unique fixture Trash entry".into());
    }
    remove_fixture_entry(&source)
}

fn ensure_fixture_trash(root: &Path, trash_path: &Path) -> Result<(), String> {
    if trash_path.parent() != Some(root) || !trash_path.starts_with(root) {
        return Err("Fixture Trash path is outside the isolated fixture root".into());
    }
    match fs::symlink_metadata(trash_path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            Err("Fixture Trash path must be a real directory".into())
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => fs::create_dir(trash_path)
            .map_err(|error| format!("Cannot create private fixture Trash: {error}")),
        Err(error) => Err(format!("Cannot inspect private fixture Trash: {error}")),
    }
}

fn resolve_fixture_entry(root: &Path, raw: &str) -> Result<PathBuf, String> {
    let raw_path = Path::new(raw);
    if !raw_path.is_absolute() {
        return Err("Fixture delete path must be absolute".into());
    }
    let parent = raw_path
        .parent()
        .ok_or_else(|| "Fixture delete path has no parent".to_owned())?;
    let canonical_parent = parent
        .canonicalize()
        .map_err(|error| format!("Cannot resolve fixture delete parent: {error}"))?;
    if !canonical_parent.starts_with(root) || canonical_parent == root && raw_path == root {
        return Err("Fixture delete path is outside the isolated fixture root".into());
    }
    let name = raw_path
        .file_name()
        .ok_or_else(|| "Fixture delete path has no file name".to_owned())?;
    let path = canonical_parent.join(name);
    if path == root || !path.starts_with(root) {
        return Err("Fixture delete path is outside the isolated fixture root".into());
    }
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        format!(
            "Cannot access fixture delete path {}: {error}",
            path.display()
        )
    })?;
    if !metadata.file_type().is_symlink() && !metadata.is_file() && !metadata.is_dir() {
        return Err("Fixture delete path has an unsupported file type".into());
    }
    for component in raw_path.components() {
        if matches!(component, Component::ParentDir) {
            // The canonical parent boundary above prevents escape. Rejecting explicit traversal
            // also avoids accepting surprising aliases in fixture manifests.
            return Err("Fixture delete path cannot contain parent traversal".into());
        }
    }
    Ok(path)
}

fn remove_fixture_entry(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Cannot access fixture delete path: {error}"))?;
    let result = if metadata.file_type().is_symlink() || !metadata.is_dir() {
        fs::remove_file(path)
    } else {
        fs::remove_dir_all(path)
    };
    result.map_err(|error| format!("Failed to delete fixture item: {error}"))
}
