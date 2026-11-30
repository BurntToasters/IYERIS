//! Directory listing, drive discovery, disk space, and folder sizes.
//!
//! # Failure modes
//!
//! Public fallible functions return `Result<_, CoreError>` and report every
//! failure as `CoreError::Message`, so `Display` stays byte-identical to v3.
//!
//! - `get_directory_contents`: "Directory operation ID is too long", path
//!   validation text from `validate_existing_path` ("Directory path ..."),
//!   "Failed to read directory: {io}", and a panicked task's text. A cancel
//!   observed mid-scan still returns the items collected so far.
//! - `get_drives` / `get_drive_info`: only a panicked task fails; a drive
//!   whose space cannot be queried reports zero space instead.
//! - `get_home_directory` / `get_special_directory`: "Could not determine
//!   home directory", "Could not determine user directories", "Unknown
//!   special directory: {name}".
//! - `get_disk_space`: "Drive path ..." validation text and the free-space
//!   query's I/O text.
//! - `calculate_folder_size`: "Folder-size operation ID is required and must
//!   be at most 256 bytes", "Folder path ..." validation text, "Folder size
//!   scan exceeds entry limit (2000000)", "Calculation cancelled", and a
//!   panicked task's text.
//! - `cancel_directory_contents` / `cancel_folder_size_calculation`: never
//!   fail; no `Cancelled` variant is constructed, cancellation keeps v3 text.

use crate::cancellation::{is_cancelled, CancellationRegistry, CancellationToken};
use crate::error::CoreError;
use crate::seams::EventSink;
use serde::Serialize;
use std::fs;
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};
use walkdir::WalkDir;

static ACTIVE_FOLDER_CALCS: std::sync::LazyLock<CancellationRegistry> =
    std::sync::LazyLock::new(CancellationRegistry::default);
static ACTIVE_DIRECTORY_LISTINGS: std::sync::LazyLock<CancellationRegistry> =
    std::sync::LazyLock::new(CancellationRegistry::default);
const MAX_DIRECTORY_SCAN_ENTRIES: usize = 1_000_000;
const MAX_FOLDER_SIZE_ENTRIES: u64 = 2_000_000;

fn register_optional_operation(
    registry: &CancellationRegistry,
    operation_id: &str,
) -> Result<Option<CancellationToken>, String> {
    if operation_id.is_empty() {
        return Ok(None);
    }
    registry
        .register(operation_id)
        .ok_or_else(|| "Directory operation ID is too long".to_string())
        .map(Some)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSizeResult {
    pub total_size: u64,
    pub file_count: u64,
    pub folder_count: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileItem {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
    pub is_symlink: bool,
    pub is_broken_symlink: bool,
    pub is_app_bundle: bool,
    pub is_shortcut: bool,
    pub is_desktop_entry: bool,
    pub symlink_target: Option<String>,
    pub is_hidden: bool,
    pub size: u64,
    pub modified: f64,
    pub created: f64,
    #[serde(skip)]
    pub accessed: Option<f64>,
    pub extension: String,
    #[cfg(unix)]
    pub permissions: u32,
    #[cfg(not(unix))]
    pub permissions: u32,
    pub readonly: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub name: String,
    pub mount_point: String,
    pub total_space: u64,
    pub available_space: u64,
    pub fs_type: String,
    pub is_removable: bool,
}

#[cfg(target_os = "windows")]
fn normalize_windows_disk_query_path(path: &std::path::Path) -> String {
    let mut value = path.to_string_lossy().replace('/', "\\");
    if let Some(stripped) = value.strip_prefix(r"\\?\UNC\") {
        value = format!(r"\\{}", stripped);
    } else if let Some(stripped) = value.strip_prefix(r"\\?\") {
        value = stripped.to_string();
    }
    if value.len() == 2 && value.as_bytes()[1] == b':' {
        value.push('\\');
    }
    value
}

#[cfg(target_os = "windows")]
fn windows_drive_space(path: &std::path::Path) -> Option<(u64, u64)> {
    use std::ffi::OsStr;
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let query_path = normalize_windows_disk_query_path(path);
    if query_path.is_empty() {
        return None;
    }
    let wide_path: Vec<u16> = OsStr::new(&query_path)
        .encode_wide()
        .chain(once(0))
        .collect();

    let mut free_to_caller: u64 = 0;
    let mut total_space: u64 = 0;
    let mut total_free_space: u64 = 0;
    let result = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide_path.as_ptr()),
            Some(&mut free_to_caller),
            Some(&mut total_space),
            Some(&mut total_free_space),
        )
    };
    if result.is_err() {
        return None;
    }
    Some((total_space, free_to_caller))
}

fn query_disk_space(path: &std::path::Path) -> Result<(u64, u64), String> {
    #[cfg(target_os = "windows")]
    {
        if let Some(space) = windows_drive_space(path) {
            return Ok(space);
        }
    }
    let total = fs2::total_space(path).map_err(|e| e.to_string())?;
    let available = fs2::available_space(path).map_err(|e| e.to_string())?;
    Ok((total, available))
}

#[cfg(target_os = "windows")]
fn windows_logical_drive_mounts() -> Vec<String> {
    use windows::Win32::Storage::FileSystem::GetLogicalDrives;

    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Vec::new();
    }

    let mut mounts = Vec::new();
    for bit in 0..26u32 {
        if mask & (1 << bit) != 0 {
            let letter = (b'A' + bit as u8) as char;
            mounts.push(format!("{}:\\", letter));
        }
    }
    mounts
}

fn drive_space(mount_point: &str) -> (u64, u64) {
    let path = std::path::Path::new(mount_point);
    query_disk_space(path).unwrap_or((0, 0))
}

fn build_drive(
    name: String,
    mount_point: String,
    fs_type: String,
    is_removable: bool,
) -> DriveInfo {
    let (total_space, available_space) = drive_space(&mount_point);
    DriveInfo {
        name,
        mount_point,
        total_space,
        available_space,
        fs_type,
        is_removable,
    }
}

fn is_hidden(name: &str, _path: &std::path::Path) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(meta) = _path.metadata() {
            return meta.file_attributes() & 0x2 != 0;
        }
    }
    false
}

fn detect_special_file_flags(path: &std::path::Path, is_directory: bool) -> (bool, bool, bool) {
    let name_lower = path
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.to_ascii_lowercase())
        .unwrap_or_default();

    #[cfg(target_os = "macos")]
    let is_app_bundle = is_directory && name_lower.ends_with(".app");
    #[cfg(not(target_os = "macos"))]
    let is_app_bundle = false;

    #[cfg(target_os = "windows")]
    let is_shortcut = !is_directory && name_lower.ends_with(".lnk");
    #[cfg(not(target_os = "windows"))]
    let is_shortcut = false;

    #[cfg(target_os = "linux")]
    let is_desktop_entry = !is_directory && name_lower.ends_with(".desktop");
    #[cfg(not(target_os = "linux"))]
    let is_desktop_entry = false;

    (is_app_bundle, is_shortcut, is_desktop_entry)
}

fn read_symlink_info(path: &std::path::Path, meta: &fs::Metadata) -> (Option<String>, bool) {
    if !meta.file_type().is_symlink() {
        return (None, false);
    }

    match fs::read_link(path) {
        Ok(target) => {
            let resolved_target = if target.is_absolute() {
                target.clone()
            } else {
                path.parent()
                    .unwrap_or_else(|| std::path::Path::new(""))
                    .join(&target)
            };
            (
                Some(target.to_string_lossy().to_string()),
                !resolved_target.exists(),
            )
        }
        Err(_) => (None, true),
    }
}

fn metadata_to_file_item(path: &std::path::Path, meta: &fs::Metadata) -> FileItem {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .unwrap_or_default();
    let epoch_millis = |result: std::io::Result<std::time::SystemTime>| {
        result
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|duration| duration.as_secs_f64() * 1000.0)
    };

    #[cfg(unix)]
    let permissions = {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode()
    };
    #[cfg(not(unix))]
    let permissions = 0u32;

    let is_symlink = meta.file_type().is_symlink();
    let (symlink_target, is_broken_symlink) = read_symlink_info(path, meta);
    // For symlinks to directories, follow the link so is_directory is correct for navigation
    let is_directory = if is_symlink {
        fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false)
    } else {
        meta.is_dir()
    };
    let (is_app_bundle, is_shortcut, is_desktop_entry) =
        detect_special_file_flags(path, is_directory);

    FileItem {
        name: name.clone(),
        path: path.to_string_lossy().to_string(),
        is_directory,
        is_symlink,
        is_broken_symlink,
        is_app_bundle,
        is_shortcut,
        is_desktop_entry,
        symlink_target,
        is_hidden: is_hidden(&name, path),
        size: meta.len(),
        modified: epoch_millis(meta.modified()).unwrap_or_default(),
        created: epoch_millis(meta.created()).unwrap_or_default(),
        accessed: epoch_millis(meta.accessed()),
        extension,
        permissions,
        readonly: meta.permissions().readonly(),
    }
}

pub async fn get_directory_contents(
    dir_path: String,
    operation_id: Option<String>,
    include_hidden: Option<bool>,
    _stream_only: Option<bool>,
    sink: Arc<dyn EventSink>,
) -> Result<Vec<FileItem>, CoreError> {
    let started_at = Instant::now();
    log::debug!(
        "[Directory] get_directory_contents request: path={} op={:?} include_hidden={:?}",
        dir_path,
        operation_id,
        include_hidden
    );
    let op_id = operation_id.unwrap_or_default();
    let cancellation = register_optional_operation(&ACTIVE_DIRECTORY_LISTINGS, &op_id)?;
    let path = match crate::validate_existing_path(&dir_path, "Directory") {
        Ok(path) => path,
        Err(error) => {
            ACTIVE_DIRECTORY_LISTINGS.finish(&op_id, cancellation.as_ref());
            return Err(CoreError::Message(error));
        }
    };
    let show_hidden = include_hidden.unwrap_or(false);

    let listing_op_id = op_id.clone();
    let listing_cancellation = cancellation.clone();
    let progress_path = dir_path.clone();

    let result = tokio::task::spawn_blocking(move || -> Result<Vec<FileItem>, CoreError> {
        let entries =
            fs::read_dir(&path).map_err(|e| format!("Failed to read directory: {}", e))?;
        let mut items = Vec::new();
        let mut loaded: usize = 0;
        let mut scanned: usize = 0;

        for entry in entries.filter_map(|e| {
            e.map_err(|err| log::warn!("[Directory] read_dir entry error: {}", err))
                .ok()
        }) {
            scanned += 1;
            if scanned > MAX_DIRECTORY_SCAN_ENTRIES {
                log::warn!(
                    "[Directory] directory scan capped at {} entries: {}",
                    MAX_DIRECTORY_SCAN_ENTRIES,
                    progress_path
                );
                sink.emit(
                    "directory-truncated",
                    serde_json::json!({ "dirPath": progress_path, "count": loaded }),
                );
                break;
            }
            if is_cancelled(listing_cancellation.as_ref()) {
                log::debug!(
                    "[Directory] get_directory_contents cancelled mid-scan: op={} loaded={}",
                    listing_op_id,
                    loaded
                );
                break;
            }

            let entry_path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();

            if !show_hidden && is_hidden(&name, &entry_path) {
                continue;
            }

            let meta = match fs::symlink_metadata(&entry_path) {
                Ok(m) => m,
                Err(_) => continue,
            };

            items.push(metadata_to_file_item(&entry_path, &meta));
            loaded += 1;

            if loaded >= 100_000 {
                log::warn!(
                    "[Directory] directory listing capped at 100,000 entries: {}",
                    progress_path
                );
                sink.emit(
                    "directory-truncated",
                    serde_json::json!({ "dirPath": progress_path, "count": loaded }),
                );
                break;
            }

            if loaded.is_multiple_of(200) {
                sink.emit(
                    "directory-contents-progress",
                    serde_json::json!({
                        "dirPath": progress_path,
                        "loaded": loaded,
                        "operationId": listing_op_id,
                    }),
                );
            }
        }

        sink.emit(
            "directory-contents-progress",
            serde_json::json!({
                "dirPath": progress_path,
                "loaded": loaded,
                "operationId": listing_op_id,
            }),
        );

        Ok(items)
    })
    .await;

    ACTIVE_DIRECTORY_LISTINGS.finish(&op_id, cancellation.as_ref());

    let result = result.map_err(|e| e.to_string())?;

    match &result {
        Ok(items) => {
            let elapsed_ms = started_at.elapsed().as_millis();
            log::debug!(
                "[Directory] get_directory_contents completed: path={} op={} items={} show_hidden={} elapsed={}ms",
                dir_path,
                if op_id.is_empty() { "<none>" } else { &op_id },
                items.len(),
                show_hidden,
                elapsed_ms
            );
        }
        Err(error) => {
            let elapsed_ms = started_at.elapsed().as_millis();
            log::warn!(
                "[Directory] get_directory_contents failed: path={} op={} elapsed={}ms error={}",
                dir_path,
                if op_id.is_empty() { "<none>" } else { &op_id },
                elapsed_ms,
                error
            );
        }
    }

    result
}

pub async fn cancel_directory_contents(operation_id: String) -> Result<(), CoreError> {
    log::debug!(
        "[Directory] cancel_directory_contents request: op={}",
        operation_id
    );
    ACTIVE_DIRECTORY_LISTINGS.cancel(&operation_id);
    Ok(())
}

pub async fn get_drives() -> Result<Vec<DriveInfo>, CoreError> {
    let started_at = Instant::now();
    log::debug!("[Directory] get_drives request");
    tokio::task::spawn_blocking(|| -> Result<Vec<DriveInfo>, CoreError> {
        let mut drives = Vec::new();

        #[cfg(target_os = "windows")]
        {
            let mounts = windows_logical_drive_mounts();
            if !mounts.is_empty() {
                for mount in mounts {
                    let letter = mount.chars().next().unwrap_or('?');
                    drives.push(build_drive(
                        format!("{}: Drive", letter),
                        mount,
                        String::new(),
                        false,
                    ));
                }
            } else {
                for letter in b'A'..=b'Z' {
                    let mount = format!("{}:\\", letter as char);
                    let path = std::path::Path::new(&mount);
                    if path.exists() {
                        drives.push(build_drive(
                            format!("{}: Drive", letter as char),
                            mount,
                            String::new(),
                            false,
                        ));
                    }
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            drives.push(build_drive(
                "Macintosh HD".into(),
                "/".into(),
                "apfs".into(),
                false,
            ));
            if let Ok(entries) = fs::read_dir("/Volumes") {
                for entry in entries.filter_map(|e| {
                    e.map_err(|err| log::warn!("[Directory] /Volumes entry error: {}", err))
                        .ok()
                }) {
                    let mount = entry.path().to_string_lossy().to_string();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name != "Macintosh HD" {
                        drives.push(build_drive(name, mount, String::new(), true));
                    }
                }
            }
        }

        #[cfg(target_os = "linux")]
        {
            drives.push(build_drive("Root".into(), "/".into(), "ext4".into(), false));
            let home = directories::BaseDirs::new()
                .map(|b| b.home_dir().to_string_lossy().to_string())
                .unwrap_or_else(|| std::env::var("HOME").unwrap_or_default());
            if !home.is_empty() && home != "/" {
                drives.push(build_drive("Home".into(), home, String::new(), false));
            }
            for mount_dir in &["/media", "/mnt", "/run/media"] {
                if let Ok(entries) = fs::read_dir(mount_dir) {
                    for entry in entries.filter_map(|e| {
                        e.map_err(|err| {
                            log::warn!("[Directory] {} entry error: {}", mount_dir, err)
                        })
                        .ok()
                    }) {
                        let entry_path = entry.path();
                        let mount = entry_path.to_string_lossy().to_string();
                        let name = entry.file_name().to_string_lossy().to_string();
                        if !drives.iter().any(|d| d.mount_point == mount) && entry_path.is_dir() {
                            if *mount_dir == "/run/media" {
                                // /run/media/<user>/<device> — enumerate subdirectories
                                if let Ok(sub_entries) = fs::read_dir(&entry_path) {
                                    for sub_entry in sub_entries.filter_map(|e| e.ok()) {
                                        let sub_mount =
                                            sub_entry.path().to_string_lossy().to_string();
                                        let sub_name =
                                            sub_entry.file_name().to_string_lossy().to_string();
                                        if !drives.iter().any(|d| d.mount_point == sub_mount) {
                                            drives.push(build_drive(
                                                sub_name,
                                                sub_mount,
                                                String::new(),
                                                true,
                                            ));
                                        }
                                    }
                                }
                            } else {
                                drives.push(build_drive(name, mount, String::new(), true));
                            }
                        }
                    }
                }
            }
        }

        Ok(drives)
    })
    .await
    .map_err(|e| e.to_string())
    .inspect(|result| {
        if let Ok(drives) = result {
            log::debug!(
                "[Directory] get_drives completed: count={} elapsed={}ms",
                drives.len(),
                started_at.elapsed().as_millis()
            );
        }
    })?
}

pub async fn get_drive_info() -> Result<Vec<DriveInfo>, CoreError> {
    let drives = get_drives().await?;
    log::debug!(
        "[Directory] get_drive_info returning {} drives",
        drives.len()
    );
    Ok(drives)
}

pub async fn get_home_directory() -> Result<String, CoreError> {
    tokio::task::spawn_blocking(get_home_directory_sync)
        .await
        .map_err(|error| error.to_string())?
        .map_err(CoreError::Message)
}

fn get_home_directory_sync() -> Result<String, String> {
    directories::UserDirs::new()
        .map(|d| d.home_dir().to_string_lossy().to_string())
        .ok_or_else(|| "Could not determine home directory".into())
}

pub async fn get_special_directory(directory: String) -> Result<String, CoreError> {
    tokio::task::spawn_blocking(move || get_special_directory_sync(directory))
        .await
        .map_err(|error| error.to_string())?
        .map_err(CoreError::Message)
}

fn get_special_directory_sync(directory: String) -> Result<String, String> {
    let user_dirs = directories::UserDirs::new()
        .ok_or_else(|| "Could not determine user directories".to_string())?;

    let path = match directory.as_str() {
        "home" => Some(user_dirs.home_dir().to_path_buf()),
        "desktop" => user_dirs.desktop_dir().map(|p| p.to_path_buf()),
        "documents" => user_dirs.document_dir().map(|p| p.to_path_buf()),
        "downloads" => user_dirs.download_dir().map(|p| p.to_path_buf()),
        "music" => user_dirs.audio_dir().map(|p| p.to_path_buf()),
        "pictures" => user_dirs.picture_dir().map(|p| p.to_path_buf()),
        "videos" => user_dirs.video_dir().map(|p| p.to_path_buf()),
        _ => None,
    };

    path.map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| format!("Unknown special directory: {}", directory))
}

pub async fn get_disk_space(drive_path: String) -> Result<serde_json::Value, CoreError> {
    let started_at = Instant::now();
    log::debug!("[Directory] get_disk_space request: {}", drive_path);
    let path = crate::validate_existing_path(&drive_path, "Drive")?;
    let path_display = path.to_string_lossy().to_string();
    tokio::task::spawn_blocking(move || -> Result<serde_json::Value, CoreError> {
        let (total, free) = query_disk_space(&path)?;
        log::debug!(
            "[Directory] get_disk_space result: path={} total={} free={}",
            path_display,
            total,
            free
        );
        Ok(serde_json::json!({
            "total": total,
            "free": free,
            "used": total.saturating_sub(free),
            "path": path.to_string_lossy(),
        }))
    })
    .await
    .map_err(|e| e.to_string())
    .inspect(|result| {
        if result.is_ok() {
            log::debug!(
                "[Directory] get_disk_space completed in {}ms for {}",
                started_at.elapsed().as_millis(),
                drive_path
            );
        }
    })?
}

pub async fn calculate_folder_size(
    folder_path: String,
    operation_id: String,
    sink: Arc<dyn EventSink>,
) -> Result<FolderSizeResult, CoreError> {
    let cancellation = ACTIVE_FOLDER_CALCS
        .register(&operation_id)
        .ok_or_else(|| {
            "Folder-size operation ID is required and must be at most 256 bytes".to_string()
        })
        .map(Some)?;
    let path = match crate::validate_existing_path(&folder_path, "Folder") {
        Ok(path) => path,
        Err(error) => {
            ACTIVE_FOLDER_CALCS.finish(&operation_id, cancellation.as_ref());
            return Err(CoreError::Message(error));
        }
    };

    let op_id = operation_id.clone();
    let scan_cancellation = cancellation.clone();
    let result = tokio::task::spawn_blocking(move || -> Result<FolderSizeResult, CoreError> {
        let mut total: u64 = 0;
        let mut file_count: u64 = 0;
        let mut folder_count: u64 = 0;
        let mut scanned_entries: u64 = 0;

        for entry in WalkDir::new(&path).into_iter().filter_map(|e| {
            e.map_err(|err| log::warn!("[Directory] folder size walk error: {}", err))
                .ok()
        }) {
            scanned_entries = scanned_entries.saturating_add(1);
            if scanned_entries > MAX_FOLDER_SIZE_ENTRIES {
                return Err(CoreError::Message(format!(
                    "Folder size scan exceeds entry limit ({})",
                    MAX_FOLDER_SIZE_ENTRIES
                )));
            }
            if is_cancelled(scan_cancellation.as_ref()) {
                return Err(CoreError::Message("Calculation cancelled".to_string()));
            }

            // WalkDir does not descend into links, so inspect each entry with
            // lstat semantics too. Following a symlink here would count an
            // external target (and produce surprising folder sizes) even
            // though the traversal itself is link-safe.
            if let Ok(meta) = fs::symlink_metadata(entry.path()) {
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_file() {
                    total = total.saturating_add(meta.len());
                    file_count += 1;
                    if file_count.is_multiple_of(500) {
                        sink.emit(
                            "folder-size-progress",
                            serde_json::json!({
                                "operationId": op_id,
                                "size": total,
                                "files": file_count,
                            }),
                        );
                    }
                } else if meta.is_dir() {
                    folder_count += 1;
                }
            }
        }

        Ok(FolderSizeResult {
            total_size: total,
            file_count,
            folder_count,
        })
    })
    .await;

    ACTIVE_FOLDER_CALCS.finish(&operation_id, cancellation.as_ref());

    result.map_err(|e| e.to_string())?
}

pub async fn cancel_folder_size_calculation(operation_id: String) -> Result<(), CoreError> {
    ACTIVE_FOLDER_CALCS.cancel(&operation_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn dotfiles_are_hidden() {
        assert!(is_hidden(".bashrc", Path::new("/home/u/.bashrc")));
        assert!(is_hidden(".git", Path::new("/repo/.git")));
    }

    #[test]
    fn regular_files_are_not_hidden() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("visible.txt");
        std::fs::write(&p, "x").unwrap();
        assert!(!is_hidden("visible.txt", &p));
    }
}
