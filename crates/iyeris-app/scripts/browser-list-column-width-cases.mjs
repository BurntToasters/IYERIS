// List-column width failure modes, recorded before the application changes:
// 1. A grip is missing or inaccessible, a pointer drag misses, or the wrong column changes.
// 2. A drag leaves stale preview geometry or does not update the rendered and saved width.
// 3. Any column exceeds its minimum or maximum, or resizing one drops other widths/settings.
// 4. Existing v4 widths are ignored or render differently from the saved profile values.
// 5. v3 import drops widths, maps Type incorrectly, or mutates the preserved legacy file.
// 6. A width disappears after restart, or a grip drag sorts while a header click does not.
// 7. Header/cell x positions, column widths, or row y/height geometry become misaligned.
// 8. A narrow desktop clips a grip or cannot scroll far enough to reach Modified.
// 9. Resizing a long list resets scroll, loses visible rows, or duplicates row identities.
// 10. Fixture data, profile state, or evidence escapes its isolated root or becomes nondeterministic.

const columnNames = ['name', 'type', 'size', 'modified'];
const headerKeys = columnNames.map((name) => `list-header-${name}`);
const gripKeys = columnNames.map((name) => `resize-${name}`);
const baseKeys = ['file-list-header', 'file-list-viewport', ...headerKeys, ...gripKeys];

const defaultWidths = { name: 220, type: 140, size: 90, modified: 160 };
const minimumWidths = { name: 180, type: 120, size: 80, modified: 140 };
const maximumWidths = { name: 640, type: 320, size: 200, modified: 320 };

function geometry(
  widths,
  rowEntries = ['entry-Project', 'entry-readme.txt'],
  { fillsViewport = false } = {}
) {
  const same = [
    { keys: headerKeys, axes: ['y', 'height'] },
    ...rowEntries.flatMap((entry) =>
      columnNames.map((column) => ({
        keys: [`list-header-${column}`, `file-list-cell-${column}-${entry}`],
        axes: ['x'],
      }))
    ),
    ...rowEntries.map((entry) => ({
      keys: [
        `file-list-row-${entry}`,
        ...columnNames.map((column) => `file-list-cell-${column}-${entry}`),
      ],
      axes: ['y', 'height'],
    })),
  ];
  if (fillsViewport) {
    same.push({ keys: ['file-list-header', 'file-list-viewport'], axes: ['x', 'width'] });
  }
  return {
    same,
    widths: columnNames.flatMap((column) => [
      ...(Number.isFinite(widths[column])
        ? [
            {
              key: `list-header-${column}`,
              expected: widths[column] - 12,
              tolerance: 1,
            },
          ]
        : []),
      { key: `resize-${column}`, expected: 12, tolerance: 1 },
      ...(Number.isFinite(widths[column])
        ? rowEntries.map((entry) => ({
            key: `file-list-cell-${column}-${entry}`,
            expected: widths[column],
            tolerance: 1,
          }))
        : []),
    ]),
    sums: columnNames.filter((column) => Number.isFinite(widths[column])).map((column) => ({
      keys: [`list-header-${column}`, `resize-${column}`],
      expected: widths[column],
      tolerance: 1,
    })),
    matches: rowEntries.flatMap((entry) =>
      columnNames.map((column) => ({
        sumKeys: [`list-header-${column}`, `resize-${column}`],
        valueKey: `file-list-cell-${column}-${entry}`,
        tolerance: 1,
      }))
    ),
    adjacent: [
      ...columnNames.map((column) => ({
        before: `list-header-${column}`,
        after: `resize-${column}`,
        tolerance: 1,
      })),
      ...columnNames.slice(0, -1).map((column, index) => ({
        before: `resize-${column}`,
        after: `list-header-${columnNames[index + 1]}`,
        tolerance: 1,
      })),
      ...rowEntries.flatMap((entry) =>
        columnNames.slice(0, -1).map((column, index) => ({
          before: `file-list-cell-${column}-${entry}`,
          after: `file-list-cell-${columnNames[index + 1]}-${entry}`,
          tolerance: 1,
        }))
      ),
    ],
    fillsViewport: fillsViewport ? { key: 'file-list-viewport', columns: headerKeys.map((key, index) => [key, gripKeys[index]]), tolerance: 1 } : null,
  };
}

const pointerWidths = {
  name: null,
  type: defaultWidths.type + 50,
  size: defaultWidths.size + 45,
  modified: defaultWidths.modified - 20,
};

export const listColumnWidthCases = [
  {
    name: 'browser-list-column-width-pointer-persistence',
    script: 'browser-list-column-width-pointer-persistence.json',
    restartScript: 'browser-list-column-width-restart-after.json',
    captureAtSize: '1200x800',
    restartCaptureAtSize: '1200x800',
    settingsBeforeRun: {
      sidebarWidth: 360,
      theme: 'nord',
      sortBy: 'name',
      sortOrder: 'asc',
    },
    requiredKeys: [
      ...baseKeys,
      'file-list-row-entry-Project',
      'file-list-row-entry-readme.txt',
      ...columnNames.flatMap((column) => [
        `file-list-cell-${column}-entry-Project`,
        `file-list-cell-${column}-entry-readme.txt`,
      ]),
    ],
    listColumnGeometry: geometry(pointerWidths),
    settingsValues: {
      theme: 'nord',
      sortBy: 'name',
      sortOrder: 'asc',
    },
    settingsListColumnWidthsMatchGeometry: columnNames,
    restartRequiredKeys: baseKeys,
    restartListColumnGeometry: geometry(pointerWidths),
    restartSettingsValues: {
      theme: 'nord',
      sortBy: 'name',
      sortOrder: 'asc',
    },
    restartSettingsListColumnWidthsMatchGeometry: columnNames,
  },
  {
    name: 'browser-list-column-width-minimums',
    script: 'browser-list-column-width-minimums.json',
    captureAtSize: '800x500',
    settingsBeforeRun: {
      sidebarWidth: 360,
      listColumnWidths: { name: 181, type: 121, size: 81, modified: 141 },
    },
    requiredKeys: baseKeys,
    listColumnGeometry: geometry(minimumWidths, []),
    settingsValues: { listColumnWidths: minimumWidths },
  },
  {
    name: 'browser-list-column-width-maximums',
    script: 'browser-list-column-width-maximums.json',
    captureAtSize: '1200x800',
    settingsBeforeRun: {
      sidebarWidth: 360,
      listColumnWidths: { name: 639, type: 319, size: 199, modified: 319 },
    },
    requiredKeys: baseKeys,
    listColumnGeometry: geometry(maximumWidths, []),
    settingsValues: { listColumnWidths: maximumWidths },
  },
  {
    name: 'browser-list-column-width-existing-v4',
    script: 'browser-list-column-width-restart-after.json',
    captureAtSize: '800x500',
    settingsBeforeRun: {
      sidebarWidth: 360,
      listColumnWidths: { name: 321, type: 201, size: 141, modified: 247 },
    },
    requiredKeys: baseKeys,
    listColumnGeometry: geometry({ name: 321, type: 201, size: 141, modified: 247 }, []),
    settingsValues: {
      listColumnWidths: { name: 321, type: 201, size: 141, modified: 247 },
    },
  },
  {
    name: 'browser-list-column-width-migrated-v3',
    script: 'browser-list-column-width-restart-after.json',
    restartScript: 'browser-list-column-width-restart-after.json',
    captureAtSize: '800x500',
    restartCaptureAtSize: '800x500',
    legacySettingsBeforeRun: {
      schemaVersion: 3,
      sidebarWidth: 360,
      startupPath: '<fixture-root>/isolated-home/Documents',
      showHiddenFiles: false,
      viewMode: 'list',
      sortBy: 'name',
      sortOrder: 'asc',
      listColumnWidths: { name: 333, type: 188, size: 151, modified: 271 },
    },
    requiredKeys: baseKeys,
    listColumnGeometry: geometry({ name: 333, type: 188, size: 151, modified: 271 }, []),
    settingsValues: {
      listColumnWidths: { name: 333, type: 188, size: 151, modified: 271 },
    },
    restartRequiredKeys: baseKeys,
    restartListColumnGeometry: geometry({ name: 333, type: 188, size: 151, modified: 271 }, []),
    restartSettingsValues: {
      listColumnWidths: { name: 333, type: 188, size: 151, modified: 271 },
    },
  },
  {
    name: 'browser-list-column-width-drag-does-not-sort',
    fixtureName: 'browser-list-column-width-sort-drag',
    script: 'browser-list-column-width-drag-does-not-sort.json',
    captureAtSize: '800x500',
    settingsBeforeRun: { sidebarWidth: 360, sortBy: 'name', sortOrder: 'asc' },
    requiredKeys: baseKeys,
    orderedItems: [
      'entry-Project',
      'entry-alpha-sort.txt',
      'entry-readme.txt',
      'entry-zeta-sort.txt',
    ],
    roles: { 'list-header-name': 'column-header' },
    listColumnGeometry: geometry({ ...defaultWidths, name: 255 }, []),
    settingsValues: {
      sortBy: 'name',
      sortOrder: 'asc',
      listColumnWidths: { name: 255 },
    },
  },
  {
    name: 'browser-list-column-width-header-sorts',
    fixtureName: 'browser-list-column-width-sort-header',
    script: 'browser-list-column-width-header-sorts.json',
    captureAtSize: '800x500',
    settingsBeforeRun: { sidebarWidth: 360, sortBy: 'name', sortOrder: 'asc' },
    requiredKeys: ['file-list-header', ...headerKeys],
    roles: { 'list-header-name': 'column-header' },
    orderedItems: [
      'entry-Project',
      'entry-zeta-sort.txt',
      'entry-readme.txt',
      'entry-alpha-sort.txt',
    ],
    settingsValues: { sortBy: 'name', sortOrder: 'desc' },
  },
  {
    name: 'browser-list-column-width-fit-viewport',
    script: 'browser-list-column-width-fit-viewport.json',
    captureAtSize: '1500x900',
    settingsBeforeRun: { sidebarWidth: 360 },
    requiredKeys: [
      ...baseKeys,
      'sidebar-toggle',
      'file-list-row-entry-Project',
      'file-list-row-entry-readme.txt',
      ...columnNames.flatMap((column) => [
        `file-list-cell-${column}-entry-Project`,
        `file-list-cell-${column}-entry-readme.txt`,
      ]),
    ],
    uncheckedKeys: ['sidebar-toggle'],
    listColumnGeometry: geometry(
      { name: null, type: defaultWidths.type, size: defaultWidths.size, modified: defaultWidths.modified },
      ['entry-Project', 'entry-readme.txt'],
      { fillsViewport: true }
    ),
  },
  {
    name: 'browser-list-column-width-narrow-800',
    script: 'browser-list-column-width-narrow.json',
    captureAtSize: '800x500',
    settingsBeforeRun: { sidebarWidth: 360 },
    requiredKeys: [
      ...baseKeys,
      'file-list-row-entry-readme.txt',
      'file-list-cell-modified-entry-readme.txt',
    ],
    visibleWithin: [
      { key: 'list-header-modified', container: 'file-list-viewport', fullyVisible: true },
      { key: 'resize-modified', container: 'file-list-viewport', fullyVisible: true },
    ],
    scrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'horizontal', minimum: 1 }],
    listColumnGeometry: geometry({ ...defaultWidths, modified: defaultWidths.modified - 20 }),
    settingsValues: { listColumnWidths: { modified: defaultWidths.modified - 20 } },
  },
  {
    name: 'browser-list-column-width-large-list-scroll',
    fixtureName: 'tab-scroll-list-column-width',
    script: 'browser-list-column-width-large-list-scroll.json',
    captureAtSize: '1200x800',
    settingsBeforeRun: {
      sidebarWidth: 360,
      startupPath: '<fixture-root>/isolated-home/TabScroll/Main',
    },
    requiredKeys: [
      ...baseKeys,
      'file-list-row-entry-file-00120.txt',
      'file-list-cell-name-entry-file-00120.txt',
    ],
    scrollOffsetAtLeast: [{ key: 'file-list-viewport', axis: 'vertical', minimum: 3000 }],
    uniqueKeyPrefixes: ['file-list-row-entry-'],
    listColumnGeometry: geometry(
      { ...defaultWidths, name: 532 },
      ['entry-file-00120.txt']
    ),
    settingsValues: { listColumnWidths: { name: 532 } },
  },
];

export default listColumnWidthCases;
