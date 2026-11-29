import { FILE_DROP_BYTES } from './file-drop-fixtures.mjs';

const documents = 'isolated-home/Documents';
const sources = `${documents}/drop-sources`;
const destination = `${documents}/drop-destination`;
const downloads = 'isolated-home/Downloads';
const rightDestination = `${downloads}/drop-destination`;
const source = (name) => `${sources}/${name}`;
const target = (name) => `${destination}/${name}`;
const rightTarget = (name) => `${rightDestination}/${name}`;
const absolute = (relative) => `<fixture-root>/${relative}`;
const sourcesBefore = ['copy.txt', 'move.txt', 'nested', 'unselected.txt'];
const baseDocuments = ['.hidden.txt', 'Project', 'drop-destination', 'drop-sources', 'readme.txt'];
const filesystem = (entries = [], omit = []) => {
  const sourceFiles = [
    { path: `${sources}/copy.txt`, contents: FILE_DROP_BYTES.copy },
    { path: `${sources}/move.txt`, contents: FILE_DROP_BYTES.move },
    { path: `${sources}/unselected.txt`, contents: FILE_DROP_BYTES.unselected },
    { path: `${sources}/nested/inside.txt`, contents: FILE_DROP_BYTES.nested },
  ];
  return [...sourceFiles.filter((entry) => !omit.includes(entry.path)), ...entries];
};
const leftSentinel = { path: `${documents}/readme.txt`, contents: FILE_DROP_BYTES.leftSentinel };
const downloadsSentinel = {
  path: `${downloads}/download.txt`,
  contents: 'download fixture file\n',
};

const dropTrace = (operation, destinationPath, sourcePaths) => ({
  requiredEventFragments: ['drop-files:'],
  fileDropsExactly: [
    {
      operation,
      destination: absolute(destinationPath),
      sources: sourcePaths.map((path) => absolute(path)),
    },
  ],
});

const unchangedDropTrace = {
  forbiddenEventFragments: ['iyeris-file-drop:'],
};

const validatedButRejectedDropTrace = {
  requiredEventFragments: ['drop-files:'],
  forbiddenEventFragments: ['iyeris-file-drop:'],
};

export default [
  {
    name: 'browser-file-drop-move-folder',
    fixtureName: 'file-drop-move-folder',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    requiredKeys: ['action-status', 'file-list-viewport', 'entry-drop-destination'],
    statusIncludes: 'Move completed',
    filesystem: filesystem(
      [{ path: target('move.txt'), contents: FILE_DROP_BYTES.move }],
      [source('move.txt')]
    ),
    filesystemAbsent: [source('move.txt')],
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: ['copy.txt', 'nested', 'unselected.txt'] },
      { path: destination, entries: ['child', 'move.txt'] },
    ],
    runeTraceContract: dropTrace('move', destination, [source('move.txt')]),
  },
  {
    name: 'browser-file-drop-copy-pane-background',
    fixtureName: 'file-drop-copy-pane',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    statusIncludes: 'Copy completed',
    requiredKeys: [
      'action-status',
      'file-list-viewport',
      'entry-drop-sources',
      'entry-drop-destination',
    ],
    filesystem: filesystem([
      { path: `${documents}/copy.txt`, contents: FILE_DROP_BYTES.copy },
    ]),
    directoryEntriesEquals: [
      { path: documents, entries: [...baseDocuments, 'copy.txt'].sort() },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
    runeTraceContract: dropTrace('copy', documents, [source('copy.txt')]),
  },
  {
    name: 'browser-file-drop-right-pane-folder-move',
    fixtureName: 'file-drop-right-folder',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    settingsBeforeRun: {
      dualPaneEnabled: true,
      activePane: 'left',
      dualPanePath: absolute(downloads),
      startupPath: absolute(documents),
    },
    requiredKeys: [
      'action-status',
      'dual-pane-left',
      'dual-pane-right',
      'dual-pane-right-entry-drop-destination',
    ],
    statusIncludes: 'Move completed',
    filesystem: filesystem(
      [
        { path: rightTarget('move.txt'), contents: FILE_DROP_BYTES.move },
        leftSentinel,
        downloadsSentinel,
      ],
      [source('move.txt')]
    ),
    filesystemAbsent: [source('move.txt')],
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: ['copy.txt', 'nested', 'unselected.txt'] },
      { path: downloads, entries: ['download.txt', 'drop-destination'] },
      { path: rightDestination, entries: ['child', 'move.txt'] },
    ],
    runeTraceContract: dropTrace('move', rightDestination, [source('move.txt')]),
  },
  {
    name: 'browser-file-drop-right-pane-background-copy',
    fixtureName: 'file-drop-right-background',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    settingsBeforeRun: {
      dualPaneEnabled: true,
      activePane: 'left',
      dualPanePath: absolute(downloads),
      startupPath: absolute(documents),
    },
    requiredKeys: ['action-status', 'dual-pane-right', 'dual-pane-right-scroll'],
    statusIncludes: 'Copy completed',
    filesystem: filesystem([
      { path: `${downloads}/copy.txt`, contents: FILE_DROP_BYTES.copy },
      leftSentinel,
      downloadsSentinel,
    ]),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: downloads, entries: ['copy.txt', 'download.txt', 'drop-destination'] },
      { path: rightDestination, entries: ['child'] },
    ],
    runeTraceContract: dropTrace('copy', downloads, [source('copy.txt')]),
  },
  {
    name: 'browser-file-drop-grid-folder-copy',
    fixtureName: 'file-drop-grid-folder',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    settingsBeforeRun: { viewMode: 'grid', startupPath: absolute(documents) },
    requiredKeys: ['action-status', 'view-grid', 'entry-drop-destination'],
    statusIncludes: 'Copy completed',
    filesystem: filesystem([
      { path: target('copy.txt'), contents: FILE_DROP_BYTES.copy },
      leftSentinel,
    ]),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child', 'copy.txt'] },
    ],
    runeTraceContract: dropTrace('copy', destination, [source('copy.txt')]),
  },
  {
    name: 'browser-file-drop-column-folder-copy',
    fixtureName: 'file-drop-column-folder',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    settingsBeforeRun: { viewMode: 'column', startupPath: absolute(documents) },
    requiredKeys: ['action-status', 'view-column', 'column-entry-current-drop-destination'],
    statusIncludes: 'Copy completed',
    filesystem: filesystem([
      { path: target('copy.txt'), contents: FILE_DROP_BYTES.copy },
      leftSentinel,
    ]),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child', 'copy.txt'] },
    ],
    runeTraceContract: dropTrace('copy', destination, [source('copy.txt')]),
  },
  {
    name: 'browser-file-drop-move-undo',
    fixtureName: 'file-drop-move-undo',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    requiredKeys: ['action-status'],
    statusIncludes: 'Undo completed',
    filesystem: filesystem(),
    filesystemAbsent: [target('move.txt')],
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
    runeTraceContract: dropTrace('move', destination, [source('move.txt')]),
  },
  {
    name: 'browser-file-drop-copy-folder-tree',
    fixtureName: 'file-drop-copy-folder-tree',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    requiredKeys: ['action-status'],
    statusIncludes: 'Copy completed',
    filesystem: filesystem([
      { path: target('nested/inside.txt'), contents: FILE_DROP_BYTES.nested },
    ]),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: `${destination}/nested`, entries: ['inside.txt'] },
      { path: destination, entries: ['child', 'nested'] },
      { path: `${sources}/nested`, entries: ['inside.txt'] },
    ],
    runeTraceContract: dropTrace('copy', destination, [sources + '/nested']),
  },
  {
    name: 'browser-file-drop-conflict-decline',
    fixtureName: 'file-drop-conflict-decline',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    initializeRecovery: true,
    snapshotDirectory: documents,
    requiredKeys: ['action-status'],
    statusIncludes: 'existing item was kept',
    filesystem: filesystem([
      { path: target('move.txt'), contents: FILE_DROP_BYTES.occupied },
    ]),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child', 'move.txt'] },
    ],
    runeTraceContract: { requiredEventFragments: ['drop-files:'] },
  },
  {
    name: 'browser-file-drop-invalid-file-target',
    fixtureName: 'file-drop-invalid-target',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    snapshotDirectory: documents,
    filesystem: filesystem(),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
    runeTraceContract: {
      requiredEventFragments: ['drop-rejected-hover:true:', 'drop-rejected-hover:false:'],
      forbiddenEventFragments: ['iyeris-file-drop:'],
    },
  },
  {
    name: 'browser-file-drop-missing-source',
    fixtureName: 'file-drop-missing-source',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    snapshotDirectory: documents,
    requiredKeys: ['action-status'],
    statusIncludes: 'A dropped item is unavailable',
    filesystem: filesystem(),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
    runeTraceContract: validatedButRejectedDropTrace,
  },
  {
    name: 'browser-file-drop-self-target',
    fixtureName: 'file-drop-self-target',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    addressValueEquals: absolute(sources),
    requiredKeys: ['action-status', 'entry-nested'],
    statusIncludes: 'Cannot drop a folder into itself or one of its descendants',
    filesystem: filesystem(),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: `${sources}/nested`, entries: ['inside.txt'] },
      { path: destination, entries: ['child'] },
    ],
    runeTraceContract: validatedButRejectedDropTrace,
  },
  {
    name: 'browser-file-drop-same-parent',
    fixtureName: 'file-drop-same-parent',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    addressValueEquals: absolute(sources),
    requiredKeys: ['action-status'],
    statusIncludes: 'The item is already in this folder',
    filesystem: filesystem(),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
    runeTraceContract: validatedButRejectedDropTrace,
  },
  {
    name: 'browser-file-drop-spring-load',
    fixtureName: 'file-drop-spring-load',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    addressValueEquals: absolute(destination),
    requiredKeys: ['entry-child'],
    filesystem: filesystem(),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
    runeTraceContract: {
      requiredEventFragments: ['drop-hover:true:'],
      forbiddenEventFragments: ['iyeris-file-drop:'],
    },
  },
  {
    name: 'browser-file-drop-spring-exit-cancels',
    fixtureName: 'file-drop-spring-exit',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    addressValueEquals: absolute(documents),
    requiredKeys: ['entry-drop-destination'],
    filesystem: filesystem(),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
    runeTraceContract: {
      requiredEventFragments: ['drop-hover:true:', 'drop-hover:false:'],
      forbiddenEventFragments: ['iyeris-file-drop:'],
    },
  },
  {
    name: 'browser-file-drop-outbound-unselected-source',
    fixtureName: 'file-drop-outbound-unselected',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    snapshotDirectory: documents,
    addressValueEquals: absolute(sources),
    requiredKeys: ['entry-move.txt', 'entry-unselected.txt'],
    nativeDragSourceKeys: ['entry-unselected.txt'],
    runeTraceContract: {
      requiredEventFragments: ['drag-out ', 'drag-end Cancelled '],
      dragOffersExactly: [[absolute(source('unselected.txt'))]],
    },
    filesystem: filesystem(),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
  },
  {
    name: 'browser-file-drop-outbound-selected-multi',
    fixtureName: 'file-drop-outbound-multi',
    script: 'fixture:file-drop-run.json',
    requiresMac: true,
    snapshotDirectory: documents,
    addressValueEquals: absolute(sources),
    requiredKeys: ['entry-copy.txt', 'entry-move.txt'],
    nativeDragSourceKeys: ['entry-copy.txt'],
    runeTraceContract: {
      requiredEventFragments: ['drag-out ', 'drag-end Cancelled '],
      dragOffersExactly: [[absolute(source('copy.txt')), absolute(source('move.txt'))]],
    },
    filesystem: filesystem(),
    directoryEntriesEquals: [
      { path: documents, entries: baseDocuments },
      { path: sources, entries: sourcesBefore },
      { path: destination, entries: ['child'] },
    ],
  },
];
