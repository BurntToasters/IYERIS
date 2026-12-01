//! Native, centred Quick Look modal. Failure inventory recorded before implementation:
//!
//! - The modal can sit under another surface or be clipped by shell layout; mount it last and
//!   pin the scrim to the window before centring a size-capped dialog.
//! - A click in the dialog can be mistaken for a backdrop click, or Escape can reach shell
//!   shortcuts; rely on Rune's modal boundary and put the outside-dismiss handler on the scrim.
//! - Opening Quick Look can replace ordinary Preview content or closing can strand focus; use
//!   the separate QuickLookState preview and its origin-aware close action.
//! - An image can lose its natural dimensions or zoom can stretch it; report decoded dimensions,
//!   fit by its aspect ratio, and use native pixel sizing with a scrollable viewport when zoomed.
//! - Keyboard users can miss image zoom or be unable to reach actions; make image zoom a focusable
//!   button and retain close/open/Markdown controls in the modal Tab order.
//! - Long names or short windows can push controls off-screen; truncate the heading and let the
//!   body scroll inside a max-sized dialog with zero minimum content dimensions.
//! - Text or Markdown can be rendered in the wrong mode, lose truncation state, or break safe
//!   link presentation; reuse the existing native text and Markdown renderer paths.
//! - Unsupported, loading, failed, and truncated files can look alike; expose separate status,
//!   alert, and unsupported nodes with stable accessible labels.
//! - Metadata or Open can follow a later selection instead of the file shown; resolve both from
//!   the captured Quick Look path and origin pane.

use rune::tok::{self, Theme, type_};
use rune::{El, Key, ScrollSpec, Tx, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_chrome::{Glass, GlassExt};
use crate::shell_preview::PreviewKind;

pub(crate) fn overlay(
    state: &BrowserState,
    theme: &Theme,
    cx: &rune::Cx<BrowserState>,
) -> Option<El> {
    if !state.quicklook.open {
        return None;
    }

    let file_path = state.quicklook.file_path.clone();
    let title = if state.quicklook.file_name.is_empty() {
        std::path::Path::new(&file_path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| file_path.clone())
    } else {
        state.quicklook.file_name.clone()
    };
    let mut metadata = vec![format!(
        "Size: {}",
        crate::model::human_size(state.quicklook.file_size)
    )];
    metadata.push(format!(
        "Modified: {}",
        crate::shell::format_local_date_only(state.quicklook.file_modified)
    ));
    if let Some([width, height]) = state.quicklook.image_preview.dimensions() {
        metadata.push(format!("Image dimensions: {width} × {height} pixels"));
    }
    let info = metadata.join(" · ");
    let dialog_label = format!("Quick Look: {title}");

    let mut header = row()
        .key("quicklook-header")
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            col()
                .key("quicklook-identity")
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(title.clone())
                        .key("quicklook-title")
                        .role("heading")
                        .label(title.clone())
                        .font(type_::TITLE)
                        .color(theme.text)
                        .w_full()
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(info.clone())
                        .key("quicklook-info")
                        .role("text")
                        .label(info)
                        .font(type_::LABEL)
                        .color(theme.text_secondary)
                        .w_full()
                        .wrap(),
                ),
        );

    if state.quicklook.kind == Some(PreviewKind::Markdown) {
        let source_view = state.quicklook.markdown_source_view;
        let first_link_focus_key = state.quicklook.markdown_first_link_focus_key.clone();
        header = header.child(
            super::button_with_action(
                if source_view {
                    "Show rendered Markdown"
                } else {
                    "Show Markdown source"
                },
                if source_view { "Rendered" } else { "Source" },
                "quicklook-markdown-source-toggle",
                false,
                source_view,
                |state, _tx| state.quicklook.toggle_markdown_source_view(),
                theme,
                state.settings.reduce_transparency,
            )
            .on_key(
                move |_: &mut BrowserState, event: &rune::KeyEvent, tx: &mut Tx| {
                    if !source_view
                        && event.key == Key::Down
                        && let Some(key) = &first_link_focus_key
                    {
                        tx.focus(key.clone(), true);
                        return true;
                    }
                    false
                },
            ),
        );
    }

    header = header
        .child(super::button_with_action(
            "Open in Default App",
            "Open in App",
            "quicklook-open",
            false,
            false,
            |state, tx| state.open_quicklook_file(tx),
            theme,
            state.settings.reduce_transparency,
        ))
        .child(
            super::button_with_action(
                "Close Quick Look",
                "Close",
                "quicklook-close",
                false,
                false,
                |state, tx| state.close_quicklook(tx),
                theme,
                state.settings.reduce_transparency,
            )
            .autofocus(),
        );

    let dialog_size = cx
        .layout_size("quicklook-dialog")
        .unwrap_or([1080.0, 720.0]);
    let viewport_size = cx.layout_size("quicklook-pdf-viewport").unwrap_or([
        (dialog_size[0] - 56.0).max(1.0),
        (dialog_size[1] - 176.0).max(1.0),
    ]);
    let content = content(state, &title, theme, viewport_size);
    let dialog = col()
        .key("quicklook-dialog")
        .role("dialog")
        .label(dialog_label)
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .max_w(1080.0)
        .max_h(720.0)
        .modal_tx(true, |state: &mut BrowserState, tx: &mut Tx| {
            state.close_quicklook(tx);
        })
        .px(16.0)
        .py(14.0)
        .gap(10.0)
        .glass(state, theme.card, Glass::Modal)
        .border(1.0, theme.card_border)
        .radius(tok::radius::MD)
        .child(header)
        .child(content);

    Some(
        row()
            .key("quicklook-overlay")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .fill(super::wash(
                theme.bg,
                0.72,
                theme.bg,
                state.settings.reduce_transparency,
            ))
            .child(dialog),
    )
}

fn content(state: &BrowserState, title: &str, theme: &Theme, viewport_size: [f32; 2]) -> El {
    let preview = &state.quicklook.preview;
    let mut content = col()
        .key("quicklook-content")
        .role("region")
        .label("Quick Look content")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(8.0);

    if matches!(preview.kind, Some(PreviewKind::Audio | PreviewKind::Video)) {
        return content.child(super::media_player::view(
            preview,
            super::media_player::MediaSurface::QuickLook,
            "quicklook",
            (viewport_size[1] - 92.0).max(120.0),
            theme,
        ));
    }

    if preview.kind == Some(PreviewKind::Pdf) {
        return content.child(super::pdf_viewer::view(
            state,
            theme,
            super::pdf_viewer::Surface::QuickLook,
            viewport_size,
        ));
    }

    if preview.loading {
        let status = if preview.status.is_empty() {
            "Loading preview…".to_owned()
        } else {
            preview.status.clone()
        };
        return content.child(
            text(status.clone())
                .key("quicklook-loading")
                .role("status")
                .label(status)
                .font(type_::BODY)
                .color(theme.text_secondary)
                .wrap(),
        );
    }

    if let Some(error) = &preview.error {
        if !preview.status.is_empty() {
            content = content.child(
                text(preview.status.clone())
                    .key("quicklook-status")
                    .role("status")
                    .label(preview.status.clone())
                    .font(type_::LABEL)
                    .color(theme.text_secondary),
            );
        }
        return content.child(
            text(error.clone())
                .key("quicklook-error")
                .role("alert")
                .label(error.clone())
                .font(type_::BODY)
                .color(theme.text_secondary)
                .wrap(),
        );
    }

    if preview.unsupported
        || !matches!(
            preview.kind,
            Some(
                PreviewKind::Text | PreviewKind::Code | PreviewKind::Markdown | PreviewKind::Image
            )
        )
    {
        let message = "Quick Look does not support this file type. Use Open in App to view it.";
        return content.child(
            text(message)
                .key("quicklook-unsupported")
                .role("status")
                .label(message)
                .font(type_::BODY)
                .color(theme.text_secondary)
                .wrap(),
        );
    }

    if !preview.status.is_empty() {
        content = content.child(
            text(preview.status.clone())
                .key("quicklook-status")
                .role("status")
                .label(preview.status.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary),
        );
    }
    if preview.truncated {
        let message = if preview.kind == Some(PreviewKind::Markdown) {
            "File exceeds the 100 KiB Markdown preview limit; showing only its beginning."
        } else {
            "File exceeds the 100 KiB Quick Look preview limit; showing only its beginning."
        };
        content = content.child(
            text(message)
                .key("quicklook-truncated")
                .role("status")
                .label(message)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .wrap(),
        );
    }

    match preview.kind {
        Some(PreviewKind::Image) => content.child(image_content(state, title, theme)),
        Some(PreviewKind::Markdown) if !preview.markdown_source_view => content.child(
            col()
                .key("quicklook-markdown-rendered")
                .role("region")
                .label("Rendered Markdown")
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(crate::shell_preview::markdown::render_preview(
                    &preview.content,
                    crate::shell_preview::markdown::MarkdownColors {
                        text: theme.text,
                        secondary: theme.text_secondary,
                        accent: theme.indicator,
                        card: theme.card,
                        separator: theme.separator,
                    },
                )),
        ),
        Some(PreviewKind::Text | PreviewKind::Code | PreviewKind::Markdown) => content.child(
            col()
                .key("quicklook-text-scroll")
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(crate::shell_preview::syntax::source_text(
                    &preview.content,
                    &preview.file_path,
                    state.settings.enable_syntax_highlighting,
                    "quicklook-text-content",
                    theme,
                )),
        ),
        _ => content.child(
            text("Quick Look does not support this file type. Use Open in App to view it.")
                .key("quicklook-unsupported")
                .role("status")
                .label("Quick Look does not support this file type. Use Open in App to view it.")
                .font(type_::BODY)
                .color(theme.text_secondary)
                .wrap(),
        ),
    }
}

fn image_content(state: &BrowserState, title: &str, theme: &Theme) -> El {
    let Some([width, height]) = state.quicklook.image_preview.dimensions() else {
        return image_error("Image dimensions are unavailable.", theme);
    };
    let Some(pixels) = state.quicklook.image_preview.pixels() else {
        return image_error("Image pixels are unavailable.", theme);
    };

    let zoomed = state.quicklook.image_zoomed;
    let image_label = format!(
        "{title}, {width} by {height} pixels. {}. Press Space or Enter to toggle image zoom.",
        if zoomed {
            "shown at actual pixel size"
        } else {
            "fitted to the window"
        }
    );
    let mut image = el()
        .key("quicklook-image")
        .role("img")
        .label(image_label)
        .focusable(true)
        .on_press_tx(|state: &mut BrowserState, _tx: &mut Tx| {
            state.quicklook.toggle_quicklook_image_zoom();
        })
        .on_key(
            |state: &mut BrowserState, event: &rune::KeyEvent, tx: &mut Tx| {
                if event.key == Key::Enter || event.key == Key::Text(" ".into()) {
                    if !tx.key_repeat() {
                        state.quicklook.toggle_quicklook_image_zoom();
                    }
                    true
                } else {
                    false
                }
            },
        );
    if zoomed {
        image = image
            .w(width as f32)
            .h(height as f32)
            .pixels_fit(pixels, rune::SurfaceFit::Fit)
            .surface_unscaled(true);
    } else {
        image = image
            .aspect_fit(width as f32 / height as f32)
            .pixels_fit(pixels, rune::SurfaceFit::Fit);
    }
    let mode = if zoomed {
        "Original · press Space or Enter to Fit"
    } else {
        "Fit · press Space or Enter to show Original"
    };
    let zoom_state = text(mode)
        .key("quicklook-image-zoom-state")
        .role("status")
        .label(mode)
        .font(type_::LABEL)
        .color(theme.text_secondary);

    let image_viewport = if zoomed {
        col()
            .key("quicklook-image-scroll")
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(image)
    } else {
        col()
            .key("quicklook-image-scroll")
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .center()
            .child(image)
    };

    col()
        .key("quicklook-image-frame")
        .role("region")
        .label("Image preview")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(6.0)
        .fill(theme.bg)
        .border(1.0, theme.card_border)
        .radius(tok::radius::SM)
        .child(image_viewport)
        .child(zoom_state)
}

fn image_error(message: &str, theme: &Theme) -> El {
    col()
        .key("quicklook-image-frame")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .child(
            text(message)
                .key("quicklook-error")
                .role("alert")
                .label(message)
                .font(type_::BODY)
                .color(theme.text_secondary),
        )
}
