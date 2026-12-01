# Settings controls failure modes

Recorded before the Rust implementation for the v4 Settings parity controls. Each entry names the
failure, the control family it applies to, and the headless evidence that must catch it.

## Defaults and presentation

1. A control shows a default that differs from `Settings::default()` on a fresh profile
   (theme, density, folder icon style, thumbnail quality, grid columns, icon size, durations,
   numeric limits). Evidence: `settingsValues` and `checkedKeys` on a fresh profile.
2. A choice row marks more than one option checked, or no option checked, after a change.
   Evidence: `checkedKeys` and `uncheckedKeys` after each tap.
3. Match System Theme shows the stored theme as selected while system theme is active, or the
   theme buttons stay selected after the system-theme toggle is turned on.
4. A new control lands in the wrong category, so it is missing under its v3 tab
   (Appearance, View, Accessibility, Startup, Data, About). Evidence: the category tab shows the key.
5. A numeric value label shows a stale number, a fraction the store does not hold, or a unit that
   disagrees with the stored value. Evidence: `labelsEqual` on each `settings-<field>-value` key.
6. A control's accessible label is missing, generic ("Setting"), or does not match the visible text.
   Evidence: `labelsEqual` on each key.

## Persistence

7. A changed value is not written to the saved v4 settings, or is written under another field.
   Evidence: `settingsValues` after the scenario completes.
8. A changed value is saved but lost after an app restart, or the restart reverts to the default.
   Evidence: `restartSettingsValues` and restart-scenario labels.
9. Saving one control drops unrelated settings (theme, bookmarks, search history, checksum default,
   view mode, startup path). Evidence: sentinel values in `settingsBeforeRun` and `settingsValues`.
10. A change mutates the in-memory setting but does not call `persist_settings`, so the saved value
    is stale until some unrelated save. Evidence: `restartSettingsValues` after the restart.
11. The persist-time overwrite of `startup_path` with the current folder is not respected, so the
    startup control shows a value different from what was saved. Evidence: `startupPath` in
    `settingsValues` and the displayed value.

## Range and clamping

12. An out-of-range value is accepted: a stepper goes below its minimum or above its maximum, or
    the stored value is not clamped. Evidence: repeated taps past each bound, then `settingsValues`.
13. A stepper at its bound stays enabled, or stays disabled one step too early. Evidence:
    `disabledKeys` at min and max.
14. Icon size, navigation duration, operation animation duration, thumbnail size, and preview size
    store a value that the core sanitizer would reject or clamp differently on reload.
    Evidence: the restart scenario reads the same value back.

## Destructive and confirmed actions

15. Clear Bookmarks empties bookmarks on the first press with no confirmation. Evidence: the
    confirm and cancel keys exist and bookmarks are unchanged after Cancel.
16. Clear Bookmarks Cancel still removes bookmarks, or Confirm leaves some bookmarks behind.
    Evidence: `settingsValues.bookmarks` after each path.
17. Reset Settings applies on the first press with no confirmation.
18. Reset Settings Cancel still resets any preference. Evidence: `settingsValues` after Cancel.
19. Reset Settings Confirm wipes user data that the reset is not meant to touch (bookmarks, search
    history, saved searches, recent files). Evidence: sentinel values in `settingsValues`.
20. Reset Settings Confirm leaves a changed preference at its old value. Evidence: every reset
    field in `settingsValues` after confirm.

## Search and discovery

21. A new control is missing from the search index, so searching for its label or purpose finds no
    result. Evidence: `browser-settings-controls` search scenario.
22. Search returns a result that jumps to a control that does not exist. The system entries
    (`settings-auto-check-updates-toggle`, `settings-start-on-login-toggle`,
    `settings-minimize-to-tray-toggle`) were removed until their controls existed and are back
    with them (see `system-actions-failure-modes.md`). Evidence: the search scenarios find each
    one as the first result in its category.
23. A search result jumps to the wrong category or to a key that is not in the visible tab.

## Keyboard and focus

24. A choice button, stepper, or action does not activate from the keyboard (Enter), or activates
    on focus instead of press. Evidence: keyboard activation in the scenario script.
25. Focus is lost after a press (the stepper or confirm row re-renders and focus moves to the
    top of the panel). Evidence: `focusedKey` after each action.
26. Confirm and Cancel are not reachable with keyboard focus after the confirm row appears.

## Layout

27. The enum row or stepper row clips at 640 px width, or the confirm row pushes Close off-screen.
    Evidence: `boundsWithin` and `boundsWithinViewport` on the settings panel.

## Unrelated behavior

28. The existing controls (sort, hidden, search history, checksum default, Dual pane, global
    clipboard, indexing) change their key, label, default, or behavior. Evidence: the existing
    `settings-panel-controls`, `browser-settings-search`, and `checksum-settings` scenarios.
29. Quick toggles diverge from the controls they mirror (the same setting shows two states).
    Evidence: the quick-toggle checked state after a change in the detailed control.
30. Column view selection leaves the list or preview blank, or throws instead of switching layout.
    Evidence: the view-mode scenario after selecting Column.

## Max thumbnail and preview size (added with the v3 key fix)

31. `max_thumbnail_size_mb` or `max_preview_size_mb` serializes under a camelCase key other than
    the v3 `maxThumbnailSizeMB` or `maxPreviewSizeMB` (for example `maxThumbnailSizeMb`), so the
    saved value is dropped and the default returns after restart. Evidence: `settingsValues` after
    a change and `restartSettingsValues` plus `restartLabelsEqual` after restart.
32. A saved max size is read back under the wrong key, so the file holds the v3 key but the load
    path falls back to the default (10 MB or 50 MB). Evidence: the persist scenario reads
    `15 MB` and `2 MB` after restart.
33. A stored max size is not clamped on load: a thumbnail value of 500 shows above 100 MB, or a
    preview value of 500 shows above 50 MB. Evidence: the load-clamp scenario shows `100 MB` and
    `50 MB` on a profile seeded with 500.
34. Core code outside `settings_v4_types.rs` (the `system.rs` LIMITS list, the sanitizer, or
    any other crate file) names the keys in a different spelling, so one side disagrees.
    Evidence: a grep of `crates/iyeris-core` and `crates/iyeris-app` for `maxThumbnailSizeMb`
    and `maxPreviewSizeMb` returns no matches after the fix.
35. The Max thumbnail size stepper shows a value without the MB unit, a fraction the store does not
    hold, or a stale number. Evidence: `labelsEqual` on `settings-max-thumbnail-size-value`
    (`10 MB` on a fresh profile) and `settings-max-preview-size-value` (`50 MB`).
36. A max-size stepper goes below 1 MB or above its maximum (100 MB thumbnail, 50 MB preview), or the
    stored value is not clamped. Evidence: `settingsValues` after repeated taps past each bound.
37. A max-size stepper at its bound stays enabled, or is disabled one step early. Evidence:
    `disabledKeys` at 1 MB (decrease) and at 100 MB or 50 MB (increase).
38. The max-size rows land outside the View category, or are missing from the search index so that
    "max thumbnail size" or "max preview file size" finds no result. Evidence: the View tab
    keys in `requiredKeys` and the search scenario.
39. A max-size stepper change updates memory but does not call `persist_settings`. Evidence:
    `restartSettingsValues` after the persist scenario.
