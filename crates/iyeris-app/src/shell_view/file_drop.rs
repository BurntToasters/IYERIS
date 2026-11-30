//! Shared Rune wiring for native file drag sources and drop targets.
//!
//! Failure modes considered before implementation:
//! - A drag can use the wrong pane selection or omit the dragged row when it was not selected;
//!   ask `BrowserState` for the current source item and its pane-owned selection at drag start.
//! - A stale view can submit a drop into another tab or folder; bind targets to tab and pane path
//!   snapshots and revalidate at hover and drop time.
//! - A file row can fall through to its scroll area's background target; install a rejecting target
//!   on every non-directory or ineligible row.
//! - A leave, navigation, or virtual-row unmount can leave a folder highlighted or spring loading;
//!   forward both hover transitions to the state owner.
//! - A native callback can be mistaken for carrying the OS-selected copy/move operation; pass the
//!   current Rune modifiers to state, which applies the documented v3 modifier mapping.
//! - Drag wiring can consume an ordinary press or double press; use Rune's `drag_out`, whose source
//!   callback starts only after its threshold and preserves presses below that threshold.

use iyeris_core::settings_v4::ActivePane;
use rune::{El, Tx};

use crate::shell::BrowserState;
use crate::shell_file_drop::FileDropTarget;

pub(crate) fn drag_source(
    element: El,
    pane: ActivePane,
    item_path: String,
    hover_anchor_key: String,
) -> El {
    let offer_path = item_path.clone();
    let drag_path = item_path.clone();
    let drag_anchor_key = hover_anchor_key.clone();
    element
        .drag_out(move |state: &BrowserState| state.file_drop_drag_item(pane, &item_path))
        .on_drag_start(move |state: &mut BrowserState, tx: &mut Tx| {
            state.hover_card_drag_started(pane, &drag_path, &drag_anchor_key);
            if tx.tracing() && state.file_drop_fixture_trace_enabled() {
                let paths = state.file_drop_drag_paths(pane, &offer_path);
                let paths = serde_json::to_string(&paths).unwrap_or_else(|_| "[]".to_owned());
                tx.trace_event(format!("iyeris-drag-offer:{paths}"));
            }
        })
        .on_drag_end(|state: &mut BrowserState, _, _tx: &mut Tx| {
            state.hover_card_drag_ended();
        })
}

pub(crate) fn background_target(
    element: El,
    state: &BrowserState,
    pane: ActivePane,
    pane_path_snapshot: String,
    destination: String,
) -> El {
    target(element, state, pane, pane_path_snapshot, destination, false)
}

pub(crate) fn entry_target(
    element: El,
    state: &BrowserState,
    pane: ActivePane,
    pane_path_snapshot: String,
    destination: String,
    is_directory: bool,
) -> El {
    if !is_directory {
        return reject_target(element);
    }
    target(element, state, pane, pane_path_snapshot, destination, true)
}

pub(crate) fn target_hovered(state: &BrowserState, pane: ActivePane, destination: &str) -> bool {
    state.file_drop_target_hovered(pane, destination)
}

fn target(
    element: El,
    state: &BrowserState,
    pane: ActivePane,
    pane_path_snapshot: String,
    destination: String,
    directory_target: bool,
) -> El {
    let target = FileDropTarget {
        pane,
        tab_id: state.active_tab_id.clone(),
        pane_path: pane_path_snapshot,
        destination,
        directory_target,
    };
    if !state.file_drop_target_eligible(&target) {
        return reject_target(element);
    }
    let drop_target = target.clone();
    element
        .on_drop_files(move |state: &mut BrowserState, paths, tx: &mut Tx| {
            if state.file_drop_target_eligible(&drop_target) {
                let mods = tx.mods();
                state.handle_file_drop(drop_target.clone(), paths, mods, tx);
            }
        })
        .on_drop_hover(move |state: &mut BrowserState, over, tx: &mut Tx| {
            state.set_file_drop_hover(target.clone(), over, tx);
        })
}

fn reject_target(element: El) -> El {
    element.on_drop_rejected_hover(|_: &mut BrowserState, _: bool, _: &mut Tx| {})
}
