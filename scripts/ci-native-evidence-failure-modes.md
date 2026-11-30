# CI and native evidence failure modes

Record these acceptance failures before editing the headless runner, parity ledger, or workflow.

1. A confirmed Rune backend startup failure is followed by hundreds of redundant app launches instead of one early nonzero report.
2. Backend detection matches generic GPU/display wording and mistakes an ordinary app failure for an unavailable native backend.
3. A backend diagnostic is missed because stderr formatting or the process exit wrapper differs, so the whole doomed suite still runs.
4. Early exit omits the repeatable artifact, reports an unavailable backend as success, or loses the diagnostic and host context.
5. Scenarios that never launched are represented as passed, failed behavior, or absent instead of explicitly not run with IDs and a reason.
6. A normal per-case failure is treated as an unavailable backend and suppresses the remaining applicable suite.
7. The normal backend path gains duplicate launches, changes scene/interaction/browser coverage, or stops after one ordinary failure.
8. A capture wrapper reruns a suite already executed in the workflow, or wraps the wrong Cargo result and records stale evidence.
9. A wrapper loses the underlying command exit status, allowing CI to pass after a failed gate or fail without recording its artifact.
10. Shallow checkout omits the pinned local v3 reference or npm lock/dependencies, making parity capture fail before candidate validation.
11. A capture records the wrong candidate SHA, v3 tag commit, runner host, or platform; archived evidence then appears applicable when it is not.
12. Headless evidence omits its actual platform, so capture accepts or attributes an artifact to a host that did not run it.
13. Scenario IDs drift from the runner namespace (`scene:`, `interaction:`, `browser:`, `step:`, or `suite:`) without validation failure.
14. A macOS audit rejects a Windows-only requirement even when a valid exact-candidate Windows archive contains it, or accepts it without any applicable-host archive.
15. Host aggregation consumes raw local output instead of validated exact-candidate archives, or mixes runs from different candidate fingerprints.
16. Status summaries and uploaded artifacts omit capture diagnostics, unexecuted scenario records, raw outputs, or provenance on failure paths.
17. Failure fixtures use the real app binary or host display, mutate the repository/profile, or require a native GPU to reproduce harness behavior.
18. Help, unknown flags, empty values, or a missing scenario filter silently invoke build/render and overwrite the previous artifact instead of exiting before side effects; no-argument full coverage must remain accepted.

The failure-first fixtures must prove a single backend-unavailable launch produces a nonzero artifact with all unexecuted scenario IDs, and prove an ordinary app error still enters the normal case-failure path. Workflow fixtures must preserve one execution per gate and retain failure status plus captured evidence.
