//! Inbound operating-system file clipboard data used by the browser's Paste fallback.
//!
//! # Failure modes
//!
//! - A fixture reads the host clipboard when its payload is absent or disabled; fixture mode
//!   must return its root-contained payload or empty and never call a system API.
//! - A disabled global clipboard setting still reads the host; gate before creating work.
//! - External data replaces a newer local Copy/Cut clipboard; local clipboard always takes
//!   precedence and its revision guards late query completions.
//! - A slow clipboard query pastes into a newly selected tab, folder, or pane; capture and compare
//!   the active tab, navigation scope, pane, and requested destination before starting a transfer.
//! - A stale external Cut clears a later local clipboard; external transfers never request local
//!   clipboard cleanup.
//! - Malformed operation, empty path, escaped fixture path, symlink, or oversized payload reaches
//!   a filesystem operation; validate the manifest before exposing paths to the transfer pipeline.
//! - External transfers bypass collision choices, progress, undo, and refresh; use the existing
//!   Copy/Move actions and conflict pipeline.
//! - Dual-pane paste ignores the active pane or a context menu's destination; use the active pane
//!   only for the implicit destination and retain any explicit destination unchanged.
//! - Repeated Paste starts unbounded clipboard reads; retain one current-scope request and reject
//!   its stale completions.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::shell::{ClipboardContent, ClipboardMode};
use iyeris_core::file_operations;
use iyeris_core::state::CoreState;

const MAX_CLIPBOARD_PATHS: usize = 10_000;

pub(crate) async fn read_inbound_clipboard(
    fixture_only: bool,
    fixture_payload: Result<Option<ClipboardContent>, String>,
    fixture_delay_ms: u64,
) -> Result<Option<ClipboardContent>, String> {
    if fixture_only {
        if fixture_delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(fixture_delay_ms.min(10_000))).await;
        }
        return fixture_payload;
    }

    let state = CoreState::default();
    let data = file_operations::get_system_clipboard_data(&state)
        .await
        .map_err(|error| error.to_string())?;
    parse_system_clipboard_data(data)
}

pub(crate) fn load_fixture_payload(root: &Path) -> Result<Option<ClipboardContent>, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("Could not resolve clipboard fixture root: {error}"))?;
    let manifest_path = root.join("inbound-clipboard.json");
    let metadata = match fs::symlink_metadata(&manifest_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Could not inspect inbound clipboard fixture: {error}"
            ));
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("Inbound clipboard fixture must be a regular file".into());
    }
    let data = fs::read(&manifest_path)
        .map_err(|error| format!("Could not read inbound clipboard fixture: {error}"))?;
    let value: serde_json::Value = serde_json::from_slice(&data)
        .map_err(|error| format!("Inbound clipboard fixture is invalid JSON: {error}"))?;
    let version = value
        .get("schemaVersion")
        .and_then(serde_json::Value::as_u64);
    if version != Some(1) {
        return Err("Inbound clipboard fixture schemaVersion must be 1".into());
    }
    let operation = value
        .get("operation")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "Inbound clipboard fixture operation is required".to_owned())?;
    let mode = match operation {
        "copy" => ClipboardMode::Copy,
        "cut" => ClipboardMode::Cut,
        _ => return Err("Inbound clipboard fixture operation must be copy or cut".into()),
    };
    let paths = value
        .get("paths")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "Inbound clipboard fixture paths must be an array".to_owned())?;
    if paths.len() > MAX_CLIPBOARD_PATHS {
        return Err(format!(
            "Inbound clipboard fixture exceeds the {MAX_CLIPBOARD_PATHS} item limit"
        ));
    }
    let mut resolved_paths = Vec::with_capacity(paths.len());
    for path in paths {
        let relative = path
            .as_str()
            .ok_or_else(|| "Inbound clipboard fixture paths must be strings".to_owned())?;
        if relative.trim().is_empty() {
            return Err("Inbound clipboard fixture paths cannot be empty".into());
        }
        let relative = Path::new(relative);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err("Inbound clipboard fixture paths must stay below the fixture root".into());
        }
        let candidate = root.join(relative);
        let resolved = candidate
            .canonicalize()
            .map_err(|error| format!("Inbound clipboard fixture source is unavailable: {error}"))?;
        if !resolved.starts_with(&root) {
            return Err("Inbound clipboard fixture paths must stay below the fixture root".into());
        }
        resolved_paths.push(resolved.to_string_lossy().into_owned());
    }
    if resolved_paths.is_empty() {
        return Ok(None);
    }
    Ok(Some(ClipboardContent {
        mode,
        paths: resolved_paths,
    }))
}

fn parse_system_clipboard_data(
    data: serde_json::Value,
) -> Result<Option<ClipboardContent>, String> {
    if data.is_null() {
        return Ok(None);
    }
    let operation = data
        .get("operation")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("copy");
    let mode = match operation {
        "copy" => ClipboardMode::Copy,
        "cut" => ClipboardMode::Cut,
        _ => return Err("System clipboard operation must be copy or cut".into()),
    };
    let paths = data
        .get("paths")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "System clipboard file paths are unavailable".to_owned())?;
    if paths.len() > MAX_CLIPBOARD_PATHS {
        return Err(format!(
            "System clipboard exceeds the {MAX_CLIPBOARD_PATHS} item limit"
        ));
    }
    let mut paths_out = Vec::with_capacity(paths.len());
    for path in paths {
        let path = path
            .as_str()
            .filter(|path| !path.trim().is_empty())
            .ok_or_else(|| "System clipboard contains an invalid file path".to_owned())?;
        if !PathBuf::from(path).is_absolute() {
            return Err("System clipboard paths must be absolute".into());
        }
        paths_out.push(path.to_owned());
    }
    if paths_out.is_empty() {
        return Ok(None);
    }
    Ok(Some(ClipboardContent {
        mode,
        paths: paths_out,
    }))
}
