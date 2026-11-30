// Failure modes are written before the native icon implementation:
// 1. Font-dependent toolbar symbols stay tiny or platform-specific: assert a 16-point icon box and visible raster ink.
// 2. Enabled, disabled, or selected states lose contrast: include each state and require non-empty icon pixels.
// 3. Vector icons replace labels, focus, or stable toolbar IDs: retain button keys and accessible names.
// 4. Compact Home clips controls: capture at 800x500 and require each icon within its button.

const toolbarButtons = [
  'nav-back',
  'nav-forward',
  'nav-up',
  'address-edit',
  'nav-home',
  'search-open',
  'command-palette-open',
  'show-hidden',
  'view-list',
  'view-grid',
  'view-column',
  'sidebar-toggle',
  'inspector-toggle',
  'file-more-actions',
];

const iconPixelContract = (buttons) => ({
  buttons,
  minimumIconPoints: 16,
  minimumInkPixels: 8,
  minimumChannelDelta: 28,
});

const caseShape = (name, buttons, script) => ({
  name,
  fixtureName: 'home-toolbar-icons',
  script,
  captureAtSize: '800x500',
  requiredKeys: ['browser-shell', 'browser-toolbar', ...buttons],
  requiredElementKeys: buttons.map((key) => `${key}-icon`),
  enabledKeys: ['address-edit', 'search-open', 'sidebar-toggle', 'file-more-actions', 'nav-go'].filter(
    (key) => buttons.includes(key)
  ),
  disabledKeys: [
    'nav-back',
    'nav-forward',
    'nav-up',
    'show-hidden',
    'view-list',
    'view-grid',
    'view-column',
  ].filter((key) => buttons.includes(key)),
  checkedKeys: ['nav-home', 'sidebar-toggle'].filter((key) => buttons.includes(key)),
  labelsEqual: [
    { key: 'nav-home', equals: 'Go to Home' },
    { key: 'search-open', equals: 'Global Search' },
    { key: 'sidebar-toggle', equals: 'Hide sidebar' },
    { key: 'file-more-actions', equals: 'More actions' },
    { key: 'nav-go', equals: 'Open folder path' },
  ].filter((entry) => buttons.includes(entry.key)),
  boundsWithin: [
    { key: 'browser-toolbar', container: 'browser-shell', fullyContained: true },
    ...buttons.map((key) => ({ key, container: 'browser-toolbar', fullyContained: true })),
  ],
  toolbarIconPixels: iconPixelContract(buttons),
});

export default [
  caseShape(
    'browser-toolbar-icons-compact-home',
    toolbarButtons,
    'fixture:home-toolbar-icons.json'
  ),
  caseShape(
    'browser-toolbar-icons-address-submit',
    [...toolbarButtons.filter((key) => key !== 'address-edit'), 'nav-go'],
    'browser-toolbar-address-edit.json'
  ),
];
