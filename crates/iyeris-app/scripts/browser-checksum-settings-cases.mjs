// E2E failure modes, recorded before implementation:
// 1. The default choice is missing, mislabeled, or absent at a narrow window size, so users cannot
//    discover one of the algorithms supported by Properties.
// 2. Selecting a default only changes the button state, saves the wrong algorithm, or forgets it
//    after restarting the app.
// 3. Properties ignores the saved default or calculates a digest for a different algorithm.
// 4. A Properties-only algorithm override changes the saved default for later files or restarts.
// 5. Saving the checksum default drops unrelated settings, including the independent automatic
//    checksum preference.
// 6. Opening Settings or editing the default triggers automatic hashing in the utility drawer.
// 7. An Advanced control or help line keeps its unwrapped intrinsic width at 640x550, so the
//    category column is wider than settings-panel-scroll and controls are clipped or pushed
//    past the right edge of the window.
// 8. Narrow-width fixes shrink or truncate Advanced controls at 1120x760, or hide the help text
//    that explains the checksum default and auto-checksum behavior.

const checksumSettingsCases = [
  {
    name: 'checksum-settings-default-and-properties',
    fixtureName: 'checksum-settings-default-and-properties',
    script: 'browser-checksum-settings-default.json',
    restartScript: 'browser-checksum-settings-restart.json',
    restartAddressValueEquals: '<fixture-root>/isolated-home/Documents',
    settingsBeforeRun: {
      defaultChecksumAlgorithm: 'md5',
      theme: 'nord',
      showHiddenFiles: true,
      enableAutoChecksum: true,
      sortBy: 'size',
    },
    requiredKeys: [
      'properties-panel',
      'property-checksum-algo-blake3',
      'property-checksum-value',
    ],
    checkedKeys: ['property-checksum-algo-blake3'],
    labelsEqual: [
      {
        key: 'property-checksum-value',
        equals: 'BLAKE3: 55c910fde5104c6affe68cd7fede16bd49e3280860b2be0dfc4b0eda4a629842',
      },
    ],
    settingsValues: {
      defaultChecksumAlgorithm: 'blake3',
      theme: 'nord',
      showHiddenFiles: true,
      enableAutoChecksum: true,
      sortBy: 'size',
    },
    restartRequiredKeys: [
      'properties-panel',
      'property-checksum-algo-blake3',
      'property-checksum-value',
      'property-checksum-copy',
    ],
    restartCheckedKeys: ['property-checksum-algo-blake3'],
    restartSettingsValues: {
      defaultChecksumAlgorithm: 'blake3',
      theme: 'nord',
      showHiddenFiles: true,
      enableAutoChecksum: true,
      sortBy: 'size',
    },
  },
  {
    name: 'checksum-settings-per-file-override',
    fixtureName: 'checksum-settings-per-file-override',
    script: 'browser-checksum-settings-override.json',
    settingsBeforeRun: {
      defaultChecksumAlgorithm: 'blake3',
      theme: 'nord',
      showHiddenFiles: true,
      enableAutoChecksum: true,
      sortBy: 'size',
    },
    requiredKeys: [
      'properties-panel',
      'property-checksum-algo-sha512',
      'property-checksum-value',
    ],
    checkedKeys: ['property-checksum-algo-sha512'],
    labelsEqual: [
      {
        key: 'property-checksum-value',
        equals:
          'SHA-512: 38cafa6b19774f8f2434ac335e37305d2a52e3d4a508e9a864a54431cde0be7ff0392499fa3d525ff6cde960dee881e7e44fb9e5697d7e21bcfc3ff72147ec61',
      },
    ],
    settingsValues: {
      defaultChecksumAlgorithm: 'blake3',
      theme: 'nord',
      showHiddenFiles: true,
      enableAutoChecksum: true,
      sortBy: 'size',
    },
  },
  {
    name: 'checksum-settings-narrow-discoverability',
    fixtureName: 'checksum-settings-narrow-discoverability',
    script: 'browser-checksum-settings-discoverability.json',
    windowSize: '640x550',
    settingsBeforeRun: {
      defaultChecksumAlgorithm: 'crc32',
      theme: 'nord',
      enableAutoChecksum: true,
    },
    requiredKeys: [
      'settings-panel',
      'settings-checksum-controls',
      'settings-checksum-help',
      'settings-checksum-algo-sha256',
      'settings-checksum-algo-md5',
      'settings-checksum-algo-blake3',
      'settings-checksum-algo-sha512',
      'settings-checksum-algo-crc32',
      'settings-auto-checksum-toggle',
      'settings-auto-checksum-help',
    ],
    roles: { 'settings-checksum-controls': 'scroll-view' },
    checkedKeys: ['settings-checksum-algo-crc32', 'settings-auto-checksum-toggle'],
    uncheckedKeys: [
      'settings-checksum-algo-sha256',
      'settings-checksum-algo-md5',
      'settings-checksum-algo-blake3',
      'settings-checksum-algo-sha512',
    ],
    labelsEqual: [
      { key: 'settings-checksum-controls', equals: 'Default checksum algorithm' },
      {
        key: 'settings-checksum-help',
        equals: 'Default for new checksum calculations. Change the algorithm in Inspector or Properties.',
      },
      { key: 'settings-checksum-algo-sha256', equals: 'SHA-256' },
      { key: 'settings-checksum-algo-md5', equals: 'MD5' },
      { key: 'settings-checksum-algo-blake3', equals: 'BLAKE3' },
      { key: 'settings-checksum-algo-sha512', equals: 'SHA-512' },
      { key: 'settings-checksum-algo-crc32', equals: 'CRC32' },
      {
        key: 'settings-auto-checksum-toggle',
        equals: 'Automatically calculate checksums',
      },
      {
        key: 'settings-auto-checksum-help',
        equals: 'Auto-checksum runs only when this window is focused and Inspector is open, for selected regular files smaller than 10 MiB.',
      },
    ],
    boundsWithin: [
      { key: 'settings-checksum-controls', container: 'settings-panel', fullyContained: true },
      { key: 'settings-checksum-algo-crc32', container: 'settings-panel', fullyContained: true },
    ],
    boundsWithinViewport: ['settings-panel', 'settings-checksum-controls'],
    settingsValues: { defaultChecksumAlgorithm: 'crc32', theme: 'nord', enableAutoChecksum: true },
  },
];

export default checksumSettingsCases;
