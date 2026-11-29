//! File-item context actions that reuse the core filesystem and clipboard APIs.
//!
//! # Failure modes
//!
//! - Pane actions use stale targets: validate captured context-menu paths against that pane's list.
//! - Inspector copy uses an old or ambiguous selection: require one listed active-pane item per click.
//! - Properties copies a requested path rather than its displayed item: require a loaded matching path.
//! - Fixture text copy writes to the host clipboard or changes file Paste state: share the exact
//!   text payload with system clipboard execution and leave the file-transfer clipboard untouched.
//! - File URIs parse reserved characters as syntax or flatten Windows shares: encode path data and
//!   preserve separators, drive letters, and UNC authorities.
//! - Duplicate or symlink actions overwrite data, exceed component limits, or split Unicode: use
//!   core's undoable exclusive operations and trim names at UTF-8/UTF-16 scalar boundaries.
//! - Bundle, terminal, or share actions invoke host integrations in fixtures: validate and report
//!   exact targets without launching or revealing anything.
//! - Share feedback claims a share sheet opened: name Finder/Explorer reveal or the Linux folder
//!   request that the platform actually performs.

use std::path::Path;

use iyeris_core::settings_v4::ActivePane;

use crate::shell::BrowserState;
use crate::shell_actions::{CopyTextStatusContext, FileAction, TextCopyKind};

const MAX_COMPONENT_BYTES: usize = 255;
const MAX_COMPONENT_UTF16_UNITS: usize = 255;
const SYMBOLIC_LINK_SUFFIX: &str = " - Link";

fn context_item(state: &BrowserState) -> Result<(String, ActivePane, String), String> {
    let pane = state.context_menu_pane.unwrap_or({
        if state.settings.dual_pane_enabled {
            state.settings.active_pane
        } else {
            ActivePane::Left
        }
    });
    let path = state
        .context_menu_path
        .as_ref()
        .ok_or_else(|| "The file context menu is no longer open".to_owned())?;
    let item = state
        .pane_items(pane)
        .iter()
        .find(|item| item.path == *path)
        .ok_or_else(|| "The selected item changed; open its context menu again".to_owned())?;
    Ok((path.clone(), pane, item.name.clone()))
}

pub(crate) fn open_terminal_action(state: &BrowserState) -> Result<FileAction, String> {
    let (path, pane, _) = context_item(state)?;
    let item = state
        .pane_items(pane)
        .iter()
        .find(|item| item.path == path)
        .ok_or_else(|| "The selected item changed; open its context menu again".to_owned())?;
    if item.is_app_bundle {
        return Err("Open in Terminal is unavailable for application bundles".to_owned());
    }
    let target = if item.is_directory {
        path
    } else {
        Path::new(&path)
            .parent()
            .ok_or_else(|| "Cannot determine the item's parent directory".to_owned())?
            .to_string_lossy()
            .into_owned()
    };
    Ok(terminal_action(state, target))
}

pub(crate) fn terminal_action(state: &BrowserState, path: String) -> FileAction {
    FileAction::OpenTerminal {
        path,
        fixture_only: state.fixture_clipboard_only,
        fixture_failure: fixture_native_failure(state, "terminal"),
    }
}

pub(crate) fn share_action(state: &BrowserState) -> Result<FileAction, String> {
    let (path, pane, _) = context_item(state)?;
    let item = state
        .pane_items(pane)
        .iter()
        .find(|item| item.path == path)
        .ok_or_else(|| "The selected item changed; open its context menu again".to_owned())?;
    if item.is_directory && !item.is_app_bundle {
        return Err("Share is available only for files and application bundles".to_owned());
    }
    Ok(FileAction::Share {
        path,
        fixture_only: state.fixture_clipboard_only,
        fixture_failure: fixture_native_failure(state, "share"),
    })
}

pub(crate) fn package_contents_target(
    state: &BrowserState,
) -> Result<(String, ActivePane), String> {
    let (path, pane, _) = context_item(state)?;
    let is_app_bundle = state
        .pane_items(pane)
        .iter()
        .find(|item| item.path == path)
        .is_some_and(|item| item.is_app_bundle);
    if !is_app_bundle {
        return Err("Show Package Contents is available only for application bundles".to_owned());
    }
    Ok((path, pane))
}

fn fixture_native_failure(state: &BrowserState, action: &str) -> Option<String> {
    (state.fixture_clipboard_only && state.fixture_native_action_error.as_deref() == Some(action))
        .then(|| format!("injected {action} failure"))
}

pub(crate) fn duplicate_action(state: &BrowserState) -> Result<FileAction, String> {
    let (path, pane, _) = context_item(state)?;
    let available = state
        .pane_items(pane)
        .iter()
        .map(|item| item.path.as_str())
        .collect::<std::collections::HashSet<_>>();
    let selected = state
        .pane_selection(pane)
        .iter()
        .filter(|selected| available.contains(selected.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    let sources = if selected.iter().any(|selected| selected == &path) {
        selected
    } else {
        vec![path]
    };
    if sources.is_empty() {
        return Err("Select at least one item to duplicate".to_owned());
    }
    Ok(FileAction::Duplicate {
        sources,
        destination: state.pane_path(pane).to_owned(),
        operation_id: String::new(),
    })
}

pub(crate) fn copy_path_action(state: &BrowserState) -> Result<FileAction, String> {
    let (path, _, _) = context_item(state)?;
    Ok(FileAction::CopyPath {
        path,
        fixture_clipboard_only: state.fixture_clipboard_only,
    })
}

pub(crate) fn copy_inspector_value_action(
    state: &BrowserState,
    kind: TextCopyKind,
) -> Result<FileAction, String> {
    let item = active_selection_item(state)?;
    let pane = active_pane(state);
    let status_context = CopyTextStatusContext::Inspector {
        tab_id: state.active_tab_id.clone(),
        pane,
        pane_path: state.pane_path(pane).to_owned(),
        selected_path: item.path.clone(),
    };
    let text = match kind {
        TextCopyKind::Path => item.path.clone(),
        TextCopyKind::FileName => item.name.clone(),
        TextCopyKind::FileUri => file_uri_for_path(&item.path)?,
        TextCopyKind::FullPath => item.path.clone(),
    };
    Ok(text_copy_action(state, text, kind, status_context))
}

pub(crate) fn copy_properties_full_path_action(
    state: &BrowserState,
    path: String,
    status_context: CopyTextStatusContext,
) -> FileAction {
    text_copy_action(state, path, TextCopyKind::FullPath, status_context)
}

fn text_copy_action(
    state: &BrowserState,
    text: String,
    kind: TextCopyKind,
    status_context: CopyTextStatusContext,
) -> FileAction {
    FileAction::CopyText {
        text,
        kind,
        fixture_clipboard_only: state.fixture_clipboard_only,
        fixture_delay: state.fixture_copy_delay,
        status_context,
    }
}

fn active_pane(state: &BrowserState) -> ActivePane {
    if state.settings.dual_pane_enabled {
        state.settings.active_pane
    } else {
        ActivePane::Left
    }
}

fn active_selection_item(
    state: &BrowserState,
) -> Result<&iyeris_core::directory::FileItem, String> {
    let items = state.active_pane_items();
    let selection = state.active_pane_selection();
    if selection.len() != 1 {
        return Err(
            "Select exactly one item in the active pane to copy its path, name, or file URI".into(),
        );
    }
    items
        .iter()
        .find(|item| item.path == selection[0])
        .ok_or_else(|| "The selected item changed; select it again before copying".into())
}

fn file_uri_for_path(path: &str) -> Result<String, String> {
    if path
        .get(..7)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file://"))
    {
        return Ok(path.to_owned());
    }

    if let Some(unc_path) = strip_prefix_case_insensitive(path, r"\\?\UNC\") {
        return unc_file_uri(unc_path);
    }
    if let Some(path) = path.strip_prefix(r"\\?\")
        && is_windows_drive_path(path)
    {
        return file_uri_for_path(path);
    }

    if is_windows_drive_path(path) {
        let normalized = path.replace('\\', "/");
        let (drive, suffix) = normalized.split_at(2);
        return Ok(format!("file:///{drive}{}", encode_uri_path(suffix)));
    }

    let unc_path = path.strip_prefix("\\\\").or_else(|| {
        (cfg!(windows) && path.starts_with("//")).then(|| path.trim_start_matches('/'))
    });
    if let Some(unc_path) = unc_path {
        return unc_file_uri(unc_path);
    }

    if path.starts_with('/') {
        return Ok(format!("file://{}", encode_uri_path(path)));
    }

    Err("Cannot create a file URI from a relative path".into())
}

fn unc_file_uri(path: &str) -> Result<String, String> {
    let normalized = path.replace('\\', "/");
    let (server, share_path) = normalized
        .split_once('/')
        .unwrap_or((normalized.as_str(), ""));
    if server.is_empty() {
        return Err("Cannot create a file URI for a UNC path without a server name".into());
    }
    let host = encode_uri_component(server);
    let path = if share_path.is_empty() {
        "/".to_owned()
    } else {
        format!("/{}", encode_uri_path(share_path))
    };
    Ok(format!("file://{host}{path}"))
}

fn strip_prefix_case_insensitive<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    value
        .get(..prefix.len())
        .filter(|candidate| candidate.eq_ignore_ascii_case(prefix))
        .map(|_| &value[prefix.len()..])
}

fn is_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\')
}

fn encode_uri_path(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte == b'/' || is_unreserved(byte) {
            encoded.push(char::from(byte));
        } else {
            push_percent_encoded_byte(&mut encoded, byte);
        }
    }
    encoded
}

fn encode_uri_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if is_unreserved(byte) {
            encoded.push(char::from(byte));
        } else {
            push_percent_encoded_byte(&mut encoded, byte);
        }
    }
    encoded
}

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

fn push_percent_encoded_byte(encoded: &mut String, byte: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    encoded.push('%');
    encoded.push(char::from(HEX[(byte >> 4) as usize]));
    encoded.push(char::from(HEX[(byte & 0x0f) as usize]));
}

pub(crate) fn create_symbolic_link_action(state: &BrowserState) -> Result<FileAction, String> {
    let (target_path, _, item_name) = context_item(state)?;
    let parent = Path::new(&target_path)
        .parent()
        .ok_or_else(|| "Cannot determine the item's parent directory".to_owned())?;
    let name = symbolic_link_name(&item_name)?;
    let link_path = parent.join(name);
    Ok(FileAction::CreateSymlink {
        target_path,
        link_path: link_path.to_string_lossy().into_owned(),
    })
}

fn symbolic_link_name(source_name: &str) -> Result<String, String> {
    let preferred = format!("{source_name}{SYMBOLIC_LINK_SUFFIX}");
    if fits_component_limits(&preferred) {
        return Ok(preferred);
    }

    let (stem, extension) = split_extension(source_name);
    if let Some(extension) = extension {
        let name = bounded_name(stem, SYMBOLIC_LINK_SUFFIX, extension);
        if fits_component_limits(&name) {
            return Ok(name);
        }
    }

    let name = bounded_name(source_name, SYMBOLIC_LINK_SUFFIX, "");
    if fits_component_limits(&name) {
        return Ok(name);
    }

    Err("Cannot create a symbolic link: no name fits the filesystem's component limit".into())
}

fn split_extension(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(index) if index > 0 && index < name.len() - 1 => {
            (&name[..index], Some(&name[index..]))
        }
        _ => (name, None),
    }
}

fn bounded_name(stem: &str, suffix: &str, extension: &str) -> String {
    let bytes_left = MAX_COMPONENT_BYTES.saturating_sub(suffix.len() + extension.len());
    let utf16_left = MAX_COMPONENT_UTF16_UNITS
        .saturating_sub(suffix.encode_utf16().count() + extension.encode_utf16().count());
    let bounded_stem = prefix_within_limits(stem, bytes_left, utf16_left);
    let mut name = String::with_capacity(bounded_stem.len() + suffix.len() + extension.len());
    name.push_str(bounded_stem);
    name.push_str(suffix);
    name.push_str(extension);
    name
}

fn prefix_within_limits(value: &str, max_bytes: usize, max_utf16_units: usize) -> &str {
    let mut byte_end = 0;
    let mut bytes = 0;
    let mut utf16_units = 0;
    for (index, character) in value.char_indices() {
        let next_bytes = bytes + character.len_utf8();
        let next_utf16_units = utf16_units + character.len_utf16();
        if next_bytes > max_bytes || next_utf16_units > max_utf16_units {
            break;
        }
        bytes = next_bytes;
        utf16_units = next_utf16_units;
        byte_end = index + character.len_utf8();
    }
    &value[..byte_end]
}

fn fits_component_limits(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_COMPONENT_BYTES
        && name.encode_utf16().count() <= MAX_COMPONENT_UTF16_UNITS
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
}
