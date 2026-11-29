//! Target-scoped permission editing for Inspector, Utility Quick Info, and Full Properties.
//!
//! The pre-code failure inventory is `scripts/permission-edit-failure-modes.md`.
//! The state keeps each editor bound to its displayed item and treats filesystem
//! work as asynchronous. The core verifies the captured identity again on the
//! handle it mutates.

use std::sync::mpsc;

use iyeris_core::CoreError;
use iyeris_core::file_operations::{self, ItemProperties};
use iyeris_core::settings_v4::ActivePane;
use rune::{TextEdit, Waker};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PermissionSurface {
    Inspector,
    Utility,
    Properties,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PermissionAttribute {
    ReadOnly,
    Hidden,
    System,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PermissionTarget {
    pub(crate) surface: PermissionSurface,
    pub(crate) tab_id: String,
    pub(crate) pane: ActivePane,
    pub(crate) pane_path: String,
    pub(crate) item_path: String,
    pub(crate) listing_revision: u64,
    pub(crate) surface_generation: u64,
}

struct LoadCompletion {
    generation: u64,
    load_generation: u64,
    target: PermissionTarget,
    result: Result<ItemProperties, CoreError>,
}

#[derive(Clone, Copy)]
enum PermissionChange {
    Posix {
        bits: u32,
    },
    Windows {
        read_only: Option<bool>,
        hidden: Option<bool>,
        system: Option<bool>,
    },
}

struct ApplyCompletion {
    generation: u64,
    target: PermissionTarget,
    change: PermissionChange,
    result: Result<(), CoreError>,
}

enum Completion {
    Load(Box<LoadCompletion>),
    Apply(Box<ApplyCompletion>),
}

pub(crate) struct PermissionEditorState {
    pub(crate) surface: Option<PermissionSurface>,
    pub(crate) permissions_expanded: bool,
    pub(crate) loading: bool,
    pub(crate) applying: bool,
    pub(crate) can_edit: bool,
    pub(crate) disabled_reason: Option<String>,
    pub(crate) mode_bits: u32,
    pub(crate) octal_text: String,
    pub(crate) octal_input: TextEdit,
    pub(crate) validation_error: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) status: String,
    pub(crate) read_only: bool,
    pub(crate) hidden: bool,
    pub(crate) system: bool,
    pub(crate) attributes_available: bool,
    pub(crate) permissions_available: bool,
    pub(crate) is_windows: bool,
    pub(crate) dirty: bool,
    generation: u64,
    load_generation: u64,
    target: Option<PermissionTarget>,
    item: Option<ItemProperties>,
    baseline_mode_bits: u32,
    baseline_read_only: bool,
    baseline_hidden: bool,
    baseline_system: bool,
    sender: mpsc::Sender<Completion>,
    receiver: mpsc::Receiver<Completion>,
    waker: Option<Waker>,
}

impl Default for PermissionEditorState {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            surface: None,
            permissions_expanded: false,
            loading: false,
            applying: false,
            can_edit: false,
            disabled_reason: None,
            mode_bits: 0,
            octal_text: String::new(),
            octal_input: TextEdit::new(""),
            validation_error: None,
            error: None,
            status: String::new(),
            read_only: false,
            hidden: false,
            system: false,
            attributes_available: false,
            permissions_available: false,
            is_windows: cfg!(target_os = "windows"),
            dirty: false,
            generation: 0,
            load_generation: 0,
            target: None,
            item: None,
            baseline_mode_bits: 0,
            baseline_read_only: false,
            baseline_hidden: false,
            baseline_system: false,
            sender,
            receiver,
            waker: None,
        }
    }
}

impl PermissionEditorState {
    pub(crate) fn item_snapshot(&self) -> Option<ItemProperties> {
        self.item.clone()
    }

    pub(crate) fn sync_target(
        &mut self,
        target: Option<PermissionTarget>,
        loaded_item: Option<ItemProperties>,
        waker: Option<Waker>,
    ) -> bool {
        self.waker = waker;
        if self.target == target {
            if !self.permissions_expanded {
                if self.loading {
                    self.load_generation = self.load_generation.wrapping_add(1);
                    self.loading = false;
                    return true;
                }
                return false;
            }
            if self.item.is_none()
                && let Some(item) = loaded_item
                && target
                    .as_ref()
                    .is_some_and(|target| item.path == target.item_path)
            {
                self.load_item(item);
                return true;
            }
            if self.item.is_none()
                && !self.loading
                && let Some(target) = target
            {
                return self.start_load(target);
            }
            return false;
        }

        self.invalidate();
        self.target = target.clone();
        self.surface = target.as_ref().map(|target| target.surface);
        self.permissions_expanded = false;
        self.item = None;
        self.loading = false;
        self.applying = false;
        self.can_edit = false;
        self.disabled_reason = None;
        self.mode_bits = 0;
        self.octal_text.clear();
        self.octal_input = TextEdit::new("");
        self.validation_error = None;
        self.error = None;
        self.status.clear();
        self.read_only = false;
        self.hidden = false;
        self.system = false;
        self.attributes_available = false;
        self.permissions_available = false;
        self.dirty = false;
        self.baseline_mode_bits = 0;
        self.baseline_read_only = false;
        self.baseline_hidden = false;
        self.baseline_system = false;

        let _ = loaded_item;
        true
    }

    fn start_load(&mut self, target: PermissionTarget) -> bool {
        self.loading = true;
        self.error = None;
        self.validation_error = None;
        self.status.clear();
        self.load_generation = self.load_generation.wrapping_add(1);
        let generation = self.generation;
        let load_generation = self.load_generation;
        let sender = self.sender.clone();
        let waker = self.waker.clone();
        tokio::spawn(async move {
            let result = file_operations::get_item_properties(target.item_path.clone()).await;
            if let (Ok(()), Some(waker)) = (
                sender.send(Completion::Load(Box::new(LoadCompletion {
                    generation,
                    load_generation,
                    target,
                    result,
                }))),
                waker,
            ) {
                waker();
            }
        });
        true
    }

    pub(crate) fn set_octal(&mut self, text: String) {
        if !self.permissions_expanded || !self.can_edit || self.applying {
            return;
        }
        self.octal_text = text.clone();
        self.octal_input.text = text.clone();
        match parse_permission_octal(&text) {
            Ok(bits) => {
                self.mode_bits = bits;
                self.validation_error = None;
                self.error = None;
                self.status.clear();
            }
            Err(error) => self.validation_error = Some(error),
        }
        self.update_dirty();
    }

    pub(crate) fn set_bit(&mut self, bit: u32, enabled: bool) {
        if !self.permissions_expanded || !self.can_edit || self.applying || !is_permission_bit(bit)
        {
            return;
        }
        if enabled {
            self.mode_bits |= bit;
        } else {
            self.mode_bits &= !bit;
        }
        self.octal_text = format!("{:03o}", self.mode_bits & 0o777);
        self.octal_input = TextEdit::new(self.octal_text.clone());
        self.validation_error = None;
        self.error = None;
        self.status.clear();
        self.update_dirty();
    }

    pub(crate) fn set_attribute(&mut self, attribute: PermissionAttribute, enabled: bool) {
        if !self.permissions_expanded
            || !self.can_edit
            || !self.is_windows
            || !self.attributes_available
            || self.applying
        {
            return;
        }
        match attribute {
            PermissionAttribute::ReadOnly => self.read_only = enabled,
            PermissionAttribute::Hidden => self.hidden = enabled,
            PermissionAttribute::System => self.system = enabled,
        }
        self.error = None;
        self.status.clear();
        self.update_dirty();
    }

    pub(crate) fn cancel_changes(&mut self) {
        if !self.permissions_expanded || !self.can_edit || self.applying {
            return;
        }
        self.restore_draft();
        self.validation_error = None;
        self.error = None;
        self.status = "Permission changes discarded.".into();
    }

    pub(crate) fn apply(&mut self) {
        if !self.permissions_expanded || !self.can_edit || self.applying || !self.dirty {
            return;
        }
        if let Some(error) = parse_permission_octal(&self.octal_text).err() {
            self.validation_error = Some(error);
            return;
        }
        let (Some(target), Some(identity)) = (
            self.target.clone(),
            self.item
                .as_ref()
                .and_then(|item| item.mutation_identity.clone()),
        ) else {
            self.error = Some(
                "The selected item is no longer available. Reopen Properties and retry.".into(),
            );
            return;
        };

        let change = if self.is_windows {
            PermissionChange::Windows {
                read_only: (self.read_only != self.baseline_read_only).then_some(self.read_only),
                hidden: (self.hidden != self.baseline_hidden).then_some(self.hidden),
                system: (self.system != self.baseline_system).then_some(self.system),
            }
        } else {
            PermissionChange::Posix {
                bits: self.mode_bits & 0o777,
            }
        };
        let path = target.item_path.clone();
        self.applying = true;
        self.error = None;
        self.status = "Updating permissions…".into();
        let generation = self.generation;
        let sender = self.sender.clone();
        let waker = self.waker.clone();
        tokio::spawn(async move {
            let result = match change {
                PermissionChange::Posix { bits } => {
                    file_operations::set_permission_bits_for_item(path, identity, bits).await
                }
                PermissionChange::Windows {
                    read_only,
                    hidden,
                    system,
                } => {
                    file_operations::set_windows_attributes_for_item(
                        path, identity, read_only, hidden, system,
                    )
                    .await
                }
            };
            if let (Ok(()), Some(waker)) = (
                sender.send(Completion::Apply(Box::new(ApplyCompletion {
                    generation,
                    target,
                    change,
                    result,
                }))),
                waker,
            ) {
                waker();
            }
        });
    }

    pub(crate) fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(completion) = self.receiver.try_recv() {
            match completion {
                Completion::Load(completion)
                    if self.permissions_expanded
                        && self.load_generation == completion.load_generation
                        && self.matches_completion(completion.generation, &completion.target) =>
                {
                    self.loading = false;
                    match completion.result {
                        Ok(item) => self.load_item(item),
                        Err(error) => {
                            self.item = None;
                            self.can_edit = false;
                            self.permissions_available = false;
                            self.attributes_available = false;
                            self.disabled_reason = None;
                            self.error = Some(error.to_string());
                            self.status = "Permission details could not be loaded. Retry by reopening the editor.".into();
                        }
                    }
                    changed = true;
                }
                Completion::Apply(completion)
                    if self.matches_completion(completion.generation, &completion.target) =>
                {
                    self.applying = false;
                    match completion.result {
                        Ok(()) => {
                            self.apply_local_snapshot(completion.change);
                            self.error = None;
                            self.validation_error = None;
                            self.status = "Permissions updated.".into();
                        }
                        Err(error) => {
                            self.error = Some(error.to_string());
                            self.status =
                                "Permission update failed. Correct the issue or retry.".into();
                        }
                    }
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }

    fn load_item(&mut self, item: ItemProperties) {
        self.loading = false;
        self.item = Some(item);
        self.baseline_mode_bits = self
            .item
            .as_ref()
            .and_then(|item| item.permissions)
            .map_or(0, |mode| mode & 0o777);
        self.mode_bits = self.baseline_mode_bits;
        self.octal_text = format!("{:03o}", self.mode_bits);
        self.octal_input = TextEdit::new(self.octal_text.clone());
        self.baseline_read_only = self.item.as_ref().is_some_and(|item| item.readonly);
        self.read_only = self.baseline_read_only;
        self.baseline_hidden = self
            .item
            .as_ref()
            .and_then(|item| item.is_hidden_attr)
            .unwrap_or(false);
        self.hidden = self.baseline_hidden;
        self.baseline_system = self
            .item
            .as_ref()
            .and_then(|item| item.is_system_attr)
            .unwrap_or(false);
        self.system = self.baseline_system;
        self.permissions_available = self
            .item
            .as_ref()
            .is_some_and(|item| item.permissions.is_some());
        self.attributes_available = self.is_windows
            && self
                .item
                .as_ref()
                .is_some_and(|item| item.is_hidden_attr.is_some() && item.is_system_attr.is_some());
        self.disabled_reason = self.item.as_ref().and_then(permission_disabled_reason);
        self.can_edit = self.disabled_reason.is_none()
            && self.item.is_some()
            && if self.is_windows {
                self.attributes_available
            } else {
                self.permissions_available
            };
        if !self.can_edit && self.disabled_reason.is_none() {
            self.disabled_reason = Some(if self.is_windows {
                "Windows attributes are unavailable for this item.".into()
            } else {
                "POSIX permissions are unavailable for this item.".into()
            });
        }
        self.validation_error = None;
        self.error = None;
        self.status.clear();
        self.update_dirty();
    }

    fn apply_local_snapshot(&mut self, change: PermissionChange) {
        if let Some(item) = self.item.as_mut() {
            match change {
                PermissionChange::Posix { bits } => {
                    let old_mode = item.permissions.unwrap_or(0);
                    item.permissions = Some((old_mode & !0o777) | (bits & 0o777));
                    self.baseline_mode_bits = bits & 0o777;
                    self.mode_bits = bits & 0o777;
                    self.octal_text = format!("{:03o}", self.mode_bits);
                    self.octal_input = TextEdit::new(self.octal_text.clone());
                }
                PermissionChange::Windows {
                    read_only,
                    hidden,
                    system,
                } => {
                    if let Some(value) = read_only {
                        item.readonly = value;
                        self.baseline_read_only = value;
                        self.read_only = value;
                    }
                    if let Some(value) = hidden {
                        item.is_hidden_attr = Some(value);
                        self.baseline_hidden = value;
                        self.hidden = value;
                    }
                    if let Some(value) = system {
                        item.is_system_attr = Some(value);
                        self.baseline_system = value;
                        self.system = value;
                    }
                }
            }
        }
        self.update_dirty();
    }

    fn restore_draft(&mut self) {
        self.mode_bits = self.baseline_mode_bits;
        self.octal_text = format!("{:03o}", self.mode_bits);
        self.octal_input = TextEdit::new(self.octal_text.clone());
        self.read_only = self.baseline_read_only;
        self.hidden = self.baseline_hidden;
        self.system = self.baseline_system;
        self.update_dirty();
    }

    fn update_dirty(&mut self) {
        self.dirty = if self.is_windows {
            self.read_only != self.baseline_read_only
                || self.hidden != self.baseline_hidden
                || self.system != self.baseline_system
        } else {
            self.mode_bits != self.baseline_mode_bits
        };
    }

    fn matches_completion(&self, generation: u64, target: &PermissionTarget) -> bool {
        self.generation == generation && self.target.as_ref() == Some(target)
    }

    fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.load_generation = self.load_generation.wrapping_add(1);
        self.loading = false;
        self.applying = false;
    }
}

fn is_permission_bit(bit: u32) -> bool {
    matches!(
        bit,
        0o400 | 0o200 | 0o100 | 0o040 | 0o020 | 0o010 | 0o004 | 0o002 | 0o001
    )
}

fn parse_permission_octal(text: &str) -> Result<u32, String> {
    if text.is_empty() || text.len() > 4 || !text.bytes().all(|byte| (b'0'..=b'7').contains(&byte))
    {
        return Err(
            "Enter one to four octal digits for a mode from 000 to 777 (for example, 755).".into(),
        );
    }
    let bits = u32::from_str_radix(text, 8).map_err(
        |_| "Enter one to four octal digits for a mode from 000 to 777 (for example, 755).",
    )?;
    if bits > 0o777 {
        return Err("Octal permission values must be in the range 000 to 777.".into());
    }
    Ok(bits)
}

fn permission_disabled_reason(item: &ItemProperties) -> Option<String> {
    if item.is_symlink {
        return Some("Permissions cannot be changed on a symbolic link.".into());
    }
    if item
        .mutation_identity
        .as_ref()
        .is_none_or(|identity| !identity.is_regular_file_or_directory())
    {
        return Some("Only regular files and directories can be permission-edited.".into());
    }
    None
}
