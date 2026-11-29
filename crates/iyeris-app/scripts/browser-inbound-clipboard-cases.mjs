const isolatedDownloads = '<fixture-root>/isolated-home/Downloads';
const isolatedDocuments = '<fixture-root>/isolated-home/Documents';
const sourceRoot = 'isolated-home/Clipboard Sources';
const downloadPath = 'isolated-home/Downloads';
const documentPath = 'isolated-home/Documents';

const copiedFirst = 'copied source # 25% café.txt';
const copiedSecond = 'copied second Ω.txt';
const copiedFirstBytes = 'copied clipboard bytes\nsecond line Ω\n';
const copiedSecondBytes = 'second copied clipboard bytes\n';
const cutName = 'cut source # 35% 東京.txt';
const cutBytes = 'cut clipboard fixture bytes\n';
const externalName = 'external losing source.txt';
const externalBytes = 'OS clipboard must lose to local selection\n';
const disabledName = 'disabled source.txt';
const disabledBytes = 'disabled clipboard source bytes\n';
const conflictName = 'conflict cut.txt';
const conflictSourceBytes = 'incoming cut conflict bytes\n';
const conflictDestinationBytes = 'existing destination bytes must survive cancel\n';
const lateName = 'late source.txt';
const lateBytes = 'stale inbound clipboard bytes\n';

const downloadsWithoutClipboard = ['download.txt'];
const downloadsWithCopies = ['download.txt', copiedFirst, copiedSecond].sort();

function isolatedClipboardSettings(startupPath, globalClipboard = true) {
  return { startupPath, globalClipboard };
}

export default [
  {
    name: 'browser-inbound-clipboard-copy',
    fixtureName: 'inbound-clipboard-copy',
    script: 'browser-inbound-clipboard-copy.json',
    fixtureIsolatedProfile: true,
    initializeRecovery: true,
    fixtureInboundClipboard: {
      operation: 'copy',
      paths: [
        `${sourceRoot}/${copiedFirst}`,
        `${sourceRoot}/${copiedSecond}`,
      ],
    },
    settingsBeforeRun: isolatedClipboardSettings(isolatedDownloads),
    statusIncludes: 'Copy completed',
    requiredKeys: [`entry-${copiedFirst}`, `entry-${copiedSecond}`],
    addressValueEquals: isolatedDownloads,
    settingsValues: {
      startupPath: downloadPath,
      globalClipboard: true,
    },
    filesystem: [
      { path: `${sourceRoot}/${copiedFirst}`, contents: copiedFirstBytes },
      { path: `${sourceRoot}/${copiedSecond}`, contents: copiedSecondBytes },
      { path: `${downloadPath}/${copiedFirst}`, contents: copiedFirstBytes },
      { path: `${downloadPath}/${copiedSecond}`, contents: copiedSecondBytes },
    ],
    directoryEntriesEquals: [
      {
        path: sourceRoot,
        entries: [copiedFirst, copiedSecond],
      },
      {
        path: downloadPath,
        entries: downloadsWithCopies,
      },
    ],
  },
  {
    name: 'browser-inbound-clipboard-cut',
    fixtureName: 'inbound-clipboard-cut',
    script: 'browser-inbound-clipboard-cut.json',
    fixtureIsolatedProfile: true,
    initializeRecovery: true,
    fixtureInboundClipboard: {
      operation: 'cut',
      paths: [`${sourceRoot}/${cutName}`],
    },
    settingsBeforeRun: isolatedClipboardSettings(isolatedDownloads),
    statusIncludes: 'Move completed',
    requiredKeys: [`entry-${cutName}`],
    addressValueEquals: isolatedDownloads,
    settingsValues: {
      startupPath: downloadPath,
      globalClipboard: true,
    },
    filesystem: [
      { path: `${downloadPath}/${cutName}`, contents: cutBytes },
    ],
    filesystemAbsent: [`${sourceRoot}/${cutName}`],
    directoryEntriesEquals: [
      { path: sourceRoot, entries: [] },
      { path: downloadPath, entries: [...downloadsWithoutClipboard, cutName].sort() },
    ],
  },
  {
    name: 'browser-inbound-clipboard-local-precedence',
    fixtureName: 'inbound-clipboard-local-precedence',
    script: 'browser-inbound-clipboard-local-precedence.json',
    fixtureIsolatedProfile: true,
    initializeRecovery: true,
    fixtureInboundClipboard: {
      operation: 'cut',
      paths: [`${sourceRoot}/${externalName}`],
    },
    settingsBeforeRun: isolatedClipboardSettings(isolatedDocuments),
    statusIncludes: 'Copy completed',
    requiredKeys: ['entry-readme.txt'],
    absentKeys: ['entry-external losing source.txt'],
    addressValueEquals: isolatedDownloads,
    settingsValues: {
      startupPath: downloadPath,
      globalClipboard: true,
    },
    filesystem: [
      { path: `${documentPath}/readme.txt`, contents: 'visible fixture file\n' },
      { path: `${downloadPath}/readme.txt`, contents: 'visible fixture file\n' },
      { path: `${sourceRoot}/${externalName}`, contents: externalBytes },
    ],
    filesystemAbsent: [`${downloadPath}/${externalName}`],
    directoryEntriesEquals: [
      { path: sourceRoot, entries: [externalName] },
      { path: downloadPath, entries: ['download.txt', 'readme.txt'] },
    ],
  },
  {
    name: 'browser-inbound-clipboard-disabled',
    fixtureName: 'inbound-clipboard-disabled',
    script: 'browser-inbound-clipboard-disabled.json',
    fixtureIsolatedProfile: true,
    fixtureInboundClipboard: {
      operation: 'cut',
      paths: [`${sourceRoot}/${disabledName}`],
    },
    settingsBeforeRun: isolatedClipboardSettings(isolatedDownloads, false),
    disabledKeys: ['file-paste'],
    addressValueEquals: isolatedDownloads,
    settingsValues: {
      startupPath: downloadPath,
      globalClipboard: false,
    },
    filesystem: [
      { path: `${sourceRoot}/${disabledName}`, contents: disabledBytes },
    ],
    filesystemAbsent: [`${downloadPath}/${disabledName}`],
    directoryEntriesEquals: [
      { path: sourceRoot, entries: [disabledName] },
      { path: downloadPath, entries: downloadsWithoutClipboard },
    ],
  },
  {
    name: 'browser-inbound-clipboard-empty',
    fixtureName: 'inbound-clipboard-empty',
    script: 'browser-inbound-clipboard-empty.json',
    fixtureIsolatedProfile: true,
    initializeRecovery: true,
    fixtureInboundClipboard: { operation: 'copy', paths: [] },
    settingsBeforeRun: isolatedClipboardSettings(isolatedDownloads),
    enabledKeys: ['file-paste'],
    requiredKeys: ['action-status'],
    statusIncludes: 'Clipboard has no files to paste',
    addressValueEquals: isolatedDownloads,
    settingsValues: {
      startupPath: downloadPath,
      globalClipboard: true,
    },
    filesystem: [
      { path: `${downloadPath}/download.txt`, contents: 'download fixture file\n' },
    ],
    filesystemAbsent: [`${downloadPath}/copied source # 25% café.txt`],
    directoryEntriesEquals: [
      { path: sourceRoot, entries: [] },
      { path: downloadPath, entries: downloadsWithoutClipboard },
    ],
  },
  {
    name: 'browser-inbound-clipboard-fixture-no-payload',
    fixtureName: 'inbound-clipboard-fixture-no-payload',
    script: 'browser-inbound-clipboard-fixture-no-payload.json',
    fixtureIsolatedProfile: true,
    fixtureInboundClipboardWithoutPayload: true,
    initializeRecovery: true,
    settingsBeforeRun: isolatedClipboardSettings(isolatedDownloads),
    enabledKeys: ['file-paste'],
    requiredKeys: ['action-status', 'entry-download.txt'],
    statusIncludes: 'Clipboard has no files to paste',
    addressValueEquals: isolatedDownloads,
    settingsValues: {
      startupPath: downloadPath,
      globalClipboard: true,
    },
    filesystem: [
      { path: `${downloadPath}/download.txt`, contents: 'download fixture file\n' },
    ],
    directoryEntriesEquals: [
      { path: sourceRoot, entries: [] },
      { path: downloadPath, entries: downloadsWithoutClipboard },
    ],
    orderedItems: ['entry-download.txt'],
  },
  {
    name: 'browser-inbound-clipboard-conflict-cancel',
    fixtureName: 'inbound-clipboard-conflict-cancel',
    script: 'browser-inbound-clipboard-conflict-cancel.json',
    fixtureIsolatedProfile: true,
    initializeRecovery: true,
    fixtureInboundClipboard: {
      operation: 'cut',
      paths: [`${sourceRoot}/${conflictName}`],
    },
    settingsBeforeRun: isolatedClipboardSettings(isolatedDownloads),
    requiredKeys: ['file-conflict-panel', 'conflict-cancel'],
    addressValueEquals: isolatedDownloads,
    settingsValues: {
      startupPath: downloadPath,
      globalClipboard: true,
    },
    filesystem: [
      { path: `${sourceRoot}/${conflictName}`, contents: conflictSourceBytes },
      { path: `${downloadPath}/${conflictName}`, contents: conflictDestinationBytes },
    ],
    directoryEntriesEquals: [
      { path: sourceRoot, entries: [conflictName] },
      { path: downloadPath, entries: [...downloadsWithoutClipboard, conflictName].sort() },
    ],
  },
  {
    name: 'browser-inbound-clipboard-stale-navigation',
    fixtureName: 'inbound-clipboard-stale-navigation',
    script: 'browser-inbound-clipboard-stale-navigation.json',
    fixtureIsolatedProfile: true,
    initializeRecovery: true,
    fixtureInboundClipboard: {
      operation: 'copy',
      paths: [`${sourceRoot}/${lateName}`],
    },
    fixtureInboundClipboardDelayMs: 3000,
    settingsBeforeRun: isolatedClipboardSettings(isolatedDocuments),
    addressValueEquals: isolatedDownloads,
    settingsValues: {
      startupPath: downloadPath,
      globalClipboard: true,
    },
    filesystem: [
      { path: `${sourceRoot}/${lateName}`, contents: lateBytes },
    ],
    filesystemAbsent: [`${documentPath}/${lateName}`, `${downloadPath}/${lateName}`],
    directoryEntriesEquals: [
      { path: sourceRoot, entries: [lateName] },
      { path: downloadPath, entries: downloadsWithoutClipboard },
    ],
  },
];
