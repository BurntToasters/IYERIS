// Archive E2E failure inventory, recorded before adding scenarios and scripts:
// 1. Format, compression, dictionary, or encryption controls can be missing or send the wrong options.
// 2. Multi-source selection can omit a source, include an unselected source, or modify source bytes.
// 3. ZIP, tar.gz, or 7z output can have the wrong suffix, stale listing, or wrong extracted bytes.
// 4. ZIP/7z encryption can silently fall back to plaintext or ignore method/header-encryption choices.
// 5. Missing or wrong credentials can be accepted, reject the matching credential, or leave partial output.
// 6. Passwords can remain in accessible labels, captured trees, runtime logs, or the evidence artifact.
// 7. A failed extract can replace an existing destination or leave a destination that blocks retry.
// 8. Cancellation can be unavailable during a supported job, target the wrong job, or report success.
//    It can also publish a partial output.
// 9. Fixture setup or an archive action can escape the private root or touch user data.
// 10. 7z level zero can fail to select Copy mode or change file bytes during its round trip.
// 11. The password field can scroll below the extraction controls viewport or sit under the
//     entries list, so a pointer tap on it lands on the entries instead of the field.
// 12. The entries list can run past the fixed archive panel height or overlap the footer, so
//     footer buttons or entries are hit-tested in the wrong region.

import path from 'node:path';

const zipPassword = 'FixtureArchive-Zip-47$Cedar';
const sevenZipPassword = 'FixtureArchive-7z-83!Quartz';
const wrongPassword = 'FixtureArchive-Wrong-19%Maple';
const conflictMemberSuffix = path.join('Conflict', 'z-collision.txt');
const fixtureRoot = '<fixture-root>';
const documents = 'isolated-home/Documents';
const downloads = 'isolated-home/Downloads';
const readmeBytes = 'visible fixture file\n';
const nestedBytes = 'nested fixture file\n';

function dualPaneArchiveSettings(rightPath) {
  return {
    dualPaneEnabled: true,
    activePane: 'left',
    startupPath: `${fixtureRoot}/${documents}`,
    dualPanePath: `${fixtureRoot}/${rightPath}`,
  };
}

function passwordScenario(destinationName, wrong = false) {
  return {
    fixtureName: 'archive-advanced',
    sensitiveValuesAbsent: [zipPassword, ...(wrong ? [wrongPassword] : [])],
    requiredKeys: ['archive-panel', 'archive-extract-password', 'archive-status'],
    labelsNonEmpty: ['archive-status'],
    statusKey: 'archive-status',
    statusIncludes: 'failed',
    filesystem: [
      { path: `${documents}/Protected.zip`, minimumBytes: 1 },
      { path: `${documents}/readme.txt`, contents: readmeBytes },
    ],
    filesystemAbsent: [`${documents}/${destinationName}`],
  };
}

function multiSourceExpectations(archiveName, destinationName) {
  return {
    requiredKeys: [
      'archive-panel',
      'archive-entry-0',
      'archive-entry-1',
      'archive-entry-2',
      'archive-destination',
      'archive-extract-submit',
      'archive-status',
    ],
    someArchiveEntryLabelsInclude: ['Project/nested.txt', 'readme.txt'],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      { path: `${documents}/${archiveName}`, minimumBytes: 1 },
      {
        path: `${documents}/${destinationName}/Project/nested.txt`,
        contents: nestedBytes,
        sha256: '72921e0b503149782dec0b8404a69cb2f8b3904b15c34f86e25c5a14ec190171',
      },
      {
        path: `${documents}/${destinationName}/readme.txt`,
        contents: readmeBytes,
        sha256: 'd309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d',
      },
      { path: `${documents}/Project/nested.txt`, contents: nestedBytes },
      { path: `${documents}/readme.txt`, contents: readmeBytes },
    ],
  };
}

export const archiveFailureModes = [
  'A format/level/method/dictionary/encryption control is absent, inaccessible, or serializes a different option than the selected value.',
  'A multi-source archive omits or adds a source, or creation changes the selected source bytes.',
  'ZIP, tar.gz, or 7z output has the wrong extension/format, lists stale content, or extracts bytes that differ from its sources.',
  'AES ZIP encryption or 7z header encryption is ignored, making a protected archive readable without its synthetic credential.',
  'Missing or incorrect credentials succeed, a correct credential fails, or a failed extraction leaves partial output.',
  'A synthetic archive credential appears in status/accessibility text, captured trees, application stdout/stderr, fixture files, or the final evidence artifact.',
  'Failed extraction overwrites an existing destination or leaves files that block a subsequent fresh extraction.',
  'Archive cancellation is unavailable during a supported operation, targets another job, reports a false success, or leaves a published partial archive.',
  'Archive fixture setup or UI actions read or mutate outside the isolated fixture root.',
  '7z compression level zero does not select Copy mode or fails to preserve the source bytes on extraction.',
  'Extraction ignores or corrupts the typed/browsed parent, or Cancel changes the active draft path.',
  'A POSIX archive filename with punctuation produces an unsafe, unsanitized, or stale default child name.',
  'An existing destination is reused without explicit selection, or a real selected folder cannot accept disjoint entries.',
  'A late member collision overwrites existing bytes or rollback removes the folder sentinel or leaves new partial output.',
  'The default safe extraction follows or replaces a symlink destination.',
  'Archive progress is guessed from status prose, loses the active member/count, or leaks progress into another queue job.',
  'A supported ZIP/7z password cannot be revealed and remasked accessibly, or its value leaks into accessibility output.',
  'A success that beats a queued cancel is recorded Cancelled, or a failure that beats it is recorded Cancelled/Done.',
  'Hiding the archive panel cancels the job or loses its queue completion and storage refresh.',
  'A new destination folder fails to refresh the visible pane listing its parent, or explicit reuse fails to refresh that existing destination.',
  'Refreshing an extraction destination changes either pane path/selection, or switching focus during extraction loses the eventual destination refresh.',
];

export default [
  {
    name: 'browser-archive-zip-options-visible',
    fixtureName: 'archive-advanced',
    script: 'browser-archive-zip-options-visible.json',
    requiredKeys: [
      'archive-panel',
      'archive-format',
      'archive-format-zip',
      'archive-compression-level-9',
      'archive-method-bzip2',
      'archive-encryption-method-aes256',
      'archive-password',
      'archive-password-confirm',
      'archive-create-submit',
    ],
    absentKeys: ['archive-method-lzma'],
    checkedKeys: [
      'archive-format-zip',
      'archive-compression-level-9',
      'archive-method-bzip2',
      'archive-encryption-method-aes256',
    ],
  },
  {
    name: 'browser-archive-multisource-zip-options',
    fixtureName: 'archive-advanced',
    script: 'browser-archive-multisource-zip-options.json',
    ...multiSourceExpectations('Multi-source.zip', 'ZIP Extracted'),
  },
  {
    name: 'browser-archive-tar-gz-options-visible',
    fixtureName: 'archive-advanced',
    script: 'browser-archive-tar-gz-options-visible.json',
    requiredKeys: [
      'archive-panel',
      'archive-format-tar-gz',
      'archive-compression-level-9',
      'archive-create-submit',
    ],
    checkedKeys: ['archive-format-tar-gz', 'archive-compression-level-9'],
  },
  {
    name: 'browser-archive-multisource-tar-gz',
    fixtureName: 'archive-advanced',
    script: 'browser-archive-multisource-tar-gz.json',
    ...multiSourceExpectations('Multi-source.tar.gz', 'TAR Extracted'),
  },
  {
    name: 'browser-archive-tar-gz-output-collision',
    fixtureName: 'archive-tar-gz-collision',
    script: 'browser-archive-tar-gz-output-collision.json',
    requiredKeys: ['archive-panel', 'archive-create-submit', 'archive-status'],
    statusKey: 'archive-status',
    statusIncludes: 'already exists',
    filesystem: [
      {
        path: `${documents}/Existing.tar.gz`,
        contents: 'preserve existing tar.gz bytes\n',
        sha256: '7a09d8b74a1392355551ffa243fc90327f23c92fbf94a1e36f1db080c7dfd74d',
      },
      { path: `${documents}/readme.txt`, contents: readmeBytes },
    ],
  },
  {
    name: 'browser-archive-encrypted-7z-header-list-extract',
    fixtureName: 'archive-advanced',
    sensitiveValuesAbsent: [sevenZipPassword, wrongPassword],
    script: 'browser-archive-encrypted-7z-header-list-extract.json',
    requiredKeys: [
      'archive-panel',
      'archive-entry-1',
      'archive-extract-password',
      'archive-extract-submit',
      'archive-status',
    ],
    labelsInclude: { key: 'archive-entry-1', includes: ['Project/nested.txt'] },
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    restartScript: 'browser-archive-encrypted-7z-list-wrong-password.json',
    restartRequiredKeys: [
      'archive-panel',
      'archive-extract-password',
      'archive-list-password-submit',
      'archive-status',
    ],
    restartAbsentKeys: ['archive-entry-0'],
    restartLabelsInclude: [{ key: 'archive-status', includes: ['failed'] }],
    filesystem: [
      { path: `${documents}/Protected-header.7z`, minimumBytes: 1 },
      {
        path: `${documents}/7z Extracted/Project/nested.txt`,
        contents: nestedBytes,
        sha256: '72921e0b503149782dec0b8404a69cb2f8b3904b15c34f86e25c5a14ec190171',
      },
      { path: `${documents}/Project/nested.txt`, contents: nestedBytes },
    ],
  },
  {
    name: 'browser-archive-zip-password-missing',
    ...passwordScenario('Missing Password Extracted'),
    script: 'browser-archive-zip-password-missing.json',
  },
  {
    name: 'browser-archive-zip-password-wrong',
    ...passwordScenario('Wrong Password Extracted', true),
    script: 'browser-archive-zip-password-wrong.json',
  },
  {
    name: 'browser-archive-zip-password-correct',
    fixtureName: 'archive-advanced',
    sensitiveValuesAbsent: [zipPassword],
    script: 'browser-archive-zip-password-correct.json',
    requiredKeys: [
      'archive-panel',
      'archive-extract-password',
      'archive-extract-submit',
      'archive-status',
    ],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      { path: `${documents}/Protected.zip`, minimumBytes: 1 },
      {
        path: `${documents}/Correct Password Extracted/readme.txt`,
        contents: readmeBytes,
        sha256: 'd309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d',
      },
      { path: `${documents}/readme.txt`, contents: readmeBytes },
    ],
  },
  {
    name: 'browser-archive-7z-options-visible',
    fixtureName: 'archive-advanced',
    sensitiveValuesAbsent: [sevenZipPassword],
    script: 'browser-archive-7z-options-visible.json',
    requiredKeys: [
      'archive-panel',
      'archive-format-7z',
      'archive-compression-level-9',
      'archive-dictionary-size-16m',
      'archive-password',
      'archive-password-confirm',
      'archive-encrypt-file-names',
      'archive-create-submit',
    ],
    checkedKeys: [
      'archive-format-7z',
      'archive-compression-level-9',
      'archive-dictionary-size-16m',
      'archive-encrypt-file-names',
    ],
  },
  {
    name: 'browser-archive-7z-copy-options-visible',
    fixtureName: 'archive-advanced',
    script: 'browser-archive-7z-copy-options-visible.json',
    requiredKeys: [
      'archive-panel',
      'archive-format-7z',
      'archive-compression-level-0',
      'archive-create-submit',
    ],
    checkedKeys: ['archive-format-7z', 'archive-compression-level-0'],
  },
  {
    name: 'browser-archive-7z-copy-roundtrip',
    fixtureName: 'archive-advanced',
    script: 'browser-archive-7z-copy-roundtrip.json',
    sevenZipMethodCheck: {
      archive: `${documents}/Copy.7z`,
      entry: 'readme.txt',
      expectedMethod: 'Copy',
    },
    requiredKeys: [
      'archive-panel',
      'archive-entry-0',
      'archive-destination',
      'archive-extract-submit',
      'archive-status',
    ],
    labelsInclude: { key: 'archive-entry-0', includes: ['readme.txt'] },
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      { path: `${documents}/Copy.7z`, minimumBytes: 1 },
      {
        path: `${documents}/7z Copy Extracted/readme.txt`,
        contents: readmeBytes,
        sha256: 'd309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d',
      },
      { path: `${documents}/readme.txt`, contents: readmeBytes },
    ],
  },
  {
    name: 'browser-archive-create-cancel',
    fixtureName: 'archive-cancel',
    script: 'browser-archive-create-cancel.json',
    timeoutMs: 180_000,
    statusKey: 'archive-status',
    statusIncludes: 'cancelled',
    filesystem: [
      { path: `${documents}/archive-cancel.bin`, minimumBytes: 64 * 1024 * 1024 },
    ],
    filesystemAbsent: [`${documents}/Cancelled.zip`],
  },
  {
    name: 'browser-archive-extract-parent-typed-cross-platform',
    fixtureName: 'archive-extract-parent-typed',
    script: 'fixture:browser-archive-extract-parent-typed-cross-platform.json',
    requiredKeys: [
      'archive-panel',
      'archive-extract-parent',
      'archive-extract-parent-browse',
      'archive-destination',
      'archive-destination-preview',
      'archive-reuse-existing',
      'archive-extract-submit',
      'archive-status',
    ],
    labelsInclude: [
      { key: 'archive-destination-preview', includes: ['Typed Parent/Typed'] },
      { key: 'archive-status', includes: ['Extraction completed'] },
    ],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      {
        path: `${documents}/Typed Parent/Typed/image.txt`,
        contents: 'cross-platform typed parent member\n',
      },
      {
        path: `${documents}/Typed Parent/Typed/notes/readme.txt`,
        contents: 'nested cross-platform typed parent member\n',
      },
      { path: `${documents}/Typed.zip`, minimumBytes: 1 },
    ],
  },
  {
    name: 'browser-archive-extract-parent-punctuation-sanitized',
    fixtureName: 'archive-extract-parent-punctuation',
    platform: 'posix',
    script: 'fixture:browser-archive-extract-parent-typed-sanitized.json',
    requiredKeys: [
      'archive-panel',
      'archive-extract-parent',
      'archive-extract-parent-browse',
      'archive-destination',
      'archive-destination-preview',
      'archive-reuse-existing',
      'archive-extract-submit',
      'archive-status',
    ],
    labelsInclude: [
      { key: 'archive-destination-preview', includes: ['Q1_photos_'] },
      { key: 'archive-status', includes: ['Extraction completed'] },
    ],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      {
        path: `${documents}/Typed Parent/Q1_photos_/image.txt`,
        contents: 'punctuation archive image member\n',
      },
      {
        path: `${documents}/Typed Parent/Q1_photos_/notes/readme.txt`,
        contents: 'nested punctuation archive member\n',
      },
      { path: `${documents}/Q1:photos?.zip`, minimumBytes: 1 },
    ],
  },
  {
    name: 'browser-archive-extract-parent-picker-custom-child',
    fixtureName: 'archive-extract-parent-picker',
    script: 'browser-archive-extract-parent-picker-custom-child.json',
    requiredKeys: [
      'archive-panel',
      'archive-extract-parent',
      'archive-extract-parent-browse',
      'archive-destination',
      'archive-destination-preview',
      'archive-status',
    ],
    labelsInclude: [
      { key: 'archive-destination-preview', includes: ['Picker Parent/Chosen Child'] },
      { key: 'archive-status', includes: ['Extraction completed'] },
    ],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      {
        path: `${documents}/Picker Parent/Chosen Child/image.txt`,
        contents: 'picker-selected archive member\n',
      },
    ],
  },
  {
    name: 'browser-archive-extract-parent-picker-cancel-preserves-draft',
    fixtureName: 'archive-extract-parent-cancel',
    script: 'fixture:browser-archive-extract-parent-picker-cancel-preserves-draft.json',
    requiredKeys: [
      'archive-panel',
      'archive-extract-parent',
      'archive-extract-parent-browse',
      'archive-destination-preview',
      'archive-status',
    ],
    labelsInclude: [
      { key: 'archive-destination-preview', includes: ['Cancel Parent/Cancel'] },
      { key: 'archive-status', includes: ['Extraction completed'] },
    ],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      {
        path: `${documents}/Cancel Parent/Cancel/image.txt`,
        contents: 'cancel-preserved archive member\n',
      },
    ],
    filesystemAbsent: [`${documents}/Project/Cancel/image.txt`],
  },
  {
    name: 'browser-archive-extract-reuse-real-folder',
    fixtureName: 'archive-extract-reuse',
    script: 'browser-archive-extract-reuse-real-folder.json',
    requiredKeys: [
      'archive-panel',
      'archive-reuse-existing',
      'archive-extract-submit',
      'archive-status',
    ],
    checkedKeys: ['archive-reuse-existing'],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      { path: `${documents}/Reuse/sentinel.txt`, contents: 'preserve reuse sentinel\n' },
      { path: `${documents}/Reuse/new-one.txt`, contents: 'new first member\n' },
      { path: `${documents}/Reuse/Nested/new-two.txt`, contents: 'new nested member\n' },
    ],
  },
  {
    name: 'browser-archive-extract-new-folder-refreshes-opposite-pane-after-focus-switch',
    fixtureName: 'archive-extract-refresh-new-folder',
    script: 'fixture:browser-archive-extract-refresh-new-folder.json',
    fixtureArchiveCompletionDelayMs: 1500,
    timeoutMs: 30_000,
    settingsBeforeRun: dualPaneArchiveSettings(downloads),
    requiredKeys: [
      'dual-pane-left',
      'dual-pane-right',
      'dual-pane-right-entry-Refresh',
      'dual-pane-right-path-input',
    ],
    absentKeys: ['archive-panel'],
    selectedKeysExactly: ['entry-Refresh.zip'],
    valuesEqual: [{ key: 'dual-pane-right-path-input', equals: `${fixtureRoot}/${downloads}` }],
    addressValueEquals: `${fixtureRoot}/${documents}`,
    settingsValues: {
      activePane: 'right',
      startupPath: `${fixtureRoot}/${documents}`,
      dualPanePath: `${fixtureRoot}/${downloads}`,
    },
    filesystem: [
      { path: `${downloads}/Refresh/visible.txt`, contents: 'new-folder refresh member\n' },
      { path: `${downloads}/Refresh/large-payload.bin`, minimumBytes: 64 * 1024 * 1024 },
      { path: `${documents}/Refresh.zip`, minimumBytes: 64 * 1024 * 1024 },
    ],
  },
  {
    name: 'browser-archive-extract-reuse-refreshes-opposite-pane-and-preserves-selections',
    fixtureName: 'archive-extract-refresh-reuse-folder',
    script: 'fixture:browser-archive-extract-refresh-reuse-folder.json',
    fixtureArchiveCompletionDelayMs: 1500,
    settingsBeforeRun: dualPaneArchiveSettings(`${downloads}/Reuse`),
    requiredKeys: [
      'dual-pane-left',
      'dual-pane-right',
      'dual-pane-right-entry-new-one.txt',
      'dual-pane-right-entry-Nested',
      'dual-pane-right-entry-sentinel.txt',
      'dual-pane-right-path-input',
    ],
    absentKeys: ['archive-panel'],
    selectedKeysExactly: ['dual-pane-right-entry-sentinel.txt', 'entry-Reuse.zip'],
    valuesEqual: [{ key: 'dual-pane-right-path-input', equals: `${fixtureRoot}/${downloads}/Reuse` }],
    addressValueEquals: `${fixtureRoot}/${documents}`,
    settingsValues: {
      activePane: 'right',
      startupPath: `${fixtureRoot}/${documents}`,
      dualPanePath: `${fixtureRoot}/${downloads}/Reuse`,
    },
    filesystem: [
      { path: `${downloads}/Reuse/sentinel.txt`, contents: 'preserve opposite-pane sentinel\n' },
      { path: `${downloads}/Reuse/new-one.txt`, contents: 'opposite pane new member one\n' },
      { path: `${downloads}/Reuse/Nested/new-two.txt`, contents: 'opposite pane new member two\n' },
    ],
  },
  {
    name: 'browser-archive-extract-reuse-late-collision-rolls-back',
    fixtureName: 'archive-extract-reuse-collision',
    script: 'browser-archive-extract-reuse-late-collision-rolls-back.json',
    requiredKeys: [
      'archive-panel',
      'archive-reuse-existing',
      'archive-extract-submit',
      'archive-status',
    ],
    checkedKeys: ['archive-reuse-existing'],
    statusKey: 'archive-status',
    statusIncludes: 'Refusing to overwrite existing extraction path',
    labelsInclude: [
      { key: 'archive-status', includes: [conflictMemberSuffix] },
    ],
    operationQueueContract: {
      visible: true,
      exactRows: false,
      rows: [
        {
          nameIncludes: ['Extract Conflict'],
          status: 'Failed',
          errorIncludes: 'Refusing to overwrite existing extraction path',
        },
      ],
    },
    filesystem: [
      { path: `${documents}/Conflict/sentinel.txt`, contents: 'preserve conflict sentinel\n' },
      { path: `${documents}/Conflict/z-collision.txt`, contents: 'preserve collision bytes\n' },
    ],
    filesystemAbsent: [`${documents}/Conflict/a-new.txt`],
  },
  {
    name: 'browser-archive-extract-symlink-destination-rejected',
    fixtureName: 'archive-extract-symlink',
    script: 'browser-archive-extract-symlink-destination-rejected.json',
    requiresFixtureSymlink: true,
    fixtureSymlinkCapability: 'archiveExtractSymlink',
    requiredKeys: [
      'archive-panel',
      'archive-reuse-existing',
      'archive-extract-submit',
      'archive-status',
    ],
    statusKey: 'archive-status',
    statusIncludes: 'already exists',
    filesystem: [
      {
        path: `${documents}/Symlink Target/sentinel.txt`,
        contents: 'preserve symlink target bytes\n',
      },
    ],
    filesystemAbsent: [`${documents}/Symlink Target/new-file.txt`],
    filesystemSymlinks: [
      {
        path: `${documents}/Link`,
        target: '<fixture-root>/isolated-home/Documents/Symlink Target',
      },
    ],
  },
  {
    name: 'browser-archive-extract-explicit-reuse-rejects-leaf-symlink',
    fixtureName: 'archive-extract-symlink',
    script: 'browser-archive-extract-explicit-reuse-rejects-leaf-symlink.json',
    requiresFixtureSymlink: true,
    fixtureSymlinkCapability: 'archiveExtractSymlink',
    requiredKeys: [
      'archive-panel',
      'archive-reuse-existing',
      'archive-extract-submit',
      'archive-status',
    ],
    checkedKeys: ['archive-reuse-existing'],
    statusKey: 'archive-status',
    statusIncludes: 'symbolic-link destination',
    filesystem: [
      {
        path: `${documents}/Symlink Target/sentinel.txt`,
        contents: 'preserve symlink target bytes\n',
      },
    ],
    filesystemAbsent: [`${documents}/Symlink Target/new-file.txt`],
    filesystemSymlinks: [
      {
        path: `${documents}/Link`,
        target: '<fixture-root>/isolated-home/Documents/Symlink Target',
      },
    ],
  },
  {
    name: 'browser-archive-extract-parent-directory-symlink-accepted',
    fixtureName: 'archive-extract-parent-symlink',
    script: 'fixture:browser-archive-extract-parent-symlink-canonicalized.json',
    platform: 'posix',
    requiresFixtureSymlink: true,
    fixtureSymlinkCapability: 'archiveExtractParentSymlink',
    requiredKeys: ['archive-panel', 'archive-extract-parent', 'archive-status'],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    filesystem: [
      {
        path: `${documents}/Alias Target/Alias/image.txt`,
        contents: 'parent symlink canonicalization succeeds\n',
      },
    ],
    filesystemSymlinks: [
      {
        path: `${documents}/Alias`,
        target: '<fixture-root>/isolated-home/Documents/Alias Target',
      },
    ],
  },
  {
    name: 'browser-archive-extract-password-reveal',
    fixtureName: 'archive-extract-password-reveal',
    script: 'browser-archive-extract-password-reveal.json',
    sensitiveValuesAbsent: ['ArchiveReveal-23$Pine'],
    requiredKeys: [
      'archive-panel',
      'archive-extract-password',
      'archive-extract-password-toggle',
      'archive-list-password-submit',
    ],
    checkedKeys: ['archive-extract-password-toggle'],
    windowSize: '1120x760',
    boundsWithinViewport: [
      'archive-extract-password-controls',
      'archive-extract-password',
      'archive-extract-password-toggle',
    ],
    boundsWithin: [
      {
        key: 'archive-extract-password',
        container: 'archive-extract-password-controls',
        fullyContained: true,
      },
      {
        key: 'archive-extract-password-toggle',
        container: 'archive-extract-password-controls',
        fullyContained: true,
      },
    ],
  },
  {
    name: 'browser-archive-extract-password-mask',
    fixtureName: 'archive-extract-password-mask',
    script: 'browser-archive-extract-password-mask.json',
    sensitiveValuesAbsent: ['ArchiveReveal-23$Pine'],
    requiredKeys: [
      'archive-panel',
      'archive-extract-password',
      'archive-extract-password-toggle',
      'archive-list-password-submit',
    ],
    uncheckedKeys: ['archive-extract-password-toggle'],
  },
  {
    name: 'browser-archive-extract-real-progress',
    fixtureName: 'archive-extract-progress',
    script: 'browser-archive-extract-real-progress.json',
    timeoutMs: 60_000,
    fixtureArchiveProgressBarrier: {
      current: 500,
      total: 2000,
      currentName: 'member-0499.bin',
      delayMs: 2500,
      earlyMember: 'member-0000.bin',
      earlyMemberBytes: 32768,
      lateMember: 'member-1999.bin',
    },
    captureAtMarker: 'progress',
    requiredKeys: ['archive-panel', 'operation-queue-panel', 'operation-queue-list'],
    operationQueueContract: {
      visible: true,
      exactRows: false,
      rows: [
        {
          nameIncludes: ['Extract Progress'],
          status: 'In progress',
          currentFileIncludes: 'member-0499.bin',
          progressIncludes: '500 of 2000 items',
          progressbarIncludes: '500 of 2000 items',
        },
      ],
    },
  },
  {
    name: 'browser-archive-extract-queue-cancel-removes-partial-destination',
    fixtureName: 'archive-extract-progress',
    script: 'browser-archive-extract-progress-cancel-rolls-back.json',
    timeoutMs: 60_000,
    fixtureArchiveProgressBarrier: {
      current: 500,
      total: 2000,
      currentName: 'member-0499.bin',
      delayMs: 2500,
      earlyMember: 'member-0000.bin',
      earlyMemberBytes: 32768,
      lateMember: 'member-1999.bin',
    },
    requiredKeys: ['archive-status', 'operation-queue-panel', 'operation-queue-list'],
    statusKey: 'archive-status',
    statusIncludes: 'Archive operation cancelled',
    operationQueueContract: {
      visible: true,
      exactRows: false,
      rows: [
        {
          nameIncludes: ['Extract Progress'],
          status: 'Cancelled',
        },
      ],
    },
    filesystem: [
      {
        path: `${documents}/Progress.zip`,
        minimumBytes: 1,
        sha256: 'd514a0d2fa956c3c44c8682e1bcd2e7ef5d99894c7abba5a935736d3309865c8',
      },
    ],
    filesystemAbsent: [`${documents}/Progress`],
  },
  {
    name: 'browser-archive-extract-late-cancel-success-is-done',
    fixtureName: 'archive-extract-late-cancel-success',
    script: 'browser-archive-extract-late-cancel-success-is-done.json',
    timeoutMs: 30_000,
    fixtureArchiveCompletionDelayMs: 3000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'archive-status'],
    statusKey: 'archive-status',
    statusIncludes: 'Extraction completed',
    operationQueueContract: {
      visible: true,
      exactRows: false,
      rows: [
        { nameIncludes: ['Extract Race'], status: 'Done' },
      ],
    },
    filesystem: [
      { path: `${documents}/Race/race.txt`, contents: 'late cancel race success\n' },
    ],
  },
  {
    name: 'browser-archive-extract-late-cancel-success-request-is-visible',
    fixtureName: 'archive-extract-late-cancel-success',
    script: 'browser-archive-extract-late-cancel-success-is-done.json',
    timeoutMs: 30_000,
    fixtureArchiveCompletionDelayMs: 3000,
    captureAtMarker: 'cancel-requested',
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'archive-status'],
    statusKey: 'archive-status',
    statusIncludes: 'Cancellation requested',
  },
  {
    name: 'browser-archive-extract-late-cancel-failure-stays-failed',
    fixtureName: 'archive-extract-reuse-collision',
    script: 'browser-archive-extract-late-cancel-failure-stays-failed.json',
    timeoutMs: 30_000,
    fixtureArchiveCompletionDelayMs: 3000,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'archive-status'],
    statusKey: 'archive-status',
    statusIncludes: 'Refusing to overwrite existing extraction path',
    labelsInclude: [{ key: 'archive-status', includes: [conflictMemberSuffix] }],
    operationQueueContract: {
      visible: true,
      exactRows: false,
      rows: [
        {
          nameIncludes: ['Extract Conflict'],
          status: 'Failed',
          errorIncludes: 'Refusing to overwrite existing extraction path',
        },
      ],
    },
    filesystem: [
      { path: `${documents}/Conflict/sentinel.txt`, contents: 'preserve conflict sentinel\n' },
      { path: `${documents}/Conflict/z-collision.txt`, contents: 'preserve collision bytes\n' },
    ],
    filesystemAbsent: [`${documents}/Conflict/a-new.txt`],
  },
  {
    name: 'browser-archive-extract-late-cancel-failure-request-is-visible',
    fixtureName: 'archive-extract-reuse-collision',
    script: 'browser-archive-extract-late-cancel-failure-stays-failed.json',
    timeoutMs: 30_000,
    fixtureArchiveCompletionDelayMs: 3000,
    captureAtMarker: 'cancel-requested',
    requiredKeys: ['operation-queue-panel', 'operation-queue-list', 'archive-status'],
    statusKey: 'archive-status',
    statusIncludes: 'Cancellation requested',
  },
  {
    name: 'browser-archive-extract-hide-panel-keeps-queue-owner',
    fixtureName: 'archive-extract-hide-panel',
    script: 'browser-archive-extract-hide-panel-keeps-queue-owner.json',
    timeoutMs: 30_000,
    fixtureArchiveCompletionDelayMs: 1500,
    requiredKeys: ['operation-queue-panel', 'operation-queue-list'],
    absentKeys: ['archive-panel'],
    operationQueueContract: {
      visible: true,
      exactRows: false,
      rows: [{ nameIncludes: ['Extract Hidden'], status: 'Done' }],
    },
    filesystem: [
      {
        path: `${documents}/Hidden/member-000.bin`,
        contents: 'hidden panel fixture bytes\n'.repeat(2048),
      },
      {
        path: `${documents}/Hidden/member-063.bin`,
        contents: 'hidden panel fixture bytes\n'.repeat(2048),
      },
    ],
  },
];

