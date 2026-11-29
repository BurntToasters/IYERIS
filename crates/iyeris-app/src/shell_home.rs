//! Native Home route and its v4 Home settings.
//!
//! # Failure modes
//!
//! See `scripts/home-dashboard-cases.mjs`, written before this module. In short: the Home route
//! must stay distinct from the physical Home Folder, use only fixture paths in headless runs,
//! reject stale asynchronous results, navigate real entries through browser history, and preserve
//! Home settings independently from the legacy v3 settings file.

use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use iyeris_core::directory::{self, DriveInfo};
use iyeris_core::settings_v4::{HomeSettings, Settings};
use rune::tok::{self, Theme, type_};
use rune::{El, ScrollSpec, col, el, row, text};

use crate::shell::{BrowserState, SidebarLocation};
use crate::shell_chrome;

pub(crate) const HOME_URI: &str = "iyeris://home";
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
const SECTION_IDS: &[&str] = &["quick-access", "recents", "bookmarks", "drives"];
const MAX_HOME_RECENTS: usize = 24;

#[derive(Clone, Debug)]
pub(crate) struct HomeQuickAccessItem {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) visible: bool,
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

    if fixture_drives {
        dashboard.drives = vec![HomeDriveItem {
            id: "fixture-volume".into(),
            name: "Fixture Volume".into(),
            mount_point: home_folder_for_drive,
            total_space: Some(16 * 1024 * 1024 * 1024),
            available_space: Some(12 * 1024 * 1024 * 1024),
            is_removable: false,
            fs_type: "fixture".into(),
        }];
    } else {
        match directory::get_drive_info().await {
            Ok(drives) => dashboard.drives = drives.into_iter().map(home_drive).collect(),
            Err(error) => dashboard.error = Some(format!("Drive usage is unavailable: {error}")),
        }
    }
    dashboard.loading = false;
    dashboard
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
    let bookmarks = settings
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
            }
        })
        .collect();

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
        .child(
            el().key(if state.home_customize_open {
                "home-customize-close"
            } else {
                "home-customize-open"
            })
            .role("button")
            .label(if state.home_customize_open {
                "Close Home customization"
            } else {
                "Customize Home"
            })
            .focusable(true)
            .h(32.0)
            .px(12.0)
            .center()
            .radius(tok::radius::MD)
            .fill(theme.control_off)
            .on_press(|state: &mut BrowserState| state.toggle_home_customize())
            .child(
                text(if state.home_customize_open {
                    "Done"
                } else {
                    "Customize"
                })
                .font(shell_chrome::small_style(state))
                .color(theme.text),
            ),
        );

    let mut content = col()
        .key("home-sections")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(14.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    content = content.on_scroll_offset(state.home_scroll_offset_handler());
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

    col()
        .key("home-dashboard")
        .role("main")
        .label("Home dashboard")
        .w_full()
        .h_full()
        .px(18.0)
        .py(14.0)
        .gap(12.0)
        .child(heading)
        .child(content)
}

fn quick_access_section(state: &BrowserState, theme: &Theme) -> El {
    let mut cards = row()
        .key("home-quick-access-cards")
        .w_full()
        .gap(8.0)
        .scroll_x();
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
        for item in visible {
            let path = item.path.clone();
            cards = cards.child(
                el().key(format!("home-quick-access-{}", item.id))
                    .role("button")
                    .label(format!("Open {} folder", item.label))
                    .focusable(true)
                    .h(if state.home_settings.compact_cards {
                        64.0
                    } else {
                        82.0
                    })
                    .min_w(128.0)
                    .px(12.0)
                    .radius(tok::radius::MD)
                    .center_y()
                    .fill(theme.card)
                    .border(1.0, theme.card_border)
                    .on_press(move |state: &mut BrowserState| state.navigate(path.clone()))
                    .child(
                        col()
                            .w_full()
                            .gap(3.0)
                            .child(
                                text(item.label.clone())
                                    .font(shell_chrome::body_style(state))
                                    .color(theme.text),
                            )
                            .child(
                                text(path_leaf(&item.path))
                                    .font(shell_chrome::small_style(state))
                                    .color(theme.text_secondary)
                                    .truncate(),
                            ),
                    ),
            );
        }
    }
    section(state, "home-quick-access", "Quick Access", cards, theme)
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
                    .label(format!("Open bookmarked folder {}", bookmark.label))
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
                                    .font(shell_chrome::body_style(state))
                                    .color(theme.text),
                            )
                            .child(
                                text(path_leaf(&bookmark.path))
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

fn customization_panel(state: &BrowserState, theme: &Theme) -> El {
    let mut section_controls = row()
        .key("home-setting-sections")
        .w_full()
        .gap(6.0)
        .scroll_x();
    for (id, label, visible) in [
        (
            "quick-access",
            "Quick Access",
            state.home_settings.show_quick_access,
        ),
        ("recents", "Recent Items", state.home_settings.show_recents),
        ("bookmarks", "Bookmarks", state.home_settings.show_bookmarks),
        ("drives", "Drives", state.home_settings.show_drives),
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

    let section_order = normalized_order(&state.home_settings.section_order, SECTION_IDS);
    let mut ordered_sections = col().key("home-section-order").w_full().gap(4.0);
    for (index, id) in section_order.iter().enumerate() {
        let label = section_label(id);
        let up_section = id.clone();
        let down_section = id.clone();
        ordered_sections = ordered_sections.child(order_row(
            state,
            &format!("home-section-order-{id}"),
            label,
            index > 0,
            index + 1 < section_order.len(),
            &format!("home-section-up-{id}"),
            &format!("home-section-down-{id}"),
            move |state| state.move_home_section(&up_section, -1),
            move |state| state.move_home_section(&down_section, 1),
            theme,
        ));
    }

    let mut quick_access_controls = col()
        .key("home-setting-quick-access-items")
        .w_full()
        .gap(4.0);
    for (index, item) in state.home_dashboard.quick_access.iter().enumerate() {
        let id = item.id.clone();
        let visible = item.visible;
        let up_id = item.id.clone();
        let down_id = item.id.clone();
        quick_access_controls = quick_access_controls.child(
            row()
                .key(format!("home-setting-item-row-{}", item.id))
                .w_full()
                .gap(4.0)
                .child(setting_toggle(
                    state,
                    &item.label,
                    &format!("home-setting-item-{}", item.id),
                    visible,
                    move |state| state.set_home_quick_access_visible(&id, !visible),
                    theme,
                ))
                .child(order_button(
                    state,
                    &format!("home-setting-item-up-{}", item.id),
                    "Move up",
                    index > 0,
                    move |state| state.move_home_quick_access(&up_id, -1),
                    theme,
                ))
                .child(order_button(
                    state,
                    &format!("home-setting-item-down-{}", item.id),
                    "Move down",
                    index + 1 < state.home_dashboard.quick_access.len(),
                    move |state| state.move_home_quick_access(&down_id, 1),
                    theme,
                )),
        );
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
        .child(setting_toggle(
            state,
            "Show drive usage",
            "home-setting-show-disk-usage",
            state.home_settings.show_disk_usage,
            |state| state.set_home_disk_usage_visible(!state.home_settings.show_disk_usage),
            theme,
        ))
        .child(setting_toggle(
            state,
            "Compact cards",
            "home-setting-compact-cards",
            state.home_settings.compact_cards,
            |state| state.set_home_compact_cards(!state.home_settings.compact_cards),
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

#[allow(clippy::too_many_arguments)]
fn order_row(
    state: &BrowserState,
    key: &str,
    label: &str,
    can_move_up: bool,
    can_move_down: bool,
    up_key: &str,
    down_key: &str,
    move_up: impl Fn(&mut BrowserState) + 'static,
    move_down: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
) -> El {
    row()
        .key(key.to_owned())
        .w_full()
        .h(30.0)
        .center_y()
        .gap(4.0)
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
            can_move_up,
            move_up,
            theme,
        ))
        .child(order_button(
            state,
            down_key,
            "Move down",
            can_move_down,
            move_down,
            theme,
        ))
}

fn order_button(
    state: &BrowserState,
    key: &str,
    label: &'static str,
    enabled: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
) -> El {
    el().key(key.to_owned())
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(!enabled)
        .size(30.0, 28.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(if label == "Move up" { "↑" } else { "↓" })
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
