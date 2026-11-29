# Native saved-search and history failure inventory

Write these failure modes before the saved-search/history implementation or fixture cases.

1. Saving accepts a blank/oversized name or empty/oversized query, or silently truncates a value the user expects to keep.
2. Saving a name that differs only by case creates a duplicate instead of replacing the original while retaining its creation timestamp and use count.
3. Replacing a saved search drops its local captured path, global scope, regex mode, or currently applied filters.
4. Saving a search with exact-extension type filters or fractional byte bounds canonicalizes them incorrectly or loses them on load/save.
5. Draft filter values leak into a saved search before Apply, or a loaded search restores draft values instead of the applied snapshot.
6. Loading a saved regex/filter combination runs a different query than the saved entry.
7. Loading a local saved search whose recorded path is stale or inaccessible searches the currently visible folder and shows unrelated results.
8. Loading a valid local search submits before its requested folder listing succeeds, or a late listing/search completion overrides a newer navigation or selection.
9. A failed local-scope navigation discards the restored query/settings or reports no useful error.
10. A saved search with no legacy scope path uses an unsafe/ambiguous path instead of the documented current-folder compatibility behavior.
11. Loading a global saved search navigates locally, loses its query/options, or routes to a local scan.
12. Saved entries with mixed valid, invalid, and missing timestamps sort nondeterministically; use count or original case-insensitive name identity is skipped on ties.
13. A saved row key does not encode the case-insensitive name identity, or a recent row key does not encode the exact query, so sorting/MRU changes can retarget focus or activation.
14. Saving the 51st distinct entry exceeds the v3 cap, while updating an existing entry at the cap is incorrectly rejected.
15. Loading does not increment use count/update last-used time, or an absent/maximum use count overflows.
16. Search history stores blank queries, duplicates exact queries, fails to move a repeated query to the MRU front, or exceeds the configured clamped limit.
17. A disabled history setting still stores/displays/loads history or saved searches; enabling it later loses the retained saved data.
18. Clearing history mutates profile state before confirmation, cancel still clears, or accepted clear leaves history visible/stale.
19. History and saved-search mutations fail to persist through profile write/merge or overwrite unrelated concurrent profile changes.
20. Closing, disabling, or replacing the search UI leaves an active-history cursor, save prompt, clear confirmation, pending scope, or stale async result active.
21. A valid query is missing from history because the backend returns an error (for example, global index is disabled) or the user cancels before a completion arrives.
22. An invalid regex, empty query, or local Home-view search is recorded before request validation rejects it.
23. A late completion, including one for a cancelled or superseded request, mutates MRU order after a newer accepted query.
24. A valid accepted query updates history more than once because submission and completion both write it.
25. Restoring canonical byte bounds chooses an oversized display unit for small values (for example, 1 KiB becomes a tiny GB decimal), or rounds a fractional value so save/load changes the original byte bound.
26. The headless legacy-profile fixture skips the normal one-way v3 import and silently loads v4 defaults, making imported saved searches appear missing.
27. Explicitly submitting an empty query gives no feedback or records blank history, while merely editing or clearing the query incorrectly leaves an error visible.
