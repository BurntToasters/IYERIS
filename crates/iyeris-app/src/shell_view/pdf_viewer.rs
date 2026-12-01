//! Native PDF viewer presentation.
//!
//! Failure inventory recorded before implementation:
//! - Preview and Quick Look can accidentally share a preview state; keep every request scoped to
//!   its owner so closing or navigating one surface cannot alter the other.
//! - The page counter can confuse the zero-based backend index with the one-based display, or
//!   allow navigation outside the document; clamp controls and report `Page N of M`.
//! - A fit or zoom can request unsupported work, grow beyond the renderer budget, or show a stale
//!   page; compute a bounded fit and use the state layer's stale-gated request methods.
//! - Raster and extracted text can drift when page crop, rotation, zoom, or fit is applied; derive
//!   both layers' logical geometry from the same rendered dimensions and point size.
//! - Text can be inaccessible, unselectable, copied out of order, or remain selectable outside
//!   the page; expose a grouped local selection layer aligned to the visible page.
//! - Keyboard shortcuts can leak to shell navigation or be swallowed by Quick Look's modal trap;
//!   route page and zoom keys at the viewer and include its controls in modal focus traversal.
//! - Wheel input can navigate while a zoomed page is meant to scroll, or zoom can hijack ordinary
//!   scrolling; take only deliberate page-navigation and modifier-zoom gestures.
//! - PDF status, loading, truncation, and errors can be indistinguishable, hidden, or theme colored
//!   to low contrast; give each state an accessible selector and keep the page neutral.
//! - Preview's short panel or Quick Look's narrow window can clip controls or the page; constrain
//!   the viewport, permit scrolling, and retain compact, reachable controls.

use std::time::Duration;

use rune::tok::{self, Theme, type_};
use rune::{Color, El, Key, KeyEvent, ScrollSpec, TextStyle, Tx, WheelEvent, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_preview::PreviewState;

const ZOOM_LEVELS: [u16; 7] = [50, 75, 100, 125, 150, 200, 300];
const MAX_UI_TEXT_SPANS: usize = 10_000;
const MAX_UI_TEXT_BYTES: usize = 2 * 1024 * 1024;
const WHEEL_NAV_COOLDOWN: Duration = Duration::from_millis(300);
const WHEEL_ZOOM_COOLDOWN: Duration = Duration::from_millis(150);
const WHEEL_NAV_THRESHOLD: f32 = 20.0;
const PDF_SURROUND: Color = Color {
    r: 0.32,
    g: 0.32,
    b: 0.32,
    a: 1.0,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Surface {
    Preview,
    QuickLook,
}

fn prefix(surface: Surface) -> &'static str {
    match surface {
        Surface::Preview => "preview",
        Surface::QuickLook => "quicklook",
    }
}

fn preview(state: &BrowserState, surface: Surface) -> &PreviewState {
    match surface {
        Surface::Preview => &state.preview,
        Surface::QuickLook => &state.quicklook.preview,
    }
}

fn preview_mut(state: &mut BrowserState, surface: Surface) -> &mut PreviewState {
    match surface {
        Surface::Preview => &mut state.preview,
        Surface::QuickLook => &mut state.quicklook.preview,
    }
}

pub(crate) fn view(
    state: &BrowserState,
    theme: &Theme,
    surface: Surface,
    viewport_size: [f32; 2],
) -> El {
    let prefix = prefix(surface);
    let preview_state = preview(state, surface);
    let pdf = &preview_state.pdf_preview;
    let fit_percent = fit_percent(pdf.page_size_points, viewport_size);
    let has_page = pdf.page_count > 0;
    let can_render_page = pdf.pixels.is_some() && pdf.dimensions[0] > 0 && pdf.dimensions[1] > 0;
    let current_zoom = effective_zoom(pdf.zoom_percent, pdf.fit_to_view, fit_percent);
    let render_zoom = pdf.zoom_percent.clamp(50, 300);
    let page = if has_page {
        format!(
            "Page {} of {}",
            pdf.page_index.saturating_add(1),
            pdf.page_count
        )
    } else if preview_state.loading {
        "Page loading".to_owned()
    } else {
        "No page available".to_owned()
    };
    let zoom_label = if pdf.fit_to_view {
        format!("Fit · {current_zoom}%")
    } else {
        format!("{current_zoom}%")
    };
    let status_label = if pdf.fit_to_view && pdf.page_count > 0 && preview_state.error.is_none() {
        format!(
            "Read-only PDF preview · page {} of {} · Fit to view at {}% (rendered at {}%).",
            pdf.page_index.saturating_add(1),
            pdf.page_count,
            current_zoom,
            render_zoom
        )
    } else {
        preview_state.status.clone()
    };

    let controls = row()
        .key(format!("{prefix}-pdf-controls"))
        .role("toolbar")
        .label("PDF controls")
        .w_full()
        .flex_wrap()
        .gap(4.0)
        .center_y()
        .child(control_button(
            surface,
            "previous",
            "Previous PDF page",
            "‹",
            !has_page || pdf.page_index == 0,
            theme,
            state.settings.reduce_transparency,
            |state, tx, surface| {
                let Some(index) = preview(state, surface)
                    .pdf_preview
                    .page_index
                    .checked_sub(1)
                else {
                    return;
                };
                let waker = state.waker.clone();
                preview_mut(state, surface).request_pdf_page(index, waker);
                tx.wake_after(Duration::ZERO);
            },
        ))
        .child(
            text(page.clone())
                .key(format!("{prefix}-pdf-page-indicator"))
                .role("status")
                .label(page.clone())
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .center()
                .min_w(76.0),
        )
        .child(control_button(
            surface,
            "next",
            "Next PDF page",
            "›",
            !has_page || pdf.page_index.saturating_add(1) >= pdf.page_count,
            theme,
            state.settings.reduce_transparency,
            |state, tx, surface| {
                let current = preview(state, surface).pdf_preview.page_index;
                let count = preview(state, surface).pdf_preview.page_count;
                if current.saturating_add(1) >= count {
                    return;
                }
                let waker = state.waker.clone();
                preview_mut(state, surface).request_pdf_page(current + 1, waker);
                tx.wake_after(Duration::ZERO);
            },
        ))
        .child(
            el().key(format!("{prefix}-pdf-controls-separator"))
                .w(1.0)
                .h(20.0)
                .fill(theme.separator),
        )
        .child(control_button(
            surface,
            "zoom-out",
            "Zoom out PDF",
            "−",
            !can_render_page || current_zoom <= 50,
            theme,
            state.settings.reduce_transparency,
            move |state, tx, surface| {
                let pdf = &preview(state, surface).pdf_preview;
                let current = effective_zoom(pdf.zoom_percent, pdf.fit_to_view, fit_percent);
                if let Some(next) = next_zoom(current, false) {
                    let waker = state.waker.clone();
                    preview_mut(state, surface).request_pdf_zoom(next, waker);
                    tx.wake_after(Duration::ZERO);
                }
            },
        ))
        .child(
            text(zoom_label.clone())
                .key(format!("{prefix}-pdf-zoom-status"))
                .role("status")
                .label(zoom_label)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .center()
                .min_w(54.0),
        )
        .child(control_button(
            surface,
            "fit",
            "Fit PDF page to view",
            "Fit",
            !can_render_page || fit_percent.is_none(),
            theme,
            state.settings.reduce_transparency,
            move |state, tx, surface| {
                let Some(zoom) = fit_percent else {
                    return;
                };
                let waker = state.waker.clone();
                preview_mut(state, surface).request_pdf_fit(zoom, waker);
                tx.wake_after(Duration::ZERO);
            },
        ))
        .child(control_button(
            surface,
            "zoom-in",
            "Zoom in PDF",
            "+",
            !can_render_page || current_zoom >= 300,
            theme,
            state.settings.reduce_transparency,
            move |state, tx, surface| {
                let pdf = &preview(state, surface).pdf_preview;
                let current = effective_zoom(pdf.zoom_percent, pdf.fit_to_view, fit_percent);
                if let Some(next) = next_zoom(current, true) {
                    let waker = state.waker.clone();
                    preview_mut(state, surface).request_pdf_zoom(next, waker);
                    tx.wake_after(Duration::ZERO);
                }
            },
        ));

    let mut viewer = col()
        .key(format!("{prefix}-pdf-viewer"))
        .role("region")
        .label("PDF document viewer")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(5.0)
        .on_key(
            move |state: &mut BrowserState, event: &KeyEvent, tx: &mut Tx| {
                handle_key(state, surface, event, tx, fit_percent)
            },
        )
        .child(controls);

    if !preview_state.loading && !status_label.is_empty() {
        viewer = viewer.child(
            text(status_label.clone())
                .key(format!("{prefix}-pdf-status"))
                .role("status")
                .label(status_label)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .w_full()
                .wrap(),
        );
    }

    if preview_state.loading {
        let status = nonempty_status(preview_state, "Loading PDF page…");
        let viewport_key = format!("{prefix}-pdf-viewport");
        let viewport_focus_key = viewport_key.clone();
        return viewer.child(
            col()
                .key(viewport_key)
                .role("region")
                .label(format!(
                    "PDF page {}, loading; scrollable viewport",
                    pdf.page_index + 1
                ))
                .focusable(true)
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .fill(PDF_SURROUND)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .on_press_tx(move |_: &mut BrowserState, tx: &mut Tx| {
                    tx.focus(viewport_focus_key.clone(), true);
                })
                .child(
                    text(status.clone())
                        .key(format!("{prefix}-pdf-loading"))
                        .role("status")
                        .label(status)
                        .font(type_::LABEL)
                        .color(theme.text_secondary)
                        .grow(1.0)
                        .min_h(0.0)
                        .center(),
                ),
        );
    }

    if let Some(error) = &preview_state.error {
        return viewer.child(
            text(error.clone())
                .key(format!("{prefix}-pdf-error"))
                .role("alert")
                .label(error.clone())
                .font(type_::BODY)
                .color(theme.text)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .wrap(),
        );
    }

    if !can_render_page {
        let message = "No PDF page is available for preview.";
        return viewer.child(
            text(message)
                .key(format!("{prefix}-pdf-empty"))
                .role("status")
                .label(message)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .grow(1.0)
                .min_h(0.0)
                .center(),
        );
    }

    let width = pdf.dimensions[0] as f32;
    let height = pdf.dimensions[1] as f32;
    let frame_width = viewport_size[0].max(1.0);
    let frame_height = viewport_size[1].max(1.0);
    let display_scale = if pdf.fit_to_view {
        (((frame_width - 32.0).max(1.0) / width).min((frame_height - 32.0).max(1.0) / height))
            .min(1.0)
    } else {
        1.0
    };
    let display_width = width * display_scale;
    let display_height = height * display_scale;

    let span_count = pdf.text_spans.len().min(MAX_UI_TEXT_SPANS);
    let mut text_bytes = 0usize;
    let mut text_capped = pdf.text_spans.len() > span_count;
    let mut span_elements = Vec::with_capacity(span_count);
    for (index, span) in pdf.text_spans.iter().take(span_count).enumerate() {
        if text_bytes.saturating_add(span.text.len()) > MAX_UI_TEXT_BYTES {
            text_capped = true;
            break;
        }
        text_bytes = text_bytes.saturating_add(span.text.len());
        if span.text.is_empty() || !valid_bounds(span.bounds) {
            continue;
        }
        let page_width = pdf.dimensions[0] as f32;
        let page_height = pdf.dimensions[1] as f32;
        let left_px = span.bounds[0].max(0.0);
        let top_px = span.bounds[1].max(0.0);
        let right_px = (span.bounds[0] + span.bounds[2]).min(page_width);
        let bottom_px = (span.bounds[1] + span.bounds[3]).min(page_height);
        let left = left_px * display_scale;
        let top = top_px * display_scale;
        let span_width = (right_px - left_px) * display_scale;
        let span_height = (bottom_px - top_px) * display_scale;
        if span_width <= 0.0 || span_height <= 0.0 {
            continue;
        }
        let font = TextStyle::new((span_height * 0.92).clamp(1.0, 96.0), 400.0);
        span_elements.push(
            text(span.text.clone())
                .key(format!("{prefix}-pdf-text-span-{index}"))
                .role("text")
                .label(span.text.clone())
                .font(font)
                .color(Color::TRANSPARENT)
                .selection_color(super::wash(
                    theme.indicator,
                    0.28,
                    theme.card,
                    state.settings.reduce_transparency,
                ))
                .selectable(true)
                .single_line()
                .w(span_width)
                .h(span_height)
                .absolute(left, top),
        );
    }

    if pdf.text_truncated || text_capped {
        let message =
            "Some PDF page text was omitted because it exceeded the selectable text limit.";
        viewer = viewer.child(
            text(message)
                .key(format!("{prefix}-pdf-text-truncated"))
                .role("status")
                .label(message)
                .font(type_::LABEL)
                .color(theme.text_secondary)
                .wrap(),
        );
    }

    let stage_width = (display_width + 32.0).max(frame_width);
    let stage_height = (display_height + 32.0).max(frame_height);
    let pixels = pdf
        .pixels
        .as_ref()
        .cloned()
        .expect("page pixels checked above");
    let page_label = format!(
        "PDF page {}, {}, {} by {} points, rendered at {} percent",
        pdf.page_index.saturating_add(1),
        page,
        pdf.page_size_points[0].round() as u32,
        pdf.page_size_points[1].round() as u32,
        render_zoom
    );
    let mut page_plane = el()
        .key(format!("{prefix}-pdf-page-plane"))
        .w(display_width)
        .h(display_height)
        .child(
            el().key(format!("{prefix}-pdf-page"))
                .role("img")
                .label(page_label)
                .w(display_width)
                .h(display_height)
                .pixels_fit(&pixels, rune::SurfaceFit::Fit)
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
        );
    page_plane = page_plane.child(
        el().key(format!("{prefix}-pdf-text"))
            .role("group")
            .label(format!(
                "Selectable text on PDF page {}",
                pdf.page_index + 1
            ))
            .w(display_width)
            .h(display_height)
            .selection_group(true)
            .children(span_elements)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
    );
    let stage = col()
        .key(format!("{prefix}-pdf-stage"))
        .w(stage_width)
        .h(stage_height)
        .center()
        .child(page_plane);
    let viewport_key = format!("{prefix}-pdf-viewport");
    let viewport_focus_key = viewport_key.clone();
    let viewport = col()
        .key(viewport_key)
        .role("region")
        .label(format!(
            "PDF page {}, scrollable viewport",
            pdf.page_index + 1
        ))
        .focusable(true)
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(PDF_SURROUND)
        .scroll_xy()
        .on_press_tx(move |_: &mut BrowserState, tx: &mut Tx| {
            tx.focus(viewport_focus_key.clone(), true);
        })
        .on_wheel(
            move |state: &mut BrowserState, event: WheelEvent, tx: &mut Tx| {
                handle_wheel(state, surface, event, tx, fit_percent)
            },
        )
        .child(stage);
    viewer = viewer.child(viewport);
    viewer
}

fn nonempty_status(preview: &PreviewState, fallback: &str) -> String {
    if preview.status.trim().is_empty() {
        fallback.to_owned()
    } else {
        preview.status.clone()
    }
}

#[allow(clippy::too_many_arguments)]
fn control_button(
    surface: Surface,
    action: &'static str,
    label: &'static str,
    visible: &'static str,
    disabled: bool,
    theme: &Theme,
    reduce_transparency: bool,
    handler: impl Fn(&mut BrowserState, &mut Tx, Surface) + 'static,
) -> El {
    let key = format!("{}-pdf-{action}", prefix(surface));
    let fill = if disabled {
        super::wash(theme.text_secondary, 0.12, theme.card, reduce_transparency)
    } else {
        theme.control_off
    };
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(disabled)
        .h(30.0)
        .px(8.0)
        .min_w(30.0)
        .center()
        .radius(tok::radius::SM)
        .fill(fill)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, tx: &mut Tx| handler(state, tx, surface))
        .child(text(visible).font(type_::LABEL).color(if disabled {
            theme.text_secondary
        } else {
            theme.text
        }))
}

fn fit_percent(page: [f32; 2], viewport: [f32; 2]) -> Option<u16> {
    let [page_width, page_height] = page;
    let width = (viewport[0] - 32.0).max(1.0);
    let height = (viewport[1] - 32.0).max(1.0);
    if !page_width.is_finite()
        || !page_height.is_finite()
        || page_width <= 0.0
        || page_height <= 0.0
    {
        return None;
    }
    let percent = (width / page_width).min(height / page_height) * 100.0;
    percent
        .is_finite()
        .then(|| percent.floor().clamp(50.0, 300.0) as u16)
}

fn next_zoom(current: u16, inwards: bool) -> Option<u16> {
    if inwards {
        ZOOM_LEVELS.into_iter().find(|level| *level > current)
    } else {
        ZOOM_LEVELS.into_iter().rev().find(|level| *level < current)
    }
}

fn effective_zoom(render_zoom: u16, fit_to_view: bool, fit_percent: Option<u16>) -> u16 {
    if fit_to_view {
        fit_percent.unwrap_or(render_zoom).clamp(50, 300)
    } else {
        render_zoom.clamp(50, 300)
    }
}

fn valid_bounds(bounds: [f32; 4]) -> bool {
    bounds.iter().all(|value| value.is_finite()) && bounds[2] > 0.0 && bounds[3] > 0.0
}

fn handle_key(
    state: &mut BrowserState,
    surface: Surface,
    event: &KeyEvent,
    tx: &mut Tx,
    fit_percent: Option<u16>,
) -> bool {
    let (page_index, page_count, zoom_percent) = {
        let pdf = &preview(state, surface).pdf_preview;
        (
            pdf.page_index,
            pdf.page_count,
            effective_zoom(pdf.zoom_percent, pdf.fit_to_view, fit_percent),
        )
    };
    let waker = state.waker.clone();
    match event.key {
        Key::Left if !event.mods.cmd && !event.mods.ctrl && !event.mods.alt => {
            if let Some(index) = page_index.checked_sub(1) {
                preview_mut(state, surface).request_pdf_page(index, waker);
                tx.wake_after(Duration::ZERO);
            }
            true
        }
        Key::Right if !event.mods.cmd && !event.mods.ctrl && !event.mods.alt => {
            if page_index.saturating_add(1) < page_count {
                preview_mut(state, surface).request_pdf_page(page_index + 1, waker);
                tx.wake_after(Duration::ZERO);
            }
            true
        }
        Key::Text(ref value)
            if (event.mods.cmd || event.mods.ctrl) && (value == "+" || value == "=") =>
        {
            if let Some(zoom) = next_zoom(zoom_percent, true) {
                preview_mut(state, surface).request_pdf_zoom(zoom, waker);
                tx.wake_after(Duration::ZERO);
            }
            true
        }
        Key::Command(value)
            if (event.mods.cmd || event.mods.ctrl)
                && !event.mods.alt
                && matches!(value, '+' | '=') =>
        {
            if let Some(zoom) = next_zoom(zoom_percent, true) {
                preview_mut(state, surface).request_pdf_zoom(zoom, waker);
                tx.wake_after(Duration::ZERO);
            }
            true
        }
        Key::Text(ref value) if (event.mods.cmd || event.mods.ctrl) && value == "-" => {
            if let Some(zoom) = next_zoom(zoom_percent, false) {
                preview_mut(state, surface).request_pdf_zoom(zoom, waker);
                tx.wake_after(Duration::ZERO);
            }
            true
        }
        Key::Command('-') if (event.mods.cmd || event.mods.ctrl) && !event.mods.alt => {
            if let Some(zoom) = next_zoom(zoom_percent, false) {
                preview_mut(state, surface).request_pdf_zoom(zoom, waker);
                tx.wake_after(Duration::ZERO);
            }
            true
        }
        Key::Text(ref value) if (event.mods.cmd || event.mods.ctrl) && value == "0" => {
            if zoom_percent != 100 {
                preview_mut(state, surface).request_pdf_zoom(100, waker);
                tx.wake_after(Duration::ZERO);
            }
            true
        }
        Key::Command('0') if (event.mods.cmd || event.mods.ctrl) && !event.mods.alt => {
            if zoom_percent != 100 {
                preview_mut(state, surface).request_pdf_zoom(100, waker);
                tx.wake_after(Duration::ZERO);
            }
            true
        }
        _ => false,
    }
}

fn handle_wheel(
    state: &mut BrowserState,
    surface: Surface,
    event: WheelEvent,
    tx: &mut Tx,
    fit_percent: Option<u16>,
) -> bool {
    let (page_index, page_count, zoom_percent) = {
        let pdf = &preview(state, surface).pdf_preview;
        (
            pdf.page_index,
            pdf.page_count,
            effective_zoom(pdf.zoom_percent, pdf.fit_to_view, fit_percent),
        )
    };
    let waker = state.waker.clone();
    if event.mods.cmd || event.mods.ctrl {
        if event.dy == 0.0 {
            return true;
        }
        if preview_mut(state, surface)
            .pdf_preview
            .zoom_wheel_within_cooldown(WHEEL_ZOOM_COOLDOWN)
        {
            return true;
        }
        let inwards = event.dy < 0.0;
        let Some(zoom) = next_zoom(zoom_percent, inwards) else {
            return true;
        };
        preview_mut(state, surface).request_pdf_zoom(zoom, waker);
        tx.wake_after(Duration::ZERO);
        return true;
    }
    if zoom_percent > 100 || event.dy.abs() < WHEEL_NAV_THRESHOLD {
        return false;
    }
    if preview_mut(state, surface)
        .pdf_preview
        .navigation_wheel_within_cooldown(WHEEL_NAV_COOLDOWN)
    {
        return false;
    }
    if event.dy > 0.0 {
        if page_index.saturating_add(1) < page_count {
            preview_mut(state, surface).request_pdf_page(page_index + 1, waker);
            tx.wake_after(Duration::ZERO);
            return true;
        }
    } else if let Some(index) = page_index.checked_sub(1) {
        preview_mut(state, surface).request_pdf_page(index, waker);
        tx.wake_after(Duration::ZERO);
        return true;
    }
    false
}
