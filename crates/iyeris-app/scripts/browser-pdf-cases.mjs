// Failure cases are recorded first in pdf-preview-failure-modes.md.

const pdfFixture = 'pdf-preview';
const staleFixture = 'pdf-preview-stale';
const documents = 'isolated-home/Documents';
const normalSettings = { maxPreviewSizeMB: 50 };
const limitedSettings = { maxPreviewSizeMB: 1 };
const leftWithSamePathInBothPanes = {
  ...normalSettings,
  dualPaneEnabled: true,
  activePane: 'left',
  dualPanePath: documents,
};

export const pdfFailureModes = [
  'Private fixture generation escapes its root, changes host files, or launches a desktop app.',
  'Malformed or encrypted documents render as a blank success or fail without an accessible error.',
  'Byte and page-pixel limits are ignored or allocate an unbounded raster.',
  'Page count, navigation boundaries, or one-based page labels diverge from the document.',
  'CropBox and page rotation do not match raster pixels and extracted text bounds.',
  'Rendered colors, natural dimensions, selectable text, or text placement are wrong.',
  'Fit, zoom steps, 50/300 percent bounds, scroll, or keyboard navigation fail.',
  'Preview and Quick Look share page state or publish stale worker results after switching or closing.',
];

const pageColors = {
  red: [229, 57, 53, 255],
  green: [67, 160, 71, 255],
  blue: [30, 136, 229, 255],
  yellow: [253, 216, 53, 255],
};
const firstPagePixels = {
  aspectRatio: 4 / 3,
  width: 400,
  height: 300,
  colorTolerance: 20,
  dimensionsKey: null,
  requireDimensions: false,
  quadrants: [
    { name: 'page one top-left red', position: [0.25, 0.25], expected: pageColors.red },
    { name: 'page one top-right green', position: [0.75, 0.25], expected: pageColors.green },
    { name: 'page one bottom-left blue', position: [0.25, 0.75], expected: pageColors.blue },
    { name: 'page one bottom-right yellow', position: [0.75, 0.75], expected: pageColors.yellow },
  ],
};
const rotatedPagePixels = {
  aspectRatio: 0.75,
  width: 300,
  height: 400,
  colorTolerance: 20,
  dimensionsKey: null,
  requireDimensions: false,
  quadrants: [
    { name: 'rotated page top-left blue', position: [0.25, 0.25], expected: pageColors.blue },
    { name: 'rotated page top-right red', position: [0.75, 0.25], expected: pageColors.red },
    { name: 'rotated page bottom-left yellow', position: [0.25, 0.75], expected: pageColors.yellow },
    { name: 'rotated page bottom-right green', position: [0.75, 0.75], expected: pageColors.green },
  ],
};

const pdfViewerKeys = (surface) => [
  `${surface}-pdf-viewer`,
  `${surface}-pdf-page`,
  `${surface}-pdf-text`,
  `${surface}-pdf-page-indicator`,
  `${surface}-pdf-previous`,
  `${surface}-pdf-next`,
  `${surface}-pdf-zoom-out`,
  `${surface}-pdf-zoom-in`,
  `${surface}-pdf-fit`,
  `${surface}-pdf-zoom-status`,
  `${surface}-pdf-status`,
  `${surface}-pdf-viewport`,
];
const pdfRoles = (surface) => ({
  [`${surface}-pdf-viewer`]: 'region',
  [`${surface}-pdf-page`]: 'image',
  [`${surface}-pdf-text`]: 'group',
  [`${surface}-pdf-page-indicator`]: 'status',
  [`${surface}-pdf-previous`]: 'button',
  [`${surface}-pdf-next`]: 'button',
  [`${surface}-pdf-zoom-out`]: 'button',
  [`${surface}-pdf-zoom-in`]: 'button',
  [`${surface}-pdf-fit`]: 'button',
  [`${surface}-pdf-zoom-status`]: 'status',
  [`${surface}-pdf-status`]: 'status',
  [`${surface}-pdf-viewport`]: 'region',
  [`${surface}-pdf-text-span-0`]: 'label',
});
const quicklookBaseKeys = [
  'quicklook-overlay',
  'quicklook-dialog',
  'quicklook-title',
  'quicklook-close',
  ...pdfViewerKeys('quicklook'),
];
const previewBaseKeys = [
  'preview-panel',
  'preview-title',
  'preview-close',
  'preview-pdf-open-default',
  ...pdfViewerKeys('preview'),
];

const firstPageTextBounds = {
  left: [0.02, 0.16],
  top: [0.38, 0.57],
  width: [0.18, 0.55],
  height: [0.02, 0.12],
};
const rotatedTextBounds = {
  left: [0.025, 0.16],
  top: [0.015, 0.16],
  width: [0.025, 0.13],
  height: [0.25, 0.58],
};

const previewOpen = (fixture, extra = {}) => ({
  fixtureName: fixture,
  snapshotDirectory: documents,
  settingsBeforeRun: normalSettings,
  requiredKeys: previewBaseKeys,
  roles: pdfRoles('preview'),
  absentKeys: ['quicklook-overlay', 'preview-pdf-loading', 'preview-pdf-error'],
  selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
  ...extra,
});

const quicklookOpen = (fixture, extra = {}) => ({
  fixtureName: fixture,
  snapshotDirectory: documents,
  settingsBeforeRun: normalSettings,
  requiredKeys: quicklookBaseKeys,
  roles: pdfRoles('quicklook'),
  absentKeys: ['preview-panel', 'quicklook-pdf-loading', 'quicklook-pdf-error'],
  selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
  ...extra,
});

const pdfTextGeometry = (surface, relativeBounds, expectedText) => ({
  imageKey: `${surface}-pdf-page`,
  spans: [
    {
      key: `${surface}-pdf-text-span-0`,
      includes: expectedText,
      relativeBounds,
      accessibleRole: 'label',
      renderedRole: 'text',
    },
  ],
});

const pageOneCase = (surface) => {
  const isPreview = surface === 'preview';
  const name = isPreview ? 'browser-pdf-preview-first-page' : 'browser-pdf-quicklook-first-page';
  const script = isPreview
    ? 'browser-pdf-preview-first-page.json'
    : 'browser-pdf-quicklook-first-page.json';
  return {
    name,
    fixtureName: pdfFixture,
    script: `fixture:${script}`,
    settingsBeforeRun: normalSettings,
    captureAtSize: '1280x800',
    snapshotDirectory: documents,
    requiredKeys: [
      ...(isPreview
        ? ['preview-panel', 'preview-title', 'preview-close']
        : quicklookBaseKeys.slice(0, 5)),
      ...pdfViewerKeys(surface),
      `${surface}-pdf-text-span-0`,
    ],
    roles: pdfRoles(surface),
    absentKeys: [
      ...(isPreview ? ['quicklook-overlay'] : ['preview-panel']),
      `${surface}-pdf-loading`,
      `${surface}-pdf-error`,
      `${surface}-pdf-text-truncated`,
    ],
    labelsInclude: [
      { key: `${surface}-pdf-page-indicator`, includes: ['Page 1 of 3'] },
      { key: `${surface}-pdf-status`, includes: ['page 1 of 3', '100%', 'Fit to view'] },
      ...(isPreview ? [{ key: 'preview-pdf-zoom-status', includes: ['Fit'] }] : []),
      { key: `${surface}-pdf-page`, includes: ['400 by 300 points'] },
      { key: `${surface}-pdf-text-span-0`, includes: ['PAGE ONE ANCHOR'] },
    ],
    disabledKeys: [`${surface}-pdf-previous`],
    imagePixels: {
      ...firstPagePixels,
      imageKey: `${surface}-pdf-page`,
      containedByKey: `${surface}-pdf-viewport`,
      ...(!isPreview ? { displayedSize: [400, 300] } : {}),
    },
    pdfTextGeometry: pdfTextGeometry(surface, firstPageTextBounds, 'PAGE ONE ANCHOR'),
    selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
  };
};

const textSelectionCase = (surface) => {
  const baselineScenario = `browser-pdf-${surface}-first-page`;
  return {
    ...pageOneCase(surface),
    name: `browser-pdf-${surface}-text-selection`,
    script: `fixture:browser-pdf-${surface}-text-selection.json`,
    pdfTextSelectionPixelsFrom: {
      scenario: baselineScenario,
      spanKey: `${surface}-pdf-text-span-0`,
      minimumChangedPixels: 8,
    },
  };
};

const rotatedPageCase = (surface) => {
  const isPreview = surface === 'preview';
  return {
    name: isPreview ? 'browser-pdf-preview-rotated-crop' : 'browser-pdf-quicklook-rotated-crop',
    fixtureName: pdfFixture,
    script: `fixture:browser-pdf-${surface}-rotated-crop.json`,
    settingsBeforeRun: normalSettings,
    captureAtSize: '1280x800',
    snapshotDirectory: documents,
    requiredKeys: [
      ...(isPreview ? ['preview-panel'] : quicklookBaseKeys.slice(0, 5)),
      ...pdfViewerKeys(surface),
      `${surface}-pdf-text-span-0`,
    ],
    roles: pdfRoles(surface),
    absentKeys: [
      ...(isPreview ? ['quicklook-overlay'] : ['preview-panel']),
      `${surface}-pdf-loading`,
      `${surface}-pdf-error`,
    ],
    labelsInclude: [
      { key: `${surface}-pdf-page-indicator`, includes: ['Page 2 of 3'] },
      { key: `${surface}-pdf-status`, includes: ['page 2 of 3', '100%', 'Fit to view'] },
      ...(isPreview ? [{ key: 'preview-pdf-zoom-status', includes: ['Fit'] }] : []),
      { key: `${surface}-pdf-page`, includes: ['300 by 400 points'] },
      { key: `${surface}-pdf-text-span-0`, includes: ['CROP ROTATION ANCHOR'] },
    ],
    imagePixels: {
      ...rotatedPagePixels,
      imageKey: `${surface}-pdf-page`,
      containedByKey: `${surface}-pdf-viewport`,
      ...(!isPreview ? { displayedSize: [300, 400] } : {}),
    },
    pdfTextGeometry: pdfTextGeometry(surface, rotatedTextBounds, 'CROP ROTATION ANCHOR'),
    selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
  };
};

const keyboardControlsCase = (surface) => {
  const rotated = rotatedPageCase(surface);
  const expectedZoom = surface === 'preview' ? '75%' : '125%';
  const imagePixels = surface === 'preview'
    ? {
        ...rotatedPagePixels,
        displayedSize: [225, 300],
        quadrants: [
          { name: 'rotated page top-left blue', position: [0.25, 0.12], expected: pageColors.blue },
          { name: 'rotated page top-right red', position: [0.75, 0.12], expected: pageColors.red },
        ],
        clippedBy: { key: 'preview-pdf-viewport', edge: 'bottom', minimum: 100 },
        clippedPixels: [
          {
            name: 'zoomed page bottom-left is clipped by the viewport',
            position: [0.25, 0.46],
            expected: [24, 24, 24, 255],
          },
          {
            name: 'zoomed page bottom-right is clipped by the viewport',
            position: [0.75, 0.46],
            expected: [24, 24, 24, 255],
          },
        ],
      }
    : {
        ...rotatedPagePixels,
        displayedSize: [375, 500],
        containedByKey: 'quicklook-pdf-viewport',
      };
  return {
    ...rotated,
    ...(surface === 'preview'
      ? { settingsBeforeRun: { ...normalSettings, previewPanelPosition: 'bottom' } }
      : {}),
    name: `browser-pdf-${surface}-keyboard-controls`,
    script: `fixture:browser-pdf-${surface}-keyboard-controls.json`,
    labelsInclude: [
      { key: `${surface}-pdf-page-indicator`, includes: ['Page 2 of 3'] },
      { key: `${surface}-pdf-status`, includes: ['page 2 of 3', expectedZoom] },
      { key: `${surface}-pdf-page`, includes: ['300 by 400 points'] },
      { key: `${surface}-pdf-text-span-0`, includes: ['CROP ROTATION ANCHOR'] },
      { key: `${surface}-pdf-zoom-status`, includes: [expectedZoom] },
    ],
    focusedKey: `${surface}-pdf-viewport`,
    imagePixels: { ...imagePixels, imageKey: `${surface}-pdf-page` },
  };
};

export const pdfE2ECases = [
  pageOneCase('preview'),
  pageOneCase('quicklook'),
  textSelectionCase('preview'),
  textSelectionCase('quicklook'),
  keyboardControlsCase('preview'),
  keyboardControlsCase('quicklook'),
  {
    name: 'browser-pdf-preview-right-layout-zoom-scroll',
    ...previewOpen(pdfFixture, {
      script: 'fixture:browser-pdf-preview-right-layout-zoom-scroll.json',
      settingsBeforeRun: { ...normalSettings, previewPanelPosition: 'right' },
      captureAtSize: '1280x800',
      requiredKeys: ['preview-pdf-text-span-0'],
      focusedKey: 'preview-pdf-viewport',
      labelsInclude: [
        { key: 'preview-pdf-page-indicator', includes: ['Page 2 of 3'] },
        { key: 'preview-pdf-status', includes: ['page 2 of 3'] },
        { key: 'preview-pdf-page', includes: ['300 by 400 points'] },
        { key: 'preview-pdf-text-span-0', includes: ['CROP ROTATION ANCHOR'] },
      ],
      scrollOffsetAtLeast: [{ key: 'preview-pdf-viewport', axis: 'horizontal', minimum: 30 }],
      imagePixels: {
        ...rotatedPagePixels,
        displayedSize: [375, 500],
        imageKey: 'preview-pdf-page',
        clippedBy: { key: 'preview-pdf-viewport', edge: 'left', minimum: 20 },
      },
      pdfTextGeometry: pdfTextGeometry('preview', rotatedTextBounds, 'CROP ROTATION ANCHOR'),
      selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
    }),
  },
  {
    name: 'browser-pdf-preview-keyboard-zoom-scroll',
    ...previewOpen(pdfFixture, {
      script: 'fixture:browser-pdf-preview-keyboard-zoom-scroll.json',
      settingsBeforeRun: { ...normalSettings, previewPanelPosition: 'bottom' },
      captureAtSize: '1280x800',
      requiredKeys: ['preview-pdf-text-span-0'],
      focusedKey: 'preview-pdf-viewport',
      labelsInclude: [
        { key: 'preview-pdf-page-indicator', includes: ['Page 2 of 3'] },
        { key: 'preview-pdf-status', includes: ['page 2 of 3', '75%'] },
        { key: 'preview-pdf-zoom-status', includes: ['75%'] },
        { key: 'preview-pdf-page', includes: ['300 by 400 points'] },
        { key: 'preview-pdf-text-span-0', includes: ['CROP ROTATION ANCHOR'] },
      ],
      scrollOffsetAtLeast: [{ key: 'preview-pdf-viewport', axis: 'vertical', minimum: 100 }],
      imagePixels: {
        ...rotatedPagePixels,
        displayedSize: [225, 300],
        quadrants: rotatedPagePixels.quadrants.slice(2),
        imageKey: 'preview-pdf-page',
        clippedBy: { key: 'preview-pdf-viewport', edge: 'top', minimum: 40 },
      },
    }),
  },
  rotatedPageCase('preview'),
  rotatedPageCase('quicklook'),
  {
    name: 'browser-pdf-preview-same-file-selection',
    ...previewOpen(pdfFixture, {
      script: 'fixture:browser-pdf-preview-same-file-selection.json',
      captureAtSize: '1280x800',
      requiredKeys: ['preview-panel', 'preview-pdf-viewer', 'preview-pdf-page', 'preview-pdf-page-indicator'],
      absentKeys: ['preview-pdf-loading', 'preview-pdf-error', 'quicklook-overlay'],
      labelsInclude: [{ key: 'preview-pdf-page-indicator', includes: ['Page 1 of 3'] }],
      imagePixels: {
        ...firstPagePixels,
        imageKey: 'preview-pdf-page',
        containedByKey: 'preview-pdf-viewport',
      },
    }),
  },
  {
    name: 'browser-pdf-preview-navigation-keyboard-boundary',
    ...previewOpen(pdfFixture, {
      script: 'fixture:browser-pdf-preview-navigation-keyboard.json',
      focusedKey: 'preview-pdf-viewport',
      labelsInclude: [
        { key: 'preview-pdf-page-indicator', includes: ['Page 3 of 3'] },
        { key: 'preview-pdf-status', includes: ['page 3 of 3'] },
      ],
      disabledKeys: ['preview-pdf-next'],
      selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
    }),
  },
  {
    name: 'browser-pdf-quicklook-navigation-keyboard-boundary',
    ...quicklookOpen(pdfFixture, {
      script: 'fixture:browser-pdf-quicklook-navigation-keyboard.json',
      focusedKey: 'quicklook-pdf-viewport',
      labelsInclude: [
        { key: 'quicklook-pdf-page-indicator', includes: ['Page 3 of 3'] },
        { key: 'quicklook-pdf-status', includes: ['page 3 of 3'] },
      ],
      disabledKeys: ['quicklook-pdf-next'],
      selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
    }),
  },
  {
    name: 'browser-pdf-preview-zoom-minimum',
    ...previewOpen(pdfFixture, {
      script: 'fixture:browser-pdf-preview-zoom-minimum.json',
      labelsInclude: [{ key: 'preview-pdf-zoom-status', includes: ['50%'] }],
      disabledKeys: ['preview-pdf-zoom-out'],
    }),
  },
  {
    name: 'browser-pdf-quicklook-zoom-minimum',
    ...quicklookOpen(pdfFixture, {
      script: 'fixture:browser-pdf-quicklook-zoom-minimum.json',
      labelsInclude: [{ key: 'quicklook-pdf-zoom-status', includes: ['50%'] }],
      disabledKeys: ['quicklook-pdf-zoom-out'],
    }),
  },
  {
    name: 'browser-pdf-preview-zoom-maximum-scroll',
    ...previewOpen(pdfFixture, {
      script: 'fixture:browser-pdf-preview-zoom-scroll.json',
      captureAtSize: '1280x800',
      labelsInclude: [{ key: 'preview-pdf-zoom-status', includes: ['300%'] }],
      disabledKeys: ['preview-pdf-zoom-in'],
      scrollOffsetAtLeast: [{ key: 'preview-pdf-viewport', axis: 'vertical', minimum: 1 }],
    }),
  },
  {
    name: 'browser-pdf-quicklook-zoom-maximum-scroll',
    ...quicklookOpen(pdfFixture, {
      script: 'fixture:browser-pdf-quicklook-zoom-scroll.json',
      captureAtSize: '1280x800',
      labelsInclude: [{ key: 'quicklook-pdf-zoom-status', includes: ['300%'] }],
      disabledKeys: ['quicklook-pdf-zoom-in'],
      scrollOffsetAtLeast: [{ key: 'quicklook-pdf-viewport', axis: 'vertical', minimum: 1 }],
    }),
  },
  {
    name: 'browser-pdf-preview-fit',
    ...previewOpen(pdfFixture, {
      script: 'fixture:browser-pdf-preview-fit.json',
      labelsInclude: [{ key: 'preview-pdf-zoom-status', includes: ['Fit'] }],
    }),
  },
  {
    name: 'browser-pdf-quicklook-fit',
    ...quicklookOpen(pdfFixture, {
      script: 'fixture:browser-pdf-quicklook-fit.json',
      labelsInclude: [{ key: 'quicklook-pdf-zoom-status', includes: ['Fit'] }],
    }),
  },
  {
    name: 'browser-pdf-preview-malformed',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-preview-malformed.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    requiredKeys: ['preview-panel', 'preview-pdf-viewer', 'preview-pdf-error', 'preview-pdf-status'],
    roles: { 'preview-pdf-error': 'alert', 'preview-pdf-status': 'status' },
    absentKeys: ['preview-pdf-page', 'preview-pdf-loading', 'quicklook-overlay'],
    labelsInclude: [
      { key: 'preview-pdf-status', includes: ['PDF preview failed'] },
      { key: 'preview-pdf-error', includes: ['PDF is invalid or could not be read'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-malformed.pdf'],
  },
  {
    name: 'browser-pdf-preview-locked',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-preview-locked.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    requiredKeys: ['preview-panel', 'preview-pdf-viewer', 'preview-pdf-error', 'preview-pdf-status'],
    statusIncludes: 'Fixture recorded file open request: <fixture-root>/isolated-home/Documents/fixture-locked.pdf; no system action was performed',
    labelsEqual: [{ key: 'preview-pdf-page-indicator', equals: 'No page available' }],
    roles: {
      'preview-pdf-error': 'alert',
      'preview-pdf-viewer': 'region',
      'preview-pdf-status': 'status',
    },
    absentKeys: ['preview-pdf-page', 'quicklook-overlay'],
    labelsInclude: [
      { key: 'preview-pdf-status', includes: ['PDF preview failed'] },
      {
        key: 'preview-pdf-error',
        includes: ['Password-protected PDF previews are not supported'],
      },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-locked.pdf'],
  },
  {
    name: 'browser-pdf-quicklook-malformed',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-quicklook-malformed.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys.slice(0, 5), 'quicklook-pdf-viewer', 'quicklook-pdf-error', 'quicklook-pdf-status'],
    roles: { 'quicklook-pdf-viewer': 'region', 'quicklook-pdf-error': 'alert', 'quicklook-pdf-status': 'status' },
    absentKeys: ['quicklook-pdf-page', 'preview-panel'],
    labelsInclude: [
      { key: 'quicklook-pdf-status', includes: ['PDF preview failed'] },
      { key: 'quicklook-pdf-error', includes: ['PDF is invalid or could not be read'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-malformed.pdf'],
  },
  {
    name: 'browser-pdf-quicklook-locked',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-quicklook-locked.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys.slice(0, 5), 'quicklook-pdf-viewer', 'quicklook-pdf-error', 'quicklook-pdf-status'],
    roles: { 'quicklook-pdf-viewer': 'region', 'quicklook-pdf-error': 'alert', 'quicklook-pdf-status': 'status' },
    labelsEqual: [{ key: 'quicklook-pdf-page-indicator', equals: 'No page available' }],
    absentKeys: ['quicklook-pdf-page', 'quicklook-pdf-loading', 'preview-panel'],
    labelsInclude: [
      { key: 'quicklook-pdf-status', includes: ['PDF preview failed'] },
      { key: 'quicklook-pdf-error', includes: ['Password-protected PDF previews are not supported'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-locked.pdf'],
  },
  {
    name: 'browser-pdf-preview-oversized-bytes',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-preview-oversized-bytes.json',
    settingsBeforeRun: limitedSettings,
    snapshotDirectory: documents,
    requiredKeys: ['preview-panel', 'preview-pdf-viewer', 'preview-pdf-error', 'preview-pdf-status'],
    roles: { 'preview-pdf-viewer': 'region', 'preview-pdf-error': 'alert', 'preview-pdf-status': 'status' },
    absentKeys: ['preview-pdf-page', 'quicklook-overlay'],
    labelsInclude: [
      { key: 'preview-pdf-status', includes: ['PDF preview failed'] },
      { key: 'preview-pdf-error', includes: ['exceeds the 1.0 MiB preview limit'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-oversized-bytes.pdf'],
  },
  {
    name: 'browser-pdf-quicklook-oversized-bytes',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-quicklook-oversized-bytes.json',
    settingsBeforeRun: limitedSettings,
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys.slice(0, 5), 'quicklook-pdf-viewer', 'quicklook-pdf-error', 'quicklook-pdf-status'],
    roles: { 'quicklook-pdf-viewer': 'region', 'quicklook-pdf-error': 'alert', 'quicklook-pdf-status': 'status' },
    absentKeys: ['quicklook-pdf-page', 'preview-panel'],
    labelsInclude: [
      { key: 'quicklook-pdf-status', includes: ['PDF preview failed'] },
      { key: 'quicklook-pdf-error', includes: ['exceeds the 1.0 MiB preview limit'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-oversized-bytes.pdf'],
  },
  {
    name: 'browser-pdf-preview-oversized-dimensions',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-preview-oversized-dimensions.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    requiredKeys: ['preview-panel', 'preview-pdf-viewer', 'preview-pdf-error', 'preview-pdf-status'],
    roles: { 'preview-pdf-viewer': 'region', 'preview-pdf-error': 'alert', 'preview-pdf-status': 'status' },
    absentKeys: ['preview-pdf-page', 'quicklook-overlay'],
    labelsInclude: [
      { key: 'preview-pdf-status', includes: ['PDF preview failed'] },
      { key: 'preview-pdf-error', includes: ['PDF page dimensions exceed the preview limit'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-huge-dimensions.pdf'],
  },
  {
    name: 'browser-pdf-quicklook-oversized-dimensions',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-quicklook-oversized-dimensions.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys.slice(0, 5), 'quicklook-pdf-viewer', 'quicklook-pdf-error', 'quicklook-pdf-status'],
    roles: { 'quicklook-pdf-viewer': 'region', 'quicklook-pdf-error': 'alert', 'quicklook-pdf-status': 'status' },
    absentKeys: ['quicklook-pdf-page', 'preview-panel'],
    labelsInclude: [
      { key: 'quicklook-pdf-status', includes: ['PDF preview failed'] },
      { key: 'quicklook-pdf-error', includes: ['PDF page dimensions exceed the preview limit'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-huge-dimensions.pdf'],
  },
  {
    name: 'browser-pdf-preview-stale-switch',
    fixtureName: staleFixture,
    script: 'fixture:browser-pdf-preview-stale-switch.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    timeoutMs: 30000,
    requiredKeys: ['preview-panel', 'preview-content', 'entry-after-pdf.txt'],
    absentKeys: [
      'preview-pdf-viewer',
      'preview-pdf-page',
      'preview-pdf-loading',
      'preview-pdf-error',
      'quicklook-overlay',
    ],
    labelsInclude: [{ key: 'preview-content', includes: ['AFTER_PDF_TARGET_MARKER'] }],
    labelsExclude: [{ key: 'preview-content', excludes: ['SLOW PDF CANCEL MARKER'] }],
    selectedKeysInElementsExactly: ['entry-after-pdf.txt'],
  },
  {
    name: 'browser-pdf-preview-folder-cancels-slow-render',
    fixtureName: staleFixture,
    script: 'fixture:browser-pdf-preview-folder-cancels-slow-render.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    timeoutMs: 30000,
    requiredKeys: ['preview-panel', 'preview-empty-selection', 'entry-Project'],
    absentKeys: ['preview-pdf-viewer', 'preview-pdf-page', 'preview-pdf-loading'],
    labelsEqual: [{ key: 'preview-empty-selection', equals: 'Select a file to preview.' }],
    selectedKeysInElementsExactly: ['entry-Project'],
  },
  {
    name: 'browser-pdf-preview-multiple-selection-cancels-slow-render',
    fixtureName: staleFixture,
    script: 'fixture:browser-pdf-preview-multiple-selection-cancels-slow-render.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    timeoutMs: 30000,
    requiredKeys: ['preview-panel', 'preview-empty-selection'],
    absentKeys: ['preview-pdf-viewer', 'preview-pdf-page', 'preview-pdf-loading'],
    labelsEqual: [{ key: 'preview-empty-selection', equals: 'Select a file to preview.' }],
    selectedKeysInElementsExactly: ['entry-after-pdf.txt', 'entry-fixture-slow-render.pdf'],
  },
  {
    name: 'browser-pdf-preview-reopens-after-empty-selection',
    fixtureName: staleFixture,
    script: 'fixture:browser-pdf-preview-reopens-after-empty-selection.json',
    settingsBeforeRun: normalSettings,
    captureAtSize: '1280x800',
    snapshotDirectory: documents,
    timeoutMs: 30000,
    requiredKeys: [
      'preview-panel',
      'preview-pdf-page',
      'preview-pdf-page-indicator',
      'preview-pdf-text-span-0',
    ],
    absentKeys: ['preview-empty-selection', 'preview-pdf-loading', 'preview-pdf-error'],
    labelsInclude: [
      { key: 'preview-pdf-page-indicator', includes: ['Page 1 of 3'] },
      { key: 'preview-pdf-page', includes: ['400 by 300 points'] },
      { key: 'preview-pdf-text-span-0', includes: ['PAGE ONE ANCHOR'] },
    ],
    imagePixels: {
      ...firstPagePixels,
      imageKey: 'preview-pdf-page',
      containedByKey: 'preview-pdf-viewport',
    },
    selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
  },
  {
    name: 'browser-pdf-quicklook-stale-dismiss-switch',
    fixtureName: staleFixture,
    script: 'fixture:browser-pdf-quicklook-stale-dismiss-switch.json',
    settingsBeforeRun: normalSettings,
    snapshotDirectory: documents,
    timeoutMs: 30000,
    requiredKeys: ['quicklook-overlay', 'quicklook-text-content'],
    absentKeys: ['quicklook-pdf-viewer', 'quicklook-pdf-page', 'preview-panel'],
    roles: { 'quicklook-text-content': 'label' },
    labelsInclude: [
      { key: 'quicklook-title', includes: ['after-pdf.txt'] },
      { key: 'quicklook-text-content', includes: ['AFTER_PDF_TARGET_MARKER'] },
    ],
    selectedKeysInElementsExactly: ['entry-after-pdf.txt'],
  },
  {
    name: 'browser-pdf-preview-quicklook-independent-state',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-preview-quicklook-independent.json',
    settingsBeforeRun: normalSettings,
    captureAtSize: '1280x800',
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, 'quicklook-pdf-text-span-0'],
    roles: { ...pdfRoles('quicklook'), 'quicklook-dialog': 'dialog' },
    labelsInclude: [
      { key: 'quicklook-pdf-page-indicator', includes: ['Page 2 of 3'] },
      { key: 'quicklook-pdf-text-span-0', includes: ['CROP ROTATION ANCHOR'] },
    ],
    absentKeys: ['preview-panel', 'preview-pdf-viewer'],
    imagePixels: {
      ...rotatedPagePixels,
      imageKey: 'quicklook-pdf-page',
      containedByKey: 'quicklook-pdf-viewport',
      displayedSize: [300, 400],
    },
    pdfTextGeometry: pdfTextGeometry('quicklook', rotatedTextBounds, 'CROP ROTATION ANCHOR'),
    selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
  },
  {
    name: 'browser-pdf-preview-restored-after-quicklook',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-preview-restored-after-quicklook.json',
    settingsBeforeRun: normalSettings,
    captureAtSize: '1280x800',
    snapshotDirectory: documents,
    requiredKeys: [
      'preview-panel',
      'preview-pdf-viewer',
      'preview-pdf-page',
      'preview-pdf-viewport',
      'preview-pdf-page-indicator',
    ],
    absentKeys: ['quicklook-overlay', 'quicklook-dialog', 'quicklook-pdf-viewer'],
    labelsInclude: [{ key: 'preview-pdf-page-indicator', includes: ['Page 1 of 3'] }],
    imagePixels: {
      ...firstPagePixels,
      imageKey: 'preview-pdf-page',
      containedByKey: 'preview-pdf-viewport',
    },
    selectedKeysInElementsExactly: ['entry-fixture-multipage.pdf'],
  },
  {
    name: 'browser-pdf-right-pane-same-path-quicklook',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-right-pane-same-path-quicklook.json',
    settingsBeforeRun: leftWithSamePathInBothPanes,
    captureAtSize: '1280x800',
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, 'quicklook-pdf-text-span-0'],
    roles: { ...pdfRoles('quicklook'), 'quicklook-dialog': 'dialog' },
    absentKeys: ['preview-panel', 'quicklook-pdf-loading', 'quicklook-pdf-error'],
    labelsInclude: [
      { key: 'quicklook-title', includes: ['fixture-multipage.pdf'] },
      { key: 'quicklook-pdf-page-indicator', includes: ['Page 2 of 3'] },
      { key: 'quicklook-pdf-text-span-0', includes: ['CROP ROTATION ANCHOR'] },
    ],
    settingsValues: { activePane: 'right' },
    selectedKeysInElementsExactly: [
      'entry-fixture-multipage.pdf',
      'dual-pane-right-entry-fixture-multipage.pdf',
    ],
    imagePixels: {
      ...rotatedPagePixels,
      imageKey: 'quicklook-pdf-page',
      containedByKey: 'quicklook-pdf-viewport',
      displayedSize: [300, 400],
    },
    pdfTextGeometry: pdfTextGeometry('quicklook', rotatedTextBounds, 'CROP ROTATION ANCHOR'),
  },
  {
    name: 'browser-pdf-right-pane-same-path-preserves-preview',
    fixtureName: pdfFixture,
    script: 'fixture:browser-pdf-right-pane-same-path-preserves-preview.json',
    settingsBeforeRun: leftWithSamePathInBothPanes,
    captureAtSize: '1280x800',
    snapshotDirectory: documents,
    requiredKeys: [
      'preview-panel',
      'preview-pdf-viewer',
      'preview-pdf-page',
      'preview-pdf-page-indicator',
      'dual-pane-left',
      'dual-pane-right',
      'dual-pane-right-entry-fixture-multipage.pdf',
    ],
    absentKeys: ['quicklook-overlay', 'preview-pdf-loading', 'preview-pdf-error'],
    labelsInclude: [{ key: 'preview-pdf-page-indicator', includes: ['Page 1 of 3'] }],
    settingsValues: { activePane: 'right' },
    selectedKeysInElementsExactly: [
      'entry-fixture-multipage.pdf',
      'dual-pane-right-entry-fixture-multipage.pdf',
    ],
    imagePixels: {
      ...firstPagePixels,
      imageKey: 'preview-pdf-page',
      containedByKey: 'preview-pdf-viewport',
    },
  },
];

export default pdfE2ECases;
