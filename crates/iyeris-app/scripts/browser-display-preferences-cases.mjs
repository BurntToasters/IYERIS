// Consumers of stored display settings: hidden-files status segment, compact file info, folder
// icon style, system font size and liquid glass. Failure modes were written first in
// display-preferences-failure-modes.md; the number in each comment names the mode a case checks.

const workspace = '<fixture-root>/isolated-home/Workspace';
const windowSize = '1200x800';
const gridFixture = 'v3-reference-grid';
const allStatusItems = {
  items: true,
  selected: true,
  hidden: true,
  search: true,
  pane: true,
  viewMode: true,
  gitBranch: true,
  clipboard: true,
};
const grid = (name, settings, extra = {}) => ({
  name: `browser-display-${name}`,
  fixtureName: gridFixture,
  script: 'browser-view-preferences-static.json',
  windowSize,
  captureAtSize: windowSize,
  settingsBeforeRun: { startupPath: workspace, ...settings },
  requiredKeys: ['file-grid-viewport', 'entry-Documents', 'entry-Readme.md'],
  ...extra,
});
const differsFrom = (name, minimumChangedPixels = 50) => ({
  pixelDifferenceFrom: { scenario: `browser-display-${name}`, minimumChangedPixels },
});
const settingsPanel = (name, settings, extra = {}) => ({
  name: `browser-display-${name}`,
  fixtureName: `browser-display-${name}`,
  script: 'browser-display-settings-open.json',
  windowSize,
  captureAtSize: windowSize,
  settingsBeforeRun: settings,
  requiredKeys: ['settings-panel'],
  ...extra,
});

const displayPreferencesCases = [
  // 1: the Documents fixture holds dot files and hides them by default.
  {
    name: 'browser-display-hidden-segment',
    fixtureName: 'browser-display-hidden-segment',
    script: 'browser-view-preferences-static.json',
    windowSize,
    settingsBeforeRun: { statusBarItems: allStatusItems },
    requiredKeys: ['status-hidden'],
    labelsInclude: [{ key: 'status-hidden', includes: ['(+', 'hidden). Show hidden files'] }],
  },
  // 2
  {
    name: 'browser-display-hidden-segment-flag-off',
    fixtureName: 'browser-display-hidden-segment-flag-off',
    script: 'browser-view-preferences-static.json',
    windowSize,
    settingsBeforeRun: { statusBarItems: { ...allStatusItems, hidden: false } },
    requiredKeys: ['status-bar'],
    absentKeys: ['status-hidden'],
  },
  // 2
  {
    name: 'browser-display-hidden-segment-shown-files',
    fixtureName: 'browser-display-hidden-segment-shown-files',
    script: 'browser-view-preferences-static.json',
    windowSize,
    settingsBeforeRun: { statusBarItems: allStatusItems, showHiddenFiles: true },
    requiredKeys: ['status-bar'],
    absentKeys: ['status-hidden'],
  },
  // 3
  {
    name: 'browser-display-hidden-segment-tap',
    fixtureName: 'browser-display-hidden-segment-tap',
    script: 'browser-display-hidden-segment-tap.json',
    windowSize,
    settingsBeforeRun: { statusBarItems: allStatusItems },
    requiredKeys: ['status-bar'],
    absentKeys: ['status-hidden'],
    settingsValues: { showHiddenFiles: true },
  },
  // 4, 5, 6: baseline for the grid comparisons.
  grid('grid-baseline', {}),
  // 4
  grid('compact-file-info', { compactFileInfo: true }, differsFrom('grid-baseline')),
  // 5
  grid('folder-style-filled', { folderIconStyle: 'filled' }, differsFrom('grid-baseline')),
  grid('folder-style-colored', { folderIconStyle: 'colored' }, differsFrom('grid-baseline')),
  grid('folder-style-monochrome', { folderIconStyle: 'monochrome' }, differsFrom('grid-baseline')),
  // 6: macOS reports a scale of 1, so the setting alone matches the baseline; a fixture scale
  // of 1.5 must change the drawn text.
  grid('system-font-size', { useSystemFontSize: true }, {
    fixtureEnv: { IYERIS_FIXTURE_SYSTEM_TEXT_SCALE: '1.5' },
    ...differsFrom('grid-baseline'),
  }),
  // 7
  settingsPanel('glass-off', { liquidGlassMode: false }),
  settingsPanel('glass-on', { liquidGlassMode: true }, {
    settingsValues: { liquidGlassMode: true },
    ...differsFrom('glass-off'),
  }),
];

export default displayPreferencesCases;
