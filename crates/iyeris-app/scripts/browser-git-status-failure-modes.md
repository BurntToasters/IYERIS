# Git status headless E2E failure inventory

The Git status fixture must use only a fresh temporary repository allocated beneath the harness fixture root. It must never read, modify, or initialize the IYERIS worktree's `.git` directory. Every Git command must run with system and global configuration isolated, explicit fixture author identity, and hooks disabled.

1. The fixture setup reuses an existing directory, writes outside the allocated temporary root, or touches the source worktree's `.git` directory.
2. Git inherits host system/global configuration, author identity, hooks, fsmonitor, or other user-specific behavior that changes fixture setup or status results.
3. The repository initializes or commits unsuccessfully, or the expected branch name differs from the actual current branch.
4. The status query misses or misclassifies a real tracked modification, staged addition, tracked deletion, nested untracked file, ignored file, or clean tracked file.
5. Names containing spaces, `#`, `%`, Unicode, or a line break are truncated, quoted incorrectly, merged with another path, or attached to the wrong file badge.
6. Git paths are mapped to the physical repository root instead of the path the file listing uses, including when the repository is reached through an alias or nested path.
7. Enabling Git status fails to show the real branch or badges; disabling it leaves stale UI or continues querying Git.
8. The include-untracked switch does not hide untracked badges when off, fails to restore them when on, or changes tracked statuses.
9. Branch visibility does not follow its setting or its saved value is lost after restart; unrelated settings are dropped while saving Git preferences.
10. Switching between List and Grid, or resizing to a narrow viewport, hides required Git controls/status, labels the wrong entries, or loses the current path and selection.
11. Navigating from the repository to a non-repository directory leaves the old branch or file badges visible after the new listing settles.
12. A delayed status result from the old repository path publishes after navigation and overwrites the non-repository state or the latest path's status.
13. Refresh fails to query Git again after an external fixture-only Git state change, displays stale status, or mutates repository contents.
14. A settings value appears changed in memory but is not persisted to the isolated profile and restored by a fresh app launch.
15. A run reports success without inspecting the app accessibility tree, exact fixture file paths, actual Git status, settings file, and repository integrity after actions.
16. A failed or interrupted run loses its JSON evidence, leaves a spawned app/helper process, or reports a passing artifact from an earlier run.
17. A nominal non-repository path beneath the workspace walks upward into the outer checkout; fixture Git discovery must stop at the allocated fixture root's real path.
