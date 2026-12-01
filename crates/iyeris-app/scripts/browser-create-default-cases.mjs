// A collision can overwrite an existing item, skip an available suffix, or cause
// Escape to discard the newly created item. Verify the complete resulting tree.
export const createDefaultFailureModes = [
  'The default name field may not be focused when the rename panel opens after a default create, so Escape and typing go to another control.',
  'Escape may be consumed by the focused text field as a blur, leaving the rename panel open with no focused control.',
  'Escape may close the panel but also remove, rename, or leave behind the created item instead of keeping its default name.',
  'Typing may append to the default name instead of replacing the stem (or the whole folder name) that is selected on open.',
  'Enter may stop submitting the rename, or may submit a name that differs from the text shown in the field.',
  'Escape during an in-flight default create may cancel the pending create, drop its item, or create it twice.',
];

const parent = 'isolated-home/Documents/Creation';
const originalEntries = ['File.txt', 'File (2).txt', 'New Folder', 'New Folder (2)'];
const originalFiles = [
  { path: `${parent}/File.txt`, contents: 'original file contents\n' },
  { path: `${parent}/New Folder/keep.txt`, contents: 'original folder contents\n' },
  { path: `${parent}/New Folder (2)`, contents: 'second folder name occupied by a file\n' },
];

function createThenEscape(kind, createdName) {
  const createdPath = `${parent}/${createdName}`;
  const createdKey = `entry-${createdName}`;
  return {
    name: `browser-create-default-${kind}-escape`,
    fixtureName: 'create-default-collisions',
    script: `browser-create-default-${kind}-escape.json`,
    settingsBeforeRun: { nativeMenuEnabled: true, startupPath: `<fixture-root>/${parent}` },
    requiredKeys: [createdKey],
    selected: [createdKey],
    absentKeys: ['file-action-name'],
    directoryEntriesEquals: [
      { path: parent, entries: [...originalEntries, createdName] },
      { path: `${parent}/File (2).txt`, entries: [] },
      { path: `${parent}/New Folder`, entries: ['keep.txt'] },
      ...(kind === 'folder' ? [{ path: createdPath, entries: [] }] : []),
    ],
    filesystem: [
      ...originalFiles,
      ...(kind === 'file' ? [{ path: createdPath, contents: '' }] : []),
    ],
  };
}

export default [
  createThenEscape('file', 'File (3).txt'),
  createThenEscape('folder', 'New Folder (3)'),
];
