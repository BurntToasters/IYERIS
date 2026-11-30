# Home and Sidebar customization failure modes

Record these acceptance failures before changing native Home or Sidebar behavior.

1. Home or Sidebar visibility/order edits can mutate persisted settings before Save; Cancel must discard every draft field and preserve saved bytes.
2. Save can persist only part of the draft, update the wrong surface, lose unrelated Home or application preferences, or fail to survive a fresh process.
3. Reset can apply immediately or use defaults that differ from v3; Reset must stage v3 defaults until Save, and Cancel after Reset must restore the prior saved state.
4. Home section and Quick Access reordering can move the wrong item, duplicate/drop items, or show an order different from the saved order.
5. Pointer reorder can be missed, reorder on a plain click, or publish a partial move; keyboard users may lack equivalent reorder actions or reach the wrong row.
6. Home and Sidebar Quick Access order/visibility can share storage, causing an edit on one surface to alter the other.
7. The fixed Home Sidebar destination can be hidden, reordered, or rendered more than once when migrated settings contain a `home` token.
8. Sidebar sections can omit their collapse controls, expose the wrong expanded state, collapse another section, or change the default v3 order; Bookmarks and Recent must remain ahead of the folder tree.
9. Hiding the folder tree can remove Bookmarks/Recent, change the active folder, lose selection, or prevent the user from continuing to work in the current directory; re-enabling it must restore the tree.
10. `showFolderTree` can be ignored, fail to persist/reload, or overwrite unrelated application settings.
11. Narrow or default-size windows can clip Bookmarks, section controls, Save/Cancel/Reset, or keyboard focus; section collapse and customization actions must remain reachable.
12. Invalid or stale settings can create duplicate, missing, or unsupported entries, and resetting/importing Home settings can modify the legacy v3 settings file.
13. A failed Save can silently commit only one surface, hide its error behind another status, discard the complete draft, or alter profile bytes; the user must see an inline error and be able to retry or cancel while committed Home and Sidebar remain unchanged.
14. Drives can disappear whenever the folder tree is enabled, or metadata loading can stay gated on tree visibility; keep its collapsed section independent of the folder tree and populate it from the existing drive metadata load.
15. The Save-failure fixture can protect `settings.v4.json` while Home Save writes `home-settings.v4.json`, creating a false failure result on Windows; preflight both profile files and make the actual Home settings target unwritable.
16. Cancel, the editor Close control, or Escape can silently discard an unsaved Home/Sidebar draft; clean drafts close immediately, while dirty or failed-save drafts require Keep Editing or explicit Discard.
17. A failed Home settings write can bypass the dirty-draft close prompt, clear its inline error, or lose draft values when the user chooses Keep Editing.
18. Reset can leave stale pinned-recent stars/order visible after Save even though the committed `pinnedRecents` changed; refresh recent state from the saved Home settings and current recent-file order.
19. Reset can expose native-only Quick Access entries that do not exist in v3 defaults; retain the native optional item while keeping it hidden in the Reset default state.
20. Scrolling the customization controls can move Save, Cancel, Reset, or a failed-save alert out of reach; keep those actions and the error visible while the options list scrolls.
21. A Home dashboard load started before Save can land afterward and restore stale visibility, order, or pinned-recents; apply current committed settings whenever a valid load completes.
22. Scrolling the Home customization viewport can be persisted as the active tab's file scroll position and trigger an unrelated global settings error that masks a failed Home settings write.
23. Sidebar reorder arrows can show the wrong direction when their glyph is derived from a full accessible label such as “Move up in Sidebar”.
24. Opening Customize while a dashboard scroll save is pending can drop the dashboard offset; editor scrolling can then be mistaken for dashboard scrolling after close and overwrite the active tab offset.
25. Scrolling only the editor can schedule a global settings write, change the tab scroll value, or surface an unrelated write error; close and restart must retain the pre-editor dashboard position and profile bytes.
26. Two bookmarks with the same final directory name can be indistinguishable if the card repeats the leaf instead of showing a parent location; either card can then navigate to the wrong bookmarked path. Verify distinct visible parent locations, full accessible paths, bounded cards at narrow widths, and correct destinations for both cards.

The focused native E2E cases must capture draft state before Save, Cancel behavior, Reset Save/Cancel behavior, persisted order/visibility after restart, keyboard and pointer reorder, independent Home/Sidebar settings, fixed Home routing, Sidebar section order/collapse, and folder-tree hide/show while the current listing remains intact.
