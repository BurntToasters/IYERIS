# IYERIS 4 Progress Tracker

IYERIS 4 replaces the Tauri webview app with a native Rust application. The UI is built on
[Rune](https://github.com/anomalyco/rune). The 3.2.x line is the last IYERIS 3 release series and
receives fixes only, on a `3.2.x` branch cut from `main`. This file tracks v4 progress on the
`next-4.0.0` branch.

Status legend: `[ ]` not started, `[~]` in progress, `[x]` done, `[!]` blocked.

The [v3 parity audit](docs/V3-PARITY.md) tracks differences in user-visible behavior across
these milestones. The comparison currently uses the locally available v3.1.0 source.

## Decisions

| Decision           | Choice                                                                                                           |
| ------------------ | ---------------------------------------------------------------------------------------------------------------- |
| UI framework       | Rune + `rune-kit`, pinned to one exact upstream `dev` revision                                                   |
| Fallback framework | GPUI + gpui-kit, used only if a Phase 0 gate fails with no workaround                                            |
| Scope of 4.0       | Full parity with 3.x before 4.0 stable, including native PDF, video and audio preview                            |
| Upgrade from 3.2.x | Direct update. 4.x publishes the manifest names 3.x already reads, signed with the same key. 3.x is not changed. |
| Code layout        | `iyeris-core` holds all logic and never depends on Rune. Only `iyeris-app` depends on Rune.                      |

## Layout

```
Cargo.toml            workspace root (members crates/*, excludes src-tauri)
Cargo.lock
crates/
  iyeris-core/        framework-free logic ported from src-tauri/src
  iyeris-e2e/         end-to-end harness; writes target/e2e/*.json (and PNGs later)
  iyeris-app/         Rune UI (Phase 0 spike, then the app)
src/, src-tauri/      3.x code, kept as reference until Phase 6
```

## Working with Rune

- Pin: one 40-character `rev` of Rune's `dev` branch for `rune` and for every entry of Rune's
  `[patch.crates-io]` table. The patches live in this repo's root `Cargo.toml`, because Cargo does
  not inherit patches from a dependency. Entries at the pinned rev: wgpu-hal, winit, sctk-adwaita,
  parley_engine, accesskit_windows, accesskit_macos. (Upstream `dev` later added naga and
  accesskit_atspi_common; add them when bumping past them.)
- Bump: read the patch table from Rune's root `Cargo.toml` at the new rev; it can change. winit and
  sctk-adwaita always come from the same rev. Check Rune's `CHANGELOG.md` for output changes. A bump
  must pass the headless golden suite (PNG and element-tree diffs).
- Pinned rev: `935d040ab509e16fa4d4396385ead51eb2d33d3d` (`dev`, 2026-11-21), depended on from
  upstream directly. Chosen as the newest `dev` commit at least 72 hours old, matching the crate
  age rule. Added through `scripts/cargo-safe-update.mjs --manifest-path Cargo.toml --workspace`
  with one `--allow-git <package>@<rev>` per Rune git package (18) and the reason "Rune UI
  framework for IYERIS 4 (pre-release, no crates.io releases); pinned to one dev rev per Rune
  README". No crates.io package needed an age override.
- Bump command: same tool and flags with the new rev; the tool now accepts a manifest that gained
  dependencies (it falls back to the existing `Cargo.lock` as the baseline).
- Toolchain: Rune pins Rust 1.99.1, edition 2024, resolver 3. This repo pins 1.99.1 as well and
  uses resolver 3 in the root `Cargo.toml`, but keeps `edition = "2021"` for the workspace members:
  edition 2024 changes tail-expression temporary drop order, which could change lock-guard
  lifetimes compared with the v3 reference code. Move to edition 2024 once the port is settled.
- Docs to read at the pinned rev (in `~/.cargo/git/checkouts/rune-*`): `examples/hello`,
  `crates/rune/README.md` (`examples/README.md` does not exist at this rev),
  `crates/rune-kit/README.md`, `AGENTS.md`.
- Nearest examples: `drop-files`, `drag-out`, `video-player`, `launcher` (multiple windows),
  `frosted-bar` (blur over a long list), `kit-gallery` (rune-kit Table and Tree).
- Testing: Rune's in-process `Runtime` (`Runtime::new`, `find`, `pointer_down`, `pointer_up`,
  `frame`, `presented`) plus `--snap out.png` and `--tree tree.json` as the repeatable artifact.
  Debug builds always accept these flags. Release builds need `features = ["tooling"]`.
- Linux build dependencies: `libxkbcommon-dev libwayland-dev`; windowed runs also need
  `libxkbcommon-x11-0`. Software Vulkan: `mesa-vulkan-drivers` with `VK_ICD_FILENAMES`.
- Windows: use the MSVC toolchain.

## Phase 0: foundations and Rune validation

Milestone A (local, uses only crates already in `src-tauri/Cargo.lock`):

- [x] Workspace scaffold: root `Cargo.toml`, root `Cargo.lock` seeded from `src-tauri/Cargo.lock`
- [x] `iyeris-core`: portable helpers from `src-tauri/src/main.rs` (`paths.rs`, `launch.rs`)
- [x] `iyeris-core`: seams `PathProvider`, `EventSink`, typed `CoreError`
- [x] `iyeris-core`: `cancellation`, `copy_metadata`, `fs_utils`, `native_macos`, `native_windows`
- [x] `iyeris-core`: `file_operations` (needed by `fs_utils`, `undo` and `elevated`)
- [x] `iyeris-core`: `recovery`, `undo`, `elevated`
- [x] `iyeris-core`: `code_signature`, `platform`
- [x] `iyeris-e2e`: fixture tree, real core operations, `target/e2e/core-artifact.json`
- [x] Wiring: `scripts/test-all.js`, CI, `scripts/check-native-process-policy.js`
- [ ] `cfg(windows)` code in `iyeris-core` compiled on the Windows CI runner (a local
      cross-check stops in blake3's C build)

Known issues carried over from 3.x:

- [x] v4 copy undo survives subsequent transfers. The recovery journal retains records while undo
      or redo can use them. The core E2E harness verifies copy, move, both undos, and redo against
      fixture contents and recovery records. The corresponding 3.2.x fix is tracked separately.

Milestone B (Rune spike; CI runs only on `main` and `beta`, so the first build was local):

- [x] Pinned rev recorded as the approved git revision, with a written reason (see above)
- [x] `scripts/cargo-safe-update.mjs` accepts newly added dependencies
- [x] `iyeris-app` spike: 100k synthetic entries in virtualized list and grid, selection, arrow
      keys, view toggle; scenes `list`, `grid`, `list-scrolled`, `grid-selected`
- [x] Headless check `scripts/check-app-headless.mjs` (PNG and element tree per scene) writes
      `target/e2e/app-artifact.json`; part of `test:all`
- [x] Headless input scripts (`crates/iyeris-app/scripts/*.json`) for click, arrow keys and the
      view toggle, asserted in `check-app-headless.mjs`
- [x] Release-build frame timing at 100k entries: `node scripts/measure-app-frames.mjs` writes
      `target/perf/app-frames.json` (measurement, not part of `test:all`). macOS, Apple silicon,
      headless CPU frame time while scrolling 40,000 pt: list p50 0.29 to 0.30 ms, p95 0.41 to 0.58 ms,
      max 0.72 to 1.11 ms; grid p50 0.29 to 0.30 ms, p95 0.44 to 0.46 ms, max 0.58 to 0.65 ms
      (two runs). Presented-frame timing in a window is still open.
- [ ] Windows and Linux runs of the spike (first CI run on `beta`)
- [ ] Mirror fork or `cargo vendor` snapshot of Rune before the first public 4.0 pre-release

Gates (each must pass on Windows, macOS and Linux and leave an artifact):

| Gate             | Must show                                                                                                         | Status |
| ---------------- | ----------------------------------------------------------------------------------------------------------------- | ------ |
| G1 scale         | 100k-entry folder in grid and list, p95 frame under 8 ms                                                          | [~]    |
| G2 text          | inline rename with Japanese and Chinese IME                                                                       | [ ]    |
| G3 accessibility | Narrator or NVDA, VoiceOver and Orca read and activate list rows                                                  | [ ]    |
| G4 drag and drop | OS file drop in and drag out (drag out unconfirmed off macOS)                                                     | [ ]    |
| G5 look          | backdrop-blur sidebar and all 8 built-in themes from one token set                                                | [ ]    |
| G6 headless      | `--snap`, `--tree`, `--script` run in CI without a GPU and upload PNG and JSON                                    | [ ]    |
| G7 supply chain  | pinned rev and patches pass `cargo audit` and the update policy; build time, binary size and idle memory recorded | [ ]    |
| G8 windowing     | multiple windows, native menu, tray, custom title bar with Windows 11 snap                                        | [ ]    |
| G9 no GPU        | starts over RDP (WARP) and in a Linux VM (llvmpipe)                                                               | [ ]    |
| G10 media        | a PDF page and a Linux video frame drawn into a Rune image element                                                | [ ]    |

## Phase 1: core

- [x] All 19 backend modules ported to `iyeris-core` (207 tests). Tauri-only glue left for the
      app layer to rebuild on Rune: `open_new_window`, `set_zoom_level`/`get_zoom_level` (the
      0.5 to 2.0 range check lives there), `minimize_window`/`maximize_window`/`close_window`,
      `relaunch_app`, `has_other_visible_windows`, `set_autostart`/`get_autostart` (was
      tauri-plugin-autostart), `setup_tray`, and the save dialog in `export_diagnostics` (its
      content helpers are ported).
- [x] Release tooling (`scripts/release-session.js` fingerprint and allowed paths) covers the
      root `Cargo.toml` and `Cargo.lock`
- [x] `PathProvider` and `EventSink` replace `AppHandle` paths and `emit`
- [~] The app routes watcher events by window, directory, and generation, and transfer progress
  by operation ID. A same-folder external write refreshes the active listing without losing
  selection. New Window uses independent window keys and operation IDs. Host checks for simultaneous watches and transfers remain open.
- [x] `PathProvider` gains a log directory (v3 used Tauri's `app_log_dir`)
- [ ] Linux and Windows cross-checks of `iyeris-core` (blocked locally: blake3's build script
      rejects `/arch:AVX512` under a cross cc, and bzip2-sys, lzma-sys and zstd-sys need
      `x86_64-linux-gnu-gcc`; the first real compile will be the first CI run on `beta`, or
      `cargo-zigbuild`/`cargo-xwin` if adopted)
- [ ] Typed errors replace `Result<_, String>`
      Step 1 done: every public core function except the v3 `settings` module, the
      `native_macos`/`native_windows` FFI helpers and `handle_transfer_helper` returns
      `CoreError`, with the v3 text kept as `CoreError::Message` (Display unchanged, E2E artifact
      hash unchanged). Step 2 now carries typed destination conflicts through normal and elevated
      batch planning, and typed cancellation through copy, move, archive creation, and archive
      extraction. The E2E harness checks the variants, v3 display text, and fixture integrity.
      Convert other errors when callers need to act on them. The `cfg(windows)` and Linux-only
      paths still need native CI (see the cross-check item above).
- [x] Retire the v3 `settings` module from the v4 app path. The app uses `settings_v4`; when a
      v4 settings file cannot load, startup disables indexing for that launch and preserves the
      file and cached index. The core E2E harness verifies this behavior.
- [x] Typed settings with `schemaVersion` (spec: `src/rendererSchemas.ts`, `src/settings.ts`)
      crates/iyeris-core/src/settings_v4.rs; typed `Settings`/`HomeSettings` in `settings.v4.json`
      and `home-settings.v4.json` with `schemaVersion` 1; v3 sanitize rules mirrored except edge
      cases (hex/binary/octal numeric strings, UTF-16 surrogate splits at truncation limits, map
      order past 2000 shortcut/folder-icon keys, out-of-f64-range numerals).
- [~] Max thumbnail and max preview size fields serialize under the v3 keys `maxThumbnailSizeMB`
  and `maxPreviewSizeMB`. Earlier builds wrote `maxThumbnailSizeMb` and `maxPreviewSizeMb`, so
  the values were lost on reload. The macOS headless case
  `browser-settings-controls-max-sizes-persist` covers the reload.
- [x] Importer for 3.x `settings.json` and `home-settings.json`
      `settings_v4::import_v3`; never modifies v3 files; skips when the v4 file exists; I/O errors
      retry next launch; malformed v3 content imports defaults.
- [ ] Move `iyeris-core` to edition 2024
      A macOS trial surfaced Objective-C temporary-lifetime changes, 49 new Clippy findings,
      and formatter changes across core. Keep edition 2021 until a dedicated migration can
      verify those changes across native targets.

## Dependency review

- [x] Replace `chrono` (unmaintained, RUSTSEC-2026-0543, reached through core's archive module)
      with `jiff` or `time`
      replaced with `jiff` (already in the lock; no new packages); behavior kept except search date
      filters now ignore U+2212 minus offsets, signed 5+-digit years and timestamps after
      9999-12-30T22:00Z (chrono accepted them).
- [ ] Revisit the transitive zbus stack: `zbus_names`, `zvariant` and `zvariant_derive` are
      flagged unmaintained; re-evaluate when zbus or its dependents update

## Phase 2: app shell

- [x] Host lifecycle: launch runs core startup, close and quit run shutdown and exit hooks, and
      `main` handles the elevated transfer helper before GUI setup. Rune requests minimization on
      the first ready event for `--minimized`. Native-window event ordering remains a manual check.
- [~] Rune's native title bar integrates file-browser chrome. Native controls, drag, and
  Windows snap still need interactive verification.
- [x] Eight built-in palettes from `src/css/variables.css` and `src/css/themes.css`, with an
      appearance picker and system light/dark. Headless tests cover change and persistence.
- [~] The isolated native custom-theme candidate adds an editor reachable from Settings and the
  Theme palette. Six presets, eight editable colors with hex and swatches, live preview,
  discard, save/restart and v3 custom-theme migration pass 16 focused macOS fixture cases.
  Exact-checkout integration, theme reset behavior, and Windows/Linux and assistive-technology
  verification remain open.
- [x] Address bar and navigation history
- [x] Sidebar locations and lazy folder tree. Fixtures cover collapse, expansion, and child navigation.
- [x] Grid and list views show real directories and the synthetic benchmark, with Rune vector
      marks distinguishing files from folders. Selected text and disabled controls follow the
      active theme, and the bookmark action fits within sidebar content.
- [~] Tabs keep separate paths, histories and selections in v4 settings. The tab menu supports
  duplicate, close, close others and close to the right, including background tabs. List, Grid and Home save and restore per-tab scroll positions.
  Newly visited paths, duplicate tabs and reopened tabs start at the top. Refresh keeps the offset.
- [x] Restore Closed Tab brings back the most recently closed tab with its path, history, and
      selection.
- [x] Status bar for directory, selection, and operation status
- [~] Status bar item toggles and the footer context menu. Seven of the eight v3 flags add a footer
  segment, and the context menu toggles them by pointer and by the ContextMenu key. The hidden-files
  flag toggles without a visible effect because the app state holds no hidden-entry count. Disk
  space, the version link and the Support link remain open.
- [x] Single and multiple selection in list and grid, type-to-select, keyboard ranges, and
      per-tab selection persistence. Fixtures verify multi-file copy and cut.
- [x] Pointer and keyboard context menus for connected file actions. Fixtures verify menu roles,
      folder creation, and pasted bytes.
- [x] List headers sort and resize Name, Kind, Size and Modified. Widths carry over from v3 and persist across restarts. Narrow windows support horizontal scrolling.
- [~] The shortcut dispatcher uses v4 platform defaults and imported overrides for connected
  browser actions. Fixtures verify remapping, duplicate chords, text editing, and file actions.
  Actions whose features are still open remain unbound.
- [~] Inline status and confirmation panels for connected file actions. Toasts and modal focus
  behavior remain open.

## Phase 3: file-management parity

- [~] Active copy and move show per-item progress and can be cancelled. Fixture checks verify
  rollback and preserve source and destination bytes. The native queue runs captured copy, move and duplicate requests in order, with per-operation cancellation, failure details and retry. The panel also tracks delete, archive and checksum jobs. Live desktop and cross-platform verification remain open.
- [~] In-app cut, copy, paste, and conflict choices. Paste also accepts files from the system clipboard when enabled and the local clipboard is empty. Fixtures verify file bytes for copy, cut, conflicts and stale navigation. Live clipboard interoperability remains open.
- [~] File drops move by default and copy with a modifier. Folders spring open on hover. macOS headless fixtures verify folder and pane destinations, conflicts, undo, multi-selection and outbound offers. Live Finder, Windows and Linux checks remain open. Rune lacks Linux outbound drags and Wayland file intake.
- [x] Undo and redo for connected file actions, verified with fixture bytes in the headless app
- [x] Basic New File creates a named empty file and reports existing destinations without
      replacing them.
- [~] Delete can ask for confirmation after a permission failure and call the elevated delete
  backend. Clipboard Copy/Move still need the v3 permission-denied confirmation and elevated
  batch retry. Duplicate Finder also needs to retry only the files whose deletion failed for
  lack of permission. Verify decline, partial success, unchanged destination bytes on conflict,
  and the original queue row in isolated fixtures. OS authorization remains a native platform check.
- [~] Create ZIP, 7z and tar.gz from selected files or folders. Options include compression level,
  ZIP method, 7z dictionary and password protection for ZIP and 7z. Fixtures check extracted bytes,
  encrypted filenames, wrong passwords, output collisions and the 7z Store method. A headless UI
  case cancels an active ZIP creation and checks that no partial archive was published. ZIP LZMA
  creation, additional extraction controls and live desktop checks remain open.
- [~] Batch rename for selected siblings has editable previews, validation, cancel, and undo.
  Fixtures verify renamed bytes and preserve originals on cancellation or collision.
  Literal and regex replacement, sequential numbering, and extension changes have fixtures.
  Full v3 JavaScript regex compatibility remains open.
- [~] Duplicate finder has cancellable scans, hidden-file filtering, grouped hashes and parent
  navigation. Selected groups show reclaimable bytes, copy a report and support confirmed Trash while preserving each group’s first file. Each scan accepts a minimum size in MB and an independent hidden-file setting. Opening the finder starts a scan with the last applied settings for that window, initially 1 MiB with hidden files excluded. Elevated retry, operation-queue integration and native desktop checks remain open.
- [~] Properties include metadata, supported code-signature status and all five v3 checksum
  algorithms, with cancellation, result copy and a default editable in Settings. Per-file overrides keep the saved default. Properties copies the displayed full path. The Inspector copies the path, name or file URI for one selected item in the active pane. The Inspector can hash a single selected regular file automatically when the window is focused and the Inspector is open. Automatic hashing is off by default and applies below 10 MiB. Manual hashing also covers larger files. Both the Inspector and Full Properties can edit owner, group and other permissions by checkbox or octal value. Windows builds provide Read-only, Hidden and System controls; native Windows verification remains open.
- [~] Search names or file contents recursively in the current directory. Both support literal
  text, regular expressions, hidden-file filtering, and cancellation. Content results show the
  matching line excerpt and parent folder. Global Search opens from Home or a folder using the toolbar, palette or remappable shortcut. Names use indexed locations and content scans Home when enabled. Native filters support category, min/max sizes with independent units and inclusive modification dates. Saved searches and history support keyboard recall, profile persistence and v3 import. Settings can enable, disable and rebuild the index. It shows real scan progress, the last successful build and errors. Fixtures verify search results before and after a rebuild, plus cache removal when indexing is disabled.
- [~] Git status is opt-in. The browser displays file status badges and the current branch, with independent settings for untracked files and branch visibility. Fixtures cover repository navigation, refresh, and recovery when Git is unavailable. Native Windows and Linux verification remains open.
- [x] Folder bookmarks and recent files use v4 settings. Headless fixtures verify persistence,
      navigation, and missing paths. Recording a real OS-handler open remains a native check.
- [~] Column View has narrow and wide fixtures for parent/child browsing and selection.
  Dual pane supports independent selection and navigation, saved right-pane location, and cross-pane copy/move. Native host verification remains open.
- [~] The native Home dashboard has a separate Home Folder destination, quick access,
  recents, bookmarks and drive usage. The isolated Home scenarios exercise customization,
  restart, navigation history and stale load results. Quick Access cards have standard, wide,
  narrow large-text and compact layouts. Focused macOS cases pass; the full exact-candidate
  rerun remains pending. Sidebar Quick Access now has independent visibility/order, a fixed
  first Home entry, v3 migration, keyboard navigation, Browse and fixture-only Trash actions.
  Five Sidebar cases plus initial listing passed in the integrated macOS run; artifact:
  `target/e2e/app-browser-sidebar-quick-access--artifact.json`. Windows/Linux and real host
  folder/volume checks remain open. v3 Home pointer drag-to-reorder and draft Save/Cancel/Reset
  customization remain open; this slice verifies button-based ordering and persistence.
- [~] The toolbar uses Rune vector icons for navigation, search, view modes, sidebar, inspector,
  address editing and overflow. Focused compact Home and address-submit cases cover state, bounds
  and raster legibility. Focused macOS cases pass; the full exact-candidate rerun remains pending.
- [~] Command palette supports keyword search, keyboard activation, rename, refresh, list/grid
  and duplicate scanning. The palette also opens the shortcuts editor and Column View.
  Delete is wired to Trash. Toggle Sidebar is available from the palette and its remappable shortcut.
- [~] The opt-in Utility Dashboard shows Quick Info for the active pane, five recent operations, storage and favorites. Widget order, visibility and collapse persist. Live desktop and cross-platform verification remain open.
- [~] Settings panel persists sort field and order, hidden entries, recent-file visibility, and
  list/grid mode. Fixtures verify unrelated settings and v3 files stay intact. The panel now has
  controls for most v3 preferences: theme choice, quick toggles, view options, grid columns, icon
  size, status bar items, size limits, animation durations, the startup folder, Clear Bookmarks and
  Reset Settings. Clear Bookmarks and Reset Settings ask for confirmation. Many of these
  preferences have no effect yet, and several v3 controls need backends that do not exist (see
  Audit 2026-11-30). The headless groups `browser-settings-controls-*`,
  `browser-view-preferences-*` and `browser-tree-spacing-*` pass on macOS.
- [~] Grid columns (Auto or a fixed count from 2 to 6), icon size (32 to 128), legacy tree spacing
  and reduce transparency change the browser. The default grid uses the v3 layout formula, and
  the `browser-v3-reference-grid-*` cases pass. Compact file info, folder
  icon style, liquid glass (Rune `backdrop_blur` on menus, dialogs, scrims and Settings), system
  font size, animation durations and the hidden-files status segment now take effect; the
  `browser-display-*` headless group covers them on macOS.
- [~] Browser file preferences cover locally formatted Modified dates, extension visibility in List/Grid/Columns/right pane, original-name rename behavior and checkbox selection persistence. The integrated macOS build passed all 23 scenarios plus the initial listing with zero skips. The run used binary SHA-256 `9fd15019935e61473109eccae9879efe3708f30cbe3f7893812683984938dd26`. The artifact at `target/e2e/app-browser-file-preferences--artifact.json` has SHA-256 `2f99e8a97f1c84cf24ae067034899fd19c51a08c2a94044333f97b4d4a717755`. Windows and Linux verification remains open.
- [~] The shortcuts editor saves bindings, handles conflicts, and restores defaults.
- [~] The native folder-icon picker supports keyboard selection, reset, restart persistence,
  and independent right-pane targets. The sidebar tree and breadcrumb menus show saved icons.
  The shared macOS build passed all 16 picker and 18 navigation cases plus initial listing.
  The narrow high-contrast macOS rerun verified a visible keyboard focus ring on both
  selected and unselected tiles. Windows/Linux verification remains open.
- [~] The isolated native tour passed all 15 focused macOS checks including initial listing.
  Coverage includes completion across 12 steps and restart, keyboard skip and replay, the full
  address-bar highlight, narrow layout, missing-target fallback and invalid-profile preservation.
  Integrated and cross-platform verification remain open.
- [~] Native whole-window zoom supports 50–200%, reset and remapped shortcuts. The macOS fixture covers scaling, scrolling and focus. Windows and Linux remain open.
- [~] Trash/Recycle Bin and permanent deletion support confirmation and partial failures.
  Isolated fixtures verify file outcomes. System Trash and elevation still need native checks.
- [~] Duplicate, Copy Path, symbolic links and transfers to chosen/recent destinations have UI fixtures.
  Open With, terminal, platform Share and package browsing have isolated desktop-menu fixtures.
  Live clipboard, external application launch and file-manager behavior still need native checks.
- [~] Multiple windows. The native shortcut and palette open independent Rune windows. The macOS fixture exercises navigation, window focus, child windows and shared profile writes. Native input and full host close verification remain open.
- [ ] Tray and native menu

## Phase 4: preview parity

- [~] Native image previews display decoded pixels and natural dimensions; HEIC, AVIF, JXL, TIFF and other codecs remain open.
- [~] Bounded read-only text and code preview, with truncation and unsupported-file states.
  Focused macOS syntax cases pass; the full exact-candidate rerun remains pending.
- [~] Native formatted Markdown and source views support 100 KiB documents, explicit safe link activation, and watcher refresh. Raw HTML parity and uncommon URL normalization remain open.
- [~] Native PDF Preview and Quick Look render bounded pages with extracted text, keyboard page/zoom controls, fit/scroll behavior, and stale-work cancellation. All 36 PDF cases plus the initial listing passed on the integrated macOS build, including horizontal scrolling on a rotated, zoomed page in the right Preview pane. The artifact is `target/e2e/app-browser-pdf--artifact.json`. Windows/Linux, the full application suite, and copying selected text into an editable field/system clipboard remain open.
- [~] Native Preview video and Quick Look audio/video playback use opt-in autoplay, local playback controls and player teardown on target changes. The integrated main macOS E2E passed all 28 registered media cases plus initial listing, including eight decoded-frame pixel checks (artifact: `target/e2e/app-browser-media-artifact.json`; binary SHA-256 `d93cd2a098ce957d7a35265896bdb2d76485accd2c2df30e54b326a2c7f04211`). Windows/Linux native runs, physical audio output and codec/plugin coverage remain open. See the parity ledger for the scenario IDs.
- [~] Preview and Quick Look use bounded Rune syntax spans for mapped source formats when enabled; unknown formats stay plain text and INI uses the bundled TOML lexer fallback. Focused macOS syntax cases pass; the full exact-candidate rerun remains pending. Raw HTML parity and uncommon URL normalization remain open.
- [~] Quick Look opens from Space or the file context menu in either pane. The modal supports text, Markdown, syntax highlighting, decoded image zoom, metadata, explicit Open and keyboard dismissal with focus restoration. Focused macOS cases pass; the full exact-candidate rerun remains pending. PDF, media and live desktop handoff remain open.
- [~] File and folder hover cards show cached listing metadata after one second of pointer hover or keyboard focus. Supported local images use a bounded asynchronous decode under the thumbnail-size preference, reuse exact-path Preview pixels, and fall back to file/folder icons. Four focused macOS thumbnail cases pass; the full exact-candidate rerun remains pending.
- [~] Read-only archive Preview shows item counts, uncompressed size and up to 100 member paths. macOS fixtures verify contents, keyboard scrolling, refresh and preservation of source and destination bytes. Windows and Linux remain open.
- [~] Native hover-card image thumbnails use the bounded Rune image decoder; general thumbnail
  generation and OS thumbnail providers remain open. Four focused macOS cases pass; the full
  exact-candidate rerun remains pending.

## Phase 5: platform and distribution

- [x] Manual Windows and Linux smoke workflow builds the same candidate commit on both hosted
      runners and publishes unsigned binaries, SHA-256 checksums, and verification artifacts.
      Publish the workflow on the default branch before dispatch. Native execution is pending.
- [ ] Installers: NSIS, MSI, MSIX, universal dmg, zip, app.tar.gz, AppImage, deb, rpm, Flatpak
- [ ] Code signing on every channel
- [~] In-app updater. Settings checks the v3 Tauri manifests (`latest-{os}[-beta]-{arch}.json`) on
  the chosen channel, honors store installs, and opens the release page. Download, minisign
  verification with the v3 key and per-platform install exist in `iyeris_core::updater` but are
  not yet exercised against a signed release.
- [~] Shell integration and autostart registration. Settings installs and removes the "Open in
  IYERIS" entries and writes the login item (LaunchAgent, XDG autostart or the HKCU Run value).
  Only the macOS LaunchAgent path is verified headlessly.
- [x] The live v4 app holds an OS-backed profile lock from before startup writes through runtime
      shutdown. A subprocess fixture verifies contention, independent profiles, and reacquisition.
      Interactive native checks remain.
- [ ] Accessibility audit
- [ ] Internationalization
- [ ] Release tooling pointed at the workspace

## Phase 6: upgrade rehearsal and 4.0

- [ ] 3.x to 4.x update rehearsed on each OS and channel
- [ ] Alpha, then beta, then stable
- [ ] Remove `src/`, `src-tauri/` and the npm toolchain

## Audit 2026-11-30

An independent audit compared v4 on `next-4.0.0` with the locally tagged v3.1.0 source (`d3c37d0`).
The workflow evidence and the headless suite status are in [docs/V3-PARITY.md](docs/V3-PARITY.md).
This section records the baseline, the milestone order and the open gaps.

Baseline and results (macOS, 2026-11-30):

- Baseline at commit `c9c2067`: the full headless suite (`node scripts/check-app-headless.mjs`) ran
  924 browser cases with 98 failures. Workspace clippy with `-D warnings` failed on an unused field.
  The core E2E harness passed 46 of 46.
- After this run's uncommitted changes: 990 cases with 73 failures. No failure is new compared with
  the baseline, and 25 baseline failures pass now. Some cases are flaky on rerun, so the 73 are a
  known-red list, not a passing result.
- Stabilization run (2026-12-01, on top of commit `ad4afac`): the known-red list is empty. Two
  consecutive full headless runs passed all 1,033 browser cases with no `ETIMEDOUT`. Format,
  workspace clippy with `-D warnings`, `cargo test --workspace`, the core E2E harness, the docs
  policy and both parity scripts pass. `cargo check` passes for `x86_64-pc-windows-msvc` (with
  `cargo-xwin`) and for `x86_64-unknown-linux-gnu` (with `zig` and stubbed GLib and GStreamer
  libraries, so the Linux check does not link).
- `cargo fmt --all --check`, workspace clippy with `-D warnings`, `cargo test --workspace` (213
  passed) and the core E2E harness (46 steps) pass. `npm run check:docs-policy` passes.
- `node scripts/check-v3-parity.mjs` reports 0 of 19 workflows complete, 1 of 106 evidence records
  valid and 4 inventory gates open.
- Failure inventories for the new headless groups are in
  `crates/iyeris-app/scripts/settings-controls-failure-modes.md`,
  `crates/iyeris-app/scripts/view-preferences-failure-modes.md` and
  `crates/iyeris-app/scripts/tree-spacing-failure-modes.md`.

### Milestone order

| Milestone               | Status after this run                                                                                                                                         | Remaining scope                                                                                                                 |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| M0 Baseline             | Done on macOS: build, headless suite, core E2E and Rust checks recorded. Dead `.orig` files and the three catalog entries without controls are removed.       | Run v4 on Windows and Linux. Link the Linux build against real system libraries.                                                |
| M1 Settings parity      | Mostly done. Controls exist for the stored fields, with consumers for grid columns, icon size, status bar items, legacy tree spacing and reduce transparency. | Consumers and backends listed under Open gaps.                                                                                  |
| M2 File view visuals    | Not started, except grid columns and icon size.                                                                                                               | Per-type icons, grid and list thumbnails with a cache, compact file info, marquee selection, tooltips, toasts.                  |
| M3 File operations      | Not started.                                                                                                                                                  | Context-menu entries, elevated transfer retry, folder size, cross-window clipboard, `.lnk` resolution, Properties OK, ZIP LZMA. |
| M4 Preview              | Not started.                                                                                                                                                  | Extra image codecs, camera RAW route, `.ts` routing, Markdown HTML, PDF text copy.                                              |
| M5 Desktop integration  | Partly done: Settings system actions, autostart, update check, shell integration, diagnostics, logs, licenses and About links.                                | Single instance and open path, tray and menu on Windows and Linux, field test of update download and install.                   |
| M6 Platform and release | Not started.                                                                                                                                                  | First Windows and Linux compile, Rune gates G1 to G10, installers, signing, accessibility, i18n, upgrade rehearsal.             |

### Open gaps

Evidence and hygiene:

- The full headless suite passes on macOS (see the stabilization run above).
- v4 passes `cargo check` for Windows and Linux but has not been built, linked or run on either.
  CI runs only on `main` and `beta`.
- Rune gates G2 to G10 are open. G1 is partial.
- `crates/iyeris-app/Cargo.toml` still describes the crate as a spike.
- `shell.rs` (11,536 lines) and `shell_view.rs` (9,237 lines) hold most behavior. This limits
  parallel work, because each change needs exclusive ownership of a large file.

Settings:

- Startup folder: decided. IYERIS reopens the last folder; Settings shows it read-only.
- Thumbnail quality has no effect until thumbnails exist (M2).
- Minimize to tray applies to windows opened after the change, because Rune fixes `keep_running`
  when a window opens. The tray itself is still macOS-only.
- Native macOS window glass (`system_material` in a transparent window) is not used; liquid glass
  is in-window blur, as in v3.
- The system-actions controls (settings folder, export and import, thumbnail cache, start on login,
  minimize to tray, updates, shell integration, logs, diagnostics, dangerous options and restart as
  administrator, About links and licenses) are covered by the `browser-system-actions-*` headless
  group on macOS. Windows and Linux paths compile only on those hosts and are unverified.

File view:

- Every file uses one generic icon (`FILE_MARK` in `shell_view.rs`). v3 has per-type icons.
- The grid and list show no thumbnails. Core thumbnail functions in `thumbnails.rs` are not wired.
- Rubber-band selection, toasts, general tooltips and the loading skeleton are missing.
- The narrow-window (under 768 pixels), large-text, compact and larger grid layouts have no
  headless case.
- Create flow: as in v3, the item is created at once and inline rename opens; Escape closes it.
  Context-menu New File and New Folder inside a folder do not focus the name field.
- The system accent color is not applied.

File operations:

- The context menu lacks Compress (ZIP, 7z and tar.gz quick formats), Compress Advanced, Extract,
  Add to Bookmarks, Refresh and Paste Into. Archive creation is reachable only from the toolbar
  overflow.
- Core functions the app does not call: the `elevated_copy`, `elevated_move` and `elevated_rename`
  functions, `calculate_folder_size`, `cancel_folder_size_calculation`, `resolve_shortcut`,
  `acknowledge_transfer_recovery`, and the app-level `set_clipboard` and `get_clipboard`.
- The v4 file clipboard is kept per window. v3 shares it across windows.
- Properties has no OK button. v3 has Apply, OK and Close.
- Open items from the roadmap: ZIP LZMA creation, full JavaScript regex compatibility in batch
  rename, Duplicate Finder elevated retry and queue integration, and More and application menu
  actions that use the left pane when the right pane has focus.

Preview:

- Image formats beyond png, jpeg, gif, webp, bmp and ico are not decoded: TIFF, AVIF, HEIC and
  HEIF, JXL, JPEG 2000, TGA, DDS, PSD, ICNS and SVG.
- The camera RAW route is missing. In Quick Look, `.ts` files should try MPEG-TS video first.
- Markdown raw HTML, PDF text copy to the clipboard and general thumbnail providers remain open.

Desktop integration and platform:

- Single instance: v3 focuses the existing window and forwards the opened path. v4 takes a profile
  lock and exits. Open-path dispatch and `--hidden` are not wired.
- The tray and native menu bar are macOS only. Rune returns `MenuError::Unsupported` on Windows and
  Linux, so those hosts need an in-window menu bar.
- Missing: autostart, the updater, store gating (`is_mas`, `is_flatpak`, `is_snap`, `is_ms_store`
  and `is_msi` are unused), shell-integration install and removal, the Full Disk Access prompt,
  diagnostics, logs and licenses UI, the support popup, restart as admin, window-state restore and
  Windows 11 snap layouts.

Decisions for the user:

- Whether a user-chosen startup folder should persist, and how `persist_settings` should treat it.
- When to spend CI minutes on the first Windows and Linux compile. Starting it early reduces schedule
  risk. The options are `v4-native-verification.yml` or one run on `beta`.

## Upgrade contract (3.2.x to 4.x, no 3.x changes)

4.x keeps these identical so the 3.x updater and the stores accept it:

- Bundle identifier `run.rosie.iyeris`, product name, NSIS per-user install location and uninstall
  key, MSIX identity, Flatpak app id, macOS signing team.
- Updater manifests named `latest-<os>[-beta]-<arch>.json` with the current platform keys, as
  `scripts/gpg-sign.js` generates them, signed with the existing minisign key (`FC764C3FA4D05D63`).
- Artifact formats the 3.x updater installs: NSIS `.exe` that accepts the updater's silent flags,
  `.app.tar.gz`, AppImage, deb, rpm, MSI.
- No self-update in Flatpak, Microsoft Store, Mac App Store and MSI builds.
- The `--iyeris-elevated-transfer` re-exec entry point and the `--minimized` autostart argument.

On first run, 4.x:

- Imports `settings.json` and `home-settings.json` into 4.x files with a `schemaVersion`. The 3.x
  files stay untouched, so reinstalling 3.2.x still works.
- Reads `transfer-recovery/journal.json` (version 1) and lists unfinished records in Transfer Recovery.
  Users review the listed paths and move or recover staged data outside the app. Mark reviewed
  completes the record after all recorded recovery paths are absent. Startup preserves the
  journal and staged data. The core and app fixture checks cover preservation and manual review.
- Discards and rebuilds `file-index.json` and the thumbnail cache.
- Re-registers shell integration (Windows HKCU verbs, macOS Services workflow, KDE and Nautilus
  entries) and autostart, because they store the old executable path.
- Removes leftover WebView data directories.

Every 3.x install is offered 4.x as soon as a 4.x release carries the legacy manifest names.
4.x pre-releases therefore publish only the `-beta` manifest names until 4.0 stable.
