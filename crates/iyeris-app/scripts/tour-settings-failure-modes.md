# Guided Tour and Settings failure inventory

These cases were written before the native implementation. The browser suite will produce a
scenario JSON tree and a repeatable artifact under `target/e2e/`.

1. A first valid profile does not increment `launchCount`, or the prompt appears before its 1.5s
   settling delay, after the first launch, or when dismissed/completed flags are set.
2. Starting from the prompt does not enter step 1, the count is not 1 of 12, or the tour actions
   lose focus. On the first step, Shift+Tab from Next must reach Skip without visiting disabled Back.
3. ArrowRight, ArrowLeft, Enter, Space, and Escape do not follow the bounded step sequence and
   focused button behavior; Escape incorrectly marks completion or does not dismiss the active tour.
4. Skipping the prompt, skipping the tour, and finishing the tour persist the wrong independent
   values for `tourPromptDismissed` and `tourCompleted`.
5. The tour does not expose each real control target, or synthetic highlight controls perform an
   unrelated action. The Address Bar step must target the full `path-control`, not only its pencil
   button; Search copy must explain both current-folder and global search. Rendered highlight
   geometry must follow the real target even when modal accessibility hides the underlying target.
   The More and Settings targets must remain discoverable and actionable.
6. Step 6 does not reveal the real command palette, it remains open after the tour leaves that step,
   or the tour consumes the palette's own interactions on unrelated steps.
7. Tour overlay placement clips at 800x500 or remains at stale geometry after window resize.
8. Settings > About does not show the Cargo package version or replay the tour after dismissal or
   completion.
9. A v3 profile with `tourPromptDismissed`/`tourCompleted` is not migrated, its old bytes change,
   or migration is mistaken for a new user's first launch.
10. Malformed or future-schema v4 settings are overwritten, tour acknowledgement is persisted
    against an unreadable profile, or its cached index is erased by fixture initialization.
11. Opening another native window increments launch count again, duplicates the first-launch prompt,
    or steals the tour from the first window.
12. Settings search misses a setting outside the current category, reports an incorrect match count,
    or Enter/result-count fail to reveal the matching category and control.
13. Clearing a zero-result or active Settings query fails by Escape or Clear, and restarting loses a
    setting changed after search navigation.
14. Settings categories, controls, query results, or the About replay action become unreachable at
    a narrow window or with keyboard focus.
15. The active tour lacks a distinct accessible corner Close control, or pointer, Enter, Space, and
    Escape dismissal fail to persist an incomplete tour state or restore focus to the originating
    control.
16. The Preview tour step points at a missing/unreachable control, loses rendered target geometry
    at normal or narrow widths, or the control does not toggle the real Preview pane and selection.
17. A logically open Preview remains visible at a viewport width of 900px or less, or its toggle
    reports expanded while the panel is suppressed; widening the window fails to restore the open
    panel state.

The malformed/future-profile case seeds a private `profile/file-index.json` cache under fixture
roots, snapshots its SHA-256 and the raw `settings.v4.json` bytes, launches with the unreadable
profile, then checks both byte sequences remain unchanged and no tour prompt is shown.
