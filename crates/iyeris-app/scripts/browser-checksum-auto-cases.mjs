// E2E failure modes, recorded before the native checksum implementation:
// 1. Automatic checksums default on, or the opt-in setting is lost after restart.
// 2. A checksum starts while Inspector is closed or the app window is unfocused.
// 3. Empty selection or a multi-item selection starts automatic work.
// 4. The 10 MiB boundary is off by one: 10 MiB - 1 byte must auto-hash; 10 MiB must not.
// 5. A selected file is hashed with the wrong algorithm or the digest differs from its bytes.
// 6. Changing the active pane or selected path lets an earlier completion replace the current result.
// 7. Cancel leaves a result published or reports success while work is still active.
// 8. Manual hashing is unavailable for an auto-excluded file, or copy returns a different digest.
// 9. Checksumming changes file contents or metadata, writes to a host profile, or uses the host clipboard.
// 10. Replacing bytes at the same path while a checksum is pending fails to invalidate and rehash.

const SHA256_UNDER_LIMIT =
  '519cd7ab04f8eec146385149912f88388f8d4db2eda89a0990e7e546c3485010';
const SHA256_DOWNLOAD =
  '892688a17ac117a41ef261fd648b1429e8544c6e708e5b6b2895d84ad5931a73';
const SHA256_UNDER_LIMIT_REPLACEMENT =
  'bc6f31fd398969b63fdabcea594fffe0f8efcb6a7690b47c8527e800ca6de3f8';
const MD5_AT_LIMIT = '2372ca1fec5cf0e587f0ed51dc204b32';
const SETTINGS_AUTO_CHECKSUM_HELP =
  'Auto-checksum runs only when this window is focused and Inspector is open, for selected regular files smaller than 10 MiB.';

function expectedAudit(overrides = {}) {
  return {
    automatic_requests: 0,
    manual_requests: 0,
    cancelled_requests: 0,
    stale_completions: 0,
    changed_file_invalidations: 0,
    has_result: false,
    fixture_clipboard: null,
    ...overrides,
  };
}

export default [
  {
    name: 'browser-checksum-auto-settings-default-off',
    fixtureName: 'checksum-auto-settings-default-off',
    script: 'browser-checksum-auto-settings-default-off.json',
    requiredKeys: ['settings-panel', 'settings-auto-checksum-toggle', 'settings-auto-checksum-help'],
    uncheckedKeys: ['settings-auto-checksum-toggle'],
    labelsEqual: [
      { key: 'settings-auto-checksum-toggle', equals: 'Automatically calculate checksums' },
      { key: 'settings-auto-checksum-help', equals: SETTINGS_AUTO_CHECKSUM_HELP },
    ],
    checksumAudit: expectedAudit(),
  },
  {
    name: 'browser-checksum-auto-settings-opt-in-restart',
    fixtureName: 'checksum-auto-under-limit',
    script: 'browser-checksum-auto-settings-opt-in.json',
    restartScript: 'browser-checksum-auto-settings-restart.json',
    settingsBeforeRun: {
      enableAutoChecksum: false,
      defaultChecksumAlgorithm: 'sha256',
      theme: 'nord',
      showHiddenFiles: true,
      sortBy: 'size',
    },
    requiredKeys: ['inspector-panel', 'inspector-checksum-algo-sha256', 'inspector-checksum-value'],
    checkedKeys: ['inspector-checksum-algo-sha256'],
    labelsEqual: [
      {
        key: 'inspector-checksum-value',
        equals: `SHA-256: ${SHA256_UNDER_LIMIT}`,
      },
    ],
    settingsValues: {
      enableAutoChecksum: true,
      defaultChecksumAlgorithm: 'sha256',
      theme: 'nord',
      showHiddenFiles: true,
      sortBy: 'size',
    },
    checksumAudit: expectedAudit({
      automatic_requests: 1,
      algorithm: 'sha256',
      has_result: true,
      result: SHA256_UNDER_LIMIT,
      window_focused: true,
    }),
    restartRequiredKeys: ['inspector-panel', 'inspector-checksum-algo-sha256', 'inspector-checksum-value'],
    restartCheckedKeys: ['inspector-checksum-algo-sha256'],
    restartSettingsValues: {
      enableAutoChecksum: true,
      defaultChecksumAlgorithm: 'sha256',
      theme: 'nord',
      showHiddenFiles: true,
      sortBy: 'size',
    },
    restartChecksumAudit: expectedAudit({
      automatic_requests: 1,
      algorithm: 'sha256',
      has_result: true,
      result: SHA256_UNDER_LIMIT,
      window_focused: true,
    }),
    restartLabelsEqual: [
      {
        key: 'inspector-checksum-value',
        equals: `SHA-256: ${SHA256_UNDER_LIMIT}`,
      },
    ],
  },
  {
    name: 'browser-checksum-auto-under-10-mib-minus-one-byte',
    fixtureName: 'checksum-auto-under-limit',
    script: 'browser-checksum-auto-under-limit.json',
    settingsBeforeRun: { enableAutoChecksum: true },
    snapshotDirectory: 'isolated-home',
    requiredKeys: ['inspector-panel', 'inspector-checksum-algo-sha256', 'inspector-checksum-value'],
    checkedKeys: ['inspector-checksum-algo-sha256'],
    selectedKeys: ['entry-auto-under-limit.bin'],
    labelsEqual: [
      {
        key: 'inspector-checksum-value',
        equals: `SHA-256: ${SHA256_UNDER_LIMIT}`,
      },
    ],
    checksumAudit: expectedAudit({
      automatic_requests: 1,
      algorithm: 'sha256',
      has_result: true,
      result: SHA256_UNDER_LIMIT,
      window_focused: true,
    }),
  },
  {
    name: 'browser-checksum-auto-exact-10-mib-manual-copy',
    fixtureName: 'checksum-auto-exact-limit',
    script: 'browser-checksum-auto-exact-limit-manual-copy.json',
    settingsBeforeRun: { enableAutoChecksum: true, defaultChecksumAlgorithm: 'sha256' },
    snapshotDirectory: 'isolated-home',
    requiredKeys: [
      'inspector-panel',
      'inspector-checksum-algo-md5',
      'inspector-checksum-value',
      'inspector-checksum-copy',
      'inspector-checksum-status',
    ],
    checkedKeys: ['inspector-checksum-algo-md5'],
    selectedKeys: ['entry-auto-at-limit.bin'],
    labelsEqual: [
      { key: 'inspector-checksum-value', equals: `MD5: ${MD5_AT_LIMIT}` },
    ],
    labelsInclude: {
      key: 'inspector-checksum-status',
      includes: [`MD5 copied to fixture clipboard: ${MD5_AT_LIMIT}`],
    },
    settingsValues: { enableAutoChecksum: true, defaultChecksumAlgorithm: 'sha256' },
    checksumAudit: expectedAudit({
      automatic_requests: 0,
      manual_requests: 1,
      algorithm: 'md5',
      has_result: true,
      result: MD5_AT_LIMIT,
      fixture_clipboard: MD5_AT_LIMIT,
      window_focused: true,
    }),
  },
  {
    name: 'browser-checksum-auto-narrow-inspector-manual-copy',
    fixtureName: 'checksum-auto-exact-limit',
    script: 'browser-checksum-auto-narrow-manual-copy.json',
    captureAtSize: '800x500',
    settingsBeforeRun: { enableAutoChecksum: true, defaultChecksumAlgorithm: 'sha256' },
    snapshotDirectory: 'isolated-home',
    requiredKeys: [
      'inspector-panel',
      'inspector-checksum-algo-md5',
      'inspector-checksum',
      'inspector-checksum-value',
      'inspector-checksum-copy',
      'inspector-checksum-status',
    ],
    boundsWithinViewport: [
      'inspector-panel',
      'inspector-checksum-algo-md5',
      'inspector-checksum',
      'inspector-checksum-copy',
      'inspector-checksum-status',
    ],
    checkedKeys: ['inspector-checksum-algo-md5'],
    selectedKeys: ['entry-auto-at-limit.bin'],
    labelsEqual: [{ key: 'inspector-checksum-value', equals: `MD5: ${MD5_AT_LIMIT}` }],
    labelsInclude: {
      key: 'inspector-checksum-status',
      includes: [`MD5 copied to fixture clipboard: ${MD5_AT_LIMIT}`],
    },
    settingsValues: { enableAutoChecksum: true, defaultChecksumAlgorithm: 'sha256' },
    checksumAudit: expectedAudit({
      automatic_requests: 0,
      manual_requests: 1,
      algorithm: 'md5',
      has_result: true,
      result: MD5_AT_LIMIT,
      fixture_clipboard: MD5_AT_LIMIT,
      window_focused: true,
    }),
  },
  {
    name: 'browser-checksum-auto-inspector-closed',
    fixtureName: 'checksum-auto-under-limit',
    script: 'browser-checksum-auto-inspector-closed.json',
    settingsBeforeRun: { enableAutoChecksum: true },
    snapshotDirectory: 'isolated-home/Documents',
    absentKeys: ['inspector-panel', 'inspector-checksum-value'],
    selectedKeys: ['entry-auto-under-limit.bin'],
    checksumAudit: expectedAudit({ window_focused: true, scope_active: false }),
  },
  {
    name: 'browser-checksum-auto-window-background',
    fixtureName: 'checksum-auto-under-limit',
    script: 'browser-checksum-auto-window-background.json',
    settingsBeforeRun: { enableAutoChecksum: true },
    requiredKeys: ['inspector-panel', 'inspector-checksum-algo-sha256', 'inspector-checksum-value'],
    selectedKeys: ['entry-auto-under-limit.bin'],
    labelsEqual: [
      { key: 'inspector-checksum-value', equals: 'SHA-256 has not been calculated.' },
    ],
    checksumAudit: expectedAudit({ window_focused: false }),
  },
  {
    name: 'browser-checksum-auto-empty-selection',
    fixtureName: 'checksum-auto-empty-multiple',
    script: 'browser-checksum-auto-empty-selection.json',
    settingsBeforeRun: { enableAutoChecksum: true },
    requiredKeys: ['inspector-panel'],
    absentKeys: ['inspector-checksum-algo-sha256', 'inspector-checksum'],
    checksumAudit: expectedAudit(),
  },
  {
    name: 'browser-checksum-auto-multiple-selection',
    fixtureName: 'checksum-auto-empty-multiple',
    script: 'browser-checksum-auto-multiple-selection.json',
    settingsBeforeRun: { enableAutoChecksum: true },
    requiredKeys: ['inspector-panel'],
    absentKeys: ['inspector-checksum-algo-sha256', 'inspector-checksum', 'inspector-checksum-value'],
    selectedKeys: [
      'entry-Project',
      'entry-auto-first.txt',
      'entry-auto-second.txt',
      'entry-readme.txt',
    ],
    checksumAudit: expectedAudit({ window_focused: true, scope_active: false }),
  },
  {
    name: 'browser-checksum-auto-active-pane-stale-completion',
    fixtureName: 'checksum-auto-under-limit',
    script: 'browser-checksum-auto-active-pane-stale.json',
    fixtureChecksumDelayMs: 400,
    settingsBeforeRun: {
      enableAutoChecksum: true,
      dualPaneEnabled: true,
      activePane: 'left',
      dualPanePath: '<fixture-root>/isolated-home/Downloads',
    },
    snapshotDirectory: 'isolated-home',
    requiredKeys: ['inspector-panel', 'dual-pane-right-entry-download.txt', 'inspector-checksum-value'],
    checkedKeys: ['dual-pane-right-activate'],
    selectedKeys: ['dual-pane-right-entry-download.txt'],
    labelsEqual: [
      {
        key: 'inspector-checksum-value',
        equals: `SHA-256: ${SHA256_DOWNLOAD}`,
      },
    ],
    settingsValues: { activePane: 'right' },
    checksumAudit: expectedAudit({
      automatic_requests: 2,
      cancelled_requests: 1,
      stale_completions: 1,
      algorithm: 'sha256',
      has_result: true,
      result: SHA256_DOWNLOAD,
      window_focused: true,
      fixture_delay_ms: 400,
    }),
  },
  {
    name: 'browser-checksum-auto-cancel',
    fixtureName: 'checksum-auto-under-limit',
    script: 'browser-checksum-auto-cancel.json',
    fixtureChecksumDelayMs: 400,
    settingsBeforeRun: { enableAutoChecksum: true },
    requiredKeys: ['inspector-panel', 'inspector-checksum-value'],
    absentKeys: ['inspector-checksum-copy'],
    labelsEqual: [
      { key: 'inspector-checksum-value', equals: 'Cancellation requested for SHA-256.' },
    ],
    checksumAudit: expectedAudit({
      automatic_requests: 1,
      cancelled_requests: 1,
      stale_completions: 1,
      has_result: false,
      result: null,
      window_focused: true,
      fixture_delay_ms: 400,
    }),
  },
  {
    name: 'browser-checksum-auto-same-path-invalidation',
    fixtureName: 'checksum-auto-under-limit',
    script: 'browser-checksum-auto-same-path-invalidation.json',
    fixtureChecksumDelayMs: 3000,
    fixtureIsolatedProfile: true,
    fixtureChecksumMutation: {
      path: 'isolated-home/Documents/auto-under-limit.bin',
      replacementByte: 'c',
      expectedBytes: 10 * 1024 * 1024 - 1,
      expectedOriginalSha256: SHA256_UNDER_LIMIT,
      expectedReplacementSha256: SHA256_UNDER_LIMIT_REPLACEMENT,
      expectedReadRecords: 2,
    },
    settingsBeforeRun: { enableAutoChecksum: true },
    requiredKeys: ['inspector-panel', 'inspector-checksum-value'],
    selectedKeys: ['entry-auto-under-limit.bin'],
    labelsEqual: [
      {
        key: 'inspector-checksum-value',
        equals: `SHA-256: ${SHA256_UNDER_LIMIT_REPLACEMENT}`,
      },
    ],
    operationQueueContract: {
      visible: true,
      rows: [
        {
          nameIncludes: ['SHA-256 checksum', 'auto-under-limit.bin'],
          status: 'Failed',
          errorIncludes: 'The selected file changed while its checksum was calculated.',
          absentActions: ['retry', 'cancel'],
        },
        {
          nameIncludes: ['SHA-256 checksum', 'auto-under-limit.bin'],
          status: 'Done',
          requiredActions: ['remove'],
        },
      ],
    },
    checksumAudit: expectedAudit({
      automatic_requests: 2,
      changed_file_invalidations: 1,
      algorithm: 'sha256',
      has_result: true,
      result: SHA256_UNDER_LIMIT_REPLACEMENT,
      window_focused: true,
      fixture_delay_ms: 3000,
    }),
  },
];
