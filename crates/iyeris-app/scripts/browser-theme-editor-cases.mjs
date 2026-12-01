// 1. This inventory was written first; Settings must open a named, keyboard-accessible editor dialog.
// 2. Presets omit fields or update shell colors without showing the same editor preview.
// 3. Invalid hex is accepted, or valid short/unprefixed hex is not normalized consistently.
// 4. The name is not trimmed, or an empty name cannot use the documented fallback.
// 5. Cancel/discard closes at the wrong confirmation choice, changes the saved theme, or leaves draft colors applied.
// 6. Save closes before a successful write, or a failed write loses the prior theme and editor draft.
// 7. A successful save loses color/name fields on disk or after a fresh app launch.
// 8. Migrated v3 custom colors are dropped, altered, or written back into the legacy settings file.
// 9. High contrast hides controls/text or loses the contrast preference in the editor.
// 10. A narrow window clips fields/actions or keyboard traversal cannot reach and activate them.
// 11. Screenshots do not show the draft preview separately from the committed shell palette.
// 12. Failure injection or fixture state escapes the isolated profile.

export const themeEditorFailureModes = [
  'Settings cannot open an accessible custom-theme editor through the normal appearance route.',
  'Preset fields or the editor preview diverge from the chosen preset, or a draft changes committed theme state.',
  'Hex validation accepts malformed values or misses trimming, shorthand expansion, and uppercase normalization.',
  'Theme names lose trimming/fallback behavior or fail to persist exactly after save and restart.',
  'Discard confirmation choices close at the wrong time, keep the wrong draft, or persist unsaved colors.',
  'A failed settings write is presented as success, closes the editor, or fails to restore the committed shell colors.',
  'Successful custom colors or name disappear on disk or after a fresh application launch.',
  'Legacy v3 custom-theme colors fail migration, differ from the source, or rewrite the legacy settings file.',
  'High contrast loses readable text/control contrast when the theme editor is open.',
  'At narrow window sizes, editor fields/actions clip or keyboard-only navigation cannot reach them.',
  'Repeatable screenshots do not distinguish the draft preview from the committed shell colors.',
  'Failure setup writes outside the private fixture profile or leaves that profile unusable.',
];

const presetIds = ['midnight', 'forest', 'sunset', 'lavender', 'rose', 'ocean'];
const colorFields = [
  'accent',
  'bg-primary',
  'bg-secondary',
  'text-primary',
  'text-secondary',
  'glass-bg',
  'glass-border',
  'icon-hue',
];
const editorKeys = [
  'theme-editor-dialog',
  'theme-editor-close',
  'theme-editor-name',
  'theme-editor-preview',
  'theme-editor-preview-status',
  'theme-editor-save',
  'theme-editor-cancel',
  ...presetIds.map((id) => `theme-editor-preset-${id}`),
  ...colorFields.map((field) => `theme-editor-color-${field}`),
  ...colorFields.map((field) => `theme-editor-hex-${field}`),
];
const editorRoles = {
  'theme-editor-dialog': 'dialog',
  'theme-editor-preview': 'region',
  'theme-editor-preview-status': 'status',
  'theme-editor-close': 'button',
  'theme-editor-name': 'text-input',
  'theme-editor-save': 'button',
  'theme-editor-cancel': 'button',
  ...Object.fromEntries(presetIds.map((id) => [`theme-editor-preset-${id}`, 'button'])),
  ...Object.fromEntries(colorFields.map((field) => [`theme-editor-hex-${field}`, 'text-input'])),
};
const themeEntrySettings = { theme: 'default', useSystemTheme: false };
const defaultCustomTheme = {
  name: 'My Custom Theme',
  accentColor: '#0078D4',
  bgPrimary: '#1A1A1A',
  bgSecondary: '#252525',
  textPrimary: '#FFFFFF',
  textSecondary: '#B0B0B0',
  glassBg: '#FFFFFF',
  glassBorder: '#FFFFFF',
  iconHue: '#0078D4',
};
const forestTheme = {
  name: 'Forest Green',
  accentColor: '#2ecc71',
  bgPrimary: '#1a2f1a',
  bgSecondary: '#243524',
  textPrimary: '#e8f5e9',
  textSecondary: '#a5d6a7',
  glassBg: '#ffffff',
  glassBorder: '#2ecc71',
  iconHue: '#2ecc71',
};
const oceanTheme = {
  name: 'Sea Glass',
  accentColor: '#26C6DA',
  bgPrimary: '#0D1F22',
  bgSecondary: '#1A2F33',
  textPrimary: '#E0F7FA',
  textSecondary: '#80DEEA',
  glassBg: '#FFFFFF',
  glassBorder: '#26C6DA',
  iconHue: '#26C6DA',
};
const legacyTheme = {
  name: 'Legacy Teal',
  accentColor: '#13579b',
  bgPrimary: '#101820',
  bgSecondary: '#202830',
  textPrimary: '#fafafa',
  textSecondary: '#b8c0c8',
  glassBg: '#ffffff',
  glassBorder: '#13579b',
  iconHue: '#2468ac',
};
const highContrastTheme = {
  name: 'Contrast Theme',
  accentColor: '#ffcc00',
  bgPrimary: '#000000',
  bgSecondary: '#101010',
  textPrimary: '#ffffff',
  textSecondary: '#eeeeee',
  glassBg: '#000000',
  glassBorder: '#ffffff',
  iconHue: '#ffcc00',
};
const oceanSettings = {
  theme: 'custom',
  useSystemTheme: false,
  customTheme: oceanTheme,
};
const legacySettings = {
  theme: 'custom',
  useSystemTheme: false,
  customTheme: legacyTheme,
};
const hexValues = (theme) =>
  Object.entries({
    accent: theme.accentColor,
    'bg-primary': theme.bgPrimary,
    'bg-secondary': theme.bgSecondary,
    'text-primary': theme.textPrimary,
    'text-secondary': theme.textSecondary,
    'glass-bg': theme.glassBg,
    'glass-border': theme.glassBorder,
    'icon-hue': theme.iconHue,
  }).map(([field, color]) => ({
    key: `theme-editor-hex-${field}`,
    equals: color.toUpperCase(),
  }));

export const themeEditorCases = [
  {
    name: 'browser-theme-editor-settings-entry',
    script: 'browser-theme-editor-entry.json',
    settingsBeforeRun: themeEntrySettings,
    requiredKeys: ['settings-panel', 'theme-editor-open'],
    roles: { 'theme-editor-open': 'button' },
    boundsWithinViewport: ['settings-panel'],
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-settings-action-reachable',
    script: 'browser-theme-editor-settings-action.json',
    settingsBeforeRun: themeEntrySettings,
    requiredKeys: ['settings-appearance-controls', 'theme-editor-open'],
    boundsWithin: [{ key: 'theme-editor-open', container: 'settings-panel-scroll', fullyContained: true }],
    roles: { 'theme-editor-open': 'button' },
    boundsWithinViewport: ['theme-editor-open'],
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-open-from-settings',
    script: 'browser-theme-editor-open.json',
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: [
      ...editorKeys,
      'theme-editor-preview-file-name',
      'theme-editor-preview-selected-badge',
      'theme-editor-preview-file-row',
    ],
    roles: editorRoles,
    labelsInclude: [
      { key: 'theme-editor-name', includes: ['Theme name'] },
      { key: 'theme-editor-preview-status', includes: ['Draft preview', 'Not saved'] },
      { key: 'theme-editor-preview-file-name', includes: ['Quarterly report.pdf'] },
      { key: 'theme-editor-preview-selected-badge', includes: ['Selected'] },
    ],
    boundsWithinViewport: ['theme-editor-dialog', 'theme-editor-name', 'theme-editor-save', 'theme-editor-cancel'],
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-open-from-palette',
    script: 'browser-theme-editor-palette-open.json',
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: ['theme-editor-dialog', 'theme-editor-preview', 'theme-editor-save'],
    roles: {
      'theme-editor-dialog': 'dialog',
      'theme-editor-preview': 'region',
      'theme-editor-save': 'button',
    },
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-preset-preview',
    script: 'browser-theme-editor-preset-preview.json',
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: [
      'theme-editor-dialog',
      'theme-editor-preview-status',
      'theme-editor-preset-forest',
      ...colorFields.map((field) => `theme-editor-hex-${field}`),
    ],
    requiredElementKeys: [
      'theme-editor-preview-background',
      'theme-editor-preview-card',
      'theme-editor-preview-accent',
      'theme-editor-preview-text',
    ],
    roles: {
      'theme-editor-dialog': 'dialog',
      'theme-editor-preview-status': 'status',
      'theme-editor-preset-forest': 'button',
    },
    labelsInclude: [{ key: 'theme-editor-preview-status', includes: ['Draft preview', 'Forest Green', 'Not saved'] }],
    valuesEqual: hexValues(forestTheme),
    themeColorPixels: {
      tolerance: 10,
      samples: [
        { key: 'theme-editor-preview-background', color: forestTheme.bgPrimary, position: [0.9, 0.9] },
        { key: 'theme-editor-preview-card', color: forestTheme.bgSecondary },
        { key: 'theme-editor-preview-accent', color: forestTheme.accentColor },
        { key: 'theme-editor-preview-text', color: forestTheme.textPrimary },
        { key: 'browser-shell', color: '#181818', position: [0.005, 0.5] },
      ],
    },
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-keyboard-swatch',
    script: 'browser-theme-editor-keyboard-swatch.json',
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: [
      'theme-editor-dialog',
      'theme-editor-color-accent',
      'theme-editor-hex-accent',
      'theme-editor-swatch-accent-6',
      'theme-editor-swatch-close-accent',
    ],
    roles: {
      'theme-editor-dialog': 'dialog',
      'theme-editor-color-accent': 'button',
      'theme-editor-hex-accent': 'text-input',
      'theme-editor-swatch-accent-6': 'button',
      'theme-editor-swatch-close-accent': 'button',
    },
    labelsInclude: [{ key: 'theme-editor-swatch-accent-6', includes: ['#26C6DA'] }],
    valuesEqual: [{ key: 'theme-editor-hex-accent', equals: '#26C6DA' }],
    focusedKey: 'theme-editor-swatch-accent-6',
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-hex-validation',
    script: 'browser-theme-editor-hex-validation.json',
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: [
      'theme-editor-dialog',
      'theme-editor-hex-accent',
      'theme-editor-hex-bg-primary',
      'theme-editor-preview-status',
    ],
    requiredElementKeys: ['theme-editor-preview-accent', 'theme-editor-preview-background'],
    roles: {
      'theme-editor-dialog': 'dialog',
      'theme-editor-hex-accent': 'text-input',
      'theme-editor-hex-bg-primary': 'text-input',
    },
    valuesEqual: [
      { key: 'theme-editor-hex-accent', equals: '#AABBCC' },
      { key: 'theme-editor-hex-bg-primary', equals: '#1A1A1A' },
    ],
    themeColorPixels: {
      tolerance: 10,
      samples: [
        { key: 'theme-editor-preview-accent', color: '#aabbcc' },
        { key: 'theme-editor-preview-background', color: '#1a1a1a', position: [0.9, 0.9] },
      ],
    },
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-discard-prompt',
    script: 'browser-theme-editor-discard-prompt.json',
    settingsBeforeRun: themeEntrySettings,
    requiredKeys: [
      'theme-editor-dialog',
      'theme-editor-discard-confirm',
      'theme-editor-discard',
      'theme-editor-keep-editing',
    ],
    roles: {
      'theme-editor-dialog': 'dialog',
      'theme-editor-discard-confirm': 'alert-dialog',
      'theme-editor-discard': 'button',
      'theme-editor-keep-editing': 'button',
    },
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-discard-keep-editing',
    script: 'browser-theme-editor-discard-keep.json',
    settingsBeforeRun: themeEntrySettings,
    requiredKeys: ['theme-editor-dialog', 'theme-editor-preview-status', 'theme-editor-preset-sunset'],
    absentKeys: ['theme-editor-discard-confirm'],
    roles: { 'theme-editor-dialog': 'dialog', 'theme-editor-preview-status': 'status' },
    labelsInclude: [{ key: 'theme-editor-preview-status', includes: ['Sunset Orange', 'Not saved'] }],
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-discard-confirm',
    script: 'browser-theme-editor-discard-confirm.json',
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: ['browser-shell', 'status-bar'],
    absentKeys: ['theme-editor-dialog', 'theme-editor-discard-confirm'],
    themeColorPixels: {
      regions: [
        {
          key: 'status-bar',
          color: '#252525',
          minimumFraction: 0.75,
          sampleStepPx: 4,
          tolerance: 0,
        },
      ],
    },
    settingsValues: themeEntrySettings,
  },
  {
    name: 'browser-theme-editor-save-persist-restart',
    script: 'browser-theme-editor-save.json',
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: ['browser-shell'],
    absentKeys: ['theme-editor-dialog', 'theme-editor-save-error'],
    settingsValues: oceanSettings,
    themeSettings: { theme: 'custom', useSystemTheme: false },
    themeColorPixels: {
      tolerance: 12,
      samples: [
        // Left padding of the status bar. The right side now holds status segments (items, view
        // mode), so a sample there lands on segment content instead of the bar background.
        { key: 'status-bar', color: oceanTheme.bgSecondary, position: [0.005, 0.5] },
      ],
    },
    restartScript: 'browser-theme-editor-restart-after-save.json',
    restartCaptureAtSize: '1000x720',
    restartRequiredKeys: [
      'theme-editor-dialog',
      'theme-editor-preview-status',
      ...colorFields.map((field) => `theme-editor-hex-${field}`),
    ],
    restartLabelsInclude: [{ key: 'theme-editor-preview-status', includes: ['Sea Glass'] }],
    restartValuesEqual: [
      { key: 'theme-editor-name', equals: 'Sea Glass' },
      ...hexValues(oceanTheme),
    ],
    restartThemeColorPixels: {
      tolerance: 12,
      samples: [
        { key: 'theme-editor-preview-background', color: oceanTheme.bgPrimary, position: [0.9, 0.9] },
        { key: 'theme-editor-preview-card', color: oceanTheme.bgSecondary },
        { key: 'theme-editor-preview-accent', color: oceanTheme.accentColor },
        { key: 'theme-editor-preview-text', color: oceanTheme.textPrimary },
        { key: 'browser-shell', color: oceanTheme.bgPrimary, position: [0.005, 0.5] },
      ],
    },
    restartSettingsValues: oceanSettings,
  },
  {
    name: 'browser-theme-editor-name-fallback-persist-restart',
    script: 'browser-theme-editor-name-fallback.json',
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: ['browser-shell'],
    absentKeys: ['theme-editor-dialog', 'theme-editor-discard-confirm'],
    settingsValues: {
      theme: 'custom',
      useSystemTheme: false,
      customTheme: defaultCustomTheme,
    },
    themeSettings: { theme: 'custom', useSystemTheme: false },
    restartScript: 'browser-theme-editor-restart-after-save.json',
    restartCaptureAtSize: '1000x720',
    restartRequiredKeys: ['theme-editor-dialog', 'theme-editor-name', 'theme-editor-preview-status'],
    restartValuesEqual: [
      { key: 'theme-editor-name', equals: 'My Custom Theme' },
      ...hexValues(defaultCustomTheme),
    ],
    restartLabelsInclude: [{ key: 'theme-editor-preview-status', includes: ['My Custom Theme'] }],
    restartSettingsValues: {
      theme: 'custom',
      useSystemTheme: false,
      customTheme: defaultCustomTheme,
    },
  },
  {
    name: 'browser-theme-editor-v3-custom-theme-migration',
    script: 'browser-theme-editor-v3-migration.json',
    legacySettingsBeforeRun: legacySettings,
    captureAtSize: '1000x720',
    requiredKeys: ['theme-editor-dialog', 'theme-editor-preview-status', ...colorFields.map((field) => `theme-editor-hex-${field}`)],
    valuesEqual: [{ key: 'theme-editor-name', equals: legacyTheme.name }, ...hexValues(legacyTheme)],
    labelsInclude: [{ key: 'theme-editor-preview-status', includes: [legacyTheme.name] }],
    settingsValues: legacySettings,
    themeSettings: { theme: 'custom', useSystemTheme: false },
    restartScript: 'browser-theme-editor-restart-after-migration.json',
    restartCaptureAtSize: '1000x720',
    restartRequiredKeys: ['theme-editor-dialog', 'theme-editor-name'],
    restartValuesEqual: [{ key: 'theme-editor-name', equals: legacyTheme.name }, ...hexValues(legacyTheme)],
    restartSettingsValues: legacySettings,
  },
  {
    name: 'browser-theme-editor-high-contrast',
    script: 'browser-theme-editor-high-contrast.json',
    settingsBeforeRun: {
      theme: 'custom',
      useSystemTheme: false,
      customTheme: highContrastTheme,
      highContrast: true,
    },
    captureAtSize: '1000x720',
    requiredKeys: [
      'theme-editor-dialog',
      'theme-editor-preview-status',
      'theme-editor-name',
      'theme-editor-save',
      'theme-editor-cancel',
    ],
    roles: { 'theme-editor-dialog': 'dialog', 'theme-editor-preview-status': 'status' },
    labelsInclude: [{ key: 'theme-editor-preview-status', includes: [highContrastTheme.name] }],
    boundsWithinViewport: ['theme-editor-dialog', 'theme-editor-name', 'theme-editor-save', 'theme-editor-cancel'],
    settingsValues: {
      theme: 'custom',
      useSystemTheme: false,
      customTheme: highContrastTheme,
      highContrast: true,
    },
  },
  {
    name: 'browser-theme-editor-narrow-keyboard',
    script: 'browser-theme-editor-narrow-keyboard.json',
    settingsBeforeRun: { ...themeEntrySettings, largeText: true, visibleFocus: true },
    captureAtSize: '520x650',
    requiredKeys: ['theme-editor-dialog', 'theme-editor-save', 'theme-editor-cancel'],
    absentKeys: ['theme-editor-save-error', 'theme-editor-discard-confirm'],
    roles: { 'theme-editor-dialog': 'dialog', 'theme-editor-save': 'button', 'theme-editor-cancel': 'button' },
    focusedKey: 'theme-editor-save',
    boundsWithinViewport: ['theme-editor-dialog', 'theme-editor-save', 'theme-editor-cancel'],
    settingsValues: { ...themeEntrySettings, largeText: true, visibleFocus: true },
  },
  {
    name: 'browser-theme-editor-write-failure',
    fixtureName: 'theme-editor-write-failure',
    script: 'browser-theme-editor-write-failure.json',
    fixtureSettingsWriteFailure: true,
    settingsBeforeRun: themeEntrySettings,
    captureAtSize: '1000x720',
    requiredKeys: ['theme-editor-dialog', 'theme-editor-save-error', 'theme-editor-hex-accent'],
    roles: { 'theme-editor-dialog': 'dialog' },
    labelsInclude: [
      {
        key: 'theme-editor-save-error',
        includes: [process.platform === 'win32' ? 'Access is denied' : 'Permission denied'],
      },
    ],
    valuesEqual: [
      { key: 'theme-editor-hex-accent', equals: forestTheme.accentColor.toUpperCase() },
    ],
    themeColorPixels: {
      tolerance: 12,
      samples: [{ key: 'browser-shell', color: '#181818', position: [0.005, 0.5] }],
    },
    settingsValues: themeEntrySettings,
  },
];

export default themeEditorCases;
