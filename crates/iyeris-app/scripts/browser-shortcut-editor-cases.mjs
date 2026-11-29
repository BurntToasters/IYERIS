// E2E failure modes, recorded before the editor implementation:
// 1. Settings does not expose the editor, or the default Show Shortcuts chord is not honored.
// 2. The command palette cannot find or activate the keyboard shortcuts action.
// 3. Capture accepts an unmodified key, loses modifiers, or steals the key after capture ends.
// 4. Duplicate bindings are accepted or the conflict is not explained beside the editor.
// 5. Reset does not restore the current platform's Settings::default binding.
// 6. A saved shortcut is not persisted to settings.v4.json or does not work after restart.
// 7. Editor controls are missing stable accessible keys or expose the wrong action label.

import process from 'node:process';

const isMac = process.platform === 'darwin';
const defaultSettingsBinding = isMac ? '⌘ Cmd + ,' : 'Ctrl + ,';

const shortcutEditorCases = [
  {
    name: 'browser-shortcut-editor-settings-entry',
    script: 'browser-shortcut-editor-settings-entry.json',
    requiredKeys: ['settings-panel', 'settings-shortcuts-open'],
    labelsInclude: [
      { key: 'settings-shortcuts-open', includes: ['Keyboard Shortcuts'] },
    ],
  },
  {
    name: 'browser-shortcut-editor-native-settings',
    script: 'browser-shortcut-editor-native-settings.json',
    requiredKeys: ['shortcuts-editor', 'shortcuts-editor-title'],
    roles: { 'shortcuts-editor': 'dialog', 'shortcuts-editor-status': 'status' },
    labelsInclude: [{ key: 'shortcut-row-settings', includes: ['Open Settings'] }],
  },
  {
    name: 'browser-shortcut-editor-default-shortcut',
    script: isMac
      ? 'browser-shortcut-editor-default-shortcut-mac.json'
      : 'browser-shortcut-editor-default-shortcut-other.json',
    requiredKeys: ['shortcuts-editor', 'shortcut-row-settings', 'shortcut-row-shortcuts'],
    labelsInclude: [{ key: 'shortcut-binding-settings', includes: defaultSettingsBinding }],
    labelsEqual: [{ key: 'shortcuts-editor-title', equals: 'Keyboard Shortcuts' }],
  },
  {
    name: 'browser-shortcut-editor-validation',
    script: 'browser-shortcut-editor-validation.json',
    requiredKeys: ['shortcuts-editor', 'shortcuts-editor-status'],
    labelsInclude: [{ key: 'shortcuts-editor-status', includes: ['modifier'] }],
  },
  {
    name: 'browser-shortcut-editor-conflict',
    script: 'browser-shortcut-editor-conflict.json',
    requiredKeys: ['shortcuts-editor', 'shortcuts-editor-status'],
    labelsInclude: [
      { key: 'shortcuts-editor-status', includes: ['already used by Open Settings'] },
    ],
  },
  {
    name: 'browser-shortcut-editor-reset-default',
    script: 'browser-shortcut-editor-reset-default.json',
    requiredKeys: ['shortcuts-editor', 'shortcut-binding-settings', 'shortcuts-editor-status'],
    labelsInclude: [
      { key: 'shortcut-binding-settings', includes: defaultSettingsBinding },
      { key: 'shortcuts-editor-status', includes: ['reset to its default'] },
    ],
  },
  {
    name: 'browser-shortcut-editor-command-palette',
    script: 'browser-shortcut-editor-command-palette.json',
    requiredKeys: ['shortcuts-editor', 'shortcuts-editor-title'],
    absentKeys: ['command-palette'],
    labelsEqual: [{ key: 'shortcuts-editor-title', equals: 'Keyboard Shortcuts' }],
  },
  {
    name: 'browser-shortcut-editor-restart-persistence',
    script: 'browser-shortcut-editor-restart-persistence.json',
    requiredKeys: ['settings-panel', 'settings-shortcuts-open'],
    absentKeys: ['shortcuts-editor'],
    restartScript: 'browser-shortcut-editor-restart-after.json',
    restartAddressValueEquals: '<fixture-root>/isolated-home/Documents',
    restartRequiredKeys: ['settings-panel'],
    restartAbsentKeys: ['shortcuts-editor'],
  },
];

export default shortcutEditorCases;
