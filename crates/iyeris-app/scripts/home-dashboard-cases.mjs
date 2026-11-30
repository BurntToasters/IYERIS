// Home E2E failure modes, written before production changes:
// 1. Home opens the physical Home Folder or a fake filesystem path instead of the synthetic route.
// 2. Home quick access ignores imported ordering/visibility or points outside the isolated fixture.
// 3. Recent files and bookmarks are labels only, resolve stale paths, or fail to navigate through browser history.
// 4. Drives are enumerated from the host during fixture runs, or omit usage when available.
// 5. A Home or directory completion from an older route/tab replaces the current view.
// 6. Back/Forward, Go Home, or a saved Home tab loses the synthetic route across navigation or restart.
// 7. Home setting changes fail to persist in home-settings.v4.json, overwrite unrelated settings, or alter v3 data.
// 8. Selecting a Home row triggers a file action on the synthetic URI or leaves selection tied to a stale route.
// 9. Labels repeat path leaves or marks lack distinct, accessible, theme-aware meanings.
// 10. Cards fail to wrap, clip compact or large text, or lose focus, ordering or navigation.
// 11. Same-name bookmarks omit distinguishing locations, paths, or destinations at narrow widths.

const quickAccessLabels = {
  downloads: 'Downloads',
  documents: 'Documents',
  userhome: 'Home Folder',
  desktop: 'Desktop',
  pictures: 'Pictures',
  music: 'Music',
  videos: 'Videos',
};
const quickAccessIds = Object.keys(quickAccessLabels);
const quickAccessPresentationKeys = quickAccessIds.flatMap((id) => [
  `home-quick-access-${id}`,
]);
const quickAccessRenderedKeys = quickAccessIds.flatMap((id) => [
  `home-quick-access-icon-${id}`,
  `home-quick-access-label-${id}`,
]);
const quickAccessPresentationRoles = Object.fromEntries(
  quickAccessIds.map((id) => [`home-quick-access-${id}`, 'button'])
);
const quickAccessPresentationLabels = quickAccessIds.map((id) => ({
  key: `home-quick-access-${id}`,
  equals: `Open ${quickAccessLabels[id]} folder`,
}));
const quickAccessCardsVisibleWithin = quickAccessIds.map((id) => ({
  key: `home-quick-access-${id}`,
  container: 'home-quick-access-cards',
  fullyVisible: true,
}));

const homeDashboardCases = [
  {
    name: 'home-quick-access-card-presentation-standard',
    fixtureName: 'home-quick-access-card-presentation-standard',
    script: 'browser-home-quick-access-card-presentation.json',
    captureAtSize: '800x900',
    addressValueEquals: 'Home',
    requiredKeys: ['home-dashboard', 'home-quick-access-cards', ...quickAccessPresentationKeys],
    requiredElementKeys: quickAccessRenderedKeys,
    roles: quickAccessPresentationRoles,
    labelsEqual: quickAccessPresentationLabels,
    visibleWithin: quickAccessCardsVisibleWithin,
  },
  {
    name: 'home-quick-access-card-presentation-wide',
    fixtureName: 'home-quick-access-card-presentation-wide',
    script: 'browser-home-quick-access-card-presentation.json',
    captureAtSize: '1200x800',
    addressValueEquals: 'Home',
    requiredKeys: ['home-dashboard', 'home-quick-access-cards', ...quickAccessPresentationKeys],
    requiredElementKeys: quickAccessRenderedKeys,
    roles: quickAccessPresentationRoles,
    labelsEqual: quickAccessPresentationLabels,
    visibleWithin: quickAccessCardsVisibleWithin,
  },
  {
    name: 'home-quick-access-card-presentation-narrow-large-text',
    fixtureName: 'home-quick-access-card-presentation-narrow-large-text',
    script: 'browser-home-quick-access-card-presentation.json',
    settingsBeforeRun: { largeText: true },
    captureAtSize: '520x900',
    addressValueEquals: 'Home',
    requiredKeys: ['home-dashboard', 'home-quick-access-cards', ...quickAccessPresentationKeys],
    requiredElementKeys: quickAccessRenderedKeys,
    roles: quickAccessPresentationRoles,
    labelsEqual: quickAccessPresentationLabels,
    visibleWithin: quickAccessCardsVisibleWithin,
    boundsWithinViewport: [
      'home-quick-access-downloads',
      'home-quick-access-documents',
    ],
  },
  {
    name: 'home-quick-access-card-presentation-compact',
    fixtureName: 'home-quick-access-card-presentation-compact',
    script: 'browser-home-quick-access-card-compact.json',
    captureAtSize: '800x900',
    addressValueEquals: 'Home',
    requiredKeys: ['home-dashboard', 'home-quick-access-cards', ...quickAccessPresentationKeys],
    requiredElementKeys: quickAccessRenderedKeys,
    roles: quickAccessPresentationRoles,
    labelsEqual: quickAccessPresentationLabels,
    visibleWithin: quickAccessCardsVisibleWithin,
    homeSettingsValues: { compactCards: true },
  },
  {
    name: 'home-dashboard',
    script: 'fixture:home-dashboard.json',
    requiredKeys: [
      'home-dashboard',
      'home-quick-access',
      'home-recents',
      'home-bookmarks',
      'home-drives',
      'home-quick-access-downloads',
      'home-recent-0',
      'home-bookmark-0',
      'home-drive-0',
      'home-drive-usage-0',
      'location-home',
      'location-userhome',
      'home-quick-access-documents',
      'home-quick-access-userhome',
      'file-more-actions',
    ],
    addressValueEquals: 'Home',
    enabledKeys: ['search-open'],
    labelsInclude: [{ key: 'search-open', includes: ['Global Search'] }],
    disabledKeys: [
      'show-hidden',
      'view-list',
      'view-grid',
    ],
    absentKeys: [
      'file-action-overflow',
      'file-open',
      'file-new-folder',
      'file-rename',
      'file-cut',
      'file-copy',
      'file-paste',
      'file-undo',
      'file-redo',
      'archive-open',
      'tools-duplicates',
    ],
  },
  {
    name: 'home-actions-overflow',
    script: 'fixture:home-actions-overflow.json',
    requiredKeys: [
      'file-more-actions',
      'file-action-overflow',
      'file-open',
      'file-new-folder',
      'file-rename',
      'file-cut',
      'file-copy',
      'file-paste',
      'file-undo',
      'file-redo',
      'archive-open',
      'tools-duplicates',
      'recovery-open',
      'theme-picker',
    ],
    disabledKeys: [
      'file-open',
      'file-new-folder',
      'file-rename',
      'file-cut',
      'file-copy',
      'file-paste',
      'file-undo',
      'file-redo',
      'archive-open',
      'tools-duplicates',
    ],
    enabledKeys: ['recovery-open', 'theme-picker'],
    absentKeys: ['file-refresh', 'refresh', 'preview-open', 'context-preview'],
    addressValueEquals: 'Home',
  },
  {
    name: 'home-command-palette',
    script: 'fixture:home-command-palette.json',
    requiredKeys: [
      'command-palette',
      'command-results',
      'command-result-settings',
      'command-result-go-back',
      'command-result-focus-address-bar',
    ],
    absentKeys: [
      'command-result-paste',
      'command-result-new-file',
      'command-result-new-folder',
      'command-result-refresh',
      'command-result-rename',
      'command-result-toggle-preview-panel',
      'command-result-search',
      'command-result-grid-view',
      'command-result-list-view',
      'command-result-find-duplicates',
    ],
  },
  {
    name: 'home-navigation-history',
    script: 'fixture:home-navigation-history.json',
    addressValueEquals: '<fixture-root>/isolated-home/Downloads',
    present: ['entry-download.txt'],
  },
  {
    name: 'home-recent-navigation',
    script: 'fixture:home-recent-navigation.json',
    addressValueEquals: '<fixture-root>/isolated-home/Documents',
    present: ['entry-readme.txt'],
  },
  {
    name: 'home-stale-route-result',
    script: 'fixture:home-stale-route-result.json',
    addressValueEquals: 'Home',
    requiredKeys: ['home-dashboard', 'home-quick-access', 'home-recents'],
  },
  {
    name: 'home-stale-dashboard-result',
    script: 'fixture:home-stale-dashboard-result.json',
    fixtureHomeDelay: true,
    addressValueEquals: '<fixture-root>/isolated-home',
    present: ['entry-Documents', 'entry-Downloads'],
    absentKeys: ['home-dashboard'],
  },
  {
    name: 'home-settings-persistence',
    script: 'fixture:home-settings-persistence.json',
    addressValueEquals: 'Home',
    requiredKeys: ['home-dashboard', 'home-customize-open'],
    absentKeys: ['home-customize-close', 'home-customize-panel'],
    settingsValues: { startupPath: 'iyeris://home' },
    homeSettingsValues: {
      showBookmarks: false,
      hiddenQuickAccessItems: ['documents'],
      quickAccessOrder: [
        'documents',
        'downloads',
        'userhome',
        'desktop',
        'pictures',
        'music',
        'videos',
        'browse',
        'trash',
      ],
      sectionOrder: ['recents', 'quick-access', 'bookmarks', 'drives'],
      pinnedRecents: [],
    },
    legacyFiles: {
      'settings.json': '{"legacyFixture":"v3-main-keep"}\n',
      'home-settings.json': '{"legacyFixture":"v3-home-keep"}\n',
    },
    restartScript: 'fixture:home-restart.json',
    restartAddressValueEquals: 'Home',
    restartRequiredKeys: ['home-dashboard', 'home-quick-access', 'home-recents'],
    restartAbsentKeys: ['home-bookmarks', 'home-quick-access-documents'],
    restartHomeSettingsValues: {
      showBookmarks: false,
      hiddenQuickAccessItems: ['documents'],
      quickAccessOrder: [
        'documents',
        'downloads',
        'userhome',
        'desktop',
        'pictures',
        'music',
        'videos',
        'browse',
        'trash',
      ],
      sectionOrder: ['recents', 'quick-access', 'bookmarks', 'drives'],
      pinnedRecents: [],
    },
  },
  {
    name: 'browser-home-bookmark-locations-presentation',
    fixtureName: 'home-bookmark-locations',
    script: 'home-bookmark-locations-presentation.json',
    captureAtSize: '760x900',
    addressValueEquals: 'Home',
    requiredKeys: ['home-dashboard', 'home-bookmarks', 'home-bookmark-items', 'home-bookmark-0', 'home-bookmark-1'],
    boundsWithinViewport: ['home-bookmark-0', 'home-bookmark-1'],
    visibleWithin: [
      { key: 'home-bookmark-0', container: 'home-bookmark-items' },
      { key: 'home-bookmark-1', container: 'home-bookmark-items' },
    ],
    renderedTextEqual: [
      { key: 'home-bookmark-location-0', equals: 'in Projects/2025' },
      { key: 'home-bookmark-location-1', equals: 'in Personal/2025' },
    ],
    labelsInclude: [
      {
        key: 'home-bookmark-0',
        includes: ['Reports', '<fixture-root>/isolated-home/Documents/Projects/2025/Reports'],
      },
      {
        key: 'home-bookmark-1',
        includes: ['Reports', '<fixture-root>/isolated-home/Downloads/Personal/2025/Reports'],
      },
    ],
    settingsBeforeRun: {
      startupPath: 'iyeris://home',
      bookmarks: [
        '<fixture-root>/isolated-home/Documents/Projects/2025/Reports',
        '<fixture-root>/isolated-home/Downloads/Personal/2025/Reports',
      ],
    },
  },
  {
    name: 'browser-home-bookmark-locations-client-navigation',
    fixtureName: 'home-bookmark-locations',
    script: 'home-bookmark-locations-client.json',
    addressValueEquals: '<fixture-root>/isolated-home/Documents/Projects/2025/Reports',
    present: ['entry-client-only.txt'],
    settingsBeforeRun: {
      startupPath: 'iyeris://home',
      bookmarks: [
        '<fixture-root>/isolated-home/Documents/Projects/2025/Reports',
        '<fixture-root>/isolated-home/Downloads/Personal/2025/Reports',
      ],
    },
  },
  {
    name: 'browser-home-bookmark-locations-archive-navigation',
    fixtureName: 'home-bookmark-locations',
    script: 'home-bookmark-locations-archive.json',
    addressValueEquals: '<fixture-root>/isolated-home/Downloads/Personal/2025/Reports',
    present: ['entry-archive-only.txt'],
    settingsBeforeRun: {
      startupPath: 'iyeris://home',
      bookmarks: [
        '<fixture-root>/isolated-home/Documents/Projects/2025/Reports',
        '<fixture-root>/isolated-home/Downloads/Personal/2025/Reports',
      ],
    },
  },
];

export default homeDashboardCases;
