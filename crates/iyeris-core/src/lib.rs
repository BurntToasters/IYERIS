//! Framework-free core logic for IYERIS v4.
//!
//! This crate must not depend on Tauri or any webview. Host applications supply
//! directories through [`PathProvider`] and receive events through [`EventSink`].

pub mod archive;
pub mod autostart;
pub mod cancellation;
// Windows and macOS signature inspection calls into FFI.
#[allow(unsafe_code)]
pub mod code_signature;
// The OS-facing modules call into FFI, which needs `unsafe`. Allow it there
// only; the workspace lint still warns everywhere else.
#[allow(unsafe_code)]
pub mod copy_metadata;
// Directory listing calls into FFI for volume and attribute queries.
#[allow(unsafe_code)]
pub mod directory;
#[allow(unsafe_code)]
pub mod elevated;
pub mod error;
#[allow(unsafe_code)]
pub mod file_operations;
pub mod file_types;
pub mod fs_utils;
pub mod indexer;
pub mod launch;
pub mod lifecycle;
// Locale-specific date patterns use small OS-facing FFI wrappers.
#[allow(unsafe_code)]
pub mod localized_date;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod native_macos;
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub mod native_windows;
pub mod paths;
pub mod pdf_preview;
pub mod platform;
pub mod recovery;
pub mod seams;
pub mod search;
pub mod settings;
pub mod settings_v4;
mod settings_v4_home;
mod settings_v4_sanitize;
mod settings_v4_types;
pub mod state;
pub mod system;
pub mod thumbnails;
pub mod undo;
pub mod updater;
pub mod watcher;

pub use error::CoreError;
pub(crate) use paths::{
    atomic_replace_file, create_secure_temp_file, ensure_app_state_directory,
    ensure_no_symlink_components, ensure_not_root_path, is_dev_mode, make_temp_path,
    validate_existing_path, validate_path,
};
// Its callers (native integration on macOS and Linux) are not compiled on Windows.
#[cfg(not(target_os = "windows"))]
pub(crate) use paths::ensure_real_directory_tree;
pub use seams::{
    EventSink, FixedPathProvider, NullSink, PathProvider, RecordingSink, StdPathProvider,
    APP_IDENTIFIER,
};
