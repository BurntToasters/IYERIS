// Settings system actions (folders, settings files, thumbnail cache, login start, tray, updates,
// shell integration, hardware acceleration, logs, diagnostics, dangerous options, About links,
// licenses). Failure modes were written first in system-actions-failure-modes.md; the number in
// each comment names the mode a case checks.

const home = 'isolated-home';
const windowSize = '1200x1600';
const updateEnv = (set, version = '4.0.0') => ({
  IYERIS_FIXTURE_UPDATE_BASE: `<repo-root>/crates/iyeris-app/scripts/fixtures/updates-${set}`,
  IYERIS_FIXTURE_APP_VERSION: version,
});
const status = (...includes) => [{ key: 'settings-system-status', includes }];
const base = (name, extra) => ({
  name: `browser-system-actions-${name}`,
  fixtureName: `browser-system-actions-${name}`,
  script: `browser-system-actions-${extra.scriptName ?? name}.json`,
  windowSize,
  ...Object.fromEntries(Object.entries(extra).filter(([key]) => key !== 'scriptName')),
});

const systemActionsCases = [
  // 1, 19: data controls render; fixture integration status is fixed.
  base('data-defaults', {
    requiredKeys: [
      'settings-open-settings-folder',
      'settings-export-settings',
      'settings-import-settings',
      'settings-thumbnail-cache-size',
      'settings-clear-thumbnail-cache',
    ],
    labelsInclude: [{ key: 'settings-thumbnail-cache-size', includes: ['Thumbnail cache:'] }],
    absentKeys: ['settings-system-status'],
  }),
  // 1
  base('open-settings-folder', {
    labelsInclude: status('Fixture: would open the settings folder at'),
  }),
  // 5: export, change a setting, import restores it and keeps unrelated data.
  base('export-import-roundtrip', {
    settingsBeforeRun: { uiDensity: 'larger', searchHistory: ['alpha query'] },
    labelsInclude: status('Imported', 'settings successfully'),
    settingsValues: { uiDensity: 'larger', searchHistory: ['alpha query'] },
    filesystemFilesInclude: [
      { path: `${home}/exported-settings.json`, includes: ['"uiDensity": "larger"'] },
    ],
  }),
  // 4
  base('export-cancel', {
    absentKeys: ['settings-system-status'],
    filesystemAbsent: [`${home}/exported-settings.json`],
  }),
  // 7
  base('import-missing', {
    labelsInclude: status('No such file'),
  }),
  // 6
  base('import-invalid', {
    labelsInclude: status('Failed to import settings', 'Invalid settings file format'),
  }),
  // 8
  base('clear-thumbnail-cache', {
    labelsInclude: [
      ...status('Thumbnail cache cleared'),
      { key: 'settings-thumbnail-cache-size', includes: ['Thumbnail cache: 0 B'] },
    ],
  }),
  // 9, 10, 11: the entry lands in the isolated home, launches minimized, survives a restart.
  base('start-on-login-on', {
    platform: 'darwin',
    checkedKeys: ['settings-start-on-login-toggle'],
    labelsInclude: [
      ...status('IYERIS will start at login'),
      { key: 'settings-start-on-login-status', includes: ['Login item: on'] },
    ],
    settingsValues: { startOnLogin: true },
    filesystemFilesInclude: [
      {
        path: `${home}/Library/LaunchAgents/run.rosie.iyeris.plist`,
        includes: [
          '<string>run.rosie.iyeris</string>',
          '<string>--minimized</string>',
          '<key>RunAtLoad</key>',
        ],
      },
    ],
    restartScript: 'browser-system-actions-startup-view.json',
    restartCheckedKeys: ['settings-start-on-login-toggle'],
    restartLabelsInclude: [{ key: 'settings-start-on-login-status', includes: ['Login item: on'] }],
  }),
  // 9
  base('start-on-login-off', {
    platform: 'darwin',
    uncheckedKeys: ['settings-start-on-login-toggle'],
    labelsInclude: [
      ...status('IYERIS will not start at login'),
      { key: 'settings-start-on-login-status', includes: ['Login item: off'] },
    ],
    settingsValues: { startOnLogin: false },
    filesystemAbsent: [`${home}/Library/LaunchAgents/run.rosie.iyeris.plist`],
  }),
  // 11
  base('minimize-to-tray', {
    checkedKeys: ['settings-minimize-to-tray-toggle'],
    requiredKeys: ['settings-minimize-to-tray-help'],
    settingsValues: { minimizeToTray: true },
    restartScript: 'browser-system-actions-startup-view.json',
    restartCheckedKeys: ['settings-minimize-to-tray-toggle'],
  }),
  // 12: without a fixture manifest folder the check never runs.
  base('update-check-off-in-fixtures', {
    scriptName: 'update-check',
    labelsInclude: status('Update checks are off in fixtures'),
    absentKeys: ['settings-update-summary', 'settings-download-update'],
  }),
  // 14
  base('update-newer', {
    scriptName: 'update-check',
    fixtureEnv: updateEnv('newer'),
    labelsInclude: [
      { key: 'settings-update-summary', includes: ['Update available: 4.1.0 (installed 4.0.0).'] },
    ],
    requiredKeys: ['settings-download-update'],
  }),
  // 1, 14
  base('update-download', {
    fixtureEnv: updateEnv('newer'),
    labelsInclude: status('Fixture: would open https://github.com/BurntToasters/IYERIS/releases'),
  }),
  // 14
  base('update-current', {
    scriptName: 'update-check',
    fixtureEnv: updateEnv('current'),
    labelsInclude: [
      { key: 'settings-update-summary', includes: ["You're on the latest version (4.0.0)."] },
    ],
    absentKeys: ['settings-download-update'],
  }),
  // 13
  base('update-beta', {
    fixtureEnv: updateEnv('newer'),
    checkedKeys: ['settings-update-channel-beta'],
    labelsInclude: [
      { key: 'settings-update-summary', includes: ['Beta update available: 4.1.0-beta.2'] },
    ],
    settingsValues: { updateChannel: 'beta' },
  }),
  // 13: Auto on a prerelease build follows the beta channel, as v3 did.
  base('update-auto-prerelease', {
    scriptName: 'update-check',
    fixtureEnv: updateEnv('newer', '4.0.0-beta.1'),
    labelsInclude: [
      { key: 'settings-update-summary', includes: ['Beta update available: 4.1.0-beta.2'] },
    ],
  }),
  // 11
  base('auto-check-off', {
    uncheckedKeys: ['settings-auto-check-updates-toggle'],
    settingsValues: { autoCheckUpdates: false },
    restartScript: 'browser-system-actions-advanced-view.json',
    restartUncheckedKeys: ['settings-auto-check-updates-toggle'],
  }),
  // 1, 19
  base('integration-install', {
    labelsInclude: [
      ...status('Fixture: would install native integration'),
      {
        key: 'settings-native-integration-status',
        includes: ['Fixture: system integration is not checked'],
      },
    ],
    disabledKeys: ['settings-native-integration-uninstall'],
  }),
  // 11
  base('hardware-acceleration', {
    checkedKeys: ['settings-disable-hardware-acceleration-toggle'],
    requiredKeys: ['settings-disable-hardware-acceleration-help'],
    settingsValues: { disableHardwareAcceleration: true },
    restartScript: 'browser-system-actions-advanced-view.json',
    restartCheckedKeys: ['settings-disable-hardware-acceleration-toggle'],
  }),
  // 1
  base('open-logs', {
    labelsInclude: status('Fixture: would open the logs folder at'),
  }),
  // 20
  base('export-diagnostics', {
    labelsInclude: status('Diagnostics exported to'),
    filesystemFilesInclude: [
      { path: `${home}/iyeris-diagnostics.json`, includes: ['"version"', '"platform"'] },
    ],
  }),
  // 18
  base('dangerous-options-hidden', {
    scriptName: 'advanced-view',
    uncheckedKeys: ['settings-dangerous-options-toggle'],
    absentKeys: ['settings-restart-admin'],
  }),
  // 1, 17
  base('restart-admin-confirm', {
    labelsInclude: status('Fixture: would restart as administrator'),
    settingsValues: { showDangerousOptions: true },
    absentKeys: ['settings-restart-admin-confirm-row'],
  }),
  // 17
  base('restart-admin-cancel', {
    requiredKeys: ['settings-restart-admin'],
    absentKeys: ['settings-restart-admin-confirm-row', 'settings-system-status'],
    focusedKey: 'settings-restart-admin',
  }),
  // 21
  ...[
    ['github', 'https://github.com/BurntToasters/IYERIS'],
    ['help', 'https://help.rosie.run/iyeris/en-us/faq'],
    ['support', 'https://rosie.run/support'],
    ['rosie', 'https://rosie.run'],
    ['lucide', 'https://github.com/lucide-icons/lucide'],
    ['7zip', 'https://www.7-zip.org'],
  ].map(([link, url]) => base(`about-${link}`, { labelsInclude: status(`Fixture: would open ${url}`) })),
  // 22
  base('licenses-open', {
    requiredKeys: ['settings-licenses-panel', 'settings-licenses-text', 'settings-licenses-close'],
  }),
  // 22
  base('licenses-close', {
    absentKeys: ['settings-licenses-panel'],
  }),
];

export default systemActionsCases;
