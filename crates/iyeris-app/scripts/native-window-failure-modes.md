# Native New Window E2E failure inventory

The native-window fixture fails on any of these conditions. A passing result requires
independent macOS window-server and accessibility evidence from the real app process.

1. New Window creates another tab, reuses the current native window, or fails to appear.
   The app process must expose another distinct on-screen native window id.
2. A new window does not inherit the invoking window's current location, or starts at an
   unrelated host location. The per-window address must match the isolated fixture path.
3. Navigating or focusing one window changes another window's location or routes input to
   the wrong window. Read each window's address after each change.
4. New Window from a child fails, reuses a window, or loses the child's current location.
   The third window must have a third native id and match the child path.
5. Closing one window closes another, exits the process while another remains, or leaves
   the survivors unusable. Enumerate the remaining native ids and navigate a survivor.
6. Closing the final window leaves the process or native windows alive. Require process exit
   and a zero-window snapshot.
7. A custom New Window shortcut is ignored, falls back to its default, or is not retained in
   isolated settings. Invoke the remapped chord and compare the stored settings afterward.
8. New Window is absent from the command palette, selects the wrong command, or fails to open
   a new native window. Invoke it through the real palette UI and re-enumerate.
9. Window and navigation state differs from the seeded settings or fixture path after a new
   window opens. Check a seeded non-window setting as well as the custom shortcut.
10. A headless render or scripted second tab is mistaken for native evidence, or a stale
    binary ignores the fixture flag and falls through to the live branch. Build the current
    source and require its side-effect-free fixture capability sentinel before launch; then
    observe real OS window ids owned by that app pid.
11. Accessibility permission, AX window lookup, id correlation, or native keyboard/focus
    delivery is unavailable. Record that host gate separately from the native lifecycle proof;
    an unavailable AX gate makes the overall result partial, never skipped or fully passed.
12. Input is delivered to another application or the wrong IYERIS window. Send events only to
    the spawned IYERIS pid and verify the selected native/AX window before each action.
13. Screen capture or global desktop input affects unrelated apps or the host session. Use
    window enumeration and AX values only; do not capture the WindowServer screen.
14. A failed run loses its diagnostic evidence or leaves a spawned app behind. Keep the
    fixture/report and terminate only the exact spawned process group on failure.
15. Two windows add distinct bookmarks or Home shortcuts and one disappears. Merge independently
    changed entries against each window's baseline while preserving the defined order and caps.
16. One window removes an entry while a stale sibling saves another setting and resurrects it.
    Apply removals as deltas and retain unrelated additions from the newer shared profile.
17. Two windows reorder or edit different Home lists and a whole-list snapshot replaces the other
    edit. Preserve per-list order semantics and merge only the changed entries where possible.
18. A window edits recents, directory/search history, saved searches, or transfer destinations and
    a stale sibling drops those edits. Keep independent additions/removals and enforce each list's
    existing sanitizer limits.
19. A child opens after another window changed shared preferences, but inherits the caller's stale
    preference snapshot. Seed the child from the latest merged profile while retaining the caller's
    live tab state, active path, and navigation.
20. Refreshing a child from the latest profile replaces its live tabs or navigation. Refresh only
    shared preferences and Home settings; keep workspace state owned by the source window.
21. A stale directory-history baseline has more occurrences than the current list and count
    subtraction panics, or an uncontended reorder is lost. Exercise history back/forward and
    profile save after navigation, using checked count deltas and direct-copy on unchanged shared
    fields.

