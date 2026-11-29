// E2E failure modes, recorded before implementation:
// 1. Choice-to-core mapping or fixed independent fixture digests are wrong.
// 2. Algorithm changes retain stale results or leave copy enabled before a new digest.
// 3. Cancelled, closed, or superseded checks publish late completions; operation IDs gate results.
// 4. Copy is premature or does not match the selected algorithm and digest.
// 5. Fixture copies must use an in-memory clipboard; headless runs must not touch the host.
// 6. Existing guards must block hashing or copying folders and symlinks.
// 7. Properties must honor saved checksum defaults without changing unrelated settings.

const checksumChoiceCases = [
  {
    name: 'checksum-choice-sha256',
    script: 'browser-checksum-choice-sha256.json',
    requiredKeys: ['properties-panel', 'property-checksum-algo-sha256', 'property-checksum'],
    checkedKeys: ['property-checksum-algo-sha256'],
    labelsEqual: [
      { key: 'property-checksum-algo-sha256', equals: 'SHA-256' },
      {
        key: 'property-checksum-value',
        equals: 'SHA-256: d309d56f43d34da78d40e2e4db4a3cec0c7a78a37c4fc70ff1c1ee73a7ddf68d',
      },
    ],
  },
  {
    name: 'checksum-choice-md5',
    script: 'browser-checksum-choice-md5.json',
    requiredKeys: ['properties-panel', 'property-checksum-algo-md5', 'property-checksum'],
    checkedKeys: ['property-checksum-algo-md5'],
    labelsEqual: [
      { key: 'property-checksum-algo-md5', equals: 'MD5' },
      { key: 'property-checksum-value', equals: 'MD5: dd089d72ca3da229e4514d27ac12803d' },
    ],
  },
  {
    name: 'checksum-choice-blake3',
    script: 'browser-checksum-choice-blake3.json',
    requiredKeys: ['properties-panel', 'property-checksum-algo-blake3', 'property-checksum'],
    checkedKeys: ['property-checksum-algo-blake3'],
    labelsEqual: [
      { key: 'property-checksum-algo-blake3', equals: 'BLAKE3' },
      {
        key: 'property-checksum-value',
        equals: 'BLAKE3: 55c910fde5104c6affe68cd7fede16bd49e3280860b2be0dfc4b0eda4a629842',
      },
    ],
  },
  {
    name: 'checksum-choice-sha512',
    script: 'browser-checksum-choice-sha512.json',
    requiredKeys: ['properties-panel', 'property-checksum-algo-sha512', 'property-checksum'],
    checkedKeys: ['property-checksum-algo-sha512'],
    labelsEqual: [
      { key: 'property-checksum-algo-sha512', equals: 'SHA-512' },
      {
        key: 'property-checksum-value',
        equals:
          'SHA-512: 38cafa6b19774f8f2434ac335e37305d2a52e3d4a508e9a864a54431cde0be7ff0392499fa3d525ff6cde960dee881e7e44fb9e5697d7e21bcfc3ff72147ec61',
      },
    ],
  },
  {
    name: 'checksum-choice-crc32',
    script: 'browser-checksum-choice-crc32.json',
    requiredKeys: ['properties-panel', 'property-checksum-algo-crc32', 'property-checksum'],
    checkedKeys: ['property-checksum-algo-crc32'],
    labelsEqual: [
      { key: 'property-checksum-algo-crc32', equals: 'CRC32' },
      { key: 'property-checksum-value', equals: 'CRC32: ca7887e4' },
    ],
  },
  {
    name: 'checksum-choice-copy-result',
    script: 'browser-checksum-choice-copy-result.json',
    captureAtSize: '1200x800',
    requiredKeys: ['property-checksum-copy', 'property-checksum-copy-status'],
    checkedKeys: ['property-checksum-algo-blake3'],
    labelsInclude: {
      key: 'property-checksum-copy-status',
      includes: [
        'BLAKE3 copied to fixture clipboard',
        '55c910fde5104c6affe68cd7fede16bd49e3280860b2be0dfc4b0eda4a629842',
      ],
    },
  },
  {
    name: 'checksum-choice-copy-result-narrow-800',
    script: 'browser-checksum-choice-copy-result.json',
    captureAtSize: '800x500',
    requiredKeys: ['properties-panel', 'property-checksum-copy', 'property-checksum-copy-status'],
    checkedKeys: ['property-checksum-algo-blake3'],
    boundsWithinViewport: [
      'properties-panel',
      'property-checksum-copy',
      'property-checksum-copy-status',
    ],
    labelsInclude: {
      key: 'property-checksum-copy-status',
      includes: [
        'BLAKE3 copied to fixture clipboard',
        '55c910fde5104c6affe68cd7fede16bd49e3280860b2be0dfc4b0eda4a629842',
      ],
    },
  },
  {
    name: 'checksum-choice-imported-default',
    fixtureName: 'checksum-choice-imported-default',
    script: 'browser-checksum-choice-imported-default.json',
    settingsBeforeRun: { defaultChecksumAlgorithm: 'md5', theme: 'nord' },
    settingsValues: { defaultChecksumAlgorithm: 'md5', theme: 'nord' },
    requiredKeys: ['property-checksum-algo-md5', 'property-checksum'],
    checkedKeys: ['property-checksum-algo-md5'],
    uncheckedKeys: ['property-checksum-algo-sha256'],
    labelsEqual: [
      { key: 'property-checksum-algo-md5', equals: 'MD5' },
      { key: 'property-checksum-value', equals: 'MD5: dd089d72ca3da229e4514d27ac12803d' },
    ],
  },
  {
    name: 'checksum-choice-change-clears-result',
    script: 'browser-checksum-choice-change-clears-result.json',
    requiredKeys: ['property-checksum-algo-sha512', 'property-checksum-value'],
    absentKeys: ['property-checksum-copy'],
    checkedKeys: ['property-checksum-algo-sha512'],
    uncheckedKeys: ['property-checksum-algo-sha256'],
    labelsEqual: [
      { key: 'property-checksum-algo-sha512', equals: 'SHA-512' },
      { key: 'property-checksum-value', equals: 'SHA-512 has not been calculated.' },
    ],
  },
];

export default checksumChoiceCases;
