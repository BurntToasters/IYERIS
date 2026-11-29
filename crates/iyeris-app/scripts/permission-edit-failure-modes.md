# Permission edit E2E failure inventory

The focused fixture run must fail clearly if any of these conditions occur:

1. The runner accepts a missing, stale, wrong-platform, or non-executable app binary and mistakes an unlaunched app for a pass.
2. Fixture setup follows a symlink, escapes the newly allocated root, or reuses another run's files or profile.
3. The UI opens on a different path or item than the fixture target, including when the right pane is active.
4. Inspector and Properties expose missing, duplicate, disabled, or mismatched permission controls; applying one entry point may actually use the other's stale selection.
5. Applying octal input does not change the selected target to the requested mode, changes file bytes, or silently masks accepted permission bits; a real owner-mode `000` file cannot be opened through a no-follow path and restored to readable mode.
6. Editing a directory recursively changes descendant modes or bytes, follows an unexpected link, or mutates an unrelated sibling.
7. The editor drops an existing setuid, setgid, or sticky bit while changing ordinary rwx bits, or the host filesystem cannot retain the seeded special bits and the runner records a false pass.
8. Invalid octal text is accepted, causes a partial write, or loses its validation state; Cancel, Escape, or closing the editor commits a pending value.
9. A selected symlink changes its target's permissions, bytes, identity, or link destination instead of being rejected or treated safely.
10. A target replaced after selection is silently chmodded by stale consent, or a replacement symlink redirects the operation to another fixture file.
11. A failed backend response is reported as success, the display claims a mode that `lstat` does not show, or a rejected operation leaves the editor unusable.
12. The Inspector or Properties editor becomes unreachable, clipped, or commits to the wrong control at 800x500; the active-pane selection at normal size can hide a narrow-layout regression.
13. The run launches without a fixture-only capability and mutates host files, prompts for elevation, or invokes host services.
14. Test interaction is synthetic DOM-only and bypasses the real app callbacks, the script is ignored, or its completion marker is missing/duplicated.
15. The runner reads `stat` instead of `lstat`, follows the fixture target, trusts requested values instead of observed mode/bytes, or does not inventory the entire fixture tree for unexpected mutations.
16. Permission checks assume POSIX `0o777` modes on Windows; Windows attribute behavior is asserted without filesystem/read-only proof or without an explicit unsupported outcome.
17. The app hangs, exits early, leaves a child process running, truncates/overflows evidence, or fails without preserving enough diagnostic output to reproduce the result.

Windows coverage is conditional and must use Windows-native attribute observations: compare the selected file's `readonly`, `hidden`, and `system` attributes before and after each scripted change, and confirm its bytes and unrelated attributes remain stable. POSIX mode assertions are skipped on Windows with the platform recorded; macOS/Linux POSIX tests record `lstat().mode & 0o7777` and exact file bytes.
