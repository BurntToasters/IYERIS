# Archive extraction UI failure inventory

The native archive flow fails if any of these conditions occurs. The E2E fixtures must use
real local archive bytes and retain a repeatable artifact that records output bytes and paths.

1. The initial parent path is not the archive's parent, or the preview does not derive the
   sanitized child folder from the archive filename, including `Q1:photos?.zip`.
2. Editing the parent path updates the field but not the preview, or a stale preview is extracted.
3. The folder picker cannot browse to a real parent, cannot return its selection, or Cancel changes
   the draft destination or writes any output.
4. A nested child name is no longer editable, is silently dropped, or accepts traversal, absolute
   paths, separators, or an empty name that escapes the selected parent.
5. The default safe mode reuses an existing extraction folder without an explicit user choice,
   overwrites a collision, follows a symlink, or changes the bytes of an existing file.
6. The explicit reuse choice accepts a symlink/non-directory destination, follows a path swap, or
   fails to preserve an unrelated sentinel in a real existing directory.
7. Reuse into a real directory does not extract a disjoint entry, or a colliding entry replaces
   existing bytes instead of failing safely and rolling back only files created by this operation.
8. A late collision/failure removes pre-existing content, leaves newly created partial outputs,
   or deletes another operation's output in the reused destination.
9. Multi-entry extraction displays empty/zero progress, the wrong current filename/count, or a
   completion state before the operation finishes.
10. Cancel leaves a partial new destination or deletes a pre-existing sentinel, fails to terminate
    the worker, or reports completion after cancellation.
11. Progress from a cancelled, closed, switched, or previous archive operation updates a newer
    queue row or a different modal/window.
12. A supported password field is not masked by default, its visibility control is not accessible,
    or toggling visibility changes/corrupts the secret; unsupported formats expose a misleading
    password control.
13. Wrong-password, malformed archive, collision, cancellation, and inaccessible-parent errors
    are not announced accessibly or leave actions disabled after the operation ends.
14. Save/create/extract actions are unreachable by keyboard, focus is lost on browse/cancel, or the
    existing create/list flows regress while the extraction destination controls are added.
15. A cancellation request wins over a later real success/failure in the operation queue, queue
    completion is inferred from UI wording, or a hidden/closed panel drops the terminal outcome.
16. A successful new-folder extraction fails to refresh a visible pane showing the destination
    parent, or explicit reuse fails to refresh the existing destination directory itself.
17. Refreshing a destination changes either pane's path or selection, or switching the active pane
    while an extraction is running drops its eventual destination refresh.
18. Queue visibility is mistaken for missing work when a fast operation finishes before the
    intentional 600 ms active reveal; visible queue captures must remain active past that window.
19. A progress screenshot shows the result of a completed extraction rather than a real middle
    callback, or fails to prove that earlier output exists while a later member is still absent.
20. Cancellation during slow destination validation expires before the worker starts, and the
    extraction proceeds after the user requested Cancel; the operation must be registered before
    filesystem validation and remain cancellable through every exit.
21. A canonicalized parent-directory symlink is rejected even though its real target is safe, or a
    symlink at the final extraction-folder path is followed; verify parent-alias success and leaf
    symlink rejection with byte-backed output/sentinel checks.
22. The operation-queue Cancel action does not stop a real in-flight extraction at a middle progress
    callback, reports a false terminal result, removes the source archive, or leaves a newly created
    destination and partial members behind.
