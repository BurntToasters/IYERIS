//! Nonblocking commands that connect the browser shell to core file operations.
//!
//! Failure modes covered by the browser fixtures:
//! - create and rename capture their parent/item paths before dispatch;
//! - copy and move preserve source bytes, use typed conflicts, and only refresh their captured
//!   destination if it is still the visible directory;
//! - duplicate submits are rejected by `BrowserState` while a command is active;
//! - undo/redo errors remain visible and do not replace a different directory listing;
//! - open accepts only a regular non-symlink file before calling the core open service.
//! - An explicit Quick Look Open launches the host app in fixtures: fixture-only file-open
//!   actions validate the target then return a receipt without invoking the system opener.
//! - A context action operates on the active selection instead of its captured menu target: system
//!   actions carry the selected path and fixture-only policy in the action value.
//! - Opening an application bundle navigates into its directory or lets a stale non-bundle path
//!   launch: bundle actions revalidate the target before using the default OS opener.
//! - A fixture starts a terminal, launches a bundle, or performs a platform reveal: fixture actions
//!   validate and return a path-bearing receipt without calling system integration.
//! - Share success is mistaken for a share sheet: the status reports Finder/Explorer reveal or a
//!   Linux containing-folder request and says no share sheet was opened.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use iyeris_core::CoreError;
use iyeris_core::file_operations;
use iyeris_core::seams::EventSink;
use iyeris_core::settings_v4::{ActivePane, FileConflictBehavior};

#[derive(Clone, Debug)]
pub(crate) enum FileAction {
    Open {
        path: String,
        fixture_only: bool,
        fixture_failure: Option<String>,
    },
    OpenAppBundle {
        path: String,
        fixture_only: bool,
        fixture_failure: Option<String>,
    },
    OpenTerminal {
        path: String,
        fixture_only: bool,
        fixture_failure: Option<String>,
    },
    Share {
        path: String,
        fixture_only: bool,
        fixture_failure: Option<String>,
    },
    OpenTrash {
        fixture_only: bool,
        fixture_failure: Option<String>,
    },
    CreateFolder {
        parent: String,
        name: String,
    },
    CreateFile {
        parent: String,
        name: String,
    },
    Rename {
        path: String,
        new_name: String,
    },
    BatchRename {
        parent: String,
        renames: Vec<(String, String)>,
    },
    Copy {
        sources: Vec<String>,
        destination: String,
        conflict_behavior: FileConflictBehavior,
        resolutions: HashMap<String, String>,
        operation_id: String,
    },
    Duplicate {
        sources: Vec<String>,
        destination: String,
        operation_id: String,
    },
    Move {
        sources: Vec<String>,
        destination: String,
        conflict_behavior: FileConflictBehavior,
        resolutions: HashMap<String, String>,
        operation_id: String,
    },
    CopyPath {
        path: String,
        fixture_clipboard_only: bool,
    },
    CopyText {
        text: String,
        kind: TextCopyKind,
        fixture_clipboard_only: bool,
        fixture_delay: bool,
        status_context: CopyTextStatusContext,
    },
    CreateSymlink {
        target_path: String,
        link_path: String,
    },
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TextCopyKind {
    Path,
    FileName,
    FileUri,
    FullPath,
}

#[derive(Clone, Debug)]
pub(crate) enum CopyTextStatusContext {
    Inspector {
        tab_id: String,
        pane: ActivePane,
        pane_path: String,
        selected_path: String,
    },
    Properties {
        tab_id: String,
        owner_path: String,
        item_path: String,
    },
}

impl TextCopyKind {
    fn action_label(self) -> &'static str {
        match self {
            Self::Path => "Copy Path",
            Self::FileName => "Copy Name",
            Self::FileUri => "Copy File URI",
            Self::FullPath => "Copy Full Path",
        }
    }

    fn feedback_label(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::FileName => "filename",
            Self::FileUri => "file URI",
            Self::FullPath => "full path",
        }
    }
}

impl FileAction {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Open { .. } => "Open",
            Self::OpenAppBundle { .. } => "Open application bundle",
            Self::OpenTerminal { .. } => "Open in Terminal",
            Self::Share { .. } => "Share",
            Self::OpenTrash { .. } => "Open Trash",
            Self::CreateFolder { .. } => "Create folder",
            Self::CreateFile { .. } => "Create file",
            Self::Rename { .. } => "Rename",
            Self::BatchRename { .. } => "Batch rename",
            Self::Copy { .. } => "Copy",
            Self::Duplicate { .. } => "Duplicate",
            Self::Move { .. } => "Move",
            Self::CopyPath { .. } => "Copy Path",
            Self::CopyText { kind, .. } => kind.action_label(),
            Self::CreateSymlink { .. } => "Create Symbolic Link",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
        }
    }

    pub(crate) fn refresh_path(&self, current_path: &str) -> Option<String> {
        match self {
            Self::Open { .. }
            | Self::OpenAppBundle { .. }
            | Self::OpenTerminal { .. }
            | Self::Share { .. }
            | Self::OpenTrash { .. } => None,
            Self::CreateFolder { parent, .. }
            | Self::CreateFile { parent, .. }
            | Self::BatchRename { parent, .. } => Some(parent.clone()),
            Self::Rename { path, .. } => Path::new(path)
                .parent()
                .map(|parent| parent.to_string_lossy().into_owned()),
            Self::Copy { destination, .. }
            | Self::Duplicate { destination, .. }
            | Self::Move { destination, .. } => Some(destination.clone()),
            Self::CreateSymlink { link_path, .. } => Path::new(link_path)
                .parent()
                .map(|parent| parent.to_string_lossy().into_owned()),
            Self::CopyPath { .. } | Self::CopyText { .. } => None,
            Self::Undo | Self::Redo => Some(current_path.to_owned()),
        }
    }

    pub(crate) fn assign_operation_id(&mut self, operation_id: String) {
        match self {
            Self::Copy {
                operation_id: current,
                ..
            }
            | Self::Duplicate {
                operation_id: current,
                ..
            }
            | Self::Move {
                operation_id: current,
                ..
            } => *current = operation_id,
            _ => {}
        }
    }

    pub(crate) fn operation_id(&self) -> Option<&str> {
        match self {
            Self::Copy { operation_id, .. }
            | Self::Duplicate { operation_id, .. }
            | Self::Move { operation_id, .. } => Some(operation_id),
            _ => None,
        }
    }

    pub(crate) fn resolve_conflict(&mut self, name: String, resolution: &str) -> bool {
        match self {
            Self::Copy { resolutions, .. } | Self::Move { resolutions, .. } => {
                resolutions.insert(name, resolution.to_owned());
                true
            }
            _ => false,
        }
    }

    pub(crate) fn is_cut_transfer(&self) -> bool {
        matches!(self, Self::Move { .. })
    }

    pub(crate) async fn execute(self, events: Arc<dyn EventSink>) -> Result<(), CoreError> {
        match self {
            Self::Open {
                path,
                fixture_only,
                fixture_failure,
            } => {
                let metadata =
                    tokio::fs::symlink_metadata(&path)
                        .await
                        .map_err(|source| CoreError::Io {
                            path: Some(PathBuf::from(&path)),
                            source,
                        })?;
                if metadata.file_type().is_symlink() || !metadata.is_file() {
                    return Err(CoreError::InvalidPath(
                        "Only regular, non-symlink files can be opened from the browser".into(),
                    ));
                }
                if fixture_only {
                    return fixture_action_result("file open request", &path, fixture_failure);
                }
                file_operations::open_file(path).await
            }
            Self::OpenAppBundle {
                path,
                fixture_only,
                fixture_failure,
            } => {
                validate_app_bundle(&path).await?;
                if fixture_only {
                    return fixture_action_result("app launch", &path, fixture_failure);
                }

                #[cfg(target_os = "macos")]
                {
                    file_operations::open_file(path).await
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = path;
                    Err(CoreError::Message(
                        "Application bundle launch is only supported on macOS".into(),
                    ))
                }
            }
            Self::OpenTerminal {
                path,
                fixture_only,
                fixture_failure,
            } => {
                if fixture_only {
                    let metadata =
                        tokio::fs::metadata(&path)
                            .await
                            .map_err(|source| CoreError::Io {
                                path: Some(PathBuf::from(&path)),
                                source,
                            })?;
                    if !metadata.is_dir() {
                        return Err(CoreError::InvalidPath(
                            "Open in Terminal requires an existing directory".into(),
                        ));
                    }
                    return fixture_action_result("terminal launch", &path, fixture_failure);
                }
                iyeris_core::system::open_terminal(path).await
            }
            Self::Share {
                path,
                fixture_only,
                fixture_failure,
            } => {
                if fixture_only {
                    tokio::fs::symlink_metadata(&path)
                        .await
                        .map_err(|source| CoreError::Io {
                            path: Some(PathBuf::from(&path)),
                            source,
                        })?;
                    return fixture_action_result("share", &path, fixture_failure);
                }
                iyeris_core::system::share_items(vec![path]).await
            }
            Self::OpenTrash {
                fixture_only,
                fixture_failure,
            } => {
                if fixture_only {
                    return fixture_action_result("trash open request", "Trash", fixture_failure);
                }
                file_operations::open_trash().await
            }
            Self::CreateFolder { parent, name } => {
                file_operations::create_folder(parent, name).await?;
                Ok(())
            }
            Self::CreateFile { parent, name } => {
                file_operations::create_file(parent, name).await?;
                Ok(())
            }
            Self::Rename { path, new_name } => {
                file_operations::rename_item(path, new_name).await?;
                Ok(())
            }
            Self::BatchRename { renames, .. } => {
                let requests = renames
                    .iter()
                    .map(|(old_path, new_name)| {
                        serde_json::json!({ "oldPath": old_path, "newName": new_name })
                    })
                    .collect::<Vec<_>>();
                let results = file_operations::batch_rename(requests).await?;
                if results.len() != renames.len() {
                    return Err(CoreError::Message(
                        "Batch rename returned an incomplete result".into(),
                    ));
                }
                let success_count = results
                    .iter()
                    .filter(|result| {
                        result.get("success").and_then(serde_json::Value::as_bool) == Some(true)
                    })
                    .count();
                let errors = results
                    .into_iter()
                    .filter_map(|result| {
                        (result.get("success").and_then(serde_json::Value::as_bool) != Some(true))
                            .then(|| {
                                result
                                    .get("error")
                                    .and_then(serde_json::Value::as_str)
                                    .unwrap_or("Batch rename failed")
                                    .to_owned()
                            })
                    })
                    .collect::<Vec<_>>();
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(CoreError::Message(format!(
                        "{success_count} of {} selected items were renamed: {}",
                        renames.len(),
                        errors.join("; ")
                    )))
                }
            }
            Self::Copy {
                sources,
                destination,
                conflict_behavior,
                resolutions,
                operation_id,
            } => {
                file_operations::copy_items(
                    sources,
                    destination,
                    Some(conflict_behavior_name(conflict_behavior).into()),
                    (conflict_behavior == FileConflictBehavior::Ask).then_some(resolutions),
                    Some(operation_id),
                    events,
                )
                .await
            }
            Self::Duplicate {
                sources,
                destination,
                operation_id,
            } => {
                file_operations::copy_items(
                    sources,
                    destination,
                    Some("rename".into()),
                    None,
                    Some(operation_id),
                    events,
                )
                .await
            }
            Self::Move {
                sources,
                destination,
                conflict_behavior,
                resolutions,
                operation_id,
            } => {
                file_operations::move_items(
                    sources,
                    destination,
                    Some(conflict_behavior_name(conflict_behavior).into()),
                    (conflict_behavior == FileConflictBehavior::Ask).then_some(resolutions),
                    Some(operation_id),
                    events,
                )
                .await
            }
            Self::CopyPath {
                path,
                fixture_clipboard_only,
            } => {
                if fixture_clipboard_only {
                    Ok(())
                } else {
                    file_operations::write_to_system_clipboard(path).await
                }
            }
            Self::CopyText {
                text,
                fixture_clipboard_only,
                fixture_delay,
                ..
            } => {
                if fixture_clipboard_only {
                    if fixture_delay {
                        tokio::time::sleep(Duration::from_millis(700)).await;
                    }
                    Ok(())
                } else {
                    file_operations::write_to_system_clipboard(text).await
                }
            }
            Self::CreateSymlink {
                target_path,
                link_path,
            } => file_operations::create_symlink(target_path, link_path).await,
            Self::Undo => {
                iyeris_core::undo::undo_action().await?;
                Ok(())
            }
            Self::Redo => {
                iyeris_core::undo::redo_action().await?;
                Ok(())
            }
        }
    }

    pub(crate) fn is_mutation(&self) -> bool {
        !matches!(
            self,
            Self::Open { .. }
                | Self::OpenAppBundle { .. }
                | Self::OpenTerminal { .. }
                | Self::Share { .. }
                | Self::OpenTrash { .. }
                | Self::CopyPath { .. }
                | Self::CopyText { .. }
        )
    }

    pub(crate) fn refresh_after_success(&self) -> bool {
        !matches!(
            self,
            Self::Open { .. }
                | Self::OpenAppBundle { .. }
                | Self::OpenTerminal { .. }
                | Self::Share { .. }
                | Self::OpenTrash { .. }
                | Self::CopyPath { .. }
                | Self::CopyText { .. }
        )
    }

    pub(crate) fn success_status(&self) -> Option<String> {
        match self {
            Self::Open {
                path, fixture_only, ..
            } if *fixture_only => Some(format!(
                "Fixture recorded file open request: {path}; no system action was performed"
            )),
            Self::OpenAppBundle {
                path, fixture_only, ..
            } => Some(if *fixture_only {
                format!("Fixture recorded app launch: {path}; no system action was performed")
            } else {
                format!("Opened application bundle: {path}")
            }),
            Self::OpenTerminal {
                path, fixture_only, ..
            } => Some(if *fixture_only {
                format!("Fixture recorded terminal launch: {path}; no system action was performed")
            } else {
                format!("Opened terminal at: {path}")
            }),
            Self::OpenTrash { fixture_only, .. } => Some(if *fixture_only {
                "Fixture recorded trash open request; no system action was performed".into()
            } else {
                "Opened Trash".into()
            }),
            Self::Share {
                path, fixture_only, ..
            } => Some(if *fixture_only {
                format!("Fixture recorded share target: {path}; no system action was performed")
            } else {
                #[cfg(target_os = "macos")]
                {
                    format!("Revealed in Finder: {path}; no share sheet was opened")
                }
                #[cfg(target_os = "windows")]
                {
                    format!("Revealed in File Explorer: {path}; no share sheet was opened")
                }
                #[cfg(target_os = "linux")]
                {
                    let folder = Path::new(path).parent().unwrap_or_else(|| Path::new("/"));
                    format!(
                        "Requested containing folder {} in the file manager for {path}; no share sheet was opened",
                        folder.display(),
                    )
                }
                #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
                {
                    format!("Share action completed for: {path}")
                }
            }),
            Self::CopyText {
                text,
                kind,
                fixture_clipboard_only,
                ..
            } => {
                let clipboard = if *fixture_clipboard_only {
                    "fixture clipboard"
                } else {
                    "system clipboard"
                };
                Some(format!(
                    "Copied {} to {clipboard}: {text}",
                    kind.feedback_label()
                ))
            }
            _ => None,
        }
    }
}

fn conflict_behavior_name(behavior: FileConflictBehavior) -> &'static str {
    match behavior {
        FileConflictBehavior::Ask => "ask",
        FileConflictBehavior::Rename => "rename",
        FileConflictBehavior::Skip => "skip",
        FileConflictBehavior::Overwrite => "overwrite",
    }
}

async fn validate_app_bundle(path: &str) -> Result<(), CoreError> {
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|source| CoreError::Io {
            path: Some(PathBuf::from(path)),
            source,
        })?;
    let has_app_extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"));
    if !metadata.is_dir() || !has_app_extension {
        return Err(CoreError::InvalidPath(
            "The selected application bundle changed; reopen its context menu".into(),
        ));
    }
    Ok(())
}

fn fixture_action_result(
    action: &str,
    path: &str,
    fixture_failure: Option<String>,
) -> Result<(), CoreError> {
    if let Some(error) = fixture_failure {
        return Err(CoreError::Message(format!(
            "fixture {action} failed for {path}: {error}"
        )));
    }
    Ok(())
}
