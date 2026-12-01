//! Typed v4 `Settings`, mirroring the v3 TypeScript shape and sanitizing.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::settings_v4_sanitize::{
    apply_bool, apply_string_array, is_reserved_key, sanitize_int, sanitize_number,
    sanitize_revision, sanitize_string_array, sanitize_timestamp, truncate_utf16, utf16_len,
};

trait SettingEnum: Sized {
    fn from_setting(value: &str) -> Option<Self>;
}

macro_rules! setting_enum {
    ($name:ident, $default:ident, { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant,)+
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl SettingEnum for $name {
            fn from_setting(value: &str) -> Option<Self> {
                match value {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

setting_enum!(Theme, Default, {
    Dark => "dark",
    Light => "light",
    Default => "default",
    Custom => "custom",
    Nord => "nord",
    Catppuccin => "catppuccin",
    Dracula => "dracula",
    Solarized => "solarized",
    Github => "github",
});

setting_enum!(SortBy, Name, {
    Name => "name",
    Date => "date",
    Size => "size",
    Type => "type",
});

setting_enum!(SortOrder, Asc, {
    Asc => "asc",
    Desc => "desc",
});

setting_enum!(ViewMode, Grid, {
    Grid => "grid",
    List => "list",
    Column => "column",
});

setting_enum!(UiDensity, Default, {
    Compact => "compact",
    Default => "default",
    Larger => "larger",
});

setting_enum!(UpdateChannel, Auto, {
    Auto => "auto",
    Beta => "beta",
    Stable => "stable",
});

setting_enum!(FileConflictBehavior, Ask, {
    Ask => "ask",
    Rename => "rename",
    Skip => "skip",
    Overwrite => "overwrite",
});

setting_enum!(ThumbnailQuality, Medium, {
    Low => "low",
    Medium => "medium",
    High => "high",
});

setting_enum!(PreviewPanelPosition, Right, {
    Right => "right",
    Bottom => "bottom",
});

setting_enum!(GridColumns, Auto, {
    Auto => "auto",
    Two => "2",
    Three => "3",
    Four => "4",
    Five => "5",
    Six => "6",
});

setting_enum!(ChecksumAlgorithm, Sha256, {
    Sha256 => "sha256",
    Md5 => "md5",
    Blake3 => "blake3",
    Sha512 => "sha512",
    Crc32 => "crc32",
});

setting_enum!(FolderIconStyle, Outline, {
    Outline => "outline",
    Filled => "filled",
    Colored => "colored",
    Monochrome => "monochrome",
});

setting_enum!(ActivePane, Left, {
    Left => "left",
    Right => "right",
});

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTheme {
    pub name: String,
    pub accent_color: String,
    pub bg_primary: String,
    pub bg_secondary: String,
    pub text_primary: String,
    pub text_secondary: String,
    pub glass_bg: String,
    pub glass_border: String,
    pub icon_hue: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListColumnWidths {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<f64>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub id: String,
    pub path: String,
    pub history: Vec<String>,
    pub history_index: i64,
    pub selected_items: Vec<String>,
    pub scroll_position: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabState {
    pub tabs: Vec<Tab>,
    pub active_tab_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSearchFilters {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSearch {
    pub name: String,
    pub query: String,
    pub is_global: bool,
    pub is_regex: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub use_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<SavedSearchFilters>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusBarItems {
    pub items: bool,
    pub selected: bool,
    pub hidden: bool,
    pub search: bool,
    pub pane: bool,
    pub view_mode: bool,
    pub git_branch: bool,
    pub clipboard: bool,
}

impl Default for StatusBarItems {
    fn default() -> Self {
        Self {
            items: true,
            selected: true,
            hidden: true,
            search: true,
            pane: true,
            view_mode: true,
            git_branch: true,
            clipboard: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(rename = "_revision", skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(rename = "_timestamp", skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<f64>,
    pub shortcuts: BTreeMap<String, Vec<String>>,
    pub theme: Theme,
    pub use_system_theme: bool,
    pub language: String,
    pub sort_by: SortBy,
    pub sort_order: SortOrder,
    pub bookmarks: Vec<String>,
    pub view_mode: ViewMode,
    pub show_dangerous_options: bool,
    pub startup_path: String,
    pub show_hidden_files: bool,
    pub enable_search_history: bool,
    pub search_history: Vec<String>,
    pub saved_searches: Vec<SavedSearch>,
    pub directory_history: Vec<String>,
    pub additional_index_locations: Vec<String>,
    pub recent_transfer_destinations: Vec<String>,
    pub enable_indexer: bool,
    pub minimize_to_tray: bool,
    pub start_on_login: bool,
    pub auto_check_updates: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_theme: Option<CustomTheme>,
    pub launch_count: i64,
    pub support_popup_dismissed: bool,
    pub tour_prompt_dismissed: bool,
    pub tour_completed: bool,
    pub skip_full_disk_access_prompt: bool,
    pub recent_files: Vec<String>,
    pub folder_icons: BTreeMap<String, String>,
    pub show_recent_files: bool,
    pub show_folder_tree: bool,
    pub use_legacy_tree_spacing: bool,
    pub enable_tabs: bool,
    pub global_content_search: bool,
    pub global_clipboard: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_state: Option<TabState>,
    pub enable_syntax_highlighting: bool,
    pub enable_git_status: bool,
    pub git_include_untracked: bool,
    pub show_file_hover_card: bool,
    pub show_file_checkboxes: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list_column_widths: Option<ListColumnWidths>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidebar_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_panel_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inspector_width: Option<f64>,
    pub show_utility_dashboard: bool,
    pub dual_pane_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dual_pane_path: Option<String>,
    pub active_pane: ActivePane,
    pub native_menu_enabled: bool,
    pub operation_panel_collapsed: bool,
    pub utility_drawer_collapsed: bool,
    pub enable_auto_checksum: bool,
    pub default_checksum_algorithm: ChecksumAlgorithm,
    pub reduce_motion: bool,
    pub high_contrast: bool,
    pub large_text: bool,
    pub bold_text: bool,
    pub visible_focus: bool,
    pub reduce_transparency: bool,
    pub liquid_glass_mode: bool,
    pub ui_density: UiDensity,
    pub update_channel: UpdateChannel,
    pub themed_icons: bool,
    pub disable_hardware_acceleration: bool,
    pub use_system_font_size: bool,
    pub confirm_file_operations: bool,
    pub file_conflict_behavior: FileConflictBehavior,
    #[serde(rename = "maxThumbnailSizeMB")]
    pub max_thumbnail_size_mb: f64,
    pub thumbnail_quality: ThumbnailQuality,
    pub auto_play_videos: bool,
    pub preview_panel_position: PreviewPanelPosition,
    #[serde(rename = "maxPreviewSizeMB")]
    pub max_preview_size_mb: f64,
    pub grid_columns: GridColumns,
    pub icon_size: i64,
    pub compact_file_info: bool,
    pub show_file_extensions: bool,
    pub max_search_history_items: i64,
    pub max_directory_history_items: i64,
    pub nav_transition_duration: i64,
    pub operation_animation_duration: i64,
    pub folder_icon_style: FolderIconStyle,
    pub status_bar_items: StatusBarItems,
    pub dashboard_widgets: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            revision: None,
            timestamp: None,
            shortcuts: default_shortcuts(),
            theme: Theme::Default,
            use_system_theme: true,
            language: "auto".to_string(),
            sort_by: SortBy::Name,
            sort_order: SortOrder::Asc,
            bookmarks: Vec::new(),
            view_mode: ViewMode::Grid,
            show_dangerous_options: false,
            startup_path: String::new(),
            show_hidden_files: false,
            enable_search_history: true,
            search_history: Vec::new(),
            saved_searches: Vec::new(),
            directory_history: Vec::new(),
            additional_index_locations: Vec::new(),
            recent_transfer_destinations: Vec::new(),
            enable_indexer: true,
            minimize_to_tray: false,
            start_on_login: false,
            auto_check_updates: true,
            custom_theme: None,
            launch_count: 0,
            support_popup_dismissed: false,
            tour_prompt_dismissed: false,
            tour_completed: false,
            skip_full_disk_access_prompt: false,
            recent_files: Vec::new(),
            folder_icons: BTreeMap::new(),
            show_recent_files: true,
            show_folder_tree: true,
            use_legacy_tree_spacing: false,
            enable_tabs: true,
            global_content_search: false,
            global_clipboard: true,
            tab_state: None,
            enable_syntax_highlighting: true,
            enable_git_status: false,
            git_include_untracked: true,
            show_file_hover_card: true,
            show_file_checkboxes: false,
            list_column_widths: None,
            sidebar_width: None,
            preview_panel_width: None,
            inspector_width: None,
            show_utility_dashboard: false,
            dual_pane_enabled: false,
            dual_pane_path: None,
            active_pane: ActivePane::Left,
            native_menu_enabled: true,
            operation_panel_collapsed: false,
            utility_drawer_collapsed: true,
            enable_auto_checksum: false,
            default_checksum_algorithm: ChecksumAlgorithm::Sha256,
            reduce_motion: false,
            high_contrast: false,
            large_text: false,
            bold_text: false,
            visible_focus: false,
            reduce_transparency: false,
            liquid_glass_mode: false,
            ui_density: UiDensity::Default,
            update_channel: UpdateChannel::Auto,
            themed_icons: true,
            disable_hardware_acceleration: false,
            use_system_font_size: false,
            confirm_file_operations: true,
            file_conflict_behavior: FileConflictBehavior::Ask,
            max_thumbnail_size_mb: 10.0,
            thumbnail_quality: ThumbnailQuality::Medium,
            auto_play_videos: false,
            preview_panel_position: PreviewPanelPosition::Right,
            max_preview_size_mb: 50.0,
            grid_columns: GridColumns::Auto,
            icon_size: 64,
            compact_file_info: false,
            show_file_extensions: true,
            max_search_history_items: 5,
            max_directory_history_items: 5,
            nav_transition_duration: 200,
            operation_animation_duration: 100,
            folder_icon_style: FolderIconStyle::Outline,
            status_bar_items: StatusBarItems::default(),
            dashboard_widgets: default_dashboard_widgets(),
        }
    }
}

/// Mirrors `SHORTCUT_DEFINITIONS` plus `getDefaultShortcuts` (Meta on macOS).
const SHORTCUT_DEFAULTS: &[(&str, &[&str], &[&str])] = &[
    ("command-palette", &["Ctrl", "K"], &["Meta", "K"]),
    ("settings", &["Ctrl", ","], &["Meta", ","]),
    ("shortcuts", &["Ctrl", "/"], &["Meta", "/"]),
    ("search", &["Ctrl", "F"], &["Meta", "F"]),
    (
        "global-search",
        &["Ctrl", "Shift", "F"],
        &["Meta", "Shift", "F"],
    ),
    ("toggle-sidebar", &["Ctrl", "B"], &["Meta", "B"]),
    ("go-back", &["Alt", "ArrowLeft"], &["Meta", "["]),
    ("go-forward", &["Alt", "ArrowRight"], &["Meta", "]"]),
    ("go-up", &["Alt", "ArrowUp"], &["Meta", "ArrowUp"]),
    ("go-home", &["Alt", "Home"], &["Meta", "Shift", "H"]),
    ("new-tab", &["Ctrl", "T"], &["Meta", "T"]),
    ("close-tab", &["Ctrl", "W"], &["Meta", "W"]),
    ("next-tab", &["Ctrl", "Tab"], &[]),
    ("prev-tab", &["Ctrl", "Shift", "Tab"], &[]),
    ("new-window", &["Ctrl", "N"], &["Meta", "N"]),
    (
        "new-folder",
        &["Ctrl", "Shift", "N"],
        &["Meta", "Shift", "N"],
    ),
    ("new-file", &["Ctrl", "Shift", "M"], &["Meta", "Shift", "M"]),
    ("copy", &["Ctrl", "C"], &["Meta", "C"]),
    ("cut", &["Ctrl", "X"], &["Meta", "X"]),
    ("paste", &["Ctrl", "V"], &["Meta", "V"]),
    ("select-all", &["Ctrl", "A"], &["Meta", "A"]),
    ("undo", &["Ctrl", "Z"], &["Meta", "Z"]),
    ("redo", &["Ctrl", "Y"], &["Meta", "Shift", "Z"]),
    ("zoom-in", &["Ctrl", "="], &["Meta", "="]),
    ("zoom-out", &["Ctrl", "-"], &["Meta", "-"]),
    ("zoom-reset", &["Ctrl", "0"], &["Meta", "0"]),
    ("toggle-hidden-files", &["Ctrl", "H"], &["Meta", "."]),
    ("properties", &["Alt", "Enter"], &["Meta", "I"]),
    (
        "restore-closed-tab",
        &["Ctrl", "Shift", "T"],
        &["Meta", "Shift", "T"],
    ),
    ("focus-address-bar", &["Alt", "D"], &["Meta", "L"]),
    (
        "toggle-preview-panel",
        &["Alt", "P"],
        &["Meta", "Shift", "P"],
    ),
];

fn default_shortcuts() -> BTreeMap<String, Vec<String>> {
    let is_mac = cfg!(target_os = "macos");
    SHORTCUT_DEFAULTS
        .iter()
        .map(|(id, default_binding, mac_binding)| {
            let binding = if is_mac && !mac_binding.is_empty() {
                *mac_binding
            } else {
                *default_binding
            };
            (
                (*id).to_string(),
                binding.iter().map(|key| (*key).to_string()).collect(),
            )
        })
        .collect()
}

fn default_dashboard_widgets() -> Vec<String> {
    [
        "quick-info",
        "recent-operations",
        "storage-overview",
        "favorites",
    ]
    .iter()
    .map(|widget| (*widget).to_string())
    .collect()
}

const FOLDER_ICON_VALUES: &[&str] = &[
    "folder",
    "folder-open",
    "file-text",
    "contact",
    "archive",
    "briefcase",
    "star",
    "sparkles",
    "heart",
    "lightbulb",
    "gamepad-2",
    "music",
    "clapperboard",
    "camera",
    "video",
    "library",
    "book-open",
    "pencil",
    "laptop",
    "monitor",
    "home",
    "building",
    "wrench",
    "settings",
    "lock",
    "unlock",
    "package",
    "inbox",
    "upload",
    "trash-2",
    "cloud",
    "globe",
    "rocket",
    "plane",
    "car",
    "bike",
    "activity",
    "trophy",
    "apple",
    "leaf",
    "trees",
    "sun",
    "palette",
];

fn apply_enum<T: SettingEnum>(map: &Map<String, Value>, key: &str, target: &mut T) {
    if let Some(value) = map.get(key).and_then(Value::as_str) {
        if let Some(parsed) = T::from_setting(value) {
            *target = parsed;
        }
    }
}

fn apply_clamped_float(map: &Map<String, Value>, key: &str, maximum: f64, target: &mut f64) {
    if let Some(value) = map.get(key).and_then(sanitize_number) {
        if value > 0.0 {
            *target = value.min(maximum);
        }
    }
}

fn positive_float(map: &Map<String, Value>, key: &str) -> Option<f64> {
    map.get(key)
        .and_then(sanitize_number)
        .filter(|value| *value > 0.0)
}

fn apply_int_setting(
    map: &Map<String, Value>,
    key: &str,
    min: Option<i64>,
    max: Option<i64>,
    target: &mut i64,
) {
    if let Some(value) = sanitize_int(map.get(key), min, max) {
        *target = value;
    }
}

pub(crate) fn sanitize_settings(raw: &Value) -> Settings {
    let mut settings = Settings::default();
    let Some(map) = raw.as_object() else {
        return settings;
    };

    apply_bool(map, "useSystemTheme", &mut settings.use_system_theme);
    apply_bool(
        map,
        "showDangerousOptions",
        &mut settings.show_dangerous_options,
    );
    apply_bool(map, "showHiddenFiles", &mut settings.show_hidden_files);
    apply_bool(
        map,
        "enableSearchHistory",
        &mut settings.enable_search_history,
    );
    apply_bool(map, "enableIndexer", &mut settings.enable_indexer);
    apply_bool(map, "minimizeToTray", &mut settings.minimize_to_tray);
    apply_bool(map, "startOnLogin", &mut settings.start_on_login);
    apply_bool(map, "autoCheckUpdates", &mut settings.auto_check_updates);
    apply_bool(map, "showRecentFiles", &mut settings.show_recent_files);
    apply_bool(map, "showFolderTree", &mut settings.show_folder_tree);
    apply_bool(
        map,
        "useLegacyTreeSpacing",
        &mut settings.use_legacy_tree_spacing,
    );
    apply_bool(map, "enableTabs", &mut settings.enable_tabs);
    apply_bool(
        map,
        "globalContentSearch",
        &mut settings.global_content_search,
    );
    apply_bool(map, "globalClipboard", &mut settings.global_clipboard);
    apply_bool(
        map,
        "enableSyntaxHighlighting",
        &mut settings.enable_syntax_highlighting,
    );
    apply_bool(map, "enableGitStatus", &mut settings.enable_git_status);
    apply_bool(
        map,
        "gitIncludeUntracked",
        &mut settings.git_include_untracked,
    );
    apply_bool(map, "showFileHoverCard", &mut settings.show_file_hover_card);
    apply_bool(
        map,
        "showFileCheckboxes",
        &mut settings.show_file_checkboxes,
    );
    apply_bool(
        map,
        "showUtilityDashboard",
        &mut settings.show_utility_dashboard,
    );
    apply_bool(map, "reduceMotion", &mut settings.reduce_motion);
    apply_bool(map, "highContrast", &mut settings.high_contrast);
    apply_bool(map, "largeText", &mut settings.large_text);
    apply_bool(map, "boldText", &mut settings.bold_text);
    apply_bool(map, "visibleFocus", &mut settings.visible_focus);
    apply_bool(map, "reduceTransparency", &mut settings.reduce_transparency);
    apply_bool(map, "liquidGlassMode", &mut settings.liquid_glass_mode);
    apply_bool(map, "themedIcons", &mut settings.themed_icons);
    apply_bool(
        map,
        "disableHardwareAcceleration",
        &mut settings.disable_hardware_acceleration,
    );
    apply_bool(map, "useSystemFontSize", &mut settings.use_system_font_size);
    apply_bool(
        map,
        "confirmFileOperations",
        &mut settings.confirm_file_operations,
    );
    apply_bool(map, "autoPlayVideos", &mut settings.auto_play_videos);
    apply_bool(map, "compactFileInfo", &mut settings.compact_file_info);
    apply_bool(
        map,
        "showFileExtensions",
        &mut settings.show_file_extensions,
    );
    apply_bool(
        map,
        "supportPopupDismissed",
        &mut settings.support_popup_dismissed,
    );
    apply_bool(
        map,
        "tourPromptDismissed",
        &mut settings.tour_prompt_dismissed,
    );
    apply_bool(map, "tourCompleted", &mut settings.tour_completed);
    apply_bool(
        map,
        "skipFullDiskAccessPrompt",
        &mut settings.skip_full_disk_access_prompt,
    );
    apply_bool(map, "dualPaneEnabled", &mut settings.dual_pane_enabled);
    apply_bool(map, "nativeMenuEnabled", &mut settings.native_menu_enabled);
    apply_bool(
        map,
        "operationPanelCollapsed",
        &mut settings.operation_panel_collapsed,
    );
    apply_bool(
        map,
        "utilityDrawerCollapsed",
        &mut settings.utility_drawer_collapsed,
    );
    apply_bool(
        map,
        "enableAutoChecksum",
        &mut settings.enable_auto_checksum,
    );

    apply_enum(map, "theme", &mut settings.theme);
    apply_enum(map, "sortBy", &mut settings.sort_by);
    apply_enum(map, "sortOrder", &mut settings.sort_order);
    apply_enum(map, "viewMode", &mut settings.view_mode);
    apply_enum(map, "uiDensity", &mut settings.ui_density);
    apply_enum(map, "updateChannel", &mut settings.update_channel);
    apply_enum(
        map,
        "fileConflictBehavior",
        &mut settings.file_conflict_behavior,
    );
    apply_enum(map, "thumbnailQuality", &mut settings.thumbnail_quality);
    apply_enum(
        map,
        "previewPanelPosition",
        &mut settings.preview_panel_position,
    );
    apply_enum(map, "gridColumns", &mut settings.grid_columns);
    apply_enum(
        map,
        "defaultChecksumAlgorithm",
        &mut settings.default_checksum_algorithm,
    );
    apply_enum(map, "folderIconStyle", &mut settings.folder_icon_style);
    apply_enum(map, "activePane", &mut settings.active_pane);

    if let Some(value) = map.get("startupPath").and_then(Value::as_str) {
        let path = value.trim();
        if utf16_len(path) <= 4096
            && (path == "iyeris://home"
                || path.is_empty()
                || path.starts_with('/')
                || path.starts_with('~')
                || is_windows_absolute(path))
        {
            settings.startup_path = path.to_string();
        }
    }

    if let Some(value) = map.get("dualPanePath").and_then(Value::as_str) {
        let path = value.trim();
        if !path.is_empty()
            && utf16_len(path) <= 4096
            && (path.starts_with('/') || path.starts_with('~') || is_windows_absolute(path))
        {
            settings.dual_pane_path = Some(path.to_string());
        }
    }

    if let Some(value) = map.get("language").and_then(Value::as_str) {
        let language = value.trim().to_lowercase();
        if is_language(&language) {
            settings.language = language;
        }
    }

    apply_clamped_float(
        map,
        "maxThumbnailSizeMB",
        100.0,
        &mut settings.max_thumbnail_size_mb,
    );
    apply_clamped_float(
        map,
        "maxPreviewSizeMB",
        50.0,
        &mut settings.max_preview_size_mb,
    );
    if let Some(value) = positive_float(map, "sidebarWidth") {
        settings.sidebar_width = Some(value.clamp(140.0, 360.0));
    }
    if let Some(value) = positive_float(map, "previewPanelWidth") {
        settings.preview_panel_width = Some(value.clamp(180.0, 520.0));
    }
    if let Some(value) = positive_float(map, "inspectorWidth") {
        settings.inspector_width = Some(value.clamp(220.0, 440.0));
    }

    apply_int_setting(
        map,
        "iconSize",
        Some(32),
        Some(128),
        &mut settings.icon_size,
    );
    apply_int_setting(
        map,
        "navTransitionDuration",
        Some(0),
        Some(400),
        &mut settings.nav_transition_duration,
    );
    apply_int_setting(
        map,
        "operationAnimationDuration",
        Some(0),
        Some(200),
        &mut settings.operation_animation_duration,
    );
    apply_int_setting(
        map,
        "maxSearchHistoryItems",
        Some(0),
        None,
        &mut settings.max_search_history_items,
    );
    apply_int_setting(
        map,
        "maxDirectoryHistoryItems",
        Some(0),
        None,
        &mut settings.max_directory_history_items,
    );
    apply_int_setting(
        map,
        "launchCount",
        Some(0),
        None,
        &mut settings.launch_count,
    );

    if let Some(Value::Array(items)) = map.get("additionalIndexLocations") {
        let mut locations: Vec<String> = Vec::new();
        for item in items {
            let Some(location) = item.as_str() else {
                continue;
            };
            let length = utf16_len(location);
            if length == 0 || length > 4096 {
                continue;
            }
            if !location.starts_with('/')
                && !is_windows_absolute(location)
                && !is_unc_path(location)
            {
                continue;
            }
            if locations.iter().any(|existing| existing == location) {
                continue;
            }
            locations.push(location.to_string());
            if locations.len() == 64 {
                break;
            }
        }
        settings.additional_index_locations = locations;
    }

    if let Some(theme) = sanitize_custom_theme(map.get("customTheme")) {
        settings.custom_theme = Some(theme);
    }

    apply_string_array(map, "bookmarks", 500, &mut settings.bookmarks);
    apply_string_array(map, "searchHistory", 100, &mut settings.search_history);
    apply_string_array(
        map,
        "directoryHistory",
        100,
        &mut settings.directory_history,
    );
    apply_string_array(
        map,
        "recentTransferDestinations",
        20,
        &mut settings.recent_transfer_destinations,
    );
    apply_string_array(map, "recentFiles", 200, &mut settings.recent_files);

    if let Some(value) = map.get("dashboardWidgets") {
        let mut widgets = sanitize_string_array(value, 128, 4096);
        widgets.retain(|widget| is_dashboard_widget(widget));
        let mut seen = Vec::new();
        widgets.retain(|widget| {
            if seen.contains(widget) {
                false
            } else {
                seen.push(widget.clone());
                true
            }
        });
        if !widgets.is_empty() {
            settings.dashboard_widgets = widgets;
        }
    }

    let defaults = settings.shortcuts.clone();
    settings.shortcuts = sanitize_shortcuts(map.get("shortcuts"), &defaults);

    if let Some(value) = map.get("folderIcons") {
        if value.is_object() {
            settings.folder_icons = sanitize_folder_icons(value);
        }
    }

    settings.status_bar_items = sanitize_status_bar_items(map.get("statusBarItems"));

    if let Some(widths) = sanitize_list_column_widths(map.get("listColumnWidths")) {
        settings.list_column_widths = Some(widths);
    }
    if let Some(tab_state) = sanitize_tab_state(map.get("tabState")) {
        settings.tab_state = Some(tab_state);
    }

    if let Some(timestamp) = sanitize_timestamp(map.get("_timestamp")) {
        settings.timestamp = Some(timestamp);
    }
    if let Some(revision) = sanitize_revision(map.get("_revision")) {
        settings.revision = Some(revision);
    }

    if let Some(Value::Array(items)) = map.get("savedSearches") {
        settings.saved_searches = items
            .iter()
            .filter_map(sanitize_saved_search)
            .take(50)
            .collect();
    }

    settings
}

fn sanitize_shortcuts(
    value: Option<&Value>,
    defaults: &BTreeMap<String, Vec<String>>,
) -> BTreeMap<String, Vec<String>> {
    let mut result = defaults.clone();
    let Some(map) = value.and_then(Value::as_object) else {
        return result;
    };
    for (key, binding) in map.iter().take(2000) {
        if is_reserved_key(key) || !defaults.contains_key(key) || !binding.is_array() {
            continue;
        }
        let mut values = sanitize_string_array(binding, 128, 4096);
        values.truncate(8);
        result.insert(key.clone(), values);
    }
    result
}

fn sanitize_folder_icons(value: &Value) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    let Some(map) = value.as_object() else {
        return result;
    };
    for (key, item) in map.iter().take(2000) {
        if is_reserved_key(key) || utf16_len(key) > 4096 {
            continue;
        }
        let Some(item) = item.as_str() else {
            continue;
        };
        let normalized = item.to_lowercase();
        let normalized = normalized.trim();
        if utf16_len(normalized) > 128 {
            continue;
        }
        if FOLDER_ICON_VALUES.contains(&normalized) || is_legacy_codepoint(normalized) {
            result.insert(key.clone(), normalized.to_string());
        }
    }
    result
}

fn sanitize_status_bar_items(value: Option<&Value>) -> StatusBarItems {
    let mut result = StatusBarItems::default();
    let Some(map) = value.and_then(Value::as_object) else {
        return result;
    };
    apply_bool(map, "items", &mut result.items);
    apply_bool(map, "selected", &mut result.selected);
    apply_bool(map, "hidden", &mut result.hidden);
    apply_bool(map, "search", &mut result.search);
    apply_bool(map, "pane", &mut result.pane);
    apply_bool(map, "viewMode", &mut result.view_mode);
    apply_bool(map, "gitBranch", &mut result.git_branch);
    apply_bool(map, "clipboard", &mut result.clipboard);
    result
}

fn sanitize_list_column_widths(value: Option<&Value>) -> Option<ListColumnWidths> {
    let map = value?.as_object()?;
    let mut widths = ListColumnWidths::default();
    if let Some(value) = map.get("name").and_then(sanitize_number) {
        widths.name = Some(value);
    }
    if let Some(value) = map.get("type").and_then(sanitize_number) {
        widths.type_width = Some(value);
    }
    if let Some(value) = map.get("size").and_then(sanitize_number) {
        widths.size = Some(value);
    }
    if let Some(value) = map.get("modified").and_then(sanitize_number) {
        widths.modified = Some(value);
    }
    let has_value = widths.name.is_some()
        || widths.type_width.is_some()
        || widths.size.is_some()
        || widths.modified.is_some();
    has_value.then_some(widths)
}

fn sanitize_tab_state(value: Option<&Value>) -> Option<TabState> {
    let map = value?.as_object()?;
    let mut tabs = Vec::new();
    if let Some(Value::Array(items)) = map.get("tabs") {
        for item in items {
            let Some(tab) = item.as_object() else {
                continue;
            };
            let Some(id) = tab
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty() && utf16_len(id) <= 128)
            else {
                continue;
            };
            let Some(path) = tab
                .get("path")
                .and_then(Value::as_str)
                .filter(|path| !path.is_empty() && utf16_len(path) <= 4096)
            else {
                continue;
            };
            let mut history = tab
                .get("history")
                .map(|value| sanitize_string_array(value, 4096, 512 * 1024))
                .unwrap_or_default();
            history.truncate(100);
            let mut selected_items = tab
                .get("selectedItems")
                .map(|value| sanitize_string_array(value, 4096, 512 * 1024))
                .unwrap_or_default();
            selected_items.truncate(1000);
            let scroll_position = tab
                .get("scrollPosition")
                .and_then(sanitize_number)
                .unwrap_or(0.0);
            let mut history_index =
                sanitize_int(tab.get("historyIndex"), Some(-1), None).unwrap_or(-1);
            if history.is_empty() {
                history_index = -1;
            } else if history_index >= history.len() as i64 {
                history_index = history.len() as i64 - 1;
            }
            tabs.push(Tab {
                id: id.to_string(),
                path: path.to_string(),
                history,
                history_index,
                selected_items,
                scroll_position,
            });
            if tabs.len() >= 100 {
                break;
            }
        }
    }
    let first = tabs.first()?.id.clone();
    let active_tab_id = match map.get("activeTabId").and_then(Value::as_str) {
        Some(active) if tabs.iter().any(|tab| tab.id == active) => active.to_string(),
        _ => first,
    };
    Some(TabState {
        tabs,
        active_tab_id,
    })
}

fn sanitize_saved_search(value: &Value) -> Option<SavedSearch> {
    let map = value.as_object()?;
    let name = map.get("name")?.as_str()?;
    let query = map.get("query")?.as_str()?;
    let is_global = map.get("isGlobal")?.as_bool()?;
    let is_regex = map.get("isRegex")?.as_bool()?;
    let created_at = bounded_string(map, "createdAt", 64);
    let last_used_at = bounded_string(map, "lastUsedAt", 64);
    let scope_path = bounded_string(map, "scopePath", 2000);
    let use_count = map
        .get("useCount")
        .and_then(Value::as_f64)
        .filter(|count| count.is_finite() && *count >= 0.0)
        .map(|count| count.floor() as u64);
    let filters = match map.get("filters") {
        Some(Value::Object(filters)) => Some(sanitize_saved_search_filters(filters)),
        Some(Value::Array(_)) => Some(SavedSearchFilters::default()),
        _ => None,
    };
    Some(SavedSearch {
        name: truncate_utf16(name, 100),
        query: truncate_utf16(query, 500),
        is_global,
        is_regex,
        created_at,
        last_used_at,
        use_count,
        scope_path,
        filters,
    })
}

fn sanitize_saved_search_filters(map: &Map<String, Value>) -> SavedSearchFilters {
    SavedSearchFilters {
        file_type: bounded_string(map, "fileType", 50),
        min_size: non_negative_number(map, "minSize"),
        max_size: non_negative_number(map, "maxSize"),
        date_from: bounded_string(map, "dateFrom", 64),
        date_to: bounded_string(map, "dateTo", 64),
    }
}

fn bounded_string(map: &Map<String, Value>, key: &str, max_units: usize) -> Option<String> {
    map.get(key)
        .and_then(Value::as_str)
        .filter(|value| utf16_len(value) <= max_units)
        .map(str::to_string)
}

fn non_negative_number(map: &Map<String, Value>, key: &str) -> Option<f64> {
    map.get(key)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value >= 0.0)
}

fn sanitize_custom_theme(value: Option<&Value>) -> Option<CustomTheme> {
    let map = value?.as_object()?;
    let name = map.get("name")?.as_str()?;
    let accent_color = map.get("accentColor")?.as_str()?;
    let bg_primary = map.get("bgPrimary")?.as_str()?;
    let bg_secondary = map.get("bgSecondary")?.as_str()?;
    let text_primary = map.get("textPrimary")?.as_str()?;
    let text_secondary = map.get("textSecondary")?.as_str()?;
    let glass_bg = map.get("glassBg")?.as_str()?;
    let glass_border = map.get("glassBorder")?.as_str()?;
    let colors = [
        accent_color,
        bg_primary,
        bg_secondary,
        text_primary,
        text_secondary,
        glass_bg,
        glass_border,
    ];
    if colors.iter().any(|color| !is_valid_color(color)) {
        return None;
    }
    let icon_hue = map
        .get("iconHue")
        .and_then(Value::as_str)
        .filter(|value| is_valid_color(value))
        .unwrap_or(accent_color);
    Some(CustomTheme {
        name: truncate_utf16(name, 100),
        accent_color: accent_color.to_string(),
        bg_primary: bg_primary.to_string(),
        bg_secondary: bg_secondary.to_string(),
        text_primary: text_primary.to_string(),
        text_secondary: text_secondary.to_string(),
        glass_bg: glass_bg.to_string(),
        glass_border: glass_border.to_string(),
        icon_hue: icon_hue.to_string(),
    })
}

fn is_valid_color(value: &str) -> bool {
    if utf16_len(value) > 128 {
        return false;
    }
    let trimmed = value.trim();
    is_hex_color(trimmed) || is_function_color(trimmed)
}

fn is_hex_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    (3..=8).contains(&hex.len()) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_function_color(value: &str) -> bool {
    if !value.ends_with(')') {
        return false;
    }
    let Some(open) = value.find('(') else {
        return false;
    };
    matches!(
        value[..open].trim_end(),
        "rgb" | "rgba" | "hsl" | "hsla" | "oklch" | "color-mix"
    )
}

fn is_legacy_codepoint(value: &str) -> bool {
    value.split('-').all(|part| {
        (2..=6).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

fn is_language(value: &str) -> bool {
    if value == "auto" {
        return true;
    }
    let mut parts = value.split('-');
    let primary = parts.next().unwrap_or("");
    if !(2..=3).contains(&primary.len()) || !primary.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(region) => {
            (2..=8).contains(&region.len())
                && region
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
                && parts.next().is_none()
        }
    }
}

fn is_windows_absolute(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

fn is_unc_path(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("\\\\") else {
        return false;
    };
    let Some((server, rest)) = rest.split_once('\\') else {
        return false;
    };
    !server.is_empty() && !rest.split('\\').next().unwrap_or("").is_empty()
}

fn is_dashboard_widget(value: &str) -> bool {
    matches!(
        value,
        "quick-info" | "recent-operations" | "storage-overview" | "favorites"
    )
}
