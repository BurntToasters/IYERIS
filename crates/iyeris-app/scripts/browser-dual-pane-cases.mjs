// E2E failure modes, recorded before fixture implementation:
// 1. Right pane is missing/shared, clips controls, fails at 800/1200, or shows stale entries from a non-fixture path.
// 2. Navigation/selection leak, right activation is lost, or empty End/typeahead and Shift ranges fail.
// 3. A late right-pane listing replaces the current path's contents after rapid navigation.
// 4. Restart loses dualPaneEnabled, activePane, dualPanePath, or the restored listing.
// 5. Copy writes wrong destination/bytes, changes sources, or fails to refresh the destination listing.
// 6. Move leaves source bytes, loses data, or duplicates items at their old paths.
// 7. Pane transfer changes the in-app clipboard or clears it before a later Paste.
// 8. Same-directory transfer mutates files instead of showing a no-op; disabled pane exposes actions or mutates files.
// 9. Collision changes destination before choice, omits the prompt, or Cancel mutates either file.
// 10. Transfer resists cancellation, reports wrong status, leaves partial bytes, or loses sources.
// 11. Undo loses source/dest bytes; fixtures escape roots, touch host clipboard, or leave unclear evidence.

const fixtureRoot = '<fixture-root>';
const documents = `${fixtureRoot}/isolated-home/Documents`;
const downloads = `${fixtureRoot}/isolated-home/Downloads`;

function paneSettings(rightPath = downloads, activePane = 'left') {
  return {
    dualPaneEnabled: true,
    activePane,
    dualPanePath: rightPath,
    startupPath: documents,
  };
}

function basicPaneKeys(rightEntry) {
  return [
    'browser-shell',
    'path-control',
    'breadcrumb-bar',
    'address-edit',
    'browser-list-panel',
    'dual-pane-layout',
    'dual-pane-left',
    'dual-pane-left-activate',
    'dual-pane-right',
    'dual-pane-right-activate',
    'dual-pane-right-path-input',
    'dual-pane-right-list',
    'dual-pane-copy-to-other',
    'dual-pane-move-to-other',
    'entry-readme.txt',
    rightEntry,
  ];
}

export default [
  {
    name: 'browser-dual-pane-layout-800',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-layout.json',
    settingsBeforeRun: paneSettings(),
    captureAtSize: '800x500',
    disabledKeys: ['dual-pane-copy-to-other', 'dual-pane-move-to-other'],
    requiredKeys: basicPaneKeys('dual-pane-right-entry-download.txt'),
    checkedKeys: ['dual-pane-left-activate'],
    boundsWithin: [
      { key: 'dual-pane-right', container: 'browser-body', fullyContained: true },
      { key: 'dual-pane-right-path-input', container: 'dual-pane-right', fullyContained: true },
      { key: 'dual-pane-copy-to-other', container: 'dual-pane-right', fullyContained: true },
      { key: 'dual-pane-move-to-other', container: 'dual-pane-right', fullyContained: true },
      {
        key: 'dual-pane-right-entry-download.txt',
        container: 'dual-pane-right-list',
        fullyContained: true,
      },
    ],
    valuesEqual: [
      { key: 'dual-pane-right-path-input', equals: `${downloads}` },
    ],
    addressValueEquals: documents,
    labelsInclude: [
      { key: 'dual-pane-right-entry-download.txt', includes: ['download.txt'] },
    ],
  },
  {
    name: 'browser-dual-pane-layout-1200',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-layout.json',
    settingsBeforeRun: paneSettings(),
    captureAtSize: '1200x800',
    disabledKeys: ['dual-pane-copy-to-other', 'dual-pane-move-to-other'],
    requiredKeys: basicPaneKeys('dual-pane-right-entry-download.txt'),
    checkedKeys: ['dual-pane-left-activate'],
    boundsWithin: [
      { key: 'dual-pane-right', container: 'browser-body', fullyContained: true },
      { key: 'dual-pane-right-path-input', container: 'dual-pane-right', fullyContained: true },
      { key: 'dual-pane-copy-to-other', container: 'dual-pane-right', fullyContained: true },
      { key: 'dual-pane-move-to-other', container: 'dual-pane-right', fullyContained: true },
      {
        key: 'dual-pane-right-entry-download.txt',
        container: 'dual-pane-right-list',
        fullyContained: true,
      },
    ],
    valuesEqual: [
      { key: 'dual-pane-right-path-input', equals: `${downloads}` },
    ],
    addressValueEquals: documents,
    labelsInclude: [
      { key: 'dual-pane-right-entry-download.txt', includes: ['download.txt'] },
    ],
  },
  {
    name: 'browser-dual-pane-independent-navigation',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-independent-navigation.json',
    settingsBeforeRun: paneSettings(),
    requiredKeys: [
      'entry-readme.txt',
      'dual-pane-right-entry-nested.txt',
      'dual-pane-right-path-input',
    ],
    selectedKeys: ['dual-pane-right-entry-nested.txt', 'entry-readme.txt'],
    checkedKeys: ['dual-pane-right-activate'],
    settingsValues: {
      dualPaneEnabled: true,
      activePane: 'right',
      dualPanePath: 'isolated-home/Documents/Project',
      startupPath: 'isolated-home/Documents',
    },
    valuesEqual: [
      { key: 'dual-pane-right-path-input', equals: `${documents}/Project` },
    ],
    addressValueEquals: documents,
  },
  {
    name: 'browser-dual-pane-stale-listing',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-stale-listing.json',
    settingsBeforeRun: paneSettings(),
    fixtureDualDelay: true,
    requiredKeys: [
      'dual-pane-right-path-input',
      'dual-pane-right-entry-Documents',
      'dual-pane-right-entry-Downloads',
    ],
    absentKeys: ['dual-pane-right-entry-download.txt'],
    settingsValues: {
      dualPaneEnabled: true,
      activePane: 'right',
      dualPanePath: 'isolated-home',
      startupPath: 'isolated-home/Documents',
    },
    valuesEqual: [
      { key: 'dual-pane-right-path-input', equals: `${fixtureRoot}/isolated-home` },
    ],
    addressValueEquals: documents,
  },
  {
    name: 'browser-dual-pane-restart-persistence',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-restart.json',
    restartScript: 'browser-dual-pane-restart-after.json',
    settingsBeforeRun: paneSettings(),
    requiredKeys: ['dual-pane-right-entry-download.txt'],
    selectedKeys: ['dual-pane-right-entry-download.txt'],
    settingsValues: {
      dualPaneEnabled: true,
      activePane: 'right',
      dualPanePath: 'isolated-home/Downloads',
      startupPath: 'isolated-home/Documents',
    },
    valuesEqual: [
      { key: 'dual-pane-right-path-input', equals: `${downloads}` },
    ],
    restartRequiredKeys: [
      'dual-pane-right',
      'dual-pane-right-list',
      'dual-pane-right-path-input',
      'dual-pane-right-entry-download.txt',
      'dual-pane-right-activate',
    ],
    restartCheckedKeys: ['dual-pane-right-activate'],
    restartValuesEqual: [
      { key: 'dual-pane-right-path-input', equals: `${downloads}` },
    ],
    restartSettingsValues: {
      dualPaneEnabled: true,
      activePane: 'right',
      dualPanePath: 'isolated-home/Downloads',
      startupPath: 'isolated-home/Documents',
    },
    restartAddressValueEquals: documents,
  },
  {
    name: 'browser-dual-pane-copy-left-to-right',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-copy-left-to-right.json',
    settingsBeforeRun: paneSettings(),
    initializeRecovery: true,
    requiredKeys: ['action-status', 'dual-pane-right-entry-readme.txt'],
    statusIncludes: 'Copy completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Downloads/readme.txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-dual-pane-copy-right-to-left',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-copy-right-to-left.json',
    settingsBeforeRun: paneSettings(),
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-download.txt'],
    statusIncludes: 'Copy completed',
    settingsValues: { activePane: 'right' },
    filesystem: [
      { path: 'isolated-home/Downloads/download.txt', contents: 'download fixture file\n' },
      { path: 'isolated-home/Documents/download.txt', contents: 'download fixture file\n' },
    ],
  },
  {
    name: 'browser-dual-pane-move-left-to-right',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-move-left-to-right.json',
    settingsBeforeRun: paneSettings(),
    initializeRecovery: true,
    requiredKeys: ['action-status', 'dual-pane-right-entry-move-me.txt'],
    statusIncludes: 'Move completed',
    filesystem: [
      { path: 'isolated-home/Downloads/move-me.txt', contents: 'move fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Documents/move-me.txt'],
  },
  {
    name: 'browser-dual-pane-move-right-to-left',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-move-right-to-left.json',
    settingsBeforeRun: paneSettings(),
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-download.txt'],
    statusIncludes: 'Move completed',
    filesystem: [
      { path: 'isolated-home/Documents/download.txt', contents: 'download fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Downloads/download.txt'],
  },
  {
    name: 'browser-dual-pane-preserves-unrelated-clipboard',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-preserves-unrelated-clipboard.json',
    settingsBeforeRun: paneSettings(),
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-nested.txt', 'dual-pane-right-entry-download.txt'],
    statusIncludes: 'Copy completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/download.txt', contents: 'download fixture file\n' },
      {
        path: 'isolated-home/Documents/Project/readme.txt',
        contents: 'visible fixture file\n',
      },
      { path: 'isolated-home/Documents/Project/nested.txt', contents: 'nested fixture file\n' },
      { path: 'isolated-home/Downloads/download.txt', contents: 'download fixture file\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/Project/download.txt',
      'isolated-home/Downloads/readme.txt',
    ],
  },
  {
    name: 'browser-dual-pane-collision-prompt',
    fixtureName: 'file-conflict',
    script: 'browser-dual-pane-collision-prompt.json',
    settingsBeforeRun: paneSettings(),
    requiredKeys: [
      'file-conflict-panel',
      'conflict-overwrite',
      'conflict-rename',
      'conflict-cancel',
    ],
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      {
        path: 'isolated-home/Downloads/readme.txt',
        contents: 'destination before conflict\n',
      },
    ],
  },
  {
    name: 'browser-dual-pane-collision-cancel',
    fixtureName: 'file-conflict',
    script: 'browser-dual-pane-collision-cancel.json',
    settingsBeforeRun: paneSettings(),
    requiredKeys: ['action-status'],
    absentKeys: ['file-conflict-panel'],
    statusIncludes: 'existing item was kept',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      {
        path: 'isolated-home/Downloads/readme.txt',
        contents: 'destination before conflict\n',
      },
    ],
  },
  {
    name: 'browser-dual-pane-transfer-range-selection',
    fixtureName: 'transfer-progress-cancel',
    script: 'browser-dual-pane-transfer-range-selection.json',
    settingsBeforeRun: paneSettings(),
    requiredKeys: ['entry-transfer-first.txt', 'entry-transfer-second.txt'],
    selectedKeysExactly: ['entry-transfer-first.txt', 'entry-transfer-second.txt'],
    checkedKeys: ['dual-pane-left-activate'],
    enabledKeys: ['dual-pane-copy-to-other', 'dual-pane-move-to-other'],
  },
  {
    name: 'browser-dual-pane-transfer-cancel',
    fixtureName: 'transfer-progress-cancel',
    script: 'browser-dual-pane-transfer-cancel.json',
    settingsBeforeRun: paneSettings(),
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    timeoutMs: 20_000,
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
    name: 'browser-dual-pane-move-undo',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-move-undo.json',
    settingsBeforeRun: paneSettings(),
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-move-me.txt'],
    absentKeys: ['dual-pane-right-entry-move-me.txt'],
    statusIncludes: 'Undo completed',
    filesystem: [
      { path: 'isolated-home/Documents/move-me.txt', contents: 'move fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Downloads/move-me.txt'],
  },
  {
    name: 'browser-dual-pane-same-directory-no-op',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-same-directory-no-op.json',
    settingsBeforeRun: paneSettings(documents),
    requiredKeys: ['action-status', 'entry-readme.txt'],
    statusIncludes: 'Both panes show the same folder',
    filesystem: [{ path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' }],
  },
  {
    name: 'browser-dual-pane-disabled-no-op',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-disabled-no-op.json',
    settingsBeforeRun: {
      dualPaneEnabled: false,
      activePane: 'left',
      dualPanePath: downloads,
      startupPath: documents,
    },
    absentKeys: ['dual-pane-right', 'dual-pane-copy-to-other', 'dual-pane-move-to-other'],
    filesystem: [{ path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' }],
    filesystemAbsent: ['isolated-home/Downloads/readme.txt'],
  },
  {
    name: 'browser-dual-pane-keyboard-empty-end',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-keyboard-empty-end.json',
    settingsBeforeRun: paneSettings(documents),
    requiredKeys: [
      'dual-pane-right-list',
      'dual-pane-right-entry-Project',
      'dual-pane-right-entry-move-me.txt',
      'dual-pane-right-entry-readme.txt',
    ],
    selectedKeysExactly: ['dual-pane-right-entry-readme.txt'],
    checkedKeys: ['dual-pane-right-activate'],
  },
  {
    name: 'browser-dual-pane-keyboard-empty-typeahead',
    fixtureName: 'file-actions',
    script: 'browser-dual-pane-keyboard-empty-typeahead.json',
    settingsBeforeRun: paneSettings(documents),
    requiredKeys: [
      'dual-pane-right-list',
      'dual-pane-right-entry-Project',
      'dual-pane-right-entry-move-me.txt',
      'dual-pane-right-entry-readme.txt',
    ],
    selectedKeysExactly: ['dual-pane-right-entry-move-me.txt'],
    checkedKeys: ['dual-pane-right-activate'],
  },
  {
    name: 'browser-dual-pane-keyboard-range-expand',
    fixtureName: 'transfer-progress-cancel',
    script: 'browser-dual-pane-keyboard-range-expand.json',
    settingsBeforeRun: paneSettings(documents),
    requiredKeys: [
      'dual-pane-right-entry-Project',
      'dual-pane-right-entry-readme.txt',
      'dual-pane-right-entry-transfer-first.txt',
      'dual-pane-right-entry-transfer-second.txt',
    ],
    selectedKeysExactly: [
      'dual-pane-right-entry-Project',
      'dual-pane-right-entry-readme.txt',
      'dual-pane-right-entry-transfer-first.txt',
      'dual-pane-right-entry-transfer-second.txt',
    ],
    checkedKeys: ['dual-pane-right-activate'],
  },
  {
    name: 'browser-dual-pane-keyboard-range-shrink',
    fixtureName: 'transfer-progress-cancel',
    script: 'browser-dual-pane-keyboard-range-shrink.json',
    settingsBeforeRun: paneSettings(documents),
    requiredKeys: [
      'dual-pane-right-entry-Project',
      'dual-pane-right-entry-readme.txt',
      'dual-pane-right-entry-transfer-first.txt',
      'dual-pane-right-entry-transfer-second.txt',
    ],
    selectedKeysExactly: [
      'dual-pane-right-entry-Project',
      'dual-pane-right-entry-readme.txt',
      'dual-pane-right-entry-transfer-first.txt',
    ],
    checkedKeys: ['dual-pane-right-activate'],
  },
];
