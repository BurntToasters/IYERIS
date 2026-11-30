// Failure modes recorded before fixture and application changes:
// 1. Normal folders and directory symlinks lack the action, or files, broken links, and bundles get it.
// 2. The picker omits or misrenders one of the 43 v3 icon names.
// 3. Saved and legacy codepoint values do not select their matching icon.
// 4. Keyboard navigation, activation, cancellation, focus trapping, or restoration fails.
// 5. Choosing or resetting an icon saves the wrong path, loses it on restart, or clears another.
// 6. Narrow/high-contrast layouts clip options or leave focused choices unreachable.
// 7. Settings write failure closes the picker, changes the in-memory glyph, or loses old data.
// 8. Icon changes mutate fixture files or folder metadata.
// 9. A modal menu hides its background accessibility tree, invalidating underlay assertions.
// 10. Skip or keyboard reveal scrolls to a virtual row's child before that child is mounted.

export const folderIconFailureModes = [
  'Folder icon picker omits one of the 43 v3 choices, uses a generic substitute, or misstates current selection.',
  'A valid directory symlink lacks the action or writes the target folder key; files, file links, broken links, or bundles are offered the action.',
  'Pointer or keyboard choice targets a stale context path or wrong pane, or its value is not persisted.',
  'Escape, cancel, focus containment/restoration, or roving keyboard navigation fails.',
  'Reset removes another folder icon, loses an unrelated map entry, changes a link target, or does not survive restart.',
  'Legacy emoji codepoints fail to resolve to their named icon or render as a default glyph.',
  'Small/high-contrast layouts clip choices or fail to show a visible selected/focused state.',
  'A settings write error changes the folder glyph or closes the picker as if saving succeeded.',
  'Choosing or resetting an icon changes files, paths, permissions, or folder metadata.',
  'A custom icon resolves in a file row but the same listed folder still shows the default mark in the Sidebar tree.',
  'Two tree folders with different path-keyed icons render the same or wrong glyph, or the pointer clicks a clipped row outside the Sidebar scroll viewport.',
  'The collapsed-ancestor breadcrumb menu or a crumb child-folder menu is absent, loses per-path glyphs, or navigates to the wrong directory.',
  'A stale breadcrumb directory listing repopulates a newer menu after the user changes its anchor or navigates.',
  'Breadcrumb menu navigation changes the wrong path, loses focus/dismissal behavior, or omits repeatable visible-pixel and tree evidence.',
  'Keyboard users cannot reach a stable Skip to file list link first, the focused link is invisible, or activation triggers a file action.',
  'Skip navigation fails to land on the active list, right pane, Home dashboard, or an empty-list region while preserving selection.',
  'Closing a dialog after skip navigation fails to restore focus to the same active listing item.',
  'Same-name collapsed ancestors produce colliding keys, labels, or destination paths.',
  'The visually hidden skip link intercepts pointer events intended for the Sidebar.',
  'Skip navigation cannot mount and focus a selected row after it is virtualized out of view.',
  'A Home primary pane masks the active right-pane listing as the skip destination.',
  'Repeated visible breadcrumb labels collide in their wrapper or child-menu keys and restore focus ambiguously.',
  'Paths outside user Home have no usable breadcrumb ancestry or navigate to a different directory.',
  'A menu visual assertion is captured after activation already dismissed the menu; open-state and destination proof must each observe their real final state.',
  'An open modal menu hides background breadcrumbs and the address field from accessibility, so assertions target only the menu until dismissal.',
  'A virtual list cannot reveal an unmounted item by scrolling to its child key; it must reveal the registered row wrapper first.',
  'A high-contrast focus border blends into an option background for either the selected or unselected icon, leaving keyboard focus invisible.',
];

export const folderIconNames = [
  'folder',
  'folder-open',
  'file-text',
  'contact',
  'archive',
  'briefcase',
  'star',
  'sparkles',
  'heart',
  'lightbulb',
  'gamepad-2',
  'music',
  'clapperboard',
  'camera',
  'video',
  'library',
  'book-open',
  'pencil',
  'laptop',
  'monitor',
  'home',
  'building',
  'wrench',
  'settings',
  'lock',
  'unlock',
  'package',
  'inbox',
  'upload',
  'trash-2',
  'cloud',
  'globe',
  'rocket',
  'plane',
  'car',
  'bike',
  'activity',
  'trophy',
  'apple',
  'leaf',
  'trees',
  'sun',
  'palette',
];

const fixtureName = 'folder-icon-picker';
const projectPath = 'isolated-home/Documents/Project';
const linkedProjectPath = 'isolated-home/Documents/Linked Project';
const siblingPath = 'isolated-home/Documents/Other Folder';
const rightPath = 'isolated-home/Downloads/Right Folder';
const deepLeafPath = 'isolated-home/Documents/Project/Deep/Leaf';
const repeatedAncestorLeafPath = 'isolated-home/Documents/A/archive/B/archive/C';
const repeatedAncestorTargetPath = 'isolated-home/Documents/A/archive/B/archive';
const repeatedCrumbPath = 'isolated-home/Reports/Reports';
const repeatedCrumbChildPath = 'isolated-home/Reports/Reports/Child';
const documentsDirectory = 'isolated-home/Documents';
const selectedDocument = `${documentsDirectory}/readme.txt`;
const selectedDocumentTab = {
  activeTabId: 'tab-1',
  tabs: [
    {
      id: 'tab-1',
      path: documentsDirectory,
      history: [documentsDirectory],
      historyIndex: 0,
      selectedItems: [selectedDocument],
    },
  ],
};
const selectedDocumentTabSeed = {
  activeTabId: 'tab-1',
  tabs: [
    {
      id: 'tab-1',
      path: `<fixture-root>/${documentsDirectory}`,
      history: [`<fixture-root>/${documentsDirectory}`],
      historyIndex: 0,
      selectedItems: [`<fixture-root>/${selectedDocument}`],
    },
  ],
};
const projectGlyph = 'folder-icon-entry-glyph-entry-Project';
const linkedProjectGlyph = 'folder-icon-entry-glyph-entry-Linked Project';
const optionKey = (name) => `folder-icon-picker-option-${name}`;
const glyphKey = (name) => `folder-icon-picker-glyph-${name}`;
const menuKeys = {
  action: 'context-change-folder-icon',
  dialog: 'folder-icon-picker-dialog',
  grid: 'folder-icon-picker-grid',
  path: 'folder-icon-picker-path',
  close: 'folder-icon-picker-close',
  reset: 'folder-icon-picker-reset',
};
const pickerRequiredKeys = [
  ...Object.values(menuKeys).filter((key) => key !== menuKeys.action),
  ...folderIconNames.map(optionKey),
];
const pickerOptionRoles = Object.fromEntries(
  folderIconNames.map((name) => [optionKey(name), 'list-box-option'])
);

function base(name, script, extra = {}) {
  return {
    name: `browser-folder-icon-picker-${name}`,
    fixtureName,
    script: `browser-folder-icon-picker-${script}.json`,
    captureAtSize: '1280x900',
    ...extra,
  };
}

export default [
  base('default-render', 'default-render', {
    requiredElementKeys: [projectGlyph],
    selectedKeysExactly: ['entry-Project'],
    folderIconPixels: {
      icons: [{ key: projectGlyph, minimumInkPixels: 5 }],
    },
    snapshotDirectory: 'isolated-home/Documents',
  }),
  base('all-choices', 'all-choices', {
    requiredKeys: pickerRequiredKeys,
    requiredElementKeys: folderIconNames.map(glyphKey),
    roles: {
      [menuKeys.dialog]: 'dialog',
      [menuKeys.grid]: 'list-box',
      ...pickerOptionRoles,
    },
    focusedKey: optionKey('folder'),
    labelsInclude: { key: menuKeys.path, includes: ['Project'] },
    folderIconPixels: {
      icons: folderIconNames.map((name) => ({ key: glyphKey(name), minimumInkPixels: 5 })),
    },
    snapshotDirectory: 'isolated-home/Documents',
  }),
  base('legacy-current-selection', 'legacy-current-selection', {
    folderIconSettingsBeforeRun: { [projectPath]: '1f4c2' },
    requiredKeys: pickerRequiredKeys,
    roles: { ...pickerOptionRoles },
    selectedKeys: [optionKey('folder-open')],
    focusedKey: optionKey('folder-open'),
    requiredElementKeys: [projectGlyph],
    folderIconPixels: {
      icons: [{ key: projectGlyph, minimumInkPixels: 5 }],
    },
    folderIconSettingsExpected: { [projectPath]: '1f4c2' },
  }),
  base('keyboard-roving', 'keyboard-roving', {
    folderIconSettingsBeforeRun: { [projectPath]: '1f4c2' },
    requiredKeys: pickerRequiredKeys,
    roles: { ...pickerOptionRoles },
    focusedKey: optionKey('palette'),
    selectedKeys: [optionKey('folder-open')],
    boundsWithinViewport: [menuKeys.dialog, optionKey('palette')],
  }),
  base('keyboard-cancel-focus', 'keyboard-cancel-focus', {
    absentKeys: [menuKeys.dialog, menuKeys.grid],
    focusedKey: 'entry-Project',
    selectedKeysExactly: ['entry-Project'],
    snapshotDirectory: 'isolated-home/Documents',
  }),
  base('tab-trap', 'tab-trap', {
    requiredKeys: pickerRequiredKeys,
    focusedKey: menuKeys.close,
    boundsWithinViewport: [menuKeys.dialog, menuKeys.close],
  }),
  base('keyboard-choice-restart', 'keyboard-choice', {
    requiredElementKeys: [projectGlyph],
    selectedKeysExactly: ['entry-Project'],
    folderIconSettingsExpected: { [projectPath]: 'palette' },
    folderIconPixels: {
      icons: [{ key: projectGlyph, minimumInkPixels: 5 }],
      compareScenario: 'browser-folder-icon-picker-default-render',
      comparePairs: [{ key: projectGlyph, minimumChangedPixels: 6 }],
    },
    restartScript: 'browser-folder-icon-picker-restart.json',
    restartCaptureAtSize: '1280x900',
    restartFolderIconSettingsExpected: { [projectPath]: 'palette' },
    restartFolderIconPixels: {
      icons: [{ key: projectGlyph, minimumInkPixels: 5 }],
      compareScenario: 'browser-folder-icon-picker-default-render',
      comparePairs: [{ key: projectGlyph, minimumChangedPixels: 6 }],
    },
    snapshotDirectory: 'isolated-home/Documents',
  }),
  base('reset-only-target', 'reset-only-target', {
    folderIconSettingsBeforeRun: { [projectPath]: 'rocket', [siblingPath]: 'star' },
    requiredElementKeys: [projectGlyph],
    folderIconSettingsExpected: { [siblingPath]: 'star' },
    folderIconPixels: {
      icons: [{ key: projectGlyph, minimumInkPixels: 5 }],
      compareScenario: 'browser-folder-icon-picker-default-render',
      comparePairs: [{ key: projectGlyph, minimumChangedPixels: 0 }],
    },
    restartScript: 'browser-folder-icon-picker-restart.json',
    restartCaptureAtSize: '1280x900',
    restartFolderIconSettingsExpected: { [siblingPath]: 'star' },
    restartFolderIconPixels: {
      icons: [{ key: projectGlyph, minimumInkPixels: 5 }],
      compareScenario: 'browser-folder-icon-picker-default-render',
      comparePairs: [{ key: projectGlyph, minimumChangedPixels: 0 }],
    },
    snapshotDirectory: 'isolated-home/Documents',
  }),
  base('narrow-high-contrast', 'narrow-high-contrast', {
    captureAtSize: '720x560',
    settingsBeforeRun: { largeText: true, highContrast: true },
    requiredKeys: [menuKeys.dialog, menuKeys.grid, optionKey('palette')],
    focusedKey: optionKey('palette'),
    boundsWithinViewport: [menuKeys.dialog, optionKey('palette')],
    folderIconPixels: {
      focusRing: { key: optionKey('palette'), minimumContrastFraction: 0.2 },
    },
  }),
  base('narrow-high-contrast-selected-focus', 'narrow-high-contrast-selected-focus', {
    captureAtSize: '720x560',
    settingsBeforeRun: { largeText: true, highContrast: true },
    folderIconSettingsBeforeRun: { [projectPath]: 'folder' },
    requiredKeys: [menuKeys.dialog, menuKeys.grid, optionKey('folder')],
    focusedKey: optionKey('folder'),
    selectedKeys: [optionKey('folder')],
    boundsWithinViewport: [menuKeys.dialog, optionKey('folder')],
    folderIconPixels: {
      focusRing: { key: optionKey('folder'), minimumContrastFraction: 0.2 },
    },
  }),
  base('file-ineligible', 'file-ineligible', {
    requiredKeys: ['file-context-menu-actions', 'context-open'],
    absentKeys: [menuKeys.action, menuKeys.dialog],
  }),
  base('file-symlink-ineligible', 'file-symlink-ineligible', {
    requiresFixtureSymlink: true,
    fixtureSymlinkCapability: 'folderIconSymlink',
    requiredKeys: ['file-context-menu-actions', 'context-open'],
    absentKeys: [menuKeys.action, menuKeys.dialog],
  }),
  base('broken-directory-symlink-ineligible', 'broken-directory-symlink-ineligible', {
    requiresFixtureSymlink: true,
    fixtureSymlinkCapability: 'folderIconSymlink',
    requiredKeys: ['file-context-menu-actions', 'context-open'],
    absentKeys: [menuKeys.action, menuKeys.dialog],
  }),
  base('directory-symlink-target-independence', 'directory-symlink-target-independence', {
    requiresFixtureSymlink: true,
    fixtureSymlinkCapability: 'folderIconSymlink',
    folderIconSettingsBeforeRun: { [projectPath]: 'rocket' },
    requiredElementKeys: [projectGlyph, linkedProjectGlyph],
    folderIconSettingsExpected: { [projectPath]: 'rocket', [linkedProjectPath]: 'palette' },
    folderIconPixels: {
      icons: [
        { key: projectGlyph, minimumInkPixels: 5 },
        { key: linkedProjectGlyph, minimumInkPixels: 5 },
      ],
      compareWithin: [
        { key: projectGlyph, referenceKey: linkedProjectGlyph, minimumChangedPixels: 6 },
      ],
    },
    restartScript: 'browser-folder-icon-picker-restart.json',
    restartCaptureAtSize: '1280x900',
    restartFolderIconSettingsExpected: {
      [projectPath]: 'rocket',
      [linkedProjectPath]: 'palette',
    },
    restartFolderIconPixels: {
      icons: [
        { key: projectGlyph, minimumInkPixels: 5 },
        { key: linkedProjectGlyph, minimumInkPixels: 5 },
      ],
      compareWithin: [
        { key: projectGlyph, referenceKey: linkedProjectGlyph, minimumChangedPixels: 6 },
      ],
    },
    snapshotDirectory: 'isolated-home/Documents',
  }),
  base(
    'bundle-eligibility',
    'bundle-eligibility',
    process.platform === 'darwin'
      ? {
          requiredKeys: ['file-context-menu-actions', 'context-open'],
          absentKeys: [menuKeys.action],
        }
      : {
          requiredKeys: ['file-context-menu-actions', menuKeys.action],
          absentKeys: [menuKeys.dialog],
        }
  ),
  base('right-pane-target', 'right-pane-target', {
    settingsBeforeRun: {
      dualPaneEnabled: true,
      activePane: 'right',
      dualPanePath: '<fixture-root>/isolated-home/Downloads',
    },
    requiredElementKeys: ['folder-icon-entry-glyph-dual-pane-right-entry-Right Folder'],
    folderIconPixels: {
      icons: [
        {
          key: 'folder-icon-entry-glyph-dual-pane-right-entry-Right Folder',
          minimumInkPixels: 5,
        },
      ],
    },
    folderIconSettingsExpected: { [rightPath]: 'star' },
  }),
  base('save-failure', 'save-failure', {
    folderIconSettingsBeforeRun: { [projectPath]: 'rocket' },
    fixtureSettingsWriteFailure: true,
    fixtureSettingsWriteFailurePreflightScript: 'browser-folder-icon-picker-write-preflight.json',
    fixtureSettingsWriteFailurePreserveProfileBytes: true,
    requiredKeys: [menuKeys.dialog, 'folder-icon-picker-error'],
    roles: { [menuKeys.dialog]: 'dialog', 'folder-icon-picker-error': 'alert' },
    selectedKeys: [optionKey('rocket')],
    labelsInclude: {
      key: 'folder-icon-picker-error',
      includes: ['Could not save folder icon. The existing icon was kept.'],
    },
    folderIconSettingsExpected: { [projectPath]: 'rocket' },
    snapshotDirectory: 'isolated-home/Documents',
  }),
  {
    name: 'browser-folder-navigation-sidebar-tree-icons',
    fixtureName,
    script: 'browser-folder-navigation-sidebar-tree-icons.json',
    settingsBeforeRun: {
      startupPath: '<fixture-root>/isolated-home/Documents',
      showHiddenFiles: true,
    },
    folderIconSettingsBeforeRun: {
      'isolated-home/Documents': 'book-open',
      'isolated-home/Downloads': 'music',
    },
    captureAtSize: '1280x900',
    requiredKeys: ['sidebar-content', 'location-documents', 'location-downloads', 'entry-Right Folder'],
    requiredElementKeys: [
      'sidebar-tree-icon-location-documents',
      'sidebar-tree-icon-location-downloads',
    ],
    elementBoundsWithinViewport: [
      'sidebar-tree-icon-location-documents',
      'sidebar-tree-icon-location-downloads',
    ],
    folderIconPixels: {
      icons: [
        { key: 'sidebar-tree-icon-location-documents', minimumInkPixels: 5 },
        { key: 'sidebar-tree-icon-location-downloads', minimumInkPixels: 5 },
      ],
      compareWithin: [
        {
          key: 'sidebar-tree-icon-location-documents',
          referenceKey: 'sidebar-tree-icon-location-downloads',
          minimumChangedPixels: 6,
        },
      ],
    },
    snapshotDirectory: 'isolated-home/Downloads',
  },
  {
    name: 'browser-folder-navigation-collapsed-ancestor-menu',
    fixtureName,
    script: 'browser-folder-navigation-collapsed-ancestor-menu-open.json',
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${deepLeafPath}`,
      showHiddenFiles: true,
    },
    folderIconSettingsBeforeRun: {
      'isolated-home/Documents': 'book-open',
      'isolated-home/Documents/Project': 'rocket',
      'isolated-home/Documents/Project/Deep': 'music',
    },
    captureAtSize: '760x640',
    requiredKeys: [
      'breadcrumb-ancestor-menu',
      'breadcrumb-ancestor-item-0-Project',
      'breadcrumb-ancestor-item-1-Deep',
    ],
    roles: {
      'breadcrumb-ancestor-menu': 'menu',
      'breadcrumb-ancestor-item-0-Project': 'menu-item',
      'breadcrumb-ancestor-item-1-Deep': 'menu-item',
    },
    boundsWithinViewport: [
      'breadcrumb-ancestor-menu',
      'breadcrumb-ancestor-item-0-Project',
      'breadcrumb-ancestor-item-1-Deep',
    ],
    requiredElementKeys: [
      'breadcrumb-ancestor-menu-glyph-0-Project',
      'breadcrumb-ancestor-menu-glyph-1-Deep',
    ],
    folderIconPixels: {
      icons: [
        { key: 'breadcrumb-ancestor-menu-glyph-0-Project', minimumInkPixels: 5 },
        { key: 'breadcrumb-ancestor-menu-glyph-1-Deep', minimumInkPixels: 5 },
      ],
      compareWithin: [
        {
          key: 'breadcrumb-ancestor-menu-glyph-0-Project',
          referenceKey: 'breadcrumb-ancestor-menu-glyph-1-Deep',
          minimumChangedPixels: 6,
        },
      ],
    },
    snapshotDirectory: deepLeafPath,
  },
  {
    name: 'browser-folder-navigation-collapsed-ancestor-navigation',
    fixtureName,
    script: 'browser-folder-navigation-collapsed-ancestor-navigation.json',
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${deepLeafPath}`,
      showHiddenFiles: true,
    },
    folderIconSettingsBeforeRun: {
      'isolated-home/Documents': 'book-open',
      'isolated-home/Documents/Project': 'rocket',
      'isolated-home/Documents/Project/Deep': 'music',
    },
    captureAtSize: '760x640',
    requiredKeys: ['entry-nested.txt', 'breadcrumb-Project-1'],
    absentKeys: ['breadcrumb-ancestor-menu'],
    addressValueEquals: '<fixture-root>/isolated-home/Documents/Project',
    snapshotDirectory: 'isolated-home/Documents/Project',
  },
  {
    name: 'browser-folder-navigation-duplicate-ancestor-identities',
    fixtureName,
    script: 'browser-folder-navigation-duplicate-ancestor-identities-open.json',
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${repeatedAncestorLeafPath}`,
      showHiddenFiles: true,
    },
    folderIconSettingsBeforeRun: {
      'isolated-home/Documents/A/archive': 'rocket',
      'isolated-home/Documents/A/archive/B/archive': 'music',
    },
    captureAtSize: '1000x760',
    requiredKeys: [
      'breadcrumb-ancestor-menu',
      'breadcrumb-ancestor-item-1-archive',
      'breadcrumb-ancestor-item-3-archive',
    ],
    roles: {
      'breadcrumb-ancestor-menu': 'menu',
      'breadcrumb-ancestor-item-1-archive': 'menu-item',
      'breadcrumb-ancestor-item-3-archive': 'menu-item',
    },
    boundsWithinViewport: [
      'breadcrumb-ancestor-menu',
      'breadcrumb-ancestor-item-1-archive',
      'breadcrumb-ancestor-item-3-archive',
    ],
    requiredElementKeys: [
      'breadcrumb-ancestor-menu-glyph-1-archive',
      'breadcrumb-ancestor-menu-glyph-3-archive',
    ],
    labelsInclude: [
      { key: 'breadcrumb-ancestor-item-1-archive', includes: ['archive', 'A/archive'] },
      { key: 'breadcrumb-ancestor-item-3-archive', includes: ['archive', 'B/archive'] },
    ],
    folderIconPixels: {
      icons: [
        { key: 'breadcrumb-ancestor-menu-glyph-1-archive', minimumInkPixels: 5 },
        { key: 'breadcrumb-ancestor-menu-glyph-3-archive', minimumInkPixels: 5 },
      ],
      compareWithin: [
        {
          key: 'breadcrumb-ancestor-menu-glyph-1-archive',
          referenceKey: 'breadcrumb-ancestor-menu-glyph-3-archive',
          minimumChangedPixels: 6,
        },
      ],
    },
    snapshotDirectory: repeatedAncestorLeafPath,
  },
  {
    name: 'browser-folder-navigation-duplicate-ancestor-navigation',
    fixtureName,
    script: 'browser-folder-navigation-duplicate-ancestor-identities.json',
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${repeatedAncestorLeafPath}`,
      showHiddenFiles: true,
    },
    addressValueEquals: `<fixture-root>/${repeatedAncestorTargetPath}`,
    requiredKeys: ['entry-C'],
    snapshotDirectory: repeatedAncestorTargetPath,
  },
  {
    name: 'browser-folder-navigation-repeated-visible-crumb-identities',
    fixtureName,
    script: 'browser-folder-navigation-repeated-visible-crumb-identities.json',
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${repeatedCrumbPath}`,
      showHiddenFiles: true,
    },
    captureAtSize: '1000x760',
    requiredKeys: [
      'breadcrumb-crumb-slot-Reports',
      'breadcrumb-crumb-slot-Reports-1',
      'breadcrumb-subfolders-Reports',
      'breadcrumb-subfolders-Reports-1',
    ],
    labelsInclude: [
      {
        key: 'breadcrumb-subfolders-Reports',
        includes: ['Show subfolders in Reports', '/Reports'],
      },
      {
        key: 'breadcrumb-subfolders-Reports-1',
        includes: ['Show subfolders in Reports', '/Reports/Reports'],
      },
    ],
    boundsWithinViewport: ['breadcrumb-subfolders-Reports', 'breadcrumb-subfolders-Reports-1'],
    snapshotDirectory: repeatedCrumbPath,
  },
  {
    name: 'browser-folder-navigation-repeated-visible-crumbs',
    fixtureName,
    script: 'browser-folder-navigation-repeated-visible-crumbs-open.json',
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${repeatedCrumbPath}`,
      showHiddenFiles: true,
    },
    captureAtSize: '1000x760',
    requiredKeys: [
      'breadcrumb-child-folder-menu',
      'breadcrumb-child-folder-Child',
    ],
    roles: {
      'breadcrumb-child-folder-menu': 'menu',
      'breadcrumb-child-folder-Child': 'menu-item',
    },
    boundsWithinViewport: ['breadcrumb-child-folder-menu', 'breadcrumb-child-folder-Child'],
    requiredElementKeys: ['breadcrumb-child-folder-glyph-Child'],
    snapshotDirectory: repeatedCrumbPath,
  },
  {
    name: 'browser-folder-navigation-repeated-visible-crumb-navigation',
    fixtureName,
    script: 'browser-folder-navigation-repeated-visible-crumbs.json',
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${repeatedCrumbPath}`,
      showHiddenFiles: true,
    },
    requiredKeys: ['entry-inside.txt'],
    addressValueEquals: `<fixture-root>/${repeatedCrumbChildPath}`,
    snapshotDirectory: repeatedCrumbChildPath,
  },
  {
    name: 'browser-folder-navigation-child-folder-menu',
    fixtureName,
    script: 'browser-folder-navigation-child-folder-menu-open.json',
    settingsBeforeRun: {
      startupPath: '<fixture-root>/isolated-home/Documents',
      showHiddenFiles: true,
    },
    folderIconSettingsBeforeRun: {
      'isolated-home/Documents/Project': 'rocket',
      'isolated-home/Documents/Other Folder': 'star',
    },
    captureAtSize: '1000x760',
    requiredKeys: [
      'breadcrumb-child-folder-menu',
      'breadcrumb-child-folder-Project',
      'breadcrumb-child-folder-Other Folder',
    ],
    roles: {
      'breadcrumb-child-folder-menu': 'menu',
      'breadcrumb-child-folder-Project': 'menu-item',
      'breadcrumb-child-folder-Other Folder': 'menu-item',
    },
    boundsWithinViewport: [
      'breadcrumb-child-folder-menu',
      'breadcrumb-child-folder-Project',
      'breadcrumb-child-folder-Other Folder',
    ],
    requiredElementKeys: [
      'breadcrumb-child-folder-glyph-Project',
      'breadcrumb-child-folder-glyph-Other Folder',
    ],
    folderIconPixels: {
      icons: [
        { key: 'breadcrumb-child-folder-glyph-Project', minimumInkPixels: 5 },
        { key: 'breadcrumb-child-folder-glyph-Other Folder', minimumInkPixels: 5 },
      ],
      compareWithin: [
        {
          key: 'breadcrumb-child-folder-glyph-Project',
          referenceKey: 'breadcrumb-child-folder-glyph-Other Folder',
          minimumChangedPixels: 6,
        },
      ],
    },
    snapshotDirectory: 'isolated-home/Documents',
  },
  {
    name: 'browser-folder-navigation-child-folder-navigation',
    fixtureName,
    script: 'browser-folder-navigation-child-folder-menu.json',
    settingsBeforeRun: {
      startupPath: '<fixture-root>/isolated-home/Documents',
      showHiddenFiles: true,
    },
    requiredKeys: ['entry-nested.txt'],
    addressValueEquals: '<fixture-root>/isolated-home/Documents/Project',
    snapshotDirectory: 'isolated-home/Documents/Project',
  },
  {
    name: 'browser-folder-navigation-skip-link-keyboard-focus',
    fixtureName,
    script: 'browser-folder-navigation-skip-link-keyboard-focus.json',
    settingsBeforeRun: { startupPath: `<fixture-root>/${documentsDirectory}` },
    captureAtSize: '1024x720',
    requiredElementKeys: ['skip-to-file-list'],
    roles: { 'skip-to-file-list': 'link' },
    labelsEqual: [{ key: 'skip-to-file-list', equals: 'Skip to file list' }],
    focusedKey: 'skip-to-file-list',
    boundsWithinViewport: ['skip-to-file-list'],
    folderIconPixels: { icons: [{ key: 'skip-to-file-list', minimumInkPixels: 24 }] },
    snapshotDirectory: documentsDirectory,
  },
  {
    name: 'browser-folder-navigation-skip-link-preserves-selection-and-restores-dialog-focus',
    fixtureName,
    script: 'browser-folder-navigation-skip-link-restores-dialog-focus.json',
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${documentsDirectory}`,
      tabState: selectedDocumentTabSeed,
    },
    captureAtSize: '1024x720',
    requiredKeys: ['entry-readme.txt', 'file-list-viewport'],
    absentKeys: ['preview-panel', 'quicklook-dialog'],
    roles: { 'skip-to-file-list': 'link' },
    focusedKey: 'entry-readme.txt',
    selectedKeysExactly: ['entry-readme.txt'],
    addressValueEquals: `<fixture-root>/${documentsDirectory}`,
    tabState: selectedDocumentTab,
    snapshotDirectory: documentsDirectory,
  },
  {
    name: 'browser-folder-navigation-skip-link-right-active-pane',
    fixtureName,
    script: 'browser-folder-navigation-skip-link-right-active-pane.json',
    settingsBeforeRun: {
      startupPath: 'iyeris://home',
      dualPaneEnabled: true,
      activePane: 'right',
      dualPanePath: '<fixture-root>/isolated-home/Downloads',
    },
    captureAtSize: '1280x800',
    requiredKeys: [
      'home-dashboard',
      'dual-pane-right',
      'dual-pane-right-list',
      'dual-pane-right-entry-Right Folder',
    ],
    focusedKey: 'dual-pane-right-entry-Right Folder',
    addressValueEquals: 'Home',
    settingsValues: { activePane: 'right', dualPaneEnabled: true },
    snapshotDirectory: 'isolated-home/Downloads',
  },
  {
    name: 'browser-folder-navigation-skip-link-hidden-pointer-clickthrough',
    fixtureName,
    script: 'browser-folder-navigation-skip-link-hidden-pointer-clickthrough.json',
    settingsBeforeRun: { startupPath: `<fixture-root>/${documentsDirectory}` },
    captureAtSize: '1024x720',
    requiredKeys: ['skip-to-file-list', 'sidebar-quick-access-home', 'home-dashboard'],
    boundsAtMost: [{ key: 'skip-to-file-list', maxWidth: 1.1, maxHeight: 1.1 }],
    addressValueEquals: 'Home',
    snapshotDirectory: 'isolated-home',
  },
  {
    name: 'browser-folder-navigation-skip-selected-virtual-row',
    fixtureName: 'folder-navigation-skip',
    script: 'browser-folder-navigation-skip-selected-virtual-row.json',
    fixtureIsolatedProfile: true,
    settingsBeforeRun: {
      startupPath: '<fixture-root>/isolated-home/Documents/Skip Virtual',
      viewMode: 'list',
      tabState: {
        activeTabId: 'tab-1',
        tabs: [
          {
            id: 'tab-1',
            path: '<fixture-root>/isolated-home/Documents/Skip Virtual',
            history: ['<fixture-root>/isolated-home/Documents/Skip Virtual'],
            historyIndex: 0,
            scrollPosition: 0,
            selectedItems: [
              '<fixture-root>/isolated-home/Documents/Skip Virtual/zz-selected.txt',
            ],
          },
        ],
      },
    },
    captureAtSize: '1100x760',
    requiredKeys: ['file-list-viewport', 'entry-zz-selected.txt'],
    focusedKey: 'entry-zz-selected.txt',
    selectedKeysExactly: ['entry-zz-selected.txt'],
    visibleWithin: [
      { key: 'entry-zz-selected.txt', container: 'file-list-viewport' },
    ],
    scrollOffsetAtLeast: [
      { key: 'file-list-viewport', axis: 'vertical', minimum: 2000 },
    ],
    addressValueEquals: '<fixture-root>/isolated-home/Documents/Skip Virtual',
    snapshotDirectory: 'isolated-home/Documents/Skip Virtual',
  },
  {
    name: 'browser-folder-navigation-outside-home-ancestors',
    fixtureName: 'folder-navigation-outside-home',
    script: 'fixture:browser-folder-navigation-outside-home.json',
    settingsBeforeRun: {
      startupPath: '<fixture-root>/Mounted Volume/Library/Nested',
      showHiddenFiles: true,
    },
    captureAtSize: '1120x760',
    requiredKeys: ['breadcrumb-collapsed-menu-button', 'file-list-viewport', 'entry-Library'],
    addressValueEquals: '<fixture-root>/Mounted Volume',
    snapshotDirectory: 'Mounted Volume',
  },
  {
    name: 'browser-folder-navigation-skip-link-home-dashboard',
    fixtureName,
    script: 'browser-folder-navigation-skip-link-home-dashboard.json',
    settingsBeforeRun: { startupPath: 'iyeris://home' },
    captureAtSize: '1024x720',
    requiredKeys: ['home-dashboard', 'home-quick-access-documents'],
    focusedKey: 'home-dashboard',
    addressValueEquals: 'Home',
    snapshotDirectory: 'isolated-home',
  },
  {
    name: 'browser-folder-navigation-skip-link-empty-folder',
    fixtureName,
    script: 'browser-folder-navigation-skip-link-empty-folder.json',
    settingsBeforeRun: { startupPath: '<fixture-root>/isolated-home/Music' },
    captureAtSize: '1024x720',
    requiredKeys: ['file-list-viewport', 'listing-empty'],
    focusedKey: 'file-list-viewport',
    addressValueEquals: '<fixture-root>/isolated-home/Music',
    snapshotDirectory: 'isolated-home/Music',
  },
];
