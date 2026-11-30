//! Shared Preview and Quick Look controls for local audio and video.

use rune::tok::{Theme, type_};
use rune::{Align, Drag, El, Phase, SurfaceFit, col, el, row, text};

use crate::shell::BrowserState;
use crate::shell_preview::media::{
    LocalMediaPlayer, MediaKind, MediaSnapshot, PlaybackState, format_time,
};
use crate::shell_preview::{PreviewKind, PreviewState};

#[derive(Clone, Copy)]
pub(crate) enum MediaSurface {
    Preview,
    QuickLook,
}

pub(crate) fn view(
    preview: &PreviewState,
    surface: MediaSurface,
    key_prefix: &str,
    max_video_height: f32,
    theme: &Theme,
) -> El {
    let media_kind = match preview.kind {
        Some(PreviewKind::Audio) => MediaKind::Audio,
        Some(PreviewKind::Video) => MediaKind::Video,
        _ => return el(),
    };
    let snapshot = preview
        .media_player
        .as_ref()
        .map(LocalMediaPlayer::snapshot);
    let kind_label = media_kind.description();
    let state_label = match snapshot.as_ref().map(|snapshot| &snapshot.state) {
        Some(PlaybackState::Loading) | None if preview.loading => format!("Loading {kind_label}…"),
        Some(PlaybackState::Loading) | None => preview.status.clone(),
        Some(PlaybackState::Ready) => format!("Paused {kind_label}"),
        Some(PlaybackState::Playing) => format!("Playing {kind_label}"),
        Some(PlaybackState::Ended) => format!("Finished {kind_label}"),
        Some(PlaybackState::Failed(_)) => format!("{kind_label} playback failed"),
    };
    let mut player = col()
        .key(format!("{key_prefix}-media-player"))
        .role("group")
        .label(format!(
            "{} playback controls",
            if media_kind == MediaKind::Audio {
                "Audio"
            } else {
                "Video"
            }
        ))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0);

    let failure = snapshot
        .as_ref()
        .and_then(|snapshot| match &snapshot.state {
            PlaybackState::Failed(error) => Some(error.clone()),
            _ => None,
        })
        .or_else(|| preview.error.clone());
    if let Some(error) = failure {
        return player
            .child(
                text(state_label.clone())
                    .key(format!("{key_prefix}-media-status"))
                    .role("status")
                    .label(state_label)
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .w_full(),
            )
            .child(
                text(error.clone())
                    .key(format!("{key_prefix}-media-error"))
                    .role("alert")
                    .label(error)
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .w_full()
                    .wrap(),
            );
    }

    if media_kind == MediaKind::Video {
        let ratio = snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.natural_size)
            .filter(|(width, height)| *width > 0 && *height > 0)
            .map_or(16.0 / 9.0, |(width, height)| width as f32 / height as f32);
        let mut frame = el()
            .key(format!("{key_prefix}-video-frame"))
            .role("img")
            .label(format!("Video frame for {}", file_name(&preview.file_path)))
            .w_full()
            .grow(1.0)
            .min_h(80.0)
            .max_h(max_video_height)
            .aspect_fit(ratio);
        if let Some(local_player) = preview.media_player.as_ref() {
            if let Some(native) = local_player.native_player() {
                frame = frame.video(native, SurfaceFit::Fit);
            } else if let Some(pixels) = local_player.pixels() {
                frame = frame.pixels_fit(pixels, SurfaceFit::Fit);
            } else {
                frame = frame.fill(theme.bg);
            }
        } else {
            frame = frame.fill(theme.bg);
        }
        player = player.child(frame);
    } else {
        player = player.child(
            text("♫")
                .key(format!("{key_prefix}-audio-mark"))
                .role("img")
                .label("Audio file")
                .font(type_::TITLE)
                .color(theme.indicator)
                .center()
                .w_full()
                .h(72.0),
        );
    }

    let status_text = text(state_label.clone())
        .key(format!("{key_prefix}-media-status"))
        .role("status")
        .label(state_label)
        .font(type_::LABEL)
        .color(theme.text_secondary)
        .w_full();
    player = player.child(status_text);

    let current = snapshot
        .as_ref()
        .map_or(0.0, |snapshot| snapshot.position_seconds);
    let duration = snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.duration_seconds);
    let duration_text = duration.map_or_else(
        || format!("{} / —", format_time(current)),
        |duration| format!("{} / {}", format_time(current), format_time(duration)),
    );
    let dimensions_text = snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.natural_size)
        .map(|(width, height)| format!(" · {width} × {height} px"))
        .unwrap_or_default();
    let duration_text = format!("{duration_text}{dimensions_text}");

    let can_control = preview
        .media_player
        .as_ref()
        .is_some_and(LocalMediaPlayer::controls_available);

    if let Some(snapshot) = snapshot {
        let controls = row()
            .key(format!("{key_prefix}-media-controls"))
            .w_full()
            .gap(8.0)
            .center_y()
            .child(media_button(
                key_prefix,
                surface,
                MediaAction::Play,
                media_kind,
                &snapshot,
                can_control,
                theme,
            ))
            .child(
                text(duration_text.clone())
                    .key(format!("{key_prefix}-media-duration"))
                    .role("text")
                    .label(duration_text)
                    .font(type_::LABEL)
                    .color(theme.text_secondary)
                    .align(Align::Center)
                    .grow(1.0)
                    .min_w(0.0)
                    .single_line()
                    .truncate(),
            )
            .child(media_button(
                key_prefix,
                surface,
                MediaAction::Mute,
                media_kind,
                &snapshot,
                can_control,
                theme,
            ));
        player = player.child(controls);
        player = player
            .child(seek_slider(
                key_prefix,
                surface,
                &snapshot,
                can_control,
                theme,
            ))
            .child(volume_slider(
                key_prefix,
                surface,
                &snapshot,
                can_control,
                theme,
            ));
    }
    player
}

#[derive(Clone, Copy)]
enum MediaAction {
    Play,
    Mute,
}

impl MediaAction {
    fn key_suffix(self) -> &'static str {
        match self {
            Self::Play => "play-toggle",
            Self::Mute => "mute-toggle",
        }
    }

    fn label(self, kind: MediaKind, snapshot: &MediaSnapshot) -> String {
        match self {
            Self::Play if snapshot.state == PlaybackState::Playing => {
                format!("Pause {}", kind.description())
            }
            Self::Play => format!("Play {}", kind.description()),
            Self::Mute if snapshot.muted => format!("Unmute {}", kind.description()),
            Self::Mute => format!("Mute {}", kind.description()),
        }
    }

    fn visible(self, snapshot: &MediaSnapshot) -> &'static str {
        match self {
            Self::Play if snapshot.state == PlaybackState::Playing => "Pause",
            Self::Play => "Play",
            Self::Mute if snapshot.muted => "Unmute",
            Self::Mute => "Mute",
        }
    }

    fn checked(self, snapshot: &MediaSnapshot) -> bool {
        match self {
            Self::Play => snapshot.state == PlaybackState::Playing,
            Self::Mute => snapshot.muted,
        }
    }

    fn enabled(self, kind: MediaKind, snapshot: &MediaSnapshot, can_control: bool) -> bool {
        can_control
            && match self {
                Self::Play => true,
                Self::Mute => kind == MediaKind::Audio || snapshot.has_sound != Some(false),
            }
    }
}

fn media_button(
    key_prefix: &str,
    surface: MediaSurface,
    action: MediaAction,
    media_kind: MediaKind,
    snapshot: &MediaSnapshot,
    can_control: bool,
    theme: &Theme,
) -> El {
    let checked = action.checked(snapshot);
    let enabled = action.enabled(media_kind, snapshot, can_control);
    let label = action.label(media_kind, snapshot);
    let visible = action.visible(snapshot);
    let fill = if checked {
        theme.indicator
    } else {
        theme.control_off
    };
    let foreground = if checked { theme.knob } else { theme.text };
    el().key(format!("{key_prefix}-media-{}", action.key_suffix()))
        .role("button")
        .label(label)
        .focusable(true)
        .disabled(!enabled)
        .checked(checked)
        .h(30.0)
        .px(10.0)
        .radius(rune::tok::radius::MD)
        .center()
        .fill(fill)
        .border(1.0, theme.card_border)
        .on_press_tx(move |state: &mut BrowserState, _tx| {
            if !enabled {
                return;
            }
            match action {
                MediaAction::Play => {
                    if let Some(player) = player_mut(state, surface) {
                        if player.snapshot().state == PlaybackState::Playing {
                            player.pause();
                        } else {
                            player.play();
                        }
                    }
                }
                MediaAction::Mute => {
                    if let Some(player) = player_mut(state, surface) {
                        let muted = player.snapshot().muted;
                        player.set_muted(!muted);
                    }
                }
            }
        })
        .child(text(visible).font(type_::LABEL).color(foreground))
}

fn seek_slider(
    key_prefix: &str,
    surface: MediaSurface,
    snapshot: &MediaSnapshot,
    enabled: bool,
    theme: &Theme,
) -> El {
    let max = snapshot.duration_seconds.unwrap_or(0.0).max(0.0);
    let value = snapshot.position_seconds.clamp(0.0, max.max(0.01));
    let step = 1.0f64;
    let range = max.max(0.01);
    let slider_width = 240.0f32;
    let value_at =
        move |x: f32| (f64::from((x / slider_width).clamp(0.0, 1.0)) * range).clamp(0.0, range);
    el().key(format!("{key_prefix}-media-seek"))
        .role("slider")
        .label("Playback position")
        .focusable(true)
        .disabled(!enabled || max <= 0.0)
        .size(slider_width, 20.0)
        .range_value(value, 0.0, range)
        .range_step(step)
        .a11y_value(format!("{} of {}", format_time(value), format_time(max)))
        .on_step(move |state: &mut BrowserState, steps, _tx| {
            if let Some(player) = player_mut(state, surface) {
                let current = player.snapshot().position_seconds;
                player.seek(current + steps as f64 * step);
            }
        })
        .on_drag(
            move |state: &mut BrowserState, drag: &mut Drag, tx| match drag.phase {
                Phase::Down => {
                    drag.data = value as f32;
                    if let Some(player) = player_mut(state, surface) {
                        player.seek(value_at(drag.x));
                    }
                }
                Phase::Move => {
                    if let Some(player) = player_mut(state, surface) {
                        player.seek(value_at(drag.x));
                    }
                    tx.instant();
                }
                Phase::Up => {}
            },
        )
        .child(
            row()
                .key(format!("{key_prefix}-media-seek-track"))
                .w_full()
                .h(4.0)
                .center_y()
                .radius(2.0)
                .fill(theme.control_track)
                .child(
                    el().w((slider_width * (value / range) as f32).clamp(0.0, slider_width))
                        .h(4.0)
                        .radius(2.0)
                        .fill(theme.indicator),
                ),
        )
}

fn volume_slider(
    key_prefix: &str,
    surface: MediaSurface,
    snapshot: &MediaSnapshot,
    enabled: bool,
    theme: &Theme,
) -> El {
    let value = snapshot.volume.clamp(0.0, 1.0);
    let width = 110.0f32;
    let step = 0.05f32;
    let value_at = move |x: f32| (x / width).clamp(0.0, 1.0);
    el().key(format!("{key_prefix}-media-volume"))
        .role("slider")
        .label("Volume")
        .focusable(true)
        .disabled(!enabled)
        .range_value(f64::from(value), 0.0, 1.0)
        .range_step(f64::from(step))
        .a11y_value(format!("{:.0}%", value * 100.0))
        .size(width, 20.0)
        .on_step(move |state: &mut BrowserState, steps, _tx| {
            if let Some(player) = player_mut(state, surface) {
                let current = player.snapshot().volume;
                player.set_volume(current + steps as f32 * step);
            }
        })
        .on_drag(
            move |state: &mut BrowserState, drag: &mut Drag, tx| match drag.phase {
                Phase::Down => {
                    drag.data = value;
                    if let Some(player) = player_mut(state, surface) {
                        player.set_volume(value_at(drag.x));
                    }
                }
                Phase::Move => {
                    if let Some(player) = player_mut(state, surface) {
                        player.set_volume(value_at(drag.x));
                    }
                    tx.instant();
                }
                Phase::Up => {}
            },
        )
        .child(
            row()
                .key(format!("{key_prefix}-media-volume-track"))
                .w_full()
                .h(4.0)
                .center_y()
                .radius(2.0)
                .fill(theme.control_track)
                .child(
                    el().w(width * value)
                        .h(4.0)
                        .radius(2.0)
                        .fill(theme.indicator),
                ),
        )
}

fn player_mut(state: &mut BrowserState, surface: MediaSurface) -> Option<&mut LocalMediaPlayer> {
    match surface {
        MediaSurface::Preview => state.preview.media_player.as_mut(),
        MediaSurface::QuickLook => state.quicklook.preview.media_player.as_mut(),
    }
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.to_owned())
}
