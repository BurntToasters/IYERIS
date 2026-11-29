# Saved search and query history native E2E plan

The native cases run through `scripts/check-app-headless.mjs` against a private fixture root,
fixture profile, and (for global search) fixture-owned index. They use the real saved-search/history
controls and real filesystem search results. The runner must keep the complete pre-feature app
binary available for the red baseline and preserve each JSON tree, screenshot, profile JSON, and
summary artifact under the selected `CARGO_TARGET_DIR`.

## Fixture and assertions

- Add a `saved-search-*` fixture family with one local `Documents/Project` folder, deterministic
  files in that folder, and a separate `fixture-volume` root. Search fixture files use fixed bytes
  and UTC modification dates. The exact result paths must be visible in the native result labels
  after fixture-path normalization.
- Seed a private `settings.v4.json` for ordinary cases. Legacy-import coverage writes a real v3
  `profile/settings.json`, removes the prebuilt v4 file, and starts the app through its normal
  import path. Verify the v3 file stays byte-for-byte unchanged and that the imported v4 JSON
  contains the supported history and saved-search values.
- For each case, inspect both the Rune accessibility tree and `profile/settings.v4.json` after
  the first launch. Restart cases launch the same binary against the same private profile, then
  activate the saved entry and inspect query, address path, global/regex state, applied filter
  controls, actual result paths, and the post-use disk record.

## Scenarios

1. **Save, restart, and restore every criterion.** From `Documents/Project`, run the global regex
   query `^saved-query-.*[.]txt$` with Documents type, 1 KB minimum, 2 MB maximum, and the inclusive
   UTC date `2021-01-02`; save it as `Saved Fixture Query`. Confirm results are exactly the in-scope
   `isolated-home/Documents/Project/saved-query-project.txt` and the external
   `fixture-volume/External/saved-query-external.txt`, and exclude undersized, out-of-date, and
   wrong-type decoys. Restart, load the saved entry, reopen Filters, and verify the query, original
   scope path, global and regex toggles, all applied criteria, exact result paths, saved record,
   and MRU history in v4 JSON.
2. **Import and use a v3 saved profile.** Seed v3 `settings.json` with search history and one saved
   global regex search and its filters. With no v4 file, run the same importer used by live startup,
   load the entry from the native menu, and verify query/mode/filter/result contracts, imported v4
   data, and unchanged v3 bytes. Global entries intentionally have no `scopePath`.
3. **Restore a local scope across navigation and restart.** Save a local regex/filter search while
   the browser is in `Documents/Project`, navigate to Downloads, then load it from the saved menu.
   Restart, load it again, and verify it returns to Project and returns only the real Project result,
   never an external indexed match.
4. **Reject a missing local scope safely.** Seed a local saved entry whose recorded Project path
   no longer exists and put a same-query decoy in the currently open Documents folder. Loading it
   must leave the query, regex, and filters visible, keep the browser in Documents, show the
   `Saved search folder is unavailable at <path>:` error, and return no result or history entry.
5. **Overwrite by name.** Seed `Replaceable Query`, run a different regex query with changed
   criteria, save using the same name with different case, and verify one entry remains with the
   new query/scope/mode/filters and retained identity metadata rather than a duplicate.
6. **Use a saved entry.** Seed a saved search, activate it through its native option, verify its
   actual result path and incremented use metadata in disk JSON.
7. **Preserve fractional bounds and exact extensions.** Seed a saved search with extension `png`,
   minimum 3.5 bytes, and maximum 4.5 bytes. Load it, verify the readable unit/value fields and
   extension hint, return the exact four-byte fixture file, and confirm the fractional profile values
   remain unchanged.
8. **Delete a saved entry.** Seed two saved searches, remove `Delete Me` by its stable name key,
   and verify `Keep Me` remains unchanged in disk JSON.
9. **History MRU and maximum.** With maximum three, submit `history-one`, `history-two`,
   `history-one` again, then `history-three` and `history-four`; verify exact MRU order
   `history-four`, `history-three`, `history-one` in both UI labels and v4 JSON.
10. **History disabled.** Seed one retained entry, submit a query while enabled, turn history off
   through Settings, and submit another query. Verify only the enabled query was added, retained
   data stayed in the profile, and no recent option is displayed while disabled.
11. **Settings controls.** Seed max history as legacy zero, verify the UI resolves it to five,
   step up and back down, toggle history off/on, then open the settings-owned Clear History
   confirmation. Cancel after restart and verify enabled state, limit, and retained entries in v4
   JSON.
12. **Backend error still records a valid query.** Submit a global query with indexing disabled,
   verify the visible `Indexer is disabled` error, and assert the query appears once in MRU and in
   v4 JSON despite the backend error.
13. **Rejected queries do not enter history.** Submit an invalid regex and an empty query in
   separate fixtures; verify their accessible validation errors and that both UI and disk history
   remain empty.
14. **Clear confirmation and cancel.** Seed two entries, open Clear History, verify the confirmation
   is accessible, cancel it, and verify both visible and persisted entries remain.
15. **Clear confirmation and accept.** Seed two entries, confirm Clear History, then verify the
   confirmation and recent options are gone and `searchHistory` is empty on disk.
16. **Keyboard history use and Escape.** Open the history menu from the query field, move through
   recent options with arrows, activate one with Enter, and verify the restored query/result path;
   separately verify Escape closes the menu and returns focus to the query field. Fixture row keys
   encode the exact query text as lowercase UTF-8 hex so reordering cannot retarget a saved action.
17. **Narrow-window reachability.** Capture at 640×550 with a result and history option present;
    verify query, filter, and history controls have valid in-viewport bounds and the actual result
    label remains readable. Preserve the screenshot and tree as repeatable artifacts.

## Required artifact evidence

The full headless artifact records every case, native tree path, disk settings evidence, global-index
root contract, and screenshot path when captured. Scoped runs use a private `CARGO_TARGET_DIR` and
`--app-binary`; the red baseline must fail the new cases for missing feature behavior using the
preserved prechange binary. A passing source-tree result is reported only after the full
`check-app-headless.mjs` runner includes these same cases.
