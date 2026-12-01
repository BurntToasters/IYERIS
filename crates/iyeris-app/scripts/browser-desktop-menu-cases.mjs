import path from 'node:path';

// Failure modes written before the desktop-menu fixture implementation:
// 1. A left/right context action uses the active pane's old selection instead of the clicked item's captured path.
// 2. Terminal is exposed for a file or bundle, or receives the wrong clicked directory/background pane path.
// 3. Terminal, Share, Open With, or package actions appear for an unsupported item kind or platform.
// 4. Show Package Contents opens the app bundle normally, reads the wrong bundle path, or fails to list Contents.
// 5. Ordinary Open on an app bundle navigates into it or launches a real host application in a fixture.
// 6. Share reports success for the selected item rather than the clicked item, hides platform errors, or mutates files.
// 7. Open With never leaves loading, presents the wrong error/empty state, or launches an app outside the fixture seam.
// 8. A delayed Open With result from a prior context menu replaces the current target's menu contents.
// 9. Open With launches a different app id or exact target than the chosen row.
// 10. Keyboard navigation skips actions, loses focus on dismiss/action, or leaves controls clipped at 800x500.
// 11. Native-action feedback omits the attempted target/platform error or a fixture mutates the isolated tree.
// 12. Local search submitted with the right pane active is dropped before results arrive because
//     the active search is compared with the left pane's folder, leaving the idle prompt with no result.
// 13. Right-pane local search omits the searched folder's own results filter, shows the left pane's
//     folder, or the same flow regresses the left pane's "Current folder" result.
// 14. A local search submitted while the right pane is still loading is never resumed when that
//     pane's listing completes, or it resumes against the left pane, leaving the search loading or idle.

const documents = 'isolated-home/Documents';
const downloads = 'isolated-home/Downloads';
const fixtureName = 'browser-desktop-menu-fixture';
const isMac = process.platform === 'darwin';
const readme = `${documents}/readme.txt`;
const packagePath = `${documents}/Fixture.app`;
const fixturePath = (relative) => `<fixture-root>/${relative}`;
const fixtureTreePath = (relative) =>
  `<fixture-root>${path.sep}${relative.split('/').join(path.sep)}`;

function openWithReceipt(mode, target = readme) {
  if (mode === 'available') {
    return {
      enumerations: [{ target, status: 'available', appIds: ['fixture.viewer.v1'] }],
      launches: [{ target, appId: 'fixture.viewer.v1', result: 'success' }],
    };
  }
  if (mode === 'error') return { enumerations: [{ target, status: 'error' }], launches: [] };
  if (mode === 'empty') return { enumerations: [{ target, status: 'empty' }], launches: [] };
  if (mode === 'delayed-complete') {
    return {
      enumerations: [{ target, status: 'available', appIds: ['fixture.viewer.v1'] }],
      launches: [],
    };
  }
  return { enumerations: [], launches: [] };
}

const paneSettings = (activePane, selectedItem) => ({
  dualPaneEnabled: true,
  activePane,
  dualPanePath: fixturePath(downloads),
  startupPath: fixturePath(documents),
  tabState: {
    activeTabId: 'tab-1',
    tabs: [
      {
        id: 'tab-1',
        path: fixturePath(documents),
        history: [fixturePath(documents)],
        historyIndex: 0,
        selectedItems: selectedItem ? [fixturePath(selectedItem)] : [],
      },
    ],
  },
});

function base(name, script, extra = {}) {
  return {
    name: `browser-desktop-menu-${name}`,
    fixtureName,
    script: `browser-desktop-menu-${script}.json`,
    snapshotDirectory: 'isolated-home',
    ...extra,
  };
}

function nativeMenuCase(name, script, extra = {}) {
  return {
    name: `browser-desktop-menu-${name}`,
    fixtureName: 'desktop-menu',
    script: `browser-desktop-menu-${script}.json`,
    snapshotDirectory: 'isolated-home',
    ...extra,
  };
}

const leftMenuOwner = fixturePath(`${documents}/Menu Left Owner`);
const leftMenuOwnerFile = `${leftMenuOwner}/left-owner.txt`;
const rightMenuOwner = fixturePath(`${downloads}/Menu Right Owner`);
const rightMenuOwnerTarget = `${rightMenuOwner}/Target`;
const rightMenuOwnerSettings = () => ({
  nativeMenuEnabled: true,
  dualPaneEnabled: true,
  activePane: 'right',
  dualPanePath: rightMenuOwner,
  startupPath: leftMenuOwner,
  tabState: {
    activeTabId: 'tab-1',
    tabs: [
      {
        id: 'tab-1',
        path: leftMenuOwner,
        history: [leftMenuOwner],
        historyIndex: 0,
        selectedItems: [leftMenuOwnerFile],
      },
    ],
  },
});
const rightOwnerSettingsExpected = {
  dualPaneEnabled: true,
  activePane: 'right',
  dualPanePath: rightMenuOwner,
  startupPath: leftMenuOwner,
};
const leftOwnerBytes = 'left pane menu owner fixture\n';
const rightOwnerBytes = 'right pane menu owner fixture\n';

function rightOwnerCase(name, script, extra = {}) {
  return nativeMenuCase(name, script, {
    fixtureName: 'desktop-menu-active-pane',
    snapshotDirectory: 'isolated-home/Documents/Menu Left Owner',
    settingsBeforeRun: rightMenuOwnerSettings(),
    settingsValues: rightOwnerSettingsExpected,
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/right-owner.txt', contents: rightOwnerBytes },
    ],
    directoryEntriesEquals: [{ path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] }],
    ...extra,
  });
}

export default [
  base('file-availability', 'file-availability', {
    requiredKeys: [
      'file-context-menu-actions',
      'context-open',
      'context-open-with',
      'context-share',
    ],
    absentKeys: ['context-open-terminal', 'context-show-package-contents'],
    focusedKey: 'context-open',
  }),
  base('directory-availability', 'directory-availability', {
    requiredKeys: ['file-context-menu-actions', 'context-open', 'context-open-terminal'],
    absentKeys: ['context-open-with', 'context-show-package-contents'],
    focusedKey: 'context-open',
  }),
  base(
    'bundle-availability',
    'bundle-availability',
    isMac
      ? {
          requiredKeys: [
            'file-context-menu-actions',
            'context-open',
            'context-show-package-contents',
          ],
          absentKeys: ['context-open-with', 'context-open-terminal'],
          focusedKey: 'context-open',
        }
      : {
          requiredKeys: ['file-context-menu-actions', 'context-open', 'context-open-terminal'],
          absentKeys: ['context-open-with', 'context-show-package-contents', 'context-share'],
          focusedKey: 'context-open',
        }
  ),
  base('terminal-directory-left', 'terminal-directory-left', {
    requiredKeys: ['action-status'],
    statusIncludes: `Fixture recorded terminal launch: ${fixtureTreePath(`${documents}/Project`)}; no system action was performed`,
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('terminal-directory-right', 'terminal-directory-right', {
    settingsBeforeRun: paneSettings('left', `${downloads}/other-download.txt`),
    settingsValues: { dualPaneEnabled: true },
    requiredKeys: ['action-status'],
    statusIncludes: `Fixture recorded terminal launch: ${fixtureTreePath(`${downloads}/FixtureFolder`)}; no system action was performed`,
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('terminal-background-right', 'terminal-background-right', {
    settingsBeforeRun: {
      ...paneSettings('right'),
      dualPanePath: fixturePath(`${downloads}/Empty`),
    },
    settingsValues: { dualPaneEnabled: true },
    requiredKeys: ['action-status'],
    statusIncludes: `Fixture recorded terminal launch: ${fixtureTreePath(`${downloads}/Empty`)}; no system action was performed`,
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('background-menu-right', 'background-menu-right', {
    settingsBeforeRun: {
      ...paneSettings('right'),
      dualPanePath: fixturePath(`${downloads}/Empty`),
    },
    settingsValues: { dualPaneEnabled: true },
    requiredKeys: ['background-context-menu-actions', 'background-open-terminal'],
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('terminal-background-left', 'terminal-background-left', {
    settingsBeforeRun: { startupPath: fixturePath(`${documents}/Empty`) },
    requiredKeys: ['action-status'],
    statusIncludes: `Fixture recorded terminal launch: ${fixtureTreePath(`${documents}/Empty`)}; no system action was performed`,
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('terminal-error-feedback', 'terminal-error-feedback', {
    fixtureNativeActionError: 'terminal',
    requiredKeys: ['action-status'],
    labelsInclude: [{ key: 'action-status', includes: ['Project', 'fixture'] }],
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('share-clicked-item', 'share-clicked-item', {
    // The right pane is active and the left selection starts on Project; share must use clicked readme.txt.
    settingsBeforeRun: paneSettings('right', `${documents}/Project`),
    settingsValues: { dualPaneEnabled: true },
    requiredKeys: ['action-status'],
    statusIncludes: `Fixture recorded share target: ${fixtureTreePath(readme)}; no system action was performed`,
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('share-right-pane-item', 'share-right-pane-item', {
    // Keep the right selection on other-download.txt, then share the clicked download.txt.
    settingsBeforeRun: paneSettings('left', `${downloads}/other-download.txt`),
    settingsValues: { dualPaneEnabled: true },
    requiredKeys: ['action-status'],
    statusIncludes: `Fixture recorded share target: ${fixtureTreePath(`${downloads}/download.txt`)}; no system action was performed`,
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('share-error-feedback', 'share-error-feedback', {
    fixtureNativeActionError: 'share',
    requiredKeys: ['action-status'],
    labelsInclude: [{ key: 'action-status', includes: ['readme.txt', 'fixture'] }],
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base(
    'package-contents',
    isMac ? 'package-contents' : 'bundle-folder-left-open',
    isMac
      ? {
          present: ['entry-Contents'],
          absent: ['entry-readme.txt'],
          requiredKeys: ['path-control'],
          activeTabKey: 'tab-1',
          activeTabLabelIncludes: ['Fixture.app'],
          desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
        }
      : {
          requiredKeys: ['path-control', 'entry-Contents'],
          valuesEqual: [
            {
              key: 'breadcrumb-bar',
              equals: fixtureTreePath(packagePath),
            },
          ],
          desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
        }
  ),
  base(
    'right-pane-package-contents',
    isMac ? 'right-pane-package-contents' : 'bundle-folder-right-open',
    {
      settingsBeforeRun: {
        ...paneSettings('left'),
        startupPath: fixturePath(downloads),
        dualPanePath: fixturePath(documents),
      },
      settingsValues: { dualPaneEnabled: true },
      requiredKeys: ['dual-pane-right-header', 'dual-pane-right-entry-Contents'],
      valuesEqual: [
        {
          key: 'dual-pane-right-path-input',
          equals: fixtureTreePath(packagePath),
        },
      ],
      ...(isMac ? { present: ['entry-readme.txt'] } : {}),
      desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
    }
  ),
  base(
    'bundle-ordinary-open',
    'bundle-ordinary-open',
    isMac
      ? {
          present: ['entry-Fixture.app', 'entry-readme.txt'],
          absent: ['entry-Contents'],
          requiredKeys: ['action-status'],
          statusIncludes: `Fixture recorded app launch: ${fixtureTreePath(packagePath)}; no system action was performed`,
          desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
        }
      : {
          requiredKeys: ['path-control', 'entry-Contents'],
          valuesEqual: [
            {
              key: 'breadcrumb-bar',
              equals: fixtureTreePath(packagePath),
            },
          ],
          statusMatches: '^(?!.*(?:Fixture recorded app launch:|[Ff]ailed)).*$',
          desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
        }
  ),
  base(
    'bundle-open-error-feedback',
    'bundle-ordinary-open',
    isMac
      ? {
          fixtureNativeActionError: 'app-launch',
          present: ['entry-Fixture.app', 'entry-readme.txt'],
          absent: ['entry-Contents'],
          requiredKeys: ['action-status'],
          labelsInclude: [{ key: 'action-status', includes: ['Fixture.app', 'fixture'] }],
          desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
        }
      : {
          fixtureNativeActionError: 'app-launch',
          requiredKeys: ['path-control', 'entry-Contents'],
          valuesEqual: [
            {
              key: 'breadcrumb-bar',
              equals: fixtureTreePath(packagePath),
            },
          ],
          statusMatches: '^(?!.*(?:Fixture recorded app launch:|[Ff]ailed)).*$',
          desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
        }
  ),
  base('open-with-choice', 'open-with-choice', {
    openWithMode: 'available',
    requiredKeys: ['action-status'],
    statusIncludes: `Fixture recorded app launch: ${fixtureTreePath(readme)}; no system action was performed`,
    desktopMenuFixture: { expectedOpenWith: openWithReceipt('available') },
  }),
  base('context-menu-keyboard-focus', 'context-menu-keyboard-focus', {
    requiredKeys: ['file-context-menu-actions', 'context-open-with'],
    focusedKey: 'context-open-with',
    desktopMenuFixture: { expectedOpenWith: openWithReceipt() },
  }),
  base('open-with-keyboard-activation', 'open-with-keyboard-activation', {
    openWithMode: 'available',
    requiredKeys: ['action-status'],
    statusIncludes: `Fixture recorded app launch: ${fixtureTreePath(readme)}; no system action was performed`,
    desktopMenuFixture: { expectedOpenWith: openWithReceipt('available') },
  }),
  base('open-with-loading-narrow', 'open-with-loading-narrow', {
    openWithMode: 'delayed',
    captureAtSize: '800x500',
    requiredKeys: ['file-context-menu-actions', 'context-open-with', 'open-with-loading'],
    boundsWithin: [
      { key: 'context-open-with', container: 'browser-shell', fullyContained: true },
      { key: 'open-with-loading', container: 'browser-shell', fullyContained: true },
      { key: 'file-context-menu-actions', container: 'browser-shell', fullyContained: true },
    ],
    desktopMenuFixture: { expectedOpenWith: null },
  }),
  base('open-with-error', 'open-with-error', {
    openWithMode: 'error',
    requiredKeys: ['open-with-error'],
    desktopMenuFixture: { expectedOpenWith: openWithReceipt('error') },
  }),
  base('open-with-empty', 'open-with-empty', {
    openWithMode: 'empty',
    requiredKeys: ['open-with-empty'],
    desktopMenuFixture: { expectedOpenWith: openWithReceipt('empty') },
  }),
  base('open-with-stale-completion', 'open-with-stale-completion', {
    openWithMode: 'delayed',
    absentKeys: ['open-with-app-0', 'open-with-loading'],
    requiredKeys: ['file-context-menu-actions', 'context-open-with'],
    selected: ['entry-other.txt'],
    desktopMenuFixture: { expectedOpenWith: openWithReceipt('delayed-complete') },
  }),
  nativeMenuCase('new-folder-owner', 'new-folder-owner', {
    // Headless dispatch proves action ownership; the separate native fixture proves two-window routing.
    snapshotDirectory: 'isolated-home/Desktop',
    settingsBeforeRun: { startupPath: fixturePath(`${documents}/Project`) },
    settingsValues: { nativeMenuEnabled: true, startupPath: `${documents}/Project` },
    requiredKeys: ['entry-Menu Folder'],
    absentKeys: ['file-name-panel', 'file-action-name', 'file-action-submit'],
    selected: ['entry-Menu Folder'],
    filesystemPresent: ['isolated-home/Documents/Project/Menu Folder'],
    filesystemAbsent: ['isolated-home/Documents/Menu Folder'],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Project/Menu Folder', entries: [] },
    ],
  }),
  nativeMenuCase('view-go-owner', 'view-go-owner', {
    settingsBeforeRun: {
      nativeMenuEnabled: true,
      startupPath: `${fixturePath(`${documents}/Project`)}`,
    },
    addressValueEquals: fixturePath(documents),
    requiredKeys: ['view-column', 'column-view'],
    settingsValues: { nativeMenuEnabled: true, viewMode: 'column', startupPath: documents },
  }),
  nativeMenuCase('tools-command-palette-owner', 'tools-command-palette-owner', {
    settingsBeforeRun: { nativeMenuEnabled: true },
    requiredKeys: ['command-palette', 'command-palette-search'],
  }),
  nativeMenuCase('help-shortcuts-owner', 'help-shortcuts-owner', {
    settingsBeforeRun: { nativeMenuEnabled: true },
    requiredKeys: ['shortcuts-editor-close'],
  }),
  nativeMenuCase('preference-restart', 'preference-restart-toggle', {
    snapshotDirectory: 'isolated-home/Desktop',
    settingsBeforeRun: {
      nativeMenuEnabled: true,
      startupPath: fixturePath(`${documents}/Project`),
    },
    restartScript: 'browser-desktop-menu-preference-restart.json',
    requiredKeys: ['entry-Menu Toggle Folder'],
    settingsValues: { nativeMenuEnabled: false },
    filesystemPresent: ['isolated-home/Documents/Project/Menu Toggle Folder'],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Project/Menu Toggle Folder', entries: [] },
    ],
    restartRequiredKeys: ['settings-native-menu-toggle'],
    restartUncheckedKeys: ['settings-native-menu-toggle'],
  }),
  nativeMenuCase('text-edit-shortcut', 'text-edit-shortcut', {
    settingsBeforeRun: {
      nativeMenuEnabled: true,
      startupPath: fixturePath(`${documents}/Project`),
    },
    addressValueEquals: fixturePath(documents),
    present: ['entry-readme.txt'],
    absent: ['entry-project-only.txt'],
    requiredKeys: ['breadcrumb-bar', 'entry-readme.txt'],
    settingsValues: { nativeMenuEnabled: true },
  }),
  nativeMenuCase('disabled-keeps-browser-shortcuts', 'disabled-keeps-browser-shortcuts', {
    settingsBeforeRun: {
      nativeMenuEnabled: false,
      startupPath: fixturePath(`${documents}/Project`),
    },
    addressValueEquals: fixturePath(documents),
    present: ['entry-readme.txt'],
    absent: ['entry-project-only.txt'],
    requiredKeys: ['breadcrumb-bar', 'entry-readme.txt'],
    settingsValues: { nativeMenuEnabled: false },
  }),
  rightOwnerCase('right-pane-new-folder-owner', 'right-pane-new-folder-owner', {
    requiredKeys: ['dual-pane-right-entry-Right Menu Folder'],
    absentKeys: ['entry-Right Menu Folder'],
    filesystemPresent: ['isolated-home/Downloads/Menu Right Owner/Right Menu Folder'],
    filesystemAbsent: ['isolated-home/Documents/Menu Left Owner/Right Menu Folder'],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      {
        path: 'isolated-home/Downloads/Menu Right Owner',
        entries: ['Target', 'right-owner.txt', 'Right Menu Folder'],
      },
      { path: 'isolated-home/Downloads/Menu Right Owner/Right Menu Folder', entries: [] },
    ],
  }),
  rightOwnerCase('right-pane-new-file-owner', 'right-pane-new-file-owner', {
    requiredKeys: ['dual-pane-right-entry-Right Menu File.txt'],
    absentKeys: ['entry-Right Menu File.txt'],
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/right-owner.txt', contents: rightOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/Right Menu File.txt', contents: '' },
    ],
    filesystemAbsent: ['isolated-home/Documents/Menu Left Owner/Right Menu File.txt'],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      {
        path: 'isolated-home/Downloads/Menu Right Owner',
        entries: ['Target', 'right-owner.txt', 'Right Menu File.txt'],
      },
    ],
  }),
  rightOwnerCase('right-pane-rename-owner', 'right-pane-rename-owner', {
    requiredKeys: ['dual-pane-right-entry-Renamed Owner.txt'],
    absentKeys: ['dual-pane-right-entry-right-owner.txt', 'entry-Renamed Owner.txt'],
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/Renamed Owner.txt', contents: rightOwnerBytes },
    ],
    filesystemAbsent: ['isolated-home/Downloads/Menu Right Owner/right-owner.txt'],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      {
        path: 'isolated-home/Downloads/Menu Right Owner',
        entries: ['Target', 'Renamed Owner.txt'],
      },
    ],
  }),
  rightOwnerCase('right-pane-copy-owner', 'right-pane-copy-owner', {
    initializeRecovery: true,
    settingsValues: {
      ...rightOwnerSettingsExpected,
      dualPanePath: rightMenuOwnerTarget,
    },
    requiredKeys: ['dual-pane-right-entry-right-owner.txt'],
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/right-owner.txt', contents: rightOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/Target/right-owner.txt', contents: rightOwnerBytes },
    ],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      { path: 'isolated-home/Downloads/Menu Right Owner', entries: ['Target', 'right-owner.txt'] },
      { path: 'isolated-home/Downloads/Menu Right Owner/Target', entries: ['right-owner.txt'] },
    ],
  }),
  rightOwnerCase('right-pane-cut-owner', 'right-pane-cut-owner', {
    initializeRecovery: true,
    settingsValues: {
      ...rightOwnerSettingsExpected,
      dualPanePath: rightMenuOwnerTarget,
    },
    requiredKeys: ['dual-pane-right-entry-right-owner.txt'],
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/Target/right-owner.txt', contents: rightOwnerBytes },
    ],
    filesystemAbsent: ['isolated-home/Downloads/Menu Right Owner/right-owner.txt'],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      { path: 'isolated-home/Downloads/Menu Right Owner', entries: ['Target'] },
      { path: 'isolated-home/Downloads/Menu Right Owner/Target', entries: ['right-owner.txt'] },
    ],
  }),
  rightOwnerCase('right-pane-keyboard-folder-owner', 'keyboard-folder', {
    fixtureName: 'desktop-menu-active-pane-keyboard-folder',
    script: 'fixture:desktop-menu-active-pane-keyboard-folder.json',
    requiredKeys: ['dual-pane-right-entry-New Folder'],
    absentKeys: ['entry-New Folder', 'file-action-name'],
    selectedKeys: ['dual-pane-right-entry-New Folder'],
    filesystemPresent: ['isolated-home/Downloads/Menu Right Owner/New Folder'],
    filesystemAbsent: ['isolated-home/Documents/Menu Left Owner/New Folder'],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      {
        path: 'isolated-home/Downloads/Menu Right Owner',
        entries: ['New Folder', 'Target', 'right-owner.txt'],
      },
      { path: 'isolated-home/Downloads/Menu Right Owner/New Folder', entries: [] },
    ],
  }),
  rightOwnerCase('right-pane-palette-file-owner', 'palette-file', {
    fixtureName: 'desktop-menu-active-pane-palette-file',
    script: 'fixture:desktop-menu-active-pane-palette-file.json',
    requiredKeys: ['dual-pane-right-entry-Palette Created.txt', 'action-status'],
    absentKeys: ['entry-Palette Created.txt', 'command-palette', 'file-name-panel'],
    statusIncludes: 'Rename completed',
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/right-owner.txt', contents: rightOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/Palette Created.txt', contents: '' },
    ],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      {
        path: 'isolated-home/Downloads/Menu Right Owner',
        entries: ['Palette Created.txt', 'Target', 'right-owner.txt'],
      },
    ],
  }),
  rightOwnerCase('right-pane-keyboard-copy-owner', 'keyboard-copy', {
    fixtureName: 'desktop-menu-active-pane-keyboard-copy',
    script: 'fixture:desktop-menu-active-pane-keyboard-copy.json',
    initializeRecovery: true,
    settingsValues: {
      ...rightOwnerSettingsExpected,
      dualPanePath: rightMenuOwnerTarget,
    },
    requiredKeys: ['dual-pane-right-entry-right-owner.txt'],
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/right-owner.txt', contents: rightOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/Target/right-owner.txt', contents: rightOwnerBytes },
    ],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      { path: 'isolated-home/Downloads/Menu Right Owner', entries: ['Target', 'right-owner.txt'] },
      { path: 'isolated-home/Downloads/Menu Right Owner/Target', entries: ['right-owner.txt'] },
    ],
  }),
  rightOwnerCase('right-pane-keyboard-cut-owner', 'keyboard-cut', {
    fixtureName: 'desktop-menu-active-pane-keyboard-cut',
    script: 'fixture:desktop-menu-active-pane-keyboard-cut.json',
    initializeRecovery: true,
    settingsValues: {
      ...rightOwnerSettingsExpected,
      dualPanePath: rightMenuOwnerTarget,
    },
    requiredKeys: ['dual-pane-right-entry-right-owner.txt'],
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/Target/right-owner.txt', contents: rightOwnerBytes },
    ],
    filesystemAbsent: ['isolated-home/Downloads/Menu Right Owner/right-owner.txt'],
    directoryEntriesEquals: [
      { path: 'isolated-home/Documents/Menu Left Owner', entries: ['left-owner.txt'] },
      { path: 'isolated-home/Downloads/Menu Right Owner', entries: ['Target'] },
      { path: 'isolated-home/Downloads/Menu Right Owner/Target', entries: ['right-owner.txt'] },
    ],
  }),
  rightOwnerCase('right-pane-keyboard-properties-owner', 'keyboard-properties', {
    fixtureName: 'desktop-menu-active-pane-keyboard-properties',
    script: 'fixture:desktop-menu-active-pane-keyboard-properties.json',
    requiredKeys: ['properties-panel', 'properties-header', 'property-name'],
    labelsEqual: [{ key: 'property-name', equals: 'right-owner.txt' }],
    labelsInclude: [{ key: 'properties-panel', includes: ['right-owner.txt'] }],
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/right-owner.txt', contents: rightOwnerBytes },
    ],
  }),
  rightOwnerCase('right-pane-local-search-owner', 'local-search', {
    fixtureName: 'desktop-menu-active-pane-local-search',
    script: 'fixture:desktop-menu-active-pane-local-search.json',
    requiredKeys: ['file-search-panel', 'search-result-0'],
    labelsInclude: [
      { key: 'search-result-0', includes: ['right-owner.txt', 'Current folder'] },
    ],
    labelsExclude: [{ key: 'search-result-0', excludes: ['Outside current folder'] }],
    filesystem: [
      { path: 'isolated-home/Documents/Menu Left Owner/left-owner.txt', contents: leftOwnerBytes },
      { path: 'isolated-home/Downloads/Menu Right Owner/right-owner.txt', contents: rightOwnerBytes },
    ],
  }),
];
