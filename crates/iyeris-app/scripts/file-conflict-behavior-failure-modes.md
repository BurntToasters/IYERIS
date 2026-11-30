# Copy and Move Conflict Behavior Failure Inventory

Failure modes recorded before changing native copy or move behavior:

1. The v4 setting may be absent, default to a value other than Ask, sanitize incorrectly, or fail to survive a profile restart.
2. The settings panel may not expose Ask, Auto-Rename, Skip, and Overwrite as keyboard reachable, visibly selected choices.
3. A setting update may overwrite unrelated settings or the legacy v3 settings file.
4. Copy may keep hardcoding Ask, or Move may behave differently from Copy for the same configured value.
5. Ask may modify source or destination bytes before a user chooses, omit the conflict prompt, or ignore Cancel.
6. Auto-Rename may replace the destination, produce a colliding name, lose source bytes, or rename the source for a copy.
7. Skip may overwrite or create a renamed destination, remove/move the source, or report a misleading completion.
8. Overwrite may retain destination bytes instead of source bytes, mutate the copy source, or lose the previous destination needed for undo/recovery.
9. Clipboard paste, destination-picker actions, pane-to-pane transfer, and file-drop may ignore the setting or use a setting read after submission.
10. A queued request may read a later preference instead of the preference captured when the user submitted it.
11. A failed request's retry snapshot may lose its original behavior or conflict resolutions when settings change before Retry.
12. Ask retries may re-prompt for a conflict already answered, apply a choice to the wrong item, or mutate files on cancellation.
13. Duplicate may inherit the preference even though its existing behavior is to choose a unique name automatically.
14. A failed/cancelled transfer may report success, corrupt queue status, refresh the wrong directory, or discard the retry action.
15. Fixtures may write outside their private root, alter host clipboard state, or fail to prove exact source and destination bytes.

The browser fixtures must prove the persisted preference, the four conflict outcomes, manual Ask, and a retry after changing the active preference. Filesystem assertions use distinct source and destination bytes; the retry case also checks that its queued action keeps the preference it captured at submission.
