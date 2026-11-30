// E2E failure modes were recorded before native scroll implementation changes:
// 1. Switching tabs drops or cross-applies list offsets.
// 2. Grid and list offsets leak into each other.
// 3. New and reopened tabs inherit an existing tab's offset instead of starting at zero.
// 4. Navigation retains the old directory offset, or an old tab listing wins a delayed race.
// 5. Saved offsets do not reach the fixture profile, or restart restores another tab or position.
// 6. Saved offsets are not clamped to the current viewport maximum.
// 7. Home sections share another tab's offset or restore before Home's asynchronous load finishes.

const fixtureBase = 'isolated-home/TabScroll';
const mainPath = `${fixtureBase}/Main`;
const nestedPath = `${fixtureBase}/Nested`;
const slowPath = `${fixtureBase}/Slow`;
const fastPath = `${fixtureBase}/Fast`;
const fixturePath = (relative) => `<fixture-root>/${relative}`;
const filePath = (directory, index) => `${directory}/file-${String(index).padStart(5, '0')}.txt`;

function tab(id, relativePath, options = {}) {
  const { scrollPosition, selectedItems = [], ...expectations } = options;
  return {
    id,
    path: relativePath,
    history: [relativePath],
    historyIndex: 0,
    selectedItems,
    ...expectations,
  };
}

function seedTab(id, relativePath, { scrollPosition = 0, selectedItems = [] } = {}) {
  const absolutePath = relativePath === 'iyeris://home' ? relativePath : fixturePath(relativePath);
  return {
    id,
    path: absolutePath,
    history: [absolutePath],
    historyIndex: 0,
    selectedItems: selectedItems.map((item) => fixturePath(item)),
    scrollPosition,
  };
}

function switchTabs(activeTabId, firstMinimum, secondMinimum) {
  return {
    activeTabId,
    tabs: [
      tab('tab-1', mainPath, { scrollPositionAtLeast: firstMinimum }),
      tab('tab-2', mainPath, { scrollPositionAtLeast: secondMinimum }),
    ],
  };
}

function listSwitchCase(name, script, activeTabKey, minimum, visibleEntry) {
  const firstMinimum = 350;
  const secondMinimum = 900;
  return {
    name,
    fixtureName: 'tab-scroll-fixture',
    script,
    requiresMac: true,
    fixtureIsolatedProfile: true,
    settingsBeforeRun: {
      startupPath: fixturePath(mainPath),
      viewMode: 'list',
    },
    captureAtSize: '1200x800',
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'file-list-viewport', visibleEntry],
    activeTabKey,
    tabIds: ['tab-1', 'tab-2'],
    tabState: switchTabs(activeTabKey, firstMinimum, secondMinimum),
    scrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'vertical', minimum }],
    scrollOffsetAtMost: [{ key: 'file-list-viewport', axis: 'vertical', maximum: minimum + 700 }],
    visibleWithin: [{ key: visibleEntry, container: 'file-list-viewport' }],
  };
}

const homeRecents = Array.from(
  { length: 12 },
  (_, index) => `isolated-home/Documents/home-scroll-${String(index).padStart(2, '0')}.txt`
);

export default [
  {
    ...listSwitchCase(
      'browser-tab-scroll-list-first',
      'browser-tab-scroll-list-first.json',
      'tab-1',
      350,
      'entry-file-00020.txt'
    ),
    restartScript: 'browser-tab-scroll-restart.json',
    restartSize: '1200x800',
    restartCaptureAtSize: '1200x800',
    restartAddressValueEquals: `<fixture-root>/${mainPath}`,
    restartActiveTabKey: 'tab-1',
    restartRequiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'file-list-viewport', 'entry-file-00020.txt'],
    restartScrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'vertical', minimum: 350 }],
    restartScrollOffsetAtMost: [{ key: 'file-list-viewport', axis: 'vertical', maximum: 1050 }],
    restartVisibleWithin: [{ key: 'entry-file-00020.txt', container: 'file-list-viewport' }],
  },
  listSwitchCase(
    'browser-tab-scroll-list-second',
    'browser-tab-scroll-list-second.json',
    'tab-2',
    900,
    'entry-file-00045.txt'
  ),
  {
    name: 'browser-tab-scroll-grid',
    fixtureName: 'tab-scroll-fixture',
    script: 'browser-tab-scroll-grid.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    settingsBeforeRun: {
      startupPath: fixturePath(mainPath),
      viewMode: 'grid',
    },
    captureAtSize: '1200x800',
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'file-grid-viewport', 'entry-file-00030.txt'],
    activeTabKey: 'tab-1',
    tabIds: ['tab-1', 'tab-2'],
    roles: { 'entry-file-00020.txt': 'grid-cell' },
    tabState: switchTabs('tab-1', 350, 900),
    scrollOffsetAtLeast: [{ key: 'file-grid-viewport', axis: 'vertical', minimum: 350 }],
    scrollOffsetAtMost: [{ key: 'file-grid-viewport', axis: 'vertical', maximum: 1000 }],
    visibleWithin: [{ key: 'entry-file-00030.txt', container: 'file-grid-viewport' }],
    restartScript: 'browser-tab-scroll-restart.json',
    restartSize: '800x500',
    restartCaptureAtSize: '800x500',
    restartAddressValueEquals: `<fixture-root>/${mainPath}`,
    restartActiveTabKey: 'tab-1',
    restartRequiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'file-grid-viewport', 'entry-file-00020.txt'],
    restartScrollOffsetAtLeast: [{ key: 'file-grid-viewport', axis: 'vertical', minimum: 350 }],
    restartScrollOffsetAtMost: [{ key: 'file-grid-viewport', axis: 'vertical', maximum: 1000 }],
    restartVisibleWithin: [{ key: 'entry-file-00020.txt', container: 'file-grid-viewport' }],
  },
  {
    name: 'browser-tab-scroll-list-grid-shared-offset',
    fixtureName: 'tab-scroll-fixture',
    script: 'browser-tab-scroll-list-grid.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    settingsBeforeRun: {
      startupPath: fixturePath(mainPath),
      viewMode: 'list',
    },
    captureAtSize: '1200x800',
    requiredKeys: ['tab-strip', 'tab-1', 'file-list-viewport', 'entry-file-00045.txt'],
    activeTabKey: 'tab-1',
    tabIds: ['tab-1'],
    tabState: {
      activeTabId: 'tab-1',
      tabs: [tab('tab-1', mainPath, { scrollPositionAtLeast: 900 })],
    },
    scrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'vertical', minimum: 900 }],
    visibleWithin: [{ key: 'entry-file-00045.txt', container: 'file-list-viewport' }],
  },
  {
    name: 'browser-tab-scroll-new-and-reopened',
    fixtureName: 'tab-scroll-fixture',
    script: 'browser-tab-scroll-new-and-reopened.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    settingsBeforeRun: {
      startupPath: fixturePath(mainPath),
      viewMode: 'list',
    },
    captureAtSize: '1200x800',
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'file-list-viewport', 'entry-file-00000.txt'],
    activeTabKey: 'tab-2',
    tabIds: ['tab-1', 'tab-2'],
    tabState: {
      activeTabId: 'tab-2',
      tabs: [
        tab('tab-1', mainPath, { scrollPositionAtLeast: 350 }),
        tab('tab-2', mainPath, { scrollPositionAtMost: 1 }),
      ],
    },
    scrollOffsetAtMost: [{ key: 'file-list-viewport', axis: 'vertical', maximum: 1 }],
    visibleWithin: [{ key: 'entry-file-00000.txt', container: 'file-list-viewport' }],
  },
  {
    name: 'browser-tab-scroll-navigation-reset',
    fixtureName: 'tab-scroll-fixture',
    script: 'browser-tab-scroll-navigation-reset.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    settingsBeforeRun: {
      startupPath: fixturePath(nestedPath),
      viewMode: 'list',
    },
    captureAtSize: '1200x800',
    addressValueEquals: `<fixture-root>/${nestedPath}`,
    requiredKeys: ['file-list-viewport', 'entry-nested-00000.txt'],
    present: ['entry-nested-00000.txt'],
    tabState: {
      activeTabId: 'tab-1',
      tabs: [
        { ...tab('tab-1', nestedPath, { scrollPositionAtMost: 1 }), history: [nestedPath, fixtureBase] },
      ],
    },
    scrollOffsetAtMost: [{ key: 'file-list-viewport', axis: 'vertical', maximum: 1 }],
    visibleWithin: [{ key: 'entry-nested-00000.txt', container: 'file-list-viewport' }],
  },
  {
    name: 'browser-tab-scroll-stale-listing',
    fixtureName: 'tab-scroll-stale',
    script: 'browser-tab-scroll-stale-listing.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    fixtureListingDelay: true,
    settingsBeforeRun: {
      startupPath: fixturePath(slowPath),
      viewMode: 'list',
      tabState: {
        activeTabId: 'tab-1',
        tabs: [seedTab('tab-1', slowPath), seedTab('tab-2', fastPath)],
      },
    },
    captureAtSize: '1200x800',
    addressValueEquals: `<fixture-root>/${fastPath}`,
    activeTabKey: 'tab-2',
    tabIds: ['tab-1', 'tab-2'],
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'file-list-viewport', 'entry-fast-only.txt'],
    present: ['entry-fast-only.txt'],
    absent: ['entry-slow-only.txt'],
    tabState: {
      activeTabId: 'tab-2',
      tabs: [
        tab('tab-1', slowPath, { scrollPositionAtMost: 1 }),
        tab('tab-2', fastPath, { scrollPositionAtMost: 1 }),
      ],
    },
    scrollOffsetAtMost: [{ key: 'file-list-viewport', axis: 'vertical', maximum: 1 }],
  },
  {
    name: 'browser-tab-scroll-same-path-watcher-refresh',
    fixtureName: 'tab-scroll-watcher',
    script: 'browser-tab-scroll-watcher.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    externalWatcher: true,
    watcherMutation: 'tab-scroll-late-sibling',
    settingsBeforeRun: {
      startupPath: fixturePath('isolated-home/Documents'),
      viewMode: 'list',
    },
    captureAtSize: '1200x800',
    addressValueEquals: `<fixture-root>/isolated-home/Documents`,
    requiredKeys: [
      'tab-strip',
      'tab-1',
      'file-list-viewport',
      'entry-watch-00030.txt',
    ],
    present: ['entry-watch-00030-late.txt'],
    scrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'vertical', minimum: 350 }],
    visibleWithin: [{ key: 'entry-watch-00030.txt', container: 'file-list-viewport' }],
  },
  {
    name: 'browser-tab-scroll-restart-seeded',
    fixtureName: 'tab-scroll-fixture',
    script: 'browser-tab-scroll-restart.json',
    restartScript: 'browser-tab-scroll-restart.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    settingsBeforeRun: {
      startupPath: fixturePath(mainPath),
      viewMode: 'list',
      tabState: {
        activeTabId: 'tab-2',
        tabs: [
          seedTab('tab-1', nestedPath),
          seedTab('tab-2', mainPath, {
            scrollPosition: 850,
            selectedItems: [filePath(mainPath, 120)],
          }),
        ],
      },
    },
    captureAtSize: '1200x800',
    restartSize: '800x500',
    restartCaptureAtSize: '800x500',
    activeTabKey: 'tab-2',
    tabIds: ['tab-1', 'tab-2'],
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'file-list-viewport', 'entry-file-00030.txt'],
    addressValueEquals: `<fixture-root>/${mainPath}`,
    tabState: {
      activeTabId: 'tab-2',
      tabs: [
        tab('tab-1', nestedPath, { scrollPositionAtMost: 1 }),
        tab('tab-2', mainPath, {
          scrollPositionAtLeast: 600,
          scrollPositionAtMost: 1200,
          selectedItems: [filePath(mainPath, 120)],
        }),
      ],
    },
    scrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'vertical', minimum: 600 }],
    scrollOffsetAtMost: [{ key: 'file-list-viewport', axis: 'vertical', maximum: 1200 }],
    visibleWithin: [{ key: 'entry-file-00030.txt', container: 'file-list-viewport' }],
    restartAddressValueEquals: `<fixture-root>/${mainPath}`,
    restartActiveTabKey: 'tab-2',
    restartRequiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'file-list-viewport', 'entry-file-00030.txt'],
    restartScrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'vertical', minimum: 600 }],
    restartScrollOffsetAtMost: [{ key: 'file-list-viewport', axis: 'vertical', maximum: 1200 }],
    restartVisibleWithin: [{ key: 'entry-file-00030.txt', container: 'file-list-viewport' }],
  },
  {
    name: 'browser-tab-scroll-clamps-after-resize',
    fixtureName: 'tab-scroll-fixture',
    script: 'browser-tab-scroll-clamp.json',
    restartScript: 'browser-tab-scroll-clamp.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    settingsBeforeRun: {
      startupPath: fixturePath(mainPath),
      viewMode: 'list',
      tabState: {
        activeTabId: 'tab-1',
        tabs: [seedTab('tab-1', mainPath, { scrollPosition: 1_000_000 })],
      },
    },
    captureAtSize: '800x500',
    restartSize: '1200x800',
    restartCaptureAtSize: '1200x800',
    activeTabKey: 'tab-1',
    addressValueEquals: `<fixture-root>/${mainPath}`,
    requiredKeys: ['file-list-viewport', 'entry-file-00159.txt'],
    scrollAtMaximum: [{ key: 'file-list-viewport', axis: 'vertical', tolerance: 1 }],
    visibleWithin: [{ key: 'entry-file-00159.txt', container: 'file-list-viewport' }],
    restartAddressValueEquals: `<fixture-root>/${mainPath}`,
    restartActiveTabKey: 'tab-1',
    restartRequiredKeys: ['file-list-viewport', 'entry-file-00159.txt'],
    restartScrollAtMaximum: [{ key: 'file-list-viewport', axis: 'vertical', tolerance: 1 }],
    restartVisibleWithin: [{ key: 'entry-file-00159.txt', container: 'file-list-viewport' }],
  },
  {
    name: 'browser-tab-scroll-home-switch',
    fixtureName: 'home-tab-scroll',
    script: 'browser-tab-scroll-home.json',
    restartScript: 'browser-tab-scroll-home-restart.json',
    requiresMac: true,
    fixtureIsolatedProfile: true,
    fixtureHomeDelay: true,
    settingsBeforeRun: {
      startupPath: 'iyeris://home',
      recentFiles: homeRecents.map(fixturePath),
      tabState: {
        activeTabId: 'tab-1',
        tabs: [seedTab('tab-1', 'iyeris://home')],
      },
    },
    captureAtSize: '800x500',
    restartSize: '800x500',
    restartCaptureAtSize: '800x500',
    activeTabKey: 'tab-1',
    addressValueEquals: 'Home',
    requiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'home-sections', 'home-recent-1'],
    tabIds: ['tab-1', 'tab-2'],
    tabState: {
      activeTabId: 'tab-1',
      tabs: [
        tab('tab-1', 'iyeris://home', { scrollPositionAtLeast: 240 }),
        tab('tab-2', 'iyeris://home', { scrollPositionAtLeast: 100 }),
      ],
    },
    scrollOffsetAtLeast: [{ key: 'home-sections', axis: 'vertical', minimum: 240 }],
    visibleWithin: [{ key: 'home-recent-1', container: 'home-sections' }],
    restartAddressValueEquals: 'Home',
    restartActiveTabKey: 'tab-1',
    restartRequiredKeys: ['tab-strip', 'tab-1', 'tab-2', 'home-sections', 'home-recent-1'],
    restartScrollOffsetAtLeast: [{ key: 'home-sections', axis: 'vertical', minimum: 240 }],
    restartVisibleWithin: [{ key: 'home-recent-1', container: 'home-sections' }],
  },
];
