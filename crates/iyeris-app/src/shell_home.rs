//! Native Home route and its v4 Home settings.
//!
//! # Failure modes
//!
//! See `scripts/home-dashboard-cases.mjs`, written before this module. In short: the Home route
//! must stay distinct from the physical Home Folder, use only fixture paths in headless runs,
//! reject stale asynchronous results, navigate real entries through browser history, and preserve
//! Home settings independently from the legacy v3 settings file.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use iyeris_core::directory::{self, DriveInfo};
use iyeris_core::settings_v4::{HomeSettings, Settings};
use rune::tok::{self, Theme, type_};
use rune::{El, ScrollSpec, col, el, row, text};

use crate::shell::{BrowserState, SidebarLocation};
use crate::shell_chrome;
use crate::shell_chrome::{Glass, GlassExt};

pub(crate) const HOME_URI: &str = "iyeris://home";
static HOME_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-home-destination",
    view: 24.0,
    body: r#"<path d="M3 10 12 3l9 7M5.5 8.5v12h13v-12M9 20.5v-6h6v6" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static DESKTOP_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-desktop-destination",
    view: 24.0,
    body: r#"<rect x="3.5" y="4.5" width="17" height="12" rx="1" fill="none" stroke="currentColor" stroke-width="1.7"/><path d="M8 20h8M12 16.5V20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};
static DOCUMENTS_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-documents-destination",
    view: 24.0,
    body: r#"<path d="M6 3.5h8l4 4V20H6zM14 3.5V8h4M9 12h6M9 15.5h6" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static DOWNLOADS_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-downloads-destination",
    view: 24.0,
    body: r#"<path d="M12 3.5v11m0 0 4-4m-4 4-4-4M4 17v3h16v-3" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static PICTURES_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-pictures-destination",
    view: 24.0,
    body: r#"<rect x="3.5" y="4.5" width="17" height="15" rx="1" fill="none" stroke="currentColor" stroke-width="1.7"/><circle cx="16.5" cy="9" r="1.4" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="m4 16 5-5 4 4 3-3 4.5 4.5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static MUSIC_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-music-destination",
    view: 24.0,
    body: r#"<path d="M10 18V5l10-2v13M10 18a2.5 2 0 1 1-5 0 2.5 2 0 0 1 5 0Zm10-2a2.5 2 0 1 1-5 0 2.5 2 0 0 1 5 0Z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static VIDEOS_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-videos-destination",
    view: 24.0,
    body: r#"<rect x="3.5" y="5" width="17" height="14" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.7"/><path d="m10 9 5.5 3-5.5 3z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"/>"#,
};
static GENERIC_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-folder-destination",
    view: 24.0,
    body: r#"<path d="M3 6h6.2l2 2H21v11H3V6Z" fill="currentColor" fill-opacity=".08" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"/>"#,
};
static HOME_ROUTE_MARK: rune::Icon = rune::Icon {
    name: "iyeris-home-route-mark",
    view: 24.0,
    body: r#"<path d="M3 10 12 3l9 7M5.5 8.5v12h13v-12M9 20.5v-6h6v6" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static TRASH_DESTINATION_MARK: rune::Icon = rune::Icon {
    name: "iyeris-trash-destination-mark",
    view: 24.0,
    body: r#"<path d="M4 7h16M10 11v6m4-6v6M6.5 7l1 13h9l1-13M9 7V4h6v3" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
const QUICK_ACCESS_IDS: &[&str] = &[
    "userhome",
    "desktop",
    "documents",
    "downloads",
    "pictures",
    "music",
    "videos",
];
pub(crate) const QUICK_ACCESS_SETTING_IDS: &[&str] = &[
    "userhome",
    "desktop",
    "documents",
    "downloads",
    "pictures",
    "music",
    "videos",
    "browse",
    "trash",
];
pub(crate) const SIDEBAR_QUICK_ACCESS_SETTING_IDS: &[&str] = &[
    "userhome",
    "browse",
    "desktop",
    "documents",
    "downloads",
    "music",
    "videos",
    "trash",
];
const SECTION_IDS: &[&str] = &["quick-access", "recents", "bookmarks", "drives"];
const MAX_HOME_RECENTS: usize = 24;
static REORDER_MARK: rune::Icon = rune::Icon {
    name: "iyeris-reorder-handle",
    view: 20.0,
    body: r#"<circle cx="6" cy="5" r="1.4" fill="currentColor"/><circle cx="14" cy="5" r="1.4" fill="currentColor"/><circle cx="6" cy="10" r="1.4" fill="currentColor"/><circle cx="14" cy="10" r="1.4" fill="currentColor"/><circle cx="6" cy="15" r="1.4" fill="currentColor"/><circle cx="14" cy="15" r="1.4" fill="currentColor"/>"#,
};
static HOME_CUSTOMIZE_CLOSE_MARK: rune::Icon = rune::Icon {
    name: "iyeris-home-customization-close",
    view: 20.0,
    body: r#"<path d="m5 5 10 10M15 5 5 15" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
};

#[derive(Clone, Copy)]
enum HomeOrderList {
    Sections,
    QuickAccess,
    SidebarQuickAccess,
}

#[derive(Clone, Copy)]
enum OrderDirection {
    Up,
    Down,
}

impl OrderDirection {
    const fn delta(self) -> isize {
        match self {
            Self::Up => -1,
            Self::Down => 1,
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            Self::Up => "↑",
            Self::Down => "↓",
        }
    }
}

struct HomeOrderEntry<'a> {
    id: &'a str,
    label: &'a str,
    index: usize,
    item_count: usize,
    list: HomeOrderList,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeQuickAccessItem {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) visible: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct SidebarQuickAccessItem {
    pub(crate) id: String,
    pub(crate) label: &'static str,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeRecentItem {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) parent: String,
    pub(crate) modified: Option<f64>,
    pub(crate) is_pinned: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeBookmarkItem {
    pub(crate) path: String,
    pub(crate) label: String,
    pub(crate) location: String,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeDriveItem {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) mount_point: String,
    pub(crate) total_space: Option<u64>,
    pub(crate) available_space: Option<u64>,
    pub(crate) is_removable: bool,
    pub(crate) fs_type: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct HomeDashboard {
    pub(crate) quick_access: Vec<HomeQuickAccessItem>,
    pub(crate) recent_items: Vec<HomeRecentItem>,
    pub(crate) bookmarks: Vec<HomeBookmarkItem>,
    pub(crate) drives: Vec<HomeDriveItem>,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
}

impl HomeDashboard {
    pub(crate) fn loading() -> Self {
        Self {
            loading: true,
            ..Self::default()
        }
    }
}

pub(crate) fn is_home_path(path: &str) -> bool {
    path == HOME_URI
}

pub(crate) fn customization_defaults() -> HomeSettings {
    let mut settings = HomeSettings::default();
    // Pictures is a native-only optional destination; the v3 Home catalog did not expose it.
    settings
        .hidden_quick_access_items
        .push("pictures".to_owned());
    settings
}

pub(crate) fn sidebar_quick_access_items(state: &BrowserState) -> Vec<SidebarQuickAccessItem> {
    let hidden = state
        .home_settings
        .hidden_sidebar_quick_access_items
        .iter()
        .map(String::as_str)
        .collect::<HashSet<_>>();
    let order = normalized_order(
        &state.home_settings.sidebar_quick_access_order,
        SIDEBAR_QUICK_ACCESS_SETTING_IDS,
    );
    let mut items = vec![SidebarQuickAccessItem {
        id: "home".to_owned(),
        label: "Home",
    }];
    items.extend(
        order
            .into_iter()
            .filter(|id| !hidden.contains(id.as_str()))
            .filter_map(|id| {
                let label = sidebar_quick_access_label(&id)?;
                if matches!(id.as_str(), "browse" | "trash") {
                    return Some(SidebarQuickAccessItem { id, label });
                }
                let location = state.sidebar_tree.get(&format!("location-{id}"))?;
                Path::new(&location.path)
                    .is_absolute()
                    .then_some(SidebarQuickAccessItem { id, label })
            })
            .collect::<Vec<_>>(),
    );
    items
}

fn sidebar_quick_access_label(id: &str) -> Option<&'static str> {
    match id {
        "home" => Some("Home"),
        "userhome" => Some("Home Folder"),
        "browse" => Some("Browse"),
        "desktop" => Some("Desktop"),
        "documents" => Some("Documents"),
        "downloads" => Some("Downloads"),
        "music" => Some("Music"),
        "videos" => Some("Videos"),
        "trash" => Some("Trash"),
        _ => None,
    }
}

pub(crate) async fn load_dashboard(
    home_folder: String,
    locations: Vec<SidebarLocation>,
    settings: Settings,
    home_settings: HomeSettings,
    fixture_drives: bool,
    fixture_delay: bool,
) -> HomeDashboard {
    if fixture_delay {
        tokio::time::sleep(Duration::from_millis(650)).await;
    }
    let basic = tokio::task::spawn_blocking(move || {
        collect_filesystem_sections(&home_folder, &locations, &settings, &home_settings)
    })
    .await;
    let (mut dashboard, home_folder_for_drive) = match basic {
        Ok((dashboard, home_folder)) => (dashboard, home_folder),
        Err(error) => {
            return HomeDashboard {
                loading: false,
                error: Some(format!("Could not load Home items: {error}")),
                ..HomeDashboard::default()
            };
        }
    };

    match load_sidebar_drives(fixture_drives, home_folder_for_drive).await {
        Ok(drives) => dashboard.drives = drives,
        Err(error) => dashboard.error = Some(format!("Drive usage is unavailable: {error}")),
    }
    dashboard.loading = false;
    dashboard
}

pub(crate) async fn load_sidebar_drives(
    fixture_drives: bool,
    fixture_mount_point: String,
) -> Result<Vec<HomeDriveItem>, String> {
    if fixture_drives {
        return Ok(vec![HomeDriveItem {
            id: "fixture-volume".into(),
            name: "Fixture Volume".into(),
            mount_point: fixture_mount_point,
            total_space: Some(16 * 1024 * 1024 * 1024),
            available_space: Some(12 * 1024 * 1024 * 1024),
            is_removable: false,
            fs_type: "fixture".into(),
        }]);
    }
    directory::get_drive_info()
        .await
        .map(|drives| drives.into_iter().map(home_drive).collect())
        .map_err(|error| error.to_string())
}

fn collect_filesystem_sections(
    home_folder: &str,
    locations: &[SidebarLocation],
    settings: &Settings,
    home_settings: &HomeSettings,
) -> (HomeDashboard, String) {
    let mut location_by_id = std::collections::HashMap::new();
    if Path::new(home_folder).is_absolute() && Path::new(home_folder).is_dir() {
        location_by_id.insert(
            "userhome".to_owned(),
            ("Home Folder".to_owned(), home_folder.to_owned()),
        );
    }
    for location in locations {
        let Some(id) = location.key.strip_prefix("location-") else {
            continue;
        };
        if id == "home" || !QUICK_ACCESS_IDS.contains(&id) {
            continue;
        }
        if location.path == HOME_URI || !Path::new(&location.path).is_absolute() {
            continue;
        }
        location_by_id
            .entry(id.to_owned())
            .or_insert_with(|| (location.label.clone(), location.path.clone()));
    }

    let hidden = home_settings
        .hidden_quick_access_items
        .iter()
        .map(String::as_str)
        .collect::<HashSet<_>>();
    let order = normalized_order(&home_settings.quick_access_order, QUICK_ACCESS_IDS);
    let mut quick_access = Vec::new();
    for id in order {
        let Some((label, path)) = location_by_id.get(id.as_str()) else {
            continue;
        };
        if !Path::new(path).is_dir() {
            continue;
        }
        quick_access.push(HomeQuickAccessItem {
            id: id.clone(),
            label: label.clone(),
            path: path.clone(),
            visible: !hidden.contains(id.as_str()),
        });
    }

    let pinned_order = home_settings
        .pinned_recents
        .iter()
        .enumerate()
        .map(|(index, path)| (path.as_str(), index))
        .collect::<std::collections::HashMap<_, _>>();
    let mut seen_recents = HashSet::new();
    let mut recent_items = settings
        .recent_files
        .iter()
        .filter(|path| Path::new(path).is_absolute() && seen_recents.insert((*path).clone()))
        .filter_map(|path| {
            let file_path = Path::new(path);
            if !file_path.is_file() {
                return None;
            }
            let parent = file_path.parent()?.to_string_lossy().into_owned();
            let name = file_path.file_name()?.to_string_lossy().into_owned();
            let modified = file_path
                .metadata()
                .ok()
                .and_then(|metadata| metadata.modified().ok())
                .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs_f64());
            Some(HomeRecentItem {
                path: path.clone(),
                name,
                parent,
                modified,
                is_pinned: pinned_order.contains_key(path.as_str()),
            })
        })
        .collect::<Vec<_>>();
    recent_items.sort_by_key(|item| {
        pinned_order
            .get(item.path.as_str())
            .copied()
            .map(|index| (0usize, index))
            .unwrap_or((
                1,
                settings
                    .recent_files
                    .iter()
                    .position(|path| path == &item.path)
                    .unwrap_or(usize::MAX),
            ))
    });
    recent_items.truncate(MAX_HOME_RECENTS);

    let mut seen_bookmarks = HashSet::new();
    let mut bookmarks = settings
        .bookmarks
        .iter()
        .filter(|path| {
            Path::new(path).is_absolute()
                && seen_bookmarks.insert((*path).clone())
                && Path::new(path).is_dir()
        })
        .map(|path| {
            let label = Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| path.clone());
            HomeBookmarkItem {
                path: path.clone(),
                label,
                location: String::new(),
            }
        })
        .collect::<Vec<_>>();
    let parent_components = bookmarks
        .iter()
        .map(|bookmark| path_parent_components(&bookmark.path))
        .collect::<Vec<_>>();
    let mut indexes_by_label = HashMap::<String, Vec<usize>>::new();
    for (index, bookmark) in bookmarks.iter().enumerate() {
        indexes_by_label
            .entry(bookmark.label.clone())
            .or_default()
            .push(index);
    }
    for indexes in indexes_by_label.values() {
        let mut suffix_counts = HashMap::<String, usize>::new();
        for index in indexes {
            let components = &parent_components[*index];
            for suffix_len in 1..=components.len() {
                let suffix = components[components.len() - suffix_len..].join("/");
                *suffix_counts.entry(suffix).or_default() += 1;
            }
        }
        for index in indexes {
            let components = &parent_components[*index];
            let location = (1..=components.len())
                .map(|suffix_len| components[components.len() - suffix_len..].join("/"))
                .find(|suffix| suffix_counts.get(suffix) == Some(&1))
                .or_else(|| {
                    Path::new(&bookmarks[*index].path)
                        .parent()
                        .map(|parent| parent.to_string_lossy().into_owned())
                })
                .filter(|location| !location.is_empty())
                .unwrap_or_else(|| bookmarks[*index].path.clone());
            bookmarks[*index].location = location;
        }
    }

    (
        HomeDashboard {
            quick_access,
            recent_items,
            bookmarks,
            loading: false,
            ..HomeDashboard::default()
        },
        home_folder.to_owned(),
    )
}

fn normalized_order(order: &[String], known: &[&str]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for id in order {
        if known.contains(&id.as_str()) && seen.insert(id.as_str()) {
            result.push(id.clone());
        }
    }
    for id in known {
        if seen.insert(*id) {
            result.push((*id).to_owned());
        }
    }
    result
}

fn home_drive(drive: DriveInfo) -> HomeDriveItem {
    let total_space = (drive.total_space > 0).then_some(drive.total_space);
    let available_space = total_space
        .filter(|total| drive.available_space <= *total)
        .map(|_| drive.available_space);
    HomeDriveItem {
        id: drive.mount_point.clone(),
        name: drive.name,
        mount_point: drive.mount_point,
        total_space,
        available_space,
        is_removable: drive.is_removable,
        fs_type: drive.fs_type,
    }
}

pub(crate) fn move_value(order: &mut Vec<String>, known: &[&str], id: &str, delta: isize) -> bool {
    let mut normalized = normalized_order(order, known);
    let Some(index) = normalized.iter().position(|value| value == id) else {
        return false;
    };
    let target = index
        .saturating_add_signed(delta)
        .min(normalized.len().saturating_sub(1));
    if target == index {
        return false;
    }
    let value = normalized.remove(index);
    normalized.insert(target, value);
    *order = normalized;
    true
}

pub(crate) fn view(state: &BrowserState, theme: &Theme) -> El {
    let customize_action = if state.home_customize_open {
        el().key("home-customize-close")
            .role("button")
            .label("Close Home customization")
            .focusable(true)
            .h(32.0)
            .w(32.0)
            .center()
            .radius(tok::radius::MD)
            .fill(theme.control_off)
            .on_press_tx(|state: &mut BrowserState, tx: &mut rune::Tx| {
                state.request_home_customize_close(tx)
            })
            .child(rune::icon(&HOME_CUSTOMIZE_CLOSE_MARK, 16.0).a11y_hidden())
    } else {
        el().key("home-customize-open")
            .role("button")
            .label("Customize Home")
            .focusable(true)
            .h(32.0)
            .px(12.0)
            .center()
            .radius(tok::radius::MD)
            .fill(theme.control_off)
            .on_press_tx(|state: &mut BrowserState, tx: &mut rune::Tx| {
                state.toggle_home_customize(tx)
            })
            .child(
                text("Customize")
                    .font(shell_chrome::small_style(state))
                    .color(theme.text),
            )
    };
    let heading = row()
        .key("home-heading")
        .w_full()
        .h(44.0)
        .center_y()
        .gap(10.0)
        .child(
            text("Home")
                .font(shell_chrome::label_style(state, type_::TITLE))
                .color(theme.text),
        )
        .child(el().grow(1.0))
        .child(customize_action);

    let mut content = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(14.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if state.home_customize_open {
        content = content.key("home-customize-sections");
    } else {
        content = content
            .key("home-sections")
            .on_scroll_offset(state.home_scroll_offset_handler());
    }
    if state.home_customize_open {
        content = content.child(customization_panel(state, theme));
    }
    if state.home_dashboard.loading {
        content = content.child(
            text("Loading Home…")
                .key("home-loading")
                .role("status")
                .label("Loading Home items")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        );
    } else if let Some(error) = &state.home_dashboard.error {
        content = content.child(
            text(error.clone())
                .key("home-error")
                .role("status")
                .label(error.clone())
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        );
    }

    for section in normalized_order(&state.home_settings.section_order, SECTION_IDS) {
        match section.as_str() {
            "quick-access" if state.home_settings.show_quick_access => {
                content = content.child(quick_access_section(state, theme));
            }
            "recents" if state.home_settings.show_recents => {
                content = content.child(recents_section(state, theme));
            }
            "bookmarks" if state.home_settings.show_bookmarks => {
                content = content.child(bookmarks_section(state, theme));
            }
            "drives" if state.home_settings.show_drives => {
                content = content.child(drives_section(state, theme));
            }
            _ => {}
        }
    }

    let actions = if state.home_customize_open {
        customization_actions(state, theme)
    } else {
        el()
    };

    col()
        .key("home-dashboard")
        .role("main")
        .label("Home dashboard")
        .focusable(true)
        .w_full()
        .h_full()
        .px(18.0)
        .py(14.0)
        .gap(12.0)
        .child(heading)
        .child(actions)
        .child(content)
}

pub(crate) fn discard_confirmation(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.home_customize_discard_open {
        return None;
    }

    let dialog = col()
        .key("home-customize-discard-prompt")
        .role("alertdialog")
        .label("Discard unsaved Home customization?")
        .focus_group()
        .w_full()
        .max_w(440.0)
        .px(18.0)
        .py(16.0)
        .gap(12.0)
        .glass(state, theme.card, Glass::Modal)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .modal_tx(true, |state: &mut BrowserState, tx: &mut rune::Tx| {
            state.keep_home_customize_editing(tx);
        })
        .child(
            text("Discard unsaved changes?")
                .role("heading")
                .label("Discard unsaved changes?")
                .font(type_::TITLE)
                .color(theme.text),
        )
        .child(
            text("Your Home and Sidebar changes have not been saved.")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(discard_button(
                    "home-customize-discard-keep",
                    "Keep Editing",
                    theme,
                    true,
                    |state, tx| state.keep_home_customize_editing(tx),
                ))
                .child(discard_button(
                    "home-customize-discard-confirm",
                    "Discard Changes",
                    theme,
                    false,
                    |state, tx| state.discard_home_customize_changes(tx),
                )),
        );

    Some(
        row()
            .key("home-customize-discard-overlay")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .px(12.0)
            .py(12.0)
            .center()
            .fill(theme.bg.alpha(0.72))
            .child(dialog),
    )
}

fn discard_button(
    key: &'static str,
    label: &'static str,
    theme: &Theme,
    autofocus: bool,
    action: impl Fn(&mut BrowserState, &mut rune::Tx) + 'static,
) -> El {
    let mut button = el()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(36.0)
        .grow(1.0)
        .px(12.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut rune::Tx| action(state, tx))
        .child(text(label).font(type_::LABEL).color(theme.text));
    if autofocus {
        button = button.autofocus();
    }
    button
}

fn quick_access_section(state: &BrowserState, theme: &Theme) -> El {
    let mut cards = row()
        .key("home-quick-access-cards")
        .w_full()
        .flex_wrap()
        .gap(12.0);
    let visible = state
        .home_dashboard
        .quick_access
        .iter()
        .filter(|item| item.visible)
        .collect::<Vec<_>>();
    if visible.is_empty() {
        cards = cards.child(empty_section(
            state,
            "home-quick-access-empty",
            "No quick access folders",
            theme,
        ));
    } else {
        let larger_text = state.settings.large_text
            || matches!(
                state.settings.ui_density,
                iyeris_core::settings_v4::UiDensity::Larger
            );
        let compact = state.home_settings.compact_cards;
        let card_height = match (compact, larger_text) {
            (true, true) => 76.0,
            (true, false) => 56.0,
            (false, true) => 88.0,
            (false, false) => 68.0,
        };
        let icon_size = if larger_text { 24.0 } else { 22.0 };
        for item in visible {
            let path = item.path.clone();
            cards = cards.child(
                el().key(format!("home-quick-access-{}", item.id))
                    .role("button")
                    .label(format!("Open {} folder", item.label))
                    .focusable(true)
                    .h(card_height)
                    .grow(1.0)
                    .min_w(180.0)
                    .px(12.0)
                    .py(8.0)
                    .radius(tok::radius::MD)
                    .center_y()
                    .fill(theme.card)
                    .border(1.0, theme.card_border)
                    .on_press(move |state: &mut BrowserState| state.navigate(path.clone()))
                    .child(
                        row()
                            .w_full()
                            .min_w(0.0)
                            .gap(10.0)
                            .center_y()
                            .child(
                                rune::icon(quick_access_mark(&item.id), icon_size)
                                    .key(format!("home-quick-access-icon-{}", item.id))
                                    .color(theme.indicator)
                                    .a11y_hidden(),
                            )
                            .child(
                                text(item.label.clone())
                                    .key(format!("home-quick-access-label-{}", item.id))
                                    .role("text")
                                    .label(item.label.clone())
                                    .font(shell_chrome::body_style(state))
                                    .color(theme.text)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .max_lines(2)
                                    .wrap(),
                            ),
                    ),
            );
        }
    }
    section(state, "home-quick-access", "Quick Access", cards, theme)
}

pub(crate) fn quick_access_mark(id: &str) -> &'static rune::Icon {
    match id {
        "home" => &HOME_ROUTE_MARK,
        "userhome" => &HOME_DESTINATION_MARK,
        "desktop" => &DESKTOP_DESTINATION_MARK,
        "documents" => &DOCUMENTS_DESTINATION_MARK,
        "downloads" => &DOWNLOADS_DESTINATION_MARK,
        "pictures" => &PICTURES_DESTINATION_MARK,
        "music" => &MUSIC_DESTINATION_MARK,
        "videos" => &VIDEOS_DESTINATION_MARK,
        "trash" => &TRASH_DESTINATION_MARK,
        _ => &GENERIC_DESTINATION_MARK,
    }
}

fn recents_section(state: &BrowserState, theme: &Theme) -> El {
    let mut entries = col().key("home-recent-items").w_full().gap(4.0);
    if state.home_dashboard.recent_items.is_empty() {
        entries = entries.child(empty_section(
            state,
            "home-recents-empty",
            "No recent files",
            theme,
        ));
    } else {
        for (index, item) in state.home_dashboard.recent_items.iter().enumerate() {
            let recent_path = item.path.clone();
            let pin_path = item.path.clone();
            let timestamp = item
                .modified
                .map(format_timestamp)
                .unwrap_or_else(|| "Recent file".to_owned());
            entries = entries.child(
                row()
                    .key(format!("home-recent-row-{index}"))
                    .w_full()
                    .h(42.0)
                    .gap(6.0)
                    .child(
                        el().key(format!("home-recent-{index}"))
                            .role("button")
                            .label(format!("Open recent file {} in its folder", item.name))
                            .focusable(true)
                            .grow(1.0)
                            .min_w(0.0)
                            .h_full()
                            .px(9.0)
                            .radius(tok::radius::SM)
                            .center_y()
                            .fill(theme.card)
                            .on_press(move |state: &mut BrowserState| {
                                state.navigate_recent_file(recent_path.clone())
                            })
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .gap(8.0)
                                    .child(
                                        col()
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .gap(2.0)
                                            .child(
                                                text(item.name.clone())
                                                    .font(shell_chrome::body_style(state))
                                                    .color(theme.text)
                                                    .truncate(),
                                            )
                                            .child(
                                                text(format!(
                                                    "{} · {timestamp}",
                                                    path_leaf(&item.parent)
                                                ))
                                                .font(shell_chrome::small_style(state))
                                                .color(theme.text_secondary)
                                                .truncate(),
                                            ),
                                    )
                                    .child(if item.is_pinned {
                                        text("Pinned")
                                            .font(shell_chrome::small_style(state))
                                            .color(theme.text_secondary)
                                    } else {
                                        text("")
                                            .font(shell_chrome::small_style(state))
                                            .color(theme.text_secondary)
                                    }),
                            ),
                    )
                    .child(
                        el().key(format!("home-recent-pin-{index}"))
                            .role("button")
                            .label(if item.is_pinned {
                                format!("Unpin {} from Home", item.name)
                            } else {
                                format!("Pin {} to Home", item.name)
                            })
                            .focusable(true)
                            .checked(item.is_pinned)
                            .size(42.0, 42.0)
                            .center()
                            .radius(tok::radius::SM)
                            .fill(theme.control_off)
                            .on_press(move |state: &mut BrowserState| {
                                state.toggle_home_recent_pin(&pin_path)
                            })
                            .child(
                                text(if item.is_pinned { "★" } else { "☆" })
                                    .font(shell_chrome::small_style(state))
                                    .color(theme.text),
                            ),
                    ),
            );
        }
    }
    section(state, "home-recents", "Recent Items", entries, theme)
}

fn bookmarks_section(state: &BrowserState, theme: &Theme) -> El {
    let mut entries = row()
        .key("home-bookmark-items")
        .w_full()
        .gap(8.0)
        .scroll_x();
    if state.home_dashboard.bookmarks.is_empty() {
        entries = entries.child(empty_section(
            state,
            "home-bookmarks-empty",
            "No bookmarked folders",
            theme,
        ));
    } else {
        for (index, bookmark) in state.home_dashboard.bookmarks.iter().enumerate() {
            let path = bookmark.path.clone();
            entries = entries.child(
                el().key(format!("home-bookmark-{index}"))
                    .role("button")
                    .label(format!(
                        "Open bookmarked folder {} at {}",
                        bookmark.label, bookmark.path
                    ))
                    .description(format!("Full path: {}", bookmark.path))
                    .focusable(true)
                    .h(if state.home_settings.compact_cards {
                        54.0
                    } else {
                        66.0
                    })
                    .min_w(148.0)
                    .px(10.0)
                    .radius(tok::radius::MD)
                    .center_y()
                    .fill(theme.card)
                    .border(1.0, theme.card_border)
                    .on_press(move |state: &mut BrowserState| state.navigate_bookmark(path.clone()))
                    .child(
                        col()
                            .w_full()
                            .gap(2.0)
                            .child(
                                text(bookmark.label.clone())
                                    .key(format!("home-bookmark-title-{index}"))
                                    .role("text")
                                    .label(bookmark.label.clone())
                                    .font(shell_chrome::body_style(state))
                                    .color(theme.text),
                            )
                            .child(
                                text(format!("in {}", bookmark.location))
                                    .key(format!("home-bookmark-location-{index}"))
                                    .role("text")
                                    .label(format!("in {}", bookmark.location))
                                    .font(shell_chrome::small_style(state))
                                    .color(theme.text_secondary)
                                    .truncate(),
                            ),
                    ),
            );
        }
    }
    section(state, "home-bookmarks", "Bookmarks", entries, theme)
}

fn drives_section(state: &BrowserState, theme: &Theme) -> El {
    let mut entries = row().key("home-drive-items").w_full().gap(8.0).scroll_x();
    if state.home_dashboard.drives.is_empty() {
        entries = entries.child(empty_section(
            state,
            "home-drives-empty",
            "No drives are available",
            theme,
        ));
    } else {
        for (index, drive) in state.home_dashboard.drives.iter().enumerate() {
            let mount_point = drive.mount_point.clone();
            let mut details = col().w_full().gap(3.0);
            details = details.child(
                text(drive.name.clone())
                    .font(shell_chrome::body_style(state))
                    .color(theme.text),
            );
            if state.home_settings.show_disk_usage {
                if let (Some(total), Some(available)) = (drive.total_space, drive.available_space) {
                    let usage = format!(
                        "{} free of {}",
                        format_bytes(available),
                        format_bytes(total)
                    );
                    details = details.child(
                        text(usage.clone())
                            .key(format!("home-drive-usage-{index}"))
                            .role("label")
                            .label(usage)
                            .font(shell_chrome::small_style(state))
                            .color(theme.text_secondary),
                    );
                    details = details.child(
                        text(format!(
                            "{} used",
                            format_bytes(total.saturating_sub(available))
                        ))
                        .font(shell_chrome::small_style(state))
                        .color(theme.text_secondary),
                    );
                } else {
                    details = details.child(
                        text("Usage unavailable")
                            .key(format!("home-drive-usage-{index}"))
                            .role("label")
                            .label("Usage unavailable")
                            .font(shell_chrome::small_style(state))
                            .color(theme.text_secondary),
                    );
                }
            }
            entries = entries.child(
                el().key(format!("home-drive-{index}"))
                    .role("button")
                    .label(format!("Open drive {}", drive.name))
                    .focusable(true)
                    .h(if state.home_settings.compact_cards {
                        66.0
                    } else {
                        82.0
                    })
                    .min_w(180.0)
                    .px(11.0)
                    .radius(tok::radius::MD)
                    .center_y()
                    .fill(theme.card)
                    .border(1.0, theme.card_border)
                    .on_press(move |state: &mut BrowserState| state.navigate(mount_point.clone()))
                    .child(
                        col().w_full().gap(3.0).child(details).child(
                            text(if drive.is_removable {
                                format!("Removable · {}", drive.fs_type)
                            } else {
                                format!("{} · {}", drive.id, drive.fs_type)
                            })
                            .font(shell_chrome::small_style(state))
                            .color(theme.text_secondary)
                            .truncate(),
                        ),
                    ),
            );
        }
    }
    section(state, "home-drives", "Drives", entries, theme)
}

fn section(state: &BrowserState, id: &str, label: &str, children: El, theme: &Theme) -> El {
    col()
        .key(id)
        .role("region")
        .label(label)
        .w_full()
        .gap(7.0)
        .child(
            text(label.to_owned())
                .key(format!("{id}-heading"))
                .font(shell_chrome::label_style(state, type_::BODY))
                .color(theme.text),
        )
        .child(children)
}

fn empty_section(
    state: &BrowserState,
    key: &'static str,
    label: &'static str,
    theme: &Theme,
) -> El {
    text(label)
        .key(key)
        .role("status")
        .label(label)
        .font(shell_chrome::small_style(state))
        .color(theme.text_secondary)
        .py(8.0)
}

fn customization_actions(state: &BrowserState, theme: &Theme) -> El {
    let action_row = row()
        .key("home-customize-actions")
        .w_full()
        .gap(6.0)
        .child(customization_action_button(
            state,
            "home-customize-reset",
            "Reset",
            |state, _tx| state.reset_home_customize_draft(),
            theme,
        ))
        .child(el().grow(1.0))
        .child(customization_action_button(
            state,
            "home-customize-cancel",
            "Cancel",
            |state, tx| state.request_home_customize_close(tx),
            theme,
        ))
        .child(customization_action_button(
            state,
            "home-customize-save",
            "Save",
            |state, tx| {
                state.save_home_customize();
                if !state.home_customize_open {
                    tx.focus("home-customize-open", true);
                }
            },
            theme,
        ));

    let mut actions = col()
        .key("home-customize-actions-panel")
        .role("group")
        .label("Home customization actions")
        .w_full()
        .gap(6.0)
        .px(12.0)
        .py(8.0)
        .radius(tok::radius::MD)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(action_row);
    if let Some(error) = &state.home_customize_error {
        actions = actions.child(
            text("Changes are still here. Retry by selecting Save.")
                .key("home-customize-save-error")
                .role("alert")
                .label("Changes are still here. Retry by selecting Save.")
                .description(error.clone())
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary)
                .wrap(),
        );
    }
    actions
}

fn customization_panel(state: &BrowserState, theme: &Theme) -> El {
    let draft = &state.home_settings_draft;
    let mut section_controls = row()
        .key("home-setting-sections")
        .w_full()
        .gap(6.0)
        .scroll_x();
    for (id, label, visible) in [
        ("quick-access", "Quick Access", draft.show_quick_access),
        ("recents", "Recent Items", draft.show_recents),
        ("bookmarks", "Bookmarks", draft.show_bookmarks),
        ("drives", "Drives", draft.show_drives),
    ] {
        section_controls = section_controls.child(setting_toggle(
            state,
            label,
            &format!("home-setting-show-{id}"),
            visible,
            move |state| state.set_home_section_visible(id, !visible),
            theme,
        ));
    }

    let section_order = normalized_order(&draft.section_order, SECTION_IDS);
    let mut ordered_sections = col().key("home-section-order").w_full().gap(4.0);
    for (index, id) in section_order.iter().enumerate() {
        ordered_sections = ordered_sections.child(order_row(
            state,
            &format!("home-section-order-{id}"),
            &format!("home-section-up-{id}"),
            &format!("home-section-down-{id}"),
            HomeOrderEntry {
                id,
                label: section_label(id),
                index,
                item_count: section_order.len(),
                list: HomeOrderList::Sections,
            },
            theme,
        ));
    }

    let quick_order = normalized_order(&draft.quick_access_order, QUICK_ACCESS_SETTING_IDS);
    let mut quick_access_items = state.home_dashboard.quick_access.iter().collect::<Vec<_>>();
    quick_access_items.sort_by_key(|item| {
        quick_order
            .iter()
            .position(|id| id == &item.id)
            .unwrap_or(usize::MAX)
    });
    let mut quick_access_controls = col()
        .key("home-setting-quick-access-items")
        .w_full()
        .gap(4.0);
    for (index, item) in quick_access_items.iter().enumerate() {
        let id = item.id.clone();
        let visible = !draft
            .hidden_quick_access_items
            .iter()
            .any(|hidden| hidden == &id);
        let mut item_row = row()
            .key(format!("home-setting-item-row-{}", item.id))
            .w_full()
            .gap(4.0)
            .h(30.0)
            .center_y()
            .child(setting_toggle(
                state,
                &item.label,
                &format!("home-setting-item-{}", item.id),
                visible,
                move |state| state.set_home_quick_access_visible(&id, !visible),
                theme,
            ));
        let id = item.id.clone();
        item_row = item_row.child(reorder_handle(
            &format!("home-setting-item-drag-{}", item.id),
            HomeOrderEntry {
                id: &id,
                label: &item.label,
                index,
                item_count: quick_access_items.len(),
                list: HomeOrderList::QuickAccess,
            },
            theme,
        ));
        let up_id = item.id.clone();
        let down_id = item.id.clone();
        item_row = item_row
            .child(order_button(
                state,
                &format!("home-setting-item-up-{}", item.id),
                "Move up",
                index > 0,
                OrderDirection::Up,
                move |state, delta| state.move_home_quick_access(&up_id, delta),
                theme,
            ))
            .child(order_button(
                state,
                &format!("home-setting-item-down-{}", item.id),
                "Move down",
                index + 1 < quick_access_items.len(),
                OrderDirection::Down,
                move |state, delta| state.move_home_quick_access(&down_id, delta),
                theme,
            ));
        let focus_id = item.id.clone();
        let key = format!("home-setting-item-row-{}", item.id);
        quick_access_controls = quick_access_controls.child(reorderable_row(
            item_row,
            key,
            focus_id,
            HomeOrderList::QuickAccess,
        ));
    }

    let sidebar_order = normalized_order(
        &draft.sidebar_quick_access_order,
        SIDEBAR_QUICK_ACCESS_SETTING_IDS,
    );
    let mut sidebar_quick_access_controls = col()
        .key("sidebar-setting-quick-access-items")
        .w_full()
        .gap(4.0);
    for (index, id) in sidebar_order.iter().enumerate() {
        let Some(label) = sidebar_quick_access_label(id) else {
            continue;
        };
        let visible = !state
            .home_settings_draft
            .hidden_sidebar_quick_access_items
            .iter()
            .any(|hidden| hidden == id);
        let toggle_id = id.clone();
        let mut item_row = row()
            .key(format!("sidebar-setting-item-row-{id}"))
            .w_full()
            .gap(4.0)
            .h(30.0)
            .center_y()
            .child(setting_toggle(
                state,
                label,
                &format!("sidebar-setting-item-{id}"),
                visible,
                move |state| state.set_sidebar_quick_access_visible(&toggle_id, !visible),
                theme,
            ));
        item_row = item_row.child(reorder_handle(
            &format!("sidebar-setting-item-drag-{id}"),
            HomeOrderEntry {
                id,
                label,
                index,
                item_count: sidebar_order.len(),
                list: HomeOrderList::SidebarQuickAccess,
            },
            theme,
        ));
        let up_id = id.clone();
        let down_id = id.clone();
        item_row = item_row
            .child(order_button(
                state,
                &format!("sidebar-setting-item-up-{id}"),
                "Move up in Sidebar",
                index > 0,
                OrderDirection::Up,
                move |state, delta| state.move_sidebar_quick_access(&up_id, delta),
                theme,
            ))
            .child(order_button(
                state,
                &format!("sidebar-setting-item-down-{id}"),
                "Move down in Sidebar",
                index + 1 < sidebar_order.len(),
                OrderDirection::Down,
                move |state, delta| state.move_sidebar_quick_access(&down_id, delta),
                theme,
            ));
        sidebar_quick_access_controls = sidebar_quick_access_controls.child(reorderable_row(
            item_row,
            format!("sidebar-setting-item-row-{id}"),
            id.clone(),
            HomeOrderList::SidebarQuickAccess,
        ));
    }

    col()
        .key("home-customize-panel")
        .role("region")
        .label("Customize Home")
        .w_full()
        .gap(8.0)
        .px(12.0)
        .py(10.0)
        .radius(tok::radius::MD)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(
            text("Home sections")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(section_controls)
        .child(
            text("Section order")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(ordered_sections)
        .child(
            text("Quick access folders")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(quick_access_controls)
        .child(
            text("Sidebar quick access")
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(sidebar_quick_access_controls)
        .child(setting_toggle(
            state,
            "Show drive usage",
            "home-setting-show-disk-usage",
            draft.show_disk_usage,
            |state| state.set_home_disk_usage_visible(!state.home_settings_draft.show_disk_usage),
            theme,
        ))
        .child(setting_toggle(
            state,
            "Compact cards",
            "home-setting-compact-cards",
            draft.compact_cards,
            |state| state.set_home_compact_cards(!state.home_settings_draft.compact_cards),
            theme,
        ))
}

fn setting_toggle(
    state: &BrowserState,
    label: &str,
    key: &str,
    checked: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
) -> El {
    el().key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .checked(checked)
        .h(30.0)
        .px(9.0)
        .radius(tok::radius::SM)
        .center()
        .fill(if checked {
            theme.indicator
        } else {
            theme.control_off
        })
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(label.to_owned())
                .font(shell_chrome::small_style(state))
                .color(theme.text),
        )
}

fn customization_action_button(
    state: &BrowserState,
    key: &'static str,
    label: &'static str,
    action: impl Fn(&mut BrowserState, &mut rune::Tx) + 'static,
    theme: &Theme,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(30.0)
        .px(10.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut rune::Tx| action(state, tx))
        .child(
            text(label)
                .font(shell_chrome::small_style(state))
                .color(theme.text),
        )
}

fn order_row(
    state: &BrowserState,
    key: &str,
    up_key: &str,
    down_key: &str,
    entry: HomeOrderEntry<'_>,
    theme: &Theme,
) -> El {
    let HomeOrderEntry {
        id,
        label,
        index,
        item_count,
        list,
    } = entry;
    let up_id = id.to_owned();
    let down_id = id.to_owned();
    let row = row()
        .key(key.to_owned())
        .w_full()
        .h(30.0)
        .center_y()
        .gap(4.0)
        .child(reorder_handle(
            &format!("home-section-drag-{id}"),
            HomeOrderEntry {
                id,
                label,
                index,
                item_count,
                list,
            },
            theme,
        ))
        .child(
            text(label.to_owned())
                .font(shell_chrome::small_style(state))
                .color(theme.text)
                .grow(1.0),
        )
        .child(order_button(
            state,
            up_key,
            "Move up",
            index > 0,
            OrderDirection::Up,
            move |state, delta| move_home_order_item(state, list, &up_id, delta),
            theme,
        ))
        .child(order_button(
            state,
            down_key,
            "Move down",
            index + 1 < item_count,
            OrderDirection::Down,
            move |state, delta| move_home_order_item(state, list, &down_id, delta),
            theme,
        ));
    reorderable_row(row, key.to_owned(), id.to_owned(), list)
}

fn reorderable_row(row: El, key: String, id: String, list: HomeOrderList) -> El {
    row.focusable(true).on_key(
        move |state: &mut BrowserState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
            let delta = match event.key {
                rune::Key::Up => -1,
                rune::Key::Down => 1,
                _ => return false,
            };
            move_home_order_item(state, list, &id, delta);
            tx.focus(key.clone(), true);
            true
        },
    )
}

fn reorder_handle(key: &str, entry: HomeOrderEntry<'_>, theme: &Theme) -> El {
    let HomeOrderEntry {
        id,
        label,
        index,
        item_count,
        list,
    } = entry;
    let drag_id = id.to_owned();
    let start_index = index;
    el().key(key.to_owned())
        .role("button")
        .label(format!("Drag to reorder {label}"))
        .focusable(true)
        .size(26.0, 28.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .on_drag(
            move |state: &mut BrowserState, drag: &mut rune::Drag, _tx: &mut rune::Tx| match drag
                .phase
            {
                rune::Phase::Down => drag.data = start_index as f32,
                rune::Phase::Move => {}
                rune::Phase::Up if !drag.cancelled() => {
                    let start = drag.data.round() as isize;
                    let offset = (drag.dy / 32.0).round() as isize;
                    let last = item_count.saturating_sub(1) as isize;
                    let target = (start + offset).clamp(0, last);
                    move_home_order_item(state, list, &drag_id, target - start);
                }
                rune::Phase::Up => {}
            },
        )
        .child(rune::icon(&REORDER_MARK, 15.0))
}

fn move_home_order_item(state: &mut BrowserState, list: HomeOrderList, id: &str, delta: isize) {
    match list {
        HomeOrderList::Sections => state.move_home_section(id, delta),
        HomeOrderList::QuickAccess => state.move_home_quick_access(id, delta),
        HomeOrderList::SidebarQuickAccess => state.move_sidebar_quick_access(id, delta),
    }
}

fn order_button(
    state: &BrowserState,
    key: &str,
    label: &'static str,
    enabled: bool,
    direction: OrderDirection,
    action: impl Fn(&mut BrowserState, isize) + 'static,
    theme: &Theme,
) -> El {
    let glyph_key = format!("{key}-glyph");
    el().key(key.to_owned())
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(!enabled)
        .size(30.0, 28.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .on_press(move |state: &mut BrowserState| action(state, direction.delta()))
        .child(
            text(direction.glyph())
                .key(glyph_key)
                .font(shell_chrome::small_style(state))
                .color(theme.text),
        )
}

fn section_label(id: &str) -> &'static str {
    match id {
        "quick-access" => "Quick Access",
        "recents" => "Recent Items",
        "bookmarks" => "Bookmarks",
        "drives" => "Drives",
        _ => "Home",
    }
}

fn path_leaf(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.to_owned())
}

fn path_parent_components(path: &str) -> Vec<String> {
    Path::new(path)
        .parent()
        .map(|parent| {
            parent
                .components()
                .filter_map(|component| match component {
                    std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn format_timestamp(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "Recent file".into();
    }
    let age = UNIX_EPOCH.elapsed().unwrap_or_default().as_secs_f64() - seconds;
    if age < 60.0 {
        "Just now".into()
    } else if age < 3600.0 {
        format!("{} min ago", (age / 60.0).floor() as u64)
    } else if age < 86_400.0 {
        format!("{} hr ago", (age / 3600.0).floor() as u64)
    } else {
        format!("{} days ago", (age / 86_400.0).floor() as u64)
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut amount = bytes as f64;
    let mut unit = 0;
    while amount >= 1024.0 && unit + 1 < UNITS.len() {
        amount /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{amount:.1} {}", UNITS[unit])
    }
}
