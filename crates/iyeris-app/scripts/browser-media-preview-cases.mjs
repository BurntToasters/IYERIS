// Failure modes are listed in media-preview-failure-modes.md before fixture code.

const fixtureName = 'media-preview';
const documents = 'isolated-home/Documents';
const knownVideoSize = { width: 64, height: 36, aspectRatio: 16 / 9, colorTolerance: 35 };
const solidFrame = (surface, color) => ({
  ...knownVideoSize,
  imageKey: `${surface}-video-frame`,
  dimensionsKey: null,
  requireDimensions: false,
  quadrants: [
    { name: 'top-left decoded frame', position: [0.2, 0.2], expected: color },
    { name: 'top-right decoded frame', position: [0.8, 0.2], expected: color },
    { name: 'bottom-left decoded frame', position: [0.2, 0.8], expected: color },
    { name: 'bottom-right decoded frame', position: [0.8, 0.8], expected: color },
  ],
});
const frameColors = {
  red: [253, 0, 0, 255],
  green: [0, 255, 1, 255],
  blue: [0, 0, 254, 255],
};
const videoLabels = (surface) => [
  { key: `${surface}-media-duration`, includes: ['0:04', '64', '36'] },
];
const mediaKeys = (surface, withVideo) => [
  `${surface}-media-status`,
  `${surface}-media-duration`,
  `${surface}-media-play-toggle`,
  `${surface}-media-seek`,
  `${surface}-media-mute-toggle`,
  `${surface}-media-volume`,
  ...(withVideo ? [`${surface}-video-frame`] : []),
];
const mediaRoles = (surface, withVideo) => ({
  [`${surface}-media-status`]: 'status',
  [`${surface}-media-play-toggle`]: 'button',
  [`${surface}-media-seek`]: 'slider',
  [`${surface}-media-mute-toggle`]: 'button',
  [`${surface}-media-volume`]: 'slider',
  ...(withVideo ? { [`${surface}-video-frame`]: 'image' } : {}),
});
const previewBaseKeys = ['preview-panel', 'preview-title', 'preview-close'];
const quicklookBaseKeys = ['quicklook-overlay', 'quicklook-dialog', 'quicklook-title', 'quicklook-close'];
const previewVideo = (extra = {}) => {
  const { labelsInclude = [], ...overrides } = extra;
  return {
    fixtureName,
    script: 'fixture:browser-media-preview-video-default-paused.json',
    snapshotDirectory: documents,
    requiredKeys: [...previewBaseKeys, ...mediaKeys('preview', true)],
    roles: mediaRoles('preview', true),
    absentKeys: ['quicklook-overlay', 'preview-media-error'],
    labelsNonEmpty: ['preview-media-status'],
    labelsInclude: [
      { key: 'preview-title', includes: ['fixture-rgbw-tone.mp4'] },
      ...videoLabels('preview'),
      ...labelsInclude,
    ],
    selectedKeysInElementsExactly: ['entry-fixture-rgbw-tone.mp4'],
    ...overrides,
  };
};
const quicklookVideo = (extra = {}) => {
  const { labelsInclude = [], ...overrides } = extra;
  return {
    fixtureName,
    script: 'fixture:browser-media-quicklook-video-default-paused.json',
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, ...mediaKeys('quicklook', true)],
    roles: { ...mediaRoles('quicklook', true), 'quicklook-dialog': 'dialog' },
    absentKeys: ['preview-panel', 'quicklook-media-error'],
    labelsNonEmpty: ['quicklook-media-status'],
    labelsInclude: [
      { key: 'quicklook-title', includes: ['fixture-rgbw-tone.mp4'] },
      ...videoLabels('quicklook'),
      ...labelsInclude,
    ],
    selectedKeysInElementsExactly: ['entry-fixture-rgbw-tone.mp4'],
    ...overrides,
  };
};
const mediaErrorCase = (surface, fileKind, oversized = false) => {
  const isPreview = surface === 'preview';
  const name = `browser-media-${surface}-${oversized ? 'oversized' : 'malformed'}-${fileKind}`;
  const extension = fileKind === 'video' ? 'mp4' : 'wav';
  const filename = `fixture-${oversized ? 'oversized' : 'malformed'}.${extension}`;
  const prefix = surface;
  const prefixKeys = isPreview ? previewBaseKeys : quicklookBaseKeys;
  return {
    name,
    fixtureName,
    script: `fixture:${name}.json`,
    ...(oversized ? { settingsBeforeRun: { maxPreviewSizeMB: 1 } } : {}),
    snapshotDirectory: documents,
    requiredKeys: [...prefixKeys, `${prefix}-media-status`, `${prefix}-media-error`],
    roles: {
      [`${prefix}-media-status`]: 'status',
      [`${prefix}-media-error`]: 'alert',
      ...(!isPreview ? { 'quicklook-dialog': 'dialog' } : {}),
    },
    absentKeys: [
      ...(isPreview ? ['quicklook-overlay'] : ['preview-panel']),
      `${prefix}-video-frame`,
      `${prefix}-media-seek`,
      `${prefix}-media-play-toggle`,
    ],
    labelsNonEmpty: [`${prefix}-media-status`, `${prefix}-media-error`],
    labelsInclude: [{ key: `${prefix}-media-status`, includes: ['failed'] }],
    selectedKeysInElementsExactly: [`entry-${filename}`],
  };
};

export const mediaPreviewFailureModes = [
  'The local MP4/WAV fixtures change between runs, require an encoder, or cause host playback.',
  'Decoded video frames show a placeholder, wrong dimensions, or colors from a different timestamp.',
  'Default Preview or Quick Look starts media without input, or the autoplay setting has the wrong scope.',
  'Preview audio follows video autoplay even though v3 keeps ordinary Preview audio paused.',
  'Play, pause, seek, mute, or volume inputs fail to update the native media session.',
  'Malformed, unsupported, or over-limit media appears playable or hides its accessible error.',
  'Closing or switching away from a playing file leaves its media controls attached to another selection.',
  'Preview and Quick Look share playback state, or Quick Look changes the Preview behind it.',
  'Fixture generation writes outside its fresh root or requires external audio/video tools.',
  'A missing optional GStreamer decoder leaves a surface loading forever instead of showing a usable error.',
];

const greenPaused = (surface, settingsBeforeRun = {}) =>
  surface === 'preview'
    ? previewVideo({
        name: `browser-media-preview-video-autoplay-paused`,
        script: 'fixture:browser-media-preview-video-setting-autoplay.json',
        settingsValues: { autoPlayVideos: true },
        settingsBeforeRun,
        uncheckedKeys: ['preview-media-play-toggle'],
        labelsInclude: [
          ...videoLabels('preview'),
          { key: 'preview-media-status', includes: ['Paused video'] },
          { key: 'preview-media-duration', includes: ['0:01'] },
          { key: 'preview-media-play-toggle', includes: ['Play'] },
        ],
        captureAtSize: '1280x800',
        imagePixels: solidFrame('preview', frameColors.green),
      })
    : quicklookVideo({
        name: 'browser-media-quicklook-video-autoplay-paused',
        script: 'fixture:browser-media-quicklook-video-autoplay-paused.json',
        settingsBeforeRun,
        uncheckedKeys: ['quicklook-media-play-toggle'],
        labelsInclude: [
          ...videoLabels('quicklook'),
          { key: 'quicklook-media-status', includes: ['Paused video'] },
          { key: 'quicklook-media-duration', includes: ['0:01'] },
          { key: 'quicklook-media-play-toggle', includes: ['Play'] },
        ],
        captureAtSize: '1280x800',
        imagePixels: solidFrame('quicklook', frameColors.green),
      });

const mediaPreviewCases = [
  {
    name: 'browser-media-autoplay-default-off',
    fixtureName,
    script: 'fixture:browser-media-autoplay-default-off.json',
    requiredKeys: ['settings-panel', 'settings-auto-play-videos-toggle'],
    uncheckedKeys: ['settings-auto-play-videos-toggle'],
    snapshotDirectory: documents,
  },
  previewVideo({
    name: 'browser-media-preview-video-default-paused',
    uncheckedKeys: ['preview-media-play-toggle'],
    labelsInclude: [
      ...videoLabels('preview'),
      { key: 'preview-media-status', includes: ['Paused video'] },
      { key: 'preview-media-duration', includes: ['0:00'] },
      { key: 'preview-media-play-toggle', includes: ['Play'] },
    ],
    captureAtSize: '1280x800',
    imagePixels: solidFrame('preview', frameColors.red),
  }),
  greenPaused('preview'),
  previewVideo({
    name: 'browser-media-preview-video-manual-play-pause',
    script: 'fixture:browser-media-preview-video-manual-play-pause.json',
    uncheckedKeys: ['preview-media-play-toggle'],
    labelsInclude: [
      ...videoLabels('preview'),
      { key: 'preview-media-status', includes: ['Paused video'] },
      { key: 'preview-media-duration', includes: ['0:01'] },
      { key: 'preview-media-play-toggle', includes: ['Play'] },
    ],
    captureAtSize: '1280x800',
    imagePixels: solidFrame('preview', frameColors.green),
  }),
  previewVideo({
    name: 'browser-media-preview-video-seek-controls',
    script: 'fixture:browser-media-preview-video-seek-controls.json',
    uncheckedKeys: ['preview-media-play-toggle'],
    labelsInclude: [
      ...videoLabels('preview'),
      { key: 'preview-media-status', includes: ['Paused video'] },
      { key: 'preview-media-mute-toggle', includes: ['Unmute'] },
    ],
    checkedKeys: ['preview-media-mute-toggle'],
    valuesEqual: [
      { key: 'preview-media-seek', equals: '0:02 of 0:04' },
      { key: 'preview-media-volume', equals: '95%' },
    ],
    captureAtSize: '1280x800',
    imagePixels: solidFrame('preview', frameColors.blue),
  }),
  {
    name: 'browser-media-preview-audio-autoplay-paused',
    fixtureName,
    script: 'fixture:browser-media-preview-audio-autoplay-paused.json',
    settingsBeforeRun: { autoPlayVideos: true },
    snapshotDirectory: documents,
    requiredKeys: [...previewBaseKeys, ...mediaKeys('preview', false)],
    roles: mediaRoles('preview', false),
    absentKeys: ['quicklook-overlay', 'preview-video-frame', 'preview-media-error'],
    uncheckedKeys: ['preview-media-play-toggle'],
    labelsNonEmpty: ['preview-media-status'],
    labelsInclude: [
      { key: 'preview-media-duration', includes: ['0:00 / 0:08'] },
      { key: 'preview-media-status', includes: ['Paused audio'] },
      { key: 'preview-media-play-toggle', includes: ['Play'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-tone.wav'],
  },
  {
    name: 'browser-media-preview-audio-playback',
    fixtureName,
    script: 'fixture:browser-media-preview-audio-playback.json',
    snapshotDirectory: documents,
    requiredKeys: [...previewBaseKeys, ...mediaKeys('preview', false)],
    roles: mediaRoles('preview', false),
    absentKeys: ['quicklook-overlay', 'preview-video-frame', 'preview-media-error'],
    checkedKeys: ['preview-media-play-toggle'],
    labelsNonEmpty: ['preview-media-status'],
    labelsInclude: [
      { key: 'preview-media-duration', includes: ['0:08'] },
      { key: 'preview-media-status', includes: ['Playing audio'] },
      { key: 'preview-media-play-toggle', includes: ['Pause'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-tone.wav'],
  },
  {
    name: 'browser-media-preview-audio-controls',
    fixtureName,
    script: 'fixture:browser-media-preview-audio-controls.json',
    snapshotDirectory: documents,
    requiredKeys: [...previewBaseKeys, ...mediaKeys('preview', false)],
    roles: mediaRoles('preview', false),
    absentKeys: ['quicklook-overlay', 'preview-video-frame', 'preview-media-error'],
    uncheckedKeys: ['preview-media-play-toggle'],
    labelsNonEmpty: ['preview-media-status'],
    labelsInclude: [
      { key: 'preview-media-mute-toggle', includes: ['Unmute'] },
      { key: 'preview-media-duration', includes: ['0:04 / 0:08'] },
      { key: 'preview-media-status', includes: ['Paused audio'] },
    ],
    checkedKeys: ['preview-media-mute-toggle'],
    valuesEqual: [
      { key: 'preview-media-seek', equals: '0:04 of 0:08' },
      { key: 'preview-media-volume', equals: '95%' },
    ],
    focusedKey: 'preview-media-volume',
    selectedKeysInElementsExactly: ['entry-fixture-tone.wav'],
  },
  quicklookVideo({
    name: 'browser-media-quicklook-video-default-paused',
    uncheckedKeys: ['quicklook-media-play-toggle'],
    labelsInclude: [
      { key: 'quicklook-media-status', includes: ['Paused video'] },
      { key: 'quicklook-media-play-toggle', includes: ['Play'] },
    ],
    captureAtSize: '1280x800',
    imagePixels: solidFrame('quicklook', frameColors.red),
  }),
  greenPaused('quicklook', { autoPlayVideos: true }),
  quicklookVideo({
    name: 'browser-media-quicklook-video-controls',
    script: 'fixture:browser-media-quicklook-video-controls.json',
    uncheckedKeys: ['quicklook-media-play-toggle'],
    labelsInclude: [
      ...videoLabels('quicklook'),
      { key: 'quicklook-media-status', includes: ['Paused video'] },
      { key: 'quicklook-media-mute-toggle', includes: ['Unmute'] },
    ],
    checkedKeys: ['quicklook-media-mute-toggle'],
    valuesEqual: [
      { key: 'quicklook-media-seek', equals: '0:02 of 0:04' },
      { key: 'quicklook-media-volume', equals: '95%' },
    ],
    captureAtSize: '1280x800',
    imagePixels: solidFrame('quicklook', frameColors.blue),
  }),
  {
    name: 'browser-media-quicklook-audio-default-paused',
    fixtureName,
    script: 'fixture:browser-media-quicklook-audio-default-paused.json',
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, ...mediaKeys('quicklook', false)],
    roles: { ...mediaRoles('quicklook', false), 'quicklook-dialog': 'dialog' },
    absentKeys: ['preview-panel', 'quicklook-video-frame', 'quicklook-media-error'],
    uncheckedKeys: ['quicklook-media-play-toggle'],
    labelsNonEmpty: ['quicklook-media-status'],
    labelsInclude: [
      { key: 'quicklook-media-duration', includes: ['0:00 / 0:08'] },
      { key: 'quicklook-media-status', includes: ['Paused audio'] },
      { key: 'quicklook-media-play-toggle', includes: ['Play'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-tone.wav'],
  },
  {
    name: 'browser-media-quicklook-audio-autoplay-paused',
    fixtureName,
    script: 'fixture:browser-media-quicklook-audio-autoplay-paused.json',
    settingsBeforeRun: { autoPlayVideos: true },
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, ...mediaKeys('quicklook', false)],
    roles: { ...mediaRoles('quicklook', false), 'quicklook-dialog': 'dialog' },
    absentKeys: ['preview-panel', 'quicklook-video-frame', 'quicklook-media-error'],
    uncheckedKeys: ['quicklook-media-play-toggle'],
    labelsNonEmpty: ['quicklook-media-status'],
    labelsInclude: [
      { key: 'quicklook-media-status', includes: ['Paused audio'] },
      { key: 'quicklook-media-play-toggle', includes: ['Play'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-tone.wav'],
  },
  {
    name: 'browser-media-quicklook-audio-playback',
    fixtureName,
    script: 'fixture:browser-media-quicklook-audio-playback.json',
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, ...mediaKeys('quicklook', false)],
    roles: { ...mediaRoles('quicklook', false), 'quicklook-dialog': 'dialog' },
    absentKeys: ['preview-panel', 'quicklook-video-frame', 'quicklook-media-error'],
    checkedKeys: ['quicklook-media-play-toggle'],
    labelsNonEmpty: ['quicklook-media-status'],
    labelsInclude: [
      { key: 'quicklook-media-duration', includes: ['0:08'] },
      { key: 'quicklook-media-status', includes: ['Playing audio'] },
      { key: 'quicklook-media-play-toggle', includes: ['Pause'] },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-tone.wav'],
  },
  {
    name: 'browser-media-quicklook-audio-controls',
    fixtureName,
    script: 'fixture:browser-media-quicklook-audio-controls.json',
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, ...mediaKeys('quicklook', false)],
    roles: { ...mediaRoles('quicklook', false), 'quicklook-dialog': 'dialog' },
    absentKeys: ['preview-panel', 'quicklook-video-frame', 'quicklook-media-error'],
    uncheckedKeys: ['quicklook-media-play-toggle'],
    labelsInclude: [
      { key: 'quicklook-media-mute-toggle', includes: ['Unmute'] },
      { key: 'quicklook-media-duration', includes: ['0:04 / 0:08'] },
      { key: 'quicklook-media-status', includes: ['Paused audio'] },
    ],
    checkedKeys: ['quicklook-media-mute-toggle'],
    valuesEqual: [
      { key: 'quicklook-media-seek', equals: '0:04 of 0:08' },
      { key: 'quicklook-media-volume', equals: '95%' },
    ],
    selectedKeysInElementsExactly: ['entry-fixture-tone.wav'],
  },
  {
    name: 'browser-media-preview-video-switch-clears-session',
    fixtureName,
    script: 'fixture:browser-media-preview-video-stale-switch.json',
    snapshotDirectory: documents,
    requiredKeys: ['preview-panel', 'preview-content'],
    absentKeys: ['quicklook-overlay', 'preview-media-status', 'preview-video-frame'],
    labelsInclude: [{ key: 'preview-content', includes: ['AFTER_MEDIA_TARGET_MARKER'] }],
    selectedKeysInElementsExactly: ['entry-after-media.txt'],
  },
  {
    name: 'browser-media-quicklook-close-switch-clears-session',
    fixtureName,
    script: 'fixture:browser-media-quicklook-close-switch.json',
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, 'quicklook-text-content'],
    roles: { 'quicklook-dialog': 'dialog', 'quicklook-text-content': 'label' },
    absentKeys: ['preview-panel', 'quicklook-media-status', 'quicklook-video-frame'],
    labelsInclude: [{ key: 'quicklook-text-content', includes: ['AFTER_MEDIA_TARGET_MARKER'] }],
    selectedKeysInElementsExactly: ['entry-after-media.txt'],
  },
  previewVideo({
    name: 'browser-media-preview-quicklook-state-isolation',
    script: 'fixture:browser-media-preview-quicklook-isolation.json',
    absentKeys: ['quicklook-overlay'],
    uncheckedKeys: ['preview-media-play-toggle'],
    captureAtSize: '1280x800',
    imagePixels: solidFrame('preview', frameColors.red),
  }),
  ...[
    mediaErrorCase('preview', 'video'),
    mediaErrorCase('quicklook', 'video'),
    mediaErrorCase('preview', 'audio'),
    mediaErrorCase('quicklook', 'audio'),
    mediaErrorCase('preview', 'video', true),
    mediaErrorCase('quicklook', 'video', true),
    mediaErrorCase('preview', 'audio', true),
    mediaErrorCase('quicklook', 'audio', true),
  ],
  {
    name: 'browser-media-preview-unsupported',
    fixtureName,
    script: 'fixture:browser-media-preview-unsupported.json',
    snapshotDirectory: documents,
    requiredKeys: ['preview-panel', 'preview-unsupported'],
    absentKeys: ['quicklook-overlay', 'preview-media-status', 'preview-video-frame'],
    labelsInclude: [{ key: 'preview-unsupported', includes: ['.bin'] }],
    selectedKeysInElementsExactly: ['entry-fixture-unsupported.bin'],
  },
  {
    name: 'browser-media-quicklook-unsupported',
    fixtureName,
    script: 'fixture:browser-media-quicklook-unsupported.json',
    snapshotDirectory: documents,
    requiredKeys: [...quicklookBaseKeys, 'quicklook-unsupported'],
    roles: { 'quicklook-dialog': 'dialog', 'quicklook-unsupported': 'status' },
    absentKeys: ['preview-panel', 'quicklook-media-status', 'quicklook-video-frame'],
    labelsInclude: [{ key: 'quicklook-unsupported', includes: ['does not support'] }],
    selectedKeysInElementsExactly: ['entry-fixture-unsupported.bin'],
  },
];

export default mediaPreviewCases;
