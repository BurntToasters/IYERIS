# Inbound system clipboard paste E2E failure inventory

The fixture must supply all clipboard content through a private, explicit fixture payload. Browser E2E must never read from or write to the host system clipboard. File contents and source integrity must be checked before and after each action.

1. A fixture accidentally queries or mutates the host clipboard when a payload is present, absent, malformed, or disabled.
2. Clipboard file URLs or paths are parsed incorrectly, lose Unicode/space/percent characters, or resolve outside the allocated fixture root.
3. A missing, stale, non-regular, symlinked, or duplicate clipboard path is copied or moved, or silently changes the payload order.
4. A copied path is moved or deleted instead of copied; a cut path is copied instead of moved; source and destination bytes do not match the captured pre-action contents.
5. A successful inbound copy/cut changes more fixture paths than its requested sources and destination targets.
6. The local in-app Copy/Cut selection is merged with or replaced by the OS clipboard when both are available; the local source must take precedence exactly.
7. With no local selection clipboard, the disabled global clipboard preference still enables Paste, reads the fixture payload, or acts on its paths.
8. An empty inbound clipboard leaves stale content from an earlier result or mutates the filesystem when Paste is activated; with the preference enabled, Paste may remain available until activation discovers the empty payload.
9. A conflict replaces, skips, or renames a destination incorrectly, or source/destination bytes diverge from the selected resolution.
10. Cancelling a conflict mutates source or destination bytes, clears either clipboard, changes the current selection, or reports success.
11. Cancelling or rejecting a multi-file paste leaves a partial copy/move, loses original bytes, or reports the wrong completed count.
12. A disabled or empty external clipboard state masks an otherwise valid local file-selection clipboard Paste action.
13. Clipboard eligibility or the resulting file operation leaks across tabs, panes, navigation, a settings change, or a fresh app launch.
14. The runner uses paths or expected bytes not created beneath the newly allocated fixture root, or the fixture contract passes without asserting exact source/destination bytes and final path integrity.
15. A failed/interrupted app run leaves a process, loses JSON evidence, or reports a passing artifact from a previous scenario.
