//! Native file hover-card state.
//!
//! Failure modes this state must prevent:
//! - A card appears immediately or after the pointer/focus has moved: bind the 1000 ms deadline
//!   to one generation and row identity, and revalidate it at presentation time.
//! - A stale row name, size, date, or type is shown after a listing update: copy only cached row
//!   metadata and compare it with the current pane/column cache before showing.
//! - Unsupported, non-regular, or oversized files trigger work or exceed preferences: classify the
//!   cached row before starting, and use the configured thumbnail byte limit with the shared bounded
//!   preview reader.
//! - A hover rereads an image already decoded by Preview, or rapid hover changes create unbounded
//!   readers/decoders: borrow exact-path Preview pixels and allow at most one owned load at a time.
//! - An asynchronous read or decode updates a different row after leave, selection, navigation,
//!   tab/window change, or setting disable: gate every completion by request generation and full
//!   cached listing identity, while retaining the icon fallback on every failure.
//! - Image orientation, SVG safety, or decoder memory limits differ from normal Preview: reuse its
//!   bounded image reader, preflight, Rune image decoder, and decoded `ImagePreview` representation.
//! - Pointer leave, focus move, press, scroll, drag, modal display, or virtual-row unmount leaves a
//!   pending or visible card behind: every owning interaction cancels the target.
//! - A late timer shows content for a prior tab, path, pane, or window: capture those identities
//!   and invalidate when any owner changes.
//! - Disabling File Hover Details leaves a card visible or a timer armed: check the live setting
//!   both when entering and when polling the deadline.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use iyeris_core::settings_v4::ActivePane;
use rune::{ScrollPos, Waker};

use crate::shell_preview::image_preview::{self, ImagePreview};

pub(crate) const HOVER_CARD_DELAY: Duration = Duration::from_millis(1000);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HoverCardScope {
    pub(crate) window_key: String,
    pub(crate) tab_id: String,
    pub(crate) pane: ActivePane,
    pub(crate) owner_path: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HoverCardTarget {
    pub(crate) anchor_key: String,
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) modified: f64,
    pub(crate) is_directory: bool,
    pub(crate) kind: String,
    pub(crate) scope: HoverCardScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetSource {
    Pointer,
    Keyboard,
}

#[derive(Clone, Debug)]
struct PendingFocus {
    target: HoverCardTarget,
    due: Instant,
    generation: u64,
}

#[derive(Clone, Debug)]
struct SuppressedPointerTarget {
    window_key: String,
    tab_id: String,
    pane: ActivePane,
    path: String,
    anchor_key: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HoverCardImageRequest {
    generation: u64,
    target: HoverCardTarget,
    max_bytes: u64,
}

struct HoverCardImageCompletion {
    request: HoverCardImageRequest,
    result: Result<Vec<u8>, String>,
}

pub(crate) struct HoverCardState {
    pub(crate) target: Option<HoverCardTarget>,
    source: Option<TargetSource>,
    pointer_inside: bool,
    card_hovered: bool,
    drag_active: bool,
    suppressed_pointer_target: Option<SuppressedPointerTarget>,
    pending_focus: Option<PendingFocus>,
    focused_anchor: Option<String>,
    suppressed_focus_anchor: Option<String>,
    generation: u64,
    latest_pointer_position: Option<(f32, f32)>,
    pointer_anchor_position: Option<(f32, f32)>,
    image_preview: ImagePreview,
    image_request: Option<HoverCardImageRequest>,
    image_read: Option<HoverCardImageRequest>,
    image_decoding: bool,
    image_sender: mpsc::Sender<HoverCardImageCompletion>,
    image_receiver: mpsc::Receiver<HoverCardImageCompletion>,
    scroll_epoch: Rc<Cell<u64>>,
    observed_scroll_epoch: u64,
}

impl Default for HoverCardState {
    fn default() -> Self {
        let (image_sender, image_receiver) = mpsc::channel();
        Self {
            target: None,
            source: None,
            pointer_inside: false,
            card_hovered: false,
            drag_active: false,
            suppressed_pointer_target: None,
            pending_focus: None,
            focused_anchor: None,
            suppressed_focus_anchor: None,
            generation: 0,
            latest_pointer_position: None,
            pointer_anchor_position: None,
            image_preview: ImagePreview::default(),
            image_request: None,
            image_read: None,
            image_decoding: false,
            image_sender,
            image_receiver,
            scroll_epoch: Rc::new(Cell::new(0)),
            observed_scroll_epoch: 0,
        }
    }
}

impl HoverCardState {
    pub(crate) fn image_request(&self, max_bytes: u64) -> Option<HoverCardImageRequest> {
        Some(HoverCardImageRequest {
            generation: self.generation,
            target: self.target.as_ref()?.clone(),
            max_bytes,
        })
    }

    pub(crate) fn image_preview_for(&self, target: &HoverCardTarget) -> Option<&ImagePreview> {
        let request = self.image_request.as_ref()?;
        if request.generation == self.generation
            && request.target == *target
            && self.image_preview.dimensions().is_some()
        {
            Some(&self.image_preview)
        } else {
            None
        }
    }

    pub(crate) fn poll_image(
        &mut self,
        request: Option<HoverCardImageRequest>,
        waker: Option<Waker>,
    ) -> bool {
        let mut changed = false;
        let mut completed = Vec::new();
        while let Ok(completion) = self.image_receiver.try_recv() {
            completed.push(completion);
        }

        for completion in completed {
            if self.image_read.as_ref() == Some(&completion.request) {
                self.image_read = None;
            }
            if self.request_is_current(&completion.request, request.as_ref()) {
                self.image_preview.begin(waker.clone());
                self.image_request = Some(completion.request.clone());
                match completion.result {
                    Ok(bytes) => {
                        if self.image_preview.load(bytes).is_ok() {
                            self.image_decoding = true;
                        } else {
                            self.image_preview.clear();
                            self.image_decoding = false;
                        }
                    }
                    Err(_) => {
                        self.image_preview.clear();
                        self.image_decoding = false;
                    }
                }
                changed = true;
            }
        }

        if self.image_decoding
            && let Some(result) = self.image_preview.poll()
        {
            self.image_decoding = false;
            changed |= result.is_ok();
        }

        let request_matches_image = request.as_ref() == self.image_request.as_ref();
        if !self.image_decoding
            && self.image_read.is_none()
            && !request_matches_image
            && (self.image_request.is_some() || self.image_preview.dimensions().is_some())
        {
            self.image_preview.clear();
            self.image_request = None;
            changed = true;
        }

        if let Some(request) = request
            && self.image_read.is_none()
            && !self.image_decoding
            && self.image_request.as_ref() != Some(&request)
        {
            self.image_preview.begin(waker.clone());
            self.image_request = Some(request.clone());
            self.image_read = Some(request.clone());
            let sender = self.image_sender.clone();
            tokio::spawn(async move {
                let result =
                    image_preview::read_image_bytes(request.target.path.clone(), request.max_bytes)
                        .await
                        .map_err(|error| error.to_string());
                if sender
                    .send(HoverCardImageCompletion { request, result })
                    .is_ok()
                    && let Some(waker) = waker
                {
                    waker();
                }
            });
        }

        changed
    }

    fn request_is_current(
        &self,
        completion: &HoverCardImageRequest,
        current: Option<&HoverCardImageRequest>,
    ) -> bool {
        self.image_read.is_none()
            && current == Some(completion)
            && self.generation == completion.generation
            && self.target.as_ref() == Some(&completion.target)
    }

    pub(crate) fn pointer_move(&mut self, x: f32, y: f32) {
        if x.is_finite() && y.is_finite() {
            self.latest_pointer_position = Some((x, y));
        }
    }

    pub(crate) fn pointer_anchor(&self) -> Option<(f32, f32)> {
        if !self.drag_active && self.source == Some(TargetSource::Pointer) && self.target.is_some()
        {
            self.pointer_anchor_position
        } else {
            None
        }
    }

    pub(crate) fn suppresses_pointer_target(&mut self, target: &HoverCardTarget) -> bool {
        let Some(suppressed) = self.suppressed_pointer_target.as_ref() else {
            return false;
        };
        if suppressed.window_key == target.scope.window_key
            && suppressed.tab_id == target.scope.tab_id
            && suppressed.pane == target.scope.pane
            && suppressed.path == target.path
            && suppressed.anchor_key == target.anchor_key
        {
            true
        } else {
            self.suppressed_pointer_target = None;
            false
        }
    }

    pub(crate) fn enter(&mut self, target: HoverCardTarget) {
        if self.target.as_ref() == Some(&target) && self.source == Some(TargetSource::Pointer) {
            self.pointer_inside = true;
            self.pending_focus = None;
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        self.target = Some(target);
        self.pointer_anchor_position = self.latest_pointer_position;
        self.source = Some(TargetSource::Pointer);
        self.pointer_inside = true;
        self.card_hovered = false;
        self.pending_focus = None;
        self.focused_anchor = None;
        self.suppressed_focus_anchor = None;
        self.latest_pointer_position = None;
    }

    pub(crate) fn leave(&mut self, target: &HoverCardTarget) {
        if self
            .suppressed_pointer_target
            .as_ref()
            .is_some_and(|suppressed| {
                suppressed.window_key == target.scope.window_key
                    && suppressed.tab_id == target.scope.tab_id
                    && suppressed.pane == target.scope.pane
                    && suppressed.path == target.path
                    && suppressed.anchor_key == target.anchor_key
            })
        {
            self.suppressed_pointer_target = None;
        }
        let keyboard_target = self.source == Some(TargetSource::Keyboard);
        let pointer_target = self.source == Some(TargetSource::Pointer)
            && self
                .target
                .as_ref()
                .is_some_and(|active| active.anchor_key == target.anchor_key);
        if keyboard_target || pointer_target {
            let focus_anchor = self.target.as_ref().map_or_else(
                || target.anchor_key.clone(),
                |active| active.anchor_key.clone(),
            );
            self.pointer_inside = false;
            if !self.card_hovered {
                self.clear_target();
                self.suppressed_focus_anchor = Some(focus_anchor.clone());
                self.focused_anchor = Some(focus_anchor);
            }
        }
    }

    pub(crate) fn card_hovered(&mut self, inside: bool) {
        self.card_hovered = inside;
        if !inside && !self.pointer_inside && self.target.is_some() {
            let focus_anchor = self.target.as_ref().map(|target| target.anchor_key.clone());
            self.clear_target();
            self.suppressed_focus_anchor = focus_anchor.clone();
            self.focused_anchor = focus_anchor;
        }
    }

    pub(crate) fn clear(&mut self) -> bool {
        let was_open = self.target.is_some() || self.pending_focus.is_some();
        self.clear_target();
        self.pending_focus = None;
        self.focused_anchor = None;
        self.suppressed_focus_anchor = None;
        was_open
    }

    pub(crate) fn drag_started(
        &mut self,
        pane: ActivePane,
        path: &str,
        anchor_key: &str,
        window_key: &str,
        tab_id: &str,
    ) {
        let focused_anchor = self.focused_anchor.clone();
        self.clear();
        self.drag_active = true;
        self.suppressed_focus_anchor = focused_anchor;
        self.suppressed_pointer_target = Some(SuppressedPointerTarget {
            window_key: window_key.to_owned(),
            tab_id: tab_id.to_owned(),
            pane,
            path: path.to_owned(),
            anchor_key: anchor_key.to_owned(),
        });
    }

    pub(crate) fn drag_ended(&mut self) {
        self.drag_active = false;
    }

    pub(crate) fn clear_pointer_suppression(&mut self) {
        self.suppressed_pointer_target = None;
    }

    pub(crate) fn is_drag_active(&self) -> bool {
        self.drag_active
    }

    pub(crate) fn suppress_focus_until_change(&mut self, anchor_key: Option<&str>) {
        self.suppressed_focus_anchor = anchor_key.map(str::to_owned);
    }

    pub(crate) fn observe_focus(&mut self, target: Option<HoverCardTarget>, now: Instant) {
        if self.drag_active || self.pointer_inside || self.card_hovered {
            return;
        }

        let Some(target) = target else {
            self.focused_anchor = None;
            self.pending_focus = None;
            self.suppressed_focus_anchor = None;
            if self.source == Some(TargetSource::Keyboard) {
                self.clear_target();
            }
            return;
        };

        if self.suppressed_focus_anchor.as_deref() == Some(target.anchor_key.as_str()) {
            self.focused_anchor = Some(target.anchor_key);
            self.pending_focus = None;
            return;
        }
        self.suppressed_focus_anchor = None;

        if self.source == Some(TargetSource::Keyboard) && self.target.as_ref() == Some(&target) {
            self.focused_anchor = Some(target.anchor_key);
            self.pending_focus = None;
            return;
        }

        if self.focused_anchor.as_deref() == Some(target.anchor_key.as_str())
            && self
                .pending_focus
                .as_ref()
                .is_some_and(|pending| pending.target == target)
        {
            return;
        }

        if self.source == Some(TargetSource::Keyboard) {
            self.clear_target();
        }
        self.generation = self.generation.wrapping_add(1);
        self.focused_anchor = Some(target.anchor_key.clone());
        self.pending_focus = Some(PendingFocus {
            target,
            due: now + HOVER_CARD_DELAY,
            generation: self.generation,
        });
    }

    pub(crate) fn poll_focus(&mut self, now: Instant) -> Option<Duration> {
        let pending = self.pending_focus.as_ref()?;
        if now >= pending.due {
            let pending = self.pending_focus.take()?;
            if pending.generation == self.generation {
                self.target = Some(pending.target);
                self.source = Some(TargetSource::Keyboard);
                self.pointer_anchor_position = None;
                self.pointer_inside = false;
                self.card_hovered = false;
            }
            None
        } else {
            Some(pending.due.duration_since(now))
        }
    }

    pub(crate) fn scroll_handler(&self) -> impl Fn(ScrollPos) + 'static {
        let scroll_epoch = self.scroll_epoch.clone();
        move |_position| {
            if rune::scroll_watch_state().0 {
                scroll_epoch.set(scroll_epoch.get().wrapping_add(1));
            }
        }
    }

    pub(crate) fn poll_scroll(&mut self) -> bool {
        let epoch = self.scroll_epoch.get();
        let changed = epoch != self.observed_scroll_epoch;
        self.observed_scroll_epoch = epoch;
        if changed {
            self.clear();
        }
        changed
    }

    fn clear_target(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.target = None;
        self.source = None;
        self.pointer_anchor_position = None;
        self.pointer_inside = false;
        self.card_hovered = false;
    }
}
