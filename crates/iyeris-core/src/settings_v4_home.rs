//! Typed v4 `HomeSettings`, mirroring `src/homeSettings.ts`.

use serde::Serialize;
use serde_json::Value;

use crate::settings_v4_sanitize::{apply_bool, apply_string_array, sanitize_revision};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeSettings {
    #[serde(rename = "_revision", skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    pub show_quick_access: bool,
    pub show_recents: bool,
    pub show_bookmarks: bool,
    pub show_drives: bool,
    pub show_disk_usage: bool,
    pub hidden_quick_access_items: Vec<String>,
    pub quick_access_order: Vec<String>,
    pub section_order: Vec<String>,
    pub pinned_recents: Vec<String>,
    pub compact_cards: bool,
    pub sidebar_quick_access_order: Vec<String>,
    pub hidden_sidebar_quick_access_items: Vec<String>,
}

impl Default for HomeSettings {
    fn default() -> Self {
        Self {
            revision: None,
            show_quick_access: true,
            show_recents: true,
            show_bookmarks: true,
            show_drives: true,
            show_disk_usage: true,
            hidden_quick_access_items: Vec::new(),
            quick_access_order: strings(&[
                "userhome",
                "desktop",
                "documents",
                "downloads",
                "music",
                "videos",
                "browse",
                "trash",
            ]),
            section_order: strings(&["quick-access", "recents", "bookmarks", "drives"]),
            pinned_recents: Vec::new(),
            compact_cards: false,
            sidebar_quick_access_order: strings(&[
                "home",
                "userhome",
                "browse",
                "desktop",
                "documents",
                "downloads",
                "music",
                "videos",
                "trash",
            ]),
            hidden_sidebar_quick_access_items: Vec::new(),
        }
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

pub(crate) fn sanitize_home_settings(raw: &Value) -> HomeSettings {
    let mut settings = HomeSettings::default();
    let Some(map) = raw.as_object() else {
        return settings;
    };

    if let Some(revision) = sanitize_revision(map.get("_revision")) {
        settings.revision = Some(revision);
    }
    apply_bool(map, "showQuickAccess", &mut settings.show_quick_access);
    apply_bool(map, "showRecents", &mut settings.show_recents);
    apply_bool(map, "showBookmarks", &mut settings.show_bookmarks);
    apply_bool(map, "showDrives", &mut settings.show_drives);
    apply_bool(map, "showDiskUsage", &mut settings.show_disk_usage);
    apply_bool(map, "compactCards", &mut settings.compact_cards);

    apply_string_array(
        map,
        "hiddenQuickAccessItems",
        usize::MAX,
        &mut settings.hidden_quick_access_items,
    );
    apply_string_array(
        map,
        "quickAccessOrder",
        usize::MAX,
        &mut settings.quick_access_order,
    );
    apply_string_array(map, "sectionOrder", usize::MAX, &mut settings.section_order);
    apply_string_array(map, "pinnedRecents", 200, &mut settings.pinned_recents);
    apply_string_array(
        map,
        "sidebarQuickAccessOrder",
        usize::MAX,
        &mut settings.sidebar_quick_access_order,
    );
    apply_string_array(
        map,
        "hiddenSidebarQuickAccessItems",
        usize::MAX,
        &mut settings.hidden_sidebar_quick_access_items,
    );

    settings
}
