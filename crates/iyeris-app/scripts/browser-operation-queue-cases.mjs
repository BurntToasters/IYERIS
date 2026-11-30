const queueRows = (rows, extra = {}) => ({ visible: true, rows, ...extra });

const copyToDownloads = {
  nameIncludes: ['Copy 2 items to', 'isolated-home/Downloads'],
};
const duplicateInDocuments = {
  nameIncludes: ['Duplicate 1 item to', 'isolated-home/Documents'],
};

const cases = [
  {
    name: 'browser-operation-queue-fifo',
    fixtureName: 'transfer-progress-queue-fifo',
    script: 'browser-operation-queue-fifo.json',
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'operation-queue-collapse'],
    operationQueueContract: queueRows([
      {
        ...copyToDownloads,
        status: 'In progress',
        currentFileIncludes: 'transfer-first.txt',
        progressIncludes: ['1 of 2 items', 'ETA'],
        progressbarIncludes: '1 of 2 items',
        requiredActions: ['cancel'],
      },
      { ...duplicateInDocuments, status: 'Queued', requiredActions: ['cancel'] },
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
    initializeRecovery: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'operation-queue-collapse'],
    operationQueueContract: queueRows(
      [
        {
          ...copyToDownloads,
          status: 'In progress',
          currentFileIncludes: 'transfer-first.txt',
          requiredActions: ['cancel'],
        },
        { ...duplicateInDocuments, status: 'Cancelled', absentActions: ['cancel'] },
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
    name: 'browser-operation-queue-stale-cut-navigation',
    fixtureName: 'transfer-progress-queue-stale-cut',
    script: 'browser-operation-queue-stale-cut-navigation.json',
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    timeoutMs: 25_000,
    activeTabKey: 'tab-2',
    addressValueEquals: '<fixture-root>/isolated-home/Desktop',
    requiredKeys: ['tab-1', 'tab-2', 'entry-readme.txt', 'operation-queue-panel', 'operation-queue-list'],
    operationQueueContract: queueRows([
      {
        nameIncludes: ['Move 2 items to', 'isolated-home/Downloads'],
        status: 'Done',
      },
      {
        nameIncludes: ['Move 1 item to', 'isolated-home/Desktop'],
        status: 'Done',
      },
    ]),
    filesystem: [
      { path: 'isolated-home/Downloads/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Downloads/transfer-second.txt', contents: 'second cancellable source\n' },
      { path: 'isolated-home/Desktop/readme.txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/transfer-first.txt',
      'isolated-home/Documents/transfer-second.txt',
      'isolated-home/Documents/readme.txt',
    ],
    recoveryTransferContract: {
      source: 'isolated-home/Documents/readme.txt',
      destination: 'isolated-home/Desktop/readme.txt',
      kind: 'move',
    },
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
        requiredActions: ['retry'],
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
    operationQueueContract: queueRows(
      [{ ...duplicateInDocuments, status: 'Done' }],
      { exactRows: false }
    ),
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
    name: 'browser-operation-queue-conflict-retry-snapshot',
    fixtureName: 'transfer-progress-conflict',
    script: 'browser-operation-queue-conflict-retry-snapshot.json',
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    settingsBeforeRun: { fileConflictBehavior: 'skip' },
    settingsValues: { fileConflictBehavior: 'overwrite' },
    queueSourceMutation: {
      source: 'isolated-home/Documents/readme.txt',
      hideAtMarker: 'queue-hide-source',
      restoreAtMarker: 'queue-restore-source',
    },
    timeoutMs: 25_000,
    requiredKeys: [
      'operation-queue-panel',
      'operation-queue-list',
      'settings-panel',
      'settings-file-conflict-behavior-overwrite',
    ],
    checkedKeys: ['settings-file-conflict-behavior-overwrite'],
    operationQueueContract: queueRows(
      [{ nameIncludes: ['Copy 1 item to', 'isolated-home/Downloads'], status: 'Done' }],
      { exactRows: false }
    ),
    filesystem: [
      { path: 'isolated-home/Documents/transfer-first.txt', contents: 'first cancellable source\n' },
      { path: 'isolated-home/Documents/transfer-second.txt', contents: 'second cancellable source\n' },
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
      {
        path: 'isolated-home/Downloads/readme.txt',
        contents: 'destination before conflict\n',
      },
    ],
    filesystemAbsent: [
      'isolated-home/Downloads/transfer-first.txt',
      'isolated-home/Downloads/transfer-second.txt',
      'isolated-home/Downloads/readme (2).txt',
    ],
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
    name: 'browser-operation-queue-checksum-owner',
    fixtureName: 'checksum-auto-under-limit',
    script: 'browser-operation-queue-checksum-owner.json',
    fixtureChecksumDelayMs: 3000,
    timeoutMs: 15_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'properties-panel'],
    operationQueueContract: queueRows([
      {
        nameIncludes: ['SHA-256 checksum', 'auto-under-limit.bin'],
        status: 'Done',
        requiredActions: ['remove'],
      },
    ]),
    filesystem: [
      {
        path: 'isolated-home/Documents/auto-under-limit.bin',
        minimumBytes: 10 * 1024 * 1024 - 1,
        sha256: '519cd7ab04f8eec146385149912f88388f8d4db2eda89a0990e7e546c3485010',
      },
    ],
  },
  {
    name: 'browser-operation-queue-delete-owner-failure',
    fixtureName: 'delete-partial',
    script: 'browser-operation-queue-delete-owner-failure.json',
    fixtureDelete: true,
    fixtureDeletePermission: 'isolated-home/Documents/restricted.txt',
    fixtureIsolatedProfile: false,
    settingsBeforeRun: { confirmFileOperations: false },
    settingsValues: { confirmFileOperations: false },
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'delete-outcomes'],
    operationQueueContract: queueRows([
      {
        nameIncludes: ['Delete 2 items'],
        status: 'Failed',
        errorIncludes: 'restricted.txt',
        requiredActions: ['retry'],
      },
    ]),
    filesystem: [
      {
        path: 'isolated-home/Documents/restricted.txt',
        contents: 'fixture permission target bytes\n',
      },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/readme.txt',
      '.iyeris-fixture-trash/readme.txt',
    ],
  },
  {
    name: 'browser-operation-queue-compress-owner-cancel',
    fixtureName: 'archive-cancel',
    script: 'browser-operation-queue-compress-owner-cancel.json',
    timeoutMs: 180_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'archive-status'],
    operationQueueContract: queueRows([
      {
        nameIncludes: ['Create Cancelled.zip'],
        status: 'Cancelled',
      },
    ]),
    statusKey: 'archive-status',
    statusIncludes: 'cancelled',
    filesystem: [
      { path: 'isolated-home/Documents/archive-cancel.bin', minimumBytes: 64 * 1024 * 1024 },
    ],
    filesystemAbsent: ['isolated-home/Documents/Cancelled.zip'],
  },
  {
    name: 'browser-operation-queue-extract-owner',
    fixtureName: 'archive-advanced',
    script: 'browser-operation-queue-extract-owner.json',
    sensitiveValuesAbsent: ['FixtureArchive-Zip-47$Cedar', 'FixtureArchive-Wrong-19%Maple'],
    timeoutMs: 30_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'archive-panel', 'archive-status'],
    operationQueueContract: queueRows([
      {
        nameIncludes: ['Extract Wrong Password Extracted'],
        status: 'Failed',
        errorIncludes: 'password',
        requiredActions: ['remove'],
        absentActions: ['retry'],
      },
    ], { exactRows: false }),
    statusKey: 'archive-status',
    statusIncludes: 'failed',
    filesystem: [
      { path: 'isolated-home/Documents/Protected.zip', minimumBytes: 1 },
      { path: 'isolated-home/Documents/readme.txt', contents: 'visible fixture file\n' },
    ],
    filesystemAbsent: ['isolated-home/Documents/Wrong Password Extracted'],
  },
  {
    name: 'browser-operation-queue-retention',
    fixtureName: 'transfer-progress-queue-retention',
    script: 'browser-operation-queue-retention.json',
    fixtureTransferTwoSources: true,
    initializeRecovery: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list'],
    operationQueueContract: queueRows([
      { ...copyToDownloads, status: 'Cancelled' },
      { ...duplicateInDocuments, status: 'Done' },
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
    initializeRecovery: true,
    timeoutMs: 25_000,
    requiredKeys: ['entry-download.txt'],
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
    initializeRecovery: true,
    timeoutMs: 25_000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-collapse'],
    uncheckedKeys: ['operation-queue-collapse'],
    operationQueueContract: queueRows([], { collapsed: true, count: '1 operation' }),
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

export default cases.map((scenario) => ({
  fixtureIsolatedProfile: true,
  includeFilesystemEvidence: true,
  ...scenario,
}));
