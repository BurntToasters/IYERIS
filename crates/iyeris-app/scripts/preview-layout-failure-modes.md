# Preview panel layout failure inventory

Written before layout fixtures and implementation changes.

1. The v4 default or imported v3 preference places Preview in the wrong orientation; test fresh defaults and both persisted values.
2. Changing position is only visual or overwrites unrelated settings; reopen the app and compare all seeded sentinels.
3. Right placement overlays the browser or compresses its file list to unusable width; verify non-overlapping geometry and visible navigation.
4. Bottom placement reserves too little or too much height, clips the Preview header/content, or hides the file list; verify bounds and scroll reachability.
5. A narrow viewport clips the panel, close control, selection, or file content; verify both modes at a constrained width.
6. Dual-pane layout applies the split to only one pane, hides either pane, or breaks active-pane selection; verify both panes and the selected file's content.
7. Preview is positioned relative to the wrong container and covers the sidebar or toolbar; verify the main browser shell remains independently usable.
8. Resizing the window changes the chosen position or allows panel bounds outside the content area; verify geometry after resize.
9. PDF page fit/scroll, image fit, Markdown/text scroll, and media controls are clipped by the new parent layout; verify a representative long or bounded preview remains reachable.
10. Closing and reopening Preview loses the selected position, steals file focus, or fails to return to the selected item; verify close/reopen and selection continuity.
11. A saved panel width from right mode makes bottom mode too short or overflows on restart; ensure orientation-specific constraints remain valid.
12. The position controls are unreachable by keyboard or displace existing Settings controls; verify focus order and the current anchored controls.
13. A malformed or empty selection changes panel bounds or leaks stale content across layouts; verify the empty state and then reopen a selected file.
14. Preview resize drags fail to honor the 180–520 px range, reset to 260 px, or persist across restart.
15. A narrow window permanently clamps the saved Preview width instead of restoring it at a wider size.
16. The Preview grip cannot be adjusted by keyboard or double-click reset is inaccessible.
17. Resizing Preview changes the Inspector width preference, or resizing Inspector unexpectedly changes Preview.
18. Sidebar resize stops persisting when Move already wrote the final width before Up.
19. Cancelled Sidebar or Preview drags save an uncommitted width instead of restoring the saved width.
20. A zoomed PDF wider than the right Preview pane cannot scroll horizontally, clips pixels incorrectly, or misaligns selectable text after scrolling.
21. A saved v3 `previewPanelWidth` is discarded or applied to Inspector instead of Preview after migration.
22. Clicking a resize grip without moving in a narrow window persists its constrained display width and overwrites the wider saved Preview or Sidebar width.
23. Cancelling an Inspector drag converts an unset optional width into an explicit default value.
24. A drag writes its temporary width into shared settings before release, so another settings write can publish an uncommitted Preview, Sidebar, or Inspector size.
