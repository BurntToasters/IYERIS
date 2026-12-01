// Tree spacing failure modes recorded before the sidebar tree change.
// Mirrors crates/iyeris-app/scripts/tree-spacing-failure-modes.md in order.
export const treeSpacingFailureModes = [
  'The default (false) indentation at depth 1 or 2 changes from `depth * 12 + 2`, so existing sidebar positions move.',
  'The default applies the v3 values (`depth * 8`, capped at 72) instead of the v4 values.',
  'Turning the setting off after it was on leaves the child-group indentation behind.',
  'Legacy is ignored, so depth 1 keeps the default offset.',
  'Legacy applies the row step but not the child-group wrapper, so depth 2 sits 17 px too far left.',
  'The child-group rule is missing, so the 1 px left line disappears.',
  'The legacy 110 px cap is missing, so deep levels overshoot.',
  'Loading or error lines under a folder no longer align with the row content (`indent + 28`).',
  'Toggling the legacy setting changes positions but does not call `persist_settings`, so the tree reverts after restart.',
  'Saving the setting drops unrelated settings such as theme or bookmarks.',
];

const documentsNav = 'sidebar-tree-location-userhome/9:Documents';
const projectNav = 'sidebar-tree-location-userhome/9:Documents/7:Project';
const rootToggle = 'sidebar-expand-location-userhome';
const documentsToggle = 'sidebar-expand-location-userhome/9:Documents';
const projectToggle = 'sidebar-expand-location-userhome/9:Documents/7:Project';
const expandedKeys = [rootToggle, documentsToggle, documentsNav, projectNav];

const treeSpacingCases = [
  {
    name: 'browser-tree-spacing-default-depth1',
    script: 'browser-tree-spacing-expand.json',
    requiredKeys: expandedKeys,
    layoutPlacement: {
      firstKey: documentsNav,
      secondKey: rootToggle,
      edge: 'right',
      maximumGap: 14.5,
      minimumOverlapFraction: 0,
    },
  },
  {
    name: 'browser-tree-spacing-default-depth2',
    script: 'browser-tree-spacing-expand.json',
    requiredKeys: expandedKeys,
    layoutPlacement: {
      firstKey: projectNav,
      secondKey: documentsToggle,
      edge: 'right',
      maximumGap: 14.5,
      minimumOverlapFraction: 0,
    },
  },
  {
    name: 'browser-tree-spacing-legacy-depth1',
    script: 'browser-tree-spacing-expand.json',
    settingsBeforeRun: { useLegacyTreeSpacing: true },
    requiredKeys: expandedKeys,
    settingsValues: { useLegacyTreeSpacing: true },
    layoutPlacement: {
      firstKey: documentsToggle,
      secondKey: rootToggle,
      edge: 'right',
      maximumGap: 10.5,
      minimumOverlapFraction: 0,
    },
  },
  {
    name: 'browser-tree-spacing-legacy-depth2',
    script: 'browser-tree-spacing-expand.json',
    settingsBeforeRun: { useLegacyTreeSpacing: true },
    requiredKeys: [...expandedKeys, projectToggle],
    settingsValues: { useLegacyTreeSpacing: true },
    layoutPlacement: {
      firstKey: projectToggle,
      secondKey: documentsToggle,
      edge: 'right',
      maximumGap: 10.5,
      minimumOverlapFraction: 0,
    },
  },
  {
    name: 'browser-tree-spacing-persist-restart',
    script: 'browser-tree-spacing-settings-legacy.json',
    restartScript: 'browser-tree-spacing-restart.json',
    windowSize: '1200x1600',
    settingsValues: { useLegacyTreeSpacing: true },
    restartRequiredKeys: [rootToggle, documentsNav],
    restartSettingsValues: { useLegacyTreeSpacing: true },
    restartLayoutPlacement: {
      firstKey: documentsToggle,
      secondKey: rootToggle,
      edge: 'right',
      maximumGap: 10.5,
      minimumOverlapFraction: 0,
    },
  },
];

export default treeSpacingCases;
