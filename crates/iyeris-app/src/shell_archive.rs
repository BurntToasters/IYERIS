//! Archive panel state and cancellable archive jobs for the browser shell.
//!
//! Creation and extraction use core create-only APIs so a raced destination is never replaced.
//! Every completion carries a generation and captured folder/tab; stale work cannot change the
//! current panel. Listing is bounded in the core and uses the same generation guard.

use std::path::Path;
use std::sync::{Arc, mpsc};

use iyeris_core::CoreError;
use iyeris_core::archive::{self, ArchiveEntry};
use iyeris_core::seams::NullSink;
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

struct ArchiveCompletion {
    generation: u64,
    owner_path: String,
    tab_id: String,
    redaction_secrets: Vec<String>,
    result: Result<ArchiveResult, CoreError>,
}

pub(crate) struct ArchiveUiState {
    pub(crate) open: bool,
    pub(crate) mode: ArchiveMode,
    pub(crate) name_input: TextEdit,
    pub(crate) destination_input: TextEdit,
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
    refresh_listing: bool,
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
            refresh_listing: false,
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

    pub(crate) fn submit_extract(&mut self, waker: Option<Waker>) {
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
        let parent = Path::new(&archive_path)
            .parent()
            .unwrap_or_else(|| Path::new(&self.owner_path));
        let destination_path = parent.join(name).to_string_lossy().into_owned();
        self.status = "Extracting archive to a new folder…".into();
        self.status_is_error = false;
        self.start_extract(archive_path, destination_path, password, waker);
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
        while let Ok(completion) = self.receiver.try_recv() {
            if !self.open
                || completion.generation != self.generation
                || completion.owner_path != self.owner_path
                || completion.tab_id != self.owner_tab_id
                || completion.owner_path != current_path
                || completion.tab_id != current_tab_id
            {
                continue;
            }
            self.busy = false;
            self.operation_id = None;
            self.cancel_requested = false;
            match completion.result {
                Ok(ArchiveResult::Created {
                    archive_path,
                    password,
                }) => {
                    self.refresh_listing = true;
                    self.mode = ArchiveMode::Browse;
                    self.archive_path = Some(archive_path.clone());
                    self.destination_input = TextEdit::new(suggested_destination(&archive_path));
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
                    self.refresh_listing = true;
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

    pub(crate) fn take_refresh_listing(&mut self) -> bool {
        std::mem::take(&mut self.refresh_listing)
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
        self.generation = self.generation.wrapping_add(1);
        if let Some(operation_id) = self.operation_id.take() {
            tokio::spawn(async move {
                let _ = archive::cancel_archive_operation(operation_id).await;
            });
        }
        self.busy = false;
        self.cancel_requested = false;
        self.refresh_listing = false;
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
        self.operation_id = Some(operation_id.clone());
        self.busy = true;
        self.cancel_requested = false;
        let owner_path = self.owner_path.clone();
        let tab_id = self.owner_tab_id.clone();
        let sender = self.sender.clone();
        let redaction_secrets = password.iter().cloned().collect::<Vec<_>>();
        tokio::spawn(async move {
            let sink = Arc::new(NullSink);
            let result = archive::compress_files_new(
                source_paths,
                archive_path.clone(),
                Some(format.core_name().into()),
                Some(operation_id),
                advanced_options,
                sink,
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
        waker: Option<Waker>,
    ) {
        let generation = self.next_generation();
        let operation_id = crate::shell_windows::next_operation_id("iyeris-shell-archive");
        self.operation_id = Some(operation_id.clone());
        self.busy = true;
        self.cancel_requested = false;
        let owner_path = self.owner_path.clone();
        let tab_id = self.owner_tab_id.clone();
        let sender = self.sender.clone();
        let redaction_secrets = password.iter().cloned().collect::<Vec<_>>();
        tokio::spawn(async move {
            let sink = Arc::new(NullSink);
            let result = archive::extract_archive_new(
                archive_path,
                destination_path.clone(),
                Some(operation_id),
                password,
                sink,
            )
            .await
            .map(|()| ArchiveResult::Extracted { destination_path });
            if let (Ok(()), Some(waker)) = (
                sender.send(ArchiveCompletion {
                    generation,
                    owner_path,
                    tab_id,
                    redaction_secrets,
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
        self.generation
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
    format!("{} Extracted", archive_base_name(archive_path))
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
