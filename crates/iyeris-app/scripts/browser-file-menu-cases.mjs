import path from 'node:path';

// E2E failure inventory, documented before fixture implementation:
// 1. Duplicate or link overwrites data, breaks undo, follows symlinks, or splits Unicode names.
// 2. A right-pane action uses the left/stale selection or path.
// 3. Copy Path touches host clipboard or changes the in-app transfer clipboard.
// 4. Picker/cancel/clear chooses the wrong target, mutates files, selection, or recents.
// 5. Move/Copy To loses bytes, undo, correct destination, or conflict safety.
// 6. Recent destinations fail to persist or the menu reuses the wrong destination or mode.
// 7. Picker/inspector controls clip at narrow sizes or keyboard focus cannot reach them.
// 8. Fixtures touch host clipboard or read/write outside their private root.
// 9. Inspector copy stays enabled for empty/bulk selection or disables a valid single selection.
// 10. Inspector copy uses a stale/wrong-pane item, resolves a symlink target, or changes transfer state.
// 11. Path, Name, URI, or Properties Full Path drops spaces/#/%/Unicode or has wrong URI escaping.

const documents = '<fixture-root>/isolated-home/Documents';
const downloads = '<fixture-root>/isolated-home/Downloads';
const fixturePath = (...parts) => path.join('<fixture-root>', ...parts);
const inspectorSpecialName = 'space # 100% café.txt';
const inspectorNextName = 'later target # 3% Ω.txt';
const inspectorRightName = 'right pane # 20% 東京.txt';
const inspectorLinkName = 'displayed link # 90% 東京.txt';
const inspectorTargetName = 'real target # 10% résumé.txt';
const inspectorSpecialPath = fixturePath('isolated-home', 'Documents', inspectorSpecialName);
const inspectorNextPath = fixturePath('isolated-home', 'Documents', inspectorNextName);
const inspectorRightPath = fixturePath('isolated-home', 'Downloads', inspectorRightName);
const inspectorLinkPath = fixturePath('isolated-home', 'Documents', inspectorLinkName);
const inspectorSpecialUri =
  `file://<fixture-root>/isolated-home/Documents/${encodeURIComponent(inspectorSpecialName)}`;
const dualPaneSettings = {
  dualPaneEnabled: true,
  activePane: 'right',
  dualPanePath: downloads,
  startupPath: documents,
};
const destinationPickerBounds = [
  {
    key: 'destination-picker',
    container: 'browser-shell',
    fullyContained: true,
    minWidth: 360,
    minHeight: 240,
  },
  { key: 'destination-picker-source', container: 'destination-picker', fullyContained: true },
  {
    key: 'destination-picker-path',
    container: 'destination-picker',
    fullyContained: true,
    minWidth: 120,
    minHeight: 14,
  },
  {
    key: 'destination-picker-folder-0',
    container: 'destination-picker',
    fullyContained: true,
    minHeight: 24,
  },
  {
    key: 'destination-picker-clear',
    container: 'destination-picker',
    fullyContained: true,
    minWidth: 28,
    minHeight: 24,
  },
  {
    key: 'destination-picker-cancel',
    container: 'destination-picker',
    fullyContained: true,
    minWidth: 56,
    minHeight: 24,
  },
  {
    key: 'destination-picker-confirm',
    container: 'destination-picker',
    fullyContained: true,
    minWidth: 48,
    minHeight: 24,
  },
];

export default [
  {
    name: 'browser-file-menu-items-left',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-items-left.json',
    requiredKeys: [
      'file-context-menu',
      'context-duplicate',
      'context-copy-path',
      'context-create-symbolic-link',
      'context-move-to',
      'context-copy-to',
    ],
    selected: ['entry-readme.txt'],
    roles: {
      'file-context-menu': 'menu',
      'context-duplicate': 'menu-item',
      'context-copy-path': 'menu-item',
      'context-create-symbolic-link': 'menu-item',
      'context-move-to': 'menu-item',
      'context-copy-to': 'menu-item',
    },
  },
  {
    name: 'browser-file-menu-items-right',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-items-right.json',
    settingsBeforeRun: dualPaneSettings,
    settingsValues: { dualPaneEnabled: true, activePane: 'right' },
    requiredKeys: [
      'dual-pane-right-entry-download.txt',
      'file-context-menu',
      'context-duplicate',
      'context-copy-path',
      'context-create-symbolic-link',
      'context-move-to',
      'context-copy-to',
    ],
    selectedKeysExactly: ['dual-pane-right-entry-download.txt'],
    roles: {
      'context-duplicate': 'menu-item',
      'context-copy-path': 'menu-item',
      'context-create-symbolic-link': 'menu-item',
      'context-move-to': 'menu-item',
      'context-copy-to': 'menu-item',
    },
  },
  {
    name: 'browser-file-menu-duplicate-unique',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-duplicate-unique.json',
    initializeRecovery: true,
    requiredKeys: ['entry-readme (2).txt', 'entry-readme (3).txt', 'action-status'],
    statusIncludes: 'Duplicate completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/readme (2).txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/readme (3).txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-duplicate-undo-redo',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-duplicate-undo-redo.json',
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-readme (2).txt'],
    statusIncludes: 'Redo completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/readme (2).txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-duplicate-right-pane',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-duplicate-right-pane.json',
    settingsBeforeRun: dualPaneSettings,
    initializeRecovery: true,
    requiredKeys: ['dual-pane-right-entry-download (2).txt', 'action-status'],
    statusIncludes: 'Duplicate completed',
    settingsValues: { dualPaneEnabled: true, activePane: 'right' },
    filesystem: [
      { path: 'isolated-home/Downloads/download.txt', contents: 'download fixture file\n' },
      { path: 'isolated-home/Downloads/download (2).txt', contents: 'download fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-duplicate-folder',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-duplicate-folder.json',
    initializeRecovery: true,
    requiredKeys: ['entry-Project (2)', 'action-status'],
    statusIncludes: 'Duplicate completed',
    filesystemPresent: ['isolated-home/Documents/Project (2)'],
    filesystem: [
      {
        path: 'isolated-home/Documents/Project (2)/nested.txt',
        contents: 'nested fixture file\n',
      },
      { path: 'isolated-home/Documents/Project/nested.txt', contents: 'nested fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-create-file-link',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-create-file-link.json',
    initializeRecovery: true,
    requiredKeys: ['entry-readme.txt - Link', 'action-status'],
    statusIncludes: 'Symbolic link created',
    filesystemSymlinks: [
      {
        path: 'isolated-home/Documents/readme.txt - Link',
        target: documents + '/readme.txt',
      },
    ],
    filesystem: [{ path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' }],
  },
  {
    name: 'browser-file-menu-create-folder-link',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-create-folder-link.json',
    initializeRecovery: true,
    requiredKeys: ['entry-Project - Link', 'action-status'],
    statusIncludes: 'Symbolic link created',
    filesystemSymlinks: [
      {
        path: 'isolated-home/Documents/Project - Link',
        target: documents + '/Project',
      },
    ],
    filesystem: [
      { path: 'isolated-home/Documents/Project/nested.txt', contents: 'nested fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-create-unicode-link-near-limit',
    fixtureName: 'file-actions-unicode-link',
    script: 'fixture:browser-file-menu-unicode-link.json',
    initializeRecovery: true,
    requiredKeys: ['entry-' + 'é'.repeat(122) + ' - Link.txt', 'action-status'],
    statusIncludes: 'Symbolic link created',
    filesystemSymlinks: [
      {
        path: 'isolated-home/Documents/' + 'é'.repeat(122) + ' - Link.txt',
        target: documents + '/' + 'é'.repeat(124) + '.txt',
      },
    ],
    filesystem: [
      {
        path: 'isolated-home/Documents/' + 'é'.repeat(124) + '.txt',
        contents: 'unicode link target bytes\n',
      },
    ],
  },
  {
    name: 'browser-file-menu-duplicate-symlink',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-duplicate-symlink.json',
    initializeRecovery: true,
    requiredKeys: ['entry-readme (2).txt - Link', 'action-status'],
    statusIncludes: 'Duplicate completed',
    filesystemSymlinks: [
      {
        path: 'isolated-home/Documents/readme.txt - Link',
        target: documents + '/readme.txt',
      },
      {
        path: 'isolated-home/Documents/readme (2).txt - Link',
        target: documents + '/readme.txt',
      },
    ],
    filesystem: [{ path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' }],
  },
  {
    name: 'browser-file-menu-copy-path-fixture-clipboard',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-path.json',
    requiredKeys: ['action-status'],
    statusIncludes: 'Copied path to fixture clipboard: ' + documents + '/move-me.txt',
    selected: ['entry-move-me.txt'],
    filesystem: [{ path: 'isolated-home/Documents/move-me.txt', contents: 'move fixture file\n' }],
  },
  {
    name: 'browser-file-menu-copy-path-right-pane',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-path-right-pane.json',
    settingsBeforeRun: dualPaneSettings,
    settingsValues: { dualPaneEnabled: true, activePane: 'right' },
    requiredKeys: ['action-status', 'dual-pane-right-entry-download.txt'],
    statusIncludes: 'Copied path to fixture clipboard: ' + downloads + '/download.txt',
    selectedKeysExactly: ['dual-pane-right-entry-download.txt'],
    filesystem: [
      { path: 'isolated-home/Downloads/download.txt', contents: 'download fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-copy-path-keeps-file-clipboard',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-path-keeps-file-clipboard.json',
    initializeRecovery: true,
    requiredKeys: ['entry-download.txt', 'action-status'],
    statusIncludes: 'Copy completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Downloads/readme.txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-inspector-copy-path-exact',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-path-exact.json',
    requiredKeys: ['inspector-panel', 'inspector-copy-path', 'action-status'],
    selected: ['entry-' + inspectorSpecialName],
    labelsEqual: [
      { key: 'inspector-path', equals: inspectorSpecialPath },
      { key: 'action-status', equals: `Copied path to fixture clipboard: ${inspectorSpecialPath}` },
    ],
    snapshotDirectory: 'isolated-home',
    filesystem: [
      { path: `isolated-home/Documents/${inspectorSpecialName}`, contents: 'special path fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-inspector-copy-name-exact',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-name-exact.json',
    requiredKeys: ['inspector-panel', 'inspector-copy-name', 'action-status'],
    selected: ['entry-' + inspectorSpecialName],
    labelsEqual: [
      { key: 'inspector-name', equals: inspectorSpecialName },
      { key: 'action-status', equals: `Copied filename to fixture clipboard: ${inspectorSpecialName}` },
    ],
    snapshotDirectory: 'isolated-home',
    filesystem: [
      { path: `isolated-home/Documents/${inspectorSpecialName}`, contents: 'special path fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-inspector-copy-file-uri-exact',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-file-uri-exact.json',
    requiresMac: true,
    requiredKeys: ['inspector-panel', 'inspector-copy-uri', 'action-status'],
    selected: ['entry-' + inspectorSpecialName],
    labelsEqual: [
      { key: 'action-status', equals: `Copied file URI to fixture clipboard: ${inspectorSpecialUri}` },
    ],
    snapshotDirectory: 'isolated-home',
    filesystem: [
      { path: `isolated-home/Documents/${inspectorSpecialName}`, contents: 'special path fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-inspector-copy-empty-disabled',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-empty.json',
    requiredKeys: [
      'inspector-panel',
      'inspector-copy-path',
      'inspector-copy-name',
      'inspector-copy-uri',
    ],
    disabledKeys: ['inspector-copy-path', 'inspector-copy-name', 'inspector-copy-uri'],
    snapshotDirectory: 'isolated-home',
  },
  {
    name: 'browser-file-menu-inspector-copy-bulk-disabled',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-bulk.json',
    settingsBeforeRun: {
      tabState: {
        activeTabId: 'tab-1',
        tabs: [
          {
            id: 'tab-1',
            path: documents,
            history: [documents],
            historyIndex: 0,
            selectedItems: [inspectorSpecialPath, inspectorNextPath],
          },
        ],
      },
    },
    requiredKeys: [
      'inspector-panel',
      'inspector-copy-path',
      'inspector-copy-name',
      'inspector-copy-uri',
    ],
    selectedKeysExactly: ['entry-' + inspectorSpecialName, 'entry-' + inspectorNextName],
    disabledKeys: ['inspector-copy-path', 'inspector-copy-name', 'inspector-copy-uri'],
    snapshotDirectory: 'isolated-home',
  },
  {
    name: 'browser-file-menu-inspector-copy-right-pane-after-switch',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-right-pane.json',
    settingsBeforeRun: { ...dualPaneSettings, activePane: 'left' },
    settingsValues: { activePane: 'right', dualPaneEnabled: true },
    requiredKeys: ['inspector-panel', 'inspector-copy-path', 'action-status'],
    selectedKeys: ['dual-pane-right-entry-' + inspectorRightName],
    labelsEqual: [
      { key: 'inspector-path', equals: inspectorRightPath },
      { key: 'action-status', equals: `Copied path to fixture clipboard: ${inspectorRightPath}` },
    ],
    snapshotDirectory: 'isolated-home',
    filesystem: [
      { path: `isolated-home/Downloads/${inspectorRightName}`, contents: 'right pane fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-inspector-copy-follows-new-selection',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-follows-new-selection.json',
    requiredKeys: ['inspector-panel', 'inspector-copy-path', 'action-status'],
    selected: ['entry-' + inspectorNextName],
    labelsEqual: [
      { key: 'inspector-path', equals: inspectorNextPath },
      { key: 'action-status', equals: `Copied path to fixture clipboard: ${inspectorNextPath}` },
    ],
    snapshotDirectory: 'isolated-home',
    filesystem: [
      { path: `isolated-home/Documents/${inspectorSpecialName}`, contents: 'special path fixture\n' },
      { path: `isolated-home/Documents/${inspectorNextName}`, contents: 'next target fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-inspector-copy-stale-completion',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-stale-completion.json',
    fixtureCopyDelay: true,
    requiredKeys: ['inspector-panel', 'inspector-path', 'action-status'],
    selected: ['entry-' + inspectorNextName],
    labelsEqual: [{ key: 'inspector-path', equals: inspectorNextPath }],
    labelsNotEqual: [
      {
        key: 'action-status',
        equals: `Copied path to fixture clipboard: ${inspectorSpecialPath}`,
      },
    ],
    snapshotDirectory: 'isolated-home',
    filesystem: [
      { path: `isolated-home/Documents/${inspectorSpecialName}`, contents: 'special path fixture\n' },
      { path: `isolated-home/Documents/${inspectorNextName}`, contents: 'next target fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-inspector-copy-narrow-800',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-narrow.json',
    captureAtSize: '800x500',
    requiredKeys: [
      'inspector-panel',
      'inspector-copy-path',
      'inspector-copy-name',
      'inspector-copy-uri',
    ],
    enabledKeys: ['inspector-copy-path', 'inspector-copy-name', 'inspector-copy-uri'],
    boundsWithinViewport: [
      'inspector-panel',
      'inspector-copy-path',
      'inspector-copy-name',
      'inspector-copy-uri',
    ],
    snapshotDirectory: 'isolated-home',
  },
  {
    name: 'browser-file-menu-inspector-copy-preserves-file-clipboard',
    fixtureName: 'inspector-copy',
    script: 'browser-inspector-copy-preserves-file-clipboard.json',
    initializeRecovery: true,
    requiredKeys: ['action-status'],
    statusIncludes: 'Copy completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: `isolated-home/Documents/${inspectorSpecialName}`, contents: 'special path fixture\n' },
      { path: 'isolated-home/Downloads/readme.txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-properties-full-path-symlink',
    fixtureName: 'inspector-copy-symlink',
    script: 'browser-inspector-properties-full-path-symlink.json',
    requiresMac: true,
    captureAtSize: '1200x800',
    requiredKeys: ['properties-panel', 'property-path', 'property-copy-path', 'action-status'],
    labelsEqual: [
      { key: 'property-path', equals: `Full path: ${inspectorLinkPath}` },
      { key: 'action-status', equals: `Copied full path to fixture clipboard: ${inspectorLinkPath}` },
    ],
    snapshotDirectory: 'isolated-home',
    filesystemSymlinks: [
      {
        path: `isolated-home/Documents/${inspectorLinkName}`,
        target: inspectorTargetName,
      },
    ],
    filesystem: [
      { path: `isolated-home/Documents/${inspectorTargetName}`, contents: 'symlink target fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-properties-full-path-symlink-narrow-800',
    fixtureName: 'inspector-copy-symlink',
    script: 'browser-inspector-properties-full-path-symlink.json',
    requiresMac: true,
    captureAtSize: '800x500',
    requiredKeys: ['properties-panel', 'property-path', 'property-copy-path', 'action-status'],
    boundsWithinViewport: [
      'properties-panel',
      'property-path',
      'property-copy-path',
    ],
    labelsEqual: [
      { key: 'property-path', equals: `Full path: ${inspectorLinkPath}` },
      { key: 'action-status', equals: `Copied full path to fixture clipboard: ${inspectorLinkPath}` },
    ],
    snapshotDirectory: 'isolated-home',
    filesystemSymlinks: [
      {
        path: `isolated-home/Documents/${inspectorLinkName}`,
        target: inspectorTargetName,
      },
    ],
    filesystem: [
      { path: `isolated-home/Documents/${inspectorTargetName}`, contents: 'symlink target fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-inspector-copy-path-symlink-display-name',
    fixtureName: 'inspector-copy-symlink',
    script: 'browser-inspector-copy-symlink-display-path.json',
    requiresMac: true,
    requiredKeys: ['inspector-panel', 'inspector-name', 'inspector-path', 'action-status'],
    labelsEqual: [
      { key: 'inspector-name', equals: inspectorLinkName },
      { key: 'inspector-path', equals: inspectorLinkPath },
      { key: 'action-status', equals: `Copied path to fixture clipboard: ${inspectorLinkPath}` },
    ],
    snapshotDirectory: 'isolated-home',
    filesystemSymlinks: [
      {
        path: `isolated-home/Documents/${inspectorLinkName}`,
        target: inspectorTargetName,
      },
    ],
    filesystem: [
      { path: `isolated-home/Documents/${inspectorTargetName}`, contents: 'symlink target fixture\n' },
    ],
  },
  {
    name: 'browser-file-menu-copy-to-keeps-file-clipboard',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-to-keeps-file-clipboard.json',
    initializeRecovery: true,
    requiredKeys: ['entry-download.txt', 'action-status'],
    statusIncludes: 'Copy completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/Project/move-me.txt', contents: 'move fixture file\n' },
      { path: 'isolated-home/Downloads/readme.txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-picker-layout-800',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-picker-open.json',
    settingsBeforeRun: dualPaneSettings,
    captureAtSize: '800x500',
    requiredKeys: [
      'destination-picker',
      'destination-picker-source',
      'destination-picker-path',
      'destination-picker-selected',
      'destination-picker-folder-0',
      'destination-picker-clear',
      'destination-picker-cancel',
      'destination-picker-confirm',
    ],
    labelsInclude: [
      { key: 'destination-picker-source', includes: ['Right pane'] },
    ],
    boundsWithin: destinationPickerBounds,
  },
  {
    name: 'browser-file-menu-picker-layout-1200',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-picker-open.json',
    settingsBeforeRun: dualPaneSettings,
    captureAtSize: '1200x800',
    requiredKeys: [
      'destination-picker',
      'destination-picker-source',
      'destination-picker-path',
      'destination-picker-selected',
      'destination-picker-folder-0',
      'destination-picker-clear',
      'destination-picker-cancel',
      'destination-picker-confirm',
    ],
    labelsInclude: [
      { key: 'destination-picker-source', includes: ['Right pane'] },
    ],
    boundsWithin: destinationPickerBounds,
  },
  {
    name: 'browser-file-menu-copy-to-right-project',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-to-right-project.json',
    settingsBeforeRun: dualPaneSettings,
    initializeRecovery: true,
    requiredKeys: ['action-status', 'dual-pane-right-entry-download.txt'],
    statusIncludes: 'Copy completed',
    settingsValues: { dualPaneEnabled: true, activePane: 'right' },
    filesystem: [
      { path: 'isolated-home/Downloads/download.txt', contents: 'download fixture file\n' },
      {
        path: 'isolated-home/Documents/Project/download.txt',
        contents: 'download fixture file\n',
      },
    ],
  },
  {
    name: 'browser-file-menu-copy-to-cancel',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-to-cancel.json',
    initializeRecovery: true,
    requiredKeys: ['file-context-menu'],
    absentKeys: [
      'destination-picker',
      'context-copy-recent-0',
      'context-move-recent-0',
    ],
    selected: ['entry-readme.txt'],
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Documents/Project/readme.txt'],
  },
  {
    name: 'browser-file-menu-copy-to-escape-cancel',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-to-escape-cancel.json',
    initializeRecovery: true,
    requiredKeys: ['action-status'],
    selected: ['entry-readme.txt'],
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Documents/Project/readme.txt'],
  },
  {
    name: 'browser-file-menu-copy-to-clear',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-to-clear.json',
    requiredKeys: [
      'destination-picker',
      'destination-picker-clear',
      'destination-picker-confirm',
      'destination-picker-cancel',
    ],
    selected: ['entry-readme.txt'],
    disabledKeys: ['destination-picker-confirm'],
    absentKeys: ['destination-picker-selected'],
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Documents/Project/readme.txt'],
  },
  {
    name: 'browser-file-menu-move-to-undo',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-move-to-undo.json',
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-move-me.txt'],
    statusIncludes: 'Undo completed',
    filesystem: [
      { path: 'isolated-home/Documents/move-me.txt', contents: 'move fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Documents/Project/move-me.txt'],
  },
  {
    name: 'browser-file-menu-move-to-right-pane-undo',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-move-to-right-pane-undo.json',
    settingsBeforeRun: dualPaneSettings,
    initializeRecovery: true,
    requiredKeys: ['action-status', 'dual-pane-right-entry-download.txt'],
    statusIncludes: 'Undo completed',
    settingsValues: { dualPaneEnabled: true, activePane: 'right' },
    filesystem: [
      { path: 'isolated-home/Downloads/download.txt', contents: 'download fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Documents/Project/download.txt'],
  },
  {
    name: 'browser-file-menu-conflict-cancel',
    fixtureName: 'file-conflict',
    script: 'browser-file-menu-conflict-cancel.json',
    initializeRecovery: true,
    requiredKeys: ['action-status'],
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      {
        path: 'isolated-home/Downloads/readme.txt',
        contents: 'destination before conflict\n',
      },
    ],
    filesystemAbsent: ['isolated-home/Downloads/readme (2).txt'],
  },
  {
    name: 'browser-file-menu-conflict-keep-both',
    fixtureName: 'file-conflict',
    script: 'browser-file-menu-conflict-keep-both.json',
    initializeRecovery: true,
    requiredKeys: ['action-status'],
    statusIncludes: 'Copy completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      {
        path: 'isolated-home/Downloads/readme.txt',
        contents: 'destination before conflict\n',
      },
      {
        path: 'isolated-home/Downloads/readme (2).txt',
        contents: 'visible fixture file\n',
      },
    ],
  },
  {
    name: 'browser-file-menu-conflict-replace-undo',
    fixtureName: 'file-conflict',
    script: 'browser-file-menu-conflict-replace-undo.json',
    initializeRecovery: true,
    requiredKeys: ['action-status'],
    statusIncludes: 'Undo completed',
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      {
        path: 'isolated-home/Downloads/readme.txt',
        contents: 'destination before conflict\n',
      },
    ],
    filesystemAbsent: ['isolated-home/Downloads/readme (2).txt'],
  },
  {
    name: 'browser-file-menu-copy-recent-visible',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-recent-visible.json',
    initializeRecovery: true,
    requiredKeys: ['file-context-menu', 'context-copy-recent-0'],
    labelsInclude: [{ key: 'context-copy-recent-0', includes: ['Project'] }],
    filesystem: [
      { path: 'isolated-home/Documents/Project/readme.txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-copy-recent-reuse',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-recent-reuse.json',
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-move-me.txt'],
    statusIncludes: 'Copy completed',
    filesystem: [
      { path: 'isolated-home/Documents/Project/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/Project/move-me.txt', contents: 'move fixture file\n' },
    ],
  },
  {
    name: 'browser-file-menu-copy-recent-restart',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-copy-recent-restart.json',
    restartScript: 'browser-file-menu-copy-recent-restart-after.json',
    initializeRecovery: true,
    requiredKeys: ['action-status'],
    statusIncludes: 'Copy completed',
    filesystem: [
      { path: 'isolated-home/Documents/Project/readme.txt', contents: 'visible fixture file\n' },
    ],
    restartRequiredKeys: ['file-context-menu', 'context-copy-recent-0'],
    restartSettingsValues: {
      recentTransferDestinations: ['isolated-home/Documents/Project'],
    },
  },
  {
    name: 'browser-file-menu-keyboard-recent-scroll-800',
    fixtureName: 'file-actions-menu-keyboard',
    script: 'fixture:browser-file-menu-keyboard-recent-scroll.json',
    captureAtSize: '800x500',
    settingsBeforeRun: {
      startupPath: documents,
      recentTransferDestinations: Array.from(
        { length: 8 },
        (_, index) => `<fixture-root>/isolated-home/Workspace/Recent-${String(index + 1).padStart(2, '0')}`
      ),
    },
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-readme.txt'],
    focusedKey: 'entry-readme.txt',
    statusIncludes: 'Copy completed',
    filesystem: [
      {
        path: 'isolated-home/Workspace/Recent-08/readme.txt',
        contents: 'visible fixture file\n',
      },
    ],
  },
  {
    name: 'browser-file-menu-move-recent-reuse',
    fixtureName: 'file-actions',
    script: 'browser-file-menu-move-recent-reuse.json',
    initializeRecovery: true,
    requiredKeys: ['action-status', 'entry-Project'],
    statusIncludes: 'Move completed',
    filesystem: [
      { path: 'isolated-home/Documents/Project/move-me.txt', contents: 'move fixture file\n' },
      { path: 'isolated-home/Documents/Project/readme.txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/move-me.txt',
      'isolated-home/Documents/readme.txt',
    ],
  },
];
