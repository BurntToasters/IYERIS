//! File index: build, persist, load and query `file-index.json`.
//!
//! # Failure modes
//!
//! Public functions that return errors use `CoreError::Message` with the v3
//! text:
//! - `validate_additional_index_locations` / `set_additional_index_locations`:
//!   too many locations, over the byte limit, or a location that is not an
//!   absolute, safe path;
//! - `ensure_search_index_ready`: the indexer is disabled, the index directory
//!   cannot be resolved, the build fails, or the query is cancelled.
//! - `initialize_index` ignores a missing or unreadable index file; the index
//!   stays empty until the next build, and it never builds on its own.
//!
//! Native controls share the same build coordinator as automatic search refreshes.
//! Disable and shutdown invalidate stale builds before publication. Shutdown
//! drains the active coordinator and explicit worker before releasing the profile.
//! A failed settings write leaves the current live mode intact. Cache write and
//! removal failures remain visible and cannot advance the successful-build time.
//! Cache staging runs off the UI thread. Progress counts actual entries and roots.
//! Windows observe one shared snapshot so duplicate requests cannot restart a scan.

use crate::error::CoreError;
use crate::PathProvider;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant, UNIX_EPOCH};
use walkdir::WalkDir;

const MAX_INDEX_SIZE: usize = 50_000;
const MAX_INDEX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SCAN_DEPTH: usize = 20;
const MAX_ADDITIONAL_INDEX_LOCATIONS: usize = 64;
const MAX_ADDITIONAL_INDEX_LOCATION_BYTES: usize = 32 * 1024;
const MAX_ADDITIONAL_INDEX_LOCATIONS_BYTES: usize = 64 * 1024;
const INDEX_REFRESH_INTERVAL: Duration = Duration::from_secs(5 * 60);
const BUILD_WAIT_INTERVAL: Duration = Duration::from_millis(25);
// Yield CPU every N entries so bg build can't peg a core.
const SCAN_YIELD_EVERY: usize = 256;
const SCAN_YIELD_MS: u64 = 2;

static FILE_INDEX: std::sync::LazyLock<Arc<RwLock<FileIndex>>> =
    std::sync::LazyLock::new(|| Arc::new(RwLock::new(FileIndex::default())));

static INDEX_STATUS: std::sync::LazyLock<Mutex<IndexStatusState>> =
    std::sync::LazyLock::new(|| Mutex::new(IndexStatusState::idle()));

static BUILD_CANCEL: AtomicBool = AtomicBool::new(false);
static INDEXER_ENABLED: AtomicBool = AtomicBool::new(true);
static INDEXER_CONFIGURATION_GENERATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(1);
static ACTIVE_INDEX_BUILD_CONFIGURATION_GENERATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(1);
static EXPLICIT_REBUILD_REQUEST: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
static EXPLICIT_REBUILD_WORKER: AtomicBool = AtomicBool::new(false);
static FIXTURE_SCAN_PAUSE: std::sync::LazyLock<(Mutex<FixtureScanPause>, Condvar)> =
    std::sync::LazyLock::new(|| (Mutex::new(FixtureScanPause::default()), Condvar::new()));
static ADDITIONAL_INDEX_LOCATIONS: std::sync::LazyLock<RwLock<Vec<String>>> =
    std::sync::LazyLock::new(|| RwLock::new(Vec::new()));
static DEFAULT_INDEX_LOCATIONS_OVERRIDE: std::sync::LazyLock<RwLock<Option<Vec<PathBuf>>>> =
    std::sync::LazyLock::new(|| RwLock::new(None));

static INDEX_BUILD_COORDINATOR: std::sync::LazyLock<IndexBuildCoordinator> =
    std::sync::LazyLock::new(IndexBuildCoordinator::default);
// Serializes the tiny cancellation/commit critical section. The filesystem
// walk never takes this lock, so cancellation remains responsive while the
// final publication cannot race a cancel request.
static BUILD_COMMIT_MUTEX: std::sync::LazyLock<Mutex<()>> =
    std::sync::LazyLock::new(|| Mutex::new(()));

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    pub name: String,
    // Lowercased name for search; not persisted, repopulated on load/build.
    #[serde(skip)]
    pub name_lower: String,
    pub path: String,
    pub is_directory: bool,
    pub is_file: bool,
    #[serde(default)]
    pub is_hidden: bool,
    pub size: u64,
    pub modified: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct IndexMetadata {
    pub truncated: bool,
    pub truncation_reasons: Vec<String>,
    pub indexed_roots: Vec<String>,
}

struct IndexBuildResult {
    entries: Vec<IndexEntry>,
    metadata: IndexMetadata,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IndexFileData {
    #[serde(default)]
    index: Vec<IndexEntry>,
    #[serde(default, alias = "last_index_time")]
    last_index_time: Option<f64>,
    #[serde(default)]
    version: u32,
    #[serde(default)]
    metadata: IndexMetadata,
}

#[derive(Default)]
pub struct FileIndex {
    pub entries: Vec<IndexEntry>,
    pub last_built: Option<String>,
    pub metadata: IndexMetadata,
}

#[derive(Clone, Debug, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatusSnapshot {
    pub enabled: bool,
    pub is_building: bool,
    pub phase: String,
    pub scanned_entries: usize,
    pub indexed_entries: usize,
    pub roots_processed: usize,
    pub total_roots: usize,
    pub entry_count: usize,
    pub last_built: Option<String>,
    pub last_error: Option<String>,
    pub truncated: bool,
    pub truncation_reasons: Vec<String>,
    pub indexed_roots: Vec<String>,
}

#[derive(Default)]
struct IndexStatusState {
    phase: String,
    scanned_entries: usize,
    indexed_entries: usize,
    roots_processed: usize,
    total_roots: usize,
    last_error: Option<String>,
}

#[derive(Default)]
struct FixtureScanPause {
    threshold: Option<usize>,
    paused: bool,
    released: bool,
}

impl IndexStatusState {
    fn idle() -> Self {
        Self {
            phase: "idle".to_string(),
            ..Self::default()
        }
    }
}

fn update_index_status(update: impl FnOnce(&mut IndexStatusState)) {
    let mut status = INDEX_STATUS.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Indexer] status mutex poisoned; recovering");
        poisoned.into_inner()
    });
    update(&mut status);
}

fn begin_index_build() {
    update_index_status(|status| {
        status.phase = "starting".to_string();
        status.scanned_entries = 0;
        status.indexed_entries = 0;
        status.roots_processed = 0;
        status.total_roots = 0;
        status.last_error = None;
    });
}

fn begin_index_scan(total_roots: usize) {
    update_index_status(|status| {
        status.phase = "scanning".to_string();
        status.total_roots = total_roots;
    });
}

fn update_index_scan(scanned: usize, indexed: usize, roots_processed: usize, total_roots: usize) {
    update_index_status(|status| {
        if status.phase == "scanning" {
            status.scanned_entries = scanned;
            status.indexed_entries = indexed;
            status.roots_processed = roots_processed;
            status.total_roots = total_roots;
        }
    });
}

fn finish_index_build(result: &Result<(), String>) {
    let error = result.as_ref().err().filter(|error| {
        !matches!(
            error.as_str(),
            "Indexer is disabled" | "Index build was cancelled" | "Search cancelled"
        )
    });
    update_index_status(|status| {
        status.phase = "idle".to_string();
        if let Some(error) = error {
            status.last_error = Some(error.clone());
        }
    });
}

type StatusCheck = Arc<dyn Fn() -> bool + Send + Sync>;
type BuildPreparation = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

#[derive(Default)]
struct BuildLifecycle {
    generation: u64,
    running_generation: Option<u64>,
    completed_generation: u64,
    last_result: Option<(u64, Result<(), String>)>,
    last_successful_at: Option<Instant>,
    refresh_on_first_search: bool,
}

#[derive(Clone)]
struct IndexBuildCoordinator {
    state: Arc<Mutex<BuildLifecycle>>,
    changed: Arc<Condvar>,
}

impl Default for IndexBuildCoordinator {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(BuildLifecycle {
                refresh_on_first_search: true,
                ..BuildLifecycle::default()
            })),
            changed: Arc::new(Condvar::new()),
        }
    }
}

impl IndexBuildCoordinator {
    fn lifecycle(&self) -> std::sync::MutexGuard<'_, BuildLifecycle> {
        self.state.lock().unwrap_or_else(|poisoned| {
            log::warn!("[Indexer] lifecycle mutex poisoned; recovering");
            poisoned.into_inner()
        })
    }

    fn mark_stale(&self) {
        self.lifecycle().refresh_on_first_search = true;
        self.changed.notify_all();
    }

    fn is_running(&self) -> bool {
        self.lifecycle().running_generation.is_some()
    }

    fn wait_until_idle(&self, is_enabled: impl Fn() -> bool) -> Result<(), String> {
        let mut state = self.lifecycle();
        loop {
            if !is_enabled() {
                return Err("Indexer is disabled".to_string());
            }
            if state.running_generation.is_none() {
                return Ok(());
            }
            state = self.changed.wait(state).unwrap_or_else(|poisoned| {
                log::warn!("[Indexer] lifecycle wait poisoned; recovering");
                poisoned.into_inner()
            });
        }
    }

    fn notify_waiters(&self) {
        self.changed.notify_all();
    }

    // The callbacks are injected so lifecycle tests can use temporary roots
    // and independently control query/build cancellation.
    #[allow(clippy::too_many_arguments)]
    fn ensure_ready<T, B, P>(
        &self,
        force: bool,
        is_enabled: StatusCheck,
        is_build_cancelled: StatusCheck,
        prepare: BuildPreparation,
        is_query_cancelled: impl Fn() -> bool,
        build: B,
        publish: P,
    ) -> Result<(), String>
    where
        T: Send + 'static,
        B: FnOnce() -> Result<T, String> + Send + 'static,
        P: FnOnce(T) -> Result<(), String> + Send + 'static,
    {
        if !is_enabled() {
            return Err("Indexer is disabled".to_string());
        }
        if is_query_cancelled() {
            return Err("Search cancelled".to_string());
        }
        let (generation, should_start) = loop {
            if !is_enabled() {
                return Err("Indexer is disabled".to_string());
            }
            if is_query_cancelled() {
                return Err("Search cancelled".to_string());
            }
            let mut state = self.lifecycle();
            if let Some(generation) = state.running_generation {
                if is_build_cancelled() {
                    let (state, _) = self
                        .changed
                        .wait_timeout(state, BUILD_WAIT_INTERVAL)
                        .unwrap_or_else(|poisoned| {
                            log::warn!("[Indexer] lifecycle wait poisoned; recovering");
                            poisoned.into_inner()
                        });
                    drop(state);
                    continue;
                }
                break (generation, false);
            }
            if !force && EXPLICIT_REBUILD_WORKER.load(Ordering::Relaxed) {
                let (state, _) = self
                    .changed
                    .wait_timeout(state, BUILD_WAIT_INTERVAL)
                    .unwrap_or_else(|poisoned| {
                        log::warn!("[Indexer] lifecycle wait poisoned; recovering");
                        poisoned.into_inner()
                    });
                drop(state);
                continue;
            }

            let stale = force
                || state.refresh_on_first_search
                || state.last_successful_at.is_none_or(|last| {
                    Instant::now().saturating_duration_since(last) >= INDEX_REFRESH_INTERVAL
                });
            if !stale {
                return Ok(());
            }

            if let Err(error) = prepare() {
                if error == "Index build was superseded" && is_enabled() && !is_query_cancelled() {
                    drop(state);
                    continue;
                }
                return Err(error);
            }
            if !is_enabled() {
                return Err("Indexer is disabled".to_string());
            }
            if is_query_cancelled() {
                return Err("Search cancelled".to_string());
            }
            if is_build_cancelled() {
                return Err("Index build was cancelled".to_string());
            }

            state.generation = state.generation.wrapping_add(1).max(1);
            let generation = state.generation;
            state.running_generation = Some(generation);
            break (generation, true);
        };

        if should_start {
            let coordinator = self.clone();
            let worker_enabled = Arc::clone(&is_enabled);
            let worker_cancelled = Arc::clone(&is_build_cancelled);
            let spawn_result = std::thread::Builder::new()
                .name("file-index-build".to_string())
                .spawn(move || {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        if !worker_enabled() {
                            return Err("Indexer is disabled".to_string());
                        }
                        if worker_cancelled() {
                            return Err("Index build was cancelled".to_string());
                        }
                        let entries = build()?;
                        if !worker_enabled() {
                            return Err("Indexer is disabled".to_string());
                        }
                        if worker_cancelled() {
                            return Err("Index build was cancelled".to_string());
                        }
                        publish(entries)
                    }))
                    .unwrap_or_else(|_| Err("Index build failed unexpectedly".to_string()));
                    coordinator.complete(generation, result);
                });
            if let Err(error) = spawn_result {
                self.complete(
                    generation,
                    Err(format!("Could not start index build: {error}")),
                );
            }
        }

        loop {
            if !is_enabled() {
                return Err("Indexer is disabled".to_string());
            }
            if is_query_cancelled() {
                return Err("Search cancelled".to_string());
            }
            if is_build_cancelled() {
                return Err("Index build was cancelled".to_string());
            }

            let state = self.lifecycle();
            if let Some((completed_generation, result)) = &state.last_result {
                if *completed_generation >= generation {
                    return result.clone();
                }
            }
            let (state, _) = self
                .changed
                .wait_timeout(state, BUILD_WAIT_INTERVAL)
                .unwrap_or_else(|poisoned| {
                    log::warn!("[Indexer] lifecycle wait poisoned; recovering");
                    poisoned.into_inner()
                });
            drop(state);
        }
    }

    fn complete(&self, generation: u64, result: Result<(), String>) {
        let mut state = self.lifecycle();
        if state.running_generation == Some(generation) {
            state.running_generation = None;
            state.completed_generation = generation;
            if result.is_ok() {
                state.last_successful_at = Some(Instant::now());
                state.refresh_on_first_search = false;
            } else {
                state.refresh_on_first_search = true;
            }
            state.last_result = Some((generation, result));
            let completed_result = state
                .last_result
                .as_ref()
                .map(|(_, result)| result.clone())
                .unwrap_or_else(|| Err("Index build result was lost".to_string()));
            drop(state);
            finish_index_build(&completed_result);
            self.changed.notify_all();
            return;
        }
        drop(state);
        self.changed.notify_all();
    }
}

fn exclude_segments() -> HashSet<&'static str> {
    [
        "node_modules",
        ".git",
        ".cache",
        ".trash",
        "trash",
        "$recycle.bin",
        "system volume information",
        ".npm",
        ".docker",
        ".snap",
        "appdata",
        "programdata",
        "windows",
        "program files",
        "program files (x86)",
        "$windows.~bt",
        "$windows.~ws",
        "recovery",
        "perflogs",
        "$winreagent",
        "config.msi",
        "msocache",
        "intel",
        "nvidia",
        "amd",
        "lost+found",
        ".spotlight-v100",
        ".trashes",
        ".fseventsd",
        ".documentrevisions-v100",
    ]
    .into_iter()
    .collect()
}

fn exclude_files() -> HashSet<&'static str> {
    [
        "pagefile.sys",
        "hiberfil.sys",
        "swapfile.sys",
        "dumpstack.log.tmp",
        "dumpstack.log",
        ".ds_store",
        "thumbs.db",
        "desktop.ini",
        "ntuser.dat",
        "ntuser.dat.log",
        "ntuser.dat.log1",
        "ntuser.dat.log2",
    ]
    .into_iter()
    .collect()
}

fn should_exclude(path: &Path, excl_segments: &HashSet<&str>, excl_files: &HashSet<&str>) -> bool {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        if excl_files.contains(name.to_lowercase().as_str()) {
            return true;
        }
    }
    for component in path.components() {
        if let std::path::Component::Normal(seg) = component {
            if let Some(s) = seg.to_str() {
                if excl_segments.contains(s.to_lowercase().as_str()) {
                    return true;
                }
            }
        }
    }
    false
}

/// Apply exclusions relative to an explicitly selected scan root. A root that
/// lives under `AppData`, `Windows`, or another usually-excluded tree must
/// still be scanned when the user selected it; only descendants below that
/// root are filtered.
fn should_exclude_under_root(
    root: &Path,
    path: &Path,
    excl_segments: &HashSet<&str>,
    excl_files: &HashSet<&str>,
) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return should_exclude(path, excl_segments, excl_files);
    };
    if relative.as_os_str().is_empty() {
        return false;
    }
    should_exclude(relative, excl_segments, excl_files)
}

fn get_index_locations() -> Vec<PathBuf> {
    let mut locations = Vec::new();

    // Explicit user roots are highest priority so a large default folder set
    // cannot consume the entry budget before a newly selected folder is read.
    let additional = ADDITIONAL_INDEX_LOCATIONS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    locations.extend(additional.into_iter().map(PathBuf::from));

    let default_override = DEFAULT_INDEX_LOCATIONS_OVERRIDE
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    if let Some(roots) = default_override {
        locations.extend(roots);
    } else {
        if let Some(user_dirs) = directories::UserDirs::new() {
            for path in [
                user_dirs.desktop_dir(),
                user_dirs.document_dir(),
                user_dirs.download_dir(),
                user_dirs.picture_dir(),
                user_dirs.audio_dir(),
                user_dirs.video_dir(),
            ]
            .into_iter()
            .flatten()
            {
                if path.exists() {
                    locations.push(path.to_path_buf());
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            if let Some(user_dirs) = directories::UserDirs::new() {
                let movies = user_dirs.home_dir().join("Movies");
                if movies.exists() {
                    locations.push(movies);
                }
            }
            // Skip /Applications + /Volumes: deep .app trees, external mounts.
        }
    }

    // No system-wide roots (Windows drive letters or Linux /usr, /opt) are
    // indexed by default. They are large, rarely user-owned, and conflict with
    // the user-folder-and-explicit-roots contract. Users can add such folders
    // through ADDITIONAL_INDEX_LOCATIONS.

    let mut seen_roots = HashSet::new();
    locations.retain(|location| {
        let identity = fs::canonicalize(location).unwrap_or_else(|_| location.to_path_buf());
        seen_roots.insert(normalized_path_key(&identity))
    });

    locations
}

fn name_lower_of(name: &str) -> String {
    name.to_lowercase()
}

fn compute_is_hidden(name: &str, meta: &fs::Metadata) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x2 != 0 {
            return true;
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = meta;
    name.starts_with('.')
}

fn populate_name_lower(entries: &mut [IndexEntry]) {
    for entry in entries.iter_mut() {
        if entry.name_lower.is_empty() {
            entry.name_lower = name_lower_of(&entry.name);
        }
    }
}

fn build_index_sync() -> IndexBuildResult {
    let locations = get_index_locations();
    begin_index_scan(locations.len());
    build_index_from_locations_with_limits_and_progress(
        &locations,
        MAX_INDEX_SIZE,
        MAX_SCAN_DEPTH,
        update_index_scan,
        is_build_cancelled,
    )
}

#[cfg(test)]
fn build_index_from_locations(locations: &[PathBuf]) -> Vec<IndexEntry> {
    build_index_from_locations_with_limits(locations, MAX_INDEX_SIZE, MAX_SCAN_DEPTH).entries
}

fn canonical_path_string(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

fn normalized_path_key(path: &Path) -> String {
    #[cfg(target_os = "windows")]
    {
        canonical_path_string(path)
            .replace('/', "\\")
            .to_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        canonical_path_string(path)
    }
}

fn path_key_is_within(candidate: &str, parent: &str) -> bool {
    if candidate == parent {
        return true;
    }
    #[cfg(target_os = "windows")]
    let separator = '\\';
    #[cfg(not(target_os = "windows"))]
    let separator = '/';
    if parent.ends_with(separator) {
        candidate.starts_with(parent)
    } else {
        candidate.starts_with(&format!("{parent}{separator}"))
    }
}

fn validate_additional_index_location(location: &str) -> Result<PathBuf, String> {
    if location.len() > MAX_ADDITIONAL_INDEX_LOCATION_BYTES {
        return Err(format!(
            "Index location exceeds the {} byte limit",
            MAX_ADDITIONAL_INDEX_LOCATION_BYTES
        ));
    }
    let path = crate::validate_path(location, "Index location")?;
    if path
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err("Index location path contains a parent traversal".to_string());
    }

    let mut existing = path.as_path();
    loop {
        match fs::symlink_metadata(existing) {
            Ok(_) => {
                crate::ensure_no_symlink_components(existing, "Index location")?;
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                existing = existing.parent().ok_or_else(|| {
                    format!(
                        "Cannot find an existing parent for index location {}",
                        path.display()
                    )
                })?;
            }
            Err(error) => {
                return Err(format!(
                    "Cannot inspect index location {}: {}",
                    existing.display(),
                    error
                ));
            }
        }
    }
    Ok(path)
}

/// Validate user-selected index roots without requiring them to exist. Missing
/// removable roots are kept so the subsequent scan can report them as partial.
pub fn validate_additional_index_locations(locations: &[String]) -> Result<(), CoreError> {
    validate_additional_index_locations_inner(locations).map_err(CoreError::Message)
}

fn validate_additional_index_locations_inner(locations: &[String]) -> Result<(), String> {
    if locations.len() > MAX_ADDITIONAL_INDEX_LOCATIONS {
        return Err(format!(
            "At most {} additional index locations are allowed",
            MAX_ADDITIONAL_INDEX_LOCATIONS
        ));
    }
    let mut total_bytes = 0usize;
    for location in locations {
        total_bytes = total_bytes
            .checked_add(location.len())
            .ok_or_else(|| "Additional index locations exceed the size limit".to_string())?;
        if total_bytes > MAX_ADDITIONAL_INDEX_LOCATIONS_BYTES {
            return Err(format!(
                "Additional index locations exceed the {} byte limit",
                MAX_ADDITIONAL_INDEX_LOCATIONS_BYTES
            ));
        }
        validate_additional_index_location(location)?;
    }
    Ok(())
}

fn additional_index_location_key(location: &str) -> String {
    let path = Path::new(location);
    let identity = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    normalized_path_key(&identity)
}

/// Replace the user-selected roots and stale the current index only if the
/// ordered, canonical root set changed.
pub fn set_additional_index_locations(locations: Vec<String>) -> Result<bool, CoreError> {
    set_additional_index_locations_inner(locations).map_err(CoreError::Message)
}

fn set_additional_index_locations_inner(locations: Vec<String>) -> Result<bool, String> {
    validate_additional_index_locations_inner(&locations)?;

    let mut unique_locations = Vec::with_capacity(locations.len());
    let mut unique_keys = HashSet::new();
    for location in locations {
        if unique_keys.insert(additional_index_location_key(&location)) {
            unique_locations.push(location);
        }
    }

    let next_keys: Vec<_> = unique_locations
        .iter()
        .map(|location| additional_index_location_key(location))
        .collect();

    let commit_guard = BUILD_COMMIT_MUTEX.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Indexer] commit mutex poisoned; recovering");
        poisoned.into_inner()
    });
    let current_keys: Vec<_> = ADDITIONAL_INDEX_LOCATIONS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .map(|location| additional_index_location_key(location))
        .collect();
    if current_keys == next_keys {
        return Ok(false);
    }

    *ADDITIONAL_INDEX_LOCATIONS
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = unique_locations;
    INDEXER_CONFIGURATION_GENERATION.fetch_add(1, Ordering::Relaxed);
    set_build_cancelled(true);
    drop(commit_guard);
    INDEX_BUILD_COORDINATOR.notify_waiters();
    INDEX_BUILD_COORDINATOR.mark_stale();
    Ok(true)
}

/// Replace platform default scan roots for an embedding host with an explicit
/// scope. Configured additional locations are still prepended and scanned.
/// Passing `None` restores the normal platform default roots.
///
/// This is used by isolated shell fixtures: their default roots point into the
/// fixture workspace instead of the process user's home folders.
pub fn set_default_index_locations_override(roots: Option<Vec<PathBuf>>) -> bool {
    let roots = roots.map(|roots| {
        let mut seen = HashSet::new();
        roots
            .into_iter()
            .filter(|root| seen.insert(normalized_path_key(root)))
            .collect::<Vec<_>>()
    });
    let commit_guard = BUILD_COMMIT_MUTEX.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Indexer] commit mutex poisoned; recovering");
        poisoned.into_inner()
    });
    let mut configured = DEFAULT_INDEX_LOCATIONS_OVERRIDE
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let unchanged = match (&*configured, &roots) {
        (None, None) => true,
        (Some(current), Some(next)) => {
            current.len() == next.len()
                && current
                    .iter()
                    .zip(next)
                    .all(|(left, right)| normalized_path_key(left) == normalized_path_key(right))
        }
        _ => false,
    };
    if unchanged {
        return false;
    }
    *configured = roots;
    drop(configured);
    INDEXER_CONFIGURATION_GENERATION.fetch_add(1, Ordering::Relaxed);
    set_build_cancelled(true);
    drop(commit_guard);
    INDEX_BUILD_COORDINATOR.notify_waiters();
    INDEX_BUILD_COORDINATOR.mark_stale();
    true
}

/// Configure a deterministic real-walk pause for the isolated native fixture.
/// Normal launches never set this hook.
pub fn set_fixture_scan_pause_after(visited_entries: Option<usize>) {
    let (pause, changed) = &*FIXTURE_SCAN_PAUSE;
    let mut pause = pause
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    pause.threshold = visited_entries.filter(|value| *value > 0);
    pause.paused = false;
    pause.released = false;
    if let Some(threshold) = pause.threshold {
        eprintln!("[IndexerFixture] pause configured after {threshold} real scan entries");
    }
    changed.notify_all();
}

/// Release a scan paused by the fixture pause hook.
pub fn release_fixture_scan_pause() {
    let (pause, changed) = &*FIXTURE_SCAN_PAUSE;
    let mut pause = pause
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    pause.released = true;
    changed.notify_all();
}

fn pause_fixture_scan_if_requested(scanned: usize) {
    let (pause, changed) = &*FIXTURE_SCAN_PAUSE;
    let mut pause = pause
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if !pause
        .threshold
        .is_some_and(|threshold| scanned >= threshold)
        || pause.paused
    {
        return;
    }
    eprintln!("[IndexerFixture] pause reached at {scanned} real scan entries");
    pause.paused = true;
    update_index_status(|status| status.phase = "paused".to_string());
    changed.notify_all();
    while !pause.released && !is_build_cancelled() {
        let (next, _) = changed
            .wait_timeout(pause, BUILD_WAIT_INTERVAL)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pause = next;
    }
    pause.threshold = None;
    pause.paused = false;
    pause.released = false;
    eprintln!(
        "[IndexerFixture] pause released at {scanned}; cancelled={}",
        is_build_cancelled()
    );
    if INDEXER_ENABLED.load(Ordering::Relaxed) && !is_build_cancelled() {
        update_index_status(|status| status.phase = "scanning".to_string());
    }
}

fn add_truncation_reason(metadata: &mut IndexMetadata, reason: &str) {
    metadata.truncated = true;
    if !metadata
        .truncation_reasons
        .iter()
        .any(|existing| existing == reason)
    {
        metadata.truncation_reasons.push(reason.to_string());
    }
}

fn directory_has_unindexed_scannable_child(
    root: &Path,
    path: &Path,
    already_indexed: &HashSet<String>,
    excl_segments: &HashSet<&str>,
    excl_files: &HashSet<&str>,
) -> Result<bool, ()> {
    let children = fs::read_dir(path).map_err(|_| ())?;
    for child in children {
        let child = child.map_err(|_| ())?;
        let child_path = child.path();
        if should_exclude_under_root(root, &child_path, excl_segments, excl_files) {
            continue;
        }
        let metadata = fs::symlink_metadata(&child_path).map_err(|_| ())?;
        if metadata.file_type().is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
            continue;
        }
        if !already_indexed.contains(&normalized_path_key(&child_path)) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
fn build_index_from_locations_with_limits(
    locations: &[PathBuf],
    max_entries: usize,
    max_depth: usize,
) -> IndexBuildResult {
    build_index_from_locations_with_limits_and_progress(
        locations,
        max_entries,
        max_depth,
        |_, _, _, _| {},
        || BUILD_CANCEL.load(Ordering::Relaxed),
    )
}

fn build_index_from_locations_with_limits_and_progress(
    locations: &[PathBuf],
    max_entries: usize,
    max_depth: usize,
    mut on_progress: impl FnMut(usize, usize, usize, usize),
    is_cancelled: impl Fn() -> bool,
) -> IndexBuildResult {
    let excl_segments = exclude_segments();
    let excl_files = exclude_files();
    let mut entries = Vec::new();
    let mut metadata = IndexMetadata::default();
    let mut seen_roots = HashSet::new();
    let mut completed_roots: Vec<String> = Vec::new();
    let mut seen_entries = HashSet::new();
    let mut scanned = 0usize;
    let mut roots_processed = 0usize;

    for location in locations {
        if is_cancelled() {
            break;
        }
        roots_processed = roots_processed.saturating_add(1);

        let canonical_root = match fs::canonicalize(location) {
            Ok(path) => path,
            Err(error) => {
                log::warn!(
                    "[Indexer] could not resolve root {}: {}",
                    location.display(),
                    error
                );
                let missing_key = normalized_path_key(location);
                if seen_roots.insert(missing_key) {
                    add_truncation_reason(&mut metadata, "readErrors");
                }
                on_progress(scanned, entries.len(), roots_processed, locations.len());
                continue;
            }
        };
        let root_key = normalized_path_key(&canonical_root);
        if !seen_roots.insert(root_key.clone()) {
            on_progress(scanned, entries.len(), roots_processed, locations.len());
            continue;
        }
        if completed_roots
            .iter()
            .any(|completed| path_key_is_within(&root_key, completed))
        {
            on_progress(scanned, entries.len(), roots_processed, locations.len());
            continue;
        }

        metadata
            .indexed_roots
            .push(canonical_path_string(&canonical_root));
        let mut root_complete = true;
        let mut entry_limit_hit = false;

        for entry in WalkDir::new(&canonical_root)
            .max_depth(max_depth)
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() > 0 {
                    let entry_key = normalized_path_key(entry.path());
                    if completed_roots
                        .iter()
                        .any(|completed| completed == &entry_key)
                    {
                        return false;
                    }
                }
                !should_exclude_under_root(
                    &canonical_root,
                    entry.path(),
                    &excl_segments,
                    &excl_files,
                )
            })
        {
            if is_cancelled() {
                break;
            }

            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    log::warn!("[Indexer] walk error: {}", error);
                    add_truncation_reason(&mut metadata, "readErrors");
                    root_complete = false;
                    continue;
                }
            };

            // Throttle: sleep every SCAN_YIELD_EVERY entries; re-check cancel.
            scanned += 1;
            let progress_due = scanned.is_multiple_of(SCAN_YIELD_EVERY);

            let path = entry.path();
            // WalkDir does not descend through links, but metadata() can
            // still follow a replaced final component on some platforms.
            // Index only real regular files/directories so search results do
            // not disclose target metadata from symlink entries.
            let meta = match fs::symlink_metadata(path) {
                Ok(m) => m,
                Err(error) => {
                    log::warn!("[Indexer] could not inspect {}: {}", path.display(), error);
                    add_truncation_reason(&mut metadata, "readErrors");
                    root_complete = false;
                    if progress_due {
                        on_progress(scanned, entries.len(), roots_processed, locations.len());
                        pause_fixture_scan_if_requested(scanned);
                    }
                    continue;
                }
            };
            if progress_due {
                if is_cancelled() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(SCAN_YIELD_MS));
                on_progress(scanned, entries.len(), roots_processed, locations.len());
                pause_fixture_scan_if_requested(scanned);
            }
            if meta.file_type().is_symlink() || (!meta.is_file() && !meta.is_dir()) {
                continue;
            }

            let path_key = normalized_path_key(path);
            let already_indexed = seen_entries.contains(&path_key);
            if entries.len() >= max_entries && !already_indexed {
                add_truncation_reason(&mut metadata, "entryLimit");
                root_complete = false;
                entry_limit_hit = true;
                break;
            }

            if entry.depth() == max_depth && meta.is_dir() {
                match directory_has_unindexed_scannable_child(
                    &canonical_root,
                    path,
                    &seen_entries,
                    &excl_segments,
                    &excl_files,
                ) {
                    Ok(true) => {
                        add_truncation_reason(&mut metadata, "depthLimit");
                        root_complete = false;
                    }
                    Ok(false) => {}
                    Err(()) => {
                        add_truncation_reason(&mut metadata, "readErrors");
                        root_complete = false;
                    }
                }
            }

            if already_indexed {
                continue;
            }
            seen_entries.insert(path_key);

            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64() * 1000.0)
                .unwrap_or(0.0);

            let name_lower = name_lower_of(&name);
            let is_hidden = compute_is_hidden(&name, &meta);
            entries.push(IndexEntry {
                name,
                name_lower,
                path: path.to_string_lossy().to_string(),
                is_directory: meta.is_dir(),
                is_file: meta.is_file(),
                is_hidden,
                size: meta.len(),
                modified,
            });
        }

        if root_complete && !is_cancelled() {
            completed_roots.push(root_key);
        }
        on_progress(scanned, entries.len(), roots_processed, locations.len());
        if entry_limit_hit {
            break;
        }
    }

    on_progress(scanned, entries.len(), roots_processed, locations.len());
    IndexBuildResult { entries, metadata }
}

fn is_build_cancelled() -> bool {
    BUILD_CANCEL.load(Ordering::Relaxed)
        || ACTIVE_INDEX_BUILD_CONFIGURATION_GENERATION.load(Ordering::Relaxed)
            != INDEXER_CONFIGURATION_GENERATION.load(Ordering::Relaxed)
}

fn set_build_cancelled(val: bool) {
    BUILD_CANCEL.store(val, Ordering::Relaxed);
}

fn index_path(paths: &dyn PathProvider) -> Result<PathBuf, String> {
    let dir = paths.app_data_dir().map_err(|e| e.to_string())?;
    let dir = crate::ensure_app_state_directory(&dir, "Index directory")?;
    Ok(dir.join("file-index.json"))
}

fn index_invalidation_marker_path(index_path: &Path) -> PathBuf {
    index_path.with_extension("invalidated")
}

fn mark_index_cache_invalidated(index_path: &Path) -> Result<(), String> {
    let marker = index_invalidation_marker_path(index_path);
    let (temporary, mut file) = crate::create_secure_temp_file(&marker, "index-invalidated")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(error) = file.set_permissions(fs::Permissions::from_mode(0o600)) {
            drop(file);
            cleanup_index_temp(&temporary);
            return Err(format!(
                "Could not secure index invalidation marker: {error}"
            ));
        }
    }
    let write_result = file
        .write_all(b"IYERIS_INDEX_INVALIDATED_V1\n")
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = write_result {
        cleanup_index_temp(&temporary);
        return Err(format!(
            "Could not write index invalidation marker: {error}"
        ));
    }
    if let Err(error) = crate::atomic_replace_file(&temporary, &marker) {
        cleanup_index_temp(&temporary);
        return Err(error);
    }
    Ok(())
}

fn index_cache_is_invalidated(index_path: &Path) -> Result<bool, String> {
    let marker = index_invalidation_marker_path(index_path);
    match fs::symlink_metadata(&marker) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => Err(format!(
            "Index invalidation marker is not a regular file: {}",
            marker.display()
        )),
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!(
            "Could not inspect index invalidation marker {}: {error}",
            marker.display()
        )),
    }
}

#[cfg(test)]
fn load_index_from_disk(path: &Path) -> Option<IndexFileData> {
    load_index_from_disk_checked(path).unwrap_or_else(|error| {
        log::warn!("Ignoring unusable index file {}: {}", path.display(), error);
        None
    })
}

fn load_index_from_disk_checked(path: &Path) -> Result<Option<IndexFileData>, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!("Could not inspect {}: {error}", path.display()));
        }
    };
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() > MAX_INDEX_FILE_BYTES
    {
        return Err(format!(
            "Index cache is unsafe or exceeds the {} byte limit",
            MAX_INDEX_FILE_BYTES
        ));
    }
    let file = crate::file_operations::open_regular_read(path)
        .map_err(|error| format!("Could not open index cache: {error}"))?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    use std::io::Read;
    file.take(MAX_INDEX_FILE_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not read index cache: {error}"))?;
    if bytes.len() as u64 > MAX_INDEX_FILE_BYTES {
        return Err(format!(
            "Index cache exceeds the {} byte limit",
            MAX_INDEX_FILE_BYTES
        ));
    }
    let data =
        String::from_utf8(bytes).map_err(|error| format!("Index cache is not UTF-8: {error}"))?;
    let mut parsed: IndexFileData = serde_json::from_str(&data)
        .map_err(|error| format!("Index cache is invalid JSON: {error}"))?;
    if parsed.version != 1 {
        return Err(format!("Unsupported file index version {}", parsed.version));
    }
    // v1 index files predate the is_hidden field; restore dotfile hiddenness.
    for entry in parsed.index.iter_mut() {
        if entry.name.starts_with('.') {
            entry.is_hidden = true;
        }
    }
    Ok(Some(parsed))
}

#[cfg(test)]
fn save_index_to_disk(
    path: &Path,
    entries: &[IndexEntry],
    metadata: &IndexMetadata,
) -> Result<(), String> {
    let last_index_time = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0;
    let tmp = stage_index_to_disk(path, entries, metadata, last_index_time)?;
    if let Err(error) = crate::atomic_replace_file(&tmp, path) {
        cleanup_index_temp(&tmp);
        return Err(error);
    }
    Ok(())
}

fn stage_index_to_disk(
    path: &Path,
    entries: &[IndexEntry],
    metadata: &IndexMetadata,
    last_index_time: f64,
) -> Result<PathBuf, String> {
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct IndexFileDataRef<'a> {
        index: &'a [IndexEntry],
        last_index_time: Option<f64>,
        version: u32,
        metadata: &'a IndexMetadata,
    }

    let data = IndexFileDataRef {
        index: entries,
        last_index_time: Some(last_index_time),
        version: 1,
        metadata,
    };

    let json = serde_json::to_string(&data).map_err(|e| e.to_string())?;
    if json.len() as u64 > MAX_INDEX_FILE_BYTES {
        return Err(format!(
            "File index exceeds {} byte limit",
            MAX_INDEX_FILE_BYTES
        ));
    }
    let (tmp, mut file) = crate::create_secure_temp_file(path, "index")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Restrict the staging file before any payload is written so a crash
        // cannot leave index data readable under the process umask.
        if let Err(error) = file.set_permissions(fs::Permissions::from_mode(0o600)) {
            drop(file);
            cleanup_index_temp(&tmp);
            return Err(format!("Failed to secure index temporary file: {}", error));
        }
    }
    let write_result = (|| -> Result<(), String> {
        file.write_all(json.as_bytes()).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        Ok(())
    })();
    drop(file);
    if let Err(error) = write_result {
        cleanup_index_temp(&tmp);
        return Err(error);
    }

    Ok(tmp)
}

fn cleanup_index_temp(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        if error.kind() != std::io::ErrorKind::NotFound {
            log::warn!(
                "[Indexer] Failed to clean up temp file {}: {}",
                path.display(),
                error
            );
        }
    }
}

// chrono's `Utc::now().to_rfc3339()` wrote 0/3/6/9 fraction digits and a
// literal `+00:00`; jiff's Display writes `Z` and trims zeros. `last_built`
// is persisted to file-index.json and shown in the UI, so format it here.
// jiff caps timestamps at 9999-12-30T22:00Z (chrono did not); a persisted
// millis value beyond that still degrades to an empty string, as before.
fn format_rfc3339(timestamp: Timestamp) -> String {
    let datetime = timestamp.to_zoned_datetime(TimeZone::UTC).datetime();
    let year = datetime.year();
    let year = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else {
        format!("{year:+05}")
    };
    let month = datetime.month();
    let day = datetime.day();
    let hour = datetime.hour();
    let minute = datetime.minute();
    let second = datetime.second();
    let mut formatted = format!("{year}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
    let nanos = datetime.subsec_nanosecond();
    if nanos != 0 {
        if nanos % 1_000_000 == 0 {
            formatted.push_str(&format!(".{:03}", nanos / 1_000_000));
        } else if nanos % 1_000 == 0 {
            formatted.push_str(&format!(".{:06}", nanos / 1_000));
        } else {
            formatted.push_str(&format!(".{nanos:09}"));
        }
    }
    formatted.push_str("+00:00");
    formatted
}

pub fn initialize_index(paths: &dyn PathProvider) {
    INDEX_BUILD_COORDINATOR.mark_stale();
    if !INDEXER_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let configuration_generation = INDEXER_CONFIGURATION_GENERATION.load(Ordering::Relaxed);
    let idx_path = match index_path(paths) {
        Ok(path) => path,
        Err(error) => {
            update_index_status(|status| status.last_error = Some(error));
            return;
        }
    };

    match index_cache_is_invalidated(&idx_path) {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => {
            update_index_status(|status| status.last_error = Some(error));
            return;
        }
    }

    match load_index_from_disk_checked(&idx_path) {
        Ok(Some(mut data)) => {
            populate_name_lower(&mut data.index);
            let _commit_guard = BUILD_COMMIT_MUTEX.lock().unwrap_or_else(|poisoned| {
                log::warn!("[Indexer] commit mutex poisoned; recovering");
                poisoned.into_inner()
            });
            if !INDEXER_ENABLED.load(Ordering::Relaxed)
                || INDEXER_CONFIGURATION_GENERATION.load(Ordering::Relaxed)
                    != configuration_generation
            {
                return;
            }
            let count = data.index.len();
            let last_built = data.last_index_time.map(|time| {
                Timestamp::from_millisecond(time as i64)
                    .map(format_rfc3339)
                    .unwrap_or_default()
            });
            let mut index = FILE_INDEX
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            index.entries = data.index;
            index.metadata = data.metadata;
            index.last_built = last_built;
            log::info!("Loaded {count} index entries from disk");
        }
        Ok(None) => {}
        Err(error) => {
            log::warn!(
                "Ignoring unusable index file {}: {error}",
                idx_path.display()
            );
            update_index_status(|status| status.last_error = Some(error));
        }
    }

    // No auto-build: post-launch fs walk looks like idle CPU spike.
    // The first indexed search or an explicit rebuild starts the scan.
}

fn prepare_index_build() -> Result<(), String> {
    if !INDEXER_ENABLED.load(Ordering::Relaxed) {
        return Err("Indexer is disabled".to_string());
    }
    let configuration_generation = INDEXER_CONFIGURATION_GENERATION.load(Ordering::Relaxed);
    // Only a new build may clear a previous cancellation. The coordinator
    // ensures no other build is running when this callback is called.
    ACTIVE_INDEX_BUILD_CONFIGURATION_GENERATION.store(configuration_generation, Ordering::Relaxed);
    set_build_cancelled(false);
    if !INDEXER_ENABLED.load(Ordering::Relaxed)
        || INDEXER_CONFIGURATION_GENERATION.load(Ordering::Relaxed) != configuration_generation
    {
        set_build_cancelled(true);
        return Err("Index build was superseded".to_string());
    }
    begin_index_build();
    Ok(())
}

fn publish_index(paths: &dyn PathProvider, build: IndexBuildResult) -> Result<(), String> {
    if !INDEXER_ENABLED.load(Ordering::Relaxed) {
        return Err("Indexer is disabled".to_string());
    }
    if is_build_cancelled() {
        return Err("Index build was cancelled".to_string());
    }
    update_index_status(|status| status.phase = "persisting".to_string());

    let path = index_path(paths)?;
    let last_index_time = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0;
    let last_built = Timestamp::from_millisecond(last_index_time as i64)
        .map(format_rfc3339)
        .unwrap_or_else(|_| format_rfc3339(Timestamp::now()));
    let staged = stage_index_to_disk(&path, &build.entries, &build.metadata, last_index_time)?;

    // Large serialization and fsync happen above without the cancellation lock.
    // Only the final atomic replacement and in-memory publication are serialized
    // with disable/re-enable transitions.
    let _commit_guard = BUILD_COMMIT_MUTEX.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Indexer] commit mutex poisoned; recovering");
        poisoned.into_inner()
    });
    if !INDEXER_ENABLED.load(Ordering::Relaxed) {
        cleanup_index_temp(&staged);
        return Err("Indexer is disabled".to_string());
    }
    if is_build_cancelled() {
        cleanup_index_temp(&staged);
        return Err("Index build was cancelled".to_string());
    }

    let count = build.entries.len();
    if let Err(error) = crate::atomic_replace_file(&staged, &path) {
        cleanup_index_temp(&staged);
        return Err(error);
    }
    {
        let mut index = FILE_INDEX
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        index.entries = build.entries;
        index.metadata = build.metadata;
        index.last_built = Some(last_built);
    }
    let invalidation_marker = index_invalidation_marker_path(&path);
    if let Err(error) = fs::remove_file(&invalidation_marker) {
        if error.kind() != std::io::ErrorKind::NotFound {
            update_index_status(|status| {
                status.last_error = Some(format!(
                    "Index was saved, but its invalidation marker could not be removed: {error}"
                ));
            });
        }
    }

    log::info!("Index build complete: {} entries", count);
    Ok(())
}

fn ensure_index_ready(
    paths: Arc<dyn PathProvider>,
    force: bool,
    is_query_cancelled: impl Fn() -> bool,
) -> Result<(), String> {
    let is_enabled: StatusCheck = Arc::new(|| INDEXER_ENABLED.load(Ordering::Relaxed));
    let is_build_cancelled: StatusCheck = Arc::new(is_build_cancelled);
    let prepare: BuildPreparation = Arc::new(prepare_index_build);
    INDEX_BUILD_COORDINATOR.ensure_ready(
        force,
        is_enabled,
        is_build_cancelled,
        prepare,
        is_query_cancelled,
        || Ok(build_index_sync()),
        move |entries| publish_index(paths.as_ref(), entries),
    )
}

/// Wait until the indexed search view reflects a successful session build.
/// Persisted entries refresh on the first search after launch; later refreshes
/// occur after five minutes of successful session freshness.
pub fn ensure_search_index_ready(
    paths: Arc<dyn PathProvider>,
    is_query_cancelled: impl Fn() -> bool,
) -> Result<(), CoreError> {
    ensure_index_ready(paths, false, is_query_cancelled).map_err(CoreError::Message)
}

/// Queue a lazy freshness check for existing enable/settings callers.
pub fn ensure_index_built(paths: Arc<dyn PathProvider>) {
    std::thread::spawn(move || {
        let result = INDEX_BUILD_COORDINATOR
            .wait_until_idle(|| INDEXER_ENABLED.load(Ordering::Relaxed))
            .and_then(|()| ensure_index_ready(paths, false, || false));
        if let Err(error) = result {
            log::warn!("Background index refresh failed: {}", error);
        }
    });
}

/// Optional filters applied to index entries during search.
pub struct IndexSearchFilters {
    pub include_hidden: bool,
    pub regex: Option<regex::Regex>,
    pub file_type: Option<String>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub date_from_ms: Option<f64>,
    pub date_to_ms: Option<f64>,
    pub date_to_exclusive: bool,
}

impl Default for IndexSearchFilters {
    // Legacy defaults keep the pre-filter behavior: no filters, hidden included.
    fn default() -> Self {
        Self {
            include_hidden: true,
            regex: None,
            file_type: None,
            min_size: None,
            max_size: None,
            date_from_ms: None,
            date_to_ms: None,
            date_to_exclusive: false,
        }
    }
}

fn index_entry_matches_search(
    entry: &IndexEntry,
    query_lower: &str,
    filters: &IndexSearchFilters,
) -> bool {
    if !filters.include_hidden && (entry.is_hidden || entry.name.starts_with('.')) {
        return false;
    }

    let name_matches = match &filters.regex {
        Some(regex) => regex.is_match(&entry.name),
        None => entry.name_lower.contains(query_lower),
    };
    if !name_matches {
        return false;
    }

    if let Some(file_type) = &filters.file_type {
        let extension = Path::new(&entry.path)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if !crate::file_types::matches_search_file_type(
            file_type,
            entry.is_directory,
            entry.is_file,
            extension,
        ) {
            return false;
        }
    }

    if let Some(min_size) = filters.min_size {
        if entry.is_file && entry.size < min_size {
            return false;
        }
    }

    if let Some(max_size) = filters.max_size {
        if entry.is_file && entry.size > max_size {
            return false;
        }
    }

    if let Some(date_from) = filters.date_from_ms {
        if entry.modified <= 0.0 || entry.modified < date_from {
            return false;
        }
    }

    if let Some(date_to) = filters.date_to_ms {
        if entry.modified <= 0.0
            || if filters.date_to_exclusive {
                entry.modified >= date_to
            } else {
                entry.modified > date_to
            }
        {
            return false;
        }
    }

    true
}

pub fn search_in_index_filtered_cancellable(
    query: &str,
    filters: &IndexSearchFilters,
    is_cancelled: impl Fn() -> bool,
) -> Vec<IndexEntry> {
    if !INDEXER_ENABLED.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let query_lower = query.to_lowercase();
    let index = match FILE_INDEX.read() {
        Ok(idx) => idx,
        Err(_) => return Vec::new(),
    };
    if is_cancelled() {
        return Vec::new();
    }

    let mut results = Vec::new();
    for entry in index.entries.iter() {
        if is_cancelled() {
            break;
        }
        if index_entry_matches_search(entry, &query_lower, filters) {
            results.push(entry.clone());
            if results.len() >= 10_000 {
                break;
            }
        }
    }
    results
}

// Legacy unfiltered entry point kept for existing callers and tests.
#[allow(dead_code)]
pub fn search_in_index_cancellable(
    query: &str,
    is_cancelled: impl Fn() -> bool,
) -> Vec<IndexEntry> {
    search_in_index_filtered_cancellable(query, &IndexSearchFilters::default(), is_cancelled)
}

pub fn get_status() -> (bool, usize, Option<String>, IndexMetadata) {
    let status = status_snapshot();
    (
        status.is_building,
        status.entry_count,
        status.last_built,
        IndexMetadata {
            truncated: status.truncated,
            truncation_reasons: status.truncation_reasons,
            indexed_roots: status.indexed_roots,
        },
    )
}

pub fn status_snapshot() -> IndexStatusSnapshot {
    let enabled = INDEXER_ENABLED.load(Ordering::Relaxed);
    let is_building = enabled
        && (INDEX_BUILD_COORDINATOR.is_running()
            || EXPLICIT_REBUILD_WORKER.load(Ordering::Relaxed));
    let index = FILE_INDEX
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let status = INDEX_STATUS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    IndexStatusSnapshot {
        enabled,
        is_building,
        phase: status.phase.clone(),
        scanned_entries: status.scanned_entries,
        indexed_entries: status.indexed_entries,
        roots_processed: status.roots_processed,
        total_roots: status.total_roots,
        entry_count: index.entries.len(),
        last_built: index.last_built.clone(),
        last_error: status.last_error.clone(),
        truncated: index.metadata.truncated,
        truncation_reasons: index.metadata.truncation_reasons.clone(),
        indexed_roots: index.metadata.indexed_roots.clone(),
    }
}

pub fn trigger_rebuild(paths: Arc<dyn PathProvider>) -> Result<(), String> {
    if !INDEXER_ENABLED.load(Ordering::Relaxed) {
        return Err("Indexer is disabled".to_string());
    }
    if INDEX_BUILD_COORDINATOR.is_running() || EXPLICIT_REBUILD_WORKER.load(Ordering::Acquire) {
        return Ok(());
    }
    EXPLICIT_REBUILD_REQUEST.fetch_add(1, Ordering::AcqRel);
    request_build_cancel();
    if !INDEX_BUILD_COORDINATOR.is_running() {
        update_index_status(|status| {
            status.phase = "queued".to_string();
            status.last_error = None;
        });
    }
    launch_explicit_rebuild_worker(paths)
}

fn launch_explicit_rebuild_worker(paths: Arc<dyn PathProvider>) -> Result<(), String> {
    let commit_guard = BUILD_COMMIT_MUTEX.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Indexer] commit mutex poisoned before worker launch; recovering");
        poisoned.into_inner()
    });
    if !INDEXER_ENABLED.load(Ordering::Relaxed) {
        return Ok(());
    }
    if EXPLICIT_REBUILD_WORKER
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return Ok(());
    }
    drop(commit_guard);

    let spawn = std::thread::Builder::new()
        .name("file-index-refresh".to_string())
        .spawn(move || explicit_rebuild_worker(paths));
    if let Err(error) = spawn {
        EXPLICIT_REBUILD_WORKER.store(false, Ordering::Release);
        let message = format!("Could not start index rebuild: {error}");
        update_index_status(|status| {
            status.phase = "idle".to_string();
            status.last_error = Some(message.clone());
        });
        return Err(message);
    }
    Ok(())
}

fn explicit_rebuild_worker(paths: Arc<dyn PathProvider>) {
    let handled_request = loop {
        let request = EXPLICIT_REBUILD_REQUEST.load(Ordering::Acquire);
        if !INDEXER_ENABLED.load(Ordering::Relaxed) {
            break request;
        }
        let idle =
            INDEX_BUILD_COORDINATOR.wait_until_idle(|| INDEXER_ENABLED.load(Ordering::Relaxed));
        if EXPLICIT_REBUILD_REQUEST.load(Ordering::Acquire) != request {
            continue;
        }
        if let Err(error) = idle {
            if INDEXER_ENABLED.load(Ordering::Relaxed) {
                update_index_status(|status| status.last_error = Some(error));
            }
            break request;
        }
        let result = ensure_index_ready(paths.clone(), true, move || {
            EXPLICIT_REBUILD_REQUEST.load(Ordering::Acquire) != request
        });
        if EXPLICIT_REBUILD_REQUEST.load(Ordering::Acquire) != request {
            request_build_cancel();
            continue;
        }
        if let Err(error) = result {
            if INDEXER_ENABLED.load(Ordering::Relaxed) {
                update_index_status(|status| {
                    status.phase = "idle".to_string();
                    status.last_error = Some(error);
                });
            }
        }
        break request;
    };

    EXPLICIT_REBUILD_WORKER.store(false, Ordering::Release);
    INDEX_BUILD_COORDINATOR.notify_waiters();
    if INDEXER_ENABLED.load(Ordering::Relaxed)
        && EXPLICIT_REBUILD_REQUEST.load(Ordering::Acquire) != handled_request
    {
        if let Err(error) = launch_explicit_rebuild_worker(paths) {
            log::warn!("[Indexer] {error}");
        }
    }
}

pub fn cancel_build() {
    request_build_cancel();
}

/// Disable the process-local indexer, cancel all active builds, and wait for
/// the coordinator and explicit rebuild worker to stop. Persisted settings and
/// cache are left untouched so the next process can initialize normally.
///
/// Hosts call this after their task runtime has drained blocking actions and
/// before releasing the profile instance guard. A 25ms condition-variable
/// wait bounds wake latency without polling the filesystem or blocking a UI
/// event loop.
pub fn shutdown_and_wait() {
    if let Err(error) = set_enabled_checked(false, None) {
        log::warn!("[Indexer] Could not stop process-local indexing: {error}");
    }

    let mut state = INDEX_BUILD_COORDINATOR.lifecycle();
    loop {
        if state.running_generation.is_none() && !EXPLICIT_REBUILD_WORKER.load(Ordering::Acquire) {
            break;
        }
        let (next, _) = INDEX_BUILD_COORDINATOR
            .changed
            .wait_timeout(state, BUILD_WAIT_INTERVAL)
            .unwrap_or_else(|poisoned| {
                log::warn!("[Indexer] lifecycle wait poisoned during shutdown; recovering");
                poisoned.into_inner()
            });
        state = next;
    }
}

fn request_build_cancel() {
    let _guard = match BUILD_COMMIT_MUTEX.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            log::warn!("[Indexer] commit mutex poisoned, recovering");
            poisoned.into_inner()
        }
    };
    set_build_cancelled(true);
    drop(_guard);
    INDEX_BUILD_COORDINATOR.notify_waiters();
}

pub fn set_enabled_checked(enabled: bool, paths: Option<&dyn PathProvider>) -> Result<(), String> {
    let commit_guard = BUILD_COMMIT_MUTEX.lock().unwrap_or_else(|poisoned| {
        log::warn!("[Indexer] commit mutex poisoned; recovering");
        poisoned.into_inner()
    });
    let was_enabled = INDEXER_ENABLED.swap(enabled, Ordering::Relaxed);
    if was_enabled != enabled {
        INDEXER_CONFIGURATION_GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    if !enabled {
        set_build_cancelled(true);
        let mut index = FILE_INDEX
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        index.entries.clear();
        index.last_built = None;
        index.metadata = IndexMetadata::default();
        drop(index);
        let build_is_running = INDEX_BUILD_COORDINATOR.is_running();
        update_index_status(|status| {
            status.phase = if build_is_running {
                "stopping".to_string()
            } else {
                "idle".to_string()
            };
            status.scanned_entries = 0;
            status.indexed_entries = 0;
            status.roots_processed = 0;
            status.total_roots = 0;
            status.last_error = None;
        });
    } else {
        let build_is_running = INDEX_BUILD_COORDINATOR.is_running();
        update_index_status(|status| {
            status.phase = if build_is_running {
                status.phase.clone()
            } else {
                "idle".to_string()
            };
            status.last_error = None;
        });
    }
    drop(commit_guard);

    if was_enabled != enabled {
        INDEX_BUILD_COORDINATOR.mark_stale();
    }
    INDEX_BUILD_COORDINATOR.notify_waiters();
    if enabled {
        return Ok(());
    }

    if let Some(paths) = paths {
        let path = match index_path(paths) {
            Ok(path) => path,
            Err(error) => {
                update_index_status(|status| status.last_error = Some(error.clone()));
                return Err(error);
            }
        };
        let commit_guard = BUILD_COMMIT_MUTEX.lock().unwrap_or_else(|poisoned| {
            log::warn!("[Indexer] commit mutex poisoned; recovering");
            poisoned.into_inner()
        });
        if !INDEXER_ENABLED.load(Ordering::Relaxed) {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    let removal_error =
                        format!("Could not remove index cache {}: {error}", path.display());
                    let message = match mark_index_cache_invalidated(&path) {
                        Ok(()) => format!(
                            "{removal_error}; marked the persisted cache stale for next launch"
                        ),
                        Err(marker_error) => format!(
                            "{removal_error}; could not mark the persisted cache stale: {marker_error}"
                        ),
                    };
                    update_index_status(|status| status.last_error = Some(message.clone()));
                    drop(commit_guard);
                    return Err(message);
                }
            }
        }
        drop(commit_guard);
    }
    Ok(())
}

pub fn set_enabled(enabled: bool, paths: Option<&dyn PathProvider>) {
    if let Err(error) = set_enabled_checked(enabled, paths) {
        log::warn!("[Indexer] Could not apply enabled state: {error}");
    }
}

pub fn is_enabled() -> bool {
    INDEXER_ENABLED.load(Ordering::Relaxed)
}

pub fn report_control_error(error: Option<String>) {
    update_index_status(|status| status.last_error = error);
}

#[cfg(test)]
#[path = "indexer_tests.rs"]
mod tests;

#[cfg(test)]
mod index_lifecycle_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{mpsc, Barrier};
    use std::thread;
    use std::time::{Duration, Instant};

    // Failure modes covered before implementing the lifecycle: initial search
    // reads before a scan publishes; a persisted cache is treated as fresh;
    // an empty successful scan is rebuilt forever; concurrent queries launch
    // duplicate scans; one query's cancellation kills another query's shared
    // scan; disable/build failure leaves waiters hanging or serves stale data;
    // explicit refresh and the five-minute freshness boundary are ignored.
    fn enabled() -> Arc<dyn Fn() -> bool + Send + Sync> {
        Arc::new(|| true)
    }

    fn build_cancelled() -> Arc<dyn Fn() -> bool + Send + Sync> {
        Arc::new(|| false)
    }

    fn prepare() -> Arc<dyn Fn() -> Result<(), String> + Send + Sync> {
        Arc::new(|| Ok(()))
    }

    fn scan(root: PathBuf) -> impl FnOnce() -> Result<Vec<IndexEntry>, String> + Send + 'static {
        move || Ok(build_index_from_locations(&[root]))
    }

    fn publish_to(
        destination: Arc<RwLock<Vec<IndexEntry>>>,
    ) -> impl FnOnce(Vec<IndexEntry>) -> Result<(), String> + Send + 'static {
        move |entries| {
            *destination.write().unwrap() = entries;
            Ok(())
        }
    }

    fn names(entries: &[IndexEntry]) -> Vec<String> {
        entries
            .iter()
            .filter(|entry| entry.is_file)
            .map(|entry| entry.name.clone())
            .collect()
    }

    fn temp_index_root() -> tempfile::TempDir {
        tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap()
    }

    fn test_index_entry(name: &str) -> IndexEntry {
        IndexEntry {
            name: name.to_string(),
            name_lower: name.to_lowercase(),
            path: format!("/tmp/{name}"),
            is_directory: false,
            is_file: true,
            is_hidden: false,
            size: 1,
            modified: 0.0,
        }
    }

    #[test]
    fn first_query_waits_for_temp_filesystem_scan_before_reading_results() {
        let root = temp_index_root();
        fs::write(root.path().join("needle.txt"), "x").unwrap();
        let coordinator = Arc::new(IndexBuildCoordinator::default());
        let published = Arc::new(RwLock::new(Vec::new()));
        let entered = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let (tx, rx) = mpsc::channel();

        let thread_coordinator = Arc::clone(&coordinator);
        let thread_published = Arc::clone(&published);
        let thread_entered = Arc::clone(&entered);
        let thread_release = Arc::clone(&release);
        let root = root.path().to_path_buf();
        let search = thread::spawn(move || {
            let result = thread_coordinator.ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                || false,
                move || {
                    thread_entered.wait();
                    thread_release.wait();
                    Ok(build_index_from_locations(&[root]))
                },
                publish_to(thread_published),
            );
            tx.send(result).unwrap();
        });

        entered.wait();
        assert!(
            rx.try_recv().is_err(),
            "search returned before index publication"
        );
        assert!(published.read().unwrap().is_empty());
        release.wait();
        rx.recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
        search.join().unwrap();
        assert_eq!(names(&published.read().unwrap()), ["needle.txt"]);
    }

    #[test]
    fn first_session_refresh_reconciles_persisted_additions_and_removals_once() {
        let root = temp_index_root();
        let removed = root.path().join("removed.txt");
        fs::write(&removed, "old").unwrap();
        let published = Arc::new(RwLock::new(vec![test_index_entry("stale.txt")]));
        fs::remove_file(&removed).unwrap();
        fs::write(root.path().join("added.txt"), "new").unwrap();
        let coordinator = IndexBuildCoordinator::default();
        let scans = Arc::new(AtomicUsize::new(0));
        let root_path = root.path().to_path_buf();

        let first_scans = Arc::clone(&scans);
        coordinator
            .ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                || false,
                move || {
                    first_scans.fetch_add(1, Ordering::SeqCst);
                    scan(root_path)()
                },
                publish_to(Arc::clone(&published)),
            )
            .unwrap();

        assert_eq!(names(&published.read().unwrap()), ["added.txt"]);
        coordinator
            .ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                || false,
                {
                    let scans = Arc::clone(&scans);
                    move || {
                        scans.fetch_add(1, Ordering::SeqCst);
                        Ok(Vec::new())
                    }
                },
                publish_to(Arc::clone(&published)),
            )
            .unwrap();
        assert_eq!(scans.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn successful_empty_index_is_ready_and_does_not_rebuild_repeatedly() {
        let published = Arc::new(RwLock::new(Vec::new()));
        let coordinator = IndexBuildCoordinator::default();
        let scans = Arc::new(AtomicUsize::new(0));

        for _ in 0..2 {
            let scans = Arc::clone(&scans);
            coordinator
                .ensure_ready(
                    false,
                    enabled(),
                    build_cancelled(),
                    prepare(),
                    || false,
                    move || {
                        scans.fetch_add(1, Ordering::SeqCst);
                        Ok(Vec::new())
                    },
                    publish_to(Arc::clone(&published)),
                )
                .unwrap();
        }
        assert!(published.read().unwrap().is_empty());
        assert_eq!(scans.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn concurrent_queries_share_one_build_and_receive_the_published_index() {
        let root = temp_index_root();
        fs::write(root.path().join("shared.txt"), "x").unwrap();
        let coordinator = Arc::new(IndexBuildCoordinator::default());
        let published = Arc::new(RwLock::new(Vec::new()));
        let started = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let build_count = Arc::new(AtomicUsize::new(0));
        let (first_tx, first_rx) = mpsc::channel();
        let (second_tx, second_rx) = mpsc::channel();

        let first_coordinator = Arc::clone(&coordinator);
        let first_published = Arc::clone(&published);
        let first_started = Arc::clone(&started);
        let first_release = Arc::clone(&release);
        let first_count = Arc::clone(&build_count);
        let first_root = root.path().to_path_buf();
        let first = thread::spawn(move || {
            let result = first_coordinator.ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                || false,
                move || {
                    first_count.fetch_add(1, Ordering::SeqCst);
                    first_started.wait();
                    first_release.wait();
                    Ok(build_index_from_locations(&[first_root]))
                },
                publish_to(first_published),
            );
            first_tx.send(result).unwrap();
        });

        started.wait();
        let second_coordinator = Arc::clone(&coordinator);
        let second_published = Arc::clone(&published);
        let second_count = Arc::clone(&build_count);
        let second_root = root.path().to_path_buf();
        let second = thread::spawn(move || {
            let result = second_coordinator.ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                || false,
                move || {
                    second_count.fetch_add(1, Ordering::SeqCst);
                    Ok(build_index_from_locations(&[second_root]))
                },
                publish_to(second_published),
            );
            second_tx.send(result).unwrap();
        });

        thread::sleep(Duration::from_millis(30));
        assert_eq!(build_count.load(Ordering::SeqCst), 1);
        release.wait();
        first_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        second_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        first.join().unwrap();
        second.join().unwrap();
        assert_eq!(build_count.load(Ordering::SeqCst), 1);
        assert_eq!(names(&published.read().unwrap()), ["shared.txt"]);
    }

    #[test]
    fn cancelling_one_waiter_does_not_cancel_the_shared_build_for_another() {
        let root = temp_index_root();
        fs::write(root.path().join("shared.txt"), "x").unwrap();
        let coordinator = Arc::new(IndexBuildCoordinator::default());
        let published = Arc::new(RwLock::new(Vec::new()));
        let started = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let caller_cancelled = Arc::new(AtomicBool::new(false));
        let (owner_tx, owner_rx) = mpsc::channel();
        let (cancelled_tx, cancelled_rx) = mpsc::channel();

        let owner_coordinator = Arc::clone(&coordinator);
        let owner_published = Arc::clone(&published);
        let owner_started = Arc::clone(&started);
        let owner_release = Arc::clone(&release);
        let owner_root = root.path().to_path_buf();
        let owner = thread::spawn(move || {
            let result = owner_coordinator.ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                || false,
                move || {
                    owner_started.wait();
                    owner_release.wait();
                    Ok(build_index_from_locations(&[owner_root]))
                },
                publish_to(owner_published),
            );
            owner_tx.send(result).unwrap();
        });
        started.wait();

        let waiting_coordinator = Arc::clone(&coordinator);
        let waiting_published = Arc::clone(&published);
        let waiting_cancelled = Arc::clone(&caller_cancelled);
        let waiter = thread::spawn(move || {
            let result = waiting_coordinator.ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                move || waiting_cancelled.load(Ordering::SeqCst),
                || panic!("a waiter must not start another build"),
                publish_to(waiting_published),
            );
            cancelled_tx.send(result).unwrap();
        });

        thread::sleep(Duration::from_millis(30));
        caller_cancelled.store(true, Ordering::SeqCst);
        assert!(cancelled_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
            .is_err());
        assert!(
            owner_rx.try_recv().is_err(),
            "cancelled waiter stopped shared work"
        );
        release.wait();
        owner_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        owner.join().unwrap();
        waiter.join().unwrap();
        assert_eq!(names(&published.read().unwrap()), ["shared.txt"]);
    }

    #[test]
    fn disabling_during_build_releases_waiter_and_never_publishes_stale_entries() {
        let root = temp_index_root();
        fs::write(root.path().join("stale.txt"), "x").unwrap();
        let enabled_state = Arc::new(AtomicBool::new(true));
        let enabled_check: Arc<dyn Fn() -> bool + Send + Sync> = {
            let enabled_state = Arc::clone(&enabled_state);
            Arc::new(move || enabled_state.load(Ordering::SeqCst))
        };
        let coordinator = Arc::new(IndexBuildCoordinator::default());
        let published = Arc::new(RwLock::new(vec![test_index_entry("persisted-stale.txt")]));
        let entered = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let (tx, rx) = mpsc::channel();

        let thread_coordinator = Arc::clone(&coordinator);
        let thread_published = Arc::clone(&published);
        let thread_entered = Arc::clone(&entered);
        let thread_release = Arc::clone(&release);
        let thread_enabled = Arc::clone(&enabled_state);
        let root = root.path().to_path_buf();
        let search = thread::spawn(move || {
            let result = thread_coordinator.ensure_ready(
                false,
                enabled_check,
                build_cancelled(),
                prepare(),
                || false,
                move || {
                    thread_entered.wait();
                    thread_release.wait();
                    Ok(build_index_from_locations(&[root]))
                },
                move |entries| {
                    if !thread_enabled.load(Ordering::SeqCst) {
                        return Err("Indexer is disabled".to_string());
                    }
                    *thread_published.write().unwrap() = entries;
                    Ok(())
                },
            );
            tx.send(result).unwrap();
        });

        entered.wait();
        enabled_state.store(false, Ordering::SeqCst);
        assert!(rx.recv_timeout(Duration::from_secs(1)).unwrap().is_err());
        assert_eq!(names(&published.read().unwrap()), ["persisted-stale.txt"]);
        release.wait();
        search.join().unwrap();
    }

    #[test]
    fn build_failure_returns_error_and_a_later_search_can_retry() {
        let coordinator = IndexBuildCoordinator::default();
        let published = Arc::new(RwLock::new(Vec::new()));
        let failed = coordinator.ensure_ready(
            false,
            enabled(),
            build_cancelled(),
            prepare(),
            || false,
            || Err("injected scan failure".to_string()),
            publish_to(Arc::clone(&published)),
        );
        assert_eq!(failed, Err("injected scan failure".to_string()));

        coordinator
            .ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                || false,
                || Ok(vec![test_index_entry("recovered.txt")]),
                publish_to(Arc::clone(&published)),
            )
            .unwrap();
        assert_eq!(names(&published.read().unwrap()), ["recovered.txt"]);
    }

    #[test]
    fn cancelling_a_shared_build_releases_waiters_without_publishing_cached_entries() {
        let root = temp_index_root();
        fs::write(root.path().join("fresh.txt"), "x").unwrap();
        let build_cancelled_state = Arc::new(AtomicBool::new(false));
        let cancelled_check: Arc<dyn Fn() -> bool + Send + Sync> = {
            let build_cancelled_state = Arc::clone(&build_cancelled_state);
            Arc::new(move || build_cancelled_state.load(Ordering::SeqCst))
        };
        let coordinator = Arc::new(IndexBuildCoordinator::default());
        let published = Arc::new(RwLock::new(vec![test_index_entry("cached-stale.txt")]));
        let entered = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let (tx, rx) = mpsc::channel();

        let thread_coordinator = Arc::clone(&coordinator);
        let thread_published = Arc::clone(&published);
        let thread_entered = Arc::clone(&entered);
        let thread_release = Arc::clone(&release);
        let thread_cancelled = Arc::clone(&build_cancelled_state);
        let root = root.path().to_path_buf();
        let search = thread::spawn(move || {
            let result = thread_coordinator.ensure_ready(
                false,
                enabled(),
                cancelled_check,
                prepare(),
                || false,
                move || {
                    thread_entered.wait();
                    thread_release.wait();
                    Ok(build_index_from_locations(&[root]))
                },
                move |entries| {
                    if thread_cancelled.load(Ordering::SeqCst) {
                        return Err("Index build was cancelled".to_string());
                    }
                    *thread_published.write().unwrap() = entries;
                    Ok(())
                },
            );
            tx.send(result).unwrap();
        });

        entered.wait();
        build_cancelled_state.store(true, Ordering::SeqCst);
        assert!(rx.recv_timeout(Duration::from_secs(1)).unwrap().is_err());
        assert_eq!(names(&published.read().unwrap()), ["cached-stale.txt"]);
        release.wait();
        search.join().unwrap();
    }

    #[test]
    fn explicit_rebuild_refreshes_a_fresh_index() {
        let root = temp_index_root();
        fs::write(root.path().join("before.txt"), "x").unwrap();
        let published = Arc::new(RwLock::new(Vec::new()));
        let coordinator = IndexBuildCoordinator::default();
        let scans = Arc::new(AtomicUsize::new(0));
        let root_path = root.path().to_path_buf();
        for force in [false, true] {
            let scans = Arc::clone(&scans);
            let root_path = root_path.clone();
            coordinator
                .ensure_ready(
                    force,
                    enabled(),
                    build_cancelled(),
                    prepare(),
                    || false,
                    move || {
                        scans.fetch_add(1, Ordering::SeqCst);
                        scan(root_path)()
                    },
                    publish_to(Arc::clone(&published)),
                )
                .unwrap();
            if !force {
                fs::write(root.path().join("after.txt"), "x").unwrap();
            }
        }
        assert_eq!(scans.load(Ordering::SeqCst), 2);
        let mut published_names = names(&published.read().unwrap());
        published_names.sort();
        assert_eq!(published_names, ["after.txt", "before.txt"]);
    }

    #[test]
    fn stale_successful_build_is_refreshed_at_five_minutes() {
        let coordinator = IndexBuildCoordinator::default();
        {
            let mut state = coordinator.state.lock().unwrap();
            state.refresh_on_first_search = false;
            state.last_successful_at = Some(Instant::now() - INDEX_REFRESH_INTERVAL);
        }
        let scans = Arc::new(AtomicUsize::new(0));
        let scans_for_build = Arc::clone(&scans);
        coordinator
            .ensure_ready(
                false,
                enabled(),
                build_cancelled(),
                prepare(),
                || false,
                move || {
                    scans_for_build.fetch_add(1, Ordering::SeqCst);
                    Ok(Vec::<IndexEntry>::new())
                },
                |_| Ok(()),
            )
            .unwrap();
        assert_eq!(scans.load(Ordering::SeqCst), 1);
    }
}
