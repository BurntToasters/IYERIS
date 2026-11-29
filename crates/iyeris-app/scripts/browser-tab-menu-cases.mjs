const documents = 'isolated-home/Documents';
const downloads = 'isolated-home/Downloads';
const desktop = 'isolated-home/Desktop';

const tab = (
  id,
  path,
  history = [path],
  historyIndex = history.length - 1,
  selectedItems = []
) => ({
  id,
  path,
  history,
  historyIndex,
  selectedItems,
});

const standardTabs = [
  tab('tab-1', documents),
  tab('tab-2', downloads, [documents, downloads], 1, ['isolated-home/Downloads/download.txt']),
  tab('tab-3', desktop, [downloads, desktop], 1),
];

const boundedRestoreIds = [...Array.from({ length: 11 }, (_, index) => `tab-${12 - index}`)];
const createdTabIds = Array.from({ length: 12 }, (_, index) => `tab-${index + 1}`);

export default [
  {
    name: 'browser-tab-menu-pointer',
    script: 'browser-tab-menu-pointer.json',
    roles: {
      'tab-context-menu': 'menu',
      'tab-menu-close': 'menu-item',
      'tab-menu-close-others': 'menu-item',
      'tab-menu-close-right': 'menu-item',
      'tab-menu-duplicate': 'menu-item',
    },
    requiredKeys: [
      'tab-context-menu',
      'tab-menu-close',
      'tab-menu-close-others',
      'tab-menu-close-right',
      'tab-menu-duplicate',
    ],
    enabledKeys: [
      'tab-menu-close',
      'tab-menu-close-others',
      'tab-menu-close-right',
      'tab-menu-duplicate',
    ],
    focusedKey: 'tab-menu-close',
    tabState: { activeTabId: 'tab-1', tabs: standardTabs },
  },
  {
    name: 'browser-tab-menu-keyboard-focus',
    script: 'browser-tab-menu-keyboard-focus.json',
    requiredKeys: [
      'tab-context-menu',
      'tab-menu-close',
      'tab-menu-close-others',
      'tab-menu-close-right',
      'tab-menu-duplicate',
    ],
    enabledKeys: [
      'tab-menu-close',
      'tab-menu-close-others',
      'tab-menu-close-right',
      'tab-menu-duplicate',
    ],
    focusedKey: 'tab-menu-close',
    tabState: {
      activeTabId: 'tab-1',
      tabs: [tab('tab-1', documents), tab('tab-2', documents)],
    },
  },
  {
    name: 'browser-tab-menu-keyboard',
    script: 'browser-tab-menu-keyboard.json',
    absentKeys: [
      'tab-context-menu',
      'tab-menu-close',
      'tab-menu-close-others',
      'tab-menu-close-right',
      'tab-menu-duplicate',
    ],
    tabIds: ['tab-1'],
    activeTabKey: 'tab-1',
    tabState: { activeTabId: 'tab-1', tabs: [tab('tab-1', documents)] },
  },
  {
    name: 'browser-tab-menu-disabled-single',
    script: 'browser-tab-menu-disabled-single.json',
    requiredKeys: [
      'tab-context-menu',
      'tab-menu-close',
      'tab-menu-close-others',
      'tab-menu-close-right',
      'tab-menu-duplicate',
    ],
    disabledKeys: ['tab-menu-close', 'tab-menu-close-others', 'tab-menu-close-right'],
    enabledKeys: ['tab-menu-duplicate'],
    focusedKey: 'tab-menu-duplicate',
  },
  {
    name: 'browser-tab-menu-dismiss',
    script: 'browser-tab-menu-dismiss.json',
    absentKeys: [
      'tab-context-menu',
      'tab-menu-close',
      'tab-menu-close-others',
      'tab-menu-close-right',
      'tab-menu-duplicate',
    ],
    focusedKey: 'tab-1',
    activeTabKey: 'tab-1',
  },
  {
    name: 'browser-tab-menu-close-others-restore',
    script: 'browser-tab-menu-close-others-restore.json',
    tabIds: ['tab-2', 'tab-3', 'tab-1'],
    activeTabKey: 'tab-1',
    tabLabelsInclude: [{ key: 'tab-2', includes: ['Downloads', 'selected download.txt'] }],
    tabState: {
      activeTabId: 'tab-1',
      tabs: [standardTabs[1], standardTabs[2], standardTabs[0]],
    },
  },
  {
    name: 'browser-tab-menu-close-right',
    script: 'browser-tab-menu-close-right.json',
    tabIds: ['tab-1', 'tab-2'],
    activeTabKey: 'tab-2',
    activeTabLabelIncludes: ['Downloads', 'selected download.txt'],
    tabState: { activeTabId: 'tab-2', tabs: standardTabs.slice(0, 2) },
  },
  {
    name: 'browser-tab-menu-duplicate',
    script: 'browser-tab-menu-duplicate.json',
    tabIds: ['tab-1', 'tab-2', 'tab-3', 'tab-4'],
    activeTabKey: 'tab-4',
    activeTabLabelIncludes: ['Desktop'],
    tabState: {
      activeTabId: 'tab-4',
      tabs: [...standardTabs, tab('tab-4', desktop)],
    },
  },
  {
    name: 'browser-tab-menu-restore-bound',
    script: 'browser-tab-menu-restore-bound.json',
    tabIds: boundedRestoreIds,
    activeTabKey: 'tab-2',
    activeTabLabelIncludes: ['Documents'],
    tabState: {
      activeTabId: 'tab-2',
      tabs: boundedRestoreIds.map((id) => tab(id, documents)),
    },
  },
  {
    name: 'browser-tab-menu-active-visible',
    script: 'browser-tab-menu-active-visible.json',
    tabIds: createdTabIds,
    activeTabKey: 'tab-12',
    focusedKey: 'tab-new',
    visibleWithin: [{ key: 'tab-12', container: 'browser-tabs' }],
    boundsWithin: [{ key: 'tab-12', container: 'browser-tabs', fullyContained: true }],
    tabState: {
      activeTabId: 'tab-12',
      tabs: createdTabIds.map((id) => tab(id, documents)),
    },
  },
];
