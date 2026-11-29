//! Search state and cancellable name and content searches for the browser shell.
//!
//! # Failure modes
//!
//! - Local results escape the current folder, or path/tab changes publish stale results.
//! - Hidden entries ignore settings, or query/mode/scope changes publish an older request.
//! - Clear, close, and navigation fail to cancel scans or invalidate their generations.
//! - Loading, empty success, and core errors render as the same state.
//! - Global names use host roots in fixtures or skip configured roots and the core provider.
//! - Global Home/content routes to the current folder, or fixture content scans host Home.
//! - A disabled indexer becomes empty success, or global content bypasses its setting.
//! - Global content ignores hidden/regex settings; scope changes lose the query or keep old results.
//! - Regex errors publish stale results or change local name/content behavior.
//! - Draft edits affect the active search before Apply, Clear leaves old filters behind, or a
//!   completion with an old applied-filter snapshot replaces newer results.
//!
//! # Global search scope and limits
//!
//! Names use the core index: 50,000 entries, depth 20, and 10,000 hits. Platform user folders are
//! default roots; external volumes need `additionalIndexLocations`. Content uses the v3 core Home
//! walk: depth 20, no symlinks, files over 10 MiB skipped, and 5,000 hits. `enableIndexer` gates
//! names; `globalContentSearch` gates content.

use std::collections::HashSet;
use std::sync::{Arc, mpsc};

use iyeris_core::CoreError;
use iyeris_core::PathProvider;
use iyeris_core::search::{self, SearchResult};
use iyeris_core::settings_v4::{SavedSearch, Settings};
use jiff::Timestamp;
use rune::{TextEdit, Waker};

use crate::shell_search_filters::{AppliedSearchFilters, SearchFilterState};

struct SearchCompletion {
    generation: u64,
    operation_id: String,
    path: String,
    tab_id: String,
    query: String,
    is_global: bool,
    in_contents: bool,
    regex: bool,
    include_hidden: bool,
    filters: AppliedSearchFilters,
    result: Result<Vec<SearchResult>, CoreError>,
}

struct ActiveSearch {
    operation_id: String,
    path: String,
    tab_id: String,
    query: String,
    is_global: bool,
    in_contents: bool,
    regex: bool,
    include_hidden: bool,
    filters: AppliedSearchFilters,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingScopedSearch {
    pub(crate) path: String,
    pub(crate) tab_id: String,
}

pub(crate) struct SearchContext {
    pub(crate) paths: Arc<dyn PathProvider>,
    pub(crate) path: String,
    pub(crate) home_path: String,
    pub(crate) tab_id: String,
    pub(crate) include_hidden: bool,
    pub(crate) global_content_search: bool,
}

pub(crate) struct SearchState {
    pub(crate) open: bool,
    pub(crate) is_global: bool,
    pub(crate) in_contents: bool,
    pub(crate) regex: bool,
    pub(crate) filters: SearchFilterState,
    pub(crate) input: TextEdit,
    pub(crate) loading: bool,
    pub(crate) results: Vec<SearchResult>,
    pub(crate) error: Option<String>,
    pub(crate) submitted_query: Option<String>,
    pub(crate) list_version: u64,
    pub(crate) history_open: bool,
    pub(crate) history_cursor: Option<String>,
    pub(crate) save_prompt_open: bool,
    pub(crate) save_name: TextEdit,
    pub(crate) save_error: Option<String>,
    pub(crate) clear_history_confirmation: bool,
    pending_scoped_search: Option<PendingScopedSearch>,
    generation: u64,
    active: Option<ActiveSearch>,
    sender: mpsc::Sender<SearchCompletion>,
    receiver: mpsc::Receiver<SearchCompletion>,
}

impl SearchState {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            open: false,
            is_global: false,
            in_contents: false,
            regex: false,
            filters: SearchFilterState::default(),
            input: TextEdit::new(""),
            loading: false,
            results: Vec::new(),
            error: None,
            submitted_query: None,
            list_version: 0,
            history_open: false,
            history_cursor: None,
            save_prompt_open: false,
            save_name: TextEdit::new(""),
            save_error: None,
            clear_history_confirmation: false,
            pending_scoped_search: None,
            generation: 0,
            active: None,
            sender,
            receiver,
        }
    }

    pub(crate) fn open(&mut self) {
        self.open = true;
    }

    pub(crate) fn input_changed(&mut self) {
        self.history_cursor = None;
        self.invalidate();
    }

    pub(crate) fn clear(&mut self) {
        self.input.text.clear();
        self.history_cursor = None;
        self.invalidate();
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.history_open = false;
        self.history_cursor = None;
        self.save_prompt_open = false;
        self.save_name.text.clear();
        self.save_error = None;
        self.clear_history_confirmation = false;
        self.in_contents = false;
        self.regex = false;
        self.filters.clear_all();
        self.clear();
    }

    pub(crate) fn submit(&mut self, context: SearchContext, waker: Option<Waker>) {
        let SearchContext {
            paths,
            path,
            home_path,
            tab_id,
            include_hidden,
            global_content_search,
        } = context;
        self.cancel_active();
        self.generation = self.generation.wrapping_add(1);
        self.list_version = self.list_version.wrapping_add(1);
        let generation = self.generation;
        let operation_id = crate::shell_windows::next_operation_id("shell-search");
        let query = self.input.text.trim().to_string();
        self.pending_scoped_search = None;
        if self.is_global && !global_content_search {
            self.in_contents = false;
        }
        let is_global = self.is_global;
        let in_contents = self.in_contents;
        let regex = self.regex;
        let filters = self.filters.applied().clone();

        let filter_payload = match self.filters.checked_payload(regex) {
            Ok(payload) => payload,
            Err(error) => {
                self.pending_scoped_search = None;
                self.loading = false;
                self.results.clear();
                self.error = Some(error.to_owned());
                self.submitted_query = Some(query);
                self.active = None;
                return;
            }
        };

        self.open = true;
        self.loading = true;
        self.results.clear();
        self.error = None;
        self.submitted_query = Some(query.clone());
        self.active = Some(ActiveSearch {
            operation_id: operation_id.clone(),
            path: path.clone(),
            tab_id: tab_id.clone(),
            query: query.clone(),
            is_global,
            in_contents,
            regex,
            include_hidden,
            filters: filters.clone(),
        });

        let sender = self.sender.clone();
        tokio::spawn(async move {
            let id = Some(operation_id.clone());
            let hidden = Some(include_hidden);
            let result = match (is_global, in_contents) {
                (true, true) => {
                    // v3 global content search scans the Home tree directly; keep the
                    // scanner in core, but use the shell's resolved Home for fixtures.
                    search::search_files_content(
                        home_path,
                        query.clone(),
                        filter_payload.clone(),
                        id,
                        hidden,
                    )
                    .await
                }
                (true, false) => {
                    search::search_index(paths, query.clone(), id, filter_payload.clone(), hidden)
                        .await
                }
                (false, true) => {
                    search::search_files_content(
                        path.clone(),
                        query.clone(),
                        filter_payload.clone(),
                        id,
                        hidden,
                    )
                    .await
                }
                (false, false) => {
                    search::search_files(
                        path.clone(),
                        query.clone(),
                        filter_payload.clone(),
                        id,
                        hidden,
                    )
                    .await
                }
            };
            if let (Ok(()), Some(wake)) = (
                sender.send(SearchCompletion {
                    generation,
                    operation_id,
                    path,
                    tab_id,
                    query,
                    is_global,
                    in_contents,
                    regex,
                    include_hidden,
                    filters,
                    result,
                }),
                waker,
            ) {
                wake();
            }
        });
    }

    pub(crate) fn poll(
        &mut self,
        current_path: &str,
        current_tab_id: &str,
        include_hidden: bool,
    ) -> bool {
        let mut changed = false;
        let current_query = self.input.text.trim();
        if self.active.as_ref().is_some_and(|active| {
            !self.open
                || active.path != current_path
                || active.tab_id != current_tab_id
                || active.query != current_query
                || active.is_global != self.is_global
                || active.in_contents != self.in_contents
                || active.regex != self.regex
                || active.include_hidden != include_hidden
                || active.filters != *self.filters.applied()
        }) {
            self.invalidate();
            changed = true;
        }
        while let Ok(completion) = self.receiver.try_recv() {
            let matches_active = self.active.as_ref().is_some_and(|active| {
                active.operation_id == completion.operation_id
                    && active.path == completion.path
                    && active.tab_id == completion.tab_id
                    && active.query == completion.query
                    && active.is_global == completion.is_global
                    && active.in_contents == completion.in_contents
                    && active.regex == completion.regex
                    && active.include_hidden == completion.include_hidden
                    && active.filters == completion.filters
            });
            let current_query = self.input.text.trim();
            if !matches_active
                || !self.open
                || completion.generation != self.generation
                || completion.path != current_path
                || completion.tab_id != current_tab_id
                || completion.query != current_query
                || completion.is_global != self.is_global
                || completion.in_contents != self.in_contents
                || completion.regex != self.regex
                || completion.include_hidden != include_hidden
                || completion.filters != *self.filters.applied()
            {
                continue;
            }

            self.active = None;
            self.loading = false;
            match completion.result {
                Ok(mut results) => {
                    if !completion.is_global {
                        results.retain(|result| result.path != current_path);
                    }
                    self.results = results;
                    self.error = None;
                }
                Err(error) => {
                    self.results.clear();
                    self.error = Some(error.to_string());
                }
            }
            self.list_version = self.list_version.wrapping_add(1);
            changed = true;
        }
        changed
    }

    pub(crate) fn invalidate(&mut self) {
        self.cancel_active();
        self.pending_scoped_search = None;
        self.generation = self.generation.wrapping_add(1);
        self.list_version = self.list_version.wrapping_add(1);
        self.loading = false;
        self.results.clear();
        self.error = None;
        self.submitted_query = None;
    }

    fn cancel_active(&mut self) {
        let Some(active) = self.active.take() else {
            return;
        };
        tokio::spawn(async move {
            let _ = search::cancel_search(active.operation_id).await;
        });
    }

    pub(crate) fn defer_until_listing(&mut self, path: String, tab_id: String) {
        self.cancel_active();
        self.generation = self.generation.wrapping_add(1);
        self.list_version = self.list_version.wrapping_add(1);
        self.open = true;
        self.loading = true;
        self.results.clear();
        self.error = None;
        self.submitted_query = Some(self.input.text.trim().to_owned());
        self.pending_scoped_search = Some(PendingScopedSearch { path, tab_id });
    }

    pub(crate) fn pending_scope_matches(&self, path: &str, tab_id: &str) -> bool {
        self.pending_scoped_search
            .as_ref()
            .is_some_and(|pending| pending.path == path && pending.tab_id == tab_id)
    }

    pub(crate) fn take_pending_scope(&mut self) -> Option<PendingScopedSearch> {
        self.pending_scoped_search.take()
    }

    pub(crate) fn set_scope_error(&mut self, message: String) {
        self.set_error(message);
    }

    pub(crate) fn set_error(&mut self, message: String) {
        self.cancel_active();
        self.pending_scoped_search = None;
        self.open = true;
        self.loading = false;
        self.results.clear();
        self.error = Some(message);
        self.submitted_query = Some(self.input.text.trim().to_owned());
        self.list_version = self.list_version.wrapping_add(1);
    }
}

pub(crate) fn sorted_saved_searches(searches: &[SavedSearch]) -> Vec<SavedSearch> {
    let mut entries = searches.iter().enumerate().collect::<Vec<_>>();
    entries.sort_by(|(left_index, left), (right_index, right)| {
        let left_time = saved_search_timestamp(left);
        let right_time = saved_search_timestamp(right);
        let timestamp_order = match (left_time, right_time) {
            (Some(left), Some(right)) => right.cmp(&left),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        };
        timestamp_order
            .then_with(|| {
                right
                    .use_count
                    .unwrap_or(0)
                    .cmp(&left.use_count.unwrap_or(0))
            })
            .then_with(|| saved_search_key(&left.name).cmp(&saved_search_key(&right.name)))
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left_index.cmp(right_index))
    });
    let mut seen = HashSet::new();
    entries
        .into_iter()
        .filter(|(_, entry)| seen.insert(saved_search_key(&entry.name)))
        .map(|(_, entry)| entry.clone())
        .collect()
}

pub(crate) fn saved_search_key(name: &str) -> String {
    name.trim().to_lowercase()
}

pub(crate) fn timestamp_now() -> String {
    Timestamp::now().to_string()
}

pub(crate) fn truncate_utf16(value: &str, max_units: usize) -> String {
    let mut units = 0usize;
    let mut end = 0usize;
    for (index, character) in value.char_indices() {
        let next_units = units + character.len_utf16();
        if next_units > max_units {
            break;
        }
        units = next_units;
        end = index + character.len_utf8();
    }
    value[..end].to_owned()
}

pub(crate) fn add_search_history(settings: &mut Settings, query: &str) -> bool {
    let query = query.trim();
    if !settings.enable_search_history || query.is_empty() {
        return false;
    }
    let before = settings.search_history.clone();
    settings.search_history.retain(|entry| entry != query);
    settings.search_history.insert(0, query.to_owned());
    let configured_limit = if settings.max_search_history_items == 0 {
        5
    } else {
        settings.max_search_history_items
    };
    let limit = configured_limit.clamp(1, 20) as usize;
    settings.search_history.truncate(limit);
    settings.search_history != before
}

fn saved_search_timestamp(search: &SavedSearch) -> Option<Timestamp> {
    search
        .last_used_at
        .as_deref()
        .or(search.created_at.as_deref())?
        .parse()
        .ok()
}
