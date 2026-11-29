//! V4-only profile-scoped process instance locking.

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;

use fs2::FileExt as Fs2FileExt;

use crate::error::CoreError;
use crate::seams::PathProvider;

const INSTANCE_LOCK_FILE: &str = ".iyeris-v4-instance.lock";
const CONTENTION_MESSAGE: &str = "Another IYERIS v4 instance is already running";

/// Holds the operating-system lock for one v4 app-data profile.
///
/// Keep this value alive for the host process lifetime. Dropping it releases
/// the advisory lock but deliberately leaves the lock file in place.
#[must_use = "dropping the instance guard releases the v4 profile lock"]
pub struct InstanceGuard {
    _file: File,
}

/// Acquires the advisory exclusive lock for the v4 profile supplied by `paths`.
///
/// The lock path is distinct from v3's files and is based on the canonical
/// app-data directory, so separate profile directories have independent locks.
/// A contending process receives a stable message; the lock file itself is
/// never truncated or removed.
pub fn acquire_instance(paths: &dyn PathProvider) -> Result<InstanceGuard, CoreError> {
    let requested_data = paths.app_data_dir()?;
    let profile = crate::ensure_app_state_directory(&requested_data, "V4 profile directory")
        .map_err(CoreError::Message)?;
    let lock_path = profile.join(INSTANCE_LOCK_FILE);

    let file = open_instance_lock_file(&lock_path)?;
    match file.try_lock_exclusive() {
        Ok(()) => Ok(InstanceGuard { _file: file }),
        Err(error) if is_lock_contention(&error) => {
            Err(CoreError::Message(CONTENTION_MESSAGE.into()))
        }
        Err(source) => Err(CoreError::Io {
            path: Some(lock_path),
            source,
        }),
    }
}

fn is_lock_contention(error: &std::io::Error) -> bool {
    error.kind() == ErrorKind::WouldBlock
        || error.raw_os_error() == fs2::lock_contended_error().raw_os_error()
}

fn open_instance_lock_file(path: &Path) -> Result<File, CoreError> {
    validate_lock_file_entry(path)?;
    let file = open_lock_file_without_following_final_component(path)?;
    let metadata = file.metadata().map_err(|source| CoreError::Io {
        path: Some(path.to_path_buf()),
        source,
    })?;
    if is_reparse_point(&metadata) || !metadata.is_file() {
        return Err(not_regular_lock_file(path));
    }
    Ok(file)
}

fn validate_lock_file_entry(path: &Path) -> Result<(), CoreError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_reparse_point(&metadata) || !metadata.is_file() => {
            Err(not_regular_lock_file(path))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(source) => Err(CoreError::Io {
            path: Some(path.to_path_buf()),
            source,
        }),
    }
}

fn not_regular_lock_file(path: &Path) -> CoreError {
    CoreError::Message(format!(
        "V4 instance lock path is not a regular file: {}",
        path.display()
    ))
}

// Failure mode: hard-coded Linux no-follow flags can silently fail on another
// architecture and allow a swapped lock-file symlink to be followed.
#[cfg(target_os = "linux")]
fn open_lock_file_without_following_final_component(path: &Path) -> Result<File, CoreError> {
    use nix::fcntl::OFlag;
    use std::os::unix::fs::OpenOptionsExt;

    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits())
        .open(path)
        .map_err(|source| CoreError::Io {
            path: Some(path.to_path_buf()),
            source,
        })
}

#[cfg(target_os = "macos")]
fn open_lock_file_without_following_final_component(path: &Path) -> Result<File, CoreError> {
    use std::os::unix::fs::OpenOptionsExt;

    const O_NOFOLLOW: i32 = 0x100;
    const O_NONBLOCK: i32 = 0x4;
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(O_NOFOLLOW | O_NONBLOCK)
        .open(path)
        .map_err(|source| CoreError::Io {
            path: Some(path.to_path_buf()),
            source,
        })
}

#[cfg(windows)]
fn open_lock_file_without_following_final_component(path: &Path) -> Result<File, CoreError> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|source| CoreError::Io {
            path: Some(path.to_path_buf()),
            source,
        })
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn open_lock_file_without_following_final_component(path: &Path) -> Result<File, CoreError> {
    let _ = path;
    Err(CoreError::Message(
        "Safe v4 instance locking is unsupported on this platform".into(),
    ))
}

#[cfg(windows)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_metadata: &fs::Metadata) -> bool {
    false
}
