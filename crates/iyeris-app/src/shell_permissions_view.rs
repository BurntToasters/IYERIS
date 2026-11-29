//! Shared native permission controls for the Inspector and Full Properties panel.
//!
//! # Failure modes recorded before implementation
//!
//! - An edit is applied to a later Inspector selection or Properties item instead of the path
//!   whose permission values were displayed.
//! - Editing a checkbox or octal field changes file state before Apply, or Cancel leaves a draft
//!   that can be applied later.
//! - Invalid, decimal, empty, or out-of-range octal text is accepted, or the checkbox matrix and
//!   octal value display different modes.
//! - A failed save clears the draft, reports success, or hides the filesystem error.
//! - A Windows item shows editable POSIX controls, or read-only Windows attributes look editable;
//!   unsupported attributes are offered as writable controls.
//! - A symlink can submit a permission mutation even though the filesystem layer refuses it.
//! - The editor pushes existing checksum actions below their previous reach; keep it behind
//!   explicit Inspector and Security entries while preserving General Properties by default.
//! - At 800x500, large text, or the Inspector's narrow width, permission rows or Apply/Cancel
//!   become unreachable because scrolling or layout clips them.

use rune::tok::{self, Theme};
use rune::{El, Key, KeyEvent, Tx, col, el, row, text, text_input};

use crate::shell::BrowserState;
use crate::shell_chrome;
use crate::shell_permissions::{PermissionAttribute, PermissionSurface};

const PERMISSION_ROWS: [(&str, u32, u32, u32); 3] = [
    ("Owner", 0o400, 0o200, 0o100),
    ("Group", 0o040, 0o020, 0o010),
    ("Other", 0o004, 0o002, 0o001),
];

pub(crate) fn controls(state: &BrowserState, theme: &Theme, surface: PermissionSurface) -> El {
    let editor = &state.permission_editor;
    if editor.surface.is_some_and(|owner| owner != surface) {
        return el();
    }
    if editor.surface.is_none() && surface != PermissionSurface::Inspector {
        return el();
    }

    let prefix = match surface {
        PermissionSurface::Inspector => "inspector",
        PermissionSurface::Utility => "utility-dashboard",
        PermissionSurface::Properties => "property",
    };
    let title_key = format!("{prefix}-permissions-heading");
    let mut section = col()
        .key(format!("{prefix}-permissions-section"))
        .role("group")
        .label("Permissions")
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .child(
            text(if editor.is_windows {
                "Windows attributes"
            } else {
                "Permissions"
            })
            .key(title_key)
            .font(shell_chrome::small_style(state))
            .color(theme.text),
        );

    if editor.loading {
        section = section.child(status(
            state,
            theme,
            format!("{prefix}-permissions-loading"),
            "Loading permissions…",
            false,
        ));
    } else if editor.is_windows {
        if editor.attributes_available {
            section = section.child(windows_controls(state, theme, prefix));
        } else if editor.disabled_reason.is_none() {
            section = section.child(status(
                state,
                theme,
                format!("{prefix}-permissions-unavailable"),
                "Windows attributes are unavailable for this item.",
                false,
            ));
        }
    } else if editor.permissions_available {
        section = section.child(posix_controls(state, theme, prefix));
    } else if editor.disabled_reason.is_none() && editor.error.is_none() {
        section = section.child(status(
            state,
            theme,
            format!("{prefix}-permissions-unavailable"),
            "POSIX permissions are unavailable for this item.",
            false,
        ));
    }

    if let Some(reason) = editor.disabled_reason.as_deref()
        && !editor.loading
    {
        section = section.child(status(
            state,
            theme,
            format!("{prefix}-permissions-disabled"),
            reason,
            false,
        ));
    }
    if let Some(error) = editor.validation_error.as_deref() {
        section = section.child(status(
            state,
            theme,
            format!("{prefix}-permissions-validation-error"),
            error,
            true,
        ));
    }
    if let Some(error) = editor.error.as_deref() {
        section = section.child(status(
            state,
            theme,
            format!("{prefix}-permissions-error"),
            error,
            true,
        ));
    }
    if !editor.status.is_empty() && editor.error.is_none() && editor.validation_error.is_none() {
        section = section.child(status(
            state,
            theme,
            format!("{prefix}-permissions-status"),
            &editor.status,
            false,
        ));
    }

    if editor.can_edit && !editor.loading {
        let busy = editor.applying;
        let apply_disabled = busy || !editor.dirty || editor.validation_error.is_some();
        let action_prefix = if editor.is_windows { "attr" } else { "perm" };
        section = section.child(
            row()
                .key(format!("{prefix}-{action_prefix}-controls"))
                .w_full()
                .gap(6.0)
                .child(action_button(
                    state,
                    theme,
                    format!("{prefix}-{action_prefix}-apply"),
                    "Apply",
                    "Apply permission changes",
                    apply_disabled,
                    |state, _tx| state.apply_permission_changes(),
                ))
                .child(action_button(
                    state,
                    theme,
                    format!("{prefix}-{action_prefix}-cancel"),
                    "Cancel",
                    "Cancel permission changes",
                    busy,
                    {
                        let focus_key = format!("{prefix}-{action_prefix}-cancel");
                        move |state, tx| {
                            state.cancel_permission_changes();
                            tx.focus(&focus_key, true);
                        }
                    },
                )),
        );
    }

    section
}

fn posix_controls(state: &BrowserState, theme: &Theme, prefix: &str) -> El {
    let editor = &state.permission_editor;
    let disabled = !editor.can_edit || editor.applying || editor.loading;
    let mut matrix = col()
        .key(format!("{prefix}-perm-matrix"))
        .role("group")
        .label("Owner, group, and other read, write, and execute permissions")
        .w_full()
        .min_w(0.0)
        .gap(3.0)
        .child(
            row()
                .key(format!("{prefix}-perm-matrix-headings"))
                .w_full()
                .gap(4.0)
                .child(el().w(48.0).min_w(0.0))
                .child(permission_heading(state, theme, "R", "Read"))
                .child(permission_heading(state, theme, "W", "Write"))
                .child(permission_heading(state, theme, "X", "Execute")),
        );
    for (who, read_bit, write_bit, execute_bit) in PERMISSION_ROWS {
        let mut permission_row = row()
            .key(format!("{prefix}-perm-row-{}", who.to_ascii_lowercase()))
            .w_full()
            .gap(4.0)
            .center_y()
            .child(
                text(who)
                    .font(shell_chrome::small_style(state))
                    .color(theme.text)
                    .w(48.0)
                    .min_w(0.0),
            );
        for (action, bit) in [
            ("read", read_bit),
            ("write", write_bit),
            ("execute", execute_bit),
        ] {
            let key = format!("{prefix}-perm-{}-{action}", who.to_ascii_lowercase());
            let focus_key = key.clone();
            let checked = editor.mode_bits & bit != 0;
            permission_row = permission_row.child(permission_checkbox(
                state,
                theme,
                key,
                format!("{who} {action}"),
                checked,
                disabled,
                move |state, tx| {
                    state.set_permission_bit(bit, !checked);
                    tx.focus(&focus_key, true);
                },
            ));
        }
        matrix = matrix.child(permission_row);
    }

    let octal_label = format!("{prefix}-perm-octal-label");
    let octal_key = format!("{prefix}-perm-octal");
    let cancel_focus_key = format!("{prefix}-perm-cancel");
    let octal_input = text_input(&editor.octal_input, shell_chrome::body_style(state))
        .key(octal_key)
        .label("Octal permissions")
        .description(
            editor
                .validation_error
                .as_deref()
                .unwrap_or("Enter one to four octal digits, from 0 through 7."),
        )
        .invalid(editor.validation_error.is_some())
        .single_line()
        .w(64.0)
        .h(if state.settings.large_text {
            38.0
        } else {
            32.0
        })
        .color(theme.text)
        .disabled(disabled)
        .placeholder("755", theme.text_secondary)
        .on_edit(|state: &mut BrowserState| &mut state.permission_editor.octal_input)
        .on_input_change(|state: &mut BrowserState, _tx| {
            let value = state.permission_editor.octal_input.text.clone();
            state.set_permission_octal(value);
        })
        .on_input_key(
            move |state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                if event.key == Key::Escape {
                    state.cancel_permission_changes();
                    tx.focus(&cancel_focus_key, true);
                    true
                } else {
                    false
                }
            },
        );
    let input_row = row()
        .key(format!("{prefix}-perm-octal-row"))
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            text("Octal")
                .key(octal_label)
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        )
        .child(octal_input)
        .child(
            text(format!("0o{:03o}", editor.mode_bits & 0o777))
                .key(format!("{prefix}-perm-octal-value"))
                .label(format!("Mode 0o{:03o}", editor.mode_bits & 0o777))
                .font(shell_chrome::small_style(state))
                .color(theme.text_secondary),
        );
    matrix = matrix.child(input_row);
    let mode_text = format_mode(editor.mode_bits & 0o777);
    matrix = matrix.child(
        text(mode_text.clone())
            .key(format!("{prefix}-perm-rwx"))
            .role("status")
            .label(format!("Permission letters {mode_text}"))
            .font(shell_chrome::small_style(state))
            .color(theme.text_secondary)
            .w_full(),
    );
    matrix
}

fn windows_controls(state: &BrowserState, theme: &Theme, prefix: &str) -> El {
    let editor = &state.permission_editor;
    let disabled = !editor.can_edit || editor.applying || editor.loading;
    let mut controls = col()
        .key(format!("{prefix}-attr-controls"))
        .role("group")
        .label("Windows file attributes")
        .w_full()
        .min_w(0.0)
        .gap(3.0);
    for (key_part, visible, label, attribute, checked) in [
        (
            "readonly",
            "Read-only",
            "Windows read-only attribute",
            PermissionAttribute::ReadOnly,
            editor.read_only,
        ),
        (
            "hidden",
            "Hidden",
            "Windows hidden attribute",
            PermissionAttribute::Hidden,
            editor.hidden,
        ),
        (
            "system",
            "System",
            "Windows system attribute",
            PermissionAttribute::System,
            editor.system,
        ),
    ] {
        let key = format!("{prefix}-attr-{key_part}");
        let focus_key = key.clone();
        let checkbox = permission_checkbox(
            state,
            theme,
            key,
            label.to_owned(),
            checked,
            disabled,
            move |state, tx| {
                state.set_permission_attribute(attribute, !checked);
                tx.focus(&focus_key, true);
            },
        );
        controls = controls.child(
            row().w_full().gap(8.0).center_y().child(checkbox).child(
                text(visible)
                    .font(shell_chrome::small_style(state))
                    .color(theme.text),
            ),
        );
    }
    controls
}

fn permission_heading(state: &BrowserState, theme: &Theme, label: &'static str, full: &str) -> El {
    text(label)
        .label(full)
        .font(shell_chrome::small_style(state))
        .color(theme.text_secondary)
        .w(30.0)
        .min_w(0.0)
        .center()
}

fn permission_checkbox(
    state: &BrowserState,
    theme: &Theme,
    key: String,
    label: String,
    checked: bool,
    disabled: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .role("checkbox")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .checked(checked)
        .w(30.0)
        .h(if state.settings.large_text {
            38.0
        } else {
            30.0
        })
        .center()
        .radius(tok::radius::SM)
        .fill(if disabled {
            theme.text_secondary.alpha(0.12)
        } else if checked {
            theme.indicator
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press_tx(action)
        .child(
            text(if checked { "✓" } else { " " })
                .font(shell_chrome::small_style(state))
                .color(if checked && !disabled {
                    theme.knob
                } else {
                    theme.text_secondary
                }),
        )
}

fn action_button(
    state: &BrowserState,
    theme: &Theme,
    key: String,
    visible_label: &'static str,
    accessible_label: &'static str,
    disabled: bool,
    action: impl Fn(&mut BrowserState, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(accessible_label)
        .focusable(true)
        .disabled(disabled)
        .h(if state.settings.large_text {
            38.0
        } else {
            32.0
        })
        .grow(1.0)
        .min_w(0.0)
        .px(8.0)
        .center()
        .radius(tok::radius::MD)
        .fill(if disabled {
            theme.text_secondary.alpha(0.12)
        } else {
            theme.control_off
        })
        .border(1.0, theme.card_border)
        .on_press_tx(action)
        .child(
            text(visible_label)
                .font(shell_chrome::small_style(state))
                .color(if disabled {
                    theme.text_secondary
                } else {
                    theme.text
                }),
        )
}

fn status(state: &BrowserState, theme: &Theme, key: String, message: &str, alert: bool) -> El {
    let mut status = text(message.to_owned())
        .key(key)
        .role(if alert { "alert" } else { "status" })
        .label(message.to_owned())
        .font(shell_chrome::small_style(state))
        .color(theme.text_secondary)
        .w_full();
    if alert {
        status = status.color(theme.text);
    }
    status
}

fn format_mode(mode: u32) -> String {
    let mut letters = String::with_capacity(9);
    for bit in [
        0o400, 0o200, 0o100, 0o040, 0o020, 0o010, 0o004, 0o002, 0o001,
    ] {
        letters.push(if mode & bit == 0 {
            '-'
        } else if bit & 0o111 != 0 {
            'x'
        } else if bit & 0o222 != 0 {
            'w'
        } else {
            'r'
        });
    }
    letters
}
