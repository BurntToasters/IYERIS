//! Typed v4 settings with a schema version and a one-way v3 importer.
//!
//! # Failure modes
//!
//! - `load_*`: a missing v4 file returns defaults. A v4 path that is not a
//!   regular file, exceeds 8 MiB, is not UTF-8/JSON, or has a missing, zero,
//!   or newer `schemaVersion` returns [`CoreError`].
//! - Field values that fail the v3 sanitizing rules fall back to that field's
//!   default; unknown keys are dropped.
//! - `save_*`: refuses to overwrite a v4 file whose `schemaVersion` is missing,
//!   zero, invalid, or newer than this build supports. Writes are atomic; a
//!   failed write leaves the previous file in place.
//! - `import_v3`: an existing v4 file is skipped. A missing v3 file writes v4
//!   defaults and reports `NoV3File`. Content problems (not a regular file or
//!   symlink, oversized, not UTF-8, not valid JSON) write defaults and report
//!   `V3Unreadable`; an I/O read failure returns the error without writing any
//!   v4 file, so the next launch retries. The v3 file is never written,
//!   renamed, or deleted.
//! - Path-provider and app-data-directory failures return [`CoreError`], as
//!   does an import that cannot write the v4 defaults.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::error::CoreError;
use crate::seams::PathProvider;
use crate::settings_v4_home::sanitize_home_settings;
use crate::settings_v4_types::sanitize_settings;

pub use crate::settings_v4_home::HomeSettings;
pub use crate::settings_v4_types::{
    ActivePane, ChecksumAlgorithm, CustomTheme, FileConflictBehavior, FolderIconStyle, GridColumns,
    ListColumnWidths, PreviewPanelPosition, SavedSearch, SavedSearchFilters, Settings, SortBy,
    SortOrder, StatusBarItems, Tab, TabState, Theme, ThumbnailQuality, UiDensity, UpdateChannel,
    ViewMode,
};

/// Current v4 settings schema written by this build.
pub const SCHEMA_VERSION: u32 = 1;

const MAX_SETTINGS_JSON_BYTES: u64 = 8 * 1024 * 1024;
const SETTINGS_V3_FILE: &str = "settings.json";
const SETTINGS_V4_FILE: &str = "settings.v4.json";
const HOME_SETTINGS_V3_FILE: &str = "home-settings.json";
const HOME_SETTINGS_V4_FILE: &str = "home-settings.v4.json";

/// What [`import_v3`] did with one v3 settings file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportOutcome {
    /// The v3 file was read, sanitized, and written to the v4 file.
    Imported,
    /// The v4 file already exists; nothing was read or written.
    AlreadyImported,
    /// There was no v3 file; v4 defaults were written.
    NoV3File,
    /// The v3 file had a content problem (not a regular file or symlink,
    /// oversized, not UTF-8, or invalid JSON); v4 defaults were written.
    V3Unreadable { reason: String },
}

/// Result of importing both v3 settings files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Outcome for `settings.json` to `settings.v4.json`.
    pub settings: ImportOutcome,
    /// Outcome for `home-settings.json` to `home-settings.v4.json`.
    pub home_settings: ImportOutcome,
}

/// Loads `settings.v4.json`, falling back to defaults when it does not exist.
///
/// Fails when the file exists but cannot be read or parsed, or when its
/// `schemaVersion` is missing, zero, or newer than [`SCHEMA_VERSION`].
pub fn load_settings(paths: &dyn PathProvider) -> Result<Settings, CoreError> {
    let path = app_data_dir(paths)?.join(SETTINGS_V4_FILE);
    let Some(text) = read_optional_text(&path)? else {
        return Ok(Settings::default());
    };
    Ok(sanitize_settings(&parse_v4(&path, &text)?))
}

/// Settings keys that are left out of a saved file while unset.
const OPTIONAL_SETTING_KEYS: &[&str] = &[
    "customTheme",
    "tabState",
    "listColumnWidths",
    "sidebarWidth",
    "previewPanelWidth",
    "inspectorWidth",
    "dualPanePath",
];

/// Largest settings export that [`import_settings_text`] accepts (v3's limit).
pub const MAX_SETTINGS_IMPORT_BYTES: u64 = 8 * 1024 * 1024;

/// Merges an exported settings file (v3 or v4 `Export Settings` JSON) over `current`, as v3's
/// import did: only keys `current` also has are taken, then the result is sanitized like a
/// loaded file. Returns the merged settings and how many keys were taken.
///
/// Fails when the text is not a JSON object or names no known setting.
pub fn import_settings_text(
    current: &Settings,
    text: &str,
) -> Result<(Settings, usize), CoreError> {
    if text.len() as u64 > MAX_SETTINGS_IMPORT_BYTES {
        return Err(CoreError::Message(
            "Settings file exceeds 8 MiB limit".to_string(),
        ));
    }
    let imported: Value = serde_json::from_str(text)
        .map_err(|_| CoreError::Message("Invalid settings file format".to_string()))?;
    let Value::Object(imported) = imported else {
        return Err(CoreError::Message(
            "Invalid settings file format".to_string(),
        ));
    };
    let Value::Object(mut merged) =
        serde_json::to_value(current).map_err(|error| CoreError::Message(error.to_string()))?
    else {
        return Err(CoreError::Message(
            "Current settings are not an object".to_string(),
        ));
    };
    let mut taken = 0;
    for (key, value) in imported {
        if key.starts_with('_') || key == "schemaVersion" {
            continue;
        }
        if let Some(slot) = merged.get_mut(&key) {
            *slot = value;
            taken += 1;
        } else if OPTIONAL_SETTING_KEYS.contains(&key.as_str()) {
            merged.insert(key, value);
            taken += 1;
        }
    }
    if taken == 0 {
        return Err(CoreError::Message(
            "No valid settings found in file".to_string(),
        ));
    }
    Ok((sanitize_settings(&Value::Object(merged)), taken))
}

/// Atomically writes `settings.v4.json` with the current schema version.
///
/// Refuses to overwrite a v4 file that this build cannot safely upgrade.
pub fn save_settings(paths: &dyn PathProvider, settings: &Settings) -> Result<(), CoreError> {
    let path = app_data_dir(paths)?.join(SETTINGS_V4_FILE);
    ensure_overwritable(&path)?;
    write_versioned(&path, settings)
}

/// Loads `home-settings.v4.json`, falling back to defaults when it does not
/// exist.
///
/// Fails under the same conditions as [`load_settings`].
pub fn load_home_settings(paths: &dyn PathProvider) -> Result<HomeSettings, CoreError> {
    let path = app_data_dir(paths)?.join(HOME_SETTINGS_V4_FILE);
    let Some(text) = read_optional_text(&path)? else {
        return Ok(HomeSettings::default());
    };
    Ok(sanitize_home_settings(&parse_v4(&path, &text)?))
}

/// Atomically writes `home-settings.v4.json` with the current schema version.
///
/// Refuses to overwrite a v4 file that this build cannot safely upgrade.
pub fn save_home_settings(
    paths: &dyn PathProvider,
    settings: &HomeSettings,
) -> Result<(), CoreError> {
    let path = app_data_dir(paths)?.join(HOME_SETTINGS_V4_FILE);
    ensure_overwritable(&path)?;
    write_versioned(&path, settings)
}

/// Imports the v3 files into v4 files without modifying the v3 files.
///
/// Each file is handled independently. Existing v4 files are left alone; this
/// function never overwrites them. An I/O failure reading a v3 file returns
/// the error without writing a v4 file so a later run retries; content
/// problems write defaults and report [`ImportOutcome::V3Unreadable`]. A
/// failed v4 write aborts the import.
pub fn import_v3(paths: &dyn PathProvider) -> Result<ImportReport, CoreError> {
    let directory = app_data_dir(paths)?;
    Ok(ImportReport {
        settings: import_one(
            &directory,
            SETTINGS_V3_FILE,
            SETTINGS_V4_FILE,
            Settings::default,
            sanitize_settings,
        )?,
        home_settings: import_one(
            &directory,
            HOME_SETTINGS_V3_FILE,
            HOME_SETTINGS_V4_FILE,
            HomeSettings::default,
            sanitize_home_settings,
        )?,
    })
}

fn import_one<T: Serialize>(
    directory: &Path,
    v3_name: &str,
    v4_name: &str,
    default: fn() -> T,
    sanitize: fn(&Value) -> T,
) -> Result<ImportOutcome, CoreError> {
    let v4_path = directory.join(v4_name);
    if path_exists(&v4_path)? {
        return Ok(ImportOutcome::AlreadyImported);
    }
    let v3_path = directory.join(v3_name);
    let text = match read_optional_text_classified(&v3_path) {
        Ok(Some(text)) => text,
        Ok(None) => {
            write_versioned(&v4_path, &default())?;
            return Ok(ImportOutcome::NoV3File);
        }
        Err(ReadFailure::Io(error)) => return Err(error),
        Err(ReadFailure::Content(reason)) => {
            write_versioned(&v4_path, &default())?;
            return Ok(ImportOutcome::V3Unreadable { reason });
        }
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(raw) => {
            write_versioned(&v4_path, &sanitize(&raw))?;
            Ok(ImportOutcome::Imported)
        }
        Err(error) => {
            write_versioned(&v4_path, &default())?;
            Ok(ImportOutcome::V3Unreadable {
                reason: format!("{} is not valid JSON: {}", v3_path.display(), error),
            })
        }
    }
}

fn app_data_dir(paths: &dyn PathProvider) -> Result<PathBuf, CoreError> {
    let directory = paths.app_data_dir()?;
    crate::ensure_app_state_directory(&directory, "Settings directory").map_err(CoreError::Message)
}

fn path_exists(path: &Path) -> Result<bool, CoreError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(source) => Err(CoreError::Io {
            path: Some(path.to_path_buf()),
            source,
        }),
    }
}

/// Read errors split into retryable I/O and v3 content problems.
enum ReadFailure {
    /// The OS refused or failed the read; leave the v4 file absent and retry.
    Io(CoreError),
    /// A content problem v3 would also reject; import writes defaults.
    Content(String),
}

impl ReadFailure {
    fn into_core(self) -> CoreError {
        match self {
            Self::Io(error) => error,
            Self::Content(reason) => CoreError::Message(reason),
        }
    }
}

fn read_optional_text(path: &Path) -> Result<Option<String>, CoreError> {
    read_optional_text_classified(path).map_err(ReadFailure::into_core)
}

fn read_optional_text_classified(path: &Path) -> Result<Option<String>, ReadFailure> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ReadFailure::Io(CoreError::Io {
                path: Some(path.to_path_buf()),
                source,
            }));
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(ReadFailure::Content(format!(
            "Refusing to read {}: not a regular file",
            path.display()
        )));
    }
    if metadata.len() > MAX_SETTINGS_JSON_BYTES {
        return Err(ReadFailure::Content(too_large(path)));
    }
    // An open failure is treated as retryable even when it is a permissions
    // error; only content the v3 app would also reject writes defaults.
    let file = crate::file_operations::open_regular_read(path)
        .map_err(|reason| ReadFailure::Io(CoreError::Message(reason)))?;
    let mut bytes = Vec::with_capacity(metadata.len().min(MAX_SETTINGS_JSON_BYTES) as usize);
    file.take(MAX_SETTINGS_JSON_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|source| {
            ReadFailure::Io(CoreError::Io {
                path: Some(path.to_path_buf()),
                source,
            })
        })?;
    if bytes.len() as u64 > MAX_SETTINGS_JSON_BYTES {
        return Err(ReadFailure::Content(too_large(path)));
    }
    String::from_utf8(bytes).map(Some).map_err(|error| {
        ReadFailure::Content(format!("{} is not valid UTF-8: {}", path.display(), error))
    })
}

fn too_large(path: &Path) -> String {
    format!(
        "{} exceeds the {} byte settings limit",
        path.display(),
        MAX_SETTINGS_JSON_BYTES
    )
}

fn parse_v4(path: &Path, text: &str) -> Result<Value, CoreError> {
    let value: Value = serde_json::from_str(text).map_err(|error| {
        CoreError::Message(format!("{} is not valid JSON: {}", path.display(), error))
    })?;
    check_schema_version(path, &value)?;
    Ok(value)
}

fn check_schema_version(path: &Path, value: &Value) -> Result<(), CoreError> {
    let Some(version) = value.get("schemaVersion").and_then(Value::as_u64) else {
        return Err(CoreError::Message(format!(
            "{} is missing a valid schemaVersion; this build did not write it",
            path.display()
        )));
    };
    if version == 0 {
        return Err(CoreError::Message(format!(
            "{} has schemaVersion 0; this build did not write it",
            path.display()
        )));
    }
    if version > u64::from(SCHEMA_VERSION) {
        return Err(CoreError::Message(format!(
            "{} has schemaVersion {}, but this build supports {}",
            path.display(),
            version,
            SCHEMA_VERSION
        )));
    }
    Ok(())
}

fn ensure_overwritable(path: &Path) -> Result<(), CoreError> {
    let Some(text) = read_optional_text(path)? else {
        return Ok(());
    };
    parse_v4(path, &text).map(|_| ())
}

fn versioned_value<T: Serialize>(settings: &T) -> Result<Value, CoreError> {
    let serialized = serde_json::to_value(settings)
        .map_err(|error| CoreError::Message(format!("Failed to serialize settings: {}", error)))?;
    let Value::Object(mut object) = serialized else {
        return Err(CoreError::Message(
            "Settings did not serialize to a JSON object".to_string(),
        ));
    };
    object.insert("schemaVersion".to_string(), Value::from(SCHEMA_VERSION));
    Ok(Value::Object(object))
}

fn write_versioned<T: Serialize>(path: &Path, settings: &T) -> Result<(), CoreError> {
    write_json_atomic(path, &versioned_value(settings)?)
}

fn write_json_atomic(path: &Path, value: &Value) -> Result<(), CoreError> {
    let data = serde_json::to_vec(value).map_err(|error| {
        CoreError::Message(format!("Failed to serialize settings JSON: {}", error))
    })?;
    if data.len() as u64 > MAX_SETTINGS_JSON_BYTES {
        return Err(CoreError::Message(format!(
            "Settings payload exceeds the {} byte limit",
            MAX_SETTINGS_JSON_BYTES
        )));
    }
    let (temporary, mut file) =
        crate::create_secure_temp_file(path, "settings-v4").map_err(CoreError::Message)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Restrict the staging file before writing so a crash cannot leave
        // private settings readable under the process umask.
        if let Err(error) = file.set_permissions(fs::Permissions::from_mode(0o600)) {
            drop(file);
            let _ = fs::remove_file(&temporary);
            return Err(CoreError::Message(format!(
                "Failed to secure settings temporary file: {}",
                error
            )));
        }
    }
    let write_result = (|| -> std::io::Result<()> {
        file.write_all(&data)?;
        file.sync_all()
    })();
    drop(file);
    if let Err(source) = write_result {
        let _ = fs::remove_file(&temporary);
        return Err(CoreError::Io {
            path: Some(path.to_path_buf()),
            source,
        });
    }
    crate::atomic_replace_file(&temporary, path)
        .inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
        .map_err(CoreError::Message)
}
