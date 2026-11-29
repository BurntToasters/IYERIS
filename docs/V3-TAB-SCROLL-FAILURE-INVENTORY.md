# Native per-tab scroll E2E failure inventory

This inventory was written before changes to the native scroll implementation. The focused
headless scenarios use actual Rune scroll, tab, close, reopen, and navigation events. Seeded
`tabState` values are limited to saved-profile startup cases; no fixture command sets live scroll
state.

The v4 behavior under acceptance is explicit: switching tabs restores each tab's scalar offset;
navigating to a newly visited path resets to the top; a same-path filesystem watcher refresh
preserves the active tab's offset; and closing then restoring a tab opens its path at the top.

1. Scrolling one list tab is lost when switching to another tab and back.
2. Two list tabs share one offset, or the active viewport does not match the active tab's saved
   offset; native viewport `scroll` geometry and visible row bounds expose both failures.
3. A newly opened or reopened tab inherits another tab's offset instead of starting at the top,
   contrary to v3's close/reopen behavior.
4. Grid tabs fail to retain their own vertical position, or list and grid viewports leak offsets
   into one another.
5. A directory change reuses the old directory's offset instead of resetting the native viewport.
6. A delayed listing from the tab that was left replaces the current tab's listing.
7. Runtime scroll offsets are not written to the fixture's physical `settings.v4.json`, or writes
   escape the isolated fixture profile.
8. Restart ignores the persisted active tab, path, selection, or scroll offset.
9. Restoring a saved selection moves the viewport away from the saved offset.
10. A saved offset beyond the content extent is not clamped to Rune's current maximum, including
    after reopening at a different window size.
11. Home's asynchronously loaded sections restore before their contents are ready, or switching
    Home tabs shares an offset with the wrong saved tab.
12. Switching list and grid views fails to carry the v3 per-tab scalar across Rune's distinct
    viewport keys, or a view reflow/resize changes the visible rows without clamping.
13. A hand scroll before listing-ready is discarded and a pending restore later overwrites the
    user's movement. This timing is not covered by the current browser fixture because its delayed
    initial listing has no scrollable rows until completion.
14. A same-path filesystem watcher refresh resets the active tab's visible rows after scrolling.
15. Separate Rune windows accidentally share in-memory scroll state for tabs with the same id.
16. The fixture silently passes without producing the requested native tree and strict PNG
    capture, or its scenario prefix filter selects no cases.

The focused `check-app-headless` prefix covers items 1–12 and 14, including the saved-selection
restart case. Same-path watcher refresh is exercised through the existing watcher helper. The
repository's native-window fixture can create and inspect multiple Rune windows, but it does not
drive scroll input or capture per-window viewport geometry; item 15 remains a separate
multi-window scroll gate. The pending hand-scroll race in item 13 also remains outside this suite.

Reproduce the focused run with:

```sh
node scripts/check-app-headless.mjs --scenario browser-tab-scroll --app-binary=/path/to/iyeris-app
```

The app-binary argument permits the same fixture suite to be run against a preserved pre-change
binary and a rebuilt candidate. The runner writes scenario JSON and PNG captures under
`target/e2e/app-browser-tab-scroll/`, with the summary at
`target/e2e/app-browser-tab-scroll-artifact.json`.
