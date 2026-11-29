# Native file-index controls: failure inventory

Write this inventory before adding the Rune scenarios or changing the indexing
UI and engine. Every fixture uses the app's explicit path provider, isolated
HOME, and a fresh directory below `target/e2e`; no test scans host folders.

1. Default roots escape the isolated HOME, an additional fixture root is ignored,
   a symlink is followed, or any indexed entry/cache path escapes the fixture.
2. A pre-existing on-disk cache contains a different snapshot from the fixture
   files, but the test accidentally treats the target file as already indexed.
3. An unbuilt index is reported as ready, its entry count is nonzero, or Rebuild
   is unavailable while indexing is enabled and idle.
4. Rebuild updates only the in-memory results, omits the newly created file from
   `profile/file-index.json`, or writes the cache outside the fixture profile.
5. The rebuilt cache lacks an allowed root or contains a root/entry from the
   process user's Desktop, Documents, Downloads, Movies, another volume, or
   other host path.
6. Global Search returns a cached stale match while indexing is disabled, hides
   the core disabled error, or leaves `file-index.json` available for a later
   stale result.
7. The enable toggle changes only its visual state, takes effect only after
   restart, fails to persist, or fails to restore its saved state after restart.
8. A status count is estimated, stuck at the previous index count, or reports
   progress before the real filesystem traversal has visited those entries.
9. A real in-progress scan is invisible, shows no current scanned/indexed
   counts, or reports completed roots before traversal actually completes them.
10. Rebuild remains enabled while disabled, pending a settings write, queued, or
    actively building; a rapid duplicate activation starts an extra build or
    hides/cancels the first build's status.
11. Disabling during an actual scan does not cancel publication, or a late scan
    writes a cache back after disable removed it.
12. A read or cache-write failure is shown as successful completion, omits the
    latest error, discards the last successful timestamp, or blocks a later
    retry.
13. The compact Settings layout clips or overlaps the toggle, status, Rebuild,
    last-success, or last-failure labels; pointer and keyboard activation differ;
    controls are absent from Rune accessibility.
14. Adding index status updates resets the Settings vertical scroll position,
    moves focus unexpectedly, or causes the indexing section to become
    unreachable at compact width.
15. The fixture is nondeterministic, mutates files outside its temporary root,
    or does not leave a repeatable Rune tree and on-disk index artifact.
