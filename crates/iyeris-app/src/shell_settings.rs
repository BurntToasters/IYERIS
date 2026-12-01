//! Settings controls for fields already persisted by the v4 settings model.
//!
//! # Failure modes
//!
//! - Sort controls may not reorder/persist; `settings-panel-controls` checks visible order and saved v4 settings.
//! - Hidden/recent controls may change only the panel; check listing, sidebar, and persistence after each action.
//! - Writes may lose unrelated v4 values or edit v3; sentinel bookmark/recent/theme/indexer/startup values detect this.
//! - Descending sort may put folders after files; check the folder-first order.
//! - Checksum defaults may be unclear, fail to persist, or be ignored by Properties after restart;
//!   verify each algorithm and known digest before and after restart.
//! - Per-file overrides may replace the default, or default changes may drop auto-checksum;
//!   compare saved values for both preferences.
//! - Short windows/large text may clip Close/settings; check 640x550, bounded body, and keyboard indexing access.
//! - Refresh/keyboard input may reset settings scroll or focus; check `settings-panel-scroll` and the focused target.
//! - Auto-checksum may not be opt-in, its `<10 MiB` limit may be misstated, or its toggle may change the default algorithm.
//! - Git badges/errors may survive disable/navigation or overwrite action status;
//!   include-untracked and branch preferences may fail to persist or refresh.
//! - Local file clipboard must work with fallback off and win over OS payloads.
//! - OS reads must not happen during render or when disabled; empty, text, and failed data must not paste.
//! - Toolbar, context, and keyboard Paste share eligibility and keep destination/action guards.
//! - The accessible `globalClipboard` preference must persist without replacing unrelated settings.
//! - Clipboard placement may shift indexer/checksum targets offscreen; preserve their geometry and keyboard-scroll access.
//! - Display, Layout, and Preview controls may clip at 800/1200 px or ignore pointer/keyboard
//!   activation after search. Verify focus, viewport bounds, persisted values, and rendered layout.

mod indexing;
mod preferences;
mod system;

use std::rc::Rc;

use iyeris_core::settings_v4::{
    ChecksumAlgorithm, FileConflictBehavior, PreviewPanelPosition, SortBy, SortOrder, ViewMode,
};
use rune::tok::{self, Theme, type_};
use rune::{El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};

use crate::shell::BrowserState;
use crate::shell_chrome::{Glass, GlassExt};
use crate::shell_shortcuts::editor;
use crate::shell_theme_editor;
use crate::shell_tour;

const CHECKSUM_ALGORITHMS: [(ChecksumAlgorithm, &str, &str); 5] = [
    (
        ChecksumAlgorithm::Sha256,
        "SHA-256",
        "settings-checksum-algo-sha256",
    ),
    (ChecksumAlgorithm::Md5, "MD5", "settings-checksum-algo-md5"),
    (
        ChecksumAlgorithm::Blake3,
        "BLAKE3",
        "settings-checksum-algo-blake3",
    ),
    (
        ChecksumAlgorithm::Sha512,
        "SHA-512",
        "settings-checksum-algo-sha512",
    ),
    (
        ChecksumAlgorithm::Crc32,
        "CRC32",
        "settings-checksum-algo-crc32",
    ),
];

const SETTINGS_PANEL_HEADING_SPACE: f32 = 128.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingsCategory {
    #[default]
    Appearance,
    View,
    Accessibility,
    Startup,
    Data,
    Indexing,
    Advanced,
    About,
}

impl SettingsCategory {
    const ALL: [Self; 8] = [
        Self::Appearance,
        Self::View,
        Self::Accessibility,
        Self::Startup,
        Self::Data,
        Self::Indexing,
        Self::Advanced,
        Self::About,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::View => "View",
            Self::Accessibility => "Accessibility",
            Self::Startup => "Startup",
            Self::Data => "Data",
            Self::Indexing => "File Indexing",
            Self::Advanced => "Advanced",
            Self::About => "About",
        }
    }

    const fn id(self) -> &'static str {
        match self {
            Self::Appearance => "appearance",
            Self::View => "view",
            Self::Accessibility => "accessibility",
            Self::Startup => "startup",
            Self::Data => "data",
            Self::Indexing => "indexing",
            Self::Advanced => "advanced",
            Self::About => "about",
        }
    }

    const fn heading_key(self) -> &'static str {
        match self {
            Self::Appearance => "settings-category-appearance-heading",
            Self::View => "settings-category-view-heading",
            Self::Accessibility => "settings-category-accessibility-heading",
            Self::Startup => "settings-category-startup-heading",
            Self::Data => "settings-category-data-heading",
            Self::Indexing => "settings-category-indexing-heading",
            Self::Advanced => "settings-category-advanced-heading",
            Self::About => "settings-category-about-heading",
        }
    }

    fn tab_key(self) -> String {
        format!("settings-category-{}", self.id())
    }
}

/// A destructive Settings action waiting for its confirming press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsConfirm {
    ClearBookmarks,
    ResetSettings,
    RestartAsAdmin,
}

#[derive(Default)]
pub(crate) struct SettingsUiState {
    pub(crate) category: SettingsCategory,
    pub(crate) query: TextEdit,
    pub(crate) search_category: Option<SettingsCategory>,
    pub(crate) pending_confirm: Option<SettingsConfirm>,
}

#[derive(Clone, Copy)]
struct SearchEntry {
    category: SettingsCategory,
    target: &'static str,
    terms: &'static str,
}

const SEARCH_ENTRIES: &[SearchEntry] = &[
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "theme-editor-open",
        terms: "theme appearance color colour accent background light dark",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-syntax-highlighting-toggle",
        terms: "syntax highlighting code color editor preview",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-auto-play-videos-toggle",
        terms: "automatically autoplay play videos preview",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-use-system-theme-toggle",
        terms: "match system theme follow operating system light dark appearance",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-dark",
        terms: "color theme cobalt dark",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-default",
        terms: "color theme charcoal default",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-light",
        terms: "color theme light",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-nord",
        terms: "color theme nord",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-catppuccin",
        terms: "color theme catppuccin",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-dracula",
        terms: "color theme dracula",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-solarized",
        terms: "color theme solarized",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-github",
        terms: "color theme github dark",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-theme-custom",
        terms: "color theme custom",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-liquid-glass-toggle",
        terms: "liquid glass mode translucent blur style",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-folder-icon-style-outline",
        terms: "folder icon style outline",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-folder-icon-style-filled",
        terms: "folder icon style filled",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-folder-icon-style-colored",
        terms: "folder icon style colored",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-folder-icon-style-monochrome",
        terms: "folder icon style monochrome",
    },
    SearchEntry {
        category: SettingsCategory::Appearance,
        target: "settings-themed-icons-toggle",
        terms: "themed icons follow theme colors",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-sort-name",
        terms: "sort name order files",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-sort-type",
        terms: "sort type kind file type",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-sort-size",
        terms: "sort size large small",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-sort-date",
        terms: "sort date modified newest oldest",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-order-asc",
        terms: "sort order ascending asc",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-order-desc",
        terms: "sort order descending desc",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-hidden-toggle",
        terms: "hidden files show folders display dotfiles",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-show-file-extensions-toggle",
        terms: "file extensions suffix",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-show-file-checkboxes-toggle",
        terms: "checkboxes selection multiple",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-recent-toggle",
        terms: "recent files history view sidebar hide display",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-folder-tree-toggle",
        terms: "folder tree sidebar folders directory hierarchy",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-hover-card-toggle",
        terms: "file hover details card tooltip",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-view-list",
        terms: "list view mode",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-view-grid",
        terms: "grid view mode",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "dual-pane-toggle",
        terms: "dual pane two panel split",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-utility-dashboard-toggle",
        terms: "utility dashboard home drawer bottom selection permissions checksums",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-preview-position-right",
        terms: "preview right side panel",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-preview-position-bottom",
        terms: "preview bottom side panel",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-view-column",
        terms: "column view mode layout miller",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-grid-columns-auto",
        terms: "grid columns layout count auto",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-grid-columns-2",
        terms: "grid columns layout count two",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-grid-columns-3",
        terms: "grid columns layout count three",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-grid-columns-4",
        terms: "grid columns layout count four",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-grid-columns-5",
        terms: "grid columns layout count five",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-grid-columns-6",
        terms: "grid columns layout count six",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-max-thumbnail-size-decrease",
        terms: "max thumbnail size limit mb smaller generate thumbnails",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-max-thumbnail-size-increase",
        terms: "max thumbnail size limit mb larger generate thumbnails",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-max-preview-size-decrease",
        terms: "max preview file size limit mb smaller preview",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-max-preview-size-increase",
        terms: "max preview file size limit mb larger preview",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-icon-size-decrease",
        terms: "icon size smaller thumbnails glyphs",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-icon-size-increase",
        terms: "icon size larger thumbnails glyphs",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-compact-file-info-toggle",
        terms: "compact file info details list density",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-use-legacy-tree-spacing-toggle",
        terms: "legacy tree spacing folder tree indentation",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-thumbnail-quality-low",
        terms: "thumbnail quality compression jpeg faster smaller",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-thumbnail-quality-medium",
        terms: "thumbnail quality compression jpeg balanced",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-thumbnail-quality-high",
        terms: "thumbnail quality compression jpeg slower larger",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-nav-transition-duration-decrease",
        terms: "navigation transition speed duration animation",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-nav-transition-duration-increase",
        terms: "navigation transition speed duration animation",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-operation-animation-duration-decrease",
        terms: "file operation animation speed duration motion",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-operation-animation-duration-increase",
        terms: "file operation animation speed duration motion",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-operation-panel-collapsed-toggle",
        terms: "operation queue panel collapsed file operations progress",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-max-directory-history-decrease",
        terms: "maximum directory history items back forward",
    },
    SearchEntry {
        category: SettingsCategory::View,
        target: "settings-max-directory-history-increase",
        terms: "maximum directory history items back forward",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-large-text-toggle",
        terms: "large text bigger font size reading",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-bold-text-toggle",
        terms: "bold text font weight thicker",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-visible-focus-toggle",
        terms: "visible focus keyboard ring indicator outline navigation",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-high-contrast-toggle",
        terms: "high contrast colors visibility color",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-reduce-motion-toggle",
        terms: "reduce motion animation transition movement",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-reduce-transparency-toggle",
        terms: "reduce transparency glass blur solid background",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-ui-density-compact",
        terms: "ui density compact spacing layout",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-ui-density-default",
        terms: "ui density default spacing layout",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-ui-density-larger",
        terms: "ui density larger spacing layout",
    },
    SearchEntry {
        category: SettingsCategory::Accessibility,
        target: "settings-use-system-font-size-toggle",
        terms: "system font size text scale accessibility",
    },
    SearchEntry {
        category: SettingsCategory::Startup,
        target: "settings-enable-tabs-toggle",
        terms: "enable tabs startup open folders tabbed browsing disable",
    },
    SearchEntry {
        category: SettingsCategory::Startup,
        target: "settings-startup-path-value",
        terms: "startup folder path home open last folder reopen restore",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-confirm-file-operations",
        terms: "confirm file operations delete move rename safety",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-file-conflict-behavior-ask",
        terms: "file conflict ask rename skip overwrite copy move",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-global-clipboard-toggle",
        terms: "clipboard copy paste files system external",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-search-history-toggle",
        terms: "search history recent queries navigation save",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-search-history-max-decrease",
        terms: "maximum recent searches history limit",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-search-history-max-increase",
        terms: "maximum recent searches history limit",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-search-history-clear",
        terms: "clear search history recent queries",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-clear-bookmarks",
        terms: "clear bookmarks remove all saved folders",
    },
    SearchEntry {
        category: SettingsCategory::Indexing,
        target: "settings-global-content-search",
        terms: "global content search file contents home inside text",
    },
    SearchEntry {
        category: SettingsCategory::Indexing,
        target: "settings-indexer-enable",
        terms: "file indexing indexer enable indexed locations search fast background",
    },
    SearchEntry {
        category: SettingsCategory::Indexing,
        target: "settings-indexer-rebuild",
        terms: "rebuild refresh search index",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-git-status-toggle",
        terms: "git status branch repository vcs indicators badges",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-native-menu-toggle",
        terms: "native application menu bar restart desktop menubar file edit view",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-git-untracked-toggle",
        terms: "git untracked files status performance fast mode",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-git-branch-toggle",
        terms: "git branch status bar",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-auto-checksum-toggle",
        terms: "checksum hash automatic calculate hashcode file size",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-checksum-algo-sha256",
        terms: "default checksum algorithm sha256",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-checksum-algo-md5",
        terms: "default checksum algorithm md5",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-checksum-algo-blake3",
        terms: "default checksum algorithm blake3",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-checksum-algo-sha512",
        terms: "default checksum algorithm sha512",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-checksum-algo-crc32",
        terms: "default checksum algorithm crc32",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-shortcuts-open",
        terms: "keyboard shortcuts key bindings",
    },
    SearchEntry {
        category: SettingsCategory::Startup,
        target: "settings-start-on-login-toggle",
        terms: "start on login launch at login autostart startup boot system",
    },
    SearchEntry {
        category: SettingsCategory::Startup,
        target: "settings-minimize-to-tray-toggle",
        terms: "minimize to tray menu bar close keep running background",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-open-settings-folder",
        terms: "open settings folder data location config",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-export-settings",
        terms: "export settings backup save json",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-import-settings",
        terms: "import settings restore load json",
    },
    SearchEntry {
        category: SettingsCategory::Data,
        target: "settings-clear-thumbnail-cache",
        terms: "clear thumbnail cache size storage",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-auto-check-updates-toggle",
        terms: "automatic updates auto check update",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-update-channel-auto",
        terms: "update channel beta stable auto release",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-check-updates",
        terms: "check for updates update now version",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-native-integration-install",
        terms: "system integration open in iyeris finder service explorer context menu shell",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-disable-hardware-acceleration-toggle",
        terms: "disable hardware acceleration gpu graphics rendering performance",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-open-logs",
        terms: "open logs folder troubleshooting debug",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-export-diagnostics",
        terms: "export diagnostics troubleshooting report support",
    },
    SearchEntry {
        category: SettingsCategory::Advanced,
        target: "settings-dangerous-options-toggle",
        terms: "dangerous options restart as administrator admin elevated",
    },
    SearchEntry {
        category: SettingsCategory::About,
        target: "settings-about-github",
        terms: "github source code repository",
    },
    SearchEntry {
        category: SettingsCategory::About,
        target: "settings-about-help",
        terms: "help faq documentation",
    },
    SearchEntry {
        category: SettingsCategory::About,
        target: "settings-about-support",
        terms: "support donate contact",
    },
    SearchEntry {
        category: SettingsCategory::About,
        target: "settings-about-licenses",
        terms: "licenses open source third party credits",
    },
    SearchEntry {
        category: SettingsCategory::About,
        target: "settings-about-replay",
        terms: "about version application release guided tour replay help onboarding walkthrough tutorial",
    },
    SearchEntry {
        category: SettingsCategory::About,
        target: "settings-reset-settings",
        terms: "reset settings defaults restore factory",
    },
];

pub(crate) fn panel(
    state: &BrowserState,
    theme: &Theme,
    dark: bool,
    available_height: f32,
) -> Option<El> {
    if state.shortcuts_editor.open {
        return editor::panel(state, theme);
    }
    if !state.settings_panel_open {
        return None;
    }

    let mut sort_by = row()
        .key("settings-sort-controls")
        .w_full()
        .gap(6.0)
        .scroll_x();
    for (sort, label, key) in [
        (SortBy::Name, "Name", "settings-sort-name"),
        (SortBy::Type, "Type", "settings-sort-type"),
        (SortBy::Size, "Size", "settings-sort-size"),
        (SortBy::Date, "Date", "settings-sort-date"),
    ] {
        sort_by = sort_by.child(control(
            label,
            key,
            state.settings.sort_by == sort,
            move |state| state.set_sort_by(sort),
            theme,
            dark,
        ));
    }

    let mut sort_order = row().key("settings-order-controls").w_full().gap(6.0);
    for (order, label, key) in [
        (SortOrder::Asc, "Ascending", "settings-order-asc"),
        (SortOrder::Desc, "Descending", "settings-order-desc"),
    ] {
        sort_order = sort_order.child(control(
            label,
            key,
            state.settings.sort_order == order,
            move |state| state.set_sort_order(order),
            theme,
            dark,
        ));
    }

    let appearance = row()
        .key("settings-appearance-controls")
        .w_full()
        .gap(6.0)
        .scroll_x();
    let appearance = appearance
        .child(control(
            "Syntax highlighting",
            "settings-syntax-highlighting-toggle",
            state.settings.enable_syntax_highlighting,
            |state| {
                state.settings.enable_syntax_highlighting =
                    !state.settings.enable_syntax_highlighting;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(shell_theme_editor::settings_entry(theme))
        .child(control(
            "Auto-Play Videos",
            "settings-auto-play-videos-toggle",
            state.settings.auto_play_videos,
            |state| {
                state.settings.auto_play_videos = !state.settings.auto_play_videos;
                state.persist_settings();
            },
            theme,
            dark,
        ));

    let view_controls = col()
        .key("settings-display-controls")
        .role("group")
        .label("Display, layout, and Preview settings")
        .w_full()
        .gap(5.0)
        .child(
            text("Display")
                .key("settings-view-display-heading")
                .role("heading")
                .label("Display")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(control(
            "Show hidden files",
            "settings-hidden-toggle",
            state.settings.show_hidden_files,
            |state| state.set_hidden(!state.settings.show_hidden_files),
            theme,
            dark,
        ))
        .child(control(
            "Show file extensions",
            "settings-show-file-extensions-toggle",
            state.settings.show_file_extensions,
            |state| {
                state.settings.show_file_extensions = !state.settings.show_file_extensions;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "Show file checkboxes",
            "settings-show-file-checkboxes-toggle",
            state.settings.show_file_checkboxes,
            |state| {
                state.settings.show_file_checkboxes = !state.settings.show_file_checkboxes;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "Show recent files",
            "settings-recent-toggle",
            state.settings.show_recent_files,
            |state| state.set_recent_files_visible(!state.settings.show_recent_files),
            theme,
            dark,
        ))
        .child(control(
            "Show folder tree",
            "settings-folder-tree-toggle",
            state.settings.show_folder_tree,
            |state| state.set_folder_tree_visible(!state.settings.show_folder_tree),
            theme,
            dark,
        ))
        .child(control(
            "File Hover Details",
            "settings-hover-card-toggle",
            state.settings.show_file_hover_card,
            |state| {
                state.settings.show_file_hover_card = !state.settings.show_file_hover_card;
                if !state.settings.show_file_hover_card {
                    state.clear_hover_card();
                }
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(
            text("Layout")
                .key("settings-view-layout-heading")
                .role("heading")
                .label("Layout")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(control(
            "List",
            "settings-view-list",
            state.view_mode() == ViewMode::List,
            |state| state.set_view_mode(ViewMode::List),
            theme,
            dark,
        ))
        .child(control(
            "Grid",
            "settings-view-grid",
            state.view_mode() == ViewMode::Grid,
            |state| state.set_view_mode(ViewMode::Grid),
            theme,
            dark,
        ))
        .child(control(
            "Column",
            "settings-view-column",
            state.view_mode() == ViewMode::Column,
            |state| state.set_view_mode(ViewMode::Column),
            theme,
            dark,
        ))
        .child(control(
            "Dual pane",
            "dual-pane-toggle",
            state.settings.dual_pane_enabled,
            |state| state.set_dual_pane_enabled(!state.settings.dual_pane_enabled),
            theme,
            dark,
        ))
        .child(control(
            "Show Utility Dashboard",
            "settings-utility-dashboard-toggle",
            state.settings.show_utility_dashboard,
            |state| state.set_utility_dashboard_enabled(!state.settings.show_utility_dashboard),
            theme,
            dark,
        ));
    // Preview pane is the last View group so the preview buttons stay reachable at the bottom of
    // the scroll region; any control added below them would push them out of reach.
    let preview_pane = col()
        .key("settings-preview-pane-controls")
        .w_full()
        .gap(5.0)
        .child(
            text("Preview pane")
                .key("settings-view-preview-heading")
                .role("heading")
                .label("Preview pane")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(control(
            "Preview Right",
            "settings-preview-position-right",
            state.settings.preview_panel_position == PreviewPanelPosition::Right,
            |state| {
                state.settings.preview_panel_position = PreviewPanelPosition::Right;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "Preview Bottom",
            "settings-preview-position-bottom",
            state.settings.preview_panel_position == PreviewPanelPosition::Bottom,
            |state| {
                state.settings.preview_panel_position = PreviewPanelPosition::Bottom;
                state.persist_settings();
            },
            theme,
            dark,
        ));

    let data_controls = row()
        .key("settings-data-controls")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Confirm file operations",
            "settings-confirm-file-operations",
            state.settings.confirm_file_operations,
            |state| {
                state.settings.confirm_file_operations = !state.settings.confirm_file_operations;
                state.persist_settings();
            },
            theme,
            dark,
        ));

    let tabs_controls = row()
        .key("settings-tabs-controls")
        .role("group")
        .label("Tabs")
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text("Tabs")
                .key("settings-tabs-label")
                .role("label")
                .label("Tabs")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(control(
            "Enable Tabs",
            "settings-enable-tabs-toggle",
            state.settings.enable_tabs,
            |state| state.set_tabs_enabled(!state.settings.enable_tabs),
            theme,
            dark,
        ))
        .child(el().grow(1.0));

    let mut conflict_behavior = row()
        .key("settings-file-conflict-controls")
        .role("group")
        .label("File conflict behavior")
        .w_full()
        .gap(6.0)
        .scroll_x();
    for (behavior, label, key) in [
        (
            FileConflictBehavior::Ask,
            "Ask Each Time",
            "settings-file-conflict-behavior-ask",
        ),
        (
            FileConflictBehavior::Rename,
            "Auto-Rename",
            "settings-file-conflict-behavior-rename",
        ),
        (
            FileConflictBehavior::Skip,
            "Skip",
            "settings-file-conflict-behavior-skip",
        ),
        (
            FileConflictBehavior::Overwrite,
            "Overwrite",
            "settings-file-conflict-behavior-overwrite",
        ),
    ] {
        conflict_behavior = conflict_behavior.child(control(
            label,
            key,
            state.settings.file_conflict_behavior == behavior,
            move |state| {
                if state.settings.file_conflict_behavior == behavior {
                    return;
                }
                state.settings.file_conflict_behavior = behavior;
                state.persist_settings();
            },
            theme,
            dark,
        ));
    }

    let clipboard = row()
        .key("settings-clipboard-controls")
        .role("group")
        .label("Clipboard settings")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Enable global clipboard",
            "settings-global-clipboard-toggle",
            state.settings.global_clipboard,
            |state| {
                state.settings.global_clipboard = !state.settings.global_clipboard;
                state.persist_settings();
            },
            theme,
            dark,
        ));

    let git_status = row()
        .key("settings-git-status-controls")
        .role("group")
        .label("Git status settings")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Enable Git status",
            "settings-git-status-toggle",
            state.settings.enable_git_status,
            |state| {
                state.settings.enable_git_status = !state.settings.enable_git_status;
                state.persist_settings();
                state.refresh_git_status(true);
            },
            theme,
            dark,
        ))
        .child(control(
            "Include untracked files",
            "settings-git-untracked-toggle",
            state.settings.git_include_untracked,
            |state| {
                state.settings.git_include_untracked = !state.settings.git_include_untracked;
                state.persist_settings();
                state.refresh_git_status(true);
            },
            theme,
            dark,
        ))
        .child(control(
            "Show Git branch",
            "settings-git-branch-toggle",
            state.settings.status_bar_items.git_branch,
            |state| {
                state.settings.status_bar_items.git_branch =
                    !state.settings.status_bar_items.git_branch;
                state.persist_settings();
                state.refresh_git_status(true);
            },
            theme,
            dark,
        ));

    let search = row()
        .key("settings-search-controls")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Enable Home folder content search",
            "settings-global-content-search",
            state.settings.global_content_search,
            |state| state.set_global_content_search(!state.settings.global_content_search),
            theme,
            dark,
        ));

    let history_max = search_history_max(state.settings.max_search_history_items);
    let search_history = row()
        .key("settings-search-history-controls")
        .role("group")
        .label("Search history settings")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Enable search history",
            "settings-search-history-toggle",
            state.settings.enable_search_history,
            |state| {
                state.settings.enable_search_history = !state.settings.enable_search_history;
                if !state.settings.enable_search_history {
                    state.close_search_history();
                }
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(history_step_control(
            "Decrease maximum recent searches",
            "settings-search-history-max-decrease",
            history_max <= 1,
            false,
            theme,
            |state| {
                state.settings.max_search_history_items =
                    (search_history_max(state.settings.max_search_history_items) - 1).max(1);
                state
                    .settings
                    .search_history
                    .truncate(state.settings.max_search_history_items as usize);
                state.persist_settings();
            },
        ))
        .child(
            text(format!("Maximum recent searches: {history_max}"))
                .key("settings-search-history-max-value")
                .role("status")
                .label(format!("Maximum recent searches: {history_max}"))
                .font(type_::LABEL)
                .color(theme.text)
                .center(),
        )
        .child(history_step_control(
            "Increase maximum recent searches",
            "settings-search-history-max-increase",
            history_max >= 20,
            false,
            theme,
            |state| {
                state.settings.max_search_history_items =
                    (search_history_max(state.settings.max_search_history_items) + 1).min(20);
                state.persist_settings();
            },
        ))
        .child(history_clear_control(
            !state.settings.enable_search_history || state.settings.search_history.is_empty(),
            theme,
        ));

    let mut checksum_algorithms = row()
        .key("settings-checksum-controls")
        .role("group")
        .label("Default checksum algorithm")
        .w_full()
        .gap(6.0)
        .scroll_x();
    for (algorithm, label, key) in CHECKSUM_ALGORITHMS {
        checksum_algorithms = checksum_algorithms.child(control(
            label,
            key,
            state.settings.default_checksum_algorithm == algorithm,
            move |state| {
                if state.settings.default_checksum_algorithm == algorithm {
                    return;
                }
                state.settings.default_checksum_algorithm = algorithm;
                state.persist_settings();
            },
            theme,
            dark,
        ));
    }
    let auto_checksum = control(
        "Automatically calculate checksums",
        "settings-auto-checksum-toggle",
        state.settings.enable_auto_checksum,
        |state| {
            state.settings.enable_auto_checksum = !state.settings.enable_auto_checksum;
            state.persist_settings();
        },
        theme,
        dark,
    );

    let native_menu = row()
        .key("settings-native-menu-controls")
        .role("group")
        .label("Native application menu")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(control(
            "Native App Menu",
            "settings-native-menu-toggle",
            state.settings.native_menu_enabled,
            |state| {
                state.settings.native_menu_enabled = !state.settings.native_menu_enabled;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(
            text("Menu bar changes apply after restart. Tray actions are independent.")
                .key("settings-native-menu-restart-help")
                .role("label")
                .label("Menu bar changes apply after restart. Tray actions are independent.")
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );

    let accessibility = row()
        .key("settings-accessibility-controls")
        .role("group")
        .label("Accessibility")
        .w_full()
        .gap(6.0)
        .scroll_x()
        .child(control(
            "Large text",
            "settings-large-text-toggle",
            state.settings.large_text,
            |state| {
                state.settings.large_text = !state.settings.large_text;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "Bold text",
            "settings-bold-text-toggle",
            state.settings.bold_text,
            |state| {
                state.settings.bold_text = !state.settings.bold_text;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "Visible focus",
            "settings-visible-focus-toggle",
            state.settings.visible_focus,
            |state| {
                state.settings.visible_focus = !state.settings.visible_focus;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "High contrast",
            "settings-high-contrast-toggle",
            state.settings.high_contrast,
            |state| {
                state.settings.high_contrast = !state.settings.high_contrast;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "Reduce motion",
            "settings-reduce-motion-toggle",
            state.settings.reduce_motion,
            |state| {
                state.settings.reduce_motion = !state.settings.reduce_motion;
                state.persist_settings();
            },
            theme,
            dark,
        ))
        .child(control(
            "Reduce transparency",
            "settings-reduce-transparency-toggle",
            state.settings.reduce_transparency,
            |state| {
                state.settings.reduce_transparency = !state.settings.reduce_transparency;
                state.persist_settings();
            },
            theme,
            dark,
        ));

    let about = col()
        .key("settings-about-panel")
        .role("group")
        .label("About IYERIS")
        .w_full()
        .gap(6.0)
        .child(
            text(format!("Version {}", env!("CARGO_PKG_VERSION")))
                .key("settings-about-version")
                .role("label")
                .label(format!("Version {}", env!("CARGO_PKG_VERSION")))
                .font(type_::LABEL)
                .color(theme.text),
        )
        .child(
            el().key("settings-about-replay")
                .role("button")
                .label("Replay Guided Tour")
                .focusable(true)
                .h(32.0)
                .px(10.0)
                .center()
                .radius(tok::radius::SM)
                .fill(theme.control_off)
                .border(1.0, theme.card_border)
                .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
                    shell_tour::start_from_settings(state, tx);
                })
                .child(
                    text("Replay Guided Tour")
                        .font(type_::LABEL)
                        .color(theme.text),
                ),
        );

    let close = control(
        "Close",
        "settings-close",
        false,
        |state| state.close_settings_panel(),
        theme,
        dark,
    );
    let title = row()
        .key("settings-panel-heading")
        .w_full()
        .center_y()
        .gap(8.0)
        .child(text("Settings").font(type_::LABEL).color(theme.text))
        .child(preferences::quick_toggles(state, theme, dark))
        .child(close);

    let all_matches = matching_settings(&state.settings_ui.query.text);
    let matches: Vec<_> = all_matches
        .iter()
        .copied()
        .filter(|entry| {
            state
                .settings_ui
                .search_category
                .is_none_or(|category| entry.category == category)
        })
        .collect();
    let result_label = if state.settings_ui.query.text.trim().is_empty() {
        "Search settings".to_owned()
    } else {
        format!(
            "{} result{}",
            matches.len(),
            if matches.len() == 1 { "" } else { "s" }
        )
    };
    let search_input = text_input(&state.settings_ui.query, type_::BODY)
        .key("settings-search-field")
        .label("Search settings")
        .single_line()
        .grow(1.0)
        .min_w(120.0)
        .h(32.0)
        .color(theme.text)
        .placeholder("Search settings", theme.text_secondary)
        .on_edit(|state: &mut BrowserState| &mut state.settings_ui.query)
        .on_input_change(|state: &mut BrowserState, _| {
            state.settings_ui.search_category = None;
        })
        .on_input_key(|state: &mut BrowserState, event, tx| match event.key {
            Key::Escape => {
                state.settings_ui.query.clear();
                state.settings_ui.search_category = None;
                tx.focus("settings-search-field", true);
                true
            }
            Key::Enter => jump_to_first_match(state, tx),
            _ => false,
        });
    let search_count = el()
        .key("settings-search-count")
        .role("button")
        .label(if matches.is_empty() {
            result_label.clone()
        } else {
            format!("{result_label} · Focus first result")
        })
        .focusable(true)
        .disabled(matches.is_empty())
        .h(32.0)
        .px(10.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.control_off)
        .border(1.0, theme.card_border)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            jump_to_first_match(state, tx);
        })
        .child(text(result_label).font(type_::LABEL).color(theme.text));
    let search_row = row()
        .key("settings-search-row")
        .w_full()
        .h(34.0)
        .gap(6.0)
        .center_y()
        .child(search_input)
        .child(search_count);
    let search_row = if state.settings_ui.query.text.trim().is_empty() {
        search_row
    } else {
        search_row.child(
            el().key("settings-search-clear")
                .role("button")
                .label("Clear settings search")
                .focusable(true)
                .h(32.0)
                .px(10.0)
                .center()
                .radius(tok::radius::SM)
                .fill(theme.control_off)
                .border(1.0, theme.card_border)
                .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
                    state.settings_ui.query.clear();
                    state.settings_ui.search_category = None;
                    tx.focus("settings-search-field", true);
                })
                .child(text("Clear").font(type_::LABEL).color(theme.text)),
        )
    };
    let category_tabs = category_tabs(state, theme, &all_matches);

    let body_height = (available_height - SETTINGS_PANEL_HEADING_SPACE).max(0.0);
    let active_category_content = match state.settings_ui.category {
        SettingsCategory::Appearance => col()
            .gap(6.0)
            .child(category_heading(SettingsCategory::Appearance, theme))
            .child(appearance)
            .child(preferences::appearance_controls(state, theme, dark)),
        SettingsCategory::View => col()
            .gap(6.0)
            .child(category_heading(SettingsCategory::View, theme))
            .child(text("Sort by").font(type_::LABEL).color(theme.text_secondary))
            .child(sort_by)
            .child(sort_order)
            .child(view_controls)
            .child(preferences::view_controls(state, theme, dark))
            .child(preview_pane)
            .child(
                text("Folders are always listed before files.")
                    .key("settings-folders-first")
                    .role("label")
                    .label("Folders are always listed before files.")
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            ),
        SettingsCategory::Accessibility => col()
            .gap(6.0)
            .child(category_heading(SettingsCategory::Accessibility, theme))
            .child(accessibility)
            .child(preferences::accessibility_controls(state, theme, dark)),
        SettingsCategory::Startup => col()
            .w_full()
            .gap(6.0)
            .child(category_heading(SettingsCategory::Startup, theme))
            .child(tabs_controls)
            .child(preferences::startup_controls(state, theme))
            .child(system::startup_controls(state, theme, dark)),
        SettingsCategory::Data => col()
            .gap(6.0)
            .child(category_heading(SettingsCategory::Data, theme))
            .child(data_controls)
            .child(
                text("File conflict behavior")
                    .key("settings-file-conflict-behavior-heading")
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            )
            .child(conflict_behavior)
            .child(
                text("Choose how Copy and Move handle an existing item at the destination.")
                    .key("settings-file-conflict-behavior-help")
                    .role("label")
                    .label("Choose how Copy and Move handle an existing item at the destination.")
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            )
            .child(clipboard)
            .child(search_history)
            .child(preferences::clear_bookmarks_controls(state, theme))
            .child(system::data_controls(state, theme)),
        SettingsCategory::Indexing => col()
            .gap(6.0)
            .child(category_heading(SettingsCategory::Indexing, theme))
            .child(text("Search").font(type_::LABEL).color(theme.text_secondary))
            .child(search)
            .child(indexing::controls(state, theme, dark)),
        SettingsCategory::Advanced => col()
            .gap(6.0)
            .child(category_heading(SettingsCategory::Advanced, theme))
            .child(native_menu)
            .child(
                text("Git status")
                    .key("settings-git-status-heading")
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            )
            .child(git_status)
            .child(text("Checksums").font(type_::LABEL).color(theme.text_secondary))
            .child(checksum_algorithms)
            .child(
                text("Default for new checksum calculations. Change the algorithm in Inspector or Properties.")
                    .key("settings-checksum-help")
                    .role("label")
                    .label("Default for new checksum calculations. Change the algorithm in Inspector or Properties.")
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            )
            .child(auto_checksum)
            .child(
                text("Auto-checksum runs only when this window is focused and Inspector is open, for selected regular files smaller than 10 MiB.")
                    .key("settings-auto-checksum-help")
                    .role("label")
                    .label("Auto-checksum runs only when this window is focused and Inspector is open, for selected regular files smaller than 10 MiB.")
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            )
            .child(shortcut_control(theme))
            .child(system::advanced_controls(state, theme, dark)),
        SettingsCategory::About => col()
            .gap(6.0)
            .child(category_heading(SettingsCategory::About, theme))
            .child(about)
            .child(system::about_controls(state, theme))
            .child(preferences::reset_controls(state, theme)),
    };
    let body_content = if state.settings_ui.query.text.trim().is_empty() {
        el().key(format!(
            "settings-category-{}-panel",
            state.settings_ui.category.id()
        ))
        .role("tabpanel")
        .label(state.settings_ui.category.label())
        .w_full()
        .child(active_category_content)
    } else if matches.is_empty() {
        text("No settings match this search.")
            .key("settings-search-empty")
            .role("status")
            .label("No settings match this search")
            .font(type_::LABEL)
            .color(theme.text_secondary)
    } else {
        search_results(&matches, theme)
    };
    let settings_body = col()
        .key("settings-panel-scroll")
        .role("region")
        .label("Settings options")
        .w_full()
        .gap(6.0)
        .child(body_content)
        .max_h(body_height)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    Some(
        col()
            .key("settings-panel")
            .role("region")
            .label("Browser settings")
            .w_full()
            .max_h(available_height)
            .min_h(0.0)
            .px(12.0)
            .py(8.0)
            .gap(6.0)
            .glass(state, theme.card, Glass::Modal)
            .child(title)
            .child(search_row)
            .child(category_tabs)
            .child(settings_body),
    )
}

fn search_history_max(value: i64) -> i64 {
    if value == 0 { 5 } else { value.clamp(1, 20) }
}

pub(crate) fn handle_key(state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if !state.settings_panel_open {
        return false;
    }
    let Some(focused) = tx.focused() else {
        return false;
    };
    let Some(current) = SettingsCategory::ALL
        .iter()
        .position(|category| category.tab_key() == focused)
    else {
        return false;
    };
    let next = match event.key {
        Key::Left | Key::Up => {
            (current + SettingsCategory::ALL.len() - 1) % SettingsCategory::ALL.len()
        }
        Key::Right | Key::Down => (current + 1) % SettingsCategory::ALL.len(),
        _ => return false,
    };
    let category = SettingsCategory::ALL[next];
    if state.settings_ui.query.text.trim().is_empty() {
        state.settings_ui.category = category;
    } else {
        state.settings_ui.search_category = Some(category);
    }
    tx.focus(category.tab_key(), true);
    true
}

fn matching_settings(query: &str) -> Vec<SearchEntry> {
    let words: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    SEARCH_ENTRIES
        .iter()
        .copied()
        .filter(|entry| {
            let haystack = format!(
                "{} {} {}",
                setting_label(entry.target),
                entry.terms,
                entry.category.label()
            )
            .to_lowercase();
            words.iter().all(|word| haystack.contains(word))
        })
        .collect()
}

fn jump_to_first_match(state: &mut BrowserState, tx: &mut Tx) -> bool {
    let matches = matching_settings(&state.settings_ui.query.text);
    let matches: Vec<_> = matches
        .into_iter()
        .filter(|entry| {
            state
                .settings_ui
                .search_category
                .is_none_or(|category| entry.category == category)
        })
        .collect();
    if matches.is_empty() {
        return true;
    }
    tx.focus_when_shown("settings-search-result-0", true);
    true
}

fn select_category(state: &mut BrowserState, category: SettingsCategory, tx: &mut Tx) {
    if state.settings_ui.query.text.trim().is_empty() {
        state.settings_ui.category = category;
        tx.focus(category.tab_key(), true);
    } else {
        state.settings_ui.search_category = Some(category);
        let has_matches = matching_settings(&state.settings_ui.query.text)
            .iter()
            .any(|entry| entry.category == category);
        if has_matches {
            tx.focus_when_shown("settings-search-result-0", true);
        } else {
            tx.focus(category.tab_key(), true);
        }
    }
}

fn category_tabs(state: &BrowserState, theme: &Theme, matches: &[SearchEntry]) -> El {
    let searching = !state.settings_ui.query.text.trim().is_empty();
    let mut tabs = row()
        .key("settings-categories")
        .role(if searching { "group" } else { "tablist" })
        .label(if searching {
            "Filter settings results by category"
        } else {
            "Settings categories"
        })
        .w_full()
        .h(34.0)
        .gap(4.0)
        .center_y()
        .scroll_x();
    if searching {
        let selected = state.settings_ui.search_category.is_none();
        let count = matches.len();
        tabs = tabs.child(
            el().key("settings-search-category-all")
                .role("button")
                .label(format!(
                    "All categories, {count} result{}",
                    if count == 1 { "" } else { "s" }
                ))
                .focusable(true)
                .checked(selected)
                .h(30.0)
                .px(9.0)
                .center()
                .radius(tok::radius::SM)
                .fill(if selected {
                    theme.indicator
                } else {
                    theme.control_off
                })
                .border(1.0, theme.card_border)
                .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
                    state.settings_ui.search_category = None;
                    tx.focus_when_shown("settings-search-result-0", true);
                })
                .child(
                    text(format!("All ({count})"))
                        .font(type_::LABEL)
                        .color(if selected { theme.knob } else { theme.text }),
                ),
        );
    }
    for category in SettingsCategory::ALL {
        let category_count = matches
            .iter()
            .filter(|entry| entry.category == category)
            .count();
        let selected = if searching {
            state.settings_ui.search_category == Some(category)
        } else {
            state.settings_ui.category == category
        };
        let role = if searching { "button" } else { "tab" };
        let label = if searching {
            format!(
                "{}, {category_count} result{}",
                category.label(),
                if category_count == 1 { "" } else { "s" }
            )
        } else {
            category.label().to_owned()
        };
        let visible_label = if searching {
            format!("{} ({category_count})", category.label())
        } else {
            category.label().to_owned()
        };
        tabs = tabs.child(
            el().key(category.tab_key())
                .role(role)
                .label(label)
                .focusable(searching || selected)
                .checked(selected)
                .h(30.0)
                .px(9.0)
                .center()
                .radius(tok::radius::SM)
                .fill(if selected {
                    theme.indicator
                } else {
                    theme.control_off
                })
                .border(1.0, theme.card_border)
                .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
                    select_category(state, category, tx);
                })
                .child(text(visible_label).font(type_::LABEL).color(if selected {
                    theme.knob
                } else {
                    theme.text
                })),
        );
    }
    tabs
}

fn search_results(matches: &[SearchEntry], theme: &Theme) -> El {
    let mut results = col()
        .key("settings-search-results")
        .role("region")
        .label("Matching settings")
        .w_full()
        .gap(4.0);
    for (index, entry) in matches.iter().copied().enumerate() {
        let label = setting_label(entry.target);
        let accessible_label = format!("{label}, {}", entry.category.label());
        results = results.child(
            el().key(format!("settings-search-result-{index}"))
                .role("button")
                .label(accessible_label)
                .focusable(true)
                .h(34.0)
                .px(10.0)
                .center_y()
                .radius(tok::radius::SM)
                .fill(theme.control_off)
                .border(1.0, theme.card_border)
                .on_key(move |state: &mut BrowserState, event, tx| {
                    if event.key == Key::Enter {
                        activate_search_result(state, entry, tx);
                        true
                    } else {
                        false
                    }
                })
                .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| {
                    activate_search_result(state, entry, tx);
                })
                .child(
                    text(format!("{label} · {}", entry.category.label()))
                        .font(type_::LABEL)
                        .color(theme.text),
                ),
        );
    }
    results
}

fn activate_search_result(state: &mut BrowserState, entry: SearchEntry, tx: &mut Tx) {
    state.settings_ui.category = entry.category;
    state.settings_ui.query.clear();
    state.settings_ui.search_category = None;
    tx.scroll_into_view_in("settings-panel-scroll", entry.target);
    tx.focus_when_shown(entry.target, true);
}

fn setting_label(target: &str) -> &'static str {
    match target {
        "theme-editor-open" => "Theme Editor",
        "settings-syntax-highlighting-toggle" => "Syntax highlighting",
        "settings-sort-name" => "Sort by Name",
        "settings-sort-type" => "Sort by Type",
        "settings-sort-size" => "Sort by Size",
        "settings-sort-date" => "Sort by Date",
        "settings-order-asc" => "Ascending order",
        "settings-order-desc" => "Descending order",
        "settings-hidden-toggle" => "Show hidden files",
        "settings-show-file-extensions-toggle" => "Show file extensions",
        "settings-show-file-checkboxes-toggle" => "Show file checkboxes",
        "settings-recent-toggle" => "Show recent files",
        "settings-folder-tree-toggle" => "Show folder tree",
        "settings-hover-card-toggle" => "File Hover Details",
        "settings-view-list" => "List view",
        "settings-view-grid" => "Grid view",
        "dual-pane-toggle" => "Dual pane",
        "settings-utility-dashboard-toggle" => "Show Utility Dashboard",
        "settings-preview-position-right" => "Preview on right",
        "settings-preview-position-bottom" => "Preview at bottom",
        "settings-auto-play-videos-toggle" => "Auto-Play Videos",
        "settings-large-text-toggle" => "Large text",
        "settings-bold-text-toggle" => "Bold text",
        "settings-visible-focus-toggle" => "Visible focus",
        "settings-high-contrast-toggle" => "High contrast",
        "settings-reduce-motion-toggle" => "Reduce motion",
        "settings-reduce-transparency-toggle" => "Reduce transparency",
        "settings-enable-tabs-toggle" => "Enable tabs",
        "settings-confirm-file-operations" => "Confirm file operations",
        "settings-file-conflict-behavior-ask" => "File conflict behavior",
        "settings-global-clipboard-toggle" => "Enable global clipboard",
        "settings-search-history-toggle" => "Enable search history",
        "settings-search-history-max-decrease" => "Decrease maximum recent searches",
        "settings-search-history-max-increase" => "Increase maximum recent searches",
        "settings-search-history-clear" => "Clear search history",
        "settings-global-content-search" => "Enable Home folder content search",
        "settings-indexer-enable" => "File indexing",
        "settings-indexer-rebuild" => "Rebuild search index",
        "settings-git-status-toggle" => "Enable Git status",
        "settings-native-menu-toggle" => "Native App Menu",
        "settings-git-untracked-toggle" => "Include untracked files",
        "settings-git-branch-toggle" => "Show Git branch",
        "settings-auto-checksum-toggle" => "Automatically calculate checksums",
        "settings-checksum-algo-sha256" => "Default checksum algorithm",
        "settings-checksum-algo-md5" => "MD5 checksum",
        "settings-checksum-algo-blake3" => "BLAKE3 checksum",
        "settings-checksum-algo-sha512" => "SHA-512 checksum",
        "settings-checksum-algo-crc32" => "CRC32 checksum",
        "settings-shortcuts-open" => "Keyboard shortcuts",
        "settings-about-replay" => "Replay Guided Tour",
        "settings-start-on-login-toggle" => "Start on Login",
        "settings-minimize-to-tray-toggle" => "Minimize to Tray",
        "settings-open-settings-folder" => "Open Settings Folder",
        "settings-export-settings" => "Export Settings",
        "settings-import-settings" => "Import Settings",
        "settings-clear-thumbnail-cache" => "Clear Thumbnail Cache",
        "settings-auto-check-updates-toggle" => "Automatic Update Checks",
        "settings-update-channel-auto" => "Update channel",
        "settings-check-updates" => "Check for Updates",
        "settings-native-integration-install" => "System integration",
        "settings-disable-hardware-acceleration-toggle" => "Disable Hardware Acceleration",
        "settings-open-logs" => "Open Logs Folder",
        "settings-export-diagnostics" => "Export Diagnostics",
        "settings-dangerous-options-toggle" => "Show Dangerous Options",
        "settings-about-github" => "GitHub",
        "settings-about-help" => "Help",
        "settings-about-support" => "Support",
        "settings-about-licenses" => "Licenses",
        "settings-use-system-theme-toggle" => "Match System Theme",
        "settings-theme-dark" => "Theme: Cobalt",
        "settings-theme-default" => "Theme: Charcoal",
        "settings-theme-light" => "Theme: Light",
        "settings-theme-nord" => "Theme: Nord",
        "settings-theme-catppuccin" => "Theme: Catppuccin",
        "settings-theme-dracula" => "Theme: Dracula",
        "settings-theme-solarized" => "Theme: Solarized",
        "settings-theme-github" => "Theme: GitHub Dark",
        "settings-theme-custom" => "Theme: Custom",
        "settings-liquid-glass-toggle" => "Liquid Glass Mode",
        "settings-folder-icon-style-outline" => "Folder icon style: Outline",
        "settings-folder-icon-style-filled" => "Folder icon style: Filled",
        "settings-folder-icon-style-colored" => "Folder icon style: Colored",
        "settings-folder-icon-style-monochrome" => "Folder icon style: Monochrome",
        "settings-themed-icons-toggle" => "Icons follow theme",
        "settings-view-column" => "Column view",
        "settings-grid-columns-auto" => "Grid columns: Auto",
        "settings-grid-columns-2" => "Grid columns: 2 columns",
        "settings-grid-columns-3" => "Grid columns: 3 columns",
        "settings-grid-columns-4" => "Grid columns: 4 columns",
        "settings-grid-columns-5" => "Grid columns: 5 columns",
        "settings-grid-columns-6" => "Grid columns: 6 columns",
        "settings-max-thumbnail-size-decrease" => "Decrease max thumbnail size",
        "settings-max-thumbnail-size-increase" => "Increase max thumbnail size",
        "settings-max-preview-size-decrease" => "Decrease max preview file size",
        "settings-max-preview-size-increase" => "Increase max preview file size",
        "settings-icon-size-decrease" => "Decrease icon size",
        "settings-icon-size-increase" => "Increase icon size",
        "settings-compact-file-info-toggle" => "Compact File Info",
        "settings-use-legacy-tree-spacing-toggle" => "Legacy Tree Spacing",
        "settings-thumbnail-quality-low" => "Thumbnail quality: Low",
        "settings-thumbnail-quality-medium" => "Thumbnail quality: Medium",
        "settings-thumbnail-quality-high" => "Thumbnail quality: High",
        "settings-nav-transition-duration-decrease" => "Decrease navigation transition speed",
        "settings-nav-transition-duration-increase" => "Increase navigation transition speed",
        "settings-operation-animation-duration-decrease" => {
            "Decrease file operation animation speed"
        }
        "settings-operation-animation-duration-increase" => {
            "Increase file operation animation speed"
        }
        "settings-operation-panel-collapsed-toggle" => "Collapse Operation Queue",
        "settings-max-directory-history-decrease" => "Decrease maximum directory history",
        "settings-max-directory-history-increase" => "Increase maximum directory history",
        "settings-ui-density-compact" => "UI density: Compact",
        "settings-ui-density-default" => "UI density: Default",
        "settings-ui-density-larger" => "UI density: Larger",
        "settings-use-system-font-size-toggle" => "Use System Font Size",
        "settings-startup-path-value" => "Startup folder",
        "settings-clear-bookmarks" => "Clear Bookmarks",
        "settings-reset-settings" => "Reset Settings",
        _ => "Setting",
    }
}

fn category_heading(category: SettingsCategory, theme: &Theme) -> El {
    text(category.label())
        .key(category.heading_key())
        .role("heading")
        .label(category.label())
        .font(type_::LABEL)
        .color(theme.text_secondary)
}

fn history_step_control(
    label: &'static str,
    key: &'static str,
    disabled: bool,
    checked: bool,
    theme: &Theme,
    action: impl Fn(&mut BrowserState) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .checked(checked)
        .h(30.0)
        .px(9.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if disabled {
            theme.text_secondary.alpha(0.12)
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press(move |state: &mut BrowserState| action(state))
        .child(
            text(match key {
                "settings-search-history-max-decrease" => "−",
                "settings-search-history-max-increase" => "+",
                _ => label,
            })
            .font(type_::LABEL)
            .color(if disabled {
                theme.text_secondary
            } else {
                theme.text
            }),
        )
}

fn history_clear_control(disabled: bool, theme: &Theme) -> El {
    el().key("settings-search-history-clear")
        .role("button")
        .label("Clear Search History")
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(if disabled {
            theme.text_secondary.alpha(0.12)
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            state.request_clear_search_history();
            tx.focus_when_shown("search-history-clear-cancel", true);
        })
        .child(text("Clear History").font(type_::LABEL).color(if disabled {
            theme.text_secondary
        } else {
            theme.text
        }))
}

fn control(
    label: &'static str,
    key: &'static str,
    checked: bool,
    action: impl Fn(&mut BrowserState) + 'static,
    theme: &Theme,
    _dark: bool,
) -> El {
    let action: Rc<dyn Fn(&mut BrowserState)> = Rc::new(action);
    let pointer_action = Rc::clone(&action);
    let keyboard_action = Rc::clone(&action);
    let fill = if checked {
        theme.indicator
    } else {
        theme.control_off
    };
    let foreground = if checked { theme.knob } else { theme.text };
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .checked(checked)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(fill)
        .on_key(move |state: &mut BrowserState, event, _tx| {
            if event.key == Key::Enter {
                keyboard_action(state);
                true
            } else {
                false
            }
        })
        .on_press(move |state: &mut BrowserState| pointer_action(state))
        .child(text(label).font(type_::LABEL).color(foreground))
}

fn shortcut_control(theme: &Theme) -> El {
    el().key("settings-shortcuts-open")
        .role("button")
        .label("Keyboard Shortcuts")
        .focusable(true)
        .checked(false)
        .h(30.0)
        .px(10.0)
        .radius(tok::radius::MD)
        .center()
        .fill(theme.control_off)
        .on_press_tx(|state: &mut BrowserState, tx: &mut Tx| {
            editor::open_from_settings(state);
            tx.focus_when_shown("shortcuts-editor-close", true);
        })
        .child(
            text("Keyboard Shortcuts")
                .font(type_::LABEL)
                .color(theme.text),
        )
}
