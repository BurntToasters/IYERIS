//! Pure helpers for reading launch arguments and early settings.
//!
//! Launch arguments accept existing absolute paths and local file URIs.
//!
//! # Failure modes
//!
//! `early_settings_path` returns `None` when the app data directory cannot be
//! resolved (for example HOME is unset on Unix). It never creates or checks the
//! path. `read_early_setting_bool` also returns `false` when the file is
//! missing, unreadable, larger than 8 MiB, not valid JSON, or the key is not a
//! boolean, so callers cannot tell an absent setting from an unreadable one.

use std::io::Read;
use std::path::PathBuf;

use crate::seams::{PathProvider, StdPathProvider};

/// Location of the early settings file used before the app is initialized.
pub fn early_settings_path() -> Option<PathBuf> {
    StdPathProvider
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("settings.json"))
}

pub fn read_early_setting_bool(key: &str) -> bool {
    early_settings_path()
        .and_then(|path| {
            let file = crate::file_operations::open_regular_read(&path).ok()?;
            let size = file.metadata().ok()?.len();
            const MAX_EARLY_SETTINGS_BYTES: u64 = 8 * 1024 * 1024;
            if size > MAX_EARLY_SETTINGS_BYTES {
                return None;
            }
            let mut content = String::with_capacity(size as usize);
            file.take(MAX_EARLY_SETTINGS_BYTES.saturating_add(1))
                .read_to_string(&mut content)
                .ok()?;
            (content.len() as u64 <= MAX_EARLY_SETTINGS_BYTES).then_some(content)
        })
        .and_then(|content| serde_json::from_str::<serde_json::Value>(&content).ok())
        .and_then(|json| json.get(key).and_then(|v| v.as_bool()))
        .unwrap_or(false)
}

pub fn has_minimized_launch_arg(args: &[String]) -> bool {
    args.iter().any(|a| a == "--minimized" || a == "--hidden")
}

/// M7: returns a path passed in argv to a single-instance / startup launch,
/// after additional sanity checks. Previously any absolute existing path was
/// accepted; the frontend would then navigate the user to whatever showed up.
/// We now also:
///  * reject NUL bytes and non-whitespace control characters
///  * canonicalize and require the target to exist
///
/// Arguments arrive through argv rather than a shell, so shell-looking
/// characters (and newlines, which are valid filenames) are allowed.
pub fn first_open_path_arg(args: &[String]) -> Option<String> {
    for arg in args.iter().skip(1) {
        if arg.starts_with("--") {
            continue;
        }
        let path = local_file_uri_path(arg).unwrap_or_else(|| PathBuf::from(arg));
        if path
            .to_string_lossy()
            .chars()
            .any(|c| c == '\0' || (c.is_control() && !matches!(c, '\t' | '\n' | '\r')))
        {
            log::warn!("[SingleInstance] rejecting arg with control character");
            continue;
        }
        if !path.is_absolute() {
            continue;
        }
        match path.canonicalize() {
            Ok(canonical) if canonical.exists() => {
                return Some(canonical.to_string_lossy().to_string());
            }
            _ => continue,
        }
    }
    None
}

fn local_file_uri_path(value: &str) -> Option<PathBuf> {
    let (scheme, rest) = value.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("file") {
        return None;
    }
    if rest.contains('?') || rest.contains('#') {
        return None;
    }
    let slash = rest.find('/')?;
    let authority = &rest[..slash];
    if !authority.is_empty() && !authority.eq_ignore_ascii_case("localhost") {
        return None;
    }

    let encoded_path = &rest[slash..];
    let mut decoded = Vec::with_capacity(encoded_path.len());
    let bytes = encoded_path.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = hex_value(*bytes.get(index + 1)?)?;
            let low = hex_value(*bytes.get(index + 2)?)?;
            decoded.push(high << 4 | low);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    let decoded = String::from_utf8(decoded).ok()?;
    if decoded.starts_with("//") {
        return None;
    }
    #[cfg(windows)]
    let decoded = {
        let drive_path = decoded.strip_prefix('/')?;
        let bytes = drive_path.as_bytes();
        if !bytes.first()?.is_ascii_alphabetic() || bytes.get(1..3) != Some(b":/") {
            return None;
        }
        drive_path
    };
    let path = PathBuf::from(decoded);
    path.is_absolute().then_some(path)
}

fn hex_value(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
