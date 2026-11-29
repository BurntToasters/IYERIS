// These failure modes were recorded before implementing the scenarios below.
export const duplicateFinderFailureModes = [
  'Group selection defaults incorrectly, selects the wrong group, or fails to honor select-all/select-none.',
  'Selection state is stale after a scan or differs from the report selected groups.',
  'The copied report contains unselected groups, omits selected files, changes stable order, or reports wrong paths/bytes.',
  'Report export touches the host clipboard or exposes only a success message without exact fixture-observable contents.',
  'Trash is unavailable, skips confirmation, or moves the keeper instead of only selected duplicate candidates.',
  'Confirm trashes candidates from an unselected group or leaves selected candidates behind while claiming success.',
  'Cancel/Escape mutates selected paths, bypasses the private fixture Trash, or loses candidate bytes.',
  'The keeper or an unrelated duplicate group changes during selected-only Trash.',
  'A keeper replaced after the confirmation opens is accepted as unchanged and its candidates are trashed.',
  'Changed/missing candidate or keeper is not rejected before any candidate mutation.',
  'Equal-size/different-content files are grouped together, or deterministic duplicate groups are ordered inconsistently.',
  'Fixture setup overwrites existing paths, follows a symlink, scans outside the explicit root, or leaves ambiguous artifacts.',
  'A stale-keeper marker is missing/repeated/out of order, or the replacement preserves file identity and fails to test staleness.',
  'The first scan does not apply the 1 MiB minimum and hidden files are included by default.',
  'A fractional minimum is rounded incorrectly, or a file exactly at the minimum is excluded.',
  'The scan uses the global hidden-file preference instead of the Duplicate Finder checkbox.',
  'Invalid minimum input starts a scan, replaces valid groups, or hides the validation error.',
  'Draft scope changes alter a completed scan or its report before another scan is applied.',
  'Closing and reopening the panel loses the last applied scope or applies unsaved drafts.',
  'At 800×500 the scope field, hidden toggle, Scan action, resulting scope, or results are clipped or unusable.',
  'A Duplicate Finder entry point from the command palette stops opening the scanner.',
];

const documents = 'isolated-home/Documents';
const duplicateSet = `${documents}/duplicate-set`;
const privateTrash = '.iyeris-fixture-trash';
const sameBytes = 'same-bytes';
const otherBytes = 'altbytes';
const differentBytes = 'diff-bytes';
const keeperPath = `${duplicateSet}/alpha.bin`;
const betaPath = `${duplicateSet}/beta.bin`;
const gammaPath = `${duplicateSet}/nested/gamma.bin`;
const secondGroupPaths = [`${duplicateSet}/other-alpha.bin`, `${duplicateSet}/other-beta.bin`];
const hiddenPaths = [`${duplicateSet}/.hidden-alpha.bin`, `${duplicateSet}/.hidden-beta.bin`];
const distinctPath = `${duplicateSet}/different.bin`;
const duplicateFixtureName = 'duplicate-finder-actions';

const reportText = [
  `Duplicate scan root: <fixture-root>/${documents}`,
  'Minimum file size: 0 MiB (0 bytes)',
  'Include hidden files: no',
  'Selected groups: 1',
  'Selected duplicate files: 2',
  'Potential space savings: 20 B',
  '',
  'Group 1: 3 files × 10 B each (reclaim 20 B)',
  `  [keep] <fixture-root>/${keeperPath}`,
  `  [dup]  <fixture-root>/${betaPath}`,
  `  [dup]  <fixture-root>/${gammaPath}`,
  '',
].join('\n');

function groupSelectionKeys() {
  return [
    'duplicate-finder-panel',
    'duplicate-scan-options',
    'duplicate-minimum-size-mb',
    'duplicate-include-hidden',
    'duplicate-rescan',
    'duplicate-summary',
    'duplicate-status',
    'duplicate-select-all',
    'duplicate-select-none',
    'duplicate-group-toggle-0',
    'duplicate-group-toggle-1',
    'duplicate-role-0-0',
    'duplicate-role-0-1',
    'duplicate-role-0-2',
    'duplicate-role-1-0',
    'duplicate-role-1-1',
  ];
}

function scopeControlKeys() {
  return [
    'duplicate-finder-panel',
    'duplicate-scan-options',
    'duplicate-minimum-size-mb',
    'duplicate-include-hidden',
    'duplicate-rescan',
  ];
}

function groupResultKeys() {
  return [
    'duplicate-group-0',
    'duplicate-group-summary-0',
    'duplicate-item-0-0',
    'duplicate-item-0-1',
    'duplicate-item-0-2',
    'duplicate-role-0-0',
    'duplicate-role-0-1',
    'duplicate-role-0-2',
  ];
}

function scopeRoles() {
  return {
    'duplicate-minimum-size-mb': 'text-input',
    'duplicate-include-hidden': 'check-box',
    'duplicate-rescan': 'button',
  };
}

function duplicateFixture(name, script) {
  return {
    name: `browser-duplicate-finder-${name}`,
    fixtureName: duplicateFixtureName,
    script: `duplicate-finder-${script}.json`,
    fixtureDelete: true,
  };
}

function unchangedDuplicateFiles() {
  return [
    { path: keeperPath, contents: sameBytes },
    { path: betaPath, contents: sameBytes },
    { path: gammaPath, contents: sameBytes },
    ...secondGroupPaths.map((filePath) => ({ path: filePath, contents: otherBytes })),
    ...hiddenPaths.map((filePath) => ({ path: filePath, contents: sameBytes })),
    { path: distinctPath, contents: differentBytes },
  ];
}

const duplicateFinderCases = [
  {
    ...duplicateFixture('selection-report', 'selection-report'),
    requiredKeys: [...groupSelectionKeys(), 'duplicate-export', 'duplicate-report-preview'],
    roles: {
      ...scopeRoles(),
      'duplicate-finder-panel': 'region',
      'duplicate-summary': 'status',
      'duplicate-status': 'status',
      'duplicate-select-all': 'button',
      'duplicate-select-none': 'button',
      'duplicate-group-toggle-0': 'check-box',
      'duplicate-group-toggle-1': 'check-box',
      'duplicate-report-preview': 'label',
    },
    checkedKeys: ['duplicate-group-toggle-0', 'duplicate-include-hidden'],
    uncheckedKeys: ['duplicate-group-toggle-1'],
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '1' }],
    labelsEqual: [
      { key: 'duplicate-report-preview', equals: reportText },
      { key: 'duplicate-status', equals: 'Duplicate report copied to fixture clipboard.' },
    ],
    snapshotDirectory: documents,
    filesystem: unchangedDuplicateFiles(),
    filesystemAbsent: [privateTrash],
  },
  {
    ...duplicateFixture('trash-confirm', 'trash-confirm'),
    requiredKeys: [...scopeControlKeys(), 'duplicate-summary', 'duplicate-status'],
    roles: scopeRoles(),
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0' }],
    uncheckedKeys: ['duplicate-include-hidden'],
    labelsEqual: [
      {
        key: 'duplicate-status',
        equals: '2 duplicate file(s) moved to fixture Trash.',
      },
    ],
    filesystem: [
      { path: keeperPath, contents: sameBytes },
      { path: `${privateTrash}/beta.bin`, contents: sameBytes },
      { path: `${privateTrash}/gamma.bin`, contents: sameBytes },
      ...secondGroupPaths.map((filePath) => ({ path: filePath, contents: otherBytes })),
      ...hiddenPaths.map((filePath) => ({ path: filePath, contents: sameBytes })),
      { path: distinctPath, contents: differentBytes },
    ],
    filesystemAbsent: [betaPath, gammaPath],
    directoryEntriesEquals: [{ path: privateTrash, entries: ['beta.bin', 'gamma.bin'] }],
  },
  {
    ...duplicateFixture('trash-cancel', 'trash-cancel'),
    requiredKeys: [...groupSelectionKeys(), 'duplicate-summary', 'duplicate-status'],
    roles: scopeRoles(),
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0' }],
    uncheckedKeys: ['duplicate-include-hidden'],
    labelsEqual: [
      { key: 'duplicate-status', equals: 'Duplicate Trash cancelled; no files moved.' },
    ],
    filesystem: unchangedDuplicateFiles(),
    filesystemAbsent: [privateTrash],
    snapshotDirectory: documents,
  },
  {
    ...duplicateFixture('stale-keeper', 'stale-keeper'),
    fixtureDuplicateStaleMutation: {
      marker: 'duplicate-stale-before-confirm',
      path: keeperPath,
      contents: differentBytes,
    },
    requiredKeys: [...scopeControlKeys(), 'duplicate-error', 'duplicate-status'],
    roles: { ...scopeRoles(), 'duplicate-error': 'alert', 'duplicate-status': 'status' },
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0' }],
    uncheckedKeys: ['duplicate-include-hidden'],
    labelsEqual: [
      { key: 'duplicate-error', equals: 'Item changed since scan; run the duplicate scan again' },
      { key: 'duplicate-status', equals: 'No files moved to Trash; run the duplicate scan again.' },
    ],
    filesystem: [
      { path: keeperPath, contents: differentBytes },
      { path: betaPath, contents: sameBytes },
      { path: gammaPath, contents: sameBytes },
      ...secondGroupPaths.map((filePath) => ({ path: filePath, contents: otherBytes })),
      ...hiddenPaths.map((filePath) => ({ path: filePath, contents: sameBytes })),
      { path: distinctPath, contents: differentBytes },
    ],
    filesystemAbsent: [privateTrash],
  },
  {
    name: 'browser-duplicate-finder-default-scope',
    fixtureName: 'duplicate-finder-default-scope',
    script: 'duplicate-finder-default-scope.json',
    requiredKeys: [
      ...scopeControlKeys(),
      'duplicate-summary',
      'duplicate-status',
      'duplicate-empty',
    ],
    roles: {
      ...scopeRoles(),
      'duplicate-finder-panel': 'region',
      'duplicate-status': 'status',
      'duplicate-empty': 'status',
    },
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '1' }],
    uncheckedKeys: ['duplicate-include-hidden'],
    labelsInclude: [
      { key: 'duplicate-finder-title', includes: ['minimum 1 MB', 'hidden files excluded'] },
      {
        key: 'duplicate-status',
        includes: [
          'No duplicate files found in this folder.',
          'minimum 1 MiB (1048576 bytes)',
          'hidden files excluded.',
        ],
      },
      { key: 'duplicate-empty', includes: ['No duplicate files found in this folder.'] },
    ],
    absentKeys: ['duplicate-group-0', 'duplicate-item-0-0'],
    settingsBeforeRun: { showHiddenFiles: false },
    settingsValues: { showHiddenFiles: false },
    snapshotDirectory: documents,
  },
  {
    name: 'browser-duplicate-finder-fractional-inclusive',
    fixtureName: 'duplicate-finder-results',
    script: 'duplicate-finder-fractional-inclusive.json',
    requiredKeys: [
      ...scopeControlKeys(),
      ...groupResultKeys(),
      'duplicate-status',
      'duplicate-summary',
    ],
    roles: { ...scopeRoles(), 'duplicate-finder-panel': 'region' },
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0.0000095367431640625' }],
    uncheckedKeys: ['duplicate-include-hidden'],
    labelsInclude: [
      {
        key: 'duplicate-finder-title',
        includes: ['minimum 0.0000095367431640625 MB', 'hidden files excluded'],
      },
      { key: 'duplicate-status', includes: ['1 group', '3 files'] },
      { key: 'duplicate-group-summary-0', includes: ['3 files', '10 B each', 'Reclaim 20 B'] },
      { key: 'duplicate-item-0-0', includes: ['alpha.bin'] },
      { key: 'duplicate-item-0-1', includes: ['beta.bin'] },
      { key: 'duplicate-item-0-2', includes: ['gamma.bin'] },
    ],
    snapshotDirectory: documents,
  },
  {
    name: 'browser-duplicate-finder-hidden-global-on',
    fixtureName: 'duplicate-finder-results',
    script: 'duplicate-finder-hidden-global-on.json',
    requiredKeys: [
      ...scopeControlKeys(),
      ...groupResultKeys(),
      'duplicate-status',
      'duplicate-summary',
    ],
    roles: { ...scopeRoles(), 'duplicate-finder-panel': 'region' },
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0' }],
    uncheckedKeys: ['duplicate-include-hidden'],
    labelsInclude: [
      { key: 'duplicate-finder-title', includes: ['hidden files excluded'] },
      { key: 'duplicate-status', includes: ['1 group', '3 files'] },
      { key: 'duplicate-group-summary-0', includes: ['3 files', '10 B each', 'Reclaim 20 B'] },
    ],
    absentKeys: ['duplicate-item-0-3', 'duplicate-item-0-4'],
    settingsBeforeRun: { showHiddenFiles: true },
    settingsValues: { showHiddenFiles: true },
    snapshotDirectory: documents,
  },
  {
    name: 'browser-duplicate-finder-invalid-input',
    fixtureName: 'duplicate-finder-results',
    script: 'duplicate-finder-invalid-input.json',
    requiredKeys: [
      ...scopeControlKeys(),
      ...groupResultKeys(),
      'duplicate-error',
      'duplicate-status',
    ],
    roles: { ...scopeRoles(), 'duplicate-error': 'alert', 'duplicate-status': 'status' },
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '-0.1' }],
    labelsEqual: [
      {
        key: 'duplicate-error',
        equals: 'Enter a valid nonnegative minimum size in MiB, or leave it empty for no minimum.',
      },
      { key: 'duplicate-status', equals: 'Duplicate scan was not started.' },
    ],
    snapshotDirectory: documents,
    filesystem: [
      { path: keeperPath, contents: sameBytes },
      { path: betaPath, contents: sameBytes },
      { path: gammaPath, contents: sameBytes },
      ...hiddenPaths.map((filePath) => ({ path: filePath, contents: sameBytes })),
      { path: distinctPath, contents: differentBytes },
    ],
  },
  {
    name: 'browser-duplicate-finder-reopen-applied-scope',
    fixtureName: 'duplicate-finder-reopen',
    script: 'duplicate-finder-reopen.json',
    requiredKeys: [
      ...scopeControlKeys(),
      'duplicate-status',
      'duplicate-summary',
      ...groupResultKeys(),
    ],
    roles: { ...scopeRoles(), 'duplicate-finder-panel': 'region' },
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0' }],
    checkedKeys: ['duplicate-include-hidden'],
    labelsInclude: [
      { key: 'duplicate-finder-title', includes: ['minimum 0 MB', 'hidden files included'] },
      { key: 'duplicate-status', includes: ['1 group', '5 files'] },
      { key: 'duplicate-group-summary-0', includes: ['5 files', '10 B each', 'Reclaim 40 B'] },
    ],
    snapshotDirectory: documents,
  },
  {
    name: 'browser-duplicate-finder-narrow-scope',
    fixtureName: 'duplicate-finder-narrow',
    script: 'duplicate-finder-narrow-scope.json',
    captureAtSize: '800x500',
    requiredKeys: [
      ...scopeControlKeys(),
      'duplicate-summary',
      'duplicate-status',
      'duplicate-export',
      'duplicate-report-preview',
      ...groupResultKeys(),
    ],
    roles: {
      ...scopeRoles(),
      'duplicate-finder-panel': 'region',
      'duplicate-summary': 'status',
      'duplicate-status': 'status',
      'duplicate-report-preview': 'label',
    },
    valuesEqual: [{ key: 'duplicate-minimum-size-mb', equals: '0.0000095367431640625' }],
    checkedKeys: ['duplicate-include-hidden', 'duplicate-group-toggle-0'],
    labelsInclude: [
      { key: 'duplicate-finder-title', includes: ['hidden files included'] },
      {
        key: 'duplicate-summary',
        includes: ['1/1 groups selected', '4/4 duplicate files', '40 B selected reclaim'],
      },
      {
        key: 'duplicate-report-preview',
        includes: [
          'Minimum file size: 0.0000095367431640625 MiB (10 bytes)',
          'Include hidden files: yes',
          '.hidden-alpha.bin',
          '.hidden-beta.bin',
        ],
      },
    ],
    boundsWithinViewport: [
      'duplicate-minimum-size-mb',
      'duplicate-include-hidden',
      'duplicate-rescan',
      'duplicate-export',
    ],
    snapshotDirectory: documents,
  },
];

export default duplicateFinderCases;
