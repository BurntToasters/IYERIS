//! Native browser Git status and branch state.
//!
//! # Failure modes
//!
//! - Disabled/Home paths spawn Git: request only for enabled, absolute folders.
//! - Cache expiry or navigation duplicates subprocesses: use a 15s LRU, per-key in-flight dedupe,
//!   and explicit refresh invalidation.
//! - A watcher races an older query: invalidate it and queue one follow-up after completion.
//! - Late results paint another tab/path: guard publication by active tab and path generation.
//! - Core and listing paths differ: preserve the exact absolute paths returned by core.
//! - Duplicate v3 categories disagree: normalize in renderer order; last wins (modified, added,
//!   deleted, untracked).
//! - Navigation floods children/cache: cap at 20 requests and 500 entries; retain in-flight work.
//! - Idle frames scan or compare every status: reconcile only on scope, completion, or refresh.
//! - A hidden branch stays visible or still spawns Git: clear it and query only when enabled.
//! - Git errors vanish or look like non-repositories: retain scoped query errors and negative-cache.
//! - Status lookup writes to a host repo: disable optional Git index locks for every child command.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use rune::Waker;

const STATUS_CACHE_TTL: Duration = Duration::from_secs(15);
const ERROR_CACHE_TTL: Duration = Duration::from_secs(3);
const WATCHER_STATUS_REFRESH_INTERVAL: Duration = Duration::from_secs(5);
const MAX_CACHE_ENTRIES: usize = 500;
const MAX_IN_FLIGHT: usize = 20;

#[derive(Debug)]
struct GitStatusSnapshot {
    is_git_repo: bool,
    statuses: HashMap<String, &'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum QueryKey {
    Status {
        path: String,
        include_untracked: bool,
    },
    Branch {
        path: String,
    },
}

impl QueryKey {
    fn path(&self) -> &str {
        match self {
            Self::Status { path, .. } | Self::Branch { path } => path,
        }
    }
}

#[derive(Clone, Debug)]
enum CachedValue {
    Status(Arc<GitStatusSnapshot>),
    Branch(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GitQueryError {
    pub(crate) kind: &'static str,
    pub(crate) path: String,
    pub(crate) message: String,
}

#[derive(Clone, Debug)]
struct CacheEntry {
    stored_at: Instant,
    value: Result<CachedValue, String>,
}

#[derive(Clone, Debug)]
struct Scope {
    tab_id: String,
    path: String,
    status_key: Option<QueryKey>,
    branch_key: Option<QueryKey>,
}

#[derive(Clone, Copy, Debug)]
struct InFlight {
    request_id: u64,
    scope_generation: u64,
}

struct Completion {
    key: QueryKey,
    request_id: u64,
    scope_generation: u64,
    result: Result<CachedValue, String>,
}

#[derive(Clone, Debug)]
pub(crate) struct GitStatusSettings {
    pub(crate) enabled: bool,
    pub(crate) include_untracked: bool,
    pub(crate) show_branch: bool,
    pub(crate) force: bool,
    pub(crate) fixture_delay_ms: u64,
    pub(crate) fixture_root: Option<PathBuf>,
}

pub(crate) struct GitStatusState {
    sender: Sender<Completion>,
    receiver: Receiver<Completion>,
    cache: HashMap<QueryKey, CacheEntry>,
    lru: VecDeque<QueryKey>,
    in_flight: HashMap<QueryKey, InFlight>,
    pending_refresh: HashSet<QueryKey>,
    demand: HashSet<QueryKey>,
    scope: Option<Scope>,
    scope_generation: u64,
    visible_status: Option<Arc<GitStatusSnapshot>>,
    pub(crate) git_branch: Option<String>,
    status_error: Option<GitQueryError>,
    branch_error: Option<GitQueryError>,
    needs_reconcile: bool,
    watcher_refresh_due: Option<Instant>,
    version: u64,
    next_request_id: u64,
}

impl Default for GitStatusState {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender,
            receiver,
            cache: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashMap::new(),
            pending_refresh: HashSet::new(),
            demand: HashSet::new(),
            scope: None,
            scope_generation: 0,
            visible_status: None,
            git_branch: None,
            status_error: None,
            branch_error: None,
            needs_reconcile: false,
            watcher_refresh_due: None,
            version: 0,
            next_request_id: 0,
        }
    }
}

impl GitStatusState {
    pub(crate) fn refresh(
        &mut self,
        path: &str,
        tab_id: &str,
        settings: GitStatusSettings,
        waker: Option<Waker>,
    ) {
        let usable_path = Path::new(path).is_absolute();
        let status_key = (settings.enabled && usable_path).then(|| QueryKey::Status {
            path: path.to_owned(),
            include_untracked: settings.include_untracked,
        });
        let branch_key = (status_key.is_some() && settings.show_branch).then(|| QueryKey::Branch {
            path: path.to_owned(),
        });
        let next_scope = Scope {
            tab_id: tab_id.to_owned(),
            path: path.to_owned(),
            status_key,
            branch_key,
        };

        let previous_scope = self.scope.clone();
        let path_scope_changed = previous_scope
            .as_ref()
            .is_none_or(|scope| scope.tab_id != next_scope.tab_id || scope.path != next_scope.path);
        if path_scope_changed {
            self.scope_generation = self.scope_generation.wrapping_add(1);
            self.watcher_refresh_due = None;
            self.demand.clear();
            self.set_visible(None, None);
            self.set_status_error(None);
            self.set_branch_error(None);
            if let Some(key) = &next_scope.status_key {
                self.demand.insert(key.clone());
            }
            if let Some(key) = &next_scope.branch_key {
                self.demand.insert(key.clone());
            }
        } else if let Some(previous_scope) = previous_scope.as_ref() {
            if previous_scope.status_key != next_scope.status_key {
                self.watcher_refresh_due = None;
                if let Some(key) = &previous_scope.status_key {
                    self.demand.remove(key);
                }
                self.set_visible(None, self.git_branch.clone());
                self.set_status_error(None);
                if let Some(key) = &next_scope.status_key {
                    self.demand.insert(key.clone());
                }
            }
            if previous_scope.branch_key != next_scope.branch_key {
                if let Some(key) = &previous_scope.branch_key {
                    self.demand.remove(key);
                }
                self.set_visible(self.visible_status.clone(), None);
                self.set_branch_error(None);
                if let Some(key) = &next_scope.branch_key {
                    self.demand.insert(key.clone());
                }
            }
        }
        if path_scope_changed
            || previous_scope.as_ref().is_some_and(|previous| {
                previous.status_key != next_scope.status_key
                    || previous.branch_key != next_scope.branch_key
            })
        {
            self.needs_reconcile = true;
        }
        self.scope = Some(next_scope.clone());

        if settings.force {
            self.watcher_refresh_due = None;
            if let Some(key) = &next_scope.status_key {
                self.invalidate(key);
            }
            if let Some(key) = &next_scope.branch_key {
                self.invalidate(key);
            }
        }

        if self.needs_reconcile {
            self.reconcile_cache();
            self.needs_reconcile = false;
        }
        self.schedule_demand(&settings, waker);
    }

    pub(crate) fn poll_completions(&mut self) {
        while let Ok(completion) = self.receiver.try_recv() {
            let Some(in_flight) = self.in_flight.get(&completion.key).copied() else {
                continue;
            };
            if in_flight.request_id != completion.request_id {
                continue;
            }
            self.in_flight.remove(&completion.key);
            let was_invalidated = self.pending_refresh.remove(&completion.key);
            if in_flight.scope_generation == completion.scope_generation
                && completion.scope_generation == self.scope_generation
                && !was_invalidated
            {
                self.insert_cache(completion.key, completion.result);
                self.needs_reconcile = true;
            }
        }
    }

    pub(crate) fn current_error(&self) -> Option<&GitQueryError> {
        let scope = self.scope.as_ref()?;
        scope.status_key.as_ref()?;
        self.status_error.as_ref().or_else(|| {
            (scope.branch_key.is_some()
                && self
                    .visible_status
                    .as_ref()
                    .is_some_and(|status| status.is_git_repo))
            .then_some(self.branch_error.as_ref())
            .flatten()
        })
    }

    pub(crate) fn status_for_path(&self, path: &str) -> Option<&'static str> {
        let scope = self.scope.as_ref()?;
        if scope.status_key.is_none() || !self.visible_status.as_ref()?.is_git_repo {
            return None;
        }
        self.visible_status.as_ref()?.statuses.get(path).copied()
    }

    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    pub(crate) fn poll_watcher_refresh(
        &mut self,
        watcher_active: bool,
        settings: &GitStatusSettings,
        waker: Option<Waker>,
    ) -> Option<Instant> {
        let Some(scope) = self.scope.as_ref() else {
            self.watcher_refresh_due = None;
            return None;
        };
        let Some(status_key) = scope.status_key.clone() else {
            self.watcher_refresh_due = None;
            return None;
        };
        if !watcher_active
            || !settings.enabled
            || settings.force
            || !self
                .visible_status
                .as_ref()
                .is_some_and(|status| status.is_git_repo)
        {
            self.watcher_refresh_due = None;
            return None;
        }

        let now = Instant::now();
        let due = self
            .watcher_refresh_due
            .get_or_insert(now + WATCHER_STATUS_REFRESH_INTERVAL);
        if *due > now {
            return Some(*due);
        }

        // Directory watchers do not report in-place child-file writes on all
        // platforms (notably macOS kqueue), so refresh Git status periodically
        // while a repository is actively watched. Keep the last snapshot visible
        // until this bounded async query completes.
        self.remove_cache(&status_key);
        if self.in_flight.contains_key(&status_key) {
            self.pending_refresh.insert(status_key.clone());
        }
        self.demand.insert(status_key);
        self.watcher_refresh_due = Some(now + WATCHER_STATUS_REFRESH_INTERVAL);
        self.schedule_demand(settings, waker);
        self.watcher_refresh_due
    }

    fn invalidate(&mut self, key: &QueryKey) {
        self.remove_cache(key);
        if self.in_flight.contains_key(key) {
            self.pending_refresh.insert(key.clone());
        }
        self.demand.insert(key.clone());
        match key {
            QueryKey::Status { .. } => {
                self.set_visible(None, self.git_branch.clone());
                self.set_status_error(None);
            }
            QueryKey::Branch { .. } => {
                self.set_visible(self.visible_status.clone(), None);
                self.set_branch_error(None);
            }
        }
        self.needs_reconcile = true;
    }

    fn reconcile_cache(&mut self) {
        let Some(scope) = self.scope.as_ref() else {
            return;
        };
        let status_key = scope.status_key.clone();
        let branch_key = scope.branch_key.clone();
        let mut visible_status = self.visible_status.clone();
        let mut status_error = self.status_error.clone();
        if let Some(key) = &status_key {
            if let Some(value) = self.cache_value(key) {
                visible_status = match value {
                    Ok(CachedValue::Status(status)) => {
                        status_error = None;
                        Some(status)
                    }
                    Err(message) => {
                        status_error = Some(GitQueryError {
                            kind: "status",
                            path: key.path().to_owned(),
                            message,
                        });
                        None
                    }
                    Ok(CachedValue::Branch(_)) => None,
                };
            }
        } else {
            visible_status = None;
            status_error = None;
        }
        let mut branch = self.git_branch.clone();
        let mut branch_error = self.branch_error.clone();
        if let Some(key) = &branch_key {
            if let Some(value) = self.cache_value(key) {
                branch = match value {
                    Ok(CachedValue::Branch(branch)) => {
                        branch_error = None;
                        Some(branch).filter(|branch| !branch.is_empty())
                    }
                    Err(message) => {
                        branch_error = Some(GitQueryError {
                            kind: "branch",
                            path: key.path().to_owned(),
                            message,
                        });
                        None
                    }
                    Ok(CachedValue::Status(_)) => None,
                };
            }
        } else {
            branch = None;
            branch_error = None;
        }
        if visible_status
            .as_ref()
            .is_some_and(|status| !status.is_git_repo)
        {
            branch = None;
            branch_error = None;
        }
        self.set_status_error(status_error);
        self.set_branch_error(branch_error);
        self.set_visible(visible_status, branch);
    }

    fn schedule_demand(&mut self, settings: &GitStatusSettings, waker: Option<Waker>) {
        let keys: Vec<_> = self.demand.iter().cloned().collect();
        for key in keys {
            if self.cache_value(&key).is_some() {
                self.demand.remove(&key);
                continue;
            }
            if let Some(in_flight) = self.in_flight.get(&key) {
                if in_flight.scope_generation == self.scope_generation
                    && !self.pending_refresh.contains(&key)
                {
                    self.demand.remove(&key);
                }
                continue;
            }
            if self.in_flight.len() >= MAX_IN_FLIGHT {
                continue;
            }
            self.start_request(key.clone(), settings, waker.clone());
            self.demand.remove(&key);
        }
    }

    fn start_request(&mut self, key: QueryKey, settings: &GitStatusSettings, waker: Option<Waker>) {
        self.next_request_id = self.next_request_id.wrapping_add(1).max(1);
        let request_id = self.next_request_id;
        let scope_generation = self.scope_generation;
        self.in_flight.insert(
            key.clone(),
            InFlight {
                request_id,
                scope_generation,
            },
        );

        let sender = self.sender.clone();
        let fixture_delay_ms = settings
            .fixture_root
            .as_ref()
            .filter(|root| Path::new(key.path()).starts_with(root))
            .map_or(0, |_| settings.fixture_delay_ms.min(10_000));
        tokio::spawn(async move {
            let result = match &key {
                QueryKey::Status {
                    path,
                    include_untracked,
                } => iyeris_core::platform::get_git_status(path.clone(), Some(*include_untracked))
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(normalize_status)
                    .map(Arc::new)
                    .map(CachedValue::Status),
                QueryKey::Branch { path } => iyeris_core::platform::get_git_branch(path.clone())
                    .await
                    .map(CachedValue::Branch)
                    .map_err(|error| error.to_string()),
            };
            if fixture_delay_ms > 0 {
                tokio::time::sleep(Duration::from_millis(fixture_delay_ms)).await;
            }
            if sender
                .send(Completion {
                    key,
                    request_id,
                    scope_generation,
                    result,
                })
                .is_ok()
                && let Some(wake) = waker
            {
                wake();
            }
        });
    }

    fn cache_value(&mut self, key: &QueryKey) -> Option<Result<CachedValue, String>> {
        let entry = self.cache.get(key)?;
        let ttl = if entry.value.is_ok() {
            STATUS_CACHE_TTL
        } else {
            ERROR_CACHE_TTL
        };
        if entry.stored_at.elapsed() >= ttl {
            self.remove_cache(key);
            return None;
        }
        let value = entry.value.clone();
        self.lru.retain(|cached_key| cached_key != key);
        self.lru.push_back(key.clone());
        Some(value)
    }

    fn insert_cache(&mut self, key: QueryKey, value: Result<CachedValue, String>) {
        self.remove_cache(&key);
        while self.cache.len() >= MAX_CACHE_ENTRIES {
            let Some(oldest) = self.lru.pop_front() else {
                break;
            };
            self.cache.remove(&oldest);
        }
        self.lru.push_back(key.clone());
        self.cache.insert(
            key,
            CacheEntry {
                stored_at: Instant::now(),
                value,
            },
        );
    }

    fn remove_cache(&mut self, key: &QueryKey) {
        self.cache.remove(key);
        self.lru.retain(|cached_key| cached_key != key);
    }

    fn set_visible(
        &mut self,
        visible_status: Option<Arc<GitStatusSnapshot>>,
        git_branch: Option<String>,
    ) {
        let same_status = match (&self.visible_status, &visible_status) {
            (Some(current), Some(next)) => Arc::ptr_eq(current, next),
            (None, None) => true,
            _ => false,
        };
        if !same_status || self.git_branch != git_branch {
            self.visible_status = visible_status;
            self.git_branch = git_branch;
            self.version = self.version.wrapping_add(1);
        }
    }

    fn set_status_error(&mut self, error: Option<GitQueryError>) {
        if self.status_error != error {
            self.status_error = error;
            self.version = self.version.wrapping_add(1);
        }
    }

    fn set_branch_error(&mut self, error: Option<GitQueryError>) {
        if self.branch_error != error {
            self.branch_error = error;
            self.version = self.version.wrapping_add(1);
        }
    }
}

fn normalize_status(value: serde_json::Value) -> Result<GitStatusSnapshot, String> {
    let is_git_repo = value
        .get("isGitRepo")
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| "Git status response did not include isGitRepo".to_owned())?;
    let mut statuses = HashMap::new();
    if is_git_repo {
        for (field, status) in [
            ("modified", "modified"),
            ("added", "added"),
            ("deleted", "deleted"),
            ("untracked", "untracked"),
        ] {
            let files = value
                .get(field)
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| format!("Git status response did not include {field}"))?;
            for path in files.iter().filter_map(serde_json::Value::as_str) {
                // Keep core's exact absolute path spelling. Later v3 categories overwrite earlier
                // ones for duplicate entries, matching the renderer bridge's status precedence.
                statuses.insert(path.to_owned(), status);
            }
        }
    }
    Ok(GitStatusSnapshot {
        is_git_repo,
        statuses,
    })
}
