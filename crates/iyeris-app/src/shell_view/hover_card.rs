//! Hover-card failure inventory, recorded before code.
//!
//! # Failure modes
//! - Brief entry or nested transitions open too soon or flicker; use a one-second enter delay and short leave delay.
//! - Delayed callbacks target a recycled row, old tab, pane, or path; capture identity and reject stale scopes.
//! - Card may block presses, menus, drags, or keys; keep it non-focusable and pointer-transparent.
//! - Focus never opens details or opening steals focus; use the same delay and preserve the row's focus target.
//! - Card overlap causes a hover loop; track entry on the row and observe card geometry without taking pointer hits.
//! - Window blur, scroll, navigation, pane/tab/view changes, or preference disable leaves stale details visible.
//! - A missing or oversized image leaves no usable preview; retain the file/folder mark until a
//!   bounded decode succeeds.
//! - Folder size, type, or date is fabricated or stale; show `--` for folders and captured listing metadata.
//! - Long names and short/narrow windows clip content; bound the card and use edge-aware anchored placement.
//! - Theme, contrast, and text scaling make details unreadable; use the active theme and scalable text styles.
//! - The setting fails to persist or shifts panel geometry; use existing persistence in the horizontal display row.
//! - One surface misses hover wiring; cover left list/grid, right list, and each column entry with its own anchor.

use std::time::Duration;

use iyeris_core::settings_v4::ActivePane;
use rune::tok::{self, Theme, type_};
use rune::{Align, El, Side, Tx, col, el, row, text};

use crate::shell::{BrowserState, HoverCardScope, HoverCardTarget};
use crate::shell_preview::PreviewKind;

const ENTER_DELAY: Duration = Duration::from_millis(1_000);
const LEAVE_DELAY: Duration = Duration::from_millis(300);
const CARD_WIDTH: f32 = 260.0;
const CARD_HEIGHT: f32 = 180.0;

pub(crate) struct HoverCardEntry {
    pub(crate) anchor_key: String,
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) modified: f64,
    pub(crate) is_directory: bool,
    pub(crate) kind: String,
    pub(crate) pane: ActivePane,
    pub(crate) owner_path: String,
}

pub(crate) fn target(state: &BrowserState, entry: HoverCardEntry) -> HoverCardTarget {
    HoverCardTarget {
        anchor_key: entry.anchor_key,
        path: entry.path,
        name: entry.name,
        size: entry.size,
        modified: entry.modified,
        is_directory: entry.is_directory,
        kind: entry.kind,
        scope: HoverCardScope {
            window_key: state.window_key.clone(),
            tab_id: state.active_tab_id.clone(),
            pane: entry.pane,
            owner_path: entry.owner_path,
        },
    }
}

pub(crate) fn attach(row: El, target: HoverCardTarget) -> El {
    let leave_target = target.clone();
    row.on_hover_change(
        move |state: &mut BrowserState, inside: bool, _tx: &mut Tx| {
            if inside {
                state.hover_card_enter(target.clone());
            } else {
                state.hover_card_leave(&leave_target);
            }
        },
    )
    .on_pointer_move(|state: &mut BrowserState, point: rune::PointerPress| {
        state.hover_card_pointer_move(point.x, point.y);
    })
    .hover_delays(ENTER_DELAY, LEAVE_DELAY)
}

pub(crate) fn pointer_anchor(state: &BrowserState) -> Option<El> {
    if !state.settings.show_file_hover_card || state.quicklook.open {
        return None;
    }
    let (x, y) = state.hover_card_pointer_anchor()?;
    Some(
        el().key("hover-card-pointer-anchor")
            .size(1.0, 1.0)
            .absolute(x, y)
            .a11y_hidden(),
    )
}

pub(crate) fn overlay(state: &BrowserState, theme: &Theme) -> Option<El> {
    if !state.settings.show_file_hover_card || state.quicklook.open {
        return None;
    }
    let target = state.hover_card.target.as_ref()?;

    let thumbnail = thumbnail(state, target, theme);
    let enlarged_text = state.settings.large_text
        || matches!(
            state.settings.ui_density,
            iyeris_core::settings_v4::UiDensity::Larger
        );
    let card_height = if state.settings.large_text {
        216.0
    } else if enlarged_text {
        200.0
    } else {
        CARD_HEIGHT
    };
    let title = text(target.name.clone())
        .key("hover-card-name")
        .role("text")
        .label(target.name.clone())
        .font(crate::shell_chrome::label_style(state, type_::LABEL))
        .color(theme.text)
        .w_full()
        .wrap()
        .max_lines(2);
    let details = col()
        .key("hover-card-details")
        .w_full()
        .gap(4.0)
        .child(detail_row(
            state,
            "Size",
            if target.is_directory {
                "--".to_owned()
            } else {
                crate::model::human_size(target.size)
            },
            "hover-card-size",
            theme,
        ))
        .child(detail_row(
            state,
            "Type",
            target.kind.clone(),
            "hover-card-type",
            theme,
        ))
        .child(detail_row(
            state,
            "Modified",
            crate::shell::format_local_detailed_date(target.modified),
            "hover-card-date",
            theme,
        ));

    let pointer_anchor = state.hover_card_pointer_anchor().is_some();
    let (anchor_key, side, align) = if pointer_anchor {
        (
            "hover-card-pointer-anchor".to_owned(),
            Side::Right,
            Align::Start,
        )
    } else {
        (target.anchor_key.clone(), Side::Top, Align::End)
    };

    Some(
        col()
            .key("file-hover-card")
            .role("tooltip")
            .label(format!("File details for {}", target.name))
            .w(CARD_WIDTH)
            .h(card_height)
            .min_h(0.0)
            .shrink()
            .px(12.0)
            .py(8.0)
            .gap(6.0)
            .fill(theme.card)
            .border(1.0, theme.card_border)
            .radius(tok::radius::MD)
            .anchored_fit(anchor_key, side, align, 16.0)
            // Hover tracking is observational in Rune and does not become a pointer hit target.
            // This lets the card remain open while read, while clicks still reach rows beneath it.
            .on_hover_change(|state: &mut BrowserState, inside: bool, _tx: &mut Tx| {
                state.hover_card_card_hovered(inside);
            })
            .child(thumbnail)
            .child(title)
            .child(details),
    )
}

fn thumbnail(state: &BrowserState, target: &HoverCardTarget, theme: &Theme) -> El {
    let preview_image = (state.preview.open
        && state.preview.file_path == target.path
        && state.preview.kind == Some(PreviewKind::Image))
    .then_some(&state.preview.image_preview)
    .or_else(|| state.hover_card.image_preview_for(target));
    if let Some(preview_image) = preview_image
        && let (Some([width, height]), Some(pixels)) =
            (preview_image.dimensions(), preview_image.pixels())
    {
        return el()
            .key("hover-card-thumbnail")
            .role("img")
            .label(target.name.clone())
            .w_full()
            .h(60.0)
            .center()
            .radius(tok::radius::SM)
            .fill(theme.bg)
            .aspect_fit(width as f32 / height as f32)
            .pixels_fit(pixels, rune::SurfaceFit::Fit);
    }

    let mark = if target.is_directory {
        &super::FOLDER_MARK
    } else {
        &super::FILE_MARK
    };
    el().key("hover-card-thumbnail")
        .role("img")
        .label(target.name.clone())
        .w_full()
        .h(60.0)
        .center()
        .radius(tok::radius::SM)
        .fill(theme.bg)
        .child(
            rune::icon(mark, 40.0)
                .key("hover-card-fallback-icon")
                .color(theme.text_secondary)
                .a11y_hidden(),
        )
}

fn detail_row(
    state: &BrowserState,
    label: &str,
    value: String,
    value_key: &str,
    theme: &Theme,
) -> El {
    let style = crate::shell_chrome::small_style(state);
    row()
        .key(format!("{value_key}-row"))
        .w_full()
        .gap(12.0)
        .child(
            text(format!("{label}:"))
                .font(style)
                .color(theme.text_secondary)
                .single_line(),
        )
        .child(
            text(value.clone())
                .key(value_key)
                .role("text")
                .label(value)
                .font(style)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0)
                .align(rune::Align::End)
                .single_line()
                .truncate(),
        )
}
