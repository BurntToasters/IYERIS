// File presentation failures recorded before browser preference fixtures.
export const filePreferencesFailureModes = [
  'Modified dates show UTC, use the wrong local day, or sort by their formatted label.',
  'The right pane, hover card, or Properties view drops its required date detail.',
  'Hiding extensions changes a path, strips a leading dot, or affects a dotted directory.',
  'List, Grid, Columns, or the right pane displays a different extension policy.',
  'Rename starts from a shortened display name or changes the original path identity.',
  'Checkboxes show the wrong selection, alter other selected paths, or fail to persist.',
  'Fixtures mutate file bytes or fail to leave repeatable screenshot and tree evidence.',
];

const extPath = 'isolated-home/Documents/Preference Samples/Extension Samples';
const datePath = 'isolated-home/Documents/Preference Samples/Date Samples';
const checkPath = 'isolated-home/Documents/Preference Samples/Checkbox Samples';
const rightPath = 'isolated-home/Downloads/Right Preference Samples';
const localeDateInstant = new Date('2024-01-01T00:15:00.000Z');
const localeNextDayInstant = new Date('2024-01-01T09:30:00.000Z');
const localeTimeZone = 'America/Los_Angeles';
const localeFormatAt = (locale, instant, options) =>
  new Intl.DateTimeFormat(locale, { ...options, timeZone: localeTimeZone }).format(instant);
const localeFormat = (locale, options) => localeFormatAt(locale, localeDateInstant, options);
const shortDateOptions = { year: 'numeric', month: 'short', day: 'numeric' };
const propertiesDateOptions = {
  weekday: 'short',
  year: 'numeric',
  month: 'long',
  day: 'numeric',
  hour: 'numeric',
  minute: '2-digit',
  second: '2-digit',
};
const hoverDateTimeOptions = {
  year: 'numeric',
  month: 'numeric',
  day: 'numeric',
  hour: 'numeric',
  minute: 'numeric',
  second: 'numeric',
};
const quickLookDateOptions = { year: 'numeric', month: 'numeric', day: 'numeric' };
const defaultLocaleShortDate = localeFormatAt(undefined, localeDateInstant, shortDateOptions);
const defaultLocaleNextDayDate = localeFormatAt(undefined, localeNextDayInstant, shortDateOptions);
const defaultLocalePropertyDate = localeFormatAt(
  undefined,
  localeDateInstant,
  propertiesDateOptions
);
const defaultLocaleHoverDateTime = localeFormatAt(
  undefined,
  localeDateInstant,
  hoverDateTimeOptions
);
const defaultLocaleQuickLookDate = localeFormatAt(undefined, localeDateInstant, quickLookDateOptions);
const localeShortDate = localeFormat('de-DE', {
  year: 'numeric',
  month: 'short',
  day: 'numeric',
});
const localePropertiesDate = localeFormat('de-DE', propertiesDateOptions);
const localeDefaultDateTime = localeFormat('de-DE', {
  ...hoverDateTimeOptions,
});
const localeQuickLookDate = localeFormat('de-DE', quickLookDateOptions);
const row = (name) => `entry-${name}`;
const nameCell = (name) => `file-list-cell-name-${row(name)}`;
const modifiedCell = (name) => `file-list-cell-modified-${row(name)}`;
const rightRow = (name) => `dual-pane-right-${row(name)}`;
const rightName = (name) => `dual-pane-right-name-${row(name)}`;
const columnRow = (name) => `column-entry-current-${name}`;
const columnName = (name) => `column-name-${columnRow(name)}`;
const checkbox = (name) => `file-checkbox-${row(name)}`;

function fileCase(name, fixtureScript, options = {}) {
  return {
    name: `browser-file-preferences-${name}`,
    fixtureName: 'file-preferences',
    script: `browser-file-preferences-${fixtureScript}.json`,
    ...options,
  };
}

export default [
  fileCase('settings-default', 'settings-default', {
    settingsBeforeRun: { startupPath: `<fixture-root>/${extPath}`, showHiddenFiles: true },
    captureAtSize: '1024x720',
    requiredKeys: [
      'settings-panel',
      'settings-display-controls',
      'settings-show-file-extensions-toggle',
      'settings-show-file-checkboxes-toggle',
    ],
    roles: {
      'settings-show-file-extensions-toggle': 'button',
      'settings-show-file-checkboxes-toggle': 'button',
    },
    checkedKeys: ['settings-show-file-extensions-toggle'],
    uncheckedKeys: ['settings-show-file-checkboxes-toggle'],
  }),
  fileCase('modified-local-date-sort', 'modified-local-date-sort', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${datePath}`,
      sortBy: 'date',
      sortOrder: 'asc',
    },
    fixtureTimeZone: 'America/Los_Angeles',
    captureAtSize: '1280x800',
    requiredKeys: [row('z-early.txt'), row('a-late.txt'), row('0-nextday.txt')],
    requiredElementKeys: [modifiedCell('z-early.txt'), modifiedCell('0-nextday.txt')],
    keysInOrder: [row('z-early.txt'), row('a-late.txt'), row('0-nextday.txt')],
    labelsInclude: [
      { key: modifiedCell('z-early.txt'), includes: [defaultLocaleShortDate] },
      { key: modifiedCell('a-late.txt'), includes: [defaultLocaleShortDate] },
      { key: modifiedCell('0-nextday.txt'), includes: [defaultLocaleNextDayDate] },
    ],
    filePreferencesPixels: {
      regions: [
        { key: modifiedCell('z-early.txt'), minimumInkPixels: 12 },
        { key: modifiedCell('0-nextday.txt'), minimumInkPixels: 12 },
      ],
    },
    snapshotDirectory: datePath,
    settingsValues: { sortBy: 'date', sortOrder: 'asc' },
  }),
  fileCase('modified-local-date-right-pane', 'modified-local-date-right-pane', {
    settingsBeforeRun: {
      startupPath: 'isolated-home/Documents',
      dualPaneEnabled: true,
      activePane: 'right',
      dualPanePath: `<fixture-root>/${rightPath}`,
      sortBy: 'date',
      sortOrder: 'asc',
    },
    fixtureTimeZone: 'America/Los_Angeles',
    captureAtSize: '1280x800',
    requiredKeys: [rightRow('right-date.txt'), 'dual-pane-right'],
    requiredElementKeys: [`dual-pane-right-modified-${row('right-date.txt')}`],
    labelsInclude: [{ key: rightRow('right-date.txt'), includes: [defaultLocaleShortDate] }],
    filePreferencesPixels: {
      regions: [{ key: `dual-pane-right-modified-${row('right-date.txt')}`, minimumInkPixels: 12 }],
    },
    snapshotDirectory: rightPath,
    settingsValues: { activePane: 'right', dualPaneEnabled: true },
  }),
  fileCase('modified-properties-detail', 'modified-properties-detail', {
    settingsBeforeRun: { startupPath: `<fixture-root>/${datePath}` },
    fixtureTimeZone: 'America/Los_Angeles',
    captureAtSize: '1024x720',
    requiredKeys: ['properties-panel', 'property-modified'],
    normalizeNoBreakSpaces: true,
    labelsInclude: [{ key: 'property-modified', includes: [defaultLocalePropertyDate] }],
    filePreferencesPixels: {
      regions: [{ key: 'property-modified', minimumInkPixels: 20 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('modified-hover-detail', 'modified-hover-detail', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${datePath}`,
      showFileHoverCard: true,
    },
    fixtureTimeZone: 'America/Los_Angeles',
    captureAtSize: '1024x720',
    requiredKeys: ['file-hover-card', 'hover-card-date'],
    normalizeNoBreakSpaces: true,
    labelsEqual: [{ key: 'hover-card-date', equals: defaultLocaleHoverDateTime }],
    filePreferencesPixels: {
      regions: [{ key: 'hover-card-date', minimumInkPixels: 20 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('modified-locale-list', 'modified-locale-list', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${datePath}`,
      sortBy: 'date',
      sortOrder: 'asc',
    },
    fixtureTimeZone: localeTimeZone,
    fixtureLocale: 'de_DE.UTF-8',
    captureAtSize: '1280x800',
    requiredKeys: [row('z-early.txt')],
    requiredElementKeys: [modifiedCell('z-early.txt')],
    labelsEqual: [{ key: modifiedCell('z-early.txt'), equals: localeShortDate }],
    filePreferencesPixels: {
      regions: [{ key: modifiedCell('z-early.txt'), minimumInkPixels: 12 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('modified-locale-contextual-month', 'modified-locale-contextual-month', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${datePath}`,
      sortBy: 'date',
      sortOrder: 'asc',
    },
    fixtureTimeZone: localeTimeZone,
    fixtureLocale: 'pl_PL.UTF-8',
    captureAtSize: '1280x800',
    requiredKeys: [row('z-early.txt')],
    requiredElementKeys: [modifiedCell('z-early.txt')],
    labelsEqual: [{ key: modifiedCell('z-early.txt'), equals: localeFormat('pl-PL', shortDateOptions) }],
    filePreferencesPixels: {
      regions: [{ key: modifiedCell('z-early.txt'), minimumInkPixels: 12 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('modified-locale-short-fallback', 'modified-locale-short-fallback', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${datePath}`,
      sortBy: 'date',
      sortOrder: 'asc',
    },
    fixtureTimeZone: localeTimeZone,
    fixtureLocale: 'fi_FI.UTF-8',
    captureAtSize: '1280x800',
    requiredKeys: [row('z-early.txt')],
    requiredElementKeys: [modifiedCell('z-early.txt')],
    labelsEqual: [{ key: modifiedCell('z-early.txt'), equals: localeFormat('fi-FI', shortDateOptions) }],
    filePreferencesPixels: {
      regions: [{ key: modifiedCell('z-early.txt'), minimumInkPixels: 12 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('modified-locale-icu4x-fallback', 'modified-locale-list', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${datePath}`,
      sortBy: 'date',
      sortOrder: 'asc',
    },
    fixtureTimeZone: localeTimeZone,
    fixtureLocale: 'en_US.UTF-8',
    fixtureForceDateFormatFallback: true,
    captureAtSize: '1280x800',
    requiredKeys: [row('z-early.txt')],
    requiredElementKeys: [modifiedCell('z-early.txt')],
    labelsEqual: [
      { key: modifiedCell('z-early.txt'), equals: localeFormat('en-US', shortDateOptions) },
    ],
    filePreferencesPixels: {
      regions: [{ key: modifiedCell('z-early.txt'), minimumInkPixels: 12 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('modified-locale-properties', 'modified-locale-properties', {
    settingsBeforeRun: { startupPath: `<fixture-root>/${datePath}` },
    fixtureTimeZone: localeTimeZone,
    fixtureLocale: 'de_DE.UTF-8',
    captureAtSize: '1024x720',
    requiredKeys: ['properties-panel', 'property-modified'],
    labelsInclude: [{ key: 'property-modified', includes: [localePropertiesDate] }],
    filePreferencesPixels: {
      regions: [{ key: 'property-modified', minimumInkPixels: 20 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('modified-locale-hover', 'modified-locale-hover', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${datePath}`,
      showFileHoverCard: true,
    },
    fixtureTimeZone: localeTimeZone,
    fixtureLocale: 'de_DE.UTF-8',
    captureAtSize: '1024x720',
    requiredKeys: ['file-hover-card', 'hover-card-date'],
    labelsEqual: [{ key: 'hover-card-date', equals: localeDefaultDateTime }],
    filePreferencesPixels: {
      regions: [{ key: 'hover-card-date', minimumInkPixels: 20 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('modified-locale-quicklook', 'modified-locale-quicklook', {
    settingsBeforeRun: { startupPath: `<fixture-root>/${datePath}` },
    fixtureTimeZone: localeTimeZone,
    fixtureLocale: 'de_DE.UTF-8',
    captureAtSize: '1024x720',
    requiredKeys: ['quicklook-dialog', 'quicklook-info'],
    labelsInclude: [{ key: 'quicklook-info', includes: [`Modified: ${localeQuickLookDate}`] }],
    filePreferencesPixels: {
      regions: [{ key: 'quicklook-info', minimumInkPixels: 20 }],
    },
    snapshotDirectory: datePath,
  }),
  fileCase('extensions-hidden-list', 'extensions-hidden-list', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${extPath}`,
      showFileExtensions: false,
      showHiddenFiles: true,
    },
    captureAtSize: '1280x800',
    requiredKeys: [row('archive.tar.gz'), row('note.v1.md'), row('.env'), row('Folder.v2')],
    requiredElementKeys: [
      nameCell('archive.tar.gz'),
      nameCell('note.v1.md'),
      nameCell('.env'),
      nameCell('Folder.v2'),
    ],
    labelsEqual: [
      { key: nameCell('archive.tar.gz'), equals: 'archive.tar' },
      { key: nameCell('note.v1.md'), equals: 'note.v1' },
      { key: nameCell('.env'), equals: '.env' },
      { key: nameCell('Folder.v2'), equals: 'Folder.v2' },
    ],
    filePreferencesPixels: {
      regions: [
        { key: nameCell('archive.tar.gz'), minimumInkPixels: 20 },
        { key: nameCell('.env'), minimumInkPixels: 8 },
      ],
    },
    snapshotDirectory: extPath,
    settingsValues: { showFileExtensions: false, showHiddenFiles: true },
  }),
  fileCase('extensions-hidden-grid', 'extensions-hidden-grid', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${extPath}`,
      showFileExtensions: false,
      showHiddenFiles: true,
      viewMode: 'grid',
    },
    captureAtSize: '1280x800',
    requiredKeys: ['view-grid', row('archive.tar.gz'), 'grid-name-entry-archive.tar.gz'],
    checkedKeys: ['view-grid'],
    labelsEqual: [{ key: 'grid-name-entry-archive.tar.gz', equals: 'archive.tar' }],
    requiredElementKeys: ['grid-name-entry-archive.tar.gz'],
    filePreferencesPixels: {
      regions: [{ key: 'grid-name-entry-archive.tar.gz', minimumInkPixels: 20 }],
    },
    snapshotDirectory: extPath,
    settingsValues: { showFileExtensions: false, viewMode: 'grid' },
  }),
  fileCase('extensions-hidden-columns', 'extensions-hidden-columns', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${extPath}`,
      showFileExtensions: false,
      showHiddenFiles: true,
      viewMode: 'column',
    },
    captureAtSize: '1280x800',
    requiredKeys: ['view-column', columnRow('archive.tar.gz')],
    checkedKeys: ['view-column'],
    requiredElementKeys: [columnName('archive.tar.gz')],
    renderedTextEqual: [{ key: columnName('archive.tar.gz'), equals: 'archive.tar' }],
    filePreferencesPixels: {
      regions: [{ key: columnName('archive.tar.gz'), minimumInkPixels: 20 }],
    },
    snapshotDirectory: extPath,
    settingsValues: { showFileExtensions: false, viewMode: 'column' },
  }),
  fileCase('extensions-hidden-right-pane', 'extensions-hidden-right-pane', {
    settingsBeforeRun: {
      startupPath: 'isolated-home/Documents',
      showFileExtensions: false,
      dualPaneEnabled: true,
      activePane: 'right',
      dualPanePath: `<fixture-root>/${extPath}`,
    },
    captureAtSize: '1280x800',
    requiredKeys: ['dual-pane-right', rightRow('archive.tar.gz')],
    requiredElementKeys: [rightName('archive.tar.gz')],
    renderedTextEqual: [{ key: rightName('archive.tar.gz'), equals: 'archive.tar' }],
    filePreferencesPixels: {
      regions: [{ key: rightName('archive.tar.gz'), minimumInkPixels: 20 }],
    },
    snapshotDirectory: extPath,
    settingsValues: { showFileExtensions: false, activePane: 'right' },
  }),
  fileCase('extensions-rename-original-name', 'extensions-rename-original-name', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${extPath}`,
      showFileExtensions: false,
      showHiddenFiles: true,
    },
    requiredKeys: ['file-action-name', 'file-action-cancel'],
    valuesEqual: [{ key: 'file-action-name', equals: 'archive.tar.gz' }],
    snapshotDirectory: extPath,
    filesystem: [
      { path: `${extPath}/archive.tar.gz`, contents: 'compound suffix fixture\n' },
    ],
  }),
  fileCase('extensions-toggle-persist-restart', 'extensions-toggle', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${extPath}`,
      showHiddenFiles: true,
      showFileExtensions: true,
    },
    captureAtSize: '1280x800',
    requiredKeys: [row('archive.tar.gz')],
    labelsEqual: [{ key: nameCell('archive.tar.gz'), equals: 'archive.tar' }],
    filePreferencesPixels: {
      regions: [{ key: nameCell('archive.tar.gz'), minimumInkPixels: 20 }],
    },
    settingsValues: { showFileExtensions: false },
    restartScript: 'browser-file-preferences-list-again.json',
    restartCaptureAtSize: '1280x800',
    restartRequiredKeys: [row('archive.tar.gz')],
    restartLabelsEqual: [{ key: nameCell('archive.tar.gz'), equals: 'archive.tar' }],
    restartFilePreferencesPixels: {
      regions: [{ key: nameCell('archive.tar.gz'), minimumInkPixels: 20 }],
    },
    restartSettingsValues: { showFileExtensions: false, showHiddenFiles: true },
    snapshotDirectory: extPath,
  }),
  fileCase('extensions-toggle-show', 'extensions-toggle-show', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${extPath}`,
      showHiddenFiles: true,
      showFileExtensions: false,
    },
    captureAtSize: '1280x800',
    requiredKeys: [row('archive.tar.gz')],
    labelsEqual: [{ key: nameCell('archive.tar.gz'), equals: 'archive.tar.gz' }],
    filePreferencesPixels: {
      regions: [{ key: nameCell('archive.tar.gz'), minimumInkPixels: 20 }],
    },
    settingsValues: { showFileExtensions: true },
    snapshotDirectory: extPath,
  }),
  fileCase('checkbox-selection-marks', 'checkbox-selection-marks', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${checkPath}`,
      showFileCheckboxes: true,
    },
    captureAtSize: '1280x800',
    requiredKeys: [row('alpha.txt'), row('beta.txt'), checkbox('alpha.txt'), checkbox('beta.txt')],
    roles: { [checkbox('alpha.txt')]: 'check-box', [checkbox('beta.txt')]: 'check-box' },
    requiredElementKeys: [checkbox('alpha.txt'), checkbox('beta.txt')],
    checkedKeys: [checkbox('alpha.txt'), checkbox('beta.txt')],
    selectedKeysExactly: [row('alpha.txt'), row('beta.txt')],
    filePreferencesPixels: {
      regions: [
        { key: checkbox('alpha.txt'), minimumInkPixels: 6 },
        { key: checkbox('beta.txt'), minimumInkPixels: 6 },
      ],
    },
    snapshotDirectory: checkPath,
    settingsValues: { showFileCheckboxes: true },
  }),
  fileCase('checkbox-hidden-preserves-selection', 'checkbox-hidden-preserves-selection', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${checkPath}`,
      showFileCheckboxes: true,
    },
    captureAtSize: '1280x800',
    requiredKeys: [row('alpha.txt'), row('beta.txt')],
    absentKeys: [checkbox('alpha.txt'), checkbox('beta.txt')],
    selectedKeysExactly: [row('alpha.txt'), row('beta.txt')],
    filePreferencesPixels: {
      compareScenario: 'browser-file-preferences-checkbox-selection-marks',
      comparisons: [
        { key: checkbox('alpha.txt'), minimumChangedPixels: 8 },
        { key: checkbox('beta.txt'), minimumChangedPixels: 8 },
      ],
    },
    snapshotDirectory: checkPath,
    settingsValues: { showFileCheckboxes: false },
  }),
  fileCase('checkbox-grid-selection', 'checkbox-grid-selection', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${checkPath}`,
      showFileCheckboxes: true,
      viewMode: 'grid',
    },
    captureAtSize: '1280x800',
    requiredKeys: ['view-grid', row('alpha.txt'), checkbox('alpha.txt')],
    checkedKeys: ['view-grid', checkbox('alpha.txt')],
    selectedKeysExactly: [row('alpha.txt')],
    requiredElementKeys: [checkbox('alpha.txt')],
    filePreferencesPixels: {
      regions: [{ key: checkbox('alpha.txt'), minimumInkPixels: 6 }],
    },
    snapshotDirectory: checkPath,
    settingsValues: { showFileCheckboxes: true, viewMode: 'grid' },
  }),
  fileCase('checkbox-setting-persist-restart', 'checkbox-toggle', {
    settingsBeforeRun: {
      startupPath: `<fixture-root>/${checkPath}`,
      showFileCheckboxes: false,
    },
    requiredKeys: [row('alpha.txt'), checkbox('alpha.txt')],
    settingsValues: { showFileCheckboxes: true },
    restartScript: 'browser-file-preferences-list-again.json',
    restartCaptureAtSize: '1280x800',
    restartRequiredKeys: [row('alpha.txt'), checkbox('alpha.txt')],
    restartUncheckedKeys: [checkbox('alpha.txt')],
    restartFilePreferencesPixels: {
      regions: [{ key: checkbox('alpha.txt'), minimumInkPixels: 2 }],
    },
    restartSettingsValues: { showFileCheckboxes: true },
    snapshotDirectory: checkPath,
  }),
];
