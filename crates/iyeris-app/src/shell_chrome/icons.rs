//! Fixed-view-box vector icons for compact browser toolbar controls.

use rune::Icon;

pub(crate) static ARROW_LEFT: Icon = Icon {
    name: "iyeris-toolbar-arrow-left",
    view: 24.0,
    body: r#"<path d="M19 12H5M11 6l-6 6 6 6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(crate) static ARROW_RIGHT: Icon = Icon {
    name: "iyeris-toolbar-arrow-right",
    view: 24.0,
    body: r#"<path d="M5 12h14m-6-6 6 6-6 6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(crate) static ARROW_UP: Icon = Icon {
    name: "iyeris-toolbar-arrow-up",
    view: 24.0,
    body: r#"<path d="M12 19V5m-6 6 6-6 6 6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(crate) static HOME: Icon = Icon {
    name: "iyeris-toolbar-home",
    view: 24.0,
    body: r#"<path d="m3.5 10.5 8.5-7 8.5 7M5.5 9.5v10h13v-10M9.5 19.5v-6h5v6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(crate) static SEARCH: Icon = Icon {
    name: "iyeris-toolbar-search",
    view: 24.0,
    body: r#"<circle cx="10.8" cy="10.8" r="6.5" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="m15.6 15.6 4.3 4.3" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

pub(crate) static COMMANDS: Icon = Icon {
    name: "iyeris-toolbar-commands",
    view: 24.0,
    body: r#"<rect x="3.5" y="4.5" width="17" height="15" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M7 8h2m3 0h2m3 0h1M7 12h2m3 0h2m3 0h1M8 16h8" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

pub(crate) static SHOW_HIDDEN: Icon = Icon {
    name: "iyeris-toolbar-show-hidden",
    view: 24.0,
    body: r#"<path d="M2.8 12s3.2-5.3 9.2-5.3 9.2 5.3 9.2 5.3-3.2 5.3-9.2 5.3S2.8 12 2.8 12Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><circle cx="12" cy="12" r="2.5" fill="none" stroke="currentColor" stroke-width="1.8"/>"#,
};

pub(crate) static LIST: Icon = Icon {
    name: "iyeris-toolbar-list",
    view: 24.0,
    body: r#"<path d="M9 6h11M9 12h11M9 18h11" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/><circle cx="4.5" cy="6" r=".9" fill="currentColor"/><circle cx="4.5" cy="12" r=".9" fill="currentColor"/><circle cx="4.5" cy="18" r=".9" fill="currentColor"/>"#,
};

pub(crate) static GRID: Icon = Icon {
    name: "iyeris-toolbar-grid",
    view: 24.0,
    body: r#"<rect x="3.5" y="3.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="13.5" y="3.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="3.5" y="13.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="13.5" y="13.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/>"#,
};

pub(crate) static COLUMNS: Icon = Icon {
    name: "iyeris-toolbar-columns",
    view: 24.0,
    body: r#"<rect x="3.5" y="4" width="5" height="16" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="10" y="4" width="5" height="16" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="16.5" y="4" width="4" height="16" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/>"#,
};

pub(crate) static SIDEBAR_EXPANDED: Icon = Icon {
    name: "iyeris-toolbar-sidebar-expanded",
    view: 24.0,
    body: r#"<rect x="3.5" y="4" width="17" height="16" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M9 4v16" stroke="currentColor" stroke-width="1.8"/>"#,
};

pub(crate) static SIDEBAR_COLLAPSED: Icon = Icon {
    name: "iyeris-toolbar-sidebar-collapsed",
    view: 24.0,
    body: r#"<rect x="3.5" y="4" width="17" height="16" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M8 4v16m6-8 3-3m-3 3 3 3" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(crate) static INSPECTOR: Icon = Icon {
    name: "iyeris-toolbar-inspector",
    view: 24.0,
    body: r#"<rect x="3.5" y="4" width="17" height="16" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M13 4v16" stroke="currentColor" stroke-width="1.8"/><circle cx="17" cy="9" r="1.1" fill="currentColor"/><path d="M17 12v4" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

pub(crate) static DASHBOARD: Icon = Icon {
    name: "iyeris-toolbar-dashboard",
    view: 24.0,
    body: r#"<rect x="3.5" y="3.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="13.5" y="3.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="3.5" y="13.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="13.5" y="13.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/>"#,
};

pub(crate) static MORE: Icon = Icon {
    name: "iyeris-toolbar-more",
    view: 24.0,
    body: r#"<circle cx="5" cy="12" r="1.6" fill="currentColor"/><circle cx="12" cy="12" r="1.6" fill="currentColor"/><circle cx="19" cy="12" r="1.6" fill="currentColor"/>"#,
};

pub(crate) static EDIT_ADDRESS: Icon = Icon {
    name: "iyeris-toolbar-edit-address",
    view: 24.0,
    body: r#"<path d="M4 16.5 15.5 5a2.1 2.1 0 0 1 3 3L7 19.5l-4 1 1-4Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="m13.5 7 3.5 3.5" stroke="currentColor" stroke-width="1.8"/>"#,
};
