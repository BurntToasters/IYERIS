# Tree spacing failure modes

Recorded before the sidebar tree change for `settings.use_legacy_tree_spacing`. The default
(false) keeps the v4 indentation exactly. True applies the v3 legacy values: row padding
`5 + min(depth * 11, 110)` px, and each expanded child group is indented 10 px, has a 1 px left
rule, and pads its content 6 px.

## Default spacing

1. The default (false) indentation at depth 1 or 2 changes from `depth * 12 + 2`, so existing sidebar positions move.
   Coverage: `browser-tree-spacing-default-depth1` and `browser-tree-spacing-default-depth2` check the toggle-to-navigation gap of 14 px.
2. The default applies the v3 values (`depth * 8`, capped at 72) instead of the v4 values.
   Coverage: the same default gap checks, which fail for any other step.
3. Turning the setting off after it was on leaves the child-group indentation behind.
   Coverage: not covered. The persistence scenario only checks legacy on after restart.

## Legacy spacing

4. Legacy is ignored, so depth 1 keeps the default offset.
   Coverage: `browser-tree-spacing-legacy-depth1` checks the toggle-to-toggle gap of 4 px, which the default offset (-12 px) fails.
5. Legacy applies the row step but not the child-group wrapper, so depth 2 sits 17 px too far left.
   Coverage: `browser-tree-spacing-legacy-depth2` checks the same gap at depth 2.
6. The child-group rule is missing, so the 1 px left line disappears.
   Coverage: not covered, since the harness checks positions, not strokes.
7. The legacy 110 px cap is missing, so deep levels overshoot.
   Coverage: not covered (needs ten levels of expansion).
8. Loading or error lines under a folder no longer align with the row content (`indent + 28`).
   Coverage: not covered (needs a folder that is still loading).

## Persistence and unrelated settings

9. Toggling the legacy setting changes positions but does not call `persist_settings`, so the tree reverts after restart.
   Coverage: `browser-tree-spacing-persist-restart` checks the legacy gap after restart.
10. Saving the setting drops unrelated settings such as theme or bookmarks.
    Coverage: partly, through the `settingsValues` check on the saved file. Unrelated keys are not listed.
