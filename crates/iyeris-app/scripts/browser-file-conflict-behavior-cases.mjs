const documents = 'isolated-home/Documents';
const downloads = 'isolated-home/Downloads';
const sourceBytes = 'visible fixture file\n';
const destinationBytes = 'destination before conflict\n';

export const fileConflictBehaviorFailureModes = [
  'The persisted Ask/Rename/Skip/Overwrite preference may be missing, inaccessible, or ignored by Copy and Move.',
  'Ask may mutate source or destination bytes before a manual decision, or Cancel may still mutate them.',
  'Rename may overwrite the existing target or lose source bytes; Skip may change either file; Overwrite may publish wrong bytes.',
  'A queued/retried operation may read a newer preference instead of the choice captured when it was submitted.',
  'Changing the preference may fail to persist across restart or overwrite unrelated profile settings.',
];

const source = (name = 'readme.txt') => ({
  path: `${documents}/${name}`,
  contents: sourceBytes,
});
const destination = (name = 'readme.txt', contents = destinationBytes) => ({
  path: `${downloads}/${name}`,
  contents,
});

export default [
  {
    name: 'browser-file-conflict-behavior-default-ask',
    fixtureName: 'file-actions',
    script: 'browser-file-conflict-behavior-default-ask.json',
    requiredKeys: ['settings-panel', 'settings-file-conflict-behavior-ask'],
    checkedKeys: ['settings-file-conflict-behavior-ask'],
  },
  {
    name: 'browser-file-conflict-behavior-ask-persist',
    fixtureName: 'file-conflict',
    script: 'browser-file-conflict-behavior-ask-persist.json',
    restartScript: 'browser-file-conflict-behavior-restart-ask.json',
    settingsBeforeRun: { fileConflictBehavior: 'rename' },
    requiredKeys: ['settings-panel', 'settings-file-conflict-behavior-ask', 'action-status'],
    absentKeys: ['file-conflict-panel'],
    checkedKeys: ['settings-file-conflict-behavior-ask'],
    statusIncludes: 'existing item was kept',
    settingsValues: { fileConflictBehavior: 'ask' },
    restartRequiredKeys: ['settings-panel', 'settings-file-conflict-behavior-ask'],
    restartCheckedKeys: ['settings-file-conflict-behavior-ask'],
    restartSettingsValues: { fileConflictBehavior: 'ask' },
    filesystem: [source(), destination()],
    filesystemAbsent: [`${downloads}/readme (2).txt`],
  },
  {
    name: 'browser-file-conflict-behavior-copy-rename',
    fixtureName: 'file-conflict',
    script: 'browser-file-conflict-behavior-copy-rename.json',
    initializeRecovery: true,
    requiredKeys: ['settings-panel', 'settings-file-conflict-behavior-rename', 'action-status'],
    absentKeys: ['file-conflict-panel'],
    checkedKeys: ['settings-file-conflict-behavior-rename'],
    statusIncludes: 'Copy completed',
    settingsValues: { fileConflictBehavior: 'rename' },
    filesystem: [source(), destination(), destination('readme (2).txt', sourceBytes)],
  },
  {
    name: 'browser-file-conflict-behavior-copy-skip',
    fixtureName: 'file-conflict',
    script: 'browser-file-conflict-behavior-copy-skip.json',
    initializeRecovery: true,
    requiredKeys: ['settings-panel', 'settings-file-conflict-behavior-skip', 'action-status'],
    absentKeys: ['file-conflict-panel'],
    checkedKeys: ['settings-file-conflict-behavior-skip'],
    settingsValues: { fileConflictBehavior: 'skip' },
    filesystem: [source(), destination()],
    filesystemAbsent: [`${downloads}/readme (2).txt`],
  },
  {
    name: 'browser-file-conflict-behavior-copy-overwrite',
    fixtureName: 'file-conflict',
    script: 'browser-file-conflict-behavior-copy-overwrite.json',
    initializeRecovery: true,
    requiredKeys: ['settings-panel', 'settings-file-conflict-behavior-overwrite', 'action-status'],
    absentKeys: ['file-conflict-panel'],
    checkedKeys: ['settings-file-conflict-behavior-overwrite'],
    statusIncludes: 'Copy completed',
    settingsValues: { fileConflictBehavior: 'overwrite' },
    filesystem: [source(), destination('readme.txt', sourceBytes)],
  },
  {
    name: 'browser-file-conflict-behavior-move-skip',
    fixtureName: 'file-conflict',
    script: 'browser-file-conflict-behavior-move-skip.json',
    initializeRecovery: true,
    requiredKeys: ['settings-panel', 'settings-file-conflict-behavior-skip', 'action-status'],
    absentKeys: ['file-conflict-panel'],
    checkedKeys: ['settings-file-conflict-behavior-skip'],
    settingsValues: { fileConflictBehavior: 'skip' },
    filesystem: [source(), destination()],
    filesystemAbsent: [`${downloads}/readme (2).txt`],
  },
  {
    name: 'browser-file-conflict-behavior-move-overwrite-undo',
    fixtureName: 'file-conflict',
    script: 'browser-file-conflict-behavior-move-overwrite-undo.json',
    initializeRecovery: true,
    requiredKeys: ['settings-panel', 'settings-file-conflict-behavior-overwrite', 'action-status'],
    absentKeys: ['file-conflict-panel'],
    checkedKeys: ['settings-file-conflict-behavior-overwrite'],
    statusIncludes: 'Undo completed',
    settingsValues: { fileConflictBehavior: 'overwrite' },
    filesystem: [source(), destination()],
    filesystemAbsent: [`${downloads}/readme (2).txt`],
  },
].map((scenario) => ({
  fixtureIsolatedProfile: true,
  includeFilesystemEvidence: true,
  ...scenario,
}));
