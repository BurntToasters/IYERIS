// Failure inventory, written before implementation:
// - literal replacement may replace only one occurrence or change directory structure;
// - regex replacement may be ignored, silently accept malformed patterns, or corrupt names;
// - v3-valid look-around or backreferences may be silently reinterpreted by a narrower engine;
// - regex replacement may hang on pathological input or emit invalid replacement syntax;
// - sequential numbering may ignore the starting value, extension, selection order, or {N};
// - extension changes may lose the stem, duplicate dots, or skip folders;
// - changing a mode or preview may overwrite a user's per-item manual edit;
// - invalid generated names, duplicate targets, or existing siblings may allow partial renames;
// - applying or undoing may change file bytes, directory contents, or publish stale paths.

const common = [
  'batch-rename-panel',
  'batch-rename-mode-literal',
  'batch-rename-mode-sequential',
  'batch-rename-mode-extension',
  'batch-rename-preview-rules',
  'batch-rename-submit',
  'batch-rename-cancel',
];

export default [
  {
    name: 'batch-rename-mode-literal',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-literal.json',
    requiredKeys: [...common, 'batch-rename-find', 'batch-rename-replace'],
    labelsEqual: [
      { key: 'batch-rename-preview-0', equals: 'batch-a.txt → renamed-a.txt' },
      { key: 'batch-rename-preview-1', equals: 'batch-b.txt → renamed-b.txt' },
    ],
    enabledKeys: ['batch-rename-submit'],
    filesystem: [
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
    ],
  },
  {
    name: 'batch-rename-mode-regex',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-regex.json',
    statusIncludes: 'Batch rename completed',
    filesystem: [
      { path: 'isolated-home/Documents/item-a.data', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/item-b.data', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/batch-a.txt',
      'isolated-home/Documents/batch-b.txt',
    ],
  },
  {
    name: 'batch-rename-mode-regex-preview',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-regex-preview.json',
    requiredKeys: [...common, 'batch-rename-find', 'batch-rename-replace', 'batch-rename-regex'],
    labelsEqual: [
      { key: 'batch-rename-preview-0', equals: 'batch-a.txt → item-batch-a.txt-$-a-$0.data' },
      { key: 'batch-rename-preview-1', equals: 'batch-b.txt → item-batch-b.txt-$-b-$0.data' },
    ],
    enabledKeys: ['batch-rename-submit'],
    filesystem: [
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/item-a.data',
      'isolated-home/Documents/item-b.data',
    ],
  },
  {
    name: 'batch-rename-mode-sequential',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-sequential.json',
    statusIncludes: 'Batch rename completed',
    filesystem: [
      { path: 'isolated-home/Documents/Episode_7.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/Episode_8.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/batch-a.txt',
      'isolated-home/Documents/batch-b.txt',
    ],
  },
  {
    name: 'batch-rename-mode-sequential-preview',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-sequential-preview.json',
    requiredKeys: [...common, 'batch-rename-pattern', 'batch-rename-start'],
    labelsEqual: [
      { key: 'batch-rename-preview-0', equals: 'batch-a.txt → Episode_7.txt' },
      { key: 'batch-rename-preview-1', equals: 'batch-b.txt → Episode_8.txt' },
    ],
    enabledKeys: ['batch-rename-submit'],
    filesystem: [
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/Episode_7.txt',
      'isolated-home/Documents/Episode_8.txt',
    ],
  },
  {
    name: 'batch-rename-mode-extension',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-extension.json',
    statusIncludes: 'Batch rename completed',
    filesystem: [
      {
        path: 'isolated-home/Documents/Project.backup/nested.txt',
        contents: 'nested fixture file\n',
      },
      { path: 'isolated-home/Documents/batch-a.backup', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.backup', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/Project',
      'isolated-home/Documents/batch-a.txt',
      'isolated-home/Documents/batch-b.txt',
    ],
  },
  {
    name: 'batch-rename-mode-extension-preview',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-extension-preview.json',
    requiredKeys: [...common, 'batch-rename-extension'],
    labelsEqual: [
      { key: 'batch-rename-preview-0', equals: 'batch-a.txt → batch-a.backup' },
      { key: 'batch-rename-preview-1', equals: 'Project → Project.backup' },
      { key: 'batch-rename-preview-2', equals: 'batch-b.txt → batch-b.backup' },
    ],
    enabledKeys: ['batch-rename-submit'],
    filesystem: [
      { path: 'isolated-home/Documents/Project/nested.txt', contents: 'nested fixture file\n' },
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/Project.backup',
      'isolated-home/Documents/batch-a.backup',
      'isolated-home/Documents/batch-b.backup',
    ],
  },
  {
    name: 'batch-rename-mode-preserves-manual-edit',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-preserves-manual-edit.json',
    statusIncludes: 'Batch rename completed',
    filesystem: [
      { path: 'isolated-home/Documents/custom-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/final-b.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/batch-a.txt',
      'isolated-home/Documents/batch-b.txt',
    ],
  },
  {
    name: 'batch-rename-mode-preserves-manual-edit-preview',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-preserves-manual-edit-preview.json',
    requiredKeys: [...common, 'batch-rename-find', 'batch-rename-replace'],
    labelsEqual: [
      { key: 'batch-rename-preview-0', equals: 'batch-a.txt → custom-a.txt' },
      { key: 'batch-rename-preview-1', equals: 'batch-b.txt → final-b.txt' },
    ],
    enabledKeys: ['batch-rename-submit'],
    filesystem: [
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/custom-a.txt',
      'isolated-home/Documents/final-b.txt',
    ],
  },
  {
    name: 'batch-rename-mode-invalid-regex',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-invalid-regex.json',
    requiredKeys: [...common, 'batch-rename-find', 'batch-rename-replace', 'batch-rename-regex'],
    statusKey: 'batch-rename-error',
    statusIncludes: 'Invalid regex',
    disabledKeys: ['batch-rename-submit'],
    filesystem: [
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/rejected-a.txt',
      'isolated-home/Documents/rejected-b.txt',
    ],
  },
  {
    name: 'batch-rename-mode-unsupported-lookahead',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-unsupported-lookahead.json',
    requiredKeys: [...common, 'batch-rename-find', 'batch-rename-replace', 'batch-rename-regex'],
    statusKey: 'batch-rename-error',
    statusIncludes: 'unsupported syntax',
    disabledKeys: ['batch-rename-submit'],
    filesystem: [
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/rejected-a.txt',
      'isolated-home/Documents/rejected-b.txt',
    ],
  },
  {
    name: 'batch-rename-mode-collision-no-partial',
    fixtureName: 'batch-rename-collision',
    script: 'batch-rename-mode-collision-no-partial.json',
    requiredKeys: [...common, 'batch-rename-error'],
    statusKey: 'batch-rename-error',
    statusIncludes: 'already exists',
    disabledKeys: ['batch-rename-submit'],
    filesystem: [
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
      {
        path: 'isolated-home/Documents/batch-existing.txt',
        contents: 'occupied target payload\n',
      },
    ],
    filesystemAbsent: ['isolated-home/Documents/should-not-change.txt'],
  },
  {
    name: 'batch-rename-mode-undo',
    fixtureName: 'batch-rename-mode',
    script: 'batch-rename-mode-undo.json',
    statusIncludes: 'Undo completed',
    filesystem: [
      { path: 'isolated-home/Documents/batch-a.txt', contents: 'batch alpha payload\n' },
      { path: 'isolated-home/Documents/batch-b.txt', contents: 'batch beta payload\n' },
    ],
    filesystemAbsent: [
      'isolated-home/Documents/item-a.data',
      'isolated-home/Documents/item-b.data',
    ],
  },
];
