# Native search filter E2E failure inventory

Write these failure modes before the fixture scripts or case registrations.

1. The filter panel cannot be opened, is missing accessible controls, or cannot be focused at the 640 px capture width.
2. The category list differs from the seven v3 choices, or a choice is not exclusive, does not persist as a draft, or applies a different category than its label.
3. Extension classification differs between local filesystem search and the global index, including image, video, audio, document, and archive extensions.
4. Folders are not selectable as a category, are confused with files, or incorrectly pass through file-only size constraints.
5. Minimum size alone is ignored, has the wrong inclusive boundary, or converts its selected B/KB/MB/GB unit incorrectly.
6. Maximum size alone is ignored, has the wrong inclusive boundary, or converts its selected B/KB/MB/GB unit incorrectly.
7. Minimum and maximum units share state, one endpoint overwrites the other, or reversed bounds are accepted.
8. Size filters are not applied consistently to local-name, local-content, global-name, and global-content searches.
9. Dates are parsed in the host timezone, use the wrong inclusive calendar-day boundary, or are not applied to folders and files as specified.
10. A date lower/upper endpoint is ignored or date filters fail in one of the four search modes.
11. Invalid dates, malformed numbers, negatives, overflows, or inverted ranges are accepted, hidden, or leave a misleading result state; focus does not move to the first invalid control.
12. Apply submits draft values prematurely, fails to replace the applied snapshot, or leaves a previous result visible after an invalid or empty outcome.
13. Clear Filters leaves a category/size/date criterion, regex, or content mode active; it changes query text or local/global scope; or it accidentally replaces the separate query-clearing action.
14. Regex and filters are not composed in all four modes, or an invalid regex replaces valid results or prevents a later valid/literal search.
15. Hidden-file settings are ignored after filters are applied, or toggling hidden visibility publishes stale filtered results.
16. Changing query, scope, content mode, regex, or applied filters allows a late/cancelled completion to publish results from an older search.
17. Empty filtered results, empty query validation, invalid filter validation, and search errors are indistinguishable or stale results remain mounted.
18. Global name filtering searches a host index or an unexpected root instead of the actual isolated fixture index.
19. Global content filtering scans outside the isolated fixture Home or ignores the global-content setting.
20. The fixture's extension, byte count, or modification time depends on the machine, current date, prior run, or locale and changes which files match.
21. A fixture setup failure leaves a partial tree that can still produce a false pass, or setup follows/deletes data outside its private root.
22. Results omit the matching file/folder name, file kind, or content snippet needed to distinguish inclusion from exclusion.
23. The panel, fields, actions, result count, or validation message clip or become unreachable at 640 px; apply/clear leave focus in the wrong control.
24. The capture or report is stale, missing, or nondeterministic, so the result cannot be repeated and audited against the isolated fixture and app binary.
