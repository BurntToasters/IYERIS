//! Per-window UI zoom for the Rune shell.
//!
//! # Failure modes
//!
//! The E2E failure inventory is in `scripts/browser-zoom-cases.mjs`, written before this module.
//! Rune's pinned `Cx::zoom` owns the whole-window geometry and input transform; this module owns
//! only the 50–200% level, 10% steps, and the transient display deadline.

use rune::Tx;

const MIN_PERCENT: u16 = 50;
const MAX_PERCENT: u16 = 200;
const STEP_PERCENT: u16 = 10;
const POPUP_SECONDS: f64 = 2.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ZoomState {
    percent: u16,
    popup_deadline: Option<f64>,
}

impl Default for ZoomState {
    fn default() -> Self {
        Self {
            percent: 100,
            popup_deadline: None,
        }
    }
}

impl ZoomState {
    pub(crate) fn percent(self) -> u16 {
        self.percent
    }

    pub(crate) fn factor(self) -> f32 {
        f32::from(self.percent) / 100.0
    }

    pub(crate) fn popup_visible(self) -> bool {
        self.popup_deadline.is_some()
    }

    pub(crate) fn zoom_in(&mut self, tx: &mut Tx) {
        self.set(
            self.percent.saturating_add(STEP_PERCENT).min(MAX_PERCENT),
            tx,
        );
    }

    pub(crate) fn zoom_out(&mut self, tx: &mut Tx) {
        self.set(
            self.percent.saturating_sub(STEP_PERCENT).max(MIN_PERCENT),
            tx,
        );
    }

    pub(crate) fn reset(&mut self, tx: &mut Tx) {
        self.set(100, tx);
    }

    pub(crate) fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let Some(deadline) = self.popup_deadline else {
            return false;
        };
        if now >= deadline {
            self.popup_deadline = None;
            return true;
        }
        tx.wake_at(deadline);
        false
    }

    pub(crate) fn clear_popup(&mut self) {
        self.popup_deadline = None;
    }

    fn set(&mut self, percent: u16, tx: &mut Tx) {
        self.percent = percent.clamp(MIN_PERCENT, MAX_PERCENT);
        let deadline = tx.clock() + POPUP_SECONDS;
        self.popup_deadline = Some(deadline);
        tx.wake_at(deadline);
    }
}
