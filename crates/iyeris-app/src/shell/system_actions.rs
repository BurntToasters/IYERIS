//! Settings actions that reach outside the window: folders, logs, diagnostics, settings files,
//! the thumbnail cache, Finder/Explorer integration, login start, updates, licenses and links.
//!
//! # Failure modes
//!
//! 1. A headless fixture opens Finder, a browser, an installer or an elevated process: fixture
//!    runs (`fixture_clipboard_only`) report what they would open in the status line instead,
//!    and never install shell integration or restart elevated.
//! 2. A slow action blocks the frame: every filesystem, process or network step runs on a
//!    blocking task and reports back through the channel, waking the window.
//! 3. A second press starts a duplicate job while one runs: the busy job disables its buttons
//!    and later completions for an older job of the same kind are still shown once.
//! 4. A cancelled Save/Open dialog reports an error: cancelling leaves the status unchanged.
//! 5. Import drops unrelated settings or applies an invalid file: `import_settings_text` merges
//!    known keys over the current settings and rejects files with none.
//! 6. Fixtures read or change the real Finder/Explorer integration: fixtures report a fixed
//!    "not checked" status and never install.
//! 7. Login start writes to the real home in fixtures: entries live under the window's home
//!    folder, which fixtures isolate.
//! 8. The update check reaches the network in fixtures: fixtures must name a local manifest
//!    folder in `IYERIS_FIXTURE_UPDATE_BASE`, otherwise the check reports that it is off.
//! 9. A store-managed install offers an update: the store message is shown instead.

use std::path::PathBuf;
use std::sync::mpsc;

use iyeris_core::autostart::{self, AutostartStatus};
use iyeris_core::updater::{self, UpdateCheck};
use rune::{FileDialogOptions, Tx};

use super::BrowserState;

/// The jobs the Settings panel can start; at most one of each kind runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SystemJob {
    OpenSettingsFolder,
    OpenLogs,
    ExportDiagnostics,
    ExportSettings,
    ImportSettings,
    ClearThumbnailCache,
    ThumbnailCacheSize,
    IntegrationStatus,
    InstallIntegration,
    UninstallIntegration,
    AutostartStatus,
    Autostart,
    CheckUpdates,
    Licenses,
    OpenLink,
    RestartAsAdmin,
}

enum SystemOutcome {
    Message(String),
    Update(UpdateCheck),
    CacheSize(u64),
    Integration { installed: bool, message: String },
    Licenses(String),
    Autostart(AutostartStatus, Option<String>),
    Imported(Box<iyeris_core::settings_v4::Settings>, usize),
}

struct SystemCompletion {
    job: SystemJob,
    /// Startup checks stay quiet unless they find an update.
    quiet: bool,
    result: Result<SystemOutcome, String>,
}

/// One line of feedback under the system controls.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SystemStatus {
    pub(crate) text: String,
    pub(crate) error: bool,
}

pub(crate) struct SystemActions {
    sender: mpsc::Sender<SystemCompletion>,
    receiver: mpsc::Receiver<SystemCompletion>,
    pub(crate) busy: Vec<SystemJob>,
    pub(crate) status: Option<SystemStatus>,
    pub(crate) update: Option<UpdateCheck>,
    pub(crate) cache_size: Option<u64>,
    pub(crate) integration: Option<(bool, String)>,
    pub(crate) autostart: Option<AutostartStatus>,
    pub(crate) licenses: Option<String>,
    pub(crate) licenses_open: bool,
    pub(crate) startup_check_started: bool,
    /// The user asked for a check while the quiet startup check was running: report its result.
    update_check_promoted: bool,
    /// The channel changed while a check ran: its result is for the old channel.
    update_check_stale: bool,
    /// Status, cache size and login-start state were read for the open Settings panel.
    refreshed_for_settings: bool,
    /// The window was built with `keep_running`, so a close may only hide it (minimize to tray).
    pub(crate) keep_running: bool,
}

impl Default for SystemActions {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender,
            receiver,
            busy: Vec::new(),
            status: None,
            update: None,
            cache_size: None,
            integration: None,
            autostart: None,
            licenses: None,
            licenses_open: false,
            startup_check_started: false,
            update_check_promoted: false,
            update_check_stale: false,
            refreshed_for_settings: false,
            keep_running: false,
        }
    }
}

impl SystemActions {
    pub(crate) fn is_busy(&self, job: SystemJob) -> bool {
        self.busy.contains(&job)
    }
}

/// Links in Settings › About (v3 `rendererExternalLinks.ts`).
pub(crate) const GITHUB_URL: &str = "https://github.com/BurntToasters/IYERIS";
pub(crate) const HELP_URL: &str = "https://help.rosie.run/iyeris/en-us/faq";
pub(crate) const SUPPORT_URL: &str = "https://rosie.run/support";
pub(crate) const ROSIE_URL: &str = "https://rosie.run";
pub(crate) const LUCIDE_URL: &str = "https://github.com/lucide-icons/lucide";
pub(crate) const SEVEN_ZIP_URL: &str = "https://www.7-zip.org";

fn today() -> String {
    jiff::Timestamp::now().strftime("%Y-%m-%d").to_string()
}

fn fixture_update_base() -> Option<String> {
    std::env::var("IYERIS_FIXTURE_UPDATE_BASE")
        .ok()
        .filter(|value| !value.trim().is_empty())
}

impl BrowserState {
    fn fixture_mode(&self) -> bool {
        self.fixture_clipboard_only
    }

    fn run_system_job(
        &mut self,
        job: SystemJob,
        quiet: bool,
        work: impl FnOnce() -> Result<SystemOutcome, String> + Send + 'static,
    ) {
        if self.system.is_busy(job) {
            return;
        }
        self.system.busy.push(job);
        let sender = self.system.sender.clone();
        let wake = self.waker.clone();
        tokio::spawn(async move {
            let result = tokio::task::spawn_blocking(work)
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            if sender.send(SystemCompletion { job, quiet, result }).is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
    }

    fn system_message(&mut self, text: impl Into<String>, error: bool) {
        self.system.status = Some(SystemStatus {
            text: text.into(),
            error,
        });
    }

    /// Applies finished jobs. Returns whether anything changed.
    pub(crate) fn poll_system_actions(&mut self) -> bool {
        let mut changed = false;
        if !self.system.startup_check_started {
            self.system.startup_check_started = true;
            if self.settings.auto_check_updates
                && (!self.fixture_mode() || fixture_update_base().is_some())
            {
                self.start_update_check(true);
            }
        }
        if self.settings_panel_open != self.system.refreshed_for_settings {
            self.system.refreshed_for_settings = self.settings_panel_open;
            if self.settings_panel_open {
                self.refresh_thumbnail_cache_size();
                self.refresh_integration_status();
                self.refresh_autostart();
            }
        }
        while let Ok(completion) = self.system.receiver.try_recv() {
            changed = true;
            self.system.busy.retain(|job| *job != completion.job);
            let mut completion = completion;
            if completion.job == SystemJob::CheckUpdates {
                let promoted = std::mem::take(&mut self.system.update_check_promoted);
                if std::mem::take(&mut self.system.update_check_stale) {
                    if promoted {
                        self.start_update_check(false);
                    }
                    continue;
                }
                completion.quiet &= !promoted;
            }
            match completion.result {
                Ok(SystemOutcome::Message(text)) => self.system_message(text, false),
                Ok(SystemOutcome::CacheSize(bytes)) => self.system.cache_size = Some(bytes),
                Ok(SystemOutcome::Integration { installed, message }) => {
                    self.system.integration = Some((installed, message));
                }
                Ok(SystemOutcome::Licenses(text)) => {
                    self.system.licenses = Some(text);
                    self.system.licenses_open = true;
                }
                Ok(SystemOutcome::Autostart(status, message)) => {
                    self.system.autostart = Some(status);
                    if let Some(message) = message {
                        self.system_message(message, false);
                    }
                }
                Ok(SystemOutcome::Imported(settings, count)) => {
                    let show_hidden_before = self.settings.show_hidden_files;
                    self.settings = *settings;
                    self.persist_settings();
                    if self.settings.show_hidden_files != show_hidden_before && !self.is_home() {
                        self.start_listing();
                    }
                    self.system_message(format!("Imported {count} settings successfully"), false);
                }
                Ok(SystemOutcome::Update(check)) => {
                    let text = update_summary(&check);
                    let has_update = check.has_update;
                    self.system.update = Some(check);
                    if !completion.quiet || has_update {
                        self.system_message(text.clone(), false);
                    }
                    if completion.quiet && has_update {
                        self.action_status = Some(format!("{text} Open Settings › Advanced."));
                    }
                }
                Err(error) => {
                    if !completion.quiet {
                        self.system_message(error, true);
                    }
                }
            }
        }
        changed
    }

    /// Opens a folder in the system file manager, or reports it in fixtures.
    fn open_folder_job(&mut self, job: SystemJob, path: Result<PathBuf, String>, what: &str) {
        let path = match path {
            Ok(path) => path,
            Err(error) => return self.system_message(error, true),
        };
        if self.fixture_mode() {
            return self.system_message(
                format!("Fixture: would open the {what} at {}", path.display()),
                false,
            );
        }
        let what = what.to_string();
        self.run_system_job(job, false, move || {
            std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
            open_path(&path)?;
            Ok(SystemOutcome::Message(format!("Opened the {what}")))
        });
    }

    pub(crate) fn open_settings_folder(&mut self) {
        let path = self.paths.app_data_dir().map_err(|error| error.to_string());
        self.open_folder_job(SystemJob::OpenSettingsFolder, path, "settings folder");
    }

    pub(crate) fn open_logs_folder(&mut self) {
        let path = self.paths.app_log_dir().map_err(|error| error.to_string());
        self.open_folder_job(SystemJob::OpenLogs, path, "logs folder");
    }

    pub(crate) fn open_link(&mut self, url: &'static str) {
        if self.fixture_mode() {
            return self.system_message(format!("Fixture: would open {url}"), false);
        }
        self.run_system_job(SystemJob::OpenLink, false, move || {
            open_url(url)?;
            Ok(SystemOutcome::Message(format!("Opened {url}")))
        });
    }

    pub(crate) fn export_settings(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Export Settings".into(),
            file_name: Some(format!("iyeris-settings-{}.json", today())),
            directory: Some(PathBuf::from(&self.home_folder)),
            ..Default::default()
        }
        .filter("JSON", &["json"]);
        tx.save_file(options, |state: &mut BrowserState, result, _tx| {
            let path = match result {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(error) => return state.system_message(error.to_string(), true),
            };
            let text = match serde_json::to_string_pretty(&state.settings) {
                Ok(text) => text,
                Err(error) => return state.system_message(error.to_string(), true),
            };
            state.run_system_job(SystemJob::ExportSettings, false, move || {
                std::fs::write(&path, text).map_err(|error| error.to_string())?;
                Ok(SystemOutcome::Message(format!(
                    "Settings exported to {}",
                    path.display()
                )))
            });
        });
    }

    pub(crate) fn import_settings(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Import Settings".into(),
            directory: Some(PathBuf::from(&self.home_folder)),
            ..Default::default()
        }
        .filter("JSON", &["json"]);
        tx.open_file(options, |state: &mut BrowserState, result, _tx| {
            let path = match result {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(error) => return state.system_message(error.to_string(), true),
            };
            let current = state.settings.clone();
            state.run_system_job(SystemJob::ImportSettings, false, move || {
                let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
                if metadata.len() > iyeris_core::settings_v4::MAX_SETTINGS_IMPORT_BYTES {
                    return Err("Settings file exceeds 8 MiB limit".into());
                }
                let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
                let (settings, count) =
                    iyeris_core::settings_v4::import_settings_text(&current, &text)
                        .map_err(|error| format!("Failed to import settings: {error}"))?;
                Ok(SystemOutcome::Imported(Box::new(settings), count))
            });
        });
    }

    pub(crate) fn export_diagnostics(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Export Diagnostics".into(),
            file_name: Some(format!("iyeris-diagnostics-{}.json", today())),
            directory: Some(PathBuf::from(&self.home_folder)),
            ..Default::default()
        }
        .filter("JSON", &["json"]);
        tx.save_file(options, |state: &mut BrowserState, result, _tx| {
            let path = match result {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(error) => return state.system_message(error.to_string(), true),
            };
            let paths = state.paths.clone();
            state.run_system_job(SystemJob::ExportDiagnostics, false, move || {
                let content = iyeris_core::system::export_diagnostics_content(
                    paths.as_ref(),
                    env!("CARGO_PKG_VERSION"),
                )
                .map_err(|error| error.to_string())?;
                iyeris_core::system::write_diagnostics_file(&path, &content)
                    .map_err(|error| error.to_string())?;
                Ok(SystemOutcome::Message(format!(
                    "Diagnostics exported to {}",
                    path.display()
                )))
            });
        });
    }

    pub(crate) fn refresh_thumbnail_cache_size(&mut self) {
        let paths = self.paths.clone();
        self.run_system_job(SystemJob::ThumbnailCacheSize, true, move || {
            let size = tokio::runtime::Handle::current()
                .block_on(iyeris_core::thumbnails::get_thumbnail_cache_size(
                    paths.as_ref(),
                ))
                .map_err(|error| error.to_string())?;
            Ok(SystemOutcome::CacheSize(size.size_bytes))
        });
    }

    pub(crate) fn clear_thumbnail_cache(&mut self) {
        let paths = self.paths.clone();
        self.run_system_job(SystemJob::ClearThumbnailCache, false, move || {
            tokio::runtime::Handle::current()
                .block_on(iyeris_core::thumbnails::clear_thumbnail_cache(
                    paths.as_ref(),
                ))
                .map_err(|error| error.to_string())?;
            Ok(SystemOutcome::CacheSize(0))
        });
        self.system_message("Thumbnail cache cleared", false);
    }

    pub(crate) fn refresh_integration_status(&mut self) {
        if self.fixture_mode() {
            self.system.integration = Some((
                false,
                "Fixture: system integration is not checked".to_string(),
            ));
            return;
        }
        self.run_system_job(SystemJob::IntegrationStatus, true, || {
            let value = tokio::runtime::Handle::current()
                .block_on(iyeris_core::system::get_native_integration_status())
                .map_err(|error| error.to_string())?;
            Ok(SystemOutcome::Integration {
                installed: value["installed"].as_bool().unwrap_or(false),
                message: value["message"].as_str().unwrap_or_default().to_string(),
            })
        });
    }

    pub(crate) fn set_native_integration(&mut self, install: bool) {
        if self.fixture_mode() {
            return self.system_message(
                format!(
                    "Fixture: would {} native integration",
                    if install { "install" } else { "uninstall" }
                ),
                false,
            );
        }
        let job = if install {
            SystemJob::InstallIntegration
        } else {
            SystemJob::UninstallIntegration
        };
        self.run_system_job(job, false, move || {
            let handle = tokio::runtime::Handle::current();
            if install {
                handle.block_on(iyeris_core::system::install_native_integration())
            } else {
                handle.block_on(iyeris_core::system::uninstall_native_integration())
            }
            .map_err(|error| error.to_string())?;
            let value = handle
                .block_on(iyeris_core::system::get_native_integration_status())
                .map_err(|error| error.to_string())?;
            Ok(SystemOutcome::Integration {
                installed: value["installed"].as_bool().unwrap_or(install),
                message: value["message"].as_str().unwrap_or_default().to_string(),
            })
        });
    }

    pub(crate) fn refresh_autostart(&mut self) {
        let home = PathBuf::from(&self.home_folder);
        self.run_system_job(SystemJob::AutostartStatus, true, move || {
            let exe = std::env::current_exe().map_err(|error| error.to_string())?;
            Ok(SystemOutcome::Autostart(
                autostart::get_autostart(&home, &exe),
                None,
            ))
        });
    }

    pub(crate) fn set_start_on_login(&mut self, enabled: bool) {
        self.settings.start_on_login = enabled;
        self.persist_settings();
        let home = PathBuf::from(&self.home_folder);
        self.run_system_job(SystemJob::Autostart, false, move || {
            let exe = std::env::current_exe().map_err(|error| error.to_string())?;
            autostart::set_autostart(&home, &exe, enabled).map_err(|error| error.to_string())?;
            Ok(SystemOutcome::Autostart(
                autostart::get_autostart(&home, &exe),
                Some(if enabled {
                    "IYERIS will start at login".to_string()
                } else {
                    "IYERIS will not start at login".to_string()
                }),
            ))
        });
    }

    pub(crate) fn start_update_check(&mut self, quiet: bool) {
        let fixture_base = fixture_update_base();
        if self.fixture_mode() && fixture_base.is_none() {
            return self.system_message("Update checks are off in fixtures", false);
        }
        if self.system.is_busy(SystemJob::CheckUpdates) {
            self.system.update_check_promoted |= !quiet;
            return;
        }
        let channel = self.settings.update_channel;
        let store = if fixture_base.is_some() {
            None
        } else {
            updater::StoreInstall::detect(cfg!(feature = "mas"))
        };
        self.run_system_job(SystemJob::CheckUpdates, quiet, move || {
            let version = std::env::var("IYERIS_FIXTURE_APP_VERSION")
                .unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
            updater::check_for_updates(channel, &version, fixture_base.as_deref(), store)
                .map(SystemOutcome::Update)
                .map_err(|error| format!("Failed to check for updates: {error}"))
        });
    }

    /// Applies a new update channel; a check still running for the old channel is discarded.
    pub(crate) fn set_update_channel(&mut self, channel: iyeris_core::settings_v4::UpdateChannel) {
        if self.settings.update_channel == channel {
            return;
        }
        self.settings.update_channel = channel;
        self.system.update = None;
        if self.system.is_busy(SystemJob::CheckUpdates) {
            self.system.update_check_stale = true;
        }
        self.persist_settings();
    }

    pub(crate) fn open_update_download(&mut self) {
        self.open_link(updater::RELEASES_PAGE);
    }

    pub(crate) fn show_licenses(&mut self) {
        if self.system.licenses.is_some() {
            self.system.licenses_open = true;
            return;
        }
        self.run_system_job(SystemJob::Licenses, false, || {
            let resource_dir = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()));
            let lookup: iyeris_core::system::BundledAssetLookup = std::sync::Arc::new(|_| None);
            // Release builds ship `licenses.json` / `licenses-cargo.json` next to the executable;
            // without them (development, fixtures) the IYERIS license itself is shown.
            let text = tokio::runtime::Handle::current()
                .block_on(iyeris_core::system::get_licenses(resource_dir, lookup))
                .map(|payload| licenses_text(&payload))
                .unwrap_or_else(|_| IYERIS_LICENSE.to_string());
            Ok(SystemOutcome::Licenses(text))
        });
    }

    pub(crate) fn restart_as_admin(&mut self) {
        self.settings_ui.pending_confirm = None;
        if self.fixture_mode() {
            return self.system_message("Fixture: would restart as administrator", false);
        }
        self.run_system_job(SystemJob::RestartAsAdmin, false, || {
            tokio::runtime::Handle::current()
                .block_on(iyeris_core::elevated::restart_as_admin())
                .map_err(|error| error.to_string())?;
            Ok(SystemOutcome::Message(
                "Restarting as administrator…".to_string(),
            ))
        });
    }
}

/// The IYERIS license, shown when no third-party license list ships with the build.
const IYERIS_LICENSE: &str = include_str!("../../../../LICENSE");

/// Turns the core's licenses JSON into readable text; falls back to the raw payload.
fn licenses_text(payload: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
        return payload.to_string();
    };
    let mut out = String::new();
    if let Some(entries) = value.as_object() {
        for (name, entry) in entries {
            out.push_str(name);
            if let Some(license) = entry["licenses"].as_str().or(entry["license"].as_str()) {
                out.push_str(" — ");
                out.push_str(license);
            }
            out.push('\n');
        }
    } else if let Some(entries) = value.as_array() {
        for entry in entries {
            let name = entry["name"].as_str().unwrap_or("?");
            let license = entry["license"]
                .as_str()
                .or(entry["licenses"].as_str())
                .unwrap_or("");
            out.push_str(&format!("{name} — {license}\n"));
        }
    }
    if out.is_empty() {
        payload.to_string()
    } else {
        out
    }
}

pub(crate) fn update_summary(check: &UpdateCheck) -> String {
    if let Some(message) = &check.store_message {
        return message.clone();
    }
    let channel = if check.is_beta { "beta " } else { "" };
    if check.has_update {
        format!(
            "{}pdate available: {} (installed {}).",
            if check.is_beta { "Beta u" } else { "U" },
            check.latest_version,
            check.current_version
        )
    } else {
        format!(
            "You're on the latest {channel}version ({}).",
            check.current_version
        )
    }
}

fn open_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        iyeris_core::native_macos::open_path(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        open_external(path.as_os_str())
    }
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        iyeris_core::native_macos::open_url(url)
    }
    #[cfg(not(target_os = "macos"))]
    {
        open_external(std::ffi::OsStr::new(url))
    }
}

#[cfg(not(target_os = "macos"))]
fn open_external(target: &std::ffi::OsStr) -> Result<(), String> {
    let mut command = if cfg!(target_os = "windows") {
        let mut command = std::process::Command::new("explorer");
        command.arg(target);
        command
    } else {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(target);
        command
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open {}: {error}", target.to_string_lossy()))
}
