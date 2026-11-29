// 1–2. Trash prompts only when enabled and preserves bytes; button/Escape cancellation keeps bytes and restores focus.
// 3–4. Preference-off skips Trash prompts only; permanent delete always confirms, deletes selection, and skips Trash.
// 5–6. Empty selection is a byte-exact no-op; multi-item Trash preserves bytes and reports injected partial failures.
// 7–8. Decline preserves failed bytes; Retry targets failures; delete follows active pane, keeps other-pane selection.
// 9–10. Delete key/context/palette share the Trash flow; deleting a symlink preserves the exact target bytes.
// 11–12. Rune exposes accessible actions, prompts, results, retry and focus; fallback rejects replaced paths.
// 13–14. Retry rejects replaced paths; 800x500 and 1200x800 dialogs keep Cancel and Confirm visible and usable.
// 15–16. Trash palette keeps canonical ID `delete`; a missing or repeated marker fails before any fixture mutation.
// 17–18. Reject symlinks/escapes; atomically replace only target before confirm/retry input.

const documents = 'isolated-home/Documents';
const downloads = 'isolated-home/Downloads';
const privateTrash = '.iyeris-fixture-trash';
const readmeBytes = 'visible fixture file\n';
const downloadBytes = 'download fixture file\n';
const restrictedBytes = 'fixture permission target bytes\n';
const replacementBytes = 'replacement bytes after delete consent was shown\n';

function base(name, script, fixtureName = 'delete-standard') {
  return {
    name: `browser-delete-${name}`,
    fixtureName,
    script: `browser-delete-${script}.json`,
    fixtureDelete: true,
    settingsBeforeRun: { confirmFileOperations: true },
    settingsValues: { confirmFileOperations: true },
  };
}

function trashDialog() {
  return {
    roles: {
      'delete-dialog': 'dialog',
      'delete-dialog-title': 'heading',
      'delete-dialog-message': 'status',
      'delete-confirm': 'button',
      'delete-cancel': 'button',
    },
    requiredKeys: [
      'delete-dialog',
      'delete-dialog-title',
      'delete-dialog-message',
      'delete-confirm',
      'delete-cancel',
    ],
    focusedKey: 'delete-cancel',
  };
}

function trashContents(files) {
  return files.map(({ name, contents, sha256 }) => ({
    path: `${privateTrash}/${name}`,
    contents,
    ...(sha256 ? { sha256 } : {}),
  }));
}

function paneSettings(activePane) {
  return {
    dualPaneEnabled: true,
    activePane,
    dualPanePath: '<fixture-root>/isolated-home/Downloads',
    startupPath: '<fixture-root>/isolated-home/Documents',
    confirmFileOperations: true,
  };
}

function permanentDialogGeometry(captureAtSize) {
  const sizeSlug = captureAtSize.replace('x', '-');
  return {
    ...base(`permanent-dialog-${sizeSlug}`, 'permanent-shortcut'),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    captureAtSize,
    ...trashDialog(),
    labelsEqual: [{ key: 'delete-dialog-title', equals: 'Permanent Delete' }],
    labelsInclude: [
      { key: 'delete-dialog-message', includes: ['Permanently delete', 'cannot be undone'] },
    ],
    boundsWithin: [
      {
        key: 'delete-cancel',
        container: 'delete-dialog-actions',
        fullyContained: true,
        minWidth: 80,
        minHeight: 36,
      },
      {
        key: 'delete-confirm',
        container: 'delete-dialog-actions',
        fullyContained: true,
        minWidth: 120,
        minHeight: 36,
      },
    ],
    filesystem: [{ path: `${documents}/readme.txt`, contents: readmeBytes }],
    filesystemAbsent: [`${privateTrash}/readme.txt`],
  };
}

export default [
  {
    ...base('trash-confirm-open', 'confirm-open'),
    ...trashDialog(),
    labelsInclude: [
      { key: 'delete-dialog', includes: ['Move to Trash'] },
      { key: 'delete-dialog-message', includes: ['Trash?'] },
    ],
    filesystem: [{ path: `${documents}/readme.txt`, contents: readmeBytes }],
    filesystemAbsent: [`${privateTrash}/readme.txt`],
  },
  {
    ...base('trash-accept', 'accept'),
    requiredKeys: ['delete-outcomes', 'delete-outcome-summary', 'delete-outcome-0'],
    roles: { 'delete-outcomes': 'region', 'delete-outcome-summary': 'status' },
    statusKey: 'delete-outcome-summary',
    statusIncludes: '1 succeeded, 0 failed',
    labelsInclude: [{ key: 'delete-outcome-0', includes: ['readme.txt', 'Moved to Trash'] }],
    filesystem: trashContents([
      {
        name: 'readme.txt',
        contents: readmeBytes,
        sha256: 'd309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d',
      },
    ]),
    filesystemAbsent: [`${documents}/readme.txt`],
  },
  {
    ...base('trash-cancel-button', 'cancel-button'),
    absentKeys: ['delete-dialog', 'delete-confirm', 'delete-cancel'],
    focusedKey: 'entry-readme.txt',
    present: ['entry-readme.txt'],
    filesystem: [{ path: `${documents}/readme.txt`, contents: readmeBytes }],
    filesystemAbsent: [`${privateTrash}/readme.txt`],
  },
  {
    ...base('trash-cancel-escape', 'cancel-escape'),
    absentKeys: ['delete-dialog', 'delete-confirm', 'delete-cancel'],
    focusedKey: 'entry-readme.txt',
    present: ['entry-readme.txt'],
    filesystem: [{ path: `${documents}/readme.txt`, contents: readmeBytes }],
    filesystemAbsent: [`${privateTrash}/readme.txt`],
  },
  {
    ...base('trash-confirmation-preference-off', 'immediate'),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    absentKeys: ['delete-dialog', 'delete-confirm', 'delete-cancel'],
    requiredKeys: ['delete-outcomes', 'delete-outcome-summary'],
    roles: { 'delete-outcomes': 'region', 'delete-outcome-summary': 'status' },
    statusKey: 'delete-outcome-summary',
    statusIncludes: '1 succeeded, 0 failed',
    filesystem: trashContents([{ name: 'readme.txt', contents: readmeBytes }]),
    filesystemAbsent: [`${documents}/readme.txt`],
  },
  {
    ...base('permanent-shortcut-confirms', 'permanent-shortcut'),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    ...trashDialog(),
    labelsEqual: [{ key: 'delete-dialog-title', equals: 'Permanent Delete' }],
    labelsInclude: [
      { key: 'delete-dialog-message', includes: ['Permanently delete', 'cannot be undone'] },
    ],
    filesystem: [{ path: `${documents}/readme.txt`, contents: readmeBytes }],
    filesystemAbsent: [`${privateTrash}/readme.txt`],
  },
  {
    ...base('permanent-shortcut-accepts', 'permanent-accept'),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    requiredKeys: ['delete-outcomes', 'delete-outcome-summary', 'delete-outcome-0'],
    roles: { 'delete-outcomes': 'region', 'delete-outcome-summary': 'status' },
    statusKey: 'delete-outcome-summary',
    statusIncludes: '1 succeeded, 0 failed',
    labelsInclude: [{ key: 'delete-outcome-0', includes: ['readme.txt', 'Permanently deleted'] }],
    filesystem: [{ path: `${documents}/Project/nested.txt`, contents: 'nested fixture file\n' }],
    filesystemAbsent: [`${documents}/readme.txt`, `${privateTrash}/readme.txt`],
  },
  permanentDialogGeometry('800x500'),
  permanentDialogGeometry('1200x800'),
  {
    ...base('empty-selection-noop', 'noop'),
    disabledKeys: ['file-trash-selection'],
    absentKeys: ['delete-dialog', 'delete-outcomes'],
    snapshotDirectory: documents,
    filesystemAbsent: [`${privateTrash}/readme.txt`],
  },
  {
    ...base('multi-item-accept', 'multi-accept', 'delete-multi'),
    requiredKeys: ['delete-outcomes', 'delete-outcome-summary'],
    roles: { 'delete-outcomes': 'region', 'delete-outcome-summary': 'status' },
    statusKey: 'delete-outcome-summary',
    statusIncludes: '2 succeeded, 0 failed',
    labelsInclude: [
      { key: 'delete-outcome-0', includes: ['Project', 'Moved to Trash'] },
      { key: 'delete-outcome-1', includes: ['readme.txt', 'Moved to Trash'] },
    ],
    filesystem: [
      ...trashContents([{ name: 'readme.txt', contents: readmeBytes }]),
      {
        path: `${privateTrash}/Project/nested.txt`,
        contents: 'nested fixture file\n',
        sha256: '72921e0b503149782dec0b8404a69cb2f8b3904b15c34f86e25c5a14ec190171',
      },
    ],
    filesystemAbsent: [`${documents}/readme.txt`, `${documents}/Project`],
  },
  {
    ...base('partial-fallback-confirm-open', 'partial-open', 'delete-partial'),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    fixtureDeletePermission: `${documents}/restricted.txt`,
    ...trashDialog(),
    labelsEqual: [{ key: 'delete-dialog-title', equals: 'Elevated Permissions Required' }],
    labelsInclude: [{ key: 'delete-dialog-message', includes: ['administrator privileges'] }],
    filesystem: [{ path: `${documents}/restricted.txt`, contents: restrictedBytes }],
    filesystemAbsent: [`${documents}/readme.txt`, `${privateTrash}/readme.txt`],
  },
  {
    ...base('partial-fallback-decline', 'partial-decline', 'delete-partial'),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    fixtureDeletePermission: `${documents}/restricted.txt`,
    absentKeys: ['delete-dialog', 'delete-confirm', 'delete-cancel'],
    requiredKeys: [
      'delete-outcomes',
      'delete-outcome-summary',
      'delete-outcome-0',
      'delete-outcome-1',
      'delete-retry-failed',
    ],
    roles: {
      'delete-outcomes': 'region',
      'delete-outcome-summary': 'alert',
      'delete-retry-failed': 'button',
    },
    statusKey: 'delete-outcome-summary',
    statusIncludes: '1 succeeded, 1 failed',
    labelsInclude: [
      { key: 'delete-outcome-0', includes: ['readme.txt', 'Permanently deleted'] },
      { key: 'delete-outcome-1', includes: ['restricted.txt', 'Failed'] },
    ],
    filesystem: [{ path: `${documents}/restricted.txt`, contents: restrictedBytes }],
    filesystemAbsent: [`${documents}/readme.txt`, `${privateTrash}/readme.txt`],
  },
  {
    ...base('partial-retry-failed-consent', 'partial-retry', 'delete-partial'),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    fixtureDeletePermission: `${documents}/restricted.txt`,
    requiredKeys: [
      'delete-outcomes',
      'delete-outcome-summary',
      'delete-outcome-0',
      'delete-outcome-1',
    ],
    roles: { 'delete-outcomes': 'region', 'delete-outcome-summary': 'status' },
    statusKey: 'delete-outcome-summary',
    statusIncludes: '2 succeeded, 0 failed',
    labelsInclude: [
      { key: 'delete-outcome-0', includes: ['readme.txt', 'Permanently deleted'] },
      { key: 'delete-outcome-1', includes: ['restricted.txt', 'Permanently deleted'] },
    ],
    filesystemAbsent: [
      `${documents}/readme.txt`,
      `${documents}/restricted.txt`,
      `${privateTrash}/readme.txt`,
      `${privateTrash}/restricted.txt`,
    ],
  },
  {
    ...base(
      'fallback-replacement-before-confirm',
      'replace-before-fallback-confirm',
      'delete-partial'
    ),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    fixtureDeletePermission: `${documents}/restricted.txt`,
    fixtureDeleteMutation: {
      marker: 'delete-fallback-ready',
      path: `${documents}/restricted.txt`,
      contents: replacementBytes,
    },
    absentKeys: ['delete-dialog', 'delete-confirm', 'delete-cancel', 'delete-retry-failed'],
    requiredKeys: [
      'delete-outcomes',
      'delete-outcome-summary',
      'delete-outcome-0',
      'delete-outcome-1',
    ],
    roles: { 'delete-outcomes': 'region', 'delete-outcome-summary': 'alert' },
    statusKey: 'delete-outcome-summary',
    statusIncludes: '1 succeeded, 1 failed',
    labelsInclude: [
      { key: 'delete-outcome-0', includes: ['readme.txt', 'Permanently deleted'] },
      {
        key: 'delete-outcome-1',
        includes: [
          'restricted.txt',
          'Item changed since the delete was requested; select it again',
        ],
      },
    ],
    filesystem: [{ path: `${documents}/restricted.txt`, contents: replacementBytes }],
    filesystemAbsent: [
      `${documents}/readme.txt`,
      `${privateTrash}/readme.txt`,
      `${privateTrash}/restricted.txt`,
    ],
  },
  {
    ...base('retry-replacement-before-retry', 'replace-before-retry', 'delete-partial'),
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    fixtureDeletePermission: `${documents}/restricted.txt`,
    fixtureDeleteMutation: {
      marker: 'delete-retry-ready',
      path: `${documents}/restricted.txt`,
      contents: replacementBytes,
    },
    absentKeys: ['delete-dialog', 'delete-confirm', 'delete-cancel', 'delete-retry-failed'],
    requiredKeys: [
      'delete-outcomes',
      'delete-outcome-summary',
      'delete-outcome-0',
      'delete-outcome-1',
    ],
    roles: { 'delete-outcomes': 'region', 'delete-outcome-summary': 'alert' },
    statusKey: 'delete-outcome-summary',
    statusIncludes: '1 succeeded, 1 failed',
    labelsInclude: [
      { key: 'delete-outcome-0', includes: ['readme.txt', 'Permanently deleted'] },
      {
        key: 'delete-outcome-1',
        includes: [
          'restricted.txt',
          'Item changed since the delete was requested; select it again',
        ],
      },
    ],
    filesystem: [{ path: `${documents}/restricted.txt`, contents: replacementBytes }],
    filesystemAbsent: [
      `${documents}/readme.txt`,
      `${privateTrash}/readme.txt`,
      `${privateTrash}/restricted.txt`,
    ],
  },
  {
    ...base('left-pane-selection', 'pane-left', 'delete-panes'),
    settingsBeforeRun: paneSettings('left'),
    settingsValues: { confirmFileOperations: true, dualPaneEnabled: true, activePane: 'left' },
    filesystem: [
      ...trashContents([{ name: 'readme.txt', contents: readmeBytes }]),
      { path: `${downloads}/download.txt`, contents: downloadBytes },
    ],
    filesystemAbsent: [`${documents}/readme.txt`, `${privateTrash}/download.txt`],
  },
  {
    ...base('right-pane-selection', 'pane-right', 'delete-panes'),
    settingsBeforeRun: paneSettings('right'),
    settingsValues: { confirmFileOperations: true, dualPaneEnabled: true, activePane: 'right' },
    filesystem: [
      ...trashContents([{ name: 'download.txt', contents: downloadBytes }]),
      { path: `${documents}/readme.txt`, contents: readmeBytes },
    ],
    filesystemAbsent: [`${downloads}/download.txt`, `${privateTrash}/readme.txt`],
  },
  {
    ...base('keyboard-delete', 'keyboard'),
    requiredKeys: ['delete-outcomes', 'delete-outcome-0'],
    roles: { 'delete-outcomes': 'region' },
    filesystem: trashContents([{ name: 'readme.txt', contents: readmeBytes }]),
    filesystemAbsent: [`${documents}/readme.txt`],
  },
  {
    ...base('context-menu-delete', 'context-menu'),
    requiredKeys: ['delete-outcomes', 'delete-outcome-0'],
    roles: { 'delete-outcomes': 'region' },
    filesystem: trashContents([{ name: 'readme.txt', contents: readmeBytes }]),
    filesystemAbsent: [`${documents}/readme.txt`],
  },
  {
    ...base('command-palette-delete', 'command-palette'),
    requiredKeys: ['delete-outcomes', 'delete-outcome-0'],
    roles: { 'delete-outcomes': 'region' },
    filesystem: trashContents([{ name: 'readme.txt', contents: readmeBytes }]),
    filesystemAbsent: [`${documents}/readme.txt`],
  },
  {
    ...base('symlink-target-preserved', 'symlink', 'delete-symlink'),
    requiresMac: true,
    requiredKeys: ['delete-outcomes', 'delete-outcome-0'],
    roles: { 'delete-outcomes': 'region' },
    filesystem: [
      { path: `${privateTrash}/delete-link.txt` },
      { path: `${documents}/delete-target.txt`, contents: 'symlink target exact bytes\n' },
    ],
    filesystemAbsent: [`${documents}/delete-link.txt`],
    filesystemSymlinks: [
      {
        path: `${privateTrash}/delete-link.txt`,
        target: '<fixture-root>/isolated-home/Documents/delete-target.txt',
      },
    ],
  },
];
