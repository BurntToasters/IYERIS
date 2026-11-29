//! Native file drag/drop state, spring-loading, and transfer validation.
//!
//! Failure inventory written before implementation:
//! - Rune reports stale, missing, duplicate, or unbounded sources, or a stale view chooses the
//!   wrong pane or target; resolve current selection, capture scope, then re-resolve before dispatch.
//! - A file, symlink, app bundle, removed folder, or unavailable path accepts a drop; accept only a
//!   live real directory and recheck it immediately before creating the transfer action.
//! - A folder is dropped onto itself, its existing parent, or one of its descendants; reject no-op
//!   same-parent drops and canonical same/descendant targets before transfer.
//! - A transfer arrives during a job, conflict prompt, recovery operation, or modal; reject at
//!   hover, validation completion, and action submission, and invalidate stale pending work.
//! - A spring-load timer fires after the pointer leaves, the tab/pane changes, or the target stops
//!   being a directory; bind its deadline to the hovered target and cancel on every invalidation.
//! - Native drags choose the wrong default or ignore the copy modifier; preserve v3 move-by-default
//!   semantics and map Ctrl, Meta/Cmd, or Alt to copy from Rune's current modifier state.
//! - A rejected external path is treated as a successful drop, or a path is relative/malformed;
//!   validate every source and report a useful status without starting an action.
//! - Fixture drag/drop mutates host files outside its isolated root, including through a symlink;
//!   constrain both source and destination to the fixture and verify their resolved boundaries.
//! - Drag/drop changes or clears the user's clipboard, skips conflict handling, or bypasses undo and
//!   recovery; construct normal Copy/Move actions and pass them through the existing action queue.
//! - Duplicate rapid drops race two validators or action submissions; allow only one pending drop
//!   and recheck action/modal state when its result returns.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use iyeris_core::settings_v4::ActivePane;
use rune::{Mods, Tx, Waker};

pub(crate) const MAX_FILE_DROP_SOURCES: usize = 1000;
const SPRING_LOAD_DELAY: Duration = Duration::from_millis(800);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileDropMode {
    Copy,
    Move,
}

impl FileDropMode {
    pub(crate) fn from_modifiers(mods: Mods) -> Self {
        if mods.ctrl || mods.cmd || mods.logo || mods.alt {
            Self::Copy
        } else {
            Self::Move
        }
    }

    pub(crate) fn trace_label(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Move => "move",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileDropTarget {
    pub(crate) pane: ActivePane,
    pub(crate) tab_id: String,
    pub(crate) pane_path: String,
    pub(crate) destination: String,
    pub(crate) directory_target: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct FileDropRequest {
    pub(crate) target: FileDropTarget,
    pub(crate) mode: FileDropMode,
    pub(crate) sources: Vec<String>,
}

struct ValidationCompletion {
    id: u64,
    result: Result<Vec<String>, String>,
}

struct HoveredTarget {
    target: FileDropTarget,
    spring_due: Option<Instant>,
}

pub(crate) struct FileDropState {
    next_id: u64,
    pending: Option<(u64, FileDropRequest)>,
    sender: mpsc::Sender<ValidationCompletion>,
    receiver: mpsc::Receiver<ValidationCompletion>,
    hovered: Option<HoveredTarget>,
}

impl FileDropState {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            next_id: 0,
            pending: None,
            sender,
            receiver,
            hovered: None,
        }
    }

    pub(crate) fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn begin_validation(
        &mut self,
        request: FileDropRequest,
        fixture_only: bool,
        fixture_root: Option<PathBuf>,
        waker: Option<Waker>,
    ) -> Result<(), String> {
        if self.pending.is_some() {
            return Err("A file drop is already being checked".into());
        }
        let sources = normalize_sources(&request.sources)?;
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        let mut request = request;
        request.sources = sources;
        self.pending = Some((id, request.clone()));
        self.cancel_hover();

        let sender = self.sender.clone();
        let destination = request.target.destination.clone();
        let sources = request.sources.clone();
        tokio::spawn(async move {
            let result = tokio::task::spawn_blocking(move || {
                validate_paths(&sources, &destination, fixture_only, fixture_root)
            })
            .await
            .unwrap_or_else(|error| Err(format!("Could not validate the dropped paths: {error}")));
            if let (Ok(()), Some(waker)) = (sender.send(ValidationCompletion { id, result }), waker)
            {
                waker();
            }
        });
        Ok(())
    }

    pub(crate) fn poll_validation(
        &mut self,
    ) -> Option<(FileDropRequest, Result<Vec<String>, String>)> {
        while let Ok(completion) = self.receiver.try_recv() {
            let Some((pending_id, request)) = self.pending.take() else {
                continue;
            };
            if completion.id == pending_id {
                return Some((request, completion.result));
            }
            self.pending = Some((pending_id, request));
        }
        None
    }

    pub(crate) fn set_hover(&mut self, target: FileDropTarget, over: bool, tx: &mut Tx) {
        if !over {
            if self
                .hovered
                .as_ref()
                .is_some_and(|hovered| hovered.target == target)
            {
                self.hovered = None;
            }
            return;
        }
        let same_target = self
            .hovered
            .as_ref()
            .is_some_and(|hovered| hovered.target == target);
        if !same_target {
            let spring_due = target
                .directory_target
                .then(|| Instant::now() + SPRING_LOAD_DELAY);
            self.hovered = Some(HoveredTarget { target, spring_due });
            if spring_due.is_some() {
                tx.wake_after(SPRING_LOAD_DELAY);
            }
        }
    }

    pub(crate) fn hovered_target(&self) -> Option<&FileDropTarget> {
        self.hovered.as_ref().map(|hovered| &hovered.target)
    }

    pub(crate) fn take_due_hover(&mut self, now: Instant) -> Option<FileDropTarget> {
        if self
            .hovered
            .as_ref()
            .is_some_and(|hovered| hovered.spring_due.is_some_and(|due| now >= due))
        {
            return self.hovered.take().map(|hovered| hovered.target);
        }
        None
    }

    pub(crate) fn cancel_hover(&mut self) {
        self.hovered = None;
    }
}

pub(crate) fn normalize_sources(sources: &[String]) -> Result<Vec<String>, String> {
    if sources.is_empty() {
        return Err("No dropped file paths were provided".into());
    }
    if sources.len() > MAX_FILE_DROP_SOURCES {
        return Err(format!(
            "A drop can contain at most {MAX_FILE_DROP_SOURCES} items"
        ));
    }
    let mut normalized = Vec::with_capacity(sources.len());
    let mut seen = std::collections::HashSet::new();
    for source in sources {
        let path = Path::new(source);
        if source.trim().is_empty() || !path.is_absolute() {
            return Err("Dropped paths must be non-empty absolute paths".into());
        }
        let key = path_key(path);
        if seen.insert(key) {
            normalized.push(path.to_string_lossy().into_owned());
        }
    }
    if normalized.is_empty() {
        return Err("No valid dropped file paths were provided".into());
    }
    Ok(normalized)
}

fn validate_paths(
    sources: &[String],
    destination: &str,
    fixture_only: bool,
    fixture_root: Option<PathBuf>,
) -> Result<Vec<String>, String> {
    let destination_path = Path::new(destination);
    if !destination_path.is_absolute() {
        return Err("The drop destination is not an absolute path".into());
    }
    let destination_meta = std::fs::symlink_metadata(destination_path)
        .map_err(|error| format!("The destination folder is unavailable: {error}"))?;
    if !destination_meta.is_dir() || destination_meta.file_type().is_symlink() {
        return Err("Choose a real folder as the drop destination".into());
    }
    let canonical_destination = std::fs::canonicalize(destination_path)
        .map_err(|error| format!("The destination folder is unavailable: {error}"))?;

    let canonical_root = if fixture_only {
        let root = fixture_root.as_deref().ok_or_else(|| {
            "File drops are disabled because the fixture root is unavailable".to_owned()
        })?;
        Some(
            std::fs::canonicalize(root)
                .map_err(|error| format!("The fixture root is unavailable: {error}"))?,
        )
    } else {
        None
    };
    if let Some(root) = canonical_root.as_deref() {
        let lexical_root = fixture_root.as_deref().expect("fixture root checked above");
        if !path_is_within(destination_path, lexical_root)
            || !path_is_within(&canonical_destination, root)
        {
            return Err("The destination must stay inside the isolated fixture".into());
        }
    }

    let mut validated_sources = Vec::with_capacity(sources.len());
    let mut seen_canonical = std::collections::HashSet::new();
    for source in sources {
        let source_path = Path::new(source);
        let metadata = std::fs::symlink_metadata(source_path)
            .map_err(|error| format!("A dropped item is unavailable: {error}"))?;
        let file_type = metadata.file_type();
        if !(file_type.is_file() || file_type.is_dir() || file_type.is_symlink()) {
            return Err("A dropped item is not a file, folder, or symbolic link".into());
        }
        let canonical_source = std::fs::canonicalize(source_path)
            .map_err(|error| format!("A dropped item could not be resolved: {error}"))?;
        if let (Some(root), Some(lexical_root)) =
            (canonical_root.as_deref(), fixture_root.as_deref())
            && (!path_is_within(source_path, lexical_root)
                || !path_is_within(&canonical_source, root))
        {
            return Err("Every dropped item must stay inside the isolated fixture".into());
        }
        if !seen_canonical.insert(path_key(&canonical_source)) {
            continue;
        }
        if paths_equal(&canonical_source, &canonical_destination)
            || path_is_within(&canonical_destination, &canonical_source)
        {
            return Err("Cannot drop a folder into itself or one of its descendants".into());
        }
        if let Some(parent) = source_path.parent()
            && let Ok(canonical_parent) = std::fs::canonicalize(parent)
            && paths_equal(&canonical_parent, &canonical_destination)
        {
            return Err("The item is already in this folder".into());
        }
        validated_sources.push(source.clone());
    }
    if validated_sources.is_empty() {
        return Err("No distinct dropped items remain".into());
    }
    Ok(validated_sources)
}

pub(crate) fn path_is_within(child: &Path, parent: &Path) -> bool {
    if cfg!(target_os = "windows") {
        let child = path_key(child);
        let parent = path_key(parent);
        child == parent || child.starts_with(&(parent + "/"))
    } else {
        child == parent || child.starts_with(parent)
    }
}

fn paths_equal(left: &Path, right: &Path) -> bool {
    if cfg!(target_os = "windows") {
        path_key(left) == path_key(right)
    } else {
        left == right
    }
}

fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if cfg!(target_os = "windows") {
        text.to_lowercase()
    } else {
        text
    }
}
