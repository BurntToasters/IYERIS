// Failure inventory and acceptance cases cover disabled controls, persistence across restart,
// settings reachability, and hidden tab actions before production changes are evaluated.

const base = 'isolated-home/Documents';
const downloads = 'isolated-home/Downloads';
const project = `${base}/Project`;
const fixturePath = (path) => `<fixture-root>/${path}`;

function savedTab(id, path, history, historyIndex = history.length - 1, selectedItems = []) {
  return {
    id,
    path: fixturePath(path),
    history: history.map(fixturePath),
    historyIndex,
    selectedItems: selectedItems.map(fixturePath),
    scrollPosition: 0,
  };
}

const seededState = {
  activeTabId: 'tab-2',
  tabs: [
    savedTab('tab-1', base, [base]),
    savedTab('tab-2', project, [base, project], 1, [`${project}/nested.txt`]),
  ],
};

const seededExpected = {
  activeTabId: 'tab-2',
  tabs: [
    { id: 'tab-1', path: base, history: [base], historyIndex: 0, selectedItems: [] },
    {
      id: 'tab-2',
      path: project,
      history: [base, project],
      historyIndex: 1,
      selectedItems: [`${project}/nested.txt`],
    },
  ],
};

const fixtureSettings = {
  startupPath: fixturePath(base),
  enableTabs: false,
  tabState: seededState,
};

export default [
  {
    name: 'browser-tabs-preference-disabled-save-restart-restore',
    fixtureIsolatedProfile: true,
    script: 'browser-tabs-preference-disabled-save.json',
    settingsBeforeRun: fixtureSettings,
    captureAtSize: '1200x800',
    addressValueEquals: fixturePath(downloads),
    requiredKeys: [
      'settings-open',
      'settings-panel',
      'settings-enable-tabs-toggle',
      'settings-category-startup-panel',
    ],
    absentKeys: ['tab-new', 'tab-1', 'tab-2', 'settings-hidden-toggle'],
    uncheckedKeys: ['settings-enable-tabs-toggle'],
    tabState: seededExpected,
    tabIds: ['tab-1', 'tab-2'],
    settingsValues: {
      enableTabs: false,
      showHiddenFiles: true,
      startupPath: downloads,
    },
    restartScript: 'browser-tabs-preference-restart-enable.json',
    restartCaptureAtSize: '1200x800',
    restartRequiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'entry-nested.txt'],
    restartAbsentKeys: ['settings-panel'],
    restartActiveTabKey: 'tab-2',
    restartAddressValueEquals: fixturePath(project),
    restartLabelsInclude: [{ key: 'tab-2', includes: ['Project', 'nested.txt'] }],
    restartSettingsValues: {
      enableTabs: true,
      showHiddenFiles: true,
      startupPath: project,
    },
    restartTabState: seededExpected,
    restartSelectedKeys: ['entry-nested.txt'],
  },
  {
    name: 'browser-tabs-preference-disabled-context-action',
    fixtureIsolatedProfile: true,
    script: 'browser-tabs-preference-context-disabled.json',
    settingsBeforeRun: fixtureSettings,
    requiredKeys: ['file-context-menu', 'context-open', 'context-properties'],
    absentKeys: ['context-open-in-new-tab', 'tab-new', 'tab-1', 'tab-2'],
    tabState: seededExpected,
    tabIds: ['tab-1', 'tab-2'],
  },
  {
    name: 'browser-tabs-preference-reenable-closes-disabled-search',
    fixtureIsolatedProfile: true,
    script: 'browser-tabs-preference-reenable-search.json',
    settingsBeforeRun: fixtureSettings,
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'entry-nested.txt'],
    absentKeys: ['settings-panel', 'file-search-panel', 'search-result-0', 'search-empty'],
    activeTabKey: 'tab-2',
    addressValueEquals: fixturePath(project),
    tabState: seededExpected,
    tabIds: ['tab-1', 'tab-2'],
  },
  {
    name: 'browser-tabs-preference-keyboard-toggle-narrow',
    fixtureIsolatedProfile: true,
    script: 'browser-tabs-preference-toggle-keyboard-narrow.json',
    settingsBeforeRun: fixtureSettings,
    captureAtSize: '640x480',
    requiredKeys: [
      'settings-panel',
      'settings-tabs-controls',
      'settings-enable-tabs-toggle',
      'tab-strip',
      'tab-1',
      'tab-2',
      'entry-nested.txt',
    ],
    checkedKeys: ['settings-enable-tabs-toggle'],
    focusedKey: 'settings-enable-tabs-toggle',
    boundsWithinViewport: [
      'settings-panel',
      'settings-tabs-controls',
      'settings-enable-tabs-toggle',
    ],
    activeTabKey: 'tab-2',
    addressValueEquals: fixturePath(project),
    tabState: seededExpected,
    tabIds: ['tab-1', 'tab-2'],
    settingsValues: { enableTabs: true, startupPath: project },
  },
  {
    name: 'browser-tabs-preference-disabled-shortcut-palette',
    fixtureIsolatedProfile: true,
    script: 'browser-tabs-preference-shortcut-disabled.json',
    settingsBeforeRun: {
      ...fixtureSettings,
      shortcuts: { 'new-tab': ['Meta', 'Shift', 'N'] },
    },
    requiredKeys: ['command-palette', 'command-palette-search', 'command-empty'],
    absentKeys: ['command-result-new-tab', 'tab-new', 'tab-3'],
    tabState: seededExpected,
    tabIds: ['tab-1', 'tab-2'],
  },
  {
    name: 'browser-tabs-preference-enabled-remapped-shortcut',
    fixtureIsolatedProfile: true,
    script: 'browser-tabs-preference-shortcut-enabled.json',
    settingsBeforeRun: {
      startupPath: fixturePath(base),
      enableTabs: true,
      shortcuts: { 'new-tab': ['Meta', 'Shift', 'N'] },
      tabState: seededState,
    },
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'tab-3'],
    absentKeys: ['settings-panel'],
    activeTabKey: 'tab-3',
    addressValueEquals: fixturePath(project),
    tabIds: ['tab-1', 'tab-2', 'tab-3'],
    tabState: {
      activeTabId: 'tab-3',
      tabs: [
        ...seededExpected.tabs,
        { id: 'tab-3', path: project, history: [project], historyIndex: 0, selectedItems: [] },
      ],
    },
  },
  {
    name: 'browser-tabs-preference-enabled-context-open',
    fixtureIsolatedProfile: true,
    script: 'browser-tabs-preference-context-enabled.json',
    settingsBeforeRun: {
      startupPath: fixturePath(base),
      enableTabs: true,
      tabState: {
        activeTabId: 'tab-1',
        tabs: [savedTab('tab-1', base, [base])],
      },
    },
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'entry-nested.txt'],
    activeTabKey: 'tab-2',
    addressValueEquals: fixturePath(project),
    tabState: {
      activeTabId: 'tab-2',
      tabs: [
        { id: 'tab-1', path: base, history: [base], historyIndex: 0, selectedItems: [project] },
        { id: 'tab-2', path: project, history: [project], historyIndex: 0, selectedItems: [] },
      ],
    },
    tabIds: ['tab-1', 'tab-2'],
  },
];
