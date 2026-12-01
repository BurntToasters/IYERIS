import { Buffer } from 'node:buffer';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';
import { createKnownPreviewPng, createOversizedPreviewPng } from './preview-fixture-images.mjs';
import {
  ARCHIVE_PREVIEW_BASIC_ENTRIES,
  ARCHIVE_PREVIEW_COMPOUND_ENTRIES,
  ARCHIVE_PREVIEW_SECOND_ENTRIES,
  ARCHIVE_PREVIEW_WATCH_BEFORE,
  archivePreviewManyEntries,
  createStoredZip,
  createTarGzip,
} from './archive-preview-fixtures.mjs';
import { fileDropPaths, fileDropScript, FILE_DROP_BYTES } from './file-drop-fixtures.mjs';

import {
  createPdfFixtureFiles,
  writePdfPreviewFixtureScripts,
} from './pdf-preview-fixtures.mjs';
import { createMediaPreviewFixtureFiles } from './media-preview-fixtures.mjs';

const suppliedRoot = process.argv[2];
const fixtureName = process.argv[3] ?? '';
const primaryModifierScriptTemplates = [
  'browser-preview-follow-selection-list.json',
  'browser-preview-follow-selection-keyboard.json',
  'browser-preview-follow-selection-grid.json',
  'browser-preview-follow-selection-right-pane.json',
  'browser-preview-follow-selection-column.json',
  'browser-preview-follow-selection-folder.json',
  'browser-preview-follow-selection-multiple.json',
  'browser-preview-toggle-empty.json',
];
const primaryModifierFixture =
  fixtureName.startsWith('preview-follow-selection') || fixtureName === 'preview-toggle-empty';
const fixturePlatformOverride =
  primaryModifierFixture
    ? process.env.IYERIS_FIXTURE_PLATFORM_OVERRIDE
    : undefined;
if (
  fixturePlatformOverride !== undefined &&
  !['darwin', 'win32', 'linux'].includes(fixturePlatformOverride)
) {
  throw new Error('IYERIS_FIXTURE_PLATFORM_OVERRIDE must be darwin, win32, or linux');
}
const inboundClipboardPayloadArgument = process.argv[4];
let inboundClipboardPayload = null;
if (inboundClipboardPayloadArgument !== undefined) {
  try {
    inboundClipboardPayload = JSON.parse(inboundClipboardPayloadArgument);
  } catch (error) {
    throw new Error(`Inbound clipboard fixture payload is invalid JSON: ${error.message}`);
  }
}
const hasHomeSeed =
  fixtureName.startsWith('home-') ||
  fixtureName.startsWith('sidebar-quick-access-') ||
  fixtureName.startsWith('shell-home-') ||
  fixtureName === 'shell-chrome-home';
const shortcutOverrides = {
  'shortcuts-search-override': { search: ['Ctrl', 'J'] },
  'shortcuts-settings-override': { settings: ['Ctrl', 'G'] },
  'shortcuts-navigation-override': {
    'go-back': ['Ctrl', 'B'],
    'new-folder': ['Ctrl', 'Shift', 'N'],
  },
  'shortcuts-invalid-duplicate': {
    settings: ['Ctrl', 'K'],
    search: ['Ctrl', 'K'],
    'new-folder': ['NotAKey', 'F'],
  },
  'shortcuts-text-edit-precedence': {
    'focus-address-bar': ['Ctrl', 'L'],
    'select-all': process.platform === 'darwin' ? ['Meta', 'A'] : ['Ctrl', 'A'],
  },
};
if (!suppliedRoot) {
  throw new Error('The harness must supply a freshly allocated fixture directory');
}
const fixtureRoot = path.resolve(suppliedRoot);
const gitStatusFixture = fixtureName.startsWith('git-status');
const inboundClipboardFixture = fixtureName.startsWith('inbound-clipboard-');
const inboundClipboardWithoutPayloadFixture =
  fixtureName === 'inbound-clipboard-fixture-no-payload';
const unixGitSpecialNames = process.platform !== 'win32';
const fixtureStat = fs.lstatSync(fixtureRoot);
if (!fixtureStat.isDirectory() || fixtureStat.isSymbolicLink()) {
  throw new Error('Fixture root must be a real directory allocated by the harness');
}
if (fs.readdirSync(fixtureRoot).length !== 0) {
  throw new Error('Fixture root must be fresh and empty');
}

if (
  fixtureName === 'shortcuts-navigation-defaults' ||
  fixtureName === 'shortcuts-hidden-folder-undo-redo' ||
  fixtureName === 'shortcuts-properties-preview'
) {
  const isMac = process.platform === 'darwin';
  const key = (name, modifiers = {}) => ({ t: 0, type: 'key', name, ...modifiers });
  const events =
    fixtureName === 'shortcuts-navigation-defaults'
      ? [
          { t: 0.8, type: 'tap', key: 'sidebar-quick-access-downloads' },
          ...(isMac
            ? [
                key('Left', { t: 1.4, alt: true }),
                { t: 2.0, type: 'tap', key: 'sidebar-quick-access-downloads' },
                key('[', { t: 2.6, cmd: true }),
                key(']', { t: 3.2, cmd: true }),
                key('Up', { t: 3.8, cmd: true }),
                key('h', { t: 4.4, cmd: true, shift: true }),
              ]
            : [
                key('Left', { t: 1.4, alt: true }),
                { t: 2.0, type: 'tap', key: 'sidebar-quick-access-downloads' },
                key('Left', { t: 2.6, alt: true }),
                key('Right', { t: 3.2, alt: true }),
                key('Up', { t: 3.8, alt: true }),
                key('Home', { t: 4.4, alt: true }),
              ]),
          { t: 6.0, type: 'mark', name: 'done' },
        ]
      : fixtureName === 'shortcuts-hidden-folder-undo-redo'
        ? [
            key(isMac ? '.' : 'h', { t: 0.8, cmd: true }),
            key('n', { t: 1.5, cmd: true, shift: true }),
            { t: 1.9, type: 'type', text: 'KeyboardFolder', every: 0.02 },
            key('Enter', { t: 2.7 }),
            { t: 4.1, type: 'tap', key: 'entry-KeyboardFolder' },
            key('z', { t: 4.4, cmd: true }),
            key(isMac ? 'z' : 'y', { t: 6.4, cmd: true, shift: isMac }),
            { t: 8.5, type: 'mark', name: 'done' },
          ]
        : [
            { t: 0.8, type: 'tap', key: 'entry-readme.txt' },
            ...(isMac ? [key('i', { t: 1.2, cmd: true })] : [key('Enter', { t: 1.2, alt: true })]),
            { t: 3.0, type: 'tap', key: 'property-close' },
            ...(isMac
              ? [key('p', { t: 4.0, cmd: true, shift: true })]
              : [key('p', { t: 4.0, alt: true })]),
            { t: 7.0, type: 'mark', name: 'done' },
          ];
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  const scriptName = `${fixtureName}.json`;
  fs.writeFileSync(
    path.join(scriptDirectory, scriptName),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
}

if (fixtureName.startsWith('home-')) {
  const events =
    fixtureName === 'home-command-palette'
      ? [
          { t: 0.8, type: 'tap', key: 'command-palette-open' },
          { t: 3.0, type: 'mark', name: 'done' },
        ]
      : fixtureName === 'home-actions-overflow'
        ? [
            { t: 0.8, type: 'tap', key: 'file-more-actions' },
            { t: 3.0, type: 'mark', name: 'done' },
          ]
        : fixtureName === 'home-navigation-history'
          ? [
              { t: 0.8, type: 'tap', key: 'home-quick-access-downloads' },
              { t: 2.4, type: 'tap', key: 'nav-back' },
              { t: 3.8, type: 'tap', key: 'nav-forward' },
              { t: 5.5, type: 'mark', name: 'done' },
            ]
          : fixtureName === 'home-recent-navigation'
            ? [
                { t: 0.8, type: 'tap', key: 'home-recent-0' },
                { t: 3.5, type: 'mark', name: 'done' },
              ]
            : fixtureName === 'home-stale-dashboard-result'
              ? [
                  { t: 0.2, type: 'tap', key: 'location-userhome' },
                  { t: 1.6, type: 'mark', name: 'done' },
                ]
              : fixtureName === 'home-stale-route-result'
                ? [
                    { t: 0.8, type: 'tap', key: 'home-quick-access-documents' },
                    { t: 1.6, type: 'tap', key: 'entry-HomeSlow' },
                    { t: 1.7, type: 'tap', key: 'location-home' },
                    { t: 6.0, type: 'mark', name: 'done' },
                  ]
                : fixtureName === 'home-settings-persistence'
                  ? [
                      { t: 0.8, type: 'tap', key: 'home-customize-open' },
                      { t: 1.3, type: 'tap', key: 'home-setting-show-bookmarks' },
                      { t: 1.8, type: 'tap', key: 'home-setting-item-documents' },
                      { t: 2.3, type: 'tap', key: 'home-setting-item-down-downloads' },
                      { t: 2.8, type: 'tap', key: 'home-section-down-quick-access' },
                      { t: 3.6, type: 'tap', key: 'home-customize-save' },
                      { t: 4.4, type: 'tap', key: 'home-recent-pin-0' },
                      { t: 6.0, type: 'mark', name: 'done' },
                    ]
                  : fixtureName === 'home-restart'
                    ? [{ t: 2.0, type: 'mark', name: 'done' }]
                    : [{ t: 1.4, type: 'mark', name: 'done' }];
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, `${fixtureName}.json`),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
  if (fixtureName === 'home-settings-persistence') {
    fs.writeFileSync(
      path.join(scriptDirectory, 'home-restart.json'),
      `${JSON.stringify({ events: [{ t: 2.0, type: 'mark', name: 'done' }] }, null, 2)}\n`,
      { flag: 'wx' }
    );
  }
}

if (
  fixtureName.startsWith('command-palette-') ||
  fixtureName === 'shortcuts-new-file' ||
  fixtureName === 'shortcuts-new-file-conflict' ||
  fixtureName === 'shortcuts-restore-closed-tab' ||
  fixtureName === 'shortcuts-restore-closed-tab-bound'
) {
  const isMac = process.platform === 'darwin';
  const primary = isMac ? { cmd: true } : { ctrl: true };
  const key = (name, t, modifiers = {}) => ({ t, type: 'key', name, ...modifiers });
  let events;
  if (fixtureName.startsWith('command-palette-')) {
    const buttonOpened = fixtureName === 'command-palette-button';
    const query =
      fixtureName === 'command-palette-focused-enter'
        ? 'New File'
        : fixtureName === 'command-palette-empty'
          ? 'no-such-command'
          : fixtureName === 'command-palette-actions' ||
              fixtureName === 'command-palette-navigation' ||
              fixtureName === 'command-palette-navigation-scrolled' ||
              fixtureName === 'command-palette-roving-navigation'
            ? ''
            : 'Search';
    events = [
      ...(buttonOpened
        ? [{ t: 0.8, type: 'tap', key: 'command-palette-open' }]
        : [key('k', 0.8, primary)]),
      ...(query ? [{ t: 1.2, type: 'type', text: query, every: 0.02 }] : []),
      ...(fixtureName === 'command-palette-enter'
        ? [key('Enter', 2.2)]
        : fixtureName === 'command-palette-escape'
          ? [key('Escape', 2.2)]
          : fixtureName === 'command-palette-navigation'
            ? [key('Down', 1.6)]
            : fixtureName === 'command-palette-navigation-scrolled'
              ? Array.from({ length: 22 }, (_, index) => key('Down', 1.3 + index * 0.08))
              : fixtureName === 'command-palette-roving-navigation'
                ? [
                    key('Down', 1.4),
                    key('Down', 1.6),
                    key('Tab', 2.0, { shift: true }),
                    key('Tab', 2.4),
                    key('Tab', 2.8),
                  ]
                : fixtureName === 'command-palette-tab-trap'
                  ? [
                      key('Tab', 2.0),
                      key('Tab', 2.4),
                      key('Tab', 2.8),
                      key('Tab', 3.2, { shift: true }),
                    ]
                  : fixtureName === 'command-palette-focused-enter'
                    ? [key('Tab', 2.0), key('Enter', 2.4)]
                    : fixtureName === 'command-palette-empty'
                      ? [key('Down', 2.0), key('Up', 2.4), key('Enter', 2.8)]
                      : []),
      { t: 4.0, type: 'mark', name: 'done' },
    ];
  } else if (
    fixtureName === 'shortcuts-new-file' ||
    fixtureName === 'shortcuts-new-file-conflict'
  ) {
    const newFileName =
      fixtureName === 'shortcuts-new-file-conflict' ? 'readme' : 'keyboard-created';
    events = [
      key('m', 0.8, { ...primary, shift: true }),
      { t: 1.4, type: 'type', text: newFileName, every: 0.02 },
      key('Enter', 2.2),
      { t: 5.0, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'shortcuts-restore-closed-tab-bound') {
    events = [];
    for (let index = 0; index < 11; index += 1) {
      const t = 0.8 + index * 0.55;
      events.push(key('t', t, primary), key('w', t + 0.25, primary));
    }
    for (let index = 0; index < 11; index += 1) {
      events.push(key('t', 7.4 + index * 0.65, { ...primary, shift: true }));
    }
    events.push({ t: 15.0, type: 'mark', name: 'done' });
  } else {
    events = [
      key('t', 0.8, primary),
      { t: 2.0, type: 'tap', key: 'sidebar-quick-access-downloads' },
      { t: 4.0, type: 'tap', key: 'entry-download.txt' },
      key('w', 4.8, primary),
      key('t', 6.2, { ...primary, shift: true }),
      { t: 9.0, type: 'mark', name: 'done' },
    ];
  }
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, `${fixtureName}.json`),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
}

if (fixtureName.startsWith('desktop-menu-active-pane-')) {
  const isMac = process.platform === 'darwin';
  const primary = isMac ? { cmd: true } : { ctrl: true };
  const key = (name, t, modifiers = {}) => ({ t, type: 'key', name, ...modifiers });
  const tap = (item, t) => ({ t, type: 'tap', key: item });
  let events;
  if (fixtureName.endsWith('-keyboard-folder')) {
    events = [
      tap('entry-left-owner.txt', 0.9),
      tap('dual-pane-right-entry-right-owner.txt', 1.2),
      key('n', 1.6, { ...primary, shift: true }),
      key('Escape', 3.4),
      { t: 5.0, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName.endsWith('-palette-file')) {
    events = [
      tap('entry-left-owner.txt', 0.9),
      tap('dual-pane-right-entry-right-owner.txt', 1.2),
      key('k', 1.6, primary),
      { t: 1.9, type: 'type', text: 'New File', every: 0.04 },
      tap('command-result-new-file', 2.7),
      { t: 3.7, type: 'type', text: 'Palette Created', every: 0.02 },
      key('Enter', 4.5),
      { t: 6.0, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName.endsWith('-keyboard-copy')) {
    events = [
      tap('entry-left-owner.txt', 0.9),
      tap('dual-pane-right-entry-right-owner.txt', 1.2),
      key('c', 1.6, primary),
      tap('dual-pane-right-entry-Target', 2.5),
      key('Enter', 2.8),
      key('v', 3.5, primary),
      { t: 5.5, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName.endsWith('-keyboard-cut')) {
    events = [
      tap('entry-left-owner.txt', 0.9),
      tap('dual-pane-right-entry-right-owner.txt', 1.2),
      key('x', 1.6, primary),
      tap('dual-pane-right-entry-Target', 2.5),
      key('Enter', 2.8),
      key('v', 3.5, primary),
      { t: 5.5, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName.endsWith('-keyboard-properties')) {
    events = [
      tap('entry-left-owner.txt', 0.9),
      tap('dual-pane-right-entry-right-owner.txt', 1.2),
      ...(isMac ? [key('i', 1.6, primary)] : [key('Enter', 1.6, { alt: true })]),
      { t: 3.8, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName.endsWith('-local-search')) {
    events = [
      tap('entry-left-owner.txt', 0.9),
      tap('dual-pane-right-entry-right-owner.txt', 1.2),
      key('f', 1.6, primary),
      { t: 1.9, type: 'type', text: 'right-owner', every: 0.03 },
      key('Enter', 2.8),
      { t: 5.0, type: 'mark', name: 'done' },
    ];
  } else {
    throw new Error(`Unknown active-pane desktop-menu fixture: ${fixtureName}`);
  }
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, `${fixtureName}.json`),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
}

if (fixtureName === 'global-search-stale-query') {
  const isMac = process.platform === 'darwin';
  const primary = isMac ? { cmd: true } : { ctrl: true };
  const events = [
    { t: 0.7, type: 'tap', key: 'search-open' },
    { t: 0.9, type: 'tap', key: 'search-scope-toggle' },
    { t: 1.3, type: 'tap', key: 'search-contents' },
    { t: 1.5, type: 'type', text: 'stale-global-query-no-match', every: 0.002 },
    { t: 1.8, type: 'key', name: 'Enter' },
    { t: 1.84, type: 'key', name: 'a', ...primary },
    { t: 1.9, type: 'type', text: 'latest-global-content-marker', every: 0.002 },
    { t: 2.3, type: 'key', name: 'Enter' },
    { t: 5.5, type: 'mark', name: 'done' },
  ];
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, 'global-search-stale-query.json'),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
}

if (fixtureName.startsWith('search-filter-') || fixtureName.startsWith('global-search-filter-')) {
  const isGlobal = fixtureName.startsWith('global-search-filter-');
  const caseName = fixtureName.replace(isGlobal ? 'global-search-filter-' : 'search-filter-', '');
  const events = [];
  let t = 0.7;
  let interactionGap = 0.22;
  const tap = (key) => {
    events.push({ t, type: 'tap', key });
    t += interactionGap;
  };
  const type = (text) => {
    events.push({ t, type: 'type', text, every: 0.01 });
    t += Math.max(0.34, text.length * 0.01 + 0.12);
  };
  const field = (id, value) => {
    tap(id);
    type(value);
  };
  const chooseMinUnit = (unit) => {
    tap(`search-filter-size-min-unit-${unit}`);
  };
  const chooseMaxUnit = (unit) => {
    tap(`search-filter-size-max-unit-${unit}`);
  };
  const setCategory = (category) => {
    tap(`search-filter-type-${category}`);
  };
  const openFilter = () => tap('search-filter-open');
  const apply = () => tap('search-filter-apply');
  const reopenAndFinish = () => {
    t += 1.2;
    openFilter();
    t += 0.8;
    events.push({ t, type: 'mark', name: 'done' });
  };

  if (caseName === 'local-content-hidden' || caseName === 'content-hidden') tap('show-hidden');
  tap('search-open');
  if (isGlobal) tap('search-scope-toggle');
  if (caseName.includes('content') || caseName === 'clear') tap('search-contents');
  if (
    caseName === 'local-content-regex' ||
    caseName === 'local-name-size-date' ||
    caseName === 'name-archive' ||
    caseName === 'content-document' ||
    caseName === 'clear'
  ) {
    tap('search-regex');
  }

  let query = 'filter-needle';
  if (caseName === 'local-name-size-date') {
    query = '^filter-needle-.*[.]txt$';
  } else if (caseName === 'name-archive') {
    query = '^global-filter-needle-archive.*[.]zip$';
  } else if (caseName.includes('name-')) {
    query = isGlobal ? 'global-filter-needle' : 'filter-needle';
  } else if (caseName === 'local-empty') {
    query = 'filter-no-match-xyz';
  } else if (caseName === 'local-content-regex' || caseName === 'local-content-folders-empty') {
    query = 'filter-content-marker';
  } else if (caseName === 'local-content-hidden') {
    query = 'filter-hidden-marker';
  } else if (caseName === 'content-document') {
    query = 'global-filter-content-marker';
  } else if (caseName === 'content-hidden') {
    query = 'global-filter-hidden-marker';
  } else if (caseName === 'content-stale') {
    query = 'global-filter-stale-marker';
  } else if (caseName === 'clear') {
    query = 'global-filter-clear-marker';
  }
  tap('file-search-field');
  type(query);

  openFilter();
  if (caseName.endsWith('-image')) setCategory('images');
  else if (caseName.endsWith('-folder') || caseName === 'name-folder') setCategory('folders');
  else if (caseName.endsWith('-video')) setCategory('videos');
  else if (caseName.endsWith('-audio')) setCategory('audio');
  else if (caseName.endsWith('-archive')) setCategory('archives');
  else if (caseName === 'local-content-folders-empty') setCategory('folders');
  else if (caseName === 'local-name-size-date') setCategory('documents');
  else if (caseName.includes('content-')) setCategory('documents');
  else if (caseName === 'local-empty') setCategory('images');

  if (caseName === 'local-name-size-date') {
    field('search-filter-size-min', '1');
    chooseMinUnit('kb');
    field('search-filter-size-max', '2');
    chooseMaxUnit('mb');
    field('search-filter-date-from', '2021-01-02');
    field('search-filter-date-to', '2021-01-02');
  } else if (caseName === 'local-content-regex' || caseName === 'name-archive') {
    field('search-filter-size-min', '1024');
    chooseMinUnit('b');
    field('search-filter-size-max', '0.002');
    chooseMaxUnit('gb');
    const date = caseName === 'local-content-regex' ? '2021-01-02' : '2022-01-02';
    field('search-filter-date-from', date);
    field('search-filter-date-to', date);
  } else if (caseName === 'content-document') {
    field('search-filter-size-min', '1');
    chooseMinUnit('kb');
    field('search-filter-size-max', '2');
    chooseMaxUnit('mb');
    field('search-filter-date-from', '2022-01-02');
    field('search-filter-date-to', '2022-01-02');
  } else if (caseName === 'name-folder') {
    field('search-filter-date-from', '2022-01-02');
    field('search-filter-date-to', '2022-01-02');
  } else if (caseName === 'local-invalid-size') {
    field('search-filter-size-min', '-1');
  } else if (caseName === 'local-invalid-size-range') {
    field('search-filter-size-min', '2');
    chooseMinUnit('mb');
    field('search-filter-size-max', '1');
  } else if (caseName === 'local-invalid-date') {
    field('search-filter-date-from', '2024-02-30');
  } else if (caseName === 'local-invalid-date-range') {
    field('search-filter-date-from', '2021-01-03');
    field('search-filter-date-to', '2021-01-02');
  }

  if (caseName === 'local-draft-reopen') {
    setCategory('images');
    apply();
    t += 1.0;
    openFilter();
    setCategory('documents');
    field('search-filter-size-min', '1');
    tap('search-filter-open');
    t += 0.35;
    openFilter();
    t += 0.8;
    events.push({ t, type: 'mark', name: 'done' });
  } else if (caseName === 'local-invalid-retains-applied') {
    setCategory('images');
    apply();
    t += 1.0;
    openFilter();
    field('search-filter-size-min', '-1');
    apply();
    t += 1.0;
    events.push({ t, type: 'mark', name: 'done' });
  } else if (caseName === 'content-stale') {
    apply();
    interactionGap = 0.28;
    t += 0.28;
    openFilter();
    setCategory('images');
    apply();
    reopenAndFinish();
  } else if (caseName === 'clear') {
    setCategory('images');
    apply();
    t += 1.0;
    openFilter();
    tap('search-filter-clear');
    reopenAndFinish();
  } else if (caseName.startsWith('local-invalid-')) {
    apply();
    t += 1.0;
    events.push({ t, type: 'mark', name: 'done' });
  } else {
    apply();
    reopenAndFinish();
  }

  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, 'browser-search-filter.json'),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
}

if (fixtureName.startsWith('home-global-search-')) {
  const isMac = process.platform === 'darwin';
  const typeQuery = (t) => ({
    t,
    type: 'type',
    text: 'VolumeBoundaryNeedleFolder',
    every: 0.015,
  });
  let events;
  let scriptName;
  if (fixtureName === 'home-global-search-default-shortcut') {
    events = [
      {
        t: 0.8,
        type: 'key',
        name: 'f',
        ...(isMac ? { cmd: true, shift: true } : { ctrl: true, shift: true }),
      },
      typeQuery(1.1),
      { t: 1.8, type: 'key', name: 'Enter' },
      { t: 4.2, type: 'mark', name: 'done' },
    ];
    scriptName = 'global-search-home-default-shortcut.json';
  } else if (fixtureName === 'home-global-search-remap') {
    events = [
      { t: 0.7, type: 'tap', key: 'settings-open' },
      { t: 1.28, type: 'tap', key: 'settings-category-advanced' },
      { t: 1.65, type: 'tap', key: 'settings-shortcuts-open' },
      { t: 2.25, type: 'tap', key: 'shortcuts-change-global-search' },
      { t: 2.55, type: 'key', name: 'j', ctrl: true },
      { t: 3.1, type: 'tap', key: 'shortcuts-editor-close' },
      { t: 3.6, type: 'tap', key: 'settings-close' },
      { t: 4.3, type: 'key', name: 'j', ctrl: true },
      typeQuery(4.6),
      { t: 5.3, type: 'key', name: 'Enter' },
      { t: 7.5, type: 'mark', name: 'done' },
    ];
    scriptName = 'global-search-home-remap.json';
  } else if (fixtureName === 'home-global-search-toolbar') {
    events = [
      { t: 0.7, type: 'tap', key: 'search-open' },
      typeQuery(1.0),
      { t: 1.7, type: 'key', name: 'Enter' },
      { t: 4.2, type: 'mark', name: 'done' },
    ];
    scriptName = 'global-search-home-toolbar.json';
  } else if (fixtureName === 'home-global-search-palette-visible') {
    events = [
      { t: 0.7, type: 'tap', key: 'command-palette-open' },
      { t: 1.1, type: 'type', text: 'Global Search', every: 0.02 },
      { t: 3.0, type: 'mark', name: 'done' },
    ];
    scriptName = 'global-search-home-palette-visible.json';
  } else if (fixtureName === 'home-global-search-palette-activate') {
    events = [
      { t: 0.7, type: 'tap', key: 'command-palette-open' },
      { t: 1.1, type: 'type', text: 'Global Search', every: 0.02 },
      { t: 1.8, type: 'key', name: 'Enter' },
      typeQuery(2.4),
      { t: 3.1, type: 'key', name: 'Enter' },
      { t: 5.2, type: 'mark', name: 'done' },
    ];
    scriptName = 'global-search-home-palette-activate.json';
  } else {
    throw new Error(`Unsupported Home global-search fixture: ${fixtureName}`);
  }
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, scriptName),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
}

const isolatedHome = path.join(fixtureRoot, 'isolated-home');
const documents = path.join(isolatedHome, 'Documents');
const referenceWorkspace = path.join(isolatedHome, 'Workspace');
const gitStatusRepo = path.join(isolatedHome, 'Git Status Repo');
fs.mkdirSync(isolatedHome);
for (const name of ['Desktop', 'Documents', 'Downloads', 'Music', 'Pictures', 'Videos']) {
  fs.mkdirSync(path.join(isolatedHome, name));
}
fs.mkdirSync(path.join(documents, 'Project'));
fs.mkdirSync(path.join(fixtureRoot, 'profile'));

fs.writeFileSync(path.join(documents, 'Project', 'nested.txt'), 'nested fixture file\n', {
  flag: 'wx',
});
if (fixtureName === 'text-surface-read-limits') {
  const line = 'a fixture line. '.repeat(7).slice(0, -1) + '\n';
  const bytes = Buffer.from(line.repeat(1000));
  for (const [boundary, before, after] of [
    [50 * 1024, 'PREVIEW_END', 'AFTER_PREVIEW'],
    [100 * 1024, 'QUICK_LOOK_END', 'AFTER_QUICK_LOOK'],
  ]) {
    bytes.write(before, boundary - before.length, 'ascii');
    bytes.write(after, boundary, 'ascii');
  }
  fs.writeFileSync(path.join(documents, 'readme.txt'), bytes, { flag: 'wx' });
} else {
  fs.writeFileSync(path.join(documents, 'readme.txt'), 'visible fixture file\n', { flag: 'wx' });
}
fs.writeFileSync(path.join(documents, '.hidden.txt'), 'hidden fixture file\n', { flag: 'wx' });
if (fixtureName === 'file-preferences') {
  const samples = path.join(documents, 'Preference Samples');
  const extensions = path.join(samples, 'Extension Samples');
  const dates = path.join(samples, 'Date Samples');
  const checkboxes = path.join(samples, 'Checkbox Samples');
  const rightSamples = path.join(isolatedHome, 'Downloads', 'Right Preference Samples');
  for (const directory of [samples, extensions, dates, checkboxes, rightSamples]) {
    fs.mkdirSync(directory);
  }
  for (const [name, contents] of [
    ['.env', 'hidden extension fixture\n'],
    ['archive.tar.gz', 'compound suffix fixture\n'],
    ['note.v1.md', 'versioned suffix fixture\n'],
    ['plain', 'extensionless fixture\n'],
  ]) {
    fs.writeFileSync(path.join(extensions, name), contents, { flag: 'wx' });
  }
  const dottedFolder = path.join(extensions, 'Folder.v2');
  fs.mkdirSync(dottedFolder);
  fs.writeFileSync(path.join(dottedFolder, 'child.txt'), 'dotted folder fixture\n', {
    flag: 'wx',
  });
  const datedFiles = [
    ['z-early.txt', '2024-01-01T00:15:00.000Z'],
    ['a-late.txt', '2024-01-01T00:30:00.000Z'],
    ['0-nextday.txt', '2024-01-01T09:30:00.000Z'],
  ];
  for (const [name, modified] of datedFiles) {
    const target = path.join(dates, name);
    fs.writeFileSync(target, `modified-date fixture: ${name}\n`, { flag: 'wx' });
    const timestamp = new Date(modified);
    fs.utimesSync(target, timestamp, timestamp);
  }
  for (const name of ['alpha.txt', 'beta.txt', 'gamma.txt']) {
    fs.writeFileSync(path.join(checkboxes, name), `checkbox fixture: ${name}\n`, {
      flag: 'wx',
    });
  }
  const rightDate = path.join(rightSamples, 'right-date.txt');
  fs.writeFileSync(rightDate, 'right pane modified-date fixture\n', { flag: 'wx' });
  const rightTimestamp = new Date('2024-01-01T00:15:00.000Z');
  fs.utimesSync(rightDate, rightTimestamp, rightTimestamp);
  const dottedTimestamp = new Date('2020-02-03T04:05:06.000Z');
  fs.utimesSync(dottedFolder, dottedTimestamp, dottedTimestamp);
}
if (fixtureName === 'home-bookmark-locations') {
  const projectReports = path.join(documents, 'Projects', '2025', 'Reports');
  const personalReports = path.join(isolatedHome, 'Downloads', 'Personal', '2025', 'Reports');
  fs.mkdirSync(projectReports, { recursive: true });
  fs.mkdirSync(personalReports, { recursive: true });
  fs.writeFileSync(path.join(projectReports, 'client-only.txt'), 'Projects 2025 Reports destination\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(personalReports, 'archive-only.txt'), 'Personal 2025 Reports destination\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'desktop-menu') {
  const project = path.join(documents, 'Project');
  fs.mkdirSync(project, { recursive: true });
  fs.writeFileSync(path.join(project, 'project-only.txt'), 'menu navigation fixture\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'create-default-collisions') {
  const parent = path.join(documents, 'Creation');
  fs.mkdirSync(path.join(parent, 'New Folder'), { recursive: true });
  fs.writeFileSync(path.join(parent, 'New Folder', 'keep.txt'), 'original folder contents\n', { flag: 'wx' });
  fs.writeFileSync(path.join(parent, 'File.txt'), 'original file contents\n', { flag: 'wx' });
  // These names have the opposite type. They still occupy the next candidate.
  fs.mkdirSync(path.join(parent, 'File (2).txt'));
  fs.writeFileSync(path.join(parent, 'New Folder (2)'), 'second folder name occupied by a file\n', { flag: 'wx' });
}
if (fixtureName === 'desktop-menu-active-pane' || fixtureName.startsWith('desktop-menu-active-pane-')) {
  const leftOwner = path.join(documents, 'Menu Left Owner');
  const rightOwner = path.join(isolatedHome, 'Downloads', 'Menu Right Owner');
  fs.mkdirSync(leftOwner, { recursive: true });
  fs.mkdirSync(path.join(rightOwner, 'Target'), { recursive: true });
  fs.writeFileSync(path.join(leftOwner, 'left-owner.txt'), 'left pane menu owner fixture\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(rightOwner, 'right-owner.txt'), 'right pane menu owner fixture\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'folder-icon-picker') {
  const project = path.join(documents, 'Project');
  const deepFolder = path.join(project, 'Deep');
  const deepLeaf = path.join(deepFolder, 'Leaf');
  const sibling = path.join(documents, 'Other Folder');
  const linkedProject = path.join(documents, 'Linked Project');
  const brokenDirectoryLink = path.join(documents, 'Broken Folder Link');
  const fileLink = path.join(documents, 'Project File Link.txt');
  const appBundle = path.join(documents, 'Fixture.app');
  const appContents = path.join(appBundle, 'Contents');
  const rightFolder = path.join(isolatedHome, 'Downloads', 'Right Folder');
  const repeatedAncestorLeaf = path.join(
    documents,
    'A',
    'archive',
    'B',
    'archive',
    'C'
  );
  const repeatedCrumbChild = path.join(isolatedHome, 'Reports', 'Reports', 'Child');
  fs.mkdirSync(sibling);
  fs.mkdirSync(deepLeaf, { recursive: true });
  fs.mkdirSync(repeatedAncestorLeaf, { recursive: true });
  fs.mkdirSync(repeatedCrumbChild, { recursive: true });
  fs.mkdirSync(path.join(appContents, 'MacOS'), { recursive: true });
  fs.mkdirSync(rightFolder);
  fs.writeFileSync(path.join(sibling, 'inside.txt'), 'sibling folder fixture\n', { flag: 'wx' });
  fs.writeFileSync(path.join(appContents, 'Info.plist'), '<plist><dict/></plist>\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(appContents, 'MacOS', 'fixture-app'), 'fixture bundle payload\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(rightFolder, 'inside.txt'), 'right pane folder fixture\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(repeatedAncestorLeaf, 'nested.txt'), 'nested ancestor fixture\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(repeatedCrumbChild, 'inside.txt'), 'repeated crumb fixture\n', {
    flag: 'wx',
  });
  const timestamp = new Date('2022-04-05T06:07:08.000Z');
  for (const directory of [project, deepFolder, deepLeaf, sibling, appBundle, appContents, rightFolder]) {
    fs.utimesSync(directory, timestamp, timestamp);
  }
  const symlinks = [
    { target: project, linkPath: linkedProject, kind: 'directory' },
    {
      target: path.join(documents, 'missing-folder-icon-target'),
      linkPath: brokenDirectoryLink,
      kind: 'directory',
    },
    { target: path.join(documents, 'readme.txt'), linkPath: fileLink, kind: 'file' },
  ];
  const createdSymlinks = [];
  let folderIconSymlink = { available: true };
  try {
    for (const symlink of symlinks) {
      const type =
        process.platform !== 'win32'
          ? undefined
          : symlink.kind === 'directory'
            ? 'junction'
            : 'file';
      fs.symlinkSync(symlink.target, symlink.linkPath, type);
      createdSymlinks.push(symlink.linkPath);
    }
  } catch (error) {
    for (const linkPath of createdSymlinks) {
      fs.unlinkSync(linkPath);
    }
    if (process.platform !== 'win32' || !['EACCES', 'EPERM'].includes(error.code)) {
      throw error;
    }
    folderIconSymlink = {
      available: false,
      reason: `Windows denied fixture symlink creation (${error.code}); Developer Mode or elevation may be required`,
    };
  }
  fs.writeFileSync(
    path.join(fixtureRoot, 'fixture-capabilities.json'),
    `${JSON.stringify({ folderIconSymlink }, null, 2)}\n`,
    { flag: 'wx' }
  );
}
if (fixtureName.startsWith('preview-follow-selection')) {
  fs.writeFileSync(path.join(documents, 'followup.txt'), 'second preview fixture\n', { flag: 'wx' });
}
if (primaryModifierFixture) {
  const fixturePlatform = fixturePlatformOverride ?? process.platform;
  const primaryModifier = fixturePlatform === 'darwin' ? 'cmd' : 'ctrl';
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  const sourceDirectory = path.dirname(fileURLToPath(import.meta.url));
  for (const filename of primaryModifierScriptTemplates) {
    const template = JSON.parse(
      fs.readFileSync(path.join(sourceDirectory, filename), 'utf8')
    );
    const events = template.events.map((event) => {
      const rewritten = { ...event };
      if (rewritten.cmd === true) {
        delete rewritten.cmd;
        rewritten[primaryModifier] = true;
      }
      if (typeof rewritten.hold === 'string') {
        rewritten.hold = rewritten.hold
          .split('+')
          .map((modifier) => (modifier === 'cmd' ? primaryModifier : modifier))
          .join('+');
      }
      return rewritten;
    });
    fs.writeFileSync(
      path.join(scriptDirectory, filename),
      `${JSON.stringify({ ...template, events }, null, 2)}\n`,
      { flag: 'wx' }
    );
  }
}
if (fixtureName === 'pdf-preview' || fixtureName === 'pdf-preview-stale') {
  createPdfFixtureFiles(documents, { includeSlow: fixtureName === 'pdf-preview-stale' });
  writePdfPreviewFixtureScripts(path.join(fixtureRoot, 'scripts'));
}
if (fixtureName === 'media-preview') {
  createMediaPreviewFixtureFiles(documents, fixtureRoot);
}
if (fixtureName === 'syntax-highlight') {
  const rustSource = [
    '// leading comment\tretained',
    'fn main() {',
    '\tlet label = "λ syntax";',
    '    let count: usize = 3;',
    '    println!("{label}: {count}");',
    '}',
    '',
  ].join('\n');
  const markdownSource = [
    '# Markdown source fixture',
    '',
    '```rust',
    'fn markdown_source() {',
    '\tlet title = "markdown λ";',
    '}',
    '```',
    '',
  ].join('\n');
  const scalaSource = [
    'object SyntaxSample {',
    '  def main(args: Array[String]): Unit = {',
    '    println("scala λ")',
    '  }',
    '}',
    '',
  ].join('\n');
  const aliasSources = [
    [
      'syntax-fallback.ini',
      ['# config fixture', '[application]', 'name = "ini λ"', 'count = 3', ''].join('\n'),
    ],
    [
      'syntax-sample.sass',
      ['$accent: #336699;', '.button {', '  color: $accent;', '}', ''].join('\n'),
    ],
    [
      'syntax-sample.perl',
      ['my $message = "perl λ";', 'print "$message\\n";', ''].join('\n'),
    ],
    [
      'syntax-sample.cmake',
      [
        'set(SYNTAX_VALUE "cmake λ")',
        'if(SYNTAX_VALUE)',
        '  message(STATUS "${SYNTAX_VALUE}")',
        'endif()',
        '',
      ].join('\n'),
    ],
    [
      'CMakeLists.txt',
      ['cmake_minimum_required(VERSION 3.20)', 'project(SyntaxSample)', ''].join('\n'),
    ],
    [
      'Makefile',
      ['.PHONY: all', 'all:', '\t@echo "make λ"', ''].join('\n'),
    ],
    ['Dockerfile', ['FROM alpine:3', 'RUN echo "docker λ"', ''].join('\n')],
  ];
  fs.writeFileSync(path.join(documents, 'syntax-sample.rs'), rustSource, { flag: 'wx' });
  fs.writeFileSync(path.join(documents, 'syntax-source.md'), markdownSource, { flag: 'wx' });
  fs.writeFileSync(path.join(documents, 'syntax-sample.scala'), scalaSource, { flag: 'wx' });
  for (const [filename, source] of aliasSources) {
    fs.writeFileSync(path.join(documents, filename), source, { flag: 'wx' });
  }
}
if (fixtureName === 'checksum-auto-under-limit') {
  fs.writeFileSync(
    path.join(documents, 'auto-under-limit.bin'),
    Buffer.alloc(10 * 1024 * 1024 - 1, 0x61),
    { flag: 'wx' }
  );
}
if (fixtureName === 'checksum-auto-exact-limit') {
  fs.writeFileSync(
    path.join(documents, 'auto-at-limit.bin'),
    Buffer.alloc(10 * 1024 * 1024, 0x62),
    { flag: 'wx' }
  );
}
if (fixtureName === 'checksum-auto-empty-multiple') {
  fs.writeFileSync(path.join(documents, 'auto-first.txt'), 'first automatic checksum fixture\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(documents, 'auto-second.txt'), 'second automatic checksum fixture\n', {
    flag: 'wx',
  });
}
if (fixtureName.startsWith('browser-list-column-width-sort-')) {
  fs.writeFileSync(path.join(documents, 'alpha-sort.txt'), 'alpha sort fixture\n', { flag: 'wx' });
  fs.writeFileSync(path.join(documents, 'zeta-sort.txt'), 'zeta sort fixture\n', { flag: 'wx' });
}
fs.writeFileSync(path.join(isolatedHome, 'Downloads', 'download.txt'), 'download fixture file\n', {
  flag: 'wx',
});

if (fixtureName === 'hover-card-shared') {
  const hoverDirectory = path.join(isolatedHome, 'HoverCards');
  fs.mkdirSync(path.join(hoverDirectory, 'hover-card-folder'), { recursive: true });
  const writeMetadataFixture = (directory, name, size, modified) => {
    const target = path.join(directory, name);
    fs.writeFileSync(target, Buffer.alloc(size, 0x68), { flag: 'wx' });
    const timestamp = new Date(modified).getTime() / 1000;
    fs.utimesSync(target, timestamp, timestamp);
  };
  writeMetadataFixture(hoverDirectory, 'hover-card-alpha.txt', 7, '2021-06-07T08:09:10.000Z');
  writeMetadataFixture(hoverDirectory, 'hover-card-beta.md', 31, '2022-02-03T04:05:06.000Z');
  writeMetadataFixture(hoverDirectory, 'scroll-entry-00.txt', 11, '2022-03-04T05:06:07.000Z');
  writeMetadataFixture(hoverDirectory, 'z-hover-card-edge.txt', 23, '2019-01-02T03:04:05.000Z');
  for (let index = 1; index < 48; index += 1) {
    writeMetadataFixture(
      hoverDirectory,
      `scroll-entry-${String(index).padStart(2, '0')}.txt`,
      12 + index,
      '2022-03-04T05:06:07.000Z'
    );
  }
  const rightDirectory = path.join(isolatedHome, 'Downloads');
  writeMetadataFixture(rightDirectory, 'hover-card-right.md', 251, '2023-08-09T10:11:12.000Z');
  const folderTimestamp = new Date('2018-04-05T06:07:08.000Z').getTime() / 1000;
  fs.utimesSync(path.join(hoverDirectory, 'hover-card-folder'), folderTimestamp, folderTimestamp);
  fs.utimesSync(hoverDirectory, folderTimestamp, folderTimestamp);
}

if (fixtureName.startsWith('hover-card-thumbnail')) {
  const hoverDirectory = path.join(isolatedHome, 'HoverCards');
  fs.mkdirSync(hoverDirectory, { recursive: true });
  const colors = {
    topLeft: [255, 0, 0, 255],
    topRight: [0, 255, 0, 255],
    bottomLeft: [0, 0, 255, 255],
    bottomRight: [255, 255, 0, 255],
  };
  const timestamp = new Date('2021-06-07T08:09:10.000Z').getTime() / 1000;
  const writeImage = (name, bytes) => {
    const imagePath = path.join(hoverDirectory, name);
    fs.writeFileSync(imagePath, bytes, { flag: 'wx' });
    fs.utimesSync(imagePath, timestamp, timestamp);
  };

  if (fixtureName === 'hover-card-thumbnail') {
    writeImage('hover-card-thumbnail.png', createKnownPreviewPng(160, 40, colors));
  } else if (fixtureName === 'hover-card-thumbnail-malformed') {
    writeImage('hover-card-malformed.png', Buffer.from('not a valid PNG image fixture\n'));
  } else if (fixtureName === 'hover-card-thumbnail-oversize') {
    const validPng = createKnownPreviewPng(160, 40, colors);
    const overLimitBytes = 1024 * 1024 + 1;
    writeImage(
      'hover-card-over-limit.png',
      Buffer.concat([validPng, Buffer.alloc(overLimitBytes - validPng.length)])
    );
  } else if (fixtureName === 'hover-card-thumbnail-stale-target') {
    writeImage('hover-card-stale-source.png', createKnownPreviewPng(4096, 4096, colors));
    const targetPath = path.join(hoverDirectory, 'hover-card-stale-target.txt');
    fs.writeFileSync(targetPath, 'stale image target switch fixture\n', { flag: 'wx' });
    fs.utimesSync(targetPath, timestamp, timestamp);
  }
  fs.utimesSync(hoverDirectory, timestamp, timestamp);
}

if (fixtureName.startsWith('file-drop-')) {
  const paths = fileDropPaths(fixtureRoot);
  fs.mkdirSync(paths.sources, { recursive: true });
  fs.mkdirSync(paths.destination, { recursive: true });
  fs.mkdirSync(paths.rightDestination, { recursive: true });
  fs.mkdirSync(path.join(paths.sources, 'nested'), { recursive: true });
  fs.mkdirSync(path.join(paths.destination, 'child'), { recursive: true });
  fs.mkdirSync(path.join(paths.rightDestination, 'child'), { recursive: true });
  fs.writeFileSync(paths.moveSource, FILE_DROP_BYTES.move, { flag: 'wx' });
  fs.writeFileSync(paths.copySource, FILE_DROP_BYTES.copy, { flag: 'wx' });
  fs.writeFileSync(paths.unselectedSource, FILE_DROP_BYTES.unselected, { flag: 'wx' });
  fs.writeFileSync(paths.nestedSourceFile, FILE_DROP_BYTES.nested, { flag: 'wx' });
  if (fixtureName === 'file-drop-conflict-decline') {
    fs.writeFileSync(
      path.join(paths.destination, 'move.txt'),
      FILE_DROP_BYTES.occupied,
      { flag: 'wx' }
    );
  }
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, 'file-drop-run.json'),
    `${JSON.stringify({ events: fileDropScript(fixtureName, fixtureRoot) }, null, 2)}\n`,
    { flag: 'wx' }
  );
}

if (inboundClipboardFixture && !inboundClipboardWithoutPayloadFixture) {
  if (
    !inboundClipboardPayload ||
    !['copy', 'cut'].includes(inboundClipboardPayload.operation) ||
    !Array.isArray(inboundClipboardPayload.paths) ||
    inboundClipboardPayload.paths.some((relativePath) => typeof relativePath !== 'string')
  ) {
    throw new Error('Inbound clipboard fixture payload needs an operation and root-relative paths');
  }
  const sourceDirectory = path.join(isolatedHome, 'Clipboard Sources');
  fs.mkdirSync(sourceDirectory);
  const sourceDefinitions = {
    'inbound-clipboard-copy': [
      ['copied source # 25% café.txt', 'copied clipboard bytes\nsecond line Ω\n'],
      ['copied second Ω.txt', 'second copied clipboard bytes\n'],
    ],
    'inbound-clipboard-cut': [['cut source # 35% 東京.txt', 'cut clipboard fixture bytes\n']],
    'inbound-clipboard-local-precedence': [
      ['external losing source.txt', 'OS clipboard must lose to local selection\n'],
    ],
    'inbound-clipboard-disabled': [['disabled source.txt', 'disabled clipboard source bytes\n']],
    'inbound-clipboard-empty': [],
    'inbound-clipboard-conflict-cancel': [
      ['conflict cut.txt', 'incoming cut conflict bytes\n'],
    ],
    'inbound-clipboard-stale-navigation': [['late source.txt', 'stale inbound clipboard bytes\n']],
  };
  const sourceFiles = sourceDefinitions[fixtureName];
  if (!sourceFiles) throw new Error(`Unsupported inbound clipboard fixture: ${fixtureName}`);
  for (const [name, contents] of sourceFiles) {
    fs.writeFileSync(path.join(sourceDirectory, name), contents, { flag: 'wx' });
  }
  if (fixtureName === 'inbound-clipboard-conflict-cancel') {
    fs.writeFileSync(
      path.join(isolatedHome, 'Downloads', 'conflict cut.txt'),
      'existing destination bytes must survive cancel\n',
      { flag: 'wx' }
    );
  }

  const realFixtureRoot = fs.realpathSync(fixtureRoot);
  const seenClipboardPaths = new Set();
  for (const relativePath of inboundClipboardPayload.paths) {
    const normalizedSeparators = relativePath;
    if (
      !normalizedSeparators ||
      path.isAbsolute(relativePath) ||
      path.win32.isAbsolute(relativePath) ||
      normalizedSeparators.split('/').some((part) => part === '..' || part === '.')
    ) {
      throw new Error(`Inbound clipboard path is not root-relative: ${relativePath}`);
    }
    const target = path.resolve(fixtureRoot, ...normalizedSeparators.split('/'));
    const realTarget = fs.realpathSync(target);
    const relativeTarget = path.relative(realFixtureRoot, realTarget);
    if (
      !relativeTarget ||
      relativeTarget === '..' ||
      relativeTarget.startsWith(`..${path.sep}`) ||
      path.isAbsolute(relativeTarget)
    ) {
      throw new Error(`Inbound clipboard path escaped the fixture root: ${relativePath}`);
    }
    if (seenClipboardPaths.has(normalizedSeparators)) {
      throw new Error(`Inbound clipboard path is duplicated: ${relativePath}`);
    }
    seenClipboardPaths.add(normalizedSeparators);
    const metadata = fs.lstatSync(target);
    if (!metadata.isFile() || metadata.isSymbolicLink()) {
      throw new Error(`Inbound clipboard path must be a regular fixture file: ${relativePath}`);
    }
  }
  fs.writeFileSync(
    path.join(fixtureRoot, 'inbound-clipboard.json'),
    `${JSON.stringify(
      {
        schemaVersion: 1,
        operation: inboundClipboardPayload.operation,
        paths: inboundClipboardPayload.paths,
      },
      null,
      2
    )}\n`,
    { flag: 'wx' }
  );
} else if (inboundClipboardWithoutPayloadFixture) {
  if (inboundClipboardPayloadArgument !== undefined) {
    throw new Error('The no-payload clipboard fixture cannot receive a manifest payload');
  }
  fs.mkdirSync(path.join(isolatedHome, 'Clipboard Sources'));
} else if (inboundClipboardPayloadArgument !== undefined) {
  throw new Error('Inbound clipboard payload is only valid for its isolated fixture cases');
}

let gitStatusHead = null;
if (gitStatusFixture) {
  const noGitDirectory = path.join(isolatedHome, 'No Git');
  fs.mkdirSync(noGitDirectory);
  fs.writeFileSync(path.join(noGitDirectory, 'no-git.txt'), 'non repository fixture file\n', {
    flag: 'wx',
  });
  fs.mkdirSync(path.join(gitStatusRepo, 'nested folder'), { recursive: true });

  const globalConfigPath = path.join(fixtureRoot, 'git-global-config');
  const gitHome = path.join(fixtureRoot, 'git-home');
  const templateDirectory = path.join(fixtureRoot, 'git-template');
  const hooksDirectory = path.join(fixtureRoot, 'git-hooks');
  for (const directory of [gitHome, templateDirectory, hooksDirectory]) {
    fs.mkdirSync(directory, { recursive: true });
  }
  fs.writeFileSync(globalConfigPath, '', { flag: 'wx' });
  const gitEnv = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !key.toUpperCase().startsWith('GIT_'))
  );
  Object.assign(gitEnv, {
    HOME: gitHome,
    USERPROFILE: gitHome,
    GIT_CONFIG_NOSYSTEM: '1',
    GIT_CONFIG_GLOBAL: globalConfigPath,
    GIT_CEILING_DIRECTORIES: fs.realpathSync(fixtureRoot),
    GIT_TEMPLATE_DIR: templateDirectory,
    GIT_TERMINAL_PROMPT: '0',
    GIT_AUTHOR_NAME: 'IYERIS Git Fixture',
    GIT_AUTHOR_EMAIL: 'iyeris-git-fixture@example.invalid',
    GIT_COMMITTER_NAME: 'IYERIS Git Fixture',
    GIT_COMMITTER_EMAIL: 'iyeris-git-fixture@example.invalid',
    GIT_AUTHOR_DATE: '2026-01-02T03:04:05Z',
    GIT_COMMITTER_DATE: '2026-01-02T03:04:05Z',
  });
  if (process.platform === 'win32') {
    const parsedHome = path.parse(gitHome);
    gitEnv.HOMEDRIVE = parsedHome.root.replace(/[\\/]+$/, '');
    gitEnv.HOMEPATH = path.relative(parsedHome.root, gitHome);
  }
  const git = (args, cwd = gitStatusRepo) => {
    const result = spawnSync('git', args, {
      cwd,
      env: gitEnv,
      encoding: 'buffer',
      shell: false,
      windowsHide: true,
      stdio: 'pipe',
      maxBuffer: 8 * 1024 * 1024,
    });
    if (result.error || result.status !== 0) {
      const stderr = result.stderr?.toString('utf8').trim() ?? '';
      throw new Error(
        `Git fixture command failed (${args.join(' ')}): ${result.error?.message ?? result.status}; ${stderr}`
      );
    }
    return result.stdout ?? Buffer.alloc(0);
  };
  const writeRepoFile = (relativePath, contents) => {
    const target = path.join(gitStatusRepo, ...relativePath.split('/'));
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, contents, { flag: 'wx' });
    return target;
  };

  git(['init', '--quiet', '--template', templateDirectory]);
  git(['checkout', '--quiet', '-b', 'fixture/git-status']);
  git(['config', 'user.name', 'IYERIS Git Fixture']);
  git(['config', 'user.email', 'iyeris-git-fixture@example.invalid']);
  git(['config', 'core.hooksPath', hooksDirectory]);
  git(['config', 'core.fsmonitor', 'false']);
  git(['config', 'core.quotepath', 'false']);

  writeRepoFile('.gitignore', 'ignored fixture # 10%.tmp\n');
  writeRepoFile('tracked modified # 50% café.txt', 'baseline tracked bytes\n');
  writeRepoFile('staged modified # 30% résumé.txt', 'baseline staged modification bytes\n');
  writeRepoFile('deleted tracked.txt', 'deleted baseline bytes\n');
  writeRepoFile('clean tracked.txt', 'clean tracked bytes\n');
  writeRepoFile('refresh target # 25%.txt', 'refresh baseline bytes\n');
  writeRepoFile('nested folder/clean nested.txt', 'nested clean bytes\n');
  git(['add', '--all']);
  git(['commit', '--quiet', '-m', 'temporary Git status fixture baseline']);
  gitStatusHead = git(['rev-parse', 'HEAD']).toString('utf8').trim();

  fs.writeFileSync(
    path.join(gitStatusRepo, 'tracked modified # 50% café.txt'),
    'working tree version\n'
  );
  fs.writeFileSync(
    path.join(gitStatusRepo, 'staged modified # 30% résumé.txt'),
    'staged modification bytes\n'
  );
  writeRepoFile('staged added # 20% 東京.txt', 'staged addition bytes\n');
  git(['add', '--', 'staged added # 20% 東京.txt', 'staged modified # 30% résumé.txt']);
  fs.rmSync(path.join(gitStatusRepo, 'deleted tracked.txt'));
  writeRepoFile('nested folder/untracked # 100% café.txt', 'nested untracked bytes\n');
  if (unixGitSpecialNames) {
    writeRepoFile('nested folder/line\nbreak.txt', 'newline path bytes\n');
    writeRepoFile('nested folder/back\\slash # 75% Ω.txt', 'backslash path bytes\n');
  }
  writeRepoFile('ignored fixture # 10%.tmp', 'ignored fixture bytes\n');

  const expectedPorcelain = {
    'tracked modified # 50% café.txt': ' M',
    'staged added # 20% 東京.txt': 'A ',
    'staged modified # 30% résumé.txt': 'M ',
    'deleted tracked.txt': ' D',
    'nested folder/untracked # 100% café.txt': '??',
    ...(unixGitSpecialNames
      ? {
          'nested folder/line\nbreak.txt': '??',
          'nested folder/back\\slash # 75% Ω.txt': '??',
        }
      : {}),
  };
  const statusRecords = git(['status', '--porcelain=v1', '-z', '--untracked-files=all'])
    .toString('utf8')
    .split('\0')
    .filter(Boolean)
    .map((record) => [record.slice(3), record.slice(0, 2)]);
  const actualPorcelain = Object.fromEntries(statusRecords);
  const sortedEntries = (value) =>
    Object.entries(value).sort(([leftPath], [rightPath]) => leftPath.localeCompare(rightPath));
  if (
    JSON.stringify(sortedEntries(actualPorcelain)) !==
    JSON.stringify(sortedEntries(expectedPorcelain))
  ) {
    throw new Error(
      `Git fixture status is ${JSON.stringify(actualPorcelain)}, expected ${JSON.stringify(expectedPorcelain)}`
    );
  }
  if (git(['rev-parse', '--abbrev-ref', 'HEAD']).toString('utf8').trim() !== 'fixture/git-status') {
    throw new Error('Git fixture branch did not retain the expected branch name');
  }
  const ignoredProbe = spawnSync(
    'git',
    ['check-ignore', '--quiet', '--', 'ignored fixture # 10%.tmp'],
    { cwd: gitStatusRepo, env: gitEnv, shell: false, windowsHide: true, stdio: 'ignore' }
  );
  if (ignoredProbe.error || ignoredProbe.status !== 0) {
    throw new Error(
      `Git fixture ignored file is not actually ignored: ${ignoredProbe.error?.message ?? ignoredProbe.status}`
    );
  }

  fs.writeFileSync(
    path.join(fixtureRoot, 'git-status-fixture.json'),
    `${JSON.stringify(
      {
        schemaVersion: 1,
        repoRelativePath: 'isolated-home/Git Status Repo',
        nonRepositoryRelativePath: 'isolated-home/No Git',
        globalConfigRelativePath: 'git-global-config',
        branch: 'fixture/git-status',
        head: gitStatusHead,
        expectedPorcelain,
        ignored: ['ignored fixture # 10%.tmp'],
        clean: ['clean tracked.txt', 'nested folder/clean nested.txt', '.gitignore'],
      },
      null,
      2
    )}\n`,
    { flag: 'wx' }
  );
}
const globalSearchFixture =
  fixtureName.startsWith('global-search-') || fixtureName.startsWith('home-global-search-');
const fixtureVolume = path.join(fixtureRoot, 'fixture-volume');
const savedSearchFixture =
  fixtureName.startsWith('saved-search-') || fixtureName.startsWith('search-history-');
if (savedSearchFixture) {
  const externalDirectory = path.join(fixtureVolume, 'External');
  fs.mkdirSync(externalDirectory, { recursive: true });
  const timestamp = (value) => new Date(value).getTime() / 1000;
  const writeFixtureFile = (directory, name, bytes, modifiedAt) => {
    const filePath = path.join(directory, name);
    const payload = Buffer.alloc(bytes, 0x20);
    fs.writeFileSync(filePath, payload, { flag: 'wx' });
    const mtime = timestamp(modifiedAt);
    fs.utimesSync(filePath, mtime, mtime);
    return filePath;
  };
  const inScope = path.join(documents, 'Project');
  writeFixtureFile(inScope, 'saved-query-project.txt', 1536, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(externalDirectory, 'saved-query-external.txt', 1536, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(externalDirectory, 'saved-query-small.txt', 512, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(
    externalDirectory,
    'saved-query-date-decoy.txt',
    1536,
    '2021-01-03T12:00:00.000Z'
  );
  writeFixtureFile(
    externalDirectory,
    'saved-query-wrong-type.png',
    1536,
    '2021-01-02T12:00:00.000Z'
  );
  writeFixtureFile(inScope, 'overwrite-new-match.txt', 1536, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(inScope, 'delete-target.txt', 1536, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(inScope, 'keep-target.txt', 1536, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(inScope, 'fractional-match.png', 4, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(documents, 'history-keyboard-target.txt', 128, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(documents, 'disabled-history-new.txt', 128, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(documents, 'history-before-disable.txt', 128, '2021-01-02T12:00:00.000Z');
  writeFixtureFile(documents, 'missing-scope-decoy.txt', 1536, '2021-01-02T12:00:00.000Z');
  for (const query of ['history-one', 'history-two', 'history-three', 'history-four']) {
    writeFixtureFile(documents, `${query}.txt`, 128, '2021-01-02T12:00:00.000Z');
  }
}
if (globalSearchFixture) {
  const crossBoundary = path.join(fixtureVolume, 'CrossBoundary');
  const targetFolder = path.join(crossBoundary, 'VolumeBoundaryNeedleFolder');
  fs.mkdirSync(targetFolder, { recursive: true });
  const standardRootFolder = path.join(isolatedHome, 'Downloads', 'StandardRootNeedleFolder');
  fs.mkdirSync(standardRootFolder);
  fs.writeFileSync(
    path.join(standardRootFolder, 'inside-default-root.txt'),
    'inside default global root fixture\n',
    { flag: 'wx' }
  );
  fs.writeFileSync(path.join(targetFolder, 'inside-marker.txt'), 'inside global folder result\n', {
    flag: 'wx',
  });
  fs.writeFileSync(
    path.join(crossBoundary, '.hidden-global-index-needle.txt'),
    'hidden global index fixture\n',
    { flag: 'wx' }
  );
  fs.writeFileSync(
    path.join(isolatedHome, 'Downloads', 'GlobalContentOnly.txt'),
    'global content search marker for all locations\n',
    { flag: 'wx' }
  );
  fs.writeFileSync(
    path.join(isolatedHome, 'Downloads', '.hidden-global-content.txt'),
    'hidden global content marker\n',
    { flag: 'wx' }
  );
  if (fixtureName === 'global-search-stale-query') {
    const stressDirectory = path.join(isolatedHome, 'Downloads', 'ZZZ-global-content-stress');
    fs.mkdirSync(stressDirectory);
    const filler = `${'content stress data '.repeat(32)}\n`;
    for (let index = 0; index < 240; index += 1) {
      fs.writeFileSync(
        path.join(stressDirectory, `filler-${String(index).padStart(3, '0')}.txt`),
        filler.repeat(128),
        { flag: 'wx' }
      );
    }
    fs.writeFileSync(
      path.join(isolatedHome, 'Downloads', 'AAA-latest-global-content.txt'),
      'latest-global-content-marker\n',
      { flag: 'wx' }
    );
  }
  if (fixtureName === 'global-search-indexer-disabled') {
    fs.writeFileSync(
      path.join(fixtureRoot, 'profile', 'file-index.json'),
      `${JSON.stringify(
        {
          index: [
            {
              name: 'StaleDisabledIndexNeedle.txt',
              nameLower: 'staledisabledindexneedle.txt',
              path: path.join(fixtureVolume, 'CrossBoundary', 'StaleDisabledIndexNeedle.txt'),
              isDirectory: false,
              isFile: true,
              isHidden: false,
              size: 0,
              modified: 0,
            },
          ],
          lastIndexTime: 0,
          version: 1,
          metadata: {
            truncated: false,
            truncationReasons: [],
            indexedRoots: [path.join(isolatedHome), fixtureVolume],
          },
        },
        null,
        2
      )}\n`,
      { flag: 'wx' }
    );
  }
}

const indexerFixture = fixtureName.startsWith('global-search-indexer-');
let makeIndexProfileReadOnly = false;
if (indexerFixture) {
  const indexPath = path.join(fixtureRoot, 'profile', 'file-index.json');
  const targetPath = path.join(isolatedHome, 'Downloads', 'RebuildTargetNeedle.txt');
  const cachedFixture =
    fixtureName === 'global-search-indexer-rebuild' ||
    fixtureName === 'global-search-indexer-error';
  if (fixtureName === 'global-search-indexer-progress') {
    const progressDirectory = path.join(isolatedHome, 'Downloads', 'IndexerProgressFixture');
    fs.mkdirSync(progressDirectory);
    for (let index = 0; index < 512; index += 1) {
      fs.writeFileSync(
        path.join(progressDirectory, `real-entry-${String(index).padStart(4, '0')}.txt`),
        `real indexed fixture entry ${index}\n`,
        { flag: 'wx' }
      );
    }
  }
  if (cachedFixture) {
    const baselinePath = path.join(
      fixtureVolume,
      'CrossBoundary',
      'VolumeBoundaryNeedleFolder',
      'inside-marker.txt'
    );
    const roots = [isolatedHome, fixtureVolume];
    const baseline = {
      name: path.basename(baselinePath),
      nameLower: path.basename(baselinePath).toLowerCase(),
      path: baselinePath,
      isDirectory: false,
      isFile: true,
      isHidden: false,
      size: fs.statSync(baselinePath).size,
      modified: fs.statSync(baselinePath).mtimeMs,
    };
    fs.writeFileSync(
      indexPath,
      `${JSON.stringify(
        {
          index: [baseline],
          lastIndexTime: Date.now(),
          version: 1,
          metadata: { truncated: false, truncationReasons: [], indexedRoots: roots },
        },
        null,
        2
      )}\n`,
      { flag: 'wx' }
    );
    fs.writeFileSync(
      targetPath,
      'created after the persisted index snapshot; only explicit rebuild may add it\n',
      { flag: 'wx' }
    );
    fs.writeFileSync(
      path.join(fixtureRoot, 'indexer-fixture-audit.json'),
      `${JSON.stringify(
        {
          schema: 1,
          indexedRoots: roots,
          cachedEntries: [baselinePath],
          excludedNewFile: targetPath,
          indexSha256: createHash('sha256').update(fs.readFileSync(indexPath)).digest('hex'),
          targetSha256: createHash('sha256').update(fs.readFileSync(targetPath)).digest('hex'),
        },
        null,
        2
      )}\n`,
      { flag: 'wx' }
    );
  }
  if (fixtureName === 'global-search-indexer-error') {
    // The app can read the valid cached index, but the real OS refuses the atomic
    // replacement when a rebuild tries to create its sibling temporary file.
    makeIndexProfileReadOnly = true;
  }
}

if (fixtureName === 'global-search-indexer-rebuild') {
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, 'tour-invalid-profile.json'),
    `${JSON.stringify(
      {
        events: [
          { t: 0.3, focus: true },
          { t: 0.6, type: 'tap', key: 'settings-open' },
          { t: 0.9, type: 'tap', key: 'settings-category-indexing' },
          { t: 1.6, type: 'mark', name: 'done' },
        ],
      },
      null,
      2
    )}\n`,
    { flag: 'wx' }
  );
}

if (fixtureName.startsWith('search-filter-') || fixtureName.startsWith('global-search-filter-')) {
  const isGlobal = fixtureName.startsWith('global-search-filter-');
  const sizeDate = (date) => new Date(date).getTime() / 1000;
  const writeSized = (directory, name, bytes, content, modified) => {
    const filePath = path.join(directory, name);
    fs.mkdirSync(path.dirname(filePath), { recursive: true });
    const payload = Buffer.alloc(bytes, 0x20);
    Buffer.from(content).copy(payload, 0, 0, Math.min(bytes, Buffer.byteLength(content)));
    fs.writeFileSync(filePath, payload, { flag: 'wx' });
    const timestamp = sizeDate(modified);
    fs.utimesSync(filePath, timestamp, timestamp);
    return filePath;
  };

  if (!isGlobal) {
    const filterDirectory = path.join(documents, 'FilterFixture');
    fs.mkdirSync(filterDirectory);
    writeSized(
      filterDirectory,
      'filter-needle-small.txt',
      512,
      'filter-content-marker small fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-mid.txt',
      1536,
      'filter-content-marker included fixture\n',
      '2021-01-02T23:59:59.999Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-large.txt',
      3 * 1024 * 1024,
      'filter-content-marker too large fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-before.txt',
      1536,
      'filter-content-marker before date fixture\n',
      '2021-01-01T12:00:00.000Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-after.txt',
      1536,
      'filter-content-marker after date fixture\n',
      '2021-01-03T12:00:00.000Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-image.png',
      1536,
      'image marker fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-video.mp4',
      3072,
      'video marker fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-audio.mp3',
      2048,
      'audio marker fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-document.pdf',
      512,
      'document marker fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
    writeSized(
      filterDirectory,
      'filter-needle-archive.zip',
      1536,
      'archive marker fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
    const filterFolder = path.join(filterDirectory, 'filter-needle-folder');
    fs.mkdirSync(filterFolder);
    writeSized(
      filterFolder,
      'inside.txt',
      32,
      'folder child fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
    const folderTime = sizeDate('2021-01-02T12:00:00.000Z');
    fs.utimesSync(filterFolder, folderTime, folderTime);
    writeSized(
      filterDirectory,
      '.hidden-filter-content.txt',
      1536,
      'filter-hidden-marker hidden fixture\n',
      '2021-01-02T12:00:00.000Z'
    );
  } else {
    const downloads = path.join(isolatedHome, 'Downloads');
    const crossBoundary = path.join(fixtureVolume, 'CrossBoundary');
    writeSized(
      downloads,
      'global-filter-needle-document.txt',
      1536 * 1024,
      'global-filter-content-marker document fixture\n',
      '2022-01-02T23:59:59.999Z'
    );
    writeSized(
      downloads,
      'global-filter-content-small.txt',
      512,
      'global-filter-content-marker below minimum fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      downloads,
      'global-filter-content-large.txt',
      3 * 1024 * 1024,
      'global-filter-content-marker above maximum fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      downloads,
      'global-filter-content-before.txt',
      1536 * 1024,
      'global-filter-content-marker before date fixture\n',
      '2022-01-01T12:00:00.000Z'
    );
    writeSized(
      downloads,
      'global-filter-content-after.txt',
      1536 * 1024,
      'global-filter-content-marker after date fixture\n',
      '2022-01-03T12:00:00.000Z'
    );
    writeSized(
      downloads,
      '.hidden-global-filter-content.txt',
      1536,
      'global-filter-hidden-marker hidden document fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      crossBoundary,
      'global-content-outside-home.txt',
      1536,
      'global-filter-content-marker outside Home fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      crossBoundary,
      '.hidden-global-filter-outside-home.txt',
      1536,
      'global-filter-hidden-marker outside Home fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      downloads,
      'global-filter-clear-marker.txt',
      1536,
      'global-filter-clear-marker text fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      downloads,
      'global-filter-clear-marker-image.png',
      1536,
      'global-filter-clear-marker image fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      crossBoundary,
      'global-filter-needle-archive-middle.zip',
      1536 * 1024,
      'global archive marker fixture\n',
      '2022-01-02T23:59:59.999Z'
    );
    writeSized(
      crossBoundary,
      'global-filter-needle-archive-small.zip',
      512,
      'global archive below minimum fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      crossBoundary,
      'global-filter-needle-archive-large.zip',
      3 * 1024 * 1024,
      'global archive above maximum fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      crossBoundary,
      'global-filter-needle-archive-before.zip',
      1536 * 1024,
      'global archive before date fixture\n',
      '2022-01-01T12:00:00.000Z'
    );
    writeSized(
      crossBoundary,
      'global-filter-needle-archive-after.zip',
      1536 * 1024,
      'global archive after date fixture\n',
      '2022-01-03T12:00:00.000Z'
    );
    writeSized(
      crossBoundary,
      'global-filter-needle-image.png',
      1536,
      'global image marker fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    const globalFolder = path.join(crossBoundary, 'global-filter-needle-folder');
    fs.mkdirSync(globalFolder);
    writeSized(
      globalFolder,
      'inside.txt',
      32,
      'global folder child fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    const folderTime = sizeDate('2022-01-02T12:00:00.000Z');
    fs.utimesSync(globalFolder, folderTime, folderTime);

    writeSized(
      downloads,
      'global-filter-stale-document.txt',
      1024,
      'global-filter-stale-marker document fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    writeSized(
      downloads,
      'global-filter-stale-image.png',
      1024,
      'global-filter-stale-marker image fixture\n',
      '2022-01-02T12:00:00.000Z'
    );
    const stressDirectory = path.join(downloads, 'ZZZ-global-filter-stress');
    fs.mkdirSync(stressDirectory);
    const stressBody = `${'global-filter-stale-marker content stress '.repeat(1024)}\n`;
    for (let index = 0; index < 240; index += 1) {
      writeSized(
        stressDirectory,
        `stress-${String(index).padStart(3, '0')}.txt`,
        64 * 1024,
        stressBody,
        '2022-01-02T12:00:00.000Z'
      );
    }
  }
}
if (fixtureName === 'browser-desktop-menu-fixture') {
  const appContents = path.join(documents, 'Fixture.app', 'Contents');
  const emptyDocuments = path.join(documents, 'Empty');
  const emptyDownloads = path.join(isolatedHome, 'Downloads', 'Empty');
  const downloadsFolder = path.join(isolatedHome, 'Downloads', 'FixtureFolder');
  fs.mkdirSync(path.join(appContents, 'MacOS'), { recursive: true });
  fs.mkdirSync(emptyDocuments);
  fs.mkdirSync(emptyDownloads);
  fs.mkdirSync(downloadsFolder);
  fs.writeFileSync(
    path.join(downloadsFolder, 'inside.txt'),
    'right-pane directory fixture file\n',
    {
      flag: 'wx',
    }
  );
  fs.writeFileSync(
    path.join(appContents, 'Info.plist'),
    '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>fixture.viewer.v1</string></dict></plist>\n',
    { flag: 'wx' }
  );
  fs.writeFileSync(path.join(appContents, 'MacOS', 'fixture-viewer'), 'fixture app payload\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(documents, 'other.txt'), 'second file for stale menu fixture\n', {
    flag: 'wx',
  });
  fs.writeFileSync(
    path.join(isolatedHome, 'Downloads', 'other-download.txt'),
    'second download fixture file\n',
    { flag: 'wx' }
  );
}
if (fixtureName === 'home-stale-route-result') {
  const slowDirectory = path.join(documents, 'HomeSlow');
  fs.mkdirSync(slowDirectory);
  for (let index = 0; index < 3000; index += 1) {
    fs.writeFileSync(path.join(slowDirectory, `slow-${String(index).padStart(5, '0')}.txt`), '', {
      flag: 'wx',
    });
  }
}
if (fixtureName === 'v3-reference-grid') {
  fs.mkdirSync(referenceWorkspace);
  for (const name of ['Documents', 'Empty', 'Large', 'Projects']) {
    fs.mkdirSync(path.join(referenceWorkspace, name));
  }
  fs.writeFileSync(path.join(referenceWorkspace, 'Readme.md'), Buffer.alloc(1450, 0x52), {
    flag: 'wx',
  });
  fs.writeFileSync(
    path.join(referenceWorkspace, 'Quarterly-Report.csv'),
    Buffer.alloc(8192, 0x51),
    { flag: 'wx' }
  );
  fs.writeFileSync(
    path.join(
      referenceWorkspace,
      'A-very-long-filename-that-must-wrap-within-the-row-without-clipping-the-file-view-2026.md'
    ),
    Buffer.alloc(5120, 0x4c),
    { flag: 'wx' }
  );
}
if (fixtureName.startsWith('tab-scroll')) {
  const scrollRoot = path.join(isolatedHome, 'TabScroll');
  const main = path.join(scrollRoot, 'Main');
  const nested = path.join(scrollRoot, 'Nested');
  const slow = path.join(scrollRoot, 'Slow');
  const fast = path.join(scrollRoot, 'Fast');
  for (const directory of [scrollRoot, main, nested, slow, fast]) {
    fs.mkdirSync(directory);
  }
  const writeRows = (directory, prefix, count) => {
    for (let index = 0; index < count; index += 1) {
      fs.writeFileSync(
        path.join(directory, `${prefix}-${String(index).padStart(5, '0')}.txt`),
        `tab scroll fixture ${prefix} ${index}\n`,
        { flag: 'wx' }
      );
    }
  };
  writeRows(scrollRoot, 'reset', 120);
  writeRows(main, 'file', 160);
  writeRows(nested, 'nested', 160);
  writeRows(slow, 'slow', 8);
  fs.writeFileSync(path.join(slow, 'slow-only.txt'), 'stale tab listing marker\n', { flag: 'wx' });
  fs.writeFileSync(path.join(fast, 'fast-only.txt'), 'active tab listing marker\n', { flag: 'wx' });
  fs.writeFileSync(path.join(fast, 'fast-extra.txt'), 'active tab secondary marker\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'home-tab-scroll') {
  for (let index = 0; index < 12; index += 1) {
    fs.writeFileSync(
      path.join(documents, `home-scroll-${String(index).padStart(2, '0')}.txt`),
      `Home scroll fixture item ${index}\n`,
      { flag: 'wx' }
    );
  }
}
if (fixtureName === 'tab-scroll-watcher') {
  for (let index = 0; index < 160; index += 1) {
    fs.writeFileSync(
      path.join(documents, `watch-${String(index).padStart(5, '0')}.txt`),
      `same-path watcher scroll fixture ${index}\n`,
      { flag: 'wx' }
    );
  }
}
if (fixtureName === 'search-contents') {
  for (const [directory, name, contents] of [
    [documents, 'release [ready].txt', 'A filename match only.'],
    [path.join(documents, 'Project'), 'notes.txt', 'Résumé [ready] for review.'],
    [documents, '.draft.txt', 'Hidden draft marker.'],
    [documents, 'certificate.pem', '[ready]'],
    [path.join(isolatedHome, 'Downloads'), 'external.txt', '[ready]'],
  ]) {
    fs.writeFileSync(path.join(directory, name), contents, { flag: 'wx' });
  }
}
if (fixtureName === 'file-conflict' || fixtureName === 'transfer-progress-conflict') {
  fs.writeFileSync(
    path.join(isolatedHome, 'Downloads', 'readme.txt'),
    'destination before conflict\n',
    { flag: 'wx' }
  );
}
if (fixtureName === 'file-actions') {
  fs.writeFileSync(path.join(documents, 'move-me.txt'), 'move fixture file\n', { flag: 'wx' });
}
if (fixtureName === 'inspector-copy' || fixtureName === 'inspector-copy-symlink') {
  for (const [name, contents] of [
    ['space # 100% café.txt', 'special path fixture\n'],
    ['later target # 3% Ω.txt', 'next target fixture\n'],
    ['right pane # 20% 東京.txt', 'right pane fixture\n'],
  ]) {
    fs.writeFileSync(path.join(documents, name), contents, { flag: 'wx' });
  }
  fs.writeFileSync(
    path.join(isolatedHome, 'Downloads', 'right pane # 20% 東京.txt'),
    'right pane fixture\n',
    { flag: 'wx' }
  );
  if (fixtureName === 'inspector-copy-symlink') {
    const targetName = 'real target # 10% résumé.txt';
    fs.writeFileSync(path.join(documents, targetName), 'symlink target fixture\n', { flag: 'wx' });
    fs.symlinkSync(targetName, path.join(documents, 'displayed link # 90% 東京.txt'));
  }
}
if (fixtureName === 'file-actions-menu-keyboard') {
  const workspace = path.join(isolatedHome, 'Workspace');
  for (let index = 1; index <= 8; index += 1) {
    fs.mkdirSync(path.join(workspace, `Recent-${String(index).padStart(2, '0')}`), {
      recursive: true,
    });
  }
  const events = [
    { t: 0.8, type: 'secondary-click', key: 'entry-readme.txt' },
    { t: 1.4, type: 'key', name: 'End' },
    { t: 2.0, type: 'key', name: 'Enter' },
    { t: 7.0, type: 'mark', name: 'done' },
  ];
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, 'browser-file-menu-keyboard-recent-scroll.json'),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
}
if (fixtureName === 'file-actions-unicode-link') {
  const sourceName = 'é'.repeat(124) + '.txt';
  fs.writeFileSync(path.join(documents, sourceName), 'unicode link target bytes\n', { flag: 'wx' });
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  const events = [
    { t: 0.8, type: 'secondary-click', key: 'entry-' + sourceName },
    { t: 1.2, type: 'tap', key: 'context-create-symbolic-link' },
    { t: 4.0, type: 'mark', name: 'done' },
  ];
  fs.writeFileSync(
    path.join(scriptDirectory, 'browser-file-menu-unicode-link.json'),
    JSON.stringify({ events }, null, 2) + '\n',
    { flag: 'wx' }
  );
}
if (fixtureName === 'delete-partial') {
  fs.writeFileSync(path.join(documents, 'restricted.txt'), 'fixture permission target bytes\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'delete-symlink') {
  const targetPath = path.join(documents, 'delete-target.txt');
  fs.writeFileSync(targetPath, 'symlink target exact bytes\n', { flag: 'wx' });
  fs.symlinkSync(targetPath, path.join(documents, 'delete-link.txt'));
}
if (fixtureName.startsWith('batch-rename-')) {
  fs.writeFileSync(path.join(documents, 'batch-a.txt'), 'batch alpha payload\n', { flag: 'wx' });
  fs.writeFileSync(path.join(documents, 'batch-b.txt'), 'batch beta payload\n', { flag: 'wx' });
  if (fixtureName === 'batch-rename-collision') {
    fs.writeFileSync(path.join(documents, 'batch-existing.txt'), 'occupied target payload\n', {
      flag: 'wx',
    });
  }
}
if (fixtureName.startsWith('duplicate-finder-')) {
  const duplicateSet = path.join(documents, 'duplicate-set');
  const nested = path.join(duplicateSet, 'nested');
  fs.mkdirSync(nested, { recursive: true });
  for (const relativeFile of ['alpha.bin', 'beta.bin']) {
    fs.writeFileSync(path.join(duplicateSet, relativeFile), 'same-bytes', { flag: 'wx' });
  }
  fs.writeFileSync(path.join(nested, 'gamma.bin'), 'same-bytes', { flag: 'wx' });
  fs.writeFileSync(path.join(duplicateSet, 'different.bin'), 'diff-bytes', { flag: 'wx' });
  fs.writeFileSync(path.join(duplicateSet, '.hidden-alpha.bin'), 'same-bytes', { flag: 'wx' });
  fs.writeFileSync(path.join(duplicateSet, '.hidden-beta.bin'), 'same-bytes', { flag: 'wx' });
  if (fixtureName === 'duplicate-finder-actions') {
    fs.writeFileSync(path.join(duplicateSet, 'other-alpha.bin'), 'altbytes', { flag: 'wx' });
    fs.writeFileSync(path.join(duplicateSet, 'other-beta.bin'), 'altbytes', { flag: 'wx' });
  }
}
if (fixtureName.startsWith('settings-')) {
  fs.writeFileSync(path.join(documents, 'sort-small.txt'), 's', { flag: 'wx' });
  fs.writeFileSync(path.join(documents, 'sort-large.txt'), `${'L'.repeat(40)}\n`, { flag: 'wx' });
  fs.writeFileSync(
    path.join(fixtureRoot, 'profile', 'settings.json'),
    '{"legacyFixture":"v3-main-keep"}\n',
    { flag: 'wx' }
  );
  fs.writeFileSync(
    path.join(fixtureRoot, 'profile', 'home-settings.json'),
    '{"legacyFixture":"v3-home-keep"}\n',
    { flag: 'wx' }
  );
}
if (fixtureName.startsWith('tour-')) {
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  const key = (name, t, modifiers = {}) => ({ t, type: 'key', name, ...modifiers });
  let scriptName = `${fixtureName}.json`;
  let events;
  if (fixtureName === 'tour-first-launch-prompt' || fixtureName === 'tour-v3-migration') {
    events = [{ t: 2.2, type: 'mark', name: 'done' }];
  } else if (fixtureName === 'tour-first-launch-skip') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-skip' },
      { t: 2.8, type: 'mark', name: 'done' },
    ];
    fs.writeFileSync(
      path.join(scriptDirectory, 'tour-restart-no-prompt.json'),
      `${JSON.stringify({ events: [{ t: 2.2, type: 'mark', name: 'done' }] }, null, 2)}\n`,
      { flag: 'wx' }
    );
  } else if (fixtureName === 'tour-keyboard-navigation') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      key('ArrowRight', 2.3),
      key('ArrowLeft', 2.6),
      key('ArrowRight', 2.9),
      { t: 3.4, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-space-skip-keyboard') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      key('Tab', 2.2, { shift: true }),
      key(' ', 2.5),
      { t: 3.2, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-address-path-control-anchor') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      key('ArrowRight', 2.3),
      key('ArrowRight', 2.6),
      { t: 3.1, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-escape') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      key('ArrowRight', 2.3),
      key('Escape', 2.7),
      { t: 3.3, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-close-pointer') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      { t: 2.4, type: 'tap', key: 'tour-close' },
      { t: 3.1, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-close-keyboard') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      key('Tab', 2.3),
      key('Enter', 2.6),
      { t: 3.2, type: 'mark', name: 'done' },
    ];
  } else if (
    fixtureName === 'tour-preview-anchor-wide' ||
    fixtureName === 'tour-preview-anchor-narrow'
  ) {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      ...Array.from({ length: 8 }, (_, index) => key('ArrowRight', 2.3 + index * 0.18)),
      { t: 4.1, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-finish') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      ...Array.from({ length: 11 }, (_, index) => key('ArrowRight', 2.3 + index * 0.2)),
      { t: 4.8, type: 'tap', key: 'tour-next' },
      { t: 5.5, type: 'mark', name: 'done' },
    ];
    fs.writeFileSync(
      path.join(scriptDirectory, 'tour-restart-no-prompt.json'),
      `${JSON.stringify({ events: [{ t: 2.2, type: 'mark', name: 'done' }] }, null, 2)}\n`,
      { flag: 'wx' }
    );
  } else if (fixtureName === 'tour-replay-about') {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.9, type: 'tap', key: 'settings-category-about' },
      { t: 1.3, type: 'tap', key: 'settings-about-replay' },
      { t: 2.1, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-replay-escape') {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.9, type: 'tap', key: 'settings-category-about' },
      { t: 1.3, type: 'tap', key: 'settings-about-replay' },
      key('Escape', 2.1),
      { t: 2.8, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-narrow-bounds') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      { t: 2.5, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-target-missing') {
    events = [
      { t: 1.9, type: 'tap', key: 'tour-prompt-start' },
      { t: 2.6, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-invalid-profile') {
    events = [{ t: 2.2, type: 'mark', name: 'done' }];
  } else if (fixtureName === 'tour-settings-about') {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.9, type: 'tap', key: 'settings-category-about' },
      key('Tab', 1.2),
      { t: 1.8, type: 'mark', name: 'done' },
    ];
  } else if (
    fixtureName === 'tour-settings-search-enter' ||
    fixtureName === 'tour-settings-search-count'
  ) {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.8, type: 'tap', key: 'settings-search-field' },
      { t: 1.0, type: 'type', text: 'Enable tabs', every: 0.03 },
      ...(fixtureName === 'tour-settings-search-enter'
        ? [key('Enter', 2.2)]
        : [
            { t: 2.2, type: 'tap', key: 'settings-search-count' },
            { t: 2.5, type: 'tap', key: 'settings-search-result-0' },
            { t: 2.8, type: 'tap', key: 'settings-enable-tabs-toggle' },
          ]),
      { t: 3.7, type: 'mark', name: 'done' },
    ];
    if (fixtureName === 'tour-settings-search-count') {
      fs.writeFileSync(
        path.join(scriptDirectory, 'tour-settings-restart.json'),
        `${JSON.stringify(
          {
            events: [
              { t: 0.4, type: 'tap', key: 'settings-open' },
              { t: 0.8, type: 'tap', key: 'settings-category-startup' },
              { t: 1.4, type: 'mark', name: 'done' },
            ],
          },
          null,
          2
        )}\n`,
        { flag: 'wx' }
      );
    }
  } else if (fixtureName === 'tour-settings-search-empty') {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.8, type: 'tap', key: 'settings-search-field' },
      { t: 1.0, type: 'type', text: 'nothing can match this query', every: 0.02 },
      { t: 2.6, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-settings-search-clear') {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.8, type: 'tap', key: 'settings-search-field' },
      { t: 1.0, type: 'type', text: 'Enable tabs', every: 0.03 },
      key('Escape', 2.2),
      { t: 2.9, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-settings-search-results') {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.8, type: 'tap', key: 'settings-search-field' },
      { t: 1.0, type: 'type', text: 'search', every: 0.03 },
      { t: 1.8, type: 'tap', key: 'settings-category-data' },
      key('Tab', 2.2),
      { t: 2.8, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-settings-search-select-second') {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.8, type: 'tap', key: 'settings-search-field' },
      { t: 1.0, type: 'type', text: 'search', every: 0.03 },
      { t: 1.8, type: 'tap', key: 'settings-category-data' },
      { t: 2.3, type: 'tap', key: 'settings-search-result-1' },
      { t: 2.9, type: 'mark', name: 'done' },
    ];
  } else if (['tour-settings-search-alias-dotfiles', 'tour-settings-search-alias-vcs'].includes(fixtureName)) {
    const query = fixtureName.slice('tour-settings-search-alias-'.length);
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.8, type: 'tap', key: 'settings-search-field' },
      { t: 1, type: 'type', text: query, every: 0.03 },
      { t: 1.8, type: 'tap', key: 'settings-search-result-0' },
      { t: 2.4, type: 'mark', name: 'done' },
    ];
  } else if (fixtureName === 'tour-settings-search-visible-label') {
    events = [
      { t: 0.4, type: 'tap', key: 'settings-open' },
      { t: 0.8, type: 'tap', key: 'settings-search-field' },
      { t: 1.0, type: 'type', text: 'Sort by Date', every: 0.03 },
      { t: 2.2, type: 'mark', name: 'done' },
    ];
  } else {
    events = [{ t: 1.4, type: 'mark', name: 'done' }];
  }
  if (!events.some((event) => event.focus === true)) {
    events.unshift({ t: 0.3, focus: true });
  }
  fs.writeFileSync(
    path.join(scriptDirectory, scriptName),
    `${JSON.stringify({ events }, null, 2)}\n`,
    { flag: 'wx' }
  );
}
if (fixtureName.startsWith('preview-toolbar-toggle')) {
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, 'browser-preview-toolbar-toggle.json'),
    `${JSON.stringify({
      events: [
        { t: 0.3, focus: true },
        { t: 0.8, type: 'tap', key: 'entry-readme.txt' },
        { t: 1.1, type: 'tap', key: 'file-more-actions' },
        { t: 1.5, type: 'tap', key: 'preview-toggle-btn' },
        { t: 1.9, type: 'tap', key: 'file-more-actions' },
        { t: 2.8, type: 'mark', name: 'done' },
      ],
    }, null, 2)}\n`,
    { flag: 'wx' }
  );
}
if (fixtureName.startsWith('settings-view-controls-')) {
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, 'settings-view-controls.json'),
    `${JSON.stringify(
      {
        events:
          fixtureName === 'settings-view-controls-search-enter'
            ? [
                { t: 0.3, focus: true },
                { t: 0.6, type: 'tap', key: 'settings-open' },
                { t: 0.9, type: 'tap', key: 'settings-search-field' },
                { t: 1.1, type: 'type', text: 'Preview Bottom', every: 0.03 },
                { t: 2.1, type: 'key', name: 'Enter' },
                { t: 2.6, type: 'key', name: 'Enter' },
                { t: 3.1, type: 'key', name: 'Enter' },
                { t: 3.8, type: 'mark', name: 'done' },
              ]
            : [
                { t: 0.3, focus: true },
                { t: 0.6, type: 'tap', key: 'settings-open' },
                { t: 1.0, type: 'tap', key: 'settings-category-view' },
                { t: 1.4, type: 'scroll', key: 'settings-panel-scroll', dy: -2000, dur: 0.3 },
                { t: 2.4, type: 'tap', key: 'settings-preview-position-bottom' },
                { t: 3.3, type: 'mark', name: 'done' },
              ],
      },
      null,
      2
    )}\n`,
    { flag: 'wx' }
  );
}
if (fixtureName === 'preview-unsupported') {
  fs.writeFileSync(path.join(documents, 'binary.bin'), Buffer.from([0, 1, 2, 3, 255]), {
    flag: 'wx',
  });
}
if (fixtureName === 'preview-markdown-truncated') {
  const prefix = '# Markdown fixture begins\n![remote image](https://example.invalid/pixel.png)\n';
  const marker = 'BETWEEN_64_AND_100_SENTINEL';
  const beforeMarkerLength = 80 * 1024 - Buffer.byteLength(prefix) - 1;
  const beforeMarker = `${prefix}${'x'.repeat(beforeMarkerLength)}\n`;
  const visibleContent = `${beforeMarker}${marker}\n`;
  const paddingLength = 100 * 1024 + 128 - Buffer.byteLength(visibleContent);
  const padding = 'y'.repeat(paddingLength);
  fs.writeFileSync(
    path.join(documents, 'long.md'),
    `${visibleContent}${padding}\nTRUNCATED_TAIL_SENTINEL\n`,
    { flag: 'wx' }
  );
}
if (fixtureName === 'preview-markdown-rendered' || fixtureName === 'preview-markdown-source') {
  const markdown = [
    '# Rune Markdown fixture',
    '',
    '## Heading sentinel',
    '',
    'Strong: **bold-sentinel** and emphasis: *italic-sentinel*.',
    '',
    'Inline code: `inline-code-sentinel`.',
    '',
    '- first-list-sentinel',
    '- second-list-sentinel',
    '',
    '> quote-sentinel',
    '',
    '```rust',
    'fn fixture() { /* fenced-code-sentinel */ }',
    '```',
    '',
    '[https-link-sentinel](https://example.invalid/no-open)',
    '[http-link-sentinel](http://example.invalid/no-open-http)',
    '[mailto-link-sentinel](mailto:preview@example.invalid)',
    '[unsafe-javascript-sentinel](javascript:alert(1))',
    '[unsupported-file-sentinel](file:///etc/passwd)',
    '[unsupported-ftp-sentinel](ftp://example.invalid/unsupported)',
    'Website: www.example.invalid',
    'Email: preview@example.invalid',
    '![remote-image-sentinel](https://example.invalid/no-fetch.png)',
    '',
  ].join('\n');
  fs.writeFileSync(path.join(documents, 'formatted.md'), markdown, { flag: 'wx' });
  const links = [
    '[https-link-sentinel](https://example.invalid/no-open)',
    '[http-link-sentinel](http://example.invalid/no-open-http)',
    '[mailto-link-sentinel](mailto:preview@example.invalid)',
    '[unsafe-javascript-sentinel](javascript:alert(1))',
    '[unsupported-file-sentinel](file:///etc/passwd)',
    '[unsupported-ftp-sentinel](ftp://example.invalid/unsupported)',
    '',
  ].join('\n');
  fs.writeFileSync(path.join(documents, 'links.md'), links, { flag: 'wx' });
}
if (fixtureName.startsWith('preview-image-') || fixtureName === 'watcher-image-replacement') {
  const knownColors = {
    topLeft: [255, 0, 0, 255],
    topRight: [0, 255, 0, 255],
    bottomLeft: [0, 0, 255, 255],
    bottomRight: [255, 255, 0, 255],
  };
  fs.writeFileSync(
    path.join(documents, 'preview-image-known.png'),
    createKnownPreviewPng(160, 80, knownColors),
    { flag: 'wx' }
  );
  if (fixtureName.startsWith('preview-image-')) {
    fs.writeFileSync(path.join(documents, 'preview-image-malformed.png'), 'not a PNG image', {
      flag: 'wx',
    });
    fs.writeFileSync(
      path.join(documents, 'preview-image-oversized.png'),
      createOversizedPreviewPng(4098, 2),
      { flag: 'wx' }
    );
  }
  if (fixtureName === 'preview-image-stale-selection' || fixtureName === 'preview-image-dismiss') {
    fs.writeFileSync(
      path.join(documents, 'preview-image-race.png'),
      createKnownPreviewPng(4096, 4096, knownColors),
      { flag: 'wx' }
    );
  }
}
if (fixtureName === 'quicklook-context-target') {
  fs.writeFileSync(
    path.join(documents, 'preview-image-known.png'),
    createKnownPreviewPng(160, 80, {
      topLeft: [255, 0, 0, 255],
      topRight: [0, 255, 0, 255],
      bottomLeft: [0, 0, 255, 255],
      bottomRight: [255, 255, 0, 255],
    }),
    { flag: 'wx' }
  );
}
if (fixtureName === 'quicklook-image' || fixtureName === 'quicklook-image-zoom') {
  const colors = {
    topLeft: [255, 0, 0, 255],
    topRight: [0, 255, 0, 255],
    bottomLeft: [0, 0, 255, 255],
    bottomRight: [255, 255, 0, 255],
  };
  const isZoomFixture = fixtureName === 'quicklook-image-zoom';
  fs.writeFileSync(
    path.join(documents, isZoomFixture ? 'quicklook-zoom.png' : 'quicklook-image.png'),
    createKnownPreviewPng(isZoomFixture ? 1024 : 160, isZoomFixture ? 512 : 80, colors),
    { flag: 'wx' }
  );
}
if (fixtureName === 'quicklook-image-malformed') {
  fs.writeFileSync(path.join(documents, 'malformed.png'), 'not a PNG image', { flag: 'wx' });
}
if (fixtureName === 'quicklook-oversized') {
  const oversizedPath = path.join(documents, 'oversized.png');
  const descriptor = fs.openSync(oversizedPath, 'wx');
  try {
    fs.ftruncateSync(descriptor, 50 * 1024 * 1024 + 1);
  } finally {
    fs.closeSync(descriptor);
  }
}
if (fixtureName === 'quicklook-symlink-selection') {
  fs.writeFileSync(
    path.join(documents, 'preview-image-known.png'),
    createKnownPreviewPng(160, 80, {
      topLeft: [255, 0, 0, 255],
      topRight: [0, 255, 0, 255],
      bottomLeft: [0, 0, 255, 255],
      bottomRight: [255, 255, 0, 255],
    }),
    { flag: 'wx' }
  );
  const symlinkPath = path.join(documents, 'preview-link.png');
  try {
    fs.symlinkSync('preview-image-known.png', symlinkPath);
    fs.writeFileSync(
      path.join(fixtureRoot, 'fixture-capabilities.json'),
      `${JSON.stringify({ quicklookSymlink: { available: true } }, null, 2)}\n`,
      { flag: 'wx' }
    );
  } catch (error) {
    if (
      process.platform !== 'win32' ||
      !['EACCES', 'EPERM', 'ENOTSUP', 'EOPNOTSUPP'].includes(error.code)
    ) {
      throw error;
    }
    fs.writeFileSync(
      path.join(fixtureRoot, 'fixture-capabilities.json'),
      `${JSON.stringify(
        {
          quicklookSymlink: {
            available: false,
            reason: `Windows denied symlink creation (${error.code}); Developer Mode or elevation may be required`,
          },
        },
        null,
        2
      )}\n`,
      { flag: 'wx' }
    );
  }
}
if (fixtureName === 'preview-read-error') {
  const sensitiveFolder = path.join(documents, '.ssh');
  fs.mkdirSync(sensitiveFolder);
  fs.writeFileSync(path.join(sensitiveFolder, 'config.txt'), 'fixture secret content\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'search-navigation-cancel') {
  const bulkDirectory = path.join(documents, 'SearchCancellationFixture');
  fs.mkdirSync(bulkDirectory);
  for (let index = 0; index < 3000; index += 1) {
    const filename = `bulk-${String(index).padStart(5, '0')}.txt`;
    fs.writeFileSync(path.join(bulkDirectory, filename), '', { flag: 'wx' });
  }
}
if (fixtureName === 'archive-existing-output') {
  fs.writeFileSync(path.join(documents, 'Project.zip'), 'keep existing archive bytes\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'archive-existing-extract-destination') {
  const destination = path.join(documents, 'Existing Extract');
  fs.mkdirSync(destination);
  fs.writeFileSync(path.join(destination, 'keep.bin'), 'preserve extraction destination bytes\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'archive-tar-gz-collision') {
  fs.writeFileSync(path.join(documents, 'Existing.tar.gz'), 'preserve existing tar.gz bytes\n', {
    flag: 'wx',
  });
}
if (fixtureName.startsWith('archive-preview-')) {
  const destination = path.join(documents, 'Archive Preview Destination');
  fs.mkdirSync(destination);
  fs.writeFileSync(path.join(destination, 'keep.txt'), 'preserve destination bytes\n', {
    flag: 'wx',
  });
  const writeZip = (name, entries) =>
    fs.writeFileSync(path.join(documents, name), createStoredZip(entries), { flag: 'wx' });
  if (
    [
      'archive-preview-basic',
      'archive-preview-dismiss',
      'archive-preview-selection-change',
      'archive-preview-switch',
    ].includes(fixtureName)
  ) {
    writeZip('Archive.zip', ARCHIVE_PREVIEW_BASIC_ENTRIES);
  }
  if (fixtureName === 'archive-preview-basic') {
    const stamp = new Date('2024-01-01T00:15:00Z');
    fs.utimesSync(path.join(documents, 'Archive.zip'), stamp, stamp);
  }
  if (fixtureName === 'archive-preview-switch') {
    writeZip('Second.zip', ARCHIVE_PREVIEW_SECOND_ENTRIES);
  }
  if (fixtureName === 'archive-preview-keyboard') {
    writeZip('Many.zip', archivePreviewManyEntries());
  }
  if (fixtureName === 'archive-preview-empty') writeZip('Empty.zip', []);
  if (fixtureName === 'archive-preview-many') {
    writeZip(
      'Many.zip',
      archivePreviewManyEntries()
    );
  }
  if (fixtureName === 'archive-preview-corrupt') {
    fs.writeFileSync(path.join(documents, 'Corrupt.zip'), Buffer.from('not a ZIP directory', 'utf8'), {
      flag: 'wx',
    });
  }
  if (fixtureName === 'archive-preview-unsupported') {
    fs.writeFileSync(path.join(documents, 'Unsupported.rar'), Buffer.from('fixture RAR marker'), {
      flag: 'wx',
    });
  }
  if (fixtureName === 'archive-preview-compound') {
    fs.writeFileSync(
      path.join(documents, 'Compound.tar.gz'),
      createTarGzip(ARCHIVE_PREVIEW_COMPOUND_ENTRIES),
      { flag: 'wx' }
    );
  }
  if (fixtureName === 'archive-preview-watcher') {
    writeZip('Watch.zip', ARCHIVE_PREVIEW_WATCH_BEFORE);
  }
  const openEvents = (archiveName) => [
    { t: 1.0, type: 'secondary-click', key: `entry-${archiveName}` },
    { t: 1.4, type: 'tap', key: 'context-preview' },
  ];
  let scriptName = 'archive-preview-open.json';
  let events = openEvents(
    fixtureName === 'archive-preview-empty'
      ? 'Empty.zip'
      : fixtureName === 'archive-preview-many'
        ? 'Many.zip'
        : fixtureName === 'archive-preview-corrupt'
          ? 'Corrupt.zip'
          : fixtureName === 'archive-preview-unsupported'
            ? 'Unsupported.rar'
            : fixtureName === 'archive-preview-compound'
              ? 'Compound.tar.gz'
              : 'Archive.zip'
  );
  if (fixtureName === 'archive-preview-keyboard') {
    scriptName = 'archive-preview-keyboard.json';
    events = [
      { t: 1.0, type: 'secondary-click', key: 'entry-Many.zip' },
      { t: 1.4, type: 'tap', key: 'context-preview' },
      { t: 2.4, type: 'tap', key: 'archive-preview-scroll' },
      { t: 2.8, type: 'key', name: 'End' },
    ];
  } else if (fixtureName === 'archive-preview-dismiss') {
    scriptName = 'archive-preview-dismiss.json';
    events.push({ t: 2.4, type: 'key', name: 'Escape' });
  } else if (fixtureName === 'archive-preview-selection-change') {
    scriptName = 'archive-preview-selection-change.json';
    events.push({ t: 2.4, type: 'tap', key: 'entry-readme.txt' });
  } else if (fixtureName === 'archive-preview-switch') {
    scriptName = 'archive-preview-switch.json';
    events.push(
      { t: 2.4, type: 'tap', key: 'entry-Second.zip' },
      { t: 2.7, type: 'secondary-click', key: 'entry-Second.zip' },
      { t: 3.0, type: 'tap', key: 'context-preview' }
    );
  }
  events.push({ t: 5.0, type: 'mark', name: 'done' });
  if (fixtureName !== 'archive-preview-watcher') {
    const scriptDirectory = path.join(fixtureRoot, 'scripts');
    fs.mkdirSync(scriptDirectory, { recursive: true });
    fs.writeFileSync(
      path.join(scriptDirectory, scriptName),
      `${JSON.stringify({ events }, null, 2)}\n`,
      { flag: 'wx' }
    );
  }
}
if (fixtureName === 'archive-cancel') {
  const bytes = Buffer.allocUnsafe(64 * 1024 * 1024);
  let state = 0x4a595249;
  for (let offset = 0; offset < bytes.length; offset += 4) {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    bytes.writeUInt32LE(state >>> 0, offset);
  }
  fs.writeFileSync(path.join(documents, 'archive-cancel.bin'), bytes, { flag: 'wx' });
}
if (fixtureName.startsWith('archive-extract-')) {
  const writeArchive = (name, entries) =>
    fs.writeFileSync(path.join(documents, name), createStoredZip(entries), { flag: 'wx' });
  const writeScript = (name, events) => {
    const scriptDirectory = path.join(fixtureRoot, 'scripts');
    fs.mkdirSync(scriptDirectory, { recursive: true });
    fs.writeFileSync(
      path.join(scriptDirectory, name),
      `${JSON.stringify({ events }, null, 2)}\n`,
      { flag: 'wx' }
    );
  };
  const downloads = path.join(isolatedHome, 'Downloads');
  const openArchive = (name) => [
    { t: 2.3, type: 'tap', key: `entry-${name}` },
    { t: 2.7, type: 'tap', key: 'file-more-actions' },
    { t: 3.1, type: 'tap', key: 'archive-open' },
  ];
  const selectAllModifier = process.platform === 'darwin' ? { cmd: true } : { ctrl: true };
  const setInput = (t, key, text) => [
    { t, type: 'tap', key },
    { t: t + 0.1, type: 'key', name: 'a', ...selectAllModifier },
    { t: t + 0.2, type: 'type', text, every: 0.015 },
  ];
  const inputReadyAt = (t, text) => t + 0.2 + text.length * 0.015 + 0.4;

  if (fixtureName === 'archive-extract-parent-typed') {
    const parent = path.join(documents, 'Typed Parent');
    fs.mkdirSync(parent);
    writeArchive('Typed.zip', [
      { name: 'image.txt', contents: 'cross-platform typed parent member\n' },
      { name: 'notes/readme.txt', contents: 'nested cross-platform typed parent member\n' },
    ]);
    const submitAt = inputReadyAt(4.3, parent) + 0.25;
    writeScript('browser-archive-extract-parent-typed-cross-platform.json', [
      ...openArchive('Typed.zip'),
      ...setInput(4.3, 'archive-extract-parent', parent),
      { t: submitAt, type: 'tap', key: 'archive-extract-submit' },
      { t: submitAt + 3.0, type: 'mark', name: 'done' },
    ]);
  } else if (fixtureName === 'archive-extract-parent-punctuation') {
    const parent = path.join(documents, 'Typed Parent');
    fs.mkdirSync(parent);
    writeArchive('Q1:photos?.zip', [
      { name: 'image.txt', contents: 'punctuation archive image member\n' },
      { name: 'notes/readme.txt', contents: 'nested punctuation archive member\n' },
    ]);
    const submitAt = inputReadyAt(4.3, parent) + 0.25;
    writeScript('browser-archive-extract-parent-typed-sanitized.json', [
      ...openArchive('Q1:photos?.zip'),
      ...setInput(4.3, 'archive-extract-parent', parent),
      { t: submitAt, type: 'tap', key: 'archive-extract-submit' },
      { t: submitAt + 3.0, type: 'mark', name: 'done' },
    ]);
  } else if (fixtureName === 'archive-extract-parent-picker') {
    fs.mkdirSync(path.join(documents, 'Picker Parent'));
    writeArchive('Picker.zip', [
      { name: 'image.txt', contents: 'picker-selected archive member\n' },
    ]);
  } else if (fixtureName === 'archive-extract-parent-cancel') {
    const parent = path.join(documents, 'Cancel Parent');
    fs.mkdirSync(path.join(documents, 'Cancel Parent'));
    writeArchive('Cancel.zip', [
      { name: 'image.txt', contents: 'cancel-preserved archive member\n' },
    ]);
    const browseAt = inputReadyAt(4.3, parent) + 0.2;
    writeScript('browser-archive-extract-parent-picker-cancel-preserves-draft.json', [
      ...openArchive('Cancel.zip'),
      ...setInput(4.3, 'archive-extract-parent', parent),
      { t: browseAt, type: 'tap', key: 'archive-extract-parent-browse' },
      { t: browseAt + 0.3, type: 'tap', key: 'destination-picker-up' },
      { t: browseAt + 0.9, type: 'tap', key: 'destination-picker-folder-1' },
      { t: browseAt + 1.3, type: 'tap', key: 'destination-picker-cancel' },
      { t: browseAt + 1.9, type: 'tap', key: 'archive-extract-submit' },
      { t: browseAt + 4.2, type: 'mark', name: 'done' },
    ]);
  } else if (fixtureName === 'archive-extract-refresh-new-folder') {
    const largePayload = Buffer.alloc(64 * 1024 * 1024, 0x52);
    writeArchive('Refresh.zip', [
      { name: 'visible.txt', contents: 'new-folder refresh member\n' },
      { name: 'large-payload.bin', contents: largePayload },
    ]);
    const submitAt = inputReadyAt(4.3, downloads) + 0.25;
    writeScript('browser-archive-extract-refresh-new-folder.json', [
      ...openArchive('Refresh.zip'),
      ...setInput(4.3, 'archive-extract-parent', downloads),
      { t: submitAt, type: 'tap', key: 'archive-extract-submit' },
      { t: submitAt + 0.08, type: 'tap', key: 'archive-close' },
      { t: submitAt + 0.35, type: 'tap', key: 'dual-pane-right-activate' },
      { t: submitAt + 6.0, type: 'mark', name: 'done' },
    ]);
  } else if (fixtureName === 'archive-extract-refresh-reuse-folder') {
    const destination = path.join(downloads, 'Reuse');
    fs.mkdirSync(destination);
    fs.writeFileSync(path.join(destination, 'sentinel.txt'), 'preserve opposite-pane sentinel\n', {
      flag: 'wx',
    });
    writeArchive('Reuse.zip', [
      { name: 'new-one.txt', contents: 'opposite pane new member one\n' },
      { name: 'Nested/new-two.txt', contents: 'opposite pane new member two\n' },
    ]);
    const inputReady = inputReadyAt(4.3, downloads);
    const submitAt = inputReady + 1.05;
    writeScript('browser-archive-extract-refresh-reuse-folder.json', [
      { t: 1.8, type: 'tap', key: 'dual-pane-right-entry-sentinel.txt' },
      ...openArchive('Reuse.zip'),
      ...setInput(4.3, 'archive-extract-parent', downloads),
      { t: inputReady + 0.2, type: 'scroll', key: 'archive-extract-controls', dy: -140, dur: 0.3 },
      { t: inputReady + 0.6, type: 'tap', key: 'archive-reuse-existing' },
      { t: submitAt, type: 'tap', key: 'archive-extract-submit' },
      { t: submitAt + 0.08, type: 'tap', key: 'archive-close' },
      { t: submitAt + 0.35, type: 'tap', key: 'dual-pane-right-activate' },
      { t: submitAt + 4.5, type: 'mark', name: 'done' },
    ]);
  } else if (fixtureName === 'archive-extract-reuse') {
    const destination = path.join(documents, 'Reuse');
    fs.mkdirSync(destination);
    fs.writeFileSync(path.join(destination, 'sentinel.txt'), 'preserve reuse sentinel\n', {
      flag: 'wx',
    });
    writeArchive('Reuse.zip', [
      { name: 'new-one.txt', contents: 'new first member\n' },
      { name: 'Nested/new-two.txt', contents: 'new nested member\n' },
    ]);
  } else if (fixtureName === 'archive-extract-reuse-collision') {
    const destination = path.join(documents, 'Conflict');
    fs.mkdirSync(destination);
    fs.writeFileSync(path.join(destination, 'sentinel.txt'), 'preserve conflict sentinel\n', {
      flag: 'wx',
    });
    fs.writeFileSync(path.join(destination, 'z-collision.txt'), 'preserve collision bytes\n', {
      flag: 'wx',
    });
    writeArchive('Conflict.zip', [
      { name: 'a-new.txt', contents: 'temporary new member\n' },
      { name: 'z-collision.txt', contents: 'archive collision bytes\n' },
    ]);
  } else if (fixtureName === 'archive-extract-symlink') {
    const target = path.join(documents, 'Symlink Target');
    fs.mkdirSync(target);
    fs.writeFileSync(path.join(target, 'sentinel.txt'), 'preserve symlink target bytes\n', {
      flag: 'wx',
    });
    const link = path.join(documents, 'Link');
    let archiveExtractSymlink = { available: true };
    try {
      fs.symlinkSync(target, link, process.platform === 'win32' ? 'junction' : undefined);
    } catch (error) {
      if (process.platform !== 'win32' || !['EACCES', 'EPERM'].includes(error.code)) throw error;
      archiveExtractSymlink = {
        available: false,
        reason: `Windows denied fixture symlink creation (${error.code}); Developer Mode or elevation may be required`,
      };
    }
    fs.writeFileSync(
      path.join(fixtureRoot, 'fixture-capabilities.json'),
      `${JSON.stringify({ archiveExtractSymlink }, null, 2)}\n`,
      { flag: 'wx' }
    );
    writeArchive('Link.zip', [{ name: 'new-file.txt', contents: 'must not follow symlink\n' }]);
  } else if (fixtureName === 'archive-extract-parent-symlink') {
    const target = path.join(documents, 'Alias Target');
    const alias = path.join(documents, 'Alias');
    fs.mkdirSync(target);
    fs.symlinkSync(target, alias);
    fs.writeFileSync(
      path.join(fixtureRoot, 'fixture-capabilities.json'),
      `${JSON.stringify({ archiveExtractParentSymlink: { available: true } }, null, 2)}\n`,
      { flag: 'wx' }
    );
    writeArchive('Alias.zip', [
      { name: 'image.txt', contents: 'parent symlink canonicalization succeeds\n' },
    ]);
    const submitAt = inputReadyAt(4.3, alias) + 0.25;
    writeScript('browser-archive-extract-parent-symlink-canonicalized.json', [
      ...openArchive('Alias.zip'),
      ...setInput(4.3, 'archive-extract-parent', alias),
      { t: submitAt, type: 'tap', key: 'archive-extract-submit' },
      { t: submitAt + 3.0, type: 'mark', name: 'done' },
    ]);
  } else if (
    fixtureName === 'archive-extract-password-reveal' ||
    fixtureName === 'archive-extract-password-mask'
  ) {
    writeArchive('Visibility.zip', [
      { name: 'ordinary.txt', contents: 'ordinary ZIP entry\n' },
    ]);
  } else if (fixtureName === 'archive-extract-progress') {
    const members = Array.from({ length: 2000 }, (_, index) => ({
      name: `member-${String(index).padStart(4, '0')}.bin`,
      contents: '0123456789abcdef'.repeat(2048),
    }));
    writeArchive('Progress.zip', members);
  } else if (fixtureName === 'archive-extract-late-cancel-success') {
    writeArchive('Race.zip', [
      { name: 'race.txt', contents: 'late cancel race success\n' },
    ]);
  } else if (fixtureName === 'archive-extract-hide-panel') {
    const members = Array.from({ length: 1000 }, (_, index) => ({
      name: `member-${String(index).padStart(3, '0')}.bin`,
      contents: 'hidden panel fixture bytes\n'.repeat(2048),
    }));
    writeArchive('Hidden.zip', members);
  }
}
if (fixtureName.startsWith('transfer-progress-')) {
  fs.writeFileSync(path.join(documents, 'transfer-first.txt'), 'first cancellable source\n', {
    flag: 'wx',
  });
  fs.writeFileSync(path.join(documents, 'transfer-second.txt'), 'second cancellable source\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'recovery-review') {
  const recoveryDir = path.join(fixtureRoot, 'profile', 'transfer-recovery');
  const stagedDir = path.join(fixtureRoot, 'staged');
  fs.mkdirSync(recoveryDir);
  fs.mkdirSync(stagedDir);
  const stagedPath = path.join(stagedDir, 'recovery-payload.bin');
  fs.writeFileSync(stagedPath, 'keep recovery bytes intact\n', { flag: 'wx' });
  const records = [
    {
      id: 'review-ready',
      operationId: 'fixture-review-ready',
      kind: 'copy',
      status: 'needsAttention',
      createdAtMs: 1,
      updatedAtMs: 1,
      sourcePaths: [path.join(documents, 'readme.txt')],
      destinationPaths: [path.join(isolatedHome, 'Downloads', 'readme.txt')],
      stagingPaths: [],
      backupPaths: [],
      retainedPaths: [],
      errors: ['Fixture record requires an explicit review'],
    },
    {
      id: 'review-staged',
      operationId: 'fixture-review-staged',
      kind: 'move',
      status: 'needsAttention',
      createdAtMs: 2,
      updatedAtMs: 2,
      sourcePaths: [path.join(documents, 'readme.txt')],
      destinationPaths: [path.join(isolatedHome, 'Downloads', 'readme.txt')],
      stagingPaths: [stagedPath],
      backupPaths: [],
      retainedPaths: [],
      errors: ['Staged fixture bytes must remain available'],
    },
  ];
  fs.writeFileSync(
    path.join(recoveryDir, 'journal.json'),
    `${JSON.stringify({ version: 1, records }, null, 2)}\n`,
    { flag: 'wx' }
  );
}
fs.writeFileSync(
  path.join(fixtureRoot, 'profile', 'settings.v4.json'),
  `${JSON.stringify(
    {
      schemaVersion: 1,
      startupPath: gitStatusFixture
        ? gitStatusRepo
        : fixtureName === 'file-preferences'
          ? path.join(documents, 'Preference Samples', 'Extension Samples')
        : hasHomeSeed
          ? 'iyeris://home'
          : fixtureName === 'v3-reference-grid'
            ? referenceWorkspace
            : fixtureName === 'preview-read-error'
              ? path.join(documents, '.ssh')
              : documents,
      showHiddenFiles: false,
      viewMode: fixtureName === 'v3-reference-grid' ? 'grid' : 'list',
      enableIndexer: false,
      ...(globalSearchFixture
        ? {
            enableIndexer: fixtureName !== 'global-search-indexer-disabled',
            additionalIndexLocations: [fixtureVolume],
            globalContentSearch:
              fixtureName === 'global-search-content-enabled' ||
              fixtureName.startsWith('global-search-content-hidden-') ||
              fixtureName === 'global-search-stale-query',
          }
        : {}),
      ...(fixtureName === 'v3-reference-grid'
        ? { sortBy: 'name', sortOrder: 'asc', theme: 'default', useSystemTheme: false }
        : {}),
      ...(shortcutOverrides[fixtureName] ? { shortcuts: shortcutOverrides[fixtureName] } : {}),
      ...(fixtureName.startsWith('settings-')
        ? {
            sortBy: 'name',
            sortOrder: 'asc',
            theme: 'nord',
            useSystemTheme: false,
            bookmarks: [path.join(isolatedHome, 'Downloads')],
            recentFiles: [
              path.join(isolatedHome, 'Downloads', 'download.txt'),
              path.join(documents, 'readme.txt'),
            ],
            showRecentFiles: true,
          }
        : {}),
      ...(hasHomeSeed
        ? {
            bookmarks: [path.join(isolatedHome, 'Downloads')],
            recentFiles: [
              path.join(documents, 'readme.txt'),
              path.join(isolatedHome, 'Downloads', 'download.txt'),
            ],
            showRecentFiles: true,
          }
        : {}),
      ...(fixtureName === 'bookmark-remove'
        ? { bookmarks: [documents] }
        : fixtureName === 'bookmark-navigation'
          ? {
              bookmarks: [path.join(isolatedHome, 'Downloads'), 'relative/bookmark'],
            }
          : fixtureName === 'bookmark-invalid'
            ? { bookmarks: ['relative/bookmark'] }
            : fixtureName === 'bookmark-missing'
              ? { bookmarks: [path.join(fixtureRoot, 'missing-bookmark')] }
              : {}),
      ...(fixtureName.startsWith('recent-')
        ? {
            recentFiles: [
              path.join(isolatedHome, 'Downloads', 'download.txt'),
              path.join(documents, 'readme.txt'),
              path.join(documents, 'missing-recent.txt'),
              'relative/recent.txt',
            ],
            showRecentFiles: fixtureName !== 'recent-hidden',
          }
        : {}),
      ...(fixtureName === 'appearance-theme'
        ? { theme: 'light', useSystemTheme: false }
        : fixtureName === 'appearance-system-theme'
          ? { theme: 'nord', useSystemTheme: false }
          : {}),
      ...(fixtureName === 'tab-id-overflow'
        ? {
            tabState: {
              activeTabId: 'tab-18446744073709551615',
              tabs: [
                {
                  id: 'tab-18446744073709551615',
                  path: documents,
                  history: [documents],
                  historyIndex: 0,
                  selectedItems: [],
                },
                {
                  id: 'tab-18446744073709551615',
                  path: path.join(isolatedHome, 'Downloads'),
                  history: [path.join(isolatedHome, 'Downloads')],
                  historyIndex: 0,
                  selectedItems: [],
                },
                {
                  id: 'tab-7',
                  path: path.join(isolatedHome, 'Desktop'),
                  history: [path.join(isolatedHome, 'Desktop')],
                  historyIndex: 0,
                  selectedItems: [],
                },
              ],
            },
          }
        : {}),
      ...(fixtureName === 'watcher-external-write'
        ? {
            tabState: {
              activeTabId: 'tab-1',
              tabs: [
                {
                  id: 'tab-1',
                  path: documents,
                  history: [documents],
                  historyIndex: 0,
                  selectedItems: [path.join(documents, 'readme.txt')],
                },
              ],
            },
          }
        : {}),
    },
    null,
    2
  )}\n`,
  { flag: 'wx' }
);
if (fixtureName.startsWith('utility-dashboard-')) {
  fs.writeFileSync(
    path.join(fixtureRoot, 'profile', 'settings.json'),
    '{"legacyFixture":"v3-utility-dashboard-keep"}\n',
    { flag: 'wx' }
  );
}
if (makeIndexProfileReadOnly) {
  fs.writeFileSync(
    path.join(fixtureRoot, 'profile', 'home-settings.v4.json'),
    '{"schemaVersion":1}\n',
    { flag: 'wx' }
  );
  fs.chmodSync(path.join(fixtureRoot, 'profile'), 0o500);
}

if (hasHomeSeed) {
  if (fixtureName === 'home-settings-persistence') {
    fs.writeFileSync(
      path.join(fixtureRoot, 'profile', 'settings.json'),
      '{"legacyFixture":"v3-main-keep"}\n',
      { flag: 'wx' }
    );
  }
  fs.writeFileSync(
    path.join(fixtureRoot, 'profile', 'home-settings.json'),
    '{"legacyFixture":"v3-home-keep"}\n',
    { flag: 'wx' }
  );
  fs.writeFileSync(
    path.join(fixtureRoot, 'profile', 'home-settings.v4.json'),
    `${JSON.stringify(
      {
        schemaVersion: 1,
        showQuickAccess: true,
        showRecents: true,
        showBookmarks: true,
        showDrives: true,
        showDiskUsage: true,
        hiddenQuickAccessItems: [],
        quickAccessOrder: [
          'downloads',
          'documents',
          'userhome',
          'desktop',
          'pictures',
          'music',
          'videos',
          'browse',
          'trash',
        ],
        sectionOrder: ['quick-access', 'recents', 'bookmarks', 'drives'],
        pinnedRecents: [path.join(documents, 'readme.txt')],
        compactCards: false,
        sidebarQuickAccessOrder: ['home', 'userhome', 'documents', 'downloads'],
        hiddenSidebarQuickAccessItems: [],
      },
      null,
      2
    )}\n`,
    { flag: 'wx' }
  );
}

if (fixtureName === 'folder-navigation-skip') {
  const scrollDirectory = path.join(documents, 'Skip Virtual');
  fs.mkdirSync(scrollDirectory);
  for (let index = 0; index < 220; index += 1) {
    const name = `item-${String(index).padStart(3, '0')}.txt`;
    fs.writeFileSync(path.join(scrollDirectory, name), `virtual skip fixture ${index}\n`, {
      flag: 'wx',
    });
  }
  fs.writeFileSync(path.join(scrollDirectory, 'zz-selected.txt'), 'selected virtual row\n', {
    flag: 'wx',
  });
}
if (fixtureName === 'folder-navigation-outside-home') {
  const currentPath = path.join(fixtureRoot, 'Mounted Volume', 'Library', 'Nested');
  const nested = currentPath;
  fs.mkdirSync(nested, { recursive: true });
  fs.writeFileSync(path.join(nested, 'inside.txt'), 'outside-home breadcrumb fixture\n', {
    flag: 'wx',
  });
  const pathRoot = path.parse(currentPath).root;
  const normalComponents = path
    .relative(pathRoot, currentPath)
    .split(path.sep)
    .filter(Boolean);
  const targetIndex = normalComponents.indexOf('Mounted Volume') - 1;
  if (targetIndex < 0) {
    throw new Error('Mounted Volume must be a collapsed breadcrumb ancestor');
  }
  // The ancestor menu is a 340 px scroll clip (menu padding 6, rows 32 px tall with
  // 2 px gaps). A deep checkout pushes the target row below the clip, so scroll the
  // menu until the target row's centre sits in the middle of the clip before tapping.
  const menuPadding = 6;
  const menuRowHeight = 32;
  const menuRowPitch = 34;
  const menuClipHeight = 340;
  const targetRowCentre = menuPadding + targetIndex * menuRowPitch + menuRowHeight / 2;
  const menuScrollOffset = Math.max(0, Math.round(targetRowCentre - menuClipHeight / 2));
  const scriptDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptDirectory, { recursive: true });
  fs.writeFileSync(
    path.join(scriptDirectory, 'browser-folder-navigation-outside-home.json'),
    `${JSON.stringify(
      {
        events: [
          { t: 1.0, type: 'tap', key: 'breadcrumb-collapsed-menu-button' },
          ...(menuScrollOffset > 0
            ? [
                {
                  t: 1.5,
                  type: 'scroll',
                  key: 'breadcrumb-ancestor-menu',
                  dy: -menuScrollOffset,
                  dur: 0.3,
                },
              ]
            : []),
          {
            t: 2.0,
            type: 'tap',
            key: `breadcrumb-ancestor-item-${targetIndex}-Mounted Volume`,
          },
          { t: 4.0, type: 'mark', name: 'done' },
        ],
      },
      null,
      2
    )}\n`,
    { flag: 'wx' }
  );
}
const scriptDir = path.join(fixtureRoot, 'scripts');
fs.mkdirSync(scriptDir, { recursive: true });
const addressScript = (targetPath) => ({
  events: [
    { t: 0.7, type: 'tap', key: 'address-edit' },
    { t: 1.1, type: 'key', name: 'a', cmd: true },
    { t: 1.2, type: 'type', text: targetPath, every: 0.005 },
    { t: 2.1, type: 'key', name: 'Enter' },
    { t: 2.6, type: 'mark', name: 'done' },
  ],
});
fs.writeFileSync(
  path.join(scriptDir, 'navigate-downloads.json'),
  `${JSON.stringify(addressScript(path.join(isolatedHome, 'Downloads')), null, 2)}\n`,
  { flag: 'wx' }
);
fs.writeFileSync(
  path.join(scriptDir, 'navigate-invalid.json'),
  `${JSON.stringify(addressScript(path.join(fixtureRoot, 'missing-folder')), null, 2)}\n`,
  { flag: 'wx' }
);
if (gitStatusFixture) {
  const staleNavigation = {
    events: [
      { t: 0.4, type: 'tap', key: 'address-edit' },
      { t: 0.7, type: 'key', name: 'a', cmd: true },
      {
        t: 0.85,
        type: 'type',
        text: path.join(isolatedHome, 'No Git'),
        every: 0.002,
      },
      { t: 1.4, type: 'key', name: 'Enter' },
      { t: 7.2, type: 'mark', name: 'done' },
    ],
  };
  fs.writeFileSync(
    path.join(scriptDir, 'browser-git-status-stale-navigation.json'),
    `${JSON.stringify(staleNavigation, null, 2)}\n`,
    { flag: 'wx' }
  );
}

process.stdout.write(`${fixtureRoot}\n`);
