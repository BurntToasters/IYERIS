import { createHash } from 'node:crypto';
import {
  ARCHIVE_PREVIEW_BASIC_ENTRIES,
  ARCHIVE_PREVIEW_COMPOUND_ENTRIES,
  ARCHIVE_PREVIEW_SECOND_ENTRIES,
  ARCHIVE_PREVIEW_WATCH_AFTER,
  archivePreviewManyEntries,
  createStoredZip,
  createTarGzip,
} from './archive-preview-fixtures.mjs';

const documents = 'isolated-home/Documents';
const destination = `${documents}/Archive Preview Destination`;
const destinationBytes = 'preserve destination bytes\n';
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const utf8Size = (text) => Buffer.byteLength(text, 'utf8');
const formatBytes = (bytes) => {
  if (bytes < 1024) return `${bytes} B`;
  const amount = (bytes / 1024).toFixed(1).replace(/\.0$/, '');
  return `${amount} KB`;
};
const sumEntrySizes = (entries) =>
  entries.reduce(
    (sum, entry) => sum + (entry.directory || entry.name.endsWith('/') ? 0 : utf8Size(entry.contents ?? '')),
    0
  );
const summary = (files, folders, bytes) =>
  `${files} ${files === 1 ? 'file' : 'files'}, ${folders} ${folders === 1 ? 'folder' : 'folders'}; total listed size ${formatBytes(bytes)}.`;
const row = (index, name, kind, size = null) => ({
  index,
  name,
  label: size === null ? `${name}, ${kind}` : `${name}, ${kind} · ${size} B`,
});
const readOnlyEvidence = (archiveName, archiveBytes) => ({
  snapshotDirectory: documents,
  filesystem: [
    { path: `${documents}/${archiveName}`, sha256: sha256(archiveBytes) },
    { path: `${destination}/keep.txt`, contents: destinationBytes },
  ],
  directoryEntriesEquals: [{ path: destination, entries: ['keep.txt'] }],
});
const basicBytes = createStoredZip(ARCHIVE_PREVIEW_BASIC_ENTRIES);
const secondBytes = createStoredZip(ARCHIVE_PREVIEW_SECOND_ENTRIES);
const manyEntries = archivePreviewManyEntries();
const manyBytes = createStoredZip(manyEntries);
const compoundBytes = createTarGzip(ARCHIVE_PREVIEW_COMPOUND_ENTRIES);
const compoundTotal = sumEntrySizes(ARCHIVE_PREVIEW_COMPOUND_ENTRIES);
const basicTotal = sumEntrySizes(ARCHIVE_PREVIEW_BASIC_ENTRIES);
const manyTotal = sumEntrySizes(manyEntries);
const secondTotal = sumEntrySizes(ARCHIVE_PREVIEW_SECOND_ENTRIES);
const compoundFileSize = utf8Size('compound archive bytes\n');

export default [
  {
    name: 'browser-archive-preview-basic',
    fixtureName: 'archive-preview-basic',
    script: 'fixture:archive-preview-open.json',
    requiresMac: true,
    captureAtSize: '1000x600',
    fixtureTimeZone: 'America/Los_Angeles',
    fixtureLocale: 'de_DE.UTF-8',
    requiredKeys: [
      'preview-panel',
      'preview-title',
      'preview-close',
      'archive-preview-scroll',
      'archive-preview-summary',
      'archive-preview-entries',
      'archive-preview-file-info',
      'archive-preview-file-size',
      'archive-preview-file-path',
    ],
    roles: {
      'archive-preview-scroll': 'region',
      'archive-preview-entries': 'list',
      'archive-preview-entry-0': 'list-item',
    },
    archivePreviewContract: {
      summaryEquals: summary(2, 2, basicTotal),
      expectedRowCount: 4,
      rows: [
        row(0, 'empty folder/', 'Folder'),
        row(1, 'Project/', 'Folder'),
        row(2, 'Project/nested Ω.txt', 'File', utf8Size('nested archive payload Ω\n')),
        row(3, 'Read Me # 17%.txt', 'File', utf8Size('outer archive payload\n')),
      ],
    },
    labelsEqual: [
      { key: 'archive-preview-file-name', equals: 'Name: Archive.zip' },
    ],
    labelsInclude: [
      { key: 'archive-preview-file-type', includes: ['ZIP archive'] },
      { key: 'archive-preview-file-modified', includes: ['31.12.2023', '16:15:00'] },
      { key: 'archive-preview-file-size', includes: [`${basicBytes.length} B`] },
      { key: 'archive-preview-file-path', includes: ['Archive.zip'] },
    ],
    ...readOnlyEvidence('Archive.zip', basicBytes),
  },
  {
    name: 'browser-archive-preview-empty',
    fixtureName: 'archive-preview-empty',
    script: 'fixture:archive-preview-open.json',
    requiresMac: true,
    requiredKeys: [
      'preview-panel',
      'archive-preview-summary',
      'archive-preview-empty',
      'archive-preview-file-info',
    ],
    labelsEqual: [{ key: 'archive-preview-empty', equals: 'Archive is empty.' }],
    archivePreviewContract: {
      summaryEquals: summary(0, 0, 0),
      expectedRowCount: 0,
    },
    absentKeys: ['archive-preview-entries', 'archive-preview-entry-0', 'archive-preview-more'],
    ...readOnlyEvidence('Empty.zip', createStoredZip([])),
  },
  {
    name: 'browser-archive-preview-many',
    fixtureName: 'archive-preview-many',
    script: 'fixture:archive-preview-open.json',
    requiresMac: true,
    requiredKeys: [
      'archive-preview-summary',
      'archive-preview-entries',
      'archive-preview-entry-0',
      'archive-preview-entry-99',
      'archive-preview-more',
    ],
    absentKeys: ['archive-preview-entry-100'],
    archivePreviewContract: {
      summaryEquals: summary(105, 0, manyTotal),
      expectedRowCount: 100,
      expectedIndices: Array.from({ length: 100 }, (_, index) => index),
      rows: [
        row(0, 'member-000.txt', 'File', utf8Size('payload-000\n')),
        row(99, 'member-099.txt', 'File', utf8Size('payload-099\n')),
      ],
      moreEquals: '5 more entries not shown.',
    },
    ...readOnlyEvidence('Many.zip', manyBytes),
  },
  {
    name: 'browser-archive-preview-corrupt',
    fixtureName: 'archive-preview-corrupt',
    script: 'fixture:archive-preview-open.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'archive-preview-state', 'archive-preview-error'],
    absentKeys: ['archive-preview-summary', 'archive-preview-entries', 'archive-preview-entry-0'],
    roles: { 'archive-preview-error': 'alert' },
    archivePreviewContract: {
      statusKey: 'archive-preview-state',
      statusEquals: 'Failed to list archive contents.',
      errorKey: 'archive-preview-error',
      errorNonEmpty: true,
      expectedRowCount: 0,
    },
    ...readOnlyEvidence('Corrupt.zip', Buffer.from('not a ZIP directory', 'utf8')),
  },
  {
    name: 'browser-archive-preview-recognized-unsupported',
    fixtureName: 'archive-preview-unsupported',
    script: 'fixture:archive-preview-open.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'archive-preview-unsupported', 'archive-preview-file-info'],
    absentKeys: ['archive-preview-state', 'archive-preview-error', 'archive-preview-summary', 'archive-preview-entry-0'],
    archivePreviewContract: {
      statusKey: 'archive-preview-unsupported',
      statusEquals:
        'This archive format is recognized, but preview and extract are not supported in IYERIS.',
      expectedRowCount: 0,
    },
    ...readOnlyEvidence('Unsupported.rar', Buffer.from('fixture RAR marker')),
  },
  {
    name: 'browser-archive-preview-compound-tar-gz',
    fixtureName: 'archive-preview-compound',
    script: 'fixture:archive-preview-open.json',
    requiresMac: true,
    requiredKeys: [
      'preview-panel',
      'archive-preview-summary',
      'archive-preview-entry-0',
      'archive-preview-entry-1',
      'archive-preview-file-type',
    ],
    roles: { 'archive-preview-entry-0': 'list-item', 'archive-preview-entry-1': 'list-item' },
    archivePreviewContract: {
      summaryEquals: summary(1, 1, compoundTotal),
      expectedRowCount: 2,
      rows: [
        row(0, 'Compound Folder', 'Folder'),
        row(1, 'Compound Folder/compound.txt', 'File', compoundFileSize),
      ],
    },
    labelsInclude: [
      { key: 'archive-preview-file-type', includes: ['GZ archive'] },
      { key: 'archive-preview-file-path', includes: ['Compound.tar.gz'] },
      { key: 'archive-preview-file-size', includes: [`${compoundBytes.length} B`] },
    ],
    ...readOnlyEvidence('Compound.tar.gz', compoundBytes),
  },
  {
    name: 'browser-archive-preview-switch',
    fixtureName: 'archive-preview-switch',
    script: 'fixture:archive-preview-switch.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'archive-preview-summary', 'archive-preview-entry-0'],
    absentKeys: ['archive-preview-entry-1'],
    archivePreviewContract: {
      summaryEquals: summary(1, 0, secondTotal),
      expectedRowCount: 1,
      rows: [row(0, 'second-only.txt', 'File', utf8Size('second archive bytes\n'))],
      absentNames: ['Project/nested Ω.txt', 'Read Me # 17%.txt'],
    },
    snapshotDirectory: documents,
    filesystem: [
      { path: `${documents}/Archive.zip`, sha256: sha256(basicBytes) },
      { path: `${documents}/Second.zip`, sha256: sha256(secondBytes) },
      { path: `${destination}/keep.txt`, contents: destinationBytes },
    ],
    directoryEntriesEquals: [{ path: destination, entries: ['keep.txt'] }],
  },
  {
    name: 'browser-archive-preview-selection-change',
    fixtureName: 'archive-preview-selection-change',
    script: 'fixture:archive-preview-selection-change.json',
    requiresMac: true,
    requiredKeys: ['preview-panel', 'preview-content'],
    absentKeys: ['archive-preview-summary', 'archive-preview-entries', 'archive-preview-entry-0'],
    labelsInclude: [{ key: 'preview-content', includes: ['visible fixture file'] }],
    labelsExclude: [{ key: 'preview-content', excludes: ['Project/nested.txt'] }],
    selectedKeysExactly: ['entry-readme.txt'],
    snapshotDirectory: documents,
    filesystem: [
      { path: `${documents}/Archive.zip`, sha256: sha256(basicBytes) },
      { path: `${destination}/keep.txt`, contents: destinationBytes },
    ],
    directoryEntriesEquals: [{ path: destination, entries: ['keep.txt'] }],
  },
  {
    name: 'browser-archive-preview-escape-dismiss',
    fixtureName: 'archive-preview-dismiss',
    script: 'fixture:archive-preview-dismiss.json',
    requiresMac: true,
    absentKeys: [
      'preview-panel',
      'archive-preview-summary',
      'archive-preview-entries',
      'archive-preview-entry-0',
    ],
    snapshotDirectory: documents,
    filesystem: [
      { path: `${documents}/Archive.zip`, sha256: sha256(basicBytes) },
      { path: `${destination}/keep.txt`, contents: destinationBytes },
    ],
    directoryEntriesEquals: [{ path: destination, entries: ['keep.txt'] }],
  },
  {
    name: 'browser-archive-preview-keyboard-narrow',
    fixtureName: 'archive-preview-keyboard',
    script: 'fixture:archive-preview-keyboard.json',
    requiresMac: true,
    captureAtSize: '1000x500',
    requiredKeys: [
      'preview-panel',
      'preview-header',
      'preview-close',
      'archive-preview-scroll',
      'archive-preview-summary',
      'archive-preview-entries',
      'archive-preview-entry-0',
      'archive-preview-entry-99',
      'archive-preview-more',
    ],
    focusedKey: 'archive-preview-scroll',
    scrollAtMaximum: [{ key: 'archive-preview-scroll', axis: 'vertical' }],
    boundsWithin: [
      { key: 'preview-close', container: 'preview-header', fullyContained: true },
      { key: 'archive-preview-scroll', container: 'preview-panel', fullyContained: true },
    ],
    archivePreviewContract: {
      summaryEquals: summary(105, 0, manyTotal),
      expectedRowCount: 100,
      expectedIndices: Array.from({ length: 100 }, (_, index) => index),
      rows: [
        row(0, 'member-000.txt', 'File', utf8Size('payload-000\n')),
        row(99, 'member-099.txt', 'File', utf8Size('payload-099\n')),
      ],
      moreEquals: '5 more entries not shown.',
    },
    ...readOnlyEvidence('Many.zip', manyBytes),
  },
  {
    name: 'browser-archive-preview-watcher-refresh',
    fixtureName: 'archive-preview-watcher',
    script: 'watcher-archive-preview.json',
    requiresMac: true,
    externalWatcher: true,
    watcherMutation: 'archive-replace',
    archivePreviewWatcher: true,
    requiredKeys: ['preview-panel', 'archive-preview-summary', 'archive-preview-entry-0'],
    absentKeys: ['archive-preview-entry-1'],
    archivePreviewContract: {
      summaryEquals: summary(1, 0, sumEntrySizes(ARCHIVE_PREVIEW_WATCH_AFTER)),
      expectedRowCount: 1,
      rows: [
        row(0, 'after-refresh.txt', 'File', utf8Size('after watcher refresh Ω\n')),
      ],
      absentNames: ['before-refresh.txt'],
    },
    filesystem: [
      {
        path: `${documents}/Watch.zip`,
        sha256: sha256(createStoredZip(ARCHIVE_PREVIEW_WATCH_AFTER)),
      },
      { path: `${destination}/keep.txt`, contents: destinationBytes },
    ],
    directoryEntriesEquals: [{ path: destination, entries: ['keep.txt'] }],
  },
];
