//! Volatile state and settings-backed behavior for the opt-in utility dashboard.
//!
//! The dashboard remains inert until enabled and expanded. Storage work is scoped to the active
//! pane and guarded by a monotonically increasing request generation so a late result cannot
//! replace a newer selection.

use std::path::Path;
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

use iyeris_core::directory;
use iyeris_core::settings_v4::{ActivePane, Settings};
use rune::Waker;
use serde_json::Value;

use crate::shell_actions::FileAction;

pub(crate) const WIDGET_KEYS: [&str; 4] = [
    "quick-info",
    "recent-operations",
    "storage-overview",
    "favorites",
];

#[derive(Clone, Debug)]
pub(crate) struct UtilityOperation {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) status: String,
    pub(crate) error: Option<String>,
    pub(crate) timestamp_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct UtilityStorage {
    pub(crate) path: Option<String>,
    pub(crate) total: Option<u64>,
    pub(crate) free: Option<u64>,
    pub(crate) error: Option<String>,
    pub(crate) loading: bool,
    scope: Option<StorageScope>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StorageScope {
    tab_id: String,
    pane: ActivePane,
    path: String,
}

struct StorageCompletion {
    generation: u64,
    scope: StorageScope,
    result: Result<(u64, u64), String>,
}

pub(crate) struct UtilityDashboardState {
    pub(crate) edit_mode: bool,
    pub(crate) recent_operations: Vec<UtilityOperation>,
    pub(crate) storage: UtilityStorage,
    summary_sequence: u64,
    storage_generation: u64,
    pending_storage_scope: Option<StorageScope>,
    storage_sender: mpsc::Sender<StorageCompletion>,
    storage_receiver: mpsc::Receiver<StorageCompletion>,
}

impl Default for UtilityDashboardState {
    fn default() -> Self {
        let (storage_sender, storage_receiver) = mpsc::channel();
        Self {
            edit_mode: false,
            recent_operations: Vec::new(),
            storage: UtilityStorage::default(),
            summary_sequence: 0,
            storage_generation: 0,
            pending_storage_scope: None,
            storage_sender,
            storage_receiver,
        }
    }
}

pub(crate) fn active_widgets(settings: &Settings) -> Vec<String> {
    let mut active = Vec::with_capacity(WIDGET_KEYS.len());
    for key in &settings.dashboard_widgets {
        if WIDGET_KEYS.contains(&key.as_str()) && !active.iter().any(|saved| saved == key) {
            active.push(key.clone());
        }
    }
    if active.is_empty() {
        WIDGET_KEYS.iter().map(|key| (*key).to_owned()).collect()
    } else {
        active
    }
}

impl UtilityDashboardState {
    pub(crate) fn invalidate_storage(&mut self) {
        self.storage_generation = self.storage_generation.wrapping_add(1);
        self.pending_storage_scope = None;
        self.storage = UtilityStorage::default();
    }

    pub(crate) fn record_action(
        &mut self,
        window_key: &str,
        action_id: u64,
        action: &FileAction,
        success: bool,
        error: Option<&str>,
    ) {
        let Some((kind, name)) = operation_identity(action) else {
            return;
        };
        self.push_outcome(
            format!("{window_key}-{action_id}"),
            kind,
            name,
            success,
            error,
        );
    }

    pub(crate) fn record_summary(
        &mut self,
        window_key: &str,
        kind: &str,
        name: String,
        success: bool,
        error: Option<&str>,
    ) {
        self.summary_sequence = self.summary_sequence.wrapping_add(1);
        self.push_outcome(
            format!("{window_key}-{kind}-{}", self.summary_sequence),
            kind,
            name,
            success,
            error,
        );
    }

    fn push_outcome(
        &mut self,
        id: String,
        kind: &str,
        name: String,
        success: bool,
        error: Option<&str>,
    ) {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .min(u128::from(u64::MAX)) as u64;
        let error = error.map(|message| message.chars().take(512).collect());
        self.recent_operations.insert(
            0,
            UtilityOperation {
                id,
                kind: kind.into(),
                name,
                status: if success { "done" } else { "failed" }.into(),
                error,
                timestamp_ms,
            },
        );
        self.recent_operations.truncate(5);
    }

    pub(crate) fn sync_storage(
        &mut self,
        scope: Option<StorageScope>,
        waker: Option<Waker>,
    ) -> bool {
        let Some(scope) = scope else {
            if self.pending_storage_scope.is_none() && self.storage.scope.is_none() {
                return false;
            }
            self.invalidate_storage();
            return true;
        };

        if self.pending_storage_scope.as_ref() == Some(&scope)
            || self.storage.scope.as_ref() == Some(&scope)
        {
            return false;
        }

        self.storage_generation = self.storage_generation.wrapping_add(1);
        let generation = self.storage_generation;
        self.pending_storage_scope = Some(scope.clone());
        self.storage = UtilityStorage {
            path: Some(scope.path.clone()),
            total: None,
            free: None,
            error: None,
            loading: true,
            scope: Some(scope.clone()),
        };

        let sender = self.storage_sender.clone();
        tokio::spawn(async move {
            let result = directory::get_disk_space(scope.path.clone())
                .await
                .map_err(|error| error.to_string())
                .and_then(parse_disk_space);
            let _ = sender.send(StorageCompletion {
                generation,
                scope,
                result,
            });
            if let Some(waker) = waker {
                waker();
            }
        });
        true
    }

    pub(crate) fn poll_storage(&mut self, current_scope: Option<&StorageScope>) -> bool {
        let mut changed = false;
        while let Ok(completion) = self.storage_receiver.try_recv() {
            if completion.generation != self.storage_generation
                || self.pending_storage_scope.as_ref() != Some(&completion.scope)
                || current_scope != Some(&completion.scope)
            {
                continue;
            }
            self.pending_storage_scope = None;
            self.storage.loading = false;
            match completion.result {
                Ok((total, free)) if total > 0 && free <= total => {
                    self.storage.total = Some(total);
                    self.storage.free = Some(free);
                    self.storage.error = None;
                }
                Ok(_) => {
                    self.storage.total = None;
                    self.storage.free = None;
                    self.storage.error = Some("Storage info unavailable".into());
                }
                Err(error) => {
                    self.storage.total = None;
                    self.storage.free = None;
                    self.storage.error = Some(error);
                }
            }
            changed = true;
        }
        changed
    }
}

pub(crate) fn storage_scope(
    enabled: bool,
    collapsed: bool,
    settings: &Settings,
    tab_id: &str,
    pane: ActivePane,
    path: Option<&str>,
) -> Option<StorageScope> {
    if !enabled
        || collapsed
        || !active_widgets(settings)
            .iter()
            .any(|widget| widget == "storage-overview")
    {
        return None;
    }
    let path = path?;
    if path.trim().is_empty() || path.starts_with("iyeris://") {
        return None;
    }
    Some(StorageScope {
        tab_id: tab_id.to_owned(),
        pane,
        path: path.to_owned(),
    })
}

fn parse_disk_space(value: Value) -> Result<(u64, u64), String> {
    let total = value
        .get("total")
        .and_then(Value::as_u64)
        .ok_or_else(|| "Storage info unavailable".to_owned())?;
    let free = value
        .get("free")
        .and_then(Value::as_u64)
        .ok_or_else(|| "Storage info unavailable".to_owned())?;
    Ok((total, free))
}

fn operation_identity(action: &FileAction) -> Option<(&'static str, String)> {
    let basename = |path: &str| {
        Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned())
    };
    let source_summary = |sources: &[String]| match sources {
        [] => "items".to_owned(),
        [source] => basename(source),
        [first, rest @ ..] => format!("{} and {} more", basename(first), rest.len()),
    };

    match action {
        FileAction::Open { path, .. }
        | FileAction::OpenAppBundle { path, .. }
        | FileAction::OpenTerminal { path, .. }
        | FileAction::Share { path, .. } => Some(("open", basename(path))),
        FileAction::OpenTrash { .. } => Some(("open", "Trash".into())),
        FileAction::CreateFolder { name, .. } => Some(("create", name.clone())),
        FileAction::CreateFile { name, .. } => Some(("create", name.clone())),
        FileAction::Rename { new_name, .. } => Some(("rename", new_name.clone())),
        FileAction::BatchRename { renames, .. } => {
            Some(("rename", format!("{} items", renames.len())))
        }
        FileAction::Copy { sources, .. } => Some(("copy", source_summary(sources))),
        FileAction::Duplicate { sources, .. } => Some(("duplicate", source_summary(sources))),
        FileAction::Move { sources, .. } => Some(("move", source_summary(sources))),
        FileAction::CopyPath { path, .. } => Some(("copy", basename(path))),
        FileAction::CopyText { .. } => Some(("copy", "Copy text".into())),
        FileAction::CreateSymlink { link_path, .. } => Some(("create", basename(link_path))),
        FileAction::Undo => Some(("undo", "Undo".into())),
        FileAction::Redo => Some(("redo", "Redo".into())),
    }
}
