//! Native, read-only archive preview content.
//!
//! Failure modes considered before implementation:
//! - Loading, unsupported, error, empty, and successful listings can look alike; render distinct
//!   states and retain the archive file details in each state.
//! - A summary can describe only the displayed rows; use the archive state's returned-entry totals.
//! - The 100-row display limit or core's listing ceiling can be mistaken for a full listing; report
//!   each remainder and say when totals cover only the bounded result.
//! - Duplicate names can collide in Rune reconciliation; derive row keys from stable source order.
//! - Long or control-character names can overwhelm or confuse the layout and accessibility tree;
//!   sanitize controls, truncate the visual name, and retain the safe full path in its label.
//! - Folder rows can imply they have a byte size; omit size text for folders.
//! - A narrow window can clip kind and size beside a long name; put row details on a second line.
//! - Keyboard users can reach the list but not move through it, or cannot dismiss the panel; make
//!   the scroll region focusable with page and boundary keys and retain the shell's Escape action.
//! - Preview can accidentally invoke archive mutations; this view has no create or extract actions.

use rune::tok::{Theme, type_};
use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, text};

use crate::shell::BrowserState;

const ARCHIVE_PREVIEW_SCROLL: &str = "archive-preview-scroll";

pub(crate) fn content(state: &BrowserState, theme: &Theme) -> El {
    let archive = &state.preview.archive;
    let mut content = col()
        .key(ARCHIVE_PREVIEW_SCROLL)
        .role("region")
        .label("Archive preview contents")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .focusable(true)
        .on_key(|_: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| handle_scroll_key(event, tx));

    if archive.loading {
        content = content.child(state_text(
            "archive-preview-state",
            nonempty_or(&archive.status, "Loading archive contents…"),
            "status",
            theme,
        ));
    } else if archive.unsupported {
        content = content.child(state_text(
            "archive-preview-unsupported",
            nonempty_or(
                &archive.status,
                "This archive format is recognized, but preview and extract are not supported in IYERIS.",
            ),
            "status",
            theme,
        ));
    } else if let Some(error) = archive.error.as_deref() {
        content = content
            .child(state_text(
                "archive-preview-state",
                nonempty_or(&archive.status, "Archive listing failed."),
                "status",
                theme,
            ))
            .child(state_text("archive-preview-error", error, "alert", theme));
    } else {
        let summary = format!(
            "{} {}, {} {}; total listed size {}.",
            archive.file_count,
            plural(archive.file_count, "file", "files"),
            archive.folder_count,
            plural(archive.folder_count, "folder", "folders"),
            format_bytes(archive.total_size),
        );
        content = content.child(state_text(
            "archive-preview-summary",
            &summary,
            "text",
            theme,
        ));

        if archive.returned_count == 0 {
            content = content.child(state_text(
                "archive-preview-empty",
                "Archive is empty.",
                "status",
                theme,
            ));
        } else {
            let entries = archive.entries.iter().enumerate().fold(
                col()
                    .key("archive-preview-entries")
                    .role("list")
                    .label("Archive entries")
                    .w_full()
                    .gap(1.0),
                |rows, (index, entry)| rows.child(entry_row(index, entry, theme)),
            );
            content = content.child(entries);

            let remaining = archive.returned_count.saturating_sub(archive.entries.len());
            if remaining > 0 {
                content = content.child(state_text(
                    "archive-preview-more",
                    &format!("{remaining} more entries not shown."),
                    "status",
                    theme,
                ));
            }
        }

        if archive.listing_limit_reached {
            let listing_limit = iyeris_core::archive::MAX_LIST_ENTRIES;
            let limit_message = format!(
                "The core returned its limit of {listing_limit} entries; counts and total size cover only returned entries."
            );
            content = content.child(state_text(
                "archive-preview-listing-limit",
                nonempty_or(&archive.status, &limit_message),
                "status",
                theme,
            ));
        }
    }

    content.child(file_info(state, theme))
}

fn handle_scroll_key(event: &KeyEvent, tx: &mut Tx) -> bool {
    match event.key {
        Key::PageDown => tx.scroll_page(ARCHIVE_PREVIEW_SCROLL, 1),
        Key::PageUp => tx.scroll_page(ARCHIVE_PREVIEW_SCROLL, -1),
        Key::Home => tx.scroll_to_y(ARCHIVE_PREVIEW_SCROLL, 0.0),
        Key::End => tx.scroll_to_bottom_instant(ARCHIVE_PREVIEW_SCROLL),
        _ => return false,
    }
    true
}

fn entry_row(index: usize, entry: &iyeris_core::archive::ArchiveEntry, theme: &Theme) -> El {
    let name = display_safe_text(if entry.name.is_empty() {
        &entry.path
    } else {
        &entry.name
    });
    let path = display_safe_text(if entry.path.is_empty() {
        &entry.name
    } else {
        &entry.path
    });
    let kind = if entry.is_directory { "Folder" } else { "File" };
    let details = if entry.is_directory {
        kind.to_owned()
    } else {
        format!("{kind} · {}", format_bytes(entry.size))
    };
    let accessible_name = format!("{path}, {details}");
    col()
        .key(format!("archive-preview-entry-{index}"))
        .role("listitem")
        .label(accessible_name)
        .w_full()
        .px(4.0)
        .py(3.0)
        .gap(2.0)
        .child(
            text(name.clone())
                .key(format!("archive-preview-entry-{index}-name"))
                .font(type_::LABEL)
                .color(theme.text)
                .single_line()
                .truncate()
                .w_full()
                .label(name),
        )
        .child(
            text(details.clone())
                .key(format!("archive-preview-entry-{index}-details"))
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .w_full()
                .label(details),
        )
}

fn file_info(state: &BrowserState, theme: &Theme) -> El {
    let item = state
        .pane_items(state.preview.owner_pane())
        .iter()
        .find(|item| item.path == state.preview.file_path);
    let path = display_safe_text(&state.preview.file_path);
    let name = std::path::Path::new(&state.preview.file_path)
        .file_name()
        .map(|name| display_safe_text(&name.to_string_lossy()))
        .unwrap_or_else(|| path.clone());
    let size = item
        .map(|item| format_bytes(item.size))
        .unwrap_or_else(|| "Unavailable".to_owned());
    let modified = item
        .map(|item| crate::shell::format_local_detailed_date(item.modified))
        .unwrap_or_else(|| "Unavailable".to_owned());
    let file_type = item
        .map(|item| {
            if item.extension.is_empty() {
                "Archive".to_owned()
            } else {
                display_safe_text(&format!("{} archive", item.extension.to_ascii_uppercase()))
            }
        })
        .unwrap_or_else(|| "Archive".to_owned());

    col()
        .key("archive-preview-file-info")
        .role("group")
        .label("Archive file details")
        .w_full()
        .gap(2.0)
        .child(metadata_line(
            "archive-preview-file-name",
            &format!("Name: {name}"),
            theme,
        ))
        .child(metadata_line(
            "archive-preview-file-type",
            &format!("Type: {file_type}"),
            theme,
        ))
        .child(metadata_line(
            "archive-preview-file-size",
            &format!("File size: {size}"),
            theme,
        ))
        .child(metadata_line(
            "archive-preview-file-modified",
            &format!("Modified: {modified}"),
            theme,
        ))
        .child(metadata_line(
            "archive-preview-file-path",
            &format!("Path: {path}"),
            theme,
        ))
}

fn metadata_line(key: &'static str, value: &str, theme: &Theme) -> El {
    text(value.to_owned())
        .key(key)
        .role("text")
        .label(value.to_owned())
        .font(type_::LABEL)
        .color(theme.text_secondary)
        .w_full()
        .wrap()
}

fn state_text(key: &'static str, value: &str, role: &'static str, theme: &Theme) -> El {
    let value = display_safe_text(value);
    text(value.clone())
        .key(key)
        .role(role)
        .label(value)
        .font(type_::LABEL)
        .color(theme.text_secondary)
        .w_full()
        .wrap()
}

fn display_safe_text(value: &str) -> String {
    value
        .chars()
        .map(|character| match character {
            '\n' | '\r' | '\t' => ' ',
            value if value.is_control() => '�',
            value => value,
        })
        .collect()
}

fn nonempty_or<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.trim().is_empty() {
        fallback
    } else {
        value
    }
}

fn plural<T>(count: T, singular: &'static str, plural: &'static str) -> &'static str
where
    T: PartialEq + From<u8>,
{
    if count == T::from(1) {
        singular
    } else {
        plural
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
        let amount = format!("{amount:.1}");
        let amount = amount.trim_end_matches('0').trim_end_matches('.');
        format!("{amount} {}", UNITS[unit])
    }
}
