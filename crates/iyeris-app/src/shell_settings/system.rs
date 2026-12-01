//! Settings controls that act outside the window (v3 Data, Startup, Advanced and About items):
//! settings files, thumbnail cache, login start, minimize to tray, updates, shell integration,
//! hardware acceleration, logs, diagnostics, dangerous options, licenses and About links.
//! The work itself lives in `shell::system_actions`.

use iyeris_core::autostart::AutostartStatus;
use iyeris_core::settings_v4::UpdateChannel;
use rune::tok::{Theme, type_};
use rune::{El, Tx, col, el, row, text};

use super::preferences::{button, choice_row, confirm_row, heading};
use super::{SettingsConfirm, control};
use crate::shell::BrowserState;
use crate::shell::system_actions::{
    GITHUB_URL, HELP_URL, LUCIDE_URL, ROSIE_URL, SEVEN_ZIP_URL, SUPPORT_URL, SystemJob,
};

const UPDATE_CHANNEL_CHOICES: &[(UpdateChannel, &str, &str)] = &[
    (UpdateChannel::Auto, "Auto", "settings-update-channel-auto"),
    (
        UpdateChannel::Stable,
        "Stable",
        "settings-update-channel-stable",
    ),
    (UpdateChannel::Beta, "Beta", "settings-update-channel-beta"),
];

fn help(key: &'static str, message: impl Into<String>, theme: &Theme) -> El {
    let message = message.into();
    text(message.clone())
        .key(key)
        .role("label")
        .label(message)
        .font(type_::LABEL)
        .color(theme.text_secondary)
        .w_full()
        .wrap()
}

fn button_row(key: &'static str, label: &'static str) -> El {
    row()
        .key(key)
        .role("group")
        .label(label)
        .w_full()
        .gap(6.0)
        .scroll_x()
}

/// The last system action's result, shown in each category that starts one.
pub(super) fn status_line(state: &BrowserState, theme: &Theme) -> Option<El> {
    let status = state.system.status.as_ref()?;
    Some(
        text(status.text.clone())
            .key("settings-system-status")
            .role("status")
            .label(status.text.clone())
            .focusable(true)
            .font(type_::LABEL)
            .color(theme.text)
            .w_full()
            .wrap(),
    )
}

fn with_status(section: El, state: &BrowserState, theme: &Theme) -> El {
    match status_line(state, theme) {
        Some(status) => section.child(status),
        None => section,
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Data: settings folder, export/import, thumbnail cache.
pub(super) fn data_controls(state: &BrowserState, theme: &Theme) -> El {
    let system = &state.system;
    let cache = match system.cache_size {
        Some(bytes) => format!("Thumbnail cache: {}", format_bytes(bytes)),
        None => "Thumbnail cache: calculating…".to_owned(),
    };
    let section = col()
        .key("settings-system-data-controls")
        .w_full()
        .gap(6.0)
        .child(heading(
            "Settings file",
            "settings-settings-file-heading",
            theme,
        ))
        .child(
            button_row("settings-settings-file-buttons", "Settings file")
                .child(button(
                    "settings-open-settings-folder",
                    "Open Settings Folder",
                    "Open Settings Folder",
                    !system.is_busy(SystemJob::OpenSettingsFolder),
                    |state: &mut BrowserState, _tx: &mut Tx| state.open_settings_folder(),
                    theme,
                ))
                .child(button(
                    "settings-export-settings",
                    "Export Settings",
                    "Export Settings",
                    !system.is_busy(SystemJob::ExportSettings),
                    |state: &mut BrowserState, tx: &mut Tx| state.export_settings(tx),
                    theme,
                ))
                .child(button(
                    "settings-import-settings",
                    "Import Settings",
                    "Import Settings",
                    !system.is_busy(SystemJob::ImportSettings),
                    |state: &mut BrowserState, tx: &mut Tx| state.import_settings(tx),
                    theme,
                )),
        )
        .child(heading(
            "Thumbnails",
            "settings-thumbnail-cache-heading",
            theme,
        ))
        .child(
            text(cache.clone())
                .key("settings-thumbnail-cache-size")
                .role("status")
                .label(cache)
                .font(type_::LABEL)
                .color(theme.text),
        )
        .child(button(
            "settings-clear-thumbnail-cache",
            "Clear Thumbnail Cache",
            "Clear Thumbnail Cache",
            !system.is_busy(SystemJob::ClearThumbnailCache),
            |state: &mut BrowserState, _tx: &mut Tx| state.clear_thumbnail_cache(),
            theme,
        ));
    with_status(section, state, theme)
}

/// Startup: start on login and minimize to tray.
pub(super) fn startup_controls(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let settings = &state.settings;
    let login_note = match state.system.autostart {
        Some(AutostartStatus::Stale) => Some(
            "A login item from another IYERIS install exists. Turn Start on Login off and on to point it at this one.",
        ),
        _ => None,
    };
    let mut section = col()
        .key("settings-system-startup-controls")
        .w_full()
        .gap(6.0)
        .child(heading("System", "settings-system-startup-heading", theme))
        .child(
            button_row("settings-system-startup-toggles", "System startup")
                .child(control(
                    "Start on Login",
                    "settings-start-on-login-toggle",
                    settings.start_on_login,
                    |state| state.set_start_on_login(!state.settings.start_on_login),
                    theme,
                    dark,
                ))
                .child(control(
                    "Minimize to Tray",
                    "settings-minimize-to-tray-toggle",
                    settings.minimize_to_tray,
                    |state| {
                        state.settings.minimize_to_tray = !state.settings.minimize_to_tray;
                        state.persist_settings();
                    },
                    theme,
                    dark,
                )),
        )
        .child(help(
            "settings-minimize-to-tray-help",
            "Closing a window keeps IYERIS running in the menu bar or tray. Applies to windows opened after the change.",
            theme,
        ));
    let login_status = match state.system.autostart {
        Some(AutostartStatus::Enabled) => "Login item: on",
        Some(AutostartStatus::Stale) => "Login item: points at another install",
        Some(AutostartStatus::Disabled) => "Login item: off",
        None => "Login item: checking…",
    };
    section = section.child(
        text(login_status)
            .key("settings-start-on-login-status")
            .role("status")
            .label(login_status)
            .font(type_::LABEL)
            .color(theme.text_secondary),
    );
    if let Some(note) = login_note {
        section = section.child(help("settings-start-on-login-stale", note, theme));
    }
    with_status(section, state, theme)
}

/// Advanced: updates, shell integration, hardware acceleration, troubleshooting, dangerous options.
pub(super) fn advanced_controls(state: &BrowserState, theme: &Theme, dark: bool) -> El {
    let settings = &state.settings;
    let system = &state.system;
    let checking = system.is_busy(SystemJob::CheckUpdates);
    let mut updates = col()
        .key("settings-updates-controls")
        .w_full()
        .gap(6.0)
        .child(heading("Updates", "settings-updates-heading", theme))
        .child(
            button_row("settings-updates-toggles", "Update options").child(control(
                "Automatic Update Checks",
                "settings-auto-check-updates-toggle",
                settings.auto_check_updates,
                |state| {
                    state.settings.auto_check_updates = !state.settings.auto_check_updates;
                    state.persist_settings();
                },
                theme,
                dark,
            )),
        )
        .child(choice_row(
            "settings-update-channel-controls",
            "Update channel",
            UPDATE_CHANNEL_CHOICES,
            Some(settings.update_channel),
            |state: &mut BrowserState, value: UpdateChannel| state.set_update_channel(value),
            theme,
            dark,
        ))
        .child(help(
            "settings-update-channel-help",
            "Auto follows the installed build: beta builds check the beta channel.",
            theme,
        ));
    let mut update_buttons = button_row("settings-update-buttons", "Update actions").child(button(
        "settings-check-updates",
        "Check for Updates",
        if checking {
            "Checking…"
        } else {
            "Check for Updates"
        },
        !checking,
        |state: &mut BrowserState, _tx: &mut Tx| state.start_update_check(false),
        theme,
    ));
    if let Some(check) = &system.update {
        if check.has_update {
            update_buttons = update_buttons.child(button(
                "settings-download-update",
                "Download Update",
                "Download Update",
                true,
                |state: &mut BrowserState, _tx: &mut Tx| state.open_update_download(),
                theme,
            ));
        }
        let summary = crate::shell::system_actions::update_summary(check);
        updates = updates.child(
            text(summary.clone())
                .key("settings-update-summary")
                .role("status")
                .label(summary)
                .font(type_::LABEL)
                .color(theme.text)
                .w_full()
                .wrap(),
        );
    }
    updates = updates.child(update_buttons);

    let (installed, integration_message) = match &system.integration {
        Some((installed, message)) => (Some(*installed), message.clone()),
        None => (None, "Checking system integration…".to_owned()),
    };
    let integration_busy = system.is_busy(SystemJob::InstallIntegration)
        || system.is_busy(SystemJob::UninstallIntegration);
    let integration = col()
        .key("settings-native-integration-controls")
        .w_full()
        .gap(6.0)
        .child(heading(
            "System integration",
            "settings-native-integration-heading",
            theme,
        ))
        .child(
            text(integration_message.clone())
                .key("settings-native-integration-status")
                .role("status")
                .label(integration_message)
                .font(type_::LABEL)
                .color(theme.text),
        )
        .child(
            button_row("settings-native-integration-buttons", "System integration")
                .child(button(
                    "settings-native-integration-install",
                    "Install Open in IYERIS",
                    "Install",
                    !integration_busy && installed == Some(false),
                    |state: &mut BrowserState, _tx: &mut Tx| state.set_native_integration(true),
                    theme,
                ))
                .child(button(
                    "settings-native-integration-uninstall",
                    "Uninstall Open in IYERIS",
                    "Uninstall",
                    !integration_busy && installed == Some(true),
                    |state: &mut BrowserState, _tx: &mut Tx| state.set_native_integration(false),
                    theme,
                )),
        )
        .child(help(
            "settings-native-integration-help",
            "Adds \"Open in IYERIS\" to Finder services, the Explorer folder menu, or Linux file manager menus.",
            theme,
        ));

    let performance = col()
        .key("settings-performance-controls")
        .w_full()
        .gap(6.0)
        .child(heading("Performance", "settings-performance-heading", theme))
        .child(
            button_row("settings-performance-toggles", "Performance").child(control(
                "Disable Hardware Acceleration",
                "settings-disable-hardware-acceleration-toggle",
                settings.disable_hardware_acceleration,
                |state| {
                    state.settings.disable_hardware_acceleration =
                        !state.settings.disable_hardware_acceleration;
                    state.persist_settings();
                },
                theme,
                dark,
            )),
        )
        .child(help(
            "settings-disable-hardware-acceleration-help",
            "Saved with your settings. IYERIS 4 always draws with the GPU for now, so this has no effect yet.",
            theme,
        ));

    let troubleshooting = col()
        .key("settings-troubleshooting-controls")
        .w_full()
        .gap(6.0)
        .child(heading(
            "Troubleshooting",
            "settings-troubleshooting-heading",
            theme,
        ))
        .child(
            button_row("settings-troubleshooting-buttons", "Troubleshooting")
                .child(button(
                    "settings-open-logs",
                    "Open Logs Folder",
                    "Open Logs Folder",
                    !system.is_busy(SystemJob::OpenLogs),
                    |state: &mut BrowserState, _tx: &mut Tx| state.open_logs_folder(),
                    theme,
                ))
                .child(button(
                    "settings-export-diagnostics",
                    "Export Diagnostics",
                    "Export Diagnostics",
                    !system.is_busy(SystemJob::ExportDiagnostics),
                    |state: &mut BrowserState, tx: &mut Tx| state.export_diagnostics(tx),
                    theme,
                )),
        );

    let mut dangerous = col()
        .key("settings-dangerous-options-controls")
        .w_full()
        .gap(6.0)
        .child(
            button_row("settings-dangerous-options-toggles", "Dangerous options").child(control(
                "Show Dangerous Options",
                "settings-dangerous-options-toggle",
                settings.show_dangerous_options,
                |state| {
                    state.settings.show_dangerous_options = !state.settings.show_dangerous_options;
                    if !state.settings.show_dangerous_options
                        && state.settings_ui.pending_confirm
                            == Some(SettingsConfirm::RestartAsAdmin)
                    {
                        state.settings_ui.pending_confirm = None;
                    }
                    state.persist_settings();
                },
                theme,
                dark,
            )),
        );
    if settings.show_dangerous_options {
        dangerous = dangerous
            .child(button(
                "settings-restart-admin",
                "Restart as Administrator",
                "Restart as Administrator",
                !system.is_busy(SystemJob::RestartAsAdmin),
                |state: &mut BrowserState, tx: &mut Tx| {
                    state.settings_ui.pending_confirm = Some(SettingsConfirm::RestartAsAdmin);
                    tx.focus_when_shown("settings-restart-admin-cancel", true);
                },
                theme,
            ))
            .child(help(
                "settings-restart-admin-help",
                "Runs IYERIS with administrator rights. Changes made as administrator can affect system files.",
                theme,
            ));
        if state.settings_ui.pending_confirm == Some(SettingsConfirm::RestartAsAdmin) {
            dangerous = dangerous.child(confirm_row(
                "settings-restart-admin-confirm-row",
                "Restart IYERIS as administrator?".to_owned(),
                (
                    "settings-restart-admin-confirm",
                    "Confirm restart as administrator",
                ),
                |state: &mut BrowserState, _tx: &mut Tx| state.restart_as_admin(),
                "settings-restart-admin-cancel",
                theme,
            ));
        }
    }

    let section = col()
        .key("settings-system-advanced-controls")
        .w_full()
        .gap(10.0)
        .child(updates)
        .child(integration)
        .child(performance)
        .child(troubleshooting)
        .child(dangerous);
    with_status(section, state, theme)
}

/// About: project links, licenses and credits.
pub(super) fn about_controls(state: &BrowserState, theme: &Theme) -> El {
    let link = |key: &'static str, label: &'static str, action: fn(&mut BrowserState, &mut Tx)| {
        button(key, label, label, true, action, theme)
    };
    let mut section = col()
        .key("settings-about-links-controls")
        .w_full()
        .gap(6.0)
        .child(
            button_row("settings-about-links", "About links")
                .child(link("settings-about-github", "GitHub", |state, _| {
                    state.open_link(GITHUB_URL)
                }))
                .child(link("settings-about-help", "Help", |state, _| {
                    state.open_link(HELP_URL)
                }))
                .child(link("settings-about-support", "Support", |state, _| {
                    state.open_link(SUPPORT_URL)
                }))
                .child(link("settings-about-licenses", "Licenses", |state, _| {
                    state.show_licenses()
                })),
        )
        .child(
            button_row("settings-about-credits", "Credits")
                .child(link("settings-about-rosie", "rosie.run", |state, _| {
                    state.open_link(ROSIE_URL)
                }))
                .child(link("settings-about-lucide", "Lucide icons", |state, _| {
                    state.open_link(LUCIDE_URL)
                }))
                .child(link("settings-about-7zip", "7-Zip", |state, _| {
                    state.open_link(SEVEN_ZIP_URL)
                })),
        );
    if state.system.licenses_open
        && let Some(licenses) = &state.system.licenses
    {
        section = section.child(
            col()
                .key("settings-licenses-panel")
                .role("region")
                .label("Licenses")
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(heading("Licenses", "settings-licenses-heading", theme))
                        .child(el().grow(1.0))
                        .child(link("settings-licenses-copy", "Copy", |state, tx| {
                            if let Some(text) = &state.system.licenses {
                                tx.copy(text.clone());
                            }
                        }))
                        .child(link("settings-licenses-close", "Close", |state, _| {
                            state.system.licenses_open = false
                        })),
                )
                .child(
                    el().key("settings-licenses-text")
                        .w_full()
                        .h(220.0)
                        .scroll(rune::ScrollSpec {
                            stick_bottom: false,
                        })
                        .padding(8.0)
                        .radius(rune::tok::radius::MD)
                        .border(1.0, theme.card_border)
                        .child(
                            text(licenses.clone())
                                .font(type_::LABEL)
                                .color(theme.text)
                                .w_full()
                                .wrap(),
                        ),
                ),
        );
    }
    with_status(section, state, theme)
}
