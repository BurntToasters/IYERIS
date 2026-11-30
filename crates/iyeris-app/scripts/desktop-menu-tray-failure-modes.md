# Desktop menu and tray failure inventory

Written before the desktop menu or tray implementation. Browser cases exercise Rune's menu
dispatcher and filesystem effects; the native host runner records which checks require a real
focused window, operating-system menu, tray host, or Dock.

1. `nativeMenuEnabled` fails to default true, is ignored at startup, or incorrectly gates tray creation.
2. One or more File, Edit, View, Go, Tools, Window, or Help menus are missing or installed twice.
3. A menu callback uses stale state, the first window, or the wrong active pane instead of its owner.
4. New Folder from a second window writes into another window's directory or loses its fixture bytes.
5. View and Go actions route to the wrong focused window, path, view, or history entry.
6. Minimize or Close targets a background window, or closing one window quits its siblings.
7. Menu key equivalents preempt text editing, dialog controls, or an existing app shortcut.
8. A disabled native menu suppresses keyboard commands that remain available in the browser.
9. Native-menu preference restart applies neither the saved value nor the default value reliably.
10. Toggling the preference live removes the current menu before restart, or a restarted app ignores the saved value.
11. Menu installation failure prevents the browser window from opening or leaves an unusable menu.
12. Tray initialization failure leaves a minimized start hidden and unreachable.
13. Tray Show does not focus a usable window or loses its path, selection, history, or active tab.
14. Primary click hides a visible background window instead of refocusing it, or does not hide a focused window.
15. A blur younger than 500 ms is treated as background; a blur older than 500 ms is treated as recent.
16. Clicking when every window is hidden fails to restore the main or a surviving window.
17. Hiding via primary click leaves another visible window or the macOS Dock visible; restoring does not show the Dock.
18. Quit leaves a process, worker, tray icon, or profile lock behind, or loses saved session state.
19. Tray setup fails during minimized startup but the only browser window remains hidden and unreachable.
20. The browser toolbar-menu preference incorrectly enables/disables tray setup or the tray's Show/Quit actions.
21. A missing tray host, unsupported adapter, or startup failure is reported as successful tray setup.
22. A second startup duplicates tray icons or stale menu callbacks target a closed window.
23. New File or New Folder uses the left path while the right pane is active.
24. Rename uses the left selection while the right pane is active, changing the wrong entry.
25. Copy or Cut captures the left selection instead of the active right selection.
26. A right-pane menu operation mutates the left pane's path or file bytes as a side effect.
27. Edit menu Cut/Copy/Paste/Select All acts on files when a text input owns keyboard focus.
28. A right-pane keyboard shortcut is consumed without creating, copying, cutting, opening Properties, or starting Search in that pane.
29. The command palette omits a file action because the primary pane is Home while the active secondary pane is a folder.
30. Local Search uses the primary path or primary file results instead of the active right-pane scope.

Host-only gates are separately recorded for physical menu-bar activation, native text-field focus,
tray-host discovery and primary-click delivery, OS Minimize/Close behavior, process exit, and Dock
visibility. They must not be inferred from a browser screenshot or a simulated menu dispatch.
