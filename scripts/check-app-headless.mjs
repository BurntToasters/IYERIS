import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  checkCompactToolbar,
  checkCompactToolbarAction,
  checkCompactToolbarDismissal,
  checkSearchSnippet,
  checkShellAppearance,
} from '../crates/iyeris-app/scripts/check-shell-appearance.mjs';
import checksumChoiceCases from '../crates/iyeris-app/scripts/browser-checksum-choice-cases.mjs';
import checksumSettingsCases from '../crates/iyeris-app/scripts/browser-checksum-settings-cases.mjs';
import gitStatusCases from '../crates/iyeris-app/scripts/browser-git-status-cases.mjs';
import inboundClipboardCases from '../crates/iyeris-app/scripts/browser-inbound-clipboard-cases.mjs';
import checksumAutoCases from '../crates/iyeris-app/scripts/browser-checksum-auto-cases.mjs';
import batchRenameCases from '../crates/iyeris-app/scripts/browser-batch-rename-cases.mjs';
import { columnViewCases } from '../crates/iyeris-app/scripts/browser-column-view-cases.mjs';
import { listColumnWidthCases } from '../crates/iyeris-app/scripts/browser-list-column-width-cases.mjs';
import homeDashboardCases from '../crates/iyeris-app/scripts/home-dashboard-cases.mjs';
import homeSidebarCustomizationCases, {
  homeSidebarCustomizationFailureModes,
} from '../crates/iyeris-app/scripts/browser-home-sidebar-customization-cases.mjs';
import sidebarQuickAccessCases, {
  browserSidebarQuickAccessFailureModes,
} from '../crates/iyeris-app/scripts/browser-sidebar-quick-access-cases.mjs';
import utilityDashboardCases, {
  utilityDashboardFailureModes,
} from '../crates/iyeris-app/scripts/browser-utility-dashboard-cases.mjs';
import paletteParityCases from '../crates/iyeris-app/scripts/browser-palette-parity-cases.mjs';
import browserZoomCases from '../crates/iyeris-app/scripts/browser-zoom-cases.mjs';
import browserToolbarIconCases from '../crates/iyeris-app/scripts/browser-toolbar-icon-cases.mjs';
import { checkToolbarIconPixels } from '../crates/iyeris-app/scripts/check-toolbar-icon-pixels.mjs';
import archiveCases, {
  archiveFailureModes,
} from '../crates/iyeris-app/scripts/browser-archive-cases.mjs';
import archivePreviewCases from '../crates/iyeris-app/scripts/browser-archive-preview-cases.mjs';
import previewFollowSelectionCases, {
  previewFollowSelectionFailureModes,
} from '../crates/iyeris-app/scripts/browser-preview-follow-selection-cases.mjs';
import previewLayoutCases, {
  previewLayoutFailureModes,
} from '../crates/iyeris-app/scripts/browser-preview-layout-cases.mjs';
import quicklookCases, {
  quicklookFailureModes,
} from '../crates/iyeris-app/scripts/browser-quicklook-cases.mjs';
import pdfCases, { pdfFailureModes } from '../crates/iyeris-app/scripts/browser-pdf-cases.mjs';
import mediaPreviewCases, {
  mediaPreviewFailureModes,
} from '../crates/iyeris-app/scripts/browser-media-preview-cases.mjs';
import hoverCardCases, {
  hoverCardFailureModes,
} from '../crates/iyeris-app/scripts/browser-hover-card-cases.mjs';
import themeEditorCases, {
  themeEditorFailureModes,
} from '../crates/iyeris-app/scripts/browser-theme-editor-cases.mjs';
import folderIconCases, {
  folderIconFailureModes,
} from '../crates/iyeris-app/scripts/browser-folder-icon-cases.mjs';
import { checkFolderIconPixels } from '../crates/iyeris-app/scripts/check-folder-icon-pixels.mjs';
import filePreferencesCases, {
  filePreferencesFailureModes,
} from '../crates/iyeris-app/scripts/browser-file-preferences-cases.mjs';
import { checkFilePreferencesPixels } from '../crates/iyeris-app/scripts/check-file-preferences-pixels.mjs';
import settingsControlsCases from '../crates/iyeris-app/scripts/browser-settings-controls-cases.mjs';
import systemActionsCases from '../crates/iyeris-app/scripts/browser-system-actions-cases.mjs';
import displayPreferencesCases from '../crates/iyeris-app/scripts/browser-display-preferences-cases.mjs';
import viewPreferencesCases from '../crates/iyeris-app/scripts/browser-view-preferences-cases.mjs';
import treeSpacingCases from '../crates/iyeris-app/scripts/browser-tree-spacing-cases.mjs';
import fileDropCases from '../crates/iyeris-app/scripts/browser-file-drop-cases.mjs';
import searchFilterCases, {
  searchFilterFailureModes,
} from '../crates/iyeris-app/scripts/browser-search-filter-cases.mjs';
import savedHistoryCases, {
  savedSearchHistoryFailureModes,
} from '../crates/iyeris-app/scripts/browser-search-saved-history-cases.mjs';
import shortcutEditorCases from '../crates/iyeris-app/scripts/browser-shortcut-editor-cases.mjs';
import tabMenuCases from '../crates/iyeris-app/scripts/browser-tab-menu-cases.mjs';
import tabScrollCases from '../crates/iyeris-app/scripts/browser-tab-scroll-cases.mjs';
import tabPreferenceCases from '../crates/iyeris-app/scripts/browser-tabs-preference-cases.mjs';
import dualPaneCases from '../crates/iyeris-app/scripts/browser-dual-pane-cases.mjs';
import operationQueueCases from '../crates/iyeris-app/scripts/browser-operation-queue-cases.mjs';
import deletionCases from '../crates/iyeris-app/scripts/browser-deletion-cases.mjs';
import fileMenuCases from '../crates/iyeris-app/scripts/browser-file-menu-cases.mjs';
import fileConflictBehaviorCases, {
  fileConflictBehaviorFailureModes,
} from '../crates/iyeris-app/scripts/browser-file-conflict-behavior-cases.mjs';
import tourSettingsCases from '../crates/iyeris-app/scripts/browser-tour-settings-cases.mjs';
import desktopMenuCases from '../crates/iyeris-app/scripts/browser-desktop-menu-cases.mjs';
import createDefaultCases from '../crates/iyeris-app/scripts/browser-create-default-cases.mjs';
import permissionEditCases from '../crates/iyeris-app/scripts/browser-permission-edit-cases.mjs';
import v3ReferenceCases from '../crates/iyeris-app/scripts/browser-v3-reference-cases.mjs';
import {
  indexerCases,
  indexerFailureModes,
} from '../crates/iyeris-app/scripts/browser-indexer-cases.mjs';
import duplicateFinderCases, {
  duplicateFinderFailureModes,
} from '../crates/iyeris-app/scripts/browser-duplicate-finder-cases.mjs';
import {
  decodeRgbaPng,
  rgbaPixelAt,
} from '../crates/iyeris-app/scripts/preview-fixture-images.mjs';
import { checkSyntaxColorEvidence } from './syntax-color-evidence.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

// Scripts may name files inside the case's fixture root (file dialog answers, for example) as
// `<fixture-root>/...`. Such a script is copied into the fixture root with the placeholder
// expanded; other scripts are used in place.
function expandScriptFixtureRoot(scriptPath, fixtureRoot) {
  let text;
  try {
    text = fs.readFileSync(scriptPath, 'utf8');
  } catch {
    return scriptPath;
  }
  if (!text.includes('<fixture-root>')) return scriptPath;
  const expandedDir = path.join(fixtureRoot, 'expanded-scripts');
  fs.mkdirSync(expandedDir, { recursive: true });
  const expandedPath = path.join(expandedDir, path.basename(scriptPath));
  fs.writeFileSync(
    expandedPath,
    text.replaceAll('<fixture-root>', JSON.stringify(fixtureRoot).slice(1, -1))
  );
  return expandedPath;
}
const booleanOptions = new Set([
  '--only-home',
  '--only-shell-regressions',
  '--only-batch-rename',
  '--only-column-view',
  '--only-shortcut-editor',
  '--only-dual-pane',
  '--only-delete',
  '--only-file-menu',
  '--only-desktop-menu',
  '--pre-feature-red',
]);

function parseArguments(args) {
  const flags = new Set();
  let scenario = null;
  let appBinary = null;
  let help = false;
  for (let index = 0; index < args.length; index += 1) {
    const argument = args[index];
    if (argument === '--help' || argument === '-h') {
      help = true;
      continue;
    }
    if (booleanOptions.has(argument)) {
      if (flags.has(argument)) return { error: `repeated option ${argument}` };
      flags.add(argument);
      continue;
    }
    if (argument === '--scenario' || argument.startsWith('--scenario=')) {
      if (scenario !== null) return { error: 'repeated option --scenario' };
      const value =
        argument === '--scenario' ? args[++index] : argument.slice('--scenario='.length);
      if (typeof value !== 'string' || value.length === 0 || value.startsWith('--')) {
        return { error: '--scenario requires a non-empty filter value' };
      }
      scenario = value;
      continue;
    }
    if (argument === '--app-binary' || argument.startsWith('--app-binary=')) {
      if (appBinary !== null) return { error: 'repeated option --app-binary' };
      const value =
        argument === '--app-binary' ? args[++index] : argument.slice('--app-binary='.length);
      if (typeof value !== 'string' || value.length === 0 || value.startsWith('--')) {
        return { error: '--app-binary requires a non-empty executable path' };
      }
      appBinary = value;
      continue;
    }
    return { error: `unknown option ${argument}` };
  }
  return { flags, scenario, appBinary, help };
}

const parsedArguments = parseArguments(process.argv.slice(2));
const onlyHomeRun = parsedArguments.flags?.has('--only-home') ?? false;
const onlyShellRegressionsRun = parsedArguments.flags?.has('--only-shell-regressions') ?? false;
const onlyBatchRenameRun = parsedArguments.flags?.has('--only-batch-rename') ?? false;
const onlyColumnViewRun = parsedArguments.flags?.has('--only-column-view') ?? false;
const onlyShortcutEditorRun = parsedArguments.flags?.has('--only-shortcut-editor') ?? false;
const onlyDualPaneRun = parsedArguments.flags?.has('--only-dual-pane') ?? false;
const onlyDeleteRun = parsedArguments.flags?.has('--only-delete') ?? false;
const onlyFileMenuRun = parsedArguments.flags?.has('--only-file-menu') ?? false;
const onlyDesktopMenuRun = parsedArguments.flags?.has('--only-desktop-menu') ?? false;
const scenarioFilter = parsedArguments.scenario;
const appBinaryArgument =
  parsedArguments.appBinary === null ? null : `--app-binary=${parsedArguments.appBinary}`;
const preFeatureRedRun = parsedArguments.flags?.has('--pre-feature-red') ?? false;
const argumentError = parsedArguments.error ?? null;
const shouldRun = !argumentError && !parsedArguments.help;
if (parsedArguments.help) {
  process.stdout.write(
    'Usage: node scripts/check-app-headless.mjs [--only-home|--only-shell-regressions|--only-batch-rename|--only-column-view|--only-shortcut-editor|--only-dual-pane|--only-delete|--only-file-menu|--only-desktop-menu] [--scenario FILTER] [--app-binary PATH] [--pre-feature-red]\nNo arguments runs the full headless verification suite.\n'
  );
} else if (argumentError) {
  process.stderr.write(
    `Invalid arguments: ${argumentError}\nUsage: node scripts/check-app-headless.mjs [--scenario FILTER] [--app-binary PATH] [focused-run flags]\n`
  );
  process.exitCode = 2;
}
const requestedScenarioFilter =
  scenarioFilter ??
  (onlyBatchRenameRun
    ? 'batch-rename-mode-'
    : onlyColumnViewRun
      ? 'browser-column-view-'
      : onlyShortcutEditorRun
        ? 'browser-shortcut-editor-'
        : onlyDualPaneRun
          ? 'browser-dual-pane-'
          : onlyDeleteRun
            ? 'browser-delete-'
            : onlyFileMenuRun
              ? 'browser-file-menu-'
              : onlyDesktopMenuRun
                ? 'browser-desktop-menu-'
                : null);
const onlyScenarioRun = requestedScenarioFilter !== null;
const scenarioSlug = requestedScenarioFilter?.replace(/[^A-Za-z0-9._-]/g, '-') ?? '';
const focusedRunName = onlyHomeRun
  ? 'home-only'
  : onlyShellRegressionsRun
    ? 'shell-regressions-only'
    : onlyBatchRenameRun
      ? 'batch-rename-only'
      : onlyColumnViewRun
        ? 'column-view-only'
        : onlyShortcutEditorRun
          ? 'shortcut-editor-only'
          : onlyDualPaneRun
            ? 'dual-pane-only'
            : onlyDeleteRun
              ? 'delete-only'
              : onlyFileMenuRun
                ? 'file-menu-only'
                : onlyDesktopMenuRun
                  ? 'desktop-menu-only'
                  : onlyScenarioRun
                    ? scenarioSlug
                    : null;

// Written before the code, per AGENTS.md. Each entry is one way the check can fail.
const FAILURE_MODES = [
  '1. Build or render fails: cargo build, or a --snap or --tree run exits non-zero or times out.',
  '2. Empty or missing PNG: absent, zero bytes, or no PNG signature. Stale output is removed first.',
  '3. Tree missing expected entries: folder-000000, file-000001.txt, folder-050000 or tile-0/7.',
  '4. Rows duplicated at a scroll offset: two mounted row or tile keys are equal.',
  '5. Wrong entry selected: selected keys are not exactly the scene expected key.',
  '6. Grid shows zero or one column at 960 px: no tile shares a row with tile-0.',
  '7. No virtualization: a scene mounts 200 or more of the 100,000 entries.',
  '8. App needs a display or GPU: the failing run stderr names a display or adapter.',
  '9. Input not delivered: a click, arrow press or toggle tap leaves the starting selection or view; browser scripts let listing settle and keep pointer taps outside Rune’s default 80 ms press.',
  '10. Wrong entry after a click or arrow: not file-000003.txt (click-row) or file-000002.txt (arrow-down).',
  '11. Toggle not switching views: mode-grid is not checked, list rows remain, or under two tiles mount.',
  '12. Script rejected: missing or invalid JSON, Rune refuses an event, or the run does not finish.',
  '13. Elevated helper not intercepted: --iyeris-elevated-transfer bogus-op exits 0 or another non-1 code, or stderr is empty.',
  '14. Browser fixture touches a user profile or reads real desktop folders: process HOME stays unchanged and fixture locations stay under the explicit root.',
  '15. Browser ignores v4 settings or async listing: the configured Documents folder is not shown in list mode, or hidden.txt is visible while hidden files are off.',
  '16. Browser chrome or status is missing: address, navigation, common-location sidebar, view controls or status bar has no keyed element.',
  '17. Folder open or navigation history fails: the double-click does not show the nested fixture file, or Back/Forward/Up leave the wrong directory.',
  '18. Browser keyboard selection is wrong: two Down keys do not select the second visible entry.',
  '19. Hidden and grid controls fail: toggling hidden does not show the hidden fixture, or Grid does not mount its real entries as grid cells.',
  '20. Editable address navigation fails: entering a fixture path and submitting does not load that directory.',
  '21. Directory failure is invisible: submitting a nonexistent path produces no keyed error state.',
  '22. Grid role is unrecognized: Rune serializes a file tile as a generic group instead of grid-cell.',
  '23. Fixture setup destroys or follows unrelated data: it deletes an existing path or traverses a symlink.',
  '24. A custom CARGO_TARGET_DIR is ignored: the harness runs the wrong binary or writes evidence to the default target.',
  '25. Unique fixture paths make evidence nondeterministic: tree JSON and the summary vary between runs.',
  '26. A long fixture path pushes toolbar actions out of view: every navigation and view button must remain inside the toolbar and window bounds.',
  '27. File actions fail or outlive their captured paths: open/create/rename/cut/copy/paste report visible completion and do not refresh a different folder.',
  '28. Duplicate file actions run concurrently: submitting twice starts duplicate mutations instead of keeping one action pending.',
  '29. File-action fixture does not preserve actual bytes through copy, move, undo or redo.',
  '30. A copy conflict overwrites before explicit choice or gives no actionable conflict status.',
  '31. Recovery review changes staged data or acknowledges records without explicit completion.',
  '32. Recovery review hides kind/status/paths, auto-completes a record, or removes staged bytes while reviewing another record.',
  '33. Two tabs share address or navigation history: each tab button reports its own path and Back/Forward restore that tab path.',
  '34. Tabs share selection: switching away and back changes the selected file or active tab unexpectedly.',
  '35. Tab creation, close or switch reuses a stable id, activates the wrong neighbor, or closes the final tab.',
  '36. A late directory listing from another tab replaces the active tab contents.',
  '37. Primary-modifier tab shortcuts do not create/close tabs or Ctrl+Tab does not switch tabs.',
  '38. Built-in theme settings are ignored or map to the wrong shared CSS palette.',
  '39. Choosing a theme does not persist theme and system-theme preference in the fixture profile.',
  '40. Per-tab history or selection is not serialized with the active tab id and stable tab ids.',
  '41. System appearance selection does not restore system-following mode or show the resolved system palette.',
  '42. Duplicate tab-18446744073709551615 makes startup loop forever, a replacement steals another saved ID, or repaired IDs fail to persist after adding a tab.',
  '43. Sidebar folders load eagerly, fail to collapse, or show children from an older/out-of-order listing.',
  '44. Expanding a sidebar folder does not use real directory contents, report unreadable paths, or navigate through a loaded child.',
  '45. File rows ignore secondary click or the Menu key, or the context menu selects a different item than the one invoked.',
  '46. Context actions are missing, shown for the wrong item type, or do not use existing Open/Rename/Copy/Cut/New Folder/Paste behavior.',
  '47. Context Copy/New Folder/Paste does not change fixture files with the expected bytes and destination.',
  '48. The Menu key or Shift+F10 cannot open actions for a keyboard-selected file item.',
  '49. The lazy tree or context menu is missing its accessible tree, treeitem, menu or menuitem roles.',
  '50. Ctrl/Cmd+F or the Find control does not open a focused filename search scoped to the current folder.',
  '51. Recursive search misses nested names, ignores the hidden-file setting, or reports absolute rather than relative parent and file kind.',
  '52. Search results cannot activate a matching folder or file through the browser shell.',
  '53. Search loading, empty, and core error states are indistinguishable or missing from accessibility output.',
  '54. Clearing or closing search leaves stale results visible or the search surface stuck open.',
  '55. A late or cancelled search completion survives a path or tab switch and obscures or replaces the normal directory listing.',
  '56. Archive actions capture the wrong selected file or folder, accept a non-ZIP destination, or create output outside the selected item’s parent.',
  '57. ZIP creation overwrites an existing file after a check-then-write race or changes the existing file’s bytes.',
  '58. Archive listing shows fabricated or stale entries instead of reading the newly created ZIP bytes.',
  '59. Extraction writes into an existing destination, follows an unsafe archive path, or fails to preserve extracted file contents.',
  '60. A late archive job replaces the panel for another tab/path, or closing/cancelling the panel leaves an operation published as current.',
  '61. Archive creation, listing, extraction, cancellation, or destination refusal has no visible accessible status.',
  '62. Progress from an unrelated operation or a previous transfer updates the active copy/move status.',
  '63. A copy or move receives no visible progress from the matching core operation ID.',
  '64. Cancel is missing during an active transfer or cancels a different operation ID.',
  '65. Cancellation reports success, loses the clipboard, or leaves partially published copy bytes.',
  '66. A cancelled transfer completion or progress update survives after another action becomes active.',
  '67. Properties is absent from file or folder context actions, or opens for an item other than the selected path.',
  '68. The properties panel omits the captured item path, kind, size, dates, owner, or permissions.',
  '69. SHA-256 is missing, calculated for the wrong path, or differs from the selected fixture file bytes.',
  '70. Properties or checksum results survive panel close, path navigation, or a tab switch.',
  '71. Code-signature inspection hides an unsupported-platform state or replaces valid file properties on inspection error.',
  '72. Platform-primary pointer toggling selects the wrong list items or changes the stable primary unexpectedly.',
  '73. Shift-click or Shift+Arrow does not select the inclusive range from its stable anchor in list and grid views.',
  '74. Primary+A does not select all visible items or leaks selection to hidden entries.',
  '75. Copy or Cut captures only the primary path, loses captured paths during navigation, or changes real fixture bytes.',
  '76. Per-tab selected paths are lost, shared across tabs, or serialized in a form the next launch cannot restore.',
  '77. Bookmark toggling or removal is not persisted, or an invalid/missing bookmark prevents safe removal.',
  '78. Bookmark or recent selection follows an invalid path, or a recent-file entry launches its host app instead of navigating to its parent.',
  '79. Failed/non-file opens enter recents, successful opens are not deduplicated and capped, or showRecentFiles is ignored.',
  '80. A watcher refreshes a stale tab/path, loses selection, or misses an external file write; the fixture waits for watcher-ready and writes only under its validated root.',
  '81. Duplicate finder groups by size alone, mutates scanned files, ignores scope/cancellation, publishes stale results, or navigates to the wrong parent.',
  '82. Preview reads an unsupported file, renders Markdown links, exceeds its byte limit, changes source bytes, or shows a completion after selection/tab/path changed.',
  '83. Settings controls fail to reorder or update the listing/sidebar, are not persisted in v4, overwrite unrelated fields, alter v3 settings, or place files before folders.',
  '84. A supported keyboard action ignores the loaded v4 shortcut, applies an obsolete binding after override, or performs a different browser action.',
  '85. Invalid or duplicate shortcut chords crash or resolve differently across runs instead of following the fixed action priority.',
  '86. A shortcut steals text-edit input, so focused address text or selected browser items change unexpectedly.',
  '87. Alt navigation fallback overrides an explicit user binding, or platform-default navigation/tab chords stop working.',
  '88. The command palette shortcut or control does not open an accessible command list, or name filtering leaves unrelated actions visible.',
  '89. Enter fails to invoke a filtered connected command, Escape leaves the palette open, or the palette exposes an unimplemented action.',
  '90. The New File shortcut fails to create the requested file, refreshes the wrong directory, or overwrites an existing destination.',
  '91. Restoring a closed tab loses its captured path, history, selection, or stable ID, or the in-session closed-tab history grows without a bound.',
  '92. A compact window clips toolbar actions, leaves the address field unusable, or cannot reveal, activate, and dismiss overflow actions; size-matched Rune trees and PNGs expose the failure.',
  '93. Switching search mode loses the query, publishes results from the old mode, or omits matching text. Content scans must respect the current directory, hidden-file setting, and protected paths.',
  '94. Regex mode is ignored for names or contents, or an invalid pattern hides the error and prevents a subsequent literal search.',
  '95. The new shell chrome clips navigation or file actions, leaves path breadcrumbs inert, or does not match the Home/list/grid/inspector captures at 800×500 and 1200×800.',
  '96. Sidebar or inspector resize/collapse controls do not update their panel bounds, or narrow-window controls cannot be focused and used to restore the panel.',
  '97. Large text clips rows or toolbar controls, high contrast is not applied, or reduced-motion preference is ignored by shell chrome.',
  '98. Home-only controls operate on the synthetic URI, or stale Home loads replace a later physical-folder route.',
  '99. Home customization settings or the Home route fail to survive a fresh app launch while legacy v3 files remain unchanged.',
  '100. Opening an action from the overflow loses keyboard focus before text entry, or typed input is dropped from the newly shown action field.',
  '101. Batch literal or regex replacement produces the wrong preview/name, or an invalid regex is accepted without blocking apply.',
  '102. Batch sequential numbering ignores its starting value or extension; extension changes corrupt file stems or fail to rename selected folders.',
  '103. Re-previewing a batch rename discards manual row edits, accepts invalid/duplicate/colliding names, or partially changes the fixture.',
  '104. Batch apply or undo changes file bytes or fails to restore renamed file and folder paths.',
  '105. A dual pane is missing, shares the left listing, clips controls, or ignores the requested 800x500 / 1200x800 viewport.',
  '106. The right pane path is not a real fixture directory, or its listing contains stale or wrong entries.',
  '107. Navigating the right pane changes the left path/history, or the left pane cannot navigate independently.',
  '108. Selecting in one pane clears or changes the other pane selection, and selecting right does not persist activePane=right.',
  '109. A late right-pane listing replaces the latest path contents after rapid navigation.',
  '110. Restart loses dualPaneEnabled, activePane, or dualPanePath, or the restored path does not render its listing.',
  '111. Copy in either direction writes the wrong destination/bytes, modifies its source, or fails to refresh the destination pane.',
  '112. Move in either direction leaves source bytes behind, loses bytes, or leaves a duplicate at the old path.',
  '113. Pane-to-pane transfer overwrites or mutates the unrelated in-app clipboard, or clears it before a subsequent Paste.',
  '114. A same-directory transfer is submitted or changes source bytes instead of returning as a visible no-op.',
  '115. A disabled dual pane exposes transfer actions or mutates files when the actions are unavailable.',
  '116. A collision changes destination bytes before an explicit choice, omits the conflict prompt, or Cancel still mutates either file.',
  '117. An in-flight transfer cannot be cancelled, reports the wrong operation, publishes partial destination bytes, or loses sources.',
  '118. Undo fails to restore the original source/destination bytes after a pane move.',
  '119. Any fixture reads or mutates outside its private root, touches the host clipboard, or leaves ambiguous evidence.',
  '120. Trash confirmation ignores confirmFileOperations, Cancel/Escape mutates paths, or focus is not restored.',
  '121. Permanent Delete skips mandatory confirmation or leaves bytes in the private fixture Trash.',
  '122. Fixture deletion reaches the host Trash or elevated helper instead of the private fixture-only backend.',
  '123. Multi-item deletion changes bytes, reports a false success, or loses partial failure details and retry paths.',
  '124. Declining or retrying the fixture-only fallback changes unapproved paths or skips explicit consent.',
  '125. Delete uses another pane’s selection, or one pane’s deletion changes the other pane’s selected bytes.',
  '126. Delete key, context menu or command palette bypasses the shared confirmation and execution path.',
  '127. Deleting a symlink changes its target bytes instead of unlinking only the selected symlink.',
  '128. Empty selection enables Delete or mutates the fixture tree.',
  '129. Delete prompt, buttons, outcomes, retry action or initial Cancel focus are inaccessible in Rune’s tree.',
  '130. Fallback consent or Retry failed deletes replacement bytes from a path whose file identity changed while waiting.',
  '131. The fixture replacement marker is missing/repeated, arrives after the next input, or permits a mutation outside the private fixture root.',
  '132. At 800x500 or 1200x800, permanent confirmation clips or shrinks Cancel/Confirm below usable bounds.',
  '133. The command palette exposes a noncanonical Trash ID instead of the compatible `delete` command.',
  '134. Duplicate overwrites a sibling, reuses a name, changes bytes, or fails to undo and redo.',
  '135. Duplicating a folder loses nested bytes; duplicating or linking a symlink follows its target.',
  '136. Copy Path captures the wrong selected path, touches the host clipboard in a fixture, or replaces the separate in-app file clipboard.',
  '137. Create Symbolic Link makes a copied file/folder instead of a link or points at the wrong path.',
  '138. An action from the right pane uses the left pane selection, stale path, or wrong target.',
  '139. The destination picker selects another folder, hides the source pane, or confirms with no target.',
  '140. Cancel, Escape, or clearing the target mutates files or records an unused recent destination.',
  '141. Move To/Copy To writes the wrong bytes/path, loses undo, or replaces a destination before choice.',
  '142. Conflict Cancel mutates either path; Keep Both overwrites the existing item or loses source bytes.',
  '143. A successful destination is not recorded or the subsequent menu reuses the wrong destination.',
  '144. Picker controls clip or become unreachable at 800x500 or 1200x800.',
  '145. Any fixture touches the host clipboard or reads/writes outside its private root.',
  '146. A multibyte filename near the component limit is split mid-codepoint or cannot fit the symbolic-link suffix while retaining the extension safely.',
  '147. A desktop-menu action uses the other pane’s selection or the selected item instead of the clicked target.',
  '148. Terminal receives the wrong clicked directory or empty-pane background path.',
  '149. Open With shows loading forever, hides its error/empty state, or publishes a stale async result.',
  '150. Open With launches a different app id or target than the clicked file.',
  '151. Show Package Contents launches an app bundle instead of navigating into the captured bundle path.',
  '152. Ordinary Open on a bundle navigates into Contents or starts a real host app during a fixture run.',
  '153. Share omits the clicked target/platform failure, or a fixture opens a real file-manager/share surface.',
  '154. Desktop-menu fixture mutates the isolated tree or leaves no repeatable action and receipt artifact.',
  '155. Markdown opens as source without an explicit mode switch, or source mode is unavailable after rendering.',
  '156. Heading, emphasis, strong text, lists, block quotes, inline code, or fenced code is flattened, omitted, or nested incorrectly.',
  '157. A rendered Markdown link becomes an external action, loses its destination label, or fetches a remote resource.',
  '158. A remote Markdown image is fetched or opened instead of remaining a noninteractive alt-text placeholder.',
  '159. Markdown source mode changes original bytes, omits the source sentinel, or hides the existing truncation/unsupported state.',
  '160. Markdown preview or mode switching changes fixture files or publishes content after selection, tab, path, or dismissal changed.',
  '161. Image preview draws no decoded pixels, draws the wrong quadrants/colors, or reports metadata without rendering the bitmap.',
  '162. Image natural dimensions are wrong, or fitted bitmap bounds lose the source aspect ratio at 800x600 or 1200x800.',
  '163. A malformed image crashes, hangs, or appears successfully decoded instead of showing an accessible error.',
  '164. An oversized image allocates or decodes beyond the preview limits, crashes, or appears successful instead of showing an accessible refusal.',
  '165. A stale image read survives selection/path/tab switch, refresh replacement, or preview dismissal.',
  '166. A watcher replacement fails to refresh image dimensions/pixels, or a stale pre-refresh bitmap remains visible.',
  '167. Markdown/image fixture setup follows symlinks, modifies unrelated fixture files, or reads/writes outside the isolated root.',
  '168. New preview E2E reports only that a screenshot exists without asserting the expected rendered content or image pixel values.',
  '169. Shell zoom changes its percentage label without scaling measured Rune geometry and captured pixels against the same viewport baseline.',
  '170. Zoom controls or shortcuts miss the 10% steps, 50%-200% bounds, or 100% reset; popup visibility and two-second expiry are wrong.',
  '171. Zoomed pointer coordinates select the wrong item, keyboard focus/selection drifts, or text-editor keystrokes trigger browser commands.',
  '172. Resize at non-100% resets zoom, keeps stale bounds, or clips controls at the new viewport.',
  '173. Toggle Sidebar is one-way, missing from the palette, loses selection/focus, or fails on Home.',
  '174. A persisted shortcut override is ignored or the replaced default chord still fires.',
  '175. Zoom or sidebar presentation state is persisted into the profile, changes legacy v3 settings, mutates fixture files, or escapes the private fixture.',
  '176. Scroll deltas at zoom miss the current viewport, or existing large-text settings are dropped or double-applied.',
  '177. A global index root resolves outside the temporary fixture, follows a fixture symlink to a host path, or reads host HOME/default-volume roots.',
  '178. The fixture index is stored outside its private profile, reuses another run’s cache, or retains a stale result after indexing is disabled.',
  '179. Global name search misses an allowed root outside the current folder, while local name search leaks into another allowed root.',
  '180. A global result shows the wrong parent path, opens the wrong folder, or cannot navigate back to that result’s parent.',
  '181. Global Contents ignores its preference, scans only the current folder, or returns hidden content while hidden files are off.',
  '182. Disabling the indexer appears as an empty result or stale match instead of the core `Indexer is disabled` error.',
  '183. A slow earlier global query publishes after a later query has replaced it.',
  '184. Home Find, the default/remapped Global Search shortcut, or the command palette opens local search, misses focus, or searches the wrong roots.',
  '185. The global scope and Contents controls clip, overlap, or become unreachable in a narrow window.',
  '186. Clearing a global query leaves focus on Clear, so replacement text is sent to the wrong control or discarded.',
  '187. Switching between two list tabs loses or shares their offsets, or the active native scroll geometry does not match the visible row bounds.',
  '188. Grid and list use different Rune viewport keys but fail to preserve the v3 per-tab scroll scalar across a view toggle or resize.',
  '189. Navigation, opening a new tab, or restoring a closed tab keeps an unrelated directory/tab offset instead of the expected reset position.',
  '190. A delayed listing or same-path watcher refresh replaces the active rows or resets the scrolled viewport.',
  '191. Native scroll offsets are not written to the isolated fixture profile or are missing after a fresh process launch.',
  '192. A saved selection overrides its tab scroll position, or a saved out-of-range offset is not clamped to the current content maximum.',
  '193. Home section scroll is shared across tabs or restored before asynchronous Home content finishes loading.',
  '194. Distinct Rune windows accidentally share in-memory scroll offsets for tabs that have the same stable id.',
  ...searchFilterFailureModes.map((failure, index) => `${195 + index}. ${failure}`),
  ...savedSearchHistoryFailureModes.map(
    (failure, index) => `${195 + searchFilterFailureModes.length + index}. ${failure}`
  ),
  ...indexerFailureModes.map(
    (failure, index) =>
      `${195 + searchFilterFailureModes.length + savedSearchHistoryFailureModes.length + index}. ${failure}`
  ),
  ...duplicateFinderFailureModes.map(
    (failure, index) =>
      `${195 + searchFilterFailureModes.length + savedSearchHistoryFailureModes.length + indexerFailureModes.length + index}. ${failure}`
  ),
  ...archiveFailureModes.map(
    (failure, index) =>
      `${195 + searchFilterFailureModes.length + savedSearchHistoryFailureModes.length + indexerFailureModes.length + duplicateFinderFailureModes.length + index}. ${failure}`
  ),
  ...utilityDashboardFailureModes.map(
    (failure, index) =>
      `${195 + searchFilterFailureModes.length + savedSearchHistoryFailureModes.length + indexerFailureModes.length + duplicateFinderFailureModes.length + archiveFailureModes.length + index}. ${failure}`
  ),
  'Archive Preview 1. A recognized archive cannot be opened from the normal file list or its loading state is missing from accessibility output.',
  'Archive Preview 2. The archive summary reports the wrong archive size, format, or total entry count.',
  'Archive Preview 3. File and folder names, relative paths, or declared uncompressed sizes differ from the archive directory records.',
  'Archive Preview 4. An empty archive shows stale rows or has no explicit empty-list state.',
  'Archive Preview 5. More than 100 entries are all mounted, truncated without a remainder count, or summarized with the wrong remainder.',
  'Archive Preview 6. Corrupt or protected archives appear successful, hide a bounded error, or leave stale entries visible.',
  'Archive Preview 7. A recognized unsupported format invokes a reader or is not identified as unavailable; compound .tar.gz/.tgz suffixes route incorrectly.',
  'Archive Preview 8. Changing selection, switching tabs/paths, or dismissing Preview lets an earlier archive result replace the current surface.',
  'Archive Preview 9. Opening or closing Preview changes source archive bytes or creates/changes an extraction destination.',
  'Archive Preview 10. Narrow-window keyboard access cannot open, navigate, or dismiss archive Preview without clipped or unreachable controls.',
  'Archive Preview 11. A same-path watcher replacement leaves stale archive rows/summary or publishes the prior archive after refresh.',
  ...previewFollowSelectionFailureModes.map(
    (failure, index) => `Preview follow selection ${index + 1}. ${failure}`
  ),
  'Preview follow selection fixture generation uses the platform primary modifier and holds/releases it around the second selection click.',
  ...fileConflictBehaviorFailureModes.map(
    (failure, index) => `File Conflict Behavior ${index + 1}. ${failure}`
  ),
  ...homeSidebarCustomizationFailureModes.map(
    (failure, index) => `Home and Sidebar Customization ${index + 1}. ${failure}`
  ),
  'File Drop 1. Rune drag_files/drop_files events do not reach the intended folder row or pane background, or mutate a path outside the allocated fixture root.',
  'File Drop 2. Copy or move reports success while source/destination bytes, nested folder contents, or unrelated sibling bytes are wrong.',
  'File Drop 3. Undo fails to restore the exact source and destination bytes after a completed drag transfer.',
  'File Drop 4. An invalid, disabled, same-directory, or protected target accepts the drop, changes bytes, or leaves no accessible rejection state.',
  'File Drop 5. A name conflict replaces existing bytes before an explicit choice, or declining the conflict changes either source or destination.',
  'File Drop 6. Drag hover does not spring-load a folder, leaving the folder exits or fails to cancel the delay, or dropping after exit navigates/mutates stale state.',
  'File Drop 7. A non-selected row is offered during outbound drag, selected multi-drag omits/duplicates paths, or trace/tree metadata names a different source.',
  'File Drop 8. Drag-source and drop traces omit expected Rune native markers, or test instrumentation reads/writes host clipboard or live user paths.',
  'File Drop 9. A right-pane directory row or background drop resolves against the left pane, or changes the left-pane sentinel while transferring fixture bytes.',
  'File Drop 10. A grid child drop falls through to the background or uses a stale item path instead of the targeted directory.',
  'File Drop 11. A Column View child drop routes to the wrong column or misses the targeted directory while preserving the source and destination bytes.',
  'Operation Queue 1. Overlapping normal file actions share an identity, lose their captured sources/destinations, or dispatch out of FIFO order.',
  'Operation Queue 2. Per-row cancellation targets another request, lets a cancelled request mutate files, or cancels active work from a queued row action.',
  'Operation Queue 3. Retry targets the wrong failed row, uses changed source identity, or succeeds without explicit user input.',
  'Operation Queue 4. Fast success reveals a noisy panel, successful rows expire too early/late, or queue expiry cannot be observed after a deterministic barrier.',
  'Operation Queue 5. Failure is hidden or lacks accessible details/retry, and collapse state is inaccessible or fails to persist through restart.',
  'Operation Queue 6. Navigation lets stale completion alter the active listing, fixture bytes, undo history, or recovery journal.',
  'Operation Queue 7. Fixture mutation escapes its private root, changes source identity/bytes, or omits the repeatable marker and filesystem artifact.',
  ...quicklookFailureModes.map((failure, index) => `Quick Look ${index + 1}. ${failure}`),
  ...pdfFailureModes.map((failure, index) => `PDF ${index + 1}. ${failure}`),
  ...mediaPreviewFailureModes.map((failure, index) => `Media Preview ${index + 1}. ${failure}`),
  ...previewLayoutFailureModes.map((failure, index) => `Preview Layout ${index + 1}. ${failure}`),
  ...hoverCardFailureModes.map((failure, index) => `Hover Card ${index + 1}. ${failure}`),
  ...themeEditorFailureModes.map((failure, index) => `Theme Editor ${index + 1}. ${failure}`),
  ...filePreferencesFailureModes.map(
    (failure, index) => `File Preferences ${index + 1}. ${failure}`
  ),
  ...browserSidebarQuickAccessFailureModes.map(
    (failure, index) => `Sidebar Quick Access ${index + 1}. ${failure}`
  ),
];
const runTimeoutMs = 120_000;
const helperTimeoutMs = 20_000;
const buildTimeoutMs = process.platform === 'win32' ? 1_200_000 : 600_000;
const maxMountedItems = 200;
const maxOutputBytes = 8 * 1024 * 1024;
const pngSignature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const itemRoles = new Set(['row', 'grid-cell']);
const displayErrorPattern = /display|wayland|x11|adapter|gpu|surface/i;
const metalBackendUnavailablePattern = /Rune's Metal backend needs a Metal device/;
const sensitiveFixtureValues = new Set();

function resolveCargoTargetDirectory() {
  const metadata = spawnSync('cargo', ['metadata', '--locked', '--no-deps', '--format-version=1'], {
    cwd: root,
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout: 20_000,
    maxBuffer: maxOutputBytes,
  });
  if (!metadata.error && metadata.status === 0) {
    try {
      const targetDirectory = JSON.parse(metadata.stdout).target_directory;
      if (typeof targetDirectory === 'string' && targetDirectory.length > 0) {
        return path.resolve(targetDirectory);
      }
    } catch {
      // Keep the standard Cargo target path fallback so the normal build can report the error.
    }
  }
  return process.env.CARGO_TARGET_DIR
    ? path.resolve(root, process.env.CARGO_TARGET_DIR)
    : path.join(root, 'target');
}

const cargoTargetDirectory = shouldRun ? resolveCargoTargetDirectory() : path.join(root, 'target');
const e2eRoot = path.join(cargoTargetDirectory, 'e2e');
const phaseOutputSuffix = preFeatureRedRun ? '-prefeature-red' : '';
const runOutputName = focusedRunName
  ? `app-${focusedRunName}${phaseOutputSuffix}`
  : `app${phaseOutputSuffix}`;
const artifactName = focusedRunName
  ? `app-${focusedRunName}${phaseOutputSuffix}-artifact.json`
  : `app${phaseOutputSuffix}-artifact.json`;
const outDir = path.join(e2eRoot, runOutputName);
const artifactPath = path.join(e2eRoot, artifactName);
let appBinaryPath = null;

const scenes = [
  {
    name: 'list',
    present: ['folder-000000', 'file-000001.txt'],
    absent: [],
    selected: ['folder-000000'],
  },
  {
    name: 'list-scrolled',
    present: ['folder-050000'],
    absent: ['file-000001.txt'],
    selected: ['folder-050000'],
  },
  { name: 'grid', present: ['tile-0'], absent: [], gridRow: true },
  { name: 'grid-selected', present: ['tile-7'], absent: [], selected: ['tile-7'] },
];

// Each script runs from the `list` scene. Its `end` mark sits at 0.5 s and the tree is taken
// at mark:end+0.5, so every input has landed before the snapshot.
const interactions = [
  {
    name: 'click-row',
    script: 'click-row.json',
    selected: ['file-000003.txt'],
    view: 'list',
  },
  {
    name: 'arrow-down',
    script: 'arrow-down.json',
    selected: ['file-000002.txt'],
    view: 'list',
  },
  {
    name: 'toggle-grid',
    script: 'toggle-grid.json',
    selected: ['tile-0'],
    view: 'grid',
  },
];
const interactionScriptDir = path.join(root, 'crates', 'iyeris-app', 'scripts');
const viewButtons = { 'mode-list': 'list', 'mode-grid': 'grid' };
const viewItemRoles = { list: 'row', grid: 'grid-cell' };

function runCargo(args, timeout, env = process.env) {
  return spawnSync('cargo', args, {
    cwd: root,
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout,
    maxBuffer: maxOutputBytes,
    env,
  });
}

function runApp(args, env = process.env) {
  return runCargo(['run', '--locked', '-p', 'iyeris-app', '--', ...args], runTimeoutMs, env);
}

function runBuiltApp(args, env = process.env, timeout = runTimeoutMs) {
  return spawnSync(appBinaryPath, args, {
    cwd: root,
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout,
    maxBuffer: maxOutputBytes,
    env,
  });
}

function runWatcherFixture(
  appPath,
  fixtureRoot,
  treePath,
  mutation = 'sibling',
  timeout = runTimeoutMs,
  pngPath = null,
  captureAtSize = null,
  auditPath = null,
  env = process.env
) {
  const helperPath = path.join(interactionScriptDir, 'run-watcher-fixture.mjs');
  return spawnSync(
    process.execPath,
    [
      helperPath,
      appPath,
      fixtureRoot,
      treePath,
      mutation,
      pngPath ?? '',
      captureAtSize ?? '',
      auditPath ?? '',
    ],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout,
      maxBuffer: maxOutputBytes,
      env,
    }
  );
}

function runGitStatusFixture(
  appPath,
  fixtureRoot,
  treePath,
  scriptPath,
  evidencePath,
  mutation,
  fixtureOptions,
  env = process.env,
  timeout = runTimeoutMs
) {
  const helperPath = path.join(interactionScriptDir, 'run-git-status-fixture.mjs');
  return spawnSync(
    process.execPath,
    [
      helperPath,
      appPath,
      fixtureRoot,
      treePath,
      scriptPath,
      evidencePath,
      JSON.stringify(mutation),
      ...fixtureOptions,
    ],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout,
      maxBuffer: maxOutputBytes,
      env,
    }
  );
}

function runDeleteConsentFixture(
  appPath,
  fixtureRoot,
  treePath,
  scriptPath,
  scenario,
  fixtureOptions,
  env = process.env,
  timeout = runTimeoutMs
) {
  const helperPath = path.join(interactionScriptDir, 'run-delete-consent-fixture.mjs');
  const configuration = {
    mutation: scenario.fixtureDeleteMutation,
    permissionPath: scenario.fixtureDeletePermission,
  };
  return spawnSync(
    process.execPath,
    [
      helperPath,
      appPath,
      fixtureRoot,
      treePath,
      scriptPath,
      JSON.stringify(configuration),
      ...fixtureOptions,
    ],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout,
      maxBuffer: maxOutputBytes,
      env,
    }
  );
}

function runOperationQueueFixture(
  appPath,
  fixtureRoot,
  treePath,
  scriptPath,
  evidencePath,
  scenario,
  fixtureOptions,
  env = process.env,
  timeout = runTimeoutMs
) {
  const helperPath = path.join(interactionScriptDir, 'run-operation-queue-fixture.mjs');
  const configuration = {
    sourceMutation: scenario.queueSourceMutation,
    timeoutMs: Math.min(timeout, 120_000),
  };
  return spawnSync(
    process.execPath,
    [
      helperPath,
      appPath,
      fixtureRoot,
      treePath,
      scriptPath,
      evidencePath,
      JSON.stringify(configuration),
      ...fixtureOptions,
    ],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout: timeout + 5_000,
      maxBuffer: maxOutputBytes,
      env,
    }
  );
}

function runDuplicateStaleFixture(
  appPath,
  fixtureRoot,
  treePath,
  scriptPath,
  mutation,
  evidencePath,
  fixtureOptions,
  env = process.env,
  timeout = runTimeoutMs
) {
  const helperPath = path.join(interactionScriptDir, 'run-duplicate-finder-stale-fixture.mjs');
  return spawnSync(
    process.execPath,
    [
      helperPath,
      appPath,
      fixtureRoot,
      treePath,
      scriptPath,
      evidencePath,
      JSON.stringify(mutation),
      ...fixtureOptions,
    ],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout,
      maxBuffer: maxOutputBytes,
      env,
    }
  );
}

function runChecksumInvalidationFixture(
  appPath,
  fixtureRoot,
  treePath,
  scriptPath,
  mutation,
  evidencePath,
  env = process.env,
  timeout = runTimeoutMs
) {
  const helperPath = path.join(interactionScriptDir, 'run-checksum-invalidation-fixture.mjs');
  return spawnSync(
    process.execPath,
    [
      helperPath,
      appPath,
      fixtureRoot,
      treePath,
      scriptPath,
      evidencePath,
      JSON.stringify(mutation),
    ],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout: timeout + 10_000,
      maxBuffer: maxOutputBytes,
      env,
    }
  );
}

function runDesktopMenuFixture(
  appPath,
  fixtureRoot,
  treePath,
  scriptPath,
  evidencePath,
  scenario,
  fixtureOptions,
  pngPath,
  env = process.env,
  timeout = runTimeoutMs
) {
  const helperPath = path.join(interactionScriptDir, 'run-desktop-menu-fixture.mjs');
  const fixtureFlags = fixtureOptions.filter((option) => option.startsWith('--iyeris-fixture-'));
  const configuration = {
    caseName: scenario.name,
    fixtureFlags,
    captureAtSize: scenario.captureAtSize ?? null,
    pngPath,
    statusIncludes: scenario.statusIncludes ?? null,
    requireNoSystemAction: Boolean(
      scenario.statusIncludes?.includes('no system action was performed')
    ),
    expectedOpenWith:
      scenario.desktopMenuFixture.expectedOpenWith === undefined
        ? { enumerations: [], launches: [] }
        : scenario.desktopMenuFixture.expectedOpenWith,
    timeoutMs: scenario.timeoutMs ?? timeout,
  };
  return spawnSync(
    process.execPath,
    [
      helperPath,
      appPath,
      fixtureRoot,
      treePath,
      scriptPath,
      evidencePath,
      JSON.stringify(configuration),
    ],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout: scenario.timeoutMs ?? timeout,
      maxBuffer: maxOutputBytes,
      env,
    }
  );
}

// The helper mode must be handled before any window exists. A bogus operation has to be
// rejected with exit 1 and a message, never by starting the GUI.
function runElevatedHelper(buildFailed, failures) {
  const entry = { ok: false, exitCode: null, stderrNonEmpty: false };
  if (buildFailed) return entry; // The build failure is already reported.
  const run = spawnSync(
    appBinaryPath,
    ['--iyeris-elevated-transfer', 'bogus-op', '/nonexistent', '/nonexistent'],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout: helperTimeoutMs,
      maxBuffer: maxOutputBytes,
    }
  );
  entry.exitCode = run.status;
  entry.stderrNonEmpty = (run.stderr || '').trim().length > 0;
  if (run.error) {
    failures.push(`elevated helper: did not finish: ${run.error.message}`);
  } else if (run.status !== 1) {
    failures.push(`elevated helper: exited with ${run.status ?? run.signal}, expected 1`);
  } else if (!entry.stderrNonEmpty) {
    failures.push('elevated helper: stderr is empty, so the rejection is invisible');
  } else {
    entry.ok = true;
  }
  return entry;
}

function describeRunFailure(run, label) {
  if (run.error) return `${label} did not finish: ${run.error.message}`;
  if (run.status === 0) return null;
  const stderrTail = (run.stderr || '').trim().split('\n').slice(-12).join('\n');
  const hint = displayErrorPattern.test(stderrTail)
    ? ' (the app may need a display or GPU adapter)'
    : '';
  return `${label} exited with ${run.status ?? run.signal}${hint}\n${stderrTail}`;
}

function executableFromCargoBuild(run) {
  for (const line of (run.stdout || '').split(/\r?\n/)) {
    if (!line.startsWith('{')) continue;
    try {
      const message = JSON.parse(line);
      if (
        message.reason === 'compiler-artifact' &&
        message.target?.name === 'iyeris-app' &&
        message.target?.kind?.includes('bin') &&
        typeof message.executable === 'string'
      ) {
        return message.executable;
      }
    } catch {
      // Ignore non-JSON compiler output; Cargo reports the build result separately.
    }
  }
  return null;
}

function pngProblem(file) {
  if (!fs.existsSync(file)) return 'PNG is missing';
  const bytes = fs.readFileSync(file);
  if (bytes.length === 0) return 'PNG is empty';
  if (!bytes.subarray(0, pngSignature.length).equals(pngSignature)) {
    return 'file does not start with the PNG signature';
  }
  return null;
}

function redactSensitiveValues(value, values) {
  let result = String(value ?? '');
  for (const secret of values) {
    if (typeof secret === 'string' && secret.length > 0) {
      result = result.replaceAll(secret, '[REDACTED]');
    }
  }
  return result;
}

function findFixtureSecretPaths(fixtureRoot, values) {
  if (values.length === 0) return [];
  const needles = values
    .filter((secret) => typeof secret === 'string' && secret.length > 0)
    .map((secret) => Buffer.from(secret));
  const matches = [];
  const pending = [fixtureRoot];
  while (pending.length > 0) {
    const directory = pending.pop();
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
      const filePath = path.join(directory, entry.name);
      const metadata = fs.lstatSync(filePath);
      if (metadata.isSymbolicLink()) continue;
      if (metadata.isDirectory()) {
        pending.push(filePath);
      } else if (metadata.isFile()) {
        const contents = fs.readFileSync(filePath);
        if (needles.some((needle) => contents.includes(needle))) {
          matches.push(path.relative(fixtureRoot, filePath).split(path.sep).join('/'));
        }
      }
    }
  }
  return matches;
}

function inspectSevenZipMethod(fixtureRoot, archiveCheck) {
  const archivePath = path.resolve(fixtureRoot, archiveCheck.archive);
  const candidates = ['7zz', '7z', '7za'];
  for (const command of candidates) {
    const result = spawnSync(command, ['l', '-slt', archivePath], {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout: 20_000,
      maxBuffer: maxOutputBytes,
    });
    if (result.error?.code === 'ENOENT') continue;
    if (result.error) {
      return {
        evidence: { available: true, command, verified: false },
        failure: `could not inspect the 7z Copy method: ${result.error.message}`,
      };
    }
    if (result.status !== 0) {
      return {
        evidence: { available: true, command, verified: false },
        failure: 'the available 7z reader could not list the created archive',
      };
    }
    const entryPathPattern = new RegExp(
      `^Path = ${archiveCheck.entry.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*$`,
      'm'
    );
    const entry = (result.stdout ?? '')
      .split(/\r?\n\s*\r?\n/)
      .find((block) => entryPathPattern.test(block));
    if (!entry) {
      return {
        evidence: { available: true, command, verified: false },
        failure: 'the 7z listing omitted the expected source entry',
      };
    }
    const getField = (key) => entry.match(new RegExp(`^${key} = (.+)$`, 'm'))?.[1] ?? null;
    const method = getField('Method');
    const sizeText = getField('Size');
    const packedSizeText = getField('Packed Size');
    const size = sizeText === null ? Number.NaN : Number(sizeText);
    const packedSize = packedSizeText === null ? Number.NaN : Number(packedSizeText);
    const verified =
      method === archiveCheck.expectedMethod &&
      Number.isSafeInteger(size) &&
      Number.isSafeInteger(packedSize) &&
      size === packedSize;
    return {
      evidence: {
        available: true,
        command,
        entry: archiveCheck.entry,
        expectedMethod: archiveCheck.expectedMethod,
        actualMethod: method,
        size: Number.isSafeInteger(size) ? size : null,
        packedSize: Number.isSafeInteger(packedSize) ? packedSize : null,
        verified,
      },
      failure: verified ? null : 'the 7z entry did not use Copy with equal source and packed sizes',
    };
  }
  return {
    evidence: {
      available: false,
      command: null,
      entry: archiveCheck.entry,
      expectedMethod: archiveCheck.expectedMethod,
      actualMethod: null,
      size: null,
      packedSize: null,
      verified: null,
    },
    failure: null,
  };
}

function collectItems(node, items = []) {
  if (itemRoles.has(node.role) && typeof node.key === 'string') items.push(node);
  for (const child of node.children ?? []) collectItems(child, items);
  return items;
}

function readRuneRev() {
  const lock = fs.readFileSync(path.join(root, 'Cargo.lock'), 'utf8');
  const match = lock.match(
    /\[\[package\]\]\r?\nname = "rune"\r?\nversion = "[^"]+"\r?\nsource = "git\+https:\/\/github\.com\/anomalyco\/rune\?rev=([0-9a-f]{40})#/
  );
  if (!match) throw new Error('Could not read the Rune rev from the root Cargo.lock');
  return match[1];
}

function runScene(scene, failures) {
  const pngPath = path.join(outDir, `${scene.name}.png`);
  const repeatPath = path.join(outDir, `.${scene.name}.repeat.png`);
  const treePath = path.join(outDir, `${scene.name}.json`);
  const sceneFailures = [];
  const report = (message) => sceneFailures.push(`${scene.name}: ${message}`);
  for (const file of [pngPath, repeatPath, treePath]) fs.rmSync(file, { force: true });

  // The second snap run only measures whether the PNG size is stable across runs.
  const snapError = describeRunFailure(
    runApp(['--snap', pngPath, '--scene', scene.name]),
    `${scene.name} snap run`
  );
  let pngOk = false;
  if (snapError) {
    report(snapError);
  } else {
    const problem = pngProblem(pngPath);
    if (problem) report(problem);
    else pngOk = true;
  }

  const repeatError = describeRunFailure(
    runApp(['--snap', repeatPath, '--scene', scene.name]),
    `${scene.name} repeat snap run`
  );
  if (repeatError) report(repeatError);
  const pngBytes = pngOk ? fs.statSync(pngPath).size : null;
  const repeatBytes = fs.existsSync(repeatPath) ? fs.statSync(repeatPath).size : -1;
  const stable = pngOk && repeatBytes === pngBytes;
  fs.rmSync(repeatPath, { force: true });

  let items = [];
  const treeError = describeRunFailure(
    runApp(['--tree', treePath, '--scene', scene.name]),
    `${scene.name} tree run`
  );
  if (treeError) {
    report(treeError);
  } else {
    try {
      const json = JSON.parse(fs.readFileSync(treePath, 'utf8'));
      if (json.accessibility) items = collectItems(json.accessibility);
      else report('tree JSON has no accessibility root');
    } catch (error) {
      report(`tree JSON is unreadable: ${error.message}`);
    }
  }

  const keys = items.map((item) => item.key);
  const selected = items
    .filter((item) => (item.states ?? []).includes('selected'))
    .map((item) => item.key)
    .sort();
  for (const key of scene.present) {
    if (!keys.includes(key)) report(`tree is missing ${key}`);
  }
  for (const key of scene.absent) {
    if (keys.includes(key)) report(`tree mounts ${key}, which must be scrolled out of view`);
  }
  const duplicates = [...new Set(keys.filter((key, index) => keys.indexOf(key) !== index))];
  if (duplicates.length > 0) {
    report(`rows duplicated at this scroll offset: ${duplicates.slice(0, 5).join(', ')}`);
  }
  if (items.length >= maxMountedItems) {
    report(`mounts ${items.length} rows or tiles; the limit is fewer than ${maxMountedItems}`);
  }
  if (scene.selected && JSON.stringify(selected) !== JSON.stringify(scene.selected)) {
    report(`selected ${JSON.stringify(selected)}, expected ${JSON.stringify(scene.selected)}`);
  }
  if (scene.gridRow) {
    const first = items.find((item) => item.key === 'tile-0');
    const tilesInRow = first ? items.filter((item) => item.bounds?.[1] === first.bounds[1]) : [];
    if (tilesInRow.length < 2) {
      report(`grid shows ${tilesInRow.length} tile(s) in the first row at 960 px; expected more`);
    }
  }

  failures.push(...sceneFailures);
  return {
    name: scene.name,
    ok: sceneFailures.length === 0,
    mounted: items.length,
    selected,
    firstKey: keys[0] ?? null,
    lastKey: keys.at(-1) ?? null,
    pngOk,
    ...(stable ? { pngBytes } : {}),
  };
}

function collectButtons(node, buttons = []) {
  if (node.role === 'button' && typeof node.key === 'string') buttons.push(node);
  for (const child of node.children ?? []) collectButtons(child, buttons);
  return buttons;
}

function findKey(node, key) {
  if (node.key === key) return node;
  for (const child of node.children ?? []) {
    const found = findKey(child, key);
    if (found) return found;
  }
  return null;
}

function checkSearchResultPathContract(accessibility, contract, label) {
  const failures = [];
  const address =
    findKey(accessibility, 'browser-address') ?? findKey(accessibility, 'breadcrumb-bar');
  const currentPath = String(address?.value ?? '')
    .replaceAll('\\', '/')
    .replace(/^<fixture-root>\//, '')
    .replace(/\/$/, '');
  const actual = collectA11yNodes(accessibility)
    .filter((node) => /^search-result-\d+$/.test(node.key ?? ''))
    .map((node) => {
      const resultLabel = String(node.name ?? '').replaceAll('\\', '/');
      const kindMarker = resultLabel.includes(', File, in ') ? ', File, in ' : ', Folder, in ';
      const markerIndex = resultLabel.lastIndexOf(kindMarker);
      if (markerIndex < 0) return null;
      const name = resultLabel.slice(0, markerIndex);
      const parent = resultLabel
        .slice(markerIndex + kindMarker.length)
        .split('. ', 1)[0]
        .replace(/^<fixture-root>\//, '');
      const pathParent = parent.toLowerCase() === 'current folder' ? currentPath : parent;
      return pathParent ? `${pathParent.replace(/\/$/, '')}/${name}` : null;
    })
    .filter((entry) => entry !== null)
    .sort();
  const expected = [...contract.expected].sort();
  if (JSON.stringify(actual) !== JSON.stringify(expected)) {
    failures.push(
      `${label} result paths are ${JSON.stringify(actual)}, expected ${JSON.stringify(expected)}`
    );
  }
  for (const excluded of contract.excludes ?? []) {
    if (
      actual.some((resultPath) => resultPath.endsWith(`/${excluded}`) || resultPath === excluded)
    ) {
      failures.push(`${label} result paths unexpectedly include ${excluded}`);
    }
  }
  return {
    evidence: { actual, expected, excludes: contract.excludes ?? [] },
    failures,
  };
}

function checkSearchHistoryContract(accessibility, expectedQueries, label) {
  const failures = [];
  const expected = expectedQueries.map(
    (query) => `search-history-recent-${Buffer.from(query, 'utf8').toString('hex')}`
  );
  const recentNodes = collectA11yNodes(accessibility).filter((node) =>
    String(node.key ?? '').startsWith('search-history-recent-')
  );
  const actual = recentNodes.map((node) => node.key);
  if (JSON.stringify(actual) !== JSON.stringify(expected)) {
    failures.push(
      `${label} recent-query keys are ${JSON.stringify(actual)}, expected MRU ${JSON.stringify(expected)}`
    );
  }
  for (let index = 0; index < expectedQueries.length; index += 1) {
    const node = recentNodes[index];
    if (node && !String(node.name ?? '').includes(expectedQueries[index])) {
      failures.push(
        `${label} recent-query row ${index} does not label ${JSON.stringify(expectedQueries[index])}`
      );
    }
  }
  return { failures, evidence: { expectedQueries, keys: actual } };
}

function checkSavedSearchesContract(fixtureRoot, contract, label) {
  const failures = [];
  const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
  try {
    const settings = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
    const savedSearches = Array.isArray(settings.savedSearches) ? settings.savedSearches : [];
    if (savedSearches.length !== contract.length) {
      failures.push(
        `${label} saved-search count is ${savedSearches.length}, expected ${contract.length}`
      );
    }
    const names = savedSearches
      .map((entry) =>
        String(entry.name ?? '')
          .trim()
          .toLocaleLowerCase()
      )
      .filter(Boolean);
    if (new Set(names).size !== names.length)
      failures.push(`${label} has duplicate saved-search names`);
    for (const expected of contract) {
      const actual = savedSearches.find(
        (entry) =>
          String(entry.name ?? '')
            .trim()
            .toLocaleLowerCase() ===
          String(expected.name ?? '')
            .trim()
            .toLocaleLowerCase()
      );
      if (!actual) {
        failures.push(`${label} saved search ${JSON.stringify(expected.name)} is missing`);
        continue;
      }
      for (const [key, wanted] of Object.entries(expected)) {
        if (key === 'useCountAtLeast') {
          if (!Number.isInteger(actual.useCount) || actual.useCount < wanted) {
            failures.push(
              `${label} ${expected.name} useCount is ${actual.useCount}, expected at least ${wanted}`
            );
          }
          continue;
        }
        if (key === 'lastUsedAtNotEquals') {
          if (typeof actual.lastUsedAt !== 'string' || actual.lastUsedAt === wanted) {
            failures.push(`${label} ${expected.name} lastUsedAt was not refreshed`);
          }
          continue;
        }
        if (key === 'useCount' && Object.hasOwn(expected, 'useCountAtLeast')) continue;
        const actualValue = normalizedFixtureSetting(actual[key], fixtureRoot);
        const expectedValue = normalizedFixtureSetting(
          expandFixtureSetting(wanted, fixtureRoot),
          fixtureRoot
        );
        if (!jsonValuesEqual(actualValue, expectedValue)) {
          failures.push(
            `${label} ${expected.name} ${key} is ${JSON.stringify(actualValue)}, expected ${JSON.stringify(expectedValue)}`
          );
        }
      }
    }
    return {
      failures,
      evidence: savedSearches.map((entry) => normalizedFixtureSetting(entry, fixtureRoot)),
    };
  } catch (error) {
    return {
      failures: [`${label} saved searches are unreadable: ${error.message}`],
      evidence: null,
    };
  }
}

function collectA11yNodes(node, nodes = []) {
  if (!node) return nodes;
  nodes.push(node);
  for (const child of node.children ?? []) collectA11yNodes(child, nodes);
  return nodes;
}

function checkKeysInOrder(root, keys, context, failures) {
  if (!Array.isArray(keys) || keys.length < 2) return;
  const mounted = collectA11yNodes(root).map((node) => node.key);
  let previousIndex = -1;
  for (const key of keys) {
    const index = mounted.indexOf(key);
    if (index < 0) {
      failures.push(`${context} ordering is missing ${key}`);
    } else if (index <= previousIndex) {
      failures.push(`${context} order does not place ${key} after the prior item`);
    }
    previousIndex = index;
  }
}

function checkOperationQueueContract(accessibility, contract, label) {
  const failures = [];
  const asFragments = (value) =>
    value === undefined ? [] : Array.isArray(value) ? value : [value];
  const allNodes = collectA11yNodes(accessibility);
  const panel = findKey(accessibility, 'operation-queue-panel');
  const list = findKey(accessibility, 'operation-queue-list');
  const count = findKey(accessibility, 'operation-queue-count');
  const rowPrefix = 'operation-queue-item-';
  const rows = allNodes.filter(
    (node) => typeof node.key === 'string' && node.key.startsWith(rowPrefix)
  );
  const visible = Boolean(panel);
  if (contract.visible !== undefined && visible !== contract.visible) {
    failures.push(`${label} queue panel visibility is ${visible}, expected ${contract.visible}`);
  }
  if (contract.visible && !list && !contract.collapsed) {
    failures.push(`${label} queue panel has no accessible row list`);
  }
  if (panel && panel.role !== 'region') failures.push(`${label} queue panel role is ${panel.role}`);
  if (list && list.role !== 'list') failures.push(`${label} queue list role is ${list.role}`);
  if (contract.exactRows !== false && rows.length !== contract.rows.length) {
    failures.push(`${label} has ${rows.length} queue rows, expected ${contract.rows.length}`);
  }

  const evidenceRows = rows.map((node, index) => {
    const id = node.key.slice(rowPrefix.length);
    const name = findKey(accessibility, `operation-queue-name-${id}`);
    const status = findKey(accessibility, `operation-queue-status-${id}`);
    const file = findKey(accessibility, `operation-queue-file-${id}`);
    const progress = findKey(accessibility, `operation-queue-progress-${id}`);
    const queueActionKeys = allNodes
      .map((candidate) => candidate.key)
      .filter(
        (key) =>
          typeof key === 'string' &&
          (key === `operation-queue-cancel-${id}` ||
            key === `operation-queue-retry-${id}` ||
            key === `operation-queue-remove-${id}`)
      );
    const legacyCancel =
      status?.name === 'In progress' && Boolean(findKey(accessibility, 'file-cancel'));
    const progressbar = findKey(accessibility, `operation-queue-progressbar-${id}`);
    return {
      id,
      key: node.key,
      order: index + 1,
      positionInSet: node.positionInSet ?? node.position_in_set ?? node.position ?? null,
      setSize: node.setSize ?? node.set_size ?? null,
      name: name?.name ?? null,
      summary: node.name ?? null,
      status: status?.name ?? null,
      currentFile: file?.name ?? null,
      progress: progress?.name ?? null,
      progressbar: progressbar
        ? {
            role: progressbar.role ?? null,
            value: progressbar.value ?? null,
            range: progressbar.range ?? null,
          }
        : null,
      actionKeys: [...queueActionKeys, ...(legacyCancel ? ['file-cancel'] : [])],
    };
  });

  const matchedRows = new Set();
  for (const [expectedIndex, expected] of (contract.rows ?? []).entries()) {
    const index =
      contract.exactRows === false
        ? rows.findIndex((candidate, candidateIndex) => {
            if (matchedRows.has(candidateIndex)) return false;
            const id = candidate.key.slice(rowPrefix.length);
            const name = findKey(accessibility, `operation-queue-name-${id}`)?.name;
            const summary = candidate.name;
            return asFragments(expected.nameIncludes).every(
              (fragment) =>
                String(name ?? '').includes(fragment) || String(summary ?? '').includes(fragment)
            );
          })
        : expectedIndex;
    const row = index >= 0 ? rows[index] : null;
    const actual = index >= 0 ? evidenceRows[index] : null;
    if (!row || !actual) {
      failures.push(
        `${label} queue row matching ${JSON.stringify(asFragments(expected.nameIncludes))} is missing`
      );
      continue;
    }
    if (row.role !== 'list-item')
      failures.push(`${label} queue row ${actual.id} role is ${row.role}`);
    if (actual.positionInSet !== index + 1) {
      failures.push(
        `${label} queue row ${actual.id} position is ${actual.positionInSet}, expected ${index + 1}`
      );
    }
    matchedRows.add(index);
    const id = actual.id;
    for (const fragment of asFragments(expected.nameIncludes)) {
      if (
        !String(actual.name ?? '').includes(fragment) &&
        !String(actual.summary ?? '').includes(fragment)
      ) {
        failures.push(`${label} queue row ${index + 1} (${id}) omits ${JSON.stringify(fragment)}`);
      }
    }
    if (expected.status !== undefined && actual.status !== expected.status) {
      failures.push(
        `${label} queue row ${index + 1} (${id}) status is ${JSON.stringify(actual.status)}, expected ${JSON.stringify(expected.status)}`
      );
    }
    for (const fragment of asFragments(expected.currentFileIncludes)) {
      if (!String(actual.currentFile ?? '').includes(fragment)) {
        failures.push(
          `${label} queue row ${index + 1} (${id}) current file omits ${JSON.stringify(fragment)}`
        );
      }
    }
    for (const fragment of asFragments(expected.progressIncludes)) {
      if (!String(actual.progress ?? '').includes(fragment)) {
        failures.push(
          `${label} queue row ${index + 1} (${id}) progress omits ${JSON.stringify(fragment)}`
        );
      }
    }
    for (const fragment of asFragments(expected.progressbarIncludes)) {
      if (
        actual.progressbar?.role !== 'progress-indicator' ||
        !String(actual.progressbar?.value ?? '').includes(fragment)
      ) {
        failures.push(
          `${label} queue row ${actual.id} progress bar omits ${JSON.stringify(fragment)}`
        );
      }
    }
    for (const fragment of asFragments(expected.errorIncludes)) {
      if (!String(actual.currentFile ?? '').includes(fragment)) {
        failures.push(
          `${label} queue row ${index + 1} (${id}) failure details omit ${JSON.stringify(fragment)}`
        );
      }
    }
    for (const action of expected.requiredActions ?? []) {
      const actionKey =
        action === 'cancel' && expected.status === 'In progress'
          ? actual.actionKeys.find(
              (key) => key === 'file-cancel' || key === `operation-queue-cancel-${id}`
            )
          : `operation-queue-${action}-${id}`;
      if (!actionKey || !actual.actionKeys.includes(actionKey)) {
        failures.push(
          `${label} queue row ${index + 1} (${id}) lacks its ${action} control ${actionKey}`
        );
      }
    }
    for (const action of expected.absentActions ?? []) {
      const actionKey = `operation-queue-${action}-${id}`;
      if (allNodes.some((candidate) => candidate.key === actionKey)) {
        failures.push(`${label} terminal queue row ${id} still exposes ${actionKey}`);
      }
    }
  }
  for (const key of contract.actionKeysPresent ?? []) {
    if (!allNodes.some((node) => node.key === key)) failures.push(`${label} is missing ${key}`);
  }
  for (const key of contract.actionKeysAbsent ?? []) {
    if (allNodes.some((node) => node.key === key))
      failures.push(`${label} unexpectedly exposes ${key}`);
  }
  if (contract.count !== undefined && count?.name !== contract.count) {
    failures.push(
      `${label} queue count is ${JSON.stringify(count?.name)}, expected ${JSON.stringify(contract.count)}`
    );
  }
  if (contract.collapsed !== undefined) {
    const collapse = findKey(accessibility, 'operation-queue-collapse');
    const checked = (collapse?.states ?? []).includes('checked');
    if (!collapse || checked === contract.collapsed) {
      failures.push(`${label} collapse state does not match collapsed=${contract.collapsed}`);
    }
  }
  return {
    failures,
    evidence: {
      visible,
      collapsed: contract.collapsed ?? null,
      rows: evidenceRows,
    },
  };
}

function checkArchiveProgressBarrierEvidence(fixtureRoot, contract, label) {
  const artifact = path.join(fixtureRoot, 'archive-progress-barrier.json');
  try {
    const evidence = JSON.parse(fs.readFileSync(artifact, 'utf8'));
    const failures = [];
    if (
      evidence.schema !== 1 ||
      evidence.current !== contract.current ||
      evidence.total !== contract.total ||
      evidence.current >= evidence.total
    ) {
      failures.push(`${label} did not capture the configured middle archive progress event`);
    }
    if (evidence.name !== contract.currentName) {
      failures.push(`${label} barrier member is ${JSON.stringify(evidence.name)}`);
    }
    if (
      evidence.early_member !== contract.earlyMember ||
      evidence.early_member_exists !== true ||
      !Number.isInteger(evidence.early_member_bytes) ||
      evidence.early_member_bytes !== contract.earlyMemberBytes
    ) {
      failures.push(`${label} early member was not present at the progress barrier`);
    }
    if (evidence.late_member !== contract.lateMember || evidence.late_member_exists !== false) {
      failures.push(`${label} later member was already present at the progress barrier`);
    }
    return {
      evidence: { ...evidence, artifact: 'archive-progress-barrier.json' },
      failures,
    };
  } catch (error) {
    return {
      evidence: null,
      failures: [`${label} progress barrier evidence is unreadable: ${error.message}`],
    };
  }
}

function checkRecoveryTransferContract(fixtureRoot, contract, label) {
  try {
    const journalPath = path.join(fixtureRoot, 'profile', 'transfer-recovery', 'journal.json');
    const journal = JSON.parse(fs.readFileSync(journalPath, 'utf8'));
    const normalize = (value) => {
      if (!path.isAbsolute(value) && !path.win32.isAbsolute(value)) return value;
      return path.relative(fixtureRoot, value).split(path.sep).join('/');
    };
    const source = contract.source.split(path.sep).join('/');
    const destination = contract.destination.split(path.sep).join('/');
    const matches = (journal.records ?? []).filter(
      (record) =>
        record.kind === contract.kind &&
        (record.sourcePaths ?? []).map(normalize).includes(source) &&
        (record.destinationPaths ?? []).map(normalize).includes(destination)
    );
    const valid = matches.some(
      (record) =>
        typeof record.operationId === 'string' &&
        record.operationId.length > 0 &&
        ['complete', 'historyOwned', 'acknowledged'].includes(record.status)
    );
    return {
      failures: valid
        ? []
        : [
            `${label} recovery journal has no completed ${contract.kind} record for the queued paths`,
          ],
      evidence: {
        path: 'profile/transfer-recovery/journal.json',
        kind: contract.kind,
        source,
        destination,
        records: matches.map((record) => ({
          operationId: record.operationId ?? null,
          status: record.status,
          sourcePaths: (record.sourcePaths ?? []).map(normalize),
          destinationPaths: (record.destinationPaths ?? []).map(normalize),
        })),
        valid,
      },
    };
  } catch (error) {
    return {
      failures: [`${label} recovery journal is unreadable: ${error.message}`],
      evidence: null,
    };
  }
}

function dashboardWidgetOrder(accessibility) {
  return collectA11yNodes(accessibility)
    .map((node) => node.key)
    .filter((key) =>
      /^utility-widget-(quick-info|recent-operations|storage-overview|favorites)$/.test(key ?? '')
    )
    .map((key) => key.slice('utility-widget-'.length));
}

function headlessOpenUrlRequests(run) {
  const stderr = String(run?.stderr ?? '');
  return [...stderr.matchAll(/^rune: open_url (.+) \(headless: not opened\)$/gm)].map(
    (match) => match[1]
  );
}

function checkMarkdownFixture(json, contract) {
  const failures = [];
  const rootKey = contract.rootKey ?? 'preview-rendered-content';
  const root = json.accessibility && findKey(json.accessibility, rootKey);
  const renderedNodes = root ? collectA11yNodes(root) : [];
  const renderedText = renderedNodes.map((node) => String(node.name ?? '')).join('\n');
  if (!root) failures.push(`missing ${rootKey} while checking formatted runs`);
  for (const expected of contract.nodes ?? []) {
    const node = json.accessibility && findKey(json.accessibility, expected.key);
    if (!node) {
      failures.push(`missing Markdown node ${expected.key}`);
      continue;
    }
    if (expected.role && node.role !== expected.role) {
      failures.push(`${expected.key} has role ${node.role}, expected ${expected.role}`);
    }
    if (expected.nameIncludes && !String(node.name ?? '').includes(expected.nameIncludes)) {
      failures.push(`${expected.key} label does not include ${expected.nameIncludes}`);
    }
    if (
      expected.descriptionIncludes &&
      !String(node.description ?? '').includes(expected.descriptionIncludes)
    ) {
      failures.push(`${expected.key} description does not include ${expected.descriptionIncludes}`);
    }
    if (expected.urlEquals !== undefined && node.url !== expected.urlEquals) {
      failures.push(
        `${expected.key} URL is ${JSON.stringify(node.url)}, expected ${expected.urlEquals}`
      );
    }
    if (expected.levelEquals !== undefined && node.level !== expected.levelEquals) {
      failures.push(
        `${expected.key} level is ${JSON.stringify(node.level)}, expected ${expected.levelEquals}`
      );
    }
    if (expected.clickEnabled !== undefined) {
      const clickEnabled = (node.actions ?? []).includes('click');
      if (clickEnabled !== expected.clickEnabled) {
        failures.push(
          `${expected.key} click action is ${clickEnabled}, expected ${expected.clickEnabled}`
        );
      }
    }
  }
  for (const key of contract.inertLinks ?? []) {
    const node = json.accessibility && findKey(json.accessibility, key);
    if (!node) {
      failures.push(`missing inert Markdown link text ${key}`);
      continue;
    }
    if (node.role === 'link' || node.url || (node.actions ?? []).includes('click')) {
      failures.push(`${key} exposes an active or external link action`);
    }
  }
  for (const fragment of contract.renderedTextIncludes ?? []) {
    if (!renderedText.includes(fragment)) {
      failures.push(`rendered Markdown text does not include ${fragment}`);
    }
  }
  for (const fragment of contract.renderedTextExcludes ?? []) {
    if (renderedText.includes(fragment)) {
      failures.push(`rendered Markdown text unexpectedly includes ${fragment}`);
    }
  }
  if (contract.remoteImageAltOnly && root) {
    if (renderedNodes.some((node) => node.role === 'image')) {
      failures.push('remote Markdown image was exposed as a native image node');
    }
    const remoteImageUrl = 'https://example.invalid/no-fetch.png';
    if (
      renderedNodes.some((node) =>
        [node.name, node.description, node.url, node.value]
          .filter(Boolean)
          .some((value) => String(value).includes(remoteImageUrl))
      )
    ) {
      failures.push('remote Markdown image URL appeared in the rendered subtree');
    }
  }
  return failures;
}

function markdownFixtureEvidence(json, contract) {
  const root =
    json.accessibility &&
    findKey(json.accessibility, contract.rootKey ?? 'preview-rendered-content');
  const renderedNodes = root ? collectA11yNodes(root) : [];
  const renderedText = renderedNodes.map((node) => String(node.name ?? '')).join('\n');
  return {
    expectedNodes: contract.nodes ?? [],
    observedNodes: (contract.nodes ?? []).map((expected) => {
      const node = json.accessibility && findKey(json.accessibility, expected.key);
      return {
        key: expected.key,
        role: node?.role ?? null,
        name: node?.name ?? null,
        description: node?.description ?? null,
        url: node?.url ?? null,
        actions: node?.actions ?? [],
        bounds: node?.bounds ?? null,
      };
    }),
    inertLinks: (contract.inertLinks ?? []).map((key) => {
      const node = json.accessibility && findKey(json.accessibility, key);
      return {
        key,
        role: node?.role ?? null,
        url: node?.url ?? null,
        actions: node?.actions ?? [],
      };
    }),
    renderedTextChecks: {
      includes: (contract.renderedTextIncludes ?? []).map((text) => ({
        expected: text,
        observed: renderedText.includes(text),
      })),
      excludes: (contract.renderedTextExcludes ?? []).map((text) => ({
        expectedAbsent: text,
        observedAbsent: !renderedText.includes(text),
      })),
    },
    remoteImageAltOnly: contract.remoteImageAltOnly
      ? {
          renderedRootKey: root?.key ?? null,
          imageRoles: root ? renderedNodes.filter((node) => node.role === 'image').length : null,
          forbiddenRemoteImageUrl: 'https://example.invalid/no-fetch.png',
        }
      : undefined,
  };
}

function checkImagePreviewPixels(json, pngPath, contract) {
  const failures = [];
  const imageKey = contract.imageKey ?? 'image-preview-canvas';
  const dimensionsKey =
    contract.dimensionsKey === null ? null : (contract.dimensionsKey ?? 'image-preview-dimensions');
  const imageNode =
    (json.accessibility && findKey(json.accessibility, imageKey)) ??
    (json.elements ?? []).find((element) => element.key === imageKey);
  const dimensionsNode =
    dimensionsKey && json.accessibility && findKey(json.accessibility, dimensionsKey);
  const imageBounds = imageNode?.bounds ?? imageNode?.rect ?? null;
  const [viewportWidth, viewportHeight] = json.viewport ?? [];
  const containmentNode = contract.containedByKey
    ? ((json.accessibility && findKey(json.accessibility, contract.containedByKey)) ??
      (json.elements ?? []).find((element) => element.key === contract.containedByKey))
    : null;
  const containmentBounds = containmentNode?.bounds ?? containmentNode?.rect ?? null;
  const clipNode = contract.clippedBy?.key
    ? ((json.accessibility && findKey(json.accessibility, contract.clippedBy.key)) ??
      (json.elements ?? []).find((element) => element.key === contract.clippedBy.key))
    : null;
  const clipBounds = clipNode?.bounds ?? clipNode?.rect ?? null;
  const naturalDimensions =
    contract.naturalDimensions ??
    (Number.isFinite(contract.width) && Number.isFinite(contract.height)
      ? `${contract.width} × ${contract.height} px`
      : undefined);
  const observed = {
    dimensionsLabel: dimensionsNode?.name ?? null,
    canvasBounds: imageBounds,
    elementColor: imageNode?.color ?? null,
    containmentKey: contract.containedByKey ?? null,
    containmentBounds,
    contained: null,
    clipKey: contract.clippedBy?.key ?? null,
    clipBounds,
    clipOverflow: null,
    clippedPixels: [],
    screenshot: null,
    pixels: [],
  };
  const expected = {
    ...(naturalDimensions ? { naturalDimensions } : {}),
    aspectRatio: contract.aspectRatio,
    ...(contract.displayedSize ? { displayedSize: contract.displayedSize } : {}),
    ...(contract.containedByKey ? { containedByKey: contract.containedByKey } : {}),
    ...(contract.clippedBy ? { clippedBy: contract.clippedBy } : {}),
    quadrants: contract.quadrants,
  };
  if (contract.requireDimensions !== false) {
    if (!dimensionsNode) failures.push(`missing ${dimensionsKey}`);
    else if (naturalDimensions && !String(dimensionsNode.name ?? '').includes(naturalDimensions)) {
      failures.push(
        `natural dimensions label is ${JSON.stringify(dimensionsNode.name)}, expected ${naturalDimensions}`
      );
    }
  }
  if (!imageNode || !Array.isArray(imageBounds) || imageBounds.length !== 4) {
    failures.push(`${imageKey} has no displayed bitmap bounds`);
  } else {
    const [, , width, height] = imageBounds;
    if (width <= 0 || height <= 0) {
      failures.push(`${imageKey} bounds are ${JSON.stringify(imageBounds)}`);
    } else {
      const aspectRatio = width / height;
      observed.aspectRatio = aspectRatio;
      observed.displayedSize = [width, height];
      if (
        contract.aspectRatio !== undefined &&
        Math.abs(aspectRatio - contract.aspectRatio) > 0.03
      ) {
        failures.push(
          `displayed bitmap aspect ratio is ${aspectRatio.toFixed(4)}, expected ${contract.aspectRatio}`
        );
      }
      if (
        contract.displayedSize &&
        (Math.abs(width - contract.displayedSize[0]) > (contract.sizeTolerance ?? 2) ||
          Math.abs(height - contract.displayedSize[1]) > (contract.sizeTolerance ?? 2))
      ) {
        failures.push(
          `displayed bitmap size is ${width} × ${height}, expected ` +
            `${contract.displayedSize.join(' × ')} within ${contract.sizeTolerance ?? 2}`
        );
      }
      if (contract.containedByKey) {
        if (!Array.isArray(containmentBounds) || containmentBounds.length !== 4) {
          failures.push(`${contract.containedByKey} has no usable bounds for PDF page containment`);
        } else {
          const [left, top, containerWidth, containerHeight] = containmentBounds;
          const [imageLeft, imageTop, imageWidth, imageHeight] = imageBounds;
          const fits =
            imageLeft >= left - 1 &&
            imageTop >= top - 1 &&
            imageLeft + imageWidth <= left + containerWidth + 1 &&
            imageTop + imageHeight <= top + containerHeight + 1;
          observed.contained = fits;
          if (!fits) {
            failures.push(
              `${imageKey} bounds ${JSON.stringify(imageBounds)} exceed ${contract.containedByKey} bounds ${JSON.stringify(containmentBounds)}`
            );
          }
        }
      }
    }
  }
  if (contract.clippedBy) {
    if (!Array.isArray(imageBounds) || imageBounds.length !== 4) {
      failures.push(`${imageKey} has no bounds for viewport clipping`);
    } else if (!Array.isArray(clipBounds) || clipBounds.length !== 4) {
      failures.push(`${contract.clippedBy.key} has no usable bounds for viewport clipping`);
    } else {
      const [imageLeft, imageTop, imageWidth, imageHeight] = imageBounds;
      const [clipLeft, clipTop, clipWidth, clipHeight] = clipBounds;
      const overflow = {
        top: Math.max(0, clipTop - imageTop),
        right: Math.max(0, imageLeft + imageWidth - clipLeft - clipWidth),
        bottom: Math.max(0, imageTop + imageHeight - clipTop - clipHeight),
        left: Math.max(0, clipLeft - imageLeft),
      };
      observed.clipOverflow = overflow;
      const edge = contract.clippedBy.edge;
      const minimum = contract.clippedBy.minimum ?? 1;
      if (!['top', 'right', 'bottom', 'left'].includes(edge)) {
        failures.push(`unsupported clipping edge ${JSON.stringify(edge)}`);
      } else if (overflow[edge] < minimum) {
        failures.push(
          `${imageKey} overflows ${contract.clippedBy.key} by ${overflow[edge]} px at ${edge}, expected at least ${minimum}`
        );
      }
    }
  }
  if (!Number.isFinite(viewportWidth) || !Number.isFinite(viewportHeight)) {
    failures.push('screenshot tree has no viewport dimensions');
  }
  try {
    const screenshot = decodeRgbaPng(fs.readFileSync(pngPath));
    observed.screenshot = { width: screenshot.width, height: screenshot.height };
    if (viewportWidth > 0 && viewportHeight > 0 && imageBounds?.length === 4) {
      const scaleX = screenshot.width / viewportWidth;
      const scaleY = screenshot.height / viewportHeight;
      const [left, top, width, height] = imageBounds;
      observed.pixelScale = [scaleX, scaleY];
      for (const quadrant of contract.quadrants) {
        const elementColorMatch = String(imageNode.color ?? '').match(
          /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})([\da-f]{2})$/i
        );
        const expectedColor =
          quadrant.expected === 'element-color'
            ? elementColorMatch?.slice(1).map((channel) => Number.parseInt(channel, 16))
            : quadrant.expected;
        if (!Array.isArray(expectedColor) || expectedColor.length !== 4) {
          failures.push(`${imageKey} has no valid element color for ${quadrant.name}`);
          continue;
        }
        const x = Math.floor((left + width * quadrant.position[0]) * scaleX);
        const y = Math.floor((top + height * quadrant.position[1]) * scaleY);
        const actual = rgbaPixelAt(screenshot, x, y);
        const maxChannelDelta = Math.max(
          ...actual.map((channel, index) => Math.abs(channel - expectedColor[index]))
        );
        const pixel = {
          name: quadrant.name,
          at: [x, y],
          expected: expectedColor,
          observed: actual,
          maxChannelDelta,
        };
        observed.pixels.push(pixel);
        if (maxChannelDelta > (contract.colorTolerance ?? 32)) {
          failures.push(
            `image pixel ${quadrant.name} at ${x},${y} is ${JSON.stringify(actual)}, expected ${JSON.stringify(quadrant.expected)} within ${contract.colorTolerance ?? 32}`
          );
        }
      }
      for (const sample of contract.clippedPixels ?? []) {
        const [clipLeft, clipTop, clipWidth, clipHeight] = clipBounds ?? [];
        const x = Math.floor((left + width * sample.position[0]) * scaleX);
        const y = Math.floor((top + height * sample.position[1]) * scaleY);
        const logicalX = x / scaleX;
        const logicalY = y / scaleY;
        const outsideClip =
          Array.isArray(clipBounds) &&
          (logicalX < clipLeft ||
            logicalX >= clipLeft + clipWidth ||
            logicalY < clipTop ||
            logicalY >= clipTop + clipHeight);
        const actual = rgbaPixelAt(screenshot, x, y);
        const maxChannelDelta = Math.max(
          ...actual.map((channel, index) => Math.abs(channel - sample.expected[index]))
        );
        const evidence = {
          name: sample.name,
          at: [x, y],
          expected: sample.expected,
          observed: actual,
          outsideClip,
          maxChannelDelta,
        };
        observed.clippedPixels.push(evidence);
        if (!outsideClip)
          failures.push(`clip sample ${sample.name} is inside ${contract.clippedBy?.key}`);
        if (maxChannelDelta > (sample.colorTolerance ?? contract.colorTolerance ?? 32)) {
          failures.push(
            `clipped image pixel ${sample.name} is ${JSON.stringify(actual)}, expected ${JSON.stringify(sample.expected)}`
          );
        }
      }
    }
  } catch (error) {
    failures.push(`could not inspect rendered image screenshot pixels: ${error.message}`);
  }
  return { ok: failures.length === 0, expected, observed, failures };
}

function checkThemeColorPixels(json, pngPath, contract) {
  const failures = [];
  const [viewportWidth, viewportHeight] = json.viewport ?? [];
  const observed = { screenshot: null, samples: [], regions: [] };
  const expected = contract.samples ?? [];
  const expectedRegions = contract.regions ?? [];
  let screenshot;
  try {
    screenshot = decodeRgbaPng(fs.readFileSync(pngPath));
    observed.screenshot = { width: screenshot.width, height: screenshot.height };
  } catch (error) {
    return {
      ok: false,
      expected,
      expectedRegions,
      observed,
      failures: [`could not inspect theme screenshot pixels: ${error.message}`],
    };
  }
  if (!Number.isFinite(viewportWidth) || !Number.isFinite(viewportHeight)) {
    failures.push('theme screenshot tree has no viewport dimensions');
    return { ok: false, expected, expectedRegions, observed, failures };
  }

  const scaleX = screenshot.width / viewportWidth;
  const scaleY = screenshot.height / viewportHeight;
  for (const sample of contract.samples ?? []) {
    const node =
      (json.accessibility && findKey(json.accessibility, sample.key)) ??
      (json.elements ?? []).find((element) => element.key === sample.key);
    const bounds = node?.bounds ?? node?.rect;
    const color = String(sample.color ?? '').match(
      /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})([\da-f]{2})?$/i
    );
    const expected = color
      ? [
          Number.parseInt(color[1], 16),
          Number.parseInt(color[2], 16),
          Number.parseInt(color[3], 16),
          color[4] ? Number.parseInt(color[4], 16) : 255,
        ]
      : null;
    if (
      !Array.isArray(bounds) ||
      bounds.length !== 4 ||
      !bounds.every(Number.isFinite) ||
      bounds[2] <= 0 ||
      bounds[3] <= 0
    ) {
      failures.push(`${sample.key} has no visible color-surface bounds`);
      continue;
    }
    if (!expected) {
      failures.push(`${sample.key} has an invalid expected color ${JSON.stringify(sample.color)}`);
      continue;
    }
    const position = sample.position ?? [0.5, 0.5];
    const x = Math.floor((bounds[0] + bounds[2] * position[0]) * scaleX);
    const y = Math.floor((bounds[1] + bounds[3] * position[1]) * scaleY);
    const actual = rgbaPixelAt(screenshot, x, y);
    const maxChannelDelta = Math.max(
      ...actual.map((channel, index) => Math.abs(channel - expected[index]))
    );
    const evidence = {
      key: sample.key,
      at: [x, y],
      expected,
      observed: actual,
      maxChannelDelta,
    };
    observed.samples.push(evidence);
    if (maxChannelDelta > (sample.tolerance ?? contract.tolerance ?? 8)) {
      failures.push(
        `${sample.key} pixel is ${JSON.stringify(actual)}, expected ${JSON.stringify(expected)} within ${sample.tolerance ?? contract.tolerance ?? 8}`
      );
    }
  }
  for (const region of expectedRegions) {
    const node =
      (json.accessibility && findKey(json.accessibility, region.key)) ??
      (json.elements ?? []).find((element) => element.key === region.key);
    const bounds = node?.bounds ?? node?.rect;
    const color = String(region.color ?? '').match(
      /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})([\da-f]{2})?$/i
    );
    const expectedColor = color
      ? [
          Number.parseInt(color[1], 16),
          Number.parseInt(color[2], 16),
          Number.parseInt(color[3], 16),
          color[4] ? Number.parseInt(color[4], 16) : 255,
        ]
      : null;
    if (
      !Array.isArray(bounds) ||
      bounds.length !== 4 ||
      !bounds.every(Number.isFinite) ||
      bounds[2] <= 0 ||
      bounds[3] <= 0
    ) {
      failures.push(`${region.key} has no visible color-region bounds`);
      continue;
    }
    if (!expectedColor) {
      failures.push(
        `${region.key} has an invalid expected region color ${JSON.stringify(region.color)}`
      );
      continue;
    }
    const sampleStepPx =
      Number.isInteger(region.sampleStepPx) && region.sampleStepPx > 0
        ? Math.min(region.sampleStepPx, 64)
        : 4;
    const tolerance = Number.isFinite(region.tolerance)
      ? Math.max(0, region.tolerance)
      : (contract.tolerance ?? 8);
    const minimumFraction = Number.isFinite(region.minimumFraction) ? region.minimumFraction : 0.75;
    const left = Math.max(0, Math.floor(bounds[0] * scaleX));
    const top = Math.max(0, Math.floor(bounds[1] * scaleY));
    const right = Math.min(screenshot.width, Math.ceil((bounds[0] + bounds[2]) * scaleX));
    const bottom = Math.min(screenshot.height, Math.ceil((bounds[1] + bounds[3]) * scaleY));
    let totalSamples = 0;
    let opaqueSamples = 0;
    let matchingSamples = 0;
    for (let y = top; y < bottom; y += sampleStepPx) {
      for (let x = left; x < right; x += sampleStepPx) {
        const actual = rgbaPixelAt(screenshot, x, y);
        totalSamples += 1;
        if (actual[3] < 250) continue;
        opaqueSamples += 1;
        const maxChannelDelta = Math.max(
          ...actual.map((channel, index) => Math.abs(channel - expectedColor[index]))
        );
        if (maxChannelDelta <= tolerance) matchingSamples += 1;
      }
    }
    const matchingFraction = opaqueSamples === 0 ? 0 : matchingSamples / opaqueSamples;
    const evidence = {
      key: region.key,
      bounds,
      expected: expectedColor,
      tolerance,
      sampleStepPx,
      totalSamples,
      opaqueSamples,
      matchingSamples,
      matchingFraction,
      minimumFraction,
    };
    observed.regions.push(evidence);
    if (!Number.isFinite(minimumFraction) || minimumFraction < 0 || minimumFraction > 1) {
      failures.push(`${region.key} has an invalid minimum fill fraction ${minimumFraction}`);
    } else if (matchingFraction < minimumFraction) {
      failures.push(
        `${region.key} fill matched ${(matchingFraction * 100).toFixed(1)}% of opaque samples (${matchingSamples}/${opaqueSamples}); expected at least ${(minimumFraction * 100).toFixed(1)}%`
      );
    }
  }
  return { ok: failures.length === 0, expected, expectedRegions, observed, failures };
}

function checkPdfTextGeometry(json, contract) {
  const failures = [];
  const nodeFor = (key) =>
    (json.accessibility && findKey(json.accessibility, key)) ??
    (json.elements ?? []).find((element) => element.key === key);
  const boundsFor = (node) => node?.bounds ?? node?.rect ?? null;
  const image = nodeFor(contract.imageKey);
  const imageBounds = boundsFor(image);
  const observed = { imageBounds, spans: [] };
  if (
    !Array.isArray(imageBounds) ||
    imageBounds.length !== 4 ||
    imageBounds[2] <= 0 ||
    imageBounds[3] <= 0
  ) {
    failures.push(`${contract.imageKey} has no usable rendered page bounds for PDF text placement`);
  }

  for (const spanContract of contract.spans ?? []) {
    const span = nodeFor(spanContract.key);
    const renderedSpan = (json.elements ?? []).find((element) => element.key === spanContract.key);
    const spanBounds = boundsFor(span);
    const label = String(span?.name ?? span?.label ?? span?.value ?? '');
    if (!span) failures.push(`missing selectable PDF text span ${spanContract.key}`);
    const expectedAccessibleRole = spanContract.accessibleRole ?? 'label';
    if (span?.role !== expectedAccessibleRole) {
      failures.push(
        `${spanContract.key} has accessible role ${span?.role ?? 'none'}, expected ${expectedAccessibleRole}`
      );
    }
    const expectedRenderedRole = spanContract.renderedRole ?? 'text';
    if (renderedSpan?.role !== expectedRenderedRole) {
      failures.push(
        `${spanContract.key} has rendered role ${renderedSpan?.role ?? 'none'}, expected ${expectedRenderedRole}`
      );
    }
    if (spanContract.includes && !label.includes(spanContract.includes)) {
      failures.push(
        `${spanContract.key} label ${JSON.stringify(label)} omits ${JSON.stringify(spanContract.includes)}`
      );
    }
    if (
      !Array.isArray(spanBounds) ||
      spanBounds.length !== 4 ||
      spanBounds[2] <= 0 ||
      spanBounds[3] <= 0
    ) {
      failures.push(`${spanContract.key} has no usable selectable text bounds`);
      continue;
    }
    if (
      !Array.isArray(imageBounds) ||
      imageBounds.length !== 4 ||
      imageBounds[2] <= 0 ||
      imageBounds[3] <= 0
    ) {
      continue;
    }
    const [pageLeft, pageTop, pageWidth, pageHeight] = imageBounds;
    const [spanLeft, spanTop, spanWidth, spanHeight] = spanBounds;
    const relativeBounds = {
      left: (spanLeft - pageLeft) / pageWidth,
      top: (spanTop - pageTop) / pageHeight,
      width: spanWidth / pageWidth,
      height: spanHeight / pageHeight,
    };
    const spanEvidence = {
      key: spanContract.key,
      accessibleRole: span?.role ?? null,
      renderedRole: renderedSpan?.role ?? null,
      label,
      bounds: spanBounds,
      relativeBounds,
    };
    observed.spans.push(spanEvidence);
    for (const axis of ['left', 'top', 'width', 'height']) {
      const range = spanContract.relativeBounds?.[axis];
      if (!Array.isArray(range) || range.length !== 2) continue;
      if (relativeBounds[axis] < range[0] || relativeBounds[axis] > range[1]) {
        failures.push(
          `${spanContract.key} ${axis} ratio ${relativeBounds[axis].toFixed(4)} is outside [${range.join(', ')}]`
        );
      }
    }
    const right = relativeBounds.left + relativeBounds.width;
    const bottom = relativeBounds.top + relativeBounds.height;
    if (
      relativeBounds.left < -0.01 ||
      relativeBounds.top < -0.01 ||
      right > 1.01 ||
      bottom > 1.01
    ) {
      failures.push(`${spanContract.key} falls outside its rendered PDF page`);
    }
  }
  return { ok: failures.length === 0, expected: contract, observed, failures };
}

function checkPdfTextSelectionPixels(json, pngPath, baselinePath, contract) {
  const failures = [];
  const node =
    (json.accessibility && findKey(json.accessibility, contract.spanKey)) ??
    (json.elements ?? []).find((element) => element.key === contract.spanKey);
  const bounds = node?.bounds ?? node?.rect ?? null;
  const observed = { spanKey: contract.spanKey, spanBounds: bounds, changedPixels: 0 };
  try {
    if (!Array.isArray(bounds) || bounds.length !== 4 || bounds[2] <= 0 || bounds[3] <= 0) {
      throw new Error(`${contract.spanKey} has no usable selectable text bounds`);
    }
    const actual = decodeRgbaPng(fs.readFileSync(pngPath));
    const baseline = decodeRgbaPng(fs.readFileSync(baselinePath));
    if (actual.width !== baseline.width || actual.height !== baseline.height) {
      throw new Error('selection and baseline screenshots have different dimensions');
    }
    const [viewportWidth, viewportHeight] = json.viewport ?? [];
    if (!(viewportWidth > 0 && viewportHeight > 0)) {
      throw new Error('selection screenshot tree has no viewport dimensions');
    }
    const scaleX = actual.width / viewportWidth;
    const scaleY = actual.height / viewportHeight;
    const [left, top, width, height] = bounds;
    const x0 = Math.max(0, Math.floor(left * scaleX));
    const y0 = Math.max(0, Math.floor(top * scaleY));
    const x1 = Math.min(actual.width, Math.ceil((left + width) * scaleX));
    const y1 = Math.min(actual.height, Math.ceil((top + height) * scaleY));
    let maxDelta = 0;
    for (let y = y0; y < y1; y += 1) {
      for (let x = x0; x < x1; x += 1) {
        const offset = (y * actual.width + x) * 4;
        const delta = Math.max(
          Math.abs(actual.rgba[offset] - baseline.rgba[offset]),
          Math.abs(actual.rgba[offset + 1] - baseline.rgba[offset + 1]),
          Math.abs(actual.rgba[offset + 2] - baseline.rgba[offset + 2])
        );
        if (delta <= 12) continue;
        observed.changedPixels += 1;
        maxDelta = Math.max(maxDelta, delta);
      }
    }
    observed.region = [x0, y0, Math.max(0, x1 - x0), Math.max(0, y1 - y0)];
    observed.maxChannelDelta = maxDelta;
    observed.baseline = path.basename(baselinePath);
    if (observed.changedPixels < contract.minimumChangedPixels) {
      failures.push(
        `drag selection changed ${observed.changedPixels} pixels inside ${contract.spanKey}, ` +
          `expected at least ${contract.minimumChangedPixels}`
      );
    }
  } catch (error) {
    failures.push(`could not inspect native PDF text selection pixels: ${error.message}`);
  }
  return { ok: failures.length === 0, expected: contract, observed, failures };
}

function checkArchivePreviewContract(accessibility, contract, label) {
  const failures = [];
  const root = accessibility ?? {};
  const nodes = collectA11yNodes(accessibility);
  const entries = nodes
    .filter((node) => /^archive-preview-entry-\d+$/.test(node.key ?? ''))
    .map((node) => ({
      index: Number(node.key.slice('archive-preview-entry-'.length)),
      role: node.role ?? null,
      label: String(node.name ?? ''),
    }))
    .sort((left, right) => left.index - right.index);
  if (entries.length !== contract.expectedRowCount) {
    failures.push(
      `${label} has ${entries.length} archive preview rows, expected ${contract.expectedRowCount}`
    );
  }
  if (contract.expectedIndices) {
    const actual = entries.map((entry) => entry.index);
    if (JSON.stringify(actual) !== JSON.stringify(contract.expectedIndices)) {
      failures.push(
        `${label} mounted archive row indices are ${JSON.stringify(actual)}, expected ${JSON.stringify(contract.expectedIndices)}`
      );
    }
  }
  for (const expected of contract.rows ?? []) {
    const observed = entries.find((entry) => entry.index === expected.index);
    if (!observed) {
      failures.push(`${label} is missing archive row index ${expected.index}`);
      continue;
    }
    if (observed.role !== 'list-item') {
      failures.push(
        `${label} archive row ${expected.index} role is ${observed.role ?? 'none'}, expected list-item`
      );
    }
    if (observed.label !== expected.label) {
      failures.push(
        `${label} archive row ${expected.index} label is ${JSON.stringify(observed.label)}, expected ${JSON.stringify(expected.label)}`
      );
    }
  }
  const summaryNode = findKey(root, 'archive-preview-summary');
  if (
    contract.summaryEquals !== undefined &&
    String(summaryNode?.name ?? '') !== contract.summaryEquals
  ) {
    failures.push(
      `${label} summary is ${JSON.stringify(summaryNode?.name ?? null)}, expected ${JSON.stringify(contract.summaryEquals)}`
    );
  }
  const statusNode = findKey(root, contract.statusKey);
  if (
    contract.statusEquals !== undefined &&
    String(statusNode?.name ?? '') !== contract.statusEquals
  ) {
    failures.push(
      `${label} state is ${JSON.stringify(statusNode?.name ?? null)}, expected ${JSON.stringify(contract.statusEquals)}`
    );
  }
  const errorNode = findKey(root, contract.errorKey);
  if (contract.errorNonEmpty && !String(errorNode?.name ?? '').trim()) {
    failures.push(`${label} archive error has no accessible detail`);
  }
  const moreNode = findKey(root, 'archive-preview-more');
  if (contract.moreEquals !== undefined && String(moreNode?.name ?? '') !== contract.moreEquals) {
    failures.push(
      `${label} remainder is ${JSON.stringify(moreNode?.name ?? null)}, expected ${JSON.stringify(contract.moreEquals)}`
    );
  }
  const staleLabels = (contract.absentNames ?? []).flatMap((name) =>
    entries.some((entry) => entry.label.includes(name)) ? [name] : []
  );
  for (const name of staleLabels)
    failures.push(`${label} still lists stale archive member ${name}`);
  return {
    ok: failures.length === 0,
    summary: summaryNode?.name ?? null,
    state: statusNode?.name ?? null,
    rows: entries,
    remainder: moreNode?.name ?? null,
    failures,
  };
}

function collectStateNodes(node, state, matches = []) {
  if ((node.states ?? []).includes(state)) matches.push(node);
  for (const child of node.children ?? []) collectStateNodes(child, state, matches);
  return matches;
}

function fixtureEnvironment(fixtureRoot, isolateUserRoots = false) {
  const isolatedHome = path.join(fixtureRoot, 'isolated-home');
  if (!isolateUserRoots) return { isolatedHome, env: process.env };
  const profileRoot = path.join(fixtureRoot, 'profile');
  const env = {
    ...process.env,
    HOME: isolatedHome,
    USERPROFILE: isolatedHome,
    XDG_CONFIG_HOME: path.join(profileRoot, 'xdg-config'),
    XDG_DATA_HOME: path.join(profileRoot, 'xdg-data'),
    XDG_CACHE_HOME: path.join(profileRoot, 'xdg-cache'),
    XDG_STATE_HOME: path.join(profileRoot, 'xdg-state'),
    APPDATA: path.join(profileRoot, 'AppData', 'Roaming'),
    LOCALAPPDATA: path.join(profileRoot, 'AppData', 'Local'),
  };
  if (process.platform === 'win32') {
    const parsedHome = path.parse(isolatedHome);
    env.HOMEDRIVE = parsedHome.root.replace(/[\\/]+$/, '');
    env.HOMEPATH = path.relative(parsedHome.root, isolatedHome);
  }
  return { isolatedHome, env };
}

function isolatedGitEnvironment(env, fixtureRoot) {
  const isolated = Object.fromEntries(
    Object.entries(env).filter(([key]) => !key.toUpperCase().startsWith('GIT_'))
  );
  Object.assign(isolated, {
    GIT_CONFIG_NOSYSTEM: '1',
    GIT_CONFIG_GLOBAL: path.join(fixtureRoot, 'git-global-config'),
    GIT_CEILING_DIRECTORIES: fs.realpathSync(fixtureRoot),
    GIT_TERMINAL_PROMPT: '0',
  });
  return isolated;
}

function checkGitStatusContract(fixtureRoot, contract, label) {
  const failures = [];
  if (!contract)
    return { ok: false, evidence: null, failures: [`${label} has no Git status contract`] };
  const root = path.resolve(fixtureRoot);
  const manifestPath = path.join(root, 'git-status-fixture.json');
  let manifest;
  try {
    manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
  } catch (error) {
    return {
      ok: false,
      evidence: null,
      failures: [`${label} Git fixture manifest is unreadable: ${error.message}`],
    };
  }
  try {
    const rootStats = fs.lstatSync(root);
    if (!rootStats.isDirectory() || rootStats.isSymbolicLink()) {
      throw new Error('fixture root is not a real directory');
    }
    const realRoot = fs.realpathSync(root);
    const repoRoot = path.resolve(root, ...manifest.repoRelativePath.split('/'));
    const realRepo = fs.realpathSync(repoRoot);
    const repoRelative = path.relative(realRoot, realRepo);
    if (
      !repoRelative ||
      repoRelative === '..' ||
      repoRelative.startsWith(`..${path.sep}`) ||
      path.isAbsolute(repoRelative)
    ) {
      throw new Error('Git repository escaped the allocated fixture root');
    }
    const repoStats = fs.lstatSync(repoRoot);
    const gitStats = fs.lstatSync(path.join(repoRoot, '.git'));
    if (!repoStats.isDirectory() || repoStats.isSymbolicLink()) {
      throw new Error('Git repository root is not a real directory');
    }
    if (!gitStats.isDirectory() || gitStats.isSymbolicLink()) {
      throw new Error('Git metadata is not a real directory inside the temporary repository');
    }
    const globalConfigPath = path.resolve(root, manifest.globalConfigRelativePath);
    if (fs.readFileSync(globalConfigPath, 'utf8') !== '') {
      throw new Error('isolated Git global config is not empty');
    }
    const env = isolatedGitEnvironment(process.env, root);
    const runGit = (args, allowNonzero = false, cwd = repoRoot) => {
      const result = spawnSync('git', args, {
        cwd,
        env,
        encoding: 'buffer',
        shell: false,
        windowsHide: true,
        stdio: 'pipe',
        maxBuffer: maxOutputBytes,
      });
      if (result.error || (!allowNonzero && result.status !== 0)) {
        throw new Error(
          `git ${args.join(' ')} failed: ${result.error?.message ?? result.status}; ${result.stderr?.toString('utf8').trim() ?? ''}`
        );
      }
      return result;
    };
    const statusRun = runGit(['status', '--porcelain=v1', '-z', '--untracked-files=all']);
    const actualRecords = (statusRun.stdout ?? Buffer.alloc(0))
      .toString('utf8')
      .split('\0')
      .filter(Boolean)
      .map((record) => ({
        xy: record.slice(0, 2),
        path:
          process.platform === 'win32' ? record.slice(3).replaceAll('\\', '/') : record.slice(3),
      }));
    const actualPorcelain = Object.fromEntries(
      actualRecords.map((record) => [record.path, record.xy])
    );
    const expectedEntries = Object.entries(contract.porcelain ?? {}).sort(([left], [right]) =>
      left.localeCompare(right)
    );
    const actualEntries = Object.entries(actualPorcelain).sort(([left], [right]) =>
      left.localeCompare(right)
    );
    if (JSON.stringify(actualEntries) !== JSON.stringify(expectedEntries)) {
      failures.push(
        `${label} Git porcelain paths/statuses are ${JSON.stringify(actualPorcelain)}, expected ${JSON.stringify(contract.porcelain)}`
      );
    }
    const branch = runGit(['rev-parse', '--abbrev-ref', 'HEAD']).stdout.toString('utf8').trim();
    if (branch !== contract.branch || branch !== manifest.branch) {
      failures.push(
        `${label} Git branch is ${JSON.stringify(branch)}, expected ${JSON.stringify(contract.branch)}`
      );
    }
    const head = runGit(['rev-parse', 'HEAD']).stdout.toString('utf8').trim();
    if (head !== manifest.head)
      failures.push(`${label} Git HEAD changed from the fixture's initial commit`);

    const nonRepositoryRoot = path.resolve(root, ...manifest.nonRepositoryRelativePath.split('/'));
    const realNonRepository = fs.realpathSync(nonRepositoryRoot);
    const nonRepositoryRelative = path.relative(realRoot, realNonRepository);
    if (
      !nonRepositoryRelative ||
      nonRepositoryRelative === '..' ||
      nonRepositoryRelative.startsWith(`..${path.sep}`) ||
      path.isAbsolute(nonRepositoryRelative)
    ) {
      throw new Error('non-repository fixture path escaped the allocated fixture root');
    }
    const nonRepositoryStats = fs.lstatSync(nonRepositoryRoot);
    if (!nonRepositoryStats.isDirectory() || nonRepositoryStats.isSymbolicLink()) {
      throw new Error('non-repository fixture path is not a real directory');
    }
    const nonRepositoryProbe = runGit(['rev-parse', '--show-toplevel'], true, nonRepositoryRoot);
    if (nonRepositoryProbe.error) {
      throw new Error(
        `Git non-repository probe could not start: ${nonRepositoryProbe.error.message}`
      );
    }
    if (nonRepositoryProbe.status === 0) {
      failures.push(
        `${label} non-repository fixture unexpectedly resolves to Git root ${nonRepositoryProbe.stdout.toString('utf8').trim()}`
      );
    }

    const ignoredVerified = [];
    for (const relativePath of contract.ignored ?? []) {
      const ignored = runGit(['check-ignore', '--quiet', '--', relativePath], true);
      if (ignored.status !== 0)
        failures.push(`${label} ${JSON.stringify(relativePath)} is not ignored by Git`);
      if (Object.hasOwn(actualPorcelain, relativePath)) {
        failures.push(
          `${label} ignored file ${JSON.stringify(relativePath)} appeared in porcelain status`
        );
      }
      ignoredVerified.push(relativePath);
    }
    const cleanVerified = [];
    for (const relativePath of contract.clean ?? []) {
      const tracked = runGit(['ls-files', '--error-unmatch', '--', relativePath], true);
      if (tracked.status !== 0)
        failures.push(`${label} clean fixture ${JSON.stringify(relativePath)} is not tracked`);
      if (Object.hasOwn(actualPorcelain, relativePath)) {
        failures.push(
          `${label} clean tracked file ${JSON.stringify(relativePath)} has a Git status`
        );
      }
      cleanVerified.push(relativePath);
    }
    for (const [relativePath, expectedContents] of Object.entries(contract.contents ?? {})) {
      const target = path.resolve(repoRoot, ...relativePath.split('/'));
      const relativeTarget = path.relative(repoRoot, target);
      if (
        relativeTarget === '..' ||
        relativeTarget.startsWith(`..${path.sep}`) ||
        path.isAbsolute(relativeTarget)
      ) {
        failures.push(`${label} content assertion escaped the Git fixture: ${relativePath}`);
        continue;
      }
      try {
        const stats = fs.lstatSync(target);
        if (!stats.isFile() || stats.isSymbolicLink()) {
          failures.push(
            `${label} expected a regular fixture file at ${JSON.stringify(relativePath)}`
          );
          continue;
        }
        const contents = fs.readFileSync(target, 'utf8');
        if (contents !== expectedContents) {
          failures.push(`${label} file ${JSON.stringify(relativePath)} has unexpected bytes`);
        }
      } catch (error) {
        failures.push(
          `${label} file ${JSON.stringify(relativePath)} could not be read: ${error.message}`
        );
      }
    }
    for (const [relativePath, status] of Object.entries(contract.porcelain ?? {})) {
      if (!status.includes('D')) continue;
      const target = path.resolve(repoRoot, ...relativePath.split('/'));
      if (fs.existsSync(target))
        failures.push(`${label} Git-deleted path ${JSON.stringify(relativePath)} still exists`);
    }
    const evidence = {
      repository: manifest.repoRelativePath,
      branch,
      head,
      porcelain: actualRecords,
      ignoredVerified,
      cleanVerified,
      contentsVerified: Object.keys(contract.contents ?? {}).length,
      fixtureBoundaryVerified: true,
      globalConfigIsolated: true,
      nonRepositoryDiscoveryStopped: true,
    };
    return { ok: failures.length === 0, evidence, failures };
  } catch (error) {
    failures.push(`${label} Git fixture integrity check failed: ${error.message}`);
    return { ok: false, evidence: null, failures };
  }
}

function checkInboundClipboardFixture(fixtureRoot, contract, label) {
  const failures = [];
  const root = path.resolve(fixtureRoot);
  const evidence = {
    schemaVersion: null,
    operation: contract?.operation ?? null,
    paths: [],
    fixtureRoot: '<fixture-root>',
    valid: false,
  };
  if (
    !contract ||
    !['copy', 'cut'].includes(contract.operation) ||
    !Array.isArray(contract.paths) ||
    contract.paths.some((relativePath) => typeof relativePath !== 'string')
  ) {
    return {
      ok: false,
      evidence,
      failures: [`${label} has an invalid inbound clipboard contract`],
    };
  }
  try {
    const rootStats = fs.lstatSync(root);
    if (!rootStats.isDirectory() || rootStats.isSymbolicLink()) {
      throw new Error('fixture root is not a real directory');
    }
    const realRoot = fs.realpathSync(root);
    const manifestPath = path.join(root, 'inbound-clipboard.json');
    const manifestStats = fs.lstatSync(manifestPath);
    if (!manifestStats.isFile() || manifestStats.isSymbolicLink()) {
      throw new Error('inbound clipboard manifest is not a regular fixture file');
    }
    const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
    evidence.schemaVersion = manifest.schemaVersion ?? null;
    if (manifest.schemaVersion !== 1) {
      failures.push(`${label} clipboard manifest schemaVersion is not 1`);
    }
    if (manifest.operation !== contract.operation) {
      failures.push(
        `${label} clipboard operation is ${JSON.stringify(manifest.operation)}, expected ${JSON.stringify(contract.operation)}`
      );
    }
    if (JSON.stringify(manifest.paths) !== JSON.stringify(contract.paths)) {
      failures.push(
        `${label} clipboard paths are ${JSON.stringify(manifest.paths)}, expected ${JSON.stringify(contract.paths)}`
      );
    }
    const seen = new Set();
    for (const relativePath of contract.paths) {
      const components = relativePath.split('/');
      if (
        !relativePath ||
        path.isAbsolute(relativePath) ||
        path.win32.isAbsolute(relativePath) ||
        components.some((component) => !component || component === '.' || component === '..')
      ) {
        throw new Error(`clipboard source is not a canonical root-relative path: ${relativePath}`);
      }
      if (seen.has(relativePath)) {
        throw new Error(`clipboard source path is duplicated: ${relativePath}`);
      }
      seen.add(relativePath);
      const target = path.resolve(root, ...components);
      const relativeTarget = path.relative(root, target);
      if (
        !relativeTarget ||
        relativeTarget === '..' ||
        relativeTarget.startsWith(`..${path.sep}`) ||
        path.isAbsolute(relativeTarget)
      ) {
        throw new Error(`clipboard source escaped fixture root: ${relativePath}`);
      }
      const targetStats = fs.lstatSync(target);
      const realTarget = fs.realpathSync(target);
      const realRelativeTarget = path.relative(realRoot, realTarget);
      if (
        !targetStats.isFile() ||
        targetStats.isSymbolicLink() ||
        !realRelativeTarget ||
        realRelativeTarget === '..' ||
        realRelativeTarget.startsWith(`..${path.sep}`) ||
        path.isAbsolute(realRelativeTarget)
      ) {
        throw new Error(
          `clipboard source is not a regular file inside fixture root: ${relativePath}`
        );
      }
      const bytes = fs.readFileSync(target);
      evidence.paths.push({
        path: relativePath,
        bytes: bytes.length,
        sha256: createHash('sha256').update(bytes).digest('hex'),
      });
    }
    evidence.valid = failures.length === 0;
  } catch (error) {
    failures.push(`${label} clipboard fixture integrity check failed: ${error.message}`);
  }
  return { ok: failures.length === 0, evidence, failures };
}

function checkInboundClipboardFixtureAbsent(fixtureRoot, label) {
  const failures = [];
  const root = path.resolve(fixtureRoot);
  const evidence = {
    fixtureMode: true,
    manifestPresent: null,
    sourceDirectoryEntries: [],
    fixtureRoot: '<fixture-root>',
    valid: false,
  };
  try {
    const rootStats = fs.lstatSync(root);
    if (!rootStats.isDirectory() || rootStats.isSymbolicLink()) {
      throw new Error('fixture root is not a real directory');
    }
    const manifestPath = path.join(root, 'inbound-clipboard.json');
    try {
      fs.lstatSync(manifestPath);
      evidence.manifestPresent = true;
      failures.push(`${label} unexpectedly created an inbound clipboard manifest`);
    } catch (error) {
      if (error.code !== 'ENOENT') throw error;
      evidence.manifestPresent = false;
    }
    const sourceDirectory = path.join(root, 'isolated-home', 'Clipboard Sources');
    const sourceStats = fs.lstatSync(sourceDirectory);
    if (!sourceStats.isDirectory() || sourceStats.isSymbolicLink()) {
      throw new Error('clipboard source directory is not a real fixture directory');
    }
    const sourceEntries = fs.readdirSync(sourceDirectory).sort();
    evidence.sourceDirectoryEntries = sourceEntries;
    if (sourceEntries.length !== 0) {
      failures.push(`${label} no-payload source directory is not empty`);
    }
    evidence.valid = failures.length === 0;
  } catch (error) {
    failures.push(`${label} no-payload fixture integrity check failed: ${error.message}`);
  }
  return { ok: failures.length === 0, evidence, failures };
}

function prepareBrowserFixture(failures, fixtureRunRoot, caseName, inboundClipboardPayload) {
  let fixtureRoot;
  try {
    fixtureRoot = fs.mkdtempSync(path.join(fixtureRunRoot, `${caseName}-`));
  } catch (error) {
    failures.push(`prepare browser fixture: could not allocate ${caseName}: ${error.message}`);
    return null;
  }
  const scriptPath = path.join(interactionScriptDir, 'prepare-shell-fixture.mjs');
  const args = [scriptPath, fixtureRoot, caseName];
  if (inboundClipboardPayload !== undefined) {
    args.push(JSON.stringify(inboundClipboardPayload));
  }
  const run = spawnSync(process.execPath, args, {
    cwd: root,
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout: 20_000,
    maxBuffer: maxOutputBytes,
  });
  const error = describeRunFailure(run, 'prepare browser fixture');
  if (error) failures.push(error);
  return error === null ? fixtureRoot : null;
}

function runWithFixtureSettingsWriteFailure(scenario, fixtureRoot, launch, preflight = null) {
  if (scenario.fixtureSettingsWriteFailure !== true) {
    return { run: launch(), settingsWriteFailureEvidence: null };
  }
  const profilePath = path.join(fixtureRoot, 'profile');
  const requestedSettingsFile = scenario.fixtureSettingsWriteFailureFile ?? 'settings.v4.json';
  const allowedSettingsFiles = new Set(['settings.v4.json', 'home-settings.v4.json']);
  const settingsFile = allowedSettingsFiles.has(requestedSettingsFile)
    ? requestedSettingsFile
    : 'settings.v4.json';
  const settingsPath = path.join(profilePath, settingsFile);
  const targetPath = process.platform === 'win32' ? settingsPath : profilePath;
  const targetName = process.platform === 'win32' ? `profile/${settingsFile}` : 'profile';
  const evidence = {
    target: targetName,
    targetFile: `profile/${settingsFile}`,
    platform: process.platform,
    originalMode: null,
    injectedMode: null,
    applied: false,
    restored: false,
    preflight: null,
  };
  const profileSettingsHashes = () => {
    const hashes = {};
    for (const filename of ['settings.v4.json', 'home-settings.v4.json']) {
      const filenamePath = path.join(profilePath, filename);
      if (!fs.existsSync(filenamePath)) continue;
      const fileStat = fs.lstatSync(filenamePath);
      if (!fileStat.isFile() || fileStat.isSymbolicLink()) {
        throw new Error(`private ${filename} is not a regular file`);
      }
      hashes[filename] = createHash('sha256').update(fs.readFileSync(filenamePath)).digest('hex');
    }
    return hashes;
  };
  let run;
  let originalMode = null;
  try {
    if (!allowedSettingsFiles.has(requestedSettingsFile)) {
      throw new Error(`unsupported settings failure target: ${requestedSettingsFile}`);
    }
    const profileStat = fs.lstatSync(profilePath);
    if (!profileStat.isDirectory() || profileStat.isSymbolicLink()) {
      throw new Error('private profile is not a real directory');
    }
    if (process.platform === 'win32' && !fs.lstatSync(settingsPath).isFile()) {
      throw new Error('private settings file is not a regular file');
    }
    if (scenario.fixtureSettingsWriteFailurePreflightScript) {
      if (typeof preflight !== 'function') {
        throw new Error('settings write failure preflight runner was not provided');
      }
      const preflightRun = preflight(scenario.fixtureSettingsWriteFailurePreflightScript);
      const preflightError = describeRunFailure(
        preflightRun,
        'settings profile migration preflight'
      );
      const homeSettingsPath = path.join(profilePath, 'home-settings.v4.json');
      const initializedFiles = Object.fromEntries(
        [
          ['settings.v4.json', path.join(profilePath, 'settings.v4.json')],
          ['home-settings.v4.json', homeSettingsPath],
        ].map(([filename, filenamePath]) => {
          let regularFile = false;
          if (fs.existsSync(filenamePath)) {
            const stat = fs.lstatSync(filenamePath);
            regularFile = stat.isFile() && !stat.isSymbolicLink();
          }
          return [filename, regularFile];
        })
      );
      const initialized = Object.values(initializedFiles).every(Boolean);
      evidence.preflight = {
        script: scenario.fixtureSettingsWriteFailurePreflightScript,
        exitCode: preflightRun?.status ?? null,
        initialized,
        settingsFile: initializedFiles['settings.v4.json'],
        homeSettingsFile: initializedFiles['home-settings.v4.json'],
        files: initializedFiles,
        ...(preflightError ? { error: preflightError } : {}),
      };
      if (preflightError || !initialized) {
        throw new Error(preflightError ?? 'v4 settings profile was not initialized');
      }
    }
    if (scenario.fixtureSettingsWriteFailurePreserveProfileBytes === true) {
      evidence.profileSettingsSha256BeforeFailure = profileSettingsHashes();
    }
    originalMode = fs.statSync(targetPath).mode & 0o777;
    const injectedMode = originalMode & ~0o222;
    evidence.originalMode = `0${originalMode.toString(8)}`;
    evidence.injectedMode = `0${injectedMode.toString(8)}`;
    fs.chmodSync(targetPath, injectedMode);
    evidence.applied = true;
  } catch (error) {
    evidence.setupError = error.message;
  }
  if (evidence.applied) {
    try {
      run = launch();
    } catch (error) {
      run = { error };
      evidence.launchError = error.message;
    } finally {
      try {
        fs.chmodSync(targetPath, originalMode);
        evidence.restored = true;
        evidence.restoredMode = `0${(fs.statSync(targetPath).mode & 0o777).toString(8)}`;
      } catch (error) {
        evidence.restoreError = error.message;
      }
      if (scenario.fixtureSettingsWriteFailurePreserveProfileBytes === true) {
        try {
          evidence.profileSettingsSha256AfterFailure = profileSettingsHashes();
          evidence.profileBytesPreserved =
            JSON.stringify(evidence.profileSettingsSha256AfterFailure) ===
            JSON.stringify(evidence.profileSettingsSha256BeforeFailure);
        } catch (error) {
          evidence.profileBytesPreserved = false;
          evidence.profileBytesError = error.message;
        }
      }
    }
  } else {
    run = { error: new Error(evidence.setupError ?? 'permission change was not applied') };
  }
  return { run, settingsWriteFailureEvidence: evidence };
}

function normalizeFixturePaths(value, fixtureRoot) {
  if (typeof value === 'string') return value.split(fixtureRoot).join('<fixture-root>');
  if (Array.isArray(value)) return value.map((child) => normalizeFixturePaths(child, fixtureRoot));
  if (value && typeof value === 'object') {
    for (const [key, child] of Object.entries(value)) {
      value[key] = normalizeFixturePaths(child, fixtureRoot);
    }
  }
  return value;
}

function checkRuneDragTrace(tracePath, fixtureRoot, contract, label) {
  const failures = [];
  if (!tracePath || !fs.existsSync(tracePath)) {
    return { failures: [`${label} did not produce Rune trace output`], evidence: null };
  }
  const events = [];
  const lines = fs.readFileSync(tracePath, 'utf8').split(/\r?\n/).filter(Boolean);
  for (let index = 0; index < lines.length; index += 1) {
    let line;
    try {
      line = JSON.parse(lines[index]);
    } catch (error) {
      failures.push(`${label} trace line ${index + 1} is invalid JSON: ${error.message}`);
      continue;
    }
    if (Array.isArray(line.ev))
      events.push(...line.ev.filter((event) => typeof event === 'string'));
  }
  const expanded = (value) => expandFixtureSetting(value, fixtureRoot);
  for (const event of contract?.requiredEvents ?? []) {
    if (!events.includes(expanded(event))) {
      failures.push(`${label} trace is missing event ${JSON.stringify(event)}`);
    }
  }
  for (const fragment of contract?.requiredEventFragments ?? []) {
    if (!events.some((event) => event.includes(expanded(fragment)))) {
      failures.push(`${label} trace has no event containing ${JSON.stringify(fragment)}`);
    }
  }
  for (const fragment of contract?.forbiddenEventFragments ?? []) {
    if (events.some((event) => event.includes(expanded(fragment)))) {
      failures.push(`${label} trace contains forbidden event fragment ${JSON.stringify(fragment)}`);
    }
  }
  const offerEvents = events.filter((event) => event.startsWith('iyeris-drag-offer:'));
  const expectedOffers = contract?.dragOffersExactly;
  if (expectedOffers) {
    if (offerEvents.length !== expectedOffers.length) {
      failures.push(
        `${label} trace records ${offerEvents.length} drag offers, expected ${expectedOffers.length}`
      );
    }
    const canonicalPaths = (paths) => [...paths].map(expanded).sort();
    const actualOffers = offerEvents.map((event) => {
      try {
        const paths = JSON.parse(event.slice('iyeris-drag-offer:'.length));
        if (!Array.isArray(paths) || paths.some((item) => typeof item !== 'string')) {
          throw new Error('offer payload is not a string array');
        }
        for (const item of paths) {
          const relative = path.relative(fixtureRoot, path.resolve(item));
          if (
            !relative ||
            relative === '..' ||
            relative.startsWith(`..${path.sep}`) ||
            path.isAbsolute(relative)
          ) {
            throw new Error('offer path escapes the private fixture root');
          }
        }
        return paths;
      } catch (error) {
        failures.push(`${label} has an invalid native drag offer marker: ${error.message}`);
        return null;
      }
    });
    const unmatched = [...actualOffers];
    for (const expected of expectedOffers) {
      const wanted = canonicalPaths(expected);
      const index = unmatched.findIndex(
        (paths) => paths && JSON.stringify([...paths].sort()) === JSON.stringify(wanted)
      );
      if (index < 0) {
        failures.push(`${label} drag offer paths do not match ${JSON.stringify(wanted)}`);
      } else {
        const matched = unmatched.splice(index, 1)[0];
        if (new Set(matched).size !== matched.length) {
          failures.push(`${label} drag offer contains a duplicate path`);
        }
      }
    }
  }
  const dropEvents = events.filter((event) => event.startsWith('iyeris-file-drop:'));
  const expectedDrops = contract?.fileDropsExactly;
  if (expectedDrops) {
    if (dropEvents.length !== expectedDrops.length) {
      failures.push(
        `${label} trace records ${dropEvents.length} accepted file drops, expected ${expectedDrops.length}`
      );
    }
    const unmatched = [...dropEvents];
    for (const expected of expectedDrops) {
      const destination = expanded(expected.destination);
      const sources = expected.sources.map(expanded).sort();
      const index = unmatched.findIndex((event) => {
        const separator = event.indexOf(':', 'iyeris-file-drop:'.length);
        if (separator < 0) return false;
        const operation = event.slice('iyeris-file-drop:'.length, separator);
        try {
          const payload = JSON.parse(event.slice(separator + 1));
          return (
            operation === expected.operation &&
            payload.destination === destination &&
            Array.isArray(payload.sources) &&
            JSON.stringify([...payload.sources].sort()) === JSON.stringify(sources)
          );
        } catch {
          return false;
        }
      });
      if (index < 0) {
        failures.push(
          `${label} accepted drop differs from ${JSON.stringify({ operation: expected.operation, destination, sources })}`
        );
      } else {
        unmatched.splice(index, 1);
      }
    }
  }
  return {
    failures,
    evidence: {
      artifact: path.basename(tracePath),
      frameLines: lines.length,
      eventCount: events.length,
      events: normalizeFixturePaths(events, fixtureRoot),
    },
  };
}

function checkChecksumAudit(run, expected, label, failures) {
  const marker = '[IYERIS_CHECKSUM_AUDIT] ';
  const lines = String(run?.stderr ?? '')
    .split(/\r?\n/)
    .filter((line) => line.startsWith(marker));
  if (lines.length !== 1) {
    failures.push(`${label} emitted ${lines.length} checksum audit records, expected exactly one`);
    return null;
  }
  let audit;
  try {
    audit = JSON.parse(lines[0].slice(marker.length));
  } catch (error) {
    failures.push(`${label} checksum audit is invalid JSON: ${error.message}`);
    return null;
  }
  for (const [key, value] of Object.entries(expected)) {
    if (JSON.stringify(audit?.[key]) !== JSON.stringify(value)) {
      failures.push(
        `${label} checksum audit ${key} is ${JSON.stringify(audit?.[key])}, expected ${JSON.stringify(value)}`
      );
    }
  }
  return audit;
}

function normalizedFixtureSetting(value, fixtureRoot) {
  if (Array.isArray(value)) return value.map((item) => normalizedFixtureSetting(item, fixtureRoot));
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.entries(value).map(([key, item]) => [key, normalizedFixtureSetting(item, fixtureRoot)])
    );
  }
  if (typeof value === 'string' && (path.isAbsolute(value) || path.win32.isAbsolute(value))) {
    return path.relative(fixtureRoot, value).split(path.sep).join('/');
  }
  return value;
}

function canonicalJsonValue(value) {
  if (Array.isArray(value)) return value.map(canonicalJsonValue);
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((key) => [key, canonicalJsonValue(value[key])])
    );
  }
  return value;
}

function jsonValuesEqual(left, right) {
  return JSON.stringify(canonicalJsonValue(left)) === JSON.stringify(canonicalJsonValue(right));
}

function expandFixtureSetting(value, fixtureRoot) {
  if (typeof value === 'string') return value.replaceAll('<fixture-root>', fixtureRoot);
  if (Array.isArray(value)) return value.map((item) => expandFixtureSetting(item, fixtureRoot));
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.entries(value).map(([key, item]) => [key, expandFixtureSetting(item, fixtureRoot)])
    );
  }
  return value;
}

function compareSavedSettings(fixtureRoot, fileName, expected) {
  const settingsPath = path.join(fixtureRoot, 'profile', fileName);
  const actual = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
  const differences = [];
  for (const [key, expectedValue] of Object.entries(expected)) {
    const actualValue = normalizedFixtureSetting(actual[key], fixtureRoot);
    if (!jsonValuesEqual(actualValue, expectedValue)) {
      differences.push(
        `${key} is ${JSON.stringify(actualValue)}, expected ${JSON.stringify(expectedValue)}`
      );
    }
  }
  return differences;
}

function compareFolderIconSettings(fixtureRoot, expected) {
  const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
  const actualSettings = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
  const actual = Object.fromEntries(
    Object.entries(actualSettings.folderIcons ?? {})
      .map(([folderPath, icon]) => [
        path.relative(fixtureRoot, folderPath).split(path.sep).join('/'),
        icon,
      ])
      .sort(([left], [right]) => left.localeCompare(right))
  );
  const expectedSorted = Object.fromEntries(
    Object.entries(expected).sort(([left], [right]) => left.localeCompare(right))
  );
  const failures = jsonValuesEqual(actual, expectedSorted)
    ? []
    : [
        `folder icon settings are ${JSON.stringify(actual)}, expected ${JSON.stringify(expectedSorted)}`,
      ];
  return { ok: failures.length === 0, actual, expected: expectedSorted, failures };
}

function snapshotFixtureTree(fixtureRoot, relativeDirectory, { ignoreFileCtime = false } = {}) {
  const root = path.resolve(fixtureRoot);
  const directory = path.resolve(root, relativeDirectory);
  const realRoot = fs.realpathSync(root);
  const realDirectory = fs.realpathSync(directory);
  const relativeRealPath = path.relative(realRoot, realDirectory);
  if (
    !relativeRealPath ||
    relativeRealPath === '..' ||
    relativeRealPath.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relativeRealPath)
  ) {
    throw new Error('Snapshot directory must be below the fixture root');
  }
  const entries = [];
  const visit = (absolutePath, relativePath) => {
    const stats = fs.lstatSync(absolutePath);
    if (stats.isSymbolicLink()) {
      entries.push({
        path: relativePath,
        type: 'symlink',
        target: fs.readlinkSync(absolutePath),
        mtimeMs: stats.mtimeMs,
        ctimeMs: stats.ctimeMs,
        mode: stats.mode & 0o777,
      });
      return;
    }
    if (stats.isDirectory()) {
      entries.push({
        path: relativePath,
        type: 'directory',
        mtimeMs: stats.mtimeMs,
        ctimeMs: stats.ctimeMs,
        mode: stats.mode & 0o777,
      });
      for (const name of fs.readdirSync(absolutePath).sort()) {
        visit(path.join(absolutePath, name), path.posix.join(relativePath, name));
      }
      return;
    }
    if (stats.isFile()) {
      const bytes = fs.readFileSync(absolutePath);
      const entry = {
        path: relativePath,
        type: 'file',
        size: bytes.length,
        sha256: createHash('sha256').update(bytes).digest('hex'),
        mtimeMs: stats.mtimeMs,
        mode: stats.mode & 0o777,
      };
      if (!ignoreFileCtime) entry.ctimeMs = stats.ctimeMs;
      entries.push(entry);
      return;
    }
    entries.push({
      path: relativePath,
      type: 'other',
      mtimeMs: stats.mtimeMs,
      ctimeMs: stats.ctimeMs,
      mode: stats.mode & 0o777,
    });
  };
  visit(directory, relativeDirectory.split(path.sep).join('/'));
  return entries;
}

function checkGlobalIndexFixture(fixtureRoot, contract) {
  const indexPath = path.join(fixtureRoot, 'profile', 'file-index.json');
  if (contract.absent) {
    if (fs.existsSync(indexPath)) {
      return {
        ok: false,
        evidence: { path: 'profile/file-index.json', exists: true },
        failure: 'fixture index cache remained after indexing was disabled',
      };
    }
    return { ok: true, evidence: { path: 'profile/file-index.json', exists: false } };
  }

  try {
    const realFixtureRoot = fs.realpathSync(fixtureRoot);
    const indexBytes = fs.readFileSync(indexPath);
    const data = JSON.parse(indexBytes.toString('utf8'));
    const indexedRoots = data.metadata?.indexedRoots;
    if (!Array.isArray(indexedRoots)) throw new Error('metadata.indexedRoots is missing');
    const normalizedRoots = indexedRoots.map((root) => {
      if (typeof root !== 'string' || !path.isAbsolute(root)) {
        throw new Error(`index root is not absolute: ${String(root)}`);
      }
      const realRoot = fs.realpathSync(root);
      const relative = path.relative(realFixtureRoot, realRoot);
      if (
        !relative ||
        relative === '..' ||
        relative.startsWith(`..${path.sep}`) ||
        path.isAbsolute(relative)
      ) {
        throw new Error(`index root escaped fixture root: ${root}`);
      }
      if (!fs.statSync(realRoot).isDirectory())
        throw new Error(`index root is not a directory: ${root}`);
      return relative.split(path.sep).join('/');
    });
    const expectedRoots = [...contract.indexedRoots].sort();
    const actualRoots = [...normalizedRoots].sort();
    if (JSON.stringify(actualRoots) !== JSON.stringify(expectedRoots)) {
      throw new Error(
        `indexed roots are ${JSON.stringify(actualRoots)}, expected ${JSON.stringify(expectedRoots)}`
      );
    }
    const allowedRoots = expectedRoots.map((relative) => path.resolve(fixtureRoot, relative));
    const entries = Array.isArray(data.index) ? data.index : [];
    const relativeEntries = [];
    for (const entry of entries) {
      if (typeof entry.path !== 'string' || !path.isAbsolute(entry.path)) {
        throw new Error(`indexed entry has a non-absolute path: ${String(entry.path)}`);
      }
      const entryPath = path.resolve(entry.path);
      const underAllowedRoot = allowedRoots.some((allowedRoot) => {
        const relative = path.relative(allowedRoot, entryPath);
        return (
          relative === '' ||
          (relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative))
        );
      });
      if (!underAllowedRoot)
        throw new Error(`indexed entry escaped configured roots: ${entry.path}`);
      const relativeEntryPath = path.relative(realFixtureRoot, entryPath);
      relativeEntries.push(relativeEntryPath.split(path.sep).join('/'));
    }
    for (const required of contract.requiredEntries ?? []) {
      if (!relativeEntries.includes(required)) {
        throw new Error(`index is missing required entry ${required}`);
      }
    }
    for (const excluded of contract.absentEntries ?? []) {
      if (relativeEntries.includes(excluded)) {
        throw new Error(`index unexpectedly contains ${excluded}`);
      }
    }
    const lastIndexTime = Number(data.lastIndexTime ?? data.last_index_time);
    const indexAgeMs = Number.isFinite(lastIndexTime) ? Date.now() - lastIndexTime : null;
    if (contract.freshWithinMs !== undefined) {
      if (
        !Number.isFinite(lastIndexTime) ||
        indexAgeMs < 0 ||
        indexAgeMs > contract.freshWithinMs
      ) {
        throw new Error(
          `fixture cache timestamp age is ${indexAgeMs}, expected within ${contract.freshWithinMs} ms`
        );
      }
    }
    return {
      ok: true,
      evidence: {
        path: 'profile/file-index.json',
        sha256: createHash('sha256').update(indexBytes).digest('hex'),
        bytes: indexBytes.length,
        lastIndexTime: Number.isFinite(lastIndexTime) ? lastIndexTime : null,
        indexAgeMs,
        indexedRoots: actualRoots,
        entryCount: entries.length,
        requiredEntries: contract.requiredEntries ?? [],
        absentEntries: contract.absentEntries ?? [],
      },
    };
  } catch (error) {
    return {
      ok: false,
      evidence: { path: 'profile/file-index.json' },
      failure: `fixture index isolation check failed: ${error.message}`,
    };
  }
}

function checkIndexerContract(accessibility, contract, label) {
  const failures = [];
  const valueFor = (key) => {
    const node = accessibility && findKey(accessibility, key);
    return {
      node,
      text: String(node?.name ?? node?.description ?? node?.value ?? ''),
      checked: Boolean(node?.states?.includes('checked')),
      disabled: Boolean(node?.states?.includes('disabled')),
    };
  };
  const status = valueFor('settings-indexer-status');
  const enabled = valueFor('settings-indexer-enable');
  const rebuild = valueFor('settings-indexer-rebuild');
  const lastSuccess = valueFor('settings-indexer-last-success');
  const lastFailure = valueFor('settings-indexer-last-failure');
  if (contract.statusIncludes && !status.text.includes(contract.statusIncludes)) {
    failures.push(
      `${label} status is ${JSON.stringify(status.text)}, expected text ${JSON.stringify(contract.statusIncludes)}`
    );
  }
  if (contract.statusMatches && !new RegExp(contract.statusMatches).test(status.text)) {
    failures.push(
      `${label} status ${JSON.stringify(status.text)} does not match ${contract.statusMatches}`
    );
  }
  if (contract.enabled !== undefined && enabled.checked !== contract.enabled) {
    failures.push(
      `${label} indexing toggle checked is ${enabled.checked}, expected ${contract.enabled}`
    );
  }
  if (contract.rebuildDisabled !== undefined && rebuild.disabled !== contract.rebuildDisabled) {
    failures.push(
      `${label} rebuild disabled is ${rebuild.disabled}, expected ${contract.rebuildDisabled}`
    );
  }
  if (contract.lastSuccessIncludes && !lastSuccess.text.includes(contract.lastSuccessIncludes)) {
    failures.push(
      `${label} last-success label omits ${JSON.stringify(contract.lastSuccessIncludes)}`
    );
  }
  if (
    contract.lastSuccessMatches &&
    !new RegExp(contract.lastSuccessMatches).test(lastSuccess.text)
  ) {
    failures.push(
      `${label} last-success label ${JSON.stringify(lastSuccess.text)} does not match ${contract.lastSuccessMatches}`
    );
  }
  if (contract.lastFailureIncludes && !lastFailure.text.includes(contract.lastFailureIncludes)) {
    failures.push(
      `${label} last-failure label ${JSON.stringify(lastFailure.text)} omits ${JSON.stringify(contract.lastFailureIncludes)}`
    );
  }

  const progressMatch = status.text.match(
    /(\d+) entries scanned, (\d+) indexed; (\d+) of (\d+) roots processed/
  );
  const entryCountMatch = status.text.match(
    /(?:Current index:|Ready: current index has) (\d+) entries/
  );
  const observed = {
    status: status.text,
    enabled: enabled.checked,
    rebuildDisabled: rebuild.disabled,
    lastSuccess: lastSuccess.text,
    lastFailure: lastFailure.text,
    scannedEntries: progressMatch ? Number(progressMatch[1]) : null,
    indexedEntries: progressMatch ? Number(progressMatch[2]) : null,
    rootsProcessed: progressMatch ? Number(progressMatch[3]) : null,
    totalRoots: progressMatch ? Number(progressMatch[4]) : null,
    statusEntryCount: entryCountMatch ? Number(entryCountMatch[1]) : null,
  };
  const compareNumber = (field, expectation) => {
    const actual = observed[field];
    if (actual === null) {
      failures.push(`${label} status does not expose ${field}`);
      return;
    }
    if (expectation.equals !== undefined && actual !== expectation.equals) {
      failures.push(`${label} ${field} is ${actual}, expected ${expectation.equals}`);
    }
    if (expectation.min !== undefined && actual < expectation.min) {
      failures.push(`${label} ${field} is ${actual}, expected at least ${expectation.min}`);
    }
    if (expectation.max !== undefined && actual > expectation.max) {
      failures.push(`${label} ${field} is ${actual}, expected at most ${expectation.max}`);
    }
  };
  for (const field of [
    'scannedEntries',
    'indexedEntries',
    'rootsProcessed',
    'totalRoots',
    'statusEntryCount',
  ]) {
    if (contract[field]) compareNumber(field, contract[field]);
  }
  return { failures, evidence: observed };
}

function checkIndexerPreflightContract(accessibility, contract, label) {
  const failures = [];
  for (const key of contract.requiredKeys ?? []) {
    if (!accessibility || !findKey(accessibility, key)) failures.push(`${label} missing ${key}`);
  }
  for (const key of contract.absentKeys ?? []) {
    if (accessibility && findKey(accessibility, key))
      failures.push(`${label} unexpectedly has ${key}`);
  }
  for (const entry of contract.labelsInclude ?? []) {
    const node = accessibility && findKey(accessibility, entry.key);
    for (const fragment of entry.includes) {
      if (!String(node?.name ?? '').includes(fragment)) {
        failures.push(`${label} ${entry.key} label omits ${JSON.stringify(fragment)}`);
      }
    }
  }
  return failures;
}

function checkGlobalSearchFixtureInputs(fixtureRoot, env) {
  try {
    const realFixtureRoot = fs.realpathSync(fixtureRoot);
    const isolatedHome = path.join(fixtureRoot, 'isolated-home');
    const profile = path.join(fixtureRoot, 'profile');
    if (fs.realpathSync(env.HOME) !== fs.realpathSync(isolatedHome)) {
      throw new Error('child HOME is not the fixture isolated-home directory');
    }
    const v4SettingsPath = path.join(profile, 'settings.v4.json');
    const settingsPath = fs.existsSync(v4SettingsPath)
      ? v4SettingsPath
      : path.join(profile, 'settings.json');
    const settings = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
    const roots = settings.additionalIndexLocations;
    if (!Array.isArray(roots) || roots.length !== 1) {
      throw new Error('fixture must configure exactly one additional index root');
    }
    for (const root of [isolatedHome, ...roots]) {
      if (typeof root !== 'string' || !path.isAbsolute(root)) {
        throw new Error(`fixture index root is not absolute: ${String(root)}`);
      }
      const resolved = fs.realpathSync(root);
      const relative = path.relative(realFixtureRoot, resolved);
      if (
        !relative ||
        relative === '..' ||
        relative.startsWith(`..${path.sep}`) ||
        path.isAbsolute(relative)
      ) {
        throw new Error(`fixture index root escaped the private fixture: ${root}`);
      }
      let cursor = realFixtureRoot;
      for (const segment of relative.split(path.sep)) {
        cursor = path.join(cursor, segment);
        if (fs.lstatSync(cursor).isSymbolicLink()) {
          throw new Error(`fixture index root traverses a symlink: ${cursor}`);
        }
      }
      if (!fs.statSync(resolved).isDirectory()) {
        throw new Error(`fixture index root is not a directory: ${root}`);
      }
    }
    const startupPath = settings.startupPath;
    if (startupPath !== 'iyeris://home') {
      const resolvedStartup = fs.realpathSync(startupPath);
      const relative = path.relative(realFixtureRoot, resolvedStartup);
      if (
        !relative ||
        relative === '..' ||
        relative.startsWith(`..${path.sep}`) ||
        path.isAbsolute(relative)
      ) {
        throw new Error(`fixture startup path escaped the private fixture: ${startupPath}`);
      }
    }
    return null;
  } catch (error) {
    return `global-search fixture is not safely bounded: ${error.message}`;
  }
}

function checkNativeScrollGeometry(accessibilityRoot, scenario, label, failures) {
  const observations = [];
  const contracts = [
    ...(scenario.scrollOffsetAtLeast ?? []).map((entry) => ({ entry, rule: 'minimum' })),
    ...(scenario.scrollOffsetAtMost ?? []).map((entry) => ({ entry, rule: 'maximum' })),
    ...(scenario.scrollAtMaximum ?? []).map((entry) => ({ entry, rule: 'at-maximum' })),
  ];
  for (const { entry, rule } of contracts) {
    const node = accessibilityRoot && findKey(accessibilityRoot, entry.key);
    const offsetIndex = entry.axis === 'horizontal' ? 0 : entry.axis === 'vertical' ? 1 : -1;
    const maxIndex = entry.axis === 'vertical' ? 2 : 3;
    const offset = offsetIndex >= 0 ? node?.scroll?.[offsetIndex] : undefined;
    const maximum = node?.scroll?.[maxIndex];
    const expected =
      rule === 'minimum'
        ? { minimum: entry.minimum }
        : rule === 'maximum'
          ? { maximum: entry.maximum }
          : { atMaximum: true, tolerance: entry.tolerance ?? 1 };
    observations.push({
      key: entry.key,
      axis: entry.axis,
      offset: offset ?? null,
      maximum: maximum ?? null,
      expected,
    });
    const needsMaximum = rule !== 'minimum' || entry.axis === 'vertical';
    if (
      offsetIndex < 0 ||
      !Number.isFinite(offset) ||
      (needsMaximum && !Number.isFinite(maximum))
    ) {
      failures.push(`${label} ${entry.key} has no native ${entry.axis} scroll geometry`);
    } else if (
      rule === 'minimum' &&
      ((Number.isFinite(maximum) && maximum <= 0) || offset < entry.minimum)
    ) {
      failures.push(
        `${label} ${entry.key} ${entry.axis} scroll offset is ${offset} of ${maximum}, expected at least ${entry.minimum}`
      );
    } else if (rule === 'maximum' && offset > entry.maximum) {
      failures.push(
        `${label} ${entry.key} ${entry.axis} scroll offset is ${offset}, expected at most ${entry.maximum}`
      );
    } else if (rule === 'at-maximum' && Math.abs(offset - maximum) > (entry.tolerance ?? 1)) {
      failures.push(
        `${label} ${entry.key} ${entry.axis} scroll offset is ${offset} of ${maximum}, expected the content maximum within ${entry.tolerance ?? 1}`
      );
    }
  }
  return observations;
}

function checkListColumnGeometry(accessibilityRoot, contract, label, failures) {
  const indices = { x: 0, y: 1, width: 2, height: 3 };
  const validBounds = (bounds) =>
    Array.isArray(bounds) &&
    bounds.length === 4 &&
    bounds.every(Number.isFinite) &&
    bounds[2] > 0 &&
    bounds[3] > 0;
  const evidence = {
    alignedGroups: [],
    widths: [],
    columnSums: [],
    columnMatches: [],
    adjacency: [],
    fillsViewport: null,
  };

  for (const group of contract.same ?? []) {
    const nodes = group.keys.map((key) => ({
      key,
      bounds: accessibilityRoot && findKey(accessibilityRoot, key)?.bounds,
    }));
    const baseline = nodes[0];
    const valid = nodes.every((node) => validBounds(node.bounds));
    if (!valid) {
      const invalid = nodes.filter((node) => !validBounds(node.bounds)).map((node) => node.key);
      failures.push(`${label} geometry group has missing or invalid bounds: ${invalid.join(', ')}`);
    } else {
      for (const node of nodes.slice(1)) {
        for (const axis of group.axes ?? []) {
          const index = indices[axis];
          if (index === undefined) {
            failures.push(`${label} geometry group has unsupported axis ${axis}`);
            continue;
          }
          const difference = Math.abs(node.bounds[index] - baseline.bounds[index]);
          const tolerance = group.tolerance ?? 1;
          if (difference > tolerance) {
            failures.push(
              `${label} ${node.key} ${axis} is ${node.bounds[index]}, expected ${baseline.key} ${axis} ${baseline.bounds[index]} within ${tolerance}`
            );
          }
        }
      }
    }
    evidence.alignedGroups.push({
      keys: group.keys,
      axes: group.axes,
      bounds: nodes.map((node) => ({
        key: node.key,
        bounds: validBounds(node.bounds) ? node.bounds : null,
      })),
    });
  }

  for (const entry of contract.widths ?? []) {
    const bounds = accessibilityRoot && findKey(accessibilityRoot, entry.key)?.bounds;
    const width = validBounds(bounds) ? bounds[2] : null;
    const tolerance = entry.tolerance ?? 1;
    evidence.widths.push({
      key: entry.key,
      width,
      expected: entry.expected,
      tolerance,
    });
    if (width === null) {
      failures.push(`${label} ${entry.key} has missing or invalid bounds`);
    } else if (Math.abs(width - entry.expected) > tolerance) {
      failures.push(
        `${label} ${entry.key} width is ${width}, expected ${entry.expected} within ${tolerance}`
      );
    }
  }
  for (const entry of contract.sums ?? []) {
    const nodes = entry.keys.map((key) => ({
      key,
      bounds: accessibilityRoot && findKey(accessibilityRoot, key)?.bounds,
    }));
    const actual = nodes.every((node) => validBounds(node.bounds))
      ? nodes.reduce((sum, node) => sum + node.bounds[2], 0)
      : null;
    const tolerance = entry.tolerance ?? 1;
    evidence.columnSums.push({
      keys: entry.keys,
      width: actual,
      expected: entry.expected,
      tolerance,
    });
    if (actual === null) {
      failures.push(
        `${label} column-width group has missing or invalid bounds: ${entry.keys.join(', ')}`
      );
    } else if (Math.abs(actual - entry.expected) > tolerance) {
      failures.push(
        `${label} column ${entry.keys.join(' + ')} totals ${actual}, expected ${entry.expected} within ${tolerance}`
      );
    }
  }
  for (const entry of contract.adjacent ?? []) {
    const before = accessibilityRoot && findKey(accessibilityRoot, entry.before)?.bounds;
    const after = accessibilityRoot && findKey(accessibilityRoot, entry.after)?.bounds;
    const gap =
      validBounds(before) && validBounds(after) ? after[0] - (before[0] + before[2]) : null;
    const tolerance = entry.tolerance ?? 1;
    evidence.adjacency.push({
      before: entry.before,
      after: entry.after,
      gap,
      tolerance,
    });
    if (gap === null) {
      failures.push(`${label} ${entry.before}/${entry.after} has missing or invalid bounds`);
    } else if (Math.abs(gap) > tolerance) {
      failures.push(
        `${label} ${entry.after} starts ${gap} points from ${entry.before}, expected adjacent bounds within ${tolerance}`
      );
    }
  }
  for (const entry of contract.matches ?? []) {
    const sumNodes = entry.sumKeys.map((key) => ({
      key,
      bounds: accessibilityRoot && findKey(accessibilityRoot, key)?.bounds,
    }));
    const valueBounds = accessibilityRoot && findKey(accessibilityRoot, entry.valueKey)?.bounds;
    const valid = sumNodes.every((node) => validBounds(node.bounds)) && validBounds(valueBounds);
    const actual = valid ? sumNodes.reduce((sum, node) => sum + node.bounds[2], 0) : null;
    const expected = valid ? valueBounds[2] : null;
    const tolerance = entry.tolerance ?? 1;
    evidence.columnMatches.push({
      sumKeys: entry.sumKeys,
      valueKey: entry.valueKey,
      sum: actual,
      valueWidth: expected,
      tolerance,
    });
    if (actual === null) {
      failures.push(
        `${label} column/cell width comparison has missing bounds: ${entry.sumKeys.join(', ')}, ${entry.valueKey}`
      );
    } else if (Math.abs(actual - expected) > tolerance) {
      failures.push(
        `${label} ${entry.sumKeys.join(' + ')} width is ${actual}, expected ${entry.valueKey} width ${expected} within ${tolerance}`
      );
    }
  }
  if (contract.fillsViewport) {
    const viewportBounds =
      accessibilityRoot && findKey(accessibilityRoot, contract.fillsViewport.key)?.bounds;
    const columnNodes = contract.fillsViewport.columns.flatMap((keys) =>
      keys.map((key) => ({
        key,
        bounds: accessibilityRoot && findKey(accessibilityRoot, key)?.bounds,
      }))
    );
    const valid =
      validBounds(viewportBounds) && columnNodes.every((node) => validBounds(node.bounds));
    const columnsWidth = valid ? columnNodes.reduce((sum, node) => sum + node.bounds[2], 0) : null;
    const viewportWidth = valid ? viewportBounds[2] : null;
    const tolerance = contract.fillsViewport.tolerance ?? 1;
    evidence.fillsViewport = {
      key: contract.fillsViewport.key,
      viewportWidth,
      columnsWidth,
      tolerance,
    };
    if (columnsWidth === null) {
      failures.push(`${label} column widths or ${contract.fillsViewport.key} have missing bounds`);
    } else if (Math.abs(columnsWidth - viewportWidth) > tolerance) {
      failures.push(
        `${label} columns total ${columnsWidth}, expected to fill ${contract.fillsViewport.key} width ${viewportWidth} within ${tolerance}`
      );
    }
  }
  return evidence;
}

function checkRenderedElementGeometry(elements, contract, label, failures) {
  const axes = { x: 0, y: 1, width: 2, height: 3 };
  const validBounds = (bounds) =>
    Array.isArray(bounds) &&
    bounds.length === 4 &&
    bounds.every(Number.isFinite) &&
    bounds[2] > 0 &&
    bounds[3] > 0;
  const evidence = { alignedGroups: [] };

  for (const group of contract.same ?? []) {
    const nodes = group.keys.map((key) => ({
      key,
      bounds: elements.find((element) => element.key === key)?.rect ?? null,
    }));
    const baseline = nodes[0];
    if (!nodes.every((node) => validBounds(node.bounds))) {
      const invalid = nodes.filter((node) => !validBounds(node.bounds)).map((node) => node.key);
      failures.push(
        `${label} rendered geometry group has missing or invalid bounds: ${invalid.join(', ')}`
      );
      evidence.alignedGroups.push({
        keys: group.keys,
        bounds: nodes.map(({ key, bounds }) => ({ key, bounds })),
      });
      continue;
    }

    for (const node of nodes.slice(1)) {
      for (const axis of group.axes ?? []) {
        const index = axes[axis];
        if (index === undefined) {
          failures.push(`${label} rendered geometry group has unsupported axis ${axis}`);
          continue;
        }
        const difference = Math.abs(node.bounds[index] - baseline.bounds[index]);
        if (difference > (group.tolerance ?? 0.5)) {
          failures.push(
            `${label} rendered geometry differs for ${node.key} ${axis} by ${difference}, expected at most ${group.tolerance ?? 0.5}`
          );
        }
      }
    }
    evidence.alignedGroups.push({
      keys: group.keys,
      bounds: nodes.map(({ key, bounds }) => ({ key, bounds })),
    });
  }
  return evidence;
}

function checkSavedListColumnWidthsMatchGeometry(
  fixtureRoot,
  columns,
  accessibilityRoot,
  label,
  failures
) {
  const evidence = [];
  try {
    const settings = JSON.parse(
      fs.readFileSync(path.join(fixtureRoot, 'profile', 'settings.v4.json'), 'utf8')
    );
    for (const column of columns) {
      const headerKey = `list-header-${column}`;
      const gripKey = `resize-${column}`;
      const headerBounds = accessibilityRoot && findKey(accessibilityRoot, headerKey)?.bounds;
      const gripBounds = accessibilityRoot && findKey(accessibilityRoot, gripKey)?.bounds;
      const saved = settings.listColumnWidths?.[column];
      const rendered =
        Array.isArray(headerBounds) &&
        headerBounds.length === 4 &&
        Array.isArray(gripBounds) &&
        gripBounds.length === 4
          ? headerBounds[2] + gripBounds[2]
          : null;
      evidence.push({ column, saved: Number.isFinite(saved) ? saved : null, rendered });
      if (!Number.isFinite(saved)) {
        failures.push(`${label} saved ${column} column width is missing or invalid`);
      } else if (!Number.isFinite(rendered)) {
        failures.push(`${label} ${headerKey}/${gripKey} has missing width geometry`);
      } else if (Math.abs(saved - rendered) > 1) {
        failures.push(
          `${label} saved ${column} width ${saved} differs from rendered width ${rendered}`
        );
      }
    }
  } catch (error) {
    failures.push(
      `${label} could not compare saved column widths with rendered geometry: ${error.message}`
    );
  }
  return evidence;
}

function checkContainedBounds(accessibility, entries, failures) {
  for (const entry of entries ?? []) {
    const node = accessibility && findKey(accessibility, entry.key);
    const container = accessibility && findKey(accessibility, entry.container);
    const nodeBounds = node?.bounds;
    const containerBounds = container?.bounds;
    const validBounds = (bounds) =>
      Array.isArray(bounds) &&
      bounds.length === 4 &&
      bounds.every(Number.isFinite) &&
      bounds[2] > 0 &&
      bounds[3] > 0;
    if (!validBounds(nodeBounds)) {
      failures.push(`${entry.key} has missing or invalid bounds`);
      continue;
    }
    if (!validBounds(containerBounds)) {
      failures.push(`${entry.container} has missing or invalid bounds`);
      continue;
    }
    const [x, y, width, height] = nodeBounds;
    const [left, top, containerWidth, containerHeight] = containerBounds;
    if (entry.minWidth !== undefined && width < entry.minWidth) {
      failures.push(`${entry.key} width is ${width}, expected at least ${entry.minWidth}`);
    }
    if (entry.minHeight !== undefined && height < entry.minHeight) {
      failures.push(`${entry.key} height is ${height}, expected at least ${entry.minHeight}`);
    }
    if (entry.maxHeight !== undefined && height > entry.maxHeight) {
      failures.push(`${entry.key} height is ${height}, expected at most ${entry.maxHeight}`);
    }
    if (
      entry.fullyContained &&
      (x < left - 0.5 ||
        y < top - 0.5 ||
        x + width > left + containerWidth + 0.5 ||
        y + height > top + containerHeight + 0.5)
    ) {
      failures.push(`${entry.key} is not fully inside ${entry.container}`);
    }
  }
}

function checkSavedTabState(fixtureRoot, expected, tabIds, failures) {
  try {
    const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
    const actual = JSON.parse(fs.readFileSync(settingsPath, 'utf8')).tabState;
    if (actual?.activeTabId !== expected.activeTabId) {
      failures.push(`saved active tab is ${actual?.activeTabId}, expected ${expected.activeTabId}`);
    }
    const actualIds = actual?.tabs?.map((entry) => entry.id) ?? [];
    if (tabIds && JSON.stringify(actualIds) !== JSON.stringify(tabIds)) {
      failures.push(`saved tab ids are ${actualIds.join(', ')}`);
    }
    if (new Set(actualIds).size !== actualIds.length) {
      failures.push('saved tab ids are not unique');
    }
    const evidence = {
      activeTabId: actual?.activeTabId ?? null,
      tabs: (actual?.tabs ?? []).map((entry) => ({
        id: entry.id,
        scrollPosition: entry.scrollPosition ?? null,
      })),
    };
    for (const expectedTab of expected.tabs) {
      const tab = actual?.tabs?.find((entry) => entry.id === expectedTab.id);
      if (!tab) {
        failures.push(`saved tab ${expectedTab.id} is missing`);
        continue;
      }
      const relative = (value) => {
        if (!path.isAbsolute(value) && !path.win32.isAbsolute(value)) return value;
        return path.relative(fixtureRoot, value).split(path.sep).join('/');
      };
      if (relative(tab.path) !== expectedTab.path) {
        failures.push(`saved ${expectedTab.id} path is ${relative(tab.path)}`);
      }
      if (JSON.stringify(tab.history.map(relative)) !== JSON.stringify(expectedTab.history)) {
        failures.push(`saved ${expectedTab.id} history is incorrect`);
      }
      if (tab.historyIndex !== expectedTab.historyIndex) {
        failures.push(`saved ${expectedTab.id} history index is ${tab.historyIndex}`);
      }
      if (
        JSON.stringify(tab.selectedItems.map(relative)) !==
        JSON.stringify(expectedTab.selectedItems)
      ) {
        failures.push(`saved ${expectedTab.id} selection is incorrect`);
      }
      if (
        expectedTab.scrollPositionAtLeast !== undefined &&
        (!Number.isFinite(tab.scrollPosition) ||
          tab.scrollPosition < expectedTab.scrollPositionAtLeast)
      ) {
        failures.push(
          `saved ${expectedTab.id} scroll position is ${tab.scrollPosition ?? 'missing'}, expected at least ${expectedTab.scrollPositionAtLeast}`
        );
      }
      if (
        expectedTab.scrollPositionAtMost !== undefined &&
        (!Number.isFinite(tab.scrollPosition) ||
          tab.scrollPosition > expectedTab.scrollPositionAtMost)
      ) {
        failures.push(
          `saved ${expectedTab.id} scroll position is ${tab.scrollPosition ?? 'missing'}, expected at most ${expectedTab.scrollPositionAtMost}`
        );
      }
    }
    return evidence;
  } catch (error) {
    failures.push(`could not verify saved tab state: ${error.message}`);
  }
  return null;
}

function checkLayoutPlacement(accessibility, contract, failures) {
  if (!contract) return null;
  const panel = findKey(accessibility, contract.firstKey)?.bounds;
  const browser = findKey(accessibility, contract.secondKey)?.bounds;
  const valid = (rect) =>
    Array.isArray(rect) &&
    rect.length === 4 &&
    rect.every(Number.isFinite) &&
    rect[2] > 0 &&
    rect[3] > 0;
  if (!valid(panel) || !valid(browser) || !['right', 'below'].includes(contract.edge)) {
    failures.push(
      `Missing or invalid ${contract.edge} layout for ${contract.firstKey} and ${contract.secondKey}`
    );
    return null;
  }
  const axis = contract.edge === 'right' ? 0 : 1;
  const cross = 1 - axis;
  const gap = panel[axis] - (browser[axis] + browser[axis + 2]);
  const commonExtent =
    Math.min(panel[cross] + panel[cross + 2], browser[cross] + browser[cross + 2]) -
    Math.max(panel[cross], browser[cross]);
  const overlapFraction =
    Math.max(0, commonExtent) / Math.min(panel[cross + 2], browser[cross + 2]);
  if (
    gap < -0.5 ||
    gap > contract.maximumGap ||
    overlapFraction < contract.minimumOverlapFraction
  ) {
    failures.push(
      `${contract.firstKey} expected ${contract.edge} of ${contract.secondKey}, gap ${gap}, cross-axis overlap ${overlapFraction}`
    );
  }
  return { edge: contract.edge, panel, browser, gap, overlapFraction };
}

function checkVisibleBounds(accessibilityRoot, entries, label, failures) {
  const observations = [];
  for (const entry of entries ?? []) {
    const node = accessibilityRoot && findKey(accessibilityRoot, entry.key);
    const container = accessibilityRoot && findKey(accessibilityRoot, entry.container);
    const [x, y, width, height] = node?.bounds ?? [];
    const [left, top, containerWidth, containerHeight] = container?.bounds ?? [];
    const intersects =
      [x, y, width, height, left, top, containerWidth, containerHeight].every(Number.isFinite) &&
      width > 0 &&
      height > 0 &&
      x + width > left &&
      x < left + containerWidth &&
      y + height > top &&
      y < top + containerHeight;
    const contained =
      intersects &&
      x >= left &&
      y >= top &&
      x + width <= left + containerWidth &&
      y + height <= top + containerHeight;
    observations.push({
      key: entry.key,
      bounds: node?.bounds ?? null,
      container: entry.container,
      containerBounds: container?.bounds ?? null,
      intersects,
      contained,
    });
    if (!intersects) failures.push(`${label} ${entry.key} is outside ${entry.container}`);
    if (entry.fullyVisible && !contained) {
      failures.push(`${label} ${entry.key} is clipped by ${entry.container}`);
    }
  }
  return observations;
}

function checkPointCoveredBy(accessibilityRoot, contract, label, failures) {
  if (!contract) return null;
  const target = accessibilityRoot && findKey(accessibilityRoot, contract.targetKey);
  const overlay = accessibilityRoot && findKey(accessibilityRoot, contract.overlayKey);
  const [targetX, targetY, targetWidth, targetHeight] = target?.bounds ?? [];
  const [overlayX, overlayY, overlayWidth, overlayHeight] = overlay?.bounds ?? [];
  const [pointX, pointY] = contract.point ?? [];
  const valid =
    [
      pointX,
      pointY,
      targetX,
      targetY,
      targetWidth,
      targetHeight,
      overlayX,
      overlayY,
      overlayWidth,
      overlayHeight,
    ].every(Number.isFinite) &&
    targetWidth > 0 &&
    targetHeight > 0 &&
    overlayWidth > 0 &&
    overlayHeight > 0;
  const insideTarget =
    valid &&
    pointX >= targetX &&
    pointX <= targetX + targetWidth &&
    pointY >= targetY &&
    pointY <= targetY + targetHeight;
  const underOverlay =
    valid &&
    pointX >= overlayX &&
    pointX <= overlayX + overlayWidth &&
    pointY >= overlayY &&
    pointY <= overlayY + overlayHeight;
  if (!insideTarget || !underOverlay) {
    failures.push(
      `${label} point ${JSON.stringify(contract.point)} is not inside both ${contract.targetKey} and ${contract.overlayKey}`
    );
  }
  return {
    point: contract.point,
    targetKey: contract.targetKey,
    overlayKey: contract.overlayKey,
    targetBounds: target?.bounds ?? null,
    overlayBounds: overlay?.bounds ?? null,
    insideTarget,
    underOverlay,
    covered: insideTarget && underOverlay,
  };
}

function runBrowserFixture(
  buildFailed,
  failures,
  onlyHome = false,
  onlyShellRegressions = false,
  scenarioFilter = null,
  backendUnavailableReason = null
) {
  const report = { ok: false, cases: [] };
  if (buildFailed) return report;
  const fixtureIndexRoots = ['fixture-volume', 'isolated-home'];
  const globalSearchSettings = (overrides = {}) => ({
    startupPath: '<fixture-root>/isolated-home/Documents',
    enableIndexer: true,
    additionalIndexLocations: ['<fixture-root>/fixture-volume'],
    ...overrides,
  });
  const globalSearchIndexContract = { indexedRoots: fixtureIndexRoots };
  const allScriptedCases = [
    ...v3ReferenceCases,
    ...paletteParityCases,
    ...browserZoomCases,
    ...browserToolbarIconCases,
    ...searchFilterCases,
    ...savedHistoryCases,
    ...indexerCases,
    ...tabMenuCases,
    ...tabScrollCases,
    ...tabPreferenceCases,
    ...operationQueueCases,
    ...checksumChoiceCases,
    ...checksumSettingsCases,
    ...gitStatusCases,
    ...inboundClipboardCases,
    ...checksumAutoCases,
    ...batchRenameCases,
    ...columnViewCases,
    ...listColumnWidthCases,
    ...shortcutEditorCases,
    ...dualPaneCases,
    ...deletionCases,
    ...duplicateFinderCases,
    ...archiveCases,
    ...archivePreviewCases,
    ...previewFollowSelectionCases,
    ...previewLayoutCases,
    ...sidebarQuickAccessCases,
    ...homeSidebarCustomizationCases,
    ...quicklookCases,
    ...pdfCases,
    ...mediaPreviewCases,
    ...hoverCardCases,
    ...themeEditorCases,
    ...folderIconCases,
    ...filePreferencesCases,
    ...settingsControlsCases,
    ...systemActionsCases,
    ...displayPreferencesCases,
    ...viewPreferencesCases,
    ...treeSpacingCases,
    ...fileDropCases,
    ...fileMenuCases,
    ...fileConflictBehaviorCases,
    ...tourSettingsCases,
    ...desktopMenuCases,
    ...createDefaultCases,
    ...permissionEditCases.map((scenario) => ({ ...scenario, permissionEditRunner: true })),
    ...homeDashboardCases.map((scenario) =>
      scenario.name === 'home-dashboard' ? { ...scenario, captureAtSize: '1200x800' } : scenario
    ),
    ...utilityDashboardCases,
    {
      name: 'sidebar-tree-collapsed',
      script: 'sidebar-tree-collapsed.json',
      roles: {
        'sidebar-locations': 'tree',
        'location-home': 'tree-item',
        'location-userhome': 'tree-item',
      },
      requiredKeys: [
        'sidebar-locations',
        'sidebar-branch-location-home',
        'location-home',
        'sidebar-branch-location-userhome',
      ],
      absentKeys: [
        'sidebar-expand-location-home',
        'sidebar-tree-location-home/9:Documents',
        'sidebar-tree-location-userhome/9:Documents',
      ],
    },
    {
      name: 'sidebar-tree-navigation',
      script: 'sidebar-tree-navigation.json',
      present: ['entry-nested.txt'],
      roles: {
        'sidebar-tree-location-userhome/9:Documents/7:Project': 'tree-item',
      },
      requiredKeys: [
        'sidebar-locations',
        'sidebar-branch-location-userhome',
        'sidebar-branch-location-userhome/9:Documents',
        'sidebar-tree-location-userhome/9:Documents',
        'sidebar-tree-location-userhome/9:Documents/7:Project',
      ],
      absent: ['entry-Project'],
    },
    {
      name: 'bookmark-add',
      script: 'bookmark-add.json',
      requiredKeys: ['sidebar-bookmarks', 'bookmark-current', 'sidebar-bookmark-0'],
      roles: { 'sidebar-bookmarks': 'group', 'sidebar-bookmark-0': 'button' },
      bookmarkSettings: ['isolated-home/Documents'],
    },
    {
      name: 'bookmark-remove',
      script: 'bookmark-remove.json',
      requiredKeys: ['sidebar-bookmarks', 'bookmark-empty'],
      absentKeys: ['sidebar-bookmark-0'],
      bookmarkSettings: [],
    },
    {
      name: 'bookmark-navigation',
      script: 'bookmark-navigation.json',
      present: ['entry-download.txt'],
      absent: ['entry-readme.txt'],
      disabledKeys: ['sidebar-bookmark-1'],
      bookmarkSettings: ['isolated-home/Downloads', 'relative/bookmark'],
    },
    {
      name: 'bookmark-invalid',
      script: 'bookmark-invalid.json',
      present: ['entry-Project', 'entry-readme.txt'],
      disabledKeys: ['sidebar-bookmark-0'],
      bookmarkSettings: ['relative/bookmark'],
    },
    {
      name: 'bookmark-missing',
      script: 'bookmark-missing.json',
      present: ['listing-error'],
      requiredKeys: ['bookmark-empty'],
      absentKeys: ['sidebar-bookmark-0'],
      bookmarkSettings: [],
    },
    {
      name: 'recent-navigation',
      script: 'recent-navigation.json',
      present: ['entry-download.txt'],
      absent: ['entry-readme.txt'],
      disabledKeys: ['sidebar-recent-3'],
      recentFiles: [
        'isolated-home/Downloads/download.txt',
        'isolated-home/Documents/readme.txt',
        'isolated-home/Documents/missing-recent.txt',
        'relative/recent.txt',
      ],
      showRecentFiles: true,
    },
    {
      name: 'recent-hidden',
      script: 'recent-hidden.json',
      absentKeys: ['sidebar-recents', 'sidebar-recent-0'],
      recentFiles: [
        'isolated-home/Downloads/download.txt',
        'isolated-home/Documents/readme.txt',
        'isolated-home/Documents/missing-recent.txt',
        'relative/recent.txt',
      ],
      showRecentFiles: false,
    },
    {
      name: 'duplicate-finder-results',
      script: 'duplicate-finder-results.json',
      settingsBeforeRun: { showHiddenFiles: false },
      requiredKeys: [
        'duplicate-finder-panel',
        'duplicate-scan-options',
        'duplicate-minimum-size-mb',
        'duplicate-include-hidden',
        'duplicate-rescan',
        'duplicate-status',
        'duplicate-summary',
        'duplicate-group-0',
        'duplicate-group-summary-0',
        'duplicate-item-0-0',
        'duplicate-item-0-1',
        'duplicate-item-0-2',
        'duplicate-role-0-0',
        'duplicate-role-0-1',
        'duplicate-role-0-2',
        'duplicate-parent-0-0',
        'duplicate-parent-0-1',
        'duplicate-parent-0-2',
      ],
      absentKeys: [
        'duplicate-group-1',
        'duplicate-item-0-3',
        'tools-duplicates',
        'file-action-overflow',
      ],
      roles: {
        'duplicate-finder-panel': 'region',
        'duplicate-minimum-size-mb': 'text-input',
        'duplicate-include-hidden': 'check-box',
        'duplicate-rescan': 'button',
        'duplicate-group-0': 'group',
        'duplicate-item-0-0': 'list-item',
        'duplicate-role-0-0': 'label',
        'duplicate-parent-0-0': 'button',
      },
      labelsInclude: [
        { key: 'duplicate-finder-title', includes: ['minimum 0 MB', 'hidden files excluded'] },
        { key: 'duplicate-status', includes: ['1 group', '3 files'] },
        {
          key: 'duplicate-summary',
          includes: ['1/1 groups selected', '2/2 duplicate files', '20 B selected reclaim'],
        },
        { key: 'duplicate-group-summary-0', includes: ['10 B each', '3 files', 'Reclaim 20 B'] },
        { key: 'duplicate-role-0-0', includes: ['Keep'] },
        { key: 'duplicate-role-0-1', includes: ['Duplicate'] },
        { key: 'duplicate-role-0-2', includes: ['Duplicate'] },
        { key: 'duplicate-item-0-0', includes: ['alpha.bin'] },
        { key: 'duplicate-item-0-1', includes: ['beta.bin'] },
        { key: 'duplicate-item-0-2', includes: ['gamma.bin'] },
      ],
      valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0' }],
      uncheckedKeys: ['duplicate-include-hidden'],
      settingsValues: { showHiddenFiles: false },
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'duplicate-finder-hidden-scope',
      script: 'duplicate-finder-hidden.json',
      settingsBeforeRun: { showHiddenFiles: false },
      requiredKeys: [
        'duplicate-finder-panel',
        'duplicate-scan-options',
        'duplicate-minimum-size-mb',
        'duplicate-include-hidden',
        'duplicate-rescan',
        'duplicate-status',
        'duplicate-summary',
        'duplicate-group-0',
        'duplicate-group-summary-0',
        'duplicate-item-0-0',
        'duplicate-item-0-1',
        'duplicate-item-0-2',
        'duplicate-item-0-3',
        'duplicate-item-0-4',
        'duplicate-role-0-0',
        'duplicate-role-0-1',
        'duplicate-role-0-2',
        'duplicate-role-0-3',
        'duplicate-role-0-4',
      ],
      absentKeys: ['duplicate-group-1'],
      roles: {
        'duplicate-finder-panel': 'region',
        'duplicate-minimum-size-mb': 'text-input',
        'duplicate-include-hidden': 'check-box',
        'duplicate-rescan': 'button',
      },
      valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0' }],
      checkedKeys: ['duplicate-include-hidden'],
      labelsInclude: [
        { key: 'duplicate-finder-title', includes: ['minimum 0 MB', 'hidden files included'] },
        { key: 'duplicate-status', includes: ['1 group', '5 files'] },
        {
          key: 'duplicate-summary',
          includes: ['1/1 groups selected', '4/4 duplicate files', '40 B selected reclaim'],
        },
        { key: 'duplicate-group-summary-0', includes: ['5 files', '10 B each', 'Reclaim 40 B'] },
        { key: 'duplicate-role-0-0', includes: ['Keep'] },
        { key: 'duplicate-role-0-1', includes: ['Duplicate'] },
        { key: 'duplicate-role-0-2', includes: ['Duplicate'] },
        { key: 'duplicate-role-0-3', includes: ['Duplicate'] },
        { key: 'duplicate-role-0-4', includes: ['Duplicate'] },
        { key: 'duplicate-item-0-0', includes: ['.hidden-alpha.bin'] },
        { key: 'duplicate-item-0-1', includes: ['.hidden-beta.bin'] },
        { key: 'duplicate-item-0-2', includes: ['alpha.bin'] },
        { key: 'duplicate-item-0-3', includes: ['beta.bin'] },
        { key: 'duplicate-item-0-4', includes: ['gamma.bin'] },
      ],
      settingsValues: { showHiddenFiles: false },
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'duplicate-finder-navigation',
      script: 'duplicate-finder-navigation.json',
      present: ['entry-alpha.bin', 'entry-beta.bin', 'entry-nested'],
      absent: ['entry-readme.txt'],
      absentKeys: ['duplicate-finder-panel'],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-text',
      script: 'preview-text.json',
      requiredKeys: ['preview-panel', 'preview-state', 'preview-content', 'preview-close'],
      roles: { 'preview-panel': 'region', 'preview-content': 'label' },
      labelsEqual: [{ key: 'preview-state', equals: 'Read-only text preview.' }],
      labelsInclude: [{ key: 'preview-content', includes: ['visible fixture file'] }],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-dismiss',
      script: 'preview-dismiss.json',
      absentKeys: ['preview-panel'],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-selection-change',
      script: 'preview-selection-change.json',
      requiredKeys: ['preview-panel', 'preview-empty-selection'],
      absentKeys: ['preview-content'],
      labelsEqual: [{ key: 'preview-empty-selection', equals: 'Select a file to preview.' }],
      present: ['entry-Project'],
      selected: ['entry-Project'],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-unsupported',
      script: 'preview-unsupported.json',
      requiredKeys: [
        'preview-panel',
        'preview-unsupported',
        'preview-close',
        'preview-info-modified',
        'preview-info-accessed',
      ],
      absentKeys: ['preview-content'],
      labelsInclude: [
        { key: 'preview-unsupported', includes: ['.bin'] },
        { key: 'preview-info-location', includes: ['binary.bin'] },
      ],
      labelsEqual: [
        { key: 'preview-info-name', equals: 'Name: binary.bin' },
        { key: 'preview-info-type', equals: 'Type: File' },
        { key: 'preview-info-size', equals: 'Size: 5 B' },
      ],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-text-read-limit',
      fixtureName: 'text-surface-read-limits',
      script: 'preview-text.json',
      requiredKeys: ['preview-panel', 'preview-truncated', 'preview-content'],
      labelsInclude: [
        { key: 'preview-truncated', includes: ['50 KiB'] },
        { key: 'preview-content', includes: ['PREVIEW_END'] },
      ],
      labelsExclude: [{ key: 'preview-content', excludes: ['AFTER_PREVIEW'] }],
      labelLengthAtMost: [{ key: 'preview-content', max: 50 * 1024 }],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'browser-quicklook-text-read-limit',
      fixtureName: 'text-surface-read-limits',
      script: 'browser-quicklook-space-text.json',
      requiredKeys: ['quicklook-dialog', 'quicklook-truncated', 'quicklook-text-content'],
      labelsInclude: [
        { key: 'quicklook-truncated', includes: ['100 KiB'] },
        { key: 'quicklook-text-content', includes: ['AFTER_PREVIEW', 'QUICK_LOOK_END'] },
      ],
      labelsExclude: [{ key: 'quicklook-text-content', excludes: ['AFTER_QUICK_LOOK'] }],
      labelLengthAtMost: [{ key: 'quicklook-text-content', max: 100 * 1024 }],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-truncated',
      script: 'preview-markdown-truncated.json',
      requiredKeys: [
        'preview-panel',
        'preview-truncated',
        'preview-content',
        'preview-source-toggle',
        'preview-close',
      ],
      absentKeys: ['preview-rendered-content'],
      labelsInclude: [
        { key: 'preview-truncated', includes: ['100 KiB'] },
        { key: 'preview-content', includes: ['# Markdown fixture begins'] },
        { key: 'preview-content', includes: ['https://example.invalid/pixel.png'] },
        { key: 'preview-content', includes: ['BETWEEN_64_AND_100_SENTINEL'] },
      ],
      labelsExclude: [{ key: 'preview-content', excludes: ['TRUNCATED_TAIL_SENTINEL'] }],
      labelLengthAtMost: [{ key: 'preview-content', max: 100 * 1024 }],
      urlRequestsExpected: [],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-truncated-rendered',
      fixtureName: 'preview-markdown-truncated',
      script: 'preview-markdown-truncated-rendered.json',
      requiredKeys: [
        'preview-panel',
        'preview-truncated',
        'preview-source-toggle',
        'preview-rendered-content',
        'preview-markdown-image-alt-0',
      ],
      absentKeys: ['preview-content'],
      labelsInclude: [{ key: 'preview-truncated', includes: ['100 KiB'] }],
      markdownContract: {
        nodes: [
          {
            key: 'preview-markdown-image-alt-0',
            nameIncludes: 'remote image',
            descriptionIncludes: 'image content is not loaded',
          },
        ],
        renderedTextIncludes: ['BETWEEN_64_AND_100_SENTINEL'],
        renderedTextExcludes: ['TRUNCATED_TAIL_SENTINEL'],
      },
      urlRequestsExpected: [],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-rendered',
      fixtureName: 'preview-markdown-rendered',
      script: 'preview-markdown-rendered.json',
      captureAtSize: '1200x800',
      requiredKeys: [
        'preview-panel',
        'preview-rendered-content',
        'preview-source-toggle',
        'preview-markdown-heading-0',
        'preview-markdown-heading-1',
        'preview-markdown-strong-0',
        'preview-markdown-emphasis-0',
        'preview-markdown-code-0',
        'preview-markdown-list-0',
        'preview-markdown-listitem-0',
        'preview-markdown-listitem-1',
        'preview-markdown-quote-0',
        'preview-markdown-codeblock-0',
        'preview-markdown-link-0',
        'preview-markdown-link-1',
        'preview-markdown-link-2',
        'preview-markdown-link-6',
        'preview-markdown-link-7',
        'preview-markdown-image-alt-0',
      ],
      roles: {
        'preview-markdown-heading-0': 'heading',
        'preview-markdown-heading-1': 'heading',
        'preview-markdown-list-0': 'list',
        'preview-markdown-listitem-0': 'list-item',
        'preview-markdown-listitem-1': 'list-item',
        'preview-markdown-quote-0': 'blockquote',
        'preview-markdown-codeblock-0': 'code',
        'preview-markdown-link-0': 'link',
        'preview-markdown-link-1': 'link',
        'preview-markdown-link-2': 'link',
        'preview-markdown-link-6': 'link',
        'preview-markdown-link-7': 'link',
        'preview-markdown-strong-0': 'label',
        'preview-markdown-emphasis-0': 'label',
        'preview-markdown-code-0': 'label',
      },
      markdownContract: {
        nodes: [
          {
            key: 'preview-markdown-heading-0',
            levelEquals: 1,
            nameIncludes: 'Rune Markdown fixture',
          },
          {
            key: 'preview-markdown-heading-1',
            levelEquals: 2,
            nameIncludes: 'Heading sentinel',
          },
          {
            key: 'preview-markdown-strong-0',
            nameIncludes: 'bold-sentinel',
            descriptionIncludes: 'Strong text',
          },
          {
            key: 'preview-markdown-emphasis-0',
            nameIncludes: 'italic-sentinel',
            descriptionIncludes: 'Emphasized text',
          },
          {
            key: 'preview-markdown-code-0',
            nameIncludes: 'inline-code-sentinel',
            descriptionIncludes: 'Inline code',
          },
          { key: 'preview-markdown-listitem-0', nameIncludes: 'first-list-sentinel' },
          { key: 'preview-markdown-listitem-1', nameIncludes: 'second-list-sentinel' },
          { key: 'preview-markdown-quote-0', nameIncludes: 'quote-sentinel' },
          {
            key: 'preview-markdown-codeblock-0',
            nameIncludes: 'fenced-code-sentinel',
            descriptionIncludes: 'Code block, rust',
          },
          {
            key: 'preview-markdown-link-0',
            nameIncludes: 'https-link-sentinel (https://example.invalid/no-open)',
            clickEnabled: true,
          },
          {
            key: 'preview-markdown-link-1',
            nameIncludes: 'http-link-sentinel (http://example.invalid/no-open-http)',
            clickEnabled: true,
          },
          {
            key: 'preview-markdown-link-2',
            nameIncludes: 'mailto-link-sentinel (mailto:preview@example.invalid)',
            clickEnabled: true,
          },
          {
            key: 'preview-markdown-link-6',
            nameIncludes: 'www.example.invalid (http://www.example.invalid/)',
            clickEnabled: true,
          },
          {
            key: 'preview-markdown-link-7',
            nameIncludes: 'preview@example.invalid (mailto:preview@example.invalid)',
            clickEnabled: true,
          },
          {
            key: 'preview-markdown-image-alt-0',
            nameIncludes: 'remote-image-sentinel',
            descriptionIncludes: 'image content is not loaded',
          },
        ],
        inertLinks: [
          'preview-markdown-link-3',
          'preview-markdown-link-4',
          'preview-markdown-link-5',
        ],
        remoteImageAltOnly: true,
      },
      absentKeys: ['preview-content'],
      urlRequestsExpected: [],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-scroll-links',
      fixtureName: 'preview-markdown-rendered',
      script: 'preview-markdown-scroll-links.json',
      captureAtSize: '1200x800',
      requiredKeys: [
        'preview-panel',
        'preview-rendered-content-scroll',
        'preview-rendered-content',
        'preview-markdown-codeblock-0',
        'preview-markdown-link-0',
      ],
      roles: { 'preview-rendered-content-scroll': 'scroll-view' },
      markdownContract: {
        nodes: [
          {
            key: 'preview-markdown-link-0',
            nameIncludes: 'https-link-sentinel (https://example.invalid/no-open)',
            clickEnabled: true,
          },
          {
            key: 'preview-markdown-codeblock-0',
            nameIncludes: 'fenced-code-sentinel',
          },
        ],
      },
      visibleWithin: [
        { key: 'preview-markdown-codeblock-0', container: 'preview-rendered-content-scroll' },
        { key: 'preview-markdown-link-0', container: 'preview-rendered-content-scroll' },
      ],
      boundsWithin: [
        {
          key: 'preview-markdown-link-0',
          container: 'preview-rendered-content-scroll',
          fullyContained: true,
        },
      ],
      urlRequestsExpected: [],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-source',
      fixtureName: 'preview-markdown-source',
      script: 'preview-markdown-source.json',
      requiredKeys: ['preview-panel', 'preview-content', 'preview-source-toggle', 'preview-close'],
      absentKeys: ['preview-rendered-content'],
      labelsInclude: [
        { key: 'preview-content', includes: '# Rune Markdown fixture' },
        { key: 'preview-content', includes: '**bold-sentinel**' },
        { key: 'preview-content', includes: 'https://example.invalid/no-fetch.png' },
      ],
      urlRequestsExpected: [],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-stale-selection',
      fixtureName: 'preview-markdown-rendered',
      script: 'preview-markdown-stale-selection.json',
      requiredKeys: ['preview-panel', 'preview-empty-selection'],
      absentKeys: ['preview-rendered-content', 'preview-content'],
      labelsEqual: [{ key: 'preview-empty-selection', equals: 'Select a file to preview.' }],
      present: ['entry-Project'],
      selected: ['entry-Project'],
      urlRequestsExpected: [],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-dismiss',
      fixtureName: 'preview-markdown-rendered',
      script: 'preview-markdown-dismiss.json',
      absentKeys: ['preview-panel', 'preview-rendered-content'],
      urlRequestsExpected: [],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-link-pointer',
      fixtureName: 'preview-markdown-rendered',
      script: 'preview-markdown-link-pointer.json',
      requiredKeys: [
        'preview-panel',
        'preview-rendered-content',
        'preview-markdown-link-0',
        'preview-markdown-link-1',
        'preview-markdown-link-2',
      ],
      roles: {
        'preview-markdown-link-0': 'link',
        'preview-markdown-link-1': 'link',
        'preview-markdown-link-2': 'link',
      },
      markdownContract: {
        nodes: [
          {
            key: 'preview-markdown-link-0',
            nameIncludes: 'https-link-sentinel (https://example.invalid/no-open)',
            clickEnabled: true,
          },
          {
            key: 'preview-markdown-link-1',
            nameIncludes: 'http-link-sentinel (http://example.invalid/no-open-http)',
            clickEnabled: true,
          },
          {
            key: 'preview-markdown-link-2',
            nameIncludes: 'mailto-link-sentinel (mailto:preview@example.invalid)',
            clickEnabled: true,
          },
        ],
      },
      urlRequestsExpected: [
        'https://example.invalid/no-open',
        'http://example.invalid/no-open-http',
        'mailto:preview@example.invalid',
      ],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-link-keyboard',
      fixtureName: 'preview-markdown-rendered',
      script: 'preview-markdown-link-keyboard.json',
      requiredKeys: ['preview-panel', 'preview-rendered-content', 'preview-markdown-link-0'],
      roles: { 'preview-markdown-link-0': 'link' },
      focusedKey: 'preview-markdown-link-0-text',
      markdownContract: {
        nodes: [
          {
            key: 'preview-markdown-link-0',
            nameIncludes: 'https-link-sentinel (https://example.invalid/no-open)',
            clickEnabled: true,
          },
        ],
      },
      urlRequestsExpected: ['https://example.invalid/no-open'],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-markdown-unsafe-links',
      fixtureName: 'preview-markdown-rendered',
      script: 'preview-markdown-unsafe-links.json',
      requiredKeys: [
        'preview-panel',
        'preview-rendered-content',
        'preview-markdown-link-3',
        'preview-markdown-link-4',
        'preview-markdown-link-5',
      ],
      markdownContract: {
        inertLinks: [
          'preview-markdown-link-3',
          'preview-markdown-link-4',
          'preview-markdown-link-5',
        ],
      },
      urlRequestsExpected: [],
      snapshotIgnoresFileCtime: true,
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-image-920',
      fixtureName: 'preview-image-920',
      script: 'preview-image-open.json',
      captureAtSize: '920x600',
      requiredKeys: [
        'image-preview-panel',
        'image-preview-canvas',
        'image-preview-dimensions',
        'preview-close',
      ],
      roles: { 'image-preview-panel': 'region' },
      labelsInclude: [{ key: 'image-preview-dimensions', includes: ['160 × 80 px'] }],
      imagePixels: {
        width: 160,
        height: 80,
        aspectRatio: 2,
        quadrants: [
          { name: 'top-left red', position: [0.25, 0.25], expected: [255, 0, 0, 255] },
          { name: 'top-right green', position: [0.75, 0.25], expected: [0, 255, 0, 255] },
          { name: 'bottom-left blue', position: [0.25, 0.75], expected: [0, 0, 255, 255] },
          { name: 'bottom-right yellow', position: [0.75, 0.75], expected: [255, 255, 0, 255] },
        ],
      },
      urlRequestsExpected: [],
      selected: ['entry-preview-image-known.png'],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-image-1200',
      fixtureName: 'preview-image-1200',
      script: 'preview-image-open.json',
      captureAtSize: '1200x800',
      requiredKeys: [
        'image-preview-panel',
        'image-preview-canvas',
        'image-preview-dimensions',
        'preview-close',
      ],
      roles: { 'image-preview-panel': 'region' },
      labelsInclude: [{ key: 'image-preview-dimensions', includes: ['160 × 80 px'] }],
      imagePixels: {
        width: 160,
        height: 80,
        aspectRatio: 2,
        quadrants: [
          { name: 'top-left red', position: [0.25, 0.25], expected: [255, 0, 0, 255] },
          { name: 'top-right green', position: [0.75, 0.25], expected: [0, 255, 0, 255] },
          { name: 'bottom-left blue', position: [0.25, 0.75], expected: [0, 0, 255, 255] },
          { name: 'bottom-right yellow', position: [0.75, 0.75], expected: [255, 255, 0, 255] },
        ],
      },
      urlRequestsExpected: [],
      selected: ['entry-preview-image-known.png'],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-image-malformed',
      fixtureName: 'preview-image-malformed',
      script: 'preview-image-malformed.json',
      requiredKeys: ['image-preview-panel', 'preview-state', 'preview-error', 'preview-close'],
      roles: { 'preview-error': 'alert' },
      absentKeys: ['image-preview-canvas', 'image-preview-dimensions'],
      labelsInclude: [{ key: 'preview-state', includes: ['Image preview failed.'] }],
      labelsNonEmpty: ['preview-error'],
      urlRequestsExpected: [],
      selected: ['entry-preview-image-malformed.png'],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-image-oversized',
      fixtureName: 'preview-image-oversized',
      script: 'preview-image-oversized.json',
      requiredKeys: ['image-preview-panel', 'preview-state', 'preview-error', 'preview-close'],
      roles: { 'preview-error': 'alert' },
      absentKeys: ['image-preview-canvas', 'image-preview-dimensions'],
      labelsInclude: [
        { key: 'preview-state', includes: ['Image preview failed.'] },
        { key: 'preview-error', includes: ['4096'] },
      ],
      labelsNonEmpty: ['preview-error'],
      urlRequestsExpected: [],
      selected: ['entry-preview-image-oversized.png'],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-image-stale-selection',
      fixtureName: 'preview-image-stale-selection',
      script: 'preview-image-stale-selection.json',
      requiredKeys: ['preview-panel', 'preview-content', 'preview-state'],
      absentKeys: ['image-preview-panel', 'image-preview-canvas', 'image-preview-dimensions'],
      labelsInclude: [{ key: 'preview-content', includes: ['visible fixture file'] }],
      labelsExclude: [{ key: 'preview-content', excludes: ['preview-image-race.png'] }],
      selected: ['entry-readme.txt'],
      urlRequestsExpected: [],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-image-dismiss',
      fixtureName: 'preview-image-dismiss',
      script: 'preview-image-dismiss.json',
      absentKeys: ['preview-panel', 'image-preview-panel', 'image-preview-canvas'],
      urlRequestsExpected: [],
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'preview-read-error',
      script: 'preview-read-error.json',
      requiredKeys: ['preview-panel', 'preview-error', 'preview-close'],
      roles: { 'preview-error': 'alert' },
      labelsInclude: {
        key: 'preview-error',
        includes: ['Preview blocked for sensitive path component: .ssh'],
      },
      snapshotDirectory: 'isolated-home/Documents/.ssh',
    },
    {
      name: 'settings-panel-controls',
      script: 'settings-panel-controls.json',
      requiredKeys: [
        'settings-panel',
        'settings-sort-size',
        'settings-order-desc',
        'settings-hidden-toggle',
        'settings-recent-toggle',
        'settings-view-grid',
        'settings-folders-first',
      ],
      checkedKeys: [
        'settings-sort-size',
        'settings-order-desc',
        'settings-hidden-toggle',
        'settings-view-grid',
      ],
      uncheckedKeys: ['settings-recent-toggle'],
      absentKeys: ['sidebar-recents', 'sidebar-recent-0'],
      orderedItems: [
        'entry-Project',
        'entry-sort-large.txt',
        'entry-readme.txt',
        'entry-.hidden.txt',
        'entry-sort-small.txt',
      ],
      labelsEqual: [
        {
          key: 'settings-folders-first',
          equals: 'Folders are always listed before files.',
        },
      ],
      settingsValues: {
        sortBy: 'size',
        sortOrder: 'desc',
        showHiddenFiles: true,
        showRecentFiles: false,
        viewMode: 'grid',
        theme: 'nord',
        useSystemTheme: false,
        enableIndexer: false,
        startupPath: 'isolated-home/Documents',
      },
      bookmarkSettings: ['isolated-home/Downloads'],
      recentFiles: ['isolated-home/Downloads/download.txt', 'isolated-home/Documents/readme.txt'],
      showRecentFiles: false,
      legacyFiles: {
        'settings.json': '{"legacyFixture":"v3-main-keep"}\n',
        'home-settings.json': '{"legacyFixture":"v3-home-keep"}\n',
      },
    },
    {
      name: 'settings-primary-shortcut',
      script: 'settings-primary-shortcut.json',
      requiredKeys: ['settings-panel', 'settings-open', 'settings-sort-name', 'settings-view-list'],
      checkedKeys: [
        'settings-open',
        'settings-sort-name',
        'settings-order-asc',
        'settings-view-list',
      ],
      legacyFiles: {
        'settings.json': '{"legacyFixture":"v3-main-keep"}\n',
        'home-settings.json': '{"legacyFixture":"v3-home-keep"}\n',
      },
    },
    {
      name: 'shortcuts-navigation-defaults',
      script: 'fixture:shortcuts-navigation-defaults.json',
      addressValueEquals: 'Home',
      requiredKeys: ['home-dashboard', 'home-quick-access', 'home-recents'],
    },
    {
      name: 'shortcuts-tab-cycle',
      script: 'shortcuts-tab-cycle.json',
      requiredKeys: ['tab-strip', 'tab-1'],
      absentKeys: ['tab-2'],
      activeTabKey: 'tab-1',
      addressValueEquals: '<fixture-root>/isolated-home/Documents',
    },
    {
      name: 'shortcuts-search-override',
      script: 'shortcuts-search-override.json',
      present: ['entry-nested.txt'],
      absentKeys: ['file-search-panel'],
      addressValueEquals: '<fixture-root>/isolated-home/Documents/Project',
    },
    {
      name: 'shortcuts-settings-override',
      script: 'shortcuts-settings-override.json',
      requiredKeys: ['settings-panel', 'settings-open'],
      checkedKeys: ['settings-open'],
    },
    {
      name: 'shortcuts-navigation-override',
      script: 'shortcuts-navigation-override.json',
      addressValueEquals: '<fixture-root>/isolated-home/Documents',
      filesystemPresent: ['isolated-home/Downloads/OverrideFolder'],
      filesystemAbsent: ['isolated-home/Documents/OverrideFolder'],
    },
    {
      name: 'shortcuts-invalid-duplicate',
      script: 'shortcuts-invalid-duplicate.json',
      requiredKeys: ['settings-panel'],
      absentKeys: ['file-search-panel', 'file-name-panel'],
    },
    {
      name: 'shortcuts-text-edit-precedence',
      script: 'shortcuts-text-edit-precedence.json',
      present: ['entry-Project', 'entry-readme.txt'],
      selected: [],
      addressValueEquals: 'text-editor-was-not-intercepted',
    },
    {
      name: 'shortcuts-properties-preview',
      script: 'fixture:shortcuts-properties-preview.json',
      requiredKeys: ['preview-panel', 'preview-content', 'preview-close'],
      labelsInclude: [{ key: 'preview-content', includes: ['visible fixture file'] }],
    },
    {
      name: 'shortcuts-hidden-folder-undo-redo',
      script: 'fixture:shortcuts-hidden-folder-undo-redo.json',
      present: ['entry-.hidden.txt', 'entry-KeyboardFolder'],
      requiredKeys: ['action-status'],
      statusIncludes: 'Redo completed',
    },
    {
      name: 'shortcuts-copy-paste',
      script: 'shortcuts-copy-paste.json',
      initializeRecovery: true,
      statusIncludes: 'Copy completed',
      filesystem: [
        { path: 'isolated-home/Downloads/Project/nested.txt', contents: 'nested fixture file\n' },
        { path: 'isolated-home/Downloads/readme.txt', contents: 'visible fixture file\n' },
      ],
    },
    {
      name: 'shortcuts-cut-paste',
      script: 'shortcuts-cut-paste.json',
      initializeRecovery: true,
      statusIncludes: 'Move completed',
      filesystem: [
        { path: 'isolated-home/Downloads/Project/nested.txt', contents: 'nested fixture file\n' },
        { path: 'isolated-home/Downloads/readme.txt', contents: 'visible fixture file\n' },
      ],
      filesystemAbsent: ['isolated-home/Documents/Project', 'isolated-home/Documents/readme.txt'],
    },
    {
      name: 'command-palette-actions',
      script: 'fixture:command-palette-actions.json',
      requiredKeys: [
        'command-palette',
        'command-result-search',
        'command-result-new-file',
        'command-result-new-window',
        'command-result-restore-closed-tab',
      ],
      absentKeys: ['command-result-command-palette'],
      focusedKeys: ['command-palette-search'],
    },
    {
      name: 'command-palette-button',
      script: 'fixture:command-palette-button.json',
      requiredKeys: ['command-palette', 'command-palette-search'],
      focusedKeys: ['command-palette-search'],
    },
    {
      name: 'command-palette-filter',
      script: 'fixture:command-palette-filter.json',
      requiredKeys: ['command-palette', 'command-palette-search', 'command-result-search'],
      absentKeys: ['command-result-settings', 'command-empty'],
      roles: {
        'command-palette': 'dialog',
        'command-palette-search': 'text-input',
        'command-results': 'list-box',
        'command-result-search': 'list-box-option',
      },
      labelsInclude: [{ key: 'command-result-search', includes: ['Search'] }],
    },
    {
      name: 'command-palette-enter',
      script: 'fixture:command-palette-enter.json',
      requiredKeys: ['file-search-panel', 'file-search-field'],
      absentKeys: ['command-palette', 'command-result-search'],
    },
    {
      name: 'command-palette-escape',
      script: 'fixture:command-palette-escape.json',
      absentKeys: ['command-palette', 'command-result-search', 'file-search-panel'],
      focusedKeys: ['command-palette-open'],
    },
    {
      name: 'command-palette-navigation',
      script: 'fixture:command-palette-navigation.json',
      requiredKeys: ['command-palette', 'command-palette-search', 'command-result-search'],
      selectedKeys: ['command-result-search'],
      focusedKey: 'command-palette-search',
      activeDescendant: { key: 'command-palette-search', equals: 'command-result-search' },
      visibleWithin: [{ key: 'command-result-search', container: 'command-results' }],
    },
    {
      name: 'command-palette-navigation-scrolled',
      script: 'fixture:command-palette-navigation-scrolled.json',
      requiredKeys: [
        'command-palette',
        'command-palette-search',
        'command-result-restore-closed-tab',
      ],
      selectedKeys: ['command-result-restore-closed-tab'],
      focusedKey: 'command-palette-search',
      activeDescendant: {
        key: 'command-palette-search',
        equals: 'command-result-restore-closed-tab',
      },
      visibleWithin: [{ key: 'command-result-restore-closed-tab', container: 'command-results' }],
    },
    {
      name: 'command-palette-roving-navigation',
      script: 'fixture:command-palette-roving-navigation.json',
      requiredKeys: ['command-palette', 'command-palette-close', 'command-result-go-back'],
      selectedKeys: ['command-result-go-back'],
      focusedKey: 'command-result-go-back',
      activeDescendant: { key: 'command-palette-search', equals: 'command-result-go-back' },
      visibleWithin: [{ key: 'command-result-go-back', container: 'command-results' }],
    },
    {
      name: 'command-palette-tab-trap',
      script: 'fixture:command-palette-tab-trap.json',
      requiredKeys: ['command-palette', 'command-palette-close', 'command-result-search'],
      focusedKey: 'command-palette-close',
    },
    {
      name: 'command-palette-focused-enter',
      script: 'fixture:command-palette-focused-enter.json',
      requiredKeys: ['file-action-name'],
      absentKeys: ['command-palette', 'command-result-new-file'],
      focusedKeys: ['file-action-name'],
    },
    {
      name: 'command-palette-empty',
      script: 'fixture:command-palette-empty.json',
      requiredKeys: ['command-palette', 'command-palette-search', 'command-empty'],
      absentKeys: ['command-result-search', 'file-search-panel', 'file-action-name'],
      focusedKey: 'command-palette-search',
    },
    {
      name: 'shortcuts-new-file',
      script: 'fixture:shortcuts-new-file.json',
      present: ['entry-keyboard-created.txt'],
      absentKeys: ['file-name-panel'],
      requiredKeys: ['action-status'],
      statusIncludes: 'Rename completed',
      filesystem: [{ path: 'isolated-home/Documents/keyboard-created.txt', contents: '' }],
    },
    {
      name: 'shortcuts-new-file-conflict',
      script: 'fixture:shortcuts-new-file-conflict.json',
      present: ['entry-readme.txt', 'entry-File.txt'],
      requiredKeys: ['action-status', 'file-action-name'],
      valuesEqual: [{ key: 'file-action-name', equals: 'readme.txt' }],
      statusIncludes: 'Rename failed',
      filesystem: [
        { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
        { path: 'isolated-home/Documents/File.txt', contents: '' },
      ],
    },
    {
      name: 'shortcuts-restore-closed-tab',
      script: 'fixture:shortcuts-restore-closed-tab.json',
      requiredKeys: ['tab-strip', 'tab-1', 'tab-2'],
      activeTabKey: 'tab-2',
      activeTabLabelIncludes: ['Downloads', 'selected download.txt'],
      enabledKeys: ['nav-back'],
      tabIds: ['tab-1', 'tab-2'],
      tabState: {
        activeTabId: 'tab-2',
        tabs: [
          {
            id: 'tab-1',
            path: 'isolated-home/Documents',
            history: ['isolated-home/Documents'],
            historyIndex: 0,
            selectedItems: [],
          },
          {
            id: 'tab-2',
            path: 'isolated-home/Downloads',
            history: ['isolated-home/Documents', 'isolated-home/Downloads'],
            historyIndex: 1,
            selectedItems: ['isolated-home/Downloads/download.txt'],
          },
        ],
      },
    },
    {
      name: 'shortcuts-restore-closed-tab-bound',
      script: 'fixture:shortcuts-restore-closed-tab-bound.json',
      requiredKeys: [
        'action-status',
        'tab-1',
        'tab-3',
        'tab-4',
        'tab-5',
        'tab-6',
        'tab-7',
        'tab-8',
        'tab-9',
        'tab-10',
        'tab-11',
        'tab-12',
      ],
      absentKeys: ['tab-2'],
      activeTabKey: 'tab-3',
      statusIncludes: 'No recently closed tab to restore',
    },
    {
      name: 'watcher-sibling-write',
      script: 'watcher-preview.json',
      externalWatcher: true,
      watcherMutation: 'sibling',
      present: ['entry-watcher-external.txt'],
      selected: ['entry-readme.txt'],
      requiredKeys: ['preview-panel', 'preview-content'],
      absentKeys: ['listing-loading'],
      labelsInclude: [{ key: 'preview-content', includes: ['visible fixture file'] }],
      filesystem: [
        {
          path: 'isolated-home/Documents/watcher-external.txt',
          contents: 'created outside the app after watcher-ready\n',
        },
      ],
    },
    {
      name: 'watcher-selected-replacement',
      script: 'watcher-preview.json',
      externalWatcher: true,
      watcherMutation: 'replace',
      present: ['entry-readme.txt'],
      selected: ['entry-readme.txt'],
      requiredKeys: ['preview-panel', 'preview-content'],
      absentKeys: ['listing-loading'],
      labelsInclude: [{ key: 'preview-content', includes: ['readme has new bytes'] }],
      labelsExclude: [{ key: 'preview-content', excludes: ['visible fixture file'] }],
      filesystem: [
        {
          path: 'isolated-home/Documents/readme.txt',
          contents: 'readme has new bytes\n',
        },
      ],
    },
    {
      name: 'watcher-image-replacement',
      fixtureName: 'watcher-image-replacement',
      script: 'watcher-image-preview.json',
      externalWatcher: true,
      watcherMutation: 'image-replace',
      captureAtSize: '800x600',
      selected: ['entry-preview-image-known.png'],
      requiredKeys: [
        'image-preview-panel',
        'image-preview-canvas',
        'image-preview-dimensions',
        'preview-close',
      ],
      labelsInclude: [{ key: 'image-preview-dimensions', includes: ['80 × 160 px'] }],
      imagePixels: {
        width: 80,
        height: 160,
        aspectRatio: 0.5,
        quadrants: [
          { name: 'top-left orange', position: [0.25, 0.25], expected: [255, 128, 0, 255] },
          { name: 'top-right violet', position: [0.75, 0.25], expected: [128, 0, 255, 255] },
          { name: 'bottom-left cyan', position: [0.25, 0.75], expected: [0, 255, 255, 255] },
          { name: 'bottom-right white', position: [0.75, 0.75], expected: [255, 255, 255, 255] },
        ],
      },
      urlRequestsExpected: [],
    },
    {
      name: 'watcher-selected-removal',
      script: 'watcher-preview.json',
      externalWatcher: true,
      watcherMutation: 'remove',
      absent: ['entry-readme.txt'],
      selected: [],
      requiredKeys: ['preview-panel', 'preview-empty-selection'],
      absentKeys: ['listing-loading'],
      filesystemAbsent: ['isolated-home/Documents/readme.txt'],
    },
    {
      name: 'watcher-selected-unsuitable',
      script: 'watcher-preview.json',
      externalWatcher: true,
      watcherMutation: 'unsuitable',
      present: ['entry-readme.txt'],
      selected: ['entry-readme.txt'],
      requiredKeys: ['preview-panel', 'preview-empty-selection'],
      absentKeys: ['listing-loading'],
      filesystemPresent: ['isolated-home/Documents/readme.txt'],
    },
    {
      name: 'watcher-nonregular-preview',
      fixtureName: 'watcher-external-write',
      script: 'watcher-fifo-preview.json',
      externalWatcher: true,
      watcherMutation: 'fifo',
      requiresMac: true,
      present: ['entry-readme.txt'],
      requiredKeys: ['preview-panel', 'preview-state', 'preview-error'],
      statusKey: 'preview-state',
      statusIncludes: 'Preview failed',
      labelsInclude: [{ key: 'preview-error', includes: ['Refusing to read a non-regular file'] }],
    },
    {
      name: 'watcher-nonregular-preview-dismiss',
      fixtureName: 'watcher-external-write',
      script: 'watcher-fifo-preview-dismiss.json',
      externalWatcher: true,
      watcherMutation: 'fifo-dismiss',
      requiresMac: true,
      present: ['entry-readme.txt'],
      absentKeys: ['preview-panel', 'listing-loading'],
    },
    {
      name: 'file-context-menu',
      script: 'file-context-menu.json',
      roles: {
        'file-context-menu': 'menu',
        'context-open': 'menu-item',
        'context-properties': 'menu-item',
      },
      requiredKeys: [
        'file-context-menu',
        'context-open',
        'context-rename',
        'context-copy',
        'context-cut',
        'context-properties',
      ],
      absentKeys: ['context-new-folder', 'context-paste'],
      selected: ['entry-readme.txt'],
    },
    {
      name: 'file-context-keyboard',
      script: 'file-context-keyboard.json',
      roles: {
        'file-context-menu': 'menu',
        'context-open': 'menu-item',
        'context-properties': 'menu-item',
      },
      requiredKeys: [
        'file-context-menu',
        'context-open',
        'context-rename',
        'context-copy',
        'context-cut',
        'context-properties',
      ],
      selected: ['entry-readme.txt'],
    },
    {
      name: 'file-context-copy',
      script: 'file-context-copy.json',
      initializeRecovery: true,
      present: ['entry-download.txt'],
      requiredKeys: ['action-status'],
      statusIncludes: 'Copy completed',
      filesystem: [
        {
          path: 'isolated-home/Downloads/readme.txt',
          contents: 'visible fixture file\n',
        },
      ],
    },
    {
      name: 'folder-context-actions',
      script: 'folder-context-actions.json',
      initializeRecovery: true,
      present: ['entry-readme.txt'],
      filesystem: [
        {
          path: 'isolated-home/Documents/Project/CreatedFromMenu/readme.txt',
          contents: 'visible fixture file\n',
        },
      ],
    },
    {
      name: 'folder-context-paste-status',
      script: 'folder-context-paste-status.json',
      initializeRecovery: true,
      present: ['entry-CreatedFromMenu'],
      requiredKeys: ['action-status'],
      statusIncludes: 'Copy completed',
      filesystem: [
        {
          path: 'isolated-home/Documents/Project/CreatedFromMenu/readme.txt',
          contents: 'visible fixture file\n',
        },
      ],
    },
    {
      name: 'folder-context-menu',
      script: 'folder-context-menu.json',
      roles: {
        'file-context-menu': 'menu',
        'context-open': 'menu-item',
        'context-properties': 'menu-item',
      },
      requiredKeys: [
        'file-context-menu',
        'context-open',
        'context-rename',
        'context-copy',
        'context-cut',
        'context-properties',
        'context-new-folder',
        'context-paste',
      ],
      selected: ['entry-Project'],
    },
    {
      name: 'properties-file-checksum',
      script: 'properties-file-checksum.json',
      requiredKeys: [
        'properties-panel',
        'property-name',
        'property-kind',
        'property-path',
        'property-size',
        'property-created',
        'property-modified',
        'property-owner',
        'property-permissions',
        'property-signature',
        'property-checksum-value',
      ],
      labelsInclude: [
        { key: 'property-name', includes: ['readme.txt'] },
        { key: 'property-kind', includes: ['File'] },
        { key: 'property-path', includes: ['Documents/readme.txt'] },
        { key: 'property-size', includes: ['21 bytes'] },
        {
          key: 'property-checksum-value',
          includes: ['SHA-256', 'd309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d'],
        },
      ],
    },
    {
      name: 'properties-folder',
      script: 'properties-folder.json',
      requiredKeys: [
        'properties-panel',
        'property-name',
        'property-kind',
        'property-path',
        'property-size',
        'property-owner',
        'property-permissions',
      ],
      labelsInclude: [
        { key: 'property-name', includes: ['Project'] },
        { key: 'property-kind', includes: ['Folder'] },
        { key: 'property-path', includes: ['Documents/Project'] },
      ],
    },
    {
      name: 'properties-navigation-close',
      script: 'properties-navigation-close.json',
      present: ['entry-download.txt'],
      absentKeys: ['properties-panel', 'property-checksum'],
    },
    {
      name: 'folder-navigation',
      script: 'open-folder.json',
      present: ['entry-nested.txt'],
      absent: ['entry-Project'],
    },
    {
      name: 'folder-history',
      script: 'folder-history.json',
      present: ['entry-Project', 'entry-readme.txt'],
      absent: ['entry-nested.txt'],
    },
    {
      name: 'sidebar-location',
      script: 'sidebar-location.json',
      present: ['entry-download.txt'],
      absent: ['entry-Project'],
    },
    {
      name: 'shell-home-1200',
      script: 'shell-chrome-home.json',
      captureAtSize: '1200x800',
      requiredKeys: [
        'home-dashboard',
        'home-quick-access',
        'home-recents',
        'home-bookmarks',
        'home-drives',
        'home-recent-0',
        'home-bookmark-0',
      ],
      boundsWithin: [
        { key: 'home-dashboard', container: 'browser-body', fullyContained: true },
        { key: 'status-bar', container: 'browser-shell', fullyContained: true },
      ],
    },
    {
      name: 'shell-home-800',
      script: 'shell-chrome-home.json',
      captureAtSize: '800x500',
      requiredKeys: ['home-dashboard', 'home-quick-access', 'home-recents', 'home-drives'],
      boundsWithin: [
        { key: 'home-dashboard', container: 'browser-body', fullyContained: true },
        { key: 'status-bar', container: 'browser-shell', fullyContained: true },
      ],
    },
    {
      name: 'shell-list-800',
      script: 'shell-chrome-list.json',
      captureAtSize: '800x500',
      requiredKeys: [
        'browser-body',
        'breadcrumb-bar',
        'breadcrumb-home',
        'breadcrumb-Documents',
        'path-control',
        'address-edit',
        'sidebar-toggle',
        'sidebar-resize-grip',
        'inspector-toggle',
      ],
      roles: { 'breadcrumb-bar': 'group' },
      boundsWithin: [
        { key: 'browser-toolbar', container: 'browser-shell', fullyContained: true },
        { key: 'path-control', container: 'browser-toolbar', fullyContained: true, minWidth: 120 },
        { key: 'address-edit', container: 'path-control', fullyContained: true },
        { key: 'sidebar-resize-grip', container: 'browser-body', fullyContained: true },
      ],
    },
    {
      name: 'shell-list-1200',
      script: 'shell-chrome-list.json',
      captureAtSize: '1200x800',
      requiredKeys: ['browser-body', 'breadcrumb-bar', 'sidebar-content', 'entry-readme.txt'],
      boundsWithin: [
        { key: 'browser-toolbar', container: 'browser-shell', fullyContained: true },
        { key: 'path-control', container: 'browser-toolbar', fullyContained: true },
      ],
    },
    {
      name: 'shell-address-edit',
      script: 'shell-chrome-address-edit.json',
      captureAtSize: '800x500',
      requiredKeys: ['path-control', 'browser-address', 'nav-go'],
      absentKeys: ['breadcrumb-bar', 'address-edit'],
      focusedKey: 'browser-address',
      boundsWithin: [
        { key: 'browser-address', container: 'path-control', fullyContained: true, minWidth: 180 },
        { key: 'nav-go', container: 'path-control', fullyContained: true },
      ],
    },
    {
      name: 'shell-overflow-1200',
      script: 'shell-chrome-overflow-open.json',
      captureAtSize: '1200x800',
      requiredKeys: [
        'file-more-actions',
        'file-action-overflow',
        'file-action-primary',
        'file-action-tools',
        'file-open',
        'archive-open',
        'theme-picker',
      ],
      checkedKeys: ['file-more-actions'],
      boundsWithin: [
        { key: 'file-action-overflow', container: 'browser-shell', fullyContained: true },
        { key: 'file-open', container: 'file-action-primary', fullyContained: true },
      ],
    },
    {
      name: 'shell-overflow-520',
      script: 'shell-chrome-overflow-open.json',
      captureAtSize: '520x500',
      requiredKeys: ['file-action-overflow', 'file-action-primary', 'file-action-tools'],
      focusedKey: 'file-more-actions',
      checkedKeys: ['file-more-actions'],
      boundsWithin: [
        { key: 'file-action-overflow', container: 'browser-shell', fullyContained: true },
        { key: 'theme-picker', container: 'file-action-tools', fullyContained: true },
      ],
    },
    {
      name: 'shell-grid-1200',
      script: 'shell-chrome-grid.json',
      captureAtSize: '1200x800',
      role: 'grid-cell',
      present: ['entry-Project'],
      checkedKeys: ['view-grid'],
      requiredKeys: ['browser-body', 'breadcrumb-bar', 'sidebar-content', 'inspector-toggle'],
      boundsWithin: [
        { key: 'browser-body', container: 'browser-shell', fullyContained: true },
        { key: 'file-grid-viewport', container: 'browser-body', fullyContained: true },
      ],
    },
    {
      name: 'shell-grid-800',
      script: 'shell-chrome-grid.json',
      captureAtSize: '800x500',
      role: 'grid-cell',
      present: ['entry-Project'],
      checkedKeys: ['view-grid'],
      requiredKeys: ['browser-body', 'file-grid-viewport', 'inspector-toggle'],
      boundsWithin: [
        { key: 'browser-body', container: 'browser-shell', fullyContained: true },
        { key: 'file-grid-viewport', container: 'browser-body', fullyContained: true },
      ],
    },
    {
      name: 'shell-inspector-1200',
      script: 'shell-chrome-inspector.json',
      captureAtSize: '1200x800',
      selectedKeys: ['entry-readme.txt'],
      checkedKeys: ['inspector-toggle'],
      requiredKeys: [
        'inspector-panel',
        'inspector-resize-grip',
        'inspector-name',
        'inspector-kind',
      ],
      boundsWithin: [
        { key: 'inspector-panel', container: 'browser-body', fullyContained: true },
        { key: 'inspector-resize-grip', container: 'browser-body', fullyContained: true },
      ],
    },
    {
      name: 'shell-inspector-800',
      script: 'shell-chrome-inspector.json',
      captureAtSize: '800x500',
      selectedKeys: ['entry-readme.txt'],
      checkedKeys: ['inspector-toggle'],
      requiredKeys: [
        'inspector-panel',
        'inspector-resize-grip',
        'inspector-name',
        'inspector-kind',
      ],
      boundsWithin: [
        { key: 'inspector-panel', container: 'browser-body', fullyContained: true },
        { key: 'inspector-resize-grip', container: 'browser-body', fullyContained: true },
      ],
    },
    {
      name: 'shell-inspector-collapse',
      script: 'shell-chrome-inspector-close.json',
      captureAtSize: '800x500',
      uncheckedKeys: ['inspector-toggle'],
      absentKeys: ['inspector-panel', 'inspector-resize-grip'],
    },
    {
      name: 'shell-breadcrumb-navigation',
      script: 'shell-chrome-breadcrumb.json',
      addressValueEquals: '<fixture-root>/isolated-home',
      requiredKeys: ['breadcrumb-bar', 'breadcrumb-home'],
      present: ['entry-Documents', 'entry-Downloads'],
    },
    {
      name: 'shell-sidebar-resize',
      script: 'shell-chrome-sidebar-resize.json',
      captureAtSize: '1200x800',
      boundsWithin: [
        { key: 'browser-sidebar', container: 'browser-body', fullyContained: true, minWidth: 280 },
      ],
    },
    {
      name: 'shell-inspector-resize',
      script: 'shell-chrome-inspector-resize.json',
      captureAtSize: '1200x800',
      requiredKeys: ['inspector-panel', 'inspector-resize-grip'],
      boundsWithin: [
        { key: 'inspector-panel', container: 'browser-body', fullyContained: true, minWidth: 320 },
      ],
    },
    {
      name: 'shell-narrow-access',
      script: 'shell-chrome-narrow-access.json',
      captureAtSize: '520x500',
      focusedKey: 'sidebar-toggle',
      checkedKeys: ['sidebar-toggle'],
      requiredKeys: [
        'sidebar-toggle',
        'inspector-toggle',
        'path-control',
        'address-edit',
        'view-grid',
      ],
      boundsWithin: [
        { key: 'browser-toolbar', container: 'browser-shell', fullyContained: true },
        { key: 'sidebar-toggle', container: 'browser-toolbar', fullyContained: true },
        { key: 'inspector-toggle', container: 'browser-toolbar', fullyContained: true },
        { key: 'path-control', container: 'browser-toolbar', fullyContained: true, minWidth: 100 },
      ],
    },
    {
      name: 'shell-sidebar-collapse',
      script: 'shell-chrome-sidebar-collapse.json',
      captureAtSize: '520x500',
      focusedKey: 'sidebar-toggle',
      uncheckedKeys: ['sidebar-toggle'],
      absentKeys: ['browser-sidebar', 'sidebar-content', 'sidebar-resize-grip'],
      requiredKeys: ['sidebar-toggle', 'path-control', 'address-edit', 'view-grid'],
      boundsWithin: [
        { key: 'sidebar-toggle', container: 'browser-toolbar', fullyContained: true },
        { key: 'path-control', container: 'browser-toolbar', fullyContained: true, minWidth: 100 },
      ],
    },
    {
      name: 'shell-accessibility-preferences',
      script: 'shell-chrome-list.json',
      captureAtSize: '1200x800',
      settingsBeforeRun: { largeText: true, highContrast: true, reduceMotion: true },
      requiredKeys: ['accessibility-mode-status'],
      labelsInclude: {
        key: 'accessibility-mode-status',
        includes: ['Large text', 'High contrast', 'Reduced motion'],
      },
      boundsWithin: [
        {
          key: 'entry-readme.txt',
          container: 'file-list-viewport',
          fullyContained: true,
          minHeight: 40,
        },
        { key: 'path-control', container: 'browser-toolbar', fullyContained: true },
      ],
    },
    {
      name: 'shell-accessibility-preferences-800',
      script: 'shell-chrome-accessibility-select.json',
      captureAtSize: '800x500',
      settingsBeforeRun: { largeText: true, highContrast: true, reduceMotion: true },
      requiredKeys: [
        'accessibility-mode-status',
        'entry-readme.txt',
        'file-list-cell-name-entry-readme.txt',
      ],
      labelsInclude: [
        {
          key: 'accessibility-mode-status',
          includes: ['Large text', 'High contrast', 'Reduced motion'],
        },
        { key: 'entry-readme.txt', includes: ['readme.txt', 'TXT file', '21 B'] },
      ],
      roles: { 'entry-readme.txt': 'row' },
      selectedKeysExactly: ['entry-readme.txt'],
      visibleWithin: [{ key: 'entry-readme.txt', container: 'file-list-viewport' }],
      // The 800px list row is wider than its viewport by 26px; keep the full Name cell visible,
      // prove the row's selectable area and 40px large-text minimum, then verify remaining cells
      // after horizontal scrolling in the companion case below.
      boundsWithin: [
        {
          key: 'entry-readme.txt',
          container: 'file-list-viewport',
          minHeight: 40,
        },
        {
          key: 'file-list-cell-name-entry-readme.txt',
          container: 'file-list-viewport',
          fullyContained: true,
          minHeight: 40,
        },
        { key: 'path-control', container: 'browser-toolbar', fullyContained: true },
      ],
    },
    {
      name: 'shell-accessibility-preferences-800-horizontal-scroll',
      script: 'shell-chrome-accessibility-scroll-right.json',
      captureAtSize: '800x500',
      settingsBeforeRun: { largeText: true, highContrast: true, reduceMotion: true },
      requiredKeys: [
        'accessibility-mode-status',
        'file-list-viewport',
        'entry-readme.txt',
        'file-list-cell-name-entry-readme.txt',
        'file-list-cell-type-entry-readme.txt',
        'file-list-cell-size-entry-readme.txt',
        'file-list-cell-modified-entry-readme.txt',
      ],
      labelsInclude: [
        {
          key: 'accessibility-mode-status',
          includes: ['Large text', 'High contrast', 'Reduced motion'],
        },
        { key: 'entry-readme.txt', includes: ['readme.txt', 'TXT file', '21 B'] },
        { key: 'file-list-cell-type-entry-readme.txt', includes: ['TXT file'] },
        { key: 'file-list-cell-size-entry-readme.txt', includes: ['21 B'] },
      ],
      labelsNonEmpty: ['file-list-cell-modified-entry-readme.txt'],
      roles: { 'entry-readme.txt': 'row' },
      selectedKeysExactly: ['entry-readme.txt'],
      scrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'horizontal', minimum: 1 }],
      visibleWithin: [
        { key: 'entry-readme.txt', container: 'file-list-viewport' },
        {
          key: 'file-list-cell-type-entry-readme.txt',
          container: 'file-list-viewport',
          fullyVisible: true,
        },
        {
          key: 'file-list-cell-size-entry-readme.txt',
          container: 'file-list-viewport',
          fullyVisible: true,
        },
        {
          key: 'file-list-cell-modified-entry-readme.txt',
          container: 'file-list-viewport',
          fullyVisible: true,
        },
      ],
      boundsWithin: [
        { key: 'entry-readme.txt', container: 'file-list-viewport', minHeight: 40 },
        {
          key: 'file-list-cell-type-entry-readme.txt',
          container: 'file-list-viewport',
          fullyContained: true,
          minHeight: 40,
        },
        {
          key: 'file-list-cell-size-entry-readme.txt',
          container: 'file-list-viewport',
          fullyContained: true,
          minHeight: 40,
        },
        {
          key: 'file-list-cell-modified-entry-readme.txt',
          container: 'file-list-viewport',
          fullyContained: true,
          minHeight: 40,
        },
      ],
    },
    {
      name: 'editable-address',
      script: 'fixture:navigate-downloads.json',
      present: ['entry-download.txt'],
      absent: ['entry-Project'],
    },
    {
      name: 'visible-path-error',
      script: 'fixture:navigate-invalid.json',
      present: ['listing-error'],
    },
    { name: 'keyboard-selection', script: 'shell-arrow-down.json', selected: ['entry-readme.txt'] },
    { name: 'hidden-toggle', script: 'toggle-hidden.json', present: ['entry-.hidden.txt'] },
    {
      name: 'grid-switch',
      script: 'shell-toggle-grid.json',
      role: 'grid-cell',
      present: ['entry-Project'],
    },
    {
      name: 'file-actions',
      script: 'file-actions.json',
      initializeRecovery: true,
      present: ['entry-readme.txt'],
      requiredKeys: ['action-status'],
      absentKeys: ['file-undo', 'file-redo', 'file-action-overflow'],
      statusIncludes: 'Redo completed',
      filesystem: [
        {
          path: 'isolated-home/Documents/Renamed/readme.txt',
          contents: 'visible fixture file\n',
        },
        {
          path: 'isolated-home/Downloads/move-me.txt',
          contents: 'move fixture file\n',
        },
      ],
      filesystemAbsent: ['isolated-home/Documents/Archive', 'isolated-home/Documents/move-me.txt'],
    },
    {
      name: 'overflow-new-folder-keyboard',
      script: 'overflow-new-folder-keyboard.json',
      requiredKeys: ['file-name-panel', 'file-action-name'],
      focusedKey: 'file-action-name',
      valuesEqual: [{ key: 'file-action-name', equals: 'Keyboard Folder' }],
    },
    {
      name: 'transfer-progress-copy',
      script: 'transfer-progress-copy.json',
      initializeRecovery: true,
      present: ['entry-download.txt'],
      requiredKeys: ['action-status'],
      statusIncludes: 'Copy completed after 1 of 1 items',
      filesystem: [
        {
          path: 'isolated-home/Downloads/readme.txt',
          contents: 'visible fixture file\n',
        },
      ],
    },
    {
      name: 'transfer-progress-cancel',
      script: 'transfer-progress-cancel.json',
      initializeRecovery: true,
      fixtureTransferTwoSources: true,
      timeoutMs: 20_000,
      present: ['entry-download.txt'],
      requiredKeys: ['action-status'],
      statusIncludes: 'Copy cancelled after 1 of 2 items',
      filesystem: [
        {
          path: 'isolated-home/Documents/transfer-first.txt',
          contents: 'first cancellable source\n',
        },
        {
          path: 'isolated-home/Documents/transfer-second.txt',
          contents: 'second cancellable source\n',
        },
      ],
      filesystemAbsent: [
        'isolated-home/Downloads/transfer-first.txt',
        'isolated-home/Downloads/transfer-second.txt',
      ],
    },
    {
      name: 'file-conflict',
      script: 'file-conflict.json',
      requiredKeys: [
        'action-status',
        'file-conflict-panel',
        'conflict-overwrite',
        'conflict-rename',
        'conflict-cancel',
      ],
      statusIncludes: 'readme.txt',
      filesystem: [
        {
          path: 'isolated-home/Downloads/readme.txt',
          contents: 'destination before conflict\n',
        },
      ],
    },
    {
      name: 'recovery-review',
      script: 'recovery-review.json',
      initializeRecovery: true,
      requiredKeys: ['recovery-panel', 'recovery-status', 'recovery-item-review-staged'],
      absentKeys: ['recovery-review-ready'],
      statusKey: 'recovery-status',
      statusIncludes: 'review-ready',
      filesystem: [
        {
          path: 'staged/recovery-payload.bin',
          contents: 'keep recovery bytes intact\n',
        },
      ],
      recoveryJournal: {
        completed: 'review-ready',
        unfinished: 'review-staged',
        unfinishedStatus: 'needsAttention',
      },
    },
    {
      name: 'browser-tabs',
      script: 'browser-tabs.json',
      requiredKeys: ['tab-strip', 'tab-new', 'tab-1', 'tab-2'],
      selected: ['entry-nested.txt'],
      activeTabKey: 'tab-1',
      activeTabLabelIncludes: ['Project', 'nested.txt'],
      tabLabelsInclude: [{ key: 'tab-2', includes: ['Downloads', 'download.txt'] }],
      tabState: {
        activeTabId: 'tab-1',
        tabs: [
          {
            id: 'tab-1',
            path: 'isolated-home/Documents/Project',
            history: ['isolated-home/Documents', 'isolated-home/Documents/Project'],
            historyIndex: 1,
            selectedItems: ['isolated-home/Documents/Project/nested.txt'],
          },
          {
            id: 'tab-2',
            path: 'isolated-home/Downloads',
            history: ['isolated-home/Documents', 'isolated-home/Downloads'],
            historyIndex: 1,
            selectedItems: ['isolated-home/Downloads/download.txt'],
          },
        ],
      },
    },
    {
      name: 'multi-select-primary-toggle',
      script: 'multi-select-primary-toggle.json',
      selected: ['entry-Project', 'entry-readme.txt'],
      requiredKeys: ['file-more-actions'],
      statusIncludes: '2 selected · Primary Project',
    },
    {
      name: 'multi-select-primary-remove',
      script: 'multi-select-primary-remove.json',
      selected: ['entry-Project'],
      statusIncludes: 'Selected Project',
    },
    {
      name: 'multi-select-shift-range-list',
      script: 'multi-select-shift-range-list.json',
      selected: ['entry-Project', 'entry-readme.txt'],
    },
    {
      name: 'multi-select-shift-range-grid',
      script: 'multi-select-shift-range-grid.json',
      selected: ['entry-Project', 'entry-readme.txt'],
      requiredKeys: ['view-grid', 'file-more-actions'],
    },
    {
      name: 'batch-rename-preview',
      script: 'batch-rename-preview.json',
      requiredKeys: [
        'batch-rename-panel',
        'batch-rename-name-0',
        'batch-rename-name-1',
        'batch-rename-preview-0',
        'batch-rename-preview-1',
        'batch-rename-submit',
        'batch-rename-cancel',
      ],
      labelsEqual: [
        { key: 'batch-rename-name-0', equals: 'New name for batch-a.txt' },
        { key: 'batch-rename-name-1', equals: 'New name for batch-b.txt' },
        { key: 'batch-rename-original-0', equals: 'Original name: batch-a.txt' },
        { key: 'batch-rename-original-1', equals: 'Original name: batch-b.txt' },
        { key: 'batch-rename-preview-0', equals: 'batch-a.txt → renamed-a.txt' },
        { key: 'batch-rename-preview-1', equals: 'batch-b.txt → renamed-b.txt' },
      ],
      enabledKeys: ['batch-rename-submit'],
      filesystem: [
        { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
        { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
      ],
      filesystemAbsent: [
        'isolated-home/Documents/renamed-a.txt',
        'isolated-home/Documents/renamed-b.txt',
      ],
    },
    {
      name: 'batch-rename-success',
      script: 'batch-rename-success.json',
      absentKeys: [
        'batch-rename-panel',
        'batch-rename-name-0',
        'batch-rename-name-1',
        'batch-rename-preview-0',
        'batch-rename-preview-1',
        'batch-rename-submit',
        'batch-rename-cancel',
      ],
      statusIncludes: 'Batch rename completed',
      filesystem: [
        { path: 'isolated-home/Documents/renamed-a.txt', contents: 'batch alpha payload\n' },
        { path: 'isolated-home/Documents/renamed-b.txt', contents: 'batch beta payload\n' },
      ],
      filesystemAbsent: [
        'isolated-home/Documents/batch-a.txt',
        'isolated-home/Documents/batch-b.txt',
      ],
    },
    {
      name: 'batch-rename-undo',
      script: 'batch-rename-undo.json',
      statusIncludes: 'Undo completed',
      filesystem: [
        { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
        { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
      ],
      filesystemAbsent: [
        'isolated-home/Documents/undo-a.txt',
        'isolated-home/Documents/undo-b.txt',
      ],
    },
    {
      name: 'batch-rename-cancel',
      script: 'batch-rename-cancel.json',
      statusIncludes: 'Batch rename cancelled',
      filesystem: [
        { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
        { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
      ],
      filesystemAbsent: ['isolated-home/Documents/cancelled-a.txt'],
    },
    {
      name: 'batch-rename-empty',
      script: 'batch-rename-empty.json',
      requiredKeys: ['batch-rename-panel', 'batch-rename-error', 'batch-rename-submit'],
      statusKey: 'batch-rename-error',
      statusIncludes: 'Name cannot be empty',
      disabledKeys: ['batch-rename-submit'],
      filesystem: [
        { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
        { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
      ],
    },
    {
      name: 'batch-rename-duplicate',
      script: 'batch-rename-duplicate.json',
      requiredKeys: ['batch-rename-panel', 'batch-rename-error', 'batch-rename-submit'],
      statusKey: 'batch-rename-error',
      statusIncludes: 'Duplicate new names',
      disabledKeys: ['batch-rename-submit'],
      filesystem: [
        { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
        { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
      ],
    },
    {
      name: 'batch-rename-collision',
      script: 'batch-rename-collision.json',
      requiredKeys: ['batch-rename-panel', 'batch-rename-error', 'batch-rename-submit'],
      statusKey: 'batch-rename-error',
      statusIncludes: 'already exists',
      disabledKeys: ['batch-rename-submit'],
      filesystem: [
        { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
        { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
        {
          path: 'isolated-home/Documents/batch-existing.txt',
          contents: 'occupied target payload\n',
        },
      ],
    },
    {
      name: 'multi-select-copy-paste',
      script: 'multi-select-copy-paste.json',
      initializeRecovery: true,
      present: ['entry-Project', 'entry-readme.txt'],
      statusIncludes: 'Copy completed',
      filesystem: [
        {
          path: 'isolated-home/Downloads/Project/nested.txt',
          contents: 'nested fixture file\n',
          sha256: '72921e0b503149782dec0b8404a69cb2f8b3904b15c34f86e25c5a14ec190171',
        },
        {
          path: 'isolated-home/Downloads/readme.txt',
          contents: 'visible fixture file\n',
          sha256: 'd309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d',
        },
      ],
    },
    {
      name: 'multi-select-cut-paste',
      script: 'multi-select-cut-paste.json',
      initializeRecovery: true,
      present: ['entry-Project', 'entry-readme.txt'],
      statusIncludes: 'Move completed',
      filesystem: [
        {
          path: 'isolated-home/Downloads/Project/nested.txt',
          contents: 'nested fixture file\n',
          sha256: '72921e0b503149782dec0b8404a69cb2f8b3904b15c34f86e25c5a14ec190171',
        },
        {
          path: 'isolated-home/Downloads/readme.txt',
          contents: 'visible fixture file\n',
          sha256: 'd309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d',
        },
      ],
      filesystemAbsent: ['isolated-home/Documents/Project', 'isolated-home/Documents/readme.txt'],
    },
    {
      name: 'multi-select-tab-persistence',
      script: 'multi-select-tab-persistence.json',
      selected: ['entry-Project', 'entry-readme.txt'],
      requiredKeys: ['tab-strip', 'tab-1', 'tab-2'],
      activeTabKey: 'tab-1',
      tabState: {
        activeTabId: 'tab-1',
        tabs: [
          {
            id: 'tab-1',
            path: 'isolated-home/Documents',
            history: ['isolated-home/Documents'],
            historyIndex: 0,
            selectedItems: [
              'isolated-home/Documents/Project',
              'isolated-home/Documents/readme.txt',
            ],
          },
          {
            id: 'tab-2',
            path: 'isolated-home/Documents',
            history: ['isolated-home/Documents'],
            historyIndex: 0,
            selectedItems: [],
          },
        ],
      },
    },
    {
      name: 'tab-id-overflow',
      script: 'browser-tab-id-overflow.json',
      timeoutMs: 15000,
      requiredKeys: ['tab-strip', 'tab-18446744073709551615', 'tab-0', 'tab-7', 'tab-1'],
      activeTabKey: 'tab-1',
      tabIds: ['tab-18446744073709551615', 'tab-0', 'tab-7', 'tab-1'],
      tabState: {
        activeTabId: 'tab-1',
        tabs: [
          {
            id: 'tab-18446744073709551615',
            path: 'isolated-home/Documents',
            history: ['isolated-home/Documents'],
            historyIndex: 0,
            selectedItems: [],
          },
          {
            id: 'tab-0',
            path: 'isolated-home/Downloads',
            history: ['isolated-home/Downloads'],
            historyIndex: 0,
            selectedItems: [],
          },
          {
            id: 'tab-7',
            path: 'isolated-home/Desktop',
            history: ['isolated-home/Desktop'],
            historyIndex: 0,
            selectedItems: [],
          },
          {
            id: 'tab-1',
            path: 'isolated-home/Documents',
            history: ['isolated-home/Documents'],
            historyIndex: 0,
            selectedItems: [],
          },
        ],
      },
    },
    {
      name: 'browser-tab-close',
      script: 'browser-tab-close.json',
      requiredKeys: ['tab-strip', 'tab-4', 'tab-close-tab-4'],
      absentKeys: [
        'tab-1',
        'tab-2',
        'tab-3',
        'tab-close-tab-1',
        'tab-close-tab-2',
        'tab-close-tab-3',
      ],
      activeTabKey: 'tab-4',
      lastTabCloseKey: 'tab-close-tab-4',
    },
    {
      name: 'appearance-theme',
      script: 'appearance-theme.json',
      requiredKeys: [
        'theme-panel',
        'theme-default',
        'theme-dark',
        'theme-light',
        'theme-nord',
        'theme-catppuccin',
        'theme-dracula',
        'theme-solarized',
        'theme-github',
        'theme-system',
        'theme-status',
      ],
      selectedThemeKey: 'theme-nord',
      statusKey: 'theme-status',
      statusIncludes: 'nord · #2e3440',
      themeSettings: { theme: 'nord', useSystemTheme: false },
    },
    {
      name: 'appearance-system-theme',
      script: 'appearance-system-theme.json',
      requiredKeys: ['theme-panel', 'theme-system', 'theme-status'],
      selectedThemeKey: 'theme-system',
      statusKey: 'theme-status',
      statusMatches: '^system · (dark|light) · #[0-9a-f]{6}$',
      themeSettings: { theme: 'default', useSystemTheme: true },
    },
    {
      name: 'search-recursive-results',
      script: 'search-recursive-results.json',
      roles: { 'search-result-0': 'button' },
      requiredKeys: ['file-search-panel', 'file-search-field', 'search-results', 'search-result-0'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['nested.txt', 'File', 'Project'],
      },
    },
    {
      name: 'global-search-local-boundary',
      fixtureName: 'global-search-local-boundary',
      script: 'global-search-local-boundary.json',
      settingsBeforeRun: globalSearchSettings({ enableIndexer: false }),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: { absent: true },
      uncheckedKeys: ['search-scope-toggle'],
      requiredKeys: ['file-search-panel', 'search-empty'],
      labelsInclude: { key: 'search-empty', includes: ['VolumeBoundaryNeedleFolder'] },
      absentKeys: ['search-result-0'],
    },
    {
      name: 'global-search-global-boundary',
      fixtureName: 'global-search-global-boundary',
      script: 'global-search-global-boundary.json',
      settingsBeforeRun: globalSearchSettings(),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle'],
      roles: { 'search-result-0': 'button' },
      requiredKeys: ['file-search-panel', 'search-result-0'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['VolumeBoundaryNeedleFolder', 'Folder', 'CrossBoundary'],
      },
    },
    {
      name: 'global-search-default-root-boundary',
      fixtureName: 'global-search-default-root-boundary',
      script: 'global-search-default-root-boundary.json',
      settingsBeforeRun: globalSearchSettings(),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle'],
      requiredKeys: ['search-result-0'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['StandardRootNeedleFolder', 'Folder', 'Downloads'],
      },
    },
    {
      name: 'global-search-open-parent',
      fixtureName: 'global-search-open-parent',
      script: 'global-search-open-parent.json',
      settingsBeforeRun: globalSearchSettings(),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      addressValueEquals: '<fixture-root>/fixture-volume/CrossBoundary',
      present: ['entry-VolumeBoundaryNeedleFolder'],
      absent: ['entry-inside-marker.txt'],
      absentKeys: ['file-search-panel', 'search-result-0'],
      labelsExclude: [],
    },
    {
      name: 'global-search-content-disabled',
      fixtureName: 'global-search-content-disabled',
      script: 'global-search-content-disabled.json',
      settingsBeforeRun: globalSearchSettings(),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle'],
      uncheckedKeys: ['search-contents'],
      disabledKeys: ['search-contents'],
      requiredKeys: ['search-empty'],
      labelsInclude: { key: 'search-empty', includes: ['global content search marker'] },
      absentKeys: ['search-result-0'],
    },
    {
      name: 'global-search-content-setting-toggle',
      fixtureName: 'global-search-content-setting-toggle',
      script: 'global-search-content-setting-toggle.json',
      settingsBeforeRun: globalSearchSettings(),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle', 'search-contents'],
      requiredKeys: ['search-result-0'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['GlobalContentOnly.txt', 'Downloads', 'global content search marker'],
      },
      settingsValues: { globalContentSearch: true },
    },
    {
      name: 'global-search-content-clear-focus',
      fixtureName: 'global-search-content-clear-focus',
      script: 'global-search-content-clear-focus.json',
      settingsBeforeRun: globalSearchSettings({ globalContentSearch: true }),
      fixtureIsolatedUserRoots: true,
      checkedKeys: ['search-scope-toggle', 'search-contents'],
      focusedKey: 'file-search-field',
      requiredKeys: ['search-idle', 'search-clear', 'file-search-field'],
      absentKeys: ['search-result-0', 'search-empty', 'search-error'],
    },
    {
      name: 'global-search-content-hidden-off',
      fixtureName: 'global-search-content-hidden-off',
      script: 'global-search-content-hidden-off.json',
      settingsBeforeRun: globalSearchSettings({ globalContentSearch: true }),
      fixtureIsolatedUserRoots: true,
      checkedKeys: ['search-scope-toggle', 'search-contents'],
      requiredKeys: ['search-empty'],
      labelsInclude: { key: 'search-empty', includes: ['hidden global content marker'] },
      absentKeys: ['search-result-0'],
    },
    {
      name: 'global-search-content-hidden-on',
      fixtureName: 'global-search-content-hidden-on',
      script: 'global-search-content-hidden-on.json',
      settingsBeforeRun: globalSearchSettings({ globalContentSearch: true }),
      fixtureIsolatedUserRoots: true,
      checkedKeys: ['show-hidden', 'search-scope-toggle', 'search-contents'],
      requiredKeys: ['search-result-0'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['.hidden-global-content.txt', 'Downloads', 'hidden global content marker'],
      },
    },
    {
      name: 'global-search-indexer-disabled',
      fixtureName: 'global-search-indexer-disabled',
      script: 'global-search-indexer-disabled.json',
      settingsBeforeRun: globalSearchSettings({ enableIndexer: false }),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: { absent: true },
      checkedKeys: ['search-scope-toggle'],
      requiredKeys: ['search-error'],
      labelsInclude: { key: 'search-error', includes: ['Indexer is disabled'] },
      absentKeys: ['search-result-0'],
    },
    {
      name: 'global-search-hidden-off',
      fixtureName: 'global-search-hidden-off',
      script: 'global-search-hidden-off.json',
      settingsBeforeRun: globalSearchSettings(),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle'],
      requiredKeys: ['search-empty'],
      labelsInclude: { key: 'search-empty', includes: ['hidden-global-index-needle'] },
      absentKeys: ['search-result-0'],
    },
    {
      name: 'global-search-hidden-on',
      fixtureName: 'global-search-hidden-on',
      script: 'global-search-hidden-on.json',
      settingsBeforeRun: globalSearchSettings(),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['show-hidden', 'search-scope-toggle'],
      requiredKeys: ['search-result-0'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['.hidden-global-index-needle.txt', 'CrossBoundary'],
      },
    },
    {
      name: 'global-search-stale-query',
      fixtureName: 'global-search-stale-query',
      script: 'fixture:global-search-stale-query.json',
      settingsBeforeRun: globalSearchSettings({ globalContentSearch: true }),
      fixtureIsolatedUserRoots: true,
      checkedKeys: ['search-scope-toggle', 'search-contents'],
      requiredKeys: ['search-result-0'],
      absentKeys: ['search-empty', 'search-error'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['AAA-latest-global-content.txt', 'Downloads', 'latest-global-content-marker'],
      },
    },
    {
      name: 'global-search-home-default-shortcut',
      fixtureName: 'home-global-search-default-shortcut',
      script: 'fixture:global-search-home-default-shortcut.json',
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle'],
      requiredKeys: ['search-result-0'],
      labelsInclude: { key: 'search-result-0', includes: ['VolumeBoundaryNeedleFolder'] },
    },
    {
      name: 'global-search-home-toolbar',
      fixtureName: 'home-global-search-toolbar',
      script: 'fixture:global-search-home-toolbar.json',
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle'],
      requiredKeys: ['search-result-0'],
      labelsInclude: { key: 'search-result-0', includes: ['VolumeBoundaryNeedleFolder'] },
    },
    {
      name: 'global-search-home-remap',
      fixtureName: 'home-global-search-remap',
      script: 'fixture:global-search-home-remap.json',
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle'],
      requiredKeys: ['search-result-0'],
      labelsInclude: { key: 'search-result-0', includes: ['VolumeBoundaryNeedleFolder'] },
      settingsShortcutValues: { 'global-search': ['Ctrl', 'J'] },
    },
    {
      name: 'global-search-home-palette-visible',
      fixtureName: 'home-global-search-palette-visible',
      script: 'fixture:global-search-home-palette-visible.json',
      fixtureIsolatedUserRoots: true,
      requiredKeys: ['command-palette', 'command-result-global-search'],
      labelsInclude: { key: 'command-result-global-search', includes: ['Global Search'] },
    },
    {
      name: 'global-search-home-palette-activate',
      fixtureName: 'home-global-search-palette-activate',
      script: 'fixture:global-search-home-palette-activate.json',
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      checkedKeys: ['search-scope-toggle'],
      requiredKeys: ['search-result-0'],
      labelsInclude: { key: 'search-result-0', includes: ['VolumeBoundaryNeedleFolder'] },
    },
    {
      name: 'global-search-narrow',
      fixtureName: 'global-search-narrow',
      script: 'global-search-narrow.json',
      settingsBeforeRun: globalSearchSettings(),
      fixtureIsolatedUserRoots: true,
      globalIndexContract: globalSearchIndexContract,
      captureAtSize: '520x550',
      checkedKeys: ['search-scope-toggle'],
      requiredKeys: [
        'file-search-panel',
        'file-search-field',
        'search-scope-toggle',
        'search-result-0',
      ],
      boundsWithinViewport: [
        'file-search-panel',
        'file-search-field',
        'search-scope-toggle',
        'search-contents',
        'search-submit',
        'search-close',
      ],
    },
    {
      name: 'search-contents-match',
      fixtureName: 'search-contents',
      script: 'search-contents-match.json',
      checkedKeys: ['search-contents'],
      requiredKeys: ['search-result-0'],
      absentKeys: ['search-result-1'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['notes.txt', 'Project', 'Résumé [ready] for review.'],
      },
      firstSearchSnippet: 'Résumé [ready] for review.',
      snapshotDirectory: 'isolated-home/Documents',
    },
    {
      name: 'search-contents-switch-back',
      fixtureName: 'search-contents',
      script: 'search-contents-switch-back.json',
      uncheckedKeys: ['search-contents'],
      labelsInclude: { key: 'search-result-0', includes: ['release [ready].txt'] },
      absentKeys: ['search-result-1'],
      firstSearchSnippet: null,
    },
    {
      name: 'search-contents-hidden-off',
      fixtureName: 'search-contents',
      script: 'search-contents-hidden-off.json',
      checkedKeys: ['search-contents'],
      labelsInclude: { key: 'search-empty', includes: ['contents', 'draft marker'] },
      absentKeys: ['search-result-0'],
    },
    {
      name: 'search-contents-hidden-on',
      fixtureName: 'search-contents',
      script: 'search-contents-hidden-on.json',
      checkedKeys: ['search-contents', 'show-hidden'],
      labelsInclude: { key: 'search-result-0', includes: ['.draft.txt', 'Hidden draft marker.'] },
      absentKeys: ['search-result-1'],
    },
    {
      name: 'search-regex-name',
      script: 'search-regex-name.json',
      checkedKeys: ['search-regex'],
      uncheckedKeys: ['search-contents'],
      labelsInclude: { key: 'search-result-0', includes: ['nested.txt', 'Project'] },
      absentKeys: ['search-result-1'],
      firstSearchSnippet: null,
    },
    {
      name: 'search-regex-content',
      fixtureName: 'search-contents',
      script: 'search-regex-content.json',
      captureAtSize: '520x550',
      firstSearchSnippet: 'Résumé [ready] for review.',
      checkedKeys: ['search-regex', 'search-contents'],
      labelsInclude: {
        key: 'search-result-0',
        includes: ['notes.txt', 'Résumé [ready] for review.'],
      },
      absentKeys: ['search-result-1'],
    },
    {
      name: 'search-regex-invalid',
      script: 'search-regex-invalid.json',
      checkedKeys: ['search-regex'],
      labelsInclude: { key: 'search-error', includes: ['Invalid regex'] },
      absentKeys: ['search-empty', 'search-result-0'],
    },
    {
      name: 'search-regex-recover',
      fixtureName: 'search-contents',
      script: 'search-regex-recover.json',
      uncheckedKeys: ['search-regex'],
      labelsInclude: { key: 'search-result-0', includes: ['release [ready].txt'] },
      absentKeys: ['search-error', 'search-result-1'],
    },
    {
      name: 'search-folder-activation',
      script: 'search-folder-activation.json',
      present: ['entry-nested.txt'],
      absent: ['entry-Project'],
      absentKeys: ['file-search-panel'],
    },
    {
      name: 'search-empty',
      script: 'search-empty.json',
      requiredKeys: ['file-search-panel', 'search-empty'],
      absentKeys: ['search-result-0'],
    },
    {
      name: 'search-hidden-filter',
      script: 'search-hidden-filter.json',
      requiredKeys: ['file-search-panel', 'search-empty'],
      absentKeys: ['search-result-0'],
    },
    {
      name: 'search-empty-query-error',
      script: 'search-empty-query-error.json',
      requiredKeys: ['file-search-panel', 'search-error'],
      labelsInclude: {
        key: 'search-error',
        includes: ['Search query cannot be empty'],
      },
    },
    {
      name: 'search-clear',
      script: 'search-clear.json',
      requiredKeys: [
        'file-search-panel',
        'file-search-field',
        'search-clear',
        'search-close',
        'search-idle',
      ],
      absentKeys: ['search-result-0', 'search-empty', 'search-error'],
    },
    {
      name: 'search-close',
      script: 'search-close.json',
      present: ['entry-Project'],
      absentKeys: ['file-search-panel'],
    },
    {
      name: 'search-navigation-cancel',
      script: 'search-navigation-cancel.json',
      present: ['entry-download.txt'],
      absent: ['entry-Project'],
      absentKeys: ['file-search-panel', 'search-result-0'],
    },
    {
      name: 'archive-create-list-extract',
      script: 'archive-create-list-extract.json',
      present: ['entry-Project'],
      requiredKeys: [
        'archive-panel',
        'archive-entry-0',
        'archive-entry-1',
        'archive-destination',
        'archive-destination-preview',
        'archive-status',
      ],
      labelsInclude: { key: 'archive-entry-1', includes: ['nested.txt'] },
      statusKey: 'archive-status',
      statusIncludes: 'Extraction completed',
      filesystem: [
        { path: 'isolated-home/Documents/Project.zip', minimumBytes: 1 },
        {
          path: 'isolated-home/Documents/Project Extracted/Project/nested.txt',
          contents: 'nested fixture file\n',
          sha256: '72921e0b503149782dec0b8404a69cb2f8b3904b15c34f86e25c5a14ec190171',
        },
      ],
    },
    {
      name: 'archive-existing-output',
      script: 'archive-existing-output.json',
      requiredKeys: ['archive-panel', 'archive-name', 'archive-create-submit', 'archive-status'],
      statusKey: 'archive-status',
      statusIncludes: 'already exists',
      filesystem: [
        {
          path: 'isolated-home/Documents/Project.zip',
          contents: 'keep existing archive bytes\n',
        },
      ],
    },
    {
      name: 'archive-file-create-list-extract',
      script: 'archive-file-create-list-extract.json',
      present: ['entry-readme.txt'],
      requiredKeys: [
        'archive-panel',
        'archive-entry-0',
        'archive-destination',
        'archive-destination-preview',
        'archive-status',
      ],
      labelsInclude: { key: 'archive-entry-0', includes: ['readme.txt'] },
      statusKey: 'archive-status',
      statusIncludes: 'Extraction completed',
      filesystem: [
        { path: 'isolated-home/Documents/readme.txt.zip', minimumBytes: 1 },
        {
          path: 'isolated-home/Documents/Readme Extracted/readme.txt',
          contents: 'visible fixture file\n',
          sha256: 'd309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d',
        },
      ],
    },
    {
      name: 'archive-existing-extract-destination',
      script: 'archive-existing-extract-destination.json',
      requiredKeys: [
        'archive-panel',
        'archive-destination',
        'archive-destination-preview',
        'archive-extract-submit',
        'archive-status',
      ],
      statusKey: 'archive-status',
      statusIncludes: 'already exists',
      filesystem: [
        {
          path: 'isolated-home/Documents/Existing Extract/keep.bin',
          contents: 'preserve extraction destination bytes\n',
          sha256: '81e4a86515b3a50fb14beb149e9003f1178de8990f8b511614d9728141edb619',
        },
      ],
    },
  ];
  const shellRegressionNames = new Set([
    'duplicate-finder-results',
    'folder-context-actions',
    'folder-context-paste-status',
    'folder-context-menu',
    'shell-list-800',
    'file-actions',
    'transfer-progress-copy',
    'transfer-progress-cancel',
    'file-conflict',
    'archive-create-list-extract',
    'archive-existing-output',
    'archive-file-create-list-extract',
    'archive-existing-extract-destination',
  ]);
  for (const scenario of duplicateFinderCases) shellRegressionNames.add(scenario.name);
  for (const scenario of deletionCases) shellRegressionNames.add(scenario.name);
  for (const scenario of permissionEditCases) shellRegressionNames.add(scenario.name);
  for (const scenario of allScriptedCases) {
    if (
      scenario.name.startsWith('batch-rename-mode-') ||
      scenario.name.startsWith('browser-shortcut-editor-') ||
      scenario.name.startsWith('browser-column-view-') ||
      scenario.name.startsWith('browser-list-column-width-') ||
      scenario.name.startsWith('browser-tabs-preference-') ||
      scenario.name.startsWith('browser-desktop-menu-') ||
      scenario.name.startsWith('browser-create-default-') ||
      scenario.name.startsWith('saved-search-') ||
      scenario.name.startsWith('search-history-') ||
      scenario.name.startsWith('indexer-') ||
      scenario.name.startsWith('browser-git-status-') ||
      scenario.name.startsWith('browser-operation-queue-') ||
      scenario.name.startsWith('browser-archive-') ||
      scenario.name.startsWith('browser-quicklook-') ||
      scenario.name.startsWith('browser-pdf-') ||
      scenario.name.startsWith('browser-media-') ||
      scenario.name.startsWith('browser-hover-card-') ||
      scenario.name.startsWith('browser-sidebar-quick-access-') ||
      scenario.name.startsWith('browser-home-sidebar-customization-') ||
      scenario.name.startsWith('browser-file-conflict-behavior-')
    ) {
      shellRegressionNames.add(scenario.name);
    }
  }
  const scopedRun = onlyHome || onlyShellRegressions || scenarioFilter !== null;
  const scriptedCases = onlyHome
    ? allScriptedCases.filter(
        (scenario) =>
          scenario.name.startsWith('home-') ||
          scenario.name === 'shell-home-1200' ||
          scenario.name === 'shell-home-800'
      )
    : onlyShellRegressions
      ? allScriptedCases.filter((scenario) => shellRegressionNames.has(scenario.name))
      : scenarioFilter !== null
        ? allScriptedCases.filter((scenario) => scenario.name.startsWith(scenarioFilter))
        : allScriptedCases;
  if (scenarioFilter !== null && scriptedCases.length === 0) {
    failures.push(`browser scenario filter "${scenarioFilter}" matched no fixture cases`);
  }
  const compactWidths = scopedRun ? [] : [640, 520];
  if (backendUnavailableReason) {
    const names = ['initial-listing', ...scriptedCases.map((scenario) => scenario.name)];
    if (!scopedRun) {
      names.push(...compactWidths.map((width) => `compact-toolbar-${width}`));
      names.push('compact-toolbar-theme', 'compact-toolbar-dismiss', 'shell-appearance');
    }
    const unexecutedCases = names.map((name) => ({
      name,
      ok: false,
      skipped: true,
      status: 'not-run',
      reason: backendUnavailableReason,
    }));
    report.status = 'not-run';
    report.reason = backendUnavailableReason;
    report.cases = unexecutedCases;
    report.unexecutedScenarioIds = unexecutedCases.map((scenario) => `browser:${scenario.name}`);
    return report;
  }
  let fixtureRunRoot;
  try {
    const realOutDir = fs.realpathSync(outDir);
    fixtureRunRoot = fs.mkdtempSync(path.join(realOutDir, 'browser-fixtures-'));
  } catch (error) {
    failures.push(`browser fixtures: could not allocate a private fixture root: ${error.message}`);
    return report;
  }
  const initialFixtureRoot = prepareBrowserFixture(failures, fixtureRunRoot, 'initial-listing');
  if (!initialFixtureRoot) return report;

  const isolated = fixtureEnvironment(initialFixtureRoot);
  const initialPng = path.join(outDir, 'browser-initial.png');
  const initialTree = path.join(outDir, 'browser-initial.json');
  const initialRun = runBuiltApp(
    [
      '--scene',
      'browser-fixture',
      '--script',
      path.join(interactionScriptDir, 'wait-shell.json'),
      '--realtime',
      '--at',
      'mark:ready+0.1',
      '--snap',
      initialPng,
      '--tree',
      initialTree,
      '--iyeris-fixture-root',
      initialFixtureRoot,
    ],
    isolated.env
  );
  const initialError = describeRunFailure(initialRun, 'browser initial fixture run');
  if (initialError) failures.push(initialError);
  let initial = null;
  if (!initialError) {
    const problem = pngProblem(initialPng);
    if (problem) failures.push(`browser initial fixture: ${problem}`);
    try {
      initial = JSON.parse(fs.readFileSync(initialTree, 'utf8'));
      normalizeFixturePaths(initial, initialFixtureRoot);
      fs.writeFileSync(initialTree, `${JSON.stringify(initial, null, 2)}\n`);
    } catch (error) {
      failures.push(`browser initial fixture: tree JSON is unreadable: ${error.message}`);
    }
  }

  const initialFailures = [];
  if (initial?.accessibility) {
    const rootNode = initial.accessibility;
    const items = collectItems(rootNode);
    const keys = items.map((item) => item.key);
    const buttons = collectButtons(rootNode);
    const listButton = buttons.find((button) => button.key === 'view-list');
    const requiredKeys = [
      'path-control',
      'breadcrumb-bar',
      'address-edit',
      'nav-back',
      'nav-forward',
      'nav-up',
      'nav-home',
      'location-home',
      'location-documents',
      'command-palette-open',
      'file-more-actions',
      'view-list',
      'view-grid',
      'show-hidden',
      'status-bar',
    ];
    for (const key of requiredKeys) {
      if (!findKey(rootNode, key)) initialFailures.push(`missing ${key}`);
    }
    const toolbar = findKey(rootNode, 'browser-toolbar');
    const windowBounds = rootNode.bounds;
    const actionKeys = [
      'nav-back',
      'nav-forward',
      'nav-up',
      'nav-home',
      'command-palette-open',
      'show-hidden',
      'view-list',
      'view-grid',
      'sidebar-toggle',
      'inspector-toggle',
      'file-more-actions',
      'address-edit',
    ];
    for (const key of actionKeys) {
      const action = findKey(rootNode, key);
      if (!action?.bounds || !toolbar?.bounds || !windowBounds) {
        initialFailures.push(`${key} has no accessible toolbar/window bounds`);
        continue;
      }
      const [x, y, width, height] = action.bounds;
      const within = ([left, top, parentWidth, parentHeight]) =>
        x >= left - 0.5 &&
        y >= top - 0.5 &&
        x + width <= left + parentWidth + 0.5 &&
        y + height <= top + parentHeight + 0.5;
      if (!within(toolbar.bounds) || !within(windowBounds)) {
        initialFailures.push(`${key} is outside the visible toolbar or window bounds`);
      }
    }
    if (findKey(rootNode, 'browser-address')) {
      initialFailures.push('path input is visible while breadcrumb navigation is active');
    }
    for (const key of ['entry-Project', 'entry-readme.txt']) {
      if (!keys.includes(key)) initialFailures.push(`missing ${key}`);
    }
    if (keys.includes('entry-.hidden.txt')) {
      initialFailures.push('hidden entry is visible while showHiddenFiles is false');
    }
    if (!listButton || !(listButton.states ?? []).includes('checked')) {
      initialFailures.push('v4 viewMode=list was not applied');
    }
    for (const failure of initialFailures) failures.push(`browser initial fixture: ${failure}`);
    report.cases.push({
      name: 'initial-listing',
      ok: initialFailures.length === 0,
      keys: keys.sort(),
    });
  } else {
    initialFailures.push('tree has no accessibility root');
    if (!initialError) failures.push('browser initial fixture: tree has no accessibility root');
    report.cases.push({ name: 'initial-listing', ok: false, keys: [] });
  }

  const profileCandidates = [
    path.join(isolated.isolatedHome, 'Library', 'Application Support', 'run.rosie.iyeris'),
    path.join(isolated.isolatedHome, '.local', 'share', 'run.rosie.iyeris'),
    path.join(isolated.isolatedHome, 'AppData', 'Roaming', 'run.rosie.iyeris'),
  ];
  const profileUntouched = profileCandidates.every((candidate) => !fs.existsSync(candidate));
  if (!profileUntouched)
    failures.push(
      'browser fixture created IYERIS state under isolated HOME instead of its explicit fixture provider'
    );
  report.isolatedProfileUntouched = profileUntouched;

  let appearanceGridTree = null;
  let appearanceInvalidBookmarkTree = null;
  for (const scenario of scriptedCases) {
    if (scenario.permissionEditRunner) continue;
    if (
      (scenario.platform === 'windows' && process.platform !== 'win32') ||
      (scenario.platform === 'posix' && process.platform === 'win32') ||
      (scenario.platform === 'darwin' && process.platform !== 'darwin')
    ) {
      report.cases.push({
        name: scenario.name,
        ok: true,
        skipped: true,
        skipReason: `${scenario.platform}-specific fixture is not available on ${process.platform}`,
      });
      continue;
    }
    if (
      scenario.fixtureInboundClipboardWithoutPayload === true &&
      scenario.fixtureInboundClipboard !== undefined
    ) {
      const message = 'no-payload fixture mode cannot include an inbound clipboard payload';
      failures.push(`browser ${scenario.name}: ${message}`);
      report.cases.push({ name: scenario.name, ok: false, failures: [message] });
      continue;
    }
    const fixtureRoot = prepareBrowserFixture(
      failures,
      fixtureRunRoot,
      scenario.fixtureName ?? scenario.name,
      scenario.fixtureInboundClipboard
    );
    if (!fixtureRoot) {
      report.cases.push({ name: scenario.name, ok: false });
      continue;
    }
    if (scenario.requiresFixtureSymlink) {
      let capability;
      try {
        const capabilitiesPath = path.join(fixtureRoot, 'fixture-capabilities.json');
        const capabilityName = scenario.fixtureSymlinkCapability ?? 'quicklookSymlink';
        capability = JSON.parse(fs.readFileSync(capabilitiesPath, 'utf8'))[capabilityName];
      } catch (error) {
        const message = `could not read fixture symlink capability: ${error.message}`;
        failures.push(`browser ${scenario.name}: ${message}`);
        report.cases.push({ name: scenario.name, ok: false, failures: [message] });
        continue;
      }
      if (capability?.available === false) {
        report.cases.push({
          name: scenario.name,
          ok: true,
          skipped: true,
          skipReason: capability.reason,
        });
        continue;
      }
      if (capability?.available !== true) {
        const message = 'fixture did not confirm creation of its symlink';
        failures.push(`browser ${scenario.name}: ${message}`);
        report.cases.push({ name: scenario.name, ok: false, failures: [message] });
        continue;
      }
    }
    const sensitiveValues = (scenario.sensitiveValuesAbsent ?? []).filter(
      (value) => typeof value === 'string' && value.length > 0
    );
    for (const value of sensitiveValues) sensitiveFixtureValues.add(value);
    const sensitiveLeakSources = [];
    const treePath = path.join(outDir, `browser-${scenario.name}.json`);
    const duplicateFilesystemEvidencePath =
      scenario.name.startsWith('browser-duplicate-finder-') ||
      scenario.name.startsWith('browser-archive-') ||
      scenario.name.startsWith('browser-file-drop-') ||
      scenario.includeFilesystemEvidence === true ||
      scenario.queueSourceMutation !== undefined ||
      scenario.fixtureInboundClipboard !== undefined ||
      scenario.fixtureInboundClipboardWithoutPayload === true
        ? path.join(outDir, `browser-${scenario.name}-filesystem-evidence.json`)
        : null;
    if (duplicateFilesystemEvidencePath) {
      fs.rmSync(duplicateFilesystemEvidencePath, { force: true });
    }
    let legacySettingsSeed = null;
    let legacyHomeSettingsSeed = null;
    let settingsProfileBytesBeforeLaunch = null;
    let inboundClipboardPreflightEvidence = null;
    if (scenario.fixtureInboundClipboard !== undefined) {
      const preflight = checkInboundClipboardFixture(
        fixtureRoot,
        scenario.fixtureInboundClipboard,
        `browser ${scenario.name} preflight`
      );
      inboundClipboardPreflightEvidence = preflight.evidence;
      if (!preflight.ok) {
        failures.push(...preflight.failures);
        report.cases.push({
          name: scenario.name,
          ok: false,
          inboundClipboardPreflight: inboundClipboardPreflightEvidence,
          failures: preflight.failures,
        });
        continue;
      }
    } else if (scenario.fixtureInboundClipboardWithoutPayload === true) {
      const preflight = checkInboundClipboardFixtureAbsent(
        fixtureRoot,
        `browser ${scenario.name} preflight`
      );
      inboundClipboardPreflightEvidence = preflight.evidence;
      if (!preflight.ok) {
        failures.push(...preflight.failures);
        report.cases.push({
          name: scenario.name,
          ok: false,
          inboundClipboardPreflight: inboundClipboardPreflightEvidence,
          failures: preflight.failures,
        });
        continue;
      }
    }
    const fixture = fixtureEnvironment(
      fixtureRoot,
      Boolean(scenario.fixtureIsolatedUserRoots || scenario.fixtureIsolatedProfile)
    );
    let scenarioEnv = scenario.archivePreviewWatcher
      ? { ...fixture.env, IYERIS_FIXTURE_ARCHIVE_PREVIEW_MARKER: '1' }
      : fixture.env;
    if (scenario.fixtureChecksumDelayMs !== undefined) {
      if (
        !Number.isInteger(scenario.fixtureChecksumDelayMs) ||
        scenario.fixtureChecksumDelayMs < 1 ||
        scenario.fixtureChecksumDelayMs > 10_000
      ) {
        failures.push(`browser ${scenario.name}: checksum fixture delay is outside 1..10000 ms`);
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      scenarioEnv = {
        ...scenarioEnv,
        IYERIS_FIXTURE_CHECKSUM_DELAY_MS: String(scenario.fixtureChecksumDelayMs),
      };
    }
    if (scenario.fixtureArchiveCompletionDelayMs !== undefined) {
      if (
        !Number.isInteger(scenario.fixtureArchiveCompletionDelayMs) ||
        scenario.fixtureArchiveCompletionDelayMs < 1 ||
        scenario.fixtureArchiveCompletionDelayMs > 5_000
      ) {
        failures.push(`browser ${scenario.name}: archive fixture delay is outside 1..5000 ms`);
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      scenarioEnv = {
        ...scenarioEnv,
        IYERIS_FIXTURE_ARCHIVE_COMPLETION_DELAY_MS: String(
          scenario.fixtureArchiveCompletionDelayMs
        ),
      };
    }
    if (scenario.fixtureArchiveProgressBarrier !== undefined) {
      const barrier = scenario.fixtureArchiveProgressBarrier;
      if (
        !barrier ||
        !Number.isInteger(barrier.current) ||
        barrier.current < 1 ||
        barrier.current > 10_000 ||
        !Number.isInteger(barrier.total) ||
        barrier.total <= barrier.current ||
        typeof barrier.currentName !== 'string' ||
        barrier.currentName.length < 1 ||
        barrier.currentName.length > 1024 ||
        !Number.isInteger(barrier.delayMs) ||
        barrier.delayMs < 1 ||
        barrier.delayMs > 5_000 ||
        typeof barrier.earlyMember !== 'string' ||
        typeof barrier.lateMember !== 'string' ||
        !Number.isInteger(barrier.earlyMemberBytes) ||
        barrier.earlyMemberBytes < 1 ||
        barrier.earlyMember.length < 1 ||
        barrier.earlyMember.length > 255 ||
        barrier.lateMember.length < 1 ||
        barrier.lateMember.length > 255 ||
        barrier.earlyMember === '.' ||
        barrier.earlyMember === '..' ||
        barrier.lateMember === '.' ||
        barrier.lateMember === '..' ||
        /[\\/]/.test(barrier.earlyMember) ||
        /[\\/]/.test(barrier.lateMember)
      ) {
        failures.push(
          `browser ${scenario.name}: archive progress barrier is outside supported bounds`
        );
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      scenarioEnv = {
        ...scenarioEnv,
        IYERIS_FIXTURE_ARCHIVE_PROGRESS_BARRIER_CURRENT: String(barrier.current),
        IYERIS_FIXTURE_ARCHIVE_PROGRESS_BARRIER_MS: String(barrier.delayMs),
        IYERIS_FIXTURE_ARCHIVE_PROGRESS_EARLY_MEMBER: barrier.earlyMember,
        IYERIS_FIXTURE_ARCHIVE_PROGRESS_LATE_MEMBER: barrier.lateMember,
      };
    }
    if (scenario.gitStatusContract) {
      scenarioEnv = isolatedGitEnvironment(scenarioEnv, fixtureRoot);
      if (scenario.fixtureGitMissingExecutable) {
        const missingGitPath = path.join(fixtureRoot, 'git-empty-path');
        fs.mkdirSync(missingGitPath, { recursive: true });
        scenarioEnv = { ...scenarioEnv, PATH: missingGitPath };
      }
    }
    if (scenario.fixtureTimeZone) {
      scenarioEnv = { ...scenarioEnv, TZ: scenario.fixtureTimeZone };
    }
    if (scenario.fixtureLocale) {
      if (!/^[A-Za-z0-9_.@-]+$/.test(scenario.fixtureLocale)) {
        failures.push(`browser ${scenario.name}: fixture locale contains unsupported characters`);
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      scenarioEnv = {
        ...scenarioEnv,
        LANG: scenario.fixtureLocale,
        LC_ALL: scenario.fixtureLocale,
        LC_TIME: scenario.fixtureLocale,
        IYERIS_FIXTURE_LOCALE: scenario.fixtureLocale,
      };
    }
    if (scenario.fixtureForceDateFormatFallback === true) {
      scenarioEnv = {
        ...scenarioEnv,
        IYERIS_FIXTURE_FORCE_DATE_FORMAT_FALLBACK: '1',
      };
    }
    if (scenario.fixtureEnv) {
      // Only IYERIS_FIXTURE_* switches; `<fixture-root>` expands to this case's fixture root and
      // `<repo-root>` to the repository, for checked-in fixture data.
      const entries = Object.entries(scenario.fixtureEnv);
      const invalid = entries.find(
        ([key, value]) => !/^IYERIS_FIXTURE_[A-Z0-9_]+$/.test(key) || typeof value !== 'string'
      );
      if (invalid) {
        failures.push(`browser ${scenario.name}: fixtureEnv entry ${invalid[0]} is not allowed`);
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      scenarioEnv = {
        ...scenarioEnv,
        ...Object.fromEntries(
          entries.map(([key, value]) => [
            key,
            value.replaceAll('<fixture-root>', fixtureRoot).replaceAll('<repo-root>', root),
          ])
        ),
      };
    }
    if (scenario.legacySettingsBeforeRun) {
      if (scenario.settingsBeforeRun) {
        failures.push(`browser ${scenario.name}: legacy and v4 settings seeds cannot be combined`);
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      try {
        const legacySettingsPath = path.join(fixtureRoot, 'profile', 'settings.json');
        legacySettingsSeed = `${JSON.stringify(
          expandFixtureSetting(scenario.legacySettingsBeforeRun, fixtureRoot),
          null,
          2
        )}\n`;
        fs.writeFileSync(legacySettingsPath, legacySettingsSeed);
        fs.rmSync(path.join(fixtureRoot, 'profile', 'settings.v4.json'), { force: true });
      } catch (error) {
        failures.push(`browser ${scenario.name}: could not seed legacy profile: ${error.message}`);
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
    }
    if (scenario.legacyHomeSettingsBeforeRun) {
      try {
        const legacyHomeSettingsPath = path.join(fixtureRoot, 'profile', 'home-settings.json');
        legacyHomeSettingsSeed = `${JSON.stringify(
          expandFixtureSetting(scenario.legacyHomeSettingsBeforeRun, fixtureRoot),
          null,
          2
        )}\n`;
        fs.writeFileSync(legacyHomeSettingsPath, legacyHomeSettingsSeed);
        fs.rmSync(path.join(fixtureRoot, 'profile', 'home-settings.v4.json'), { force: true });
      } catch (error) {
        failures.push(
          `browser ${scenario.name}: could not seed legacy Home profile: ${error.message}`
        );
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
    }
    if (scenario.settingsBeforeRun) {
      try {
        const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
        const settings = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
        Object.assign(settings, expandFixtureSetting(scenario.settingsBeforeRun, fixtureRoot));
        fs.writeFileSync(settingsPath, `${JSON.stringify(settings, null, 2)}\n`);
      } catch (error) {
        failures.push(
          `browser ${scenario.name}: could not seed fixture settings: ${error.message}`
        );
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
    }
    if (scenario.settingsRawBeforeRun !== undefined) {
      try {
        if (typeof scenario.settingsRawBeforeRun !== 'string') {
          throw new Error('raw settings seed must be a string');
        }
        const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
        const stat = fs.lstatSync(settingsPath);
        if (!stat.isFile() || stat.isSymbolicLink()) {
          throw new Error('private v4 settings profile is not a regular file');
        }
        settingsProfileBytesBeforeLaunch = Buffer.from(scenario.settingsRawBeforeRun, 'utf8');
        fs.writeFileSync(settingsPath, settingsProfileBytesBeforeLaunch);
      } catch (error) {
        failures.push(
          `browser ${scenario.name}: could not seed raw fixture settings: ${error.message}`
        );
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
    }
    if (scenario.folderIconSettingsBeforeRun) {
      try {
        const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
        const settings = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
        const entries = Object.entries(scenario.folderIconSettingsBeforeRun).map(
          ([relativePath, icon]) => [
            path.resolve(fixtureRoot, relativePath.split('/').join(path.sep)),
            icon,
          ]
        );
        settings.folderIcons = { ...(settings.folderIcons ?? {}), ...Object.fromEntries(entries) };
        fs.writeFileSync(settingsPath, `${JSON.stringify(settings, null, 2)}\n`);
      } catch (error) {
        failures.push(
          `browser ${scenario.name}: could not seed folder icon settings: ${error.message}`
        );
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
    }
    let gitStatusPreflightEvidence = null;
    if (scenario.gitStatusContract) {
      const preflight = checkGitStatusContract(
        fixtureRoot,
        scenario.gitStatusInitialContract ?? scenario.gitStatusContract,
        `browser ${scenario.name} preflight`
      );
      gitStatusPreflightEvidence = preflight.evidence;
      if (!preflight.ok) {
        failures.push(...preflight.failures);
        report.cases.push({
          name: scenario.name,
          ok: false,
          gitStatusPreflight: gitStatusPreflightEvidence,
          failures: preflight.failures,
        });
        continue;
      }
    }
    if (scenario.fixtureIsolatedUserRoots) {
      const boundaryError = checkGlobalSearchFixtureInputs(fixtureRoot, fixture.env);
      if (boundaryError) {
        failures.push(`browser ${scenario.name}: ${boundaryError}`);
        report.cases.push({ name: scenario.name, ok: false, failures: [boundaryError] });
        continue;
      }
    }
    let globalIndexPreconditionEvidence;
    if (scenario.globalIndexPrecondition) {
      const precondition = checkGlobalIndexFixture(fixtureRoot, scenario.globalIndexPrecondition);
      globalIndexPreconditionEvidence = precondition.evidence;
      if (!precondition.ok) {
        failures.push(`browser ${scenario.name}: ${precondition.failure}`);
        report.cases.push({
          name: scenario.name,
          ok: false,
          failures: [precondition.failure],
          globalIndexPrecondition: precondition.evidence,
        });
        continue;
      }
    }
    let filesystemSnapshot;
    const snapshotOptions = {
      ignoreFileCtime: scenario.snapshotIgnoresFileCtime ?? false,
    };
    if (scenario.snapshotDirectory) {
      try {
        filesystemSnapshot = snapshotFixtureTree(
          fixtureRoot,
          scenario.snapshotDirectory,
          snapshotOptions
        );
      } catch (error) {
        failures.push(
          `browser ${scenario.name}: could not snapshot fixture files: ${error.message}`
        );
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
    }
    const scriptPath = expandScriptFixtureRoot(
      scenario.script.startsWith('fixture:')
        ? path.join(fixtureRoot, 'scripts', scenario.script.slice('fixture:'.length))
        : path.join(interactionScriptDir, scenario.script),
      fixtureRoot
    );
    const fixtureOptions = [];
    if (scenario.name.startsWith('browser-tour-')) {
      fixtureOptions.push('--iyeris-fixture-tour');
    }
    const pngPath = path.join(outDir, `browser-${scenario.name}.png`);
    if (scenario.captureAtSize || scenario.initialSize) {
      fs.rmSync(pngPath, { force: true });
      fixtureOptions.push(
        '--size',
        scenario.initialSize ?? scenario.captureAtSize,
        '--snap',
        pngPath
      );
    } else if (scenario.windowSize) {
      fixtureOptions.push('--size', scenario.windowSize);
    }
    if (scenario.initializeRecovery) fixtureOptions.push('--iyeris-fixture-recovery');
    if (scenario.fixtureTransferTwoSources) {
      fixtureOptions.push('--iyeris-fixture-transfer-two-sources');
    }
    if (scenario.fixtureDualDelay) fixtureOptions.push('--iyeris-fixture-dual-delay');
    if (scenario.fixtureHomeDelay) fixtureOptions.push('--iyeris-fixture-home-delay');
    if (scenario.fixtureListingDelay) fixtureOptions.push('--iyeris-fixture-list-delay');
    if (scenario.fixtureCopyDelay) fixtureOptions.push('--iyeris-fixture-copy-delay');
    if (scenario.fixtureDelete) fixtureOptions.push('--iyeris-fixture-delete');
    if (Number.isInteger(scenario.fixtureIndexPauseAfter) && scenario.fixtureIndexPauseAfter > 0) {
      fixtureOptions.push(`--iyeris-fixture-index-pause-after=${scenario.fixtureIndexPauseAfter}`);
    }
    if (scenario.fixtureGitDelayMs !== undefined) {
      if (
        !Number.isInteger(scenario.fixtureGitDelayMs) ||
        scenario.fixtureGitDelayMs < 0 ||
        scenario.fixtureGitDelayMs > 10_000
      ) {
        failures.push(`browser ${scenario.name}: Git fixture delay must be in 0..10000 ms`);
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      fixtureOptions.push(`--iyeris-fixture-git-delay-ms=${scenario.fixtureGitDelayMs}`);
    }
    if (scenario.fixtureWatchDirectory) fixtureOptions.push('--iyeris-fixture-watch');
    if (
      scenario.fixtureInboundClipboard !== undefined ||
      scenario.fixtureInboundClipboardWithoutPayload === true
    ) {
      fixtureOptions.push('--iyeris-fixture-inbound-clipboard');
    }
    if (scenario.fixtureInboundClipboardDelayMs !== undefined) {
      if (
        !Number.isInteger(scenario.fixtureInboundClipboardDelayMs) ||
        scenario.fixtureInboundClipboardDelayMs < 0 ||
        scenario.fixtureInboundClipboardDelayMs > 10_000
      ) {
        failures.push(
          `browser ${scenario.name}: inbound clipboard fixture delay must be in 0..10000 ms`
        );
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      fixtureOptions.push(
        `--iyeris-fixture-inbound-clipboard-delay-ms=${scenario.fixtureInboundClipboardDelayMs}`
      );
    }
    if (scenario.openWithMode) {
      fixtureOptions.push(`--iyeris-fixture-open-with=${scenario.openWithMode}`);
    }
    if (scenario.fixtureNativeActionError) {
      fixtureOptions.push(
        `--iyeris-fixture-native-action-error=${scenario.fixtureNativeActionError}`
      );
    }
    if (scenario.fixtureDeletePermission) {
      const permissionPath = path.resolve(fixtureRoot, scenario.fixtureDeletePermission);
      const relativePermissionPath = path.relative(fixtureRoot, permissionPath);
      if (
        !scenario.fixtureDelete ||
        !relativePermissionPath ||
        relativePermissionPath === '..' ||
        relativePermissionPath.startsWith(`..${path.sep}`) ||
        path.isAbsolute(relativePermissionPath)
      ) {
        failures.push(
          `browser ${scenario.name}: fixture delete permission path must be inside the private fixture root`
        );
        report.cases.push({ name: scenario.name, ok: false });
        continue;
      }
      fixtureOptions.push(`--iyeris-fixture-delete-permission=${permissionPath}`);
    }
    const desktopMenuEvidencePath = scenario.desktopMenuFixture
      ? path.join(outDir, `browser-${scenario.name}-desktop-menu-evidence.json`)
      : null;
    const watcherAuditPath = [
      'image-replace',
      'tab-scroll-late-sibling',
      'archive-replace',
      'right-preview-replace',
    ].includes(scenario.watcherMutation)
      ? path.join(outDir, `browser-${scenario.name}-fixture-audit.json`)
      : null;
    if (watcherAuditPath) fs.rmSync(watcherAuditPath, { force: true });
    const duplicateStaleEvidencePath = scenario.fixtureDuplicateStaleMutation
      ? path.join(outDir, `browser-${scenario.name}-stale-mutation.json`)
      : null;
    if (duplicateStaleEvidencePath) fs.rmSync(duplicateStaleEvidencePath, { force: true });
    const checksumInvalidationEvidencePath = scenario.fixtureChecksumMutation
      ? path.join(outDir, `browser-${scenario.name}-mutation-evidence.json`)
      : null;
    if (checksumInvalidationEvidencePath)
      fs.rmSync(checksumInvalidationEvidencePath, { force: true });
    const gitStatusMutationEvidencePath = scenario.gitStatusExternalMutation
      ? path.join(outDir, `browser-${scenario.name}-git-mutation-evidence.json`)
      : null;
    if (gitStatusMutationEvidencePath) fs.rmSync(gitStatusMutationEvidencePath, { force: true });
    const queueSourceMutationEvidencePath = scenario.queueSourceMutation
      ? path.join(outDir, `browser-${scenario.name}-queue-mutation-evidence.json`)
      : null;
    if (queueSourceMutationEvidencePath)
      fs.rmSync(queueSourceMutationEvidencePath, { force: true });
    const runeDragTracePath = scenario.runeTraceContract
      ? path.join(outDir, `browser-${scenario.name}-rune-trace.jsonl`)
      : null;
    if (runeDragTracePath) fs.rmSync(runeDragTracePath, { force: true });
    const runeDragTraceOptions = runeDragTracePath ? ['--trace', runeDragTracePath] : [];
    const indexerPreflightFailures = [];
    let indexerPreflightArtifact;
    let indexerPreflightKeys;
    let indexerPreflightIndexerEvidence;
    let indexerPreflightVisibleEvidence;
    let indexerPreflightCacheEvidence;
    if (scenario.indexerPreflightScript) {
      const preflightTreePath = path.join(
        outDir,
        `browser-${scenario.name}-indexer-preflight.json`
      );
      fs.rmSync(preflightTreePath, { force: true });
      const preflightScriptPath = path.join(interactionScriptDir, scenario.indexerPreflightScript);
      const preflightArgs = [
        '--scene',
        'browser-fixture',
        '--script',
        preflightScriptPath,
        '--realtime',
        '--at',
        'mark:done+0.1',
        '--tree',
        preflightTreePath,
        '--iyeris-fixture-root',
        fixtureRoot,
      ];
      const preflightSize = scenario.initialSize ?? scenario.captureAtSize ?? scenario.windowSize;
      if (preflightSize) preflightArgs.push('--size', preflightSize);
      const preflightRun = runBuiltApp(
        preflightArgs,
        fixture.env,
        scenario.timeoutMs ?? runTimeoutMs
      );
      const preflightError = describeRunFailure(
        preflightRun,
        `browser ${scenario.name} index preflight`
      );
      if (preflightError) {
        indexerPreflightFailures.push(preflightError);
      } else {
        try {
          const preflightJson = JSON.parse(fs.readFileSync(preflightTreePath, 'utf8'));
          normalizeFixturePaths(preflightJson, fixtureRoot);
          fs.writeFileSync(preflightTreePath, `${JSON.stringify(preflightJson, null, 2)}\n`);
          indexerPreflightArtifact = path.basename(preflightTreePath);
          indexerPreflightKeys = preflightJson.accessibility
            ? collectA11yNodes(preflightJson.accessibility)
                .map((node) => node.key)
                .filter((key) => typeof key === 'string')
                .sort()
            : [];
          indexerPreflightFailures.push(
            ...checkIndexerPreflightContract(
              preflightJson.accessibility,
              scenario.indexerPreflightContract ?? {},
              `browser ${scenario.name} cached-index preflight`
            )
          );
          if (scenario.indexerPreflightIndexerContract) {
            const result = checkIndexerContract(
              preflightJson.accessibility,
              scenario.indexerPreflightIndexerContract,
              `browser ${scenario.name} indexer preflight`
            );
            indexerPreflightIndexerEvidence = result.evidence;
            indexerPreflightFailures.push(...result.failures);
          }
          if (scenario.indexerPreflightVisibleWithin) {
            const visibilityFailures = [];
            indexerPreflightVisibleEvidence = checkVisibleBounds(
              preflightJson.accessibility,
              scenario.indexerPreflightVisibleWithin,
              `browser ${scenario.name} indexer preflight`,
              visibilityFailures
            );
            indexerPreflightFailures.push(...visibilityFailures);
          }
          if (scenario.indexerPreflightGlobalIndexStable && scenario.globalIndexPrecondition) {
            const after = checkGlobalIndexFixture(fixtureRoot, scenario.globalIndexPrecondition);
            const stable = Boolean(
              after.ok &&
              globalIndexPreconditionEvidence?.sha256 === after.evidence?.sha256 &&
              globalIndexPreconditionEvidence?.lastIndexTime === after.evidence?.lastIndexTime
            );
            indexerPreflightCacheEvidence = {
              beforeStatusOnlyLaunch: globalIndexPreconditionEvidence ?? null,
              afterStatusOnlyLaunch: after.evidence,
              stable,
            };
            if (!after.ok) {
              indexerPreflightFailures.push(
                `browser ${scenario.name} status preflight ${after.failure}`
              );
            } else if (!stable) {
              indexerPreflightFailures.push(
                `browser ${scenario.name} status-only preflight changed the cached index before the user action`
              );
            }
          }
        } catch (error) {
          indexerPreflightFailures.push(
            `browser ${scenario.name} index preflight tree is unreadable: ${error.message}`
          );
        }
      }
    }
    const { run, settingsWriteFailureEvidence } = runWithFixtureSettingsWriteFailure(
      scenario,
      fixtureRoot,
      () =>
        scenario.gitStatusExternalMutation
          ? runGitStatusFixture(
              appBinaryPath,
              fixtureRoot,
              treePath,
              scriptPath,
              gitStatusMutationEvidencePath,
              scenario.gitStatusExternalMutation,
              fixtureOptions,
              scenarioEnv,
              scenario.timeoutMs ?? runTimeoutMs
            )
          : scenario.fixtureChecksumMutation
            ? runChecksumInvalidationFixture(
                appBinaryPath,
                fixtureRoot,
                treePath,
                scriptPath,
                scenario.fixtureChecksumMutation,
                checksumInvalidationEvidencePath,
                scenarioEnv,
                scenario.timeoutMs ?? runTimeoutMs
              )
            : scenario.fixtureDuplicateStaleMutation
              ? runDuplicateStaleFixture(
                  appBinaryPath,
                  fixtureRoot,
                  treePath,
                  scriptPath,
                  scenario.fixtureDuplicateStaleMutation,
                  duplicateStaleEvidencePath,
                  fixtureOptions,
                  fixture.env,
                  scenario.timeoutMs ?? runTimeoutMs
                )
              : scenario.fixtureDeleteMutation
                ? runDeleteConsentFixture(
                    appBinaryPath,
                    fixtureRoot,
                    treePath,
                    scriptPath,
                    scenario,
                    fixtureOptions,
                    fixture.env,
                    scenario.timeoutMs ?? runTimeoutMs
                  )
                : scenario.queueSourceMutation
                  ? runOperationQueueFixture(
                      appBinaryPath,
                      fixtureRoot,
                      treePath,
                      scriptPath,
                      queueSourceMutationEvidencePath,
                      scenario,
                      fixtureOptions,
                      scenarioEnv,
                      scenario.timeoutMs ?? runTimeoutMs
                    )
                  : scenario.externalWatcher
                    ? runWatcherFixture(
                        appBinaryPath,
                        fixtureRoot,
                        treePath,
                        scenario.watcherMutation,
                        scenario.timeoutMs ?? runTimeoutMs,
                        scenario.captureAtSize ? pngPath : null,
                        scenario.captureAtSize ?? null,
                        watcherAuditPath,
                        scenarioEnv
                      )
                    : scenario.desktopMenuFixture
                      ? runDesktopMenuFixture(
                          appBinaryPath,
                          fixtureRoot,
                          treePath,
                          scriptPath,
                          desktopMenuEvidencePath,
                          {
                            ...scenario,
                            statusIncludes: scenario.statusIncludes
                              ? expandFixtureSetting(scenario.statusIncludes, fixtureRoot)
                              : null,
                          },
                          fixtureOptions,
                          pngPath,
                          fixture.env,
                          scenario.timeoutMs ?? runTimeoutMs
                        )
                      : runBuiltApp(
                          [
                            '--scene',
                            'browser-fixture',
                            '--script',
                            scriptPath,
                            '--realtime',
                            '--at',
                            `mark:${scenario.captureAtMarker ?? 'done'}+0.1`,
                            '--tree',
                            treePath,
                            ...runeDragTraceOptions,
                            ...fixtureOptions,
                            '--iyeris-fixture-root',
                            fixtureRoot,
                          ],
                          scenarioEnv,
                          scenario.timeoutMs ?? runTimeoutMs
                        ),
      (preflightScript) => {
        const preflightTreePath = path.join(
          fixtureRoot,
          'settings-write-failure-preflight-tree.json'
        );
        return runBuiltApp(
          [
            '--scene',
            'browser-fixture',
            '--script',
            path.join(interactionScriptDir, preflightScript),
            '--realtime',
            '--at',
            'mark:done+0.1',
            '--tree',
            preflightTreePath,
            '--iyeris-fixture-root',
            fixtureRoot,
          ],
          scenarioEnv,
          scenario.timeoutMs ?? runTimeoutMs
        );
      }
    );
    const archiveProgressBarrierCheck = scenario.fixtureArchiveProgressBarrier
      ? checkArchiveProgressBarrierEvidence(
          fixtureRoot,
          scenario.fixtureArchiveProgressBarrier,
          `browser ${scenario.name}`
        )
      : null;
    const runeTraceCheck = scenario.runeTraceContract
      ? checkRuneDragTrace(
          runeDragTracePath,
          fixtureRoot,
          scenario.runeTraceContract,
          `browser ${scenario.name}`
        )
      : null;
    for (const [source, output] of [
      ['application stdout', run.stdout],
      ['application stderr', run.stderr],
    ]) {
      if (sensitiveValues.some((value) => String(output ?? '').includes(value))) {
        sensitiveLeakSources.push(source);
      }
    }
    if (sensitiveValues.length > 0 && fs.existsSync(treePath)) {
      const rawTree = fs.readFileSync(treePath, 'utf8');
      if (sensitiveValues.some((value) => rawTree.includes(value))) {
        sensitiveLeakSources.push('captured tree');
      }
      fs.writeFileSync(treePath, redactSensitiveValues(rawTree, sensitiveValues));
    }
    const error = redactSensitiveValues(
      describeRunFailure(run, `browser ${scenario.name} run`),
      sensitiveValues
    );
    const gitStatusFinal = scenario.gitStatusContract
      ? checkGitStatusContract(
          fixtureRoot,
          scenario.gitStatusContract,
          `browser ${scenario.name} final`
        )
      : null;
    let gitStatusMutationEvidence = null;
    let gitStatusMutationEvidenceFailure = null;
    if (gitStatusMutationEvidencePath) {
      try {
        gitStatusMutationEvidence = JSON.parse(
          fs.readFileSync(gitStatusMutationEvidencePath, 'utf8')
        );
        if (
          gitStatusMutationEvidence.schemaVersion !== 1 ||
          gitStatusMutationEvidence.ok !== true ||
          gitStatusMutationEvidence.mutation?.marker !==
            scenario.gitStatusExternalMutation.marker ||
          gitStatusMutationEvidence.mutation?.markerCount !== 1 ||
          gitStatusMutationEvidence.mutation?.path !== scenario.gitStatusExternalMutation.path ||
          gitStatusMutationEvidence.mutation?.beforeContentsMatch !== true ||
          gitStatusMutationEvidence.mutation?.afterContentsMatch !== true ||
          gitStatusMutationEvidence.headBefore !== gitStatusMutationEvidence.headAfter
        ) {
          gitStatusMutationEvidenceFailure =
            'external Git mutation evidence does not prove one bounded fixture change and unchanged repository HEAD';
        }
      } catch (evidenceError) {
        gitStatusMutationEvidenceFailure = `Git refresh mutation evidence is unreadable: ${evidenceError.message}`;
      }
    }
    let queueSourceMutationEvidence = null;
    let queueSourceMutationEvidenceFailure = null;
    if (queueSourceMutationEvidencePath) {
      try {
        queueSourceMutationEvidence = JSON.parse(
          fs.readFileSync(queueSourceMutationEvidencePath, 'utf8')
        );
        const expectedMarkers = [scenario.queueSourceMutation.hideAtMarker];
        if (scenario.queueSourceMutation.restoreAtMarker) {
          expectedMarkers.push(scenario.queueSourceMutation.restoreAtMarker);
        }
        if (
          queueSourceMutationEvidence.schema !== 1 ||
          queueSourceMutationEvidence.ok !== true ||
          queueSourceMutationEvidence.source !== scenario.queueSourceMutation.source ||
          expectedMarkers.some(
            (marker) =>
              queueSourceMutationEvidence.markers.filter((item) => item === marker).length !== 1
          ) ||
          queueSourceMutationEvidence.sourceSha256Before !==
            queueSourceMutationEvidence.sourceSha256After ||
          (queueSourceMutationEvidence.sourceIdentityBefore &&
            queueSourceMutationEvidence.sourceIdentityBefore !==
              queueSourceMutationEvidence.sourceIdentityAfter) ||
          (scenario.queueSourceMutation.restoreAtMarker &&
            queueSourceMutationEvidence.restoredAtMarker !==
              scenario.queueSourceMutation.restoreAtMarker) ||
          (!scenario.queueSourceMutation.restoreAtMarker &&
            queueSourceMutationEvidence.restoredByCleanup !== true)
        ) {
          queueSourceMutationEvidenceFailure =
            'fixture source mutation evidence does not prove one bounded failure injection and exact source restoration';
        }
      } catch (evidenceError) {
        queueSourceMutationEvidenceFailure = `operation queue source mutation evidence is unreadable: ${evidenceError.message}`;
      }
    }
    const checksumAuditFailures = [];
    const checksumAuditEvidence = scenario.checksumAudit
      ? checkChecksumAudit(
          run,
          scenario.checksumAudit,
          `browser ${scenario.name}`,
          checksumAuditFailures
        )
      : null;
    const urlRequests = headlessOpenUrlRequests(run);
    let duplicateStaleMutationEvidence = null;
    let duplicateStaleEvidenceFailure = null;
    if (duplicateStaleEvidencePath && fs.existsSync(duplicateStaleEvidencePath)) {
      try {
        duplicateStaleMutationEvidence = JSON.parse(
          fs.readFileSync(duplicateStaleEvidencePath, 'utf8')
        );
        if (
          duplicateStaleMutationEvidence.marker !== scenario.fixtureDuplicateStaleMutation.marker ||
          duplicateStaleMutationEvidence.markerCount !== 1 ||
          duplicateStaleMutationEvidence.path !== scenario.fixtureDuplicateStaleMutation.path ||
          duplicateStaleMutationEvidence.sameLength !== true ||
          duplicateStaleMutationEvidence.sameFileIdentity !== false
        ) {
          duplicateStaleEvidenceFailure =
            'stale keeper mutation evidence does not prove one same-length replacement with a new file identity';
        }
      } catch (evidenceError) {
        duplicateStaleEvidenceFailure = `stale keeper mutation evidence is unreadable: ${evidenceError.message}`;
      }
    } else if (duplicateStaleEvidencePath) {
      duplicateStaleEvidenceFailure = 'stale keeper mutation evidence is missing';
    }
    let checksumInvalidationEvidence = null;
    let checksumInvalidationEvidenceFailure = null;
    if (checksumInvalidationEvidencePath && fs.existsSync(checksumInvalidationEvidencePath)) {
      try {
        checksumInvalidationEvidence = JSON.parse(
          fs.readFileSync(checksumInvalidationEvidencePath, 'utf8')
        );
        const mutation = scenario.fixtureChecksumMutation;
        const readRecords = checksumInvalidationEvidence.checksumReadRecords ?? [];
        const expectedPath = mutation.path;
        if (
          checksumInvalidationEvidence.ok !== true ||
          checksumInvalidationEvidence.scenario !== scenario.name ||
          checksumInvalidationEvidence.mutation?.path !== expectedPath ||
          checksumInvalidationEvidence.mutation?.afterReadRecord !== 1 ||
          checksumInvalidationEvidence.mutation?.source !== 'automatic' ||
          checksumInvalidationEvidence.mutation?.algorithm !== 'sha256' ||
          checksumInvalidationEvidence.mutation?.bytes !== mutation.expectedBytes ||
          checksumInvalidationEvidence.mutation?.originalSha256 !==
            mutation.expectedOriginalSha256 ||
          checksumInvalidationEvidence.mutation?.replacementSha256 !==
            mutation.expectedReplacementSha256 ||
          checksumInvalidationEvidence.mutation?.samePath !== true ||
          checksumInvalidationEvidence.mutation?.sameFileIdentity !== true ||
          checksumInvalidationEvidence.onlyTargetChanged !== true ||
          JSON.stringify(checksumInvalidationEvidence.changedHomePaths) !==
            JSON.stringify([expectedPath.replace(/^isolated-home\//, '')]) ||
          JSON.stringify(checksumInvalidationEvidence.otherChangedHomePaths) !==
            JSON.stringify([]) ||
          readRecords.length !== mutation.expectedReadRecords ||
          readRecords.some(
            (record) =>
              record.source !== 'automatic' ||
              record.algorithm !== 'sha256' ||
              path.resolve(record.path ?? '') !== path.resolve(fixtureRoot, expectedPath)
          ) ||
          new Set(readRecords.map((record) => record.operationId)).size !==
            mutation.expectedReadRecords
        ) {
          checksumInvalidationEvidenceFailure =
            'same-path mutation evidence does not prove one in-place rewrite followed by a fresh automatic read';
        }
      } catch (evidenceError) {
        checksumInvalidationEvidenceFailure = `same-path mutation evidence is unreadable: ${evidenceError.message}`;
      }
    } else if (checksumInvalidationEvidencePath) {
      checksumInvalidationEvidenceFailure = 'same-path mutation evidence is missing';
    }
    if (error) {
      failures.push(error);
      failures.push(...(archiveProgressBarrierCheck?.failures ?? []));
      if (sensitiveLeakSources.length > 0) {
        const leakFailure = 'a synthetic archive credential appeared in application output';
        failures.push(`browser ${scenario.name}: ${leakFailure}`);
      }
      failures.push(
        ...checksumAuditFailures.map((failure) => `browser ${scenario.name}: ${failure}`)
      );
      failures.push(...(gitStatusFinal?.failures ?? []));
      if (gitStatusMutationEvidenceFailure) {
        failures.push(`browser ${scenario.name}: ${gitStatusMutationEvidenceFailure}`);
      }
      if (queueSourceMutationEvidenceFailure) {
        failures.push(`browser ${scenario.name}: ${queueSourceMutationEvidenceFailure}`);
      }
      report.cases.push({
        name: scenario.name,
        ok: false,
        failures: [
          error,
          ...(archiveProgressBarrierCheck?.failures ?? []),
          ...checksumAuditFailures,
          ...(gitStatusFinal?.failures ?? []),
          ...(runeTraceCheck?.failures ?? []),
          ...(gitStatusMutationEvidenceFailure ? [gitStatusMutationEvidenceFailure] : []),
          ...(queueSourceMutationEvidenceFailure ? [queueSourceMutationEvidenceFailure] : []),
          ...(duplicateStaleEvidenceFailure ? [duplicateStaleEvidenceFailure] : []),
          ...(checksumInvalidationEvidenceFailure ? [checksumInvalidationEvidenceFailure] : []),
          ...(sensitiveLeakSources.length > 0
            ? ['a synthetic archive credential appeared in application output']
            : []),
        ],
        ...(sensitiveValues.length > 0
          ? {
              secretLeakChecks: {
                checkedValues: sensitiveValues.length,
                leaks: sensitiveLeakSources,
              },
            }
          : {}),
        urlRequests,
        ...(checksumAuditEvidence ? { checksumAudit: checksumAuditEvidence } : {}),
        ...(archiveProgressBarrierCheck?.evidence
          ? { archiveProgressBarrier: archiveProgressBarrierCheck.evidence }
          : {}),
        ...(duplicateFilesystemEvidencePath ? { treeArtifact: treePath } : {}),
        ...(duplicateFilesystemEvidencePath
          ? { filesystemEvidence: duplicateFilesystemEvidencePath }
          : {}),
        ...(inboundClipboardPreflightEvidence
          ? { inboundClipboardPreflight: inboundClipboardPreflightEvidence }
          : {}),
        ...(duplicateStaleMutationEvidence
          ? { staleMutation: duplicateStaleMutationEvidence }
          : {}),
        ...(checksumInvalidationEvidence ? { checksumMutation: checksumInvalidationEvidence } : {}),
        ...(gitStatusPreflightEvidence ? { gitStatusPreflight: gitStatusPreflightEvidence } : {}),
        ...(gitStatusFinal?.evidence ? { gitStatus: gitStatusFinal.evidence } : {}),
        ...(gitStatusMutationEvidence ? { gitStatusMutation: gitStatusMutationEvidence } : {}),
        ...(queueSourceMutationEvidence
          ? {
              queueSourceMutation: queueSourceMutationEvidence,
              queueSourceMutationArtifact: queueSourceMutationEvidencePath,
            }
          : {}),
        ...(scenario.urlRequestsExpected
          ? { expectedUrlRequests: scenario.urlRequestsExpected }
          : {}),
        ...(globalIndexPreconditionEvidence
          ? { globalIndexPrecondition: globalIndexPreconditionEvidence }
          : {}),
        ...(indexerPreflightArtifact
          ? {
              indexerPreflight: {
                artifact: indexerPreflightArtifact,
                keys: indexerPreflightKeys ?? [],
                ...(indexerPreflightIndexerEvidence
                  ? { indexer: indexerPreflightIndexerEvidence }
                  : {}),
                ...(indexerPreflightVisibleEvidence
                  ? { visible: indexerPreflightVisibleEvidence }
                  : {}),
                ...(indexerPreflightCacheEvidence ? { cache: indexerPreflightCacheEvidence } : {}),
              },
            }
          : {}),
        ...(indexerPreflightFailures.length ? { indexerPreflightFailures } : {}),
        ...(desktopMenuEvidencePath ? { desktopMenuEvidence: desktopMenuEvidencePath } : {}),
        ...(watcherAuditPath ? { fixtureAudit: watcherAuditPath } : {}),
        ...(runeDragTracePath
          ? { runeTraceArtifact: runeDragTracePath, runeTrace: runeTraceCheck?.evidence ?? null }
          : {}),
      });
      continue;
    }
    let json;
    try {
      const rawTree = fs.readFileSync(treePath, 'utf8');
      if (sensitiveValues.some((value) => rawTree.includes(value))) {
        sensitiveLeakSources.push('captured tree');
      }
      json = JSON.parse(redactSensitiveValues(rawTree, sensitiveValues));
      normalizeFixturePaths(json, fixtureRoot);
      fs.writeFileSync(treePath, `${JSON.stringify(json, null, 2)}\n`);
    } catch (error) {
      failures.push(`browser ${scenario.name}: tree JSON is unreadable: ${error.message}`);
      report.cases.push({
        name: scenario.name,
        ok: false,
        failures: [`tree JSON is unreadable: ${error.message}`],
        ...(desktopMenuEvidencePath ? { desktopMenuEvidence: desktopMenuEvidencePath } : {}),
      });
      continue;
    }
    if (scenario.name === 'grid-switch') appearanceGridTree = json;
    if (scenario.name === 'bookmark-invalid') appearanceInvalidBookmarkTree = json;
    const items = json.accessibility ? collectItems(json.accessibility) : [];
    const keys = items.map((item) => item.key);
    const caseFailures = [
      ...checksumAuditFailures,
      ...(archiveProgressBarrierCheck?.failures ?? []),
      ...(runeTraceCheck?.failures ?? []),
      ...(gitStatusFinal?.failures ?? []),
      ...(gitStatusMutationEvidenceFailure ? [gitStatusMutationEvidenceFailure] : []),
      ...(queueSourceMutationEvidenceFailure ? [queueSourceMutationEvidenceFailure] : []),
      ...indexerPreflightFailures,
      ...(duplicateStaleEvidenceFailure ? [duplicateStaleEvidenceFailure] : []),
      ...(checksumInvalidationEvidenceFailure ? [checksumInvalidationEvidenceFailure] : []),
    ];
    if (scenario.fixtureSettingsWriteFailure && !settingsWriteFailureEvidence?.applied) {
      const detail = settingsWriteFailureEvidence?.setupError;
      caseFailures.push(
        `could not apply the private settings write-failure fixture${detail ? `: ${detail}` : ''}`
      );
    }
    if (settingsWriteFailureEvidence?.restoreError) {
      caseFailures.push(
        `could not restore private settings profile permissions: ${settingsWriteFailureEvidence.restoreError}`
      );
    }
    if (
      scenario.fixtureSettingsWriteFailurePreserveProfileBytes === true &&
      settingsWriteFailureEvidence?.profileBytesPreserved !== true
    ) {
      caseFailures.push('original profile settings bytes changed or could not be verified');
    }
    let operationQueueEvidence = null;
    if (scenario.operationQueueContract) {
      const result = checkOperationQueueContract(
        json.accessibility,
        scenario.operationQueueContract,
        `browser ${scenario.name}`
      );
      operationQueueEvidence = result.evidence;
      caseFailures.push(...result.failures);
    }
    let recoveryTransferEvidence = null;
    if (scenario.recoveryTransferContract) {
      const result = checkRecoveryTransferContract(
        fixtureRoot,
        scenario.recoveryTransferContract,
        `browser ${scenario.name}`
      );
      recoveryTransferEvidence = result.evidence;
      caseFailures.push(...result.failures);
    }
    if (scenario.nativeDragSourceKeys || scenario.nativeDragSourceKeysExactly) {
      const sourceElements = (json.elements ?? []).filter((element) => element.dragOut === true);
      const actualKeys = sourceElements
        .map((element) => element.key)
        .filter(Boolean)
        .sort();
      const expectedKeys = [...(scenario.nativeDragSourceKeys ?? [])].sort();
      const exactKeys = scenario.nativeDragSourceKeysExactly
        ? [...scenario.nativeDragSourceKeysExactly].sort()
        : null;
      if (expectedKeys.some((key) => !actualKeys.includes(key))) {
        caseFailures.push(
          `native drag source metadata omits expected row(s) ${JSON.stringify(expectedKeys.filter((key) => !actualKeys.includes(key)))}`
        );
      }
      if (exactKeys && JSON.stringify(actualKeys) !== JSON.stringify(exactKeys)) {
        caseFailures.push(
          `native drag sources are ${JSON.stringify(actualKeys)}, expected exactly ${JSON.stringify(exactKeys)}`
        );
      }
      for (const key of expectedKeys) {
        const source = sourceElements.find((element) => element.key === key);
        if (!source) continue;
        const dragStart = `drag-out ${source.path}`;
        const dragEnd = `drag-end Cancelled ${source.path}`;
        if (!runeTraceCheck?.evidence?.events.includes(dragStart)) {
          caseFailures.push(`Rune trace does not record native drag source ${key}`);
        }
        if (!runeTraceCheck?.evidence?.events.includes(dragEnd)) {
          caseFailures.push(`Rune trace does not record the headless drag end for ${key}`);
        }
      }
    }
    let widgetOrderEvidence;
    if (scenario.widgetOrder) {
      const actualOrder = dashboardWidgetOrder(json.accessibility);
      widgetOrderEvidence = { expected: scenario.widgetOrder, actual: actualOrder };
      if (JSON.stringify(actualOrder) !== JSON.stringify(scenario.widgetOrder)) {
        caseFailures.push(`dashboard widget order is ${JSON.stringify(actualOrder)}`);
      }
    }
    if (sensitiveLeakSources.length > 0) {
      caseFailures.push(
        'a synthetic archive credential appeared in application output or its captured tree'
      );
    }
    let duplicateFilesystemEvidence = duplicateFilesystemEvidencePath
      ? {
          files: [],
          directories: [],
          absentPaths: [],
          ...(inboundClipboardPreflightEvidence
            ? { inboundClipboardPreflight: inboundClipboardPreflightEvidence }
            : {}),
        }
      : null;
    const indexerFixtureMarkers = Number.isInteger(scenario.fixtureIndexPauseAfter)
      ? String(run.stderr ?? '')
          .split(/\r?\n/)
          .filter((line) => line.includes('[IndexerFixture]'))
      : [];
    if (Number.isInteger(scenario.fixtureIndexPauseAfter)) {
      const reachedMarker = `[IndexerFixture] pause reached at ${scenario.fixtureIndexPauseAfter} real scan entries`;
      if (!indexerFixtureMarkers.includes(reachedMarker)) {
        caseFailures.push(
          `real index scan did not reach the fixture pause at ${scenario.fixtureIndexPauseAfter} entries`
        );
      }
      if (
        scenario.fixtureIndexPauseMustCancel &&
        !indexerFixtureMarkers.some((line) => /pause released at \d+; cancelled=true/.test(line))
      ) {
        caseFailures.push('disabling the indexer did not release the paused scan as cancelled');
      }
    }
    let imageRenderingEvidence;
    let themeColorEvidence;
    let folderIconPixelsEvidence;
    let filePreferencesPixelEvidence;
    let folderIconSettingsEvidence;
    let pdfTextGeometryEvidence;
    let pdfTextSelectionEvidence;
    let toolbarIconEvidence;
    let syntaxColorEvidence;
    let zoomScaleEvidence;
    let zoomPixelGeometryEvidence;
    let zoomRasterEvidence;
    let zoomScrollEvidence;
    let nativeScrollGeometryEvidence;
    let visibleGeometryEvidence;
    let listColumnGeometryEvidence;
    let renderedElementGeometryEvidence;
    let restartLayoutPlacement;
    let restartSavedTabState;
    let persistedTabScrollEvidence;
    let isolatedProfileEvidence;
    let profileConsistencyEvidence;
    let markdownEvidence;
    let archivePreviewEvidence;
    let fixtureAudit;
    let globalIndexEvidence;
    let globalIndexUnchangedEvidence;
    let settingsProfileBytesEvidence;
    let indexerContractEvidence;
    let resultPathEvidence;
    let searchHistoryEvidence;
    let savedSearchEvidence;
    let legacyProfileEvidence;
    let legacyHomeProfileEvidence;
    let settingsListColumnWidthEvidence;
    if (scenario.globalIndexContract) {
      const indexCheck = checkGlobalIndexFixture(fixtureRoot, scenario.globalIndexContract);
      globalIndexEvidence = indexCheck.evidence;
      if (!indexCheck.ok) caseFailures.push(indexCheck.failure);
    }
    if (scenario.globalIndexUnchanged) {
      const beforeSha256 = globalIndexPreconditionEvidence?.sha256 ?? null;
      const afterSha256 = globalIndexEvidence?.sha256 ?? null;
      const unchanged = beforeSha256 !== null && beforeSha256 === afterSha256;
      globalIndexUnchangedEvidence = { beforeSha256, afterSha256, unchanged };
      if (!unchanged) {
        caseFailures.push(
          'cached index bytes changed while handling an unreadable settings profile'
        );
      }
    }
    if (scenario.settingsProfileBytesUnchanged) {
      try {
        const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
        const afterBytes = fs.readFileSync(settingsPath);
        const beforeBytes = settingsProfileBytesBeforeLaunch;
        const unchanged = beforeBytes !== null && beforeBytes.equals(afterBytes);
        settingsProfileBytesEvidence = {
          path: 'profile/settings.v4.json',
          beforeBytes: beforeBytes?.length ?? null,
          afterBytes: afterBytes.length,
          beforeSha256: beforeBytes ? createHash('sha256').update(beforeBytes).digest('hex') : null,
          afterSha256: createHash('sha256').update(afterBytes).digest('hex'),
          unchanged,
        };
        if (!unchanged) {
          caseFailures.push('raw settings.v4.json bytes changed after profile load failed');
        }
      } catch (error) {
        settingsProfileBytesEvidence = { unchanged: false, error: error.message };
        caseFailures.push(`could not verify raw settings.v4.json bytes: ${error.message}`);
      }
    }
    if (scenario.indexerContract) {
      const result = checkIndexerContract(
        json.accessibility,
        scenario.indexerContract,
        `browser ${scenario.name}`
      );
      indexerContractEvidence = result.evidence;
      caseFailures.push(...result.failures);
    }
    if (scenario.searchResultPaths) {
      const result = checkSearchResultPathContract(
        json.accessibility,
        scenario.searchResultPaths,
        `browser ${scenario.name}`
      );
      resultPathEvidence = result.evidence;
      caseFailures.push(...result.failures);
    }
    if (scenario.searchHistoryContract) {
      const result = checkSearchHistoryContract(
        json.accessibility,
        scenario.searchHistoryContract,
        `browser ${scenario.name}`
      );
      searchHistoryEvidence = result.evidence;
      caseFailures.push(...result.failures);
    }
    if (scenario.urlRequestsExpected) {
      if (JSON.stringify(urlRequests) !== JSON.stringify(scenario.urlRequestsExpected)) {
        caseFailures.push(
          `headless URL requests are ${JSON.stringify(urlRequests)}, expected ${JSON.stringify(scenario.urlRequestsExpected)}`
        );
      }
      const unhandledUrlLines = String(run.stderr ?? '')
        .split(/\r?\n/)
        .filter(
          (line) => line.includes('rune: open_url') && !line.includes('(headless: not opened)')
        );
      if (unhandledUrlLines.length) {
        caseFailures.push(
          `URL request was not recorded as headless-only: ${unhandledUrlLines.join('; ')}`
        );
      }
    }
    if (scenario.markdownContract) {
      caseFailures.push(...checkMarkdownFixture(json, scenario.markdownContract));
      markdownEvidence = markdownFixtureEvidence(json, scenario.markdownContract);
    }
    if (scenario.archivePreviewContract) {
      archivePreviewEvidence = checkArchivePreviewContract(
        json.accessibility,
        scenario.archivePreviewContract,
        `browser ${scenario.name}`
      );
      caseFailures.push(...archivePreviewEvidence.failures);
    }
    if (scenario.captureAtSize) {
      const problem = pngProblem(pngPath);
      if (problem) caseFailures.push(problem);
      if (
        scenario.expectedZoomPercent === undefined &&
        json.viewport?.join('x') !== scenario.captureAtSize
      )
        caseFailures.push('unexpected viewport size');
    }
    if (scenario.expectedZoomPercent !== undefined) {
      const referenceName = scenario.zoomScaleReference ?? 'browser-zoom-baseline-1200';
      const referenceTreePath = path.join(outDir, `browser-${referenceName}.json`);
      try {
        const referenceTree =
          referenceName === scenario.name
            ? json
            : JSON.parse(fs.readFileSync(referenceTreePath, 'utf8'));
        const expectedWindowSize = scenario.captureAtSize ?? scenario.windowSize;
        const [expectedWidth, expectedHeight] = String(expectedWindowSize ?? '')
          .split('x')
          .map(Number);
        const zoomRatio = scenario.expectedZoomPercent / 100;
        const actualViewport = json.viewport;
        const inferredWindow = Array.isArray(actualViewport)
          ? actualViewport.map((dimension) => dimension * zoomRatio)
          : [];
        const baseScale = referenceTree.scale;
        const actualScale = json.scale;
        const scaleRatio =
          Number.isFinite(baseScale) && baseScale > 0 && Number.isFinite(actualScale)
            ? actualScale / baseScale
            : null;
        zoomScaleEvidence = {
          zoomPercent: scenario.expectedZoomPercent,
          expectedWindowPoints: [expectedWidth, expectedHeight],
          logicalViewportPoints: actualViewport ?? null,
          inferredWindowPoints: inferredWindow,
          baselineBackingScale: baseScale ?? null,
          actualBackingScale: actualScale ?? null,
          expectedBackingScale: Number.isFinite(baseScale) ? baseScale * zoomRatio : null,
          measuredPixelScale: scaleRatio,
        };
        if (
          !Number.isFinite(expectedWidth) ||
          !Number.isFinite(expectedHeight) ||
          !Array.isArray(actualViewport) ||
          actualViewport.length !== 2 ||
          actualViewport.some((dimension) => !Number.isFinite(dimension))
        ) {
          caseFailures.push('zoom viewport has missing or invalid window geometry');
        } else if (
          Math.abs(inferredWindow[0] - expectedWidth) > 1 ||
          Math.abs(inferredWindow[1] - expectedHeight) > 1
        ) {
          caseFailures.push(
            `zoom viewport implies ${inferredWindow.map((dimension) => dimension.toFixed(1)).join('x')} window points, expected ${expectedWidth}x${expectedHeight}`
          );
        }
        if (scaleRatio === null) {
          caseFailures.push('zoom renderer backing scale is missing or invalid');
        } else if (Math.abs(scaleRatio - zoomRatio) > 0.02) {
          caseFailures.push(
            `zoom backing scale changed ${scaleRatio.toFixed(3)}×, expected ${zoomRatio.toFixed(3)}×`
          );
        }
      } catch (error) {
        caseFailures.push(`could not verify zoom viewport and backing scale: ${error.message}`);
      }
    }
    if (scenario.pixelGeometryFrom) {
      const baselineTreePath = path.join(
        outDir,
        `browser-${scenario.pixelGeometryFrom.scenario}.json`
      );
      const measurements = [];
      try {
        const baselineTree = JSON.parse(fs.readFileSync(baselineTreePath, 'utf8'));
        for (const element of scenario.pixelGeometryFrom.elements) {
          const baselineNode =
            baselineTree.accessibility && findKey(baselineTree.accessibility, element.key);
          const actualNode = json.accessibility && findKey(json.accessibility, element.key);
          const axisIndex = element.axis === 'width' ? 2 : element.axis === 'height' ? 3 : -1;
          const baselineSize = axisIndex >= 0 ? baselineNode?.bounds?.[axisIndex] : undefined;
          const actualSize = axisIndex >= 0 ? actualNode?.bounds?.[axisIndex] : undefined;
          const baselinePixels =
            Number.isFinite(baselineSize) && baselineSize > 0 && Number.isFinite(baselineTree.scale)
              ? baselineSize * baselineTree.scale
              : null;
          const actualPixels =
            Number.isFinite(actualSize) && actualSize > 0 && Number.isFinite(json.scale)
              ? actualSize * json.scale
              : null;
          const scale =
            Number.isFinite(baselinePixels) && baselinePixels > 0 && Number.isFinite(actualPixels)
              ? actualPixels / baselinePixels
              : null;
          const measurement = {
            key: element.key,
            axis: element.axis,
            baselineLogicalSize: baselineSize ?? null,
            actualLogicalSize: actualSize ?? null,
            baselinePixels,
            actualPixels,
            scale,
            expected: [element.minScale, element.maxScale],
          };
          measurements.push(measurement);
          if (scale === null) {
            caseFailures.push(`${element.key} has no comparable ${element.axis} pixel geometry`);
          } else if (scale < element.minScale || scale > element.maxScale) {
            caseFailures.push(
              `${element.key} ${element.axis} pixel size scaled ${scale.toFixed(3)}×, expected ${element.minScale}–${element.maxScale}×`
            );
          }
        }
        zoomPixelGeometryEvidence = {
          baseline: scenario.pixelGeometryFrom.scenario,
          measurements,
        };
      } catch (error) {
        caseFailures.push(`could not compare zoom geometry to baseline: ${error.message}`);
      }
    }
    if (scenario.pixelDifferenceFrom) {
      const baselinePngPath = path.join(
        outDir,
        `browser-${scenario.pixelDifferenceFrom.scenario}.png`
      );
      try {
        const baseline = decodeRgbaPng(fs.readFileSync(baselinePngPath));
        const actual = decodeRgbaPng(fs.readFileSync(pngPath));
        if (baseline.width !== actual.width || baseline.height !== actual.height) {
          caseFailures.push(
            `zoom screenshot is ${actual.width}×${actual.height}, baseline is ${baseline.width}×${baseline.height}`
          );
        } else {
          let changedPixels = 0;
          let left = actual.width;
          let top = actual.height;
          let right = -1;
          let bottom = -1;
          for (let y = 0; y < actual.height; y += 1) {
            for (let x = 0; x < actual.width; x += 1) {
              const offset = (y * actual.width + x) * 4;
              const changed = [0, 1, 2, 3].some(
                (channel) =>
                  Math.abs(actual.rgba[offset + channel] - baseline.rgba[offset + channel]) > 12
              );
              if (!changed) continue;
              changedPixels += 1;
              left = Math.min(left, x);
              top = Math.min(top, y);
              right = Math.max(right, x);
              bottom = Math.max(bottom, y);
            }
          }
          zoomRasterEvidence = {
            baseline: scenario.pixelDifferenceFrom.scenario,
            dimensions: [actual.width, actual.height],
            changedPixels,
            changedBounds:
              right >= left && bottom >= top
                ? [left, top, right - left + 1, bottom - top + 1]
                : null,
          };
          if (changedPixels < scenario.pixelDifferenceFrom.minimumChangedPixels) {
            caseFailures.push(
              `zoom screenshot changed ${changedPixels} pixels, expected at least ${scenario.pixelDifferenceFrom.minimumChangedPixels}`
            );
          }
        }
      } catch (error) {
        caseFailures.push(`could not compare zoom screenshot pixels to baseline: ${error.message}`);
      }
    }
    if (scenario.imagePixels) {
      imageRenderingEvidence = checkImagePreviewPixels(json, pngPath, scenario.imagePixels);
      caseFailures.push(...imageRenderingEvidence.failures);
    }
    if (scenario.themeColorPixels) {
      themeColorEvidence = checkThemeColorPixels(json, pngPath, scenario.themeColorPixels);
      caseFailures.push(...themeColorEvidence.failures);
    }
    if (scenario.pdfTextGeometry) {
      pdfTextGeometryEvidence = checkPdfTextGeometry(json, scenario.pdfTextGeometry);
      caseFailures.push(...pdfTextGeometryEvidence.failures);
    }
    if (scenario.pdfTextSelectionPixelsFrom) {
      const baselinePath = path.join(
        outDir,
        `browser-${scenario.pdfTextSelectionPixelsFrom.scenario}.png`
      );
      pdfTextSelectionEvidence = checkPdfTextSelectionPixels(
        json,
        pngPath,
        baselinePath,
        scenario.pdfTextSelectionPixelsFrom
      );
      caseFailures.push(...pdfTextSelectionEvidence.failures);
    }
    if (scenario.toolbarIconPixels) {
      toolbarIconEvidence = checkToolbarIconPixels(json, pngPath, scenario.toolbarIconPixels);
      caseFailures.push(...toolbarIconEvidence.failures);
    }
    if (scenario.folderIconPixels) {
      folderIconPixelsEvidence = checkFolderIconPixels(
        json,
        pngPath,
        scenario.folderIconPixels,
        outDir
      );
      caseFailures.push(...folderIconPixelsEvidence.failures);
    }
    if (scenario.filePreferencesPixels) {
      filePreferencesPixelEvidence = checkFilePreferencesPixels(
        json,
        pngPath,
        scenario.filePreferencesPixels,
        outDir
      );
      caseFailures.push(...filePreferencesPixelEvidence.failures);
    }
    if (scenario.syntaxColorComparisonFrom) {
      const comparison = scenario.syntaxColorComparisonFrom;
      const baselineStem = `browser-${comparison.scenario}`;
      const comparisonResult = checkSyntaxColorEvidence({
        enabledTree: json,
        enabledPngPath: pngPath,
        plainTreePath: path.join(outDir, `${baselineStem}.json`),
        plainPngPath: path.join(outDir, `${baselineStem}.png`),
        contract: comparison,
      });
      syntaxColorEvidence = comparisonResult.evidence;
      caseFailures.push(...comparisonResult.failures);
    }
    if (watcherAuditPath) {
      try {
        fixtureAudit = JSON.parse(fs.readFileSync(watcherAuditPath, 'utf8'));
        if (!fixtureAudit.ok) caseFailures.push('watcher fixture audit failed');
      } catch (error) {
        caseFailures.push(`watcher fixture audit is unreadable: ${error.message}`);
      }
    }
    if (scenario.firstSearchSnippet !== undefined) {
      caseFailures.push(...checkSearchSnippet(json, scenario.firstSearchSnippet));
    }
    if (filesystemSnapshot) {
      try {
        const currentSnapshot = snapshotFixtureTree(
          fixtureRoot,
          scenario.snapshotDirectory,
          snapshotOptions
        );
        if (JSON.stringify(currentSnapshot) !== JSON.stringify(filesystemSnapshot)) {
          caseFailures.push('scanned folder contents or bytes changed');
        }
      } catch (error) {
        caseFailures.push(`could not recheck scanned folder: ${error.message}`);
      }
    }
    for (const key of scenario.present ?? []) {
      const shellElement =
        key === 'listing-error' && json.accessibility && findKey(json.accessibility, key);
      if (!keys.includes(key) && !shellElement) caseFailures.push(`missing ${key}`);
    }
    for (const key of scenario.absent ?? [])
      if (keys.includes(key)) caseFailures.push(`unexpected ${key}`);
    for (const key of scenario.requiredKeys ?? []) {
      if (!json.accessibility || !findKey(json.accessibility, key)) {
        caseFailures.push(`missing ${key}`);
      }
    }
    checkKeysInOrder(json.accessibility, scenario.keysInOrder, 'Sidebar/Home', caseFailures);
    for (const key of scenario.requiredElementKeys ?? []) {
      if (!(json.elements ?? []).some((element) => element.key === key)) {
        caseFailures.push(`missing element ${key}`);
      }
    }
    for (const key of scenario.absentElementKeys ?? []) {
      if ((json.elements ?? []).some((element) => element.key === key)) {
        caseFailures.push(`unexpected element ${key}`);
      }
    }
    for (const prefix of scenario.uniqueKeyPrefixes ?? []) {
      const matches = json.accessibility
        ? collectA11yNodes(json.accessibility)
            .map((node) => node.key)
            .filter((key) => typeof key === 'string' && key.startsWith(prefix))
        : [];
      const duplicates = matches.filter((key, index) => matches.indexOf(key) !== index);
      if (duplicates.length) {
        caseFailures.push(
          `${prefix} has duplicate mounted keys: ${[...new Set(duplicates)].join(', ')}`
        );
      }
    }
    for (const key of scenario.absentKeys ?? []) {
      if (json.accessibility && findKey(json.accessibility, key)) {
        caseFailures.push(`unexpected ${key}`);
      }
    }
    for (const key of scenario.focusedKeys ?? []) {
      const node = json.accessibility && findKey(json.accessibility, key);
      if (!(node?.states ?? []).includes('focused')) {
        caseFailures.push(`${key} is not focused`);
      }
    }
    if (scenario.focusedKey) {
      const focused = json.accessibility
        ? collectStateNodes(json.accessibility, 'focused').map((node) => node.key)
        : [];
      if (focused.length !== 1 || focused[0] !== scenario.focusedKey) {
        caseFailures.push(
          `focused keys are ${focused.join(', ')}, expected ${scenario.focusedKey}`
        );
      }
    }
    if (scenario.activeDescendant) {
      const node = json.accessibility && findKey(json.accessibility, scenario.activeDescendant.key);
      if (node?.activeDescendant !== scenario.activeDescendant.equals) {
        caseFailures.push(
          `${scenario.activeDescendant.key} active descendant is ${node?.activeDescendant ?? 'none'}`
        );
      }
    }
    for (const key of scenario.selectedKeys ?? []) {
      const node = json.accessibility && findKey(json.accessibility, key);
      if (!(node?.states ?? []).includes('selected')) {
        caseFailures.push(`${key} is not selected`);
      }
    }
    visibleGeometryEvidence = checkVisibleBounds(
      json.accessibility,
      scenario.visibleWithin,
      `browser ${scenario.name}`,
      caseFailures
    );
    checkContainedBounds(json.accessibility, scenario.boundsWithin, caseFailures);
    const layoutPlacement = checkLayoutPlacement(
      json.accessibility,
      scenario.layoutPlacement,
      caseFailures
    );
    for (const key of scenario.boundsWithinViewport ?? []) {
      const node = json.accessibility && findKey(json.accessibility, key);
      const [x, y, width, height] = node?.bounds ?? [];
      const [viewportWidth, viewportHeight] = json.viewport ?? [];
      if (
        ![x, y, width, height, viewportWidth, viewportHeight].every(Number.isFinite) ||
        width <= 0 ||
        height <= 0 ||
        x < -0.5 ||
        y < -0.5 ||
        x + width > viewportWidth + 0.5 ||
        y + height > viewportHeight + 0.5
      ) {
        caseFailures.push(`${key} is missing, clipped, or outside the viewport`);
      }
    }
    for (const key of scenario.elementBoundsWithinViewport ?? []) {
      const element = (json.elements ?? []).find((candidate) => candidate.key === key);
      const [x, y, width, height] = element?.rect ?? [];
      const [viewportWidth, viewportHeight] = json.viewport ?? [];
      if (
        ![x, y, width, height, viewportWidth, viewportHeight].every(Number.isFinite) ||
        width <= 0 ||
        height <= 0 ||
        x < -0.5 ||
        y < -0.5 ||
        x + width > viewportWidth + 0.5 ||
        y + height > viewportHeight + 0.5
      ) {
        caseFailures.push(`${key} rendered element is missing, clipped, or outside the viewport`);
      }
    }
    for (const entry of scenario.boundsAtMost ?? []) {
      const node = json.accessibility && findKey(json.accessibility, entry.key);
      const [, , width, height] = node?.bounds ?? [];
      if (
        !Number.isFinite(width) ||
        !Number.isFinite(height) ||
        (entry.maxWidth !== undefined && width > entry.maxWidth) ||
        (entry.maxHeight !== undefined && height > entry.maxHeight)
      ) {
        caseFailures.push(
          `${entry.key} bounds are ${width}×${height}, expected at most ${entry.maxWidth}×${entry.maxHeight}`
        );
      }
    }
    const centeredBoundsEvidence = [];
    for (const entry of scenario.boundsCenteredInViewport ?? []) {
      const node = json.accessibility && findKey(json.accessibility, entry.key);
      const bounds = node?.bounds;
      const [viewportWidth, viewportHeight] = json.viewport ?? [];
      const valid =
        Array.isArray(bounds) &&
        bounds.length === 4 &&
        bounds.every(Number.isFinite) &&
        Number.isFinite(viewportWidth) &&
        Number.isFinite(viewportHeight) &&
        bounds[2] > 0 &&
        bounds[3] > 0;
      if (!valid) {
        caseFailures.push(`${entry.key} has no usable bounds for viewport-center check`);
        continue;
      }
      const actualCenter = [bounds[0] + bounds[2] * 0.5, bounds[1] + bounds[3] * 0.5];
      const viewportCenter = [viewportWidth * 0.5, viewportHeight * 0.5];
      const delta = actualCenter.map((value, index) => Math.abs(value - viewportCenter[index]));
      const tolerance = entry.tolerance ?? 8;
      centeredBoundsEvidence.push({
        key: entry.key,
        actualCenter,
        viewportCenter,
        delta,
        tolerance,
      });
      if (delta.some((value) => value > tolerance)) {
        caseFailures.push(
          `${entry.key} center is ${JSON.stringify(actualCenter)}, expected viewport center ${JSON.stringify(viewportCenter)} within ${tolerance}`
        );
      }
    }
    const pointCoveredEvidence = checkPointCoveredBy(
      json.accessibility,
      scenario.pointCoveredBy,
      `browser ${scenario.name}`,
      caseFailures
    );
    nativeScrollGeometryEvidence = checkNativeScrollGeometry(
      json.accessibility,
      scenario,
      `browser ${scenario.name}`,
      caseFailures
    );
    if (scenario.listColumnGeometry) {
      listColumnGeometryEvidence = checkListColumnGeometry(
        json.accessibility,
        scenario.listColumnGeometry,
        `browser ${scenario.name}`,
        caseFailures
      );
    }
    if (scenario.renderedElementGeometry) {
      renderedElementGeometryEvidence = checkRenderedElementGeometry(
        json.elements ?? [],
        scenario.renderedElementGeometry,
        `browser ${scenario.name}`,
        caseFailures
      );
    }
    if (scenario.scrollOffsetAtLeast) {
      zoomScrollEvidence = {
        offsets: nativeScrollGeometryEvidence.filter((observed) =>
          scenario.scrollOffsetAtLeast.some(
            (expected) => expected.key === observed.key && expected.axis === observed.axis
          )
        ),
      };
    }
    for (const key of scenario.disabledKeys ?? []) {
      const node = json.accessibility && findKey(json.accessibility, key);
      if (!(node?.states ?? []).includes('disabled')) {
        caseFailures.push(`${key} is not disabled`);
      }
    }
    for (const key of scenario.enabledKeys ?? []) {
      const node = json.accessibility && findKey(json.accessibility, key);
      if (!node || (node.states ?? []).includes('disabled')) {
        caseFailures.push(`${key} is not enabled`);
      }
    }
    for (const key of scenario.checkedKeys ?? []) {
      const node = json.accessibility && findKey(json.accessibility, key);
      if (!(node?.states ?? []).includes('checked')) {
        caseFailures.push(`${key} is not checked`);
      }
    }
    for (const key of scenario.uncheckedKeys ?? []) {
      const node = json.accessibility && findKey(json.accessibility, key);
      if (!node || (node.states ?? []).includes('checked')) {
        caseFailures.push(`${key} is checked or missing`);
      }
    }
    if (scenario.orderedItems) {
      const actualOrder = items
        .map((item) => item.key)
        .filter((key) => typeof key === 'string' && key.startsWith('entry-'));
      if (JSON.stringify(actualOrder) !== JSON.stringify(scenario.orderedItems)) {
        caseFailures.push(`listing order is ${JSON.stringify(actualOrder)}`);
      }
    }
    if (scenario.statusIncludes) {
      const status =
        json.accessibility && findKey(json.accessibility, scenario.statusKey ?? 'action-status');
      if (!String(status?.name ?? '').includes(scenario.statusIncludes)) {
        caseFailures.push(`action status does not include ${scenario.statusIncludes}`);
      }
    }
    if (scenario.statusMatches) {
      const status = json.accessibility && findKey(json.accessibility, scenario.statusKey);
      if (!new RegExp(scenario.statusMatches).test(String(status?.name ?? ''))) {
        caseFailures.push(`${scenario.statusKey} does not match ${scenario.statusMatches}`);
      }
    }
    if (scenario.activeTabKey) {
      const active = json.accessibility && findKey(json.accessibility, scenario.activeTabKey);
      if (!(active?.states ?? []).includes('selected')) {
        caseFailures.push(`${scenario.activeTabKey} is not the active tab`);
      }
    }
    if (scenario.selectedThemeKey) {
      const selectedTheme =
        json.accessibility && findKey(json.accessibility, scenario.selectedThemeKey);
      if (!(selectedTheme?.states ?? []).includes('checked')) {
        caseFailures.push(`${scenario.selectedThemeKey} is not the selected theme`);
      }
    }
    for (const fragment of scenario.activeTabLabelIncludes ?? []) {
      const active = json.accessibility && findKey(json.accessibility, scenario.activeTabKey);
      if (!String(active?.name ?? '').includes(fragment)) {
        caseFailures.push(`${scenario.activeTabKey} label does not include ${fragment}`);
      }
    }
    for (const entry of scenario.tabLabelsInclude ?? []) {
      const tab = json.accessibility && findKey(json.accessibility, entry.key);
      for (const fragment of entry.includes) {
        if (!String(tab?.name ?? '').includes(fragment)) {
          caseFailures.push(`${entry.key} label does not include ${fragment}`);
        }
      }
    }
    if (scenario.lastTabCloseKey) {
      const lastClose = json.accessibility && findKey(json.accessibility, scenario.lastTabCloseKey);
      if (!(lastClose?.states ?? []).includes('disabled')) {
        caseFailures.push('the final tab can be closed');
      }
    }
    if (scenario.themeSettings) {
      try {
        const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
        const actual = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
        if (actual.theme !== scenario.themeSettings.theme) {
          caseFailures.push(
            `saved theme is ${actual.theme}, expected ${scenario.themeSettings.theme}`
          );
        }
        if (actual.useSystemTheme !== scenario.themeSettings.useSystemTheme) {
          caseFailures.push(
            `saved useSystemTheme is ${actual.useSystemTheme}, expected ${scenario.themeSettings.useSystemTheme}`
          );
        }
      } catch (error) {
        caseFailures.push(`could not verify saved theme settings: ${error.message}`);
      }
    }
    if (
      scenario.bookmarkSettings !== undefined ||
      scenario.recentFiles !== undefined ||
      scenario.showRecentFiles !== undefined
    ) {
      try {
        const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
        const actual = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
        const normalizePath = (value) => {
          if (!path.isAbsolute(value) && !path.win32.isAbsolute(value)) return value;
          return path.relative(fixtureRoot, value).split(path.sep).join('/');
        };
        if (scenario.bookmarkSettings !== undefined) {
          const bookmarks = (actual.bookmarks ?? []).map(normalizePath);
          if (JSON.stringify(bookmarks) !== JSON.stringify(scenario.bookmarkSettings)) {
            caseFailures.push(`saved bookmarks are ${JSON.stringify(bookmarks)}`);
          }
        }
        if (scenario.recentFiles !== undefined) {
          const recentFiles = (actual.recentFiles ?? []).map(normalizePath);
          if (JSON.stringify(recentFiles) !== JSON.stringify(scenario.recentFiles)) {
            caseFailures.push(`saved recent files are ${JSON.stringify(recentFiles)}`);
          }
        }
        if (
          scenario.showRecentFiles !== undefined &&
          actual.showRecentFiles !== scenario.showRecentFiles
        ) {
          caseFailures.push(`saved showRecentFiles is ${actual.showRecentFiles}`);
        }
      } catch (error) {
        caseFailures.push(`could not verify bookmark/recent settings: ${error.message}`);
      }
    }
    if (scenario.settingsValues) {
      try {
        const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
        const actual = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
        for (const [key, expected] of Object.entries(scenario.settingsValues)) {
          const storedValue = key === 'searchHistory' ? (actual[key] ?? []) : actual[key];
          const value = normalizedFixtureSetting(storedValue, fixtureRoot);
          const expectedValue = normalizedFixtureSetting(
            expandFixtureSetting(expected, fixtureRoot),
            fixtureRoot
          );
          if (!jsonValuesEqual(value, expectedValue)) {
            caseFailures.push(
              `saved ${key} is ${JSON.stringify(value)}, expected ${JSON.stringify(expectedValue)}`
            );
          }
        }
      } catch (error) {
        caseFailures.push(`could not verify saved settings: ${error.message}`);
      }
    }
    if (scenario.folderIconSettingsExpected) {
      try {
        folderIconSettingsEvidence = compareFolderIconSettings(
          fixtureRoot,
          scenario.folderIconSettingsExpected
        );
        caseFailures.push(...folderIconSettingsEvidence.failures);
      } catch (error) {
        const failure = `could not verify folder icon settings: ${error.message}`;
        folderIconSettingsEvidence = { ok: false, failures: [failure] };
        caseFailures.push(failure);
      }
    }
    if (scenario.settingsListColumnWidthsMatchGeometry) {
      settingsListColumnWidthEvidence = checkSavedListColumnWidthsMatchGeometry(
        fixtureRoot,
        scenario.settingsListColumnWidthsMatchGeometry,
        json.accessibility,
        `browser ${scenario.name}`,
        caseFailures
      );
    }
    if (scenario.savedSearchesContract) {
      const result = checkSavedSearchesContract(
        fixtureRoot,
        scenario.savedSearchesContract,
        `browser ${scenario.name}`
      );
      savedSearchEvidence = result.evidence;
      caseFailures.push(...result.failures);
    }
    if (scenario.settingsAbsentKeys?.length || scenario.settingsShortcutValues) {
      try {
        const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
        const actual = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
        profileConsistencyEvidence = { checkedAbsentKeys: [], checkedShortcutOverrides: {} };
        for (const key of scenario.settingsAbsentKeys ?? []) {
          profileConsistencyEvidence.checkedAbsentKeys.push({
            key,
            absent: !Object.hasOwn(actual, key),
          });
          if (Object.hasOwn(actual, key))
            caseFailures.push(`saved profile unexpectedly contains ${key}`);
        }
        for (const [id, expected] of Object.entries(scenario.settingsShortcutValues ?? {})) {
          const stored = actual.shortcuts?.[id];
          profileConsistencyEvidence.checkedShortcutOverrides[id] = stored ?? null;
          if (JSON.stringify(stored) !== JSON.stringify(expected)) {
            caseFailures.push(
              `saved shortcut ${id} is ${JSON.stringify(stored)}, expected ${JSON.stringify(expected)}`
            );
          }
        }
      } catch (error) {
        caseFailures.push(`could not verify zoom profile settings: ${error.message}`);
      }
    }
    if (scenario.homeSettingsValues) {
      try {
        caseFailures.push(
          ...compareSavedSettings(
            fixtureRoot,
            'home-settings.v4.json',
            scenario.homeSettingsValues
          ).map((difference) => `saved Home setting ${difference}`)
        );
      } catch (error) {
        caseFailures.push(`could not verify saved Home settings: ${error.message}`);
      }
    }
    for (const [name, expected] of Object.entries(scenario.legacyFiles ?? {})) {
      try {
        const legacyPath = path.join(fixtureRoot, 'profile', name);
        const actual = fs.readFileSync(legacyPath, 'utf8');
        if (actual !== expected) {
          caseFailures.push(`legacy v3 ${name} changed`);
        }
      } catch (error) {
        caseFailures.push(`legacy v3 ${name} is missing: ${error.message}`);
      }
    }
    if (legacySettingsSeed !== null) {
      const legacySettingsPath = path.join(fixtureRoot, 'profile', 'settings.json');
      try {
        const actual = fs.readFileSync(legacySettingsPath, 'utf8');
        legacyProfileEvidence = {
          path: 'profile/settings.json',
          unchanged: actual === legacySettingsSeed,
          bytes: Buffer.byteLength(actual),
        };
        if (actual !== legacySettingsSeed) {
          caseFailures.push('legacy v3 settings.json changed during import or search use');
        }
      } catch (error) {
        legacyProfileEvidence = { path: 'profile/settings.json', unchanged: false };
        caseFailures.push(`legacy v3 settings.json is missing: ${error.message}`);
      }
    }
    if (scenario.legacyHomeSettingsUnchanged && legacyHomeSettingsSeed !== null) {
      const legacyHomeSettingsPath = path.join(fixtureRoot, 'profile', 'home-settings.json');
      try {
        const actual = fs.readFileSync(legacyHomeSettingsPath, 'utf8');
        legacyHomeProfileEvidence = {
          path: 'profile/home-settings.json',
          unchanged: actual === legacyHomeSettingsSeed,
          bytes: Buffer.byteLength(actual),
        };
        if (actual !== legacyHomeSettingsSeed) {
          caseFailures.push('legacy v3 home-settings.json changed during import or use');
        }
      } catch (error) {
        legacyHomeProfileEvidence = {
          path: 'profile/home-settings.json',
          unchanged: false,
        };
        caseFailures.push(`legacy v3 home-settings.json is missing: ${error.message}`);
      }
    }
    if (scenario.fixtureIsolatedProfile) {
      const isolatedProfileCandidates = [
        path.join(fixture.isolatedHome, 'Library', 'Application Support', 'run.rosie.iyeris'),
        path.join(fixture.isolatedHome, '.local', 'share', 'run.rosie.iyeris'),
        path.join(fixture.isolatedHome, 'AppData', 'Roaming', 'run.rosie.iyeris'),
      ];
      const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
      const settingsExists = fs.existsSync(settingsPath);
      const isolatedHomeProfileUntouched = isolatedProfileCandidates.every(
        (candidate) => !fs.existsSync(candidate)
      );
      isolatedProfileEvidence = {
        settingsPath: path.relative(fixtureRoot, settingsPath).split(path.sep).join('/'),
        settingsExists,
        isolatedHomeProfileUntouched,
      };
      if (!settingsExists) {
        caseFailures.push('explicit fixture settings.v4.json is missing after the native run');
      }
      if (!isolatedHomeProfileUntouched) {
        caseFailures.push(
          'native run wrote profile data below isolated HOME instead of the fixture profile'
        );
      }
    }
    if (scenario.tabState) {
      persistedTabScrollEvidence = checkSavedTabState(
        fixtureRoot,
        scenario.tabState,
        scenario.tabIds,
        caseFailures
      );
    }
    const filesystemSymlinksChecked = new Set();
    for (const expected of scenario.filesystem ?? []) {
      const filePath = path.join(fixtureRoot, expected.path);
      const expectedSymlink = scenario.filesystemSymlinks?.find(
        (entry) => entry.path === expected.path
      );
      const fileEvidence = duplicateFilesystemEvidence
        ? {
            path: expected.path,
            expectedBytes:
              expected.contents !== undefined ? Buffer.byteLength(expected.contents) : null,
            expectedSha256:
              expected.contents !== undefined
                ? createHash('sha256').update(Buffer.from(expected.contents)).digest('hex')
                : (expected.sha256 ?? null),
            exists: false,
            actualBytes: null,
            actualSha256: null,
            regularFile: false,
            matches: false,
          }
        : null;
      try {
        const metadata = fs.lstatSync(filePath);
        if (expectedSymlink) {
          filesystemSymlinksChecked.add(expected.path);
          if (!metadata.isSymbolicLink()) {
            caseFailures.push(`${expected.path} is not a symbolic link`);
            if (fileEvidence) duplicateFilesystemEvidence.files.push(fileEvidence);
            continue;
          }
          if (
            expected.contents !== undefined ||
            expected.minimumBytes !== undefined ||
            expected.sha256 !== undefined
          ) {
            caseFailures.push(
              `${expected.path} is explicitly a symbolic link and cannot have regular-file byte expectations`
            );
            if (fileEvidence) duplicateFilesystemEvidence.files.push(fileEvidence);
            continue;
          }
          const actualTarget = fs.readlinkSync(filePath);
          const expectedTarget = expandFixtureSetting(expectedSymlink.target, fixtureRoot);
          const matches = actualTarget === expectedTarget;
          if (!matches) {
            caseFailures.push(
              `${expected.path} points to ${actualTarget}, expected ${expectedTarget}`
            );
          }
          if (fileEvidence) {
            fileEvidence.exists = true;
            fileEvidence.symlinkTarget = actualTarget;
            fileEvidence.matches = matches;
            duplicateFilesystemEvidence.files.push(fileEvidence);
          }
          continue;
        }
        if (!metadata.isFile() || metadata.isSymbolicLink()) {
          caseFailures.push(`${expected.path} is not a regular file`);
          if (fileEvidence) duplicateFilesystemEvidence.files.push(fileEvidence);
          continue;
        }
        const actual = fs.readFileSync(filePath);
        if (fileEvidence) {
          fileEvidence.exists = true;
          fileEvidence.regularFile = true;
          fileEvidence.actualBytes = actual.length;
          fileEvidence.actualSha256 = createHash('sha256').update(actual).digest('hex');
        }
        if (expected.contents !== undefined && !actual.equals(Buffer.from(expected.contents))) {
          caseFailures.push(`file bytes differ at ${expected.path}`);
        }
        if (expected.minimumBytes !== undefined && actual.length < expected.minimumBytes) {
          caseFailures.push(
            `${expected.path} has ${actual.length} bytes, expected at least ${expected.minimumBytes}`
          );
        }
        if (expected.sha256) {
          const actualHash = createHash('sha256').update(actual).digest('hex');
          if (actualHash !== expected.sha256) {
            caseFailures.push(`${expected.path} SHA-256 is ${actualHash}`);
          }
        }
        if (fileEvidence) {
          fileEvidence.matches =
            (fileEvidence.expectedBytes === null ||
              fileEvidence.expectedBytes === fileEvidence.actualBytes) &&
            (fileEvidence.expectedSha256 === null ||
              fileEvidence.expectedSha256 === fileEvidence.actualSha256) &&
            (expected.minimumBytes === undefined || actual.length >= expected.minimumBytes);
          duplicateFilesystemEvidence.files.push(fileEvidence);
        }
      } catch (error) {
        caseFailures.push(`could not verify ${expected.path}: ${error.message}`);
        if (fileEvidence) duplicateFilesystemEvidence.files.push(fileEvidence);
      }
    }
    for (const expected of scenario.filesystemSymlinks ?? []) {
      if (filesystemSymlinksChecked.has(expected.path)) continue;
      const filePath = path.join(fixtureRoot, expected.path);
      try {
        const stats = fs.lstatSync(filePath);
        if (!stats.isSymbolicLink()) {
          caseFailures.push(`${expected.path} is not a symbolic link`);
          continue;
        }
        const expectedTarget = expandFixtureSetting(expected.target, fixtureRoot);
        const actualTarget = fs.readlinkSync(filePath);
        if (actualTarget !== expectedTarget) {
          caseFailures.push(
            `${expected.path} points to ${actualTarget}, expected ${expectedTarget}`
          );
        }
      } catch (error) {
        caseFailures.push(`could not verify symlink ${expected.path}: ${error.message}`);
      }
    }
    for (const relativePath of scenario.filesystemAbsent ?? []) {
      let exists = false;
      try {
        fs.lstatSync(path.join(fixtureRoot, relativePath));
        exists = true;
      } catch (error) {
        if (error.code !== 'ENOENT') {
          caseFailures.push(`could not inspect absent path ${relativePath}: ${error.message}`);
        }
      }
      if (duplicateFilesystemEvidence) {
        duplicateFilesystemEvidence.absentPaths.push({
          path: relativePath,
          expectedAbsent: true,
          actualAbsent: !exists,
        });
      }
      if (exists) {
        caseFailures.push(`unexpected filesystem path ${relativePath}`);
      }
    }
    for (const expected of scenario.directoryEntriesEquals ?? []) {
      const directoryPath = path.resolve(fixtureRoot, expected.path);
      const relativeDirectory = path.relative(fixtureRoot, directoryPath);
      const directoryEvidence = duplicateFilesystemEvidence
        ? {
            path: expected.path,
            expectedEntries: [...expected.entries].sort(),
            actualEntries: null,
            matches: false,
          }
        : null;
      try {
        if (
          !relativeDirectory ||
          relativeDirectory === '..' ||
          relativeDirectory.startsWith(`..${path.sep}`) ||
          path.isAbsolute(relativeDirectory)
        ) {
          throw new Error('expected directory escapes the fixture root');
        }
        const metadata = fs.lstatSync(directoryPath);
        if (!metadata.isDirectory() || metadata.isSymbolicLink()) {
          throw new Error('path is not a real directory');
        }
        const actualEntries = fs.readdirSync(directoryPath).sort();
        const expectedEntries = [...expected.entries].sort();
        const matches = JSON.stringify(actualEntries) === JSON.stringify(expectedEntries);
        if (!matches) {
          caseFailures.push(
            `${expected.path} entries are ${JSON.stringify(actualEntries)}, expected ${JSON.stringify(expectedEntries)}`
          );
        }
        if (directoryEvidence) {
          directoryEvidence.actualEntries = actualEntries;
          directoryEvidence.matches = matches;
        }
      } catch (error) {
        caseFailures.push(
          `could not verify directory entries for ${expected.path}: ${error.message}`
        );
      }
      if (directoryEvidence) duplicateFilesystemEvidence.directories.push(directoryEvidence);
    }
    // Files whose exact bytes vary by machine (absolute paths, timestamps): the file must be a
    // regular file containing every listed substring.
    for (const expected of scenario.filesystemFilesInclude ?? []) {
      try {
        const filePath = path.join(fixtureRoot, expected.path);
        if (!fs.lstatSync(filePath).isFile()) {
          caseFailures.push(`${expected.path} is not a regular file`);
        } else {
          const contents = fs.readFileSync(filePath, 'utf8');
          for (const needle of expected.includes ?? []) {
            if (!contents.includes(needle)) {
              caseFailures.push(`${expected.path} does not contain ${JSON.stringify(needle)}`);
            }
          }
        }
      } catch (error) {
        caseFailures.push(`expected file ${expected.path}: ${error.message}`);
      }
    }
    for (const relativePath of scenario.filesystemPresent ?? []) {
      try {
        if (!fs.statSync(path.join(fixtureRoot, relativePath)).isDirectory()) {
          caseFailures.push(`${relativePath} is not a directory`);
        }
      } catch (error) {
        caseFailures.push(`expected filesystem directory ${relativePath}: ${error.message}`);
      }
    }
    if (scenario.recoveryJournal) {
      try {
        const journalPath = path.join(fixtureRoot, 'profile', 'transfer-recovery', 'journal.json');
        const records = JSON.parse(fs.readFileSync(journalPath, 'utf8')).records;
        const completed = records.find(
          (record) => record.id === scenario.recoveryJournal.completed
        );
        const unfinished = records.find(
          (record) => record.id === scenario.recoveryJournal.unfinished
        );
        if (completed?.status !== 'complete') {
          caseFailures.push(
            `recovery record ${scenario.recoveryJournal.completed} was not completed`
          );
        }
        if (unfinished?.status !== scenario.recoveryJournal.unfinishedStatus) {
          caseFailures.push(
            `recovery record ${scenario.recoveryJournal.unfinished} changed without review`
          );
        }
      } catch (error) {
        caseFailures.push(`could not verify recovery journal: ${error.message}`);
      }
    }
    if (
      scenario.selected &&
      JSON.stringify(
        items
          .filter((item) => (item.states ?? []).includes('selected'))
          .map((item) => item.key)
          .sort()
      ) !== JSON.stringify(scenario.selected)
    ) {
      caseFailures.push(`selection is not ${scenario.selected.join(', ')}`);
    }
    if (scenario.selectedKeysExactly) {
      const selectedKeys = collectStateNodes(json.accessibility, 'selected')
        .filter(
          (node) =>
            itemRoles.has(node.role) || node.role === 'option' || node.role === 'list-box-option'
        )
        .map((node) => node.key)
        .filter((key) => typeof key === 'string')
        .sort();
      const expected = [...scenario.selectedKeysExactly].sort();
      if (JSON.stringify(selectedKeys) !== JSON.stringify(expected)) {
        caseFailures.push(
          `selected item keys are ${JSON.stringify(selectedKeys)}, expected ${JSON.stringify(expected)}`
        );
      }
    }
    if (scenario.selectedKeysInElementsExactly) {
      const selectedKeys = (json.elements ?? [])
        .filter(
          (element) =>
            element.itemSelected === true &&
            (itemRoles.has(element.role) ||
              element.role === 'option' ||
              element.role === 'list-box-option')
        )
        .map((element) => element.key)
        .filter((key) => typeof key === 'string')
        .sort();
      const expected = [...scenario.selectedKeysInElementsExactly].sort();
      if (JSON.stringify(selectedKeys) !== JSON.stringify(expected)) {
        caseFailures.push(
          `selected element keys are ${JSON.stringify(selectedKeys)}, expected ${JSON.stringify(expected)}`
        );
      }
    }
    if (
      scenario.role &&
      !items.some((item) => item.key === scenario.present[0] && item.role === scenario.role)
    ) {
      caseFailures.push(`${scenario.present[0]} is not a ${scenario.role}`);
    }
    for (const [key, role] of Object.entries(scenario.roles ?? {})) {
      const node = json.accessibility && findKey(json.accessibility, key);
      if (node?.role !== role) {
        caseFailures.push(`${key} has role ${node?.role ?? 'none'}, expected ${role}`);
      }
    }
    const labelExpectations = Array.isArray(scenario.labelsInclude)
      ? scenario.labelsInclude
      : scenario.labelsInclude
        ? [scenario.labelsInclude]
        : [];
    const comparableLabel = scenario.normalizeNoBreakSpaces
      ? (value) => String(value ?? '').replace(/[\u00a0\u202f]/g, ' ')
      : (value) => String(value ?? '');
    for (const entry of labelExpectations) {
      const node = json.accessibility && findKey(json.accessibility, entry.key);
      for (const fragment of entry.includes) {
        if (!comparableLabel(node?.name).includes(comparableLabel(fragment))) {
          caseFailures.push(`${entry.key} label does not include ${fragment}`);
        }
      }
    }
    const archiveEntryNodes = collectA11yNodes(json.accessibility).filter((node) =>
      /^archive-entry-\d+$/.test(node.key ?? '')
    );
    for (const fragment of scenario.someArchiveEntryLabelsInclude ?? []) {
      if (!archiveEntryNodes.some((node) => String(node.name ?? '').includes(fragment))) {
        caseFailures.push(`no listed archive entry label includes ${fragment}`);
      }
    }
    for (const entry of scenario.labelsEqual ?? []) {
      const node = json.accessibility && findKey(json.accessibility, entry.key);
      if (comparableLabel(node?.name) !== comparableLabel(entry.equals)) {
        caseFailures.push(`${entry.key} label is not exactly ${entry.equals}`);
      }
    }
    for (const entry of scenario.renderedTextEqual ?? []) {
      const nodes = (json.elements ?? []).filter((node) => node.key === entry.key);
      if (nodes.length !== 1) {
        caseFailures.push(`${entry.key} rendered element count is ${nodes.length}, expected 1`);
        continue;
      }
      const renderedText = String(nodes[0].text ?? nodes[0].label ?? '');
      if (renderedText !== entry.equals) {
        caseFailures.push(
          `${entry.key} rendered text is ${JSON.stringify(renderedText)}, expected ${JSON.stringify(entry.equals)}`
        );
      }
    }
    for (const entry of scenario.labelsNotEqual ?? []) {
      const node = json.accessibility && findKey(json.accessibility, entry.key);
      if (String(node?.name ?? '') === entry.equals) {
        caseFailures.push(`${entry.key} unexpectedly retains ${entry.equals}`);
      }
    }
    for (const key of scenario.labelsNonEmpty ?? []) {
      const node = json.accessibility && findKey(json.accessibility, key);
      if (!String(node?.name ?? '').trim()) {
        caseFailures.push(`${key} has no accessible error/detail text`);
      }
    }
    for (const entry of scenario.valuesEqual ?? []) {
      const node = json.accessibility && findKey(json.accessibility, entry.key);
      if (node?.value !== entry.equals) {
        caseFailures.push(
          `${entry.key} value is ${JSON.stringify(node?.value)}, expected ${JSON.stringify(entry.equals)}`
        );
      }
    }
    if (scenario.addressValueEquals !== undefined) {
      const address =
        (json.accessibility && findKey(json.accessibility, 'browser-address')) ??
        (json.accessibility && findKey(json.accessibility, 'breadcrumb-bar'));
      if (address?.value !== scenario.addressValueEquals) {
        caseFailures.push(
          `address value is ${JSON.stringify(address?.value)}, expected ${JSON.stringify(scenario.addressValueEquals)}`
        );
      }
    }
    let restartArtifact;
    let restartCaptureArtifact;
    let restartScrollGeometryEvidence;
    let restartListColumnGeometryEvidence;
    let restartSettingsListColumnWidthEvidence;
    let restartThemeColorEvidence;
    let restartFolderIconPixelsEvidence;
    let restartFolderIconSettingsEvidence;
    let restartVisibleGeometryEvidence;
    let restartResultPathEvidence;
    let restartSearchHistoryEvidence;
    let restartSavedSearchEvidence;
    let restartGlobalIndexEvidence;
    let restartIndexCacheEvidence;
    let restartIndexerEvidence;
    let restartChecksumAuditEvidence;
    let restartPreflightArtifact;
    let restartPreflightIndexerEvidence;
    let restartFilePreferencesPixelEvidence;
    let restartWidgetOrderEvidence;
    if (scenario.restartScript) {
      const restartEnv = scenario.fixtureGitMissingExecutable
        ? isolatedGitEnvironment(fixture.env, fixtureRoot)
        : scenarioEnv;
      let indexBeforeRestart;
      if (
        scenario.restartPreflightGlobalIndexStable ||
        scenario.restartGlobalIndexRefreshAfterSearch
      ) {
        if (!scenario.globalIndexContract) {
          caseFailures.push('restart global index checks require a global index contract');
        } else {
          const before = checkGlobalIndexFixture(fixtureRoot, scenario.globalIndexContract);
          indexBeforeRestart = before.evidence;
          if (!before.ok) caseFailures.push(`pre-restart ${before.failure}`);
        }
      }
      if (scenario.restartPreflightScript) {
        const preflightTreePath = path.join(
          outDir,
          `browser-${scenario.name}-restart-preflight.json`
        );
        const preflightScriptPath = scenario.restartPreflightScript.startsWith('fixture:')
          ? path.join(
              fixtureRoot,
              'scripts',
              scenario.restartPreflightScript.slice('fixture:'.length)
            )
          : path.join(interactionScriptDir, scenario.restartPreflightScript);
        const preflightArgs = [
          '--scene',
          'browser-fixture',
          '--script',
          preflightScriptPath,
          '--realtime',
          '--at',
          'mark:done+0.1',
          '--tree',
          preflightTreePath,
          '--iyeris-fixture-root',
          fixtureRoot,
        ];
        const preflightRun = runBuiltApp(
          preflightArgs,
          restartEnv,
          scenario.timeoutMs ?? runTimeoutMs
        );
        const preflightError = describeRunFailure(
          preflightRun,
          `browser ${scenario.name} restart status preflight`
        );
        if (preflightError) {
          caseFailures.push(preflightError);
        } else {
          try {
            const preflightJson = JSON.parse(fs.readFileSync(preflightTreePath, 'utf8'));
            normalizeFixturePaths(preflightJson, fixtureRoot);
            fs.writeFileSync(preflightTreePath, `${JSON.stringify(preflightJson, null, 2)}\n`);
            restartPreflightArtifact = preflightTreePath;
            for (const key of scenario.restartPreflightRequiredKeys ?? []) {
              if (!findKey(preflightJson.accessibility, key)) {
                caseFailures.push(`restart status preflight missing ${key}`);
              }
            }
            if (scenario.restartPreflightIndexerContract) {
              const result = checkIndexerContract(
                preflightJson.accessibility,
                scenario.restartPreflightIndexerContract,
                `browser ${scenario.name} restart status preflight`
              );
              restartPreflightIndexerEvidence = result.evidence;
              caseFailures.push(...result.failures);
            }
            if (scenario.restartPreflightGlobalIndexStable && scenario.globalIndexContract) {
              const afterPreflight = checkGlobalIndexFixture(
                fixtureRoot,
                scenario.globalIndexContract
              );
              const stable = Boolean(
                afterPreflight.ok &&
                indexBeforeRestart?.sha256 === afterPreflight.evidence?.sha256 &&
                indexBeforeRestart?.lastIndexTime === afterPreflight.evidence?.lastIndexTime
              );
              restartGlobalIndexEvidence = {
                beforeRestart: indexBeforeRestart ?? null,
                afterStatusOnlyLaunch: afterPreflight.evidence,
                persistedBeforeSearch: stable,
              };
              if (!afterPreflight.ok) {
                caseFailures.push(`restart status preflight ${afterPreflight.failure}`);
              } else if (!stable) {
                caseFailures.push(
                  'restart status-only launch changed the persisted index before a search was submitted'
                );
              }
            }
          } catch (error) {
            caseFailures.push(`restart status preflight tree is unreadable: ${error.message}`);
          }
        }
      }
      const restartTreePath = path.join(outDir, `browser-${scenario.name}-restart.json`);
      const restartPngPath = path.join(outDir, `browser-${scenario.name}-restart.png`);
      const restartScriptPath = expandScriptFixtureRoot(
        scenario.restartScript.startsWith('fixture:')
          ? path.join(fixtureRoot, 'scripts', scenario.restartScript.slice('fixture:'.length))
          : path.join(interactionScriptDir, scenario.restartScript),
        fixtureRoot
      );
      const restartArgs = [
        '--scene',
        'browser-fixture',
        '--script',
        restartScriptPath,
        '--realtime',
        '--at',
        'mark:done+0.1',
        '--tree',
        restartTreePath,
      ];
      if (scenario.name.startsWith('browser-tour-')) {
        restartArgs.push('--iyeris-fixture-tour');
      }
      if (scenario.restartCaptureAtSize) {
        fs.rmSync(restartPngPath, { force: true });
        restartArgs.push('--size', scenario.restartCaptureAtSize, '--snap', restartPngPath);
      } else if (scenario.restartSize) {
        restartArgs.push('--size', scenario.restartSize);
      }
      restartArgs.push('--iyeris-fixture-root', fixtureRoot);
      const restartRun = runBuiltApp(restartArgs, restartEnv, scenario.timeoutMs ?? runTimeoutMs);
      for (const [source, output] of [
        ['restart application stdout', restartRun.stdout],
        ['restart application stderr', restartRun.stderr],
      ]) {
        if (sensitiveValues.some((value) => String(output ?? '').includes(value))) {
          sensitiveLeakSources.push(source);
        }
      }
      if (sensitiveValues.length > 0 && fs.existsSync(restartTreePath)) {
        const rawRestartTree = fs.readFileSync(restartTreePath, 'utf8');
        if (sensitiveValues.some((value) => rawRestartTree.includes(value))) {
          sensitiveLeakSources.push('restart captured tree');
        }
        fs.writeFileSync(restartTreePath, redactSensitiveValues(rawRestartTree, sensitiveValues));
      }
      const restartChecksumAuditFailures = [];
      if (scenario.restartChecksumAudit) {
        restartChecksumAuditEvidence = checkChecksumAudit(
          restartRun,
          scenario.restartChecksumAudit,
          `browser ${scenario.name} restart`,
          restartChecksumAuditFailures
        );
        caseFailures.push(...restartChecksumAuditFailures);
      }
      const restartError = redactSensitiveValues(
        describeRunFailure(restartRun, `browser ${scenario.name} restart run`),
        sensitiveValues
      );
      if (restartError) {
        caseFailures.push(restartError);
      } else {
        try {
          const rawRestartTree = fs.readFileSync(restartTreePath, 'utf8');
          if (sensitiveValues.some((value) => rawRestartTree.includes(value))) {
            sensitiveLeakSources.push('restart captured tree');
            caseFailures.push('a synthetic archive credential appeared in a restart tree');
          }
          const restartJson = JSON.parse(redactSensitiveValues(rawRestartTree, sensitiveValues));
          normalizeFixturePaths(restartJson, fixtureRoot);
          fs.writeFileSync(restartTreePath, `${JSON.stringify(restartJson, null, 2)}\n`);
          restartArtifact = restartTreePath;
          if (scenario.restartWidgetOrder) {
            const actualOrder = dashboardWidgetOrder(restartJson.accessibility);
            restartWidgetOrderEvidence = {
              expected: scenario.restartWidgetOrder,
              actual: actualOrder,
            };
            if (JSON.stringify(actualOrder) !== JSON.stringify(scenario.restartWidgetOrder)) {
              caseFailures.push(`restart dashboard widget order is ${JSON.stringify(actualOrder)}`);
            }
          }
          if (scenario.restartCaptureAtSize) {
            restartCaptureArtifact = restartPngPath;
            const problem = pngProblem(restartPngPath);
            if (problem) caseFailures.push(`restart ${problem}`);
            if (restartJson.viewport?.join('x') !== scenario.restartCaptureAtSize) {
              caseFailures.push('restart screenshot tree has an unexpected viewport size');
            }
            if (scenario.restartThemeColorPixels) {
              restartThemeColorEvidence = checkThemeColorPixels(
                restartJson,
                restartPngPath,
                scenario.restartThemeColorPixels
              );
              caseFailures.push(...restartThemeColorEvidence.failures);
            }
            if (scenario.restartFolderIconPixels) {
              restartFolderIconPixelsEvidence = checkFolderIconPixels(
                restartJson,
                restartPngPath,
                scenario.restartFolderIconPixels,
                outDir
              );
              caseFailures.push(...restartFolderIconPixelsEvidence.failures);
            }
            if (scenario.restartFilePreferencesPixels) {
              restartFilePreferencesPixelEvidence = checkFilePreferencesPixels(
                restartJson,
                restartPngPath,
                scenario.restartFilePreferencesPixels,
                outDir
              );
              caseFailures.push(...restartFilePreferencesPixelEvidence.failures);
            }
          }
          const restartAddress =
            findKey(restartJson.accessibility, 'browser-address') ??
            findKey(restartJson.accessibility, 'breadcrumb-bar');
          if (
            scenario.restartAddressValueEquals !== undefined &&
            restartAddress?.value !== scenario.restartAddressValueEquals
          ) {
            caseFailures.push(
              `restart address is ${JSON.stringify(restartAddress?.value)}, expected ${JSON.stringify(scenario.restartAddressValueEquals)}`
            );
          }
          for (const key of scenario.restartRequiredKeys ?? []) {
            if (!findKey(restartJson.accessibility, key)) {
              caseFailures.push(`restart missing ${key}`);
            }
          }
          checkKeysInOrder(
            restartJson.accessibility,
            scenario.restartKeysInOrder,
            'restart Sidebar/Home',
            caseFailures
          );
          if (scenario.restartIndexerContract) {
            const result = checkIndexerContract(
              restartJson.accessibility,
              scenario.restartIndexerContract,
              `browser ${scenario.name} restart`
            );
            restartIndexerEvidence = result.evidence;
            caseFailures.push(...result.failures);
          }
          if (scenario.restartListColumnGeometry) {
            restartListColumnGeometryEvidence = checkListColumnGeometry(
              restartJson.accessibility,
              scenario.restartListColumnGeometry,
              `browser ${scenario.name} restart`,
              caseFailures
            );
          }
          if (scenario.restartActiveTabKey) {
            const activeTab = findKey(restartJson.accessibility, scenario.restartActiveTabKey);
            if (!(activeTab?.states ?? []).includes('selected')) {
              caseFailures.push(`restart ${scenario.restartActiveTabKey} is not the active tab`);
            }
          }
          restartScrollGeometryEvidence = checkNativeScrollGeometry(
            restartJson.accessibility,
            {
              scrollOffsetAtLeast: scenario.restartScrollOffsetAtLeast,
              scrollOffsetAtMost: scenario.restartScrollOffsetAtMost,
              scrollAtMaximum: scenario.restartScrollAtMaximum,
            },
            `browser ${scenario.name} restart`,
            caseFailures
          );
          checkContainedBounds(
            restartJson.accessibility,
            scenario.restartBoundsWithin,
            caseFailures
          );
          restartLayoutPlacement = checkLayoutPlacement(
            restartJson.accessibility,
            scenario.restartLayoutPlacement,
            caseFailures
          );
          if (scenario.restartTabState) {
            restartSavedTabState = checkSavedTabState(
              fixtureRoot,
              scenario.restartTabState,
              scenario.tabIds,
              caseFailures
            );
          }
          for (const key of scenario.restartSelectedKeys ?? []) {
            if (!findKey(restartJson.accessibility, key)?.states?.includes('selected')) {
              caseFailures.push(`restart ${key} is not selected`);
            }
          }
          restartVisibleGeometryEvidence = checkVisibleBounds(
            restartJson.accessibility,
            scenario.restartVisibleWithin,
            `browser ${scenario.name} restart`,
            caseFailures
          );
          for (const key of scenario.restartAbsentKeys ?? []) {
            if (findKey(restartJson.accessibility, key)) {
              caseFailures.push(`restart unexpectedly has ${key}`);
            }
          }
          for (const key of scenario.restartCheckedKeys ?? []) {
            const node = findKey(restartJson.accessibility, key);
            if (!(node?.states ?? []).includes('checked')) {
              caseFailures.push(`restart ${key} is not checked`);
            }
          }
          for (const key of scenario.restartUncheckedKeys ?? []) {
            const node = findKey(restartJson.accessibility, key);
            if (!node || (node.states ?? []).includes('checked')) {
              caseFailures.push(`restart ${key} is checked or missing`);
            }
          }
          for (const entry of scenario.restartLabelsEqual ?? []) {
            const node = findKey(restartJson.accessibility, entry.key);
            if (node?.name !== entry.equals) {
              caseFailures.push(
                `restart ${entry.key} label is ${JSON.stringify(node?.name)}, expected ${JSON.stringify(entry.equals)}`
              );
            }
          }
          for (const entry of scenario.restartLabelsInclude ?? []) {
            const node = findKey(restartJson.accessibility, entry.key);
            for (const fragment of entry.includes) {
              if (!String(node?.name ?? '').includes(fragment)) {
                caseFailures.push(`restart ${entry.key} label omits ${JSON.stringify(fragment)}`);
              }
            }
          }
          for (const key of scenario.restartDisabledKeys ?? []) {
            const node = findKey(restartJson.accessibility, key);
            if (!(node?.states ?? []).includes('disabled')) {
              caseFailures.push(`restart ${key} is not disabled`);
            }
          }
          for (const entry of scenario.restartValuesEqual ?? []) {
            const node = findKey(restartJson.accessibility, entry.key);
            if (node?.value !== entry.equals) {
              caseFailures.push(
                `restart ${entry.key} value is ${JSON.stringify(node?.value)}, expected ${JSON.stringify(entry.equals)}`
              );
            }
          }
          if (scenario.restartSettingsValues) {
            caseFailures.push(
              ...compareSavedSettings(
                fixtureRoot,
                'settings.v4.json',
                scenario.restartSettingsValues
              ).map((difference) => `restart saved setting ${difference}`)
            );
          }
          if (scenario.restartFolderIconSettingsExpected) {
            try {
              restartFolderIconSettingsEvidence = compareFolderIconSettings(
                fixtureRoot,
                scenario.restartFolderIconSettingsExpected
              );
              caseFailures.push(...restartFolderIconSettingsEvidence.failures);
            } catch (error) {
              const failure = `could not verify restart folder icon settings: ${error.message}`;
              restartFolderIconSettingsEvidence = { ok: false, failures: [failure] };
              caseFailures.push(failure);
            }
          }
          if (scenario.restartSettingsListColumnWidthsMatchGeometry) {
            restartSettingsListColumnWidthEvidence = checkSavedListColumnWidthsMatchGeometry(
              fixtureRoot,
              scenario.restartSettingsListColumnWidthsMatchGeometry,
              restartJson.accessibility,
              `browser ${scenario.name} restart`,
              caseFailures
            );
          }
          if (scenario.restartGlobalIndexContract) {
            const result = checkGlobalIndexFixture(
              fixtureRoot,
              scenario.restartGlobalIndexContract
            );
            restartIndexCacheEvidence = result.evidence;
            if (!result.ok) caseFailures.push(`restart ${result.failure}`);
          }
          if (scenario.restartGlobalIndexRefreshAfterSearch && scenario.globalIndexContract) {
            const after = checkGlobalIndexFixture(fixtureRoot, scenario.globalIndexContract);
            const refreshed = Boolean(
              after.ok &&
              indexBeforeRestart?.sha256 !== after.evidence?.sha256 &&
              Number.isFinite(indexBeforeRestart?.lastIndexTime) &&
              Number.isFinite(after.evidence?.lastIndexTime) &&
              after.evidence.lastIndexTime > indexBeforeRestart.lastIndexTime
            );
            restartGlobalIndexEvidence = {
              ...(restartGlobalIndexEvidence ?? {}),
              afterFirstSearch: after.evidence,
              refreshedAfterSearch: refreshed,
            };
            if (!after.ok) {
              caseFailures.push(`post-restart ${after.failure}`);
            } else if (!refreshed) {
              caseFailures.push(
                'first post-restart search did not refresh the persisted index cache and timestamp'
              );
            }
          }
          if (scenario.restartSearchResultPaths) {
            const result = checkSearchResultPathContract(
              restartJson.accessibility,
              scenario.restartSearchResultPaths,
              `browser ${scenario.name} restart`
            );
            restartResultPathEvidence = result.evidence;
            caseFailures.push(...result.failures);
          }
          if (scenario.restartSearchHistoryContract) {
            const result = checkSearchHistoryContract(
              restartJson.accessibility,
              scenario.restartSearchHistoryContract,
              `browser ${scenario.name} restart`
            );
            restartSearchHistoryEvidence = result.evidence;
            caseFailures.push(...result.failures);
          }
          if (scenario.restartSavedSearchesContract) {
            const result = checkSavedSearchesContract(
              fixtureRoot,
              scenario.restartSavedSearchesContract,
              `browser ${scenario.name} restart`
            );
            restartSavedSearchEvidence = result.evidence;
            caseFailures.push(...result.failures);
          }
          if (scenario.restartHomeSettingsValues) {
            caseFailures.push(
              ...compareSavedSettings(
                fixtureRoot,
                'home-settings.v4.json',
                scenario.restartHomeSettingsValues
              ).map((difference) => `restart saved Home setting ${difference}`)
            );
          }
        } catch (error) {
          caseFailures.push(`restart tree or Home settings are unreadable: ${error.message}`);
        }
      }
    }
    for (const entry of scenario.labelsExclude ?? []) {
      const node = json.accessibility && findKey(json.accessibility, entry.key);
      for (const fragment of entry.excludes) {
        if (String(node?.name ?? '').includes(fragment)) {
          caseFailures.push(`${entry.key} label unexpectedly includes ${fragment}`);
        }
      }
    }
    for (const entry of scenario.labelLengthAtMost ?? []) {
      const node = json.accessibility && findKey(json.accessibility, entry.key);
      if (String(node?.name ?? '').length > entry.max) {
        caseFailures.push(`${entry.key} label exceeds ${entry.max} characters`);
      }
    }
    if (duplicateFilesystemEvidencePath && duplicateFilesystemEvidence) {
      try {
        duplicateFilesystemEvidence.schema = 1;
        duplicateFilesystemEvidence.scenario = scenario.name;
        duplicateFilesystemEvidence.fixtureRoot = '<fixture-root>';
        fs.writeFileSync(
          duplicateFilesystemEvidencePath,
          `${JSON.stringify(duplicateFilesystemEvidence, null, 2)}\n`
        );
      } catch (error) {
        caseFailures.push(`could not write filesystem evidence artifact: ${error.message}`);
      }
    }
    if (sensitiveValues.length > 0) {
      try {
        const fixtureSecretPaths = findFixtureSecretPaths(fixtureRoot, sensitiveValues);
        sensitiveLeakSources.push(
          ...fixtureSecretPaths.map((filePath) => `fixture file ${filePath}`)
        );
      } catch {
        caseFailures.push(
          'could not inspect fixture files for synthetic archive credential leakage'
        );
      }
      if (
        sensitiveLeakSources.length > 0 &&
        !caseFailures.some((failure) => failure.includes('synthetic archive credential'))
      ) {
        caseFailures.push(
          'a synthetic archive credential appeared in runtime output or a fixture file'
        );
      }
    }
    let sevenZipMethodEvidence;
    if (scenario.sevenZipMethodCheck) {
      const methodCheck = inspectSevenZipMethod(fixtureRoot, scenario.sevenZipMethodCheck);
      sevenZipMethodEvidence = methodCheck.evidence;
      if (methodCheck.failure) caseFailures.push(methodCheck.failure);
    }
    if (caseFailures.length) failures.push(`browser ${scenario.name}: ${caseFailures.join('; ')}`);
    report.cases.push({
      name: scenario.name,
      ok: caseFailures.length === 0,
      failures: caseFailures,
      keys: keys.sort(),
      ...(sensitiveValues.length > 0
        ? {
            secretLeakChecks: {
              checkedValues: sensitiveValues.length,
              leaks: sensitiveLeakSources,
            },
          }
        : {}),
      ...(sevenZipMethodEvidence ? { sevenZipMethod: sevenZipMethodEvidence } : {}),
      ...(scenario.urlRequestsExpected
        ? { expectedUrlRequests: scenario.urlRequestsExpected, urlRequests }
        : {}),
      ...(markdownEvidence ? { markdown: markdownEvidence } : {}),
      ...(archivePreviewEvidence ? { archivePreview: archivePreviewEvidence } : {}),
      ...(archiveProgressBarrierCheck?.evidence
        ? { archiveProgressBarrier: archiveProgressBarrierCheck.evidence }
        : {}),
      ...(imageRenderingEvidence ? { imageRendering: imageRenderingEvidence } : {}),
      ...(themeColorEvidence ? { themeColorPixels: themeColorEvidence } : {}),
      ...(settingsWriteFailureEvidence
        ? { settingsWriteFailure: settingsWriteFailureEvidence }
        : {}),
      ...(folderIconPixelsEvidence ? { folderIconPixels: folderIconPixelsEvidence } : {}),
      ...(filePreferencesPixelEvidence
        ? { filePreferencesPixels: filePreferencesPixelEvidence }
        : {}),
      ...(folderIconSettingsEvidence ? { folderIconSettings: folderIconSettingsEvidence } : {}),
      ...(pdfTextGeometryEvidence ? { pdfTextGeometry: pdfTextGeometryEvidence } : {}),
      ...(pdfTextSelectionEvidence ? { pdfTextSelection: pdfTextSelectionEvidence } : {}),
      ...(toolbarIconEvidence ? { toolbarIcons: toolbarIconEvidence } : {}),
      ...(syntaxColorEvidence ? { syntaxColorRendering: syntaxColorEvidence } : {}),
      ...(zoomScaleEvidence ? { zoomScale: zoomScaleEvidence } : {}),
      ...(zoomPixelGeometryEvidence ? { zoomPixelGeometry: zoomPixelGeometryEvidence } : {}),
      ...(zoomRasterEvidence ? { zoomRaster: zoomRasterEvidence } : {}),
      ...(zoomScrollEvidence ? { zoomScroll: zoomScrollEvidence } : {}),
      ...(nativeScrollGeometryEvidence?.length
        ? { nativeScrollGeometry: nativeScrollGeometryEvidence }
        : {}),
      ...(listColumnGeometryEvidence ? { listColumnGeometry: listColumnGeometryEvidence } : {}),
      ...(renderedElementGeometryEvidence
        ? { renderedElementGeometry: renderedElementGeometryEvidence }
        : {}),
      ...(centeredBoundsEvidence.length ? { centeredBounds: centeredBoundsEvidence } : {}),
      ...(visibleGeometryEvidence?.length ? { visibleGeometry: visibleGeometryEvidence } : {}),
      ...(pointCoveredEvidence ? { pointCoveredBy: pointCoveredEvidence } : {}),
      ...(layoutPlacement ? { layoutPlacement } : {}),
      ...(restartLayoutPlacement ? { restartLayoutPlacement } : {}),
      ...(restartSavedTabState ? { restartSavedTabState } : {}),
      ...(persistedTabScrollEvidence ? { persistedTabScroll: persistedTabScrollEvidence } : {}),
      ...(isolatedProfileEvidence ? { isolatedProfile: isolatedProfileEvidence } : {}),
      ...(profileConsistencyEvidence ? { profileConsistency: profileConsistencyEvidence } : {}),
      ...(legacyProfileEvidence ? { legacyProfile: legacyProfileEvidence } : {}),
      ...(settingsProfileBytesEvidence
        ? { settingsProfileBytes: settingsProfileBytesEvidence }
        : {}),
      ...(globalIndexUnchangedEvidence
        ? { globalIndexUnchanged: globalIndexUnchangedEvidence }
        : {}),
      ...(legacyHomeProfileEvidence ? { legacyHomeProfile: legacyHomeProfileEvidence } : {}),
      ...(settingsListColumnWidthEvidence
        ? { settingsListColumnWidths: settingsListColumnWidthEvidence }
        : {}),
      ...(resultPathEvidence ? { searchResultPaths: resultPathEvidence } : {}),
      ...(searchHistoryEvidence ? { searchHistory: searchHistoryEvidence } : {}),
      ...(savedSearchEvidence ? { savedSearches: savedSearchEvidence } : {}),
      ...(scenario.captureAtSize ? { viewport: scenario.captureAtSize, artifact: pngPath } : {}),
      ...(runeDragTracePath
        ? { runeTraceArtifact: runeDragTracePath, runeTrace: runeTraceCheck?.evidence ?? null }
        : {}),
      ...(widgetOrderEvidence ? { widgetOrder: widgetOrderEvidence } : {}),
      ...(restartWidgetOrderEvidence ? { restartWidgetOrder: restartWidgetOrderEvidence } : {}),
      ...(restartCaptureArtifact
        ? { restartViewport: scenario.restartCaptureAtSize, restartCapture: restartCaptureArtifact }
        : {}),
      ...(restartThemeColorEvidence ? { restartThemeColorPixels: restartThemeColorEvidence } : {}),
      ...(restartFolderIconPixelsEvidence
        ? { restartFolderIconPixels: restartFolderIconPixelsEvidence }
        : {}),
      ...(restartFilePreferencesPixelEvidence
        ? { restartFilePreferencesPixels: restartFilePreferencesPixelEvidence }
        : {}),
      ...(restartFolderIconSettingsEvidence
        ? { restartFolderIconSettings: restartFolderIconSettingsEvidence }
        : {}),
      ...(restartScrollGeometryEvidence?.length
        ? { restartNativeScrollGeometry: restartScrollGeometryEvidence }
        : {}),
      ...(restartListColumnGeometryEvidence
        ? { restartListColumnGeometry: restartListColumnGeometryEvidence }
        : {}),
      ...(restartSettingsListColumnWidthEvidence
        ? { restartSettingsColumnWidths: restartSettingsListColumnWidthEvidence }
        : {}),
      ...(restartVisibleGeometryEvidence?.length
        ? { restartVisibleGeometry: restartVisibleGeometryEvidence }
        : {}),
      ...(restartResultPathEvidence ? { restartSearchResultPaths: restartResultPathEvidence } : {}),
      ...(restartGlobalIndexEvidence ? { restartGlobalIndex: restartGlobalIndexEvidence } : {}),
      ...(restartIndexerEvidence ? { restartIndexer: restartIndexerEvidence } : {}),
      ...(restartIndexCacheEvidence ? { restartIndexCache: restartIndexCacheEvidence } : {}),
      ...(restartPreflightArtifact
        ? { restartPreflightArtifact, restartPreflightIndexer: restartPreflightIndexerEvidence }
        : {}),
      ...(restartSearchHistoryEvidence
        ? { restartSearchHistory: restartSearchHistoryEvidence }
        : {}),
      ...(restartSavedSearchEvidence ? { restartSavedSearches: restartSavedSearchEvidence } : {}),
      ...(desktopMenuEvidencePath ? { desktopMenuEvidence: desktopMenuEvidencePath } : {}),
      ...(watcherAuditPath
        ? { fixtureAudit: watcherAuditPath, fixtureAuditResult: fixtureAudit }
        : {}),
      ...(duplicateFilesystemEvidencePath
        ? { treeArtifact: treePath, filesystemEvidence: duplicateFilesystemEvidencePath }
        : {}),
      ...(inboundClipboardPreflightEvidence
        ? { inboundClipboardPreflight: inboundClipboardPreflightEvidence }
        : {}),
      ...(duplicateStaleMutationEvidence ? { staleMutation: duplicateStaleMutationEvidence } : {}),
      ...(checksumInvalidationEvidence ? { checksumMutation: checksumInvalidationEvidence } : {}),
      ...(gitStatusPreflightEvidence ? { gitStatusPreflight: gitStatusPreflightEvidence } : {}),
      ...(gitStatusFinal?.evidence ? { gitStatus: gitStatusFinal.evidence } : {}),
      ...(gitStatusMutationEvidence ? { gitStatusMutation: gitStatusMutationEvidence } : {}),
      ...(operationQueueEvidence ? { operationQueue: operationQueueEvidence } : {}),
      ...(recoveryTransferEvidence ? { recoveryTransfer: recoveryTransferEvidence } : {}),
      ...(queueSourceMutationEvidence
        ? {
            queueSourceMutation: queueSourceMutationEvidence,
            queueSourceMutationArtifact: queueSourceMutationEvidencePath,
          }
        : {}),
      ...(globalIndexEvidence ? { globalIndex: globalIndexEvidence } : {}),
      ...(globalIndexPreconditionEvidence
        ? { globalIndexPrecondition: globalIndexPreconditionEvidence }
        : {}),
      ...(indexerContractEvidence ? { indexer: indexerContractEvidence } : {}),
      ...(checksumAuditEvidence ? { checksumAudit: checksumAuditEvidence } : {}),
      ...(restartChecksumAuditEvidence
        ? { restartChecksumAudit: restartChecksumAuditEvidence }
        : {}),
      ...(indexerFixtureMarkers.length ? { indexerFixtureMarkers } : {}),
      ...(indexerPreflightArtifact
        ? {
            indexerPreflight: {
              artifact: indexerPreflightArtifact,
              keys: indexerPreflightKeys ?? [],
              ...(indexerPreflightIndexerEvidence
                ? { indexer: indexerPreflightIndexerEvidence }
                : {}),
              ...(indexerPreflightVisibleEvidence
                ? { visible: indexerPreflightVisibleEvidence }
                : {}),
              ...(indexerPreflightCacheEvidence ? { cache: indexerPreflightCacheEvidence } : {}),
            },
          }
        : {}),
      ...(indexerPreflightFailures.length ? { indexerPreflightFailures } : {}),
      ...(restartArtifact ? { restartArtifact } : {}),
    });
  }

  function runCompactToolbarCase(name, width, fixtureRoot, scriptName, snap, check) {
    const treePath = path.join(outDir, `browser-${name}.json`);
    const pngPath = path.join(outDir, `browser-${name}.png`);
    fs.rmSync(treePath, { force: true });
    if (snap) fs.rmSync(pngPath, { force: true });
    const args = [
      '--scene',
      'browser-fixture',
      '--script',
      path.join(interactionScriptDir, scriptName),
      '--realtime',
      '--at',
      'mark:done+0.1',
      '--size',
      `${width}x550`,
    ];
    if (snap) args.push('--snap', pngPath);
    args.push('--tree', treePath, '--iyeris-fixture-root', fixtureRoot);
    const run = runBuiltApp(args, fixtureEnvironment(fixtureRoot).env);
    const caseFailures = [];
    const error = describeRunFailure(run, `browser ${name} run`);
    if (error) {
      caseFailures.push(error);
    } else {
      if (snap) {
        const problem = pngProblem(pngPath);
        if (problem) caseFailures.push(problem);
      }
      try {
        const json = JSON.parse(fs.readFileSync(treePath, 'utf8'));
        normalizeFixturePaths(json, fixtureRoot);
        fs.writeFileSync(treePath, `${JSON.stringify(json, null, 2)}\n`);
        caseFailures.push(...check(json));
      } catch (error) {
        caseFailures.push(`tree JSON is unreadable: ${error.message}`);
      }
    }
    if (caseFailures.length) {
      failures.push(`browser ${name}: ${caseFailures.join('; ')}`);
    }
    report.cases.push({
      name,
      ok: caseFailures.length === 0,
      width,
      height: 550,
      artifact: path.basename(snap ? pngPath : treePath),
      failures: caseFailures,
    });
  }

  const compactFixtureRoots = new Map();
  for (const width of compactWidths) {
    const caseName = `compact-toolbar-${width}`;
    const fixtureRoot = prepareBrowserFixture(failures, fixtureRunRoot, caseName);
    if (!fixtureRoot) {
      report.cases.push({ name: caseName, ok: false, width, height: 550 });
      continue;
    }
    compactFixtureRoots.set(width, fixtureRoot);
    runCompactToolbarCase(caseName, width, fixtureRoot, 'compact-toolbar-open.json', true, (tree) =>
      checkCompactToolbar(tree, width, 550)
    );
  }
  const compactFixture = compactFixtureRoots.get(640);
  if (!scopedRun && compactFixture) {
    runCompactToolbarCase(
      'compact-toolbar-theme',
      640,
      compactFixture,
      'compact-toolbar-theme.json',
      false,
      checkCompactToolbarAction
    );
    runCompactToolbarCase(
      'compact-toolbar-dismiss',
      640,
      compactFixture,
      'compact-toolbar-dismiss.json',
      false,
      checkCompactToolbarDismissal
    );
  } else if (!scopedRun) {
    report.cases.push({ name: 'compact-toolbar-theme', ok: false, width: 640, height: 550 });
    report.cases.push({ name: 'compact-toolbar-dismiss', ok: false, width: 640, height: 550 });
  }

  if (!scopedRun) {
    const appearanceFailures = checkShellAppearance(
      initial,
      appearanceGridTree,
      appearanceInvalidBookmarkTree
    );
    if (appearanceFailures.length) {
      failures.push(`browser shell appearance: ${appearanceFailures.join('; ')}`);
    }
    report.cases.push({
      name: 'shell-appearance',
      ok: appearanceFailures.length === 0,
      failures: appearanceFailures,
    });
  }
  report.ok = report.cases.every((entry) => entry.ok) && profileUntouched;
  const zoomCases = report.cases.filter((entry) => entry.name.startsWith('browser-zoom-'));
  if (zoomCases.length > 0) {
    const zoomScripts = browserZoomCases.map((scenario) => scenario.script);
    const sources = [
      path.join(root, 'scripts/check-app-headless.mjs'),
      path.join(interactionScriptDir, 'browser-zoom-cases.mjs'),
      ...new Set(zoomScripts.map((script) => path.join(interactionScriptDir, script))),
    ];
    const sourceHashes = Object.fromEntries(
      sources
        .filter((source) => fs.existsSync(source))
        .map((source) => [
          path.basename(source),
          createHash('sha256').update(fs.readFileSync(source)).digest('hex'),
        ])
    );
    const proofPath = path.join(
      outDir,
      preFeatureRedRun ? 'browser-zoom-proof-prefeature.json' : 'browser-zoom-proof.json'
    );
    fs.writeFileSync(
      proofPath,
      `${JSON.stringify(
        {
          schema: 1,
          phase: preFeatureRedRun ? 'prefeature-red' : 'integrated',
          runeRevision: readRuneRev(),
          appBinary: path.relative(root, appBinaryPath),
          appBinarySha256: createHash('sha256')
            .update(fs.readFileSync(appBinaryPath))
            .digest('hex'),
          sourceHashes,
          profileUntouched,
          ok: zoomCases.every((entry) => entry.ok) && profileUntouched,
          cases: zoomCases,
        },
        null,
        2
      )}\n`
    );
  }
  return report;
}

// Applies one input script from the `list` scene and reads the selection and view from the
// tree taken after it. Every interaction is reported, even when its run fails.
function runInteraction(interaction, failures) {
  const scriptPath = path.join(interactionScriptDir, interaction.script);
  const treePath = path.join(outDir, `interaction-${interaction.name}.json`);
  const interactionFailures = [];
  const report = (message) => interactionFailures.push(`${interaction.name}: ${message}`);
  fs.rmSync(treePath, { force: true });

  let scriptOk = false;
  try {
    JSON.parse(fs.readFileSync(scriptPath, 'utf8'));
    scriptOk = true;
  } catch (error) {
    report(`script file is missing or not JSON: ${error.message}`);
  }

  let treeRead = false;
  let items = [];
  let buttons = [];
  if (scriptOk) {
    const runError = describeRunFailure(
      runApp([
        '--scene',
        'list',
        '--script',
        scriptPath,
        '--tree',
        treePath,
        '--at',
        'mark:end+0.5',
      ]),
      `${interaction.name} run`
    );
    if (runError) {
      report(runError);
    } else {
      try {
        const json = JSON.parse(fs.readFileSync(treePath, 'utf8'));
        if (json.accessibility) {
          treeRead = true;
          items = collectItems(json.accessibility);
          buttons = collectButtons(json.accessibility);
        } else {
          report('tree JSON has no accessibility root');
        }
      } catch (error) {
        report(`tree JSON is unreadable: ${error.message}`);
      }
    }
  }

  const selected = items
    .filter((item) => (item.states ?? []).includes('selected'))
    .map((item) => item.key)
    .sort();
  const checked = buttons
    .filter((button) => (button.states ?? []).includes('checked') && button.key in viewButtons)
    .map((button) => viewButtons[button.key]);
  const view = checked.length === 1 ? checked[0] : null;

  if (treeRead) {
    if (JSON.stringify(selected) !== JSON.stringify(interaction.selected)) {
      report(
        `selected ${JSON.stringify(selected)}, expected ${JSON.stringify(interaction.selected)}`
      );
    }
    if (view !== interaction.view) {
      report(`view is ${view ?? 'none'}, expected ${interaction.view}`);
    }
    const itemRole = viewItemRoles[interaction.view];
    const mounted = items.filter((item) => item.role === itemRole).length;
    if (mounted < 2) {
      report(`the ${interaction.view} view mounts ${mounted} item(s); expected at least two`);
    }
    const stale = items.filter((item) => item.role !== itemRole).length;
    if (stale > 0) report(`${stale} item(s) of the previous view are still mounted`);
    if (items.length >= maxMountedItems) {
      report(`mounts ${items.length} rows or tiles; the limit is fewer than ${maxMountedItems}`);
    }
  }

  failures.push(...interactionFailures);
  return {
    name: interaction.name,
    ok: interactionFailures.length === 0,
    selected: treeRead ? selected : [],
    view: treeRead ? view : null,
  };
}

function failedScene(scene) {
  return {
    name: scene.name,
    ok: false,
    mounted: 0,
    selected: [],
    firstKey: null,
    lastKey: null,
    pngOk: false,
  };
}

function runPermissionEditFixtureSuite(browserFixture, failures, buildError) {
  const permissionFilter = requestedScenarioFilter?.startsWith('browser-permission-edit') ?? false;
  const unrelatedScopedRun =
    onlyHomeRun ||
    onlyBatchRenameRun ||
    onlyColumnViewRun ||
    onlyShortcutEditorRun ||
    onlyDualPaneRun ||
    onlyDeleteRun ||
    onlyFileMenuRun ||
    onlyDesktopMenuRun;
  const shouldRun =
    !unrelatedScopedRun && (!onlyScenarioRun || permissionFilter || onlyShellRegressionsRun);
  if (!shouldRun) return;

  const selectedCases = permissionEditCases.filter(
    (scenario) => !permissionFilter || scenario.name.startsWith(requestedScenarioFilter)
  );
  const applicableCases = selectedCases.filter(
    (scenario) => (scenario.platform === 'windows') === (process.platform === 'win32')
  );
  if (applicableCases.length === 0) {
    const reason =
      process.platform === 'win32'
        ? 'no Windows permission cases matched this filter'
        : 'Windows attribute cases require a Windows host; no applicable permission case was run';
    browserFixture.permissionEditPlan = [
      { filter: requestedScenarioFilter ?? null, status: 'not-run', reason },
    ];
    if (selectedCases.length === 0 || permissionFilter) {
      failures.push(`browser permission edit fixtures: ${reason}`);
      browserFixture.ok = false;
    }
    return;
  }
  if (buildError || !appBinaryPath) {
    const reason = buildError ?? 'app binary was not built';
    for (const scenario of applicableCases) {
      browserFixture.cases.push({
        name: scenario.name,
        ok: false,
        status: 'failed',
        failures: [reason],
      });
      failures.push(`browser ${scenario.name}: ${reason}`);
    }
    browserFixture.ok = false;
    return;
  }

  const runnerPath = path.join(
    root,
    'crates',
    'iyeris-app',
    'scripts',
    'run-permission-edit-fixture.mjs'
  );
  const evidencePath = path.join(outDir, 'browser-permission-edit-artifact.json');
  const runner = spawnSync(
    process.execPath,
    [
      runnerPath,
      appBinaryPath,
      outDir,
      permissionFilter ? requestedScenarioFilter : '',
      preFeatureRedRun ? 'prefeature-red' : 'integrated',
    ],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout: 10 * 60 * 1000,
      maxBuffer: 16 * 1024 * 1024,
      env: process.env,
    }
  );
  if (runner.stdout) process.stdout.write(runner.stdout);
  if (runner.stderr) process.stderr.write(runner.stderr);
  browserFixture.permissionEditArtifact = path
    .relative(outDir, evidencePath)
    .split(path.sep)
    .join('/');

  let artifact = null;
  try {
    artifact = JSON.parse(fs.readFileSync(evidencePath, 'utf8'));
  } catch (error) {
    failures.push(
      `browser permission edit fixtures: report is missing or invalid: ${error.message}`
    );
  }
  const reportedCases = new Map(
    (artifact?.cases ?? []).map((scenario) => [scenario.name, scenario])
  );
  for (const scenario of applicableCases) {
    const result = reportedCases.get(scenario.name);
    if (!result) {
      const reason =
        runner.error?.message ?? `runner emitted exit code ${runner.status} without case evidence`;
      browserFixture.cases.push({
        name: scenario.name,
        ok: false,
        status: 'failed',
        failures: [reason],
      });
      failures.push(`browser ${scenario.name}: ${reason}`);
      continue;
    }
    const failed = result.status === 'failed' || result.ok === false;
    browserFixture.cases.push({
      name: result.name,
      ok: !failed,
      ...(result.skipped ? { skipped: true, status: 'skipped' } : { status: result.status }),
      ...(result.treeArtifact ? { artifact: result.treeArtifact } : {}),
      ...(result.screenshot?.artifact ? { screenshot: result.screenshot.artifact } : {}),
      failures: result.failures ?? [],
    });
    if (failed) {
      failures.push(
        `browser ${result.name}: ${(result.failures ?? []).join('; ') || 'permission fixture failed'}`
      );
    }
  }
  if (runner.error) failures.push(`browser permission edit fixtures: ${runner.error.message}`);
  if (runner.status !== 0 && !selectedCases.some((scenario) => reportedCases.has(scenario.name))) {
    failures.push(
      `browser permission edit fixtures: runner exited with ${runner.status ?? runner.signal}`
    );
  }
  browserFixture.ok = browserFixture.cases.every((scenario) => scenario.ok);
}

function main() {
  const scopedRun = onlyHomeRun || onlyShellRegressionsRun || onlyScenarioRun;
  const failures = [];
  const modifierFixtureCheck = spawnSync(
    process.execPath,
    [path.join(root, 'scripts', 'check-preview-follow-selection-fixtures.mjs')],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout: helperTimeoutMs,
      maxBuffer: maxOutputBytes,
      env: process.env,
    }
  );
  if (modifierFixtureCheck.stdout) process.stdout.write(modifierFixtureCheck.stdout);
  if (modifierFixtureCheck.stderr) process.stderr.write(modifierFixtureCheck.stderr);
  const modifierFixtureError = describeRunFailure(
    modifierFixtureCheck,
    'Preview follow-selection modifier fixture generation'
  );
  if (modifierFixtureError) failures.push(modifierFixtureError);
  fs.mkdirSync(outDir, { recursive: true });
  let rev = null;
  try {
    rev = readRuneRev();
  } catch (error) {
    failures.push(error.message);
  }

  let buildError;
  if (appBinaryArgument) {
    appBinaryPath = path.resolve(appBinaryArgument.slice('--app-binary='.length));
    buildError = fs.existsSync(appBinaryPath)
      ? null
      : `prebuilt app binary does not exist: ${appBinaryPath}`;
  } else {
    const buildRun = runCargo(
      ['build', '--locked', '--message-format=json', '-p', 'iyeris-app'],
      buildTimeoutMs
    );
    buildError = describeRunFailure(buildRun, 'cargo build');
    if (!buildError) {
      appBinaryPath = executableFromCargoBuild(buildRun);
      if (!appBinaryPath) buildError = 'cargo build did not report the iyeris-app executable path';
    }
  }
  if (buildError) failures.push(buildError);

  let backendUnavailableReason = null;
  let backendPreflight = { status: buildError ? 'not-run' : 'unconfirmed', exitCode: null };
  if (!buildError) {
    const preflightTree = path.join(outDir, 'backend-preflight.json');
    fs.rmSync(preflightTree, { force: true });
    const preflight = runBuiltApp(['--tree', preflightTree, '--scene', 'list']);
    const diagnostic = `${preflight.stderr ?? ''}\n${preflight.stdout ?? ''}`.match(
      metalBackendUnavailablePattern
    )?.[0];
    fs.rmSync(preflightTree, { force: true });
    backendPreflight = {
      status: diagnostic ? 'unavailable' : preflight.status === 0 ? 'available' : 'unconfirmed',
      exitCode: preflight.status ?? null,
      ...(diagnostic ? { diagnostic } : {}),
    };
    if (diagnostic) {
      backendUnavailableReason = diagnostic;
      failures.push(`native backend unavailable: ${diagnostic}`);
    }
  }

  const elevatedHelper = backendUnavailableReason
    ? { ok: false, status: 'not-run', reason: backendUnavailableReason }
    : runElevatedHelper(Boolean(buildError), failures);

  const sceneEntries = backendUnavailableReason
    ? (scopedRun ? [] : scenes).map((scene) => ({
        name: scene.name,
        ok: false,
        skipped: true,
        status: 'not-run',
        reason: backendUnavailableReason,
      }))
    : (scopedRun ? [] : scenes).map((scene) => {
        if (buildError) return failedScene(scene);
        try {
          return runScene(scene, failures);
        } catch (error) {
          failures.push(`${scene.name}: ${error.message}`);
          return failedScene(scene);
        }
      });

  const interactionEntries = backendUnavailableReason
    ? (scopedRun ? [] : interactions).map((interaction) => ({
        name: interaction.name,
        ok: false,
        skipped: true,
        status: 'not-run',
        reason: backendUnavailableReason,
      }))
    : (scopedRun ? [] : interactions).map((interaction) => {
        if (buildError) {
          return { name: interaction.name, ok: false, selected: [], view: null };
        }
        try {
          return runInteraction(interaction, failures);
        } catch (error) {
          failures.push(`${interaction.name}: ${error.message}`);
          return { name: interaction.name, ok: false, selected: [], view: null };
        }
      });

  const browserFixture = runBrowserFixture(
    Boolean(buildError),
    failures,
    onlyHomeRun,
    onlyShellRegressionsRun,
    requestedScenarioFilter,
    backendUnavailableReason
  );
  if (!backendUnavailableReason) {
    runPermissionEditFixtureSuite(browserFixture, failures, buildError);
  }

  const unexecutedScenarios = backendUnavailableReason
    ? [
        ...sceneEntries.map((scenario) => ({
          id: `scene:${scenario.name}`,
          status: 'not-run',
          reason: backendUnavailableReason,
        })),
        ...interactionEntries.map((scenario) => ({
          id: `interaction:${scenario.name}`,
          status: 'not-run',
          reason: backendUnavailableReason,
        })),
        ...browserFixture.cases.map((scenario) => ({
          id: `browser:${scenario.name}`,
          status: 'not-run',
          reason: backendUnavailableReason,
        })),
      ]
    : [];

  // The artifact is written before the exit code, so a failing run still leaves evidence.
  fs.mkdirSync(path.dirname(artifactPath), { recursive: true });
  const artifact = {
    schema: 1,
    platform: process.platform,
    status: backendUnavailableReason ? 'backend-unavailable' : 'completed',
    backend: backendPreflight,
    phase: preFeatureRedRun ? 'prefeature-red' : 'integrated',
    appBinary: appBinaryPath,
    appBinarySha256:
      appBinaryPath && fs.existsSync(appBinaryPath)
        ? createHash('sha256').update(fs.readFileSync(appBinaryPath)).digest('hex')
        : null,
    runMode: onlyHomeRun
      ? 'home-only'
      : onlyShellRegressionsRun
        ? 'shell-regressions-only'
        : onlyDualPaneRun
          ? 'dual-pane-only'
          : onlyDeleteRun
            ? 'delete-only'
            : onlyFileMenuRun
              ? 'file-menu-only'
              : onlyScenarioRun
                ? `scenario:${requestedScenarioFilter}`
                : 'full',
    rev,
    failureModes: [...FAILURE_MODES, ...folderIconFailureModes, ...filePreferencesFailureModes],
    fixtureGeneration: {
      previewFollowSelectionPrimaryModifiers: {
        ok: modifierFixtureError === null,
        status: modifierFixtureCheck.status,
      },
    },
    elevatedHelper,
    scenes: sceneEntries,
    interactions: interactionEntries,
    browserFixture,
    unexecutedScenarios,
    failures: [...failures],
  };
  let artifactJson = `${JSON.stringify(artifact, null, 2)}\n`;
  const leakedArtifactValues = [...sensitiveFixtureValues].filter((value) =>
    artifactJson.includes(value)
  );
  if (leakedArtifactValues.length > 0) {
    const leakFailure =
      'the app headless evidence artifact contained a synthetic archive credential; the artifact was redacted';
    failures.push(leakFailure);
    browserFixture.ok = false;
    browserFixture.cases.push({
      name: 'browser-archive-secret-evidence',
      ok: false,
      failures: [leakFailure],
    });
    artifact.browserFixture = browserFixture;
    artifactJson = `${redactSensitiveValues(JSON.stringify(artifact, null, 2), leakedArtifactValues)}\n`;
  }
  artifact.failures = [...failures];
  artifact.status = backendUnavailableReason
    ? 'backend-unavailable'
    : failures.length > 0
      ? 'failed'
      : 'passed';
  artifactJson = `${JSON.stringify(artifact, null, 2)}\n`;
  if (leakedArtifactValues.length > 0) {
    artifactJson = `${redactSensitiveValues(artifactJson, leakedArtifactValues)}\n`;
  }
  fs.writeFileSync(artifactPath, artifactJson);

  if (failures.length > 0) {
    console.error('App headless check failed:');
    for (const failure of failures) console.error(`- ${failure}`);
    return 1;
  }
  console.log(
    `App headless check passed (${sceneEntries.length} scenes, ${interactionEntries.length} interactions, ${browserFixture.cases.length} browser fixture cases).`
  );
  return 0;
}

if (shouldRun) process.exitCode = main();
