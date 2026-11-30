// E2E failure modes, recorded before fixture implementation:
// 1. Matched paths, bytes, entry order, or directory-first name sorting differ from the fixture.
// 2. Startup ignores grid/theme settings or persists unrelated settings changes.
// 3. Tiles lack grid-cell roles/full names, or the Quarterly Report label fails its two-line bounds.
// 4. Requested viewport is wrong, the grid is unusable, or a tile leaves the shell bounds.
// 5. The app changes matched files; snapshot the workspace around each isolated fixture run.
// 6. Captures are absent or wrong-sized; capture PNGs without claiming pixel similarity.
// 7. Oversized default tiles push visible files onto extra rows in the matched workspace.

const workspace = 'isolated-home/Workspace';
const longName =
  'A-very-long-filename-that-must-wrap-within-the-row-without-clipping-the-file-view-2026.md';
const entryKeys = [
  'entry-Documents',
  'entry-Empty',
  'entry-Large',
  'entry-Projects',
  `entry-${longName}`,
  'entry-Quarterly-Report.csv',
  'entry-Readme.md',
];
const entryLabels = [
  ['entry-Documents', 'Documents, Folder'],
  ['entry-Empty', 'Empty, Folder'],
  ['entry-Large', 'Large, Folder'],
  ['entry-Projects', 'Projects, Folder'],
  [`entry-${longName}`, `${longName}, File`],
  ['entry-Quarterly-Report.csv', 'Quarterly-Report.csv, File'],
  ['entry-Readme.md', 'Readme.md, File'],
].map(([key, equals]) => ({ key, equals }));
const entryRoles = Object.fromEntries(entryKeys.map((key) => [key, 'grid-cell']));
const entryBounds = entryKeys.map((key) => ({
  key,
  container: 'file-grid-viewport',
  minWidth: 92,
  minHeight: 88,
  fullyContained: true,
}));
const expectedFiles = [
  {
    path: `${workspace}/${longName}`,
    sha256: '8592a9a29b29619996b3dd6969399b342f77fbb19070dc5ef06caab83bfb94df',
  },
  {
    path: `${workspace}/Quarterly-Report.csv`,
    sha256: '6a2e4a68393d5be826bf872ddaeb47c7f6c756460c19eb46e3d8ed229c1e81c0',
  },
  {
    path: `${workspace}/Readme.md`,
    sha256: '1c7070d283d3f77f7c670447eb3fcb20509c0c9dd3fb6a6294eeaeba68084d74',
  },
];

function referenceCase(width, height, script) {
  const sizeName = `${width}x${height}`;
  return {
    name: `browser-v3-reference-grid-${sizeName}`,
    fixtureName: 'v3-reference-grid',
    script,
    captureAtSize: sizeName,
    requiredKeys: [
      'browser-shell',
      'browser-toolbar',
      'browser-grid-panel',
      'file-grid-viewport',
      'view-grid',
      ...entryKeys,
    ],
    absentKeys: ['listing-empty', 'theme-panel'],
    checkedKeys: ['view-grid'],
    roles: entryRoles,
    labelsEqual: [
      ...entryLabels,
      {
        key: 'grid-name-entry-Quarterly-Report.csv',
        equals: 'Quarterly-Report.csv',
      },
    ],
    orderedItems: entryKeys,
    renderedElementGeometry: {
      same: width === 800
        ? [
            { keys: entryKeys.slice(0, 5), axes: ['y'] },
            { keys: entryKeys.slice(5), axes: ['y'] },
            { keys: [entryKeys[0], entryKeys[5]], axes: ['x'] },
            { keys: [entryKeys[1], entryKeys[6]], axes: ['x'] },
          ]
        : [{ keys: entryKeys, axes: ['y'] }],
    },
    boundsWithin: [
      {
        key: 'browser-toolbar',
        container: 'browser-shell',
        minWidth: 500,
        minHeight: 42,
        fullyContained: true,
      },
      {
        key: 'file-grid-viewport',
        container: 'browser-shell',
        minWidth: 320,
        minHeight: 160,
        fullyContained: true,
      },
      ...entryBounds,
      {
        key: 'grid-name-entry-Quarterly-Report.csv',
        container: 'entry-Quarterly-Report.csv',
        minHeight: 24,
        maxHeight: 34,
        fullyContained: true,
      },
    ],
    settingsValues: {
      startupPath: workspace,
      viewMode: 'grid',
      theme: 'default',
      useSystemTheme: false,
    },
    themeSettings: { theme: 'default', useSystemTheme: false },
    filesystemPresent: [
      'isolated-home/Workspace/Documents',
      'isolated-home/Workspace/Empty',
      'isolated-home/Workspace/Large',
      'isolated-home/Workspace/Projects',
    ],
    filesystem: expectedFiles,
    snapshotDirectory: workspace,
  };
}

export default [
  referenceCase(800, 500, 'browser-v3-reference-grid.json'),
  referenceCase(1200, 800, 'browser-v3-reference-grid.json'),
];
