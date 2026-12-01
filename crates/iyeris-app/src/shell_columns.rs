//! Native Column View state and Rune rendering.
//!
//! Failure modes covered by the pre-code Rune fixtures:
//! - an ancestor listing from an old tab/path overwrites the current columns;
//! - parent and child folders show fabricated, stale, hidden, or unsorted entries;
//! - pointer and keyboard traversal enter a different folder than the visible selection;
//! - selection disappears when switching views or navigating back across columns;
//! - columns or selected rows cannot be reached at narrow and standard window widths;
//! - unreadable and empty folders are indistinguishable, or a fixture file is changed.

use std::borrow::Cow;
use std::path::Path;

use iyeris_core::directory::FileItem;
use iyeris_core::settings_v4::ActivePane;
use rune::tok::{Theme, type_};
use rune::{El, GrowthSpec, ScrollSpec, Tx, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_chrome;
use crate::shell_view::file_drop;

const COLUMN_WIDTH: f32 = 220.0;

#[derive(Clone, Debug)]
pub(crate) struct ColumnEntry {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) is_directory: bool,
    pub(crate) is_symlink: bool,
    pub(crate) is_broken_symlink: bool,
    pub(crate) is_app_bundle: bool,
    pub(crate) size: u64,
    pub(crate) modified: f64,
    pub(crate) kind: String,
}

impl From<&FileItem> for ColumnEntry {
    fn from(item: &FileItem) -> Self {
        Self {
            name: item.name.clone(),
            path: item.path.clone(),
            is_directory: item.is_directory,
            is_symlink: item.is_symlink,
            is_broken_symlink: item.is_broken_symlink,
            is_app_bundle: item.is_app_bundle,
            size: item.size,
            modified: item.modified,
            kind: if item.is_app_bundle || item.is_desktop_entry {
                "Application".to_owned()
            } else if item.is_shortcut {
                "Shortcut".to_owned()
            } else if item.is_directory {
                "Folder".to_owned()
            } else if item.extension.is_empty() {
                "File".to_owned()
            } else {
                format!("{} file", item.extension.to_ascii_uppercase())
            },
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ColumnPane {
    pub(crate) path: String,
    pub(crate) entries: Vec<ColumnEntry>,
    pub(crate) selected_path: Option<String>,
    pub(crate) expanded_path: Option<String>,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
}

impl ColumnPane {
    fn loading(path: String) -> Self {
        Self {
            path,
            entries: Vec::new(),
            selected_path: None,
            expanded_path: None,
            loading: true,
            error: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ColumnViewState {
    pub(crate) panes: Vec<ColumnPane>,
    active_pane: usize,
    generation: u64,
    version: u64,
    pending_selection: Option<(String, String)>,
    scroll_reveal: Option<String>,
}

pub(crate) enum RightAction {
    Enter { pane_index: usize, path: String },
    FocusChild,
    None,
}

impl ColumnViewState {
    /// Rebuild the visible path chain and seed the last pane from the active listing.
    /// Returns all ancestor folders that need independent listings.
    pub(crate) fn reset(
        &mut self,
        path: &str,
        current_items: &[FileItem],
        selected_path: Option<&str>,
        minimum_root: Option<&str>,
    ) -> Vec<String> {
        self.generation = self.generation.wrapping_add(1);
        self.pending_selection = None;
        self.scroll_reveal = None;
        self.panes.clear();

        let mut paths = Path::new(path)
            .ancestors()
            .map(|ancestor| ancestor.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        paths.reverse();
        if paths
            .last()
            .is_none_or(|last| Path::new(last) != Path::new(path))
        {
            paths.push(path.to_owned());
        }
        if let Some(root) = minimum_root {
            let root = Path::new(root);
            if let Some(root_index) = paths
                .iter()
                .position(|candidate| Path::new(candidate) == root)
            {
                paths.drain(..root_index);
            } else {
                paths.clear();
                paths.push(path.to_owned());
            }
        }
        paths.dedup();

        for pane_path in &paths {
            self.panes.push(ColumnPane::loading(pane_path.clone()));
        }
        if let Some(last) = self.panes.len().checked_sub(1) {
            self.panes[last].entries = current_items.iter().map(ColumnEntry::from).collect();
            self.panes[last].loading = false;
            self.panes[last].selected_path = selected_path.map(str::to_owned).filter(|selected| {
                self.panes[last]
                    .entries
                    .iter()
                    .any(|entry| entry.path == *selected)
            });
        }
        for index in 0..self.panes.len().saturating_sub(1) {
            let child_path = self.panes[index + 1].path.clone();
            self.panes[index].selected_path = Some(child_path.clone());
            self.panes[index].expanded_path = Some(child_path);
        }
        self.active_pane = self.panes.len().saturating_sub(1);
        self.version = self.version.wrapping_add(1);
        if !self.panes.is_empty() {
            self.scroll_reveal = Some(self.pane_key(self.active_pane));
        }
        self.ancestor_paths()
    }

    pub(crate) fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.panes.clear();
        self.active_pane = 0;
        self.pending_selection = None;
        self.scroll_reveal = None;
        self.version = self.version.wrapping_add(1);
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    pub(crate) fn ancestor_paths(&self) -> Vec<String> {
        self.panes
            .iter()
            .take(self.panes.len().saturating_sub(1))
            .map(|pane| pane.path.clone())
            .collect()
    }

    pub(crate) fn set_entries(&mut self, path: &str, items: &[FileItem]) -> bool {
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.path == path) else {
            return false;
        };
        pane.entries = items.iter().map(ColumnEntry::from).collect();
        pane.loading = false;
        pane.error = None;
        if pane
            .selected_path
            .as_ref()
            .is_some_and(|selected| !pane.entries.iter().any(|entry| &entry.path == selected))
        {
            pane.selected_path = None;
        }
        if pane
            .expanded_path
            .as_ref()
            .is_some_and(|expanded| !pane.entries.iter().any(|entry| &entry.path == expanded))
        {
            pane.expanded_path = None;
        }
        self.version = self.version.wrapping_add(1);
        true
    }

    pub(crate) fn set_error(&mut self, path: &str, error: String) -> bool {
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.path == path) else {
            return false;
        };
        pane.loading = false;
        pane.error = Some(error);
        pane.entries.clear();
        self.version = self.version.wrapping_add(1);
        true
    }

    pub(crate) fn mark_loading(&mut self, path: &str) {
        if let Some(pane) = self.panes.iter_mut().find(|pane| pane.path == path) {
            pane.loading = true;
            pane.error = None;
            pane.entries.clear();
            self.version = self.version.wrapping_add(1);
        }
    }

    pub(crate) fn contains_path(&self, path: &str) -> bool {
        self.panes.iter().any(|pane| pane.path == path)
    }

    pub(crate) fn active_path(&self) -> Option<&str> {
        self.panes
            .get(self.active_pane)
            .map(|pane| pane.path.as_str())
    }

    pub(crate) fn active_pane_index(&self) -> usize {
        self.active_pane
    }

    pub(crate) fn pending_selection_for(&mut self, path: &str) -> Option<String> {
        if self
            .pending_selection
            .as_ref()
            .is_some_and(|(parent, _)| parent == path)
        {
            self.pending_selection.take().map(|(_, selected)| selected)
        } else {
            None
        }
    }

    pub(crate) fn set_pending_selection(&mut self, parent: String, selected: String) {
        self.pending_selection = Some((parent, selected));
    }

    pub(crate) fn select_entry(&mut self, pane_index: usize, path: &str) -> Option<String> {
        let pane = self.panes.get_mut(pane_index)?;
        if !pane.entries.iter().any(|entry| entry.path == path) {
            return None;
        }
        pane.selected_path = Some(path.to_owned());
        pane.expanded_path = None;
        self.panes.truncate(pane_index + 1);
        self.active_pane = pane_index;
        let parent = self.panes[pane_index].path.clone();
        self.version = self.version.wrapping_add(1);
        Some(parent)
    }

    pub(crate) fn enter_child(&mut self, pane_index: usize, path: &str) -> bool {
        if pane_index >= self.panes.len() {
            return false;
        }
        if !self.panes[pane_index]
            .entries
            .iter()
            .any(|entry| entry.path == path && entry.is_directory)
        {
            return false;
        }
        self.panes.truncate(pane_index + 1);
        self.panes[pane_index].selected_path = Some(path.to_owned());
        self.panes[pane_index].expanded_path = Some(path.to_owned());
        self.panes.push(ColumnPane::loading(path.to_owned()));
        self.active_pane = self.panes.len() - 1;
        self.pending_selection = None;
        self.version = self.version.wrapping_add(1);
        self.scroll_reveal = Some(self.pane_key(self.active_pane));
        true
    }

    pub(crate) fn activate_path(&mut self, path: &str) -> bool {
        let Some(index) = self.panes.iter().position(|pane| pane.path == path) else {
            return false;
        };
        self.active_pane = index;
        self.version = self.version.wrapping_add(1);
        self.scroll_reveal = Some(self.pane_key(index));
        true
    }

    pub(crate) fn move_vertical(&mut self, delta: isize) -> Option<ColumnEntry> {
        let index = self.active_pane;
        let pane = self.panes.get_mut(index)?;
        if pane.entries.is_empty() {
            return None;
        }
        let current = pane
            .selected_path
            .as_deref()
            .and_then(|path| pane.entries.iter().position(|entry| entry.path == path));
        let next = match current {
            None if delta < 0 => pane.entries.len() - 1,
            None => 0,
            Some(index) => {
                (index as isize + delta).rem_euclid(pane.entries.len() as isize) as usize
            }
        };
        let entry = pane.entries[next].clone();
        pane.selected_path = Some(entry.path.clone());
        pane.expanded_path = None;
        self.version = self.version.wrapping_add(1);
        self.scroll_reveal = Some(self.entry_key(index, next));
        Some(entry)
    }

    pub(crate) fn select_boundary(&mut self, last: bool) -> Option<ColumnEntry> {
        let index = self.active_pane;
        let pane = self.panes.get_mut(index)?;
        if pane.entries.is_empty() {
            return None;
        }
        let selected_index = if last { pane.entries.len() - 1 } else { 0 };
        let entry = pane.entries[selected_index].clone();
        pane.selected_path = Some(entry.path.clone());
        pane.expanded_path = None;
        self.version = self.version.wrapping_add(1);
        self.scroll_reveal = Some(self.entry_key(index, selected_index));
        Some(entry)
    }

    pub(crate) fn move_left(&mut self) -> bool {
        if self.active_pane == 0 || self.panes.is_empty() {
            return false;
        }
        self.active_pane -= 1;
        self.version = self.version.wrapping_add(1);
        self.scroll_reveal = Some(self.pane_key(self.active_pane));
        true
    }

    pub(crate) fn move_right(&mut self) -> RightAction {
        let Some(pane) = self.panes.get(self.active_pane) else {
            return RightAction::None;
        };
        let Some(selected_path) = pane.selected_path.as_deref() else {
            return RightAction::None;
        };
        let Some(entry) = pane
            .entries
            .iter()
            .find(|entry| entry.path == selected_path)
        else {
            return RightAction::None;
        };
        if !entry.is_directory {
            return RightAction::None;
        }
        if self
            .panes
            .get(self.active_pane + 1)
            .is_some_and(|child| child.path == entry.path)
        {
            self.active_pane += 1;
            self.version = self.version.wrapping_add(1);
            self.scroll_reveal = Some(self.pane_key(self.active_pane));
            return RightAction::FocusChild;
        }
        RightAction::Enter {
            pane_index: self.active_pane,
            path: entry.path.clone(),
        }
    }

    pub(crate) fn take_scroll_reveal(&mut self) -> Option<String> {
        self.scroll_reveal.take()
    }

    pub(crate) fn pane_key(&self, index: usize) -> String {
        format!("column-pane-{}", self.pane_role(index))
    }

    pub(crate) fn entry_key(&self, pane_index: usize, entry_index: usize) -> String {
        let Some(entry) = self
            .panes
            .get(pane_index)
            .and_then(|pane| pane.entries.get(entry_index))
        else {
            return "column-entry-missing".to_owned();
        };
        format!("column-entry-{}-{}", self.pane_role(pane_index), entry.name)
    }

    fn pane_role(&self, index: usize) -> String {
        if index + 1 == self.panes.len() {
            "current".to_owned()
        } else if index + 2 == self.panes.len() {
            "parent".to_owned()
        } else {
            format!("ancestor-{index}")
        }
    }
}

pub(crate) fn view(state: &BrowserState, theme: &Theme) -> El {
    let mut columns = row()
        .key("column-view")
        .role("list")
        .label("Column View")
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.bg)
        .scroll_x()
        .on_scroll_offset(state.hover_card_scroll_handler());
    for index in 0..state.column_view.panes.len() {
        columns = columns.child(pane(state, index, theme));
    }
    if state.column_view.panes.is_empty() {
        columns = columns.child(
            text("Open a folder to browse columns")
                .key("column-empty-view")
                .focusable(true)
                .font(type_::BODY)
                .color(theme.text_secondary),
        );
    }
    columns
}

fn pane(state: &BrowserState, pane_index: usize, theme: &Theme) -> El {
    let Some(column) = state.column_view.panes.get(pane_index) else {
        return el();
    };
    let pane_key = state.column_view.pane_key(pane_index);
    let role = state.column_view.pane_role(pane_index);
    let folder_name = Path::new(&column.path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| column.path.clone());
    let path_label = format!("{folder_name} · {}", column.path);
    let pane_path_snapshot = column.path.clone();
    let background_hovered =
        file_drop::target_hovered(state, ActivePane::Left, &pane_path_snapshot);
    let row_height = shell_chrome::row_height(state);
    let render_theme = *theme;
    let version = (
        state.list_version,
        state.column_view.version(),
        state.git_status_version(),
    );
    let mut entries = col()
        .key(format!("column-rows-{role}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(if background_hovered {
            theme.indicator.alpha(0.08)
        } else {
            theme.bg
        })
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_scroll_offset(state.hover_card_scroll_handler())
        .child(
            col()
                .key(format!("column-items-{role}"))
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows_version(version)
                .virtual_rows(
                    column.entries.len(),
                    row_height,
                    move |state: &BrowserState, index| {
                        Cow::Owned(state.column_view.entry_key(pane_index, index))
                    },
                    move |state: &BrowserState, index| {
                        entry_row(state, pane_index, index, &render_theme)
                    },
                ),
        );
    if column.loading {
        entries = entries.child(
            text("Loading folder…")
                .key(format!("column-loading-{role}"))
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    } else if let Some(error) = &column.error {
        entries = entries.child(
            text(error.clone())
                .key(format!("column-error-{role}"))
                .role("status")
                .label(error.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    } else if column.entries.is_empty() {
        entries = entries.child(
            text("Empty folder")
                .key(format!("column-empty-{role}"))
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    let entries = file_drop::background_target(
        entries,
        state,
        ActivePane::Left,
        pane_path_snapshot.clone(),
        pane_path_snapshot,
    );
    col()
        .key(pane_key)
        .role("list")
        .label(format!("Folder column {path_label}"))
        .w(COLUMN_WIDTH)
        .min_w(COLUMN_WIDTH)
        .max_w(COLUMN_WIDTH)
        .grow(0.0)
        .h_full()
        .min_h(0.0)
        .fill(theme.bg)
        .child(
            row()
                .key(format!("column-heading-{role}"))
                .w_full()
                .h(34.0)
                .px(12.0)
                .center_y()
                .fill(theme.card)
                .child(
                    text(path_label)
                        .font(type_::LABEL)
                        .color(theme.text_secondary)
                        .truncate(),
                ),
        )
        .child(entries)
}

fn entry_row(state: &BrowserState, pane_index: usize, entry_index: usize, theme: &Theme) -> El {
    let Some(pane) = state.column_view.panes.get(pane_index) else {
        return el();
    };
    let Some(entry) = pane.entries.get(entry_index) else {
        return el();
    };
    let path = entry.path.clone();
    let drag_path = entry.path.clone();
    let drop_path = entry.path.clone();
    let pane_path_snapshot = pane.path.clone();
    let drop_hovered = file_drop::target_hovered(state, ActivePane::Left, &entry.path);
    let open_path = entry.path.clone();
    let context_path = entry.path.clone();
    let is_directory = entry.is_directory;
    let is_symlink = entry.is_symlink;
    let selected = pane.selected_path.as_deref() == Some(entry.path.as_str());
    let expanded = pane.expanded_path.as_deref() == Some(entry.path.as_str());
    let column_role = state.column_view.pane_role(pane_index);
    let kind = if is_directory { "Folder" } else { "File" };
    let hover_kind = entry.kind.clone();
    let label = if is_directory {
        format!("{}, {kind}", entry.name)
    } else {
        format!(
            "{}, {kind}, {}",
            entry.name,
            crate::model::human_size(entry.size)
        )
    };
    let name = entry.name.clone();
    let key = state.column_view.entry_key(pane_index, entry_index);
    let checkbox_path = path.clone();
    let display_name = crate::shell::display_file_name(
        &entry.name,
        entry.is_directory,
        state.settings.show_file_extensions,
    );
    let mark = if is_directory {
        rune::icon(
            crate::shell_folder_icon_picker::folder_icon(
                &state.settings,
                &entry.path,
                !entry.is_broken_symlink && !entry.is_app_bundle,
            ),
            16.0,
        )
        .key(format!("folder-icon-entry-glyph-{key}"))
        .color(if selected || expanded {
            theme.knob
        } else {
            crate::shell_folder_icon_picker::folder_tint(
                &state.settings,
                theme,
                theme.text_secondary,
            )
        })
        .a11y_hidden()
    } else {
        text("▱")
            .font(type_::LABEL)
            .color(if selected || expanded {
                theme.knob
            } else {
                theme.text_secondary
            })
            .a11y_hidden()
    };
    let hover_target = crate::shell_view::hover_card::target(
        state,
        crate::shell_view::hover_card::HoverCardEntry {
            anchor_key: key.clone(),
            path: path.clone(),
            name: name.clone(),
            size: entry.size,
            modified: entry.modified,
            is_directory,
            kind: hover_kind,
            pane: ActivePane::Left,
            owner_path: pane_path_snapshot.clone(),
        },
    );
    let drag_anchor_key = key.clone();
    let status_badge = shell_chrome::git_status_badge(
        state,
        format!("git-status-column-{column_role}-entry-{}", entry.name),
        &entry.path,
        selected || expanded,
        theme,
    );
    let mut row = row()
        .key(key.clone())
        .role("option")
        .label(label)
        .focusable(true)
        .focus_selected(selected || expanded)
        .w_full()
        .h(shell_chrome::row_height(state))
        .px(12.0)
        .gap(8.0)
        .center_y()
        .fill(if drop_hovered {
            theme.indicator.alpha(0.42)
        } else if selected || expanded {
            theme.indicator
        } else {
            theme.bg
        })
        .on_press_tx(move |state: &mut BrowserState, _tx: &mut Tx| {
            state.clear_hover_card();
            state.select_column_entry(pane_index, path.clone(), is_directory);
        })
        .on_key(crate::shell::handle_file_entry_key)
        .on_secondary_press(move |state: &mut BrowserState, _, _| {
            state.clear_hover_card();
            state.show_context_menu_for_item(context_path.clone());
        })
        .on_double_press_tx(move |state: &mut BrowserState, _| {
            if !is_directory {
                state.open_item(open_path.clone(), false, is_symlink);
            }
        })
        .child(crate::shell_view::selection_checkbox(
            state,
            selected,
            format!("file-checkbox-{key}"),
            name.clone(),
            checkbox_path,
            ActivePane::Left,
            theme,
        ))
        .child(mark)
        .child(
            text(display_name.clone())
                .key(format!("column-name-{key}"))
                .label(display_name)
                .font(shell_chrome::body_style(state))
                .color(if selected || expanded {
                    theme.knob
                } else {
                    theme.text
                })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if let Some(badge) = status_badge {
        row = row.child(badge);
    }
    let row = row.child(if is_directory {
        text("›").font(type_::LABEL).color(if selected || expanded {
            theme.knob
        } else {
            theme.text_secondary
        })
    } else {
        el()
    });
    let row = crate::shell_view::hover_card::attach(row, hover_target);
    let row = file_drop::drag_source(row, ActivePane::Left, drag_path, drag_anchor_key);
    file_drop::entry_target(
        row,
        state,
        ActivePane::Left,
        pane_path_snapshot,
        drop_path,
        is_directory,
    )
}

pub(crate) fn scroll_reveal(state: &mut BrowserState, tx: &mut Tx) -> bool {
    let Some(key) = state.column_view.take_scroll_reveal() else {
        return false;
    };
    tx.scroll_into_view(key);
    true
}
