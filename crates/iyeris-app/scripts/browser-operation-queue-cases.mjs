const queueRows = (rows, extra = {}) => ({ visible: true, rows, ...extra });

const copyToDownloads = {
  nameIncludes: ['Copy 2 items to', 'isolated-home/Downloads'],
};
const duplicateInDocuments = {
  nameIncludes: ['Duplicate 1 item to', 'isolated-home/Documents'],
};

export default [
  {
    name: 'browser-operation-queue-fifo',
    fixtureName: 'transfer-progress-queue-fifo',
    script: 'browser-operation-queue-fifo.json',
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'operation-queue-collapse'],
    operationQueueContract: queueRows([
      { ...copyToDownloads, status: 'In progress', currentFileIncludes: 'transfer-first.txt' },
      { ...duplicateInDocuments, status: 'Queued' },
    ]),
    filesystem: [
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-operation-queue-cancel-active',
    fixtureName: 'transfer-progress-queue-cancel-active',
    script: 'browser-operation-queue-cancel-active.json',
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'operation-queue-collapse'],
    statusIncludes: 'Redo completed',
    operationQueueContract: queueRows([
      { ...copyToDownloads, status: 'Cancelled' },
      { ...duplicateInDocuments, status: 'Done' },
    ]),
    filesystem: [
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/readme (2).txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Downloads/transfer-first.txt',
      'isolated-home/Downloads/transfer-second.txt',
    ],
    recoveryTransferContract: {
      source: 'isolated-home/Documents/readme.txt',
      destination: 'isolated-home/Documents/readme (2).txt',
      kind: 'copy',
    },
    includeFilesystemEvidence: true,
  },
  {
    name: 'browser-operation-queue-cancel-queued',
    fixtureName: 'transfer-progress-queue-cancel-queued',
    script: 'browser-operation-queue-cancel-queued.json',
    fixtureTransferTwoSources: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'operation-queue-collapse'],
    operationQueueContract: queueRows(
      [
        { ...copyToDownloads, status: 'In progress', currentFileIncludes: 'transfer-first.txt' },
        { ...duplicateInDocuments, status: 'Cancelled' },
      ],
      { actionKeysAbsent: ['operation-queue-cancel-iyeris-operation-6'] }
    ),
    filesystem: [
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Documents/readme (2).txt'],
  },
  {
    name: 'browser-operation-queue-failure-reveal',
    fixtureName: 'transfer-progress-queue-failure-reveal',
    script: 'browser-operation-queue-failure-reveal.json',
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    queueSourceMutation: {
      source: 'isolated-home/Documents/readme.txt',
      hideAtMarker: 'queue-hide-source',
    },
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list'],
    operationQueueContract: queueRows([
      { ...copyToDownloads, status: 'Cancelled' },
      {
        ...duplicateInDocuments,
        status: 'Failed',
        errorIncludes: 'readme.txt',
        requiredActions: ['operation-queue-retry-iyeris-operation-6'],
      },
    ]),
    filesystem: [
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/readme (2).txt',
      'isolated-home/Downloads/transfer-first.txt',
      'isolated-home/Downloads/transfer-second.txt',
    ],
    includeFilesystemEvidence: true,
  },
  {
    name: 'browser-operation-queue-retry',
    fixtureName: 'transfer-progress-queue-retry',
    script: 'browser-operation-queue-retry.json',
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    queueSourceMutation: {
      source: 'isolated-home/Documents/readme.txt',
      hideAtMarker: 'queue-hide-source',
      restoreAtMarker: 'queue-restore-source',
    },
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list'],
    operationQueueContract: queueRows([
      { ...duplicateInDocuments, status: 'Done' },
    ]),
    filesystem: [
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/readme (2).txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Downloads/transfer-first.txt',
      'isolated-home/Downloads/transfer-second.txt',
    ],
    recoveryTransferContract: {
      source: 'isolated-home/Documents/readme.txt',
      destination: 'isolated-home/Documents/readme (2).txt',
      kind: 'copy',
    },
    includeFilesystemEvidence: true,
  },
  {
    name: 'browser-operation-queue-quiet-fast-success',
    fixtureName: 'file-actions',
    script: 'browser-operation-queue-quiet-fast-success.json',
    initializeRecovery: true,
    requiredKeys: ['entry-readme (2).txt'],
    absentKeys: ['operation-queue-panel', 'operation-queue-list'],
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/readme (2).txt', contents: 'visible fixture file\n' },
    ],
  },
  {
    name: 'browser-operation-queue-retention',
    fixtureName: 'transfer-progress-queue-retention',
    script: 'browser-operation-queue-retention.json',
    fixtureTransferTwoSources: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list'],
    operationQueueContract: queueRows([
      { ...duplicateInDocuments, status: 'Done' },
      { ...copyToDownloads, status: 'Cancelled' },
    ]),
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/readme (2).txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Downloads/transfer-first.txt',
      'isolated-home/Downloads/transfer-second.txt',
    ],
    includeFilesystemEvidence: true,
  },
  {
    name: 'browser-operation-queue-expiry',
    fixtureName: 'transfer-progress-queue-expiry',
    script: 'browser-operation-queue-expiry.json',
    fixtureTransferTwoSources: true,
    timeoutMs: 25_000,
    requiredKeys: ['entry-readme (2).txt'],
    absentKeys: ['operation-queue-panel', 'operation-queue-list'],
    filesystem: [
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/readme (2).txt', contents: 'visible fixture file\n' },
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Downloads/transfer-first.txt',
      'isolated-home/Downloads/transfer-second.txt',
    ],
    includeFilesystemEvidence: true,
  },
  {
    name: 'browser-operation-queue-collapse-persistence',
    fixtureName: 'transfer-progress-queue-collapse',
    script: 'browser-operation-queue-collapse-persistence.json',
    restartScript: 'browser-operation-queue-persistence-after.json',
    fixtureTransferTwoSources: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-collapse'],
    uncheckedKeys: ['operation-queue-collapse'],
    operationQueueContract: queueRows([
      { ...copyToDownloads, status: 'Cancelled' },
    ], { collapsed: true }),
    settingsValues: { operationPanelCollapsed: true },
    restartSettingsValues: { operationPanelCollapsed: true },
    restartAbsentKeys: ['operation-queue-panel', 'operation-queue-list'],
    filesystem: [
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Downloads/transfer-first.txt',
      'isolated-home/Downloads/transfer-second.txt',
    ],
  },
];
