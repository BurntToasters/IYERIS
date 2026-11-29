// Column View failure modes, recorded before implementation:
// 1. Selecting Column View fails to render its own view or save viewMode=column.
// 2. A parent/child column shows the wrong path, entries, order, or folder expansion.
// 3. Pointer folder traversal or keyboard Left/Right enters the wrong directory.
// 4. Up/Down selection escapes the current column, selects the wrong item, or loses focus.
// 5. A late listing from an old path/tab overwrites a current column's entries.
// 6. Switching between Column, List, and Grid loses the active selection or navigated path.
// 7. Horizontal/vertical scrolling leaves a newly opened or focused column unreachable at 800x500 or 1200x800.
// 8. Opening/selecting a file acts on a stale parent path or changes an unrelated file.
// 9. The fixture is modified, the capture has the wrong viewport, or a required pane is missing.
// 10. A fixture column reads host ancestor folders instead of staying under its isolated home.

const documents = 'isolated-home/Documents';
const project = `${documents}/Project`;

export const columnViewCases = [
  {
    name: 'browser-column-view-narrow-800',
    script: 'browser-column-view-narrow.json',
    captureAtSize: '800x500',
    requiredKeys: [
      'view-column',
      'column-view',
      'column-pane-parent',
      'column-pane-current',
      'column-entry-parent-Project',
      'column-entry-current-nested.txt',
      'tab-1',
    ],
    roles: {
      'column-view': 'list',
      'column-pane-parent': 'list',
      'column-pane-current': 'list',
      'column-entry-parent-Project': 'list-box-option',
      'column-entry-current-nested.txt': 'list-box-option',
    },
    checkedKeys: ['view-column'],
    selectedKeys: ['column-entry-current-nested.txt'],
    activeTabKey: 'tab-1',
    activeTabLabelIncludes: ['Project', 'selected nested.txt'],
    visibleWithin: [
      { key: 'column-pane-current', container: 'column-view' },
      { key: 'column-entry-current-nested.txt', container: 'column-pane-current' },
    ],
    labelsInclude: [
      { key: 'column-entry-parent-Project', includes: ['Project', 'Folder'] },
      { key: 'column-entry-current-nested.txt', includes: ['nested.txt', 'File'] },
    ],
    settingsValues: { viewMode: 'column', startupPath: project },
    tabState: {
      activeTabId: 'tab-1',
      tabs: [
        {
          id: 'tab-1',
          path: project,
          history: [documents, project],
          historyIndex: 1,
          selectedItems: [`${project}/nested.txt`],
        },
      ],
    },
    snapshotDirectory: documents,
  },
  {
    name: 'browser-column-view-pointer-800',
    script: 'browser-column-view-pointer.json',
    captureAtSize: '800x500',
    requiredKeys: ['browser-shell', 'view-list', 'entry-nested.txt', 'tab-1'],
    checkedKeys: ['view-list'],
    selected: ['entry-nested.txt'],
    activeTabKey: 'tab-1',
    activeTabLabelIncludes: ['Project', 'selected nested.txt'],
    settingsValues: { viewMode: 'list', startupPath: project },
    tabState: {
      activeTabId: 'tab-1',
      tabs: [
        {
          id: 'tab-1',
          path: project,
          history: [documents, project],
          historyIndex: 1,
          selectedItems: [`${project}/nested.txt`],
        },
      ],
    },
    snapshotDirectory: documents,
  },
  {
    name: 'browser-column-view-keyboard-1200',
    script: 'browser-column-view-keyboard.json',
    captureAtSize: '1200x800',
    requiredKeys: [
      'view-column',
      'column-view',
      'column-pane-parent',
      'column-pane-current',
      'column-entry-parent-Project',
      'column-entry-current-nested.txt',
      'tab-1',
    ],
    roles: {
      'column-view': 'list',
      'column-pane-parent': 'list',
      'column-pane-current': 'list',
      'column-entry-parent-Project': 'list-box-option',
      'column-entry-current-nested.txt': 'list-box-option',
    },
    checkedKeys: ['view-column'],
    selectedKeys: ['column-entry-current-nested.txt'],
    activeTabKey: 'tab-1',
    activeTabLabelIncludes: ['Project', 'selected nested.txt'],
    visibleWithin: [
      { key: 'column-pane-current', container: 'column-view' },
      { key: 'column-entry-current-nested.txt', container: 'column-pane-current' },
    ],
    labelsInclude: [
      { key: 'column-entry-parent-Project', includes: ['Project', 'Folder'] },
      { key: 'column-entry-current-nested.txt', includes: ['nested.txt', 'File'] },
    ],
    settingsValues: { viewMode: 'column', startupPath: project },
    tabState: {
      activeTabId: 'tab-1',
      tabs: [
        {
          id: 'tab-1',
          path: project,
          history: [documents, project],
          historyIndex: 1,
          selectedItems: [`${project}/nested.txt`],
        },
      ],
    },
    snapshotDirectory: documents,
  },
];

export default columnViewCases;
