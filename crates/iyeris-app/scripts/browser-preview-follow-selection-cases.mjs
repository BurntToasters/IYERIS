// Preview follow-selection failure inventory, written before app changes:
// 1. Selecting another regular file closes the pane or leaves the old file's content visible.
// 2. Folder, zero-selection, or multi-selection leaves stale file content visible.
// 3. Toggling Preview with no selection fails to open the empty pane, or toggling twice breaks visibility.
// 4. Right-pane, grid, or Column View selection does not update Preview from the active pane.
// 5. A late completion or old watcher refresh replaces the content for the current selection.
// 6. Re-selecting the same file starts duplicate reads, or a hidden pane performs preview work.
// 7. Opening and closing independent Quick Look changes or loses ordinary Preview state.
// 8. Preview operations mutate a source file or touch paths outside the isolated fixture.
// 9. A right-pane Preview in another directory misses an external write, or a stale watcher
//    event refreshes a different target after pane/path changes.

const documents = 'isolated-home/Documents';
const followupContents = 'second preview fixture\n';

export const previewFollowSelectionFailureModes = [
  'Selecting another regular file closes Preview or leaves the earlier file content visible.',
  'Folder, no-selection, and multi-selection states retain stale Preview content.',
  'The normal Preview toggle cannot open an empty pane or fails to hide and restore the pane.',
  'Right-pane, grid, or Column View selection fails to update Preview from the active pane.',
  'A late read or watcher refresh replaces content for a newer selection or tab.',
  'Re-selecting the same file performs duplicate preview work, or a hidden pane starts reads.',
  'Opening or closing independent Quick Look hides or changes ordinary Preview content.',
  'Preview changes source bytes or reads outside the isolated fixture.',
  'A right-pane Preview in another private folder misses an external write or a stale watcher event refreshes the wrong target.',
];

const quickLookHint = { key: 'preview-empty-shortcut', equals: 'Press Space for quick look' };

const isolatedFiles = [
  { path: `${documents}/readme.txt`, contents: 'visible fixture file\n' },
  { path: `${documents}/followup.txt`, contents: followupContents },
];

export default [
  {
    name: 'browser-preview-follow-selection-list',
    fixtureName: 'preview-follow-selection-list',
    script: 'fixture:browser-preview-follow-selection-list.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-content', 'preview-close'],
    selectedKeysExactly: ['entry-followup.txt'],
    absentKeys: ['preview-empty-shortcut'],
    labelsInclude: [{ key: 'preview-content', includes: ['second preview fixture'] }],
    labelsExclude: [{ key: 'preview-content', excludes: ['visible fixture file'] }],
    snapshotDirectory: documents,
    filesystem: isolatedFiles,
  },
  {
    name: 'browser-preview-follow-selection-folder',
    fixtureName: 'preview-follow-selection-folder',
    script: 'fixture:browser-preview-follow-selection-folder.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-empty-selection'],
    absentKeys: ['preview-content'],
    selectedKeysExactly: ['entry-Project'],
    labelsEqual: [{ key: 'preview-empty-selection', equals: 'Select a file to preview.' }, quickLookHint],
    snapshotDirectory: documents,
    filesystem: isolatedFiles,
  },
  {
    name: 'browser-preview-follow-selection-multiple',
    fixtureName: 'preview-follow-selection-multiple',
    script: 'fixture:browser-preview-follow-selection-multiple.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-empty-selection'],
    absentKeys: ['preview-content'],
    labelsEqual: [quickLookHint],
    selectedKeysExactly: ['entry-readme.txt', 'entry-followup.txt'],
    snapshotDirectory: documents,
    filesystem: isolatedFiles,
  },
  {
    name: 'browser-preview-toggle-empty',
    fixtureName: 'preview-toggle-empty',
    script: 'fixture:browser-preview-toggle-empty.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-empty-selection'],
    absentKeys: ['preview-content'],
    labelsEqual: [quickLookHint],
    selectedKeysExactly: [],
    settingsValues: { startupPath: documents },
    snapshotDirectory: documents,
    filesystem: [{ path: `${documents}/readme.txt`, contents: 'visible fixture file\n' }],
  },
  {
    name: 'browser-preview-follow-selection-keyboard',
    fixtureName: 'preview-follow-selection-keyboard',
    script: 'fixture:browser-preview-follow-selection-keyboard.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-content'],
    selectedKeysExactly: ['entry-readme.txt'],
    labelsInclude: [{ key: 'preview-content', includes: ['visible fixture file'] }],
    labelsEqual: [{ key: 'preview-info-name', equals: 'Name: readme.txt' }],
    labelsExclude: [{ key: 'preview-content', excludes: ['second preview fixture'] }],
    snapshotDirectory: documents,
    filesystem: isolatedFiles,
  },
  {
    name: 'browser-preview-follow-selection-right-pane',
    fixtureName: 'preview-follow-selection-right-pane',
    script: 'fixture:browser-preview-follow-selection-right-pane.json',
    settingsBeforeRun: {
      dualPaneEnabled: true,
      activePane: 'left',
      dualPanePath: '<fixture-root>/isolated-home/Downloads',
    },
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-content', 'dual-pane-right-entry-download.txt'],
    selectedKeysExactly: ['dual-pane-right-entry-download.txt'],
    settingsValues: { activePane: 'right' },
    labelsEqual: [{ key: 'preview-info-name', equals: 'Name: download.txt' }],
    labelsInclude: [{ key: 'preview-content', includes: ['download fixture file'] }],
    labelsExclude: [{ key: 'preview-content', excludes: ['visible fixture file'] }],
    snapshotDirectory: documents,
    filesystem: [{ path: 'isolated-home/Downloads/download.txt', contents: 'download fixture file\n' }],
  },
  {
    name: 'browser-preview-follow-selection-grid',
    fixtureName: 'preview-follow-selection-grid',
    script: 'fixture:browser-preview-follow-selection-grid.json',
    settingsBeforeRun: { viewMode: 'grid' },
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-content', 'entry-followup.txt'],
    checkedKeys: ['view-grid'],
    selectedKeysExactly: ['entry-followup.txt'],
    absentKeys: ['preview-empty-shortcut'],
    labelsInclude: [{ key: 'preview-content', includes: ['second preview fixture'] }],
    snapshotDirectory: documents,
    filesystem: isolatedFiles,
  },
  {
    name: 'browser-preview-follow-selection-column',
    fixtureName: 'preview-follow-selection-column',
    script: 'fixture:browser-preview-follow-selection-column.json',
    settingsBeforeRun: { viewMode: 'column' },
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-content', 'column-entry-current-followup.txt'],
    checkedKeys: ['view-column'],
    selectedKeysExactly: [
      'column-entry-current-followup.txt',
      'column-entry-parent-Documents',
    ],
    labelsInclude: [{ key: 'preview-content', includes: ['second preview fixture'] }],
    snapshotDirectory: documents,
    filesystem: isolatedFiles,
  },
  {
    name: 'browser-preview-right-pane-watcher-replacement',
    fixtureName: 'preview-right-pane-watcher-replacement',
    script: 'watcher-right-preview.json',
    settingsBeforeRun: {
      dualPaneEnabled: true,
      activePane: 'left',
      dualPanePath: '<fixture-root>/isolated-home/Downloads',
    },
    requiresMac: true,
    externalWatcher: true,
    watcherMutation: 'right-preview-replace',
    settingsValues: { activePane: 'right' },
    selectedKeysExactly: ['dual-pane-right-entry-download.txt'],
    requiredKeys: ['preview-panel', 'preview-content', 'dual-pane-right-entry-download.txt'],
    labelsInclude: [{ key: 'preview-content', includes: ['right pane has replacement bytes'] }],
    labelsExclude: [{ key: 'preview-content', excludes: ['download fixture file'] }],
    snapshotDirectory: documents,
    filesystem: [
      {
        path: 'isolated-home/Downloads/download.txt',
        contents: 'right pane has replacement bytes\n',
      },
    ],
  },
];
