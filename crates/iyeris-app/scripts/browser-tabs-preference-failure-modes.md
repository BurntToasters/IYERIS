# Enable Tabs preference failure inventory

Written before Tabs preference fixtures and implementation changes.

1. Turning Enable Tabs off hides the tab strip but also removes access to Settings, preventing the user from turning it back on.
2. Turning Enable Tabs off hides the strip visually while its tab controls remain reachable or actionable in the accessibility tree.
3. Navigating to another directory while tabs are disabled rewrites the saved tab path, history, selection, scroll position, IDs, or ordering.
4. A settings write made while tabs are disabled serializes an empty/default tab state over the saved workspace state.
5. Restarting while tabs are disabled drops or regenerates saved tabs, paths, history, IDs, order, selection, or scroll position.
6. Re-enabling Tabs restores a different or duplicated workspace, loses original IDs/order/history/selection, or includes directories visited while disabled.
7. A directory context menu still exposes Open in New Tab while tabs are disabled, or activating it creates a hidden tab.
8. The New Tab remapped shortcut creates a hidden tab while tabs are disabled.
9. The New Tab command palette action creates a hidden tab while tabs are disabled.
10. Disabling Tabs changes the saved shortcut override, command palette contents unexpectedly, or unrelated preferences.
11. Tabs become enabled in one control but remain disabled in runtime dispatch after restart, or vice versa.
12. Settings navigation or focus becomes trapped in the hidden tab strip after disabling Tabs; the control and focus return path must remain usable.
13. A stale window/settings baseline republishes a tab state that was intentionally preserved while tabs were disabled.
14. Re-enabling Tabs restores another tab while a disabled-workspace search, hover card, archive view, duplicate view, or batch rename remains active and displays stale results or edits against the restored path.
15. The Enable Tabs control is clipped in the horizontal display row, cannot be reached by keyboard focus at a narrow viewport, or loses its checked state after keyboard activation.

## Required isolation checks

- Seed multiple tabs with distinct paths, history, order, selection, and stable IDs.
- Disable Tabs, navigate elsewhere, change an unrelated setting, and restart with Tabs still disabled.
- Confirm the original saved tab state is byte-for-byte or semantically unchanged before re-enabling.
- Re-enable and verify every seeded identity/path/history/order/selection property is restored.
- Exercise the context menu, remapped shortcut, and palette command while disabled; none may create a hidden tab.
