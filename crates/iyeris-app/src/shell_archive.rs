//! Archive panel state and cancellable archive jobs for the browser shell.
//!
//! Creation and extraction use core create-only APIs so a raced destination is never replaced.
//! Every completion carries a generation and captured folder/tab; stale work cannot change the
//! current panel. Listing is bounded in the core and uses the same generation guard.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use iyeris_core::CoreError;
use iyeris_core::archive::{self, ArchiveEntry};
use iyeris_core::seams::EventSink;
use rune::{TextEdit, Waker};

const MAX_VISIBLE_ENTRIES: usize = 200;
const SEVEN_Z_DICTIONARY_SIZES: &[&str] =
    &["64k", "256k", "1m", "4m", "8m", "16m", "32m", "64m", "128m"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArchiveMode {
    Create,
    Browse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArchiveFormat {
    Zip,
    SevenZip,
    TarGz,
}

impl ArchiveFormat {
    pub(crate) fn suffix(self) -> &'static str {
        match self {
            Self::Zip => ".zip",
            Self::SevenZip => ".7z",
            Self::TarGz => ".tar.gz",
        }
    }

    fn core_name(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::SevenZip => "7z",
            Self::TarGz => "tar.gz",
        }
    }

    pub(crate) fn supports_encryption(self) -> bool {
        matches!(self, Self::Zip | Self::SevenZip)
    }

    pub(crate) fn supports_encrypt_file_names(self) -> bool {
        self == Self::SevenZip
    }

    pub(crate) fn supports_compression_method(self) -> bool {
        self == Self::Zip
    }

    pub(crate) fn supports_dictionary_size(self) -> bool {
        self == Self::SevenZip
    }

    pub(crate) fn supports_extract_password(archive_path: &str) -> bool {
        let lower = archive_path.to_ascii_lowercase();
        lower.ends_with(".zip") || lower.ends_with(".7z")
    }

    pub(crate) fn is_extractable_archive_path(archive_path: &str) -> bool {
        let lower = archive_path.to_ascii_lowercase();
        [
            ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz2", ".tbz", ".zip", ".7z",
            ".tar",
        ]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
            || (lower.ends_with(".gz") && !lower.ends_with(".tar.gz"))
            || (lower.ends_with(".xz") && !lower.ends_with(".tar.xz"))
    }
}

enum ArchiveResult {
    Created {
        archive_path: String,
        password: Option<String>,
    },
    Listed(Vec<ArchiveEntry>),
    Extracted {
        destination_path: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArchiveJobKind {
    Create,
    Extract,
}

struct ArchiveJob {
    operation_id: String,
    kind: ArchiveJobKind,
    name: String,
    refresh_paths: Vec<String>,
}

#[derive(Clone)]
pub(crate) struct ArchiveJobCompletion {
    pub(crate) operation_id: String,
    pub(crate) kind: ArchiveJobKind,
    pub(crate) name: String,
    pub(crate) succeeded: bool,
    pub(crate) cancelled: bool,
    pub(crate) status: String,
    pub(crate) refresh_paths: Vec<String>,
}

struct ArchiveCompletion {
    generation: u64,
    owner_path: String,
    tab_id: String,
    redaction_secrets: Vec<String>,
    job: Option<ArchiveJob>,
    result: Result<ArchiveResult, CoreError>,
}

#[derive(Clone)]
pub(crate) struct ArchiveProgress {
    pub(crate) generation: u64,
    pub(crate) operation_id: String,
    pub(crate) current: u64,
    pub(crate) total: u64,
    pub(crate) name: String,
}

#[derive(Default)]
pub(crate) struct ArchiveFixtureTiming {
    pub(crate) completion_delay_ms: u64,
    pub(crate) progress_barrier: Option<ArchiveProgressBarrier>,
}

pub(crate) struct ArchiveProgressBarrier {
    pub(crate) current: u64,
    pub(crate) delay_ms: u64,
    pub(crate) snapshot: Option<ArchiveProgressBarrierSnapshot>,
}

pub(crate) struct ArchiveProgressBarrierSnapshot {
    pub(crate) output_path: PathBuf,
    pub(crate) early_member_path: PathBuf,
    pub(crate) late_member_path: PathBuf,
}

#[derive(Default)]
struct ArchiveProgressSlot {
    generation: u64,
    operation_id: Option<String>,
    latest: Option<ArchiveProgress>,
}

struct ArchiveProgressSink {
    slot: Arc<Mutex<ArchiveProgressSlot>>,
    generation: u64,
    operation_id: String,
    progress_barrier: Option<ArchiveProgressBarrier>,
    progress_barrier_triggered: AtomicBool,
}

impl EventSink for ArchiveProgressSink {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        if !matches!(event, "compress-progress" | "extract-progress")
            || payload
                .get("operationId")
                .and_then(serde_json::Value::as_str)
                != Some(self.operation_id.as_str())
        {
            return;
        }
        let (Some(current), Some(total)) = (
            payload.get("current").and_then(serde_json::Value::as_u64),
            payload.get("total").and_then(serde_json::Value::as_u64),
        ) else {
            return;
        };
        let accepted = {
            let mut slot = self
                .slot
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if slot.generation == self.generation
                && slot.operation_id.as_deref() == Some(self.operation_id.as_str())
            {
                slot.latest = Some(ArchiveProgress {
                    generation: self.generation,
                    operation_id: self.operation_id.clone(),
                    current,
                    total,
                    name: payload
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .chars()
                        .take(1024)
                        .collect(),
                });
                true
            } else {
                false
            }
        };
        if accepted
            && self
                .progress_barrier
                .as_ref()
                .is_some_and(|barrier| barrier.current == current)
            && !self.progress_barrier_triggered.swap(true, Ordering::AcqRel)
            && let Some(barrier) = self.progress_barrier.as_ref()
        {
            if let Some(snapshot) = barrier.snapshot.as_ref() {
                let early_metadata = std::fs::metadata(&snapshot.early_member_path).ok();
                let late_metadata = std::fs::metadata(&snapshot.late_member_path).ok();
                let evidence = serde_json::json!({
                    "schema": 1,
                    "current": current,
                    "total": total,
                    "name": payload
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default(),
                    "early_member": snapshot
                        .early_member_path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned()),
                    "early_member_exists": early_metadata.as_ref().is_some_and(|metadata| metadata.is_file()),
                    "early_member_bytes": early_metadata.map(|metadata| metadata.len()),
                    "late_member": snapshot
                        .late_member_path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned()),
                    "late_member_exists": late_metadata.as_ref().is_some_and(|metadata| metadata.is_file()),
                });
                if let Ok(encoded) = serde_json::to_vec(&evidence) {
                    let _ = std::fs::write(&snapshot.output_path, encoded);
                }
            }
            std::thread::sleep(Duration::from_millis(barrier.delay_ms));
        }
    }
}

pub(crate) struct ArchiveUiState {
    pub(crate) open: bool,
    pub(crate) mode: ArchiveMode,
    pub(crate) name_input: TextEdit,
    pub(crate) destination_input: TextEdit,
    pub(crate) destination_parent: TextEdit,
    pub(crate) reuse_existing_destination: bool,
    pub(crate) format: ArchiveFormat,
    pub(crate) compression_level: u32,
    pub(crate) method: String,
    pub(crate) dictionary_size: String,
    pub(crate) password: TextEdit,
    pub(crate) password_confirm: TextEdit,
    pub(crate) encrypt_file_names: bool,
    pub(crate) encryption_method: String,
    pub(crate) extract_password: TextEdit,
    pub(crate) entries: Vec<ArchiveEntry>,
    pub(crate) status: String,
    pub(crate) status_is_error: bool,
    pub(crate) busy: bool,
    pub(crate) cancel_requested: bool,
    pub(crate) archive_path: Option<String>,
    owner_path: String,
    owner_tab_id: String,
    source_paths: Vec<String>,
    operation_id: Option<String>,
    generation: u64,
    progress_slot: Arc<Mutex<ArchiveProgressSlot>>,
    progress_update: Option<ArchiveProgress>,
    job_completion_update: Option<ArchiveJobCompletion>,
    sender: mpsc::Sender<ArchiveCompletion>,
    receiver: mpsc::Receiver<ArchiveCompletion>,
}

impl ArchiveUiState {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            open: false,
            mode: ArchiveMode::Create,
            name_input: TextEdit::new(""),
            destination_input: TextEdit::new(""),
            destination_parent: TextEdit::new(""),
            reuse_existing_destination: false,
            format: ArchiveFormat::Zip,
            compression_level: 5,
            method: "Deflate".into(),
            dictionary_size: String::new(),
            password: secure_text_edit(""),
            password_confirm: secure_text_edit(""),
            encrypt_file_names: false,
            encryption_method: "AES256".into(),
            extract_password: secure_text_edit(""),
            entries: Vec::new(),
            status: String::new(),
            status_is_error: false,
            busy: false,
            cancel_requested: false,
            archive_path: None,
            owner_path: String::new(),
            owner_tab_id: String::new(),
            source_paths: Vec::new(),
            operation_id: None,
            generation: 0,
            progress_slot: Arc::new(Mutex::new(ArchiveProgressSlot::default())),
            progress_update: None,
            job_completion_update: None,
            sender,
            receiver,
        }
    }

    pub(crate) fn open_create(
        &mut self,
        source_paths: Vec<String>,
        owner_path: String,
        tab_id: String,
    ) {
        self.reset_for_open(owner_path, tab_id);
        self.mode = ArchiveMode::Create;
        self.format = ArchiveFormat::Zip;
        self.compression_level = 5;
        self.method = "Deflate".into();
        self.dictionary_size.clear();
        self.encrypt_file_names = false;
        self.encryption_method = "AES256".into();
        let default_name = default_archive_name(&source_paths, &self.owner_path);
        self.name_input = TextEdit::new(default_name);
        self.source_paths = source_paths;
        self.status = "Choose a name and format for the new ZIP archive.".into();
    }

    pub(crate) fn select_format(&mut self, format: ArchiveFormat) {
        if self.busy || self.mode != ArchiveMode::Create || self.format == format {
            return;
        }
        let name = format_archive_name_suffix(self.name_input.text.trim(), format);
        self.name_input = TextEdit::new(name);
        self.format = format;
        if !format.supports_dictionary_size() {
            self.dictionary_size.clear();
        }
        if !format.supports_encrypt_file_names() {
            self.encrypt_file_names = false;
        }
        if !format.supports_encryption() {
            clear_text_edit(&mut self.password);
            clear_text_edit(&mut self.password_confirm);
        }
        if !format.supports_compression_method() {
            self.method = "LZMA2".into();
            if format == ArchiveFormat::TarGz && self.compression_level == 0 {
                self.compression_level = 5;
            }
        } else {
            if !matches!(self.method.as_str(), "Deflate" | "BZip2") {
                self.method = "Deflate".into();
            }
            if self.method != "Deflate" && self.compression_level == 0 {
                self.compression_level = 5;
            }
        }
        if !format.supports_encryption() {
            self.encryption_method = "AES256".into();
        }
        self.status = format!(
            "Choose a name and options for the new {} archive.",
            format.label()
        );
        self.status_is_error = false;
    }

    pub(crate) fn set_compression_level(&mut self, level: u32) {
        if self.busy || self.mode != ArchiveMode::Create {
            return;
        }
        let (minimum, maximum) = match self.format {
            ArchiveFormat::Zip if self.method == "Deflate" => (0, 9),
            ArchiveFormat::SevenZip => (0, 9),
            ArchiveFormat::Zip | ArchiveFormat::TarGz => (1, 9),
        };
        self.compression_level = level.clamp(minimum, maximum);
    }

    pub(crate) fn set_method(&mut self, method: &str) {
        if self.busy || self.mode != ArchiveMode::Create || self.format != ArchiveFormat::Zip {
            return;
        }
        if method == "LZMA" {
            self.fail("ZIP LZMA compression is unavailable in this backend.".into());
        } else if matches!(method, "Deflate" | "BZip2") {
            self.method = method.to_owned();
            if method != "Deflate" && self.compression_level == 0 {
                self.compression_level = 5;
            }
        }
    }

    pub(crate) fn set_dictionary_size(&mut self, dictionary_size: &str) {
        if self.busy || self.mode != ArchiveMode::Create || !self.format.supports_dictionary_size()
        {
            return;
        }
        self.dictionary_size = if SEVEN_Z_DICTIONARY_SIZES.contains(&dictionary_size) {
            dictionary_size.to_owned()
        } else {
            String::new()
        };
    }

    pub(crate) fn toggle_encrypt_file_names(&mut self) {
        if self.busy
            || self.mode != ArchiveMode::Create
            || !self.format.supports_encrypt_file_names()
            || self.password.text.is_empty()
        {
            return;
        }
        self.encrypt_file_names = !self.encrypt_file_names;
    }

    pub(crate) fn set_encryption_method(&mut self, method: &str) {
        if self.busy || self.mode != ArchiveMode::Create || self.format != ArchiveFormat::Zip {
            return;
        }
        self.encryption_method = match method {
            "ZipCrypto" => "ZipCrypto".into(),
            _ => "AES256".into(),
        };
    }

    pub(crate) fn open_existing(
        &mut self,
        archive_path: String,
        owner_path: String,
        tab_id: String,
        waker: Option<Waker>,
    ) {
        self.reset_for_open(owner_path, tab_id);
        self.mode = ArchiveMode::Browse;
        self.archive_path = Some(archive_path.clone());
        self.destination_input = TextEdit::new(suggested_destination(&archive_path));
        self.destination_parent = TextEdit::new(archive_parent(&archive_path, &self.owner_path));
        self.reuse_existing_destination = false;
        self.status = "Reading archive contents…".into();
        self.start_listing(archive_path, None, waker);
    }

    pub(crate) fn submit_create(&mut self, waker: Option<Waker>) {
        if !self.open || self.busy || self.mode != ArchiveMode::Create {
            return;
        }
        if self.source_paths.is_empty() {
            self.fail("Choose one or more files or folders before creating an archive.".into());
            return;
        }
        if self.name_input.text.trim().is_empty() {
            self.fail("Enter an archive name.".into());
            return;
        }
        let archive_name = format_archive_name_suffix(self.name_input.text.trim(), self.format);
        let archive_name = match safe_child_name(&archive_name) {
            Ok(name) => name,
            Err(message) => {
                self.fail(message);
                return;
            }
        };
        let password = self.password.text.clone();
        let password_confirm = self.password_confirm.text.clone();
        if (!password.is_empty() || !password_confirm.is_empty()) && password != password_confirm {
            self.fail("Passwords do not match.".into());
            return;
        }
        if !self.format.supports_encryption() && !password.is_empty() {
            self.fail("This archive format does not support password protection.".into());
            return;
        }
        let archive_path = Path::new(&self.owner_path).join(archive_name);
        let archive_path = archive_path.to_string_lossy().into_owned();
        let options = self.compression_options();
        self.status = format!("Creating {} archive…", self.format.label());
        self.status_is_error = false;
        self.start_create(
            self.source_paths.clone(),
            archive_path,
            self.format,
            options,
            nonempty_password(password),
            waker,
        );
    }

    pub(crate) fn submit_list(&mut self, waker: Option<Waker>) {
        if !self.open || self.busy || self.mode != ArchiveMode::Browse {
            return;
        }
        let Some(archive_path) = self.archive_path.clone() else {
            self.fail("Choose an archive before reading its contents.".into());
            return;
        };
        self.status = "Reading archive contents…".into();
        self.status_is_error = false;
        self.start_listing(
            archive_path,
            nonempty_password(self.extract_password.text.clone()),
            waker,
        );
    }

    pub(crate) fn submit_extract(
        &mut self,
        waker: Option<Waker>,
        fixture_timing: ArchiveFixtureTiming,
    ) {
        if !self.open || self.busy || self.mode != ArchiveMode::Browse {
            return;
        }
        let Some(archive_path) = self.archive_path.clone() else {
            self.fail("Choose an archive before extracting.".into());
            return;
        };
        let password = nonempty_password(self.extract_password.text.clone());
        if password.is_some() && !ArchiveFormat::supports_extract_password(&archive_path) {
            self.fail(
                "Password-protected extraction is supported for ZIP and 7z archives only.".into(),
            );
            return;
        }
        let name = match safe_child_name(self.destination_input.text.trim()) {
            Ok(name) => name,
            Err(message) => {
                self.fail(message);
                return;
            }
        };
        let parent = Path::new(self.destination_parent.text.trim());
        if !parent.is_absolute() {
            self.fail("Choose an absolute parent folder.".into());
            return;
        }
        let destination = parent.join(name);
        let destination_path = destination.to_string_lossy().into_owned();
        self.status = format!("Preparing extraction to {destination_path}…");
        self.status_is_error = false;
        self.start_extract(
            archive_path,
            destination_path,
            password,
            self.reuse_existing_destination,
            fixture_timing,
            waker,
        );
    }

    pub(crate) fn toggle_reuse_existing_destination(&mut self) {
        if self.busy || self.mode != ArchiveMode::Browse {
            return;
        }
        if !self.reuse_existing_destination && !self.reuse_destination_is_available() {
            return;
        }
        self.reuse_existing_destination = !self.reuse_existing_destination;
    }

    pub(crate) fn toggle_extract_password_visibility(&mut self) {
        if self.busy || self.mode != ArchiveMode::Browse {
            return;
        }
        self.extract_password
            .set_revealed(!self.extract_password.is_revealed());
    }

    pub(crate) fn set_destination_parent(&mut self, path: String) {
        if self.busy || self.mode != ArchiveMode::Browse {
            return;
        }
        self.destination_parent = TextEdit::new(path);
        self.reuse_existing_destination = false;
    }

    pub(crate) fn destination_path(&self) -> Option<std::path::PathBuf> {
        let parent = Path::new(self.destination_parent.text.trim());
        let name = safe_child_name(self.destination_input.text.trim()).ok()?;
        parent.is_absolute().then(|| parent.join(name))
    }

    pub(crate) fn reuse_destination_is_available(&self) -> bool {
        self.destination_path().is_some()
    }

    pub(crate) fn cancel(&mut self) {
        if !self.busy || self.cancel_requested {
            return;
        }
        let Some(operation_id) = self.operation_id.clone() else {
            return;
        };
        self.cancel_requested = true;
        self.status = "Cancellation requested…".into();
        self.status_is_error = false;
        tokio::spawn(async move {
            let _ = archive::cancel_archive_operation(operation_id).await;
        });
    }

    pub(crate) fn close(&mut self) {
        if self.busy && self.operation_id.is_some() {
            self.open = false;
            self.entries.clear();
            self.clear_secrets();
            return;
        }
        self.invalidate();
        self.open = false;
        self.clear_secrets();
    }

    pub(crate) fn poll(
        &mut self,
        current_path: &str,
        current_tab_id: &str,
        waker: Option<Waker>,
    ) -> bool {
        if self.open && (self.owner_path != current_path || self.owner_tab_id != current_tab_id) {
            self.close();
            return true;
        }

        let mut changed = false;
        let progress = {
            let mut slot = self
                .progress_slot
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if slot.generation == self.generation
                && slot.operation_id.as_deref() == self.operation_id.as_deref()
            {
                slot.latest.take()
            } else {
                None
            }
        };
        if let Some(progress) = progress {
            self.progress_update = Some(progress);
            changed = true;
        }
        while let Ok(completion) = self.receiver.try_recv() {
            let current_job = completion.job.as_ref().is_some_and(|job| {
                completion.generation == self.generation
                    && self.operation_id.as_deref() == Some(job.operation_id.as_str())
            });
            let terminal_notice = if current_job {
                completion.job.as_ref().map(|job| {
                    archive_job_completion(job, &completion.result, &completion.redaction_secrets)
                })
            } else {
                None
            };
            if let Some(notice) = terminal_notice {
                self.job_completion_update = Some(notice);
            }
            let owner_matches = completion.owner_path == self.owner_path
                && completion.tab_id == self.owner_tab_id
                && completion.owner_path == current_path
                && completion.tab_id == current_tab_id;
            let apply_to_panel = self.open
                && completion.generation == self.generation
                && owner_matches
                && (completion.job.is_none() || current_job);

            if current_job {
                self.busy = false;
                self.operation_id = None;
                self.cancel_requested = false;
                self.deactivate_progress(completion.generation);
            }

            if !apply_to_panel {
                changed |= current_job;
                continue;
            }
            self.busy = false;
            self.operation_id = None;
            self.cancel_requested = false;
            self.deactivate_progress(completion.generation);
            match completion.result {
                Ok(ArchiveResult::Created {
                    archive_path,
                    password,
                }) => {
                    self.mode = ArchiveMode::Browse;
                    self.archive_path = Some(archive_path.clone());
                    self.destination_input = TextEdit::new(suggested_destination(&archive_path));
                    self.destination_parent =
                        TextEdit::new(archive_parent(&archive_path, &self.owner_path));
                    self.reuse_existing_destination = false;
                    self.extract_password = secure_text_edit(password.clone().unwrap_or_default());
                    clear_text_edit(&mut self.password);
                    clear_text_edit(&mut self.password_confirm);
                    self.status = "Archive created. Reading its contents…".into();
                    self.status_is_error = false;
                    self.start_listing(archive_path, password, waker.clone());
                }
                Ok(ArchiveResult::Listed(entries)) => {
                    let total = entries.len();
                    self.entries = entries;
                    self.status = format!(
                        "Listed {total} archive item(s). Choose a fresh destination to extract."
                    );
                    self.status_is_error = false;
                }
                Ok(ArchiveResult::Extracted { destination_path }) => {
                    self.status = format!("Extraction completed to {destination_path}");
                    self.status_is_error = false;
                }
                Err(error) => {
                    let error = redact_core_error(error, &completion.redaction_secrets);
                    if matches!(error, CoreError::Cancelled) {
                        self.status = "Archive operation cancelled.".into();
                        self.status_is_error = false;
                    } else if destination_exists(&error) {
                        self.fail(
                            "The destination already exists; existing bytes were left unchanged."
                                .into(),
                        );
                    } else {
                        self.fail(format!("Archive operation failed: {error}"));
                    }
                }
            }
            changed = true;
        }
        changed
    }

    pub(crate) fn take_progress_update(&mut self) -> Option<ArchiveProgress> {
        self.progress_update.take()
    }

    pub(crate) fn is_current_progress(&self, progress: &ArchiveProgress) -> bool {
        self.generation == progress.generation
            && self.operation_id.as_deref() == Some(progress.operation_id.as_str())
    }

    pub(crate) fn take_job_completion(&mut self) -> Option<ArchiveJobCompletion> {
        self.job_completion_update.take()
    }

    pub(crate) fn operation_id(&self) -> Option<&str> {
        self.operation_id.as_deref()
    }

    pub(crate) fn can_cancel(&self) -> bool {
        self.busy && self.operation_id.is_some() && !self.cancel_requested
    }

    pub(crate) fn visible_entries(&self) -> impl Iterator<Item = (usize, &ArchiveEntry)> {
        self.entries.iter().take(MAX_VISIBLE_ENTRIES).enumerate()
    }

    fn compression_options(&self) -> Option<serde_json::Value> {
        let mut options = serde_json::Map::new();
        if self.compression_level != 5 {
            options.insert(
                "compressionLevel".into(),
                serde_json::Value::from(self.compression_level),
            );
        }
        match self.format {
            ArchiveFormat::Zip => {
                if self.method != "Deflate" {
                    options.insert(
                        "method".into(),
                        serde_json::Value::from(self.method.clone()),
                    );
                }
                if !self.password.text.is_empty() {
                    options.insert(
                        "password".into(),
                        serde_json::Value::from(self.password.text.clone()),
                    );
                    options.insert(
                        "encryptionMethod".into(),
                        serde_json::Value::from(self.encryption_method.clone()),
                    );
                }
            }
            ArchiveFormat::SevenZip => {
                if self.compression_level != 0 && !self.dictionary_size.is_empty() {
                    options.insert(
                        "dictionarySize".into(),
                        serde_json::Value::from(self.dictionary_size.clone()),
                    );
                }
                if !self.password.text.is_empty() {
                    options.insert(
                        "password".into(),
                        serde_json::Value::from(self.password.text.clone()),
                    );
                    if self.encrypt_file_names {
                        options.insert("encryptFileNames".into(), serde_json::Value::from(true));
                    }
                }
            }
            ArchiveFormat::TarGz => {}
        }
        (!options.is_empty()).then_some(serde_json::Value::Object(options))
    }

    fn reset_for_open(&mut self, owner_path: String, tab_id: String) {
        self.invalidate();
        self.open = true;
        self.owner_path = owner_path;
        self.owner_tab_id = tab_id;
        self.source_paths.clear();
        self.archive_path = None;
        self.destination_parent = TextEdit::new("");
        self.reuse_existing_destination = false;
        self.entries.clear();
        self.status.clear();
        self.status_is_error = false;
        self.name_input = TextEdit::new("");
        self.destination_input = TextEdit::new("");
        self.clear_secrets();
    }

    fn clear_secrets(&mut self) {
        clear_text_edit(&mut self.password);
        clear_text_edit(&mut self.password_confirm);
        clear_text_edit(&mut self.extract_password);
    }

    fn invalidate(&mut self) {
        self.next_generation();
        if let Some(operation_id) = self.operation_id.take() {
            tokio::spawn(async move {
                let _ = archive::cancel_archive_operation(operation_id).await;
            });
        }
        self.busy = false;
        self.cancel_requested = false;
    }

    fn start_listing(
        &mut self,
        archive_path: String,
        password: Option<String>,
        waker: Option<Waker>,
    ) {
        let generation = self.next_generation();
        self.busy = true;
        self.operation_id = None;
        let owner_path = self.owner_path.clone();
        let tab_id = self.owner_tab_id.clone();
        let sender = self.sender.clone();
        let redaction_secrets = password.iter().cloned().collect::<Vec<_>>();
        tokio::spawn(async move {
            let result = archive::list_archive_contents_with_password(archive_path, password)
                .await
                .map(ArchiveResult::Listed);
            if let (Ok(()), Some(waker)) = (
                sender.send(ArchiveCompletion {
                    generation,
                    owner_path,
                    tab_id,
                    redaction_secrets,
                    job: None,
                    result,
                }),
                waker,
            ) {
                waker();
            }
        });
    }

    fn start_create(
        &mut self,
        source_paths: Vec<String>,
        archive_path: String,
        format: ArchiveFormat,
        advanced_options: Option<serde_json::Value>,
        password: Option<String>,
        waker: Option<Waker>,
    ) {
        let generation = self.next_generation();
        let operation_id = crate::shell_windows::next_operation_id("iyeris-shell-archive");
        self.activate_progress(generation, operation_id.clone());
        self.operation_id = Some(operation_id.clone());
        self.busy = true;
        self.cancel_requested = false;
        let owner_path = self.owner_path.clone();
        let tab_id = self.owner_tab_id.clone();
        let sender = self.sender.clone();
        let progress_sink = Arc::new(ArchiveProgressSink {
            slot: self.progress_slot.clone(),
            generation,
            operation_id: operation_id.clone(),
            progress_barrier: None,
            progress_barrier_triggered: AtomicBool::new(false),
        });
        let job = ArchiveJob {
            operation_id: operation_id.clone(),
            kind: ArchiveJobKind::Create,
            name: Path::new(&archive_path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "archive".into()),
            refresh_paths: Path::new(&archive_path)
                .parent()
                .map(|parent| parent.to_string_lossy().into_owned())
                .into_iter()
                .collect(),
        };
        let redaction_secrets = password.iter().cloned().collect::<Vec<_>>();
        tokio::spawn(async move {
            let result = archive::compress_files_new(
                source_paths,
                archive_path.clone(),
                Some(format.core_name().into()),
                Some(operation_id),
                advanced_options,
                progress_sink,
            )
            .await
            .map(|()| ArchiveResult::Created {
                archive_path,
                password,
            });
            if let (Ok(()), Some(waker)) = (
                sender.send(ArchiveCompletion {
                    generation,
                    owner_path,
                    tab_id,
                    redaction_secrets,
                    job: Some(job),
                    result,
                }),
                waker,
            ) {
                waker();
            }
        });
    }

    fn start_extract(
        &mut self,
        archive_path: String,
        destination_path: String,
        password: Option<String>,
        reuse_existing_destination: bool,
        fixture_timing: ArchiveFixtureTiming,
        waker: Option<Waker>,
    ) {
        let generation = self.next_generation();
        let operation_id = crate::shell_windows::next_operation_id("iyeris-shell-archive");
        self.activate_progress(generation, operation_id.clone());
        self.operation_id = Some(operation_id.clone());
        self.busy = true;
        self.cancel_requested = false;
        let owner_path = self.owner_path.clone();
        let tab_id = self.owner_tab_id.clone();
        let sender = self.sender.clone();
        let completion_delay_ms = fixture_timing.completion_delay_ms;
        let progress_sink = Arc::new(ArchiveProgressSink {
            slot: self.progress_slot.clone(),
            generation,
            operation_id: operation_id.clone(),
            progress_barrier: fixture_timing.progress_barrier,
            progress_barrier_triggered: AtomicBool::new(false),
        });
        let job = ArchiveJob {
            operation_id: operation_id.clone(),
            kind: ArchiveJobKind::Extract,
            name: Path::new(&destination_path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "archive contents".into()),
            refresh_paths: if reuse_existing_destination {
                vec![destination_path.clone()]
            } else {
                Path::new(&destination_path)
                    .parent()
                    .map(|parent| parent.to_string_lossy().into_owned())
                    .into_iter()
                    .collect()
            },
        };
        let redaction_secrets = password.iter().cloned().collect::<Vec<_>>();
        tokio::spawn(async move {
            let result = if reuse_existing_destination {
                archive::extract_archive_into_existing(
                    archive_path,
                    destination_path.clone(),
                    Some(operation_id),
                    password,
                    progress_sink,
                )
                .await
            } else {
                archive::extract_archive_new(
                    archive_path,
                    destination_path.clone(),
                    Some(operation_id),
                    password,
                    progress_sink,
                )
                .await
            }
            .map(|()| ArchiveResult::Extracted { destination_path });
            if completion_delay_ms > 0 {
                tokio::time::sleep(Duration::from_millis(completion_delay_ms)).await;
            }
            if let (Ok(()), Some(waker)) = (
                sender.send(ArchiveCompletion {
                    generation,
                    owner_path,
                    tab_id,
                    redaction_secrets,
                    job: Some(job),
                    result,
                }),
                waker,
            ) {
                waker();
            }
        });
    }

    fn next_generation(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.progress_update = None;
        let mut slot = self
            .progress_slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        slot.generation = self.generation;
        slot.operation_id = None;
        slot.latest = None;
        self.generation
    }

    fn activate_progress(&mut self, generation: u64, operation_id: String) {
        let mut slot = self
            .progress_slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if slot.generation == generation {
            slot.operation_id = Some(operation_id);
            slot.latest = None;
        }
    }

    fn deactivate_progress(&mut self, generation: u64) {
        let mut slot = self
            .progress_slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if slot.generation == generation {
            slot.operation_id = None;
            slot.latest = None;
        }
    }

    fn fail(&mut self, message: String) {
        self.status = redact_secrets(
            &message,
            &[
                self.password.text.as_str(),
                self.password_confirm.text.as_str(),
                self.extract_password.text.as_str(),
            ],
        );
        self.status_is_error = true;
    }
}

impl ArchiveFormat {
    fn label(self) -> &'static str {
        match self {
            Self::Zip => "ZIP",
            Self::SevenZip => "7z",
            Self::TarGz => "tar.gz",
        }
    }
}

fn default_archive_name(source_paths: &[String], owner_path: &str) -> String {
    let base = if source_paths.len() == 1 {
        let source = Path::new(&source_paths[0]);
        source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .map(|name| nonempty_base(&name))
            .unwrap_or_else(|| "Archive".into())
    } else if source_paths.len() > 1 {
        let parent_name = Path::new(owner_path)
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "Archive".into());
        format!("{parent_name}_{}_items", source_paths.len())
    } else {
        "Archive".into()
    };
    format!("{base}.zip")
}

fn archive_base_name(path: &str) -> String {
    let file_name = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Archive".into());
    for suffix in [
        ".tar.gz", ".tar.bz2", ".tar.xz", ".tgz", ".tbz2", ".tbz", ".txz",
    ] {
        if file_name.to_ascii_lowercase().ends_with(suffix) {
            let base = &file_name[..file_name.len() - suffix.len()];
            return nonempty_base(base);
        }
    }
    let path = Path::new(&file_name);
    path.file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .map(|base| nonempty_base(&base))
        .unwrap_or_else(|| "Archive".into())
}

fn nonempty_base(base: &str) -> String {
    if base.is_empty() || base == "." || base == ".." {
        "Archive".into()
    } else {
        base.to_owned()
    }
}

fn format_archive_name_suffix(input: &str, format: ArchiveFormat) -> String {
    let trimmed = input.trim();
    let mut base = trimmed.to_owned();
    let lower = base.to_ascii_lowercase();
    for suffix in [
        ".tar.gz", ".tar.bz2", ".tar.xz", ".tgz", ".tbz2", ".tbz", ".txz", ".zip", ".7z", ".tar",
    ] {
        if lower.ends_with(suffix) {
            base.truncate(base.len() - suffix.len());
            break;
        }
    }
    if base.is_empty() {
        base = "Archive".into();
    }
    format!("{base}{}", format.suffix())
}

fn safe_child_name(input: &str) -> Result<String, String> {
    let name = input.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || Path::new(name).is_absolute()
        || Path::new(name).components().count() != 1
    {
        return Err("Enter a single file or folder name in the current folder.".into());
    }
    Ok(name.to_owned())
}

fn suggested_destination(archive_path: &str) -> String {
    let normalized = archive_base_name(archive_path)
        .replace(['/', '\\'], "_")
        .trim()
        .to_owned();
    let cleaned = normalized
        .chars()
        .map(|character| {
            if (character as u32) < 0x20 || "<>:\"|?*".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect::<String>()
        .trim_end_matches('.')
        .trim()
        .to_owned();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "extracted".into()
    } else {
        cleaned
    }
}

fn archive_parent(archive_path: &str, fallback: &str) -> String {
    Path::new(archive_path)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new(fallback))
        .to_string_lossy()
        .into_owned()
}

fn nonempty_password(password: String) -> Option<String> {
    (!password.is_empty()).then_some(password)
}

fn clear_text_edit(edit: &mut TextEdit) {
    *edit = secure_text_edit("");
}

fn secure_text_edit(value: impl Into<String>) -> TextEdit {
    TextEdit::new(value).secure()
}

fn redact_core_error(error: CoreError, secrets: &[String]) -> CoreError {
    if matches!(
        &error,
        CoreError::Cancelled | CoreError::DestinationConflict(_)
    ) {
        return error;
    }
    let message = error.to_string();
    let redacted = redact_secrets(
        &message,
        &secrets.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    if redacted == message {
        error
    } else {
        CoreError::Message(redacted)
    }
}

fn redact_secrets(message: &str, secrets: &[&str]) -> String {
    secrets
        .iter()
        .filter(|secret| !secret.is_empty())
        .fold(message.to_owned(), |text, secret| {
            text.replace(secret, "[redacted]")
        })
}

fn destination_exists(error: &CoreError) -> bool {
    match error {
        CoreError::DestinationConflict(_) => true,
        CoreError::Io { source, .. } => source.kind() == std::io::ErrorKind::AlreadyExists,
        _ => false,
    }
}

fn archive_job_completion(
    job: &ArchiveJob,
    result: &Result<ArchiveResult, CoreError>,
    secrets: &[String],
) -> ArchiveJobCompletion {
    let (succeeded, cancelled, status) = match result {
        Ok(ArchiveResult::Created { .. }) if job.kind == ArchiveJobKind::Create => (
            true,
            false,
            format!("Archive {} created successfully", job.name),
        ),
        Ok(ArchiveResult::Extracted { destination_path })
            if job.kind == ArchiveJobKind::Extract =>
        {
            (
                true,
                false,
                format!("Extraction completed to {destination_path}"),
            )
        }
        Err(error) if matches!(error, &CoreError::Cancelled) => {
            (false, true, "Archive operation cancelled.".into())
        }
        Err(error) if destination_exists(error) => (
            false,
            false,
            "The destination already exists; existing bytes were left unchanged.".into(),
        ),
        Err(error) => {
            let secret_refs = secrets.iter().map(String::as_str).collect::<Vec<_>>();
            let message = redact_secrets(&error.to_string(), &secret_refs);
            (false, false, format!("Archive operation failed: {message}"))
        }
        _ => (
            false,
            false,
            "Archive operation returned an unexpected result.".into(),
        ),
    };
    ArchiveJobCompletion {
        operation_id: job.operation_id.clone(),
        kind: job.kind,
        name: job.name.clone(),
        succeeded,
        cancelled,
        status,
        refresh_paths: job.refresh_paths.clone(),
    }
}
