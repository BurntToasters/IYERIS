//! Per-window observations of the active file viewport.
//!
//! Rune calls a scroll-offset handler from the frame that draws the offset. The handler keeps
//! only the newest in-memory sample and wakes the shell so it can debounce profile writes; it
//! never writes settings from the scroll path.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune::{ScrollPos, Waker};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Viewport {
    List,
    Grid,
    Home,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Observation {
    pub(crate) context: u64,
    pub(crate) generation: u64,
    pub(crate) home_generation: u64,
    pub(crate) list_version: u64,
    pub(crate) viewport: Viewport,
    pub(crate) position: ScrollPos,
    pub(crate) hand_scrolled: bool,
}

pub(crate) struct Observer {
    context: u64,
    active_context: Rc<Cell<u64>>,
    latest: Rc<Cell<Option<Observation>>>,
    waker: Rc<RefCell<Option<Waker>>>,
}

impl Observer {
    pub(crate) fn new() -> Self {
        Self {
            context: 0,
            active_context: Rc::new(Cell::new(0)),
            latest: Rc::new(Cell::new(None)),
            waker: Rc::new(RefCell::new(None)),
        }
    }

    pub(crate) fn context(&self) -> u64 {
        self.context
    }

    pub(crate) fn invalidate(&mut self) -> u64 {
        self.context = self.context.wrapping_add(1);
        self.active_context.set(self.context);
        self.latest.set(None);
        self.context
    }

    pub(crate) fn set_waker(&self, waker: Waker) {
        *self.waker.borrow_mut() = Some(waker);
    }

    pub(crate) fn latest(&self) -> Option<Observation> {
        self.latest.get()
    }

    pub(crate) fn on_scroll_offset(
        &self,
        viewport: Viewport,
        generation: u64,
        home_generation: u64,
        list_version: u64,
    ) -> impl Fn(ScrollPos) + 'static {
        let context = self.context;
        let active_context = self.active_context.clone();
        let latest = self.latest.clone();
        let waker = self.waker.clone();
        move |position| {
            if active_context.get() != context {
                return;
            }
            let (hand_scrolled, _, _) = rune::scroll_watch_state();
            latest.set(Some(Observation {
                context,
                generation,
                home_generation,
                list_version,
                viewport,
                position,
                hand_scrolled,
            }));
            let wake = waker.borrow().clone();
            if let Some(wake) = wake {
                wake();
            }
        }
    }
}

impl Default for Observer {
    fn default() -> Self {
        Self::new()
    }
}
