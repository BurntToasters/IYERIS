//! Local-file audio and video playback shared by Preview and Quick Look.
//!
//! Per-surface players enforce bounded local input, stale-request checks, and teardown on switch or close.
//! The full codec, startup, transport, and lifecycle failure inventory is maintained in
//! scripts/media-preview-failure-modes.md.

use rune::{Pixels, PlayerState};
use std::path::Path;

#[cfg(target_os = "linux")]
const LINUX_MEDIA_STARTUP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(12);
#[cfg(target_os = "linux")]
const LINUX_MEDIA_STARTUP_ERROR: &str = "GStreamer could not prepare this media. Install a decoder plugin for its codec or container, then reopen the file.";
#[cfg(target_os = "linux")]
const MAX_LINUX_MEDIA_STARTUPS: usize = 2;
#[cfg(target_os = "linux")]
static ACTIVE_LINUX_MEDIA_STARTUPS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[cfg(target_os = "linux")]
struct LinuxMediaStartupPermit;

#[cfg(target_os = "linux")]
impl LinuxMediaStartupPermit {
    fn try_acquire() -> Option<Self> {
        use std::sync::atomic::Ordering;

        let mut active = ACTIVE_LINUX_MEDIA_STARTUPS.load(Ordering::Acquire);
        loop {
            if active >= MAX_LINUX_MEDIA_STARTUPS {
                return None;
            }
            match ACTIVE_LINUX_MEDIA_STARTUPS.compare_exchange_weak(
                active,
                active + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Some(Self),
                Err(current) => active = current,
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for LinuxMediaStartupPermit {
    fn drop(&mut self) {
        ACTIVE_LINUX_MEDIA_STARTUPS.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaKind {
    Audio,
    Video,
}

impl MediaKind {
    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Video => "video",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PlaybackState {
    Loading,
    Ready,
    Playing,
    Ended,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MediaSnapshot {
    pub(crate) state: PlaybackState,
    pub(crate) position_seconds: f64,
    pub(crate) duration_seconds: Option<f64>,
    pub(crate) natural_size: Option<(u32, u32)>,
    pub(crate) has_sound: Option<bool>,
    pub(crate) muted: bool,
    pub(crate) volume: f32,
}

enum Backend {
    Rune(rune::Player),
    #[cfg(target_os = "linux")]
    GStreamer(gstreamer_backend::GStreamerPlayer),
    #[cfg(target_os = "linux")]
    GStreamerOpening(
        std::sync::mpsc::Receiver<Result<gstreamer_backend::GStreamerPlayer, String>>,
        std::time::Instant,
    ),
    #[cfg(target_os = "linux")]
    GStreamerFailed(String),
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    Unsupported(String),
}

/// A distinct local player owned by one PreviewState. No player handle is shared between the
/// sidebar Preview and the independent Quick Look modal.
pub(crate) struct LocalMediaPlayer {
    kind: MediaKind,
    backend: Backend,
    #[cfg(target_os = "linux")]
    linux_pixels: Option<Pixels>,
    #[cfg(target_os = "linux")]
    last_frame_sequence: u64,
    #[cfg(target_os = "linux")]
    linux_desired_playing: bool,
    last_snapshot: MediaSnapshot,
}

impl LocalMediaPlayer {
    pub(crate) fn open_file(
        path: &Path,
        kind: MediaKind,
        autoplay: bool,
        waker: Option<rune::Waker>,
    ) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        let backend = {
            let startup_permit = LinuxMediaStartupPermit::try_acquire().ok_or_else(|| {
                "The system media decoder is still opening another file. Wait for it to finish before starting another preview.".to_owned()
            })?;
            let (sender, receiver) = std::sync::mpsc::channel();
            let media_path = path.to_path_buf();
            let worker_waker = waker.clone();
            let completion_waker = waker.clone();
            std::thread::Builder::new()
                .name("iyeris-media-open".into())
                .spawn(move || {
                    let _startup_permit = startup_permit;
                    let result = gstreamer_backend::GStreamerPlayer::open_file(
                        &media_path,
                        kind,
                        worker_waker,
                    );
                    if sender.send(result).is_ok()
                        && let Some(waker) = completion_waker
                    {
                        waker();
                    }
                })
                .map_err(|error| format!("Could not start the GStreamer media worker: {error}"))?;
            Backend::GStreamerOpening(receiver, std::time::Instant::now())
        };

        #[cfg(any(target_os = "macos", target_os = "windows"))]
        let backend = {
            let player = match kind {
                MediaKind::Audio => rune::Player::audio(path.to_path_buf()),
                MediaKind::Video => rune::Player::file(path.to_path_buf()),
            };
            // v3's <video controls> starts unmuted. Rune defaults video to muted, so make the
            // native player match the prior Preview and Quick Look behavior explicitly.
            player.set_muted(false);
            if kind == MediaKind::Video {
                player.preload();
            }
            if let Some(waker) = waker {
                player.set_waker(waker);
            }
            Backend::Rune(player)
        };

        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        let backend =
            Backend::Unsupported("Media playback is unavailable on this platform.".into());

        let mut player = Self {
            kind,
            backend,
            #[cfg(target_os = "linux")]
            linux_pixels: None,
            #[cfg(target_os = "linux")]
            last_frame_sequence: 0,
            #[cfg(target_os = "linux")]
            linux_desired_playing: autoplay,
            last_snapshot: MediaSnapshot {
                state: PlaybackState::Loading,
                position_seconds: 0.0,
                duration_seconds: None,
                natural_size: None,
                has_sound: None,
                muted: false,
                volume: 1.0,
            },
        };
        if autoplay {
            player.play();
        }
        player.last_snapshot = player.snapshot();
        Ok(player)
    }

    pub(crate) fn snapshot(&self) -> MediaSnapshot {
        match &self.backend {
            Backend::Rune(player) => MediaSnapshot {
                state: match player.state() {
                    PlayerState::Loading => PlaybackState::Loading,
                    PlayerState::Ready => PlaybackState::Ready,
                    PlayerState::Playing => PlaybackState::Playing,
                    PlayerState::Ended => PlaybackState::Ended,
                    PlayerState::Failed(error) => PlaybackState::Failed(error),
                    _ => PlaybackState::Loading,
                },
                position_seconds: finite_nonnegative(player.time()),
                duration_seconds: player
                    .duration()
                    .filter(|duration| duration.is_finite() && *duration > 0.0),
                natural_size: player.natural_size(),
                has_sound: player.has_sound(),
                muted: player.muted(),
                volume: player.volume().clamp(0.0, 1.0),
            },
            #[cfg(target_os = "linux")]
            Backend::GStreamer(player) => player.snapshot(),
            #[cfg(target_os = "linux")]
            Backend::GStreamerOpening(..) => MediaSnapshot {
                state: PlaybackState::Loading,
                position_seconds: 0.0,
                duration_seconds: None,
                natural_size: None,
                has_sound: None,
                muted: false,
                volume: 1.0,
            },
            #[cfg(target_os = "linux")]
            Backend::GStreamerFailed(error) => MediaSnapshot {
                state: PlaybackState::Failed(error.clone()),
                position_seconds: 0.0,
                duration_seconds: None,
                natural_size: None,
                has_sound: None,
                muted: false,
                volume: 1.0,
            },
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(error) => MediaSnapshot {
                state: PlaybackState::Failed(error.clone()),
                position_seconds: 0.0,
                duration_seconds: None,
                natural_size: None,
                has_sound: None,
                muted: true,
                volume: 1.0,
            },
        }
    }

    pub(crate) fn poll(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        {
            let opened = match &self.backend {
                Backend::GStreamerOpening(receiver, opened_at) => match receiver.try_recv() {
                    Ok(result) => Some(result),
                    Err(std::sync::mpsc::TryRecvError::Empty)
                        if opened_at.elapsed() >= LINUX_MEDIA_STARTUP_TIMEOUT =>
                    {
                        Some(Err(LINUX_MEDIA_STARTUP_ERROR.into()))
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => None,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(
                        "GStreamer media setup stopped before it could open the file.".into(),
                    )),
                },
                _ => None,
            };
            if let Some(opened) = opened {
                match opened {
                    Ok(player) => {
                        self.backend = Backend::GStreamer(player);
                        if self.linux_desired_playing
                            && let Backend::GStreamer(player) = &mut self.backend
                        {
                            player.play();
                        }
                    }
                    Err(error) => self.backend = Backend::GStreamerFailed(error),
                }
            }
        }
        #[cfg(target_os = "linux")]
        let frame_changed = {
            let mut frame_changed = false;
            if let Backend::GStreamer(player) = &mut self.backend {
                player.poll();
                if let Some((sequence, width, height, rgba)) =
                    player.take_new_frame(self.last_frame_sequence)
                {
                    let pixels = self.linux_pixels.get_or_insert_with(Pixels::new);
                    pixels.set(width, height, rgba);
                    self.last_frame_sequence = sequence;
                    frame_changed = true;
                }
            }
            frame_changed
        };
        let snapshot = self.snapshot();
        #[cfg(target_os = "linux")]
        let changed = frame_changed || snapshot != self.last_snapshot;
        #[cfg(not(target_os = "linux"))]
        let changed = snapshot != self.last_snapshot;
        self.last_snapshot = snapshot;
        changed
    }

    pub(crate) fn play(&mut self) {
        #[cfg(target_os = "linux")]
        {
            self.linux_desired_playing = true;
        }
        match &mut self.backend {
            Backend::Rune(player) => player.play(),
            #[cfg(target_os = "linux")]
            Backend::GStreamer(player) => player.play(),
            #[cfg(target_os = "linux")]
            Backend::GStreamerOpening(..) | Backend::GStreamerFailed(_) => {}
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(_) => {}
        }
    }

    pub(crate) fn pause(&mut self) {
        #[cfg(target_os = "linux")]
        {
            self.linux_desired_playing = false;
        }
        match &mut self.backend {
            Backend::Rune(player) => player.pause(),
            #[cfg(target_os = "linux")]
            Backend::GStreamer(player) => player.pause(),
            #[cfg(target_os = "linux")]
            Backend::GStreamerOpening(..) | Backend::GStreamerFailed(_) => {}
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(_) => {}
        }
    }

    pub(crate) fn seek(&mut self, seconds: f64) {
        let seconds = finite_nonnegative(seconds);
        match &mut self.backend {
            Backend::Rune(player) => player.seek(seconds),
            #[cfg(target_os = "linux")]
            Backend::GStreamer(player) => player.seek(seconds),
            #[cfg(target_os = "linux")]
            Backend::GStreamerOpening(..) | Backend::GStreamerFailed(_) => {}
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(_) => {}
        }
    }

    pub(crate) fn set_muted(&mut self, muted: bool) {
        match &mut self.backend {
            Backend::Rune(player) => player.set_muted(muted),
            #[cfg(target_os = "linux")]
            Backend::GStreamer(player) => player.set_muted(muted),
            #[cfg(target_os = "linux")]
            Backend::GStreamerOpening(..) | Backend::GStreamerFailed(_) => {}
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(_) => {}
        }
    }

    pub(crate) fn set_volume(&mut self, volume: f32) {
        let volume = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        match &mut self.backend {
            Backend::Rune(player) => player.set_volume(volume),
            #[cfg(target_os = "linux")]
            Backend::GStreamer(player) => player.set_volume(volume),
            #[cfg(target_os = "linux")]
            Backend::GStreamerOpening(..) | Backend::GStreamerFailed(_) => {}
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(_) => {}
        }
    }

    pub(crate) fn stop(&mut self) {
        match &mut self.backend {
            Backend::Rune(player) => player.pause(),
            #[cfg(target_os = "linux")]
            Backend::GStreamer(player) => player.stop(),
            #[cfg(target_os = "linux")]
            Backend::GStreamerOpening(..) | Backend::GStreamerFailed(_) => {}
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(_) => {}
        }
        #[cfg(target_os = "linux")]
        {
            self.linux_pixels = None;
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        matches!(
            self.snapshot().state,
            PlaybackState::Loading | PlaybackState::Playing
        )
    }

    pub(crate) fn native_player(&self) -> Option<&rune::Player> {
        match &self.backend {
            Backend::Rune(player) => Some(player),
            #[cfg(target_os = "linux")]
            Backend::GStreamer(_) | Backend::GStreamerOpening(..) | Backend::GStreamerFailed(_) => {
                None
            }
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(_) => None,
        }
    }

    pub(crate) fn controls_available(&self) -> bool {
        match &self.backend {
            Backend::Rune(_) => true,
            #[cfg(target_os = "linux")]
            Backend::GStreamer(_) => true,
            #[cfg(target_os = "linux")]
            Backend::GStreamerOpening(..) | Backend::GStreamerFailed(_) => false,
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            Backend::Unsupported(_) => false,
        }
    }

    pub(crate) fn pixels(&self) -> Option<&Pixels> {
        #[cfg(target_os = "linux")]
        {
            self.linux_pixels.as_ref()
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }

    pub(crate) fn kind(&self) -> MediaKind {
        self.kind
    }
}

impl Drop for LocalMediaPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(crate) fn format_time(seconds: f64) -> String {
    let seconds = finite_nonnegative(seconds).floor() as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn finite_nonnegative(seconds: f64) -> f64 {
    if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    }
}

#[cfg(target_os = "linux")]
mod gstreamer_backend {
    use super::{
        LINUX_MEDIA_STARTUP_ERROR, LINUX_MEDIA_STARTUP_TIMEOUT, MediaKind, MediaSnapshot,
        PlaybackState,
    };
    use gstreamer::prelude::*;
    use rune::Waker;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    const MAX_VIDEO_SIDE: i32 = 4096;
    const MAX_VIDEO_FRAME_BYTES: usize = 64 * 1024 * 1024;

    struct VideoFrame {
        sequence: u64,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    }

    #[derive(Default)]
    struct FrameState {
        latest: Option<VideoFrame>,
        next_sequence: u64,
        error: Option<String>,
    }

    pub(super) struct GStreamerPlayer {
        pipeline: gstreamer::Pipeline,
        playbin: gstreamer::Element,
        bus: gstreamer::Bus,
        frame: Arc<Mutex<FrameState>>,
        state: PlaybackState,
        playing: bool,
        ever_prepared: bool,
        opened_at: std::time::Instant,
        muted: bool,
        volume: f32,
        has_video_frame: bool,
        waker: Option<Waker>,
    }

    impl GStreamerPlayer {
        pub(super) fn open_file(
            path: &Path,
            kind: MediaKind,
            waker: Option<Waker>,
        ) -> Result<Self, String> {
            gstreamer::init()
                .map_err(|error| format!("GStreamer initialization failed: {error}"))?;
            let uri = gstreamer::glib::filename_to_uri(path, None)
                .map_err(|error| format!("Could not open local media path: {error}"))?;
            let pipeline = gstreamer::Pipeline::new();
            let playbin = gstreamer::ElementFactory::make("playbin")
                .build()
                .map_err(|error| format!("GStreamer playbin is unavailable: {error}"))?;
            let frame = Arc::new(Mutex::new(FrameState::default()));

            if kind == MediaKind::Video {
                let caps = gstreamer::Caps::builder("video/x-raw")
                    .field("format", "RGBA")
                    .field("width", gstreamer::IntRange::new(1, MAX_VIDEO_SIDE))
                    .field("height", gstreamer::IntRange::new(1, MAX_VIDEO_SIDE))
                    .build();
                let video_sink = gstreamer::ElementFactory::make("appsink")
                    .build()
                    .map_err(|error| format!("GStreamer appsink is unavailable: {error}"))?
                    .downcast::<gstreamer_app::AppSink>()
                    .map_err(|_| "GStreamer appsink has an unexpected type".to_owned())?;
                video_sink.set_property("caps", &caps);
                video_sink.set_property("max-buffers", 1u32);
                video_sink.set_property("drop", true);
                video_sink.set_property("sync", true);
                let preroll_frame = Arc::clone(&frame);
                let preroll_waker = waker.clone();
                let sample_frame = Arc::clone(&frame);
                let sample_waker = waker.clone();
                video_sink.set_callbacks(
                    gstreamer_app::AppSinkCallbacks::builder()
                        .new_preroll(move |sink| {
                            let sample = sink
                                .pull_preroll()
                                .map_err(|_| gstreamer::FlowError::Error)?;
                            publish_frame(sample, &preroll_frame, &preroll_waker)
                        })
                        .new_sample(move |sink| {
                            let sample = sink
                                .pull_sample()
                                .map_err(|_| gstreamer::FlowError::Error)?;
                            publish_frame(sample, &sample_frame, &sample_waker)
                        })
                        .build(),
                );
                playbin.set_property("video-sink", &video_sink);
            } else {
                let video_sink = gstreamer::ElementFactory::make("fakesink")
                    .build()
                    .map_err(|error| format!("GStreamer fakesink is unavailable: {error}"))?;
                video_sink.set_property("sync", false);
                playbin.set_property("video-sink", &video_sink);
            }

            let audio_sink = gstreamer::ElementFactory::make("autoaudiosink")
                .build()
                .map_err(|error| format!("No GStreamer audio output is available: {error}"))?;
            playbin.set_property("audio-sink", &audio_sink);
            playbin.set_property("uri", uri.as_str());
            playbin.set_property("mute", false);
            playbin.set_property("volume", 1.0f64);
            pipeline
                .add(&playbin)
                .map_err(|error| format!("Could not create GStreamer pipeline: {error}"))?;
            let bus = pipeline
                .bus()
                .ok_or_else(|| "GStreamer pipeline has no message bus".to_owned())?;
            pipeline
                .set_state(gstreamer::State::Paused)
                .map_err(|error| format!("GStreamer could not open this media: {error}"))?;

            Ok(Self {
                pipeline,
                playbin,
                bus,
                frame,
                state: PlaybackState::Loading,
                playing: false,
                ever_prepared: false,
                opened_at: std::time::Instant::now(),
                muted: false,
                volume: 1.0,
                has_video_frame: false,
                waker,
            })
        }

        pub(super) fn snapshot(&self) -> MediaSnapshot {
            let frame_state = self
                .frame
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let state = frame_state.error.as_ref().map_or_else(
                || self.state.clone(),
                |error| PlaybackState::Failed(error.clone()),
            );
            let natural_size = frame_state
                .latest
                .as_ref()
                .map(|frame| (frame.width, frame.height));
            drop(frame_state);
            MediaSnapshot {
                state,
                position_seconds: self
                    .pipeline
                    .query_position::<gstreamer::ClockTime>()
                    .map_or(0.0, |time| time.nseconds() as f64 / 1_000_000_000.0),
                duration_seconds: self
                    .pipeline
                    .query_duration::<gstreamer::ClockTime>()
                    .map(|time| time.nseconds() as f64 / 1_000_000_000.0)
                    .filter(|duration| duration.is_finite() && *duration > 0.0),
                natural_size,
                has_sound: None,
                muted: self.muted,
                volume: self.volume,
            }
        }

        pub(super) fn take_new_frame(
            &mut self,
            previous_sequence: u64,
        ) -> Option<(u64, u32, u32, Vec<u8>)> {
            let mut frame = self
                .frame
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let latest = frame.latest.as_ref()?;
            if latest.sequence == previous_sequence {
                return None;
            }
            let result = (
                latest.sequence,
                latest.width,
                latest.height,
                latest.rgba.clone(),
            );
            self.has_video_frame = true;
            Some(result)
        }

        pub(super) fn play(&mut self) {
            if matches!(self.state, PlaybackState::Ended) {
                self.seek(0.0);
            }
            let _ = self.pipeline.set_state(gstreamer::State::Playing);
            self.playing = true;
            self.state = PlaybackState::Loading;
            if let Some(waker) = &self.waker {
                waker();
            }
        }

        pub(super) fn pause(&mut self) {
            let _ = self.pipeline.set_state(gstreamer::State::Paused);
            self.playing = false;
            if let Some(waker) = &self.waker {
                waker();
            }
        }

        pub(super) fn seek(&mut self, seconds: f64) {
            let nanos = (seconds.max(0.0) * 1_000_000_000.0).min(u64::MAX as f64) as u64;
            let _ = self.pipeline.seek_simple(
                gstreamer::SeekFlags::FLUSH | gstreamer::SeekFlags::ACCURATE,
                gstreamer::ClockTime::from_nseconds(nanos),
            );
            if let Some(waker) = &self.waker {
                waker();
            }
        }

        pub(super) fn set_muted(&mut self, muted: bool) {
            self.playbin.set_property("mute", muted);
            self.muted = muted;
            if let Some(waker) = &self.waker {
                waker();
            }
        }

        pub(super) fn set_volume(&mut self, volume: f32) {
            self.playbin
                .set_property("volume", f64::from(volume.clamp(0.0, 1.0)));
            self.volume = volume.clamp(0.0, 1.0);
            if let Some(waker) = &self.waker {
                waker();
            }
        }

        pub(super) fn stop(&mut self) {
            let _ = self.pipeline.set_state(gstreamer::State::Null);
            self.playing = false;
        }

        pub(super) fn poll(&mut self) {
            let message_types = [
                gstreamer::MessageType::Error,
                gstreamer::MessageType::Eos,
                gstreamer::MessageType::StateChanged,
            ];
            while let Some(message) = self
                .bus
                .timed_pop_filtered(gstreamer::ClockTime::ZERO, &message_types)
            {
                use gstreamer::MessageView;
                match message.view() {
                    MessageView::Error(error) => {
                        let detail = error
                            .debug()
                            .map_or_else(String::new, |debug| format!(" ({debug})"));
                        self.state = PlaybackState::Failed(format!("{}{detail}", error.error()));
                        self.playing = false;
                    }
                    MessageView::Eos(..) => {
                        self.state = PlaybackState::Ended;
                        self.playing = false;
                    }
                    _ => {}
                }
            }
            if let Some(error) = self
                .frame
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .error
                .clone()
            {
                self.state = PlaybackState::Failed(error);
            }
            if matches!(self.state, PlaybackState::Failed(_)) {
                let _ = self.pipeline.set_state(gstreamer::State::Null);
                self.playing = false;
                return;
            }
            if self.state == PlaybackState::Ended {
                return;
            }

            let pipeline_state = self.pipeline.current_state();
            let prepared = self.has_video_frame
                || matches!(
                    pipeline_state,
                    gstreamer::State::Paused | gstreamer::State::Playing
                );
            self.ever_prepared |= prepared;
            if !self.ever_prepared && self.opened_at.elapsed() >= LINUX_MEDIA_STARTUP_TIMEOUT {
                self.state = PlaybackState::Failed(LINUX_MEDIA_STARTUP_ERROR.into());
                let _ = self.pipeline.set_state(gstreamer::State::Null);
                self.playing = false;
            } else {
                self.state = if self.playing && pipeline_state == gstreamer::State::Playing {
                    PlaybackState::Playing
                } else if !self.playing && pipeline_state == gstreamer::State::Paused {
                    PlaybackState::Ready
                } else {
                    PlaybackState::Loading
                };
            }
        }
    }

    impl Drop for GStreamerPlayer {
        fn drop(&mut self) {
            // Also covers an open that finishes after its PreviewState was replaced and its
            // receiver was dropped. Discarding that stale worker result must stop the pipeline.
            let _ = self.pipeline.set_state(gstreamer::State::Null);
        }
    }

    fn publish_frame(
        sample: gstreamer::Sample,
        frame: &Arc<Mutex<FrameState>>,
        waker: &Option<Waker>,
    ) -> Result<gstreamer::FlowSuccess, gstreamer::FlowError> {
        let caps = sample.caps().ok_or(gstreamer::FlowError::NotNegotiated)?;
        let structure = caps
            .structure(0)
            .ok_or(gstreamer::FlowError::NotNegotiated)?;
        let width = structure
            .get::<i32>("width")
            .map_err(|_| gstreamer::FlowError::NotNegotiated)?;
        let height = structure
            .get::<i32>("height")
            .map_err(|_| gstreamer::FlowError::NotNegotiated)?;
        let byte_count = usize::try_from(width)
            .ok()
            .and_then(|width| {
                usize::try_from(height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .and_then(|pixels| pixels.checked_mul(4));
        let Some(byte_count) = byte_count.filter(|count| {
            width > 0
                && height > 0
                && width <= MAX_VIDEO_SIDE
                && height <= MAX_VIDEO_SIDE
                && *count <= MAX_VIDEO_FRAME_BYTES
        }) else {
            let message = "Video frame exceeds the 4096 × 4096 preview decode limit.".to_owned();
            frame
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .error = Some(message);
            return Err(gstreamer::FlowError::Error);
        };
        let buffer = sample.buffer().ok_or(gstreamer::FlowError::Error)?;
        let mapped = buffer
            .map_readable()
            .map_err(|_| gstreamer::FlowError::Error)?;
        if mapped.as_slice().len() < byte_count {
            return Err(gstreamer::FlowError::Error);
        }
        let mut state = frame
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.next_sequence = state.next_sequence.wrapping_add(1);
        let sequence = state.next_sequence;
        state.latest = Some(VideoFrame {
            sequence,
            width: width as u32,
            height: height as u32,
            rgba: mapped.as_slice()[..byte_count].to_vec(),
        });
        drop(state);
        if let Some(waker) = waker {
            waker();
        }
        Ok(gstreamer::FlowSuccess::Ok)
    }

    impl Drop for GStreamerPlayer {
        fn drop(&mut self) {
            let _ = self.pipeline.set_state(gstreamer::State::Null);
        }
    }
}
