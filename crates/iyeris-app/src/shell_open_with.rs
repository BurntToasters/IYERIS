//! File context menu state and backend for Open With.
//!
//! # Failure modes
//!
//! - An app list completes after another file, pane, tab, or menu becomes active: every
//!   enumeration carries a generation and a complete context target, and polling rejects stale
//!   completions.
//! - An app ID is empty, duplicated, malformed, or used as an element key: validate IDs and use
//!   numeric list positions for UI keys; launch still goes through the core allowlist.
//! - A right pane click launches the left pane selection: capture the clicked path at menu open
//!   and carry that exact path through enumeration and launch.
//! - Fixture verification starts a host application: fixture mode has its own enumerator and
//!   receipt-only launcher, and never calls a process API.
//! - Async work finishes without repainting the menu: send its completion and wake the window.

use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use iyeris_core::settings_v4::ActivePane;
use rune::Waker;

pub(crate) const FIXTURE_OPEN_WITH_APP_ID: &str = "fixture.viewer.v1";
pub(crate) const FIXTURE_OPEN_WITH_APP_NAME: &str = "Fixture Viewer";
pub(crate) const FIXTURE_OPEN_WITH_RECEIPT: &str = "desktop-menu-receipts.json";

pub(crate) type OpenWithFuture<T> =
    Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'static>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenWithApp {
    pub(crate) id: String,
    pub(crate) name: String,
}

pub(crate) trait OpenWithBackend: Send + Sync + 'static {
    fn enumerate_apps(&self, file_path: String) -> OpenWithFuture<Vec<OpenWithApp>>;
    fn launch_app(&self, file_path: String, app_id: String) -> OpenWithFuture<()>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FixtureOpenWithMode {
    #[default]
    Available,
    Error,
    Empty,
    Delayed,
}

impl FixtureOpenWithMode {
    pub(crate) fn from_args(args: &[String]) -> Self {
        args.iter()
            .find_map(|argument| argument.strip_prefix("--iyeris-fixture-open-with="))
            .map(|mode| match mode {
                "error" => Self::Error,
                "empty" => Self::Empty,
                "delayed" => Self::Delayed,
                _ => Self::Available,
            })
            .unwrap_or_default()
    }
}

#[derive(Clone)]
pub(crate) struct SystemOpenWithBackend;

impl OpenWithBackend for SystemOpenWithBackend {
    fn enumerate_apps(&self, file_path: String) -> OpenWithFuture<Vec<OpenWithApp>> {
        Box::pin(async move {
            let values = iyeris_core::system::get_open_with_apps(file_path)
                .await
                .map_err(|error| error.to_string())?;
            Ok(values
                .into_iter()
                .filter_map(|value| {
                    Some(OpenWithApp {
                        id: value.get("id")?.as_str()?.to_owned(),
                        name: value.get("name")?.as_str()?.to_owned(),
                    })
                })
                .collect())
        })
    }

    fn launch_app(&self, file_path: String, app_id: String) -> OpenWithFuture<()> {
        Box::pin(async move {
            iyeris_core::system::open_file_with_app(file_path, app_id)
                .await
                .map_err(|error| error.to_string())
        })
    }
}

/// A fixture-only backend. Enumeration is deterministic and launch writes a receipt instead of
/// invoking an external application.
pub(crate) fn fixture_backend(
    root: PathBuf,
    mode: FixtureOpenWithMode,
) -> Arc<dyn OpenWithBackend> {
    Arc::new(FixtureOpenWithBackend {
        root,
        mode,
        receipt_lock: Arc::new(Mutex::new(())),
    })
}

struct FixtureOpenWithBackend {
    root: PathBuf,
    mode: FixtureOpenWithMode,
    receipt_lock: Arc<Mutex<()>>,
}

impl OpenWithBackend for FixtureOpenWithBackend {
    fn enumerate_apps(&self, file_path: String) -> OpenWithFuture<Vec<OpenWithApp>> {
        let root = self.root.clone();
        let mode = self.mode;
        let receipt_lock = self.receipt_lock.clone();
        Box::pin(async move {
            if mode == FixtureOpenWithMode::Delayed {
                tokio::time::sleep(Duration::from_millis(700)).await;
            }

            let apps = match mode {
                FixtureOpenWithMode::Available | FixtureOpenWithMode::Delayed => {
                    vec![OpenWithApp {
                        id: FIXTURE_OPEN_WITH_APP_ID.to_owned(),
                        name: FIXTURE_OPEN_WITH_APP_NAME.to_owned(),
                    }]
                }
                FixtureOpenWithMode::Error | FixtureOpenWithMode::Empty => Vec::new(),
            };
            let status = match mode {
                FixtureOpenWithMode::Error => "error",
                FixtureOpenWithMode::Empty => "empty",
                FixtureOpenWithMode::Available | FixtureOpenWithMode::Delayed => "available",
            };
            let app_ids: Vec<_> = apps.iter().map(|app| app.id.clone()).collect();
            let mut receipt = serde_json::json!({
                "target": file_path,
                "status": status,
            });
            if !app_ids.is_empty() {
                receipt["appIds"] = serde_json::json!(app_ids);
            }
            write_receipt(&root, &receipt_lock, "enumerations", receipt)?;

            if mode == FixtureOpenWithMode::Error {
                Err("Fixture application enumeration failed".to_owned())
            } else {
                Ok(apps)
            }
        })
    }

    fn launch_app(&self, file_path: String, app_id: String) -> OpenWithFuture<()> {
        let root = self.root.clone();
        let receipt_lock = self.receipt_lock.clone();
        Box::pin(async move {
            let result = if app_id == FIXTURE_OPEN_WITH_APP_ID {
                Ok(())
            } else {
                Err("Selected application is not allowed by the fixture".to_owned())
            };
            let mut receipt = serde_json::json!({
                "target": file_path,
                "appId": app_id,
                "result": if result.is_ok() { "success" } else { "error" },
            });
            if let Err(error) = &result {
                receipt["error"] = serde_json::json!(error);
            }
            write_receipt(&root, &receipt_lock, "launches", receipt)?;
            result
        })
    }
}

fn write_receipt(
    root: &Path,
    lock: &Mutex<()>,
    collection: &str,
    receipt: serde_json::Value,
) -> Result<(), String> {
    let _guard = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let directory = root.join("profile");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let path = directory.join(FIXTURE_OPEN_WITH_RECEIPT);
    if let Ok(metadata) = std::fs::symlink_metadata(&path)
        && (metadata.file_type().is_symlink() || !metadata.is_file())
    {
        return Err("Fixture Open With receipt is not a regular file".to_owned());
    }
    let mut receipts = if path.exists() {
        let contents = std::fs::read(&path).map_err(|error| error.to_string())?;
        serde_json::from_slice::<serde_json::Value>(&contents)
            .map_err(|error| format!("Fixture Open With receipt is invalid: {error}"))?
    } else {
        serde_json::json!({ "enumerations": [], "launches": [] })
    };
    let entries = receipts
        .get_mut(collection)
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| "Fixture Open With receipt has an invalid collection".to_owned())?;
    entries.push(receipt);
    let bytes = serde_json::to_vec_pretty(&receipts).map_err(|error| error.to_string())?;
    let temporary = directory.join("desktop-menu-receipts.json.tmp");
    std::fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    if path.exists() {
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    std::fs::rename(temporary, path).map_err(|error| error.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenWithTarget {
    pub(crate) file_path: String,
    pub(crate) pane: ActivePane,
    pub(crate) tab_id: String,
    pub(crate) pane_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OpenWithView {
    Closed,
    Loading,
    Error(String),
    Empty,
    Apps(Vec<OpenWithApp>),
}

struct EnumerationCompletion {
    generation: u64,
    target: OpenWithTarget,
    result: Result<Vec<OpenWithApp>, String>,
}

struct LaunchCompletion {
    generation: u64,
    target: String,
    result: Result<(), String>,
}

enum Completion {
    Enumeration(EnumerationCompletion),
    Launch(LaunchCompletion),
}

pub(crate) struct OpenWithState {
    backend: Arc<dyn OpenWithBackend>,
    generation: u64,
    launch_generation: u64,
    target: Option<OpenWithTarget>,
    view: OpenWithView,
    focus_first_app_on_ready: bool,
    focus_first_app_ready: bool,
    sender: mpsc::Sender<Completion>,
    receiver: mpsc::Receiver<Completion>,
}

impl OpenWithState {
    pub(crate) fn new(backend: Arc<dyn OpenWithBackend>) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            backend,
            generation: 0,
            launch_generation: 0,
            target: None,
            view: OpenWithView::Closed,
            focus_first_app_on_ready: false,
            focus_first_app_ready: false,
            sender,
            receiver,
        }
    }

    pub(crate) fn view(&self) -> &OpenWithView {
        &self.view
    }

    pub(crate) fn is_open_for(&self, target: &OpenWithTarget) -> bool {
        self.target.as_ref() == Some(target) && self.view != OpenWithView::Closed
    }

    pub(crate) fn toggle(&mut self, target: OpenWithTarget, waker: Option<Waker>) {
        if self.is_open_for(&target) {
            self.dismiss();
            return;
        }
        self.dismiss();
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.target = Some(target.clone());
        self.view = OpenWithView::Loading;
        self.focus_first_app_on_ready = true;
        self.focus_first_app_ready = false;
        let backend = self.backend.clone();
        let sender = self.sender.clone();
        tokio::spawn(async move {
            let result = backend.enumerate_apps(target.file_path.clone()).await;
            if sender
                .send(Completion::Enumeration(EnumerationCompletion {
                    generation,
                    target,
                    result,
                }))
                .is_ok()
                && let Some(waker) = waker
            {
                waker();
            }
        });
    }

    pub(crate) fn dismiss(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.target = None;
        self.view = OpenWithView::Closed;
        self.focus_first_app_on_ready = false;
        self.focus_first_app_ready = false;
    }

    pub(crate) fn take_focus_first_app(&mut self) -> bool {
        std::mem::take(&mut self.focus_first_app_ready)
    }

    pub(crate) fn selected_app(&self, index: usize) -> Option<(OpenWithTarget, String)> {
        let target = self.target.as_ref()?.clone();
        let OpenWithView::Apps(apps) = &self.view else {
            return None;
        };
        let app = apps.get(index)?;
        Some((target, app.id.clone()))
    }

    pub(crate) fn launch(&mut self, target: OpenWithTarget, app_id: String, waker: Option<Waker>) {
        self.launch_generation = self.launch_generation.wrapping_add(1);
        let generation = self.launch_generation;
        let backend = self.backend.clone();
        let sender = self.sender.clone();
        let target_path = target.file_path;
        tokio::spawn(async move {
            let result = backend.launch_app(target_path.clone(), app_id).await;
            if sender
                .send(Completion::Launch(LaunchCompletion {
                    generation,
                    target: target_path,
                    result,
                }))
                .is_ok()
                && let Some(waker) = waker
            {
                waker();
            }
        });
    }

    pub(crate) fn poll(
        &mut self,
        current_target: Option<&OpenWithTarget>,
    ) -> (bool, Option<String>, Option<String>) {
        let mut changed = false;
        let mut launch_error = None;
        let mut launch_success = None;
        if self.target.is_some() && self.target.as_ref() != current_target {
            self.dismiss();
            changed = true;
        }
        while let Ok(completion) = self.receiver.try_recv() {
            match completion {
                Completion::Enumeration(completion)
                    if completion.generation == self.generation
                        && self.target.as_ref() == Some(&completion.target) =>
                {
                    self.view = match completion.result {
                        Ok(apps) => {
                            let apps = safe_apps(apps);
                            if apps.is_empty() {
                                OpenWithView::Empty
                            } else {
                                OpenWithView::Apps(apps)
                            }
                        }
                        Err(error) => OpenWithView::Error(error),
                    };
                    self.focus_first_app_ready = self.focus_first_app_on_ready
                        && matches!(&self.view, OpenWithView::Apps(apps) if !apps.is_empty());
                    self.focus_first_app_on_ready = false;
                    changed = true;
                }
                Completion::Launch(completion)
                    if completion.generation == self.launch_generation =>
                {
                    changed = true;
                    if let Err(error) = completion.result {
                        launch_error =
                            Some(format!("Failed to open file with selected app: {error}"));
                    } else {
                        launch_success = Some(completion.target);
                    }
                }
                _ => {}
            }
        }
        (changed, launch_error, launch_success)
    }
}

fn safe_apps(apps: Vec<OpenWithApp>) -> Vec<OpenWithApp> {
    let mut ids = HashSet::new();
    apps.into_iter()
        .filter_map(|mut app| {
            if app.id.is_empty() || app.id.len() > 4096 || app.id.chars().any(char::is_control) {
                return None;
            }
            app.name = app
                .name
                .chars()
                .filter(|character| !character.is_control())
                .take(256)
                .collect::<String>()
                .trim()
                .to_owned();
            if app.name.is_empty() || !ids.insert(app.id.clone()) {
                return None;
            }
            Some(app)
        })
        .collect()
}
