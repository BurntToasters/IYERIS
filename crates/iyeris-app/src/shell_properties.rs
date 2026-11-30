//! Read-only item properties, code-signature status, and cancellable checksum requests.
//!
//! # Failure modes
//!
//! - A stale properties, checksum, or clipboard completion is shown for another path or tab.
//! - Closing the panel or navigating away leaves a checksum request active or visible.
//! - A directory or symlink is offered as a regular-file checksum target.
//! - Changing algorithms leaves an old digest visible or labels it with the new algorithm.
//! - Cancelling or superseding a checksum lets a late completion replace the current result.
//! - Opening properties ignores the imported checksum default or mutates unrelated settings.
//! - A failed or stale clipboard operation reports success for the wrong digest.
//! - A headless fixture copy writes into the host system clipboard.
//! - Code-signature inspection failure replaces otherwise valid item metadata.

use std::sync::{Arc, mpsc};

use iyeris_core::CoreError;
use iyeris_core::code_signature::{self, CodeSignatureInfo, SignatureStatus};
use iyeris_core::file_operations::{self, ItemProperties};
use iyeris_core::seams::NullSink;
use iyeris_core::settings_v4::{ActivePane, ChecksumAlgorithm};
use rune::Waker;

#[path = "shell_properties_controls.rs"]
pub(crate) mod controls;

pub(crate) struct ChecksumOutcome {
    pub(crate) operation_id: String,
    pub(crate) result: Result<(), CoreError>,
}

struct PropertiesCompletion {
    generation: u64,
    owner_path: String,
    tab_id: String,
    item_path: String,
    properties: Result<ItemProperties, CoreError>,
    signature: Result<CodeSignatureInfo, CoreError>,
}

#[derive(Clone, Copy)]
pub(crate) struct PropertiesOwner {
    pub(crate) pane: ActivePane,
    pub(crate) listing_revision: u64,
}

struct ChecksumCompletion {
    generation: u64,
    owner_path: String,
    tab_id: String,
    item_path: String,
    operation_id: String,
    algorithm: String,
    result: Result<String, CoreError>,
}

struct ChecksumCopyCompletion {
    generation: u64,
    owner_path: String,
    tab_id: String,
    item_path: String,
    operation_id: String,
    algorithm: String,
    checksum: String,
    result: Result<(), CoreError>,
}

enum Completion {
    Properties(Box<PropertiesCompletion>),
    Checksum(ChecksumCompletion),
    ChecksumCopy(ChecksumCopyCompletion),
}

pub(crate) struct PropertiesState {
    pub(crate) open: bool,
    pub(crate) item: Option<ItemProperties>,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
    pub(crate) signature_status: String,
    pub(crate) checksum_algorithm: String,
    pub(crate) checksum: Option<String>,
    pub(crate) checksum_message: String,
    pub(crate) checksum_loading: bool,
    pub(crate) checksum_cancel_requested: bool,
    pub(crate) checksum_copy_loading: bool,
    pub(crate) checksum_copy_message: String,
    generation: u64,
    checksum_sequence: u64,
    checksum_copy_sequence: u64,
    owner_path: String,
    tab_id: String,
    pane: ActivePane,
    listing_revision: u64,
    pub(crate) item_path: String,
    pub(crate) checksum_outcome: Option<ChecksumOutcome>,
    checksum_operation_id: Option<String>,
    checksum_copy_operation_id: Option<String>,
    fixture_clipboard: Option<String>,
    fixture_clipboard_only: bool,
    waker: Option<Waker>,
    sender: mpsc::Sender<Completion>,
    receiver: mpsc::Receiver<Completion>,
}

impl PropertiesState {
    pub(crate) fn new(fixture_clipboard_only: bool) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            open: false,
            item: None,
            loading: false,
            error: None,
            signature_status: String::new(),
            checksum_algorithm: "sha256".into(),
            checksum: None,
            checksum_message: String::new(),
            checksum_loading: false,
            checksum_cancel_requested: false,
            checksum_copy_loading: false,
            checksum_copy_message: String::new(),
            generation: 0,
            checksum_sequence: 0,
            checksum_copy_sequence: 0,
            owner_path: String::new(),
            tab_id: String::new(),
            pane: ActivePane::Left,
            listing_revision: 0,
            item_path: String::new(),
            checksum_operation_id: None,
            checksum_outcome: None,
            checksum_copy_operation_id: None,
            fixture_clipboard: None,
            fixture_clipboard_only,
            waker: None,
            sender,
            receiver,
        }
    }

    pub(crate) fn open(
        &mut self,
        item_path: String,
        owner_path: String,
        tab_id: String,
        owner: PropertiesOwner,
        default_checksum_algorithm: ChecksumAlgorithm,
        waker: Option<Waker>,
    ) {
        self.invalidate();
        self.open = true;
        self.item = None;
        self.loading = true;
        self.error = None;
        self.signature_status = "Checking code signature…".into();
        self.checksum_algorithm = controls::algorithm_id(default_checksum_algorithm).into();
        self.checksum = None;
        self.checksum_message = format!(
            "{} has not been calculated.",
            controls::algorithm_label(&self.checksum_algorithm)
        );
        self.checksum_loading = false;
        self.checksum_cancel_requested = false;
        self.checksum_copy_loading = false;
        self.checksum_copy_message.clear();
        self.fixture_clipboard = None;
        self.owner_path = owner_path;
        self.tab_id = tab_id;
        self.pane = owner.pane;
        self.listing_revision = owner.listing_revision;
        self.item_path = item_path;
        self.waker = waker.clone();

        let generation = self.generation;
        let owner_path = self.owner_path.clone();
        let tab_id = self.tab_id.clone();
        let item_path = self.item_path.clone();
        let sender = self.sender.clone();
        tokio::spawn(async move {
            let (properties, signature) = tokio::join!(
                file_operations::get_item_properties(item_path.clone()),
                code_signature::get_code_signature(item_path.clone()),
            );
            if let (Ok(()), Some(waker)) = (
                sender.send(Completion::Properties(Box::new(PropertiesCompletion {
                    generation,
                    owner_path,
                    tab_id,
                    item_path,
                    properties,
                    signature,
                }))),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn close(&mut self) {
        self.invalidate();
        self.open = false;
        self.item = None;
        self.error = None;
        self.signature_status.clear();
        self.checksum = None;
        self.checksum_message.clear();
        self.checksum_copy_loading = false;
        self.checksum_copy_message.clear();
        self.fixture_clipboard = None;
        self.owner_path.clear();
        self.tab_id.clear();
        self.pane = ActivePane::Left;
        self.listing_revision = 0;
        self.item_path.clear();
        self.waker = None;
    }

    pub(crate) fn displayed_item_path(&self) -> Result<&str, String> {
        if !self.open || self.loading {
            return Err("Properties are still loading or closed".into());
        }
        let Some(item) = self.item.as_ref() else {
            return Err("Properties has no displayed item to copy".into());
        };
        if item.path != self.item_path {
            return Err(
                "The displayed Properties item changed; reopen Properties before copying".into(),
            );
        }
        Ok(&item.path)
    }

    pub(crate) fn displayed_item_context(&self) -> Result<(String, String, String), String> {
        let item_path = self.displayed_item_path()?.to_owned();
        Ok((self.tab_id.clone(), self.owner_path.clone(), item_path))
    }

    pub(crate) fn permission_context(
        &self,
    ) -> Option<(String, String, ActivePane, String, u64, u64)> {
        if !self.open || self.loading {
            return None;
        }
        let item = self.item.as_ref()?;
        (item.path == self.item_path).then(|| {
            (
                self.tab_id.clone(),
                self.owner_path.clone(),
                self.pane,
                item.path.clone(),
                self.listing_revision,
                self.generation,
            )
        })
    }

    pub(crate) fn owner_pane(&self) -> ActivePane {
        self.pane
    }

    pub(crate) fn checksum_operation_id(&self) -> Option<&str> {
        self.checksum_operation_id.as_deref()
    }

    pub(crate) fn displays_item_context(
        &self,
        tab_id: &str,
        owner_path: &str,
        item_path: &str,
    ) -> bool {
        self.open
            && !self.loading
            && self.tab_id == tab_id
            && self.owner_path == owner_path
            && self.item_path == item_path
            && self
                .item
                .as_ref()
                .is_some_and(|item| item.path == item_path)
    }

    pub(crate) fn select_checksum_algorithm(&mut self, algorithm: &str) {
        if !controls::is_supported_algorithm(algorithm) || self.checksum_algorithm == algorithm {
            return;
        }
        if let Some(operation_id) = self.checksum_operation_id.take() {
            tokio::spawn(async move {
                let _ = file_operations::cancel_checksum_calculation(operation_id).await;
            });
        }
        self.checksum_sequence = self.checksum_sequence.wrapping_add(1);
        self.checksum_algorithm = algorithm.to_owned();
        self.checksum = None;
        self.checksum_loading = false;
        self.checksum_cancel_requested = false;
        self.checksum_message = format!(
            "{} has not been calculated.",
            controls::algorithm_label(algorithm)
        );
        self.checksum_copy_operation_id = None;
        self.checksum_copy_loading = false;
        self.checksum_copy_message.clear();
        self.fixture_clipboard = None;
    }

    pub(crate) fn calculate_checksum(&mut self, waker: Option<Waker>) {
        if !self.open || self.checksum_loading {
            return;
        }
        let Some(properties) = self.item.as_ref() else {
            return;
        };
        if properties.is_directory || properties.is_symlink {
            return;
        }

        let algorithm = self.checksum_algorithm.clone();
        let algorithm_label = controls::algorithm_label(&algorithm);
        self.checksum_sequence = self.checksum_sequence.wrapping_add(1);
        let operation_id =
            crate::shell_windows::next_operation_id(&format!("properties-{algorithm}"));
        let generation = self.generation;
        let owner_path = self.owner_path.clone();
        let tab_id = self.tab_id.clone();
        let item_path = self.item_path.clone();
        self.checksum_operation_id = Some(operation_id.clone());
        self.checksum_loading = true;
        self.checksum_cancel_requested = false;
        self.checksum = None;
        self.checksum_message = format!("Calculating {algorithm_label}…");
        self.checksum_copy_operation_id = None;
        self.checksum_copy_loading = false;
        self.checksum_copy_message.clear();
        self.fixture_clipboard = None;
        let sender = self.sender.clone();
        let fixture_delay =
            crate::shell_inspector_checksum::fixture_checksum_delay(self.fixture_clipboard_only);
        tokio::spawn(async move {
            let result = file_operations::calculate_checksum(
                item_path.clone(),
                operation_id.clone(),
                vec![algorithm.clone()],
                Arc::new(NullSink),
            )
            .await
            .and_then(|value| {
                value
                    .get(&algorithm)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| {
                        CoreError::Message(format!("{algorithm_label} result was missing"))
                    })
            });
            if !fixture_delay.is_zero() {
                tokio::time::sleep(fixture_delay).await;
            }
            if let (Ok(()), Some(waker)) = (
                sender.send(Completion::Checksum(ChecksumCompletion {
                    generation,
                    owner_path,
                    tab_id,
                    item_path,
                    operation_id,
                    algorithm,
                    result,
                })),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn copy_checksum(&mut self) {
        if !self.open || self.checksum_loading || self.checksum_copy_loading {
            return;
        }
        let Some(checksum) = self.checksum.clone() else {
            return;
        };
        let algorithm = self.checksum_algorithm.clone();
        let algorithm_label = controls::algorithm_label(&algorithm);

        if self.fixture_clipboard_only {
            self.fixture_clipboard = Some(checksum);
            let copied = self.fixture_clipboard.as_deref().unwrap_or_default();
            self.checksum_copy_message =
                format!("{algorithm_label} copied to fixture clipboard: {copied}");
            return;
        }

        self.checksum_copy_sequence = self.checksum_copy_sequence.wrapping_add(1);
        let operation_id = crate::shell_windows::next_operation_id("properties-copy");
        let generation = self.generation;
        let owner_path = self.owner_path.clone();
        let tab_id = self.tab_id.clone();
        let item_path = self.item_path.clone();
        self.checksum_copy_operation_id = Some(operation_id.clone());
        self.checksum_copy_loading = true;
        self.checksum_copy_message = format!("Copying {algorithm_label}…");
        let sender = self.sender.clone();
        let waker = self.waker.clone();
        tokio::spawn(async move {
            let result = file_operations::write_to_system_clipboard(checksum.clone()).await;
            if let (Ok(()), Some(waker)) = (
                sender.send(Completion::ChecksumCopy(ChecksumCopyCompletion {
                    generation,
                    owner_path,
                    tab_id,
                    item_path,
                    operation_id,
                    algorithm,
                    checksum,
                    result,
                })),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn cancel_checksum(&mut self) {
        if !self.checksum_loading || self.checksum_cancel_requested {
            return;
        }
        let Some(operation_id) = self.checksum_operation_id.clone() else {
            return;
        };
        self.checksum_cancel_requested = true;
        self.checksum_message = format!(
            "Cancellation requested for {}…",
            controls::algorithm_label(&self.checksum_algorithm)
        );
        tokio::spawn(async move {
            let _ = file_operations::cancel_checksum_calculation(operation_id).await;
        });
    }

    pub(crate) fn poll(&mut self, current_path: &str, current_tab_id: &str) -> bool {
        if self.open && (self.owner_path != current_path || self.tab_id != current_tab_id) {
            self.close();
            return true;
        }

        let mut changed = false;
        while let Ok(completion) = self.receiver.try_recv() {
            match completion {
                Completion::Properties(completion)
                    if self.matches_request(
                        completion.generation,
                        &completion.owner_path,
                        &completion.tab_id,
                        &completion.item_path,
                    ) =>
                {
                    self.loading = false;
                    match completion.properties {
                        Ok(properties) => {
                            self.item = Some(properties);
                            self.error = None;
                        }
                        Err(error) => {
                            self.item = None;
                            self.error = Some(error.to_string());
                        }
                    }
                    self.signature_status = completion
                        .signature
                        .map(|signature| signature_label(&signature))
                        .unwrap_or_else(|error| format!("Code signature unavailable: {error}"));
                    changed = true;
                }
                Completion::Checksum(completion)
                    if self.matches_request(
                        completion.generation,
                        &completion.owner_path,
                        &completion.tab_id,
                        &completion.item_path,
                    ) && self.checksum_operation_id.as_deref()
                        == Some(completion.operation_id.as_str())
                        && self.checksum_algorithm == completion.algorithm =>
                {
                    self.checksum_loading = false;
                    self.checksum_cancel_requested = false;
                    self.checksum_operation_id = None;
                    let algorithm_label = controls::algorithm_label(&completion.algorithm);
                    let result = match completion.result {
                        Ok(checksum) => {
                            self.checksum = Some(checksum);
                            self.checksum_message = format!("{algorithm_label} calculated.");
                            Ok(())
                        }
                        Err(CoreError::Cancelled) => {
                            self.checksum_message =
                                format!("{algorithm_label} calculation cancelled.");
                            Err(CoreError::Cancelled)
                        }
                        Err(error) => {
                            self.checksum_message = format!("{algorithm_label} failed: {error}");
                            Err(error)
                        }
                    };
                    self.checksum_outcome = Some(ChecksumOutcome {
                        operation_id: completion.operation_id,
                        result,
                    });
                    changed = true;
                }
                Completion::ChecksumCopy(completion)
                    if self.matches_request(
                        completion.generation,
                        &completion.owner_path,
                        &completion.tab_id,
                        &completion.item_path,
                    ) && self.checksum_copy_operation_id.as_deref()
                        == Some(completion.operation_id.as_str())
                        && self.checksum_algorithm == completion.algorithm
                        && self.checksum.as_deref() == Some(completion.checksum.as_str()) =>
                {
                    self.checksum_copy_loading = false;
                    self.checksum_copy_operation_id = None;
                    let algorithm_label = controls::algorithm_label(&completion.algorithm);
                    self.checksum_copy_message = match completion.result {
                        Ok(()) => format!("{algorithm_label} copied to system clipboard."),
                        Err(error) => format!("Copying {algorithm_label} failed: {error}"),
                    };
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }

    fn matches_request(
        &self,
        generation: u64,
        owner_path: &str,
        tab_id: &str,
        item_path: &str,
    ) -> bool {
        self.open
            && self.generation == generation
            && self.owner_path == owner_path
            && self.tab_id == tab_id
            && self.item_path == item_path
    }

    fn invalidate(&mut self) {
        if let Some(operation_id) = self.checksum_operation_id.take() {
            tokio::spawn(async move {
                let _ = file_operations::cancel_checksum_calculation(operation_id).await;
            });
        }
        self.generation = self.generation.wrapping_add(1);
        self.loading = false;
        self.checksum_loading = false;
        self.checksum_cancel_requested = false;
        self.checksum_copy_operation_id = None;
        self.checksum_copy_loading = false;
    }
}

fn signature_label(signature: &CodeSignatureInfo) -> String {
    let status = match signature.status {
        SignatureStatus::Valid => "valid",
        SignatureStatus::Invalid => "invalid",
        SignatureStatus::Untrusted => "untrusted",
        SignatureStatus::Expired => "expired",
        SignatureStatus::Revoked => "revoked",
        SignatureStatus::Unsigned => "unsigned",
        SignatureStatus::Unsupported => "unsupported",
        SignatureStatus::Error => "error",
    };
    let mut label = format!("Code signature: {status}");
    if let Some(message) = signature.status_message.as_deref() {
        label.push_str(" · ");
        label.push_str(message);
    }
    let signers = signature
        .signers
        .iter()
        .map(|signer| signer.name.as_str())
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>();
    if !signers.is_empty() {
        label.push_str(" · ");
        label.push_str(&signers.join(", "));
    }
    label
}
