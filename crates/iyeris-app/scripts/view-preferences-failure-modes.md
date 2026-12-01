# View preferences failure modes

Recorded before the Rust implementation for the v4 file-view settings that the Settings panel
controls: grid columns, icon size, reduce transparency, and status bar items. Each entry names the
failure and the headless coverage that catches it, or says it is not covered yet.

## Grid columns

1. A fixed `grid_columns` count (2 to 6) shows a different number of tiles per row than the count.
   Coverage: `browser-view-preferences-grid-two`, `-grid-four`, `-grid-six` check row and column alignment.
2. Fixed-count tiles do not fill the grid row width, leaving a ragged right edge.
   Coverage: Partly: equal tile widths in the same three scenarios. The right-edge fill is not asserted.
3. Keyboard Down/Up in the grid moves by the Auto column count instead of the fixed count.
   Coverage: `browser-view-preferences-grid-four-arrow-down` and `-grid-six-arrow-down` check the selected key after Down.
4. `state.grid_columns` is not updated when the setting changes, so navigation keeps the old count.
   Coverage: Partly: the arrow-down scenarios read the count set at launch. A live change is not tested.
5. The Auto setting changes the default layout (tile size, row height, or count at 960 px).
   Coverage: `browser-view-preferences-defaults` checks tile bounds of 132 x 138.
6. Fixed-count tiles keep Auto tile widths after a window resize, so the row no longer fills.
   Coverage: Not covered: no resize scenario for fixed-count tiles.

## Icon size

7. `icon_size` is applied without clamping, so a stored 16 or 512 changes the glyph or tile size.
   Coverage: Partly: `browser-view-preferences-icon-size-out-of-range` shows the load-time fallback to 64. The in-memory clamp is not tested.
8. The glyph at the default 64 differs from the current 40 px glyph and 132 x 148 tile.
   Coverage: `browser-view-preferences-defaults` checks tile bounds of 132 x 138.
9. Tile width grows but the glyph does not, or the glyph grows past its tile.
   Coverage: Partly: tile sizes at 32 and 128 are checked (`-icon-size-32`, `-icon-size-128`). The glyph size is not.
10. Tile height grows but virtual row height does not, so tiles overlap the next row.
    Coverage: Partly: `-grid-four-icon-128` checks tile height 178 and row placement. Overlap is not asserted.

## Reduce transparency

11. A translucent `app_theme` color (control off, control track, card border, separator, hover, press) still has alpha below 1 when the setting is on.
    Coverage: Not directly: only the pixel difference in `-transparency-reduced` (at least 1 changed pixel).
12. A translucent fill built in `shell_view.rs` (the 0.12, 0.42, 0.55, 0.72 washes) stays translucent.
    Coverage: Not directly: the same pixel-difference check as item 11.
13. Reduce transparency changes colors when the setting is off.
    Coverage: Not covered: `-transparency-baseline` captures a screenshot but nothing is compared to a pre-change reference.
14. Reduce transparency is applied only after restart, not in the live view.
    Coverage: Not covered: no restart scenario for reduce transparency.

## Status bar items

15. A status segment is hidden by its flag but still rendered, or shown while its flag is false.
    Coverage: `-status-flags-off`, `-selection-flag-off`, `-clipboard-flag-off`, `-pane-flag-off`, `-view-mode-flag-off` check absent keys.
16. A hidden status segment still announces its text through the status role label.
    Coverage: Partly: absent keys only. The announced action-status text is not asserted.
17. The Items segment shows the wrong count in dual-pane when the right pane is active.
    Coverage: Not covered: no scenario switches the active pane with dual pane on.
18. The Selection segment shows when nothing is selected, or shows the wrong total size.
    Coverage: Partly: `-selection-status` checks the `1 selected (` label. The no-selection case is covered by the defaults absent-key check.
19. The Pane segment is shown while dual pane is off.
    Coverage: `browser-view-preferences-defaults` checks that `status-pane` is absent with dual pane off.
20. The View Mode segment label does not match the current view and sort (for example `Grid · name ASC`).
    Coverage: `-defaults` checks `Grid · name ASC`; `-view-mode-status` checks `List · size DESC`.
21. The Git Branch segment is shown while Git status is off, or hidden while its flag is on.
    Coverage: Not covered by this set: the existing `browser-git-status` scenarios cover the git branch flag.
22. A status flag change is not written to the saved v4 settings, or is lost on restart.
    Coverage: Partly: `-persist-restart` checks grid columns and icon size after restart. Status flags are not restarted.
23. Saving a status flag drops unrelated settings such as theme, bookmarks, or grid columns.
    Coverage: Not covered: settingsValues checks only the listed keys, not unrelated settings.
24. The status bar context menu toggles an item in memory but does not call `persist_settings`.
    Coverage: `browser-view-preferences-status-menu-persist-restart` toggles two flags, restarts, and checks the saved flags and the restored menu checked states.
25. Status bar segments overflow the window at 800 px, pushing the action status off-screen.
    Coverage: `browser-view-preferences-narrow-status` checks status items inside the 800 x 500 viewport.

## Status bar context menu

26. A secondary click on the status bar does not open the menu, or opens the file context menu
    instead. Coverage: `browser-view-preferences-status-menu-pointer` requires `status-bar-menu`
    after a secondary click and checks that the file context menu keys are absent.
27. The ContextMenu key on a focused status bar does not open the menu, because the status bar
    cannot take focus, or it opens the file menu. Coverage:
    `browser-view-preferences-status-menu-keyboard` taps `status-bar`, presses ContextMenu, and
    presses Enter; the Item Count flag must change, which needs the menu open first.
28. A menu item shows the wrong checked state for its flag, or the states are inverted. Coverage:
    `browser-view-preferences-status-menu-checked-mixed` checks checked and unchecked keys with
    Clipboard and Git Branch off.
29. A menu item flips a different flag than its label (for example Search flips Pane), or flips
    the flag without the matching segment changing. Coverage: the keyboard scenario checks that
    `status-items` is absent after Item Count is toggled, and the persist scenario checks
    `status-view-mode` after View Mode & Sort is toggled.
30. Enter or Space on a focused menu item does not toggle it, or toggles on focus instead of
    activation. Coverage: `browser-view-preferences-status-menu-keyboard` toggles with Enter.
31. Escape does not close the menu, or closing does not return focus to `status-bar`. Coverage:
    `browser-view-preferences-status-menu-escape` checks the menu is absent and focus is on
    `status-bar`.
32. A pointer press outside the menu does not dismiss it. Coverage:
    `browser-view-preferences-status-menu-outside-click` taps `entry-Readme.md` and checks the menu
    is absent.
33. A toggled flag is not written to the saved v4 settings, or reverts after restart. Coverage:
    `browser-view-preferences-status-menu-persist-restart` checks `statusBarItems` in the saved
    profile and the unchecked states after restart.
34. The menu opens clipped or outside the 800 x 500 window. Coverage:
    `browser-view-preferences-status-menu-narrow` checks the menu bounds inside the viewport.
35. The Hidden Files item toggles its flag but no visible status segment changes, because the v4
    status bar has no hidden-files segment. Coverage: Not covered. The item is checked in the
    checked-state scenarios only. This is a known gap to resolve in the v4 status bar.
