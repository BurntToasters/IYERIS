import process from 'node:process';

const repo = '<fixture-root>/isolated-home/Git Status Repo';
const repoSetting = 'isolated-home/Git Status Repo';
const nested = `${repo}/nested folder`;
const nestedSetting = `${repoSetting}/nested folder`;
const noGit = '<fixture-root>/isolated-home/No Git';
const branch = 'fixture/git-status';
const unixSpecialNames = process.platform !== 'win32';
const nestedUntrackedNames = [
  'untracked # 100% café.txt',
  ...(unixSpecialNames ? ['line\nbreak.txt', 'back\\slash # 75% Ω.txt'] : []),
];
const allStatusBarItems = {
  items: true,
  selected: true,
  hidden: true,
  search: true,
  pane: true,
  viewMode: true,
  gitBranch: true,
  clipboard: true,
};
const sharedSettings = {
  startupPath: repo,
  enableGitStatus: true,
  gitIncludeUntracked: true,
  statusBarItems: allStatusBarItems,
};
const persistedSharedSettings = { ...sharedSettings, startupPath: repoSetting };

const rootFiles = [
  'tracked modified # 50% café.txt',
  'staged added # 20% 東京.txt',
  'staged modified # 30% résumé.txt',
  'clean tracked.txt',
  'ignored fixture # 10%.tmp',
];

const listBadges = [
  ['tracked modified # 50% café.txt', 'Modified'],
  ['staged added # 20% 東京.txt', 'Added'],
  ['staged modified # 30% résumé.txt', 'Modified'],
];

const statusContract = {
  branch,
  porcelain: {
    'tracked modified # 50% café.txt': ' M',
    'staged added # 20% 東京.txt': 'A ',
    'staged modified # 30% résumé.txt': 'M ',
    'deleted tracked.txt': ' D',
    'nested folder/untracked # 100% café.txt': '??',
    ...(unixSpecialNames
      ? {
          'nested folder/line\nbreak.txt': '??',
          'nested folder/back\\slash # 75% Ω.txt': '??',
        }
      : {}),
  },
  ignored: ['ignored fixture # 10%.tmp'],
  clean: [
    'clean tracked.txt',
    'nested folder/clean nested.txt',
    '.gitignore',
    'refresh target # 25%.txt',
  ],
  contents: {
    '.gitignore': 'ignored fixture # 10%.tmp\n',
    'tracked modified # 50% café.txt': 'working tree version\n',
    'staged added # 20% 東京.txt': 'staged addition bytes\n',
    'staged modified # 30% résumé.txt': 'staged modification bytes\n',
    'clean tracked.txt': 'clean tracked bytes\n',
    'nested folder/untracked # 100% café.txt': 'nested untracked bytes\n',
    ...(unixSpecialNames
      ? {
          'nested folder/line\nbreak.txt': 'newline path bytes\n',
          'nested folder/back\\slash # 75% Ω.txt': 'backslash path bytes\n',
        }
      : {}),
    'nested folder/clean nested.txt': 'nested clean bytes\n',
    'ignored fixture # 10%.tmp': 'ignored fixture bytes\n',
    'refresh target # 25%.txt': 'refresh baseline bytes\n',
  },
};

const commonGitKeys = [
  'git-branch-status',
  'git-branch-name',
  ...rootFiles.map((name) => `entry-${name}`),
  ...listBadges.map(([name]) => `git-status-list-entry-${name}`),
];

export const gitStatusFixtureContract = statusContract;

export default [
  {
    name: 'browser-git-status-settings-controls-narrow',
    fixtureName: 'git-status',
    script: 'browser-git-status-settings-controls.json',
    fixtureIsolatedProfile: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusContract: statusContract,
    captureAtSize: '800x500',
    requiredKeys: [
      'settings-panel',
      'settings-git-status-controls',
      'settings-git-status-toggle',
      'settings-git-untracked-toggle',
      'settings-git-branch-toggle',
    ],
    checkedKeys: [
      'settings-git-status-toggle',
      'settings-git-untracked-toggle',
      'settings-git-branch-toggle',
    ],
    labelsEqual: [
      { key: 'settings-git-status-toggle', equals: 'Enable Git status' },
      { key: 'settings-git-untracked-toggle', equals: 'Include untracked files' },
      { key: 'settings-git-branch-toggle', equals: 'Show Git branch' },
    ],
    settingsValues: persistedSharedSettings,
    addressValueEquals: repo,
  },
  {
    name: 'browser-git-status-list',
    fixtureName: 'git-status',
    script: 'browser-git-status-list.json',
    fixtureIsolatedProfile: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusContract: statusContract,
    requiredKeys: commonGitKeys,
    absentKeys: [
      'git-status-list-entry-clean tracked.txt',
      'git-status-list-entry-ignored fixture # 10%.tmp',
    ],
    roles: {
      'git-branch-status': 'status',
      'git-status-list-entry-tracked modified # 50% café.txt': 'status',
      'git-status-list-entry-staged added # 20% 東京.txt': 'status',
      'git-status-list-entry-staged modified # 30% résumé.txt': 'status',
    },
    labelsEqual: [
      { key: 'git-branch-status', equals: `Git branch: ${branch}` },
      ...listBadges.map(([name, equals]) => ({
        key: `git-status-list-entry-${name}`,
        equals,
      })),
    ],
    settingsValues: persistedSharedSettings,
    addressValueEquals: repo,
    restartScript: 'browser-git-status-restart.json',
    restartRequiredKeys: commonGitKeys,
    restartAbsentKeys: [
      'git-status-list-entry-clean tracked.txt',
      'git-status-list-entry-ignored fixture # 10%.tmp',
    ],
    restartLabelsEqual: [{ key: 'git-branch-status', equals: `Git branch: ${branch}` }],
    restartSettingsValues: persistedSharedSettings,
    restartAddressValueEquals: repo,
  },
  {
    name: 'browser-git-status-grid-narrow',
    fixtureName: 'git-status',
    script: 'browser-git-status-grid.json',
    fixtureIsolatedProfile: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'grid' },
    gitStatusContract: statusContract,
    captureAtSize: '640x550',
    requiredKeys: [
      'view-grid',
      'git-branch-status',
      'git-branch-name',
      ...rootFiles.map((name) => `entry-${name}`),
      ...listBadges.map(([name]) => `git-status-grid-entry-${name}`),
    ],
    absentKeys: [
      'git-status-grid-entry-clean tracked.txt',
      'git-status-grid-entry-ignored fixture # 10%.tmp',
    ],
    checkedKeys: ['view-grid'],
    roles: {
      'git-branch-status': 'status',
      'git-status-grid-entry-tracked modified # 50% café.txt': 'status',
      'git-status-grid-entry-staged added # 20% 東京.txt': 'status',
      'git-status-grid-entry-staged modified # 30% résumé.txt': 'status',
    },
    labelsEqual: [
      { key: 'git-branch-status', equals: `Git branch: ${branch}` },
      ...listBadges.map(([name, equals]) => ({
        key: `git-status-grid-entry-${name}`,
        equals,
      })),
    ],
    settingsValues: { ...persistedSharedSettings, viewMode: 'grid' },
    addressValueEquals: repo,
  },
  {
    name: 'browser-git-status-nested-untracked',
    fixtureName: 'git-status',
    script: 'browser-git-status-nested.json',
    fixtureIsolatedProfile: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusContract: statusContract,
    requiredKeys: [
      'git-branch-status',
      'git-branch-name',
      ...nestedUntrackedNames.map((name) => `entry-${name}`),
      'entry-clean nested.txt',
      ...nestedUntrackedNames.map((name) => `git-status-list-entry-${name}`),
    ],
    roles: {
      ...Object.fromEntries(
        nestedUntrackedNames.map((name) => [`git-status-list-entry-${name}`, 'status'])
      ),
    },
    labelsEqual: [
      { key: 'git-branch-status', equals: `Git branch: ${branch}` },
      ...nestedUntrackedNames.map((name) => ({
        key: `git-status-list-entry-${name}`,
        equals: 'Untracked',
      })),
    ],
    settingsValues: { ...persistedSharedSettings, startupPath: nestedSetting },
    addressValueEquals: nested,
  },
  {
    name: 'browser-git-status-settings-untracked-branch-persistence',
    fixtureName: 'git-status',
    script: 'browser-git-status-settings-untracked.json',
    fixtureIsolatedProfile: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusContract: statusContract,
    requiredKeys: ['entry-untracked # 100% café.txt', 'entry-clean nested.txt'],
    absentKeys: [
      'git-branch-status',
      ...nestedUntrackedNames.map((name) => `git-status-list-entry-${name}`),
    ],
    settingsValues: {
      startupPath: nestedSetting,
      enableGitStatus: true,
      gitIncludeUntracked: false,
      statusBarItems: { ...allStatusBarItems, gitBranch: false },
    },
    addressValueEquals: nested,
    restartScript: 'browser-git-status-restart.json',
    restartRequiredKeys: ['entry-untracked # 100% café.txt', 'entry-clean nested.txt'],
    restartAbsentKeys: [
      'git-branch-status',
      ...nestedUntrackedNames.map((name) => `git-status-list-entry-${name}`),
    ],
    restartSettingsValues: {
      startupPath: nestedSetting,
      enableGitStatus: true,
      gitIncludeUntracked: false,
      statusBarItems: { ...allStatusBarItems, gitBranch: false },
    },
    restartAddressValueEquals: nested,
  },
  {
    name: 'browser-git-status-disabled-persistence',
    fixtureName: 'git-status',
    script: 'browser-git-status-disabled.json',
    fixtureIsolatedProfile: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusContract: statusContract,
    requiredKeys: ['entry-untracked # 100% café.txt', 'entry-clean nested.txt'],
    absentKeys: [
      'git-branch-status',
      'git-branch-name',
      ...nestedUntrackedNames.map((name) => `git-status-list-entry-${name}`),
      'git-status-list-entry-tracked modified # 50% café.txt',
    ],
    settingsValues: {
      startupPath: nestedSetting,
      enableGitStatus: false,
      gitIncludeUntracked: true,
      statusBarItems: allStatusBarItems,
    },
    addressValueEquals: nested,
    restartScript: 'browser-git-status-restart.json',
    restartRequiredKeys: ['entry-untracked # 100% café.txt'],
    restartAbsentKeys: [
      'git-branch-status',
      'git-branch-name',
      'git-status-list-entry-untracked # 100% café.txt',
    ],
    restartSettingsValues: {
      startupPath: nestedSetting,
      enableGitStatus: false,
      gitIncludeUntracked: true,
      statusBarItems: allStatusBarItems,
    },
    restartAddressValueEquals: nested,
  },
  {
    name: 'browser-git-status-missing-executable-recovery',
    fixtureName: 'git-status',
    script: 'browser-git-status-list.json',
    fixtureIsolatedProfile: true,
    fixtureGitMissingExecutable: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusContract: statusContract,
    requiredKeys: ['git-status-error'],
    absentKeys: [
      'git-branch-status',
      'git-branch-name',
      ...listBadges.map(([name]) => `git-status-list-entry-${name}`),
    ],
    labelsInclude: [{ key: 'git-status-error', includes: ['Git status unavailable'] }],
    settingsValues: persistedSharedSettings,
    addressValueEquals: repo,
    restartScript: 'browser-git-status-restart.json',
    restartRequiredKeys: commonGitKeys,
    restartAbsentKeys: ['git-status-error'],
    restartLabelsEqual: [{ key: 'git-branch-status', equals: `Git branch: ${branch}` }],
    restartSettingsValues: persistedSharedSettings,
    restartAddressValueEquals: repo,
  },
  {
    name: 'browser-git-status-refresh-external-change',
    fixtureName: 'git-status',
    script: 'browser-git-status-refresh.json',
    fixtureIsolatedProfile: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusInitialContract: statusContract,
    gitStatusContract: {
      ...statusContract,
      porcelain: { ...statusContract.porcelain, 'refresh target # 25%.txt': ' M' },
      clean: statusContract.clean.filter((name) => name !== 'refresh target # 25%.txt'),
      contents: {
        ...statusContract.contents,
        'refresh target # 25%.txt': 'changed while app was open\n',
      },
    },
    gitStatusExternalMutation: {
      path: 'refresh target # 25%.txt',
      before: 'refresh baseline bytes\n',
      after: 'changed while app was open\n',
      marker: 'git-refresh-mutation-ready',
    },
    requiredKeys: [
      'git-branch-status',
      'git-status-list-entry-refresh target # 25%.txt',
      'entry-refresh target # 25%.txt',
    ],
    labelsEqual: [
      { key: 'git-branch-status', equals: `Git branch: ${branch}` },
      { key: 'git-status-list-entry-refresh target # 25%.txt', equals: 'Modified' },
    ],
    addressValueEquals: repo,
  },
  {
    name: 'browser-git-status-stale-navigation',
    fixtureName: 'git-status',
    script: 'fixture:browser-git-status-stale-navigation.json',
    fixtureIsolatedProfile: true,
    fixtureGitDelayMs: 3200,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusContract: statusContract,
    requiredKeys: ['entry-no-git.txt'],
    absentKeys: [
      'git-branch-status',
      'git-branch-name',
      ...rootFiles.map((name) => `git-status-list-entry-${name}`),
    ],
    settingsValues: { ...persistedSharedSettings, startupPath: 'isolated-home/No Git' },
    addressValueEquals: noGit,
  },
  {
    name: 'browser-git-status-watcher-external-change',
    fixtureName: 'git-status',
    script: 'browser-git-status-watcher.json',
    fixtureIsolatedProfile: true,
    fixtureWatchDirectory: true,
    settingsBeforeRun: { ...sharedSettings, viewMode: 'list' },
    gitStatusInitialContract: statusContract,
    gitStatusContract: {
      ...statusContract,
      porcelain: { ...statusContract.porcelain, 'refresh target # 25%.txt': ' M' },
      clean: statusContract.clean.filter((name) => name !== 'refresh target # 25%.txt'),
      contents: {
        ...statusContract.contents,
        'refresh target # 25%.txt': 'changed while app was open\n',
      },
    },
    gitStatusExternalMutation: {
      path: 'refresh target # 25%.txt',
      before: 'refresh baseline bytes\n',
      after: 'changed while app was open\n',
      marker: 'git-refresh-mutation-ready',
    },
    requiredKeys: [
      'git-branch-status',
      'git-status-list-entry-refresh target # 25%.txt',
      'entry-refresh target # 25%.txt',
    ],
    labelsEqual: [
      { key: 'git-branch-status', equals: `Git branch: ${branch}` },
      { key: 'git-status-list-entry-refresh target # 25%.txt', equals: 'Modified' },
    ],
    addressValueEquals: repo,
  },
];
