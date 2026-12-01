// E2E failure modes, recorded before fixture implementation:
// 1. Matched paths, bytes, entry order, or directory-first name sorting differ from the fixture.
// 2. Startup ignores grid/theme settings or persists unrelated settings changes.
// 3. Tiles lack grid-cell roles/full names, or the Quarterly Report label fails its two-line bounds.
// 4. Requested viewport is wrong, the grid is unusable, or a tile leaves the shell bounds.
// 5. The app changes matched files; snapshot the workspace around each isolated fixture run.
// 6. Captures are absent or wrong-sized; capture PNGs without claiming pixel similarity.
// 7. Oversized default tiles push visible files onto extra rows in the matched workspace.

// v3 file-grid layout failure modes, recorded before the grid metric and column changes.
export const v3ReferenceGridFailureModes = [
  'Auto column count is one too high or one too low at the 800 px boundary: the first row must hold exactly 5 entries, and a 6th column appears once content width reaches 6 x 92 + 5 x 12 = 612 px.',
  'Auto column count ignores the column gap or the 6 px grid padding in its divisor, so the count flips one column early or late at a boundary width.',
  'Tiles keep a fixed metric width instead of stretching to share the row, leaving a ragged right edge; every tile in a row must have the same width of at least 92 px.',
  'Stretched tiles fall below the 92 px minimum because the column count was computed without subtracting the column gaps.',
  'Row and column gaps collapse into one value, so the vertical gap between rows does not match the 10 px row gap or the horizontal gap does not match the 12 px column gap.',
  'Rows overlap vertically: the row pitch is smaller than the tile, or the tile is smaller than the icon plus the two-line name label, so entries 0-4 and 5-6 collide in y.',
  'The Quarterly-Report.csv name label is shorter than 24 px or taller than 34 px at the stretched tile width (clipped, or pushed to a third line).',
  'A tile is shorter than 88 px or its content overflows the fixed tile height, so a tile leaves its file-grid-viewport bounds.',
  'Second-row entries lose x alignment with the first row (entries 5-6 against 0-1) because row widths differ instead of sharing one column grid.',
  'Fixed grid columns (2 to 6) are ignored by the auto layout, or tiles do not stretch to fill the full row width when a fixed count is set.',
  'Arrow Up/Down moves by the old column count after a resize, because the stored grid column count is not refreshed from the new layout.',
  'Virtualized row keys or scroll-into-view row indices use a stale column count, so the revealed row is not the row containing the selected entry.',
  'Large-text scaling clips the name label at the tile width or leaves the tile too short for the scaled label.',
  'The 768 px breakpoint is ignored: a shell at or below 768 px keeps the base minimum instead of the minimum plus 8 px.',
  'Density mapping swaps the Compact, Default and Larger metric sets, so a density picks another density\'s minimum width or gaps.',
];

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
